p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
dup = '''const TASK_NAME: &str = "aura-rs";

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

const RUN_KEY: &str = "Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Run";'''
assert dup in s, "dup block not found"
s = s.replace(dup, 'const RUN_KEY: &str = "Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Run";', 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
