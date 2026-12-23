use std::collections::{HashMap, HashSet};
use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::protocol::{ALLOWED_SHAPES, ArenaEvent, WorldSnapshot};

pub const WIRE_V3_MAGIC: u8 = 0xA3;

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        // Default center viewport until client sends its exact camera rect
        Self {
            min_x: 1600.0,
            min_y: 1600.0,
            max_x: 4800.0,
            max_y: 4800.0,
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

pub struct ClientWireV3 {
    pub viewport: Viewport,
    next_sid: u16,
    id_to_sid: HashMap<String, u16>,
    sent_meta: HashMap<u16, BotMetaSig>,
    sent_orbs: HashSet<u64>,
    sent_keyframe: bool,
    frame_seq: u32,
}

impl ClientWireV3 {
    pub fn new() -> Self {
        Self {
            viewport: Viewport::default(),
            next_sid: 1,
            id_to_sid: HashMap::new(),
            sent_meta: HashMap::new(),
            sent_orbs: HashSet::new(),
            sent_keyframe: false,
            frame_seq: 0,
        }
    }

    pub fn reset_for_keyframe(&mut self) {
        self.sent_orbs.clear();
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
        let has_full_stats = is_keyframe || (self.frame_seq % 5 == 0);
        self.frame_seq = self.frame_seq.wrapping_add(1);

        let vp = self.viewport;

        // 1. Assign short IDs & collect changed/new bot metadata
        let mut new_meta_indices = Vec::new();
        let mut bot_sids = Vec::with_capacity(snap.bots.len());
        for (idx, bot) in snap.bots.iter().enumerate() {
            let sid = self.sid_for(&bot.id);
            bot_sids.push(sid);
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
                new_meta_indices.push((idx, sid));
            }
        }

        // 2. Partition bots into in-view vs off-screen
        let mut in_view_bots = Vec::new();
        let mut off_screen_bots = Vec::new();
        for (idx, bot) in snap.bots.iter().enumerate() {
            let sid = bot_sids[idx];
            if vp.contains(bot.x, bot.y, 180.0) {
                in_view_bots.push((bot, sid));
            } else {
                off_screen_bots.push((bot, sid));
            }
        }

        // 3. Filter bullets by viewport
        let mut in_view_bullets = Vec::new();
        for b in &snap.bullets {
            if vp.contains(b.x, b.y, 120.0) {
                let owner_sid = self.id_to_sid.get(&b.owner_id).copied().unwrap_or(0);
                in_view_bullets.push((b, owner_sid));
            }
        }

        // 4. Viewport-scoped orb delta with hysteresis
        let mut live_orb_ids = HashSet::with_capacity(snap.orbs.len());
        let mut oa = Vec::new();
        for o in &snap.orbs {
            live_orb_ids.insert(o.id);
            if vp.contains(o.x, o.y, 80.0) && !self.sent_orbs.contains(&o.id) {
                self.sent_orbs.insert(o.id);
                oa.push(o);
            }
        }
        // Build quick position lookup for hysteresis culling of far-away sent orbs
        let mut orb_pos: HashMap<u64, (f32, f32)> = HashMap::with_capacity(snap.orbs.len());
        for o in &snap.orbs {
            orb_pos.insert(o.id, (o.x, o.y));
        }
        let mut or = Vec::new();
        self.sent_orbs.retain(|id| {
            if !live_orb_ids.contains(id) {
                or.push(*id);
                return false;
            }
            if let Some(&(ox, oy)) = orb_pos.get(id) {
                if !vp.contains(ox, oy, 380.0) {
                    or.push(*id);
                    return false;
                }
            }
            true
        });

        // 5. Filter events: keep global events always + local events inside viewport
        let filtered_events: Vec<&ArenaEvent> = snap
            .events
            .iter()
            .filter(|ev| match ev {
                ArenaEvent::Kill { .. }
                | ArenaEvent::AirdropBroken { .. }
                | ArenaEvent::AirdropLanded { .. }
                | ArenaEvent::Spawn { .. } => true,
                ArenaEvent::Fire { x, y, .. }
                | ArenaEvent::WeaponPickup { x, y, .. }
                | ArenaEvent::Explosion { x, y, .. }
                | ArenaEvent::EmpWave { x, y, .. }
                | ArenaEvent::Bounce { x, y, .. }
                | ArenaEvent::Dash { x, y, .. }
                | ArenaEvent::Hit { x, y, .. }
                | ArenaEvent::Clash { x, y }
                | ArenaEvent::Pickup { x, y, .. } => vp.contains(*x, *y, 180.0),
                ArenaEvent::SiphonBeam { sx, sy, tx, ty, .. } => {
                    vp.contains(*sx, *sy, 180.0) || vp.contains(*tx, *ty, 180.0)
                }
                ArenaEvent::Lightning { points, .. } => {
                    points.iter().any(|(x, y)| vp.contains(*x, *y, 180.0))
                }
            })
            .collect();

        let events_json = if !filtered_events.is_empty() {
            serde_json::to_vec(&filtered_events).ok().unwrap_or_default()
        } else {
            Vec::new()
        };

        let mut flags: u8 = 0;
        if is_keyframe {
            flags |= 1;
        }
        if snap.airdrop.is_some() {
            flags |= 2;
        }
        if has_full_stats {
            flags |= 4;
        }
        if !events_json.is_empty() {
            flags |= 8;
        }

        let mut buf = Vec::with_capacity(1536);
        buf.push(WIRE_V3_MAGIC);
        buf.push(flags);
        buf.extend_from_slice(&snap.t.to_le_bytes());
        buf.extend_from_slice(&(snap.player_count as u16).to_le_bytes());
        buf.extend_from_slice(&viewer_count.to_le_bytes());

        if is_keyframe {
            let bid = snap.build_id.as_bytes();
            buf.push(bid.len().min(255) as u8);
            buf.extend_from_slice(&bid[..bid.len().min(255)]);
            buf.extend_from_slice(&snap.arena_size.to_le_bytes());
            buf.extend_from_slice(&snap.center_radius.to_le_bytes());
            buf.push(snap.pillars.len().min(255) as u8);
            for p in snap.pillars.iter().take(255) {
                buf.extend_from_slice(&(p.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
                buf.extend_from_slice(&(p.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
                buf.extend_from_slice(&(p.r.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            }
            buf.push(snap.nebulae.len().min(255) as u8);
            for n in snap.nebulae.iter().take(255) {
                buf.extend_from_slice(&(n.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
                buf.extend_from_slice(&(n.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
                buf.extend_from_slice(&(n.r.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            }
        }

        // Bot metadata records
        buf.extend_from_slice(&(new_meta_indices.len() as u16).to_le_bytes());
        for (idx, sid) in new_meta_indices {
            let bot = &snap.bots[idx];
            buf.extend_from_slice(&sid.to_le_bytes());
            let id_b = bot.id.as_bytes();
            buf.push(id_b.len().min(255) as u8);
            buf.extend_from_slice(&id_b[..id_b.len().min(255)]);
            buf.extend_from_slice(&bot.numeric_id.to_le_bytes());
            let name_b = bot.name.as_bytes();
            buf.push(name_b.len().min(255) as u8);
            buf.extend_from_slice(&name_b[..name_b.len().min(255)]);
            let (r, g, b_col) = parse_rgb(&bot.color);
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

        // In-view detailed bots
        buf.extend_from_slice(&(in_view_bots.len() as u16).to_le_bytes());
        for (bot, sid) in in_view_bots {
            buf.extend_from_slice(&sid.to_le_bytes());
            buf.extend_from_slice(&q_pos10(bot.x).to_le_bytes());
            buf.extend_from_slice(&q_pos10(bot.y).to_le_bytes());
            buf.extend_from_slice(&q_i16(bot.vx).to_le_bytes());
            buf.extend_from_slice(&q_i16(bot.vy).to_le_bytes());
            buf.extend_from_slice(&q_i16(bot.aim * 1000.0).to_le_bytes());
            buf.extend_from_slice(&((bot.energy.max(0.0) * 10.0).round() as u32).to_le_bytes());
            buf.extend_from_slice(&((bot.r.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push((bot.shield.max(0.0) * 10.0).round().min(255.0) as u8);
            buf.push((bot.dash_cd.max(0.0) * 10.0).round().min(255.0) as u8);
            buf.push((bot.dash_max.max(0.0) * 10.0).round().min(255.0) as u8);
            let bflags = u8::from(bot.dashing)
                | (u8::from(bot.decaying) << 1)
                | (u8::from(bot.stealthed) << 2)
                | (u8::from(bot.twin_cannon) << 3)
                | (u8::from(bot.is_leader) << 4);
            buf.push(bflags);
            buf.push((bot.charge.clamp(0.0, 2.55) * 100.0).round() as u8);
            let oa_norm = bot.orbit_angle.rem_euclid(std::f32::consts::TAU);
            buf.extend_from_slice(&((oa_norm * 1000.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(bot.orbit_mask);
            buf.push(bot.orbit_slots);
            buf.push(bot.weapon);
            buf.push(bot.weapon_lv);
            buf.push(bot.ammo);
            buf.extend_from_slice(&(bot.kills.min(65535) as u16).to_le_bytes());
            buf.extend_from_slice(&(bot.deaths.min(65535) as u16).to_le_bytes());
            buf.extend_from_slice(&(bot.assists.min(65535) as u16).to_le_bytes());
            buf.extend_from_slice(&(bot.streak.min(65535) as u16).to_le_bytes());
            buf.extend_from_slice(&(bot.avg_us.max(0.0).round().min(65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(bot.alive_sec.max(0.0).round() as u32).to_le_bytes());
        }

        // Off-screen bots (4 bytes each normally; +16 bytes on 2Hz stats tick)
        buf.extend_from_slice(&(off_screen_bots.len() as u16).to_le_bytes());
        for (bot, sid) in off_screen_bots {
            let sid_packed = (sid & 0x7FFF) | (if bot.is_leader { 0x8000 } else { 0 });
            buf.extend_from_slice(&sid_packed.to_le_bytes());
            let xg = (bot.x / 25.1).round().clamp(0.0, 255.0) as u8;
            let yg = (bot.y / 25.1).round().clamp(0.0, 255.0) as u8;
            buf.push(xg);
            buf.push(yg);
            if has_full_stats {
                buf.extend_from_slice(&((bot.energy.max(0.0) * 10.0).round() as u32).to_le_bytes());
                buf.extend_from_slice(&(bot.kills.min(65535) as u16).to_le_bytes());
                buf.extend_from_slice(&(bot.deaths.min(65535) as u16).to_le_bytes());
                buf.extend_from_slice(&(bot.assists.min(65535) as u16).to_le_bytes());
                buf.extend_from_slice(&(bot.streak.min(65535) as u16).to_le_bytes());
                buf.extend_from_slice(&(bot.avg_us.max(0.0).round().min(65535.0) as u16).to_le_bytes());
                buf.extend_from_slice(&(bot.alive_sec.max(0.0).round() as u32).to_le_bytes());
            }
        }

        // In-view bullets
        buf.extend_from_slice(&(in_view_bullets.len() as u16).to_le_bytes());
        for (b, owner_sid) in in_view_bullets {
            buf.extend_from_slice(&(b.id as u32).to_le_bytes());
            buf.extend_from_slice(&owner_sid.to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.x).to_le_bytes());
            buf.extend_from_slice(&q_pos10(b.y).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vx).to_le_bytes());
            buf.extend_from_slice(&q_i16(b.vy).to_le_bytes());
            let (r, g, b_col) = parse_rgb(&b.color);
            buf.push(r);
            buf.push(g);
            buf.push(b_col);
            buf.push((b.r.max(0.0) * 10.0).round().min(255.0) as u8);
            buf.push(b.weapon);
            buf.push(u8::from(b.heavy) | (u8::from(b.bounced) << 1));
        }

        // In-view orb additions
        buf.extend_from_slice(&(oa.len() as u16).to_le_bytes());
        for o in oa {
            buf.extend_from_slice(&(o.id as u32).to_le_bytes());
            buf.extend_from_slice(&(o.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(o.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((o.v.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(u8::from(o.rich));
        }

        // Orb removals
        buf.extend_from_slice(&(or.len() as u16).to_le_bytes());
        for id in or {
            buf.extend_from_slice(&(id as u32).to_le_bytes());
        }

        // Airdrop
        if let Some(a) = &snap.airdrop {
            buf.push(a.state as u8);
            buf.extend_from_slice(&(a.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(a.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((a.timer.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((a.hp.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((a.max_hp.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
            buf.push(a.r.round().clamp(0.0, 255.0) as u8);
        }

        // Weapon pickups (global, usually 0-3)
        buf.push(snap.weapon_pickups.len().min(255) as u8);
        for w in snap.weapon_pickups.iter().take(255) {
            buf.extend_from_slice(&(w.id as u32).to_le_bytes());
            buf.extend_from_slice(&(w.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(w.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.push(w.weapon);
            buf.extend_from_slice(&((w.ttl.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }

        // In-view vortices
        let in_view_vx: Vec<_> = snap
            .vortices
            .iter()
            .filter(|v| vp.contains(v.x, v.y, 200.0))
            .take(255)
            .collect();
        buf.push(in_view_vx.len() as u8);
        for v in in_view_vx {
            let owner_sid = self.id_to_sid.get(&v.owner_id).copied().unwrap_or(0);
            buf.extend_from_slice(&(v.id as u32).to_le_bytes());
            buf.extend_from_slice(&owner_sid.to_le_bytes());
            buf.extend_from_slice(&(v.x.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(v.y.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&(v.r.round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            buf.extend_from_slice(&((v.ttl.max(0.0) * 10.0).round().min(65535.0) as u16).to_le_bytes());
        }

        // Filtered events JSON
        if !events_json.is_empty() {
            buf.extend_from_slice(&(events_json.len() as u32).to_le_bytes());
            buf.extend_from_slice(&events_json);
        }

        let mut enc = DeflateEncoder::new(Vec::with_capacity(buf.len() / 2), Compression::default());
        enc.write_all(&buf).ok()?;
        enc.finish().ok()
    }
}

#[inline]
fn q_pos10(v: f32) -> u16 {
    (v * 10.0).round().clamp(0.0, 65535.0) as u16
}

#[inline]
fn q_i16(v: f32) -> i16 {
    v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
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
