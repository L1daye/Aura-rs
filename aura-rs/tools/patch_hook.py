import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "            settings_open: false,"
assert old in s
s = s.replace(old, "            settings_open: std::env::var_os(\"AURA_OPEN_SETTINGS\").is_some(),", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
