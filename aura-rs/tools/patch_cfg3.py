import sys
p = r"src\config.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
assert "pub theme: Option<usize>," in s
s = s.replace("pub theme: Option<usize>,", "pub theme: Option<usize>,\n    pub fps: Option<u64>,", 1)
assert '"theme" => d.theme = val.parse().ok(),' in s
s = s.replace('"theme" => d.theme = val.parse().ok(),', '"theme" => d.theme = val.parse().ok(),\n                "fps" => d.fps = val.parse().ok(),', 1)
s = s.replace('let text = format!("{text}theme={}\\n", d.theme.map(|v| v.to_string()).unwrap_or_default());',
              'let text = format!(\n        "{text}theme={}\\nfps={}\\n",\n        d.theme.map(|v| v.to_string()).unwrap_or_default(),\n        d.fps.map(|v| v.to_string()).unwrap_or_default()\n    );', 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("config ok")
