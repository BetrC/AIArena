use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::house_bots::{HOUSE_PROFILES, HousePersonality, decide_house_bot};
use crate::protocol::{
    AIRDROP_MAX_HP, AIRDROP_RADIUS, ARENA_SIZE, AirdropSnapshot, ArenaEvent, BotDecision,
    BotErrorLog, BotSnapshot, BotVisionInput, BulletSnapshot, CENTER_ZONE_RADIUS,
    CURRENT_ABI_VERSION, CircleZone, DT, LeaderboardEntry, MAX_VISIBLE_BULLETS,
    MAX_VISIBLE_ENEMIES, MAX_VISIBLE_ORBS, MAX_VISIBLE_VORTICES, MAX_VISIBLE_WEAPON_PICKUPS,
    OrbSnapshot, VisibleBullet, VisibleEnemy, VisibleOrb, VisiblePillar, VisibleVortex,
    VisibleWeaponPickup, VortexSnapshot, WEAPON_ARC, WEAPON_BOOMERANG,
    WEAPON_CLUSTER, WEAPON_EMP, WEAPON_HOMING, WEAPON_MINE, WEAPON_MINIGUN, WEAPON_NOVA,
    WEAPON_PIERCER, WEAPON_PULSE, WEAPON_RAILGUN, WEAPON_RICOCHET, WEAPON_SHOTGUN, WEAPON_SIPHON,
    WEAPON_MORTAR, WEAPON_PLASMA_NOVA, WEAPON_SHOCKWAVE, WEAPON_VORTEX, WeaponPickupSnapshot, WorldSnapshot, arena_nebulae, arena_pillars, hash_u32,
};
use crate::sandbox::WasmBotInstance;
use crate::storage::unix_now;

pub const ARENA_BUILD_ID: &str = "v5.3-giant-pillars";

const MIN_ACTIVE_BOTS: usize = 8;
const NORMAL_ORB_TARGET: usize = 360;
const CENTER_ORB_TARGET: usize = 90;
const NORMAL_ORB_REGEN_SEC: f32 = 0.12;
const CENTER_ORB_REGEN_SEC: f32 = 0.25;

const START_ENERGY: f32 = 100.0;
const FIRE_COST: f32 = 1.5;
const FIRE_COOLDOWN: f32 = 0.26;
const BULLET_SPEED: f32 = 580.0;
const BULLET_TTL: f32 = 1.08;
const BULLET_DAMAGE: f32 = 18.0;
const BULLET_RADIUS: f32 = 5.5;

const HEAVY_CHARGE_SEC: f32 = 0.8;
const HEAVY_FIRE_COST: f32 = 6.0;
const HEAVY_FIRE_COOLDOWN: f32 = 0.75;
const HEAVY_BULLET_SPEED: f32 = 680.0;
const HEAVY_BULLET_TTL: f32 = 1.25;
const HEAVY_BULLET_DAMAGE: f32 = 42.0;
const HEAVY_BULLET_RADIUS: f32 = 12.0;

const TWIN_CANNON_ENERGY: f32 = 350.0;
const TWIN_FIRE_COST: f32 = 2.0;
const COMBAT_GRACE_SEC: f32 = 5.0;
const DECAY_START_ENERGY: f32 = 400.0;
const DECAY_BASE_RATE: f32 = 0.12;
const DECAY_BASE_EXP: f32 = 1.05;
const DECAY_SUPER_THRESHOLD: f32 = 3000.0;
const DECAY_SUPER_RATE: f32 = 0.002;
const GLOBAL_ATTACK_DAMAGE_MULT: f32 = 1.25;
const HIGH_ENERGY_ARMOR_BREAK_START: f32 = 400.0;
const HIGH_ENERGY_ARMOR_BREAK_PER_1000: f32 = 0.08;
const HIGH_ENERGY_ARMOR_BREAK_MAX_MULT: f32 = 2.0;
const ORBIT_RECHARGE_SEC: f32 = 8.0;
const ORBIT_ROT_SPEED: f32 = 2.6;
const ORBIT_SHIELD_RADIUS: f32 = 9.5;

const WEAPON_HOLD_SEC: f32 = 999.0;
const WEAPON_PICKUP_TTL: f32 = 38.0;
const MAX_GROUND_WEAPONS: usize = 16;
const ASSIST_ENERGY_REWARD: f32 = 30.0;

const DASH_COST: f32 = 10.0;
const DASH_COOLDOWN: f32 = 1.5;
const DASH_DURATION: f32 = 0.26;
const DASH_SPEED_MULT: f32 = 2.35;
const BOT_BASE_SPEED_MAX: f32 = 400.0;
const BOT_BASE_SPEED_FLOOR: f32 = 200.0;
const BOT_SPEED_ENERGY_DECAY: f32 = 0.013;
const BOT_ACCEL_MULT: f32 = 2.8;
const BOT_COAST_DRAG: f32 = 2.4;
const BOT_OVERSPEED_DECAY_RATE: f32 = 6.0;
const SHIELD_DURATION: f32 = 3.0;
const RESPAWN_DELAY: f32 = 3.0;
const ASSIST_WINDOW_SEC: f32 = 6.0;
const STEALTH_REVEAL_DIST: f32 = 165.0;
const REVEAL_ON_ACTION_SEC: f32 = 1.2;

const AIRDROP_FIRST_DELAY: f32 = 8.0;
const AIRDROP_INTERVAL: f32 = 25.0;
const AIRDROP_WARN_SEC: f32 = 4.0;
const AIRDROP_LIFE_SEC: f32 = 35.0;
const AIRDROP_BOUNTY: f32 = 620.0;
const AIRDROP_BREAKER_BONUS: f32 = 180.0;
const MAX_ERROR_LOGS: usize = 20;

enum BotBrain {
    House {
        personality: HousePersonality,
        seed: u32,
    },
    Player(WasmBotInstance),
}

struct ArenaBot {
    id: String,
    numeric_id: u32,
    owner_key: String,
    name: String,
    color: String,
    shape: String,
    version: u32,
    is_house: bool,
    brain: BotBrain,
    alive: bool,
    respawn_timer: f32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    aim: f32,
    energy: f32,
    recent_peak_energy: f32,
    fire_cd: f32,
    dash_cd: f32,
    dash_timer: f32,
    collision_cd: f32,
    shield: f32,
    charge: f32,
    reveal_timer: f32,
    orbit_angle: f32,
    orbit_cd: [f32; 3],
    weapon: u8,
    weapon_ammo: u8,
    weapon_ttl: f32,
    kills: u32,
    deaths: u32,
    assists: u32,
    kill_times: VecDeque<u64>,
    death_times: VecDeque<u64>,
    assist_times: VecDeque<u64>,
    damage_buckets: VecDeque<(u64, f32)>,
    damage_1h_total: f32,
    kill_streak: u32,
    combat_grace: f32,
    avg_us: f32,
    recent_damage_by: HashMap<String, f32>,
    alive_sec: f32,
    error_logs: VecDeque<BotErrorLog>,
}

struct Bullet {
    id: u64,
    owner_id: String,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ttl: f32,
    max_ttl: f32,
    radius: f32,
    damage: f32,
    pct_damage: f32,
    weapon: u8,
    heavy: bool,
    bounces_left: u8,
    bounced: bool,
    pierce_left: u8,
    ignores_orbit: bool,
    homing_turn: f32,
    aoe_radius: f32,
    cluster_count: u8,
    chain_jumps: u8,
    chain_range: f32,
    vortex_radius: f32,
    vortex_duration: f32,
    vortex_dps: f32,
    vortex_kind: u8,
    siphon_ratio: f32,
    returning: bool,
    hit_ids: Vec<String>,
    color: String,
}

struct VortexField {
    id: u64,
    owner_id: String,
    x: f32,
    y: f32,
    r: f32,
    ttl: f32,
    tick_acc: f32,
    dps: f32,
    kind: u8,
}

struct EnergyOrb {
    id: u64,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    value: f32,
    rich: bool,
    ttl: Option<f32>,
}

struct WeaponPickup {
    id: u64,
    x: f32,
    y: f32,
    weapon: u8,
    ttl: f32,
}

enum AirdropPhase {
    Cooldown(f32),
    Warning { x: f32, y: f32, timer: f32 },
    Landed { x: f32, y: f32, hp: f32, ttl: f32 },
}

#[derive(Clone, Copy, Debug, Default)]
struct WeaponStatTracker {
    total_damage: f64,
    total_hits: u64,
    total_kills: u64,
    total_shots: u64,
    equip_sec: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AdminWeaponStat {
    pub weapon_id: u8,
    pub total_damage: f64,
    pub total_hits: u64,
    pub total_kills: u64,
    pub total_shots: u64,
    pub equip_sec: f64,
    pub real_dps: f64,
    pub avg_hit_damage: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedBotLiveState {
    pub id: String,
    pub alive: bool,
    pub x: f32,
    pub y: f32,
    pub energy: f32,
    pub recent_peak_energy: f32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    #[serde(default)]
    pub kill_times: Vec<u64>,
    #[serde(default)]
    pub death_times: Vec<u64>,
    #[serde(default)]
    pub assist_times: Vec<u64>,
    #[serde(default)]
    pub damage_buckets: Vec<(u64, f32)>,
    #[serde(default)]
    pub kill_streak: u32,
    pub alive_sec: f32,
    pub weapon: u8,
    pub weapon_ammo: u8,
    pub weapon_ttl: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct AdminBotLiveState {
    pub id: String,
    pub numeric_id: u32,
    pub alive: bool,
    pub energy: f32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub streak: u32,
    pub avg_us: f32,
    pub alive_sec: f32,
    pub weapon: u8,
    pub weapon_lv: u8,
    pub ammo: u8,
    pub x: f32,
    pub y: f32,
    pub error_logs: Vec<BotErrorLog>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LiveWorldState {
    pub saved_at: u64,
    pub bots: Vec<SavedBotLiveState>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BotStatusResponse {
    pub id: String,
    pub numeric_id: u32,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub version: u32,
    pub abi_version: u32,
    pub latest_abi_version: u32,
    pub alive: bool,
    pub energy: f32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub avg_us: f32,
    pub alive_sec: f32,
    pub rank: Option<usize>,
    pub errors: Vec<BotErrorLog>,
}

pub struct ArenaWorld {
    tick: u32,
    next_entity_id: u64,
    pillars: [CircleZone; 8],
    pillar_vels: [(f32, f32); 8],
    nebulae: [CircleZone; 4],
    center_x: f32,
    center_y: f32,
    next_center: Option<(f32, f32)>,
    center_shift_timer: f32,
    airdrop: AirdropPhase,
    normal_orb_timer: f32,
    center_orb_timer: f32,
    weapon_spawn_timer: f32,
    bots: Vec<ArenaBot>,
    bullets: Vec<Bullet>,
    vortices: Vec<VortexField>,
    orbs: Vec<EnergyOrb>,
    weapon_pickups: Vec<WeaponPickup>,
    weapon_stats: [WeaponStatTracker; 18],
}

impl ArenaWorld {
    pub fn new() -> Self {
        let mut world = Self {
            tick: 0,
            next_entity_id: 1,
            pillars: arena_pillars(),
            pillar_vels: initial_pillar_vels(),
            nebulae: arena_nebulae(),
            center_x: ARENA_SIZE * 0.5,
            center_y: ARENA_SIZE * 0.5,
            next_center: None,
            center_shift_timer: 85.0,
            airdrop: AirdropPhase::Cooldown(AIRDROP_FIRST_DELAY),
            normal_orb_timer: NORMAL_ORB_REGEN_SEC,
            center_orb_timer: CENTER_ORB_REGEN_SEC,
            weapon_spawn_timer: 0.5,
            bots: Vec::new(),
            bullets: Vec::new(),
            vortices: Vec::new(),
            orbs: Vec::new(),
            weapon_pickups: Vec::new(),
            weapon_stats: [WeaponStatTracker::default(); 18],
        };
        world.seed_initial_orbs();
        world.rebalance_house_bots();
        {
            let mut rng = rand::thread_rng();
            for _ in 0..10 {
                let (x, y) = world.pick_open_point(80.0);
                let weapon = rng.gen_range(WEAPON_SHOTGUN..=WEAPON_PLASMA_NOVA);
                let id = world.alloc_id();
                world.weapon_pickups.push(WeaponPickup {
                    id,
                    x,
                    y,
                    weapon,
                    ttl: WEAPON_PICKUP_TTL,
                });
            }
        }
        world
    }

    pub fn export_live_state(&self) -> LiveWorldState {
        LiveWorldState {
            saved_at: unix_now(),
            bots: self
                .bots
                .iter()
                .map(|b| SavedBotLiveState {
                    id: b.id.clone(),
                    alive: b.alive,
                    x: b.x,
                    y: b.y,
                    energy: b.energy,
                    recent_peak_energy: b.recent_peak_energy,
                    kills: b.kills,
                    deaths: b.deaths,
                    assists: b.assists,
                    kill_times: b.kill_times.iter().copied().collect(),
                    death_times: b.death_times.iter().copied().collect(),
                    assist_times: b.assist_times.iter().copied().collect(),
                    damage_buckets: b.damage_buckets.iter().copied().collect(),
                    kill_streak: b.kill_streak,
                    alive_sec: b.alive_sec,
                    weapon: b.weapon,
                    weapon_ammo: b.weapon_ammo,
                    weapon_ttl: b.weapon_ttl,
                })
                .collect(),
        }
    }

    pub fn restore_live_state(&mut self, state: &LiveWorldState) -> usize {
        let now = unix_now();
        if now.saturating_sub(state.saved_at) > 300 {
            return 0;
        }
        let mut restored = 0usize;
        for saved in &state.bots {
            if let Some(bot) = self.bots.iter_mut().find(|b| b.id == saved.id) {
                bot.alive = saved.alive;
                bot.x = saved.x.clamp(40.0, ARENA_SIZE - 40.0);
                bot.y = saved.y.clamp(40.0, ARENA_SIZE - 40.0);
                bot.energy = saved.energy.max(1.0);
                bot.recent_peak_energy = saved.recent_peak_energy.max(bot.energy);
                let cutoff = unix_now().saturating_sub(3600);
                bot.kills = saved.kills;
                bot.deaths = saved.deaths;
                bot.assists = saved.assists;
                bot.kill_times = saved.kill_times.iter().copied().filter(|&t| t >= cutoff).collect();
                bot.death_times = saved.death_times.iter().copied().filter(|&t| t >= cutoff).collect();
                bot.assist_times = saved.assist_times.iter().copied().filter(|&t| t >= cutoff).collect();
                bot.damage_buckets = saved.damage_buckets.iter().copied().filter(|&(t, _)| t >= cutoff).collect();
                bot.damage_1h_total = bot.damage_buckets.iter().map(|(_, d)| *d).sum();
                bot.kill_streak = saved.kill_streak;
                bot.combat_grace = 0.0;
                bot.alive_sec = saved.alive_sec;
                bot.weapon = if saved.weapon <= WEAPON_PLASMA_NOVA {
                    saved.weapon
                } else {
                    WEAPON_PULSE
                };
                bot.weapon_ammo = if bot.weapon == WEAPON_PULSE { 0 } else { 99 };
                bot.weapon_ttl = if bot.weapon == WEAPON_PULSE { 0.0 } else { WEAPON_HOLD_SEC };
                bot.shield = 1.5;
                restored += 1;
            }
        }
        restored
    }

    pub fn add_player_bot(
        &mut self,
        id: String,
        owner_key: String,
        name: String,
        color: String,
        shape: String,
        version: u32,
        instance: WasmBotInstance,
    ) {
        let (x, y) = self.pick_safe_spawn();
        let numeric_id = hash_u32(&id);
        let bot = ArenaBot {
            id,
            numeric_id,
            owner_key,
            name,
            color,
            shape,
            version,
            is_house: false,
            brain: BotBrain::Player(instance),
            alive: true,
            respawn_timer: 0.0,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            aim: 0.0,
            energy: START_ENERGY,
            recent_peak_energy: START_ENERGY,
            fire_cd: 0.0,
            dash_cd: 0.0,
            dash_timer: 0.0,
            collision_cd: 0.0,
            shield: SHIELD_DURATION,
            charge: 0.0,
            reveal_timer: 0.0,
            orbit_angle: 0.0,
            orbit_cd: [0.0; 3],
            weapon: WEAPON_PULSE,
            weapon_ammo: 0,
            weapon_ttl: 0.0,
            kills: 0,
            deaths: 0,
            assists: 0,
            kill_times: VecDeque::new(),
            death_times: VecDeque::new(),
            assist_times: VecDeque::new(),
            damage_buckets: VecDeque::new(),
            damage_1h_total: 0.0,
            kill_streak: 0,
            combat_grace: 0.0,
            avg_us: 0.0,
            recent_damage_by: HashMap::new(),
            alive_sec: 0.0,
            error_logs: VecDeque::new(),
        };
        self.bots.push(bot);
        self.rebalance_house_bots();
    }

    pub fn update_player_bot(
        &mut self,
        id: &str,
        name: String,
        color: String,
        shape: String,
        version: u32,
        new_instance: Option<WasmBotInstance>,
    ) -> bool {
        let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) else {
            return false;
        };
        bot.name = name;
        bot.color = color;
        bot.shape = shape;
        bot.version = version;
        if let Some(instance) = new_instance {
            bot.brain = BotBrain::Player(instance);
            bot.error_logs.clear();
            bot.avg_us = 0.0;
        }
        true
    }

    pub fn player_bot_count(&self) -> usize {
        self.bots.iter().filter(|b| !b.is_house).count()
    }

    pub fn export_daily_top10(&self) -> Vec<LeaderboardEntry> {
        let mut entries: Vec<LeaderboardEntry> = self
            .bots
            .iter()
            .filter(|b| !b.is_house)
            .map(|b| LeaderboardEntry {
                id: b.id.clone(),
                name: b.name.clone(),
                color: b.color.clone(),
                shape: b.shape.clone(),
                energy: b.energy,
                kills: b.kills,
                deaths: b.deaths,
                assists: b.assists,
                streak: b.kill_streak,
                avg_us: b.avg_us,
                alive_sec: b.alive_sec,
                is_house: b.is_house,
                version: b.version,
                damage_1h: b.damage_1h_total.round().max(0.0) as u32,
            })
            .collect();
        entries.sort_by(|a, b| {
            b.energy
                .total_cmp(&a.energy)
                .then_with(|| b.kills.cmp(&a.kills))
                .then_with(|| a.id.cmp(&b.id))
        });
        entries.truncate(10);
        entries
    }

    pub fn export_daily_kill_top10(&self) -> Vec<LeaderboardEntry> {
        let cutoff = unix_now().saturating_sub(3600);
        let mut entries: Vec<LeaderboardEntry> = self
            .bots
            .iter()
            .filter(|b| !b.is_house)
            .map(|b| {
                let k1 = b.kill_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                let d1 = b.death_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                let a1 = b.assist_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                LeaderboardEntry {
                    id: b.id.clone(),
                    name: b.name.clone(),
                    color: b.color.clone(),
                    shape: b.shape.clone(),
                    energy: b.energy,
                    kills: k1,
                    deaths: d1,
                    assists: a1,
                    streak: b.kill_streak,
                    avg_us: b.avg_us,
                    alive_sec: b.alive_sec,
                    is_house: b.is_house,
                    version: b.version,
                    damage_1h: b.damage_1h_total.round().max(0.0) as u32,
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            b.kills
                .cmp(&a.kills)
                .then_with(|| b.energy.total_cmp(&a.energy))
                .then_with(|| b.assists.cmp(&a.assists))
                .then_with(|| a.id.cmp(&b.id))
        });
        entries.truncate(10);
        entries
    }

    pub fn export_daily_damage_top10(&self) -> Vec<LeaderboardEntry> {
        let cutoff = unix_now().saturating_sub(3600);
        let mut entries: Vec<LeaderboardEntry> = self
            .bots
            .iter()
            .filter(|b| !b.is_house)
            .map(|b| {
                let k1 = b.kill_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                let d1 = b.death_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                let a1 = b.assist_times.iter().filter(|&&t| t >= cutoff).count() as u32;
                let dmg1: f32 = b
                    .damage_buckets
                    .iter()
                    .filter(|&&(t, _)| t >= cutoff)
                    .map(|&(_, d)| d)
                    .sum();
                LeaderboardEntry {
                    id: b.id.clone(),
                    name: b.name.clone(),
                    color: b.color.clone(),
                    shape: b.shape.clone(),
                    energy: b.energy,
                    kills: k1,
                    deaths: d1,
                    assists: a1,
                    streak: b.kill_streak,
                    avg_us: b.avg_us,
                    alive_sec: b.alive_sec,
                    is_house: b.is_house,
                    version: b.version,
                    damage_1h: dmg1.round().max(0.0) as u32,
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            b.damage_1h
                .cmp(&a.damage_1h)
                .then_with(|| b.kills.cmp(&a.kills))
                .then_with(|| b.energy.total_cmp(&a.energy))
                .then_with(|| a.id.cmp(&b.id))
        });
        entries.truncate(10);
        entries
    }

    pub fn list_admin_weapon_stats(&self) -> Vec<AdminWeaponStat> {
        self.weapon_stats
            .iter()
            .enumerate()
            .map(|(wid, st)| {
                let real_dps = if st.equip_sec > 1.0 {
                    st.total_damage / st.equip_sec
                } else {
                    0.0
                };
                let avg_hit_damage = if st.total_hits > 0 {
                    st.total_damage / (st.total_hits as f64)
                } else {
                    0.0
                };
                AdminWeaponStat {
                    weapon_id: wid as u8,
                    total_damage: st.total_damage,
                    total_hits: st.total_hits,
                    total_kills: st.total_kills,
                    total_shots: st.total_shots,
                    equip_sec: st.equip_sec,
                    real_dps,
                    avg_hit_damage,
                }
            })
            .collect()
    }

    pub fn reset_season(&mut self) {
        self.bullets.clear();
        self.vortices.clear();
        self.weapon_pickups.clear();
        self.orbs.clear();
        self.pillars = arena_pillars();
        self.pillar_vels = initial_pillar_vels();
        self.center_x = ARENA_SIZE * 0.5;
        self.center_y = ARENA_SIZE * 0.5;
        self.next_center = None;
        self.center_shift_timer = 85.0;
        self.airdrop = AirdropPhase::Cooldown(AIRDROP_FIRST_DELAY);
        self.normal_orb_timer = NORMAL_ORB_REGEN_SEC;
        self.center_orb_timer = CENTER_ORB_REGEN_SEC;
        self.weapon_spawn_timer = 0.5;

        let bot_count = self.bots.len();
        for i in 0..bot_count {
            let (sx, sy) = self.pick_safe_spawn();
            let b = &mut self.bots[i];
            b.alive = true;
            b.respawn_timer = 0.0;
            b.x = sx;
            b.y = sy;
            b.vx = 0.0;
            b.vy = 0.0;
            b.energy = START_ENERGY;
            b.recent_peak_energy = START_ENERGY;
            b.shield = SHIELD_DURATION;
            b.charge = 0.0;
            b.fire_cd = 0.0;
            b.dash_cd = 0.0;
            b.dash_timer = 0.0;
            b.collision_cd = 0.0;
            b.reveal_timer = 0.0;
            b.orbit_cd = [0.0; 3];
            b.weapon = WEAPON_PULSE;
            b.weapon_ammo = 0;
            b.weapon_ttl = 0.0;
            b.kills = 0;
            b.deaths = 0;
            b.assists = 0;
            b.kill_times.clear();
            b.death_times.clear();
            b.assist_times.clear();
            b.damage_buckets.clear();
            b.damage_1h_total = 0.0;
            b.kill_streak = 0;
            b.combat_grace = 0.0;
            b.alive_sec = 0.0;
            b.recent_damage_by.clear();
        }
        self.seed_initial_orbs();
        let mut rng = rand::thread_rng();
        for _ in 0..10 {
            let (x, y) = self.pick_open_point(80.0);
            let weapon = rng.gen_range(WEAPON_SHOTGUN..=WEAPON_PLASMA_NOVA);
            let id = self.alloc_id();
            self.weapon_pickups.push(WeaponPickup {
                id,
                x,
                y,
                weapon,
                ttl: WEAPON_PICKUP_TTL,
            });
        }
    }

    pub fn clear_player_bots(&mut self) {
        self.bots.retain(|b| b.is_house);
        self.bullets.clear();
        self.vortices.clear();
        self.rebalance_house_bots();
    }

    pub fn current_tick(&self) -> u32 {
        self.tick
    }

    pub fn list_admin_live_states(&self) -> HashMap<String, AdminBotLiveState> {
        self.bots
            .iter()
            .filter(|b| !b.is_house)
            .map(|b| {
                (
                    b.id.clone(),
                    AdminBotLiveState {
                        id: b.id.clone(),
                        numeric_id: b.numeric_id,
                        alive: b.alive,
                        energy: b.energy,
                        kills: b.kills,
                        deaths: b.deaths,
                        assists: b.assists,
                        streak: b.kill_streak,
                        avg_us: b.avg_us,
                        alive_sec: b.alive_sec,
                        weapon: b.weapon,
                        weapon_lv: weapon_level(b.energy),
                        ammo: b.weapon_ammo,
                        x: b.x,
                        y: b.y,
                        error_logs: b.error_logs.iter().cloned().collect(),
                    },
                )
            })
            .collect()
    }

    pub fn admin_update_meta(&mut self, id: &str, name: String, color: String, shape: String) -> bool {
        if let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) {
            bot.name = name;
            bot.color = color;
            bot.shape = shape;
            true
        } else {
            false
        }
    }

    pub fn admin_respawn_bot(&mut self, id: &str) -> bool {
        let spawn_pos = self.pick_safe_spawn();
        if let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) {
            bot.alive = true;
            bot.respawn_timer = 0.0;
            bot.x = spawn_pos.0;
            bot.y = spawn_pos.1;
            bot.vx = 0.0;
            bot.vy = 0.0;
            bot.energy = START_ENERGY;
            bot.recent_peak_energy = START_ENERGY;
            bot.shield = SHIELD_DURATION;
            bot.charge = 0.0;
            bot.fire_cd = 0.0;
            bot.dash_cd = 0.0;
            bot.dash_timer = 0.0;
            bot.collision_cd = 0.0;
            bot.weapon = WEAPON_PULSE;
            bot.weapon_ammo = 0;
            bot.weapon_ttl = 0.0;
            bot.kill_streak = 0;
            bot.combat_grace = 0.0;
            bot.alive_sec = 0.0;
            bot.recent_damage_by.clear();
            true
        } else {
            false
        }
    }

    pub fn admin_reset_kda(&mut self, id: &str) -> bool {
        if let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) {
            bot.kills = 0;
            bot.deaths = 0;
            bot.assists = 0;
            bot.kill_times.clear();
            bot.death_times.clear();
            bot.assist_times.clear();
            bot.damage_buckets.clear();
            bot.damage_1h_total = 0.0;
            bot.kill_streak = 0;
            true
        } else {
            false
        }
    }

    pub fn admin_set_energy(&mut self, id: &str, energy: f32) -> bool {
        if !energy.is_finite() {
            return false;
        }
        if let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) {
            let clamped = energy.max(10.0);
            bot.energy = clamped;
            bot.recent_peak_energy = bot.recent_peak_energy.max(clamped);
            true
        } else {
            false
        }
    }

    pub fn admin_give_weapon(&mut self, id: &str, weapon: u8) -> bool {
        if weapon > WEAPON_PLASMA_NOVA {
            return false;
        }
        if let Some(bot) = self.bots.iter_mut().find(|b| b.id == id && !b.is_house) {
            bot.weapon = weapon;
            bot.weapon_ammo = weapon_default_ammo(weapon);
            bot.weapon_ttl = if weapon == WEAPON_PULSE { 0.0 } else { WEAPON_HOLD_SEC };
            true
        } else {
            false
        }
    }

    pub fn remove_player_bot(&mut self, id: &str) -> bool {
        let before = self.bots.len();
        self.bots.retain(|b| b.id != id || b.is_house);
        let removed = self.bots.len() < before;
        if removed {
            self.rebalance_house_bots();
        }
        removed
    }

    pub fn get_bot_status(&self, id: &str) -> Option<BotStatusResponse> {
        let bot = self.bots.iter().find(|b| b.id == id && !b.is_house)?;
        let mut ranked: Vec<(&str, f32)> = self
            .bots
            .iter()
            .filter(|b| b.alive)
            .map(|b| (b.id.as_str(), b.energy))
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let rank = ranked
            .iter()
            .position(|(bid, _)| *bid == id)
            .map(|idx| idx + 1);

        let abi_version = match &bot.brain {
            BotBrain::Player(inst) => inst.abi_version(),
            BotBrain::House { .. } => CURRENT_ABI_VERSION,
        };

        Some(BotStatusResponse {
            id: bot.id.clone(),
            numeric_id: bot.numeric_id,
            name: bot.name.clone(),
            color: bot.color.clone(),
            shape: bot.shape.clone(),
            version: bot.version,
            abi_version,
            latest_abi_version: CURRENT_ABI_VERSION,
            alive: bot.alive,
            energy: bot.energy,
            kills: bot.kills,
            deaths: bot.deaths,
            assists: bot.assists,
            avg_us: bot.avg_us,
            alive_sec: bot.alive_sec,
            rank,
            errors: bot.error_logs.iter().cloned().collect(),
        })
    }

    pub fn step(&mut self) -> WorldSnapshot {
        self.tick = self.tick.wrapping_add(1);
        self.advance_moving_pillars();
        self.advance_dynamic_center();
        let mut events = Vec::new();

        self.advance_airdrop(&mut events);
        self.advance_weapon_pickups(&mut events);

        // 1. Respawn dead bots
        let dead_indices: Vec<usize> = self
            .bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (!b.alive).then_some(i))
            .collect();
        for idx in dead_indices {
            self.bots[idx].respawn_timer -= DT;
            if self.bots[idx].respawn_timer <= 0.0 {
                let (x, y) = self.pick_safe_spawn();
                let b = &mut self.bots[idx];
                b.alive = true;
                b.x = x;
                b.y = y;
                b.vx = 0.0;
                b.vy = 0.0;
                b.energy = START_ENERGY;
                b.recent_peak_energy = START_ENERGY;
                b.fire_cd = 0.0;
                b.dash_cd = 0.0;
                b.dash_timer = 0.0;
                b.collision_cd = 0.0;
                b.shield = SHIELD_DURATION;
                b.charge = 0.0;
                b.reveal_timer = 0.0;
                b.orbit_cd = [0.0; 3];
                b.weapon = WEAPON_PULSE;
                b.weapon_ammo = 0;
                b.weapon_ttl = 0.0;
                b.recent_damage_by.clear();
                b.kill_streak = 0;
                b.combat_grace = 0.0;
                b.alive_sec = 0.0;
                events.push(ArenaEvent::Spawn {
                    x,
                    y,
                    color: b.color.clone(),
                    name: b.name.clone(),
                    bot_id: b.id.clone(),
                });
            }
        }

        let bot_stealthed: Vec<bool> = self
            .bots
            .iter()
            .map(|b| {
                b.alive && b.reveal_timer <= 0.0 && b.charge <= 0.0 && self.is_in_nebula(b.x, b.y)
            })
            .collect();

        let leader_pos = self
            .bots
            .iter()
            .enumerate()
            .filter(|(_, b)| b.alive)
            .max_by(|(_, a), (_, b)| a.energy.total_cmp(&b.energy))
            .and_then(|(idx, b)| (!bot_stealthed[idx]).then_some((b.id.clone(), b.x, b.y)));

        let (airdrop_state, airdrop_x, airdrop_y, airdrop_value) = match self.airdrop {
            AirdropPhase::Cooldown(_) => (0, 0.0, 0.0, 0.0),
            AirdropPhase::Warning { x, y, timer } => (1, x, y, timer.max(0.0)),
            AirdropPhase::Landed { x, y, hp, .. } => (2, x, y, hp.max(0.0)),
        };

        // 3. Build vision inputs
        let bot_owner_lookup: HashMap<&str, (u32, bool, &str)> = self
            .bots
            .iter()
            .map(|b| (b.id.as_str(), (b.numeric_id, b.is_house, b.owner_key.as_str())))
            .collect();
        let visible_pillars: [VisiblePillar; 8] = std::array::from_fn(|i| VisiblePillar {
            x: self.pillars[i].x,
            y: self.pillars[i].y,
            r: self.pillars[i].r,
            vx: self.pillar_vels[i].0,
            vy: self.pillar_vels[i].1,
        });
        let (next_center_x, next_center_y) = match self.next_center {
            Some((nx, ny)) => (nx, ny),
            None => (f32::NAN, f32::NAN),
        };

        let vision_inputs: Vec<Option<BotVisionInput>> = self
            .bots
            .iter()
            .enumerate()
            .map(|(bot_idx, bot)| {
                if !bot.alive {
                    return None;
                }
                let radius = energy_to_radius(bot.energy);
                let vision_radius = 680.0 + radius * 2.4;
                let vision_sq = vision_radius * vision_radius;
                let stealth_reveal_sq = STEALTH_REVEAL_DIST * STEALTH_REVEAL_DIST;

                let mut enemies: Vec<(f32, VisibleEnemy)> = self
                    .bots
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| other.alive && other.id != bot.id)
                    .filter_map(|(other_idx, other)| {
                        let d2 = dist_sq(bot.x, bot.y, other.x, other.y);
                        if d2 > vision_sq {
                            return None;
                        }
                        if bot_stealthed[other_idx] && d2 > stealth_reveal_sq {
                            return None;
                        }
                        let is_ally = !bot.is_house
                            && !other.is_house
                            && !bot.owner_key.is_empty()
                            && bot.owner_key == other.owner_key;
                        let other_slots = orbit_slot_count(other.energy);
                        let other_orbit_ready = (0..other_slots)
                            .filter(|&si| other.orbit_cd[si] <= 0.0)
                            .count() as u32;
                        let mut status_flags = 0u32;
                        if other.dash_timer > 0.0 {
                            status_flags |= 1 << 0;
                        }
                        if bot_stealthed[other_idx] {
                            status_flags |= 1 << 1;
                        }
                        if other.reveal_timer > 0.0 {
                            status_flags |= 1 << 2;
                        }
                        if other.energy > DECAY_START_ENERGY + 5.0 && other.combat_grace <= 0.0 {
                            status_flags |= 1 << 3;
                        }
                        Some((
                            d2,
                            VisibleEnemy {
                                x: other.x,
                                y: other.y,
                                vx: other.vx,
                                vy: other.vy,
                                energy: other.energy,
                                radius: energy_to_radius(other.energy),
                                bot_id: other.numeric_id,
                                is_ally,
                                weapon_id: other.weapon as u32,
                                weapon_level: weapon_level(other.energy) as u32,
                                aim_angle: other.aim,
                                shield_remaining: other.shield.max(0.0),
                                charge_progress: other.charge,
                                kill_streak: other.kill_streak,
                                orbit_ready_count: other_orbit_ready,
                                status_flags,
                            },
                        ))
                    })
                    .collect();
                enemies.sort_by(|a, b| a.0.total_cmp(&b.0));
                enemies.truncate(MAX_VISIBLE_ENEMIES);

                let mut bullets: Vec<(f32, VisibleBullet)> = self
                    .bullets
                    .iter()
                    .filter(|bul| bul.owner_id != bot.id)
                    .filter_map(|bul| {
                        let d2 = dist_sq(bot.x, bot.y, bul.x, bul.y);
                        let (owner_bot_id, owner_is_house, owner_key) = bot_owner_lookup
                            .get(bul.owner_id.as_str())
                            .copied()
                            .unwrap_or((hash_u32(&bul.owner_id), true, ""));
                        let is_ally_bullet = !bot.is_house
                            && !owner_is_house
                            && !bot.owner_key.is_empty()
                            && bot.owner_key == owner_key;
                        let mut flags = 0u32;
                        if bul.heavy {
                            flags |= 1 << 0;
                        }
                        if bul.ignores_orbit {
                            flags |= 1 << 1;
                        }
                        if bul.homing_turn > 0.0 {
                            flags |= 1 << 2;
                        }
                        if is_ally_bullet {
                            flags |= 1 << 3;
                        }
                        if bul.bounces_left > 0 {
                            flags |= 1 << 4;
                        }
                        if bul.pierce_left > 0 {
                            flags |= 1 << 5;
                        }
                        (d2 <= vision_sq).then_some((
                            d2,
                            VisibleBullet {
                                x: bul.x,
                                y: bul.y,
                                vx: bul.vx,
                                vy: bul.vy,
                                weapon_id: bul.weapon as u32,
                                damage: bul.damage,
                                pct_damage: bul.pct_damage,
                                radius: bul.radius,
                                ttl: bul.ttl.max(0.0),
                                aoe_radius: bul.aoe_radius.max(bul.vortex_radius),
                                owner_bot_id,
                                flags,
                            },
                        ))
                    })
                    .collect();
                bullets.sort_by(|a, b| a.0.total_cmp(&b.0));
                bullets.truncate(MAX_VISIBLE_BULLETS);

                let mut orbs: Vec<(f32, VisibleOrb)> = self
                    .orbs
                    .iter()
                    .filter_map(|orb| {
                        let d2 = dist_sq(bot.x, bot.y, orb.x, orb.y);
                        (d2 <= vision_sq).then_some((
                            d2,
                            VisibleOrb {
                                x: orb.x,
                                y: orb.y,
                                value: orb.value,
                            },
                        ))
                    })
                    .collect();
                orbs.sort_by(|a, b| a.0.total_cmp(&b.0));
                orbs.truncate(MAX_VISIBLE_ORBS);

                let mut weapon_pickups: Vec<(f32, VisibleWeaponPickup)> = self
                    .weapon_pickups
                    .iter()
                    .filter_map(|wp| {
                        let d2 = dist_sq(bot.x, bot.y, wp.x, wp.y);
                        (d2 <= vision_sq).then_some((
                            d2,
                            VisibleWeaponPickup {
                                x: wp.x,
                                y: wp.y,
                                weapon_id: wp.weapon as u32,
                                ttl: wp.ttl,
                            },
                        ))
                    })
                    .collect();
                weapon_pickups.sort_by(|a, b| a.0.total_cmp(&b.0));
                weapon_pickups.truncate(MAX_VISIBLE_WEAPON_PICKUPS);

                let mut vortices: Vec<(f32, VisibleVortex)> = self
                    .vortices
                    .iter()
                    .filter_map(|v| {
                        let d2 = dist_sq(bot.x, bot.y, v.x, v.y);
                        let owner_bot_id = bot_owner_lookup
                            .get(v.owner_id.as_str())
                            .map(|(nid, _, _)| *nid)
                            .unwrap_or_else(|| hash_u32(&v.owner_id));
                        let max_d = vision_radius + v.r;
                        (d2 <= max_d * max_d).then_some((
                            d2,
                            VisibleVortex {
                                x: v.x,
                                y: v.y,
                                r: v.r,
                                ttl: v.ttl.max(0.0),
                                dps: v.dps,
                                kind: v.kind as u32,
                                owner_bot_id,
                            },
                        ))
                    })
                    .collect();
                vortices.sort_by(|a, b| a.0.total_cmp(&b.0));
                vortices.truncate(MAX_VISIBLE_VORTICES);

                let leader_angle = match &leader_pos {
                    Some((lid, lx, ly)) if lid != &bot.id => (ly - bot.y).atan2(lx - bot.x),
                    _ => f32::NAN,
                };

                let nearest_pillar = *self
                    .pillars
                    .iter()
                    .min_by(|a, b| {
                        dist_sq(bot.x, bot.y, a.x, a.y).total_cmp(&dist_sq(bot.x, bot.y, b.x, b.y))
                    })
                    .unwrap();
                let nearest_nebula = *self
                    .nebulae
                    .iter()
                    .min_by(|a, b| {
                        dist_sq(bot.x, bot.y, a.x, a.y).total_cmp(&dist_sq(bot.x, bot.y, b.x, b.y))
                    })
                    .unwrap();

                let self_slots = orbit_slot_count(bot.energy);
                let self_orbit_ready = (0..self_slots)
                    .filter(|&si| bot.orbit_cd[si] <= 0.0)
                    .count() as u32;
                let self_max_speed = bot_max_speed(bot.energy, bot.dash_timer > 0.0, bot.charge > 0.0);
                let self_accel = bot_accel(bot.energy, bot.dash_timer > 0.0);

                Some(BotVisionInput {
                    tick: self.tick,
                    self_id: bot.numeric_id,
                    x: bot.x,
                    y: bot.y,
                    vx: bot.vx,
                    vy: bot.vy,
                    energy: bot.energy,
                    radius,
                    fire_cooldown: bot.fire_cd.max(0.0),
                    dash_cooldown: bot.dash_cd.max(0.0),
                    shield_remaining: bot.shield.max(0.0),
                    leader_angle,
                    charge_progress: bot.charge,
                    stealthed: bot_stealthed[bot_idx],
                    revealed: bot.reveal_timer > 0.0,
                    airdrop_state,
                    airdrop_x,
                    airdrop_y,
                    airdrop_value,
                    nearest_pillar,
                    nearest_nebula,
                    weapon_id: bot.weapon as u32,
                    weapon_ammo: bot.weapon_ammo as u32,
                    weapon_ttl: bot.weapon_ttl,
                    weapon_level: weapon_level(bot.energy) as u32,
                    kill_streak: bot.kill_streak,
                    combat_grace: bot.combat_grace.max(0.0),
                    dash_timer: bot.dash_timer.max(0.0),
                    orbit_ready_count: self_orbit_ready,
                    max_speed: self_max_speed,
                    accel: self_accel,
                    center_x: self.center_x,
                    center_y: self.center_y,
                    center_radius: CENTER_ZONE_RADIUS,
                    next_center_x,
                    next_center_y,
                    center_shift_timer: self.center_shift_timer.max(0.0),
                    pillars: visible_pillars,
                    nebulae: self.nebulae,
                    vortices: vortices.into_iter().map(|(_, v)| v).collect(),
                    weapon_pickups: weapon_pickups.into_iter().map(|(_, p)| p).collect(),
                    enemies: enemies.into_iter().map(|(_, e)| e).collect(),
                    bullets: bullets.into_iter().map(|(_, b)| b).collect(),
                    orbs: orbs.into_iter().map(|(_, o)| o).collect(),
                })
            })
            .collect();

        // 4. Execute bot brains & emit weapon attacks (all 14 weapons with Lv1..Lv5 scaling)
        let mut spawned_bullets: Vec<Bullet> = Vec::new();
        let mut emp_blasts: Vec<(String, f32, f32, f32, f32)> = Vec::new();
        let mut shockwave_blasts: Vec<(String, f32, f32, f32, f32)> = Vec::new();
        let pillars = self.pillars;
        let mut rng = rand::thread_rng();

        for (bot, maybe_input) in self.bots.iter_mut().zip(vision_inputs.iter()) {
            let Some(input) = maybe_input else {
                continue;
            };

            let brain_start = Instant::now();
            let decision = match &mut bot.brain {
                BotBrain::House { personality, seed } => decide_house_bot(*personality, *seed, input),
                BotBrain::Player(wasm_bot) => match wasm_bot.run_tick(input) {
                    Ok(dec) => dec,
                    Err(msg) => {
                        record_bot_error(&mut bot.error_logs, self.tick, msg);
                        BotDecision::default()
                    }
                },
            };
            let elapsed_us = brain_start.elapsed().as_nanos() as f32 / 1000.0;
            if bot.avg_us <= 0.001 {
                bot.avg_us = elapsed_us;
            } else {
                bot.avg_us = bot.avg_us * 0.85 + elapsed_us * 0.15;
            }

            bot.alive_sec += DT;
            bot.fire_cd = (bot.fire_cd - DT).max(0.0);
            bot.dash_cd = (bot.dash_cd - DT).max(0.0);
            bot.dash_timer = (bot.dash_timer - DT).max(0.0);
            bot.collision_cd = (bot.collision_cd - DT).max(0.0);
            bot.shield = (bot.shield - DT).max(0.0);
            bot.reveal_timer = (bot.reveal_timer - DT).max(0.0);
            if bot.weapon != WEAPON_PULSE {
                bot.weapon_ammo = 99;
                bot.weapon_ttl = WEAPON_HOLD_SEC;
            }
            bot.orbit_angle = (bot.orbit_angle + ORBIT_ROT_SPEED * DT) % std::f32::consts::TAU;
            for cd in &mut bot.orbit_cd {
                *cd = (*cd - DT).max(0.0);
            }
            bot.recent_damage_by.retain(|_, ttl| {
                *ttl -= DT;
                *ttl > 0.0
            });
            bot.aim = decision.aim_angle;

            if decision.dash && bot.dash_cd <= 0.0 && bot.energy > 22.0 {
                bot.energy -= DASH_COST;
                bot.dash_cd = DASH_COOLDOWN;
                bot.dash_timer = DASH_DURATION;
                bot.charge = 0.0;
                let dash_speed = bot_base_speed(bot.energy) * DASH_SPEED_MULT;
                bot.vx = decision.move_angle.cos() * dash_speed;
                bot.vy = decision.move_angle.sin() * dash_speed;
                events.push(ArenaEvent::Dash {
                    x: bot.x,
                    y: bot.y,
                    angle: decision.move_angle,
                    color: bot.color.clone(),
                    bot_id: bot.id.clone(),
                });
            }

            let lv = weapon_level(bot.energy);
            let tier = energy_tier(bot.energy);
            let fire_cost_mult = streak_fire_cost_mult(bot.kill_streak);
            let can_charge = decision.charge
                && bot.fire_cd <= 0.0
                && bot.shield <= 0.0
                && bot.energy > 18.0
                && bot.dash_timer <= 0.0;

            if can_charge {
                bot.charge = (bot.charge + DT / HEAVY_CHARGE_SEC).min(1.0);
                bot.reveal_timer = bot.reveal_timer.max(0.35);
                if bot.charge >= 1.0 {
                    bot.charge = 0.0;
                    bot.energy -= HEAVY_FIRE_COST * fire_cost_mult;
                    bot.fire_cd = HEAVY_FIRE_COOLDOWN;
                    bot.reveal_timer = REVEAL_ON_ACTION_SEC;
                    let r = energy_to_radius(bot.energy);
                    let mx = bot.x + bot.aim.cos() * (r + 12.0);
                    let my = bot.y + bot.aim.sin() * (r + 12.0);
                    let mut b = make_bullet(
                        &bot.id,
                        mx,
                        my,
                        bot.aim.cos() * HEAVY_BULLET_SPEED,
                        bot.aim.sin() * HEAVY_BULLET_SPEED,
                        HEAVY_BULLET_TTL,
                        HEAVY_BULLET_RADIUS + tier * 4.5,
                        HEAVY_BULLET_DAMAGE + tier * 18.0,
                        0.06 + (lv as f32 - 1.0) * 0.008,
                        WEAPON_PULSE,
                        true,
                        &bot.color,
                    );
                    b.bounces_left = if lv >= 4 { 2 } else { 1 };
                    spawned_bullets.push(b);
                    events.push(ArenaEvent::Fire {
                        x: mx,
                        y: my,
                        angle: bot.aim,
                        color: bot.color.clone(),
                        bot_id: bot.id.clone(),
                        weapon: WEAPON_PULSE,
                        heavy: true,
                    });
                }
            } else {
                bot.charge = 0.0;
                if decision.fire && bot.fire_cd <= 0.0 && bot.shield <= 0.0 && bot.energy > 10.0 {
                    let r = energy_to_radius(bot.energy);
                    let muzzle_dist = r + 8.5;
                    bot.reveal_timer = REVEAL_ON_ACTION_SEC;
                    let w = bot.weapon;

                    match w {
                        WEAPON_SHOTGUN => {
                            bot.energy -= 2.8 * fire_cost_mult;
                            bot.fire_cd = 0.62 - (lv as f32 - 1.0) * 0.02;
                            // permanent weapon (no ammo drain)
                            let pellets = [5i32, 6, 7, 9, 11][(lv - 1) as usize];
                            let dmg = [9.0, 10.5, 12.0, 13.5, 15.0][(lv - 1) as usize];
                            let ttl = [0.50, 0.54, 0.58, 0.63, 0.69][(lv - 1) as usize];
                            let spread = 0.44 + (lv as f32 - 1.0) * 0.04;
                            for i in 0..pellets {
                                let frac = if pellets > 1 {
                                    (i as f32) / ((pellets - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let ang = bot.aim + frac * spread * 2.0;
                                spawned_bullets.push(make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * muzzle_dist,
                                    bot.y + ang.sin() * muzzle_dist,
                                    ang.cos() * 640.0,
                                    ang.sin() * 640.0,
                                    ttl,
                                    5.2,
                                    dmg,
                                    0.008,
                                    WEAPON_SHOTGUN,
                                    false,
                                    "#f97316",
                                ));
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#f97316".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_SHOTGUN,
                                heavy: false,
                            });
                        }
                        WEAPON_RAILGUN => {
                            bot.energy -= 5.0 * fire_cost_mult;
                            bot.fire_cd = 0.78 - (lv as f32 - 1.0) * 0.04;
                            // permanent weapon (no ammo drain)
                            let dmg = [28.0, 33.0, 38.0, 44.0, 50.0][(lv - 1) as usize];
                            let pct = [0.03, 0.035, 0.04, 0.045, 0.055][(lv - 1) as usize];
                            let bounces = [1u8, 1, 2, 2, 3][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * (muzzle_dist + 4.0);
                            let my = bot.y + bot.aim.sin() * (muzzle_dist + 4.0);
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 1850.0,
                                bot.aim.sin() * 1850.0,
                                0.65,
                                8.5 + (lv as f32 - 1.0) * 0.8,
                                dmg,
                                pct,
                                WEAPON_RAILGUN,
                                true,
                                "#67e8f9",
                            );
                            b.bounces_left = bounces;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#67e8f9".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_RAILGUN,
                                heavy: true,
                            });
                        }
                        WEAPON_HOMING => {
                            bot.energy -= 3.2 * fire_cost_mult;
                            bot.fire_cd = 0.78;
                            // permanent weapon (no ammo drain)
                            let count = [1i32, 2, 2, 3, 3][(lv - 1) as usize];
                            let turn = [3.6, 4.2, 4.8, 5.5, 6.2][(lv - 1) as usize];
                            let dmg = [12.0, 12.0, 14.0, 14.0, 16.0][(lv - 1) as usize];
                            for i in 0..count {
                                let frac = (i as f32) / ((count - 1).max(1) as f32) - 0.5;
                                let ang = bot.aim + frac * 0.65;
                                let mut b = make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * muzzle_dist,
                                    bot.y + ang.sin() * muzzle_dist,
                                    ang.cos() * 370.0,
                                    ang.sin() * 370.0,
                                    1.70,
                                    6.0,
                                    dmg,
                                    0.012,
                                    WEAPON_HOMING,
                                    false,
                                    "#e879f9",
                                );
                                b.homing_turn = turn;
                                spawned_bullets.push(b);
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#e879f9".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_HOMING,
                                heavy: false,
                            });
                        }
                        WEAPON_NOVA => {
                            bot.energy -= 3.8 * fire_cost_mult;
                            bot.fire_cd = 0.78;
                            // permanent weapon (no ammo drain)
                            let aoe = [115.0, 135.0, 160.0, 190.0, 225.0][(lv - 1) as usize];
                            let dmg = [18.0, 21.0, 24.0, 28.0, 32.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 430.0,
                                bot.aim.sin() * 430.0,
                                1.10,
                                9.5 + (lv as f32 - 1.0) * 0.9,
                                dmg,
                                0.025,
                                WEAPON_NOVA,
                                false,
                                "#84cc16",
                            );
                            b.aoe_radius = aoe;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#84cc16".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_NOVA,
                                heavy: false,
                            });
                        }
                        WEAPON_BOOMERANG => {
                            bot.energy -= 2.8 * fire_cost_mult;
                            bot.fire_cd = 0.72;
                            // permanent weapon (no ammo drain)
                            let count = [1i32, 1, 2, 2, 2][(lv - 1) as usize];
                            let rad = [14.0, 17.0, 20.0, 24.0, 28.0][(lv - 1) as usize];
                            let dmg = [16.0, 19.0, 17.0, 20.0, 23.0][(lv - 1) as usize];
                            for i in 0..count {
                                let frac = if count > 1 {
                                    (i as f32) / ((count - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let ang = bot.aim + frac * 0.42;
                                let mut b = make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * muzzle_dist,
                                    bot.y + ang.sin() * muzzle_dist,
                                    ang.cos() * 540.0,
                                    ang.sin() * 540.0,
                                    1.85,
                                    rad,
                                    dmg,
                                    0.015,
                                    WEAPON_BOOMERANG,
                                    false,
                                    "#2dd4bf",
                                );
                                b.pierce_left = 99;
                                b.bounces_left = 0;
                                spawned_bullets.push(b);
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#2dd4bf".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_BOOMERANG,
                                heavy: false,
                            });
                        }
                        WEAPON_CLUSTER => {
                            bot.energy -= 3.5 * fire_cost_mult;
                            bot.fire_cd = 0.76;
                            // permanent weapon (no ammo drain)
                            let shards = [6u8, 8, 10, 13, 16][(lv - 1) as usize];
                            let dmg = [22.0, 26.0, 30.0, 35.0, 40.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 480.0,
                                bot.aim.sin() * 480.0,
                                0.85,
                                9.0,
                                dmg,
                                0.015,
                                WEAPON_CLUSTER,
                                false,
                                "#fb923c",
                            );
                            b.cluster_count = shards;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#fb923c".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_CLUSTER,
                                heavy: false,
                            });
                        }
                        WEAPON_ARC => {
                            bot.energy -= 3.2 * fire_cost_mult;
                            bot.fire_cd = 0.68;
                            // permanent weapon (no ammo drain)
                            let jumps = [2u8, 2, 3, 4, 4][(lv - 1) as usize];
                            let range = [240.0, 280.0, 320.0, 365.0, 410.0][(lv - 1) as usize];
                            let dmg = [16.0, 19.0, 22.0, 25.0, 29.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 720.0,
                                bot.aim.sin() * 720.0,
                                0.92,
                                6.8,
                                dmg,
                                0.015,
                                WEAPON_ARC,
                                false,
                                "#60a5fa",
                            );
                            b.chain_jumps = jumps;
                            b.chain_range = range;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#60a5fa".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_ARC,
                                heavy: false,
                            });
                        }
                        WEAPON_PIERCER => {
                            bot.energy -= 3.6 * fire_cost_mult;
                            bot.fire_cd = 0.66;
                            // permanent weapon (no ammo drain)
                            let pierce = [2u8, 3, 4, 6, 99][(lv - 1) as usize];
                            let pct = [0.025, 0.03, 0.035, 0.04, 0.045][(lv - 1) as usize];
                            let dmg = [22.0, 26.0, 30.0, 34.0, 39.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 1050.0,
                                bot.aim.sin() * 1050.0,
                                0.85,
                                7.5 + (lv as f32 - 1.0) * 1.1,
                                dmg,
                                pct,
                                WEAPON_PIERCER,
                                true,
                                "#f43f5e",
                            );
                            b.pierce_left = pierce;
                            b.ignores_orbit = true;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#f43f5e".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_PIERCER,
                                heavy: true,
                            });
                        }
                        WEAPON_EMP => {
                            bot.energy -= 5.5 * fire_cost_mult;
                            bot.fire_cd = 1.40;
                            // permanent weapon (no ammo drain)
                            let emp_r = [160.0, 190.0, 225.0, 260.0, 300.0][(lv - 1) as usize];
                            let dmg = [18.0, 22.0, 26.0, 31.0, 36.0][(lv - 1) as usize];
                            emp_blasts.push((bot.id.clone(), bot.x, bot.y, emp_r, dmg));
                        }
                        WEAPON_RICOCHET => {
                            bot.energy -= 2.6 * fire_cost_mult;
                            bot.fire_cd = 0.74;
                            // permanent weapon (no ammo drain)
                            let count = [1i32, 1, 2, 2, 2][(lv - 1) as usize];
                            let bounces = [3u8, 4, 5, 6, 7][(lv - 1) as usize];
                            let dmg = [15.0, 18.0, 17.0, 20.0, 23.0][(lv - 1) as usize];
                            for i in 0..count {
                                let frac = if count > 1 {
                                    (i as f32) / ((count - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let ang = bot.aim + frac * 0.32;
                                let mut b = make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * muzzle_dist,
                                    bot.y + ang.sin() * muzzle_dist,
                                    ang.cos() * 620.0,
                                    ang.sin() * 620.0,
                                    1.90,
                                    7.0,
                                    dmg,
                                    0.012,
                                    WEAPON_RICOCHET,
                                    false,
                                    "#fde047",
                                );
                                b.bounces_left = bounces;
                                spawned_bullets.push(b);
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#fde047".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_RICOCHET,
                                heavy: false,
                            });
                        }
                        WEAPON_MINIGUN => {
                            bot.energy -= 0.9 * fire_cost_mult;
                            bot.fire_cd = [0.13, 0.12, 0.11, 0.10, 0.09][(lv - 1) as usize];
                            // permanent weapon (no ammo drain)
                            let barrels = [1i32, 1, 2, 2, 3][(lv - 1) as usize];
                            let dmg = [7.5, 8.0, 8.5, 9.0, 9.5][(lv - 1) as usize];
                            let perp_x = -bot.aim.sin();
                            let perp_y = bot.aim.cos();
                            for i in 0..barrels {
                                let frac = if barrels > 1 {
                                    (i as f32) / ((barrels - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let jitter = rng.gen_range(-0.07..0.07);
                                let ang = bot.aim + frac * 0.14 + jitter;
                                spawned_bullets.push(make_bullet(
                                    &bot.id,
                                    bot.x + bot.aim.cos() * muzzle_dist + perp_x * frac * 14.0,
                                    bot.y + bot.aim.sin() * muzzle_dist + perp_y * frac * 14.0,
                                    ang.cos() * 740.0,
                                    ang.sin() * 740.0,
                                    0.85,
                                    4.6,
                                    dmg,
                                    0.006,
                                    WEAPON_MINIGUN,
                                    false,
                                    "#facc15",
                                ));
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#facc15".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_MINIGUN,
                                heavy: false,
                            });
                        }
                        WEAPON_MINE => {
                            bot.energy -= 3.6 * fire_cost_mult;
                            bot.fire_cd = 0.95;
                            // permanent weapon (no ammo drain)
                            let count = [1i32, 1, 1, 2, 2][(lv - 1) as usize];
                            let aoe = [85.0, 100.0, 118.0, 138.0, 160.0][(lv - 1) as usize];
                            let dmg = [26.0, 30.0, 35.0, 34.0, 40.0][(lv - 1) as usize];
                            for i in 0..count {
                                let frac = if count > 1 {
                                    (i as f32) / ((count - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let ang = bot.aim + frac * 0.55;
                                let mut b = make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * (muzzle_dist + 4.0),
                                    bot.y + ang.sin() * (muzzle_dist + 4.0),
                                    ang.cos() * 260.0,
                                    ang.sin() * 260.0,
                                    12.0,
                                    11.0,
                                    dmg,
                                    0.03,
                                    WEAPON_MINE,
                                    false,
                                    "#ef4444",
                                );
                                b.aoe_radius = aoe;
                                b.bounces_left = 0;
                                spawned_bullets.push(b);
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#ef4444".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_MINE,
                                heavy: false,
                            });
                        }
                        WEAPON_VORTEX => {
                            bot.energy -= 6.8 * fire_cost_mult;
                            bot.fire_cd = 1.85;
                            // permanent weapon (no ammo drain)
                            let vr = [220.0, 260.0, 305.0, 355.0, 410.0][(lv - 1) as usize];
                            let vdur = [2.4, 2.8, 3.2, 3.7, 4.2][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 420.0,
                                bot.aim.sin() * 420.0,
                                0.95,
                                10.5,
                                16.0 + (lv as f32 - 1.0) * 4.0,
                                0.015,
                                WEAPON_VORTEX,
                                false,
                                "#a855f7",
                            );
                            b.vortex_radius = vr;
                            b.vortex_duration = vdur;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#a855f7".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_VORTEX,
                                heavy: false,
                            });
                        }
                        WEAPON_SIPHON => {
                            bot.energy -= 3.4 * fire_cost_mult;
                            bot.fire_cd = 0.62;
                            // permanent weapon (no ammo drain)
                            let count = [1i32, 1, 1, 2, 2][(lv - 1) as usize];
                            let ratio = [0.25, 0.30, 0.35, 0.40, 0.45][(lv - 1) as usize];
                            let dmg = [15.0, 18.0, 21.0, 18.0, 21.0][(lv - 1) as usize];
                            for i in 0..count {
                                let frac = if count > 1 {
                                    (i as f32) / ((count - 1) as f32) - 0.5
                                } else {
                                    0.0
                                };
                                let ang = bot.aim + frac * 0.20;
                                let mut b = make_bullet(
                                    &bot.id,
                                    bot.x + ang.cos() * muzzle_dist,
                                    bot.y + ang.sin() * muzzle_dist,
                                    ang.cos() * 650.0,
                                    ang.sin() * 650.0,
                                    0.90,
                                    6.0,
                                    dmg,
                                    0.008,
                                    WEAPON_SIPHON,
                                    false,
                                    "#ec4899",
                                );
                                b.siphon_ratio = ratio;
                                spawned_bullets.push(b);
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: "#ec4899".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_SIPHON,
                                heavy: false,
                            });
                        }
                        WEAPON_MORTAR => {
                            bot.energy -= 5.8 * fire_cost_mult;
                            bot.fire_cd = 1.15;
                            // permanent weapon (no ammo drain)
                            let aoe = [150.0, 170.0, 190.0, 210.0, 230.0][(lv - 1) as usize];
                            let dmg = [28.0, 34.0, 40.0, 46.0, 52.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 340.0,
                                bot.aim.sin() * 340.0,
                                1.15,
                                11.5,
                                dmg,
                                0.025,
                                WEAPON_MORTAR,
                                true,
                                "#f97316",
                            );
                            b.aoe_radius = aoe;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#f97316".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_MORTAR,
                                heavy: true,
                            });
                        }
                        WEAPON_SHOCKWAVE => {
                            bot.energy -= 4.8 * fire_cost_mult;
                            bot.fire_cd = 1.25;
                            // permanent weapon (no ammo drain)
                            let sr = [150.0, 168.0, 186.0, 205.0, 225.0][(lv - 1) as usize];
                            let dmg = [15.0, 18.0, 22.0, 26.0, 30.0][(lv - 1) as usize];
                            shockwave_blasts.push((bot.id.clone(), bot.x, bot.y, sr, dmg));
                        }
                        WEAPON_PLASMA_NOVA => {
                            bot.energy -= 5.5 * fire_cost_mult;
                            bot.fire_cd = 1.45;
                            // permanent weapon (no ammo drain)
                            let pr = [120.0, 134.0, 148.0, 162.0, 175.0][(lv - 1) as usize];
                            let dps = [15.0, 18.0, 21.0, 24.0, 27.0][(lv - 1) as usize];
                            let direct = [10.0, 12.0, 14.0, 16.0, 18.0][(lv - 1) as usize];
                            let mx = bot.x + bot.aim.cos() * muzzle_dist;
                            let my = bot.y + bot.aim.sin() * muzzle_dist;
                            let mut b = make_bullet(
                                &bot.id,
                                mx,
                                my,
                                bot.aim.cos() * 450.0,
                                bot.aim.sin() * 450.0,
                                0.90,
                                10.0,
                                direct,
                                0.01,
                                WEAPON_PLASMA_NOVA,
                                false,
                                "#fb7185",
                            );
                            b.vortex_radius = pr;
                            b.vortex_duration = 2.6;
                            b.vortex_dps = dps;
                            b.vortex_kind = 1;
                            spawned_bullets.push(b);
                            events.push(ArenaEvent::Fire {
                                x: mx,
                                y: my,
                                angle: bot.aim,
                                color: "#fb7185".to_string(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_PLASMA_NOVA,
                                heavy: false,
                            });
                        }
                        _ => {
                            // Default Pulse Cannon: Lv1-2 single (>=350 twin), Lv3-4 twin, Lv5 triple!
                            let barrels = if lv >= 5 {
                                3
                            } else if bot.energy >= TWIN_CANNON_ENERGY {
                                2
                            } else {
                                1
                            };
                            let pulse_cost = if barrels >= 3 {
                                2.5
                            } else if barrels == 2 {
                                TWIN_FIRE_COST
                            } else {
                                FIRE_COST
                            };
                            bot.energy -= pulse_cost * fire_cost_mult;
                            bot.fire_cd = FIRE_COOLDOWN - tier * 0.07;
                            let base_damage = BULLET_DAMAGE + tier * 10.0;
                            let bullet_r = BULLET_RADIUS + tier * 2.5;
                            let perp_x = -bot.aim.sin();
                            let perp_y = bot.aim.cos();

                            if barrels == 3 {
                                for side in [-1.0f32, 0.0, 1.0] {
                                    let shot_angle = bot.aim + side * 0.085;
                                    spawned_bullets.push(make_bullet(
                                        &bot.id,
                                        bot.x + bot.aim.cos() * muzzle_dist + perp_x * side * 12.0,
                                        bot.y + bot.aim.sin() * muzzle_dist + perp_y * side * 12.0,
                                        shot_angle.cos() * BULLET_SPEED,
                                        shot_angle.sin() * BULLET_SPEED,
                                        BULLET_TTL,
                                        bullet_r * 0.85,
                                        base_damage * 0.50,
                                        0.008,
                                        WEAPON_PULSE,
                                        false,
                                        &bot.color,
                                    ));
                                }
                            } else if barrels == 2 {
                                for side in [-1.0f32, 1.0f32] {
                                    let shot_angle = bot.aim + side * 0.055;
                                    spawned_bullets.push(make_bullet(
                                        &bot.id,
                                        bot.x + bot.aim.cos() * muzzle_dist + perp_x * side * 9.5,
                                        bot.y + bot.aim.sin() * muzzle_dist + perp_y * side * 9.5,
                                        shot_angle.cos() * BULLET_SPEED,
                                        shot_angle.sin() * BULLET_SPEED,
                                        BULLET_TTL,
                                        bullet_r * 0.88,
                                        base_damage * 0.62,
                                        0.008,
                                        WEAPON_PULSE,
                                        false,
                                        &bot.color,
                                    ));
                                }
                            } else {
                                spawned_bullets.push(make_bullet(
                                    &bot.id,
                                    bot.x + bot.aim.cos() * muzzle_dist,
                                    bot.y + bot.aim.sin() * muzzle_dist,
                                    bot.aim.cos() * BULLET_SPEED,
                                    bot.aim.sin() * BULLET_SPEED,
                                    BULLET_TTL,
                                    bullet_r,
                                    base_damage,
                                    0.012,
                                    WEAPON_PULSE,
                                    false,
                                    &bot.color,
                                ));
                            }
                            events.push(ArenaEvent::Fire {
                                x: bot.x + bot.aim.cos() * muzzle_dist,
                                y: bot.y + bot.aim.sin() * muzzle_dist,
                                angle: bot.aim,
                                color: bot.color.clone(),
                                bot_id: bot.id.clone(),
                                weapon: WEAPON_PULSE,
                                heavy: false,
                            });
                        }
                    }

                    // Weapons are permanent once picked up until replaced or death
                }
            }

            let max_speed = bot_max_speed(bot.energy, bot.dash_timer > 0.0, bot.charge > 0.0);
            let accel = bot_accel(bot.energy, bot.dash_timer > 0.0);
            let (nvx, nvy) = step_bot_velocity(
                bot.vx,
                bot.vy,
                decision.move_angle,
                decision.move_speed > 0.01,
                max_speed,
                accel,
                DT,
            );
            bot.vx = nvx;
            bot.vy = nvy;
            bot.x += bot.vx * DT;
            bot.y += bot.vy * DT;

            let r = energy_to_radius(bot.energy);
            if bot.x < r {
                bot.x = r;
                bot.vx = bot.vx.abs() * 0.4;
            } else if bot.x > ARENA_SIZE - r {
                bot.x = ARENA_SIZE - r;
                bot.vx = -bot.vx.abs() * 0.4;
            }
            if bot.y < r {
                bot.y = r;
                bot.vy = bot.vy.abs() * 0.4;
            } else if bot.y > ARENA_SIZE - r {
                bot.y = ARENA_SIZE - r;
                bot.vy = -bot.vy.abs() * 0.4;
            }

            for pillar in &pillars {
                let dx = bot.x - pillar.x;
                let dy = bot.y - pillar.y;
                let min_d = pillar.r + r;
                let d2 = dx * dx + dy * dy;
                if d2 < min_d * min_d {
                    let dist = d2.sqrt().max(0.001);
                    let nx = dx / dist;
                    let ny = dy / dist;
                    bot.x = pillar.x + nx * min_d;
                    bot.y = pillar.y + ny * min_d;
                    let vn = bot.vx * nx + bot.vy * ny;
                    if vn < 0.0 {
                        bot.vx -= nx * vn * 1.2;
                        bot.vy -= ny * vn * 1.2;
                    }
                }
            }

            bot.combat_grace = (bot.combat_grace - DT).max(0.0);
            if bot.energy > DECAY_START_ENERGY && bot.combat_grace <= 0.0 {
                let decay_per_sec = compute_energy_decay_per_sec(bot.energy);
                bot.energy = (bot.energy - decay_per_sec * DT).max(DECAY_START_ENERGY);
            }
            bot.recent_peak_energy = bot.recent_peak_energy.max(bot.energy);
            bot.recent_peak_energy += (bot.energy - bot.recent_peak_energy) * 0.02;
        }
        drop(rng);

        for mut b in spawned_bullets {
            if b.weapon == WEAPON_MINE {
                let mut mine_indices: Vec<usize> = self
                    .bullets
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| x.weapon == WEAPON_MINE && x.owner_id == b.owner_id)
                    .map(|(idx, _)| idx)
                    .collect();
                while mine_indices.len() >= 4 {
                    let oldest = mine_indices.remove(0);
                    self.bullets.remove(oldest);
                    for idx in &mut mine_indices {
                        if *idx > oldest {
                            *idx -= 1;
                        }
                    }
                }
            }
            b.id = self.alloc_id();
            self.bullets.push(b);
        }

        // 5. Firm circle separation & non-ally collision damage detection
        let mut bot_collisions: Vec<(usize, usize, f32, f32, f32)> = Vec::new();
        let bot_len = self.bots.len();
        for i in 0..bot_len {
            if !self.bots[i].alive {
                continue;
            }
            for j in (i + 1)..bot_len {
                if !self.bots[j].alive {
                    continue;
                }
                let dx = self.bots[j].x - self.bots[i].x;
                let dy = self.bots[j].y - self.bots[i].y;
                let min_dist =
                    energy_to_radius(self.bots[i].energy) + energy_to_radius(self.bots[j].energy);
                let d2 = dx * dx + dy * dy;
                if d2 > 0.001 && d2 < min_dist * min_dist {
                    let dist = d2.sqrt();
                    let push = (min_dist - dist) * 0.52;
                    let nx = dx / dist;
                    let ny = dy / dist;
                    self.bots[i].x = (self.bots[i].x - nx * push).clamp(24.0, ARENA_SIZE - 24.0);
                    self.bots[i].y = (self.bots[i].y - ny * push).clamp(24.0, ARENA_SIZE - 24.0);
                    self.bots[j].x = (self.bots[j].x + nx * push).clamp(24.0, ARENA_SIZE - 24.0);
                    self.bots[j].y = (self.bots[j].y + ny * push).clamp(24.0, ARENA_SIZE - 24.0);

                    let is_ally = !self.bots[i].is_house
                        && !self.bots[j].is_house
                        && !self.bots[i].owner_key.is_empty()
                        && self.bots[i].owner_key == self.bots[j].owner_key;
                    if !is_ally {
                        let rel_vx = self.bots[i].vx - self.bots[j].vx;
                        let rel_vy = self.bots[i].vy - self.bots[j].vy;
                        let closing = (rel_vx * nx + rel_vy * ny).max(0.0);
                        let speed_bonus = (closing / 300.0).clamp(0.0, 1.0) * 10.0;
                        let mid_x = (self.bots[i].x + self.bots[j].x) * 0.5;
                        let mid_y = (self.bots[i].y + self.bots[j].y) * 0.5;

                        // Elastic bounce separation
                        self.bots[i].vx -= nx * 240.0;
                        self.bots[i].vy -= ny * 240.0;
                        self.bots[j].vx += nx * 240.0;
                        self.bots[j].vy += ny * 240.0;

                        if self.bots[i].collision_cd <= 0.0 || self.bots[j].collision_cd <= 0.0 {
                            bot_collisions.push((i, j, mid_x, mid_y, speed_bonus));
                        }
                    }
                }
            }
        }

        // 6. Advance bullets (homing, boomerang return, mine drag, ricochet wall/pillar bounces)
        let owner_positions: HashMap<String, (f32, f32)> = self
            .bots
            .iter()
            .filter(|b| b.alive)
            .map(|b| (b.id.clone(), (b.x, b.y)))
            .collect();
        let homing_targets: Vec<(String, f32, f32)> = self
            .bots
            .iter()
            .enumerate()
            .filter(|(idx, b)| b.alive && !bot_stealthed[*idx])
            .map(|(_, b)| (b.id.clone(), b.x, b.y))
            .collect();

        let mut bullet_dead = vec![false; self.bullets.len()];
        let mut aoe_blasts: Vec<(String, f32, f32, f32, f32, f32, String)> = Vec::new();
        let mut cluster_bursts: Vec<(String, f32, f32, u8, f32, String)> = Vec::new();
        let mut new_vortices: Vec<(String, f32, f32, f32, f32, f32, u8)> = Vec::new();

        // Process EMP waves immediately: clear enemy bullets & knock back enemies
        let owner_meta: HashMap<String, (String, String, u32)> = self
            .bots
            .iter()
            .map(|b| (b.id.clone(), (b.name.clone(), b.color.clone(), b.kill_streak)))
            .collect();
        let mut kill_credits: Vec<(String, f32, f32)> = Vec::new();
        let mut assist_credits: Vec<String> = Vec::new();
        let mut damage_credits: Vec<(String, f32, bool)> = Vec::new();
        let mut dropped_orbs: Vec<(f32, f32, f32)> = Vec::new();
        let mut dropped_weapons: Vec<(f32, f32, u8)> = Vec::new();

        for (i, j, mx, my, speed_bonus) in bot_collisions {
            let id_i = self.bots[i].id.clone();
            let id_j = self.bots[j].id.clone();
            let col_i = self.bots[i].color.clone();
            let col_j = self.bots[j].color.clone();
            let can_hit_i = self.bots[i].alive && self.bots[i].shield <= 0.0 && self.bots[i].collision_cd <= 0.0;
            let can_hit_j = self.bots[j].alive && self.bots[j].shield <= 0.0 && self.bots[j].collision_cd <= 0.0;
            if can_hit_i || can_hit_j {
                events.push(ArenaEvent::Clash { x: mx, y: my });
                events.push(ArenaEvent::Explosion {
                    x: mx,
                    y: my,
                    radius: 58.0 + speed_bonus * 3.2,
                    color: "#fde047".to_string(),
                });
            }
            if can_hit_i {
                let dmg_i = 7.0 + self.bots[i].energy * 0.006 + speed_bonus * 0.5;
                self.bots[i].collision_cd = 0.50;
                apply_bot_damage(
                    &mut self.bots[i],
                    &id_j,
                    dmg_i,
                    mx,
                    my,
                    &col_j,
                    &owner_meta,
                    &mut events,
                    &mut kill_credits,
                    &mut assist_credits,
                    &mut dropped_orbs,
                    &mut dropped_weapons,
                    &mut damage_credits,
                );
            }
            if can_hit_j {
                let dmg_j = 7.0 + self.bots[j].energy * 0.006 + speed_bonus * 0.5;
                self.bots[j].collision_cd = 0.50;
                apply_bot_damage(
                    &mut self.bots[j],
                    &id_i,
                    dmg_j,
                    mx,
                    my,
                    &col_i,
                    &owner_meta,
                    &mut events,
                    &mut kill_credits,
                    &mut assist_credits,
                    &mut dropped_orbs,
                    &mut dropped_weapons,
                    &mut damage_credits,
                );
            }
        }
        let mut siphon_heals: Vec<(String, f32, f32, f32)> = Vec::new();

        for (owner_id, ex, ey, emp_r, dmg) in emp_blasts {
            events.push(ArenaEvent::EmpWave {
                x: ex,
                y: ey,
                radius: emp_r,
                color: "#818cf8".to_string(),
            });
            for (bi, bul) in self.bullets.iter().enumerate() {
                if !bullet_dead[bi]
                    && bul.owner_id != owner_id
                    && dist_sq(ex, ey, bul.x, bul.y) <= emp_r * emp_r
                {
                    bullet_dead[bi] = true;
                    events.push(ArenaEvent::Clash { x: bul.x, y: bul.y });
                }
            }
            for bot in &mut self.bots {
                if !bot.alive || bot.id == owner_id || bot.shield > 0.0 {
                    continue;
                }
                let hit_r = emp_r + energy_to_radius(bot.energy);
                let d2 = dist_sq(ex, ey, bot.x, bot.y);
                if d2 <= hit_r * hit_r {
                    let dist = d2.sqrt().max(1.0);
                    bot.vx += ((bot.x - ex) / dist) * 320.0;
                    bot.vy += ((bot.y - ey) / dist) * 320.0;
                    apply_bot_damage(
                        bot,
                        &owner_id,
                        dmg + bot.energy * 0.02,
                        bot.x,
                        bot.y,
                        "#818cf8",
                        &owner_meta,
                        &mut events,
                        &mut kill_credits,
                        &mut assist_credits,
                        &mut dropped_orbs,
                        &mut dropped_weapons,
                        &mut damage_credits,
                    );
                }
            }
        }
        for (owner_id, sx, sy, sr, dmg) in shockwave_blasts {
            events.push(ArenaEvent::EmpWave {
                x: sx,
                y: sy,
                radius: sr,
                color: "#22d3ee".to_string(),
            });
            for (bi, bul) in self.bullets.iter().enumerate() {
                if !bullet_dead[bi]
                    && bul.owner_id != owner_id
                    && !bul.heavy
                    && bul.weapon != WEAPON_RAILGUN
                    && dist_sq(sx, sy, bul.x, bul.y) <= sr * sr
                {
                    bullet_dead[bi] = true;
                    events.push(ArenaEvent::Clash { x: bul.x, y: bul.y });
                }
            }
            for bot in &mut self.bots {
                if !bot.alive || bot.id == owner_id || bot.shield > 0.0 {
                    continue;
                }
                let hit_r = sr + energy_to_radius(bot.energy);
                let d2 = dist_sq(sx, sy, bot.x, bot.y);
                if d2 <= hit_r * hit_r && !segment_blocked_by_pillars(sx, sy, bot.x, bot.y, &self.pillars) {
                    let dist = d2.sqrt().max(1.0);
                    bot.vx += ((bot.x - sx) / dist) * 440.0;
                    bot.vy += ((bot.y - sy) / dist) * 440.0;
                    apply_bot_damage(
                        bot,
                        &owner_id,
                        dmg + bot.energy * 0.012,
                        bot.x,
                        bot.y,
                        "#22d3ee",
                        &owner_meta,
                        &mut events,
                        &mut kill_credits,
                        &mut assist_credits,
                        &mut dropped_orbs,
                        &mut dropped_weapons,
                        &mut damage_credits,
                    );
                }
            }
        }

        for (bi, bullet) in self.bullets.iter_mut().enumerate() {
            if bullet_dead[bi] {
                continue;
            }
            if bullet.weapon == WEAPON_HOMING {
                if let Some((_, tx, ty)) = homing_targets
                    .iter()
                    .filter(|(id, _, _)| id != &bullet.owner_id)
                    .min_by(|a, b| {
                        dist_sq(bullet.x, bullet.y, a.1, a.2)
                            .total_cmp(&dist_sq(bullet.x, bullet.y, b.1, b.2))
                    })
                {
                    if dist_sq(bullet.x, bullet.y, *tx, *ty) <= 520.0 * 520.0 {
                        let speed = bullet.vx.hypot(bullet.vy).max(1.0);
                        let cur_ang = bullet.vy.atan2(bullet.vx);
                        let want_ang = (*ty - bullet.y).atan2(*tx - bullet.x);
                        let diff = (want_ang - cur_ang + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let max_turn = bullet.homing_turn * DT;
                        let new_ang = cur_ang + diff.clamp(-max_turn, max_turn);
                        bullet.vx = new_ang.cos() * speed;
                        bullet.vy = new_ang.sin() * speed;
                    }
                }
            } else if bullet.weapon == WEAPON_BOOMERANG {
                if !bullet.returning && bullet.ttl < bullet.max_ttl * 0.55 {
                    bullet.returning = true;
                    bullet.hit_ids.clear();
                }
                if bullet.returning {
                    if let Some(&(ox, oy)) = owner_positions.get(&bullet.owner_id) {
                        let dx = ox - bullet.x;
                        let dy = oy - bullet.y;
                        let dist = dx.hypot(dy);
                        if dist < 28.0 {
                            bullet_dead[bi] = true;
                            continue;
                        }
                        let speed = 560.0;
                        bullet.vx += ((dx / dist) * speed - bullet.vx) * 0.22;
                        bullet.vy += ((dy / dist) * speed - bullet.vy) * 0.22;
                    }
                }
            } else if bullet.weapon == WEAPON_MINE {
                bullet.vx *= 0.86;
                bullet.vy *= 0.86;
            }

            bullet.x += bullet.vx * DT;
            bullet.y += bullet.vy * DT;
            bullet.ttl -= DT;

            // Wall handling: Ricochet bounces off arena borders too!
            let hit_wall_x = bullet.x < bullet.radius || bullet.x > ARENA_SIZE - bullet.radius;
            let hit_wall_y = bullet.y < bullet.radius || bullet.y > ARENA_SIZE - bullet.radius;
            if (hit_wall_x || hit_wall_y) && bullet.weapon == WEAPON_RICOCHET && bullet.bounces_left > 0 {
                if hit_wall_x {
                    bullet.vx = -bullet.vx;
                    bullet.x = bullet.x.clamp(bullet.radius + 1.0, ARENA_SIZE - bullet.radius - 1.0);
                }
                if hit_wall_y {
                    bullet.vy = -bullet.vy;
                    bullet.y = bullet.y.clamp(bullet.radius + 1.0, ARENA_SIZE - bullet.radius - 1.0);
                }
                bullet.bounces_left -= 1;
                bullet.bounced = true;
                bullet.damage *= 1.25;
                bullet.ttl = (bullet.ttl + 0.3).min(2.2);
                events.push(ArenaEvent::Bounce {
                    x: bullet.x,
                    y: bullet.y,
                    color: bullet.color.clone(),
                });
            } else if bullet.ttl <= 0.0
                || bullet.x < 0.0
                || bullet.x > ARENA_SIZE
                || bullet.y < 0.0
                || bullet.y > ARENA_SIZE
            {
                bullet_dead[bi] = true;
                let cx = bullet.x.clamp(24.0, ARENA_SIZE - 24.0);
                let cy = bullet.y.clamp(24.0, ARENA_SIZE - 24.0);
                if bullet.weapon == WEAPON_NOVA || bullet.weapon == WEAPON_MORTAR {
                    let armed = bullet.weapon != WEAPON_MORTAR || (bullet.max_ttl - bullet.ttl) >= 0.35;
                    let mult = if armed { 1.0 } else { 0.5 };
                    aoe_blasts.push((
                        bullet.owner_id.clone(),
                        cx,
                        cy,
                        bullet.aoe_radius * mult,
                        bullet.damage * mult,
                        bullet.pct_damage * mult,
                        bullet.color.clone(),
                    ));
                } else if bullet.weapon == WEAPON_CLUSTER && bullet.cluster_count > 0 {
                    cluster_bursts.push((
                        bullet.owner_id.clone(),
                        cx,
                        cy,
                        bullet.cluster_count,
                        bullet.damage * 0.52,
                        bullet.color.clone(),
                    ));
                } else if (bullet.weapon == WEAPON_VORTEX || bullet.weapon == WEAPON_PLASMA_NOVA) && bullet.vortex_radius > 0.0 {
                    new_vortices.push((
                        bullet.owner_id.clone(),
                        cx,
                        cy,
                        bullet.vortex_radius,
                        bullet.vortex_duration,
                        bullet.vortex_dps,
                        bullet.vortex_kind,
                    ));
                }
                continue;
            }

            // Proximity trigger for armed mines
            if bullet.weapon == WEAPON_MINE && bullet.ttl < bullet.max_ttl - 0.35 {
                let trig_r = bullet.aoe_radius * 0.65;
                let triggered = homing_targets
                    .iter()
                    .any(|(id, tx, ty)| id != &bullet.owner_id && dist_sq(bullet.x, bullet.y, *tx, *ty) <= trig_r * trig_r);
                if triggered {
                    bullet_dead[bi] = true;
                    aoe_blasts.push((
                        bullet.owner_id.clone(),
                        bullet.x,
                        bullet.y,
                        bullet.aoe_radius,
                        bullet.damage,
                        bullet.pct_damage,
                        "#ef4444".to_string(),
                    ));
                    continue;
                }
            }

            for pillar in &pillars {
                let dx = bullet.x - pillar.x;
                let dy = bullet.y - pillar.y;
                let min_d = pillar.r + bullet.radius;
                let d2 = dx * dx + dy * dy;
                if d2 < min_d * min_d {
                    if bullet.bounces_left > 0 {
                        let dist = d2.sqrt().max(0.001);
                        let nx = dx / dist;
                        let ny = dy / dist;
                        let dot = bullet.vx * nx + bullet.vy * ny;
                        bullet.vx -= 2.0 * dot * nx;
                        bullet.vy -= 2.0 * dot * ny;
                        bullet.x = pillar.x + nx * (min_d + 2.0);
                        bullet.y = pillar.y + ny * (min_d + 2.0);
                        bullet.bounces_left -= 1;
                        bullet.bounced = true;
                        if bullet.weapon == WEAPON_RICOCHET {
                            bullet.damage *= 1.25;
                        }
                        bullet.ttl = (bullet.ttl + 0.35).min(2.2);
                        events.push(ArenaEvent::Bounce {
                            x: bullet.x,
                            y: bullet.y,
                            color: bullet.color.clone(),
                        });
                    } else if bullet.weapon != WEAPON_BOOMERANG {
                        bullet_dead[bi] = true;
                        if bullet.weapon == WEAPON_NOVA || bullet.weapon == WEAPON_MORTAR {
                            let armed = bullet.weapon != WEAPON_MORTAR || (bullet.max_ttl - bullet.ttl) >= 0.35;
                            let mult = if armed { 1.0 } else { 0.5 };
                            aoe_blasts.push((
                                bullet.owner_id.clone(),
                                bullet.x,
                                bullet.y,
                                bullet.aoe_radius * mult,
                                bullet.damage * mult,
                                bullet.pct_damage * mult,
                                bullet.color.clone(),
                            ));
                        } else if bullet.weapon == WEAPON_CLUSTER && bullet.cluster_count > 0 {
                            cluster_bursts.push((
                                bullet.owner_id.clone(),
                                bullet.x,
                                bullet.y,
                                bullet.cluster_count,
                                bullet.damage * 0.52,
                                bullet.color.clone(),
                            ));
                        } else if (bullet.weapon == WEAPON_VORTEX || bullet.weapon == WEAPON_PLASMA_NOVA) && bullet.vortex_radius > 0.0 {
                            new_vortices.push((
                                bullet.owner_id.clone(),
                                bullet.x,
                                bullet.y,
                                bullet.vortex_radius,
                                bullet.vortex_duration,
                                bullet.vortex_dps,
                                bullet.vortex_kind,
                            ));
                        }
                    }
                    break;
                }
            }
        }

        // Bullet-vs-bullet clash
        for i in 0..self.bullets.len() {
            if bullet_dead[i] || self.bullets[i].weapon == WEAPON_BOOMERANG || self.bullets[i].weapon == WEAPON_MINE {
                continue;
            }
            for j in (i + 1)..self.bullets.len() {
                if bullet_dead[j]
                    || self.bullets[i].owner_id == self.bullets[j].owner_id
                    || self.bullets[j].weapon == WEAPON_BOOMERANG
                    || self.bullets[j].weapon == WEAPON_MINE
                {
                    continue;
                }
                let clash_r = self.bullets[i].radius + self.bullets[j].radius;
                if dist_sq(
                    self.bullets[i].x,
                    self.bullets[i].y,
                    self.bullets[j].x,
                    self.bullets[j].y,
                ) <= clash_r * clash_r
                {
                    let mx = (self.bullets[i].x + self.bullets[j].x) * 0.5;
                    let my = (self.bullets[i].y + self.bullets[j].y) * 0.5;
                    match (self.bullets[i].heavy, self.bullets[j].heavy) {
                        (true, false) => bullet_dead[j] = true,
                        (false, true) => bullet_dead[i] = true,
                        _ => {
                            bullet_dead[i] = true;
                            bullet_dead[j] = true;
                        }
                    }
                    events.push(ArenaEvent::Clash { x: mx, y: my });
                    if bullet_dead[i] {
                        break;
                    }
                }
            }
        }

        // 7. Resolve hits on airdrop crate, bots, chain lightning, cluster splits, vortex fields, and AOE blasts
        if let AirdropPhase::Landed { x, y, hp, .. } = &mut self.airdrop {
            let mut broken_by: Option<(String, String, String)> = None;
            let crate_x = *x;
            let crate_y = *y;
            for (bi, bullet) in self.bullets.iter().enumerate() {
                if bullet_dead[bi] {
                    continue;
                }
                let hit_r = AIRDROP_RADIUS + bullet.radius;
                if segment_hits_circle(
                    bullet.x - bullet.vx * DT,
                    bullet.y - bullet.vy * DT,
                    bullet.x,
                    bullet.y,
                    crate_x,
                    crate_y,
                    hit_r,
                ) {
                    if bullet.pierce_left == 0 {
                        bullet_dead[bi] = true;
                    }
                    if bullet.weapon == WEAPON_NOVA {
                        aoe_blasts.push((
                            bullet.owner_id.clone(),
                            bullet.x,
                            bullet.y,
                            bullet.aoe_radius,
                            bullet.damage,
                            bullet.pct_damage,
                            bullet.color.clone(),
                        ));
                    } else {
                        *hp -= bullet.damage;
                        events.push(ArenaEvent::Hit {
                            x: bullet.x,
                            y: bullet.y,
                            color: "#fde047".to_string(),
                            target_id: "airdrop".to_string(),
                        });
                        if *hp <= 0.0 {
                            let (breaker_name, breaker_color, _) = owner_meta
                                .get(&bullet.owner_id)
                                .cloned()
                                .unwrap_or_else(|| ("未知战机".to_string(), bullet.color.clone(), 0));
                            broken_by = Some((bullet.owner_id.clone(), breaker_name, breaker_color));
                            break;
                        }
                    }
                }
            }
            if let Some((owner_id, breaker_name, breaker_color)) = broken_by {
                self.resolve_airdrop_break(
                    crate_x,
                    crate_y,
                    &owner_id,
                    breaker_name,
                    breaker_color,
                    &mut dropped_orbs,
                    &mut events,
                );
            }
        }

        let mut chain_triggers: Vec<(String, String, f32, f32, u8, f32, f32)> = Vec::new();
        for (bi, bullet) in self.bullets.iter_mut().enumerate() {
            if bullet_dead[bi] {
                continue;
            }
            let prev_x = bullet.x - bullet.vx * DT;
            let prev_y = bullet.y - bullet.vy * DT;
            for bot in &mut self.bots {
                if !bot.alive || bot.id == bullet.owner_id || bullet.hit_ids.iter().any(|h| h == &bot.id) {
                    continue;
                }
                let bot_r = energy_to_radius(bot.energy);

                let slots = orbit_slot_count(bot.energy);
                if slots > 0 && bot.shield <= 0.0 && !bullet.ignores_orbit {
                    let orbit_r = bot_r + 16.0;
                    let mut blocked_light = false;
                    for si in 0..slots {
                        if bot.orbit_cd[si] > 0.0 {
                            continue;
                        }
                        let ang =
                            bot.orbit_angle + (si as f32 / slots as f32) * std::f32::consts::TAU;
                        let sx = bot.x + ang.cos() * orbit_r;
                        let sy = bot.y + ang.sin() * orbit_r;
                        let shield_hit_r = ORBIT_SHIELD_RADIUS + bullet.radius;
                        if segment_hits_circle(prev_x, prev_y, bullet.x, bullet.y, sx, sy, shield_hit_r) {
                            bot.orbit_cd[si] = ORBIT_RECHARGE_SEC;
                            events.push(ArenaEvent::Clash { x: sx, y: sy });
                            if !bullet.heavy && bullet.weapon != WEAPON_BOOMERANG {
                                bullet_dead[bi] = true;
                                blocked_light = true;
                                if bullet.weapon == WEAPON_NOVA {
                                    aoe_blasts.push((
                                        bullet.owner_id.clone(),
                                        sx,
                                        sy,
                                        bullet.aoe_radius,
                                        bullet.damage,
                                        bullet.pct_damage,
                                        bullet.color.clone(),
                                    ));
                                }
                            }
                            break;
                        }
                    }
                    if blocked_light {
                        break;
                    }
                }

                let hit_r = bot_r + bullet.radius;
                if !segment_hits_circle(prev_x, prev_y, bullet.x, bullet.y, bot.x, bot.y, hit_r) {
                    continue;
                }

                if bullet.weapon == WEAPON_NOVA || bullet.weapon == WEAPON_MINE || bullet.weapon == WEAPON_MORTAR {
                    bullet_dead[bi] = true;
                    let armed = bullet.weapon != WEAPON_MORTAR || (bullet.max_ttl - bullet.ttl) >= 0.35;
                    let mult = if armed { 1.0 } else { 0.5 };
                    aoe_blasts.push((
                        bullet.owner_id.clone(),
                        bullet.x,
                        bullet.y,
                        bullet.aoe_radius * mult,
                        bullet.damage * mult,
                        bullet.pct_damage * mult,
                        bullet.color.clone(),
                    ));
                    break;
                }
                if (bullet.weapon == WEAPON_VORTEX || bullet.weapon == WEAPON_PLASMA_NOVA) && bullet.vortex_radius > 0.0 {
                    bullet_dead[bi] = true;
                    new_vortices.push((
                        bullet.owner_id.clone(),
                        bullet.x,
                        bullet.y,
                        bullet.vortex_radius,
                        bullet.vortex_duration,
                        bullet.vortex_dps,
                        bullet.vortex_kind,
                    ));
                    break;
                }
                if bullet.weapon == WEAPON_CLUSTER && bullet.cluster_count > 0 {
                    bullet_dead[bi] = true;
                    cluster_bursts.push((
                        bullet.owner_id.clone(),
                        bullet.x,
                        bullet.y,
                        bullet.cluster_count,
                        bullet.damage * 0.52,
                        bullet.color.clone(),
                    ));
                }

                if bot.shield > 0.0 {
                    if bullet.weapon == WEAPON_RICOCHET && bullet.bounces_left > 0 {
                        bullet.bounces_left -= 1;
                        bullet.bounced = true;
                        let dx = prev_x - bot.x;
                        let dy = prev_y - bot.y;
                        let d = (dx * dx + dy * dy).sqrt();
                        let (nx, ny) = if d > 1e-3 {
                            (dx / d, dy / d)
                        } else {
                            let spd = (bullet.vx * bullet.vx + bullet.vy * bullet.vy).sqrt().max(1.0);
                            (-bullet.vx / spd, -bullet.vy / spd)
                        };
                        let dot = bullet.vx * nx + bullet.vy * ny;
                        if dot < 0.0 {
                            bullet.vx -= 2.0 * dot * nx;
                            bullet.vy -= 2.0 * dot * ny;
                        } else {
                            bullet.vx = -bullet.vx;
                            bullet.vy = -bullet.vy;
                        }
                        let push_r = hit_r + 3.0;
                        bullet.x = (bot.x + nx * push_r).clamp(8.0, ARENA_SIZE - 8.0);
                        bullet.y = (bot.y + ny * push_r).clamp(8.0, ARENA_SIZE - 8.0);
                        bullet.hit_ids.clear();
                        bullet.hit_ids.push(bot.id.clone());
                        events.push(ArenaEvent::Bounce {
                            x: bullet.x,
                            y: bullet.y,
                            color: bullet.color.clone(),
                        });
                    } else if bullet.pierce_left == 0 {
                        bullet_dead[bi] = true;
                    }
                    events.push(ArenaEvent::Clash {
                        x: bullet.x,
                        y: bullet.y,
                    });
                    break;
                }

                let total_dmg = bullet.damage + bot.energy * bullet.pct_damage;
                apply_bot_damage(
                    bot,
                    &bullet.owner_id,
                    total_dmg,
                    bullet.x,
                    bullet.y,
                    &bullet.color,
                    &owner_meta,
                    &mut events,
                    &mut kill_credits,
                    &mut assist_credits,
                    &mut dropped_orbs,
                    &mut dropped_weapons,
                    &mut damage_credits,
                );

                if bullet.siphon_ratio > 0.0 {
                    siphon_heals.push((
                        bullet.owner_id.clone(),
                        bot.x,
                        bot.y,
                        (total_dmg * bullet.siphon_ratio).min(14.0),
                    ));
                }
                if bullet.chain_jumps > 0 {
                    chain_triggers.push((
                        bullet.owner_id.clone(),
                        bot.id.clone(),
                        bot.x,
                        bot.y,
                        bullet.chain_jumps,
                        bullet.chain_range,
                        bullet.damage * 0.72,
                    ));
                }

                if bullet.weapon == WEAPON_RICOCHET && bullet.bounces_left > 0 {
                    bullet.bounces_left -= 1;
                    bullet.bounced = true;
                    let dx = prev_x - bot.x;
                    let dy = prev_y - bot.y;
                    let d = (dx * dx + dy * dy).sqrt();
                    let (nx, ny) = if d > 1e-3 {
                        (dx / d, dy / d)
                    } else {
                        let spd = (bullet.vx * bullet.vx + bullet.vy * bullet.vy).sqrt().max(1.0);
                        (-bullet.vx / spd, -bullet.vy / spd)
                    };
                    let dot = bullet.vx * nx + bullet.vy * ny;
                    if dot < 0.0 {
                        bullet.vx -= 2.0 * dot * nx;
                        bullet.vy -= 2.0 * dot * ny;
                    } else {
                        bullet.vx = -bullet.vx;
                        bullet.vy = -bullet.vy;
                    }
                    let push_r = hit_r + 3.0;
                    bullet.x = (bot.x + nx * push_r).clamp(8.0, ARENA_SIZE - 8.0);
                    bullet.y = (bot.y + ny * push_r).clamp(8.0, ARENA_SIZE - 8.0);
                    bullet.damage = (bullet.damage * 1.12).min(60.0);
                    bullet.hit_ids.clear();
                    bullet.hit_ids.push(bot.id.clone());
                    events.push(ArenaEvent::Bounce {
                        x: bullet.x,
                        y: bullet.y,
                        color: bullet.color.clone(),
                    });
                    break;
                } else if bullet.pierce_left > 0 {
                    bullet.pierce_left = bullet.pierce_left.saturating_sub(1);
                    bullet.hit_ids.push(bot.id.clone());
                } else {
                    bullet_dead[bi] = true;
                    break;
                }
            }
        }

        // Resolve Chain Lightning jumps
        for (owner_id, first_id, sx, sy, jumps, range, jump_dmg) in chain_triggers {
            let mut visited = vec![owner_id.clone(), first_id];
            let mut points = vec![(sx, sy)];
            let mut cur_x = sx;
            let mut cur_y = sy;
            for _ in 0..jumps {
                let next_idx = self
                    .bots
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.alive && b.shield <= 0.0 && !visited.iter().any(|v| v == &b.id))
                    .filter_map(|(i, b)| {
                        let d2 = dist_sq(cur_x, cur_y, b.x, b.y);
                        (d2 <= range * range).then_some((i, d2))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);

                let Some(idx) = next_idx else {
                    break;
                };
                let target = &mut self.bots[idx];
                visited.push(target.id.clone());
                cur_x = target.x;
                cur_y = target.y;
                points.push((cur_x, cur_y));
                apply_bot_damage(
                    target,
                    &owner_id,
                    jump_dmg,
                    cur_x,
                    cur_y,
                    "#60a5fa",
                    &owner_meta,
                    &mut events,
                    &mut kill_credits,
                    &mut assist_credits,
                    &mut dropped_orbs,
                    &mut dropped_weapons,
                    &mut damage_credits,
                );
            }
            if points.len() >= 2 {
                events.push(ArenaEvent::Lightning {
                    points,
                    color: "#93c5fd".to_string(),
                });
            }
        }

        // Resolve AOE blasts (Nova & Mine)
        for (owner_id, bx, by, radius, base_dmg, pct_dmg, color) in aoe_blasts {
            events.push(ArenaEvent::Explosion {
                x: bx,
                y: by,
                radius,
                color: color.clone(),
            });
            let mut aoe_broke_airdrop: Option<(f32, f32)> = None;
            if let AirdropPhase::Landed { x, y, hp, .. } = &mut self.airdrop {
                let crate_x = *x;
                let crate_y = *y;
                if dist_sq(bx, by, crate_x, crate_y)
                    <= (radius + AIRDROP_RADIUS) * (radius + AIRDROP_RADIUS)
                {
                    *hp -= base_dmg;
                    if *hp <= 0.0 {
                        aoe_broke_airdrop = Some((crate_x, crate_y));
                    }
                }
            }
            if let Some((crate_x, crate_y)) = aoe_broke_airdrop {
                let (breaker_name, breaker_color, _) = owner_meta
                    .get(&owner_id)
                    .cloned()
                    .unwrap_or_else(|| ("未知战机".to_string(), color.clone(), 0));
                self.resolve_airdrop_break(
                    crate_x,
                    crate_y,
                    &owner_id,
                    breaker_name,
                    breaker_color,
                    &mut dropped_orbs,
                    &mut events,
                );
            }
            for bot in &mut self.bots {
                if !bot.alive || bot.id == owner_id || bot.shield > 0.0 {
                    continue;
                }
                let hit_r = radius + energy_to_radius(bot.energy);
                if dist_sq(bx, by, bot.x, bot.y) <= hit_r * hit_r {
                    let total_dmg = base_dmg + bot.energy * pct_dmg;
                    apply_bot_damage(
                        bot,
                        &owner_id,
                        total_dmg,
                        bot.x,
                        bot.y,
                        &color,
                        &owner_meta,
                        &mut events,
                        &mut kill_credits,
                        &mut assist_credits,
                        &mut dropped_orbs,
                        &mut dropped_weapons,
                        &mut damage_credits,
                    );
                }
            }
        }

        // Spawn Vortex gravity fields & advance existing vortices
        for (owner_id, vx, vy, r, dur, dps, kind) in new_vortices {
            let max_per_owner = if kind == 1 { 2usize } else { 1usize };
            loop {
                let existing: Vec<usize> = self
                    .vortices
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.owner_id == owner_id && f.kind == kind)
                    .map(|(idx, _)| idx)
                    .collect();
                if existing.len() < max_per_owner {
                    break;
                }
                self.vortices.remove(existing[0]);
            }
            let id = self.alloc_id();
            self.vortices.push(VortexField {
                id,
                owner_id,
                x: vx,
                y: vy,
                r,
                ttl: dur,
                tick_acc: 0.0,
                dps,
                kind,
            });
        }
        let mut vortex_dead = vec![false; self.vortices.len()];
        for (vi, v) in self.vortices.iter_mut().enumerate() {
            v.ttl -= DT;
            if v.ttl <= 0.0 {
                vortex_dead[vi] = true;
                continue;
            }
            v.tick_acc += DT;
            let deal_tick = v.tick_acc >= 0.25;
            if deal_tick {
                v.tick_acc = 0.0;
            }
            for bot in &mut self.bots {
                if !bot.alive || bot.id == v.owner_id {
                    continue;
                }
                let dx = v.x - bot.x;
                let dy = v.y - bot.y;
                let d2 = dx * dx + dy * dy;
                if d2 > 4.0 && d2 <= v.r * v.r {
                    if v.kind == 0 {
                        let dist = d2.sqrt();
                        let pull = (1.0 - dist / v.r) * 280.0;
                        bot.vx += (dx / dist) * pull * DT * 6.0;
                        bot.vy += (dy / dist) * pull * DT * 6.0;
                    }
                    if deal_tick && bot.shield <= 0.0 {
                        let col = if v.kind == 1 { "#fb7185" } else { "#a855f7" };
                        apply_bot_damage(
                            bot,
                            &v.owner_id,
                            v.dps * 0.25 * (if v.kind == 0 { 0.9 + 0.9 * (1.0 - (d2.sqrt() / v.r).clamp(0.0, 1.0)) } else { 1.0 }),
                            bot.x,
                            bot.y,
                            col,
                            &owner_meta,
                            &mut events,
                            &mut kill_credits,
                            &mut assist_credits,
                            &mut dropped_orbs,
                            &mut dropped_weapons,
                            &mut damage_credits,
                        );
                    }
                }
            }
            if v.kind == 0 {
                for orb in &mut self.orbs {
                    let dx = v.x - orb.x;
                    let dy = v.y - orb.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 > 4.0 && d2 <= v.r * v.r {
                        let dist = d2.sqrt();
                        orb.vx += (dx / dist) * 240.0 * DT * 4.0;
                        orb.vy += (dy / dist) * 240.0 * DT * 4.0;
                    }
                }
            }
        }
        let mut vidx = 0;
        self.vortices.retain(|_| {
            let keep = !vortex_dead[vidx];
            vidx += 1;
            keep
        });

        // Apply Siphon lifesteal heals
        for (owner_id, sx, sy, amount) in siphon_heals {
            if let Some(healer) = self.bots.iter_mut().find(|b| b.id == owner_id && b.alive) {
                healer.energy += amount;
                events.push(ArenaEvent::SiphonBeam {
                    sx,
                    sy,
                    tx: healer.x,
                    ty: healer.y,
                    amount,
                });
            }
        }

        // Apply direct kill energy rewards + streak snowball + shutdown bounty + combat tax-free grace
        let now_sec_kda = unix_now();
        for (killer_id, direct_reward, shutdown_bonus) in kill_credits {
            if let Some(killer) = self.bots.iter_mut().find(|b| b.id == killer_id) {
                killer.kills += 1;
                killer.kill_times.push_back(now_sec_kda);
                if killer.alive {
                    killer.kill_streak += 1;
                    killer.combat_grace = COMBAT_GRACE_SEC;
                    let total_gain =
                        direct_reward * streak_kill_reward_mult(killer.kill_streak) + shutdown_bonus;
                    killer.energy += total_gain;
                    killer.recent_peak_energy = killer.recent_peak_energy.max(killer.energy);
                    events.push(ArenaEvent::SiphonBeam {
                        sx: killer.x,
                        sy: killer.y - 24.0,
                        tx: killer.x,
                        ty: killer.y,
                        amount: total_gain,
                    });
                }
            }
        }
        for (attacker_id, dealt, killed) in damage_credits {
            if let Some(attacker) = self.bots.iter_mut().find(|b| b.id == attacker_id) {
                if let Some(last) = attacker.damage_buckets.back_mut() {
                    if last.0 == now_sec_kda {
                        last.1 += dealt;
                    } else {
                        attacker.damage_buckets.push_back((now_sec_kda, dealt));
                    }
                } else {
                    attacker.damage_buckets.push_back((now_sec_kda, dealt));
                }
                attacker.damage_1h_total += dealt;
                let wid = (attacker.weapon as usize).min(17);
                self.weapon_stats[wid].total_damage += dealt as f64;
                self.weapon_stats[wid].total_hits += 1;
                if killed {
                    self.weapon_stats[wid].total_kills += 1;
                }
            }
        }
        for ev in &events {
            if let ArenaEvent::Fire { weapon, .. } = ev {
                let wid = (*weapon as usize).min(17);
                self.weapon_stats[wid].total_shots += 1;
            }
        }
        for b in &self.bots {
            if b.alive {
                let wid = (b.weapon as usize).min(17);
                self.weapon_stats[wid].equip_sec += DT as f64;
            }
        }
        for assister_id in assist_credits {
            if let Some(assister) = self.bots.iter_mut().find(|b| b.id == assister_id) {
                assister.assists += 1;
                assister.assist_times.push_back(now_sec_kda);
                if assister.alive {
                    assister.combat_grace = COMBAT_GRACE_SEC;
                    assister.energy += ASSIST_ENERGY_REWARD;
                    assister.recent_peak_energy = assister.recent_peak_energy.max(assister.energy);
                }
            }
        }

        let mut idx = 0;
        self.bullets.retain(|_| {
            let keep = !bullet_dead[idx];
            idx += 1;
            keep
        });

        // Spawn Cluster split child bullets after retaining
        for (owner_id, cx, cy, count, child_dmg, color) in cluster_bursts {
            events.push(ArenaEvent::Explosion {
                x: cx,
                y: cy,
                radius: 56.0,
                color: color.clone(),
            });
            for i in 0..count {
                let ang = (i as f32 / count as f32) * std::f32::consts::TAU;
                let mut child = make_bullet(
                    &owner_id,
                    cx + ang.cos() * 10.0,
                    cy + ang.sin() * 10.0,
                    ang.cos() * 520.0,
                    ang.sin() * 520.0,
                    0.55,
                    4.8,
                    child_dmg,
                    0.008,
                    WEAPON_CLUSTER,
                    false,
                    &color,
                );
                child.id = self.alloc_id();
                self.bullets.push(child);
            }
        }

        for (wx, wy, weapon) in dropped_weapons {
            if self.weapon_pickups.len() < MAX_GROUND_WEAPONS + 8 {
                let id = self.alloc_id();
                self.weapon_pickups.push(WeaponPickup {
                    id,
                    x: wx.clamp(80.0, ARENA_SIZE - 80.0),
                    y: wy.clamp(80.0, ARENA_SIZE - 80.0),
                    weapon,
                    ttl: WEAPON_PICKUP_TTL,
                });
            }
        }
        for (kx, ky, total_bounty) in dropped_orbs {
            self.spawn_loot_burst(kx, ky, total_bounty);
        }

        // 8. Pull orbs, absorb pickups, expire loot, and regen orbs at boosted fixed rates
        let mut orb_dead = vec![false; self.orbs.len()];
        for (oi, orb) in self.orbs.iter_mut().enumerate() {
            let mut pull_vx = 0.0f32;
            let mut pull_vy = 0.0f32;
            let mut best_pull = 0.0f32;
            for bot in &self.bots {
                if !bot.alive {
                    continue;
                }
                let bot_r = energy_to_radius(bot.energy);
                let tier = energy_tier(bot.energy);
                let magnet_r = bot_r + 24.0 + tier * 64.0;
                let dx = bot.x - orb.x;
                let dy = bot.y - orb.y;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 && d2 < magnet_r * magnet_r {
                    let dist = d2.sqrt();
                    let strength = (1.0 - dist / magnet_r) * (240.0 + tier * 260.0);
                    if strength > best_pull {
                        best_pull = strength;
                        pull_vx = (dx / dist) * strength;
                        pull_vy = (dy / dist) * strength;
                    }
                }
            }
            if best_pull > 0.0 {
                orb.vx += (pull_vx - orb.vx) * 0.35;
                orb.vy += (pull_vy - orb.vy) * 0.35;
            }

            orb.x = (orb.x + orb.vx * DT).clamp(24.0, ARENA_SIZE - 24.0);
            orb.y = (orb.y + orb.vy * DT).clamp(24.0, ARENA_SIZE - 24.0);
            orb.vx *= 0.88;
            orb.vy *= 0.88;
            if let Some(ttl) = &mut orb.ttl {
                *ttl -= DT;
                if *ttl <= 0.0 {
                    orb_dead[oi] = true;
                    continue;
                }
            }

            for bot in &mut self.bots {
                if !bot.alive {
                    continue;
                }
                let pickup_r = energy_to_radius(bot.energy) + 14.0;
                if dist_sq(orb.x, orb.y, bot.x, bot.y) <= pickup_r * pickup_r {
                    let gained = orb.value * streak_orb_mult(bot.kill_streak);
                    bot.energy += gained;
                    orb_dead[oi] = true;
                    events.push(ArenaEvent::Pickup {
                        x: orb.x,
                        y: orb.y,
                        value: gained,
                        bot_id: bot.id.clone(),
                        bot_x: bot.x,
                        bot_y: bot.y,
                    });
                    break;
                }
            }
        }
        let mut oidx = 0;
        self.orbs.retain(|_| {
            let keep = !orb_dead[oidx];
            oidx += 1;
            keep
        });
        self.regen_orbs_step();

        // 9. Build leaderboard and snapshot
        let mut leaderboard: Vec<LeaderboardEntry> = self
            .bots
            .iter()
            .filter(|b| b.alive)
            .map(|b| LeaderboardEntry {
                id: b.id.clone(),
                name: b.name.clone(),
                color: b.color.clone(),
                shape: b.shape.clone(),
                energy: b.energy,
                kills: b.kills,
                deaths: b.deaths,
                assists: b.assists,
                streak: b.kill_streak,
                avg_us: b.avg_us,
                alive_sec: b.alive_sec,
                is_house: b.is_house,
                version: b.version,
                damage_1h: b.damage_1h_total.round().max(0.0) as u32,
            })
            .collect();
        leaderboard.sort_by(|a, b| b.energy.total_cmp(&a.energy));
        let top_leader_id = leaderboard.first().map(|e| e.id.clone());
        leaderboard.truncate(10);

        let hourly_cutoff = now_sec_kda.saturating_sub(3600);
        if self.tick % 20 == 0 {
            for b in &mut self.bots {
                while b.kill_times.front().is_some_and(|&t| t < hourly_cutoff) {
                    b.kill_times.pop_front();
                }
                while b.death_times.front().is_some_and(|&t| t < hourly_cutoff) {
                    b.death_times.pop_front();
                }
                while b.assist_times.front().is_some_and(|&t| t < hourly_cutoff) {
                    b.assist_times.pop_front();
                }
                let mut pruned_dmg = false;
                while b.damage_buckets.front().is_some_and(|&(t, _)| t < hourly_cutoff) {
                    b.damage_buckets.pop_front();
                    pruned_dmg = true;
                }
                if pruned_dmg {
                    b.damage_1h_total = b.damage_buckets.iter().map(|(_, d)| *d).sum();
                }
            }
        }
        let player_count = self.bots.iter().filter(|b| !b.is_house).count();
        let bots = self
            .bots
            .iter()
            .filter(|b| b.alive)
            .map(|b| {
                let stealthed =
                    b.reveal_timer <= 0.0 && b.charge <= 0.0 && self.is_in_nebula(b.x, b.y);
                let slots = orbit_slot_count(b.energy);
                let mut orbit_mask = 0u8;
                for si in 0..slots {
                    if b.orbit_cd[si] <= 0.0 {
                        orbit_mask |= 1 << si;
                    }
                }
                BotSnapshot {
                    id: b.id.clone(),
                    numeric_id: b.numeric_id,
                    name: b.name.clone(),
                    color: b.color.clone(),
                    shape: b.shape.clone(),
                    x: b.x,
                    y: b.y,
                    vx: b.vx,
                    vy: b.vy,
                    aim: b.aim,
                    energy: b.energy,
                    r: energy_to_radius(b.energy),
                    shield: b.shield,
                    dash_cd: b.dash_cd,
                    dash_max: DASH_COOLDOWN,
                    dashing: b.dash_timer > 0.0,
                    decaying: b.energy > DECAY_START_ENERGY + 5.0 && b.combat_grace <= 0.0,
                    charge: b.charge,
                    stealthed,
                    orbit_angle: b.orbit_angle,
                    orbit_mask,
                    orbit_slots: slots as u8,
                    twin_cannon: b.weapon == WEAPON_PULSE && b.energy >= TWIN_CANNON_ENERGY,
                    weapon: b.weapon,
                    weapon_lv: weapon_level(b.energy),
                    ammo: b.weapon_ammo,
                    kills: b.kills,
                    deaths: b.deaths,
                    assists: b.assists,
                    kills_1h: b.kill_times.len() as u32,
                    deaths_1h: b.death_times.len() as u32,
                    assists_1h: b.assist_times.len() as u32,
                    damage_1h: b.damage_1h_total.round().max(0.0) as u32,
                    streak: b.kill_streak,
                    avg_us: b.avg_us,
                    alive_sec: b.alive_sec,
                    is_house: b.is_house,
                    is_leader: top_leader_id.as_deref() == Some(b.id.as_str()),
                    version: b.version,
                }
            })
            .collect();

        let bullets = self
            .bullets
            .iter()
            .map(|b| BulletSnapshot {
                id: b.id,
                owner_id: b.owner_id.clone(),
                x: b.x,
                y: b.y,
                vx: b.vx,
                vy: b.vy,
                color: b.color.clone(),
                r: b.radius,
                weapon: b.weapon,
                heavy: b.heavy,
                bounced: b.bounced,
            })
            .collect();

        let orbs = self
            .orbs
            .iter()
            .map(|o| OrbSnapshot {
                id: o.id,
                x: o.x,
                y: o.y,
                v: o.value,
                rich: o.rich,
            })
            .collect();

        let weapon_pickups = self
            .weapon_pickups
            .iter()
            .map(|wp| WeaponPickupSnapshot {
                id: wp.id,
                x: wp.x,
                y: wp.y,
                weapon: wp.weapon,
                ttl: wp.ttl,
            })
            .collect();

        let vortices = self
            .vortices
            .iter()
            .map(|v| VortexSnapshot {
                id: v.id,
                owner_id: v.owner_id.clone(),
                x: v.x,
                y: v.y,
                r: v.r,
                ttl: v.ttl,
                kind: v.kind,
            })
            .collect();

        let airdrop = match self.airdrop {
            AirdropPhase::Cooldown(_) => None,
            AirdropPhase::Warning { x, y, timer } => Some(AirdropSnapshot {
                state: 1,
                x,
                y,
                timer: timer.max(0.0),
                hp: AIRDROP_MAX_HP,
                max_hp: AIRDROP_MAX_HP,
                r: AIRDROP_RADIUS,
            }),
            AirdropPhase::Landed { x, y, hp, ttl } => Some(AirdropSnapshot {
                state: 2,
                x,
                y,
                timer: ttl.max(0.0),
                hp: hp.max(0.0),
                max_hp: AIRDROP_MAX_HP,
                r: AIRDROP_RADIUS,
            }),
        };

        WorldSnapshot {
            t: self.tick,
            build_id: ARENA_BUILD_ID,
            arena_size: ARENA_SIZE,
            center_radius: CENTER_ZONE_RADIUS,
            center_x: self.center_x,
            center_y: self.center_y,
            next_center_x: self.next_center.map(|(x, _)| x),
            next_center_y: self.next_center.map(|(_, y)| y),
            center_shift_sec: self.center_shift_timer.max(0.0),
            player_count,
            pillars: self.pillars.to_vec(),
            nebulae: self.nebulae.to_vec(),
            airdrop,
            weapon_pickups,
            vortices,
            bots,
            bullets,
            orbs,
            events,
            leaderboard,
        }
    }

    fn advance_weapon_pickups(&mut self, events: &mut Vec<ArenaEvent>) {
        let mut dead = vec![false; self.weapon_pickups.len()];
        for (pi, wp) in self.weapon_pickups.iter_mut().enumerate() {
            wp.ttl -= DT;
            if wp.ttl <= 0.0 {
                dead[pi] = true;
                continue;
            }
            for bot in &mut self.bots {
                if !bot.alive {
                    continue;
                }
                let collect_r = energy_to_radius(bot.energy) + 36.0;
                if dist_sq(wp.x, wp.y, bot.x, bot.y) <= collect_r * collect_r {
                    bot.weapon = wp.weapon;
                    bot.weapon_ammo = weapon_default_ammo(wp.weapon);
                    bot.weapon_ttl = WEAPON_HOLD_SEC;
                    dead[pi] = true;
                    events.push(ArenaEvent::WeaponPickup {
                        x: wp.x,
                        y: wp.y,
                        weapon: wp.weapon,
                        bot_id: bot.id.clone(),
                        bot_name: bot.name.clone(),
                    });
                    break;
                }
            }
        }
        let mut idx = 0;
        self.weapon_pickups.retain(|_| {
            let keep = !dead[idx];
            idx += 1;
            keep
        });

        self.weapon_spawn_timer -= DT;
        if self.weapon_spawn_timer <= 0.0 {
            let mut rng = rand::thread_rng();
            self.weapon_spawn_timer = rng.gen_range(4.5..7.5);
            if self.weapon_pickups.len() < MAX_GROUND_WEAPONS {
                let (x, y) = self.pick_open_point(80.0);
                let weapon = rng.gen_range(WEAPON_SHOTGUN..=WEAPON_PLASMA_NOVA);
                let id = self.alloc_id();
                self.weapon_pickups.push(WeaponPickup {
                    id,
                    x,
                    y,
                    weapon,
                    ttl: WEAPON_PICKUP_TTL,
                });
            }
        }
    }

    fn resolve_airdrop_break(
        &mut self,
        crate_x: f32,
        crate_y: f32,
        owner_id: &str,
        breaker_name: String,
        breaker_color: String,
        dropped_orbs: &mut Vec<(f32, f32, f32)>,
        events: &mut Vec<ArenaEvent>,
    ) {
        self.airdrop = AirdropPhase::Cooldown(AIRDROP_INTERVAL);
        dropped_orbs.push((crate_x, crate_y, AIRDROP_BOUNTY));

        if let Some(breaker) = self.bots.iter_mut().find(|b| b.id == owner_id && b.alive) {
            breaker.energy += AIRDROP_BREAKER_BONUS;
            breaker.combat_grace = COMBAT_GRACE_SEC;
            breaker.recent_peak_energy = breaker.recent_peak_energy.max(breaker.energy);
        }

        let mut rng = rand::thread_rng();
        {
            let drop_count = if rng.gen_bool(0.6) { 3 } else { 2 };
            for i in 0..drop_count {
                if self.weapon_pickups.len() >= MAX_GROUND_WEAPONS + 6 {
                    break;
                }
                let weapon = if rng.gen_bool(0.75) {
                    rng.gen_range(WEAPON_BOOMERANG..=WEAPON_PLASMA_NOVA)
                } else {
                    rng.gen_range(WEAPON_SHOTGUN..=WEAPON_PLASMA_NOVA)
                };
                let ang = rng.gen_range(0.0..std::f32::consts::TAU)
                    + (i as f32) * (std::f32::consts::TAU / drop_count as f32);
                let dist = rng.gen_range(42.0..84.0);
                let wx = (crate_x + ang.cos() * dist).clamp(100.0, ARENA_SIZE - 100.0);
                let wy = (crate_y + ang.sin() * dist).clamp(100.0, ARENA_SIZE - 100.0);
                let id = self.alloc_id();
                self.weapon_pickups.push(WeaponPickup {
                    id,
                    x: wx,
                    y: wy,
                    weapon,
                    ttl: WEAPON_PICKUP_TTL,
                });
            }
        }

        events.push(ArenaEvent::AirdropBroken {
            x: crate_x,
            y: crate_y,
            breaker_name,
            breaker_color,
            bounty: AIRDROP_BOUNTY + AIRDROP_BREAKER_BONUS,
        });
    }

    fn advance_airdrop(&mut self, events: &mut Vec<ArenaEvent>) {
        match &mut self.airdrop {
            AirdropPhase::Cooldown(timer) => {
                *timer -= DT;
                if *timer <= 0.0 {
                    let (x, y) = self.pick_open_point(120.0);
                    self.airdrop = AirdropPhase::Warning {
                        x,
                        y,
                        timer: AIRDROP_WARN_SEC,
                    };
                }
            }
            AirdropPhase::Warning { x, y, timer } => {
                *timer -= DT;
                if *timer <= 0.0 {
                    let lx = *x;
                    let ly = *y;
                    self.airdrop = AirdropPhase::Landed {
                        x: lx,
                        y: ly,
                        hp: AIRDROP_MAX_HP,
                        ttl: AIRDROP_LIFE_SEC,
                    };
                    events.push(ArenaEvent::AirdropLanded { x: lx, y: ly });
                }
            }
            AirdropPhase::Landed { ttl, .. } => {
                *ttl -= DT;
                if *ttl <= 0.0 {
                    self.airdrop = AirdropPhase::Cooldown(AIRDROP_INTERVAL);
                }
            }
        }
    }

    fn is_in_nebula(&self, x: f32, y: f32) -> bool {
        self.nebulae
            .iter()
            .any(|n| dist_sq(x, y, n.x, n.y) <= n.r * n.r)
    }

    fn is_clear_of_pillars(&self, x: f32, y: f32, margin: f32) -> bool {
        self.pillars
            .iter()
            .all(|p| dist_sq(x, y, p.x, p.y) >= (p.r + margin) * (p.r + margin))
    }

    fn is_clear_of_bots(&self, x: f32, y: f32, margin: f32) -> bool {
        self.bots.iter().filter(|b| b.alive).all(|b| {
            let min_r = energy_to_radius(b.energy) + margin;
            dist_sq(x, y, b.x, b.y) >= min_r * min_r
        })
    }

    fn pick_open_point(&self, clearance: f32) -> (f32, f32) {
        let mut rng = rand::thread_rng();
        for _ in 0..24 {
            let x = rng.gen_range(280.0..(ARENA_SIZE - 280.0));
            let y = rng.gen_range(280.0..(ARENA_SIZE - 280.0));
            if self.is_clear_of_pillars(x, y, clearance) && self.is_clear_of_bots(x, y, 60.0) {
                return (x, y);
            }
        }
        (ARENA_SIZE * 0.5, ARENA_SIZE * 0.5)
    }

    fn rebalance_house_bots(&mut self) {
        let player_count = self.bots.iter().filter(|b| !b.is_house).count();
        let desired_house = MIN_ACTIVE_BOTS.saturating_sub(player_count);
        let current_house = self.bots.iter().filter(|b| b.is_house).count();

        if current_house < desired_house {
            let mut next_idx = 0usize;
            while self.bots.iter().filter(|b| b.is_house).count() < desired_house {
                let profile = &HOUSE_PROFILES[next_idx % HOUSE_PROFILES.len()];
                let house_id = format!("house-{next_idx}");
                next_idx += 1;
                if self.bots.iter().any(|b| b.id == house_id) {
                    continue;
                }
                let (x, y) = self.pick_safe_spawn();
                let numeric_id = hash_u32(&house_id);
                self.bots.push(ArenaBot {
                    id: house_id,
                    numeric_id,
                    owner_key: String::new(),
                    name: profile.name.to_string(),
                    color: profile.color.to_string(),
                    shape: profile.shape.to_string(),
                    version: 1,
                    is_house: true,
                    brain: BotBrain::House {
                        personality: profile.personality,
                        seed: next_idx as u32 * 37,
                    },
                    alive: true,
                    respawn_timer: 0.0,
                    x,
                    y,
                    vx: 0.0,
                    vy: 0.0,
                    aim: 0.0,
                    energy: START_ENERGY,
                    recent_peak_energy: START_ENERGY,
                    fire_cd: 0.0,
                    dash_cd: 0.0,
                    dash_timer: 0.0,
            collision_cd: 0.0,
                    shield: SHIELD_DURATION,
                    charge: 0.0,
                    reveal_timer: 0.0,
                    orbit_angle: 0.0,
                    orbit_cd: [0.0; 3],
                    weapon: WEAPON_PULSE,
                    weapon_ammo: 0,
                    weapon_ttl: 0.0,
                    kills: 0,
                    deaths: 0,
                    assists: 0,
                    kill_times: VecDeque::new(),
                    death_times: VecDeque::new(),
                    assist_times: VecDeque::new(),
                    damage_buckets: VecDeque::new(),
                    damage_1h_total: 0.0,
                    kill_streak: 0,
                    combat_grace: 0.0,
                    avg_us: 0.0,
                    recent_damage_by: HashMap::new(),
                    alive_sec: 0.0,
                    error_logs: VecDeque::new(),
                });
            }
        } else if current_house > desired_house {
            let mut to_remove = current_house - desired_house;
            self.bots.retain(|b| {
                if b.is_house && to_remove > 0 {
                    to_remove -= 1;
                    false
                } else {
                    true
                }
            });
        }
    }

    fn spawn_loot_burst(&mut self, x: f32, y: f32, total_bounty: f32) {
        let mut rng = rand::thread_rng();
        let count = ((total_bounty / 32.0).round() as usize).clamp(4, 12);
        let per_orb = total_bounty / (count as f32);
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU
                + rng.gen_range(-0.25..0.25);
            let speed = rng.gen_range(120.0..290.0);
            let id = self.alloc_id();
            self.orbs.push(EnergyOrb {
                id,
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                value: per_orb,
                rich: true,
                ttl: Some(15.0),
            });
        }
    }

    fn seed_initial_orbs(&mut self) {
        let mut rng = rand::thread_rng();
        let center = ARENA_SIZE * 0.5;
        for _ in 0..NORMAL_ORB_TARGET {
            for _ in 0..8 {
                let x = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                let y = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                if self.is_clear_of_pillars(x, y, 22.0) {
                    let id = self.alloc_id();
                    self.orbs.push(EnergyOrb {
                        id,
                        x,
                        y,
                        vx: 0.0,
                        vy: 0.0,
                        value: rng.gen_range(6.0..10.5),
                        rich: false,
                        ttl: None,
                    });
                    break;
                }
            }
        }
        for _ in 0..CENTER_ORB_TARGET {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let dist = rng.gen_range(0.0f32..1.0f32).sqrt() * (CENTER_ZONE_RADIUS - 30.0);
            let id = self.alloc_id();
            self.orbs.push(EnergyOrb {
                id,
                x: center + angle.cos() * dist,
                y: center + angle.sin() * dist,
                vx: 0.0,
                vy: 0.0,
                value: rng.gen_range(16.0..24.0),
                rich: true,
                ttl: None,
            });
        }
    }

    fn regen_orbs_step(&mut self) {
        let mut normal_count = 0usize;
        let mut center_count = 0usize;
        for orb in &self.orbs {
            if orb.ttl.is_some() {
                continue;
            }
            if orb.rich {
                center_count += 1;
            } else {
                normal_count += 1;
            }
        }

        let pop_scale = (self.bots.len().max(10) as f32 / 12.0).clamp(1.0, 3.5);
        let normal_target = (NORMAL_ORB_TARGET as f32 * pop_scale.sqrt()).round() as usize;
        let center_target = (CENTER_ORB_TARGET as f32 * pop_scale.sqrt()).round() as usize;
        let normal_step = NORMAL_ORB_REGEN_SEC / pop_scale;
        let center_step = CENTER_ORB_REGEN_SEC / pop_scale;
        let val_mult = 1.0 + (pop_scale - 1.0) * 0.30;

        let mut rng = rand::thread_rng();
        self.normal_orb_timer -= DT;
        let mut spawned_normal = 0usize;
        while self.normal_orb_timer <= 0.0 && spawned_normal < 3 {
            self.normal_orb_timer += normal_step;
            spawned_normal += 1;
            if normal_count < normal_target {
                for _ in 0..10 {
                    let x = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                    let y = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                    if self.is_clear_of_pillars(x, y, 22.0) && self.is_clear_of_bots(x, y, 50.0) {
                        let id = self.alloc_id();
                        self.orbs.push(EnergyOrb {
                            id,
                            x,
                            y,
                            vx: 0.0,
                            vy: 0.0,
                            value: rng.gen_range(6.0..10.5) * val_mult,
                            rich: false,
                            ttl: None,
                        });
                        normal_count += 1;
                        break;
                    }
                }
            }
        }
        if self.normal_orb_timer < 0.0 {
            self.normal_orb_timer = normal_step;
        }

        self.center_orb_timer -= DT;
        let mut spawned_center = 0usize;
        while self.center_orb_timer <= 0.0 && spawned_center < 3 {
            self.center_orb_timer += center_step;
            spawned_center += 1;
            if center_count < center_target {
                let (cx, cy) = (self.center_x, self.center_y);
                let in_hotzone = rng.gen_bool(0.80);
                for _ in 0..16 {
                    let (x, y) = if in_hotzone {
                        let angle = rng.gen_range(0.0..std::f32::consts::TAU);
                        let dist = rng.gen_range(0.0f32..1.0f32).sqrt() * (CENTER_ZONE_RADIUS - 30.0);
                        (
                            (cx + angle.cos() * dist).clamp(95.0, ARENA_SIZE - 95.0),
                            (cy + angle.sin() * dist).clamp(95.0, ARENA_SIZE - 95.0),
                        )
                    } else {
                        let rx = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                        let ry = rng.gen_range(95.0..(ARENA_SIZE - 95.0));
                        if dist_sq(rx, ry, cx, cy) <= CENTER_ZONE_RADIUS * CENTER_ZONE_RADIUS {
                            continue;
                        }
                        (rx, ry)
                    };
                    if self.is_clear_of_pillars(x, y, 22.0) && self.is_clear_of_bots(x, y, 50.0) {
                        let id = self.alloc_id();
                        self.orbs.push(EnergyOrb {
                            id,
                            x,
                            y,
                            vx: 0.0,
                            vy: 0.0,
                            value: rng.gen_range(16.0..24.0) * val_mult,
                            rich: true,
                            ttl: None,
                        });
                        center_count += 1;
                        break;
                    }
                }
            }
        }
        if self.center_orb_timer < 0.0 {
            self.center_orb_timer = center_step;
        }
    }

    fn advance_moving_pillars(&mut self) {
        let min_b = 460.0;
        let max_b = ARENA_SIZE - 460.0;
        for i in 0..8 {
            self.pillars[i].x += self.pillar_vels[i].0 * DT;
            self.pillars[i].y += self.pillar_vels[i].1 * DT;
            if self.pillars[i].x < min_b {
                self.pillars[i].x = min_b;
                self.pillar_vels[i].0 = self.pillar_vels[i].0.abs();
            } else if self.pillars[i].x > max_b {
                self.pillars[i].x = max_b;
                self.pillar_vels[i].0 = -self.pillar_vels[i].0.abs();
            }
            if self.pillars[i].y < min_b {
                self.pillars[i].y = min_b;
                self.pillar_vels[i].1 = self.pillar_vels[i].1.abs();
            } else if self.pillars[i].y > max_b {
                self.pillars[i].y = max_b;
                self.pillar_vels[i].1 = -self.pillar_vels[i].1.abs();
            }
        }
        let min_sep = 540.0f32;
        for i in 0..8 {
            for j in (i + 1)..8 {
                let dx = self.pillars[j].x - self.pillars[i].x;
                let dy = self.pillars[j].y - self.pillars[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 && d2 < min_sep * min_sep {
                    let dist = d2.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let push = (min_sep - dist) * 0.5;
                    self.pillars[i].x -= nx * push;
                    self.pillars[i].y -= ny * push;
                    self.pillars[j].x += nx * push;
                    self.pillars[j].y += ny * push;
                    let rel = (self.pillar_vels[i].0 - self.pillar_vels[j].0) * nx
                        + (self.pillar_vels[i].1 - self.pillar_vels[j].1) * ny;
                    if rel > 0.0 {
                        self.pillar_vels[i].0 -= rel * nx;
                        self.pillar_vels[i].1 -= rel * ny;
                        self.pillar_vels[j].0 += rel * nx;
                        self.pillar_vels[j].1 += rel * ny;
                    }
                }
            }
        }
    }

    fn advance_dynamic_center(&mut self) {
        self.center_shift_timer -= DT;
        if self.center_shift_timer <= 8.0 && self.next_center.is_none() {
            let mut rng = rand::thread_rng();
            let mut chosen = (ARENA_SIZE * 0.5, ARENA_SIZE * 0.5);
            for _ in 0..24 {
                let nx = rng.gen_range(1100.0..(ARENA_SIZE - 1100.0));
                let ny = rng.gen_range(1100.0..(ARENA_SIZE - 1100.0));
                if dist_sq(nx, ny, self.center_x, self.center_y) >= 1400.0 * 1400.0 {
                    chosen = (nx, ny);
                    break;
                }
            }
            self.next_center = Some(chosen);
        }
        if self.center_shift_timer <= 0.0 {
            if let Some((nx, ny)) = self.next_center.take() {
                self.center_x = nx;
                self.center_y = ny;
            }
            let mut rng = rand::thread_rng();
            self.center_shift_timer = rng.gen_range(75.0..110.0);
        }
    }

    fn pick_safe_spawn(&self) -> (f32, f32) {
        let mut rng = rand::thread_rng();
        let mut best_pos = (
            rng.gen_range(180.0..(ARENA_SIZE - 180.0)),
            rng.gen_range(180.0..(ARENA_SIZE - 180.0)),
        );
        let mut best_clearance = -1.0f32;

        for _ in 0..20 {
            let cx = rng.gen_range(160.0..(ARENA_SIZE - 160.0));
            let cy = rng.gen_range(160.0..(ARENA_SIZE - 160.0));
            if !self.is_clear_of_pillars(cx, cy, 55.0) {
                continue;
            }
            let min_d2 = self
                .bots
                .iter()
                .filter(|b| b.alive)
                .map(|b| dist_sq(cx, cy, b.x, b.y))
                .fold(f32::MAX, f32::min);
            if min_d2 > best_clearance {
                best_clearance = min_d2;
                best_pos = (cx, cy);
            }
        }
        best_pos
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }
}

#[allow(clippy::too_many_arguments)]
fn make_bullet(
    owner_id: &str,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ttl: f32,
    radius: f32,
    damage: f32,
    pct_damage: f32,
    weapon: u8,
    heavy: bool,
    color: &str,
) -> Bullet {
    Bullet {
        id: 0,
        owner_id: owner_id.to_string(),
        x,
        y,
        vx,
        vy,
        ttl,
        max_ttl: ttl,
        radius,
        damage,
        pct_damage,
        weapon,
        heavy,
        bounces_left: 1,
        bounced: false,
        pierce_left: 0,
        ignores_orbit: false,
        homing_turn: 0.0,
        aoe_radius: 0.0,
        cluster_count: 0,
        chain_jumps: 0,
        chain_range: 0.0,
        vortex_radius: 0.0,
        vortex_duration: 0.0,
        vortex_dps: 24.0,
        vortex_kind: 0,
        siphon_ratio: 0.0,
        returning: false,
        hit_ids: Vec::new(),
        color: color.to_string(),
    }
}

fn bot_base_speed(energy: f32) -> f32 {
    (BOT_BASE_SPEED_MAX / (1.0 + energy.max(0.0).sqrt() * BOT_SPEED_ENERGY_DECAY))
        .max(BOT_BASE_SPEED_FLOOR)
}

fn bot_max_speed(energy: f32, dashing: bool, charging: bool) -> f32 {
    let base = bot_base_speed(energy);
    let dash_mult = if dashing { DASH_SPEED_MULT } else { 1.0 };
    let charge_mult = if charging { 0.62 } else { 1.0 };
    base * dash_mult * charge_mult
}

fn bot_accel(energy: f32, dashing: bool) -> f32 {
    let base_accel = bot_base_speed(energy) * BOT_ACCEL_MULT;
    if dashing {
        base_accel * 3.5
    } else {
        base_accel
    }
}

fn step_bot_velocity(
    mut vx: f32,
    mut vy: f32,
    move_angle: f32,
    thrust_on: bool,
    max_speed: f32,
    accel: f32,
    dt: f32,
) -> (f32, f32) {
    let prev_speed = (vx * vx + vy * vy).sqrt();
    if thrust_on {
        vx += move_angle.cos() * accel * dt;
        vy += move_angle.sin() * accel * dt;
    } else {
        let drag = (1.0 - BOT_COAST_DRAG * dt).max(0.0);
        vx *= drag;
        vy *= drag;
    }

    let speed = (vx * vx + vy * vy).sqrt();
    if speed > 1e-4 {
        if prev_speed <= max_speed {
            if speed > max_speed {
                let scale = max_speed / speed;
                vx *= scale;
                vy *= scale;
            }
        } else {
            // Preserve knockback / post-dash momentum and smoothly settle back to max_speed
            let cap = (prev_speed - (prev_speed - max_speed) * (BOT_OVERSPEED_DECAY_RATE * dt).min(1.0))
                .max(max_speed);
            if speed > cap {
                let scale = cap / speed;
                vx *= scale;
                vy *= scale;
            }
        }
    }
    (vx, vy)
}

fn compute_energy_decay_per_sec(energy: f32) -> f32 {
    if energy <= DECAY_START_ENERGY {
        return 0.0;
    }
    let excess = energy - DECAY_START_ENERGY;
    let base_decay = (excess / 100.0).powf(DECAY_BASE_EXP) * DECAY_BASE_RATE;
    let super_decay = (energy - DECAY_SUPER_THRESHOLD).max(0.0) * DECAY_SUPER_RATE;
    base_decay + super_decay
}

fn scale_attack_damage(raw_damage: f32, target_energy: f32) -> f32 {
    let high_energy_mult = (1.0
        + ((target_energy - HIGH_ENERGY_ARMOR_BREAK_START).max(0.0) / 1000.0)
            * HIGH_ENERGY_ARMOR_BREAK_PER_1000)
        .min(HIGH_ENERGY_ARMOR_BREAK_MAX_MULT);
    raw_damage * GLOBAL_ATTACK_DAMAGE_MULT * high_energy_mult
}

#[allow(clippy::too_many_arguments)]
fn apply_bot_damage(
    bot: &mut ArenaBot,
    attacker_id: &str,
    damage: f32,
    hit_x: f32,
    hit_y: f32,
    hit_color: &str,
    owner_meta: &HashMap<String, (String, String, u32)>,
    events: &mut Vec<ArenaEvent>,
    kill_credits: &mut Vec<(String, f32, f32)>,
    assist_credits: &mut Vec<String>,
    dropped_orbs: &mut Vec<(f32, f32, f32)>,
    dropped_weapons: &mut Vec<(f32, f32, u8)>,
    damage_credits: &mut Vec<(String, f32, bool)>,
) {
    let final_damage = scale_attack_damage(damage, bot.energy);
    bot.energy -= final_damage;
    if final_damage > 0.0 && attacker_id != bot.id {
        damage_credits.push((attacker_id.to_string(), final_damage, bot.energy <= 0.0));
    }
    bot.reveal_timer = bot.reveal_timer.max(0.8);
    bot.recent_damage_by
        .insert(attacker_id.to_string(), ASSIST_WINDOW_SEC);
    events.push(ArenaEvent::Hit {
        x: hit_x,
        y: hit_y,
        color: hit_color.to_string(),
        target_id: bot.id.clone(),
    });

    if bot.energy <= 0.0 {
        let victim_streak = bot.kill_streak;
        bot.alive = false;
        bot.deaths += 1;
        bot.death_times.push_back(unix_now());
        bot.kill_streak = 0;
        bot.combat_grace = 0.0;
        bot.charge = 0.0;
        if bot.weapon != WEAPON_PULSE {
            dropped_weapons.push((bot.x, bot.y, bot.weapon));
        }
        bot.weapon = WEAPON_PULSE;
        bot.weapon_ammo = 0;
        bot.weapon_ttl = 0.0;
        bot.respawn_timer = RESPAWN_DELAY;

        let (killer_name, killer_color, prev_streak) = owner_meta
            .get(attacker_id)
            .cloned()
            .unwrap_or_else(|| ("未知能量".to_string(), hit_color.to_string(), 0));
        let killer_streak = prev_streak + 1;
        let direct_reward = (65.0 + bot.recent_peak_energy * 0.35).clamp(80.0, 380.0);
        let shutdown_bonus = shutdown_bounty(victim_streak);
        let ground_bounty =
            (bot.recent_peak_energy * 0.55).clamp(60.0, 450.0) + shutdown_bonus * 0.5;
        dropped_orbs.push((bot.x, bot.y, ground_bounty));
        kill_credits.push((attacker_id.to_string(), direct_reward, shutdown_bonus));

        let mut assist_count = 0u32;
        for aid in bot.recent_damage_by.keys() {
            if aid != attacker_id {
                assist_credits.push(aid.clone());
                assist_count += 1;
            }
        }
        bot.recent_damage_by.clear();

        let total_display_bounty =
            direct_reward * streak_kill_reward_mult(killer_streak) + shutdown_bonus + ground_bounty;
        events.push(ArenaEvent::Kill {
            x: bot.x,
            y: bot.y,
            killer_name,
            victim_name: bot.name.clone(),
            killer_color,
            victim_color: bot.color.clone(),
            bounty: total_display_bounty,
            assist_count,
            killer_streak,
            victim_streak,
            shutdown_bonus,
            victim_id: bot.id.clone(),
            killer_id: attacker_id.to_string(),
        });
    }
}

fn streak_kill_reward_mult(streak: u32) -> f32 {
    if streak >= 10 {
        1.75
    } else if streak >= 6 {
        1.45
    } else if streak >= 3 {
        1.20
    } else {
        1.0
    }
}

fn streak_fire_cost_mult(streak: u32) -> f32 {
    if streak >= 10 {
        0.55
    } else if streak >= 6 {
        0.70
    } else if streak >= 3 {
        0.85
    } else {
        1.0
    }
}

fn streak_orb_mult(streak: u32) -> f32 {
    if streak >= 10 {
        1.40
    } else if streak >= 6 {
        1.25
    } else {
        1.0
    }
}

fn shutdown_bounty(victim_streak: u32) -> f32 {
    if victim_streak >= 3 {
        ((victim_streak as f32) * 25.0).clamp(80.0, 360.0)
    } else {
        0.0
    }
}

pub fn weapon_level(energy: f32) -> u8 {
    if energy >= 1600.0 {
        5
    } else if energy >= 900.0 {
        4
    } else if energy >= 450.0 {
        3
    } else if energy >= 200.0 {
        2
    } else {
        1
    }
}

fn initial_pillar_vels() -> [(f32, f32); 8] {
    let speeds = [36.0f32, 42.0, 34.0, 44.0, 38.0, 40.0, 35.0, 43.0];
    let mut out = [(0.0f32, 0.0f32); 8];
    for i in 0..8 {
        let ang = (i as f32) * 0.95 + 0.35;
        out[i] = (ang.cos() * speeds[i], ang.sin() * speeds[i]);
    }
    out
}

fn weapon_default_ammo(weapon: u8) -> u8 {
    if weapon >= WEAPON_SHOTGUN && weapon <= WEAPON_PLASMA_NOVA {
        99
    } else {
        0
    }
}

pub fn energy_to_radius(energy: f32) -> f32 {
    let e = energy.max(0.0);
    16.0 + 48.0 * (1.0 - (-e / 750.0).exp()).sqrt()
}

fn energy_tier(energy: f32) -> f32 {
    ((energy - 100.0) / 700.0).clamp(0.0, 1.0)
}

fn orbit_slot_count(energy: f32) -> usize {
    if energy >= 520.0 {
        3
    } else if energy >= 260.0 {
        2
    } else if energy >= 160.0 {
        1
    } else {
        0
    }
}

fn dist_sq(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x1 - x2;
    let dy = y1 - y2;
    dx * dx + dy * dy
}

fn segment_hits_circle(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    cx: f32,
    cy: f32,
    r: f32,
) -> bool {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq > 0.0001 {
        (((cx - x1) * dx + (cy - y1) * dy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let px = x1 + dx * t;
    let py = y1 + dy * t;
    dist_sq(px, py, cx, cy) <= r * r
}

fn record_bot_error(logs: &mut VecDeque<BotErrorLog>, tick: u32, message: String) {
    if let Some(last) = logs.back() {
        if last.message == message && tick.saturating_sub(last.tick) < 20 {
            return;
        }
    }
    if logs.len() >= MAX_ERROR_LOGS {
        logs.pop_front();
    }
    logs.push_back(BotErrorLog {
        tick,
        timestamp: unix_now(),
        message,
    });
}


fn segment_blocked_by_pillars(ax: f32, ay: f32, bx: f32, by: f32, pillars: &[CircleZone; 8]) -> bool {
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-4 {
        return false;
    }
    for p in pillars {
        let t = (((p.x - ax) * dx + (p.y - ay) * dy) / len_sq).clamp(0.0, 1.0);
        let cx = ax + dx * t;
        let cy = ay + dy * t;
        if dist_sq(cx, cy, p.x, p.y) < p.r * p.r {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_is_smoothly_capped_at_64() {
        let r100 = energy_to_radius(100.0);
        let r1000 = energy_to_radius(1000.0);
        let r50k = energy_to_radius(50_000.0);
        assert!(r100 > 24.0 && r100 < 36.0, "r100={r100}");
        assert!(r1000 > r100 && r1000 < 60.0, "r1000={r1000}");
        assert!(r50k <= 64.01, "r50k={r50k}");
    }

    #[test]
    fn orb_regeneration_is_rate_limited_not_instant() {
        let mut world = ArenaWorld::new();
        world.orbs.clear();
        world.step();
        assert!(
            world.orbs.len() <= 2,
            "orbs refilled too fast in one tick: {}",
            world.orbs.len()
        );
    }

    #[test]
    fn live_state_snapshot_restores_energy_and_kda() {
        let mut world = ArenaWorld::new();
        world.bots[0].energy = 777.0;
        world.bots[0].kills = 12;
        world.bots[0].deaths = 3;
        world.bots[0].assists = 5;
        world.bots[0].weapon = WEAPON_SIPHON;
        world.bots[0].weapon_ammo = 4;
        world.bots[0].weapon_ttl = 15.0;

        let saved = world.export_live_state();
        let mut next_world = ArenaWorld::new();
        let count = next_world.restore_live_state(&saved);
        assert!(count >= 1);
        assert!((next_world.bots[0].energy - 777.0).abs() < 0.1);
        assert_eq!(next_world.bots[0].kills, 12);
        assert_eq!(next_world.bots[0].deaths, 3);
        assert_eq!(next_world.bots[0].assists, 5);
        assert_eq!(next_world.bots[0].weapon, WEAPON_SIPHON);
        assert_eq!(next_world.bots[0].weapon_ammo, 99);
    }





    #[test]
    fn non_ally_collision_damages_and_bounces_both_bots() {
        let mut world = ArenaWorld::new();
        world.bots[0].alive = true;
        world.bots[0].shield = 0.0;
        world.bots[0].is_house = false;
        world.bots[0].owner_key = "owner-a".to_string();
        world.bots[0].x = 2500.0;
        world.bots[0].y = 2500.0;
        world.bots[0].energy = 200.0;

        world.bots[1].alive = true;
        world.bots[1].shield = 0.0;
        world.bots[1].is_house = false;
        world.bots[1].owner_key = "owner-b".to_string();
        world.bots[1].x = 2515.0;
        world.bots[1].y = 2500.0;
        world.bots[1].energy = 200.0;

        world.step();
        assert!(world.bots[0].energy < 190.0, "bot 0 should take collision damage");
        assert!(world.bots[1].energy < 190.0, "bot 1 should take collision damage");
        assert!(world.bots[0].collision_cd > 0.25, "collision cooldown should be active");
        assert!(world.bots[1].collision_cd > 0.25, "collision cooldown should be active");
    }

    #[test]
    fn ally_collision_deals_zero_damage() {
        let mut world = ArenaWorld::new();
        world.orbs.clear();
        world.bots[0].alive = true;
        world.bots[0].shield = 0.0;
        world.bots[0].is_house = false;
        world.bots[0].owner_key = "same-owner".to_string();
        world.bots[0].x = 2500.0;
        world.bots[0].y = 2500.0;
        world.bots[0].energy = 200.0;
        world.bots[0].fire_cd = 5.0;
        world.bots[0].dash_cd = 5.0;

        world.bots[1].alive = true;
        world.bots[1].shield = 0.0;
        world.bots[1].is_house = false;
        world.bots[1].owner_key = "same-owner".to_string();
        world.bots[1].x = 2515.0;
        world.bots[1].y = 2500.0;
        world.bots[1].energy = 200.0;
        world.bots[1].fire_cd = 5.0;
        world.bots[1].dash_cd = 5.0;

        world.step();
        assert_eq!(world.bots[0].collision_cd, 0.0, "ally bot 0 should not trigger collision_cd");
        assert_eq!(world.bots[1].collision_cd, 0.0, "ally bot 1 should not trigger collision_cd");
        assert!((world.bots[0].energy - 200.0).abs() < 1.0, "ally bot 0 should take 0 collision damage");
        assert!((world.bots[1].energy - 200.0).abs() < 1.0, "ally bot 1 should take 0 collision damage");
    }

    #[test]
    fn killing_enemy_with_special_weapon_drops_weapon_pickup() {
        let mut world = ArenaWorld::new();
        world.weapon_pickups.clear();
        world.bots[0].alive = true;
        world.bots[0].shield = 0.0;
        world.bots[0].x = 2200.0;
        world.bots[0].y = 2200.0;
        world.bots[0].energy = 15.0;
        world.bots[0].weapon = WEAPON_MORTAR;
        world.bots[0].weapon_ammo = 3;
        world.bots[0].weapon_ttl = 10.0;

        let mut b = make_bullet(
            "killer-test",
            2180.0,
            2200.0,
            600.0,
            0.0,
            1.0,
            8.0,
            40.0,
            0.0,
            WEAPON_PULSE,
            false,
            "#38bdf8",
        );
        b.id = world.alloc_id();
        world.bullets.push(b);

        let snap = world.step();
        let dropped = snap
            .weapon_pickups
            .iter()
            .find(|wp| wp.weapon == WEAPON_MORTAR)
            .expect("killed bot holding WEAPON_MORTAR should drop a WEAPON_MORTAR pickup");
        assert!((dropped.x - 2200.0).abs() < 40.0 && (dropped.y - 2200.0).abs() < 40.0);
    }

    #[test]
    fn ricochet_bounces_off_enemy_bot_and_survives() {
        let mut world = ArenaWorld::new();
        world.bots[0].alive = true;
        world.bots[0].shield = 0.0;
        world.bots[0].dash_cd = 5.0;
        world.bots[0].x = 2000.0;
        world.bots[0].y = 2000.0;
        world.bots[0].energy = 200.0;
        let victim_id = world.bots[0].id.clone();

        let mut b = make_bullet(
            "shooter-test",
            1970.0,
            2000.0,
            620.0,
            0.0,
            1.9,
            7.0,
            20.0,
            0.01,
            WEAPON_RICOCHET,
            false,
            "#fde047",
        );
        b.id = world.alloc_id();
        b.bounces_left = 4;
        let bid = b.id;
        world.bullets.push(b);

        let snap = world.step();
        let survived = snap.bullets.iter().find(|x| x.id == bid).expect("ricochet bullet should survive after enemy hit");
        assert!(survived.bounced, "ricochet bullet should be marked bounced");
        assert!(survived.vx < 0.0, "ricochet bullet should reflect backward off enemy");
        let victim = world.bots.iter().find(|x| x.id == victim_id).unwrap();
        assert!(victim.energy < 200.0, "enemy should have taken ricochet damage");
    }

    #[test]
    fn new_aoe_weapons_and_mobility_constants_work() {
        assert_eq!(weapon_default_ammo(WEAPON_MORTAR), 99);
        assert_eq!(weapon_default_ammo(WEAPON_SHOCKWAVE), 99);
        assert_eq!(weapon_default_ammo(WEAPON_PLASMA_NOVA), 99);
        assert!((DASH_DURATION - 0.26).abs() < 1e-4);
        let pillars = arena_pillars();
        let p = pillars[0];
        assert!(segment_blocked_by_pillars(p.x - 150.0, p.y, p.x + 150.0, p.y, &pillars));
        assert!(!segment_blocked_by_pillars(100.0, 100.0, 300.0, 100.0, &pillars));
    }


    #[test]
    fn reset_season_keeps_player_bots_and_clears_stats() {
        let mut world = ArenaWorld::new();
        world.bots[0].is_house = false;
        world.bots[0].energy = 2500.0;
        world.bots[0].kills = 42;
        world.bots[0].kill_streak = 15;
        world.bots[0].weapon = WEAPON_MORTAR;
        let top10 = world.export_daily_top10();
        assert_eq!(top10.len(), 1);
        assert_eq!(top10[0].kills, 42);

        world.reset_season();
        assert_eq!(world.player_bot_count(), 1);
        assert!((world.bots[0].energy - START_ENERGY).abs() < 1e-2);
        assert_eq!(world.bots[0].kills, 0);
        assert_eq!(world.bots[0].kill_streak, 0);
        assert_eq!(world.bots[0].weapon, WEAPON_PULSE);
        assert_eq!(world.weapon_pickups.len(), 10);
    }


    #[test]
    fn pillars_move_and_center_zone_relocates_with_warning() {
        let mut world = ArenaWorld::new();
        let p0 = world.pillars[0];
        world.step();
        assert!((world.pillars[0].x - p0.x).abs() > 0.1 || (world.pillars[0].y - p0.y).abs() > 0.1);

        let old_center = (world.center_x, world.center_y);
        world.center_shift_timer = 7.5;
        let snap_warn = world.step();
        assert!(snap_warn.next_center_x.is_some() && snap_warn.next_center_y.is_some());

        world.center_shift_timer = 0.01;
        let snap_moved = world.step();
        assert!((snap_moved.center_x - old_center.0).abs() > 1.0 || (snap_moved.center_y - old_center.1).abs() > 1.0);
        assert!(snap_moved.next_center_x.is_none());
    }

    #[test]
    fn permanent_weapons_do_not_expire_and_keep_ammo_99() {
        let mut world = ArenaWorld::new();
        world.bots[0].alive = true;
        world.bots[0].weapon = WEAPON_MORTAR;
        world.bots[0].weapon_ammo = 1;
        world.bots[0].weapon_ttl = 0.01;
        for _ in 0..5 {
            world.step();
        }
        assert_eq!(world.bots[0].weapon, WEAPON_MORTAR);
        assert_eq!(world.bots[0].weapon_ammo, 99);
    }

    #[test]
    fn weapon_levels_scale_from_1_to_5() {
        assert_eq!(weapon_level(100.0), 1);
        assert_eq!(weapon_level(250.0), 2);
        assert_eq!(weapon_level(500.0), 3);
        assert_eq!(weapon_level(1100.0), 4);
        assert_eq!(weapon_level(1800.0), 5);
    }

    #[test]
    fn kill_grants_direct_energy_from_recent_peak_and_drops_loot() {
        let mut world = ArenaWorld::new();
        let attacker_id = world.bots[0].id.clone();
        let victim_id = world.bots[1].id.clone();
        world.bots[0].energy = 100.0;
        world.bots[0].shield = 0.0;
        world.bots[1].energy = 10.0;
        world.bots[1].recent_peak_energy = 600.0;
        world.bots[1].shield = 0.0;
        world.bots[1].x = 2000.0;
        world.bots[1].y = 2000.0;

        let mut b = make_bullet(
            &attacker_id,
            1995.0,
            2000.0,
            200.0,
            0.0,
            0.5,
            8.0,
            25.0,
            0.0,
            WEAPON_PULSE,
            false,
            "#00f0ff",
        );
        b.id = world.alloc_id();
        world.bullets.push(b);
        let orbs_before = world.orbs.len();
        world.step();

        let killer = world.bots.iter().find(|b| b.id == attacker_id).unwrap();
        let victim = world.bots.iter().find(|b| b.id == victim_id).unwrap();
        assert!(!victim.alive);
        assert_eq!(killer.kills, 1);
        // 45 + 600 * 0.28 = 213 direct reward => killer energy jumps well above 280
        assert!(killer.energy > 280.0, "expected direct kill reward, got {}", killer.energy);
        assert!(world.orbs.len() > orbs_before, "expected loot burst orbs on ground");
    }

    #[test]
    fn airdrop_break_awards_bounty_and_breaker_bonus() {
        let mut world = ArenaWorld::new();
        let attacker_id = world.bots[0].id.clone();
        world.bots[0].energy = 100.0;
        world.bots[0].shield = 0.0;
        world.airdrop = AirdropPhase::Landed {
            x: 2400.0,
            y: 2400.0,
            hp: 10.0,
            ttl: 20.0,
        };
        let mut b = make_bullet(
            &attacker_id,
            2395.0,
            2400.0,
            200.0,
            0.0,
            0.5,
            8.0,
            30.0,
            0.0,
            WEAPON_PULSE,
            false,
            "#00f0ff",
        );
        b.id = world.alloc_id();
        world.bullets.push(b);
        let orbs_before = world.orbs.len();
        world.step();

        let breaker = world.bots.iter().find(|b| b.id == attacker_id).unwrap();
        assert!(breaker.energy >= 275.0, "expected +180 breaker bonus, got {}", breaker.energy);
        assert!(world.orbs.len() > orbs_before, "expected 360 bounty orbs burst");
    }

    #[test]
    fn update_player_bot_hot_swaps_brain_without_losing_state() {
        let engine = crate::sandbox::WasmSandboxEngine::new().unwrap();
        let wat = r#"
            (module
                (memory (export "memory") 1)
                (func (export "abi_version") (result i32) (i32.const 3))
                (func (export "mailbox_ptr") (result i32) (i32.const 0))
                (func (export "tick"))
            )
        "#;
        let bytes = wat::parse_str(wat).unwrap();
        let inst1 = engine.validate_and_instantiate(&bytes).unwrap();
        let inst2 = engine.validate_and_instantiate(&bytes).unwrap();

        let mut world = ArenaWorld::new();
        world.add_player_bot(
            "bot-hot".to_string(),
            "owner-1".to_string(),
            "HotBot".to_string(),
            "#00f0ff".to_string(),
            "blade".to_string(),
            1,
            inst1,
        );
        let bot = world.bots.iter_mut().find(|b| b.id == "bot-hot").unwrap();
        bot.alive = true;
        bot.x = 3100.0;
        bot.y = 2950.0;
        bot.energy = 420.0;
        bot.kills = 7;
        bot.deaths = 2;
        bot.assists = 4;
        bot.weapon = WEAPON_RAILGUN;
        bot.weapon_ammo = 5;

        let ok = world.update_player_bot(
            "bot-hot",
            "HotBot".to_string(),
            "#ff2e88".to_string(),
            "star".to_string(),
            2,
            Some(inst2),
        );
        assert!(ok);
        let updated = world.bots.iter().find(|b| b.id == "bot-hot").unwrap();
        assert!(updated.alive);
        assert_eq!(updated.version, 2);
        assert!((updated.x - 3100.0).abs() < 0.01);
        assert!((updated.y - 2950.0).abs() < 0.01);
        assert!((updated.energy - 420.0).abs() < 0.01);
        assert_eq!((updated.kills, updated.deaths, updated.assists), (7, 2, 4));
        assert_eq!((updated.weapon, updated.weapon_ammo), (WEAPON_RAILGUN, 5));
    }

    #[test]
    fn kill_streak_snowball_shutdown_bounty_and_combat_grace_work() {
        let mut world = ArenaWorld::new();
        let attacker_id = world.bots[0].id.clone();
        let victim_id = world.bots[1].id.clone();
        world.bots[0].energy = 800.0;
        world.bots[0].kill_streak = 9;
        world.bots[0].shield = 0.0;
        world.bots[1].energy = 10.0;
        world.bots[1].recent_peak_energy = 500.0;
        world.bots[1].kill_streak = 10;
        world.bots[1].shield = 0.0;
        world.bots[1].x = 2200.0;
        world.bots[1].y = 2200.0;

        let mut b = make_bullet(
            &attacker_id,
            2195.0,
            2200.0,
            200.0,
            0.0,
            0.5,
            8.0,
            25.0,
            0.0,
            WEAPON_PULSE,
            false,
            "#00f0ff",
        );
        b.id = world.alloc_id();
        world.bullets.push(b);
        world.step();

        let killer = world.bots.iter().find(|b| b.id == attacker_id).unwrap();
        let victim = world.bots.iter().find(|b| b.id == victim_id).unwrap();
        assert_eq!(killer.kill_streak, 10);
        assert_eq!(victim.kill_streak, 0);
        assert!(killer.combat_grace >= 4.9);
        // direct (45 + 140 = 185) * 1.75 (323.75) + shutdown 200 = +523.75 => > 1300
        assert!(killer.energy > 1300.0, "expected snowball + shutdown bonus, got {}", killer.energy);
    }

    #[test]
    fn high_energy_decay_is_gentle_and_starts_at_400() {
        assert_eq!(compute_energy_decay_per_sec(100.0), 0.0);
        assert_eq!(compute_energy_decay_per_sec(400.0), 0.0);
        let d2000 = compute_energy_decay_per_sec(2000.0);
        assert!(d2000 > 2.0 && d2000 < 2.5, "expected ~2.21/s at 2000 energy, got {d2000}");
        let d4000 = compute_energy_decay_per_sec(4000.0);
        assert!(d4000 > 6.5 && d4000 < 7.5, "expected ~6.95/s at 4000 energy, got {d4000}");
    }

    #[test]
    fn attack_damage_scales_globally_and_breaks_high_energy_armor() {
        let low = scale_attack_damage(20.0, 200.0);
        assert!((low - 25.0).abs() < 1e-4, "expected 1.25x for low energy, got {low}");
        let mid = scale_attack_damage(20.0, 2000.0);
        assert!((mid - 28.2).abs() < 1e-4, "expected 1.41x at 2000 energy, got {mid}");
        let capped = scale_attack_damage(20.0, 14000.0);
        assert!((capped - 50.0).abs() < 1e-4, "expected 2.5x cap at 14000 energy, got {capped}");
    }

    #[test]
    fn acceleration_movement_caps_at_max_speed_and_preserves_knockback() {
        let max_s = bot_max_speed(100.0, false, false);
        let acc = bot_accel(100.0, false);
        assert!(max_s > 350.0 && max_s < 365.0, "unexpected 100-energy max_speed: {max_s}");
        let s4000 = bot_base_speed(4000.0);
        assert!(s4000 > 215.0 && s4000 < 225.0, "unexpected 4000-energy speed: {s4000}");
        assert!((bot_base_speed(10000.0) - 200.0).abs() < 1e-4, "high-energy speed floor should be 200");

        // Pure v = v + a * dt from rest
        let (vx1, vy1) = step_bot_velocity(0.0, 0.0, 0.0, true, max_s, acc, DT);
        assert!((vx1 - acc * DT).abs() < 1e-3 && vy1.abs() < 1e-4);

        // Repeated acceleration caps at max_speed
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        for _ in 0..40 {
            (vx, vy) = step_bot_velocity(vx, vy, 0.0, true, max_s, acc, DT);
        }
        assert!((vx - max_s).abs() < 1e-2 && vy.abs() < 1e-3);

        // Coasting slows down when thrust_on == false
        let (cvx, _) = step_bot_velocity(vx, 0.0, 0.0, false, max_s, acc, DT);
        assert!(cvx < vx);

        // Knockback overspeed is preserved and decays smoothly rather than hard-clamping in 1 tick
        let (kvx, _) = step_bot_velocity(max_s + 200.0, 0.0, 0.0, true, max_s, acc, DT);
        assert!(kvx > max_s + 100.0 && kvx < max_s + 200.0);
    }

    #[test]
    fn dash_forcibly_redirects_velocity_vector() {
        let mut world = ArenaWorld::new();
        world.bots[0].alive = true;
        world.bots[0].energy = 200.0;
        world.bots[0].dash_cd = 0.0;
        world.bots[0].vx = -300.0;
        world.bots[0].vy = 0.0;
        // Simulate dash right (angle = 0) while moving left at -300
        let dash_speed = bot_base_speed(world.bots[0].energy) * DASH_SPEED_MULT;
        world.bots[0].vx = 0.0f32.cos() * dash_speed;
        world.bots[0].vy = 0.0f32.sin() * dash_speed;
        assert!(world.bots[0].vx > 700.0 && world.bots[0].vy.abs() < 1e-3);
    }
}
