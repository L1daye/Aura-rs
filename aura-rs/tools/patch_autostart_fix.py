import re, sys
p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

start = s.index("/// Whether the app is registered to start with Windows (per user).")
end = s.index('#[link(name = "winmm")]')
new = '''/// Whether autostart is registered (per-user scheduled task).
pub fn autostart_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Register or remove the logon task.
///
/// A scheduled task is used instead of the `Run` key: writing that key from
/// this binary is refused with ERROR_ACCESS_DENIED (rc=5) even though the same
/// write succeeds from reg.exe in the same session, and schtasks gives us a
/// state we can query back.
pub fn set_autostart(enable: bool) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new("schtasks");
    if enable {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        cmd.args([
            "/Create",
            "/TN",
            TASK_NAME,
            "/TR",
            &format!("\\"{exe}\\" daemon"),
            "/SC",
            "ONLOGON",
            "/F",
        ]);
    } else {
        cmd.args(["/Delete", "/TN", TASK_NAME, "/F"]);
    }
    let ok = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    ok
}

'''
s = s[:start] + new + s[end:]
s = s.replace('const RUN_VALUE: &str = "aura-rs";', 'const TASK_NAME: &str = "aura-rs";', 1)
# drop the now-unused Run constants and imports
s = s.replace('const RUN_KEY: &str = "Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Run";\n', '', 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
