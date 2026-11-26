p = r"src\cli.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "Cmd::List | Cmd::Effects | Cmd::Use { .. } | Cmd::Anim { .. } | Cmd::Daemon { .. } => unreachable!(),"
assert old in s
s = s.replace(old, "Cmd::List | Cmd::Effects | Cmd::Use { .. } | Cmd::Anim { .. } | Cmd::Daemon { .. }\n        | Cmd::Autostart { .. } => unreachable!(),", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
