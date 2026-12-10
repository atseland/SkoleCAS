//! Besvarelsen som PDF (docs/besvarelse.md, fase 0 og 4): webviewen skriver ut det grensesnittet
//! viser, med utskriftsarket, til en fil uten dialog. Sidene er A4 med marg 0; grensesnittet deler
//! innholdet i sider selv og setter toppteksten på hver.
//!
//! - macOS: `WKWebView printOperationWithPrintInfo:` med en egen `NSPrintInfo` (jobben lagres til
//!   fil, uten panel), kjørt med `runOperationModalForWindow:` og en delegat som sier fra når den er
//!   ferdig eller feilet.
//! - Windows: WebView2 `ICoreWebView2_7::PrintToPdf` med A4 og marg 0.
//!
//! Utskriften går til en midlertidig fil; motoren skriver den til brukerens sti
//! (`skolecas_api::files`), så en utskrift som feiler, aldri ødelegger en fil som fantes.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// Lengste tid en utskrift får. Den tar et sekund eller to; henger webviewen, gir vi opp.
const PRINT_TIMEOUT: Duration = Duration::from_secs(120);

/// En ny midlertidig fil å skrive ut til.
pub(crate) fn temp_path() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("skolecas-pdf-{}-{n}.pdf", std::process::id()))
}

/// Skriv ut det webviewen viser til `path` som PDF, og vent til den er ferdig. Må ikke kalles fra
/// hovedtråden: utskriften startes der, og denne venter på svaret.
pub(crate) fn print(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    // Den første eksporten i en økt ga blanke sider i WKWebView, de neste hadde innholdet (målt i
    // ui/e2e-app, 2026-12-10; en enkel side lagt inn lenge før utskriften ble riktig også første
    // gang). Årsaken er ikke funnet; den første utskriften går derfor til en fil som kastes.
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static WARMED: AtomicBool = AtomicBool::new(false);
        if !WARMED.load(Ordering::Relaxed) {
            let scratch = temp_path();
            let warmed = print_once(window, &scratch);
            let _ = std::fs::remove_file(&scratch);
            warmed?;
            WARMED.store(true, Ordering::Relaxed);
        }
    }
    print_once(window, path)
}

fn print_once(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    let (done, finished) = mpsc::channel::<Result<(), String>>();
    let target = path.to_owned();
    window
        .with_webview(move |webview| start(&webview, &target, done))
        .map_err(|e| e.to_string())?;
    match finished.recv_timeout(PRINT_TIMEOUT) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Err("utskriften ble ikke ferdig".to_owned()),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("utskriften stoppet".to_owned()),
    }
}

type Done = mpsc::Sender<Result<(), String>>;

#[cfg(target_os = "macos")]
fn start(webview: &tauri::webview::PlatformWebview, path: &Path, done: Done) {
    if let Err(e) = macos::start(webview, path, done.clone()) {
        let _ = done.send(Err(e));
    }
}

#[cfg(windows)]
fn start(webview: &tauri::webview::PlatformWebview, path: &Path, done: Done) {
    if let Err(e) = webview2::start(webview, path, done.clone()) {
        let _ = done.send(Err(e.to_string()));
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn start(_: &tauri::webview::PlatformWebview, _: &Path, done: Done) {
    let _ = done.send(Err("PDF-eksport finnes bare på macOS og Windows".to_owned()));
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;
    use std::path::Path;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, ProtocolObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSPrintInfo, NSPrintJobSavingURL, NSPrintOperation, NSPrintSaveJob, NSWindow,
    };
    use objc2_foundation::{NSSize, NSString, NSURL};
    use objc2_web_kit::WKWebView;

    use super::Done;

    /// A4 i punkter (1/72 tomme).
    const A4_PT: (f64, f64) = (595.275_590_551, 841.889_763_780);

    define_class!(
        // SAFETY: NSObject har ingen krav til underklasser, og klassen har ingen `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "SkoleCASPrintDone"]
        struct PrintDone;

        impl PrintDone {
            /// `didRunSelector` i `runOperationModalForWindow:`. `context` er en `Box<Done>` fra
            /// [`start`], som tas tilbake her (kalles én gang per utskrift).
            #[unsafe(method(printOperationDidRun:success:contextInfo:))]
            fn did_run(&self, _operation: &NSPrintOperation, success: Bool, context: *mut c_void) {
                if context.is_null() {
                    return;
                }
                // SAFETY: pekeren er laget med `Box::into_raw` i `start` og brukes bare her.
                let done = unsafe { Box::from_raw(context.cast::<Done>()) };
                let result =
                    if success.as_bool() { Ok(()) } else { Err("utskriften feilet".to_owned()) };
                let _ = done.send(result);
            }
        }
    );

    impl PrintDone {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            // SAFETY: `init` på NSObject.
            unsafe { msg_send![Self::alloc(mtm), init] }
        }
    }

    thread_local! {
        /// Delegaten lever like lenge som appen: AppKit holder den ikke selv, og den kan bli kalt
        /// etter at ventingen har gitt opp.
        static DELEGATE: std::cell::OnceCell<Retained<PrintDone>> = const { std::cell::OnceCell::new() };
    }

    pub(super) fn start(
        webview: &tauri::webview::PlatformWebview,
        path: &Path,
        done: Done,
    ) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("ikke på hovedtråden")?;
        let path = path.to_str().ok_or("stien er ikke gyldig tekst")?;
        // SAFETY: tauri gir pekere til WKWebView og NSWindow, og lukkeren kjøres på hovedtråden.
        unsafe {
            let view: &WKWebView = &*webview.inner().cast();
            let window: &NSWindow = &*webview.ns_window().cast();
            // Egen NSPrintInfo: `sharedPrintInfo` brukes av utskriftsdialogen (`print_page`).
            let info = NSPrintInfo::new();
            info.setPaperSize(NSSize::new(A4_PT.0, A4_PT.1));
            info.setTopMargin(0.0);
            info.setBottomMargin(0.0);
            info.setLeftMargin(0.0);
            info.setRightMargin(0.0);
            info.setHorizontallyCentered(false);
            info.setVerticallyCentered(false);
            info.setJobDisposition(NSPrintSaveJob);
            let url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let url: &AnyObject = &url;
            info.dictionary().setObject_forKey(url, ProtocolObject::from_ref(NSPrintJobSavingURL));
            let operation = view.printOperationWithPrintInfo(&info);
            operation.setShowsPrintPanel(false);
            operation.setShowsProgressPanel(false);
            if let Some(print_view) = operation.view() {
                print_view.setFrame(view.bounds());
            }
            let delegate = DELEGATE.with(|d| d.get_or_init(|| PrintDone::new(mtm)).clone());
            let context = Box::into_raw(Box::new(done)).cast::<c_void>();
            operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                window,
                Some(&delegate),
                Some(sel!(printOperationDidRun:success:contextInfo:)),
                context,
            );
        }
        Ok(())
    }
}

#[cfg(windows)]
mod webview2 {
    use std::path::Path;

    use ::windows::core::{HSTRING, Interface};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_7, ICoreWebView2Environment6,
    };
    use webview2_com::PrintToPdfCompletedHandler;

    use super::Done;

    const INCH_MM: f64 = 25.4;

    pub(super) fn start(
        webview: &tauri::webview::PlatformWebview,
        path: &Path,
        done: Done,
    ) -> ::windows::core::Result<()> {
        // SAFETY: COM-kall på hovedtråden mot webviewen tauri eier.
        unsafe {
            let core: ICoreWebView2_7 = webview.controller().CoreWebView2()?.cast()?;
            let environment: ICoreWebView2Environment6 = webview.environment().cast()?;
            let settings = environment.CreatePrintSettings()?;
            settings.SetPageWidth(210.0 / INCH_MM)?;
            settings.SetPageHeight(297.0 / INCH_MM)?;
            settings.SetMarginTop(0.0)?;
            settings.SetMarginBottom(0.0)?;
            settings.SetMarginLeft(0.0)?;
            settings.SetMarginRight(0.0)?;
            settings.SetShouldPrintBackgrounds(true)?;
            settings.SetShouldPrintHeaderAndFooter(false)?;
            let handler = PrintToPdfCompletedHandler::create(Box::new(move |result, ok| {
                let outcome = match result {
                    Ok(()) if ok => Ok(()),
                    Ok(()) => Err("PrintToPdf feilet".to_owned()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = done.send(outcome);
                Ok(())
            }));
            core.PrintToPdf(&HSTRING::from(path.as_os_str()), &settings, &handler)
        }
    }
}
