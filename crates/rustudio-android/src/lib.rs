//! Native Android entry point. The editor and renderer remain the upstream
//! Rust implementation; Android starts it through winit's NativeActivity.

#![cfg(target_os = "android")]

use std::ffi::CString;
use std::io::Read;

#[global_allocator]
static ALLOC: rustudio_core::profiler::alloc::CountingAlloc =
    rustudio_core::profiler::alloc::CountingAlloc;

fn prepare_app_data(app: &android_activity::AndroidApp) {
    let Some(home) = app.internal_data_path() else {
        log::error!("Android did not provide a private app data directory");
        return;
    };
    // Rustudio's existing XDG path layout now stays inside the app sandbox.
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
    std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
    std::env::set_var("XDG_STATE_HOME", home.join(".local/state"));
    std::env::set_var("XDG_CACHE_HOME", home.join(".cache"));

    // `api-dump.json` is an APK asset. Copy it once to the private resources
    // path that rustudio-core::paths::resource checks on Android.
    let resource_dir = rustudio_core::paths::data().join("rustudio-resources");
    let target = resource_dir.join("api-dump.json");
    if target.is_file() {
        return;
    }
    let Ok(asset_name) = CString::new("resources/api-dump.json") else { return };
    let asset_manager = app.asset_manager();
    let Some(mut asset) = asset_manager.open(&asset_name) else {
        log::error!("Missing APK asset resources/api-dump.json");
        return;
    };
    let mut bytes = Vec::new();
    if let Err(error) = asset.read_to_end(&mut bytes) {
        log::error!("Could not read api-dump.json from APK: {error}");
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&resource_dir).and_then(|()| std::fs::write(&target, bytes)) {
        log::error!("Could not install api-dump.json into {}: {error}", resource_dir.display());
    }
}

#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    rustudio::android_bridge::install_android_app(app.clone());
    rustudio_core::profiler::alloc::CountingAlloc::mark_installed();
    rustudio_core::profiler::set_build(option_env!("RUSTUDIO_GIT_SHA").unwrap_or(""));
    prepare_app_data(&app);
    if let Err(error) = rustudio::run() {
        log::error!("Rustudio Android startup or event loop failed: {error}");
    }
}
