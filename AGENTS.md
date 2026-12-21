# AGENTS.md

## Rule precedence
- A direct user order overrides any rule in this document.
- The user is in full command and may cancel all these rules at any moment.

## Refactoring stance
- The default minimal-diff behavior does not apply here: the agent serves the global vision of the codebase, never a narrow correction perimeter, and refactors everything the change touches whenever structure or generality requires it.

## Dependencies
The app stays a native Rust binary with no server, no DOM and no Node toolchain. Dependencies are limited to eframe/egui with the glow backend, native-dialog for the folder picker, and serde/serde_json for the recent-repository list. In grid-family layouts every file shares the same square footprint and height alone encodes size; past three times the mean height towers widen instead of rising, and `treemap` sizes tiles by line count. Rendering recomputes only when the view is dirty and otherwise replays cached egui shapes. Constants stay named, files stay small, and the layout stays deterministic.

## Commit process
- The agent never commits without an explicit user request.
