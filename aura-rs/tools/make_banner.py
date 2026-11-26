import os

TEMPLATE = """<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<style>
  * {{ margin:0; padding:0; box-sizing:border-box; }}
  html,body {{ width:1280px; height:320px; overflow:hidden; }}
  body {{
    background:#0b0d14;
    font-family:"Segoe UI","Microsoft YaHei",system-ui,sans-serif;
    color:#eef0f5;
    position:relative;
  }}
  /* one soft wash of the palette, right side, nothing else coloured */
  .glow {{
    position:absolute; inset:-40% -10% -40% 40%;
    background:radial-gradient(closest-side, {glow} 0%, transparent 72%);
    opacity:.55;
    filter:blur(6px);
  }}
  .row {{
    position:relative; height:100%;
    display:flex; align-items:center; gap:34px;
    padding:0 76px;
  }}
  /* icon: gradient ring, three dark blades, lit hub */
  .icon {{ position:relative; width:104px; height:104px; flex:0 0 104px; }}
  .ring {{
    position:absolute; inset:0; border-radius:50%;
    background:conic-gradient(from 210deg,
      #f0b462 0deg, #c96ba8 120deg, #5ea8ff 240deg, #f0b462 360deg);
    -webkit-mask:radial-gradient(circle, transparent 54%, #000 55.5%);
  }}
  .blades {{
    position:absolute; inset:0; border-radius:50%;
    background:conic-gradient(from 0deg,
      #242a36 0deg 66deg, transparent 66deg 120deg,
      #242a36 120deg 186deg, transparent 186deg 240deg,
      #242a36 240deg 306deg, transparent 306deg 360deg);
    -webkit-mask:radial-gradient(circle, #000 0 55%, transparent 56%);
  }}
  .hub {{
    position:absolute; left:50%; top:50%; width:16px; height:16px;
    margin:-8px 0 0 -8px; border-radius:50%; background:#f0b462;
  }}
  .text {{ display:flex; flex-direction:column; gap:14px; }}
  .word {{
    font-size:78px; font-weight:600; letter-spacing:-0.025em; line-height:1;
    white-space:nowrap;
  }}
  .word .accent {{ color:{accent}; }}
  .sub {{ font-size:20px; color:#a3a9b8; letter-spacing:0.01em; }}
  .sub b {{ color:#eef0f5; font-weight:600; }}
</style>
</head>
<body>
  <div class="glow"></div>
  <div class="row">
    <div class="icon">
      <div class="ring"></div>
      <div class="blades"></div>
      <div class="hub"></div>
    </div>
    <div class="text">
      <div class="word">aura<span class="accent">-rs</span></div>
      <div class="sub">使用 <b>Rust</b> 重写的灯效控制软件 · 体积不到 <b>20 MB</b></div>
    </div>
  </div>
</body>
</html>
"""

PALETTES = [
    ("lilies", "#9db8d8", "#1d2a3a"),
    ("sunrise", "#e88b52", "#3a2416"),
    ("wheat", "#d6bb63", "#332c14"),
    ("mist", "#86b8a4", "#16302a"),
]

out = r"E:\test\aura-re\out\banners"
os.makedirs(out, exist_ok=True)
for name, accent, glow in PALETTES:
    html = TEMPLATE.format(accent=accent, glow=glow)
    path = os.path.join(out, f"banner-{name}.html")
    with open(path, "w", encoding="utf-8") as f:
        f.write(html)
    print("wrote", path)