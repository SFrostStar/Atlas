'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { crc32, deflateSync } = require('node:zlib');
const { SkinCatalog } = require('../lib/skin-catalog.cjs');

const base = 'https://mosaicary.com/api/skins';
const id = 'A1b2C3d4E5f6';
const row = (id, changes = {}) => ({
  id, width: 64, height: 64, arms: 'slim', name: 'Alpine', by: 'Creator',
  author: { name: 'Creator', url: 'https://example.org' }, license: 'cc-by',
  picture: `${base}/${id}/render.png?v=0.3`,
  png: 'https://example.org/do-not-follow', ...changes,
});
const page = (skins, extra) => Response.json({ total: skins.length, page: 1, pages: 1, skins, ...extra });
const client = fetch => new SkinCatalog({ version: '1.4.4', fetch });

function png(width = 64, height = width) {
  const int = n => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; };
  const chunk = (type, data = Buffer.alloc(0)) => {
    const bytes = Buffer.concat([Buffer.from(type), data]);
    return Buffer.concat([int(data.length), bytes, int(crc32(bytes))]);
  };
  return Buffer.concat([
    Buffer.from('89504e470d0a1a0a', 'hex'),
    chunk('IHDR', Buffer.concat([int(width), int(height), Buffer.from([8,6,0,0,0])])),
    chunk('IDAT', deflateSync(Buffer.alloc((4 * width + 1) * height))), chunk('IEND'),
  ]);
}
const image = bytes => new Response(bytes, { headers: { 'Content-Type': 'image/png' } });

test('Mosaicary filters, privacy, author metadata, one-minute page cache and a separate on-wear request', async t => {
  t.mock.timers.enable({ apis: ['Date'], now: 1000 });
  const requests = [];
  const catalog = client(async (url, options) => {
    requests.push({ url, options });
    if (url.startsWith(base + '?')) return page([row(id)]);
    if (url.endsWith('/render.png?v=0.3')) return image(png(256));
    return image(png());
  });
  const filters = { query: '  рыцарь & /?  ', category:'boys', arms:'slim', sort:'downloads' };
  const result = await catalog.list(filters);
  assert.deepEqual(result.skins, [{ id, height:64, name:'Alpine', model:'slim', by:'Creator', author:'Creator', license:'cc-by' }]);
  assert.deepEqual(Object.fromEntries(new URL(requests[0].url).searchParams),
    { q:'рыцарь & /?', size:'64', per:'24', sort:'downloads', page:'1', category:'boys', arms:'slim' });
  t.mock.timers.tick(59999);
  await catalog.list(filters);
  assert.equal(requests.length, 1);
  t.mock.timers.tick(1);
  await catalog.list(filters);
  assert.equal(requests.length, 2);
  const previews = await Promise.all([catalog.picture(id), catalog.picture(id)]);
  assert.equal(previews[0], 'data:image/png;base64,' + png(256).toString('base64'));
  assert.equal(previews[1], await catalog.picture(id));
  assert.deepEqual((await catalog.texture(id,true)).bytes, png());
  await catalog.texture(id,true);
  await catalog.texture(id,false);
  assert.deepEqual(requests.slice(2).map(r => r.url), [row(id).picture, `${base}/${id}.png?for=view`, `${base}/${id}.png`]);
  for (const { options } of requests) {
    assert.equal(options.redirect, 'error');
    assert.equal(options.credentials, 'omit');
    assert.ok(options.signal instanceof AbortSignal);
    assert.deepEqual(Object.keys(options.headers).sort(), ['Accept','User-Agent']);
    assert.equal(options.headers['User-Agent'], 'AtlasLauncher/1.4.4 (+https://github.com/SFrostStar/Atlas)');
  }
});

test('rejects malformed filters and unknown skins without networking, filters unsafe response fields', async () => {
  let calls = 0;
  const catalog = client(async () => {
    calls++;
    return page([
      row('ABCDEFGHIJKL', { picture: 'https://localhost/private' }),
      row('abcdefgh1234', { width: 512 }), row('../bad'),
      row(id, { name: 'Snow\u0000\u202eflake', height:32, found:true, by:'Viewer', license:null }),
    ]);
  });
  for (const options of [null, [], { query:'x'.repeat(101) }, { query:[] }, { page:0 }, { page:1.2 },
    { page:'1' }, { arms:'../../' }, { category:'aaa' }, { sort:'bogus' }]) {
    await assert.rejects(catalog.list(options), /Некорректный/);
  }
  await assert.rejects(catalog.texture(id, false), /Скин недоступен/);
  assert.equal(calls, 0);
  const result = await catalog.list();
  assert.deepEqual(result.skins, [{ id, height:32, model:'classic', by:'Viewer', author:null, name:'Snowflake', license:null }]);
  await assert.rejects(catalog.picture('ABCDEFGHIJKL'), /Скин недоступен/);
  await assert.rejects(catalog.texture(id), /Некорректный/);
  assert.equal(calls, 1);
});

test('picture queue has at most five downloads, releases on failure, permits retry', async () => {
  const rows = Array.from({ length:12 }, (_, i) => row(String(i).padStart(12,'0')));
  let active = 0, peak = 0, first = true;
  const img = png(256);
  const catalog = client(async url => {
    if (url.startsWith(base + '?')) return page(rows);
    const fail = first;
    first = false;
    peak = Math.max(peak, ++active);
    await new Promise(resolve => setImmediate(resolve));
    active--;
    return fail ? new Response('', { status:429 }) : image(img);
  });
  await catalog.list();
  const results = await Promise.allSettled(rows.map(item => catalog.picture(item.id)));
  assert.equal(peak, 5);
  assert.match(results[0].reason.message, /временно ограничил/);
  assert.equal(results.filter(r => r.status === 'fulfilled').length, 11);
  assert.match(await catalog.picture(rows[0].id), /^data:image\/png/);
});

test('bad, oversized and redirected replies fail locally and are never cached', async () => {
  const failures = [
    () => new Response('bad JSON', { headers: { 'content-type':'application/json' } }),
    () => page(Array(25).fill(row(id))), () => page([], { total:-1 }), () => page([], { page:3 }),
    () => new Response('x'.repeat(262145), { headers: { 'content-type':'application/json' } }),
    () => Response.redirect('https://example.org'), () => { throw Error('do not leak internals'); },
  ];
  const catalog = client(async url => {
    if (failures.length) return failures.shift()();
    if (url.startsWith(base + '?')) return page([row(id)]);
    return image(png(64,32));
  });
  while (failures.length) await assert.rejects(catalog.list(), /Каталог скинов недоступен/);
  await catalog.list();
  for (const reply of [new Response('', {status:404}), image(Buffer.from('x')), image(png(128))]) {
    failures.push(() => reply);
    await assert.rejects(catalog.picture(id), /Скин недоступен/);
  }
  await assert.rejects(catalog.texture(id,true), /Скин недоступен/);
});
