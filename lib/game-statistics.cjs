const fs = require('node:fs');
const path = require('node:path');
const { randomUUID } = require('node:crypto');

const empty = () => ({ playtimeMs: 0, launches: 0, lastPlayedAt: null });
const count = value => Number.isSafeInteger(value) && value >= 0;
const counters = ({ playtimeMs, launches, lastPlayedAt }) => ({ playtimeMs, launches, lastPlayedAt });

function readCounters(row) {
  if (!count(row.playtimeMs) || !count(row.launches)) throw new Error('Invalid counters');
  if (row.lastPlayedAt !== null && (!count(row.lastPlayedAt) || !Number.isFinite(+new Date(row.lastPlayedAt)))) throw new Error('Invalid date');
  return counters(row);
}

// Local calendar boundaries also cover 23- and 25-hour daylight-saving days.
function week(days, from, now) {
  const today = new Date(now);
  const midnight = offset => new Date(today.getFullYear(), today.getMonth(), today.getDate() + offset);
  const pad = number => String(number).padStart(2, '0');
  return Array.from({ length: 7 }, (_, i) => {
    const start = midnight(i - 6);
    const date = `${start.getFullYear()}-${pad(start.getMonth() + 1)}-${pad(start.getDate())}`;
    const elapsed = Math.max(0, Math.min(now, midnight(i - 5)) - Math.max(from, start));
    return { date, playtimeMs: (days.get(date) || 0) + elapsed };
  });
}

class GameStatistics {
  constructor(store, now = Date.now) {
    this.store = store;
    this.now = now;
    this.file = path.join(store.dataRoot, 'statistics.json');
    this.playing = new Map();
    this.total = empty();
    this.instances = new Map();
    this.days = new Map();
    this.persistent = true;
    try {
      const stat = fs.lstatSync(this.file);
      if (!stat.isFile() || stat.size > 2 * 1024 * 1024) throw new Error('Unexpected statistics file');
      const data = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      if (data.schema !== 1) throw new Error('Unknown statistics format');
      const instances = new Map(data.instances.map(row => {
        if (typeof row.id !== 'string') throw new Error('Invalid instance');
        return [row.id, readCounters(row)];
      }));
      const days = new Map(data.days.map(({ date, playtimeMs }) => {
        if (!count(playtimeMs) || !/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error('Invalid day');
        return [date, playtimeMs];
      }));
      this.total = readCounters(data);
      this.days = days;
      this.instances = instances;
    } catch (error) {
      // A damaged or newer file stays intact. A stats problem must never block play.
      if (error.code !== 'ENOENT') {
        this.readOnly = true;
        this.persistent = false;
      }
    }
  }

  snapshot() {
    const asOf = this.now();
    const active = new Set(this.playing.values());
    const from = active.size ? this.since : asOf;
    const current = (row, playing) => ({
      ...row, active: playing, playtimeMs: row.playtimeMs + (playing ? Math.max(0, asOf - from) : 0),
    });
    return {
      ...current(this.total, active.size > 0), asOf, persistent: this.persistent,
      days: week(this.days, from, asOf),
      instances: this.store.config.instances.map(({ id }) => ({ id, ...current(this.instances.get(id) || empty(), active.has(id)) })),
    };
  }

  start(sessionId, instanceId) {
    this.checkpoint(instanceId);
    this.playing.set(sessionId, instanceId);
    if (this.playing.size === 1) {
      this.timer = setInterval(() => this.checkpoint(), 60000);
      this.timer.unref();
    }
  }

  stop(sessionId) {
    if (!this.playing.has(sessionId)) return;
    this.checkpoint();
    this.playing.delete(sessionId);
    if (!this.playing.size) clearInterval(this.timer);
  }

  checkpoint(launchId) {
    if (!launchId && !this.playing.size) return;
    // Accrue the previous interval before adding/removing an overlapping window.
    const snapshot = this.snapshot();
    this.since = snapshot.asOf;
    this.total = counters(snapshot);
    this.instances = new Map(snapshot.instances.map(row => [row.id, counters(row)]));
    this.days = new Map(snapshot.days.map(row => [row.date, row.playtimeMs]));
    if (launchId) {
      for (const row of [this.total, this.instances.get(launchId)]) {
        row.launches++;
        row.lastPlayedAt = this.since;
      }
    }
    if (this.readOnly) return;
    const temporary = `${this.file}.${randomUUID()}.tmp`;
    try {
      const instances = [...this.instances].filter(([, row]) => row.launches).map(([id, row]) => ({ id, ...row }));
      const data = { schema: 1, ...this.total, days: snapshot.days, instances };
      fs.writeFileSync(temporary, JSON.stringify(data), { flag: 'wx', mode: 0o600 });
      fs.renameSync(temporary, this.file);
      this.persistent = true;
    } catch (error) {
      this.persistent = false;
      if (error.code !== 'EEXIST') {
        try { fs.unlinkSync(temporary); } catch {}
      }
    }
  }
}

module.exports = { GameStatistics };
