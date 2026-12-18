# Snapr

Snapr is a lightweight screenshot and annotation utility for Windows and Linux, written in Rust. The current implementation covers the first capture-and-edit workflow: select a screen region, mark it up, then copy or save the result.

## Features

- System tray actions for **Capture Selected Area**, **Capture Full Screen**, **Settings**, and **Quit Snapr**.
- `Ctrl+Shift+X` opens a frozen screenshot of the primary monitor. Drag to select an area; press `Esc` to cancel.
- `Ctrl+Shift+F` captures all detected monitors and copies the combined desktop image to the clipboard.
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

1. Choose **Capture Selected Area** or press `Ctrl+Shift+X`.
2. Drag across the frozen screenshot of the primary monitor and release the mouse.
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
