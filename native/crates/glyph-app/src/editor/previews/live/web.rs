use std::ptr::NonNull;

use block2::DynBlock;
use futures::channel::mpsc::UnboundedSender;
use gpui::{App, NativeView, Window};
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSRect, NSString};
use objc2_web_kit::{
    WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate, WKScriptMessage,
    WKScriptMessageHandler, WKUserContentController, WKWebView, WKWebViewConfiguration,
    WKWebsiteDataStore,
};

use super::document::{HANDLER, Told};
use crate::commands::RunCommand;

const BLANK: &str = "about:blank";

pub struct Listening {
    told: UnboundedSender<Told>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlyphEmbedPageDelegate"]
    #[ivars = Listening]
    pub struct EmbedDelegate;

    unsafe impl NSObjectProtocol for EmbedDelegate {}

    unsafe impl WKScriptMessageHandler for EmbedDelegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn hear(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            let body = unsafe { message.body() };
            let text = body.downcast_ref::<NSString>().map(ToString::to_string);
            let told = text.and_then(|text| serde_json::from_str(&text).ok());
            if let Some(told) = told
                && self.ivars().told.unbounded_send(told).is_err()
            {
                tracing::debug!("an embedded page closed before it finished");
            }
        }
    }

    unsafe impl WKNavigationDelegate for EmbedDelegate {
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
            let stays = address.is_some_and(|address| address.to_string() == BLANK);
            decide.call((if stays {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }
    }
);

impl EmbedDelegate {
    fn new(told: UnboundedSender<Told>, main: MainThreadMarker) -> Retained<Self> {
        let delegate = Self::alloc(main).set_ivars(Listening { told });
        unsafe { msg_send![super(delegate), init] }
    }
}

pub struct WebPage {
    pub native: NativeView,
    web: Retained<WKWebView>,
    _delegate: Retained<EmbedDelegate>,
}

impl WebPage {
    pub fn open(
        told: UnboundedSender<Told>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("web views need the main thread")?;
        let delegate = EmbedDelegate::new(told, main);
        let web = unsafe {
            let configuration = WKWebViewConfiguration::new(main);
            configuration.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(main));
            configuration
                .userContentController()
                .addScriptMessageHandler_name(
                    ProtocolObject::from_ref(&*delegate),
                    &NSString::from_str(HANDLER),
                );
            let web = WKWebView::initWithFrame_configuration(
                WKWebView::alloc(main),
                NSRect::ZERO,
                &configuration,
            );
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            web.setAllowsLinkPreview(false);
            web
        };
        let view = NonNull::from(&*web).cast();
        let native =
            unsafe { NativeView::new(view, window, cx) }.map_err(|error| error.to_string())?;
        native.reserve_action::<RunCommand>();
        Ok(Self {
            native,
            web,
            _delegate: delegate,
        })
    }

    pub fn show(&self, document: &str) {
        let document = NSString::from_str(document);
        unsafe { self.web.loadHTMLString_baseURL(&document, None) };
    }
}

impl Drop for WebPage {
    fn drop(&mut self) {
        unsafe {
            self.web.stopLoading();
            self.web
                .configuration()
                .userContentController()
                .removeAllScriptMessageHandlers();
        }
    }
}
