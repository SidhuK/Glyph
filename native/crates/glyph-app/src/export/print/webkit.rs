use std::{cell::Cell, ffi::c_void, ptr};

use block2::DynBlock;
use futures::channel::oneshot;
use gpui::Window;
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_app_kit::{NSPrintInfo, NSPrintOperation, NSView, NSWindow};
use objc2_foundation::{NSCopying as _, NSError, NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::{
    WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate, WKWebView,
    WKWebViewConfiguration, WKWebsiteDataStore,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const MARGIN: f64 = 54.;
const PAGE: NSRect = NSRect::new(NSPoint::ZERO, NSSize::new(612., 792.));

struct Printing {
    title: String,
    window: Retained<NSWindow>,
    has_started: Cell<bool>,
    done: Cell<Option<oneshot::Sender<Result<(), String>>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlyphPrintDelegate"]
    #[ivars = Printing]
    struct PrintDelegate;

    unsafe impl NSObjectProtocol for PrintDelegate {}

    unsafe impl WKNavigationDelegate for PrintDelegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(
            &self,
            _: &WKWebView,
            _: &WKNavigationAction,
            decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            decide.call((if self.ivars().has_started.replace(true) {
                WKNavigationActionPolicy::Cancel
            } else {
                WKNavigationActionPolicy::Allow
            },));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn loaded(&self, web: &WKWebView, _: Option<&WKNavigation>) {
            self.show_panel(web);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn failed(&self, _: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            self.finish(Err(error.localizedDescription().to_string()));
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn refused(&self, _: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            self.finish(Err(error.localizedDescription().to_string()));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn stopped(&self, _: &WKWebView) {
            self.finish(Err("the page to print stopped".to_owned()));
        }
    }

    impl PrintDelegate {
        #[unsafe(method(printOperationDidRun:success:contextInfo:))]
        fn ran(&self, _: &NSPrintOperation, _: Bool, _: *mut c_void) {
            self.finish(Ok(()));
        }
    }
);

impl PrintDelegate {
    fn finish(&self, result: Result<(), String>) {
        let Some(done) = self.ivars().done.take() else {
            return;
        };
        if done.send(result).is_err() {
            tracing::debug!("the window closed before its note was printed");
        }
    }

    fn show_panel(&self, web: &WKWebView) {
        let info = NSPrintInfo::sharedPrintInfo().copy();
        info.setTopMargin(MARGIN);
        info.setBottomMargin(MARGIN);
        info.setLeftMargin(MARGIN);
        info.setRightMargin(MARGIN);
        info.setHorizontallyCentered(false);
        info.setVerticallyCentered(false);
        let operation = unsafe { web.printOperationWithPrintInfo(&info) };
        operation.setJobTitle(Some(&NSString::from_str(&self.ivars().title)));
        operation.setShowsPrintPanel(true);
        operation.setShowsProgressPanel(true);
        operation.setCanSpawnSeparateThread(true);
        if let Some(view) = operation.view() {
            view.setFrame(PAGE);
        }
        unsafe {
            operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                &self.ivars().window,
                Some(self),
                Some(sel!(printOperationDidRun:success:contextInfo:)),
                ptr::null_mut(),
            );
        }
    }
}

fn native_window(window: &Window) -> Result<Retained<NSWindow>, String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("the window is not a Mac window".to_owned());
    };
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
        .ok_or_else(|| "the window is closed".to_owned())
}

pub struct PrintJob {
    web: Retained<WKWebView>,
    _delegate: Retained<PrintDelegate>,
    done: oneshot::Receiver<Result<(), String>>,
}

impl PrintJob {
    pub fn start(title: &str, html: &str, window: &Window) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("web views need the main thread")?;
        let (sender, done) = oneshot::channel();
        let delegate = PrintDelegate::alloc(main).set_ivars(Printing {
            title: title.to_owned(),
            window: native_window(window)?,
            has_started: Cell::new(false),
            done: Cell::new(Some(sender)),
        });
        let delegate: Retained<PrintDelegate> = unsafe { msg_send![super(delegate), init] };
        let web = unsafe {
            let configuration = WKWebViewConfiguration::new(main);
            configuration.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(main));
            configuration
                .defaultWebpagePreferences()
                .setAllowsContentJavaScript(false);
            let web = WKWebView::initWithFrame_configuration(
                WKWebView::alloc(main),
                PAGE,
                &configuration,
            );
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            web.loadHTMLString_baseURL(&NSString::from_str(html), None);
            web
        };
        Ok(Self {
            web,
            _delegate: delegate,
            done,
        })
    }

    pub async fn finished(mut self) -> Result<(), String> {
        (&mut self.done).await.map_err(|error| error.to_string())?
    }
}

impl Drop for PrintJob {
    fn drop(&mut self) {
        unsafe {
            self.web.stopLoading();
            self.web.setNavigationDelegate(None);
        }
    }
}
