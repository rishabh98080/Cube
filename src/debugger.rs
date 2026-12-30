use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct StackFrameInfo {
    pub id: i64,
    pub name: String,
    pub line: usize,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct VariableInfo {
    pub name: String,
    pub value: String,
    #[allow(dead_code)]
    pub var_type: String,
}

#[derive(Debug, Clone)]
pub enum DapEvent {
    Output(String),
    Stopped {
        reason: String,
        thread_id: i64,
    },
    StackFrames(Vec<StackFrameInfo>),
    Variables(Vec<VariableInfo>),
    Terminated,
    Error(String),
}

pub struct DapSession {
    pub adapter_name: String,
    pub is_active: bool,
    pub is_paused: bool,
    pub paused_line: Option<usize>,
    pub paused_thread_id: i64,
    pub frames: Vec<StackFrameInfo>,
    pub variables: Vec<VariableInfo>,
    pub log: String,
    seq: i64,
    stdin: Option<Arc<Mutex<ChildStdin>>>,
    child: Option<Arc<Mutex<Child>>>,
    events: Arc<Mutex<Vec<DapEvent>>>,
}

impl Default for DapSession {
    fn default() -> Self {
        Self {
            adapter_name: String::new(),
            is_active: false,
            is_paused: false,
            paused_line: None,
            paused_thread_id: 1,
            frames: Vec::new(),
            variables: Vec::new(),
            log: String::new(),
            seq: 1,
            stdin: None,
            child: None,
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

/// Encode a DAP JSON message with `Content-Length` header per VS Code DAP spec.
pub fn encode_dap_frame(payload: &Value) -> Vec<u8> {
    let body = payload.to_string();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

/// Read a single DAP message (`Content-Length: N\r\n\r\n{...}`) from a buffered reader.
pub fn read_dap_frame<R: BufRead>(reader: &mut R) -> Option<Value> {
    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).ok()?;
        if n == 0 {
            return None;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            if let Ok(len) = rest.trim().parse::<usize>() {
                content_len = len;
            }
        }
    }
    if content_len == 0 || content_len > 8_000_000 {
        return None;
    }
    let mut buf = vec![0u8; content_len];
    reader.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

impl DapSession {
    pub fn supports_dap_for_ext(ext: &str) -> bool {
        matches!(
            ext,
            "py" | "pyw"
                | "go"
                | "rs"
                | "c"
                | "cpp"
                | "cc"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "cs"
                | "java"
        )
    }

    /// Returns the human-readable lazy DAP engine name for a file extension (no process spawned).
    #[allow(dead_code)]
    pub fn adapter_label_for_ext(ext: &str) -> Option<&'static str> {
        match ext {
            "rs" | "c" | "cpp" | "cc" => Some("lldb-dap"),
            "go" => Some("dlv-dap"),
            "py" | "pyw" => Some("debugpy"),
            "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => Some("js-debug"),
            "cs" => Some("netcoredbg"),
            "java" => Some("java-debug"),
            _ => None,
        }
    }

    fn resolve_adapter(ext: &str) -> Result<(&'static str, &'static str, Vec<&'static str>), String> {
        match ext {
            "py" | "pyw" => Ok(("debugpy", "python3", vec!["-m", "debugpy.adapter"])),
            "go" => {
                if command_exists("dlv-dap") {
                    Ok(("dlv-dap", "dlv-dap", vec![]))
                } else if command_exists("dlv") {
                    Ok(("dlv-dap", "dlv", vec!["dap"]))
                } else {
                    Err("Go debugger not found (install delve / dlv).".to_string())
                }
            }
            "rs" | "c" | "cpp" | "cc" => {
                if command_exists("lldb-dap") {
                    Ok(("lldb-dap", "lldb-dap", vec![]))
                } else if command_exists("codelldb") {
                    Ok(("codelldb", "codelldb", vec![]))
                } else if command_exists("gdb") {
                    Ok(("gdb-dap", "gdb", vec!["-i", "dap"]))
                } else {
                    Err("Native DAP adapter not found (install lldb-dap, codelldb, or gdb 14+).".to_string())
                }
            }
            "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => {
                if command_exists("js-debug-adapter") {
                    Ok(("js-debug", "js-debug-adapter", vec![]))
                } else if command_exists("vscode-js-debug") {
                    Ok(("js-debug", "vscode-js-debug", vec![]))
                } else {
                    Err("JS/TS debugger not found (install js-debug-adapter).".to_string())
                }
            }
            "cs" => {
                if command_exists("netcoredbg") {
                    Ok(("netcoredbg", "netcoredbg", vec!["--interpreter=vscode"]))
                } else {
                    Err("C# debugger not found (install netcoredbg).".to_string())
                }
            }
            "java" => {
                if command_exists("java-debug-adapter") {
                    Ok(("java-debug", "java-debug-adapter", vec![]))
                } else if command_exists("vscode-java-debug") {
                    Ok(("java-debug", "vscode-java-debug", vec![]))
                } else {
                    Err("Java debugger not found (install java-debug-adapter).".to_string())
                }
            }
            _ => Err("No DAP adapter configured for this file extension.".to_string()),
        }
    }

    pub fn start_dap(
        &mut self,
        program: &Path,
        ext: &str,
        breakpoints: &[usize],
        ctx: eframe::egui::Context,
    ) -> Result<(), String> {
        self.stop();

        let (label, cmd_bin, args) = Self::resolve_adapter(ext)?;
        self.adapter_name = label.to_string();

        let mut cmd = Command::new(cmd_bin);
        cmd.args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = program.parent() {
            cmd.current_dir(dir);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start DAP adapter ({}): {}", cmd_bin, e))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open DAP stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open DAP stdout".to_string())?;
        let stderr = child.stderr.take();

        let stdin_arc = Arc::new(Mutex::new(stdin));
        let child_arc = Arc::new(Mutex::new(child));
        self.stdin = Some(Arc::clone(&stdin_arc));
        self.child = Some(Arc::clone(&child_arc));
        self.is_active = true;
        self.is_paused = false;
        self.paused_line = None;
        self.frames.clear();
        self.variables.clear();
        self.log.clear();
        self.log.push_str(&format!("[DAP] Started {} for {}\n", cmd_bin, program.display()));

        let events = Arc::clone(&self.events);
        let stdin_for_reader = Arc::clone(&stdin_arc);
        let prog_str = program.to_string_lossy().to_string();
        let bps: Vec<usize> = breakpoints.to_vec();
        let ext_owned = ext.to_string();
        let ctx_out = ctx.clone();

        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut seq = 100i64;
            let mut sent_launch = false;
            let mut sent_config_done = false;

            while let Some(msg) = read_dap_frame(&mut reader) {
                let msg_type = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                match msg_type {
                    "response" => {
                        let cmd_name = msg.get("command").and_then(|v| v.as_str()).unwrap_or("");
                        let success = msg.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
                        if !success {
                            if let Some(err_msg) = msg.get("message").and_then(|v| v.as_str()) {
                                if let Ok(mut ev) = events.lock() {
                                    ev.push(DapEvent::Error(format!("[DAP {}] {}", cmd_name, err_msg)));
                                }
                            }
                        } else if cmd_name == "initialize" && !sent_launch {
                            sent_launch = true;
                            seq += 1;
                            let launch_args = if ext_owned == "go" {
                                json!({ "mode": "debug", "program": prog_str })
                            } else if matches!(ext_owned.as_str(), "rs" | "c" | "cpp" | "cc") {
                                let bin_path = Path::new(&prog_str)
                                    .with_extension("")
                                    .to_string_lossy()
                                    .to_string();
                                json!({
                                    "program": bin_path,
                                    "stopOnEntry": bps.is_empty(),
                                })
                            } else if matches!(ext_owned.as_str(), "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx") {
                                json!({
                                    "type": "pwa-node",
                                    "request": "launch",
                                    "program": prog_str,
                                    "console": "internalConsole",
                                    "stopOnEntry": bps.is_empty(),
                                })
                            } else if ext_owned == "cs" {
                                let dll_path = Path::new(&prog_str)
                                    .with_extension("dll")
                                    .to_string_lossy()
                                    .to_string();
                                json!({
                                    "program": dll_path,
                                    "stopAtEntry": bps.is_empty(),
                                })
                            } else if ext_owned == "java" {
                                let main_class = Path::new(&prog_str)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Main")
                                    .to_string();
                                json!({
                                    "mainClass": main_class,
                                    "stopOnEntry": bps.is_empty(),
                                })
                            } else {
                                json!({
                                    "program": prog_str,
                                    "console": "internalConsole",
                                    "stopOnEntry": bps.is_empty(),
                                    "justMyCode": true
                                })
                            };
                            let launch_req = json!({
                                "seq": seq,
                                "type": "request",
                                "command": "launch",
                                "arguments": launch_args
                            });
                            if let Ok(mut s) = stdin_for_reader.lock() {
                                let _ = s.write_all(&encode_dap_frame(&launch_req));
                                let _ = s.flush();
                            }
                        } else if cmd_name == "stackTrace" {
                            if let Some(arr) = msg.pointer("/body/stackFrames").and_then(|v| v.as_array()) {
                                let mut parsed = Vec::new();
                                for f in arr {
                                    let id = f.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("frame").to_string();
                                    let line = f.get("line").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                                    let source = f.pointer("/source/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    parsed.push(StackFrameInfo { id, name, line, source });
                                }
                                if let Some(first) = parsed.first() {
                                    seq += 1;
                                    let scopes_req = json!({
                                        "seq": seq,
                                        "type": "request",
                                        "command": "scopes",
                                        "arguments": { "frameId": first.id }
                                    });
                                    if let Ok(mut s) = stdin_for_reader.lock() {
                                        let _ = s.write_all(&encode_dap_frame(&scopes_req));
                                        let _ = s.flush();
                                    }
                                }
                                if let Ok(mut ev) = events.lock() {
                                    ev.push(DapEvent::StackFrames(parsed));
                                }
                            }
                        } else if cmd_name == "scopes" {
                            if let Some(var_ref) = msg.pointer("/body/scopes/0/variablesReference").and_then(|v| v.as_i64()) {
                                if var_ref > 0 {
                                    seq += 1;
                                    let vars_req = json!({
                                        "seq": seq,
                                        "type": "request",
                                        "command": "variables",
                                        "arguments": { "variablesReference": var_ref }
                                    });
                                    if let Ok(mut s) = stdin_for_reader.lock() {
                                        let _ = s.write_all(&encode_dap_frame(&vars_req));
                                        let _ = s.flush();
                                    }
                                }
                            }
                        } else if cmd_name == "variables" {
                            if let Some(arr) = msg.pointer("/body/variables").and_then(|v| v.as_array()) {
                                let mut parsed = Vec::new();
                                for v in arr.iter().take(40) {
                                    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                    let value = v.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                    let var_type = v.get("type").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                    if !name.starts_with("__") {
                                        parsed.push(VariableInfo { name, value, var_type });
                                    }
                                }
                                if let Ok(mut ev) = events.lock() {
                                    ev.push(DapEvent::Variables(parsed));
                                }
                            }
                        }
                    }
                    "event" => {
                        let ev_name = msg.get("event").and_then(|v| v.as_str()).unwrap_or("");
                        match ev_name {
                            "initialized" => {
                                if !bps.is_empty() {
                                    seq += 1;
                                    let bp_objs: Vec<Value> = bps.iter().map(|ln| json!({ "line": ln })).collect();
                                    let bp_req = json!({
                                        "seq": seq,
                                        "type": "request",
                                        "command": "setBreakpoints",
                                        "arguments": {
                                            "source": { "path": prog_str },
                                            "breakpoints": bp_objs
                                        }
                                    });
                                    if let Ok(mut s) = stdin_for_reader.lock() {
                                        let _ = s.write_all(&encode_dap_frame(&bp_req));
                                        let _ = s.flush();
                                    }
                                }
                                if !sent_config_done {
                                    sent_config_done = true;
                                    seq += 1;
                                    let done_req = json!({
                                        "seq": seq,
                                        "type": "request",
                                        "command": "configurationDone"
                                    });
                                    if let Ok(mut s) = stdin_for_reader.lock() {
                                        let _ = s.write_all(&encode_dap_frame(&done_req));
                                        let _ = s.flush();
                                    }
                                }
                            }
                            "stopped" => {
                                let reason = msg
                                    .pointer("/body/reason")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("paused")
                                    .to_string();
                                let tid = msg
                                    .pointer("/body/threadId")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(1);
                                seq += 1;
                                let stack_req = json!({
                                    "seq": seq,
                                    "type": "request",
                                    "command": "stackTrace",
                                    "arguments": { "threadId": tid, "startFrame": 0, "levels": 20 }
                                });
                                if let Ok(mut s) = stdin_for_reader.lock() {
                                    let _ = s.write_all(&encode_dap_frame(&stack_req));
                                    let _ = s.flush();
                                }
                                if let Ok(mut ev) = events.lock() {
                                    ev.push(DapEvent::Stopped { reason, thread_id: tid });
                                }
                            }
                            "output" => {
                                if let Some(text) = msg.pointer("/body/output").and_then(|v| v.as_str()) {
                                    if let Ok(mut ev) = events.lock() {
                                        ev.push(DapEvent::Output(text.to_string()));
                                    }
                                }
                            }
                            "terminated" | "exited" => {
                                if let Ok(mut ev) = events.lock() {
                                    ev.push(DapEvent::Terminated);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                ctx_out.request_repaint();
            }

            if let Ok(mut ev) = events.lock() {
                ev.push(DapEvent::Terminated);
            }
            ctx_out.request_repaint();
        });

        if let Some(err) = stderr {
            let ev_err = Arc::clone(&self.events);
            thread::spawn(move || {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut ev) = ev_err.lock() {
                        ev.push(DapEvent::Output(format!("{}\n", line)));
                    }
                }
            });
        }

        // Send DAP initialize handshake
        self.send_request(
            "initialize",
            json!({
                "clientID": "cube",
                "clientName": "Cube",
                "adapterID": ext,
                "linesStartAt1": true,
                "columnsStartAt1": true,
                "pathFormat": "path"
            }),
        );

        Ok(())
    }

    pub fn send_request(&mut self, command: &str, arguments: Value) {
        self.seq += 1;
        let req = json!({
            "seq": self.seq,
            "type": "request",
            "command": command,
            "arguments": arguments
        });
        if let Some(stdin) = &self.stdin {
            if let Ok(mut s) = stdin.lock() {
                let _ = s.write_all(&encode_dap_frame(&req));
                let _ = s.flush();
            }
        }
    }

    pub fn continue_exec(&mut self) {
        let tid = self.paused_thread_id;
        self.is_paused = false;
        self.paused_line = None;
        self.send_request("continue", json!({ "threadId": tid }));
    }

    pub fn step_over(&mut self) {
        let tid = self.paused_thread_id;
        self.is_paused = false;
        self.send_request("next", json!({ "threadId": tid }));
    }

    pub fn step_into(&mut self) {
        let tid = self.paused_thread_id;
        self.is_paused = false;
        self.send_request("stepIn", json!({ "threadId": tid }));
    }

    pub fn step_out(&mut self) {
        let tid = self.paused_thread_id;
        self.is_paused = false;
        self.send_request("stepOut", json!({ "threadId": tid }));
    }

    pub fn refresh_stack(&mut self) {
        let tid = self.paused_thread_id;
        self.send_request("stackTrace", json!({ "threadId": tid, "startFrame": 0, "levels": 20 }));
    }

    pub fn stop(&mut self) {
        if self.is_active {
            self.send_request("disconnect", json!({ "terminateDebuggee": true }));
        }
        if let Some(ch) = self.child.take() {
            if let Ok(mut c) = ch.lock() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        self.stdin = None;
        self.is_active = false;
        self.is_paused = false;
        self.paused_line = None;
    }

    pub fn poll(&mut self) {
        let drained: Vec<DapEvent> = if let Ok(mut ev) = self.events.lock() {
            ev.drain(..).collect()
        } else {
            return;
        };
        for ev in drained {
            match ev {
                DapEvent::Output(text) => {
                    self.log.push_str(&text);
                    if self.log.len() > 100_000 {
                        let cut = self.log.len() - 60_000;
                        self.log.drain(..cut);
                    }
                }
                DapEvent::Stopped { reason, thread_id } => {
                    self.is_paused = true;
                    self.paused_thread_id = thread_id;
                    self.log.push_str(&format!("[DAP] Stopped ({})\n", reason));
                }
                DapEvent::StackFrames(frames) => {
                    self.paused_line = frames.first().map(|f| f.line);
                    self.frames = frames;
                }
                DapEvent::Variables(vars) => {
                    self.variables = vars;
                }
                DapEvent::Terminated => {
                    self.is_active = false;
                    self.is_paused = false;
                    self.paused_line = None;
                    self.stdin = None;
                    self.log.push_str("[DAP] Session ended.\n");
                }
                DapEvent::Error(e) => {
                    self.log.push_str(&format!("{}\n", e));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_dap_frame_round_trip() {
        let msg = json!({ "seq": 1, "type": "request", "command": "initialize" });
        let bytes = encode_dap_frame(&msg);
        let mut cur = Cursor::new(bytes);
        let decoded = read_dap_frame(&mut cur).expect("should decode DAP frame");
        assert_eq!(decoded["command"], "initialize");
        assert_eq!(decoded["seq"], 1);
    }

    #[test]
    fn test_lazy_adapter_labels_cover_all_six_engines() {
        assert_eq!(DapSession::adapter_label_for_ext("rs"), Some("lldb-dap"));
        assert_eq!(DapSession::adapter_label_for_ext("go"), Some("dlv-dap"));
        assert_eq!(DapSession::adapter_label_for_ext("py"), Some("debugpy"));
        assert_eq!(DapSession::adapter_label_for_ext("js"), Some("js-debug"));
        assert_eq!(DapSession::adapter_label_for_ext("ts"), Some("js-debug"));
        assert_eq!(DapSession::adapter_label_for_ext("cs"), Some("netcoredbg"));
        assert_eq!(DapSession::adapter_label_for_ext("java"), Some("java-debug"));
        assert_eq!(DapSession::adapter_label_for_ext("txt"), None);
    }
}
