p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = """            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sk.as_ptr(),
                v.as_ptr(),
                REG_SZ,
                cmd.as_ptr() as *const core::ffi::c_void,
                cb,
            ) == 0"""
assert old in s
s = s.replace(old, """            let rc = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sk.as_ptr(),
                v.as_ptr(),
                REG_SZ,
                cmd.as_ptr() as *const core::ffi::c_void,
                cb,
            );
            if rc != 0 {
                eprintln!("[ffi] RegSetKeyValueW rc={rc} key={RUN_KEY:?} value={RUN_VALUE:?} cmd={cmd:?}");
            }
            rc == 0""", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
