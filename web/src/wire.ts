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

type WireBotMeta = [number, string, string, string, number, number];
type WireBot = [
  string, number, number, number, number, number, number, number, number,
  number, number, number, number, number, number, number, number, number,
  number, number, number, number, number, number, number,
];
type WireBullet = [number, string, number, number, number, number, string, number, number, number];
type WireOrb = [number, number, number, number, number];
type WireAirdrop = [number, number, number, number, number, number, number];
type WireWeaponPickup = [number, number, number, number, number];
type WireVortex = [number, string, number, number, number, number];
type WireLeaderboard = [
  string, string, string, string, number, number, number, number, number,
  number, number, number, number,
];

interface WireFrame {
  f?: number;
  t: number;
  bid?: string;
  as?: number;
  cr?: number;
  pc: number;
  pl?: CircleZone[];
  nb?: CircleZone[];
  ad?: WireAirdrop | null;
  wp?: WireWeaponPickup[];
  vx?: WireVortex[];
  bm?: Record<string, WireBotMeta>;
  b: WireBot[];
  bu?: WireBullet[];
  oa?: WireOrb[];
  or?: number[];
  ev?: ArenaEvent[];
  lb: WireLeaderboard[];
}

interface CachedBotMeta {
  numeric_id: number;
  name: string;
  color: string;
  shape: BotShape;
  is_house: boolean;
  version: number;
}

const textDecoder = new TextDecoder();

async function inflateRawToString(buf: ArrayBuffer): Promise<string> {
  const ds = new DecompressionStream('deflate-raw');
  const writer = ds.writable.getWriter();
  writer.write(new Uint8Array(buf));
  writer.close();
  const outBuf = await new Response(ds.readable).arrayBuffer();
  return textDecoder.decode(outBuf);
}

export class WireDecoder {
  private buildId = '';
  private arenaSize = 6400;
  private centerRadius = 920;
  private pillars: CircleZone[] = [];
  private nebulae: CircleZone[] = [];
  private orbsMap = new Map<number, OrbSnapshot>();
  private botMeta = new Map<string, CachedBotMeta>();
  private orbsCache: OrbSnapshot[] = [];
  private orbsDirty = true;

  reset(): void {
    this.orbsMap.clear();
    this.botMeta.clear();
    this.orbsCache = [];
    this.orbsDirty = true;
  }

  async decodeBinary(buf: ArrayBuffer): Promise<WorldSnapshot> {
    const jsonText = await inflateRawToString(buf);
    const frame = JSON.parse(jsonText) as WireFrame;
    return this.applyFrame(frame);
  }

  private applyFrame(frame: WireFrame): WorldSnapshot {
    if (frame.f === 1) {
      if (frame.bid !== undefined) this.buildId = frame.bid;
      if (frame.as !== undefined) this.arenaSize = frame.as;
      if (frame.cr !== undefined) this.centerRadius = frame.cr;
      if (frame.pl !== undefined) this.pillars = frame.pl;
      if (frame.nb !== undefined) this.nebulae = frame.nb;
      this.orbsMap.clear();
      this.orbsDirty = true;
    }

    if (frame.bm) {
      for (const [id, m] of Object.entries(frame.bm)) {
        this.botMeta.set(id, {
          numeric_id: m[0],
          name: m[1],
          color: m[2],
          shape: m[3] as BotShape,
          is_house: m[4] !== 0,
          version: m[5],
        });
      }
    }

    if (frame.or && frame.or.length > 0) {
      for (const id of frame.or) {
        this.orbsMap.delete(id);
      }
      this.orbsDirty = true;
    }
    if (frame.oa && frame.oa.length > 0) {
      for (const o of frame.oa) {
        this.orbsMap.set(o[0], {
          id: o[0],
          x: o[1],
          y: o[2],
          v: o[3],
          rich: o[4] !== 0,
        });
      }
      this.orbsDirty = true;
    }
    if (this.orbsDirty) {
      this.orbsCache = Array.from(this.orbsMap.values());
      this.orbsDirty = false;
    }

    const bots: BotSnapshot[] = frame.b.map((row) => {
      const id = row[0];
      const meta = this.botMeta.get(id);
      const flags = row[11];
      return {
        id,
        numeric_id: meta?.numeric_id ?? 0,
        name: meta?.name ?? id,
        color: meta?.color ?? '#38bdf8',
        shape: (meta?.shape ?? 'circle') as BotShape,
        x: row[1],
        y: row[2],
        vx: row[3],
        vy: row[4],
        aim: row[5],
        energy: row[6],
        r: row[7],
        shield: row[8],
        dash_cd: row[9],
        dash_max: row[10],
        dashing: (flags & 1) !== 0,
        decaying: (flags & 2) !== 0,
        stealthed: (flags & 4) !== 0,
        twin_cannon: (flags & 8) !== 0,
        is_leader: (flags & 16) !== 0,
        charge: row[12],
        orbit_angle: row[13],
        orbit_mask: row[14],
        orbit_slots: row[15],
        weapon: row[16],
        weapon_lv: row[17],
        ammo: row[18],
        kills: row[19],
        deaths: row[20],
        assists: row[21],
        streak: row[22],
        avg_us: row[23],
        alive_sec: row[24],
        is_house: meta?.is_house ?? false,
        version: meta?.version ?? 1,
      };
    });

    const bullets: BulletSnapshot[] = (frame.bu ?? []).map((row) => {
      const flags = row[9];
      return {
        id: row[0],
        owner_id: row[1],
        x: row[2],
        y: row[3],
        vx: row[4],
        vy: row[5],
        color: row[6],
        r: row[7],
        weapon: row[8],
        heavy: (flags & 1) !== 0,
        bounced: (flags & 2) !== 0,
      };
    });

    const airdrop: AirdropSnapshot | null = frame.ad
      ? {
          state: frame.ad[0],
          x: frame.ad[1],
          y: frame.ad[2],
          timer: frame.ad[3],
          hp: frame.ad[4],
          max_hp: frame.ad[5],
          r: frame.ad[6],
        }
      : null;

    const weapon_pickups: WeaponPickupSnapshot[] = (frame.wp ?? []).map((row) => ({
      id: row[0],
      x: row[1],
      y: row[2],
      weapon: row[3],
      ttl: row[4],
    }));

    const vortices: VortexSnapshot[] = (frame.vx ?? []).map((row) => ({
      id: row[0],
      owner_id: row[1],
      x: row[2],
      y: row[3],
      r: row[4],
      ttl: row[5],
    }));

    const leaderboard: LeaderboardEntry[] = frame.lb.map((row) => ({
      id: row[0],
      name: row[1],
      color: row[2],
      shape: row[3] as BotShape,
      energy: row[4],
      kills: row[5],
      deaths: row[6],
      assists: row[7],
      streak: row[8],
      avg_us: row[9],
      alive_sec: row[10],
      is_house: row[11] !== 0,
      version: row[12],
    }));

    return {
      t: frame.t,
      build_id: this.buildId || undefined,
      arena_size: this.arenaSize,
      center_radius: this.centerRadius,
      player_count: frame.pc,
      pillars: this.pillars,
      nebulae: this.nebulae,
      airdrop,
      weapon_pickups,
      vortices,
      bots,
      bullets,
      orbs: this.orbsCache,
      events: frame.ev ?? [],
      leaderboard,
    };
  }
}
