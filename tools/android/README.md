# XENORA STUDIO Android

This is an Android NativeActivity port of the official Rustudio source, branded
as XENORA STUDIO (Android application ID `id.xenorastudio`, version `1.0.0`). The
editor, renderer, mobile touch UI, and standalone Animation Studio continue to
run in Rust; this folder only supplies Android packaging and startup glue.

## Requirements

- Android Studio with Android SDK 35 and NDK 27 or newer
- Rust 1.95+, `aarch64-linux-android` target, and `cargo-ndk`
- Android device with OpenGL ES 3 support (the renderer can choose a supported
  backend at startup)

## Build on your machine

1. Install the Rust Android target and cargo-ndk:

   ```sh
   rustup target add aarch64-linux-android
   cargo install cargo-ndk
   ```

2. Open `tools/android` in Android Studio, let Gradle sync, then build the
   `app` configuration. Gradle invokes `cargo ndk` for `arm64-v8a`, stages the
   API dump into the APK, and packages the native Rust library.

The project intentionally targets arm64 first. Add other ABIs after their
Rust dependencies and device rendering have been checked. No APK is committed.

## Android behavior

- The Android build selects Rustudio's touch-first mobile layout automatically.
- The on-screen mobile menu exposes file, edit, play, keyboard, and panel
  actions without requiring hardware keyboard shortcuts.
- `Low Memory` and `Balanced` presets adjust 3D resolution, quality, shadows,
  grass, render distance, and frame cap together.
- Settings include render distance, game UI scale, autocorrect, and Black,
  Graphite, Ocean, and High Contrast themes.
- Animation Studio is the native Rust editor in `src/anim_editor`; it does not
  need Roblox's built-in Animation Editor plugin. It edits keys, previews the
  rig, serializes `KeyframeSequence`, and uses Rustudio's account publishing
  path when signed in.

Android performance depends on the GPU, memory, thermal limits, and the place
being opened. `Low Memory` reduces render work; no app can guarantee zero lag
on every device.

This derivative remains under GPL-3.0-only. Upstream copyright and license
notices are preserved; Android support and the mobile settings/themes are
modifications made in this port.
