p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

start = s.index("/// Autostart state, whichever mechanism took.")
end = s.index('#[link(name = "winmm")]')
new = '''/// `%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\aura-rs.cmd`
fn startup_cmd() -> Option<std::path::PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let mut p = std::path::PathBuf::from(appdata);
    p.push("Microsoft");
    p.push("Windows");
    p.push("Start Menu");
    p.push("Programs");
    p.push("Startup");
    p.push("aura-rs.cmd");
    Some(p)
}

fn startup_write() -> bool {
    let Some(path) = startup_cmd() else { return false };
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let body = format!("@echo off\\r\\nstart \\"\\" \\"{exe}\\" daemon\\r\\n");
    match std::fs::write(&path, body) {
        Ok(()) => path.exists(),
        Err(e) => {
            note(format!("启动文件夹写入失败: {e}"));
            false
        }
    }
}

fn startup_present() -> bool {
    startup_cmd().map(|p| p.exists()).unwrap_or(false)
}

fn startup_remove() {
    if let Some(p) = startup_cmd() {
        let _ = std::fs::remove_file(p);
    }
}

/// Autostart state, whichever mechanism took.
pub fn autostart_enabled() -> bool {
    startup_present() || run_key_present() || task_present()
}

/// Register or remove autostart.
///
/// Three mechanisms because they need different rights: a script in the user's
/// Startup folder needs nothing, `HKCU\\...\\Run` needs nothing but can be
/// refused by policy, and a root-folder `ONLOGON` task needs elevation. Cheapest
/// first, first success wins, so the checkbox behaves the same whether the app
/// was double-clicked or launched from an elevated shell.
pub fn set_autostart(enable: bool) -> bool {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        *g = None;
    }
    if enable {
        if startup_write() {
            return true;
        }
        if run_key_write() && run_key_present() {
            return true;
        }
        if schtasks(&[
            "/Create",
            "/TN",
            TASK_NAME,
            "/TR",
            &format!(
                "\\"{}\\" daemon",
                std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            ),
            "/SC",
            "ONLOGON",
            "/F",
        ]) && task_present()
        {
            return true;
        }
        false
    } else {
        startup_remove();
        run_key_delete();
        schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]);
        !autostart_enabled()
    }
}

'''
s = s[:start] + new + s[end:]
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
