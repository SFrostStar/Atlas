'use strict';

// https://mosaicary.com/developers — public listings, no Atlas account data.
const API = 'https://mosaicary.com/api/skins';
const PAGE_SIZE = 24;
const INVALID = 'Некорректный запрос к каталогу скинов.';
const UNAVAILABLE = 'Каталог скинов недоступен. Проверь подключение и попробуй снова.';
const LIMITED = 'Mosaicary временно ограничил запросы. Попробуй позже.';
const MISSING = 'Скин недоступен. Обнови каталог.';
const PNG = Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex');

function listUrl(options) {
  if (!options || typeof options !== 'object' || Array.isArray(options)) throw new Error(INVALID);
  const { query = '', page = 1, sort = 'popular', category = '', arms = '' } = options;
  if (typeof query !== 'string' || query.length > 100 || /[\x00-\x1f\x7f]/.test(query)
      || !Number.isSafeInteger(page) || page < 1 || page > 1_000_000
      || !['popular', 'new', 'downloads'].includes(sort)
      || !['', 'girls', 'boys', 'characters', 'creatures'].includes(category)
      || !['', 'classic', 'slim'].includes(arms)) throw new Error(INVALID);
  const params = new URLSearchParams({ size: '64', per: PAGE_SIZE, sort, page });
  if (query.trim()) params.set('q', query.trim());
  if (arms) params.set('arms', arms);
  if (category) params.set('category', category);
  return `${API}?${params}`;
}

function label(value) {
  if (typeof value !== 'string') return null;
  return value.replace(/[\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/g, '').trim().slice(0, 48) || null;
}

function entry(raw) {
  if (!raw || typeof raw.id !== 'string' || !/^[a-zA-Z0-9]{12}$/.test(raw.id)
      || raw.width !== 64 || ![32,64].includes(raw.height)
      || !['classic','slim'].includes(raw.arms)) return null;
  const { id, height, picture } = raw;
  // Only accept the documented versioned image for this ID. Never follow arbitrary API links.
  const prefix = `${API}/${id}/render.png`;
  if (typeof picture !== 'string' || !picture.startsWith(prefix)
      || !/^(?:\?v=[a-zA-Z0-9._-]{1,48})?$/.test(picture.slice(prefix.length))) return null;
  const by = raw.authorUnknown ? null : label(raw.by);
  const skin = { id, height, name: label(raw.name) || by || id, by,
    author: raw.found || raw.authorUnknown ? null : label(raw.author?.name) || by,
    license: label(raw.license), model: height === 32 ? 'classic' : raw.arms };
  return { skin, picture };
}

function remember(map, key, value, limit) {
  map.delete(key);
  map.set(key, value);
  if (map.size > limit) map.delete(map.keys().next().value);
  return value;
}

class SkinCatalog {
  constructor({ version, fetch = globalThis.fetch }) {
    this.fetch = fetch;
    this.userAgent = `AtlasLauncher/${version} (+https://github.com/SFrostStar/Atlas)`;
    this.pages = new Map();
    this.known = new Map();
    this.images = new Map();
    this.previews = new Map();
    this.pending = new Map();
    this.active = 0;
    this.waiting = [];
  }

  async read(url, mime, limit) {
    let status;
    try {
      const reply = await this.fetch(url, {
        headers: { 'User-Agent': this.userAgent, Accept: mime },
        signal: AbortSignal.timeout(10000), credentials: 'omit', redirect: 'error',
      });
      status = reply.status;
      if (status !== 200 || reply.headers.get('content-type')?.split(';')[0].trim().toLowerCase() !== mime
          || Number(reply.headers.get('content-length')) > limit) {
        await reply.body?.cancel();
        throw new Error();
      }
      const chunks = [];
      let size = 0;
      for await (const chunk of reply.body) {
        size += chunk.length;
        if (size > limit) throw new Error();
        chunks.push(chunk);
      }
      return Buffer.concat(chunks, size);
    } catch {
      throw new Error(status === 429 ? LIMITED : status === 404 ? MISSING : UNAVAILABLE);
    }
  }

  async list(options = {}) {
    const url = listUrl(options);
    let page = this.pages.get(url);
    if (!page || page.until <= Date.now()) {
      const bytes = await this.read(url, 'application/json', 256 * 1024);
      let data;
      try { data = JSON.parse(bytes.toString('utf8')); }
      catch { throw new Error(UNAVAILABLE); }
      if (!data || !Number.isSafeInteger(data.total) || data.total < 0 || data.page !== (options.page ?? 1)
          || !Number.isSafeInteger(data.pages) || data.pages < 0
          || !Array.isArray(data.skins) || data.skins.length > PAGE_SIZE) throw new Error(UNAVAILABLE);
      const entries = data.skins.map(entry).filter(Boolean);
      if (!entries.length && data.skins.length) throw new Error(UNAVAILABLE);
      page = remember(this.pages, url, { total: data.total, page: data.page, pages: data.pages,
        entries, until: Date.now() + 60000 }, 12);
    }
    for (const row of page.entries) remember(this.known, row.skin.id, row, 24 * PAGE_SIZE);
    return { total: page.total, page: page.page, pages: page.pages, skins: page.entries.map(row => row.skin) };
  }

  async png(url, width, height) {
    const bytes = await this.read(url, 'image/png', width === 64 ? 1024 * 1024 : 300 * 1024);
    if (bytes.length < 45 || !bytes.subarray(0, 16).equals(PNG)
        || bytes.readUInt32BE(16) !== width || bytes.readUInt32BE(20) !== height) throw new Error(MISSING);
    return bytes;
  }

  async picture(id) {
    const url = this.known.get(id)?.picture;
    if (!url) throw new Error(MISSING);
    if (this.images.has(url)) return this.images.get(url);
    if (this.pending.has(url)) return this.pending.get(url);
    if (this.waiting.length >= 48) throw new Error(LIMITED);
    const task = this.loadPicture(url);
    this.pending.set(url, task);
    try { return await task; }
    finally { this.pending.delete(url); }
  }

  async loadPicture(url) {
    if (this.active < 5) this.active++;
    else await new Promise(resolve => this.waiting.push(resolve));
    try {
      const bytes = await this.png(url, 256, 256);
      return remember(this.images, url, 'data:image/png;base64,' + bytes.toString('base64'), 96);
    } finally {
      const next = this.waiting.shift();
      if (next) next();
      else this.active--;
    }
  }

  async texture(id, forView) {
    const entry = this.known.get(id);
    if (!entry) throw new Error(MISSING);
    if (typeof forView !== 'boolean') throw new Error(INVALID);
    const { skin, picture } = entry;
    if (forView && this.previews.has(picture)) return { skin, bytes: this.previews.get(picture) };
    // Mosaicary counts a file against the user's daily allowance only when they put it on.
    const url = `${API}/${id}.png${forView ? '?for=view' : ''}`;
    const bytes = await this.png(url, 64, skin.height);
    if (forView) remember(this.previews, picture, bytes, 12);
    return { skin, bytes };
  }
}

module.exports = { SkinCatalog };
