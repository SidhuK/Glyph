use block2::RcBlock;
use objc2::runtime::{AnyObject, Bool};
use objc2::{msg_send, Message};
use objc2_foundation::{NSDate, NSSet, NSString, NSURLCache};
use objc2_web_kit::{WKWebView, WKWebsiteDataTypeMemoryCache};

extern "C" {
    fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
}

pub fn configure_shared_url_cache() {
    let cache = NSURLCache::sharedURLCache();
    cache.setMemoryCapacity(0);
    cache.setDiskCapacity(0);
    cache.removeAllCachedResponses();
}

pub fn release_process_memory() {
    crate::index::db::release_sqlite_memory();
    unsafe {
        let _ = malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

pub fn configure_webview(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|webview| unsafe {
        let wk_webview: &WKWebView = &*webview.inner().cast();
        let config = wk_webview.configuration();
        let prefs = config.preferences();
        let responds_uses_page_cache: Bool =
            msg_send![&*prefs, respondsToSelector: objc2::sel!(_setUsesPageCache:)];
        if responds_uses_page_cache.as_bool() {
            let _: () = msg_send![&*prefs, _setUsesPageCache: Bool::NO];
        }
        let responds_vis_suppression: Bool = msg_send![
            &*prefs,
            respondsToSelector: objc2::sel!(_setPageVisibilityBasedProcessSuppressionEnabled:)
        ];
        if responds_vis_suppression.as_bool() {
            let _: () =
                msg_send![&*prefs, _setPageVisibilityBasedProcessSuppressionEnabled: Bool::YES];
        }
    });
}

pub fn trim_webview_memory(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|webview| unsafe {
        let wk_webview: &WKWebView = &*webview.inner().cast();

        let responds_bf: Bool =
            msg_send![wk_webview, respondsToSelector: objc2::sel!(_clearBackForwardCache)];
        if responds_bf.as_bool() {
            let _: () = msg_send![wk_webview, _clearBackForwardCache];
        }

        let config = wk_webview.configuration();
        let pool: *mut AnyObject = msg_send![&*config, processPool];
        if !pool.is_null() {
            let responds_pool: Bool =
                msg_send![pool, respondsToSelector: objc2::sel!(_clearWebProcessCache)];
            if responds_pool.as_bool() {
                let _: () = msg_send![pool, _clearWebProcessCache];
            }
            let responds_gc: Bool = msg_send![
                pool,
                respondsToSelector: objc2::sel!(_garbageCollectJavaScriptObjectsForTesting)
            ];
            if responds_gc.as_bool() {
                let _: () = msg_send![pool, _garbageCollectJavaScriptObjectsForTesting];
            }
        }

        let data_store = config.websiteDataStore();
        let types: objc2::rc::Retained<NSSet<NSString>> =
            NSSet::setWithObject(WKWebsiteDataTypeMemoryCache);
        let since = NSDate::distantPast();
        let completion = RcBlock::new(|| {});
        data_store.removeDataOfTypes_modifiedSince_completionHandler(
            &types,
            &since,
            &completion,
        );

        let responds_imminent: Bool = msg_send![
            wk_webview,
            respondsToSelector: objc2::sel!(_processWillSuspendImminentlyForTesting)
        ];
        let responds_will_suspend: Bool = msg_send![
            wk_webview,
            respondsToSelector: objc2::sel!(_processWillSuspendForTesting:)
        ];
        let responds_did_resume: Bool = msg_send![
            wk_webview,
            respondsToSelector: objc2::sel!(_processDidResumeForTesting)
        ];
        if responds_will_suspend.as_bool() && responds_did_resume.as_bool() {
            if responds_imminent.as_bool() {
                let _: () = msg_send![wk_webview, _processWillSuspendImminentlyForTesting];
            }
            let retained_view = wk_webview.retain();
            let resume_block = RcBlock::new(move || {
                let _: () = msg_send![&*retained_view, _processDidResumeForTesting];
            });
            let _: () = msg_send![wk_webview, _processWillSuspendForTesting: &*resume_block];
        }
    });
    release_process_memory();
}
