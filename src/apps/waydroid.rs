// SPDX-License-Identifier: AGPL-3.0-or-later
//! Android apps through Waydroid. They appear in the drawer by themselves: it writes a .desktop file for each.

use crate::services::about::{read, run};
use std::path::Path;

/// It needs the binder driver.
fn kernel_ready() -> bool {
    Path::new("/dev/binder").exists()
        || Path::new("/dev/binderfs").exists()
        || read("/proc/filesystems").contains("binder")
        || !run(&["modinfo", "binder_linux"]).is_empty()
}

/// "kernel", "missing", "init", "sound", "stopped" or "running", and Android's version.
pub fn state() -> (&'static str, String) {
    if !kernel_ready() {
        return ("kernel", String::new());
    }
    if !std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("waydroid").is_file()))
    {
        return ("missing", String::new());
    }
    if !Path::new("/var/lib/waydroid/waydroid.cfg").exists() {
        return ("init", String::new());
    }
    let s = run(&["waydroid", "status"]);
    let get = |k: &str| {
        s.lines()
            .filter_map(|l| l.split_once(':'))
            .find(|l| l.0.trim().eq_ignore_ascii_case(k))
            .map_or("", |l| l.1.trim())
    };
    if get("Session") == "RUNNING" {
        return ("running", get("Android version").into());
    }
    // It hands Android this socket, and can't start when it isn't there.
    let pulse = std::env::var("PULSE_RUNTIME_PATH")
        .unwrap_or_else(|_| std::env::var("XDG_RUNTIME_DIR").unwrap_or_default() + "/pulse");
    (
        if Path::new(&pulse).join("native").exists() {
            "stopped"
        } else {
            "sound"
        },
        String::new(),
    )
}
