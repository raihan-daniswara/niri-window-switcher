use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct FocusTimestamp {
    pub secs: u64,
    pub nanos: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NiriWorkspace {
    pub id: u64,
    pub idx: u32,
    pub name: Option<String>,
    pub output: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_focused: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct NiriWindowLayout {
    pub pos_in_scrolling_layout: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NiriWindow {
    pub id: u64,
    pub title: Option<String>,
    pub app_id: Option<String>,
    pub workspace_id: Option<u64>,
    #[serde(default)]
    pub is_focused: bool,
    #[serde(default)]
    pub layout: NiriWindowLayout,
    pub focus_timestamp: Option<FocusTimestamp>,
}

fn run_msg(args: &[&str]) -> String {
    Command::new("niri")
        .arg("msg")
        .args(args)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn action(args: &[&str]) {
    let mut full = Vec::with_capacity(args.len() + 1);
    full.push("action");
    full.extend_from_slice(args);
    let _ = run_msg(&full);
}

pub fn fetch_workspaces() -> Vec<NiriWorkspace> {
    let raw = run_msg(&["--json", "workspaces"]);
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn fetch_windows() -> Vec<NiriWindow> {
    let raw = run_msg(&["--json", "windows"]);
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn sort_windows(mut wins: Vec<NiriWindow>) -> Vec<NiriWindow> {
    wins.sort_by_key(|w| match w.layout.pos_in_scrolling_layout {
        Some((col, row)) => (0u8, col, row, w.id),
        None => (1u8, u32::MAX, u32::MAX, w.id),
    });
    wins
}

/// Listen to `niri msg --json event-stream` in a background thread and send
/// focused window IDs so the switcher can maintain exact MRU history.
pub fn spawn_focus_watcher(tx: async_channel::Sender<u64>) {
    thread::spawn(move || loop {
        let child = Command::new("niri")
            .args(["msg", "--json", "event-stream"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();

        if let Ok(mut proc) = child {
            if let Some(stdout) = proc.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) {
                        if let Some(id) = val
                            .get("WindowFocusChanged")
                            .and_then(|ev| ev.get("id"))
                            .and_then(|v| v.as_u64())
                        {
                            let _ = tx.send_blocking(id);
                        }
                    }
                }
            }
            let _ = proc.wait();
        }
        thread::sleep(Duration::from_secs(1));
    });
}
