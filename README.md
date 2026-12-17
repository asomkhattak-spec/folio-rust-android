# Folio Rust 0.4 — Local Notes + AI Agent + Web Search

Pure-Rust Android GUI rebuild of Folio using `eframe`/`egui` + `glow` (OpenGL ES) on Android `NativeActivity`. No Java, Kotlin, AndroidX or XML layouts. **No sign-in / no cloud account — everything is a local account on device.**

## UI
Designed after the reference Keep-style screenshots:
- Light `#F0F3F8` canvas, white rounded search pill, local avatar "L"
- 2-column pastel note cards (White, Yellow, Pink, Green, Blue, Purple, Orange) with pin markers
- Empty state: “Notes you add appear here / Tap a draft to get started”
- Bottom **Take a note…** bar with quick actions
- Editor with Title / Note fields, color dots, pin, trash, Text / List / Code modes, character + word footer
- Bottom-sheet quick create menu (Text, List, Code, AI Agent, Web Search, Daily log, Bug report, Meeting notes)

## New in 0.4.0
- Vector-drawn custom icons (no emoji/tofu glyphs) across header, cards, editor toolbar and menus
- Empty home screen now matches the reference screenshot layout: title + subtitle above the purple/blue/yellow note-card illustration
- Keep-style bottom bar with checklist, drawing, Agent and More icon actions
- Editor toolbar redesign with icon+label Text / List / Code / Draw and globe/spark buttons
- Quick-create sheet with circular icon badges (Text, List, Drawing, Code, AI Agent, Web Search, Daily log, Bug report, Meeting notes)

## New in 0.3.0
- **Interactive checklists** — tap checkboxes, edit items, delete items, add items with progress footer (`2/5 done`)
- **Freehand Drawing notes** — draw with finger/stylus on a white canvas, 6 ink colors, 3 stroke widths, undo stroke, clear, rendered in note card previews
- **Archive screen** — archive/unarchive/move to trash; Duplicate note button in editor
- **Multi-turn AI Agent** — remembers conversation, quick prompt chips (Summarize note, Improve writing, Find action items, Explain code), save last reply as a note
- **List / Grid layout toggle** and **Sort by Edited / Created / Title** in More
- Checklist progress & drawing stroke counts on cards

## Local features
- Notes CRUD + autosave to app-private `folio_notes.json`
- Pin, color coding, Recycle Bin (restore / delete forever)
- Local account settings stored in `folio_settings.json` (name, provider, local API key) — no auth
- Works offline; notes stored locally only

## AI Agent
- OpenAI-compatible chat completions (OpenAI, Groq, OpenRouter, Custom base URL)
- Save provider API key / base URL / model from **Local account → AI settings**
- Chat UI with user/assistant bubbles, “Include current note as context” toggle, clear chat
- Runs requests on a background thread

## Web Search
- DuckDuckGo Lite search from inside the app
- Results with title, snippet and URL
- **Save to note** creates a note directly from any result

## Build
```sh
./bin/build    # needs Rust + aarch64-linux-android + Android NDK 26.3.11579264 + build-tools 34
```
Output: `dist/folio-rust-0.4.0.apk` (~2.3 MB, arm64-v8a, `dev.folio.notes.rs`, minSdk 24).
It bundles the Rust/egui/glow runtime, default fonts, and rustls TLS (~2.3 MB compressed) — still tiny compared to typical Play Store apps.
