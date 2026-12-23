#[cfg(target_os = "macos")]
mod appkit {
    use std::{
        cell::{Cell, RefCell},
        ffi::c_void,
        rc::Rc,
    };

    use gpui::App;
    use objc2::{
        MainThreadMarker,
        ffi::class_addMethod,
        runtime::{AnyClass, AnyObject, Imp, Sel},
        sel,
    };
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};

    const DELEGATE: &std::ffi::CStr = c"GPUIApplicationDelegate";
    const SIGNATURE: &std::ffi::CStr = c"Q@:@";

    thread_local! {
        static ASK: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
        static IS_WAITING: Cell<bool> = const { Cell::new(false) };
        static IS_ALLOWED: Cell<bool> = const { Cell::new(false) };
    }

    extern "C-unwind" fn should_terminate(
        _: &AnyObject,
        _: Sel,
        _: *mut c_void,
    ) -> NSApplicationTerminateReply {
        if IS_ALLOWED.get() {
            return NSApplicationTerminateReply::TerminateNow;
        }
        let Some(ask) = ASK.with_borrow(Clone::clone) else {
            return NSApplicationTerminateReply::TerminateNow;
        };
        IS_WAITING.set(true);
        ask();
        NSApplicationTerminateReply::TerminateLater
    }

    pub fn ask_before_quitting(ask: impl Fn() + 'static) -> Result<(), String> {
        let class = AnyClass::get(DELEGATE).ok_or("the application delegate has another name")?;
        ASK.set(Some(Rc::new(ask)));
        let respond: extern "C-unwind" fn(
            &AnyObject,
            Sel,
            *mut c_void,
        ) -> NSApplicationTerminateReply = should_terminate;
        let is_added = unsafe {
            let respond: Imp = std::mem::transmute(respond);
            class_addMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel!(applicationShouldTerminate:),
                respond,
                SIGNATURE.as_ptr(),
            )
        };
        if is_added.as_bool() {
            Ok(())
        } else {
            Err("the application already answers when it should quit".into())
        }
    }

    pub fn allow() {
        IS_ALLOWED.set(true);
    }

    pub fn answer(may_quit: bool, cx: &App) -> bool {
        IS_ALLOWED.set(may_quit);
        let Some(thread) = MainThreadMarker::new().filter(|_| IS_WAITING.replace(false)) else {
            return false;
        };
        let reply = async move {
            NSApplication::sharedApplication(thread).replyToApplicationShouldTerminate(may_quit);
        };
        cx.foreground_executor().spawn(reply).detach();
        true
    }
}

#[cfg(target_os = "macos")]
pub use appkit::ask_before_quitting;

pub fn allow_quitting() {
    #[cfg(target_os = "macos")]
    appkit::allow();
}

pub fn finish_quitting(may_quit: bool, cx: &gpui::App) {
    #[cfg(target_os = "macos")]
    if appkit::answer(may_quit, cx) {
        return;
    }
    if may_quit {
        cx.quit();
    }
}
