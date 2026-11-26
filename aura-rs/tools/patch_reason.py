p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = """                if self.autostart_failed {
                    ui.label(
                        RichText::new("写入失败：当前环境不允许创建计划任务，请以管理员运行 scripts\\\\install-daemon.ps1")
                            .size(11.0)
                            .color(Color32::from_rgb(0xe5, 0x48, 0x4d)),
                    );
                } else {"""
assert old in s, "red message anchor"
new = """                if self.autostart_failed {
                    let reason = crate::ffi::AUTOSTART_ERROR
                        .lock()
                        .ok()
                        .and_then(|g| g.clone())
                        .unwrap_or_else(|| "未知原因".to_string());
                    ui.label(
                        RichText::new(format!("写入失败：{reason}"))
                            .size(11.0)
                            .color(Color32::from_rgb(0xe5, 0x48, 0x4d)),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("可改用管理员运行 scripts\\\\install-daemon.ps1")
                            .size(11.0)
                            .color(MUTED),
                    );
                } else {"""
s = s.replace(old, new, 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("gui ok")

p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old2 = """fn note(msg: String) {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        match g.as_mut() {
            Some(prev) => {
                prev.push_str("；");
                prev.push_str(&msg);
            }
            None => *g = Some(msg),
        }
    }
}"""
assert old2 in s, "note anchor"
new2 = """fn note(msg: String) {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        match g.as_mut() {
            Some(prev) => {
                prev.push_str("；");
                prev.push_str(&msg);
            }
            None => *g = Some(msg),
        }
    }
    // Also keep a durable record next to the executable, so a failed attempt
    // can be diagnosed without reproducing it.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let line = format!("{} {msg}\\r\\n", now_stamp());
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("aura-autostart.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
    }
}

fn now_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("[{secs}]")
}"""
s = s.replace(old2, new2, 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ffi ok")
