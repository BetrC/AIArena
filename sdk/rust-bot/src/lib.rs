// AI Arena Rust WASM Bot Template (ABI v4)
// Zero-setup compile (Win):  compile.bat  -> my_bot.wasm
// Zero-setup compile (Mac):  ./compile.sh -> my_bot.wasm
// Or directly upload src/lib.rs in the web UI!

use std::ptr::addr_of_mut;

const MAILBOX_SIZE: usize = 4096;
const OUT_OFFSET: usize = 1536;
const ACTION_FIRE: u32 = 1 << 0;
const ACTION_DASH: u32 = 1 << 1;
const ACTION_CHARGE: u32 = 1 << 2;

static mut MAILBOX: [u8; MAILBOX_SIZE] = [0; MAILBOX_SIZE];

#[no_mangle]
pub extern "C" fn abi_version() -> u32 {
    4
}

#[no_mangle]
pub extern "C" fn mailbox_ptr() -> usize {
    addr_of_mut!(MAILBOX) as usize
}

fn read_u32(offset: usize) -> u32 {
    unsafe {
        u32::from_le_bytes([
            MAILBOX[offset],
            MAILBOX[offset + 1],
            MAILBOX[offset + 2],
            MAILBOX[offset + 3],
        ])
    }
}

fn read_f32(offset: usize) -> f32 {
    f32::from_bits(read_u32(offset))
}

// ABI v4 extended battlefield readers (offsets 1600..3488)
#[allow(dead_code)]
fn enemy_weapon_id(idx: usize) -> u32 { read_u32(1664 + idx * 32) }
#[allow(dead_code)]
fn bullet_weapon_id(idx: usize) -> u32 { read_u32(2176 + idx * 32) }
#[allow(dead_code)]
fn bullet_damage(idx: usize) -> f32 { read_f32(2176 + idx * 32 + 4) }
#[allow(dead_code)]
fn bullet_pct_damage(idx: usize) -> f32 { read_f32(2176 + idx * 32 + 8) }
#[allow(dead_code)]
fn vortex_count() -> u32 { read_u32(1660) }

fn write_output(
    move_angle: f32,
    move_speed: f32,
    aim_angle: f32,
    fire: bool,
    dash: bool,
    charge: bool,
) {
    let mut actions = 0u32;
    if fire {
        actions |= ACTION_FIRE;
    }
    if dash {
        actions |= ACTION_DASH;
    }
    if charge {
        actions |= ACTION_CHARGE;
    }
    unsafe {
        MAILBOX[OUT_OFFSET..OUT_OFFSET + 4].copy_from_slice(&move_angle.to_le_bytes());
        MAILBOX[OUT_OFFSET + 4..OUT_OFFSET + 8].copy_from_slice(&move_speed.to_le_bytes());
        MAILBOX[OUT_OFFSET + 8..OUT_OFFSET + 12].copy_from_slice(&aim_angle.to_le_bytes());
        MAILBOX[OUT_OFFSET + 12..OUT_OFFSET + 16].copy_from_slice(&actions.to_le_bytes());
    }
}

#[no_mangle]
pub extern "C" fn tick() {
    let tick = read_u32(0);
    let my_x = read_f32(4);
    let my_y = read_f32(8);
    let my_energy = read_f32(20);
    let my_radius = read_f32(24);
    let shield = read_f32(36);
    let arena_size = read_f32(40);
    let leader_angle = read_f32(44);
    let enemy_count = read_u32(48) as usize;
    let bullet_count = read_u32(52) as usize;
    let orb_count = read_u32(56) as usize;
    let charge_progress = read_f32(60);

    let _self_id = read_u32(1344);
    let airdrop_state = read_u32(1352);
    let airdrop_x = read_f32(1356);
    let airdrop_y = read_f32(1360);
    let pillar_x = read_f32(1368);
    let pillar_y = read_f32(1372);
    let pillar_r = read_f32(1376);
    let nebula_x = read_f32(1380);
    let nebula_y = read_f32(1384);
    let my_weapon = read_u32(1392);
    let weapon_pickup_count = read_u32(1400) as usize;

    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    let mut aim = (arena_size * 0.5 - my_y).atan2(arena_size * 0.5 - my_x);
    let mut fire = false;
    let mut dash = false;
    let mut charge = false;

    // Grab nearby special weapon pickup if holding default pulse cannon
    if my_weapon == 0 && weapon_pickup_count > 0 {
        let wx = read_f32(1408);
        let wy = read_f32(1412);
        let wd = (wx - my_x).hypot(wy - my_y).max(1.0);
        if wd < 440.0 {
            dx += ((wx - my_x) / wd) * 2.1;
            dy += ((wy - my_y) / wd) * 2.1;
        }
    }

    // 0. Contest airdrop crate if nearby
    if airdrop_state > 0 {
        let ad_dist = (airdrop_x - my_x).hypot(airdrop_y - my_y).max(1.0);
        if ad_dist < 820.0 {
            if ad_dist > 160.0 {
                dx += ((airdrop_x - my_x) / ad_dist) * 1.8;
                dy += ((airdrop_y - my_y) / ad_dist) * 1.8;
            }
            if airdrop_state == 2 && ad_dist < 420.0 && my_energy > 40.0 && shield <= 0.0 {
                aim = (airdrop_y - my_y).atan2(airdrop_x - my_x);
                if my_energy > 75.0 {
                    charge = true;
                } else {
                    fire = true;
                }
            }
        }
    }

    // 1. Dodge incoming bullets
    for i in 0..bullet_count {
        let base = 576 + i * 16;
        let bx = read_f32(base);
        let by = read_f32(base + 4);
        let bvx = read_f32(base + 8);
        let bvy = read_f32(base + 12);
        let rx = my_x - bx;
        let ry = my_y - by;
        let speed_sq = bvx * bvx + bvy * bvy;
        if speed_sq < 1.0 {
            continue;
        }
        let t = (rx * bvx + ry * bvy) / speed_sq;
        if t > 0.0 && t < 0.45 {
            let miss = (my_x - (bx + bvx * t)).hypot(my_y - (by + bvy * t));
            if miss < my_radius + 28.0 {
                let perp_x = -bvy;
                let perp_y = bvx;
                let side = if rx * perp_x + ry * perp_y >= 0.0 { 1.0 } else { -1.0 };
                let inv = 1.0 / speed_sq.sqrt();
                dx += perp_x * inv * side * 3.5;
                dy += perp_y * inv * side * 3.5;
                if t < 0.2 && my_energy > 45.0 {
                    dash = true;
                    charge = false;
                }
            }
        }
    }

    // 2. Track nearest HOSTILE unit (skip ally where is_ally == 1)
    let mut found_hostile = false;
    for i in 0..enemy_count {
        let base = 64 + i * 32;
        let ex = read_f32(base);
        let ey = read_f32(base + 4);
        let evx = read_f32(base + 8);
        let evy = read_f32(base + 12);
        let e_energy = read_f32(base + 16);
        let _unit_id = read_u32(base + 24);
        let is_ally = read_u32(base + 28) != 0;

        if is_ally {
            // Keep healthy spacing from ally so both can flank without blocking each other
            let ad = (ex - my_x).hypot(ey - my_y).max(1.0);
            if ad < 120.0 {
                dx -= ((ex - my_x) / ad) * 1.1;
                dy -= ((ey - my_y) / ad) * 1.1;
            }
            continue;
        }

        if !found_hostile {
            found_hostile = true;
            let dist = (ex - my_x).hypot(ey - my_y).max(1.0);
            let proj_speed = match my_weapon {
                2 => 1180.0,
                8 => 860.0,
                14 => 780.0,
                11 => 740.0,
                7 => 720.0,
                1 => 640.0,
                10 => 620.0,
                5 => 560.0,
                6 => 460.0,
                4 => 420.0,
                3 => 360.0,
                13 => 340.0,
                _ => 580.0,
            };
            let lead = (dist / proj_speed).min(0.6);
            aim = (ey + evy * lead - my_y).atan2(ex + evx * lead - my_x);

            let max_range = match my_weapon {
                1 => 300.0,
                9 => 280.0,
                12 => 360.0,
                2 => 820.0,
                8 => 640.0,
                10 => 620.0,
                3 | 7 | 11 | 14 => 540.0,
                4 | 5 | 6 | 13 => 460.0,
                _ => 440.0,
            };
            if dist < max_range && my_energy > 35.0 && shield <= 0.0 {
                if my_weapon == 0
                    && my_energy > 95.0
                    && dist > 200.0
                    && (charge_progress > 0.0 || tick % 36 < 16)
                {
                    charge = true;
                    fire = false;
                } else {
                    fire = true;
                }
            }
            let ux = (ex - my_x) / dist;
            let uy = (ey - my_y) / dist;
            let strafe = if (tick / 40) % 2 == 0 { 1.0 } else { -1.0 };
            let ideal_dist = match my_weapon {
                1 | 9 => 130.0,
                2 | 8 => 520.0,
                12 => 180.0,
                _ => 240.0,
            };
            let radial = if dist < ideal_dist { -1.1 } else { 0.9 };
            dx += ux * radial - uy * strafe * 1.1;
            dy += uy * radial + ux * strafe * 1.1;

            if (e_energy < 70.0 || my_weapon == 1 || my_weapon == 9) && dist < 260.0 && my_energy > 75.0 {
                dash = true;
            }
        }
    }

    // 3. Collect high-value nearby orbs
    let mut best_orb_score = 0.0f32;
    let mut best_ox = 0.0f32;
    let mut best_oy = 0.0f32;
    for i in 0..orb_count {
        let base = 960 + i * 12;
        let ox = read_f32(base);
        let oy = read_f32(base + 4);
        let ov = read_f32(base + 8);
        let score = ov / ((ox - my_x).hypot(oy - my_y) + 45.0);
        if score > best_orb_score {
            best_orb_score = score;
            best_ox = ox;
            best_oy = oy;
        }
    }
    if best_orb_score > 0.0 {
        let d = (best_ox - my_x).hypot(best_oy - my_y).max(1.0);
        dx += ((best_ox - my_x) / d) * 1.6;
        dy += ((best_oy - my_y) / d) * 1.6;
    } else if leader_angle.is_finite() {
        dx += leader_angle.cos() * 1.2;
        dy += leader_angle.sin() * 1.2;
    }

    // 4. Retreat into stealth nebula when low; smoothly avoid pillars & walls
    if my_energy < 60.0 {
        let nd = (nebula_x - my_x).hypot(nebula_y - my_y).max(1.0);
        if nd > 80.0 && nd < 650.0 {
            dx += ((nebula_x - my_x) / nd) * 2.0;
            dy += ((nebula_y - my_y) / nd) * 2.0;
        }
    }
    let pd = (my_x - pillar_x).hypot(my_y - pillar_y);
    let safe_p = pillar_r + my_radius + 36.0;
    if pd > 0.1 && pd < safe_p {
        let push = (safe_p - pd) / safe_p * 3.8;
        dx += ((my_x - pillar_x) / pd) * push;
        dy += ((my_y - pillar_y) / pd) * push;
    }

    let wall_margin = 75.0;
    if my_x < wall_margin {
        let t = (wall_margin - my_x) / wall_margin;
        dx += t * t * 3.2;
    } else if my_x > arena_size - wall_margin {
        let t = (my_x - (arena_size - wall_margin)) / wall_margin;
        dx -= t * t * 3.2;
    }
    if my_y < wall_margin {
        let t = (wall_margin - my_y) / wall_margin;
        dy += t * t * 3.2;
    } else if my_y > arena_size - wall_margin {
        let t = (my_y - (arena_size - wall_margin)) / wall_margin;
        dy -= t * t * 3.2;
    }

    let move_angle = if dx.hypot(dy) > 0.05 { dy.atan2(dx) } else { aim };
    write_output(move_angle, 1.0, aim, fire, dash, charge);
}
