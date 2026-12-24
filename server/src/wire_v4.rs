use std::collections::{HashMap, HashSet};
use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::protocol::{ALLOWED_SHAPES, ArenaEvent, WorldSnapshot};

pub const WIRE_V4_MAGIC: u8 = 0xA4;

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            min_x: 1800.0,
            min_y: 1800.0,
            max_x: 4600.0,
            max_y: 4600.0,
        }
    }
}

impl Viewport {
    #[inline]
    pub fn contains(&self, x: f32, y: f32, pad: f32) -> bool {
        x >= self.min_x - pad
            && x <= self.max_x + pad
            && y >= self.min_y - pad
            && y <= self.max_y + pad
    }
}

#[derive(Clone, PartialEq, Eq)]
struct BotMetaSig {
    numeric_id: u32,
    name: String,
    color: String,
    shape: String,
    is_house: bool,
    version: u32,
}

#[derive(Clone, Copy)]
struct SentBotCold {
    in_view: bool,
    energy10: u32,
    r4: u8,
    bflags: u8,
    shield10: u8,
    dash_cd10: u8,
    charge100: u8,
    weapon: u8,
    weapon_lv: u8,
    ammo: u8,
    orbit_mask: u8,
    orbit_slots: u8,
    kills: u16,
    deaths: u16,
    assists: u16,
    kills_1h: u16,
    deaths_1h: u16,
    assists_1h: u16,
    damage_1h: u32,
    streak: u16,
    avg_us: u16,
    alive_sec: u32,
    xg: u8,
    yg: u8,
    is_leader: bool,
}

#[derive(Clone, Copy)]
struct SentBullet {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    bounced: bool,
    last_tick: u32,
}

pub struct ClientWireV4 {
    pub viewport: Viewport,
    next_sid: u16,
    id_to_sid: HashMap<String, u16>,
    sid_color: HashMap<u16, (u8, u8, u8)>,
    sent_meta: HashMap<u16, BotMetaSig>,
    sent_bots: HashMap<u16, SentBotCold>,
    sent_bullets: HashMap<u64, SentBullet>,
    sent_orbs: HashSet<u64>,
    sent_keyframe: bool,
    frame_seq: u32,
}

impl ClientWireV4 {
    pub fn new() -> Self {
        Self {
            viewport: Viewport::default(),
            next_sid: 1,
            id_to_sid: HashMap::new(),
            sid_color: HashMap::new(),
            sent_meta: HashMap::new(),
            sent_bots: HashMap::new(),
            sent_bullets: HashMap::new(),
            sent_orbs: HashSet::new(),
            sent_keyframe: false,
            frame_seq: 0,
        }
    }

    pub fn reset_for_keyframe(&mut self) {
        self.sent_orbs.clear();
        self.sent_bullets.clear();
        self.sent_bots.clear();
        self.sent_meta.clear();
        self.sent_keyframe = false;
    }

    fn sid_for(&mut self, id: &str) -> u16 {
        if let Some(&sid) = self.id_to_sid.get(id) {
            return sid;
        }
        let sid = self.next_sid;
        self.next_sid = self.next_sid.wrapping_add(1).max(1);
        self.id_to_sid.insert(id.to_string(), sid);
        sid
    }

    pub fn encode(&mut self, snap: &WorldSnapshot, viewer_count: u16) -> Option<Vec<u8>> {
        let is_keyframe = !self.sent_keyframe;
        self.sent_keyframe = true;
        let do_minimap_sync = is_keyframe || (self.frame_seq % 5 == 0);
        let do_off_stats_sync = is_keyframe || (self.frame_seq % 10 == 0);
        self.frame_seq = self.frame_seq.wrapping_add(1);

        let vp = self.viewport;

        let mut new_meta = Vec::new();
        let mut bot_sids = Vec::with_capacity(snap.bots.len());
        let mut live_sids = HashSet::with_capacity(snap.bots.len());
        for (idx, bot) in snap.bots.iter().enumerate() {
            let sid = self.sid_for(&bot.id);
            bot_sids.push(sid);
            live_sids.insert(sid);
            let rgb = parse_rgb(&bot.color);
            self.sid_color.insert(sid, rgb);
            let sig = BotMetaSig {
                numeric_id: bot.numeric_id,
                name: bot.name.clone(),
                color: bot.color.clone(),
                shape: bot.shape.clone(),
                is_house: bot.is_house,
                version: bot.version,
            };
            let changed = self.sent_meta.get(&sid).map(|p| p != &sig).unwrap_or(true);
            if changed {
                self.sent_meta.insert(sid, sig);
                new_meta.push((idx, sid, rgb));
            }
        }

        let mut removed_bots = Vec::new();
        self.sent_bots.retain(|sid, _| {
            if live_sids.contains(sid) {
                true
            } else {
                removed_bots.push(*sid);
                false
            }
        });

        let mut in_view_bots = Vec::new();
        let mut off_minimap_delta = Vec::new();
        let mut off_stats_delta = Vec::new();

        for (idx, bot) in snap.bots.iter().enumerate() {
            let sid = bot_sids[idx];
            let energy10 = (bot.energy.max(0.0) * 10.0).round() as u32;
            let r4 = (bot.r.max(0.0) * 4.0).round().min(255.0) as u8;
            let bflags = u8::from(bot.dashing)
                | (u8::from(bot.decaying) << 1)
                | (u8::from(bot.stealthed) << 2)
                | (u8::from(bot.twin_cannon) << 3)
                | (u8::from(bot.is_leader) << 4);
            let shield10 = (bot.shield.max(0.0) * 10.0).round().min(255.0) as u8;
            let dash_cd10 = (bot.dash_cd.max(0.0) * 10.0).round().min(255.0) as u8;
            let charge100 = (bot.charge.clamp(0.0, 2.55) * 100.0).round() as u8;
            let kills = bot.kills.min(65535) as u16;
            let deaths = bot.deaths.min(65535) as u16;
            let assists = bot.assists.min(65535) as u16;
            let kills_1h = bot.kills_1h.min(65535) as u16;
            let deaths_1h = bot.deaths_1h.min(65535) as u16;
            let assists_1h = bot.assists_1h.min(65535) as u16;
            let damage_1h = bot.damage_1h;
            let streak = bot.streak.min(65535) as u16;
            let avg_us = bot.avg_us.max(0.0).round().min(65535.0) as u16;
            let alive_sec = bot.alive_sec.max(0.0).round() as u32;
            let xg = (bot.x / 25.1).round().clamp(0.0, 255.0) as u8;
            let yg = (bot.y / 25.1).round().clamp(0.0, 255.0) as u8;

            let in_view = vp.contains(bot.x, bot.y, 60.0);
            let prev = self.sent_bots.get(&sid).copied();

            let next_cold = SentBotCold {
                in_view,
                energy10,
                r4,
                bflags,
                shield10,
                dash_cd10,
                charge100,
                weapon: bot.weapon,
                weapon_lv: bot.weapon_lv,
                ammo: bot.ammo,
                orbit_mask: bot.orbit_mask,
                orbit_slots: bot.orbit_slots,
                kills,
                deaths,
                assists,
                kills_1h,
                deaths_1h,
                assists_1h,
                damage_1h,
                streak,
                avg_us,
                alive_sec,
                xg,
                yg,
                is_leader: bot.is_leader,
            };

            if in_view {
                let mut mask: u8 = 0;
                match prev {
                    None => mask = 0x3F,
                    Some(p) if !p.in_view => mask = 0x3F,
                    Some(p) => {
                        if p.energy10 != energy10 || p.r4 != r4 {
                            mask |= 1 << 0;
                        }
                        if p.bflags != bflags {
                            mask |= 1 << 1;
                        }
                        if p.shield10 != shield10 || p.dash_cd10 != dash_cd10 || p.charge100 != charge100 {
                            mask |= 1 << 2;
                        }
                        if p.weapon != bot.weapon || p.weapon_lv != bot.weapon_lv || p.ammo != bot.ammo {
                            mask |= 1 << 3;
                        }
                        if p.orbit_mask != bot.orbit_mask || p.orbit_slots != bot.orbit_slots {
                            mask |= 1 << 4;
                        }
                        if p.kills != kills
                            || p.deaths != deaths
                            || p.assists != assists
                            || p.kills_1h != kills_1h
                            || p.deaths_1h != deaths_1h
                            || p.assists_1h != assists_1h
                            || p.damage_1h.abs_diff(damage_1h) >= 20
                            || p.streak != streak
                            || (p.avg_us as i32 - avg_us as i32).abs() > 15
                            || (do_off_stats_sync && p.alive_sec != alive_sec)
                        {
                            mask |= 1 << 5;
                        }
                    }
                }
                self.sent_bots.insert(sid, next_cold);
                in_view_bots.push((bot, sid, mask, next_cold));
            } else {
                let mut updated = prev.unwrap_or(next_cold);
                updated.in_view = false;
                let need_mm = prev.is_none()
                    || (do_minimap_sync
                        && (updated.xg != xg || updated.yg != yg || updated.is_leader != bot.is_leader));
                if need_mm {
                    updated.xg = xg;
                    updated.yg = yg;
                    updated.is_leader = bot.is_leader;
                    off_minimap_delta.push((sid, xg, yg, bot.is_leader));
                }
                let need_stats = prev.is_none()
                    || (do_off_stats_sync
                        && (updated.energy10 != energy10
                            || updated.kills != kills
                            || updated.deaths != deaths
                            || updated.assists != assists
                            || updated.kills_1h != kills_1h
                            || updated.deaths_1h != deaths_1h
                            || updated.assists_1h != assists_1h
                            || updated.damage_1h.abs_diff(damage_1h) >= 25
                            || updated.streak != streak));
                if need_stats {
                    updated.energy10 = energy10;
                    updated.r4 = r4;
                    updated.kills = kills;
                    updated.deaths = deaths;
                    updated.assists = assists;
                    updated.kills_1h = kills_1h;
                    updated.deaths_1h = deaths_1h;
                    updated.assists_1h = assists_1h;
                    updated.damage_1h = damage_1h;
                    updated.streak = streak;
                    updated.avg_us = avg_us;
                    updated.alive_sec = alive_sec;
                    off_stats_delta.push((sid, next_cold));
                }
                self.sent_bots.insert(sid, updated);
            }
        }

        let mut live_bullet_ids = HashSet::with_capacity(snap.bullets.len());
        let mut bullet_spawns = Vec::new();
        let mut bullet_updates = Vec::new();
        let mut bullet_pos: HashMap<u64, (f32, f32)> = HashMap::with_capacity(snap.bullets.len());

        for b in &snap.bullets {
            live_bullet_ids.insert(b.id);
            bullet_pos.insert(b.id, (b.x, b.y));
            if !vp.contains(b.x, b.y, 60.0) {
                continue;
            }
            if let Some(sb) = self.sent_bullets.get_mut(&b.id) {
                let elapsed_ticks = snap.t.wrapping_sub(sb.last_tick) as f32;
                let dt = (elapsed_ticks / 20.0).min(0.5);
                let pred_x = sb.x + sb.vx * dt;
                let pred_y = sb.y + sb.vy * dt;
                let dvx = (b.vx - sb.vx).abs();
                let dvy = (b.vy - sb.vy).abs();
                let err_sq = (b.x - pred_x).powi(2) + (b.y - pred_y).powi(2);
                if dvx > 6.0 || dvy > 6.0 || err_sq > 196.0 || b.bounced != sb.bounced {
                    sb.x = b.x;
                    sb.y = b.y;
                    sb.vx = b.vx;
                    sb.vy = b.vy;
                    sb.bounced = b.bounced;
                    sb.last_tick = snap.t;
                    bullet_updates.push(b);
                }
            } else {
                let owner_sid = self.id_to_sid.get(&b.owner_id).copied().unwrap_or(0);
                self.sent_bullets.insert(
                    b.id,
                    SentBullet {
                        x: b.x,
                        y: b.y,
                        vx: b.vx,
                        vy: b.vy,
                        bounced: b.bounced,
                        last_tick: snap.t,
                            },
                );
                bullet_spawns.push((b, owner_sid));
            }
        }
        let mut bullet_despawns = Vec::new();
        self.sent_bullets.retain(|id, _| {
            if !live_bullet_ids.contains(id) {
                bullet_despawns.push(*id);
                return false;
            }
            if let Some(&(bx, by)) = bullet_pos.get(id) {
                if !vp.contains(bx, by, 220.0) {
                    bullet_despawns.push(*id);
                    return false;
                }
            }
            true
        });

        let mut live_orb_ids = HashSet::with_capacity(snap.orbs.len());
        let mut oa = Vec::new();
        let mut orb_pos: HashMap<u64, (f32, f32)> = HashMap::with_capacity(snap.orbs.len());
        for o in &snap.orbs {
            live_orb_ids.insert(o.id);
            orb_pos.insert(o.id, (o.x, o.y));
            if vp.contains(o.x, o.y, 30.0) && !self.sent_orbs.contains(&o.id) {
                self.sent_orbs.insert(o.id);
                oa.push(o);
            }
        }
        let mut or = Vec::new();
        self.sent_orbs.retain(|id| {
            if !live_orb_ids.contains(id) {
                or.push(*id);
                return false;
            }
            if let Some(&(ox, oy)) = orb_pos.get(id) {
                if !vp.contains(ox, oy, 220.0) {
                    or.push(*id);
                    return false;
                }
            }
            true
        });

        let filtered_events: Vec<&ArenaEvent> = snap
            .events
            .iter()
            .filter(|ev| match ev {
                ArenaEvent::Kill { .. }
                | ArenaEvent::AirdropBroken { .. }
                | ArenaEvent::AirdropLanded { .. }
                | ArenaEvent::Spawn { .. } => true,
                ArenaEvent::Pickup { .. } | ArenaEvent::Hit { .. } => false,
                ArenaEvent::Fire { x, y, .. }
                | ArenaEvent::WeaponPickup { x, y, .. }
                | ArenaEvent::Explosion { x, y, .. }
                | ArenaEvent::EmpWave { x, y, .. }
                | ArenaEvent::Bounce { x, y, .. }
                | ArenaEvent::Dash { x, y, .. }
                | ArenaEvent::Clash { x, y } => vp.contains(*x, *y, 20.0),
                ArenaEvent::SiphonBeam { sx, sy, tx, ty, .. } => {
                    vp.contains(*sx, *sy, 80.0) || vp.contains(*tx, *ty, 80.0)
                }
                ArenaEvent::Lightning { points, .. } => {
                    points.iter().any(|(x, y)| vp.contains(*x, *y, 80.0))
                }
            })
            .collect();

        let mut flags: u8 = 0;
        if is_keyframe {
            flags |= 1;
        }
        if snap.airdrop.is_some() {
            flags |= 2;
        }
        if !filtered_events.is_empty() {
            flags |= 4;
        }

        let mut buf = Vec::with_capacity(640);
        buf.push(WIRE_V4_MAGIC);
        buf.push(flags);
        buf.extend_from_slice(&snap.t.to_le_bytes());
        buf.extend_from_slice(&(snap.player_count as u16).to_le_bytes());
        buf.extend_from_slice(&viewer_count.to_le_bytes());
        buf.extend_from_slice(&q_u16(snap.center_x).to_le_bytes());
        buf.extend_from_slice(&q_u16(snap.center_y).to_le_bytes());
        buf.extend_from_slice(&q_u16(snap.next_center_x.unwrap_or(0.0)).to_le_bytes());
        buf.extend_from_slice(&q_u16(snap.next_center_y.unwrap_or(0.0)).to_le_bytes());
        buf.extend_from_slice(&((snap.center_shift_sec.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        buf.push(snap.pillars.len().min(255) as u8);
        for pl in snap.pillars.iter().take(255) {
            buf.extend_from_slice(&q_u16(pl.x).to_le_bytes());
            buf.extend_from_slice(&q_u16(pl.y).to_le_bytes());
        }

        if is_keyframe {
            let bid = snap.build_id.as_bytes();
            buf.push(bid.len().min(255) as u8);
            buf.extend_from_slice(&bid[..bid.len().min(255)]);
            buf.extend_from_slice(&snap.arena_size.to_le_bytes());
            buf.extend_from_slice(&snap.center_radius.to_le_bytes());
            buf.push(snap.pillars.len().min(255) as u8);
            for p in snap.pillars.iter().take(255) {
                buf.extend_from_slice(&q_u16(p.x).to_le_bytes());
                buf.extend_from_slice(&q_u16(p.y).to_le_bytes());
                buf.extend_from_slice(&q_u16(p.r).to_le_bytes());
            }
            buf.push(snap.nebulae.len().min(255) as u8);
            for n in snap.nebulae.iter().take(255) {
                buf.extend_from_slice(&q_u16(n.x).to_le_bytes());
                buf.extend_from_slice(&q_u16(n.y).to_le_bytes());
                buf.extend_from_slice(&q_u16(n.r).to_le_bytes());
            }
        }

        buf.extend_from_slice(&(new_meta.len() as u16).to_le_bytes());
        for (idx, sid, (r, g, b_col)) in new_meta {
            let bot = &snap.bots[idx];
            buf.extend_from_slice(&sid.to_le_bytes());
            let id_b = bot.id.as_bytes();
            buf.push(id_b.len().min(255) as u8);
            buf.extend_from_slice(&id_b[..id_b.len().min(255)]);
            buf.extend_from_slice(&bot.numeric_id.to_le_bytes());
            let name_b = bot.name.as_bytes();
            buf.push(name_b.len().min(255) as u8);
            buf.extend_from_slice(&name_b[..name_b.len().min(255)]);
            buf.push(r);
            buf.push(g);
            buf.push(b_col);
            let shape_idx = ALLOWED_SHAPES
                .iter()
                .position(|&s| s == bot.shape)
                .unwrap_or(0) as u8;
            buf.push(shape_idx);
            buf.push(u8::from(bot.is_house));
            buf.extend_from_slice(&(bot.version.min(65535) as u16).to_le_bytes());
        }

        buf.push(removed_bots.len().min(255) as u8);
        for sid in removed_bots.iter().take(255) {
            buf.extend_from_slice(&sid.to_le_bytes());
        }

        buf.extend_from_slice(&(in_view_bots.len() as u16).to_le_bytes());
        for (bot, sid, mask, cold) in in_view_bots {
            buf.extend_from_slice(&sid.to_le_bytes());
            buf.push(mask);
            buf.extend_from_slice(&q_pos10(bot.x).to_le_bytes());
            buf.extend_from_slice(&q_pos10(bot.y).to_le_bytes());
            buf.push(q_vel8(bot.vx) as u8);
            buf.push(q_vel8(bot.vy) as u8);
            buf.push(q_angle_u8(bot.aim));
            if (mask & (1 << 0)) != 0 {
                buf.extend_from_slice(&cold.energy10.to_le_bytes());
                buf.push(cold.r4);
            }
            if (mask & (1 << 1)) != 0 {
                buf.push(cold.bflags);
            }
            if (mask & (1 << 2)) != 0 {
                buf.push(cold.shield10);
                buf.push(cold.dash_cd10);
                buf.push(cold.charge100);
            }
            if (mask & (1 << 3)) != 0 {
                buf.push(cold.weapon);
                buf.push(cold.weapon_lv);
                buf.push(cold.ammo);
            }
            if (mask & (1 << 4)) != 0 {
                buf.push(cold.orbit_mask);
                buf.push(cold.orbit_slots);
            }
            if (mask & (1 << 5)) != 0 {
                buf.extend_from_slice(&cold.kills.to_le_bytes());
                buf.extend_from_slice(&cold.deaths.to_le_bytes());
                buf.extend_from_slice(&cold.assists.to_le_bytes());
                buf.extend_from_slice(&cold.streak.to_le_bytes());
                buf.extend_from_slice(&cold.avg_us.to_le_bytes());
                buf.extend_from_slice(&cold.alive_sec.to_le_bytes());
                buf.extend_from_slice(&cold.kills_1h.to_le_bytes());
                buf.extend_from_slice(&cold.deaths_1h.to_le_bytes());
                buf.extend_from_slice(&cold.assists_1h.to_le_bytes());
                buf.extend_from_slice(&cold.damage_1h.to_le_bytes());
            }
        }

        buf.extend_from_slice(&(off_minimap_delta.len() as u16).to_le_bytes());
        for (sid, xg, yg, is_leader) in off_minimap_delta {
            let packed = (sid & 0x7FFF) | (if is_leader { 0x8000 } else { 0 });
            buf.extend_from_slice(&packed.to_le_bytes());
            buf.push(xg);
            buf.push(yg);
        }

        buf.extend_from_slice(&(off_stats_delta.len() as u16).to_le_bytes());
        for (sid, cold) in off_stats_delta {
            buf.extend_from_slice(&sid.to_le_bytes());
            buf.extend_from_slice(&cold.energy10.to_le_bytes());
            buf.push(cold.r4);
            buf.extend_from_slice(&cold.kills.to_le_bytes());
            buf.extend_from_slice(&cold.deaths.to_le_bytes());
            buf.extend_from_slice(&cold.assists.to_le_bytes());
            buf.extend_from_slice(&cold.streak.to_le_bytes());
            buf.extend_from_slice(&cold.avg_us.to_le_bytes());
            buf.extend_from_slice(&cold.alive_sec.to_le_bytes());
            buf.extend_from_slice(&cold.kills_1h.to_le_bytes());
            buf.extend_from_slice(&cold.deaths_1h.to_le_bytes());
            buf.extend_from_slice(&cold.assists_1h.to_le_bytes());
            buf.extend_from_slice(&cold.damage_1h.to_le_bytes());
        }

        buf.extend_from_slice(&(bullet_spawns.len() as u16).to_le_bytes());
        for (b, owner_sid) in bullet_spawns {
            let rgb = parse_rgb(&b.color);
            let same_as_owner = self
                .sid_color
                .get(&owner_sid)
                .map(|&c| c == rgb)
                .unwrap_or(false);
            let bflags = u8::from(b.heavy)
                | (u8::from(b.bounced) << 1)
                | (u8::from(!same_as_owner) << 2);
            buf.extend_from_slice(&(b.id as u32).to_le_bytes());
            buf.extend_from_slice(&owner_sid.to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.x).to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.y).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vx).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vy).to_le_bytes());
            buf.push((b.r.max(0.0) * 10.0).round().min(255.0) as u8);
            buf.push(b.weapon);
            buf.push(bflags);
            if !same_as_owner {
                buf.push(rgb.0);
                buf.push(rgb.1);
                buf.push(rgb.2);
            }
        }

        buf.extend_from_slice(&(bullet_updates.len() as u16).to_le_bytes());
        for b in bullet_updates {
            buf.extend_from_slice(&(b.id as u32).to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.x).to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.y).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vx).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vy).to_le_bytes());
            buf.push(u8::from(b.bounced));
        }

        buf.extend_from_slice(&(bullet_despawns.len() as u16).to_le_bytes());
        for id in bullet_despawns {
            buf.extend_from_slice(&(id as u32).to_le_bytes());
        }

        buf.extend_from_slice(&(oa.len() as u16).to_le_bytes());
        for o in oa {
            buf.extend_from_slice(&(o.id as u32).to_le_bytes());
            buf.extend_from_slice(&q_u16(o.x).to_le_bytes());
            buf.extend_from_slice(&q_u16(o.y).to_le_bytes());
            buf.extend_from_slice(&((o.v.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(u8::from(o.rich));
        }
        buf.extend_from_slice(&(or.len() as u16).to_le_bytes());
        for id in or {
            buf.extend_from_slice(&(id as u32).to_le_bytes());
        }

        if let Some(a) = &snap.airdrop {
            buf.push(a.state as u8);
            buf.extend_from_slice(&q_u16(a.x).to_le_bytes());
            buf.extend_from_slice(&q_u16(a.y).to_le_bytes());
            buf.extend_from_slice(&((a.timer.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((a.hp.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((a.max_hp.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(a.r.round().clamp(0.0, 255.0) as u8);
        }

        buf.push(snap.weapon_pickups.len().min(255) as u8);
        for w in snap.weapon_pickups.iter().take(255) {
            buf.extend_from_slice(&(w.id as u32).to_le_bytes());
            buf.extend_from_slice(&q_u16(w.x).to_le_bytes());
            buf.extend_from_slice(&q_u16(w.y).to_le_bytes());
            buf.push(w.weapon);
            buf.extend_from_slice(&((w.ttl.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }

        let in_view_vx: Vec<_> = snap
            .vortices
            .iter()
            .filter(|v| vp.contains(v.x, v.y, 180.0))
            .take(255)
            .collect();
        buf.push(in_view_vx.len() as u8);
        for v in in_view_vx {
            let owner_sid = self.id_to_sid.get(&v.owner_id).copied().unwrap_or(0);
            buf.extend_from_slice(&(v.id as u32).to_le_bytes());
            buf.extend_from_slice(&owner_sid.to_le_bytes());
            buf.extend_from_slice(&q_u16(v.x).to_le_bytes());
            buf.extend_from_slice(&q_u16(v.y).to_le_bytes());
            buf.extend_from_slice(&q_u16(v.r).to_le_bytes());
            buf.extend_from_slice(&((v.ttl.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(v.kind);
        }

        if !filtered_events.is_empty() {
            buf.extend_from_slice(&(filtered_events.len().min(65535) as u16).to_le_bytes());
            for ev in filtered_events.iter().take(65535) {
                encode_binary_event(&mut buf, ev, &self.id_to_sid);
            }
        }

        let mut enc = DeflateEncoder::new(Vec::with_capacity(buf.len() / 2), Compression::best());
        enc.write_all(&buf).ok()?;
        enc.finish().ok()
    }
}

fn encode_binary_event(buf: &mut Vec<u8>, ev: &ArenaEvent, id_to_sid: &HashMap<String, u16>) {
    match ev {
        ArenaEvent::Fire { x, y, angle, color, bot_id, weapon, heavy } => {
            buf.push(0);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.push(q_angle_u8(*angle));
            let sid = id_to_sid.get(bot_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
            buf.push((weapon & 0x7F) | (if *heavy { 0x80 } else { 0 }));
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::Hit { x, y, color, target_id } => {
            buf.push(1);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            let sid = id_to_sid.get(target_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::Pickup { x, y, value, bot_id, .. } => {
            buf.push(2);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.extend_from_slice(&((value.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            let sid = id_to_sid.get(bot_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
        }
        ArenaEvent::Dash { x, y, angle, color, bot_id } => {
            buf.push(3);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.push(q_angle_u8(*angle));
            let sid = id_to_sid.get(bot_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::Explosion { x, y, radius, color } => {
            buf.push(4);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.extend_from_slice(&q_u16(*radius).to_le_bytes());
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::EmpWave { x, y, radius, color } => {
            buf.push(5);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.extend_from_slice(&q_u16(*radius).to_le_bytes());
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::Bounce { x, y, color } => {
            buf.push(6);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::Clash { x, y } => {
            buf.push(7);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
        }
        ArenaEvent::AirdropLanded { x, y } => {
            buf.push(8);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
        }
        ArenaEvent::SiphonBeam { sx, sy, tx, ty, amount } => {
            buf.push(9);
            buf.extend_from_slice(&q_u16(*sx).to_le_bytes());
            buf.extend_from_slice(&q_u16(*sy).to_le_bytes());
            buf.extend_from_slice(&q_u16(*tx).to_le_bytes());
            buf.extend_from_slice(&q_u16(*ty).to_le_bytes());
            buf.extend_from_slice(&((amount.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }
        ArenaEvent::Lightning { points, color } => {
            buf.push(10);
            buf.push(points.len().min(255) as u8);
            for (px, py) in points.iter().take(255) {
                buf.extend_from_slice(&q_u16(*px).to_le_bytes());
                buf.extend_from_slice(&q_u16(*py).to_le_bytes());
            }
            let (r, g, b) = parse_rgb(color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
        ArenaEvent::WeaponPickup { x, y, weapon, bot_id, .. } => {
            buf.push(11);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            buf.push(*weapon);
            let sid = id_to_sid.get(bot_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
        }
        ArenaEvent::Spawn { x, y, bot_id, .. } => {
            buf.push(12);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            let sid = id_to_sid.get(bot_id).copied().unwrap_or(0);
            buf.extend_from_slice(&sid.to_le_bytes());
        }
        ArenaEvent::Kill {
            x, y, killer_id, victim_id, bounty, assist_count, killer_streak, victim_streak, shutdown_bonus, ..
        } => {
            buf.push(13);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            let k_sid = id_to_sid.get(killer_id).copied().unwrap_or(0);
            let v_sid = id_to_sid.get(victim_id).copied().unwrap_or(0);
            buf.extend_from_slice(&k_sid.to_le_bytes());
            buf.extend_from_slice(&v_sid.to_le_bytes());
            buf.extend_from_slice(&((bounty.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push((*assist_count).min(255) as u8);
            buf.push((*killer_streak).min(255) as u8);
            buf.push((*victim_streak).min(255) as u8);
            buf.extend_from_slice(&((shutdown_bonus.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }
        ArenaEvent::AirdropBroken { x, y, breaker_name, breaker_color, bounty } => {
            buf.push(14);
            buf.extend_from_slice(&q_u16(*x).to_le_bytes());
            buf.extend_from_slice(&q_u16(*y).to_le_bytes());
            let nb = breaker_name.as_bytes();
            buf.push(nb.len().min(255) as u8);
            buf.extend_from_slice(&nb[..nb.len().min(255)]);
            let (r, g, b) = parse_rgb(breaker_color);
            buf.push(r);
            buf.push(g);
            buf.push(b);
            buf.extend_from_slice(&((bounty.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }
    }
}

#[inline]
fn q_u16(v: f32) -> u16 {
    v.round().clamp(0.0, 65535.0) as u16
}

#[inline]
fn q_pos10(v: f32) -> u16 {
    (v * 10.0).round().clamp(0.0, 65535.0) as u16
}

#[inline]
fn q_i16(v: f32) -> i16 {
    v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

#[inline]
fn q_vel8(v: f32) -> i8 {
    (v / 6.0).round().clamp(-127.0, 127.0) as i8
}

#[inline]
fn q_angle_u8(rad: f32) -> u8 {
    let norm = rad.rem_euclid(std::f32::consts::TAU);
    ((norm / std::f32::consts::TAU) * 256.0).round() as u8
}

fn parse_rgb(hex: &str) -> (u8, u8, u8) {
    let b = hex.as_bytes();
    if b.len() == 7 && b[0] == b'#' {
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap_or(56);
        let g = u8::from_str_radix(&hex[3..5], 16).unwrap_or(189);
        let bl = u8::from_str_radix(&hex[5..7], 16).unwrap_or(248);
        (r, g, bl)
    } else {
        (56, 189, 248)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::ArenaWorld;
    use flate2::read::DeflateDecoder;
    use std::io::Read;

    #[test]
    fn wire_v4_keyframe_and_delta_shrink_dramatically() {
        let mut world = ArenaWorld::new();
        let snap1 = world.step();
        let snap2 = world.step();
        let mut enc = ClientWireV4::new();
        let kf = enc.encode(&snap1, 3).expect("keyframe");
        let df = enc.encode(&snap2, 3).expect("delta");
        let mut dec = DeflateDecoder::new(&df[..]);
        let mut raw = Vec::new();
        dec.read_to_end(&mut raw).unwrap();
        assert_eq!(raw[0], WIRE_V4_MAGIC);
        assert!(df.len() < kf.len(), "delta {} should be smaller than keyframe {}", df.len(), kf.len());
    }
}
