const assert = require('node:assert/strict');
const launchGuiTest = require('./launch-gui-test.cjs');

(async () => {
  const { app, close } = await launchGuiTest();
  try {
    const page = await app.firstWindow();
    page.setDefaultTimeout(5000);
    await page.waitForSelector('#boot-splash', { state: 'detached' });
    await page.evaluate(async () => {
      function fixture(legacy) {
        const png = document.createElement('canvas');
        png.width = 64; png.height = legacy ? 32 : 64;
        const paint = png.getContext('2d');
        const fill = (x, y, w, h, color) => { paint.fillStyle = color; paint.fillRect(x, y, w, h); };
        fill(0, 0, 32, 16, '#ecbe9c');
        fill(10, 12, 1, 1, '#00ff00'); fill(13, 12, 1, 1, '#ff00ff');
        fill(0, 16, 64, 16, '#0066aa');
        fill(44, 20, 2, 12, '#ff0000');
        if (legacy) fill(32, 0, 32, 16, '#00ffff');
        else {
          fill(16, 48, 32, 16, '#557700');
          fill(40, 8, 8, 2, '#652817');
          fill(20, 36, 8, 12, '#f4eedc'); paint.clearRect(22, 36, 4, 12);
          fill(22, 45, 4, 1, '#ff000080'); fill(32, 36, 8, 12, '#0000ff');
          fill(40, 32, 16, 13, '#f4eedc'); fill(48, 48, 16, 13, '#f4eedc');
          fill(0, 45, 16, 1, '#ff8000'); fill(0, 61, 16, 1, '#ff8000');
        }
        return png.toDataURL();
      }
      const canvas = document.body.appendChild(document.createElement('canvas'));
      canvas.style.cssText = 'position:fixed;left:80px;top:80px;z-index:100000;width:220px;height:380px';
      canvas.id = 'preview-test';
      canvas.tabIndex = 0;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      const pixel = (x, y) => ctx.getImageData((110 + x * 10) * devicePixelRatio, (190 + y * 10) * devicePixelRatio, 1, 1).data;
      const check = (ok, label) => { if (!ok) throw new Error('Skin preview: ' + label); };
      for (const type of ['classic', 'slim', 'legacy']) {
        const legacy = type === 'legacy';
        const preview = AtlasSkinPreview.mount(canvas, fixture(legacy), legacy ? 'classic' : type);
        check(await preview.ready, 'decode ' + type);
        preview.rotate(-26, -10);
        await new Promise(requestAnimationFrame);
        check(canvas.width === Math.round(devicePixelRatio * 220), 'DPI');
        check(pixel(-2.1, -11.5)[1] > 200 && pixel(0.8, -11.5)[2] > 200, 'unmirrored eyes');
        check(pixel(0, -2)[2] > 150 && pixel(0, -2)[0] === 0, 'open jacket');
        if (legacy) {
          check(pixel(0, -15)[0] > 190, 'clear opaque legacy hat');
          check(pixel(-8, 2.5)[0] > 200 && pixel(8, 2.5)[0] > 200 && pixel(6, 2.5)[0] === 0, 'mirrored arms');
        } else {
          check(pixel(0, -15)[0] < 125 && pixel(-3, -2)[0] > 200, 'hair and jacket');
          const stripe = pixel(0, 1.6);
          check(stripe[0] > 110 && stripe[0] < 140 && stripe[2] > 70 && stripe[3] === 255, 'translucent layer');
          check(pixel(-6, -2)[0] > 200 && pixel(6, -2)[0] > 200, 'sleeves');
          check((pixel(8, -2)[3] > 0) === (type === 'classic'), 'arm width');
          check(pixel(2.5, 13.6)[0] > 200 && pixel(-2.5, 13.6)[0] > 200, 'pants');
          preview.rotate(180);
          await new Promise(requestAnimationFrame);
          check(pixel(0, -2)[2] > 225 && pixel(0, -2)[0] === 0, 'back jacket and depth');
        }
        preview.destroy();
      }
      const broken = AtlasSkinPreview.mount(canvas, 'data:image/png;base64,AA==', 'classic');
      check(!await broken.ready, 'invalid PNG');
      broken.destroy();
      const cancelled = AtlasSkinPreview.mount(canvas, fixture(true), 'classic');
      cancelled.destroy();
      check(!await cancelled.ready, 'cancel pending decode');
      window.testSkin = AtlasSkinPreview.mount(canvas, fixture(false), 'classic');
      check(await testSkin.ready, 'remount');
    });
    const canvas = page.locator('#preview-test');
    const snapshot = () => canvas.evaluate(async c => { await new Promise(requestAnimationFrame); return c.toDataURL(); });
    const original = await snapshot();
    await page.mouse.move(190, 225);
    await page.mouse.down();
    await page.mouse.move(370, 250, { steps: 3 });
    await page.mouse.up();
    assert.ok(await snapshot() !== original, 'drag past edge');
    await canvas.press('Home');
    assert.ok(await snapshot() === original, 'reset');
    await page.evaluate(() => testSkin.destroy());
    await canvas.press('ArrowLeft');
    assert.ok(await snapshot() === original, 'destroy detaches controls');
    console.log('PASS skin preview: UVs, layers, arm models, legacy, rotation, pointer capture and cleanup.');
  } finally { await close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
