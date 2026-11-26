p = r"src\ffi.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
s = s.replace("            None => *g = Some(msg),", "            None => *g = Some(msg.clone()),", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
