# RustCode Software Logo Folder

Replace the PNG files in this folder to change the software logo at **compile time**:

- `app_logo.png` — Embedded at compile time for the top-left header mark and Welcome screen.
- `app_icon.png` — Embedded at compile time for the OS window / taskbar icon.

After replacing either file, run `cargo build --release` (or `cargo run --release`) to bundle the updated logo.
