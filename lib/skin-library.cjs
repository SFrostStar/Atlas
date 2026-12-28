const fs = require('node:fs');
const path = require('node:path');
const { createHash, randomUUID } = require('node:crypto');
const { guard } = require('./release-updater.cjs');

const MAX_BYTES = 1024 * 1024;
const MAX_SKINS = 100;
const INVALID = 'Выбери PNG-скин 64×64 или 64×32 до 1 МБ.';
const UNAVAILABLE = 'Не удалось открыть гардероб. Сохранённые файлы не изменены.';
const hash = png => createHash('sha256').update(png).digest('hex');
const validId = id => typeof id === 'string' && /^[0-9a-f]{64}$/.test(id);
const modelFor = (model, height) => model === 'classic' || (model === 'slim' && height === 64);
const validName = name => typeof name === 'string' && name.trim().length > 0 && name.length <= 48 && !/[\x00-\x1f\x7f]/.test(name);
const PNG = Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex');

function checkPng(data) {
  if (!(data instanceof Uint8Array) || data.length < 45 || data.length > MAX_BYTES) throw new Error(INVALID);
  const buffer = Buffer.from(data.buffer, data.byteOffset, data.byteLength);
  const height = buffer.readUInt32BE(20);
  if (!buffer.subarray(0, 16).equals(PNG) || buffer.readUInt32BE(16) !== 64 || ![32,64].includes(height)) throw new Error(INVALID);
  return height;
}

function decodeSkin(data, nativeImage) {
  const height = checkPng(data);
  let image = nativeImage.createFromBuffer(Buffer.from(data));
  if (image.isEmpty() || image.getSize().width !== 64 || image.getSize().height !== height) throw new Error(INVALID);
  // Classic arms use the two columns that the slim layout leaves transparent.
  const pixels = image.toBitmap();
  // Old skins with a solid, unused hat rectangle should keep the base face visible.
  if (height === 32 && !pixels.some((v, i) => i % 256 >= 128 && i % 4 === 3 && v < 128)) {
    for (let y = 0; y < 16; y++) pixels.fill(0, y * 256 + 128, y * 256 + 256);
    image = nativeImage.createFromBitmap(pixels, { width: 64, height });
  }
  const slim = height === 64 && [20, 52].every((y, i) => {
    for (let row = y; row < y + 12; row++) {
      for (let x = 54 - i * 8; x < 56 - i * 8; x++) if (pixels[(row * 64 + x) * 4 + 3]) return false;
    }
    return true;
  });
  // Only retain decoded pixels. The source file and its embedded metadata stay outside Atlas.
  return { png: image.toPNG(), model: slim ? 'slim' : 'classic' };
}

function item(png, name, model, builtin = false, source) {
  const height = checkPng(png);
  if (!validName(name) || !modelFor(model, height)) throw new Error(UNAVAILABLE);
  const catalog = typeof source?.id === 'string' && /^[0-9A-Za-z]{12}$/.test(source.id)
    ? { id: source.id, by: String(source.author || source.by || '').slice(0, 100), license: String(source.license || '').slice(0, 32) }
    : undefined;
  return { id: hash(png), name, model, builtin, catalog, height, url: 'data:image/png;base64,' + png.toString('base64') };
}

class SkinLibrary {
  constructor(dataRoot) {
    this.root = path.join(dataRoot, 'skins');
    this.items = [];
    this.profiles = new Map();
    try {
      this.file = guard(dataRoot, path.join(this.root, 'wardrobe.json'));
      for (const [name, model] of [['Ember', 'classic'], ['Glacier', 'classic'], ['Bloom', 'slim']]) {
        const png = fs.readFileSync(path.join(__dirname, '../assets/skins', name + '.png'));
        this.items.push(item(png, name, model, true));
      }
      if (!fs.existsSync(this.file)) return;
      const stat = fs.lstatSync(this.file);
      if (!stat.isFile() || stat.size > MAX_BYTES) throw new Error(UNAVAILABLE);
      const stored = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      if (stored.schema !== 1 || !Array.isArray(stored.items) || stored.items.length > MAX_SKINS ||
          !Array.isArray(stored.profiles)) throw new Error(UNAVAILABLE);
      for (const {id, name, model, catalog} of stored.items) {
        const file = this.pngPath(id);
        if (!fs.existsSync(file)) continue;
        const info = fs.lstatSync(file);
        if (!info.isFile() || info.size > MAX_BYTES) throw new Error(UNAVAILABLE);
        const skin = item(fs.readFileSync(file), name, model, false, catalog);
        if (skin.id !== id) throw new Error(UNAVAILABLE);
        this.items.unshift(skin);
      }
      for (const { accountId, id, model } of stored.profiles) {
        const skin = this.items.find(it => it.id === id);
        if (typeof accountId === 'string' && skin && modelFor(model, skin.height)) {
          this.materialize(skin);
          this.profiles.set(accountId, { id, model });
        }
      }
    } catch {
      this.profiles.clear();
      this.error = UNAVAILABLE;
    }
  }

  pngPath(id) {
    if (!validId(id)) throw new Error('Скин не найден.');
    return guard(this.root, path.join(this.root, id + '.png'));
  }

  materialize(skin) {
    const file = this.pngPath(skin.id);
    if (fs.existsSync(file)) return;
    fs.mkdirSync(this.root, { recursive: true });
    fs.writeFileSync(file, Buffer.from(skin.url.split(',')[1], 'base64'), { flag: 'wx', mode: 0o600 });
  }

  save(items, profiles) {
    if (this.error) throw new Error(this.error);
    const data = { schema: 1,
      items: items.filter(it => !it.builtin).map(({ id, name, model, catalog }) => ({ id, name, model, catalog })).reverse(),
      profiles: [...profiles].map(([accountId, skin]) => ({ accountId, ...skin })),
    };
    guard(this.root, this.file);
    fs.mkdirSync(this.root, { recursive: true });
    const temporary = this.file + '.' + randomUUID() + '.tmp';
    try {
      fs.writeFileSync(temporary, JSON.stringify(data), { flag: 'wx', mode: 0o600 });
      fs.renameSync(temporary, this.file);
    } finally { if (fs.existsSync(temporary)) fs.unlinkSync(temporary); }
    this.items = items;
    this.profiles = profiles;
  }

  list() {
    if (this.error) throw new Error(this.error);
    return this.items;
  }

  checkSpace() {
    if (this.list().filter(it => !it.builtin).length >= MAX_SKINS) throw new Error('В гардеробе уже 100 скинов. Удали один перед загрузкой.');
  }

  import(name, bytes, nativeImage, source) {
    if (this.error) throw new Error(this.error);
    const { png, model } = decodeSkin(bytes, nativeImage);
    const title = typeof name === 'string' && (source ? name : path.basename(name).replace(/\.png$/i, '')).trim().slice(0, 48);
    if (!validName(title)) throw new Error('Укажи название скина от 1 до 48 символов.');
    const skin = item(png, title, source?.model || model, false, source);
    const originalId = hash(bytes);
    const duplicate = this.items.find(it => it.id === skin.id || it.id === originalId);
    if (duplicate) {
      // Remember the catalogue entry even if this texture was first imported from a file.
      if (skin.catalog && !duplicate.builtin && !duplicate.catalog) {
        this.save(this.items.map(it => it === duplicate ? { ...it, model: skin.model, catalog: skin.catalog } : it), this.profiles);
      }
      return { id: duplicate.id, duplicate: true };
    }
    this.checkSpace();
    this.materialize(skin);
    this.save([skin, ...this.items], this.profiles);
    return { id: skin.id, duplicate: false };
  }

  apply(accountId, id, model) {
    const profiles = new Map(this.profiles);
    if (id === null) profiles.delete(accountId);
    else {
      const skin = this.list().find(it => it.id === id);
      if (!skin || !modelFor(model, skin.height)) throw new Error('Эта модель не подходит для скина.');
      this.materialize(skin);
      profiles.set(accountId, { id, model });
    }
    this.save(this.items, profiles);
  }

  pruneProfiles(accounts) {
    const ids = new Set(accounts.map(a => a.id));
    const kept = new Map([...this.profiles].filter(([id]) => ids.has(id)));
    if (kept.size !== this.profiles.size) this.save(this.items, kept);
  }

  edit(id, name) {
    const skin = this.list().find(it => it.id === id && !it.builtin);
    if (!skin) throw new Error('Скин не найден.');
    if (name === null) {
      if ([...this.profiles.values()].some(choice => choice.id === id)) throw new Error('Сначала сними скин со всех профилей.');
      const file = this.pngPath(id);
      this.save(this.items.filter(it => it !== skin), this.profiles);
      if (fs.existsSync(file)) fs.unlinkSync(file);
    } else {
      if (!validName(name)) throw new Error('Укажи название скина от 1 до 48 символов.');
      this.save(this.items.map(it => it === skin ? { ...skin, name: name.trim() } : it), this.profiles);
    }
  }

  choice(accountId) {
    const choice = this.profiles.get(accountId);
    if (!choice) return null;
    const skin = this.items.find(it => it.id === choice.id);
    return { ...choice, url: skin.url, catalogId: skin.catalog?.id };
  }

  gameSkin(accountId) {
    const choice = this.profiles.get(accountId);
    return choice && { skinId: choice.id, skinModel: choice.model, skinPath: this.pngPath(choice.id) };
  }
}

module.exports = { SkinLibrary, decodeSkin };
