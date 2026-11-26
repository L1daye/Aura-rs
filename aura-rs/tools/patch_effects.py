import re
import sys

p = r"src\cli.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

old = re.search(
    r'            println!\("\\nsoftware animations \(streamed via 0x40\):"\);\n'
    r'            for name in \[.*?\] \{\n'
    r'                println!\("  \{name\}"\);\n'
    r'            \}\n',
    s,
    re.S,
)
if not old:
    print("FAIL: effects block not found")
    sys.exit(1)

new = (
    '            println!("\\nsoftware animations (streamed via 0x40):");\n'
    "            for (id, label) in Animation::names() {\n"
    '                println!("  {:<18} {}", id, label);\n'
    "            }\n"
    '            println!("\\nset one with `aura anim <name>`, or a firmware '
    'effect with `aura anim fw:<name>`");\n'
)
s = s[: old.start()] + new + s[old.end():]
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
