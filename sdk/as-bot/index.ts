// AI Arena AssemblyScript WASM Bot Starter (ABI v4)
// Run: npm install && npm run build -> build/my_bot.wasm

const MAILBOX_SIZE = 4096;
const OUT_OFFSET = 1536;
const ACTION_FIRE: u32 = 1 << 0;
const ACTION_DASH: u32 = 1 << 1;
const ACTION_CHARGE: u32 = 1 << 2;

const mailbox = new StaticArray<u8>(MAILBOX_SIZE);
const BASE: usize = changetype<usize>(mailbox);

export function abi_version(): u32 {
  return 4;
}

export function mailbox_ptr(): i32 {
  return BASE as i32;
}

function readU32(offset: usize): u32 {
  return load<u32>(BASE + offset);
}

function readF32(offset: usize): f32 {
  return load<f32>(BASE + offset);
}

// ABI v4 extended battlefield readers (offsets 1600..3488)
function enemyWeaponId(idx: usize): u32 { return readU32(1664 + idx * 32); }
function bulletWeaponId(idx: usize): u32 { return readU32(2176 + idx * 32); }
function bulletDamage(idx: usize): f32 { return readF32(2176 + idx * 32 + 4); }
function bulletPctDamage(idx: usize): f32 { return readF32(2176 + idx * 32 + 8); }
function vortexCount(): u32 { return readU32(1660); }

function writeOutput(
  moveAngle: f32,
  moveSpeed: f32,
  aimAngle: f32,
  fire: bool,
  dash: bool,
  charge: bool,
): void {
  let actions: u32 = 0;
  if (fire) actions |= ACTION_FIRE;
  if (dash) actions |= ACTION_DASH;
  if (charge) actions |= ACTION_CHARGE;
  store<f32>(BASE + OUT_OFFSET, moveAngle);
  store<f32>(BASE + OUT_OFFSET + 4, moveSpeed);
  store<f32>(BASE + OUT_OFFSET + 8, aimAngle);
  store<u32>(BASE + OUT_OFFSET + 12, actions);
}

export function tick(): void {
  const frame = readU32(0);
  const myX = readF32(4);
  const myY = readF32(8);
  const myEnergy = readF32(20);
  const myRadius = readF32(24);
  const shield = readF32(36);
  const arenaSize = readF32(40);
  const leaderAngle = readF32(44);
  const enemyCount = readU32(48);
  const bulletCount = readU32(52);
  const orbCount = readU32(56);
  const chargeProgress = readF32(60);

  const airdropState = readU32(1352);
  const airdropX = readF32(1356);
  const airdropY = readF32(1360);
  const pillarX = readF32(1368);
  const pillarY = readF32(1372);
  const pillarR = readF32(1376);
  const nebulaX = readF32(1380);
  const nebulaY = readF32(1384);
  const myWeapon = readU32(1392);
  const weaponPickupCount = readU32(1400);

  let dx: f32 = 0.0;
  let dy: f32 = 0.0;
  let aim: f32 = Mathf.atan2(arenaSize * 0.5 - myY, arenaSize * 0.5 - myX);
  let fire = false;
  let dash = false;
  let charge = false;

  if (myWeapon == 0 && weaponPickupCount > 0) {
    const wx = readF32(1408);
    const wy = readF32(1412);
    const wd = Mathf.max(Mathf.hypot(wx - myX, wy - myY), 1.0);
    if (wd < 440.0) {
      dx += ((wx - myX) / wd) * 2.1;
      dy += ((wy - myY) / wd) * 2.1;
    }
  }

  if (airdropState > 0) {
    const adDist = Mathf.max(Mathf.hypot(airdropX - myX, airdropY - myY), 1.0);
    if (adDist < 820.0) {
      if (adDist > 160.0) {
        dx += ((airdropX - myX) / adDist) * 1.8;
        dy += ((airdropY - myY) / adDist) * 1.8;
      }
      if (airdropState == 2 && adDist < 420.0 && myEnergy > 40.0 && shield <= 0.0) {
        aim = Mathf.atan2(airdropY - myY, airdropX - myX);
        if (myEnergy > 75.0) charge = true;
        else fire = true;
      }
    }
  }

  // 1. Dodge incoming bullets
  for (let i: u32 = 0; i < bulletCount; i++) {
    const base: usize = 576 + (i as usize) * 16;
    const bx = readF32(base);
    const by = readF32(base + 4);
    const bvx = readF32(base + 8);
    const bvy = readF32(base + 12);
    const rx = myX - bx;
    const ry = myY - by;
    const speedSq = bvx * bvx + bvy * bvy;
    if (speedSq < 1.0) continue;

    const t = (rx * bvx + ry * bvy) / speedSq;
    if (t > 0.0 && t < 0.45) {
      const miss = Mathf.hypot(myX - (bx + bvx * t), myY - (by + bvy * t));
      if (miss < myRadius + 28.0) {
        const perpX = -bvy;
        const perpY = bvx;
        const side: f32 = rx * perpX + ry * perpY >= 0.0 ? 1.0 : -1.0;
        const inv = 1.0 / Mathf.sqrt(speedSq);
        dx += perpX * inv * side * 3.5;
        dy += perpY * inv * side * 3.5;
        if (t < 0.2 && myEnergy > 45.0) {
          dash = true;
          charge = false;
        }
      }
    }
  }

  // 2. Engage nearest hostile unit (skip ally where is_ally == 1)
  let foundHostile = false;
  for (let i: u32 = 0; i < enemyCount; i++) {
    const base: usize = 64 + (i as usize) * 32;
    const ex = readF32(base);
    const ey = readF32(base + 4);
    const evx = readF32(base + 8);
    const evy = readF32(base + 12);
    const eEnergy = readF32(base + 16);
    const isAlly = readU32(base + 28) != 0;

    if (isAlly) {
      const ad = Mathf.max(Mathf.hypot(ex - myX, ey - myY), 1.0);
      if (ad < 120.0) {
        dx -= ((ex - myX) / ad) * 1.1;
        dy -= ((ey - myY) / ad) * 1.1;
      }
      continue;
    }

    if (!foundHostile) {
      foundHostile = true;
      const dist = Mathf.max(Mathf.hypot(ex - myX, ey - myY), 1.0);
      let projSpeed: f32 = 580.0;
      if (myWeapon == 2) projSpeed = 1180.0;
      else if (myWeapon == 8) projSpeed = 860.0;
      else if (myWeapon == 14) projSpeed = 780.0;
      else if (myWeapon == 11) projSpeed = 740.0;
      else if (myWeapon == 7) projSpeed = 720.0;
      else if (myWeapon == 1) projSpeed = 640.0;
      else if (myWeapon == 10) projSpeed = 620.0;
      else if (myWeapon == 5) projSpeed = 560.0;
      else if (myWeapon == 6) projSpeed = 460.0;
      else if (myWeapon == 4) projSpeed = 420.0;
      else if (myWeapon == 3) projSpeed = 360.0;
      else if (myWeapon == 13) projSpeed = 340.0;
      const lead = Mathf.min(dist / projSpeed, 0.6);
      aim = Mathf.atan2(ey + evy * lead - myY, ex + evx * lead - myX);

      let maxRange: f32 = 440.0;
      if (myWeapon == 1) maxRange = 300.0;
      else if (myWeapon == 9) maxRange = 280.0;
      else if (myWeapon == 12) maxRange = 360.0;
      else if (myWeapon == 2) maxRange = 820.0;
      else if (myWeapon == 8) maxRange = 640.0;
      else if (myWeapon == 10) maxRange = 620.0;
      else if (myWeapon == 3 || myWeapon == 7 || myWeapon == 11 || myWeapon == 14) maxRange = 540.0;
      else if (myWeapon == 4 || myWeapon == 5 || myWeapon == 6 || myWeapon == 13) maxRange = 460.0;

      if (dist < maxRange && myEnergy > 35.0 && shield <= 0.0) {
        if (myWeapon == 0 && myEnergy > 95.0 && dist > 200.0 && (chargeProgress > 0.0 || frame % 36 < 16)) {
          charge = true;
          fire = false;
        } else {
          fire = true;
        }
      }

      const ux = (ex - myX) / dist;
      const uy = (ey - myY) / dist;
      const strafe: f32 = ((frame / 40) & 1) == 0 ? 1.0 : -1.0;
      let idealDist: f32 = 240.0;
      if (myWeapon == 1 || myWeapon == 9) idealDist = 130.0;
      else if (myWeapon == 2 || myWeapon == 8) idealDist = 520.0;
      else if (myWeapon == 12) idealDist = 180.0;
      const radial: f32 = dist < idealDist ? -1.1 : 0.9;
      dx += ux * radial - uy * strafe * 1.1;
      dy += uy * radial + ux * strafe * 1.1;

      if ((eEnergy < 70.0 || myWeapon == 1 || myWeapon == 9) && dist < 260.0 && myEnergy > 75.0) {
        dash = true;
      }
    }
  }

  // 3. Prioritize high-value nearby orbs
  let bestScore: f32 = 0.0;
  let bestOx: f32 = 0.0;
  let bestOy: f32 = 0.0;
  for (let i: u32 = 0; i < orbCount; i++) {
    const base: usize = 960 + (i as usize) * 12;
    const ox = readF32(base);
    const oy = readF32(base + 4);
    const ov = readF32(base + 8);
    const score = ov / (Mathf.hypot(ox - myX, oy - myY) + 45.0);
    if (score > bestScore) {
      bestScore = score;
      bestOx = ox;
      bestOy = oy;
    }
  }
  if (bestScore > 0.0) {
    const d = Mathf.max(Mathf.hypot(bestOx - myX, bestOy - myY), 1.0);
    dx += ((bestOx - myX) / d) * 1.6;
    dy += ((bestOy - myY) / d) * 1.6;
  } else if (!isNaN(leaderAngle)) {
    dx += Mathf.cos(leaderAngle) * 1.2;
    dy += Mathf.sin(leaderAngle) * 1.2;
  }

  // 4. Retreat to stealth nebula when low, smoothly avoid pillars & walls
  if (myEnergy < 60.0) {
    const nd = Mathf.max(Mathf.hypot(nebulaX - myX, nebulaY - myY), 1.0);
    if (nd > 80.0 && nd < 650.0) {
      dx += ((nebulaX - myX) / nd) * 2.0;
      dy += ((nebulaY - myY) / nd) * 2.0;
    }
  }
  const pd = Mathf.hypot(myX - pillarX, myY - pillarY);
  const safeP = pillarR + myRadius + 36.0;
  if (pd > 0.1 && pd < safeP) {
    const push = ((safeP - pd) / safeP) * 3.8;
    dx += ((myX - pillarX) / pd) * push;
    dy += ((myY - pillarY) / pd) * push;
  }

  const wallMargin: f32 = 75.0;
  if (myX < wallMargin) {
    const t = (wallMargin - myX) / wallMargin;
    dx += t * t * 3.2;
  } else if (myX > arenaSize - wallMargin) {
    const t = (myX - (arenaSize - wallMargin)) / wallMargin;
    dx -= t * t * 3.2;
  }
  if (myY < wallMargin) {
    const t = (wallMargin - myY) / wallMargin;
    dy += t * t * 3.2;
  } else if (myY > arenaSize - wallMargin) {
    const t = (myY - (arenaSize - wallMargin)) / wallMargin;
    dy -= t * t * 3.2;
  }

  const moveAngle = Mathf.hypot(dx, dy) > 0.05 ? Mathf.atan2(dy, dx) : aim;
  writeOutput(moveAngle, 1.0, aim, fire, dash, charge);
}
