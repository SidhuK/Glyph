use objc2::{
    AllocAnyThread as _, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableDictionary, NSString, NSURL, NSURLErrorDomain,
    NSURLErrorFileDoesNotExist,
};
use objc2_web_kit::{WKURLSchemeHandler, WKURLSchemeTask, WKWebView};

use crate::canvas::editor::page_files::{PageFile, page_file};

const FOUND: isize = 200;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlyphCanvasPageServer"]
    pub struct PageServer;

    unsafe impl NSObjectProtocol for PageServer {}

    unsafe impl WKURLSchemeHandler for PageServer {
        #[unsafe(method(webView:startURLSchemeTask:))]
        fn start(&self, _: &WKWebView, task: &ProtocolObject<dyn WKURLSchemeTask>) {
            let answered = unsafe { task.request() }
                .URL()
                .and_then(|address| {
                    let file = page_file(&address.path()?.to_string())?;
                    answer(task, &address, &file)
                })
                .is_some();
            if !answered {
                refuse(task);
            }
        }

        #[unsafe(method(webView:stopURLSchemeTask:))]
        fn stop(&self, _: &WKWebView, _: &ProtocolObject<dyn WKURLSchemeTask>) {}
    }
);

impl PageServer {
    pub fn new(main: MainThreadMarker) -> Retained<Self> {
        let server = Self::alloc(main).set_ivars(());
        unsafe { msg_send![super(server), init] }
    }
}

fn answer(
    task: &ProtocolObject<dyn WKURLSchemeTask>,
    address: &NSURL,
    file: &PageFile,
) -> Option<()> {
    let headers = NSMutableDictionary::<NSString, NSString>::new();
    let length = file.bytes.len().to_string();
    for (name, value) in [("Content-Type", file.kind), ("Content-Length", &length)] {
        headers.insert(&*NSString::from_str(name), &*NSString::from_str(value));
    }
    let response = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(
        NSHTTPURLResponse::alloc(),
        address,
        FOUND,
        Some(&NSString::from_str("HTTP/1.1")),
        Some(&headers),
    )?;
    unsafe {
        task.didReceiveResponse(&response);
        task.didReceiveData(&NSData::with_bytes(&file.bytes));
        task.didFinish();
    }
    Some(())
}

fn refuse(task: &ProtocolObject<dyn WKURLSchemeTask>) {
    let error = unsafe {
        NSError::errorWithDomain_code_userInfo(NSURLErrorDomain, NSURLErrorFileDoesNotExist, None)
    };
    unsafe { task.didFailWithError(&error) };
}
