// Real Electron PNG decoding, IPC, local wardrobe and renderer. No remote requests.
const assert = require('node:assert/strict');
const launch = require('./launch-gui-test.cjs');

(async () => {
  const { app, close } = await launch();
  try {
    const page = await app.firstWindow();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.waitForSelector('#boot-splash', {state:'detached'});
    const { legacy, bad, modern } = await app.evaluate(({ app, nativeImage }) => {
      const load = process.getBuiltinModule('module').createRequire(app.getAppPath() + '/package.json');
      const { SkinCatalog } = load('./lib/skin-catalog.cjs');
      const png = (width, height) => nativeImage.createFromBitmap(Buffer.alloc(width * height * 4, 255), {width, height}).toPNG();
      const id = 'Demo01234567';
      const root = 'https://mosaicary.com/api/skins';
      const texture = png(64, 64);
      const picture = root + '/' + id + '/render.png?v=1';
      globalThis.downloads = 0;
      SkinCatalog.prototype.read = async function (url) {
        if (url === picture) return png(256, 256);
        if (url === root + '/' + id + '.png?for=view') return texture;
        if (url === root + '/' + id + '.png') { globalThis.downloads++; return texture; }
        const {searchParams} = new URL(url);
        if (searchParams.get('q') === 'offline') throw new Error('Скин недоступен. Обнови каталог.');
        const skins = searchParams.get('q') ? [] : [
          {id, name:'Test <demo>', by:'Sample', picture, width:64, height:64, arms:'slim'},
        ];
        return Buffer.from(JSON.stringify({total:skins.length, page:1, pages:1, skins}));
      };
      return {legacy:[...png(64, 32)], bad:[...png(128, 128)], modern:[...texture]};
    });
    const check = () => page.evaluate(async () => {
      const data = await window.atlas.getState();
      return data.accounts.accounts.find(a => a.id === data.accounts.selectedId).skin;
    });
    const click = selector => page.locator(selector).click();
    const local = '[data-skin-tab=local]';
    const catalog = '[data-skin-tab=catalog]';
    const upload = (bytes, name) => page.locator('#skin-upload').setInputFiles({name, mimeType:'image/png', buffer:Buffer.from(bytes)});
    const apply = '[data-skin-action=apply]';
    await click('.nav-item[data-page=skins]');
    await page.waitForSelector('.catalog-image.ready');
    assert.equal(await page.locator('.catalog-preview strong').textContent(), 'Test <demo>');
    await click('.catalog-preview');
    await page.waitForSelector('#skin-inspect canvas:visible');
    assert.equal(await app.evaluate(()=>globalThis.downloads), 0);
    await page.keyboard.press('Escape');
    await click(local);
    await page.waitForSelector('.skin-choice');
    await upload(modern,'Personal name.png');
    await page.locator('#skin-name').filter({hasText:'Personal name'}).waitFor();
    await click(catalog);
    await click('.skin-card [data-wear]');
    await page.waitForSelector('.skin-card .equipped');
    assert.equal((await check()).model,'slim');
    assert.equal(await app.evaluate(()=>globalThis.downloads), 1);
    await click(local);
    await page.waitForSelector('#skin-list .equipped');
    assert.equal(await page.locator('#skin-name').textContent(),'Personal name');
    assert.equal(await page.locator('.skin-choice').count(),4);
    await upload(modern,'duplicate.png');
    await page.getByText('Этот скин уже есть в гардеробе.').waitFor();
    assert.equal(await page.locator('.skin-choice').count(),4);
    await click('[data-skin-action=delete]');
    await page.getByText('Сначала сними скин со всех профилей.').waitFor();
    await click('[data-skin-action=clear]');
    await page.waitForSelector('#skin-list .equipped',{state:'detached'});
    assert.equal(await check(),null);
    await click(catalog);
    await click('.skin-card [data-wear]');
    await page.waitForSelector('.skin-card .equipped');
    assert.equal(await app.evaluate(()=>globalThis.downloads),1,'Reusing a saved texture consumes no download quota.');
    await click(local);
    await upload(bad,'invalid.png');
    await page.getByText('Выбери PNG-скин 64×64 или 64×32 до 1 МБ.').waitFor();
    await upload(legacy,'Classic.png');
    await page.locator('#skin-name').filter({hasText:'Classic'}).waitFor();
    assert.ok(await page.locator('[data-skin-model=slim]').isDisabled());
    await click('[data-skin-action=rename]');
    await page.locator('#skin-form input').fill('Edited');
    await click('#skin-form [type=submit]');
    await page.locator('#skin-name').filter({hasText:'Edited'}).waitFor();
    await click(apply);
    await page.locator('.skin-choice').filter({hasText:'Edited'}).locator('.equipped').waitFor();
    assert.equal((await check()).model,'classic');
    await click('[data-skin-action=clear]');
    await page.waitForSelector('#skin-list .equipped',{state:'detached'});
    await click('[data-skin-action=delete]');
    await click('#skin-form [type=submit]');
    await page.waitForSelector('#skin-dialog',{state:'hidden'});
    assert.equal(await page.locator('.skin-choice').count(),4);

    await click('.nav-item[data-page=settings]');
    await page.locator('[data-setting=language]').selectOption('en');
    await page.waitForSelector('html[lang=en]');
    await click('#profile-button');
    await click('.picker-wardrobe');
    await page.waitForSelector('.skin-choice');
    assert.equal(await page.locator('#wardrobe h1').innerText(),'Skins');
    await click(catalog);
    const search = page.locator('.catalog-filters input');
    assert.equal(await search.getAttribute('placeholder'),'Search by skin or player name');
    await search.fill('nothing');
    await search.press('Enter');
    await page.getByText('No skins match these filters.').waitFor();
    await click('[data-retry=reset]');
    await page.waitForSelector('.skin-card [data-wear]');
    assert.equal(await search.inputValue(),'');
    await search.fill('offline');
    await search.press('Enter');
    await page.waitForSelector('[data-retry=retry]');
    await click(local);
    await page.locator('.skin-choice').filter({hasText:'Personal name'}).click();
    await click(apply);
    await page.waitForSelector('#skin-list .equipped');
    assert.equal((await check()).catalogId,'Demo01234567');
    await click('.nav-item[data-page=home]');
    assert.equal(await page.locator('#support-notice').count(),1);
    assert.deepEqual(errors,[]);
    console.log('PASS: one-click wardrobe, previews, local reuse, legacy PNG, edit, removal, validation, search, offline mode and RU/EN.');
  } finally { await close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
