const fs = require('node:fs/promises');
const path = require('node:path');
const { tmpdir } = require('node:os');
const { execFileSync } = require('node:child_process');
const { randomUUID } = require('node:crypto');
const { archiveNativeSource } = require('./native-source.cjs');

(async () => {
  const { packager } = await import('@electron/packager');
  const root = path.resolve(__dirname, '..');
  const out = process.argv[2] ? path.resolve(process.argv[2]) : path.join(root, 'dist');
  const { version } = require('../package.json');
  const archive = path.join(out, `Atlas-${version}-Native-Source.zip`);
  const pending = `${archive}.${randomUUID()}.tmp`;
  await fs.mkdir(out, { recursive: true });
  let bootstrapDirectory;
  let bootstrap;
  try {
    const source = await archiveNativeSource(root, pending, version);
    if (process.platform === 'win32') {
      bootstrapDirectory = await fs.mkdtemp(path.join(tmpdir(), 'atlas-package-loader-'));
      execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
        path.join(__dirname, 'Build-Bootstrap.ps1'), '-OutputDirectory', bootstrapDirectory],
      { windowsHide: true, stdio: 'inherit' });
      bootstrap = path.join(bootstrapDirectory, 'Atlas-Launcher.exe');
    }
    const outputs = await packager({
      dir: root, name: 'Atlas Launcher', platform: 'win32', arch: 'x64',
      icon: path.join(root, 'assets/atlas-launcher.ico'), out, overwrite: true,
      asar: true, prune: true,
      afterCopy: [async ({ buildPath }) => {
        await fs.writeFile(path.join(buildPath, 'native-source.json'), JSON.stringify(source) + '\n');
        if (bootstrap) await fs.copyFile(bootstrap, path.join(buildPath, 'atlas-bootstrap.exe'));
      }],
      electronZipDir: process.env.ATLAS_ELECTRON_ZIP_DIR || undefined,
      ignore: [
        /^\/(engine|data|dist|docs|scripts|tests|work|tools|runtime|bundle|bootstrap|versions|website|native-source)(\/|$)/,
        /^\/(Atlas-Launcher\.exe|atlas-bootstrap-version\.txt|atlas-bootstrap\.lock|native-source\.json|Atlas-[\d.]+-Native-Source\.zip)$/i,
        /^\/\./,
        /^\/[^/]+\.(lnk|cmd|md|png)$/i,
        /^\/src\/[^/]+\.cmd$/i,
        /^\/(options(?:of)?\.txt|(?:atlas|horizon)-(?:extras|graphics|player|controller)\.txt|(?:atlas|horizon)-shaders\.toml)$/i,
        /^\/(atlas-ports\.json|mod-catalog\.json|(?:atlas|horizon)-mods\.txt)$/i,
        /^\/(accounts.*|launcher\.json|session\.json|control\.json|credentials\.json|tokens\.json)$/i,
        /^\/[^/]+\.(log|tmp|bak|dmp|stackdump)$/i,
      ],
    });
    await fs.rename(pending, archive);
    for (const output of outputs) console.log(output);
    console.log(archive);
  } finally {
    await fs.unlink(pending).catch(error => { if (error.code !== 'ENOENT') throw error; });
    if (bootstrapDirectory) {
      await fs.unlink(path.join(bootstrapDirectory, 'Atlas-Launcher.exe'))
        .catch(error => { if (error.code !== 'ENOENT') throw error; });
      await fs.rmdir(bootstrapDirectory);
    }
  }
})().catch(error => { console.error(error.message); process.exitCode = 1; });
