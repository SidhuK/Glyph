mod delegate;
mod serving;

use std::{ptr::NonNull, rc::Rc};

use gpui::{AnyElement, App, FocusHandle, Focusable as _, IntoElement as _, NativeView, Window};
use objc2::{
    AllocAnyThread as _, MainThreadMarker, MainThreadOnly as _, rc::Retained,
    runtime::ProtocolObject,
};
use objc2_foundation::{NSRect, NSString, NSURL, NSURLRequest};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration, WKWebsiteDataStore};

use self::{delegate::PageDelegate, serving::PageServer};
use super::{Surface, SurfaceEvents};
use crate::{canvas::editor::messages::HostMessage, commands::RunCommand, theme::ActiveTheme as _};

const SCHEME: &str = "glyph-canvas";
const PAGE: &str = "glyph-canvas://page/index.html";
const HANDLER: &str = "glyph";

pub struct WebSurface {
    native: NativeView,
    web: Retained<WKWebView>,
    _delegate: Retained<PageDelegate>,
}

impl WebSurface {
    pub fn open(
        events: SurfaceEvents,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Rc<dyn Surface>, String> {
        let main = MainThreadMarker::new().ok_or("web views need the main thread")?;
        let delegate = PageDelegate::new(events, main);
        let server = PageServer::new(main);
        let web = unsafe {
            let configuration = WKWebViewConfiguration::new(main);
            configuration.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(main));
            configuration.setURLSchemeHandler_forURLScheme(
                Some(ProtocolObject::from_ref(&*server)),
                &NSString::from_str(SCHEME),
            );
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
            web.setUIDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            web.setAllowsLinkPreview(false);
            web
        };
        let view = NonNull::from(&*web).cast();
        let native =
            unsafe { NativeView::new(view, window, cx) }.map_err(|error| error.to_string())?;
        native.reserve_action::<RunCommand>();
        native.set_background(cx.theme().colors.bg_primary, cx);
        let page = NSURL::initWithString(NSURL::alloc(), &NSString::from_str(PAGE))
            .ok_or("the canvas page has no address")?;
        unsafe { web.loadRequest(&NSURLRequest::requestWithURL(&page)) };
        Ok(Rc::new(Self {
            native,
            web,
            _delegate: delegate,
        }))
    }
}

impl Surface for WebSurface {
    fn send(&self, message: &HostMessage) {
        let message = match serde_json::to_string(message) {
            Ok(message) => message,
            Err(error) => return tracing::error!(%error, "a canvas message cannot be written"),
        };
        let script = NSString::from_str(&format!("window.glyph.receive({message})"));
        unsafe { self.web.evaluateJavaScript_completionHandler(&script, None) };
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.native.focus_handle(cx)
    }

    fn element(&self) -> AnyElement {
        self.native.clone().into_any_element()
    }
}

impl Drop for WebSurface {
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
