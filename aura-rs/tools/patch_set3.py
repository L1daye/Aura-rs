import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
s = s.replace("Duration::from_millis(1000 / FPS)", "Duration::from_millis(1000 / self.fps)")
s = s.replace('format!("{FPS} fps")', 'format!("{} fps", self.fps)')
s = s.replace("            speed: Some(self.speed),\n            theme: Some(self.theme_idx),",
              "            speed: Some(self.speed),\n            fps: Some(self.fps),\n            theme: Some(self.theme_idx),", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
