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

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use skolecas_api::{Message, msg};

/// Lengste tid en utskrift får. Den tar et sekund eller to; henger webviewen, gir vi opp å vente.
const PRINT_TIMEOUT: Duration = Duration::from_secs(120);

/// En utskrift er i gang (også en som ventingen har gitt opp): webviewen tar bare én om gangen.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Mappen med appens midlertidige PDF-er.
fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("skolecas-pdf")
}

/// En ny midlertidig fil å skrive ut til. Rester etter tidligere økter (en utskrift som aldri ble
/// ferdig før appen ble avsluttet) slettes først.
fn temp_path() -> PathBuf {
    use std::sync::atomic::AtomicU64;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = temp_dir();
    let mine = format!("{}-", std::process::id());
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if !entry.file_name().to_string_lossy().starts_with(&mine) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::create_dir_all(&dir);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{mine}{n}.pdf"))
}

/// Én utskrift. Jobben eier tempfila og svaret til webviewen er ferdig eller har feilet, også etter
/// at [`print`] har gitt opp å vente: da slettes fila når jobben slippes, og svaret går ingen steder.
pub(crate) struct Job {
    path: PathBuf,
    reply: mpsc::Sender<Result<Vec<u8>, Message>>,
}

impl Job {
    /// Webviewen er ferdig: send det den skrev ut (eller feilen). Fila slettes av `Drop`.
    fn finish(self, outcome: Result<(), Message>) {
        let printed = outcome.and_then(|()| {
            std::fs::read(&self.path).map_err(|e| msg!("export.pdfFailed", text = e.to_string()))
        });
        let _ = self.reply.send(printed);
    }

    fn failed(self, text: impl Into<String>) {
        self.finish(Err(msg!("export.pdfFailed", text = text.into())));
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Skriv ut det webviewen viser som PDF og gi bytene. Må ikke kalles fra hovedtråden: utskriften
/// startes der, og denne venter på svaret. Gir ventingen opp, går jobben videre for seg selv, og en
/// ny utskrift avvises til den er ferdig.
pub(crate) fn print(window: &tauri::WebviewWindow) -> Result<Vec<u8>, Message> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err(msg!("export.pdfFailed", text = "en utskrift pågår fortsatt"));
    }
    let (reply, finished) = mpsc::channel();
    let job = Job { path: temp_path(), reply };
    // Feiler `with_webview`, slippes lukkeren og jobben med den (`Drop` frigjør `BUSY`).
    window
        .with_webview(move |webview| start(&webview, job))
        .map_err(|e| msg!("export.pdfFailed", text = e.to_string()))?;
    match finished.recv_timeout(PRINT_TIMEOUT) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err(msg!("export.pdfFailed", text = "utskriften ble ikke ferdig"))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err(msg!("export.pdfFailed", text = "utskriften stoppet"))
        }
    }
}

#[cfg(target_os = "macos")]
fn start(webview: &tauri::webview::PlatformWebview, job: Job) {
    macos::start(webview, job);
}

#[cfg(windows)]
fn start(webview: &tauri::webview::PlatformWebview, job: Job) {
    webview2::start(webview, job);
}

#[cfg(not(any(target_os = "macos", windows)))]
fn start(_: &tauri::webview::PlatformWebview, job: Job) {
    job.finish(Err(msg!("export.pdfUnavailable")));
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, ProtocolObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSPrintInfo, NSPrintJobSavingURL, NSPrintOperation, NSPrintSaveJob, NSWindow,
    };
    use objc2_foundation::{NSSize, NSString, NSURL};
    use objc2_web_kit::WKWebView;

    use skolecas_api::msg;

    use super::Job;

    /// A4 i punkter (1/72 tomme).
    const A4_PT: (f64, f64) = (595.275_590_551, 841.889_763_780);

    define_class!(
        // SAFETY: NSObject har ingen krav til underklasser, og klassen har ingen `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "SkoleCASPrintDone"]
        struct PrintDone;

        impl PrintDone {
            /// `didRunSelector` i `runOperationModalForWindow:`. `context` er en `Box<Job>` fra
            /// [`start`], som tas tilbake her (kalles én gang per utskrift). Kalles den aldri
            /// (appen avsluttes midt i), blir tempfila liggende til neste økts første utskrift.
            #[unsafe(method(printOperationDidRun:success:contextInfo:))]
            fn did_run(&self, _operation: &NSPrintOperation, success: Bool, context: *mut c_void) {
                if context.is_null() {
                    return;
                }
                // SAFETY: pekeren er laget med `Box::into_raw` i `start` og brukes bare her.
                let job = unsafe { Box::from_raw(context.cast::<Job>()) };
                if success.as_bool() {
                    job.finish(Ok(()));
                } else {
                    job.failed("utskriften feilet");
                }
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

    pub(super) fn start(webview: &tauri::webview::PlatformWebview, job: Job) {
        let Some(mtm) = MainThreadMarker::new() else {
            return job.failed("ikke på hovedtråden");
        };
        let Some(path) = job.path.to_str().map(NSString::from_str) else {
            return job.failed("stien er ikke gyldig tekst");
        };
        // SAFETY: tauri gir pekere til WKWebView og NSWindow, og lukkeren kjøres på hovedtråden.
        unsafe {
            let view: &WKWebView = &*webview.inner().cast();
            let window: &NSWindow = &*webview.ns_window().cast();
            // `printOperationWithPrintInfo:` kom i macOS 11; eldre WebKit ville gitt et unntak.
            let can_print: bool =
                msg_send![view, respondsToSelector: sel!(printOperationWithPrintInfo:)];
            if !can_print {
                return job.finish(Err(msg!("export.pdfOldSystem")));
            }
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
            let url = NSURL::fileURLWithPath(&path);
            let url: &AnyObject = &url;
            info.dictionary().setObject_forKey(url, ProtocolObject::from_ref(NSPrintJobSavingURL));
            let operation = view.printOperationWithPrintInfo(&info);
            operation.setShowsPrintPanel(false);
            operation.setShowsProgressPanel(false);
            if let Some(print_view) = operation.view() {
                print_view.setFrame(view.bounds());
            }
            let delegate = DELEGATE.with(|d| d.get_or_init(|| PrintDone::new(mtm)).clone());
            let context = Box::into_raw(Box::new(job)).cast::<c_void>();
            operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                window,
                Some(&delegate),
                Some(sel!(printOperationDidRun:success:contextInfo:)),
                context,
            );
        }
    }
}

#[cfg(windows)]
mod webview2 {
    use ::windows::core::{HSTRING, Interface};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_7, ICoreWebView2Environment6,
    };
    use webview2_com::PrintToPdfCompletedHandler;

    use super::Job;

    const INCH_MM: f64 = 25.4;

    pub(super) fn start(webview: &tauri::webview::PlatformWebview, job: Job) {
        let path = HSTRING::from(job.path.as_os_str());
        // Jobben deles mellom håndtereren (som får den når utskriften er ferdig) og feilen under,
        // når `PrintToPdf` ikke kom i gang.
        let shared = std::sync::Arc::new(std::sync::Mutex::new(Some(job)));
        let handed = std::sync::Arc::clone(&shared);
        if let Err(e) = print_to_pdf(webview, &path, move |outcome| {
            if let Some(job) = take(&handed) {
                job.finish(outcome);
            }
        }) && let Some(job) = take(&shared)
        {
            job.failed(e.to_string());
        }
    }

    fn take(slot: &std::sync::Mutex<Option<Job>>) -> Option<Job> {
        slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
    }

    fn print_to_pdf(
        webview: &tauri::webview::PlatformWebview,
        path: &HSTRING,
        done: impl FnOnce(Result<(), skolecas_api::Message>) + 'static,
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
            let mut done = Some(done);
            let handler = PrintToPdfCompletedHandler::create(Box::new(move |result, ok| {
                let outcome = match result {
                    Ok(()) if ok => Ok(()),
                    Ok(()) => Err("PrintToPdf feilet".to_owned()),
                    Err(e) => Err(e.to_string()),
                };
                if let Some(done) = done.take() {
                    done(
                        outcome.map_err(|text| skolecas_api::msg!("export.pdfFailed", text = text)),
                    );
                }
                Ok(())
            }));
            core.PrintToPdf(path, &settings, &handler)
        }
    }
}
