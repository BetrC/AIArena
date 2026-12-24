import type {
  AirdropSnapshot,
  ArenaEvent,
  BotShape,
  BotSnapshot,
  BulletSnapshot,
  CircleZone,
  LeaderboardEntry,
  OrbSnapshot,
  VortexSnapshot,
  WeaponPickupSnapshot,
  WorldSnapshot,
} from './types';

const WIRE_V4_MAGIC = 0xa4;
const SHAPES: BotShape[] = [
  'circle',
  'hex',
  'diamond',
  'triangle',
  'star',
  'octa',
  'blade',
  'cross',
  'pentagon',
  'crescent',
];

interface CachedMeta {
  id: string;
  numeric_id: number;
  name: string;
  color: string;
  shape: BotShape;
  is_house: boolean;
  version: number;
}

const textDecoder = new TextDecoder();

function rgbHex(r: number, g: number, b: number): string {
  return (
    '#' +
    r.toString(16).padStart(2, '0') +
    g.toString(16).padStart(2, '0') +
    b.toString(16).padStart(2, '0')
  );
}

async function inflateRaw(buf: ArrayBuffer): Promise<Uint8Array> {
  const ds = new DecompressionStream('deflate-raw');
  const writer = ds.writable.getWriter();
  writer.write(new Uint8Array(buf));
  writer.close();
  const outBuf = await new Response(ds.readable).arrayBuffer();
  return new Uint8Array(outBuf);
}

export class WireV4Decoder {
  private buildId = '';
  private arenaSize = 6400;
  private centerRadius = 920;
  private pillars: CircleZone[] = [];
  private nebulae: CircleZone[] = [];
  private metaBySid = new Map<number, CachedMeta>();
  private botsBySid = new Map<number, BotSnapshot>();
  private bulletsMap = new Map<number, BulletSnapshot>();
  private orbsMap = new Map<number, OrbSnapshot>();
  private orbsCache: OrbSnapshot[] = [];
  private orbsDirty = true;
  private lastTick = 0;

  reset(): void {
    this.metaBySid.clear();
    this.botsBySid.clear();
    this.bulletsMap.clear();
    this.orbsMap.clear();
    this.orbsCache = [];
    this.orbsDirty = true;
    this.lastTick = 0;
  }

  async decodeBinary(buf: ArrayBuffer): Promise<WorldSnapshot> {
    const bytes = await inflateRaw(buf);
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let o = 0;

    const magic = dv.getUint8(o++);
    if (magic !== WIRE_V4_MAGIC) {
      throw new Error(`Unexpected wire v4 magic: 0x${magic.toString(16)}`);
    }
    const flags = dv.getUint8(o++);
    const isKeyframe = (flags & 1) !== 0;
    const hasAirdrop = (flags & 2) !== 0;
    const hasEvents = (flags & 4) !== 0;

    const tick = dv.getUint32(o, true);
    o += 4;
    const playerCount = dv.getUint16(o, true);
    o += 2;
    const viewerCount = dv.getUint16(o, true);
    o += 2;
    const centerX = dv.getUint16(o, true);
    const centerY = dv.getUint16(o + 2, true);
    const nextCxRaw = dv.getUint16(o + 4, true);
    const nextCyRaw = dv.getUint16(o + 6, true);
    const centerShiftSec = dv.getUint16(o + 8, true) * 0.1;
    o += 10;
    const dynPlLen = dv.getUint8(o++);
    const dynPillars: { x: number; y: number }[] = [];
    for (let i = 0; i < dynPlLen; i++) {
      dynPillars.push({ x: dv.getUint16(o, true), y: dv.getUint16(o + 2, true) });
      o += 4;
    }

    const elapsedSec =
      this.lastTick > 0 && tick >= this.lastTick
        ? Math.min(0.4, (tick - this.lastTick) / 20)
        : 0.15;
    this.lastTick = tick;

    if (isKeyframe) {
      const bidLen = dv.getUint8(o++);
      this.buildId = textDecoder.decode(bytes.subarray(o, o + bidLen));
      o += bidLen;
      this.arenaSize = dv.getFloat32(o, true);
      o += 4;
      this.centerRadius = dv.getFloat32(o, true);
      o += 4;

      const plLen = dv.getUint8(o++);
      const pillars: CircleZone[] = [];
      for (let i = 0; i < plLen; i++) {
        pillars.push({
          x: dv.getUint16(o, true),
          y: dv.getUint16(o + 2, true),
          r: dv.getUint16(o + 4, true),
        });
        o += 6;
      }
      this.pillars = pillars;

      const nbLen = dv.getUint8(o++);
      const nebulae: CircleZone[] = [];
      for (let i = 0; i < nbLen; i++) {
        nebulae.push({
          x: dv.getUint16(o, true),
          y: dv.getUint16(o + 2, true),
          r: dv.getUint16(o + 4, true),
        });
        o += 6;
      }
      this.nebulae = nebulae;

      this.botsBySid.clear();
      this.bulletsMap.clear();
      this.orbsMap.clear();
      this.orbsDirty = true;
    } else {
      // Advance surviving client-predicted bullets smoothly between frames
      for (const b of this.bulletsMap.values()) {
        b.x += b.vx * elapsedSec;
        b.y += b.vy * elapsedSec;
      }
      // Advance bots & orbit angles locally (supports deviation-triggered bot updates)
      for (const bot of this.botsBySid.values()) {
        if (bot.vx !== 0 || bot.vy !== 0) {
          bot.x = Math.max(0, Math.min(this.arenaSize, bot.x + bot.vx * elapsedSec));
          bot.y = Math.max(0, Math.min(this.arenaSize, bot.y + bot.vy * elapsedSec));
        }
        if (bot.orbit_slots > 0) {
          bot.orbit_angle = (bot.orbit_angle + elapsedSec * 2.6) % (Math.PI * 2);
        }
      }
    }

    if (dynPillars.length > 0 && this.pillars.length === dynPillars.length) {
      this.pillars = this.pillars.map((p, i) => ({
        x: dynPillars[i].x,
        y: dynPillars[i].y,
        r: p.r,
      }));
    }

    // 1. Bot metadata
    const metaCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < metaCount; i++) {
      const sid = dv.getUint16(o, true);
      o += 2;
      const idLen = dv.getUint8(o++);
      const id = textDecoder.decode(bytes.subarray(o, o + idLen));
      o += idLen;
      const numeric_id = dv.getUint32(o, true);
      o += 4;
      const nameLen = dv.getUint8(o++);
      const name = textDecoder.decode(bytes.subarray(o, o + nameLen));
      o += nameLen;
      const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
      o += 3;
      const shapeIdx = dv.getUint8(o++);
      const is_house = dv.getUint8(o++) !== 0;
      const version = dv.getUint16(o, true);
      o += 2;
      const meta: CachedMeta = {
        id,
        numeric_id,
        name,
        color,
        shape: SHAPES[shapeIdx] ?? 'circle',
        is_house,
        version,
      };
      this.metaBySid.set(sid, meta);
      const existing = this.botsBySid.get(sid);
      if (existing) {
        existing.id = meta.id;
        existing.numeric_id = meta.numeric_id;
        existing.name = meta.name;
        existing.color = meta.color;
        existing.shape = meta.shape;
        existing.is_house = meta.is_house;
        existing.version = meta.version;
      }
    }

    // 2. Removed bots
    const removedCount = dv.getUint8(o++);
    for (let i = 0; i < removedCount; i++) {
      const sid = dv.getUint16(o, true);
      o += 2;
      this.botsBySid.delete(sid);
    }

    const ensureBot = (sid: number): BotSnapshot => {
      let bot = this.botsBySid.get(sid);
      if (!bot) {
        const meta = this.metaBySid.get(sid);
        bot = {
          id: meta?.id ?? `sid-${sid}`,
          numeric_id: meta?.numeric_id ?? 0,
          name: meta?.name ?? `Bot-${sid}`,
          color: meta?.color ?? '#38bdf8',
          shape: meta?.shape ?? 'circle',
          x: 3200,
          y: 3200,
          vx: 0,
          vy: 0,
          aim: 0,
          energy: 100,
          r: 18,
          shield: 0,
          dash_cd: 0,
          dash_max: 4,
          dashing: false,
          decaying: false,
          charge: 0,
          stealthed: false,
          orbit_angle: 0,
          orbit_mask: 0,
          orbit_slots: 0,
          twin_cannon: false,
          weapon: 0,
          weapon_lv: 1,
          ammo: 0,
          kills: 0,
          deaths: 0,
          assists: 0,
          kills_1h: 0,
          deaths_1h: 0,
          assists_1h: 0,
          damage_1h: 0,
          streak: 0,
          avg_us: 0,
          alive_sec: 0,
          is_house: meta?.is_house ?? false,
          is_leader: false,
          version: meta?.version ?? 1,
        };
        this.botsBySid.set(sid, bot);
      }
      return bot;
    };

    // 3. In-view bots (bitmask field delta)
    const inViewCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < inViewCount; i++) {
      const sid = dv.getUint16(o, true);
      o += 2;
      const mask = dv.getUint8(o++);
      const bot = ensureBot(sid);
      bot.x = dv.getUint16(o, true) * 0.1;
      o += 2;
      bot.y = dv.getUint16(o, true) * 0.1;
      o += 2;
      bot.vx = dv.getInt8(o++) * 6;
      bot.vy = dv.getInt8(o++) * 6;
      bot.aim = (dv.getUint8(o++) / 256) * Math.PI * 2;

      if ((mask & (1 << 0)) !== 0) {
        bot.energy = dv.getUint32(o, true) * 0.1;
        o += 4;
        bot.r = dv.getUint8(o++) * 0.25;
      }
      if ((mask & (1 << 1)) !== 0) {
        const bflags = dv.getUint8(o++);
        bot.dashing = (bflags & 1) !== 0;
        bot.decaying = (bflags & 2) !== 0;
        bot.stealthed = (bflags & 4) !== 0;
        bot.twin_cannon = (bflags & 8) !== 0;
        bot.is_leader = (bflags & 16) !== 0;
      }
      if ((mask & (1 << 2)) !== 0) {
        bot.shield = dv.getUint8(o++) * 0.1;
        bot.dash_cd = dv.getUint8(o++) * 0.1;
        bot.charge = dv.getUint8(o++) * 0.01;
      }
      if ((mask & (1 << 3)) !== 0) {
        bot.weapon = dv.getUint8(o++);
        bot.weapon_lv = dv.getUint8(o++);
        bot.ammo = dv.getUint8(o++);
      }
      if ((mask & (1 << 4)) !== 0) {
        bot.orbit_mask = dv.getUint8(o++);
        bot.orbit_slots = dv.getUint8(o++);
      }
      if ((mask & (1 << 5)) !== 0) {
        bot.kills = dv.getUint16(o, true);
        o += 2;
        bot.deaths = dv.getUint16(o, true);
        o += 2;
        bot.assists = dv.getUint16(o, true);
        o += 2;
        bot.streak = dv.getUint16(o, true);
        o += 2;
        bot.avg_us = dv.getUint16(o, true);
        o += 2;
        bot.alive_sec = dv.getUint32(o, true);
        o += 4;
        bot.kills_1h = dv.getUint16(o, true);
        o += 2;
        bot.deaths_1h = dv.getUint16(o, true);
        o += 2;
        bot.assists_1h = dv.getUint16(o, true);
        o += 2;
        bot.damage_1h = dv.getUint32(o, true);
        o += 4;
      }
    }

    // 4. Off-screen minimap delta
    const mmCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < mmCount; i++) {
      const packed = dv.getUint16(o, true);
      o += 2;
      const sid = packed & 0x7fff;
      const bot = ensureBot(sid);
      bot.is_leader = (packed & 0x8000) !== 0;
      bot.x = dv.getUint8(o++) * 25.1;
      bot.y = dv.getUint8(o++) * 25.1;
      bot.vx = 0;
      bot.vy = 0;
    }

    // 5. Off-screen stats delta
    const stCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < stCount; i++) {
      const sid = dv.getUint16(o, true);
      o += 2;
      const bot = ensureBot(sid);
      bot.energy = dv.getUint32(o, true) * 0.1;
      o += 4;
      bot.r = dv.getUint8(o++) * 0.25;
      bot.kills = dv.getUint16(o, true);
      o += 2;
      bot.deaths = dv.getUint16(o, true);
      o += 2;
      bot.assists = dv.getUint16(o, true);
      o += 2;
      bot.streak = dv.getUint16(o, true);
      o += 2;
      bot.avg_us = dv.getUint16(o, true);
      o += 2;
      bot.alive_sec = dv.getUint32(o, true);
      o += 4;
      bot.kills_1h = dv.getUint16(o, true);
      o += 2;
      bot.deaths_1h = dv.getUint16(o, true);
      o += 2;
      bot.assists_1h = dv.getUint16(o, true);
      o += 2;
      bot.damage_1h = dv.getUint32(o, true);
      o += 4;
    }

    // 6. Bullet spawns / updates / despawns
    const bSpawnCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < bSpawnCount; i++) {
      const id = dv.getUint32(o, true);
      o += 4;
      const ownerSid = dv.getUint16(o, true);
      o += 2;
      const x = dv.getUint16(o, true) * 0.1;
      o += 2;
      const y = dv.getUint16(o, true) * 0.1;
      o += 2;
      const vx = dv.getInt16(o, true);
      o += 2;
      const vy = dv.getInt16(o, true);
      o += 2;
      const r = dv.getUint8(o++) * 0.1;
      const weapon = dv.getUint8(o++);
      const bflags = dv.getUint8(o++);
      const hasCustomColor = (bflags & 4) !== 0;
      const meta = this.metaBySid.get(ownerSid);
      let color = meta?.color ?? '#38bdf8';
      if (hasCustomColor) {
        color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
        o += 3;
      }
      this.bulletsMap.set(id, {
        id,
        owner_id: meta?.id ?? '',
        x,
        y,
        vx,
        vy,
        color,
        r,
        weapon,
        heavy: (bflags & 1) !== 0,
        bounced: (bflags & 2) !== 0,
      });
    }

    const bUpdCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < bUpdCount; i++) {
      const id = dv.getUint32(o, true);
      o += 4;
      const x = dv.getUint16(o, true) * 0.1;
      o += 2;
      const y = dv.getUint16(o, true) * 0.1;
      o += 2;
      const vx = dv.getInt16(o, true);
      o += 2;
      const vy = dv.getInt16(o, true);
      o += 2;
      const bounced = dv.getUint8(o++) !== 0;
      const existing = this.bulletsMap.get(id);
      if (existing) {
        existing.x = x;
        existing.y = y;
        existing.vx = vx;
        existing.vy = vy;
        existing.bounced = bounced;
      }
    }

    const bDespCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < bDespCount; i++) {
      const id = dv.getUint32(o, true);
      o += 4;
      this.bulletsMap.delete(id);
    }

    // 7. Orbs delta
    const oaCount = dv.getUint16(o, true);
    o += 2;
    if (oaCount > 0) {
      for (let i = 0; i < oaCount; i++) {
        const id = dv.getUint32(o, true);
        o += 4;
        const x = dv.getUint16(o, true);
        o += 2;
        const y = dv.getUint16(o, true);
        o += 2;
        const v = dv.getUint16(o, true) * 0.1;
        o += 2;
        const rich = dv.getUint8(o++) !== 0;
        this.orbsMap.set(id, { id, x, y, v, rich });
      }
      this.orbsDirty = true;
    }

    const removedOrbs: OrbSnapshot[] = [];
    const orCount = dv.getUint16(o, true);
    o += 2;
    if (orCount > 0) {
      for (let i = 0; i < orCount; i++) {
        const id = dv.getUint32(o, true);
        o += 4;
        const prevOrb = this.orbsMap.get(id);
        if (prevOrb) removedOrbs.push(prevOrb);
        this.orbsMap.delete(id);
      }
      this.orbsDirty = true;
    }

    if (this.orbsDirty) {
      this.orbsCache = Array.from(this.orbsMap.values());
      this.orbsDirty = false;
    }

    // 8. Airdrop
    let airdrop: AirdropSnapshot | null = null;
    if (hasAirdrop) {
      const state = dv.getUint8(o++);
      const x = dv.getUint16(o, true);
      o += 2;
      const y = dv.getUint16(o, true);
      o += 2;
      const timer = dv.getUint16(o, true) * 0.1;
      o += 2;
      const hp = dv.getUint16(o, true) * 0.1;
      o += 2;
      const max_hp = dv.getUint16(o, true) * 0.1;
      o += 2;
      const r = dv.getUint8(o++);
      airdrop = { state, x, y, timer, hp, max_hp, r };
    }

    // 9. Weapon pickups
    const wpCount = dv.getUint8(o++);
    const weapon_pickups: WeaponPickupSnapshot[] = [];
    for (let i = 0; i < wpCount; i++) {
      const id = dv.getUint32(o, true);
      o += 4;
      const x = dv.getUint16(o, true);
      o += 2;
      const y = dv.getUint16(o, true);
      o += 2;
      const weapon = dv.getUint8(o++);
      const ttl = dv.getUint16(o, true) * 0.1;
      o += 2;
      weapon_pickups.push({ id, x, y, weapon, ttl });
    }

    // 10. Vortices
    const vxCount = dv.getUint8(o++);
    const vortices: VortexSnapshot[] = [];
    for (let i = 0; i < vxCount; i++) {
      const id = dv.getUint32(o, true);
      o += 4;
      const ownerSid = dv.getUint16(o, true);
      o += 2;
      const x = dv.getUint16(o, true);
      o += 2;
      const y = dv.getUint16(o, true);
      o += 2;
      const r = dv.getUint16(o, true);
      o += 2;
      const ttl = dv.getUint16(o, true) * 0.1;
      o += 2;
      const kind = dv.getUint8(o++);
      vortices.push({
        id,
        owner_id: this.metaBySid.get(ownerSid)?.id ?? '',
        x,
        y,
        r,
        ttl,
        kind,
      });
    }

    // 11. Pure binary events
    const events: ArenaEvent[] = [];
    if (hasEvents) {
      const evCount = dv.getUint16(o, true);
      o += 2;
      for (let i = 0; i < evCount; i++) {
        const kind = dv.getUint8(o++);
        switch (kind) {
          case 0: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const angle = (dv.getUint8(o++) / 256) * Math.PI * 2;
            const sid = dv.getUint16(o, true);
            o += 2;
            const wh = dv.getUint8(o++);
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({
              kind: 'fire',
              x,
              y,
              angle,
              color,
              bot_id: this.metaBySid.get(sid)?.id ?? '',
              weapon: wh & 0x7f,
              heavy: (wh & 0x80) !== 0,
            });
            break;
          }
          case 1: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const sid = dv.getUint16(o, true);
            o += 2;
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({
              kind: 'hit',
              x,
              y,
              color,
              target_id: this.metaBySid.get(sid)?.id ?? '',
            });
            break;
          }
          case 2: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            const value = dv.getUint16(o + 4, true) * 0.1;
            const sid = dv.getUint16(o + 6, true);
            o += 8;
            const b = this.botsBySid.get(sid);
            events.push({
              kind: 'pickup',
              x,
              y,
              value,
              bot_id: this.metaBySid.get(sid)?.id ?? '',
              bot_x: b?.x ?? x,
              bot_y: b?.y ?? y,
            });
            break;
          }
          case 3: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const angle = (dv.getUint8(o++) / 256) * Math.PI * 2;
            const sid = dv.getUint16(o, true);
            o += 2;
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({
              kind: 'dash',
              x,
              y,
              angle,
              color,
              bot_id: this.metaBySid.get(sid)?.id ?? '',
            });
            break;
          }
          case 4: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            const radius = dv.getUint16(o + 4, true);
            o += 6;
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({ kind: 'explosion', x, y, radius, color });
            break;
          }
          case 5: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            const radius = dv.getUint16(o + 4, true);
            o += 6;
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({ kind: 'emp_wave', x, y, radius, color });
            break;
          }
          case 6: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({ kind: 'bounce', x, y, color });
            break;
          }
          case 7: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            events.push({ kind: 'clash', x, y });
            break;
          }
          case 8: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            events.push({ kind: 'airdrop_landed', x, y });
            break;
          }
          case 9: {
            const sx = dv.getUint16(o, true);
            const sy = dv.getUint16(o + 2, true);
            const tx = dv.getUint16(o + 4, true);
            const ty = dv.getUint16(o + 6, true);
            const amount = dv.getUint16(o + 8, true) * 0.1;
            o += 10;
            events.push({ kind: 'siphon_beam', sx, sy, tx, ty, amount });
            break;
          }
          case 10: {
            const n = dv.getUint8(o++);
            const points: [number, number][] = [];
            for (let j = 0; j < n; j++) {
              points.push([dv.getUint16(o, true), dv.getUint16(o + 2, true)]);
              o += 4;
            }
            const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            events.push({ kind: 'lightning', points, color });
            break;
          }
          case 11: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const weapon = dv.getUint8(o++);
            const sid = dv.getUint16(o, true);
            o += 2;
            const meta = this.metaBySid.get(sid);
            events.push({
              kind: 'weapon_pickup',
              x,
              y,
              weapon,
              bot_id: meta?.id ?? '',
              bot_name: meta?.name ?? '',
            });
            break;
          }
          case 12: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            const sid = dv.getUint16(o + 4, true);
            o += 6;
            const meta = this.metaBySid.get(sid);
            events.push({
              kind: 'spawn',
              x,
              y,
              color: meta?.color ?? '#38bdf8',
              name: meta?.name ?? '',
              bot_id: meta?.id ?? '',
            });
            break;
          }
          case 13: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            const kSid = dv.getUint16(o + 4, true);
            const vSid = dv.getUint16(o + 6, true);
            const bounty = dv.getUint16(o + 8, true) * 0.1;
            o += 10;
            const assist_count = dv.getUint8(o++);
            const killer_streak = dv.getUint8(o++);
            const victim_streak = dv.getUint8(o++);
            const shutdown_bonus = dv.getUint16(o, true) * 0.1;
            o += 2;
            const km = this.metaBySid.get(kSid);
            const vm = this.metaBySid.get(vSid);
            events.push({
              kind: 'kill',
              x,
              y,
              killer_id: km?.id ?? '',
              victim_id: vm?.id ?? '',
              killer_name: km?.name ?? 'Unknown',
              victim_name: vm?.name ?? 'Unknown',
              killer_color: km?.color ?? '#38bdf8',
              victim_color: vm?.color ?? '#f43f5e',
              bounty,
              assist_count,
              killer_streak,
              victim_streak,
              shutdown_bonus,
            });
            break;
          }
          case 14: {
            const x = dv.getUint16(o, true);
            const y = dv.getUint16(o + 2, true);
            o += 4;
            const nLen = dv.getUint8(o++);
            const breaker_name = textDecoder.decode(bytes.subarray(o, o + nLen));
            o += nLen;
            const breaker_color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
            o += 3;
            const bounty = dv.getUint16(o, true) * 0.1;
            o += 2;
            events.push({
              kind: 'airdrop_broken',
              x,
              y,
              breaker_name,
              breaker_color,
              bounty,
            });
            break;
          }
          default:
            break;
        }
      }
    }

    const bots = Array.from(this.botsBySid.values());
    if (removedOrbs.length > 0 && removedOrbs.length <= 24) {
      for (const orb of removedOrbs) {
        for (const bot of bots) {
          if (bot.vx === 0 && bot.vy === 0) continue;
          const dx = orb.x - bot.x;
          const dy = orb.y - bot.y;
          const lim = bot.r + 42;
          if (dx * dx + dy * dy <= lim * lim) {
            events.push({
              kind: 'pickup',
              x: orb.x,
              y: orb.y,
              value: orb.v,
              bot_id: bot.id,
              bot_x: bot.x,
              bot_y: bot.y,
            });
            break;
          }
        }
      }
    }
    const bullets = Array.from(this.bulletsMap.values());
    const leaderboard: LeaderboardEntry[] = [...bots]
      .sort((a, b) => b.energy - a.energy || b.kills - a.kills || a.id.localeCompare(b.id))
      .slice(0, 10)
      .map((b) => ({
        id: b.id,
        name: b.name,
        color: b.color,
        shape: b.shape,
        energy: b.energy,
        kills: b.kills,
        deaths: b.deaths,
        assists: b.assists,
        streak: b.streak,
        avg_us: b.avg_us,
        alive_sec: b.alive_sec,
        is_house: b.is_house,
        version: b.version,
      }));

    return {
      t: tick,
      build_id: this.buildId || undefined,
      arena_size: this.arenaSize,
      center_radius: this.centerRadius,
      center_x: centerX,
      center_y: centerY,
      next_center_x: nextCxRaw > 0 ? nextCxRaw : null,
      next_center_y: nextCyRaw > 0 ? nextCyRaw : null,
      center_shift_sec: centerShiftSec,
      player_count: playerCount,
      viewer_count: viewerCount,
      pillars: this.pillars,
      nebulae: this.nebulae,
      airdrop,
      weapon_pickups,
      vortices,
      bots,
      bullets,
      orbs: this.orbsCache,
      events,
      leaderboard,
    };
  }
}
