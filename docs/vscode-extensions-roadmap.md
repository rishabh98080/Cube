# Essential VS Code Extensions Roadmap (100+ Candidates for Native Rust Implementation)

A curated list of 108 essential Visual Studio Code extensions that can be implemented natively in **Cube** as fast, low-memory Rust modules instead of running Node.js extension hosts.

---

## 1. Core Languages & Tooling (18)
1. **Rust Analyzer** (`rust-lang.rust-analyzer`) — Native LSP client integration
2. **Python** (`ms-python.python`) — Interpreter picker, virtualenvs, runner
3. **Pylance** (`ms-python.vscode-pylance`) — Type checking & completions via `pyright` / `ruff`
4. **Ruff** (`charliermarsh.ruff`) — Built-in Rust linter/formatter invocation
5. **C/C++** (`ms-vscode.cpptools`) — `clangd` LSP + `lldb-dap` integration
6. **CMake Tools** (`ms-vscode.cmake-tools`) — Configure/build/test panel
7. **Go** (`golang.go`) — `gopls` + `dlv-dap`
8. **Java Extension Pack** (`vscjava.vscode-java-pack`) — `jdtls` + `java-debug`
9. **C# Dev Kit** (`ms-dotnettools.csdevkit`) — `omnisharp` / `netcoredbg`
10. **JavaScript / TypeScript** (`ms-vscode.vscode-typescript-next`) — `tsserver` / `biome`
11. **Zig** (`ziglang.vscode-zig`) — `zls` LSP
12. **Lua** (`sumneko.lua`) — `lua-language-server`
13. **Kotlin** (`fwcd.kotlin`) — Kotlin LSP
14. **Swift** (`sswg.swift-lang`) — `sourcekit-lsp`
15. **Ruby LSP** (`shopify.ruby-lsp`) — Ruby LSP
16. **PHP Intelephense** (`bmewburn.vscode-intelephense-client`) — PHP tooling
17. **ElixirLS** (`jakebecker.elixir-ls`) — Elixir LSP
18. **Dart / Flutter** (`dart-code.flutter`) — Hot reload & widget tree

## 2. Formatting, Linting & Code Quality (12)
19. **Prettier** (`esbenp.prettier-vscode`) — Format-on-save
20. **ESLint** (`dbaeumer.vscode-eslint`) — Inline diagnostics
21. **Biome** (`biomejs.biome`) — Rust-native JS/TS formatter & linter
22. **EditorConfig** (`editorconfig.editorconfig`) — Read `.editorconfig` indentation rules
23. **Error Lens** (`usernamehw.errorlens`) — Inline diagnostic badges on the code line
24. **Code Spell Checker** (`streetsidesoftware.code-spell-checker`) — Offline dictionary check
25. **SonarLint** (`sonarsource.sonarlint-vscode`) — Static code analysis
26. **Black Formatter** (`ms-python.black-formatter`) — Python formatting
27. **isort** (`ms-python.isort`) — Python import sorting
28. **ShellCheck** (`timonwong.shellcheck`) — Bash script linting
29. **shfmt** (`mkhl.shfmt`) — Shell script formatting
30. **markdownlint** (`davidanson.vscode-markdownlint`) — Markdown style checks

## 3. Git & Version Control (10)
31. **GitLens** (`eamodio.gitlens`) — Inline blame & commit hover (via `git2`)
32. **Git Graph** (`mhutchie.git-graph`) — Branch commit graph view
33. **Git History** (`donjayamanne.githistory`) — File log & diff viewer
34. **GitHub Pull Requests** (`github.vscode-pull-request-github`) — PR review panel
35. **Conventional Commits** (`vivaxy.vscode-conventional-commits`) — Guided commit messages
36. **Gitignore** (`codezombiech.gitignore`) — Template generator
37. **Git Worktrees** (`jackiotyu.git-worktree-manager`) — Worktree switcher
38. **Diff View** — Side-by-side native diff tab
39. **Stash Manager** — Quick stash/pop UI
40. **Conflict Resolver** — Inline `Accept Current / Incoming / Both`

## 4. Data, Config & Markup Formats (12)
41. **Even Better TOML** (`tamasfe.even-better-toml`) — Rust `taplo` integration
42. **YAML** (`redhat.vscode-yaml`) — Schema validation
43. **JSON Crack / Viewer** (`aykutsarac.jsoncrack-vscode`) — Tree/graph JSON explorer
44. **XML Tools** (`dotjoshjohnson.xml`) — Formatting & XPath
45. **Rainbow CSV** (`mechatroner.rainbow-csv`) — Column color coding (build into `viewer.rs`!)
46. **Excel Viewer** (`grapecity.gc-excelviewer`) — Multi-sheet XLSX table grid
47. **PDF Viewer** (`tomoki1207.pdf`) — Full vector/raster PDF rendering
48. **Markdown All in One** (`yzhang.markdown-all-in-one`) — TOC, shortcuts, math
49. **Markdown Preview Enhanced** (`shd101wyy.markdown-preview-enhanced`) — Live split preview
50. **Mermaid Preview** (`bierner.markdown-mermaid`) — Diagram rendering
51. **GraphQL** (`graphql.vscode-graphql`) — Query syntax & highlighting
52. **Protocol Buffers** (`zxh404.vscode-proto3`) — `.proto` syntax & LSP

## 5. Web, Frontend & Styling (12)
53. **Live Server** (`ritwickdey.liveserver`) — Embedded tiny HTTP server + `wry` reload
54. **Tailwind CSS IntelliSense** (`bradlc.vscode-tailwindcss`) — Class completions
55. **Auto Rename Tag** (`formulahendry.auto-rename-tag`) — Sync HTML/JSX tag pairs
56. **Auto Close Tag** (`formulahendry.auto-close-tag`) — Auto-close HTML/JSX tags
57. **Emmet** — Abbreviation expansion (`div.card>p*3`)
58. **CSS Peek** (`pranaygp.vscode-css-peek`) — Jump to CSS selector
59. **Color Highlight** (`naumovs.color-highlight`) — Inline color swatches for `#hex`
60. **SVG Preview** (`simonhe.svg-preview`) — Side-by-side SVG editor/viewer
61. **Astro** (`astro-build.astro-vscode`) — `.astro` syntax
62. **Svelte** (`svelte.svelte-vscode`) — `.svelte` syntax
63. **Vue Official** (`vue.volar`) — `.vue` syntax
64. **REST Client** (`humao.rest-client`) — `.http` request runner (via `ureq`!)

## 6. Editor Ergonomics & Productivity (14)
65. **Indent Rainbow** (`oderwat.indent-rainbow`) — Subtle alternating indent guides
66. **Bracket Pair Colorizer** — Native rainbow brackets inside `highlighter.rs`
67. **Todo Tree** (`gruntfuggly.todo-tree`) — Collect `TODO`/`FIXME` across workspace
68. **Bookmarks** (`alefragnani.bookmarks`) — Line bookmark gutter & jump list
69. **Path IntelliSense** (`christian-kohler.path-intellisense`) — Relative path autocomplete
70. **Code Snap / Carbon** (`adpyke.codesnap`) — Export highlighted snippet to PNG
71. **Trailing Spaces** (`shardulm94.trailing-spaces`) — Highlight/trim trailing whitespace
72. **Better Comments** (`aaron-bond.better-comments`) — Colored `!`, `?`, `TODO`, `*` comments
73. **Project Manager** (`alefragnani.project-manager`) — Quick workspace switcher
74. **Peacock** (`johnpapa.vscode-peacock`) — Per-project title bar tint
75. **WakaTime** (`wakatime.vscode-wakatime`) — Local coding time tracker
76. **Vim Keybindings** (`vscodevim.vim`) — Modal editing mode
77. **Regex Previewer** (`chrmarti.regex`) — Live regex tester tab
78. **Hex Editor** (`ms-vscode.hexeditor`) — Binary file inspector

## 7. Containers, Cloud, DevOps & Systems (12)
79. **Docker** (`ms-azuretools.vscode-docker`) — Dockerfile syntax & container list
80. **Kubernetes** (`ms-kubernetes-tools.vscode-kubernetes-tools`) — YAML & cluster view
81. **Dev Containers** (`ms-vscode-remote.remote-containers`) — Container shell integration
82. **Remote - SSH** (`ms-vscode-remote.remote-ssh`) — SFTP/SSH workspace & terminal
83. **Terraform** (`hashicorp.terraform`) — `.tf` syntax & formatting
84. **GitHub Actions** (`github.vscode-github-actions`) — Workflow YAML validation
85. **Makefile Tools** (`ms-vscode.makefile-tools`) — Target runner panel
86. **Crates / Dependi** (`fill-labs.dependi`) — Inline latest version hints in `Cargo.toml`
87. **DotENV** (`mikestead.dotenv`) — `.env` syntax highlighting
88. **Nginx Conf** (`ahmadalli.vscode-nginx-conf`) — Server config highlighting
89. **Systemd Unit** (`coolbear.systemd-unit-file`) — `.service` syntax
90. **WSL / Distro Switcher** — Pick shell environment in Terminal

## 8. Databases, Testing & APIs (10)
91. **SQLTools** (`mtxr.sqltools`) — SQLite/Postgres/MySQL query tab
92. **SQLite Viewer** (`qwtel.sqlite-viewer`) — Built-in table browser via `rusqlite`
93. **Thunder Client / Postman** — Native HTTP collections runner
94. **Test Explorer** — Run `cargo test`, `pytest`, `go test` per function
95. **Coverage Gutters** (`ryanluker.vscode-coverage-gutters`) — Highlight LCOV lines
96. **Jupyter Notebooks** (`ms-toolsai.jupyter`) — `.ipynb` cell viewer/runner
97. **Serial Monitor** (`ms-vscode.vscode-serial-monitor`) — Embedded UART terminal
98. **Redis Explorer** — Key/value inspector
99. **OpenAPI / Swagger Editor** — Interactive API spec preview
100. **Benchmark Runner** — Quick perf timing chart tab

## 9. Debugging, AI & Miscellaneous (8)
101. **LLDB / CodeLLDB** (`vadimcn.vscode-lldb`) — Already integrated lazily!
102. **Delve (Go)** — Already integrated lazily!
103. **Debugpy (Python)** — Already integrated lazily!
104. **JS Debug** — Already integrated lazily!
105. **NetCoreDbg (C#)** — Already integrated lazily!
106. **Java Debug** — Already integrated lazily!
107. **Snippets Library** — User JSON snippet expansion
108. **Live Share** — Collaborative CRDT session over WebSocket

---

### Recommended First Wave (Highest Impact, Pure Rust)
1. **Error Lens** + **Todo Tree** + **Bracket Pair Colorizer** (small, zero external deps)
2. **GitLens / Diff View** (using `git` CLI or `git2`)
3. **Dependi (`Cargo.toml` versions)** + **EditorConfig**
4. **REST Client (`.http` runner)** (reuses `ureq`)
5. **Rainbow CSV + Full PDF/Multi-sheet XLSX viewer** (extends `src/viewer.rs`)
6. **Live Server + `wry` Auto-Reload** (reuses `src/wry_window.rs`)
