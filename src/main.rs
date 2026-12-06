mod icons;
mod niri;
mod style;
mod ui;

use std::env;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

fn sock_path() -> PathBuf {
    let dir = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(dir).join("niri-window-switcher.sock")
}

fn send_command(cmd: &str) -> bool {
    let Ok(mut stream) = UnixStream::connect(sock_path()) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    stream.write_all(cmd.as_bytes()).is_ok()
}

fn main() {
    let cmd = env::args().nth(1).unwrap_or_else(|| "toggle".to_string());
    if cmd == "daemon" {
        // Avoid GTK4 Vulkan swapchain stalls (VK_ERROR_OUT_OF_DATE_KHR) on layer-shell surfaces
        if env::var_os("GSK_RENDERER").is_none() {
            env::set_var("GSK_RENDERER", "cairo");
        }
        ui::run_daemon(sock_path());
        return;
    }

    if !send_command(&cmd) {
        if let Ok(exe) = env::current_exe() {
            let _ = Command::new(exe)
                .arg("daemon")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(50));
            if send_command(&cmd) {
                break;
            }
        }
    }
}