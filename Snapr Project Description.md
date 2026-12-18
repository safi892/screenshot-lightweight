# Snapr: Project Description

Working title for a lightweight, cross-platform screenshot, annotation and screen-recording tool for Windows and Linux, written in Rust. Inspired by the feature set of macshot (macOS).

## 1. Overview

Snapr is a small, fast desktop utility that lives in the system tray. A global hotkey freezes the screen, lets the user select a region, annotate it with a handful of tools, and copy or save the result in one flow. A second hotkey records a screen region to GIF or MP4.

The project deliberately avoids Electron, webviews and heavy dependencies. The goal is a single small binary with low idle memory use.

## 2. Goals

- Capture a screen region in under a second from hotkey press.
- Annotate quickly with a minimal toolbar and keyboard shortcuts.
- Copy to clipboard or save to file in one step.
- Record a screen region to GIF and MP4.
- Ship as a small binary (target 5 to 10 MB, excluding optional ffmpeg).
- Idle memory in the tens of MB; near-zero idle CPU.
- Work on Windows 10/11 and Linux (X11 first, Wayland second).

## 3. Non-goals (version 1)

- OCR, translation, QR scanning
- Scroll capture
- Cloud uploads (S3, Drive, imgbb)
- Beautify / gradient backgrounds, image filters
- Video editor, audio recording
- macOS support (macshot already covers it)
- Auto-update system

These can be added later once the core is stable.

## 4. Target Users

Developers, designers, support staff and anyone who takes many screenshots and wants a fast, free, lightweight alternative to heavier tools.

## 5. Core Features

### 5.1 Capture

- Global hotkey (default `Ctrl+Shift+X`) captures area.
- Optional full-screen hotkey (`Ctrl+Shift+F`).
- Frozen-screen overlay: the screen image is shown in a borderless, fullscreen, always-on-top window.
- Drag to select; handles to resize or move the selection; live pixel dimensions.
- Multi-monitor support (capture the monitor under the cursor, or all monitors).
- `Esc` cancels.

### 5.2 Annotation tools

| Tool | Key | Notes |
| --- | --- | --- |
| Arrow | A | Adjustable stroke width and color |
| Line | L | Shift constrains to angles |
| Rectangle | R | Stroke or filled |
| Ellipse | O | Stroke or filled |
| Pencil | P | Freehand, optional smoothing |
| Marker / highlighter | M | Semi-transparent wide stroke |
| Text | T | Font size and color |
| Numbered marker | N | Auto-incrementing 1, 2, 3 |
| Blur / Pixelate | B | Redaction of selected region |

Common behavior: color picker with a small palette, stroke width slider, undo/redo (`Ctrl+Z`, `Ctrl+Shift+Z`), click to select an existing annotation, drag to move, `Delete` to remove.

### 5.3 Output

- Copy to clipboard (`Ctrl+C` or Enter).
- Save to file (`Ctrl+S`): PNG by default, JPEG optional, configurable folder and filename pattern.
- Optional floating thumbnail notification after capture.

### 5.4 Screen recording

- Hotkey (`Ctrl+Shift+R`) to select a region and start recording.
- GIF output (10 or 15 fps) using the `gif` crate.
- MP4 (H.264) output by piping frames to an ffmpeg sidecar process.
- Tray icon turns red while recording; click it or press the hotkey to stop.
- Configurable fps and output folder.
- Audio capture is out of scope for v1.

### 5.5 Tray and settings

- Tray menu: Capture Area, Capture Full Screen, Record Area, Settings, Quit.
- Settings window: hotkeys, save folder, default format, default color and stroke width, recording fps, start on login.
- Settings stored as TOML in the platform config directory.

## 6. Technology Stack

| Area | Choice | Reason |
| --- | --- | --- |
| Language | Rust | Small, fast, safe, cross-platform |
| UI and canvas | `eframe` / `egui` (glow backend) | Pure Rust, immediate-mode, excellent for custom drawing |
| Screen capture | `xcap` | Windows, X11 and Wayland support |
| Wayland capture | `ashpd` (xdg-desktop-portal) | Required on Wayland |
| Global hotkeys | `global-hotkey` | Windows and X11 |
| Tray icon | `tray-icon` | Cross-platform |
| Clipboard | `arboard` | Image clipboard support |
| Image I/O | `image` | PNG, JPEG, cropping |
| Rasterizing annotations | `tiny-skia` | Small, pure-Rust 2D renderer |
| GIF encoding | `gif` | Minimal dependency |
| MP4 encoding | ffmpeg sidecar | Efficient, avoids heavy bindings |
| Config | `serde`, `toml`, `directories` | Simple persistent settings |
| File dialogs | `rfd` | Native save dialogs |

Versions should be checked against crates.io when the project is created.

## 7. Architecture

The app is split into platform-independent core logic and thin platform adapters behind traits, so the egui layer stays identical on every OS.

```text
snapr/
  Cargo.toml
  src/
    main.rs              // startup, tray, hotkey event loop
    app.rs               // egui App: overlay state machine
    config.rs            // settings load/save
    capture/
      mod.rs             // trait ScreenCapturer
      xcap_backend.rs    // Windows + X11
      portal_backend.rs  // Wayland via ashpd
    hotkeys.rs           // trait HotkeyManager + global-hotkey impl
    overlay/
      selection.rs       // region select, handles, snapping
      toolbar.rs         // tool buttons, color, width
      canvas.rs          // draws shapes with egui Painter
    annotate/
      shape.rs           // enum Shape and per-shape data
      history.rs         // undo/redo stack
      render.rs          // flatten shapes onto image via tiny-skia
    output/
      clipboard.rs
      file.rs
    record/
      gif_recorder.rs
      ffmpeg_recorder.rs
    settings_ui.rs
```

### Overlay state machine

1. **Idle** (tray only, no window).
2. **Capturing**: grab screen image(s).
3. **Selecting**: show frozen image, user drags a region.
4. **Annotating**: toolbar visible, user draws shapes.
5. **Finishing**: crop, flatten annotations, copy or save.
6. Return to **Idle** and release the screen image from memory.

### Core data model

```rust
enum Shape {
    Arrow { from: Pos2, to: Pos2, style: Style },
    Line { from: Pos2, to: Pos2, style: Style },
    Rect { rect: Rect, filled: bool, style: Style },
    Ellipse { rect: Rect, filled: bool, style: Style },
    Pencil { points: Vec<Pos2>, style: Style },
    Marker { points: Vec<Pos2>, style: Style },
    Text { pos: Pos2, text: String, size: f32, color: Color32 },
    Number { pos: Pos2, n: u32, style: Style },
    Blur { rect: Rect, mode: BlurMode },
}
```

Annotations are kept as vectors so they stay editable until the final export, and both the egui canvas and the `tiny-skia` exporter render from the same list.

## 8. Platform Notes

### Windows

- Use `xcap` and `global-hotkey` directly.
- Handle high-DPI scaling: capture in physical pixels and map to egui logical points.
- Use a borderless window with the topmost flag for the overlay.

### Linux (X11)

- Same approach as Windows; verify overlay behavior on common window managers.

### Linux (Wayland)

- Direct screen grabbing and arbitrary global hotkeys are restricted.
- Capture through xdg-desktop-portal (Screenshot and ScreenCast portals) using `ashpd`.
- Global hotkeys depend on the compositor supporting the GlobalShortcuts portal; provide a fallback by letting users bind a system shortcut to `snapr --capture`.
- Add CLI flags (`--capture`, `--record`) so any desktop environment can trigger the app.

## 9. Performance and Size Targets

| Metric | Target |
| --- | --- |
| Release binary | 5 to 10 MB |
| Idle memory | Under 50 MB |
| Idle CPU | About 0% |
| Hotkey to overlay visible | Under 300 ms |
| Copy to clipboard after select | Under 200 ms |

Release profile:

```toml
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

Use `eframe` with `default-features = false` and the `glow` feature only; avoid `wgpu`.

## 10. Milestones

| Phase | Deliverable |
| --- | --- |
| 1 | Project setup, tray icon, global hotkey, full-screen capture, copy to clipboard |
| 2 | Overlay window and region selection |
| 3 | Rectangle, arrow, line, pencil tools with undo/redo |
| 4 | Text, numbered markers, marker, blur/pixelate |
| 5 | Save to file, settings file, settings UI |
| 6 | GIF recording |
| 7 | MP4 recording via ffmpeg |
| 8 | Wayland support via portals, CLI flags |
| 9 | Packaging and release (MSI/zip for Windows, AppImage/deb for Linux) |

## 11. Testing

- Unit tests for shape math, undo/redo and the annotation renderer.
- Golden-image tests: render a known shape list and compare to a reference PNG.
- Manual test matrix: Windows 10 and 11, single and multi-monitor, mixed DPI; Ubuntu (X11 and Wayland), Fedora (Wayland).
- Memory check: confirm the captured image is freed after each capture.

## 12. Packaging and Distribution

- Windows: portable `.zip` and an installer (WiX or `cargo-packager`).
- Linux: AppImage and `.deb`; consider Flatpak later (portals work well there).
- GitHub Actions to build release artifacts for both platforms.

## 13. Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| Wayland limits capture and hotkeys | Portal-based capture, CLI flags, X11 and Windows first |
| Transparent or fullscreen overlay quirks per window manager | Show a frozen screenshot in an opaque fullscreen window instead of relying on transparency |
| High-DPI and multi-monitor coordinate bugs | Central coordinate-conversion helper, tested on mixed-DPI setups |
| ffmpeg bundling size and licensing | Make MP4 optional; document installing ffmpeg or download it on first use |
| Large screenshots using too much memory | Drop buffers after export; use region-only copies |

## 14. Licensing

macshot is licensed under GPLv3. If Snapr copies or translates any macshot code, Snapr must also be GPLv3. Implementing the same features from scratch does not require this. Choose MIT or Apache-2.0 only if you write everything independently. Check the licenses of all dependencies as well, especially ffmpeg builds (LGPL or GPL).

## 15. Future Ideas

- OCR using `ocrs` and a QR code reader
- Scroll capture
- Window snapping on hover
- Cloud uploads (S3-compatible, imgbb)
- Audio recording
- Basic video trimming
- Screenshot history
- Pin screenshot to screen
- Localization
