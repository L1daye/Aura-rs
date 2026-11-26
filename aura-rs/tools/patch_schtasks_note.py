p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = """        .status()
        .map(|s| s.success())
        .unwrap_or_else(|e| {
            note(format!("schtasks 启动失败: {e}"));
            false
        })
}"""
assert old in s
new = """        .status()
        .map(|s| {
            if !s.success() {
                note(format!("schtasks {:?} 退出码 {:?}", args.first(), s.code()));
            }
            s.success()
        })
        .unwrap_or_else(|e| {
            note(format!("schtasks 启动失败: {e}"));
            false
        })
}"""
s = s.replace(old, new, 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
