<p align="center">
  <img src="logo/app_logo.svg" width="96" height="96" alt="Cube Logo" />
</p>

<h1 align="center">Cube</h1>

<p align="center">
  A lightweight, fast desktop code editor inspired by Visual Studio Code, written in pure Rust.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/rust-2021-orange?logo=rust" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/desktop-egui-blue" alt="egui" />
  <img src="https://img.shields.io/badge/code_editor-Cube-green" alt="Code Editor" />
  <img src="https://img.shields.io/github/stars/rishabh98080/Cube?style=flat&logo=github" alt="GitHub Stars" />
  <img src="https://visitor-badge.laobi.icu/badge?page_id=rishabh98080.Cube" alt="Repository visits" />
</p>

<p align="center">
  Built with <code>eframe</code>/<code>egui</code> · <code>syntect</code> · <code>portable-pty</code> · <code>vt100</code> · <code>resvg</code> · <code>wry</code> · <code>ureq</code> · <code>rfd</code> · <code>zip</code>
</p>

<p align="center">
  <img src="logo/poster_loader.gif" width="640" alt="Cube Loader" />
</p>

---

## Key Features

### Core Editing
- **Multi-Tab Code Editor**: Syntax highlighting via `syntect` with an incremental line-level highlight cache, adjacent `LayoutJob` section merging, and a plain-text guard for files over 250 KB.
- **Smart Indentation & Editing**: Automatic brace/colon indentation, `Tab` / `Shift+Tab` block indent and dedent, closing-brace auto-dedent, auto-closing brackets, inline autocomplete suggestions, line numbers gutter, optional minimap, word wrap, dirty indicators, Find & Replace (`Ctrl+F` / `Ctrl+H`), Go to Line (`Ctrl+G`), and language-aware line comment toggling (`Ctrl+/`).
- **UI Zoom & Fonts**: Standard monospace/proportional fonts with `Ctrl+=` / `Ctrl+-` and `Ctrl` + mouse wheel zoom scaling.

### Code Execution & Debugging
- **Code Runner (`F5` / `▶`)**: Detects language from the active file extension and runs the corresponding compile/run command (`rustc`, `python3`, `node`, `gcc`, `g++`, `javac`/`java`, `go run`, `bash`, JSON validation, etc.) with live streaming output, exit code, elapsed time, and Stop/Re-run controls.
- **Unified Output & Terminal Panel (`Ctrl+`` ` / `Ctrl+J`)**: Shares a single 35 px header with `OUTPUT` and `TERMINAL` tabs plus Maximize/Restore controls.
- **Debug Adapter Protocol (DAP) Support (`Ctrl+Shift+D`)**: Gutter breakpoints on hover/click and automatic adapter discovery:
  - **Rust / C / C++**: `codelldb` → `lldb-dap` → `gdb -i dap`
  - **Python**: `debugpy`
  - **Go**: `dlv`

### Integrated Terminal
- **Real PTY Shell**: Powered by `portable-pty` + `vt100` with multi-session support, Clear, `Ctrl+C` interrupt, Kill, and Restart controls.
- **URL Detection & Follow Link**: Hovering any URL underlines it with a pointing-hand cursor and tooltip. Supports `Ctrl+Click` and right-click → **Follow Link** / **Copy Link**.

### Project Explorer & Search
- **Explorer Sidebar (`Ctrl+B` / `Ctrl+Shift+E`)**: Native Open Folder dialog, collapsible tree with VS Code SVG file/folder icons, live-clipped Filter box (never widens the sidebar), and inline **Create File**, **Create Folder**, and **Rename** directly on the tree row (`Enter` commits, `Esc`/blur cancels).
- **Workspace Search (`Ctrl+Shift+F`)**: Case-sensitive toggle, live file matching, and jump-to-line results.

### Optional Resource-Saving Panels
Both heavy assistant/preview panels are **disabled by default** and lazily allocated (`Option<T>`) so they consume zero RAM/CPU until explicitly switched on in Settings:

- **LLM & Agentic Assistant (`Ctrl+Shift+L`)**:
  - Supports **Google Gemini** (native `generateContent` with automatic model discovery), **OpenAI**, **Anthropic (Claude)**, **Ollama (Local)**, and any **OpenAI-compatible endpoint**.
  - **Multi-Profile Management**: Save multiple LLM profiles with independent API keys in Settings and switch instantly inside the Agent panel.
  - **Agent Mode**: Workspace exploration, file read/write/edit, search, and build/test execution directly from the side panel.
  - **Ask Mode**: Quick actions (*Explain*, *Find Bugs*, *Refactor*, *Tests*), chat cards, Copy, and Insert-into-Editor buttons.
- **Lightweight In-Editor Browser Page**:
  - Opens as a full central editor tab (like VS Code Simple Browser) with Back/Forward history (`Alt+Left` / `Alt+Right`), Reload/Stop (`Ctrl+R` / `F5`), Home quick links, rounded address bar (`Ctrl+L`), smart URL/search normalization, and a status footer.
  - Pure-Rust HTML reader (no Chromium process): renders headings, paragraphs, bullet lists, `<pre>` code blocks, blockquotes, dividers, image alt chips, and clickable links with right-click context menus.
  - Terminal **Follow Link** / `Ctrl+Click` routes directly to this tab when enabled (falls back to `xdg-open` when disabled).

### Themes, Icons & Customization
- **Color Theme Dropdown**: Select from all built-in themes (Dark+, Light+, Monokai, Dracula, One Dark, Nord, Solarized, etc.) from a clean dropdown menu in **Settings → Workbench**.
- **VS Code Icon Pack**: Loads custom SVG/PNG icons from `icons/` with theme selection and bounded texture caching.
- **Compile-Time App Logo**: Replace the asset in `logo/` and rebuild to customize the software logo. See [`logo/README.md`](logo/README.md).
- **Extensions & `.vsix` Import (`Ctrl+Shift+X`)**: 16 built-in language definitions with enable/disable toggles and editable run commands, custom extension creation, and declarative VS Code `.vsix` metadata import. *(Node.js Extension Host JavaScript execution is not supported.)*

---

## Performance & Memory Profile

Measured with the built-in release benchmark (`cargo test --release stress_typing_profile -- --ignored --nocapture`):

| Workload | Typing Latency | Process RSS |
|---|---|---|
| 200-line file (continuous typing) | `0.29–0.42 ms / key` | `~9.1 MB` (flat) |
| 2,000-line file (continuous typing) | `~0.01 ms / key` | `~9.1 MB` (flat) |

Key optimizations include incremental line-level syntax caching, merged highlight runs, capped galley/SVG/directory/undo caches, and lazy optional panels for LLM and Browser preview.

---

## Screenshots

> Add your own screenshots under `docs/screenshots/` (for example `editor.png`, `settings.png`, `terminal.png`, `browser.png`) and link them here:
>
> ```markdown
> ![Main Editor](docs/screenshots/editor.png)
> ![Settings](docs/screenshots/settings.png)
> ![Integrated Terminal](docs/screenshots/terminal.png)
> ![In-Editor Browser](docs/screenshots/browser.png)
> ```

---

## Getting Started

### Prerequisites
- Rust toolchain (`rustc` & `cargo`, edition 2021)
- On Linux: standard windowing/font development libraries (`pkg-config`, `libgtk-3-dev`, `libxcb` / Wayland libs as required by `eframe`/`rfd`)
- Optional runtimes/debuggers for languages you execute or debug (`python3`, `node`, `gcc`/`g++`, `go`, `codelldb`/`lldb-dap`/`gdb`, `debugpy`, `dlv`)

### Build & Run
```bash
# Development build
cargo run

# Optimized release build (with stripping and single codegen unit)
cargo build --release
./target/release/cube
```

### Run Tests
```bash
cargo check --message-format=short
cargo test
```

To run the typing stress benchmark:
```bash
cargo test --release stress_typing_profile -- --ignored --nocapture
```

---

## Configuration

Settings and custom extensions are persisted in your OS configuration directory:
- `~/.config/cube/settings.json` — theme, icon theme, font sizes, zoom, tab size, word wrap, auto-save, terminal shell, LLM profiles/API keys, and optional panel toggles (`enable_llm_panel`, `enable_browser_panel`).
- `~/.config/cube/extensions.json` — user-defined language extensions and custom run commands.

---

## Project Structure

```text
src/
├── main.rs          # Application entry point
├── app.rs           # Shell layout, tabs, settings UI, menus, shortcuts
├── browser.rs       # Lightweight pure-Rust in-editor browser page
├── debugger.rs      # DAP client & adapter discovery (codelldb/lldb-dap/gdb/debugpy/dlv)
├── editor.rs        # Editor tabs, indentation, auto-close, suggestions
├── explorer.rs      # Project tree, inline create/rename, clipped filter, search
├── extensions.rs    # Language registry & declarative .vsix importer
├── highlighter.rs   # Incremental syntect syntax highlighting & caching
├── icons.rs         # Vector UI icons & SVG icon pack loader/cache
├── llm.rs           # Multi-provider LLM client & agentic tool loop
├── runner.rs        # Language-aware code runner with live output streaming
├── settings.rs      # Persistent settings & multi-LLM profile management
├── terminal.rs      # PTY terminal, vt100 screen, URL hover & Follow Link
└── theme.rs         # Multi-theme palettes & standard font configuration
icons/               # File/folder SVG icon pack
logo/                # Compile-time application logo assets
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+P` / `F1` | Command Palette |
| `Ctrl+P` | Quick Open file |
| `Ctrl+G` | Go to Line |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+Shift+O` | New File / Open File / Open Folder |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+W` / `Ctrl+Shift+T` | Close Tab / Reopen Closed Tab |
| `Ctrl+Tab` | Switch to Next Tab |
| `Ctrl+B` | Toggle Project Explorer |
| ``Ctrl+` `` / `Ctrl+J` | Toggle Integrated Terminal / Output |
| `Ctrl+Shift+L` | Toggle LLM Assistant Side Panel (when enabled) |
| `Ctrl+Shift+E` / `F` / `D` / `X` | Focus Explorer / Search / Run & Debug / Extensions |
| `Ctrl+,` | Open Settings |
| `Ctrl+F` / `Ctrl+H` | Find / Replace |
| `Ctrl+/` | Toggle Line Comment (language-aware) |
| `F5` | Run Active File (extension-aware) |
| `Ctrl+=` / `Ctrl+-` | Zoom Font In / Out |
| `Ctrl` + Scroll | Zoom UI Scale In / Out |
| `Ctrl+L` *(Browser tab)* | Focus Address Bar |
| `Ctrl+R` / `F5` *(Browser tab)* | Reload Page |
| `Alt+Left` / `Alt+Right` *(Browser tab)* | Navigate Back / Forward |

---

## License

This project is provided as-is for personal and educational use. Update this section with your preferred open-source license (e.g., MIT / Apache-2.0) before public distribution.
