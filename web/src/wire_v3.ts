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

const WIRE_V3_MAGIC = 0xa3;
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

interface CachedBotStats {
  energy: number;
  r: number;
  kills: number;
  deaths: number;
  assists: number;
  streak: number;
  avg_us: number;
  alive_sec: number;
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

export class WireV3Decoder {
  private buildId = '';
  private arenaSize = 6400;
  private centerRadius = 920;
  private pillars: CircleZone[] = [];
  private nebulae: CircleZone[] = [];
  private metaBySid = new Map<number, CachedMeta>();
  private statsBySid = new Map<number, CachedBotStats>();
  private orbsMap = new Map<number, OrbSnapshot>();
  private orbsCache: OrbSnapshot[] = [];
  private orbsDirty = true;

  reset(): void {
    this.metaBySid.clear();
    this.statsBySid.clear();
    this.orbsMap.clear();
    this.orbsCache = [];
    this.orbsDirty = true;
  }

  async decodeBinary(buf: ArrayBuffer): Promise<WorldSnapshot> {
    const bytes = await inflateRaw(buf);
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let o = 0;

    const magic = dv.getUint8(o++);
    if (magic !== WIRE_V3_MAGIC) {
      throw new Error(`Unexpected wire magic: 0x${magic.toString(16)}`);
    }
    const flags = dv.getUint8(o++);
    const isKeyframe = (flags & 1) !== 0;
    const hasAirdrop = (flags & 2) !== 0;
    const hasFullStats = (flags & 4) !== 0;
    const hasEvents = (flags & 8) !== 0;

    const tick = dv.getUint32(o, true);
    o += 4;
    const playerCount = dv.getUint16(o, true);
    o += 2;
    const viewerCount = dv.getUint16(o, true);
    o += 2;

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

      this.orbsMap.clear();
      this.orbsDirty = true;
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
      this.metaBySid.set(sid, {
        id,
        numeric_id,
        name,
        color,
        shape: SHAPES[shapeIdx] ?? 'circle',
        is_house,
        version,
      });
    }

    // 2. In-view detailed bots
    const inViewCount = dv.getUint16(o, true);
    o += 2;
    const bots: BotSnapshot[] = [];
    for (let i = 0; i < inViewCount; i++) {
      const sid = dv.getUint16(o, true);
      o += 2;
      const x = dv.getUint16(o, true) * 0.1;
      o += 2;
      const y = dv.getUint16(o, true) * 0.1;
      o += 2;
      const vx = dv.getInt16(o, true);
      o += 2;
      const vy = dv.getInt16(o, true);
      o += 2;
      const aim = dv.getInt16(o, true) * 0.001;
      o += 2;
      const energy = dv.getUint32(o, true) * 0.1;
      o += 4;
      const r = dv.getUint16(o, true) * 0.1;
      o += 2;
      const shield = dv.getUint8(o++) * 0.1;
      const dash_cd = dv.getUint8(o++) * 0.1;
      const dash_max = dv.getUint8(o++) * 0.1;
      const bflags = dv.getUint8(o++);
      const charge = dv.getUint8(o++) * 0.01;
      const orbit_angle = dv.getUint16(o, true) * 0.001;
      o += 2;
      const orbit_mask = dv.getUint8(o++);
      const orbit_slots = dv.getUint8(o++);
      const weapon = dv.getUint8(o++);
      const weapon_lv = dv.getUint8(o++);
      const ammo = dv.getUint8(o++);
      const kills = dv.getUint16(o, true);
      o += 2;
      const deaths = dv.getUint16(o, true);
      o += 2;
      const assists = dv.getUint16(o, true);
      o += 2;
      const streak = dv.getUint16(o, true);
      o += 2;
      const avg_us = dv.getUint16(o, true);
      o += 2;
      const alive_sec = dv.getUint32(o, true);
      o += 4;

      const meta = this.metaBySid.get(sid);
      this.statsBySid.set(sid, { energy, r, kills, deaths, assists, streak, avg_us, alive_sec });

      bots.push({
        id: meta?.id ?? `sid-${sid}`,
        numeric_id: meta?.numeric_id ?? 0,
        name: meta?.name ?? `Bot-${sid}`,
        color: meta?.color ?? '#38bdf8',
        shape: meta?.shape ?? 'circle',
        x,
        y,
        vx,
        vy,
        aim,
        energy,
        r,
        shield,
        dash_cd,
        dash_max,
        dashing: (bflags & 1) !== 0,
        decaying: (bflags & 2) !== 0,
        stealthed: (bflags & 4) !== 0,
        twin_cannon: (bflags & 8) !== 0,
        is_leader: (bflags & 16) !== 0,
        charge,
        orbit_angle,
        orbit_mask,
        orbit_slots,
        weapon,
        weapon_lv,
        ammo,
        kills,
        deaths,
        assists,
        streak,
        avg_us,
        alive_sec,
        is_house: meta?.is_house ?? false,
        version: meta?.version ?? 1,
      });
    }

    // 3. Off-screen bots (for minimap & leaderboard)
    const offScreenCount = dv.getUint16(o, true);
    o += 2;
    for (let i = 0; i < offScreenCount; i++) {
      const sidPacked = dv.getUint16(o, true);
      o += 2;
      const sid = sidPacked & 0x7fff;
      const is_leader = (sidPacked & 0x8000) !== 0;
      const x = dv.getUint8(o++) * 25.1;
      const y = dv.getUint8(o++) * 25.1;

      let stats = this.statsBySid.get(sid);
      if (hasFullStats) {
        const energy = dv.getUint32(o, true) * 0.1;
        o += 4;
        const kills = dv.getUint16(o, true);
        o += 2;
        const deaths = dv.getUint16(o, true);
        o += 2;
        const assists = dv.getUint16(o, true);
        o += 2;
        const streak = dv.getUint16(o, true);
        o += 2;
        const avg_us = dv.getUint16(o, true);
        o += 2;
        const alive_sec = dv.getUint32(o, true);
        o += 4;
        stats = { energy, r: stats?.r ?? 18, kills, deaths, assists, streak, avg_us, alive_sec };
        this.statsBySid.set(sid, stats);
      }

      const meta = this.metaBySid.get(sid);
      bots.push({
        id: meta?.id ?? `sid-${sid}`,
        numeric_id: meta?.numeric_id ?? 0,
        name: meta?.name ?? `Bot-${sid}`,
        color: meta?.color ?? '#38bdf8',
        shape: meta?.shape ?? 'circle',
        x,
        y,
        vx: 0,
        vy: 0,
        aim: 0,
        energy: stats?.energy ?? 0,
        r: stats?.r ?? 18,
        shield: 0,
        dash_cd: 0,
        dash_max: 4,
        dashing: false,
        decaying: false,
        stealthed: false,
        twin_cannon: false,
        is_leader,
        charge: 0,
        orbit_angle: 0,
        orbit_mask: 0,
        orbit_slots: 0,
        weapon: 0,
        weapon_lv: 1,
        ammo: 0,
        kills: stats?.kills ?? 0,
        deaths: stats?.deaths ?? 0,
        assists: stats?.assists ?? 0,
        streak: stats?.streak ?? 0,
        avg_us: stats?.avg_us ?? 0,
        alive_sec: stats?.alive_sec ?? 0,
        is_house: meta?.is_house ?? false,
        version: meta?.version ?? 1,
      });
    }

    // 4. In-view bullets
    const bulletCount = dv.getUint16(o, true);
    o += 2;
    const bullets: BulletSnapshot[] = [];
    for (let i = 0; i < bulletCount; i++) {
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
      const color = rgbHex(dv.getUint8(o), dv.getUint8(o + 1), dv.getUint8(o + 2));
      o += 3;
      const r = dv.getUint8(o++) * 0.1;
      const weapon = dv.getUint8(o++);
      const bflags = dv.getUint8(o++);
      bullets.push({
        id,
        owner_id: this.metaBySid.get(ownerSid)?.id ?? '',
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

    // 5. In-view orb deltas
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

    const orCount = dv.getUint16(o, true);
    o += 2;
    if (orCount > 0) {
      for (let i = 0; i < orCount; i++) {
        const id = dv.getUint32(o, true);
        o += 4;
        this.orbsMap.delete(id);
      }
      this.orbsDirty = true;
    }

    if (this.orbsDirty) {
      this.orbsCache = Array.from(this.orbsMap.values());
      this.orbsDirty = false;
    }

    // 6. Airdrop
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

    // 7. Weapon pickups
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

    // 8. Vortices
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
      vortices.push({
        id,
        owner_id: this.metaBySid.get(ownerSid)?.id ?? '',
        x,
        y,
        r,
        ttl,
      });
    }

    // 9. Events
    let events: ArenaEvent[] = [];
    if (hasEvents) {
      const evLen = dv.getUint32(o, true);
      o += 4;
      const evText = textDecoder.decode(bytes.subarray(o, o + evLen));
      o += evLen;
      events = JSON.parse(evText) as ArenaEvent[];
    }

    // 10. Derive Top 10 leaderboard locally (matching world.rs sort: energy desc, kills desc)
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
