# RustCode — VS Code Clone in Pure Rust

A desktop code editor inspired by Visual Studio Code, written in pure Rust using `eframe`/`egui`, `syntect`, `portable-pty`, `vt100`, `ureq`, `rfd`, and `zip`.

## Features

- **Multi-Tab Code Editor**: Syntax highlighting via `syntect`, line numbers gutter, optional minimap, word wrap, cursor line/column indicator, dirty (`●`) indicators, Find & Replace (`Ctrl+F` / `Ctrl+H`), language-aware line comment toggling (`Ctrl+/`), and zoom (`Ctrl+=` / `Ctrl+-`).
- **Code Runner (`▶` Icon & `F5`)**: Detects the language from the active file's extension and runs the corresponding compile/run command (e.g., `rustc`, `python3`, `node`, `gcc`, `g++`, `javac`/`java`, `go run`, `bash`, `xdg-open`, JSON validator) with live streaming stdout/stderr output, exit code, elapsed time, and Stop/Re-run controls.
- **LLM Assistant Side Panel (`Ctrl+Shift+L`)**: Resizable right panel supporting **OpenAI**, **Anthropic (Claude)**, **Google Gemini**, **Ollama (Local)**, and any **OpenAI-compatible custom endpoint**. Includes a masked **API Key** field (show/hide toggle), model & endpoint configuration, "Attach active file" context toggle, quick actions (*Explain*, *Find Bugs*, *Refactor*, *Tests*), chat history, Copy, and Insert-into-Editor buttons.
- **Project Explorer Panel (`Ctrl+B` / `Ctrl+Shift+E`)**: Resizable left sidebar with Open Folder native dialog, collapsible directory tree, language badges, filter box, right-click context menu (New File, New Folder, Rename, Delete), and workspace **Search in Files** (`Ctrl+Shift+F`).
- **Integrated Terminal (`Ctrl+`` ` / `Ctrl+J`)**: Real PTY shell powered by `portable-pty` + `vt100` with Clear, Ctrl+C interrupt, and Restart controls.
- **All Resizable Panels**: Left Explorer/Search/Extensions sidebar, right LLM Assistant panel, and bottom Terminal/Output panel are all independently resizable and toggleable.
- **Dark+ and Light+ Themes**: VS Code–inspired Dark+ and Light+ palettes with instant toggle in the title bar, status bar, Command Palette, and Settings.
- **Settings (`Ctrl+,`)**: Persisted to your OS config directory (`~/.config/rustcode/settings.json`), covering theme, font size, tab size, word wrap, line numbers, minimap, auto-save on run, terminal shell, and LLM provider/API key settings.
- **Language Extensions & VS Code `.vsix` Import (`Ctrl+Shift+X`)**:
  - 16 built-in language extensions (Rust, Python, JS, TS, C, C++, Java, Go, Shell, HTML, CSS, JSON, TOML, YAML, Markdown, SQL) with enable/disable toggles and editable run commands.
  - Add custom language extensions directly from the UI (saved in `extensions.json`).
  - Import VS Code `.vsix` archives or unpacked extension folders containing `package.json` to load declarative metadata (`contributes.languages`, file extensions, filenames, and theme labels).
  - *Note*: VS Code's Node.js Extension Host JavaScript runtime is not executed.
- **Command Palette (`Ctrl+Shift+P` / `F1`) & Quick Open (`Ctrl+P`)**.

## Build & Run

```bash
cargo run --release
```

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+P` / `F1` | Command Palette |
| `Ctrl+P` | Quick Open file |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+Shift+O` | New File / Open File / Open Folder |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+W` / `Ctrl+Shift+T` | Close Tab / Reopen Closed Tab |
| `Ctrl+Tab` | Next Tab |
| `Ctrl+B` | Toggle Project Explorer |
| ``Ctrl+` `` / `Ctrl+J` | Toggle Integrated Terminal / Output |
| `Ctrl+Shift+L` | Toggle LLM Assistant Side Panel |
| `Ctrl+Shift+E` / `F` / `X` | Focus Explorer / Search / Extensions |
| `Ctrl+,` | Open Settings |
| `Ctrl+F` / `Ctrl+H` | Find / Replace |
| `Ctrl+/` | Toggle Line Comment |
| `F5` | Run Active File |
| `Ctrl+=` / `Ctrl+-` | Zoom Font In / Out |
