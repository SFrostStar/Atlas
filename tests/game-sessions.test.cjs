const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { EventEmitter } = require('node:events');
const { PassThrough } = require('node:stream');
const { LauncherStore } = require('../lib/launcher-store.cjs');
const { GameSessions } = require('../lib/game-sessions.cjs');

function fixture(t, overrides = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-sessions-test-'));
  const store = new LauncherStore(root, { appData: path.join(root, 'appdata') });
  fs.mkdirSync(path.dirname(store.atlasRuntime), { recursive: true });
  fs.writeFileSync(store.atlasRuntime, 'test-runtime');
  fs.writeFileSync(path.join(path.dirname(store.atlasRuntime), 'atlas-ctl.exe'), 'test-helper');
  store.saveSettings({ runtimePath: store.atlasRuntime });
  const resources = path.join(path.dirname(store.atlasRuntime), '.local', 'atlas-client', '26.3');
  for (const name of ['assets', 'data']) fs.mkdirSync(path.join(resources, name), { recursive: true });
  const spawned = [];
  const calls = [];
  const logs = [];
  let pid = 5000;
  let manager;
  const spawn = (executable, args, options) => {
    if (overrides.spawnThrows) throw new Error('native spawn failed');
    const child = new EventEmitter();
    Object.assign(child, { pid: ++pid, stdout: new PassThrough(), stderr: new PassThrough(), exitCode: null });
    child.kill = () => { throw new Error('Must never force-kill an open game'); };
    spawned.push({ executable, args, options, child });
    if (overrides.spawnError) process.nextTick(() => child.emit('error', new Error('asynchronous native spawn failed')));
    else if (!overrides.noSpawn) process.nextTick(() => child.emit('spawn'));
    return child;
  };
  const execFile = async (executable, args, options) => {
    calls.push({ executable, args, options });
    const socket = args[args.indexOf('--socket') + 1];
    const record = [...manager.sessions.values()].find(session => session.socketPath === socket || String(session.child.pid) === args[1]);
    assert.ok(record, 'stop targets one managed session');
    if (overrides.controlFailure && args.includes('--socket')) throw new Error('control unavailable');
    if (!overrides.neverExit) setImmediate(() => { record.child.exitCode = 0; record.child.emit('close', 0); });
    return { stdout: '{"ok":true}\n', stderr: '' };
  };
  manager = new GameSessions(store, { spawn, execFile, now: overrides.now, prepareAccount: overrides.prepareAccount,
    prepareRuntime: overrides.prepareRuntime, getAccounts: overrides.getAccounts,
    accountActions: overrides.accountActions, builtinAccountSwitch: overrides.builtinAccountSwitch,
    onLog: (message, level) => logs.push({message,level}), stopTimeoutMs: 80, startTimeoutMs: 20 });
  t.after(async () => {
    for (const record of manager.sessions.values()) record.child.emit('close', 0);
    await new Promise(resolve => setTimeout(resolve, 20));
    const expectedPrefix = path.join(path.resolve(os.tmpdir()), 'atlas-sessions-test-');
    if (!path.resolve(root).startsWith(expectedPrefix)) throw new Error('Unsafe cleanup');
    fs.rmSync(root, { recursive: true, force: true });
  });
  return { root, store, manager, spawned, calls, logs };
}

test('native account switch uses the built client and a private per-window broker for public profile details', async t => {
  const profiles = [{id:'first',type:'local',name:'First'}, {id:'second',type:'local',name:'Second',vault:'private'}];
  const { manager, spawned, store } = fixture(t, {
    prepareRuntime: async () => ({ executable: 'test-native-atlas.exe', mods: new Set(['ias']) }),
    getAccounts: () => ({ selectedId:'first', accounts:profiles }),
    prepareAccount: async (_home, id) => {
      assert.equal(id, 'first');
      return { args:['--name', 'First'], cleanup:async()=>{} };
    },
  });
  await manager.launch('atlas');
  assert.equal(spawned[0].executable, 'test-native-atlas.exe');
  const env = spawned[0].options.env;
  assert.ok(env.ATLAS_ACCOUNT_SWITCH_FILE.startsWith(path.join(store.dataRoot,'control') + path.sep));
  const catalog = JSON.parse(fs.readFileSync(env.ATLAS_ACCOUNT_SWITCH_FILE,'utf8'));
  assert.equal(catalog.currentId, 'first');
  assert.deepEqual(catalog.accounts[1], {id:'second', type:'local', name:'Second'});
  fs.writeFileSync(env.ATLAS_ACCOUNT_SWITCH_REQUEST, JSON.stringify({ requestId:'knownrequest', accountId:'second' }));
  const until = Date.now() + 2000;
  while (!fs.existsSync(env.ATLAS_ACCOUNT_SWITCH_REPLY) && Date.now() < until) {
    await new Promise(resolve => setTimeout(resolve, 30));
  }
  assert.deepEqual(JSON.parse(fs.readFileSync(env.ATLAS_ACCOUNT_SWITCH_REPLY,'utf8')),
    {requestId:'knownrequest', name:'Second'});
  assert.equal(spawned.length, 1, 'switching does not relaunch the game');
});

test('wardrobe selection follows the local account and never puts textures in the account list', async t => {
  const { SkinLibrary } = require('../lib/skin-library.cjs');
  const profiles = [{id:'first',type:'local',name:'First'}, {id:'second',type:'local',name:'Second'}];
  const { manager, spawned, store } = fixture(t, {
    builtinAccountSwitch: () => true,
    getAccounts: () => ({ selectedId:'first', accounts:profiles }),
    prepareAccount: async () => ({ args:[], cleanup:async()=>{} }),
  });
  const skins = manager.skins = new SkinLibrary(store.dataRoot);
  const [classic,,slim] = skins.list();
  skins.apply('first', classic.id, 'classic');
  skins.apply('second', slim.id, 'slim');
  await manager.launch('atlas');
  const env = spawned[0].options.env;
  assert.equal(env.ATLAS_SKIN_ROOT, skins.root);
  assert.equal(env.ATLAS_OFFLINE_SKIN, skins.pngPath(classic.id));
  assert.equal(env.ATLAS_OFFLINE_SKIN_MODEL, 'classic');
  const list = JSON.parse(fs.readFileSync(env.ATLAS_ACCOUNT_SWITCH_FILE, 'utf8'));
  assert.deepEqual(list.accounts[1], {...profiles[1],skinId:slim.id,skinModel:'slim'});
  fs.writeFileSync(env.ATLAS_ACCOUNT_SWITCH_REQUEST, JSON.stringify({requestId:'switch-skins',accountId:'second'}));
  const until = Date.now() + 2000;
  while (!fs.existsSync(env.ATLAS_ACCOUNT_SWITCH_REPLY) && Date.now() < until) {
    await new Promise(resolve => setTimeout(resolve, 30));
  }
  const reply = JSON.parse(fs.readFileSync(env.ATLAS_ACCOUNT_SWITCH_REPLY,'utf8'));
  assert.equal(reply.skinPath, skins.pngPath(slim.id));
  assert.equal(reply.skinModel, 'slim');
});

test('built-in account switcher manages profiles without compiling or relaunching the game', async t => {
  let accounts;
  const actions = Object.fromEntries(['addLocal', 'editLocal', 'remove', 'move'].map(key => [key, (...args) => accounts[key](...args)]));
  const { manager, spawned, store } = fixture(t, {
    builtinAccountSwitch: id => id === 'atlas',
    prepareRuntime: async (_home, builtIn) => { assert.equal(builtIn, true); return null; },
    getAccounts: () => accounts.snapshot(),
    accountActions: actions,
  });
  const { AccountManager } = require('../lib/account-manager.cjs');
  accounts = new AccountManager({ dataRoot: store.dataRoot });
  const initial = accounts.snapshot().selectedId;
  await manager.launch('atlas');
  const env = spawned[0].options.env;
  const request = env.ATLAS_ACCOUNT_SWITCH_REQUEST, reply = env.ATLAS_ACCOUNT_SWITCH_REPLY;
  const catalog = () => JSON.parse(fs.readFileSync(env.ATLAS_ACCOUNT_SWITCH_FILE, 'utf8'));
  async function send(requestId, payload) {
    fs.writeFileSync(request, JSON.stringify({ requestId, ...payload }));
    for (let tries = 0; tries < 40; tries++) {
      if (fs.existsSync(reply)) {
        const result = JSON.parse(fs.readFileSync(reply, 'utf8'));
        if (result.requestId === requestId) return result;
      }
      await new Promise(resolve => setTimeout(resolve, 50));
    }
    assert.fail('No account bridge reply');
  }
  const added = await send('add', { action: 'add', name: 'Second' });
  assert.ok(added.accountId);
  assert.equal(accounts.snapshot().selectedId, initial);
  assert.equal(catalog().currentId, initial);
  await send('edit', { action: 'edit', accountId: added.accountId, name: 'Changed' });
  await send('move', { action: 'move', accountId: added.accountId, direction: -1 });
  assert.deepEqual(catalog().accounts.map(row => row.id), [added.accountId, initial]);
  const switched = await send('login', { action: 'switch', accountId: added.accountId, offline: true });
  assert.equal(switched.name, 'Changed');
  assert.equal(catalog().currentId, added.accountId);
  assert.equal((await send('signin', { action: 'microsoft' })).error, 'atlas.ias.microsoft_setup');
  await send('remove', { action: 'delete', accountId: added.accountId });
  assert.deepEqual(catalog().accounts.map(row => row.id), [initial]);
  assert.equal(spawned.length, 1);
});

test('additional windows get distinct data homes and sockets without copying saved worlds or secrets', async t => {
  const { store, manager, spawned } = fixture(t);
  const base = store.instancePath('atlas');
  fs.writeFileSync(path.join(base, 'options.txt'), 'lang:ru_ru\n');
  fs.writeFileSync(path.join(base, 'atlas-extras.txt'), 'noAi:true\ndynamicLights:true\n');
  fs.writeFileSync(path.join(base, 'accounts.json'), 'secret must not be copied');
  fs.mkdirSync(path.join(base,'config','mentionsound'),{recursive:true});
  fs.writeFileSync(path.join(base,'config','gammautils.json'),'{"gamma":{"value":15}}');
  fs.writeFileSync(path.join(base,'config','modmenu.json'),'{"compact_list":true,"sorting":"descending"}');
  fs.writeFileSync(path.join(base,'config','mentionsound','sound.wav'),'notification-sound');
  fs.writeFileSync(path.join(base,'config','unrelated-private.json'),'private config must not be copied');
  fs.mkdirSync(path.join(base, 'saves', 'My World'));
  fs.writeFileSync(path.join(base, 'resourcepacks', 'pack.zip'), 'pack-data');
  await manager.launch('atlas');
  await manager.launchAnother('atlas');
  const result = manager.snapshot();
  assert.equal(result.count, 2);
  assert.equal(new Set(result.sessions.map(item => item.socketPath)).size, 2);
  assert.equal(new Set(result.sessions.map(item => item.home)).size, 2);
  assert.equal(result.sessions[0].home, base);
  const extra = result.sessions[1];
  assert.equal(extra.isolated, true);
  assert.deepEqual(fs.readdirSync(path.join(extra.home, 'saves')), []);
  assert.equal(fs.existsSync(path.join(extra.home, 'accounts.json')), false);
  assert.equal(fs.readFileSync(path.join(extra.home,'config','gammautils.json'),'utf8'),'{"gamma":{"value":15}}');
  assert.equal(fs.readFileSync(path.join(extra.home,'config','modmenu.json'),'utf8'),'{"compact_list":true,"sorting":"descending"}');
  assert.equal(fs.readFileSync(path.join(extra.home,'config','mentionsound','sound.wav'),'utf8'),'notification-sound');
  assert.equal(fs.existsSync(path.join(extra.home,'config','unrelated-private.json')),false);
  assert.equal(fs.readFileSync(path.join(extra.home, 'options.txt'), 'utf8'), 'lang:ru_ru\n');
  assert.match(fs.readFileSync(path.join(extra.home, 'atlas-extras.txt'), 'utf8'), /noAi:true/);
  assert.equal(fs.readFileSync(path.join(extra.home, 'resourcepacks', 'pack.zip'), 'utf8'), 'pack-data');
  for (const spec of spawned) {
    assert.equal(spec.options.env.HORIZON_HOME, spec.options.cwd);
    assert.equal(spec.options.env.ATLAS_HOME, spec.options.cwd);
    assert.ok(spec.args.includes('--control-socket'));
  }
  await assert.rejects(manager.launch('atlas'), /уже открыта/);
});

test('stop closes only the selected session and waits for its exit before restart', async t => {
  const { manager, spawned, calls } = fixture(t);
  await manager.launch('atlas');
  await manager.launchAnother('atlas', 'Test world');
  const [main, extra] = manager.snapshot().sessions;
  await manager.restart(extra.id);
  const sessions = manager.snapshot().sessions;
  assert.equal(spawned.length, 3);
  assert.equal(sessions.length, 2);
  assert.equal(sessions[0].id, main.id);
  assert.equal(sessions[1].home, extra.home);
  assert.notEqual(sessions[1].id, extra.id);
  assert.equal(sessions[1].logId, extra.logId);
  assert.equal(sessions[1].name, 'Atlas - Test world');
  assert.equal(spawned[2].options.env.ATLAS_WINDOW_TITLE, sessions[1].name);
  assert.equal(manager.logSnapshot().length, 2);
  assert.equal(sessions[1].isolated, true);
  assert.equal(calls[0].args[calls[0].args.indexOf('--socket') + 1], extra.socketPath);
  await manager.stop(main.id);
  assert.equal(manager.snapshot().count, 1);
  assert.equal(manager.snapshot().sessions[0].id, sessions[1].id);
  await assert.rejects(manager.stop(main.id), /уже закрыто/);
});

test('launch logs start empty and keep one stream per named or numbered window', async t => {
  const { manager, spawned } = fixture(t);
  assert.deepEqual(manager.logSnapshot(), []);
  await assert.rejects(manager.launchAnother('atlas', 'invalid\nname'), /Название окна/);
  await manager.launch('atlas');
  await manager.launchAnother('atlas', '   ');
  await manager.launchAnother('atlas', '  Тест  ');
  await manager.launchAnother('atlas');
  const names = ['Atlas', 'Atlas - 1', 'Atlas - Тест', 'Atlas - 2'];
  assert.deepEqual(manager.snapshot().sessions.map(session => session.name), names);
  assert.deepEqual(spawned.map(spec => spec.options.env.ATLAS_WINDOW_TITLE), names);
  const message = Buffer.from('Загрузка');
  spawned[0].child.stdout.write(message.subarray(0, 1));
  spawned[2].child.stderr.write('inner window only\r\n');
  spawned[0].child.stdout.write(message.subarray(1));
  spawned[0].child.stdout.write('\r\n');
  const logs = manager.logSnapshot();
  const [primary, , named] = logs;
  assert.equal(primary.entries.at(-1).message, 'Загрузка');
  assert.equal(named.entries.at(-1).message, 'inner window only');
  assert.ok(!primary.entries.some(entry => entry.message === named.entries.at(-1).message));
  await manager.stop(manager.snapshot().sessions[0].id);
  assert.equal(manager.logSnapshot()[0].entries.at(-1).message, 'Atlas: игра завершена.');
  await manager.launch('atlas');
  assert.equal(manager.logSnapshot().length, names.length);
});

test('independent base instances can run together and implicit controls choose selected instance', async t => {
  const { manager, store } = fixture(t);
  const second = store.createInstance({ name: 'Second' });
  await manager.launch('atlas');
  await manager.launch(second.id);
  assert.equal(manager.isInstanceRunning('atlas'), true);
  assert.equal(manager.isInstanceRunning(second.id), true);
  await manager.stop();
  assert.equal(manager.isInstanceRunning(second.id), false);
  assert.equal(manager.isInstanceRunning('atlas'), true);
  assert.equal(manager.snapshot().count, 1);
});

test('No AI skips agent commands and normal Windows close never adds force flags', async t => {
  const { manager, store, calls } = fixture(t);
  fs.writeFileSync(path.join(store.instancePath('atlas'), 'atlas-extras.txt'), 'noAi:true\n');
  await manager.launch('atlas');
  if (process.platform === 'win32') {
    await manager.stop();
    assert.equal(calls.length, 1);
    assert.deepEqual(calls[0].args, ['/PID', '5001']);
    assert.match(calls[0].executable, /taskkill\.exe$/i);
    assert.ok(!calls[0].args.some(arg => arg.toLowerCase() === '/f'));
  } else {
    await assert.rejects(manager.stop(), /Не удалось завершить/);
    assert.equal(calls.length, 0);
  }
});

test('a close timeout keeps session tracked and prevents overlapping stop/restart', async t => {
  const { manager } = fixture(t, { neverExit: true });
  await manager.launch('atlas');
  const pending = manager.stop();
  await assert.rejects(manager.restart(), /Дождись/);
  await assert.rejects(pending, /сохраняется|не отвечает/);
  assert.equal(manager.snapshot().count, 1);
  assert.equal(manager.snapshot().sessions[0].status, 'running');
});

test('startup timeout keeps a potentially running game manageable instead of force killing it', async t => {
  const { manager } = fixture(t, { noSpawn: true });
  await assert.rejects(manager.launch('atlas'), /не подтвердил запуск/);
  assert.equal(manager.snapshot().count, 1);
  await manager.stop();
  assert.equal(manager.snapshot().count, 0);
  assert.equal(manager.statistics().launches, 0);
});

test('account preparation uses each session home and passes only session path arguments', async t => {
  const homes = [], cleaned = [];
  const { manager, spawned, store } = fixture(t, { prepareAccount: async home => {
    homes.push(home);
    return { args: ['--session-file', path.join(home, 'sessions', 'once.json')], cleanup: async () => { cleaned.push(home); } };
  } });
  await manager.launch('atlas');
  await manager.launchAnother('atlas');
  assert.equal(homes[0], store.instancePath('atlas'));
  assert.notEqual(homes[1], homes[0]);
  assert.equal(cleaned.length, 0, 'a live process may still read its one-time session');
  for (let index = 0; index < spawned.length; index++) {
    const args = spawned[index].args;
    assert.equal(args[args.indexOf('--session-file') + 1], path.join(homes[index], 'sessions', 'once.json'));
    assert.ok(!args.some(arg => /access_token|refresh_token/i.test(arg)));
  }
  const [main, extra] = manager.snapshot().sessions;
  await manager.stop(extra.id);
  await manager.stop(main.id);
  assert.deepEqual(cleaned, [homes[1], homes[0]]);
});

test('authentication refusal never spawns and releases launch locks for a retry', async t => {
  const { manager, spawned, store } = fixture(t, { prepareAccount: async () => { throw new Error('expired account'); } });
  await assert.rejects(manager.launch('atlas'), /expired account/);
  assert.equal(spawned.length, 0);
  assert.equal(manager.snapshot().count, 0);
  assert.equal(manager.pendingHomes.size, 0);
  assert.equal(manager.isInstanceRunning('atlas'), false);
  assert.equal(store.requireInstance('atlas').lastPlayed, null);
  manager.prepareAccount = async () => ({ args: ['--name', 'AtlasLocal'], cleanup: async () => {} });
  await manager.launch('atlas');
  assert.ok(spawned[0].args.includes('AtlasLocal'));
});

test('synchronous spawn failure cleans up prepared credentials', async t => {
  let cleanups = 0;
  const { manager, spawned } = fixture(t, { spawnThrows: true, prepareAccount: async () => ({ args: [], cleanup: async () => { cleanups++; } }) });
  await assert.rejects(manager.launch('atlas'), /native spawn failed/);
  assert.equal(spawned.length, 0);
  assert.equal(cleanups, 1);
  assert.equal(manager.pendingHomes.size, 0);
  assert.equal(manager.isInstanceRunning('atlas'), false);
});

test('asynchronous spawn error cleans credentials once and keeps the original failure', async t => {
  let cleanups = 0;
  const { manager, logs } = fixture(t, { spawnError: true, prepareAccount: async () => ({ args: [], cleanup: async () => {
    cleanups++;
    throw new Error('credential cleanup failed with sensitive diagnostic');
  } }) });
  await assert.rejects(manager.launch('atlas'), /asynchronous native spawn failed/);
  assert.equal(cleanups, 1);
  assert.equal(manager.snapshot().count, 0);
  assert.equal(manager.statistics().launches, 0);
  assert.equal(manager.isInstanceRunning('atlas'), false);
  assert.ok(logs.some(item => item.message === 'Could not remove an expired account session.'));
  assert.ok(!logs.some(item => /sensitive diagnostic/.test(item.message)));
});

test('credential cleanup failure cannot replace a synchronous spawn error', async t => {
  const { manager } = fixture(t, { spawnThrows: true, prepareAccount: async () => ({ args: [], cleanup: async () => { throw new Error('cleanup failed'); } }) });
  await assert.rejects(manager.launch('atlas'), /native spawn failed/);
});

test('statistics count successful launches and union overlapping playtime globally and per instance', async t => {
  let now = new Date(2026, 11, 31, 23, 59, 58).getTime();
  const { manager, store, spawned } = fixture(t, { now: () => now });
  const second = store.createInstance({ name: 'Private build' });
  const file = path.join(store.dataRoot, 'statistics.json');
  assert.equal(manager.statistics().lastPlayedAt, null);
  assert.equal(fs.existsSync(file), false);
  await manager.launch('atlas');
  now += 1000;
  await manager.launchAnother('atlas', 'Private window');
  now += 1000;
  await manager.launch(second.id);
  const lastPlayedAt = now;
  now += 1000;
  spawned[0].child.emit('close', 0);
  now += 1000;
  const live = manager.statistics();
  assert.equal(live.launches, 3);
  assert.equal(live.playtimeMs, 4000);
  assert.deepEqual(live.instances.map(i => [i.active, i.launches, i.playtimeMs]), [[true, 2, 4000], [true, 1, 2000]]);
  assert.deepEqual(live.days.slice(-2), [{ date: '2026-12-31', playtimeMs: 2000 }, { date: '2027-01-01', playtimeMs: 2000 }]);
  assert.equal(live.days.length, 7);
  assert.deepEqual(manager.statistics(), live, 'reading twice never accrues duplicate time');
  manager.flushStatistics();
  const saved = fs.readFileSync(file, 'utf8');
  assert.doesNotMatch(saved, /Private|pid|session|active|home|account/i);
  now += 1000;
  const restored = new GameSessions(store, { now: () => now }).statistics();
  assert.equal(restored.playtimeMs, 4000, 'a checkpoint survives a launcher crash and never resumes a stale timer');
  assert.equal(restored.active, false);
  spawned[1].child.emit('close', 1);
  now += 1000;
  spawned[2].child.emit('close', 0);
  now = new Date(2027, 0, 9).getTime();
  const stats = new GameSessions(store, { now: () => now }).statistics();
  assert.equal(stats.lastPlayedAt, lastPlayedAt);
  assert.equal(stats.playtimeMs, 6000);
  assert.equal(stats.launches, 3);
  assert.deepEqual(stats.instances.map(i => [i.id, i.playtimeMs]), [['atlas', 5000], [second.id, 4000]]);
  assert.ok(stats.days.every(day => day.playtimeMs === 0));
});

test('damaged statistics do not block launches and are preserved during play', async t => {
  const { store, manager } = fixture(t);
  const file = path.join(store.dataRoot, 'statistics.json');
  fs.writeFileSync(file, '{incomplete');
  const next = new GameSessions(store, { spawn: manager.spawn });
  await next.launch('atlas');
  next.pick().child.emit('close', 0);
  assert.equal(next.statistics().persistent, false);
  assert.equal(next.statistics().launches, 1);
  assert.equal(fs.readFileSync(file, 'utf8'), '{incomplete');
});
