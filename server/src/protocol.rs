use serde::{Deserialize, Serialize};

pub const ARENA_SIZE: f32 = 6400.0;
pub const CENTER_ZONE_RADIUS: f32 = 920.0;
pub const TICK_HZ: u64 = 20;
pub const DT: f32 = 1.0 / (TICK_HZ as f32);

pub const MAX_WASM_BYTES: usize = 512 * 1024;
pub const MAX_BOT_MEMORY_BYTES: usize = 2 * 1024 * 1024;
pub const FUEL_PER_TICK: u64 = 300_000;

pub const CURRENT_ABI_VERSION: u32 = 4;
pub const MIN_SUPPORTED_ABI_VERSION: u32 = 2;
pub const MAILBOX_INPUT_OFFSET: usize = 0;
pub const MAILBOX_V2_WRITE_LEN: usize = 1392;
pub const MAILBOX_V3_WRITE_LEN: usize = 1504;
pub const MAILBOX_OUTPUT_OFFSET: usize = 1536;
pub const MAILBOX_MIN_MEMORY: usize = 1600;
pub const MAILBOX_V4_EXT_OFFSET: usize = 1600;
pub const MAILBOX_V4_WRITE_LEN: usize = 3488;
pub const MAILBOX_V4_MIN_MEMORY: usize = 4096;
pub const MAX_VISIBLE_ENEMIES: usize = 16;
pub const MAX_VISIBLE_BULLETS: usize = 24;
pub const MAX_VISIBLE_ORBS: usize = 32;
pub const MAX_VISIBLE_WEAPON_PICKUPS: usize = 6;
pub const MAX_VISIBLE_VORTICES: usize = 12;

pub const WEAPON_PULSE: u8 = 0;
pub const WEAPON_SHOTGUN: u8 = 1;
pub const WEAPON_RAILGUN: u8 = 2;
pub const WEAPON_HOMING: u8 = 3;
pub const WEAPON_NOVA: u8 = 4;
pub const WEAPON_BOOMERANG: u8 = 5;
pub const WEAPON_CLUSTER: u8 = 6;
pub const WEAPON_ARC: u8 = 7;
pub const WEAPON_PIERCER: u8 = 8;
pub const WEAPON_EMP: u8 = 9;
pub const WEAPON_RICOCHET: u8 = 10;
pub const WEAPON_MINIGUN: u8 = 11;
pub const WEAPON_MINE: u8 = 12;
pub const WEAPON_VORTEX: u8 = 13;
pub const WEAPON_SIPHON: u8 = 14;
pub const WEAPON_MORTAR: u8 = 15;
pub const WEAPON_SHOCKWAVE: u8 = 16;
pub const WEAPON_PLASMA_NOVA: u8 = 17;

pub const ACTION_FIRE: u32 = 1 << 0;
pub const ACTION_DASH: u32 = 1 << 1;
pub const ACTION_CHARGE: u32 = 1 << 2;

pub const PILLAR_RADIUS: f32 = 156.0;
pub const NEBULA_RADIUS: f32 = 320.0;
pub const AIRDROP_RADIUS: f32 = 34.0;
pub const AIRDROP_MAX_HP: f32 = 120.0;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CircleZone {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

pub fn arena_pillars() -> [CircleZone; 8] {
    let center = ARENA_SIZE * 0.5;
    let dist = 1650.0;
    let mut out = [CircleZone { x: 0.0, y: 0.0, r: PILLAR_RADIUS }; 8];
    for (i, slot) in out.iter_mut().enumerate() {
        let deg = 22.5 + (i as f32) * 45.0;
        let rad = deg.to_radians();
        slot.x = center + rad.cos() * dist;
        slot.y = center + rad.sin() * dist;
    }
    out
}

pub fn arena_nebulae() -> [CircleZone; 4] {
    [
        CircleZone { x: 1450.0, y: 1450.0, r: NEBULA_RADIUS },
        CircleZone { x: ARENA_SIZE - 1450.0, y: 1450.0, r: NEBULA_RADIUS },
        CircleZone { x: 1450.0, y: ARENA_SIZE - 1450.0, r: NEBULA_RADIUS },
        CircleZone { x: ARENA_SIZE - 1450.0, y: ARENA_SIZE - 1450.0, r: NEBULA_RADIUS },
    ]
}

pub const ALLOWED_SHAPES: [&str; 10] = [
    "circle",
    "hex",
    "diamond",
    "triangle",
    "star",
    "octa",
    "blade",
    "cross",
    "pentagon",
    "crescent",
];

pub fn hash_u32(text: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in text.as_bytes() {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    if hash == 0 { 1 } else { hash }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisibleEnemy {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub energy: f32,
    pub radius: f32,
    pub bot_id: u32,
    pub is_ally: bool,
    pub weapon_id: u32,
    pub weapon_level: u32,
    pub aim_angle: f32,
    pub shield_remaining: f32,
    pub charge_progress: f32,
    pub kill_streak: u32,
    pub orbit_ready_count: u32,
    pub status_flags: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisibleBullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub weapon_id: u32,
    pub damage: f32,
    pub pct_damage: f32,
    pub radius: f32,
    pub ttl: f32,
    pub aoe_radius: f32,
    pub owner_bot_id: u32,
    pub flags: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisibleOrb {
    pub x: f32,
    pub y: f32,
    pub value: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisibleWeaponPickup {
    pub x: f32,
    pub y: f32,
    pub weapon_id: u32,
    pub ttl: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisiblePillar {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisibleVortex {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub ttl: f32,
    pub dps: f32,
    pub kind: u32,
    pub owner_bot_id: u32,
}

#[derive(Clone, Debug)]
pub struct BotVisionInput {
    pub tick: u32,
    pub self_id: u32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub energy: f32,
    pub radius: f32,
    pub fire_cooldown: f32,
    pub dash_cooldown: f32,
    pub shield_remaining: f32,
    pub leader_angle: f32,
    pub charge_progress: f32,
    pub stealthed: bool,
    pub revealed: bool,
    pub airdrop_state: u32,
    pub airdrop_x: f32,
    pub airdrop_y: f32,
    pub airdrop_value: f32,
    pub nearest_pillar: CircleZone,
    pub nearest_nebula: CircleZone,
    pub weapon_id: u32,
    pub weapon_ammo: u32,
    pub weapon_ttl: f32,
    pub weapon_level: u32,
    pub kill_streak: u32,
    pub combat_grace: f32,
    pub dash_timer: f32,
    pub orbit_ready_count: u32,
    pub max_speed: f32,
    pub accel: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub center_radius: f32,
    pub next_center_x: f32,
    pub next_center_y: f32,
    pub center_shift_timer: f32,
    pub pillars: [VisiblePillar; 8],
    pub nebulae: [CircleZone; 4],
    pub vortices: Vec<VisibleVortex>,
    pub weapon_pickups: Vec<VisibleWeaponPickup>,
    pub enemies: Vec<VisibleEnemy>,
    pub bullets: Vec<VisibleBullet>,
    pub orbs: Vec<VisibleOrb>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BotDecision {
    pub move_angle: f32,
    pub move_speed: f32,
    pub aim_angle: f32,
    pub fire: bool,
    pub dash: bool,
    pub charge: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct BotSnapshot {
    pub id: String,
    pub numeric_id: u32,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub aim: f32,
    pub energy: f32,
    pub r: f32,
    pub shield: f32,
    pub dash_cd: f32,
    pub dash_max: f32,
    pub dashing: bool,
    pub decaying: bool,
    pub charge: f32,
    pub stealthed: bool,
    pub orbit_angle: f32,
    pub orbit_mask: u8,
    pub orbit_slots: u8,
    pub twin_cannon: bool,
    pub weapon: u8,
    pub weapon_lv: u8,
    pub ammo: u8,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    #[serde(default)]
    pub kills_1h: u32,
    #[serde(default)]
    pub deaths_1h: u32,
    #[serde(default)]
    pub assists_1h: u32,
    #[serde(default)]
    pub damage_1h: u32,
    pub streak: u32,
    pub avg_us: f32,
    pub alive_sec: f32,
    pub is_house: bool,
    pub is_leader: bool,
    pub version: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct BulletSnapshot {
    pub id: u64,
    pub owner_id: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub color: String,
    pub r: f32,
    pub weapon: u8,
    pub heavy: bool,
    pub bounced: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct WeaponPickupSnapshot {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub weapon: u8,
    pub ttl: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct VortexSnapshot {
    pub id: u64,
    pub owner_id: String,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub ttl: f32,
    pub kind: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct AirdropSnapshot {
    pub state: u32,
    pub x: f32,
    pub y: f32,
    pub timer: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub r: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrbSnapshot {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub v: f32,
    pub rich: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArenaEvent {
    Fire {
        x: f32,
        y: f32,
        angle: f32,
        color: String,
        bot_id: String,
        weapon: u8,
        heavy: bool,
    },
    WeaponPickup {
        x: f32,
        y: f32,
        weapon: u8,
        bot_id: String,
        bot_name: String,
    },
    Explosion {
        x: f32,
        y: f32,
        radius: f32,
        color: String,
    },
    Lightning {
        points: Vec<(f32, f32)>,
        color: String,
    },
    EmpWave {
        x: f32,
        y: f32,
        radius: f32,
        color: String,
    },
    SiphonBeam {
        sx: f32,
        sy: f32,
        tx: f32,
        ty: f32,
        amount: f32,
    },
    Bounce {
        x: f32,
        y: f32,
        color: String,
    },
    AirdropLanded {
        x: f32,
        y: f32,
    },
    AirdropBroken {
        x: f32,
        y: f32,
        breaker_name: String,
        breaker_color: String,
        bounty: f32,
    },
    Dash {
        x: f32,
        y: f32,
        angle: f32,
        color: String,
        bot_id: String,
    },
    Hit {
        x: f32,
        y: f32,
        color: String,
        target_id: String,
    },
    Clash {
        x: f32,
        y: f32,
    },
    Kill {
        x: f32,
        y: f32,
        killer_name: String,
        victim_name: String,
        killer_color: String,
        victim_color: String,
        bounty: f32,
        assist_count: u32,
        killer_streak: u32,
        victim_streak: u32,
        shutdown_bonus: f32,
        victim_id: String,
        killer_id: String,
    },
    Pickup {
        x: f32,
        y: f32,
        value: f32,
        bot_id: String,
        bot_x: f32,
        bot_y: f32,
    },
    Spawn {
        x: f32,
        y: f32,
        color: String,
        name: String,
        bot_id: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub id: String,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub energy: f32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub streak: u32,
    pub avg_us: f32,
    pub alive_sec: f32,
    pub is_house: bool,
    pub version: u32,
    #[serde(default)]
    pub damage_1h: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorldSnapshot {
    pub t: u32,
    pub build_id: &'static str,
    pub arena_size: f32,
    pub center_radius: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub next_center_x: Option<f32>,
    pub next_center_y: Option<f32>,
    pub center_shift_sec: f32,
    pub player_count: usize,
    pub pillars: Vec<CircleZone>,
    pub nebulae: Vec<CircleZone>,
    pub airdrop: Option<AirdropSnapshot>,
    pub weapon_pickups: Vec<WeaponPickupSnapshot>,
    pub vortices: Vec<VortexSnapshot>,
    pub bots: Vec<BotSnapshot>,
    pub bullets: Vec<BulletSnapshot>,
    pub orbs: Vec<OrbSnapshot>,
    pub events: Vec<ArenaEvent>,
    pub leaderboard: Vec<LeaderboardEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BotErrorLog {
    pub tick: u32,
    pub timestamp: u64,
    pub message: String,
}

pub fn sanitize_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let char_count = trimmed.chars().count();
    if char_count == 0 || char_count > 20 {
        return Err("AI 名称长度需要在 1 到 20 个字符之间".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("AI 名称不能包含控制字符".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn sanitize_color(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        return Err("颜色格式必须是 #RRGGBB".to_string());
    }
    Ok(trimmed.to_lowercase())
}

pub fn sanitize_shape(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_lowercase();
    if !ALLOWED_SHAPES.contains(&trimmed.as_str()) {
        return Err("不支持的战机外形".to_string());
    }
    Ok(trimmed)
}
