p = r"README.md"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "# Aura-rs\n\nASUS Aura 灯控的 Rust 重实现。"
assert old in s, "readme head"
s = s.replace(old, "# Aura-rs\n\n![aura-rs](docs/banner.png)\n\nASUS Aura 灯控的 Rust 重实现。", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("readme ok")
