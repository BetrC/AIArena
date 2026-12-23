use crate::protocol::{
    ARENA_SIZE, BotDecision, BotVisionInput, WEAPON_ARC, WEAPON_BOOMERANG, WEAPON_CLUSTER,
    WEAPON_EMP, WEAPON_HOMING, WEAPON_MINE, WEAPON_MINIGUN, WEAPON_NOVA, WEAPON_PIERCER,
    WEAPON_RAILGUN, WEAPON_RICOCHET, WEAPON_SHOTGUN, WEAPON_SIPHON, WEAPON_VORTEX,
};

#[derive(Clone, Copy, Debug)]
pub enum HousePersonality {
    Scavenger,
    Brawler,
    Kiter,
    CrownHunter,
    Vulture,
    Sniper,
}

pub struct HouseBotProfile {
    pub name: &'static str,
    pub color: &'static str,
    pub shape: &'static str,
    pub personality: HousePersonality,
}

pub const HOUSE_PROFILES: [HouseBotProfile; 14] = [
    HouseBotProfile { name: "霓虹狂徒", color: "#ff2e88", shape: "blade", personality: HousePersonality::Brawler },
    HouseBotProfile { name: "游击风筝", color: "#00f0ff", shape: "diamond", personality: HousePersonality::Kiter },
    HouseBotProfile { name: "皇冠刺客", color: "#a855f7", shape: "crescent", personality: HousePersonality::CrownHunter },
    HouseBotProfile { name: "星尘拾荒", color: "#34d399", shape: "circle", personality: HousePersonality::Scavenger },
    HouseBotProfile { name: "捡漏老六", color: "#fbbf24", shape: "star", personality: HousePersonality::Vulture },
    HouseBotProfile { name: "中圈炮台", color: "#fb7185", shape: "octa", personality: HousePersonality::Sniper },
    HouseBotProfile { name: "零度幽灵", color: "#38bdf8", shape: "crescent", personality: HousePersonality::Kiter },
    HouseBotProfile { name: "赤焰冲锋", color: "#f97316", shape: "triangle", personality: HousePersonality::Brawler },
    HouseBotProfile { name: "翡翠猎手", color: "#10b981", shape: "blade", personality: HousePersonality::CrownHunter },
    HouseBotProfile { name: "电弧收割", color: "#818cf8", shape: "cross", personality: HousePersonality::Vulture },
    HouseBotProfile { name: "量子游侠", color: "#22d3ee", shape: "pentagon", personality: HousePersonality::Sniper },
    HouseBotProfile { name: "裂变核心", color: "#e879f9", shape: "star", personality: HousePersonality::Brawler },
    HouseBotProfile { name: "暗影潜行", color: "#c084fc", shape: "hex", personality: HousePersonality::Vulture },
    HouseBotProfile { name: "脉冲卫士", color: "#2dd4bf", shape: "octa", personality: HousePersonality::Scavenger },
];

pub fn decide_house_bot(
    personality: HousePersonality,
    seed: u32,
    input: &BotVisionInput,
) -> BotDecision {
    let center = ARENA_SIZE * 0.5;
    let mut dodge_x = 0.0f32;
    let mut dodge_y = 0.0f32;
    let mut urgent_dodge = false;

    for bullet in &input.bullets {
        let rx = input.x - bullet.x;
        let ry = input.y - bullet.y;
        let dist_sq = rx * rx + ry * ry;
        if dist_sq > 260.0 * 260.0 {
            continue;
        }
        let speed_sq = bullet.vx * bullet.vx + bullet.vy * bullet.vy;
        if speed_sq < 1.0 {
            continue;
        }
        let t = (rx * bullet.vx + ry * bullet.vy) / speed_sq;
        if t <= 0.0 || t > 0.55 {
            continue;
        }
        let closest_x = bullet.x + bullet.vx * t;
        let closest_y = bullet.y + bullet.vy * t;
        let dx = input.x - closest_x;
        let dy = input.y - closest_y;
        let miss_dist = (dx * dx + dy * dy).sqrt();
        if miss_dist < input.radius + 30.0 {
            let perp_x = -bullet.vy;
            let perp_y = bullet.vx;
            let side = if rx * perp_x + ry * perp_y >= 0.0 { 1.0 } else { -1.0 };
            let inv = 1.0 / speed_sq.sqrt();
            dodge_x += perp_x * inv * side * 3.0;
            dodge_y += perp_y * inv * side * 3.0;
            if t < 0.22 && miss_dist < input.radius + 14.0 {
                urgent_dodge = true;
            }
        }
    }

    let nearest_enemy = input.enemies.iter().min_by(|a, b| {
        let da = (a.x - input.x).hypot(a.y - input.y);
        let db = (b.x - input.x).hypot(b.y - input.y);
        da.total_cmp(&db)
    });

    let best_orb = input.orbs.iter().max_by(|a, b| {
        let sa = a.value / ((a.x - input.x).hypot(a.y - input.y) + 55.0);
        let sb = b.value / ((b.x - input.x).hypot(b.y - input.y) + 55.0);
        sa.total_cmp(&sb)
    });

    let mut desired_x = 0.0f32;
    let mut desired_y = 0.0f32;
    let mut aim_angle = (center - input.y).atan2(center - input.x);
    let mut want_fire = false;
    let mut want_dash = false;
    let mut want_charge = false;

    // Contest landed or incoming airdrop crates
    if input.airdrop_state > 0 {
        let ad_dist = (input.airdrop_x - input.x).hypot(input.airdrop_y - input.y).max(1.0);
        if ad_dist < 850.0 {
            let weight = if input.airdrop_state == 2 { 2.0 } else { 1.35 };
            if ad_dist > 150.0 {
                desired_x += ((input.airdrop_x - input.x) / ad_dist) * weight;
                desired_y += ((input.airdrop_y - input.y) / ad_dist) * weight;
            }
            if input.airdrop_state == 2 && ad_dist < 420.0 && input.energy > 34.0 && input.shield_remaining <= 0.0 {
                aim_angle = (input.airdrop_y - input.y).atan2(input.airdrop_x - input.x);
                if matches!(personality, HousePersonality::Sniper | HousePersonality::Brawler) && input.energy > 75.0 {
                    want_charge = true;
                } else {
                    want_fire = true;
                }
            }
        }
    }

    // Grab nearby special weapon pickups when unarmed
    if input.weapon_id == 0 {
        if let Some(pickup) = input.weapon_pickups.first() {
            let pdist = (pickup.x - input.x).hypot(pickup.y - input.y).max(1.0);
            if pdist < 420.0 {
                desired_x += ((pickup.x - input.x) / pdist) * 2.1;
                desired_y += ((pickup.y - input.y) / pdist) * 2.1;
            }
        }
    }

    if let Some(enemy) = nearest_enemy {
        let dist = (enemy.x - input.x).hypot(enemy.y - input.y);
        let proj_speed = match input.weapon_id as u8 {
            WEAPON_RAILGUN => 1180.0,
            WEAPON_PIERCER => 860.0,
            WEAPON_MINIGUN => 740.0,
            WEAPON_ARC => 720.0,
            WEAPON_SIPHON => 680.0,
            WEAPON_SHOTGUN => 640.0,
            WEAPON_RICOCHET => 620.0,
            WEAPON_BOOMERANG => 520.0,
            WEAPON_CLUSTER => 480.0,
            WEAPON_NOVA | WEAPON_VORTEX => 420.0,
            WEAPON_HOMING => 360.0,
            WEAPON_MINE => 260.0,
            _ => 580.0,
        };
        let lead_time = (dist / proj_speed).min(0.65);
        let lead_x = enemy.x + enemy.vx * lead_time;
        let lead_y = enemy.y + enemy.vy * lead_time;
        aim_angle = (lead_y - input.y).atan2(lead_x - input.x);

        let fire_range = match input.weapon_id as u8 {
            WEAPON_EMP => 240.0,
            WEAPON_SHOTGUN | WEAPON_MINE => 320.0,
            WEAPON_RAILGUN => 860.0,
            WEAPON_PIERCER => 720.0,
            WEAPON_BOOMERANG | WEAPON_ARC | WEAPON_RICOCHET | WEAPON_SIPHON | WEAPON_MINIGUN => 560.0,
            WEAPON_HOMING | WEAPON_CLUSTER | WEAPON_VORTEX => 520.0,
            WEAPON_NOVA => 460.0,
            _ => match personality {
                HousePersonality::Sniper => 560.0,
                HousePersonality::Kiter => 460.0,
                HousePersonality::Scavenger => 340.0,
                _ => 430.0,
            },
        };
        if dist < fire_range && input.energy > 34.0 && input.shield_remaining <= 0.0 {
            let use_heavy = input.weapon_id == 0
                && matches!(
                    personality,
                    HousePersonality::Sniper | HousePersonality::Brawler | HousePersonality::CrownHunter
                )
                && input.energy > 85.0
                && dist > 180.0
                && dist < 520.0
                && (input.charge_progress > 0.0 || (input.tick + seed) % 35 < 16);
            if use_heavy {
                want_charge = true;
                want_fire = false;
            } else {
                want_fire = true;
            }
        }

        let dir_x = (enemy.x - input.x) / dist.max(1.0);
        let dir_y = (enemy.y - input.y) / dist.max(1.0);
        let strafe_sign = if (input.tick / 50 + seed) % 2 == 0 { 1.0 } else { -1.0 };

        if matches!(input.weapon_id as u8, WEAPON_SHOTGUN | WEAPON_EMP) {
            desired_x += dir_x * 1.7 - dir_y * strafe_sign * 0.5;
            desired_y += dir_y * 1.7 + dir_x * strafe_sign * 0.5;
            if dist > 120.0 && dist < 260.0 && input.energy > 65.0 {
                want_dash = true;
            }
        } else if matches!(input.weapon_id as u8, WEAPON_RAILGUN | WEAPON_PIERCER) {
            let radial = if dist < 440.0 { -1.5 } else { 0.7 };
            desired_x += dir_x * radial - dir_y * strafe_sign * 1.0;
            desired_y += dir_y * radial + dir_x * strafe_sign * 1.0;
        } else {
            match personality {
            HousePersonality::Brawler => {
                if dist > 170.0 {
                    desired_x += dir_x * 1.4;
                    desired_y += dir_y * 1.4;
                } else {
                    desired_x += -dir_y * strafe_sign * 1.2;
                    desired_y += dir_x * strafe_sign * 1.2;
                }
                if enemy.energy < input.energy * 0.7 && dist < 280.0 && dist > 140.0 && input.energy > 80.0 {
                    want_dash = true;
                }
            }
            HousePersonality::Kiter | HousePersonality::Sniper => {
                let ideal = if matches!(personality, HousePersonality::Sniper) { 360.0 } else { 290.0 };
                let radial = if dist < ideal { -1.3 } else { 0.8 };
                desired_x += dir_x * radial - dir_y * strafe_sign * 1.1;
                desired_y += dir_y * radial + dir_x * strafe_sign * 1.1;
                if dist < 150.0 && input.energy > 50.0 {
                    want_dash = true;
                }
            }
            HousePersonality::Vulture => {
                if enemy.energy < 85.0 {
                    desired_x += dir_x * 1.6;
                    desired_y += dir_y * 1.6;
                    if dist < 240.0 && input.energy > 65.0 {
                        want_dash = true;
                    }
                } else {
                    desired_x -= dir_x * 1.2;
                    desired_y -= dir_y * 1.2;
                }
            }
            HousePersonality::CrownHunter => {
                if dist > 200.0 {
                    desired_x += dir_x * 1.3 - dir_y * strafe_sign * 0.6;
                    desired_y += dir_y * 1.3 + dir_x * strafe_sign * 0.6;
                } else {
                    desired_x += -dir_y * strafe_sign * 1.3;
                    desired_y += dir_x * strafe_sign * 1.3;
                }
            }
            HousePersonality::Scavenger => {
                if dist < 260.0 && enemy.energy > input.energy * 0.85 {
                    desired_x -= dir_x * 1.6;
                    desired_y -= dir_y * 1.6;
                }
            }
        }
        }
    }

    if let Some(orb) = best_orb {
        let dist = (orb.x - input.x).hypot(orb.y - input.y).max(1.0);
        let orb_weight = match personality {
            HousePersonality::Scavenger => 2.2,
            HousePersonality::Vulture if orb.value >= 25.0 => 3.0,
            _ if orb.value >= 30.0 => 2.4,
            _ if input.energy < 95.0 => 1.8,
            _ => 0.9,
        };
        desired_x += ((orb.x - input.x) / dist) * orb_weight;
        desired_y += ((orb.y - input.y) / dist) * orb_weight;
        if orb.value >= 35.0 && dist > 110.0 && dist < 260.0 && input.energy > 45.0 {
            want_dash = true;
        }
    } else if matches!(personality, HousePersonality::CrownHunter) && input.leader_angle.is_finite() {
        desired_x += input.leader_angle.cos() * 1.5;
        desired_y += input.leader_angle.sin() * 1.5;
    } else {
        let phase = (input.tick as f32) * 0.015 + (seed as f32) * 1.7;
        let target_x = center + phase.cos() * 340.0;
        let target_y = center + phase.sin() * 340.0;
        let dx = target_x - input.x;
        let dy = target_y - input.y;
        let len = dx.hypot(dy).max(1.0);
        desired_x += (dx / len) * 1.1;
        desired_y += (dy / len) * 1.1;
    }

    // Retreat into nearest stealth nebula when low on energy
    if input.energy < 65.0 && matches!(personality, HousePersonality::Vulture | HousePersonality::Scavenger | HousePersonality::Kiter) {
        let nd = (input.nearest_nebula.x - input.x).hypot(input.nearest_nebula.y - input.y).max(1.0);
        if nd > input.nearest_nebula.r * 0.5 && nd < 650.0 {
            desired_x += ((input.nearest_nebula.x - input.x) / nd) * 2.2;
            desired_y += ((input.nearest_nebula.y - input.y) / nd) * 2.2;
        }
    }

    // Steer smoothly around nearest reflective pillar
    let px = input.x - input.nearest_pillar.x;
    let py = input.y - input.nearest_pillar.y;
    let pd = px.hypot(py);
    let safe_pillar = input.nearest_pillar.r + input.radius + 36.0;
    if pd > 0.1 && pd < safe_pillar {
        let push = (safe_pillar - pd) / safe_pillar * 3.8;
        desired_x += (px / pd) * push;
        desired_y += (py / pd) * push;
    }

    // Smooth continuous wall repulsion (avoids step-boundary oscillation near corner orbs)
    let wall_margin = 75.0;
    if input.x < wall_margin {
        let t = (wall_margin - input.x) / wall_margin;
        desired_x += t * t * 3.2;
    } else if input.x > ARENA_SIZE - wall_margin {
        let t = (input.x - (ARENA_SIZE - wall_margin)) / wall_margin;
        desired_x -= t * t * 3.2;
    }
    if input.y < wall_margin {
        let t = (wall_margin - input.y) / wall_margin;
        desired_y += t * t * 3.2;
    } else if input.y > ARENA_SIZE - wall_margin {
        let t = (input.y - (ARENA_SIZE - wall_margin)) / wall_margin;
        desired_y -= t * t * 3.2;
    }

    // Prevent getting pinned in corners when fleeing: add gentle center drift if near edge
    let edge_dist = input
        .x
        .min(ARENA_SIZE - input.x)
        .min(input.y)
        .min(ARENA_SIZE - input.y);
    if edge_dist < 130.0 {
        let to_cx = center - input.x;
        let to_cy = center - input.y;
        let clen = to_cx.hypot(to_cy).max(1.0);
        desired_x += (to_cx / clen) * 0.65;
        desired_y += (to_cy / clen) * 0.65;
    }

    desired_x += dodge_x;
    desired_y += dodge_y;
    if urgent_dodge && input.energy > 45.0 {
        want_dash = true;
        want_charge = false;
    }

    let move_angle = if desired_x.hypot(desired_y) > 0.05 {
        desired_y.atan2(desired_x)
    } else {
        (center - input.y).atan2(center - input.x)
    };

    BotDecision {
        move_angle,
        move_speed: 1.0,
        aim_angle,
        fire: want_fire,
        dash: want_dash,
        charge: want_charge,
    }
}
