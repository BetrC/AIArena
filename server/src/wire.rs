use std::collections::{HashMap, HashSet};
use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::Serialize;

use crate::protocol::{ArenaEvent, CircleZone, WorldSnapshot};

#[inline]
fn r0(v: f32) -> i32 {
    v.round() as i32
}

#[inline]
fn r1(v: f32) -> f32 {
    (v * 10.0).round() * 0.1
}

#[inline]
fn r2(v: f32) -> f32 {
    (v * 100.0).round() * 0.01
}

#[derive(Clone, PartialEq, Eq)]
struct BotMetaKey {
    numeric_id: u32,
    name: String,
    color: String,
    shape: String,
    is_house: bool,
    version: u32,
}

#[derive(Serialize)]
struct WireBotMeta<'a>(u32, &'a str, &'a str, &'a str, u8, u32);

#[derive(Serialize)]
struct WireBot<'a>(
    &'a str, // 0: id
    f32,     // 1: x
    f32,     // 2: y
    i32,     // 3: vx
    i32,     // 4: vy
    f32,     // 5: aim
    f32,     // 6: energy
    f32,     // 7: r
    f32,     // 8: shield
    f32,     // 9: dash_cd
    f32,     // 10: dash_max
    u8,      // 11: flags
    f32,     // 12: charge
    f32,     // 13: orbit_angle
    u8,      // 14: orbit_mask
    u8,      // 15: orbit_slots
    u8,      // 16: weapon
    u8,      // 17: weapon_lv
    u8,      // 18: ammo
    u32,     // 19: kills
    u32,     // 20: deaths
    u32,     // 21: assists
    u32,     // 22: streak
    i32,     // 23: avg_us
    i32,     // 24: alive_sec
);

#[derive(Serialize)]
struct WireBullet<'a>(
    u64,     // 0: id
    &'a str, // 1: owner_id
    f32,     // 2: x
    f32,     // 3: y
    i32,     // 4: vx
    i32,     // 5: vy
    &'a str, // 6: color
    f32,     // 7: r
    u8,      // 8: weapon
    u8,      // 9: flags (1=heavy, 2=bounced)
);

#[derive(Serialize)]
struct WireOrb(u64, i32, i32, f32, u8);

#[derive(Serialize)]
struct WireAirdrop(u32, f32, f32, f32, f32, f32, f32);

#[derive(Serialize)]
struct WireWeaponPickup(u64, f32, f32, u8, f32);

#[derive(Serialize)]
struct WireVortex<'a>(u64, &'a str, f32, f32, f32, f32);

#[derive(Serialize)]
struct WireLeaderboard<'a>(
    &'a str, // 0: id
    &'a str, // 1: name
    &'a str, // 2: color
    &'a str, // 3: shape
    f32,     // 4: energy
    u32,     // 5: kills
    u32,     // 6: deaths
    u32,     // 7: assists
    u32,     // 8: streak
    i32,     // 9: avg_us
    i32,     // 10: alive_sec
    u8,      // 11: is_house
    u32,     // 12: version
);

#[derive(Serialize)]
struct WireFrame<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    f: Option<u8>,
    t: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    bid: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    r#as: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cr: Option<f32>,
    pc: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pl: Option<&'a [CircleZone]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nb: Option<&'a [CircleZone]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ad: Option<WireAirdrop>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    wp: Vec<WireWeaponPickup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    vx: Vec<WireVortex<'a>>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    bm: HashMap<&'a str, WireBotMeta<'a>>,
    b: Vec<WireBot<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bu: Vec<WireBullet<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    oa: Vec<WireOrb>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    or: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ev: &'a Vec<ArenaEvent>,
    lb: Vec<WireLeaderboard<'a>>,
}

pub struct WireEncoder {
    prev_orbs: HashMap<u64, (i32, i32, i32, u8)>,
    prev_bot_meta: HashMap<String, BotMetaKey>,
}

impl WireEncoder {
    pub fn new() -> Self {
        Self {
            prev_orbs: HashMap::new(),
            prev_bot_meta: HashMap::new(),
        }
    }

    pub fn encode_delta(&mut self, snap: &WorldSnapshot) -> Option<Vec<u8>> {
        let mut bm = HashMap::new();
        for bot in &snap.bots {
            let meta = BotMetaKey {
                numeric_id: bot.numeric_id,
                name: bot.name.clone(),
                color: bot.color.clone(),
                shape: bot.shape.clone(),
                is_house: bot.is_house,
                version: bot.version,
            };
            let changed = self
                .prev_bot_meta
                .get(&bot.id)
                .map(|prev| prev != &meta)
                .unwrap_or(true);
            if changed {
                self.prev_bot_meta.insert(bot.id.clone(), meta);
                bm.insert(
                    bot.id.as_str(),
                    WireBotMeta(
                        bot.numeric_id,
                        &bot.name,
                        &bot.color,
                        &bot.shape,
                        u8::from(bot.is_house),
                        bot.version,
                    ),
                );
            }
        }

        let mut curr_orb_ids = HashSet::with_capacity(snap.orbs.len());
        let mut oa = Vec::new();
        for o in &snap.orbs {
            curr_orb_ids.insert(o.id);
            let q = (r0(o.x), r0(o.y), (o.v * 10.0).round() as i32, u8::from(o.rich));
            let changed = self.prev_orbs.get(&o.id).map(|p| *p != q).unwrap_or(true);
            if changed {
                self.prev_orbs.insert(o.id, q);
                oa.push(WireOrb(o.id, q.0, q.1, r1(o.v), q.3));
            }
        }
        let mut or = Vec::new();
        self.prev_orbs.retain(|id, _| {
            if curr_orb_ids.contains(id) {
                true
            } else {
                or.push(*id);
                false
            }
        });

        let frame = build_frame(snap, false, bm, oa, or);
        compress_json(&frame)
    }

    pub fn encode_full(snap: &WorldSnapshot) -> Option<Vec<u8>> {
        let mut bm = HashMap::with_capacity(snap.bots.len());
        for bot in &snap.bots {
            bm.insert(
                bot.id.as_str(),
                WireBotMeta(
                    bot.numeric_id,
                    &bot.name,
                    &bot.color,
                    &bot.shape,
                    u8::from(bot.is_house),
                    bot.version,
                ),
            );
        }
        let oa = snap
            .orbs
            .iter()
            .map(|o| WireOrb(o.id, r0(o.x), r0(o.y), r1(o.v), u8::from(o.rich)))
            .collect();
        let frame = build_frame(snap, true, bm, oa, Vec::new());
        compress_json(&frame)
    }
}

fn build_frame<'a>(
    snap: &'a WorldSnapshot,
    full: bool,
    bm: HashMap<&'a str, WireBotMeta<'a>>,
    oa: Vec<WireOrb>,
    or: Vec<u64>,
) -> WireFrame<'a> {
    let b = snap
        .bots
        .iter()
        .map(|bot| {
            let flags = u8::from(bot.dashing)
                | (u8::from(bot.decaying) << 1)
                | (u8::from(bot.stealthed) << 2)
                | (u8::from(bot.twin_cannon) << 3)
                | (u8::from(bot.is_leader) << 4);
            WireBot(
                &bot.id,
                r1(bot.x),
                r1(bot.y),
                r0(bot.vx),
                r0(bot.vy),
                r2(bot.aim),
                r1(bot.energy),
                r1(bot.r),
                r1(bot.shield),
                r1(bot.dash_cd),
                r1(bot.dash_max),
                flags,
                r2(bot.charge),
                r2(bot.orbit_angle),
                bot.orbit_mask,
                bot.orbit_slots,
                bot.weapon,
                bot.weapon_lv,
                bot.ammo,
                bot.kills,
                bot.deaths,
                bot.assists,
                bot.streak,
                r0(bot.avg_us),
                r0(bot.alive_sec),
            )
        })
        .collect();

    let bu = snap
        .bullets
        .iter()
        .map(|b| {
            let flags = u8::from(b.heavy) | (u8::from(b.bounced) << 1);
            WireBullet(
                b.id,
                &b.owner_id,
                r1(b.x),
                r1(b.y),
                r0(b.vx),
                r0(b.vy),
                &b.color,
                r1(b.r),
                b.weapon,
                flags,
            )
        })
        .collect();

    let ad = snap
        .airdrop
        .as_ref()
        .map(|a| WireAirdrop(a.state, r1(a.x), r1(a.y), r1(a.timer), r1(a.hp), r1(a.max_hp), r1(a.r)));

    let wp = snap
        .weapon_pickups
        .iter()
        .map(|w| WireWeaponPickup(w.id, r1(w.x), r1(w.y), w.weapon, r1(w.ttl)))
        .collect();

    let vx = snap
        .vortices
        .iter()
        .map(|v| WireVortex(v.id, &v.owner_id, r1(v.x), r1(v.y), r1(v.r), r1(v.ttl)))
        .collect();

    let lb = snap
        .leaderboard
        .iter()
        .map(|l| {
            WireLeaderboard(
                &l.id,
                &l.name,
                &l.color,
                &l.shape,
                r1(l.energy),
                l.kills,
                l.deaths,
                l.assists,
                l.streak,
                r0(l.avg_us),
                r0(l.alive_sec),
                u8::from(l.is_house),
                l.version,
            )
        })
        .collect();

    WireFrame {
        f: if full { Some(1) } else { None },
        t: snap.t,
        bid: if full { Some(snap.build_id) } else { None },
        r#as: if full { Some(snap.arena_size) } else { None },
        cr: if full { Some(snap.center_radius) } else { None },
        pc: snap.player_count,
        pl: if full { Some(&snap.pillars) } else { None },
        nb: if full { Some(&snap.nebulae) } else { None },
        ad,
        wp,
        vx,
        bm,
        b,
        bu,
        oa,
        or,
        ev: &snap.events,
        lb,
    }
}

fn compress_json<T: Serialize>(value: &T) -> Option<Vec<u8>> {
    let raw = serde_json::to_vec(value).ok()?;
    let mut enc = DeflateEncoder::new(Vec::with_capacity(raw.len() / 3), Compression::fast());
    enc.write_all(&raw).ok()?;
    enc.finish().ok()
}
