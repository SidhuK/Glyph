use std::path::PathBuf;

use gpui::{App, SharedString, Task};

pub const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "tif", "tiff",
];
pub const MARKDOWN: &[&str] = &["md", "markdown"];
pub const JSON: &[&str] = &["json"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Files(&'static [&'static str]),
    Folder,
}

#[derive(Clone, Debug)]
pub struct FilePicker {
    pub prompt: Option<SharedString>,
    pub pick: Pick,
    pub folder: Option<PathBuf>,
    pub multiple: bool,
}

#[cfg(not(target_os = "macos"))]
impl FilePicker {
    pub fn open(self, cx: &mut App) -> Task<Result<Vec<PathBuf>, String>> {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: self.pick != Pick::Folder,
            directories: self.pick == Pick::Folder,
            multiple: self.multiple,
            prompt: self.prompt,
        });
        cx.spawn(async move |_| match chosen.await {
            Ok(Ok(paths)) => Ok(paths.unwrap_or_default()),
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => Ok(Vec::new()),
        })
    }
}

#[cfg(target_os = "macos")]
impl FilePicker {
    pub fn open(self, cx: &mut App) -> Task<Result<Vec<PathBuf>, String>> {
        cx.spawn(async move |_| {
            let chosen = appkit::choose(&self)?;
            Ok(chosen.await.unwrap_or_default())
        })
    }
}

#[cfg(target_os = "macos")]
mod appkit {
    use std::{cell::Cell, path::PathBuf};

    use block2::RcBlock;
    use futures::channel::oneshot;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{NSArray, NSString, NSURL};

    use super::{FilePicker, Pick};

    const NOT_ON_MAIN_THREAD: &str = "file panels open on the main thread only";

    pub fn choose(picker: &FilePicker) -> Result<oneshot::Receiver<Vec<PathBuf>>, String> {
        let thread = MainThreadMarker::new().ok_or(NOT_ON_MAIN_THREAD)?;
        let panel = NSOpenPanel::openPanel(thread);
        panel.setCanChooseFiles(picker.pick != Pick::Folder);
        panel.setCanChooseDirectories(picker.pick == Pick::Folder);
        panel.setCanCreateDirectories(picker.pick == Pick::Folder);
        panel.setAllowsMultipleSelection(picker.multiple);
        if let Some(prompt) = &picker.prompt {
            panel.setMessage(Some(&NSString::from_str(prompt)));
        }
        if let Some(folder) = &picker.folder {
            let folder = NSString::from_str(&folder.to_string_lossy());
            panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&folder)));
        }
        if let Pick::Files(extensions) = picker.pick {
            let kinds: Vec<_> = extensions
                .iter()
                .map(|kind| NSString::from_str(kind))
                .collect();
            let kinds = NSArray::from_retained_slice(&kinds);
            let _: () = unsafe { msg_send![&*panel, setAllowedFileTypes: &*kinds] };
        }
        let (answer, chosen) = oneshot::channel();
        let answer = Cell::new(Some(answer));
        let shown = panel.clone();
        let finished = RcBlock::new(move |response: NSModalResponse| {
            let picked = if response == NSModalResponseOK {
                let chosen = shown.URLs();
                let paths = chosen.iter().filter_map(|url| url.path());
                paths.map(|path| PathBuf::from(path.to_string())).collect()
            } else {
                Vec::new()
            };
            if let Some(answer) = answer.take() {
                answer.send(picked).ok();
            }
        });
        panel.beginWithCompletionHandler(&finished);
        Ok(chosen)
    }
}
