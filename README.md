# Folio Rust (Pure Rust Android GUI)

A clean pure-Rust Android GUI rebuild of Folio using `eframe`/`egui` + `glow` on Android `NativeActivity` (no Java, no Kotlin, no AndroidX, no XML layouts). Entire UI is immediate-mode Rust rendered with OpenGL ES; `libmain.so` is the whole app.

## Current Rust MVP
- Notes list with glass cards, borders, tint dots, pinned border, search
- Editor: title/body, auto-save JSON atomically to app internal storage, word/char count, pin, trash, Note/Code/List kind toggle, 7 tint dots
- Templates bottom sheet (Blank, Checklist, Code snippet, Bug report, Meeting notes, Daily log)
- Recycle Bin with restore / delete forever
- 12 glass themes (Amber, Aurora, Ocean, Emerald, Rose, Sunset, Cyber, Terminal, Nord, Tokyo, Sakura, Mono)
- Ambient animated glowing background, gradient accent buttons, glass borders

Not yet ported from the Java app: Agent/API key vault, WebView browser, OTA updater, archive/duplicate/undo history, site previews. This is a separate pure-Rust GUI codebase.

## Build
Requires Rust (stable + `aarch64-linux-android` target), Android NDK 26.3.11579264, SDK build-tools 34, platform android-34:
```sh
./bin/build
```
Output: `dist/folio-rust-0.1.0.apk` (~1.7 MB, arm64-v8a, `dev.folio.notes.rs`, minSdk 24).

## Why ~1.7 MB (vs ~177 KB Java)?
It bundles the Rust/egui/glow runtime + default fonts in a single 3.2 MB native `.so` (compressed in APK), with zero JVM bytecode and zero AndroidX. 
