export type BotShape =
  | 'hex'
  | 'circle'
  | 'diamond'
  | 'triangle'
  | 'star'
  | 'octa'
  | 'blade'
  | 'cross'
  | 'pentagon'
  | 'crescent';

export interface BotSnapshot {
  id: string;
  numeric_id: number;
  name: string;
  color: string;
  shape: BotShape;
  x: number;
  y: number;
  vx: number;
  vy: number;
  aim: number;
  energy: number;
  r: number;
  shield: number;
  dash_cd: number;
  dash_max: number;
  dashing: boolean;
  decaying: boolean;
  charge: number;
  stealthed: boolean;
  orbit_angle: number;
  orbit_mask: number;
  orbit_slots: number;
  twin_cannon: boolean;
  weapon: number;
  weapon_lv: number;
  ammo: number;
  kills: number;
  deaths: number;
  assists: number;
  kills_1h?: number;
  deaths_1h?: number;
  assists_1h?: number;
  damage_1h?: number;
  streak?: number;
  avg_us: number;
  alive_sec: number;
  is_house: boolean;
  is_leader: boolean;
  version: number;
}

export interface BulletSnapshot {
  id: number;
  owner_id: string;
  x: number;
  y: number;
  vx: number;
  vy: number;
  color: string;
  r: number;
  weapon: number;
  heavy: boolean;
  bounced: boolean;
}

export interface WeaponPickupSnapshot {
  id: number;
  x: number;
  y: number;
  weapon: number;
  ttl: number;
}

export interface VortexSnapshot {
  id: number;
  owner_id: string;
  x: number;
  y: number;
  r: number;
  ttl: number;
  kind?: number;
}

export interface CircleZone {
  x: number;
  y: number;
  r: number;
}

export interface AirdropSnapshot {
  state: number;
  x: number;
  y: number;
  timer: number;
  hp: number;
  max_hp: number;
  r: number;
}

export interface OrbSnapshot {
  id: number;
  x: number;
  y: number;
  v: number;
  rich: boolean;
}

export type ArenaEvent =
  | { kind: 'fire'; x: number; y: number; angle: number; color: string; bot_id: string; weapon: number; heavy: boolean }
  | { kind: 'weapon_pickup'; x: number; y: number; weapon: number; bot_id: string; bot_name: string }
  | { kind: 'explosion'; x: number; y: number; radius: number; color: string }
  | { kind: 'lightning'; points: [number, number][]; color: string }
  | { kind: 'emp_wave'; x: number; y: number; radius: number; color: string }
  | { kind: 'siphon_beam'; sx: number; sy: number; tx: number; ty: number; amount: number }
  | { kind: 'bounce'; x: number; y: number; color: string }
  | { kind: 'airdrop_landed'; x: number; y: number }
  | { kind: 'airdrop_broken'; x: number; y: number; breaker_name: string; breaker_color: string; bounty: number }
  | { kind: 'dash'; x: number; y: number; angle: number; color: string; bot_id: string }
  | { kind: 'hit'; x: number; y: number; color: string; target_id: string }
  | { kind: 'clash'; x: number; y: number }
  | {
      kind: 'kill';
      x: number;
      y: number;
      killer_name: string;
      victim_name: string;
      killer_color: string;
      victim_color: string;
      bounty: number;
      assist_count: number;
      killer_streak?: number;
      victim_streak?: number;
      shutdown_bonus?: number;
      victim_id: string;
      killer_id: string;
    }
  | { kind: 'pickup'; x: number; y: number; value: number; bot_id: string; bot_x: number; bot_y: number }
  | { kind: 'spawn'; x: number; y: number; color: string; name: string; bot_id: string };

export interface LeaderboardEntry {
  id: string;
  name: string;
  color: string;
  shape: BotShape;
  energy: number;
  kills: number;
  deaths: number;
  assists: number;
  kills_1h?: number;
  deaths_1h?: number;
  assists_1h?: number;
  damage_1h?: number;
  streak?: number;
  avg_us: number;
  alive_sec: number;
  is_house: boolean;
  version: number;
}

export interface WorldSnapshot {
  t: number;
  build_id?: string;
  arena_size: number;
  center_radius: number;
  center_x?: number;
  center_y?: number;
  next_center_x?: number | null;
  next_center_y?: number | null;
  center_shift_sec?: number;
  player_count: number;
  viewer_count?: number;
  pillars: CircleZone[];
  nebulae: CircleZone[];
  airdrop: AirdropSnapshot | null;
  weapon_pickups: WeaponPickupSnapshot[];
  vortices?: VortexSnapshot[];
  bots: BotSnapshot[];
  bullets: BulletSnapshot[];
  orbs: OrbSnapshot[];
  events: ArenaEvent[];
  leaderboard: LeaderboardEntry[];
}

export interface BotErrorLog {
  tick: number;
  timestamp: number;
  message: string;
}

export interface BotStatusResponse {
  id: string;
  numeric_id: number;
  name: string;
  color: string;
  shape: BotShape;
  version: number;
  abi_version: number;
  latest_abi_version: number;
  alive: boolean;
  energy: number;
  kills: number;
  deaths: number;
  assists: number;
  streak?: number;
  avg_us: number;
  alive_sec: number;
  rank: number | null;
  errors: BotErrorLog[];
}

export interface SavedBotCreds {
  id: string;
  numeric_id?: number;
  token: string;
  name: string;
  color: string;
  shape: BotShape;
  version: number;
}

export interface KillFeedItem {
  id: string;
  killerName: string;
  victimName: string;
  killerColor: string;
  victimColor: string;
  bounty: number;
  assistCount: number;
  killerStreak?: number;
  victimStreak?: number;
  createdAt: number;
}

export interface CameraState {
  x: number;
  y: number;
  zoom: number;
}

export const NEON_PALETTE = [
  '#00f0ff',
  '#ff2e88',
  '#a855f7',
  '#34d399',
  '#fbbf24',
  '#f97316',
  '#38bdf8',
  '#f43f5e',
  '#84cc16',
  '#e879f9',
  '#2dd4bf',
  '#818cf8',
];

export const SHAPE_OPTIONS: { value: BotShape; label: string }[] = [
  { value: 'blade', label: '双翼截击' },
  { value: 'hex', label: '六棱星堡' },
  { value: 'crescent', label: '弯月幽影' },
  { value: 'star', label: '脉冲星芒' },
  { value: 'diamond', label: '棱镜战梭' },
  { value: 'triangle', label: '锋刃战机' },
  { value: 'octa', label: '重装八棱' },
  { value: 'cross', label: '十字光核' },
  { value: 'pentagon', label: '五角神盾' },
  { value: 'circle', label: '星核圆环' },
];

export const WEAPON_META: Record<number, { name: string; short: string; color: string }> = {
  0: { name: '脉冲炮', short: '', color: '#38bdf8' },
  1: { name: '散弹风暴', short: '散弹', color: '#f97316' },
  2: { name: '星轨狙击', short: '狙击', color: '#67e8f9' },
  3: { name: '幽影追踪', short: '追踪', color: '#e879f9' },
  4: { name: '等离子榴弹', short: '榴弹', color: '#84cc16' },
  5: { name: '回旋光刃', short: '光刃', color: '#2dd4bf' },
  6: { name: '裂变集束', short: '集束', color: '#fb923c' },
  7: { name: '连锁电弧', short: '电弧', color: '#60a5fa' },
  8: { name: '穿透钻头', short: '钻头', color: '#f43f5e' },
  9: { name: '电磁脉冲', short: '脉冲', color: '#818cf8' },
  10: { name: '弹跳台球', short: '台球', color: '#fde047' },
  11: { name: '极速加特林', short: '机枪', color: '#facc15' },
  12: { name: '定时星雷', short: '星雷', color: '#ef4444' },
  13: { name: '引力黑洞', short: '黑洞', color: '#a855f7' },
  14: { name: '吸血光矛', short: '吸血', color: '#ec4899' },
  15: { name: '星陨迫击炮', short: '迫击', color: '#f97316' },
  16: { name: '震荡脉冲', short: '震荡', color: '#22d3ee' },
  17: { name: '裂变火海', short: '火海', color: '#fb7185' },
};

export const WEAPON_LEVEL_COLORS: Record<number, string> = {
  1: '#e2e8f0',
  2: '#38bdf8',
  3: '#c084fc',
  4: '#fde047',
  5: '#fb7185',
};
