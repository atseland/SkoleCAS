//! Fase 0 i `docs/besvarelse.md`: kan webviewen lagre en A4-side som PDF uten utskriftsdialogen?
//! Bare en sjekk, i bygg med featuren `e2e-webdriver` (aldri i et bygg som sendes ut). Kjøres fra
//! `ui/e2e-app/pdf.test.mjs`. Kommandoen svarer når jobben er startet; testen venter på filen.
//!
//! - macOS, `print`: WKWebView `printOperationWithPrintInfo:` med en egen `NSPrintInfo`
//!   (jobben lagres til fil, ingen panel). WebKit deler i sider med utskrifts-CSS (`@page`).
//! - macOS, `capture`: WKWebView `createPDFWithConfiguration:` av ett rektangel (skjerm-CSS, én side).
//! - Windows: WebView2 `ICoreWebView2_7::PrintToPdf` med A4 og marg 0 (utskrifts-CSS, som `print`).

/// A4 i punkter (1/72 tomme).
#[cfg(target_os = "macos")]
const A4_PT: (f64, f64) = (595.275_590_551, 841.889_763_780);

#[tauri::command]
pub fn pdf_check(
    window: tauri::WebviewWindow,
    path: String,
    mode: String,
    rect: Option<[f64; 4]>,
) -> Result<(), String> {
    let _ = (&mode, &rect);
    window
        .with_webview(move |webview| {
            #[cfg(target_os = "macos")]
            if mode == "capture" {
                capture_macos(&webview, &path, rect.unwrap_or([0.0, 0.0, A4_PT.0, A4_PT.1]));
            } else {
                print_macos(&webview, &path);
            }
            #[cfg(windows)]
            print_windows(&webview, &path);
            #[cfg(not(any(target_os = "macos", windows)))]
            let _ = (webview, path);
        })
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn print_macos(webview: &tauri::webview::PlatformWebview, path: &str) {
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2_app_kit::{NSPrintInfo, NSPrintJobSavingURL, NSPrintSaveJob, NSWindow};
    use objc2_foundation::{NSSize, NSString, NSURL};
    use objc2_web_kit::WKWebView;

    // Safety: tauri gir pekere til WKWebView og NSWindow, og lukkeren kjøres på hovedtråden.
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
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            window,
            None,
            None,
            std::ptr::null_mut(),
        );
    }
}

#[cfg(target_os = "macos")]
fn capture_macos(webview: &tauri::webview::PlatformWebview, path: &str, rect: [f64; 4]) {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSData, NSError};
    use objc2_web_kit::{WKPDFConfiguration, WKWebView};

    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("[pdf_check] ikke på hovedtråden");
        return;
    };
    let path = path.to_owned();
    // Safety: som over; blokken får gyldige pekere eller null fra WebKit.
    unsafe {
        let view: &WKWebView = &*webview.inner().cast();
        let config = WKPDFConfiguration::new(mtm);
        config.setRect(CGRect::new(CGPoint::new(rect[0], rect[1]), CGSize::new(rect[2], rect[3])));
        let done = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
            if let Some(data) = data.as_ref() {
                let tmp = format!("{path}.tmp");
                if let Err(e) =
                    std::fs::write(&tmp, data.to_vec()).and_then(|()| std::fs::rename(&tmp, &path))
                {
                    eprintln!("[pdf_check] kunne ikke skrive {path}: {e}");
                }
            } else {
                let text = error.as_ref().map(|e| e.localizedDescription().to_string());
                eprintln!("[pdf_check] createPDF feilet: {text:?}");
            }
        });
        view.createPDFWithConfiguration_completionHandler(Some(&config), &done);
    }
}

#[cfg(windows)]
fn print_windows(webview: &tauri::webview::PlatformWebview, path: &str) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_7, ICoreWebView2Environment6,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows::core::{HSTRING, Interface};

    const INCH: f64 = 25.4;
    let started = (|| -> windows::core::Result<()> {
        // Safety: COM-kall på hovedtråden mot webviewen tauri eier.
        unsafe {
            let core: ICoreWebView2_7 = webview.controller().CoreWebView2()?.cast()?;
            let environment: ICoreWebView2Environment6 = webview.environment().cast()?;
            let settings = environment.CreatePrintSettings()?;
            settings.SetPageWidth(210.0 / INCH)?;
            settings.SetPageHeight(297.0 / INCH)?;
            settings.SetMarginTop(0.0)?;
            settings.SetMarginBottom(0.0)?;
            settings.SetMarginLeft(0.0)?;
            settings.SetMarginRight(0.0)?;
            settings.SetShouldPrintBackgrounds(true)?;
            settings.SetShouldPrintHeaderAndFooter(false)?;
            let handler = PrintToPdfCompletedHandler::create(Box::new(|result, ok| {
                if result.is_err() || !ok {
                    eprintln!("[pdf_check] PrintToPdf feilet: {result:?}, ok={ok}");
                }
                Ok(())
            }));
            core.PrintToPdf(&HSTRING::from(path), &settings, &handler)
        }
    })();
    if let Err(e) = started {
        eprintln!("[pdf_check] PrintToPdf startet ikke: {e}");
    }
}
