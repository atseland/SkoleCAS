//! «Avslutt» i Dock, og utlogging og avslåing, går gjennom `-[NSApplication terminate:]`. Taos
//! app-delegat svarer ikke på `applicationShouldTerminate:`, så uten dette avslutter prosessen uten
//! å spørre vinduet, og Tauri sender ingen `ExitRequested`. Her får delegaten metoden.

use std::ffi::CStr;
use std::panic::{self, AssertUnwindSafe};
use std::sync::OnceLock;

use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};

/// `NSApplicationTerminateReply`.
const CANCEL: usize = 0;
const NOW: usize = 1;

type Ask = Box<dyn Fn() -> bool + Send + Sync>;

/// Spørsmålet «kan appen avsluttes nå?».
static MAY_QUIT: OnceLock<Ask> = OnceLock::new();

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    // En panic skal ikke krysse inn i AppKit; da er det tryggest å bli stående.
    let may = panic::catch_unwind(AssertUnwindSafe(|| MAY_QUIT.get().is_none_or(|ask| ask())));
    if may.unwrap_or(false) { NOW } else { CANCEL }
}

/// Gi `class` metoden. `false` hvis den har den fra før.
fn answer_terminate(class: &AnyClass) -> bool {
    /// `NSUInteger (id, SEL, id)`.
    const TYPES: &CStr = c"Q@:@";
    let method: extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
    // SAFETY: Objective-C kaller metoden med signaturen `TYPES` beskriver, som er den funksjonen
    // har; `Imp` er bare typen kjøretiden lagrer alle metoder som.
    unsafe {
        let method = std::mem::transmute::<
            extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize,
            Imp,
        >(method);
        let class = std::ptr::from_ref(class).cast_mut();
        ffi::class_addMethod(class, sel!(applicationShouldTerminate:), method, TYPES.as_ptr())
            .as_bool()
    }
}

/// La `may_quit` avgjøre om appen kan avsluttes. Må kalles fra hovedtråden etter at appens delegat
/// er satt. `false` hvis det ikke lot seg gjøre.
pub(crate) fn install(may_quit: impl Fn() -> bool + Send + Sync + 'static) -> bool {
    if MAY_QUIT.set(Box::new(may_quit)).is_err() {
        return false;
    }
    // SAFETY: kalt fra hovedtråden; delegaten eies av tao så lenge hendelsesløkken lever, så den
    // overlever at den tas av og settes på igjen.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![app, delegate];
        let Some(found) = delegate.as_ref() else { return false };
        if !answer_terminate(found.class()) {
            return false;
        }
        // Settes på nytt, så AppKit ser den nye metoden.
        let none: *mut AnyObject = std::ptr::null_mut();
        let _: () = msg_send![app, setDelegate: none];
        let _: () = msg_send![app, setDelegate: delegate];
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use objc2::rc::Retained;
    use objc2::runtime::ClassBuilder;

    use super::*;

    /// Prøves på en egen klasse, uten at noen app startes.
    #[test]
    fn the_added_method_answers_what_the_shell_decides() {
        static ALLOW: AtomicBool = AtomicBool::new(false);
        assert!(MAY_QUIT.set(Box::new(|| ALLOW.load(Ordering::SeqCst))).is_ok());
        let class = ClassBuilder::new(c"SkoleCASQuitTest", objc2::class!(NSObject))
            .expect("klassen finnes ikke fra før")
            .register();
        assert!(answer_terminate(class));
        assert!(!answer_terminate(class), "metoden legges bare til én gang");
        // SAFETY: klassen arver NSObject, så `new` gir et eid objekt.
        let object: Retained<AnyObject> = unsafe { msg_send![class, new] };
        let ask = || -> usize {
            let nobody: *mut AnyObject = std::ptr::null_mut();
            // SAFETY: metoden er lagt til over med denne signaturen.
            unsafe { msg_send![&*object, applicationShouldTerminate: nobody] }
        };
        assert_eq!(ask(), CANCEL);
        ALLOW.store(true, Ordering::SeqCst);
        assert_eq!(ask(), NOW);
    }
}
