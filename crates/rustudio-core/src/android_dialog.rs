//! Android file dialog facade backed by the system Storage Access Framework.
//!
//! Opened documents are copied into the app cache so existing Rustudio file
//! loaders can keep using ordinary paths. Exports are staged privately and
//! copied to Downloads after Rustudio finishes writing them.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct FileHandle {
    path: PathBuf,
}

impl FileHandle {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file_name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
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
    pub fn new() -> Self { Self::default() }

    pub fn set_title(mut self, title: impl AsRef<str>) -> Self {
        self.title = title.as_ref().to_owned();
        self
    }

    pub fn set_file_name(mut self, name: impl AsRef<str>) -> Self {
        self.file_name = name.as_ref().to_owned();
        self
    }

    pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self { self }

    pub fn add_filter(mut self, _name: impl AsRef<str>, extensions: &[impl AsRef<str>]) -> Self {
        for ext in extensions {
            let ext = ext.as_ref().trim_start_matches('.').to_owned();
            if !ext.is_empty() && ext != "*" && !self.extensions.contains(&ext) {
                self.extensions.push(ext);
            }
        }
        self
    }

    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async move { request_file(&self.title, &self.file_name, &self.extensions) }
    }

    /// Android's document picker returns one selection through this facade.
    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send {
        async move { request_file(&self.title, &self.file_name, &self.extensions).map(|file| vec![file]) }
    }

    /// SAF directory URIs are not filesystem paths; folder-based project sync
    /// stays unavailable until its consumers can operate on document URIs.
    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async { None }
    }

    /// Save into the app's private staging area, then export the completed file
    /// to Downloads. This keeps Rustudio's path-based exporters intact.
    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> + Send {
        async move {
            let requested = Path::new(&self.file_name).file_name().map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty()).unwrap_or_else(|| "rustudio-export".to_owned());
            let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
            let dir = crate::paths::data().join("exports");
            if std::fs::create_dir_all(&dir).is_err() { return None; }
            let path = dir.join(format!("{id}-{requested}"));
            export_to_downloads_when_ready(path.clone(), requested);
            Some(FileHandle { path })
        }
    }
}

fn request_file(title: &str, file_name: &str, extensions: &[String]) -> Option<FileHandle> {
    let (tx, rx) = mpsc::channel();
    let mut dialog = robius_file_picker::FileDialog::new().set_title(title);
    if !file_name.is_empty() { dialog = dialog.set_file_name(file_name); }
    if !extensions.is_empty() { dialog = dialog.add_filter("Files", extensions); }
    if dialog.pick_file(move |result| {
        let picked = result.ok().flatten().and_then(|picked| {
            let local = picked.into_local_file().ok()?;
            let name = local.display_name().filter(|n| !n.is_empty()).unwrap_or("selected-file");
            let name = Path::new(name).file_name()?.to_string_lossy();
            let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
            let target = std::env::temp_dir().join(format!("xenora-picked-{id}-{name}"));
            std::fs::copy(local.path(), &target).ok()?;
            Some(FileHandle { path: target })
        });
        let _ = tx.send(picked);
    }).is_err() {
        return None;
    }
    rx.recv().ok().flatten()
}

fn export_to_downloads_when_ready(path: PathBuf, name: String) {
    let _ = std::thread::Builder::new().name("xenora-download-export".into()).spawn(move || {
        let mut previous: Option<(u64, Option<SystemTime>)> = None;
        let mut stable = 0u8;
        for _ in 0..240 {
            if let Ok(meta) = std::fs::metadata(&path) {
                let current = (meta.len(), meta.modified().ok());
                if Some(current.clone()) == previous { stable = stable.saturating_add(1); } else { stable = 0; }
                previous = Some(current);
                if stable >= 2 {
                    let result = robius_file_picker::FileDialog::new()
                        .set_file_name(name)
                        .save_to_downloads(&path, |result| {
                            if let Err(error) = result { log::warn!("Could not export file to Downloads: {error}"); }
                        });
                    if let Err(error) = result { log::warn!("Could not start Downloads export: {error}"); }
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        log::warn!("Timed out waiting for Rustudio to finish writing {}", path.display());
    });
}

#[derive(Clone, Debug, Default)]
pub struct FileDialog(AsyncFileDialog);

impl FileDialog {
    pub fn new() -> Self { Self::default() }
    pub fn set_title(mut self, title: impl AsRef<str>) -> Self { self.0 = self.0.set_title(title); self }
    pub fn add_filter(mut self, name: impl AsRef<str>, extensions: &[impl AsRef<str>]) -> Self { self.0 = self.0.add_filter(name, extensions); self }
    pub fn set_directory<P: AsRef<Path>>(mut self, path: P) -> Self { self.0 = self.0.set_directory(path); self }
    pub fn pick_file(self) -> Option<PathBuf> {
        request_file(&self.0.title, &self.0.file_name, &self.0.extensions).map(|file| file.path)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MessageLevel { Info, Warning, Error }
#[derive(Clone, Copy, Debug)]
pub enum MessageButtons { Ok, OkCancel, YesNo, YesNoCancel }

#[derive(Clone, Debug, Default)]
pub struct MessageDialog { title: String, description: String }

impl MessageDialog {
    pub fn new() -> Self { Self::default() }
    pub fn set_level(self, _level: MessageLevel) -> Self { self }
    pub fn set_title(mut self, title: impl AsRef<str>) -> Self { self.title = title.as_ref().to_owned(); self }
    pub fn set_description(mut self, description: impl AsRef<str>) -> Self { self.description = description.as_ref().to_owned(); self }
    pub fn set_buttons(self, _buttons: MessageButtons) -> Self { self }
    pub fn show(self) { log::error!("{}: {}", self.title, self.description); }
}
