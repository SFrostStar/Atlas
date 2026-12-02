const fs = require('node:fs/promises');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const { setTimeout: delay } = require('node:timers/promises');
const { guard } = require('./release-updater.cjs');

const maxLoaderBytes = 50_000_000;

async function readIfPresent(file, maxBytes) {
  try {
    const stat = await fs.stat(file);
    return stat.isFile() && stat.size <= maxBytes ? await fs.readFile(file) : null;
  }
  catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

// The loader bundled in app.asar was verified as part of the same release.
async function refreshBootstrap(root, version, bundled) {
  const target = guard(root, path.join(root, 'Atlas-Launcher.exe'));
  const marker = guard(root, path.join(root, 'atlas-bootstrap-version.txt'));
  const isActive = async () =>
    (await readIfPresent(guard(root, marker), 64))?.toString('ascii').trim() === version;
  if (!(await isActive())) return false;
  const binary = await readIfPresent(bundled, maxLoaderBytes);
  if (!binary) return false;
  if (binary[0] !== 0x4d || binary[1] !== 0x5a) throw new Error('Invalid bundled Atlas loader.');
  const installed = await readIfPresent(target, maxLoaderBytes);
  if (installed?.equals(binary)) return false;
  const pending = guard(root, path.join(root, '.atlas-bootstrap-' + randomUUID() + '.tmp'));
  const output = await fs.open(pending, 'wx');
  try {
    try { await output.writeFile(binary); }
    finally { await output.close(); }
    for (let attempt = 0; ; attempt++) {
      if (!(await isActive())) return false;
      try {
        await fs.rename(pending, guard(root, target));
        return true;
      } catch (error) {
        // The previous loader can still be fading out while this window has opened.
        if (attempt === 15 || !['EBUSY', 'EPERM', 'EACCES'].includes(error.code)) throw error;
        await delay(250);
      }
    }
  } finally {
    await fs.unlink(pending).catch(error => { if (error.code !== 'ENOENT') throw error; });
  }
}

module.exports = { refreshBootstrap };
