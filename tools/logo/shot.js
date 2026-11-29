// Renders B.html to B_alpha.png at 1.5x on a transparent background.
// Then crop to the visible pixels (see crop.py) to get assets/branding/logo.png.
const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 560 }, deviceScaleFactor: 1.5 });
  await p.goto('file://' + process.cwd() + '/B.html');
  await p.evaluate(() => document.fonts.ready);
  await p.waitForTimeout(500);
  await p.screenshot({ path: 'B_alpha.png', omitBackground: true });
  await b.close();
})();
