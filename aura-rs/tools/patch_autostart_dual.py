import sys
p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

start = s.index("/// Whether autostart is registered (per-user scheduled task).")
end = s.index('#[link(name = "winmm")]')
new = '''const RUN_KEY: &str = "Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Run";
const RUN_VALUE: &str = "aura-rs";
const TASK_NAME: &str = "aura-rs";

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(
        hkey: usize,
        subkey: *const u16,
        value: *const u16,
        ty: u32,
        data: *const core::ffi::c_void,
        cb: u32,
    ) -> i32;
    fn RegDeleteKeyValueW(hkey: usize, subkey: *const u16, value: *const u16) -> i32;
}

fn run_key_present() -> bool {
    registry_string(RUN_KEY, RUN_VALUE).is_some()
}

fn run_key_write() -> bool {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const REG_SZ: u32 = 1;
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let cmd = wide(&format!("\\"{exe}\\" daemon"));
    let sk = wide(RUN_KEY);
    let v = wide(RUN_VALUE);
    let cb = (cmd.len() * 2) as u32;
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            v.as_ptr(),
            REG_SZ,
            cmd.as_ptr() as *const core::ffi::c_void,
            cb,
        )
    };
    rc == 0
}

fn run_key_delete() -> bool {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    let sk = wide(RUN_KEY);
    let v = wide(RUN_VALUE);
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, sk.as_ptr(), v.as_ptr()) == 0 }
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn task_present() -> bool {
    schtasks(&["/Query", "/TN", TASK_NAME])
}

/// Autostart state, whichever mechanism took.
pub fn autostart_enabled() -> bool {
    run_key_present() || task_present()
}

/// Register or remove autostart.
///
/// Two mechanisms because the two run without the same rights: writing
/// `HKCU\\...\\Run` needs no elevation but can be refused by policy, while a
/// root-folder `ONLOGON` task needs elevation. Try the cheap one first and fall
/// back, so the checkbox works whether the app was double-clicked or launched
/// from an elevated shell.
pub fn set_autostart(enable: bool) -> bool {
    if enable {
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
        ]) {
            return task_present();
        }
        false
    } else {
        run_key_delete();
        schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]);
        !autostart_enabled()
    }
}

'''
s = s[:start] + new + s[end:]
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
