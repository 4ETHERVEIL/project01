//! Platform bridge for touch/mobile browsers (`wasm32`) and native preview.
//!
//! Provides safe-area insets (`env(safe-area-inset-*)`), web haptics
//! (`navigator.vibrate`), clipboard/share helpers, `localStorage` persistence
//! for custom `MobileLayoutConfig`s, and automatic mobile-browser detection.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;

#[cfg(target_os = "android")]
static ANDROID_APP: std::sync::OnceLock<Mutex<Option<android_activity::AndroidApp>>> =
    std::sync::OnceLock::new();

/// Installs the current NativeActivity handle before the editor starts.
#[cfg(target_os = "android")]
pub fn install_android_app(app: android_activity::AndroidApp) {
    *ANDROID_APP.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(app);
}

#[cfg(target_os = "android")]
pub fn android_app() -> Option<android_activity::AndroidApp> {
    ANDROID_APP.get()?.lock().ok()?.clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HapticKind {
    Tick = 0,
    Click = 1,
    Heavy = 2,
    Double = 3,
}

static HAPTICS_ENABLED: AtomicBool = AtomicBool::new(true);
static ORIENTATION_MODE: AtomicU8 = AtomicU8::new(0);
static LAST_CLIPBOARD: Mutex<String> = Mutex::new(String::new());

/// Returns `[left, top, right, bottom]` safe-area insets in logical egui points
/// for the Mobile Editor HUD (with the non-notch landscape edge trimmed so
/// docked drawers sit flush).
pub fn safe_insets_dp(_ppp: f32) -> [f32; 4] {
    #[cfg(target_os = "ios")]
    {
        return rustudio_core::ios_ffi::safe_insets_dp();
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(insets) = read_js_insets("__rswSafeInsets") {
            return insets;
        }
    }
    #[cfg(target_os = "android")]
    {
        if let Some(app) = android_app() {
            if let Some(window) = app.native_window() {
                let rect = app.content_rect();
                let scale = _ppp.max(0.01);
                let width = window.width();
                let height = window.height();
                return [
                    (rect.left.max(0) as f32 / scale).max(0.0),
                    (rect.top.max(0) as f32 / scale).max(0.0),
                    ((width - rect.right).max(0) as f32 / scale).max(0.0),
                    ((height - rect.bottom).max(0) as f32 / scale).max(0.0),
                ];
            }
        }
    }
    #[cfg(not(target_os = "ios"))]
    [0.0; 4]
}

/// Returns `[left, top, right, bottom]` safe-area insets for Roblox Play mode
/// (symmetrical horizontal notch insets and `bottom = 0` on iOS landscape,
/// matching Roblox's native iOS client and Studio's Device Simulator).
pub fn play_safe_insets_dp(ppp: f32) -> [f32; 4] {
    #[cfg(target_os = "ios")]
    {
        let [l, t, r, b] = rustudio_core::ios_ffi::safe_insets_dp();
        let horiz = l.max(r);
        return if horiz > 0.0 { [horiz, t, horiz, 0.0] } else { [l, t, r, b] };
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(insets) = read_js_insets("__rswPlaySafeInsets") {
            return insets;
        }
    }
    #[cfg(not(target_os = "ios"))]
    safe_insets_dp(ppp)
}

#[cfg(target_arch = "wasm32")]
fn read_js_insets(fn_name: &str) -> Option<[f32; 4]> {
    let win = web_sys::window()?;
    let fn_val = js_sys::Reflect::get(&win, &fn_name.into()).ok()?;
    let func = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val).ok()?;
    let arr_val = func.call0(&wasm_bindgen::JsValue::NULL).ok()?;
    let arr = js_sys::Array::from(&arr_val);
    if arr.length() < 4 {
        return None;
    }
    let l = arr.get(0).as_f64().unwrap_or(0.0).max(0.0) as f32;
    let t = arr.get(1).as_f64().unwrap_or(0.0).max(0.0) as f32;
    let r = arr.get(2).as_f64().unwrap_or(0.0).max(0.0) as f32;
    let b = arr.get(3).as_f64().unwrap_or(0.0).max(0.0) as f32;
    Some([l, t, r, b])
}

pub fn ime_height_dp(_ppp: f32) -> f32 {
    #[cfg(target_os = "ios")]
    {
        return rustudio_core::ios_ffi::ime_height_dp();
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswImeHeight".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    if let Ok(v) = func.call0(&wasm_bindgen::JsValue::NULL) {
                        return v.as_f64().unwrap_or(0.0).max(0.0) as f32;
                    }
                }
            }
        }
    }
    #[cfg(target_os = "android")]
    {
        if let Some(app) = android_app() {
            if let Some(window) = app.native_window() {
                let covered = window.height() - app.content_rect().bottom;
                return (covered.max(0) as f32 / _ppp.max(0.01)).max(0.0);
            }
        }
    }
    #[cfg(not(target_os = "ios"))]
    0.0
}

pub fn is_ime_visible() -> bool {
    ime_height_dp(1.0) > 40.0
}

/// Returns `true` once when the browser's hidden text input lost focus
/// externally (e.g. user tapped iOS Safari's keyboard Done `✓` button).
pub fn take_input_blurred() -> bool {
    #[cfg(target_os = "ios")]
    {
        return rustudio_core::ios_ffi::take_input_blurred();
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswTakeInputBlurred".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    if let Ok(v) = func.call0(&wasm_bindgen::JsValue::NULL) {
                        return v.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "ios"))]
    false
}

pub fn sync_keyboard(_wants_keyboard: bool) -> bool {
    false
}

pub fn keep_keyboard_alive() {}
pub fn show_keyboard_now() {
    #[cfg(target_os = "ios")]
    rustudio_core::ios_ffi::show_keyboard();
    #[cfg(target_os = "android")]
    if let Some(app) = android_app() {
        app.set_ime_editor_info(android_input_type(), android_activity::input::TextInputAction::None,
            android_activity::input::ImeOptions::IME_FLAG_NO_FULLSCREEN);
        app.show_soft_input(true);
    }
}

#[cfg(target_os = "android")]
fn android_input_type() -> android_activity::input::InputType {
    use android_activity::input::InputType;
    let mut input_type = InputType::TYPE_CLASS_TEXT | InputType::TYPE_TEXT_FLAG_MULTI_LINE;
    if rustudio_core::rustudio_settings::mobile_autocorrect() {
        input_type |= InputType::TYPE_TEXT_FLAG_AUTO_CORRECT;
    }
    input_type
}
pub fn hide_keyboard_now() {
    #[cfg(target_os = "ios")]
    rustudio_core::ios_ffi::hide_keyboard();
    #[cfg(target_os = "android")]
    if let Some(app) = android_app() {
        app.hide_soft_input(false);
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Some(doc) = win.document() {
                if let Some(el) = doc.active_element() {
                    let tag = el.tag_name();
                    let is_text_input = tag.eq_ignore_ascii_case("INPUT")
                        || tag.eq_ignore_ascii_case("TEXTAREA")
                        || wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&el)
                            .is_some_and(|h| h.is_content_editable());
                    if is_text_input {
                        if let Ok(html) = wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(el) {
                            let _ = html.blur();
                        }
                    }
                }
            }
        }
    }
}
pub fn push_ime_text(_text: String) {}

pub fn set_orientation(mode: u8) {
    let clamped = mode.min(2);
    ORIENTATION_MODE.store(clamped, Ordering::Relaxed);
    #[cfg(target_os = "ios")]
    rustudio_core::ios_ffi::set_orientation(clamped);
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswSetOrientation".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    let _ = func.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::from(clamped as u32));
                }
            }
        }
    }
}

pub fn set_autocorrect(enabled: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswSetAutocorrect".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    let _ = func.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::from(enabled));
                }
            }
        }
    }
    #[cfg(target_os = "android")]
    if let Some(app) = android_app() {
        use android_activity::input::{ImeOptions, TextInputAction, InputType};
        let mut input_type = InputType::TYPE_CLASS_TEXT | InputType::TYPE_TEXT_FLAG_MULTI_LINE;
        if enabled {
            input_type |= InputType::TYPE_TEXT_FLAG_AUTO_CORRECT;
        }
        app.set_ime_editor_info(input_type, TextInputAction::None, ImeOptions::IME_FLAG_NO_FULLSCREEN);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = enabled;
}

pub fn orientation_mode() -> u8 {
    ORIENTATION_MODE.load(Ordering::Relaxed)
}

pub fn orientation_label(mode: u8) -> &'static str {
    match mode {
        1 => "Landscape",
        2 => "Portrait",
        _ => "Auto",
    }
}

pub fn set_haptics_enabled(enabled: bool) {
    HAPTICS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn haptics_enabled() -> bool {
    HAPTICS_ENABLED.load(Ordering::Relaxed)
}

pub fn haptic(kind: HapticKind) {
    if !HAPTICS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    #[cfg(target_os = "ios")]
    {
        rustudio_core::ios_ffi::haptic(kind as u8);
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswHaptic".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    let _ = func.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::from(kind as u32));
                }
            }
        }
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios")))]
    let _ = kind;
}

pub fn clipboard_set(text: &str) {
    if let Ok(mut g) = LAST_CLIPBOARD.lock() {
        *g = text.to_string();
    }
    #[cfg(target_os = "ios")]
    rustudio_core::ios_ffi::clipboard_set(text);
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswCopyText".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    let _ = func.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::from_str(text));
                }
            }
        }
    }
}

pub fn clipboard_get() -> Option<String> {
    #[cfg(target_os = "ios")]
    if let Some(s) = rustudio_core::ios_ffi::clipboard_get() {
        if let Ok(mut g) = LAST_CLIPBOARD.lock() {
            *g = s.clone();
        }
        return Some(s);
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswPromptPaste".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    if let Ok(v) = func.call0(&wasm_bindgen::JsValue::NULL) {
                        if let Some(s) = v.as_string() {
                            if !s.trim().is_empty() {
                                return Some(s);
                            }
                        }
                    }
                }
            }
        }
    }
    LAST_CLIPBOARD.lock().ok().filter(|s| !s.is_empty()).map(|s| s.clone())
}

pub fn share_text(title: &str, text: &str) -> bool {
    clipboard_set(text);
    #[cfg(target_os = "ios")]
    {
        return rustudio_core::ios_ffi::share_text(title, text);
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswShareText".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    if let Ok(v) = func.call2(
                        &wasm_bindgen::JsValue::NULL,
                        &wasm_bindgen::JsValue::from_str(title),
                        &wasm_bindgen::JsValue::from_str(text),
                    ) {
                        return v.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios")))]
    let _ = (title, text);
    #[cfg(not(target_os = "ios"))]
    false
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "ios")]
    rustudio_core::ios_ffi::open_url(url);
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            let _ = win.open_with_url_and_target(url, "_blank");
        }
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios")))]
    {
        let _ = url;
    }
}

/// Persists the customizable Mobile UI layout in `localStorage` on web, or disk on native.
pub fn save_mobile_layout(layout: &rustudio_core::mobile_layout::MobileLayoutConfig) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Ok(json) = layout.to_json_pretty() {
            if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                let _ = storage.set_item("rustudio_mobile_layout_v1", &json);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        layout.save_to_disk();
    }
}

/// Loads the saved customizable Mobile UI layout from `localStorage` on web, or disk on native.
pub fn load_mobile_layout() -> rustudio_core::mobile_layout::MobileLayoutConfig {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            if let Ok(Some(raw)) = storage.get_item("rustudio_mobile_layout_v1") {
                let saved_version = serde_json::from_str::<serde_json::Value>(&raw)
                    .ok()
                    .and_then(|v| v.get("version")?.as_u64())
                    .unwrap_or(1) as u32;
                if let Ok(mut prev) = rustudio_core::mobile_layout::MobileLayoutConfig::decode_import(&raw) {
                    if prev.layout.migrate_saved(saved_version) {
                        save_mobile_layout(&prev.layout);
                    }
                    return prev.layout;
                }
            }
        }
        return rustudio_core::mobile_layout::MobileLayoutConfig::default_ergonomic();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        rustudio_core::mobile_layout::MobileLayoutConfig::load_or_default()
    }
}

/// Detects whether the current browser is a touch phone/tablet (e.g. iPhone/iPad
/// Safari) or explicitly requested `?mobile=1` in the URL query string.
pub fn detect_mobile_browser() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            if let Ok(search) = win.location().search() {
                for p in search.trim_start_matches('?').split('&') {
                    if p == "mobile=1" || p == "mobile=true" {
                        return true;
                    }
                    if p == "mobile=0" || p == "mobile=false" {
                        return false;
                    }
                }
            }
            if let Ok(fn_val) = js_sys::Reflect::get(&win, &"__rswIsMobile".into()) {
                if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(fn_val) {
                    if let Ok(v) = func.call0(&wasm_bindgen::JsValue::NULL) {
                        return v.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
    false
}
