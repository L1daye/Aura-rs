p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
s = s.replace("""fn note(msg: String) {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        *g = Some(msg);
    }
}""",
"""fn note(msg: String) {
    if let Ok(mut g) = AUTOSTART_ERROR.lock() {
        match g.as_mut() {
            Some(prev) => {
                prev.push_str("；");
                prev.push_str(&msg);
            }
            None => *g = Some(msg),
        }
    }
}""", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("note() 改为累加")
