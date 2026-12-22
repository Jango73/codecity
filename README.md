# CodeCity

![CodeCity](media/codecity.jpg)

CodeCity is a native desktop app that renders any codebase as an isometric city: every folder nests as a city block, every file stands as one square cuboid, and height carries the line count. It is written in Rust with egui/eframe: no server, no browser bundle, no Node toolchain.

## Build and run

With a stable Rust toolchain installed:

```sh
cargo run --release -- [--path <directory>] [--layout grid|spiral|manhattan|compact|treemap]
cargo test
```

Tests also run with `./scripts/linux/test.sh` (or `cargo test` when cargo is on `PATH`).

Dedicated build scripts fetch dependencies and produce `target/release/codecity` (or `codecity.exe` on Windows):

Linux/macOS:
```sh
./scripts/linux/build.sh
```

Windows:
```bat
scripts\windows\build.bat
```

Package scripts build the release binary and create an archive in `dist/` (binary + README + LICENSE):

Linux/macOS:
```sh
./scripts/linux/package.sh
```

Windows:
```bat
scripts\windows\package.bat
```

The run shortcuts only execute the already-built release binary and forward every argument to it:

Linux/macOS:
```sh
./scripts/linux/run.sh --path <directory> --layout compact
```

Windows:
```bat
scripts\windows\run.bat --path <directory> --layout compact
```

`install.sh` and `install.bat` only fetch Cargo dependencies without building.

## Opening repositories

With no `--path`, the most recently opened repository that still exists is reopened at startup, falling back to the current directory. The `Open` button at the top left uses the native folder picker, and the `Recent` menu reopens any of the last ten repositories. Opening a folder from the CLI or the UI moves it to the front of that list.

The history is stored as plain JSON:

- Windows: `%APPDATA%\CodeCity\recent.json`
- macOS: `~/Library/Application Support/CodeCity/recent.json`
- Linux: `$XDG_CONFIG_HOME/codecity/recent.json` or `~/.config/codecity/recent.json`

The visualizer ignores `package.json` and `package-lock.json` by default.

## Viewer controls

- Left drag, Shift+drag, or arrow keys / WASD pan the city.
- Right drag or middle drag orbits the camera.
- Wheel zooms toward the cursor; `+` / `=` and `-` zoom toward the center.
- Hover highlights a cuboid and shows its path, line count and kind.
- Clicking a cuboid opens the file preview drawer; its top-right `close ×` closes it.
- `Settings -> Language` switches the UI language (`en`, `fr`, `es`, `it`, `de`, `ru`, `zh`, `ja`, `ko`); the choice is persisted.

Folder names fade in with zoom; file names appear deeper in. A ground plane under the districts frames the whole city, and the `perspective` button switches between orthographic and perspective projection. Only changed views repaint: camera moves, hover changes, layout/night/perspective switches, window resizes and drawer changes recompute the scene; idle frames replay cached shapes.

## Layout dispositions

- `grid` / `spiral` / `manhattan` — classic grid-family layouts.
- `compact` — queues children biggest-first in centered shelf rows with no column stretching.
- `treemap` — tiles every directory by line count; both area and raw height encode size.

The bottom-right buttons switch layout, toggle night mode and toggle perspective.

## Visual encoding

- Plates keep their district colors and darken one step per nesting level.
- Buildings read their file kind:
  - code — light gray
  - shell — terminal green
  - config — steel blue
  - plain text — warm paper
  - binaries — dark slate
- Code and shell earn fixed-size 2:3 portrait windows when zoomed in.
- Night mode darkens the whole scene to one third of its brightness while windows keep full glow.

## File preview

The right drawer shows the clicked file with scrollable plain text, capped at 400 lines / 32k chars. Binaries and empty files show a no-preview note.

## Layout of the source

- `src/model.rs` — samples, camera, projection primitives and shared types.
- `src/scan.rs` — git-aware directory scan and text probing.
- `src/tree.rs`, `src/layout.rs`, `src/treemap.rs` — deterministic folder tree and layouts.
- `src/colors.rs`, `src/kind.rs`, `src/sizing.rs` — visual encoding.
- `src/projection.rs`, `src/labels.rs` — camera math and zoom-driven labels.
- `src/render.rs` — egui shape cache, painter ordering, facades and tooltip.
- `src/app.rs`, `src/main.rs` — native UI, input and CLI entry point.
