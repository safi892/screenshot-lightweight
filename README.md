# Snapr

Snapr is a lightweight screenshot and annotation utility written in Rust. Capture a screen region or the full desktop, mark it up, then copy or save the result.

## Features

- System tray actions for **Capture Selected Area**, **Capture Full Screen**, **Settings**, and **Quit Snapr**.
- `Ctrl+Shift+X` opens a frozen screenshot of the primary monitor. In **WINDOW** mode, hover to highlight a window and click to capture it. Press `Tab` to switch to **REGION** mode, drag a custom area, or press `F` for the full screen; `Esc` cancels.
- `Ctrl+Shift+F` captures all detected monitors and opens the combined desktop image in the editor.
- Editor tools: arrow, line, rectangle, ellipse, and freehand pencil.
- Configurable annotation color and stroke width; undo and redo.
- Copy the annotated image to the clipboard or save it as PNG/JPEG.
- Settings persist in the platform config folder as TOML: save directory, default format, annotation color, stroke width, and shortcuts.

Text, blur/pixelate, numbered markers, annotation re-selection/movement, and recording are not implemented yet. Area selection currently captures the primary monitor only.

## Run and launch

### Requirements

- Rust and Cargo (Rust 1.92 or newer).
- On Linux, the default `tray-icon` backend needs GTK 3 and AppIndicator development packages. On Ubuntu or Debian, install them with:

  ```sh
  sudo apt install pkg-config libgtk-3-dev libappindicator3-dev
  ```

- Windows builds need the Rust MSVC toolchain and Microsoft C++ build tools.

### Launch from a terminal

From the repository folder, enter the Snapr project directory and run:

```sh
cd snapr
cargo run
```

The first run may take a while because Cargo downloads and compiles dependencies. Snapr then stays open in the system tray.

1. Choose **Capture Selected Area** / `Ctrl+Shift+X` to select a region, or **Capture Full Screen** / `Ctrl+Shift+F` to edit the combined desktop capture directly.
2. For a selected-area capture, click a highlighted window in **WINDOW** mode, or switch to **REGION** with `Tab` and drag a custom area. Press `F` to capture the full screen.
3. Add annotations in the editor. Use **Undo**/**Redo** or `Ctrl+Z`/`Ctrl+Shift+Z` while editing.
4. Choose **Copy** (`Ctrl+C`) or **Save…** (`Ctrl+S`). Save opens a file dialog for PNG or JPEG.
5. Press `Esc` or choose **Close** to close the editor. Choose **Quit Snapr** in the tray menu or press `Ctrl+C` in the terminal to stop Snapr.

Choose **Settings** from the tray menu or editor to set the default save folder, file format, annotation color, stroke width, and `Ctrl+Shift` shortcuts. Restart Snapr after changing shortcuts for them to take effect.

### Build a release executable

```sh
cargo build --release
```

The executable is created at `target/release/snapr` (Windows: `target\\release\\snapr.exe`). Run that executable to launch Snapr.

## Platform notes

- Release targets are Windows and Linux. macOS can be used as a development host, but is not a supported product target.
- The global-hotkey dependency supports Linux X11, not arbitrary Wayland global shortcuts. Wayland capture also needs portal handling, so use an X11 session for the current hotkey and capture flow.
- Linux builds using `tray-icon`'s default AppIndicator backend require GTK 3 and AppIndicator development packages.
