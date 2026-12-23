use std::ptr;

use block2::DynBlock;
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol},
};
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_web_kit::{
    WKFrameInfo, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKOpenPanelParameters, WKScriptMessage, WKScriptMessageHandler, WKUIDelegate,
    WKUserContentController, WKWebView,
};

use super::PAGE;
use crate::canvas::editor::surface::{SurfaceEvent, SurfaceEvents};

pub struct Listening {
    events: SurfaceEvents,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlyphCanvasPageDelegate"]
    #[ivars = Listening]
    pub struct PageDelegate;

    unsafe impl NSObjectProtocol for PageDelegate {}

    unsafe impl WKScriptMessageHandler for PageDelegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn hear(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            if !unsafe { message.frameInfo().isMainFrame() } {
                return tracing::warn!("an embedded page tried to talk to the canvas");
            }
            let body = unsafe { message.body() };
            let Some(text) = body.downcast_ref::<NSString>() else {
                return tracing::error!("the canvas page sent something other than text");
            };
            match serde_json::from_str(&text.to_string()) {
                Ok(message) => self.tell(SurfaceEvent::Said(message)),
                Err(error) => tracing::error!(%error, "the canvas page sent an unknown message"),
            }
        }
    }

    unsafe impl WKNavigationDelegate for PageDelegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(
            &self,
            _: &WKWebView,
            action: &WKNavigationAction,
            decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let address = unsafe { action.request() }
                .URL()
                .and_then(|address| address.absoluteString());
            let is_page = address.is_some_and(|address| address.to_string() == PAGE);
            let is_embed = unsafe { action.targetFrame() }
                .is_some_and(|frame| !unsafe { frame.isMainFrame() });
            decide.call((if is_page || is_embed {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn stopped(&self, _: &WKWebView) {
            self.tell(SurfaceEvent::Stopped);
        }
    }

    unsafe impl WKUIDelegate for PageDelegate {
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn choose_files(
            &self,
            _: &WKWebView,
            parameters: &WKOpenPanelParameters,
            _: &WKFrameInfo,
            chosen: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            panel.setCanChooseFiles(true);
            panel.setCanChooseDirectories(false);
            panel.setAllowsMultipleSelection(unsafe { parameters.allowsMultipleSelection() });
            let chosen = chosen.copy();
            let shown = panel.clone();
            let finished = block2::RcBlock::new(move |answer| {
                if answer == NSModalResponseOK {
                    chosen.call((Retained::as_ptr(&shown.URLs()).cast_mut(),));
                } else {
                    chosen.call((ptr::null_mut(),));
                }
            });
            panel.beginWithCompletionHandler(&finished);
        }
    }
);

impl PageDelegate {
    pub fn new(events: SurfaceEvents, main: MainThreadMarker) -> Retained<Self> {
        let delegate = Self::alloc(main).set_ivars(Listening { events });
        unsafe { msg_send![super(delegate), init] }
    }

    fn tell(&self, event: SurfaceEvent) {
        if self.ivars().events.unbounded_send(event).is_err() {
            tracing::debug!("the canvas closed before its page finished");
        }
    }
}
