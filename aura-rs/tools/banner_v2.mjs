// Three banner directions. No blurred washes: every pixel is either the
// wordmark, the icon, or an actual frame of the lighting engine.
import { createRequire } from 'module';
import fs from 'fs';

const require = createRequire('C:/Users/ldy16/.dsh/plugins-data/unslop/node_modules/');
const { chromium } = require('playwright');

const OUT = 'E:/test/aura-re/out/banners2/';
fs.mkdirSync(OUT, { recursive: true });

const HEAD = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><style>
  *{margin:0;padding:0;box-sizing:border-box}
  html,body{width:1280px;height:320px;overflow:hidden}
  body{background:#0b0d14;color:#eef0f5;
       font-family:"Segoe UI","Microsoft YaHei",system-ui,sans-serif;
       -webkit-font-smoothing:antialiased}
  .icon{position:relative;width:96px;height:96px;flex:0 0 96px}
  .ring{position:absolute;inset:0;border-radius:50%;
    background:conic-gradient(from 210deg,#f0b462 0deg,#c96ba8 120deg,#5ea8ff 240deg,#f0b462 360deg);
    -webkit-mask:radial-gradient(circle,transparent 54%,#000 55.5%)}
  .blades{position:absolute;inset:0;border-radius:50%;
    background:conic-gradient(from 0deg,#242a36 0deg 66deg,transparent 66deg 120deg,
      #242a36 120deg 186deg,transparent 186deg 240deg,
      #242a36 240deg 306deg,transparent 306deg 360deg);
    -webkit-mask:radial-gradient(circle,#000 0 55%,transparent 56%)}
  .hub{position:absolute;left:50%;top:50%;width:15px;height:15px;margin:-7.5px 0 0 -7.5px;
    border-radius:50%;background:#f0b462}
  .word{font-size:74px;font-weight:600;letter-spacing:-0.025em;line-height:1;white-space:nowrap}
  .word .a{color:#f0b462}
  .sub{font-size:19px;color:#a3a9b8;letter-spacing:.01em;white-space:nowrap}
  .sub b{color:#eef0f5;font-weight:600}
  .dot{width:18px;height:18px;border-radius:50%}
</style></head><body>`;

// V1 — the strip sits on the right, showing a real chase frame.
const v1 = HEAD + `
<div style="height:100%;display:flex;align-items:center;padding:0 72px;gap:30px">
  <div class="icon"><div class="ring"></div><div class="blades"></div><div class="hub"></div></div>
  <div style="display:flex;flex-direction:column;gap:13px">
    <div class="word">aura<span class="a">-rs</span></div>
    <div class="sub">使用 <b>Rust</b> 重写的灯效控制软件 · 体积不到 <b>20 MB</b></div>
  </div>
  <div style="margin-left:auto;display:flex;align-items:center;gap:16px">
    <!-- one frame of the chase: bright head, tail fading into the ink -->
    <div class="dot" style="background:#f0b462"></div>
    <div class="dot" style="background:#e39445"></div>
    <div class="dot" style="background:#c96ba8"></div>
    <div class="dot" style="background:#8f7fc0"></div>
    <div class="dot" style="background:#5ea8ff"></div>
    <div class="dot" style="background:#3d6fae"></div>
    <div class="dot" style="background:#2b4568"></div>
    <div class="dot" style="background:#22303f"></div>
    <div class="dot" style="background:#1b202a"></div>
  </div>
</div></body></html>`;

// V2 — a full-width addressable strip along the bottom edge.
const v2 = HEAD + `
<div style="height:100%;display:flex;flex-direction:column;justify-content:center;padding:0 72px 42px;gap:13px">
  <div style="display:flex;align-items:center;gap:30px">
    <div class="icon"><div class="ring"></div><div class="blades"></div><div class="hub"></div></div>
    <div style="display:flex;flex-direction:column;gap:13px">
      <div class="word">aura<span class="a">-rs</span></div>
      <div class="sub">使用 <b>Rust</b> 重写的灯效控制软件 · 体积不到 <b>20 MB</b></div>
    </div>
  </div>
</div>
<div id="strip" style="position:absolute;left:0;right:0;bottom:0;height:56px;
     display:flex;align-items:center;gap:0;padding:0"></div>
<script>
  // A real sine sweep across the strip, drawn as discrete cells.
  const strip = document.getElementById('strip');
  const N = 64;
  strip.style.padding = '0 0';
  for (let i = 0; i < N; i++) {
    const cell = document.createElement('div');
    const t = i / N;
    const v = Math.pow(Math.max(0, Math.sin(t * Math.PI * 2.2 - 0.4)), 2.4);
    // hue walks amber -> magenta -> blue along the strip
    const h = 32 + t * 190;
    cell.style.cssText = 'flex:1;height:100%;' +
      'background:hsl(' + h + ', ' + (28 + v * 55) + '%, ' + (9 + v * 48) + '%)';
    strip.appendChild(cell);
  }
</script></body></html>`;

// V3 — quiet: content only, one hairline of colour at the left edge.
const v3 = HEAD + `
<div style="position:absolute;left:0;top:0;bottom:0;width:6px;
  background:linear-gradient(180deg,#f0b462,#c96ba8,#5ea8ff)"></div>
<div style="height:100%;display:flex;align-items:center;padding:0 72px 0 78px;gap:30px">
  <div class="icon"><div class="ring"></div><div class="blades"></div><div class="hub"></div></div>
  <div style="display:flex;flex-direction:column;gap:13px">
    <div class="word">aura<span class="a">-rs</span></div>
    <div class="sub">使用 <b>Rust</b> 重写的灯效控制软件 · 体积不到 <b>20 MB</b></div>
  </div>
</div></body></html>`;

for (const [name, html] of [['v1-strip-right', v1], ['v2-strip-bottom', v2], ['v3-quiet', v3]]) {
  fs.writeFileSync(OUT + name + '.html', html, 'utf8');
}

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 320 }, deviceScaleFactor: 2 });
for (const n of ['v1-strip-right', 'v2-strip-bottom', 'v3-quiet']) {
  await page.goto('file:///' + OUT + n + '.html');
  await page.waitForTimeout(200);
  await page.screenshot({ path: OUT + n + '.png' });
  console.log('shot', n);
}
await browser.close();