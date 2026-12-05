//! Minimal `rfd`-compatible dialog facade for iOS backed by `UIDocumentPickerViewController`
//! and `UIAlertController` via [`crate::ios_ffi`].
//!
//! `rfd 0.15` has no iOS backend; re-exporting this module as `rfd` under
//! `#[cfg(target_os = "ios")]` lets every existing async file picker and alert
//! call site work natively without vendoring or duplicating dialog plumbing.

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::ios_ffi;

#[derive(Clone, Debug)]
pub struct FileHandle {
    path: PathBuf,
}

impl FileHandle {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub async fn read(&self) -> Vec<u8> {
        std::fs::read(&self.path).unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default)]
pub struct AsyncFileDialog {
    title: String,
    file_name: String,
    extensions: Vec<String>,
}

impl AsyncFileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_title(mut self, title: impl AsRef<str>) -> Self {
        self.title = title.as_ref().to_string();
        self
    }

    pub fn set_file_name(mut self, file_name: impl AsRef<str>) -> Self {
        self.file_name = file_name.as_ref().to_string();
        self
    }

    pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self {
        self
    }

    pub fn add_filter(mut self, _name: impl AsRef<str>, extensions: &[impl AsRef<str>]) -> Self {
        for ext in extensions {
            let e = ext.as_ref().to_string();
            if !e.is_empty() && e != "*" && !self.extensions.contains(&e) {
                self.extensions.push(e);
            }
        }
        self
    }

    fn extensions_csv(&self) -> String {
        self.extensions.join(",")
    }

    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        let exts = self.extensions_csv();
        async move {
            ios_ffi::file_dialog(0, &self.title, &self.file_name, &exts)
                .into_iter()
                .next()
                .map(|path| FileHandle { path })
        }
    }

    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send {
        let exts = self.extensions_csv();
        async move {
            let paths = ios_ffi::file_dialog(1, &self.title, &self.file_name, &exts);
            if paths.is_empty() {
                None
            } else {
                Some(paths.into_iter().map(|path| FileHandle { path }).collect())
            }
        }
    }

    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async move {
            ios_ffi::file_dialog(2, &self.title, &self.file_name, "")
                .into_iter()
                .next()
                .map(|path| FileHandle { path })
        }
    }

    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        let exts = self.extensions_csv();
        async move {
            ios_ffi::file_dialog(3, &self.title, &self.file_name, &exts)
                .into_iter()
                .next()
                .map(|path| FileHandle { path })
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MessageLevel {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug)]
pub enum MessageButtons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
}

#[derive(Clone, Debug, Default)]
pub struct MessageDialog {
    title: String,
    description: String,
}

impl MessageDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_level(self, _level: MessageLevel) -> Self {
        self
    }

    pub fn set_title(mut self, title: impl AsRef<str>) -> Self {
        self.title = title.as_ref().to_string();
        self
    }

    pub fn set_description(mut self, desc: impl AsRef<str>) -> Self {
        self.description = desc.as_ref().to_string();
        self
    }

    pub fn set_buttons(self, _buttons: MessageButtons) -> Self {
        self
    }

    pub fn show(self) {
        ios_ffi::alert(&self.title, &self.description);
    }
}
