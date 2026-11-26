// Final banner: flat ink, content left, one thin colour rule.
// alt: same, plus a bottom LED strip interpolated in RGB (no green detour).
import { createRequire } from 'module';
import fs from 'fs';

const require = createRequire('C:/Users/ldy16/.dsh/plugins-data/unslop/node_modules/');
const { chromium } = require('playwright');

const OUT = 'E:/test/aura-re/out/banners3/';
fs.mkdirSync(OUT, { recursive: true });

const HEAD = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><style>
  *{margin:0;padding:0;box-sizing:border-box}
  html,body{width:1280px;height:320px;overflow:hidden}
  body{background:#0b0d14;color:#eef0f5;
       font-family:"Segoe UI","Microsoft YaHei",system-ui,sans-serif;
       -webkit-font-smoothing:antialiased;position:relative}
  .icon{position:relative;width:104px;height:104px;flex:0 0 104px}
  .ring{position:absolute;inset:0;border-radius:50%;
    background:conic-gradient(from 210deg,#f0b462 0deg,#c96ba8 120deg,#5ea8ff 240deg,#f0b462 360deg);
    -webkit-mask:radial-gradient(circle,transparent 54%,#000 55.5%)}
  .blades{position:absolute;inset:0;border-radius:50%;
    background:conic-gradient(from 0deg,#242a36 0deg 66deg,transparent 66deg 120deg,
      #242a36 120deg 186deg,transparent 186deg 240deg,
      #242a36 240deg 306deg,transparent 306deg 360deg);
    -webkit-mask:radial-gradient(circle,#000 0 55%,transparent 56%)}
  .hub{position:absolute;left:50%;top:50%;width:16px;height:16px;margin:-8px 0 0 -8px;
    border-radius:50%;background:#f0b462}
  .word{font-size:76px;font-weight:600;letter-spacing:-0.025em;line-height:1;white-space:nowrap}
  .word .a{color:#f0b462}
  .sub{font-size:19px;color:#a3a9b8;letter-spacing:.01em;white-space:nowrap}
  .sub b{color:#eef0f5;font-weight:600}
  .rule{position:absolute;left:0;top:0;bottom:0;width:4px;
    background:linear-gradient(180deg,#f0b462,#c96ba8,#5ea8ff)}
</style></head><body>`;

const content = `
  <div class="rule"></div>
  <div style="height:100%;display:flex;align-items:center;padding:0 80px;gap:32px">
    <div class="icon"><div class="ring"></div><div class="blades"></div><div class="hub"></div></div>
    <div style="display:flex;flex-direction:column;gap:14px">
      <div class="word">aura<span class="a">-rs</span></div>
      <div class="sub">使用 <b>Rust</b> 重写的灯效控制软件 · 体积不到 <b>20 MB</b></div>
    </div>
  </div>`;

const final = HEAD + content + `</body></html>`;

const alt = HEAD + content + `
<div id="strip" style="position:absolute;left:0;right:0;bottom:0;height:34px;display:flex"></div>
<script>
  // amber -> magenta -> blue, interpolated in RGB so no green passes through.
  const stops = [[0xf0,0xb4,0x62],[0xc9,0x6b,0xa8],[0x5e,0xa8,0xff]];
  const mix = (t) => {
    const s = t * (stops.length - 1), i = Math.min(stops.length - 2, Math.floor(s)), f = s - i;
    return stops[i].map((c, k) => Math.round(c + (stops[i+1][k] - c) * f));
  };
  const strip = document.getElementById('strip');
  const N = 80;
  for (let i = 0; i < N; i++) {
    const t = i / (N - 1);
    const [r, g, b] = mix(t);
    // brightness follows a slow sweep: one crest travelling along the strip
    const v = 0.16 + 0.84 * Math.pow(Math.max(0, Math.sin(t * Math.PI - 0.15)), 1.6);
    const cell = document.createElement('div');
    cell.style.cssText = 'flex:1;height:100%;background:rgb(' +
      Math.round(r*v) + ',' + Math.round(g*v) + ',' + Math.round(b*v) + ')';
    strip.appendChild(cell);
  }
</script></body></html>`;

fs.writeFileSync(OUT + 'final.html', final, 'utf8');
fs.writeFileSync(OUT + 'alt-strip.html', alt, 'utf8');

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 320 }, deviceScaleFactor: 2 });
for (const n of ['final', 'alt-strip']) {
  await page.goto('file:///' + OUT + n + '.html');
  await page.waitForTimeout(200);
  await page.screenshot({ path: OUT + n + '.png' });
  console.log('shot', n);
}
await browser.close();