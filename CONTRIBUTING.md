# Contributing to Cube

> **Help & Contributors Needed!**
> Cube is an ambitious, lightweight code editor built in pure Rust. We are actively looking for contributors—whether you're fixing a small bug, polishing UI, writing docs, or porting an essential VS Code extension into native Rust.

---

## Core Contribution Rules

1. **Pure Rust Only**
   - Every core feature and extension **must be written in Rust**. We do **not** run a Node.js extension host or bundle Chromium/Electron.
2. **AI-Assisted Contributions Are Welcome**
   - Using AI coding assistants is totally okay! Just make sure you understand your changes, remove dead code/warnings, and verify them locally with `cargo check --message-format=short && cargo test` before opening a Pull Request.
3. **Keep Cube Fast, Lean & Crash-Free**
   - Heavy features/panels/debuggers must stay **lazy (`Option<T>`)** so they use **0 MB RAM** until enabled/opened.
   - Avoid `.unwrap()`, `.expect()`, and unchecked indexing in non-test code—prefer `.get()`, `if let`, and clean fallbacks.
   - Guard large/binary files before calling `fs::read`.
4. **Target: Replica UX of VS Code Extensions**
   - When building a new extension, aim to match the familiar look, shortcuts, and behavior of the corresponding VS Code extension—just faster and native in Rust.

---

## Getting Started

### Prerequisites
- Rust toolchain (`rustc` & `cargo`, edition 2021)
- Linux system dev libs: `pkg-config`, `libgtk-3-dev`, `libxcb-*`, `libxkbcommon-dev`, `libwayland-dev`, `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`
- Optional for full PDF page previews: `poppler-utils` (`pdftoppm`, `pdfinfo`)

### Build & Verify
```bash
git clone https://github.com/rishabh98080/Cube.git
cd Cube

cargo check --message-format=short
cargo test
cargo run
```

For an optimized release binary:
```bash
cargo build --release
./target/release/cube
```

### Pull Request Flow
1. Fork the repository and create a branch (`git checkout -b feat/my-extension`).
2. Keep each PR focused on one feature, fix, or extension.
3. Ensure `cargo check --message-format=short` produces **0 errors and 0 warnings** and `cargo test` passes.
4. Open a PR describing what changed and (for UI changes) attach a screenshot if possible.

---

## Extensions Needed Before Adding an Extensions Tab

We intentionally moved language mappings into **Settings → Code Runner** until we have a strong set of **native Rust extensions** ready. Below is the prioritized checklist of VS Code–replica extensions to build first.

> For the full **108-extension master catalog**, see [`docs/vscode-extensions-roadmap.md`](docs/vscode-extensions-roadmap.md).

### Priority Tier 1 — High-Impact Core (Good First Rust Extensions)
- [ ] **Error Lens** (`usernamehw.errorlens`) — Inline diagnostic badges directly on code lines
- [ ] **Todo Tree** (`gruntfuggly.todo-tree`) — Workspace panel collecting `TODO`, `FIXME`, `HACK`, `NOTE`
- [ ] **Bracket Pair Colorizer** — Native rainbow matching brackets inside `src/highlighter.rs`
- [ ] **Indent Rainbow** (`oderwat.indent-rainbow`) — Subtle alternating indentation column guides
- [ ] **Better Comments** (`aaron-bond.better-comments`) — Colored comment tags (`!`, `?`, `TODO`, `*`)
- [ ] **Trailing Spaces** (`shardulm94.trailing-spaces`) — Highlight & trim trailing whitespace on save
- [ ] **EditorConfig** (`editorconfig.editorconfig`) — Read `.editorconfig` indentation/line-ending rules
- [ ] **Rainbow CSV** (`mechatroner.rainbow-csv`) — Color-coded columns inside `src/viewer.rs`
- [ ] **Color Highlight** (`naumovs.color-highlight`) — Inline swatches for `#hex` / `rgb(...)` values
- [ ] **Bookmarks** (`alefragnani.bookmarks`) — Line bookmark gutter markers & quick jump list

### Priority Tier 2 — Developer Workflow & Git
- [ ] **GitLens** (`eamodio.gitlens`) — Inline git blame & commit hover (via `git2` or `git` CLI)
- [ ] **Git Graph** (`mhutchie.git-graph`) — Visual branch & commit graph tab
- [ ] **Native Diff View** — Side-by-side git/file diff tab
- [ ] **Conflict Resolver** — Inline `Accept Current / Incoming / Both` actions
- [ ] **REST Client** (`humao.rest-client`) — Run `.http` / `.rest` requests (reuses `ureq`)
- [ ] **Live Server** (`ritwickdey.liveserver`) — Embedded tiny HTTP server + auto-reload in `wry`
- [ ] **Dependi / Crates** (`fill-labs.dependi`) — Inline latest crate versions in `Cargo.toml`
- [ ] **Test Explorer** — Run `cargo test`, `pytest`, `go test` per test function
- [ ] **Auto Rename Tag** & **Auto Close Tag** — Sync HTML/JSX tag pairs
- [ ] **Emmet** — Fast HTML/CSS abbreviation expansion

### Priority Tier 3 — LSP, Formatting & Data Tools
- [ ] **Rust Analyzer** (`rust-lang.rust-analyzer`) — Native LSP client integration
- [ ] **Clangd / C/C++** (`ms-vscode.cpptools`) — Native LSP + `lldb-dap`
- [ ] **Python / Ruff / Pyright** (`ms-python.python`, `charliermarsh.ruff`) — Interpreter picker & diagnostics
- [ ] **Go (`gopls`)** (`golang.go`) — Native LSP + `dlv-dap`
- [ ] **TypeScript / Biome** (`biomejs.biome`) — Fast Rust-native JS/TS formatting & linting
- [ ] **Even Better TOML** (`tamasfe.even-better-toml`) — `taplo` validation & formatting
- [ ] **JSON Tree Viewer** (`aykutsarac.jsoncrack-vscode`) — Interactive JSON explorer tab
- [ ] **SQLite Viewer** (`qwtel.sqlite-viewer`) — Built-in table browser via `rusqlite`
- [ ] **Hex Editor** (`ms-vscode.hexeditor`) — Safe read-only binary inspector
- [ ] **Vim Keybindings** (`vscodevim.vim`) — Optional modal editing mode

### Already Built In (Lazy / Zero Idle RAM)
- **Debug Adapters**: `lldb-dap`, `dlv-dap`, `debugpy`, `js-debug`, `netcoredbg`, `java-debug`
- **Built-in File Viewers**: `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.svg` (source + preview), `.md`, `.csv`, `.pdf`, `.docx`, `.xlsx`, `.pptx`
- **Native WebView**: `wry` OS WebView (`cube --browser <url>`)

---

## Need Help or Want to Claim an Extension?
Open an issue on [GitHub Issues](https://github.com/rishabh98080/Cube/issues) with the extension name you want to build in Rust so contributors don't duplicate work.
