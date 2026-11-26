"""Board model from the registry, shown in the hardware block."""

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


patch(
    r"src\ffi.rs",
    [
        (
            '#[link(name = "winmm")]',
            '''/// Read a REG_SZ value. Used for the SMBIOS strings Windows already
/// parsed, so the GUI can name the board without pulling in WMI.
pub fn registry_string(subkey: &str, value: &str) -> Option<String> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: usize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            ty: *mut u32,
            data: *mut core::ffi::c_void,
            cb: *mut u32,
        ) -> i32;
    }
    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;

    let sk = wide(subkey);
    let v = wide(value);
    let mut buf = [0u16; 512];
    let mut cb = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sk.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_SZ,
            core::ptr::null_mut(),
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut cb,
        )
    };
    if rc != 0 {
        return None;
    }
    let s = from_wide(&buf);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[link(name = "winmm")]''',
            "registry_string",
        ),
    ],
)

patch(
    r"src\gui.rs",
    [
        (
            "    speed: f32,\n    link: Link,\n}",
            "    speed: f32,\n    board: String,\n    link: Link,\n}",
            "App.board",
        ),
        (
            "            speed: d.speed.unwrap_or(1.0),\n            link,",
            "            speed: d.speed.unwrap_or(1.0),\n            board: crate::ffi::registry_string(\n                \"HARDWARE\\\\DESCRIPTION\\\\System\\\\BIOS\",\n                \"BaseBoardProduct\",\n            )\n            .unwrap_or_default(),\n            link,",
            "App.board init",
        ),
        (
            '        kv(ui, "固件", &fw);',
            '        kv(ui, "固件", &fw);\n        if !self.board.is_empty() {\n            kv(ui, "主板", &self.board);\n        }',
            "hardware row",
        ),
    ],
)
