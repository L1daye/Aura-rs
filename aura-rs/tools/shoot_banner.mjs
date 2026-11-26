// Render the banner HTML files to PNG with the Playwright build that ships
// with the unslop plugin (Chromium is already installed there).
import { createRequire } from 'module';

const require = createRequire('C:/Users/ldy16/.dsh/plugins-data/unslop/node_modules/');
const { chromium } = require('playwright');

const dir = 'E:/test/aura-re/out/banners/';
const names = ['lilies', 'sunrise', 'wheat', 'mist'];

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 320 }, deviceScaleFactor: 2 });
for (const n of names) {
  await page.goto('file:///' + dir + `banner-${n}.html`);
  await page.waitForTimeout(250);
  await page.screenshot({ path: dir + `banner-${n}.png` });
  console.log('shot', n);
}
await browser.close();