use std::io::{BufRead, BufReader, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

#[derive(Debug, Clone)]
pub enum RunnerEvent {
    Output(String),
    Finished { exit_code: Option<i32>, elapsed_ms: u128 },
    Error(String),
}

type Events = Arc<Mutex<Vec<RunnerEvent>>>;

#[derive(Default)]
pub struct CodeRunner {
    pub output_log: String,
    pub is_running: bool,
    pub last_command: String,
    pub last_exit_code: Option<i32>,
    pub last_elapsed_ms: Option<u128>,
    /// Replaced on every run, so a stopped run can't write into the next one.
    events: Events,
    /// Process group of the current run.
    group: Option<u32>,
}

fn push(events: &Events, event: RunnerEvent, ctx: &eframe::egui::Context) {
    if let Ok(mut queue) = events.lock() {
        queue.push(event);
    }
    ctx.request_repaint();
}

/// Forwards output line by line. Invalid UTF-8 is replaced, not treated as the end.
fn forward(
    pipe: impl Read + Send + 'static,
    events: Events,
    ctx: eframe::egui::Context,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut line = Vec::new();
        while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
            let text = String::from_utf8_lossy(&line).into_owned();
            push(&events, RunnerEvent::Output(text), &ctx);
            line.clear();
        }
    })
}

impl CodeRunner {
    pub fn run_command(
        &mut self,
        command: String,
        cwd: Option<&Path>,
        clear_first: bool,
        ctx: eframe::egui::Context,
    ) {
        self.stop();
        if clear_first {
            self.output_log.clear();
        }
        self.last_command = command.clone();
        self.last_exit_code = None;
        self.last_elapsed_ms = None;
        self.events = Events::default();
        self.output_log.push_str(&format!("[Running] {command}\n"));

        #[cfg(unix)]
        let mut cmd = {
            let mut c = Command::new("bash");
            c.arg("-lc").arg(&command).process_group(0);
            c
        };
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("cmd");
            c.args(["/C", &command]);
            c
        };
        cmd.env("PYTHONUNBUFFERED", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let start = Instant::now();
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => {
                self.output_log.push_str(&format!("[Error] Failed to start process: {e}\n"));
                return;
            }
        };
        self.group = Some(child.id());
        self.is_running = true;

        let events = Arc::clone(&self.events);
        thread::spawn(move || {
            let out = child.stdout.take().map(|p| forward(p, events.clone(), ctx.clone()));
            let err = child.stderr.take().map(|p| forward(p, events.clone(), ctx.clone()));
            // Join the readers before reaping, so the group id stays reserved meanwhile
            for handle in [out, err].into_iter().flatten() {
                let _ = handle.join();
            }
            let event = match child.wait() {
                Ok(status) => RunnerEvent::Finished {
                    exit_code: status.code(),
                    elapsed_ms: start.elapsed().as_millis(),
                },
                Err(e) => RunnerEvent::Error(e.to_string()),
            };
            push(&events, event, &ctx);
        });
    }

    pub fn poll(&mut self) {
        let drained: Vec<RunnerEvent> = match self.events.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => return,
        };

        for event in drained {
            match event {
                RunnerEvent::Output(chunk) => {
                    self.output_log.push_str(&chunk);
                    // Cap the log to keep memory bounded on verbose runs
                    if self.output_log.len() > 180_000 {
                        let mut cut = self.output_log.len() - 120_000;
                        while !self.output_log.is_char_boundary(cut) {
                            cut += 1;
                        }
                        self.output_log.drain(..cut);
                    }
                }
                RunnerEvent::Finished { exit_code, elapsed_ms } => {
                    self.is_running = false;
                    self.group = None;
                    self.last_exit_code = exit_code;
                    self.last_elapsed_ms = Some(elapsed_ms);
                    let code = exit_code.map_or_else(|| "null".to_string(), |c| c.to_string());
                    let seconds = elapsed_ms as f64 / 1000.0;
                    self.output_log
                        .push_str(&format!("\n[Done] exited with code={code} in {seconds:.3} seconds\n\n"));
                }
                RunnerEvent::Error(err) => {
                    self.is_running = false;
                    self.group = None;
                    self.output_log.push_str(&format!("[Error] {err}\n"));
                }
            }
        }
    }

    pub fn stop(&mut self) {
        self.poll(); // keep output that already arrived
        let Some(group) = self.group.take() else {
            return;
        };
        #[cfg(unix)]
        let _ = Command::new("kill")
            .args(["-s", "KILL", "--", &format!("-{group}")])
            .status();
        #[cfg(windows)]
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &group.to_string()])
            .status();
        self.events = Events::default();
        self.is_running = false;
        self.output_log.push_str("\n[Done] stopped by user\n\n");
    }

    pub fn clear(&mut self) {
        self.output_log.clear();
        self.last_exit_code = None;
        self.last_elapsed_ms = None;
    }
}

impl Drop for CodeRunner {
    fn drop(&mut self) {
        self.stop();
    }
}
