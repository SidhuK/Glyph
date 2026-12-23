#[cfg(target_os = "macos")]
pub fn show_app_icon(picture: Option<&[u8]>, badge: Option<&str>) -> Result<(), String> {
    use objc2::{
        MainThreadMarker, class, msg_send,
        rc::{Allocated, Retained},
        runtime::AnyObject,
    };
    use objc2_foundation::{NSData, NSString};

    MainThreadMarker::new().ok_or("the app icon can only change on the main thread")?;
    let image = picture
        .map(|picture| {
            let data = NSData::with_bytes(picture);
            let image: Option<Retained<AnyObject>> = unsafe {
                let image: Allocated<AnyObject> = msg_send![class!(NSImage), alloc];
                msg_send![image, initWithData: &*data]
            };
            image.ok_or("the app icon could not be read")
        })
        .transpose()?;
    let badge = badge.map(NSString::from_str);
    unsafe {
        let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![&*app, setApplicationIconImage: image.as_deref()];
        let tile: Retained<AnyObject> = msg_send![&*app, dockTile];
        let _: () = msg_send![&*tile, setBadgeLabel: badge.as_deref()];
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn show_app_icon(_picture: Option<&[u8]>, _badge: Option<&str>) -> Result<(), String> {
    Ok(())
}
