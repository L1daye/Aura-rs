"""1) Disable the modifier sliders for firmware effects, honestly.
2) Frame-rate field (60/120).
3) Autostart helpers in the registry.
"""

import sys


def patch(path, edits):
    s = open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n")
    for old, new, label in edits:
        if old not in s:
            print(f"FAIL {label}")
            sys.exit(1)
        s = s.replace(old, new, 1)
        print(f"ok   {label}")
    open(path, "w", encoding="utf-8", newline="\n").write(s)


# --- autostart registry helpers -------------------------------------------
patch(
    r"src\ffi.rs",
    [
        (
            "#[link(name = \"winmm\")]",
            '''const RUN_KEY: &str = "Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Run";
const RUN_VALUE: &str = "aura-rs";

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

/// Whether the app is registered to start with Windows (per user).
pub fn autostart_enabled() -> bool {
    registry_string(RUN_KEY, RUN_VALUE).is_some()
}

/// Register or remove `HKCU\\...\\Run\\aura-rs`. Per-user, so no elevation.
pub fn set_autostart(enable: bool) -> bool {
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const REG_SZ: u32 = 1;
    let sk = wide(RUN_KEY);
    let v = wide(RUN_VALUE);
    unsafe {
        if enable {
            let exe = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let cmd = wide(&format!("\\"{exe}\\" daemon"));
            let cb = (cmd.len() * 2) as u32;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sk.as_ptr(),
                v.as_ptr(),
                REG_SZ,
                cmd.as_ptr() as *const core::ffi::c_void,
                cb,
            ) == 0
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, sk.as_ptr(), v.as_ptr()) == 0
        }
    }
}

#[link(name = "winmm")]''',
            "autostart helpers",
        ),
    ],
)

# --- frame rate as state --------------------------------------------------
patch(
    r"src\gui.rs",
    [
        ("const FPS: u64 = 60;", "const DEFAULT_FPS: u64 = 60;", "fps const"),
        ("    speed: f32,\n    board: String,", "    speed: f32,\n    fps: u64,\n    settings_open: bool,\n    autostart: bool,\n    board: String,", "App fps/settings"),
        (
            "            speed: d.speed.unwrap_or(1.0),\n            board:",
            "            speed: d.speed.unwrap_or(1.0),\n            fps: DEFAULT_FPS,\n            settings_open: false,\n            autostart: crate::ffi::autostart_enabled(),\n            board:",
            "App fps init",
        ),
        (
            "            if self.last_send.elapsed() >= Duration::from_millis(1000 / FPS) {",
            "            if self.last_send.elapsed() >= Duration::from_millis(1000 / self.fps) {",
            "logic fps",
        ),
        (
            'Link::Direct { .. } => format!("{FPS} fps"),',
            'Link::Direct { .. } => format!("{} fps", self.fps),',
            "status fps",
        ),
        (
            "        ctx.request_repaint_after(Duration::from_millis(1000 / FPS));",
            "        ctx.request_repaint_after(Duration::from_millis(1000 / self.fps));",
            "repaint fps",
        ),
    ],
)
