p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

s = s.replace('const TASK_NAME: &str = "aura-rs";',
 'const TASK_NAME: &str = "aura-rs";\n\n/// Last failure reason, so callers can show something better than "failed".\npub static AUTOSTART_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);\n\nfn note(msg: String) {\n    if let Ok(mut g) = AUTOSTART_ERROR.lock() {\n        *g = Some(msg);\n    }\n}', 1)

s = s.replace("""    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            v.as_ptr(),
            REG_SZ,
            cmd.as_ptr() as *const core::ffi::c_void,
            cb,
        )
    };
    rc == 0""",
"""    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sk.as_ptr(),
            v.as_ptr(),
            REG_SZ,
            cmd.as_ptr() as *const core::ffi::c_void,
            cb,
        )
    };
    if rc != 0 && rc != 5 {
        note(format!("RegSetKeyValueW rc={rc}"));
    } else if rc == 5 {
        note("RegSetKeyValueW 拒绝访问(5)".to_string());
    }
    rc == 0""", 1)

s = s.replace("""        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}""",
"""        .status()
        .map(|s| s.success())
        .unwrap_or_else(|e| {
            note(format!("schtasks 启动失败: {e}"));
            false
        })
}""", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
