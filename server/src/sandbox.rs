use wasmtime::{
    Config, Engine, Instance, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};

use crate::protocol::{
    ACTION_CHARGE, ACTION_DASH, ACTION_FIRE, ARENA_SIZE, BotDecision, BotVisionInput,
    CENTER_ZONE_RADIUS, CURRENT_ABI_VERSION, FUEL_PER_TICK, MAILBOX_INPUT_OFFSET,
    MAILBOX_MIN_MEMORY, MAILBOX_OUTPUT_OFFSET, MAILBOX_V2_WRITE_LEN, MAILBOX_V3_WRITE_LEN,
    MAILBOX_V4_EXT_OFFSET, MAILBOX_V4_MIN_MEMORY, MAILBOX_V4_WRITE_LEN, MAX_BOT_MEMORY_BYTES,
    MAX_VISIBLE_BULLETS, MAX_VISIBLE_ENEMIES, MAX_VISIBLE_ORBS, MAX_VISIBLE_VORTICES,
    MAX_VISIBLE_WEAPON_PICKUPS, MAX_WASM_BYTES, MIN_SUPPORTED_ABI_VERSION, VisiblePillar,
    arena_nebulae, arena_pillars,
};

struct SandboxState {
    limits: StoreLimits,
}

pub struct WasmSandboxEngine {
    engine: Engine,
}

pub struct WasmBotInstance {
    store: Store<SandboxState>,
    memory: Memory,
    mailbox_base: usize,
    abi_version: u32,
    tick_fn: TypedFunc<(), ()>,
}

impl WasmSandboxEngine {
    pub fn new() -> Result<Self, String> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).map_err(|err| format!("初始化 WASM 引擎失败: {err}"))?;
        Ok(Self { engine })
    }

    pub fn validate_and_instantiate(&self, wasm_bytes: &[u8]) -> Result<WasmBotInstance, String> {
        if wasm_bytes.is_empty() {
            return Err("上传的 .wasm 文件为空".to_string());
        }
        if wasm_bytes.len() > MAX_WASM_BYTES {
            return Err(format!(
                ".wasm 文件超过体积上限（最大 {} KB）",
                MAX_WASM_BYTES / 1024
            ));
        }

        let module = Module::new(&self.engine, wasm_bytes)
            .map_err(|err| format!("WASM 字节码编译校验失败: {err}"))?;

        if module.imports().len() > 0 {
            let names: Vec<String> = module
                .imports()
                .take(3)
                .map(|imp| format!("{}.{}", imp.module(), imp.name()))
                .collect();
            return Err(format!(
                "沙盒安全限制：不允许依赖外部导入函数 ({})，请使用纯无依赖编译目标",
                names.join(", ")
            ));
        }

        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_BOT_MEMORY_BYTES)
            .tables(4)
            .instances(1)
            .build();
        let mut store = Store::new(&self.engine, SandboxState { limits });
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(FUEL_PER_TICK)
            .map_err(|err| format!("配置算力配额失败: {err}"))?;

        let instance = Instance::new(&mut store, &module, &[])
            .map_err(|err| format!("实例化失败（可能超过 2MB 内存限制或 start 函数崩溃）: {err}"))?;

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| "缺少必需导出 `memory`".to_string())?;

        if memory.data_size(&store) < MAILBOX_MIN_MEMORY {
            return Err(format!(
                "线性内存太小（至少需要 {} 字节，即至少 1 页 64KB）",
                MAILBOX_MIN_MEMORY
            ));
        }

        let tick_fn = instance
            .get_typed_func::<(), ()>(&mut store, "tick")
            .map_err(|_| "缺少必需导出函数 `tick() -> ()`".to_string())?;

        let abi_version = match instance.get_typed_func::<(), i32>(&mut store, "abi_version") {
            Ok(ver_fn) => {
                let raw = ver_fn
                    .call(&mut store, ())
                    .map_err(|err| format!("调用 `abi_version()` 失败: {err}"))?;
                if raw < 0 {
                    return Err("`abi_version()` 返回了非法负数".to_string());
                }
                raw as u32
            }
            Err(_) => MIN_SUPPORTED_ABI_VERSION,
        };

        if abi_version < MIN_SUPPORTED_ABI_VERSION || abi_version > CURRENT_ABI_VERSION {
            return Err(format!(
                "不支持的协议版本 ABI v{abi_version}（当前服务器支持 v{MIN_SUPPORTED_ABI_VERSION} ~ v{CURRENT_ABI_VERSION}）"
            ));
        }

        let required_memory = mailbox_size_for_abi(abi_version);
        let mailbox_base = match instance.get_typed_func::<(), i32>(&mut store, "mailbox_ptr") {
            Ok(ptr_fn) => {
                let raw = ptr_fn
                    .call(&mut store, ())
                    .map_err(|err| format!("调用 `mailbox_ptr()` 失败: {err}"))?;
                if raw < 0 {
                    return Err("`mailbox_ptr()` 返回了负数地址".to_string());
                }
                raw as usize
            }
            Err(_) => MAILBOX_INPUT_OFFSET,
        };

        let mem_size = memory.data_size(&store);
        if mailbox_base.saturating_add(required_memory) > mem_size {
            return Err(format!(
                "信箱内存越界（ABI v{abi_version} 需要 {required_memory} 字节，地址 {mailbox_base} 超出内存 {mem_size} 字节）"
            ));
        }

        let mut bot = WasmBotInstance {
            store,
            memory,
            mailbox_base,
            abi_version,
            tick_fn,
        };

        // Run a dry-run tick with dummy state so broken bots are rejected before entering the arena.
        let dry_run_input = BotVisionInput {
            tick: 1,
            self_id: 1,
            x: ARENA_SIZE * 0.5,
            y: ARENA_SIZE * 0.5,
            vx: 0.0,
            vy: 0.0,
            energy: 100.0,
            radius: 25.5,
            fire_cooldown: 0.0,
            dash_cooldown: 0.0,
            shield_remaining: 3.0,
            leader_angle: f32::NAN,
            charge_progress: 0.0,
            stealthed: false,
            revealed: false,
            airdrop_state: 0,
            airdrop_x: 0.0,
            airdrop_y: 0.0,
            airdrop_value: 0.0,
            nearest_pillar: arena_pillars()[0],
            nearest_nebula: arena_nebulae()[0],
            weapon_id: 0,
            weapon_ammo: 0,
            weapon_ttl: 0.0,
            weapon_level: 1,
            kill_streak: 0,
            combat_grace: 0.0,
            dash_timer: 0.0,
            orbit_ready_count: 0,
            max_speed: 377.0,
            accel: 1056.0,
            center_x: ARENA_SIZE * 0.5,
            center_y: ARENA_SIZE * 0.5,
            center_radius: CENTER_ZONE_RADIUS,
            next_center_x: f32::NAN,
            next_center_y: f32::NAN,
            center_shift_timer: 80.0,
            pillars: arena_pillars().map(|p| VisiblePillar {
                x: p.x,
                y: p.y,
                r: p.r,
                vx: 0.0,
                vy: 0.0,
            }),
            nebulae: arena_nebulae(),
            vortices: Vec::new(),
            weapon_pickups: Vec::new(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            orbs: Vec::new(),
        };
        bot.run_tick(&dry_run_input)
            .map_err(|err| format!("上线安检试跑失败: {err}"))?;

        Ok(bot)
    }
}

impl WasmBotInstance {
    pub fn abi_version(&self) -> u32 {
        self.abi_version
    }

    pub fn run_tick(&mut self, input: &BotVisionInput) -> Result<BotDecision, String> {
        let mut buffer = [0u8; MAILBOX_V4_WRITE_LEN];
        write_input_mailbox(&mut buffer, input, self.abi_version);

        // Write only up to the byte range defined by this bot's declared ABI version.
        let base_input_len = if self.abi_version >= 3 {
            MAILBOX_V3_WRITE_LEN
        } else {
            MAILBOX_V2_WRITE_LEN
        };
        self.memory
            .write(&mut self.store, self.mailbox_base, &buffer[..base_input_len])
            .map_err(|err| format!("写入视野信箱失败: {err}"))?;
        if self.abi_version >= 4 {
            self.memory
                .write(
                    &mut self.store,
                    self.mailbox_base + MAILBOX_V4_EXT_OFFSET,
                    &buffer[MAILBOX_V4_EXT_OFFSET..MAILBOX_V4_WRITE_LEN],
                )
                .map_err(|err| format!("写入 ABI v4 扩展信箱失败: {err}"))?;
        }
        self.memory
            .write(
                &mut self.store,
                self.mailbox_base + MAILBOX_OUTPUT_OFFSET,
                &[0u8; 16],
            )
            .map_err(|err| format!("重置指令信箱失败: {err}"))?;

        self.store
            .set_fuel(FUEL_PER_TICK)
            .map_err(|err| format!("重置油票配额失败: {err}"))?;

        if let Err(err) = self.tick_fn.call(&mut self.store, ()) {
            let remaining = self.store.get_fuel().unwrap_or(0);
            if remaining == 0 {
                return Err(format!(
                    "算力超限（超过每帧 {} 指令油票，疑似死循环或计算过重）",
                    FUEL_PER_TICK
                ));
            }
            return Err(format!("运行时崩溃: {err}"));
        }

        let mut out = [0u8; 16];
        self.memory
            .read(
                &self.store,
                self.mailbox_base + MAILBOX_OUTPUT_OFFSET,
                &mut out,
            )
            .map_err(|err| format!("读取指令信箱失败: {err}"))?;

        let move_angle = read_finite_f32(&out[0..4], 0.0);
        let move_speed = read_finite_f32(&out[4..8], 0.0).clamp(0.0, 1.0);
        let aim_angle = read_finite_f32(&out[8..12], move_angle);
        let actions = u32::from_le_bytes([out[12], out[13], out[14], out[15]]);

        Ok(BotDecision {
            move_angle,
            move_speed,
            aim_angle,
            fire: (actions & ACTION_FIRE) != 0,
            dash: (actions & ACTION_DASH) != 0,
            charge: (actions & ACTION_CHARGE) != 0,
        })
    }
}

fn mailbox_size_for_abi(abi_version: u32) -> usize {
    match abi_version {
        2 | 3 => MAILBOX_MIN_MEMORY,
        _ => MAILBOX_V4_MIN_MEMORY,
    }
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_f32(buf: &mut [u8], offset: usize, value: f32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_finite_f32(slice: &[u8], fallback: f32) -> f32 {
    let val = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
    if val.is_finite() { val } else { fallback }
}

fn write_input_mailbox(buf: &mut [u8], input: &BotVisionInput, abi_version: u32) {
    let enemy_count = input.enemies.len().min(MAX_VISIBLE_ENEMIES);
    let bullet_count = input.bullets.len().min(MAX_VISIBLE_BULLETS);
    let orb_count = input.orbs.len().min(MAX_VISIBLE_ORBS);

    write_u32(buf, 0, input.tick);
    write_f32(buf, 4, input.x);
    write_f32(buf, 8, input.y);
    write_f32(buf, 12, input.vx);
    write_f32(buf, 16, input.vy);
    write_f32(buf, 20, input.energy);
    write_f32(buf, 24, input.radius);
    write_f32(buf, 28, input.fire_cooldown);
    write_f32(buf, 32, input.dash_cooldown);
    write_f32(buf, 36, input.shield_remaining);
    write_f32(buf, 40, ARENA_SIZE);
    write_f32(buf, 44, input.leader_angle);
    write_u32(buf, 48, enemy_count as u32);
    write_u32(buf, 52, bullet_count as u32);
    write_u32(buf, 56, orb_count as u32);
    write_f32(buf, 60, input.charge_progress);

    let mut offset = 64;
    for enemy in input.enemies.iter().take(enemy_count) {
        write_f32(buf, offset, enemy.x);
        write_f32(buf, offset + 4, enemy.y);
        write_f32(buf, offset + 8, enemy.vx);
        write_f32(buf, offset + 12, enemy.vy);
        write_f32(buf, offset + 16, enemy.energy);
        write_f32(buf, offset + 20, enemy.radius);
        write_u32(buf, offset + 24, enemy.bot_id);
        write_u32(buf, offset + 28, if enemy.is_ally { 1 } else { 0 });
        offset += 32;
    }

    offset = 576;
    for bullet in input.bullets.iter().take(bullet_count) {
        write_f32(buf, offset, bullet.x);
        write_f32(buf, offset + 4, bullet.y);
        write_f32(buf, offset + 8, bullet.vx);
        write_f32(buf, offset + 12, bullet.vy);
        offset += 16;
    }

    offset = 960;
    for orb in input.orbs.iter().take(orb_count) {
        write_f32(buf, offset, orb.x);
        write_f32(buf, offset + 4, orb.y);
        write_f32(buf, offset + 8, orb.value);
        offset += 12;
    }

    let mut flags = 0u32;
    if input.stealthed {
        flags |= 1 << 0;
    }
    if input.revealed {
        flags |= 1 << 1;
    }
    write_u32(buf, 1344, input.self_id);
    write_u32(buf, 1348, flags);
    write_u32(buf, 1352, input.airdrop_state);
    write_f32(buf, 1356, input.airdrop_x);
    write_f32(buf, 1360, input.airdrop_y);
    write_f32(buf, 1364, input.airdrop_value);
    write_f32(buf, 1368, input.nearest_pillar.x);
    write_f32(buf, 1372, input.nearest_pillar.y);
    write_f32(buf, 1376, input.nearest_pillar.r);
    write_f32(buf, 1380, input.nearest_nebula.x);
    write_f32(buf, 1384, input.nearest_nebula.y);
    write_f32(buf, 1388, input.nearest_nebula.r);

    if abi_version >= 3 {
        let pickup_count = input.weapon_pickups.len().min(MAX_VISIBLE_WEAPON_PICKUPS);
        write_u32(buf, 1392, input.weapon_id);
        write_u32(buf, 1396, input.weapon_ammo);
        write_u32(buf, 1400, pickup_count as u32);
        write_f32(buf, 1404, input.weapon_ttl);

        let mut offset = 1408;
        for pickup in input.weapon_pickups.iter().take(pickup_count) {
            write_f32(buf, offset, pickup.x);
            write_f32(buf, offset + 4, pickup.y);
            write_u32(buf, offset + 8, pickup.weapon_id);
            write_f32(buf, offset + 12, pickup.ttl);
            offset += 16;
        }
    }

    if abi_version >= 4 {
        let vortex_count = input.vortices.len().min(MAX_VISIBLE_VORTICES);
        write_u32(buf, 1600, input.weapon_level);
        write_u32(buf, 1604, input.kill_streak);
        write_f32(buf, 1608, input.combat_grace);
        write_f32(buf, 1612, input.dash_timer);
        write_u32(buf, 1616, input.orbit_ready_count);
        write_f32(buf, 1620, input.max_speed);
        write_f32(buf, 1624, input.accel);
        write_f32(buf, 1628, input.center_x);
        write_f32(buf, 1632, input.center_y);
        write_f32(buf, 1636, input.center_radius);
        write_f32(buf, 1640, input.next_center_x);
        write_f32(buf, 1644, input.next_center_y);
        write_f32(buf, 1648, input.center_shift_timer);
        write_u32(buf, 1652, input.pillars.len() as u32);
        write_u32(buf, 1656, input.nebulae.len() as u32);
        write_u32(buf, 1660, vortex_count as u32);

        let mut offset = 1664;
        for enemy in input.enemies.iter().take(enemy_count) {
            write_u32(buf, offset, enemy.weapon_id);
            write_u32(buf, offset + 4, enemy.weapon_level);
            write_f32(buf, offset + 8, enemy.aim_angle);
            write_f32(buf, offset + 12, enemy.shield_remaining);
            write_f32(buf, offset + 16, enemy.charge_progress);
            write_u32(buf, offset + 20, enemy.kill_streak);
            write_u32(buf, offset + 24, enemy.orbit_ready_count);
            write_u32(buf, offset + 28, enemy.status_flags);
            offset += 32;
        }

        offset = 2176;
        for bullet in input.bullets.iter().take(bullet_count) {
            write_u32(buf, offset, bullet.weapon_id);
            write_f32(buf, offset + 4, bullet.damage);
            write_f32(buf, offset + 8, bullet.pct_damage);
            write_f32(buf, offset + 12, bullet.radius);
            write_f32(buf, offset + 16, bullet.ttl);
            write_f32(buf, offset + 20, bullet.aoe_radius);
            write_u32(buf, offset + 24, bullet.owner_bot_id);
            write_u32(buf, offset + 28, bullet.flags);
            offset += 32;
        }

        offset = 2944;
        for pillar in &input.pillars {
            write_f32(buf, offset, pillar.x);
            write_f32(buf, offset + 4, pillar.y);
            write_f32(buf, offset + 8, pillar.r);
            write_f32(buf, offset + 12, pillar.vx);
            write_f32(buf, offset + 16, pillar.vy);
            offset += 20;
        }

        offset = 3104;
        for nebula in &input.nebulae {
            write_f32(buf, offset, nebula.x);
            write_f32(buf, offset + 4, nebula.y);
            write_f32(buf, offset + 8, nebula.r);
            offset += 12;
        }

        offset = 3152;
        for vortex in input.vortices.iter().take(vortex_count) {
            write_f32(buf, offset, vortex.x);
            write_f32(buf, offset + 4, vortex.y);
            write_f32(buf, offset + 8, vortex.r);
            write_f32(buf, offset + 12, vortex.ttl);
            write_f32(buf, offset + 16, vortex.dps);
            write_u32(buf, offset + 20, vortex.kind);
            write_u32(buf, offset + 24, vortex.owner_bot_id);
            offset += 28;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(tick: u32) -> BotVisionInput {
        BotVisionInput {
            tick,
            self_id: 42,
            x: 1200.0,
            y: 1200.0,
            vx: 0.0,
            vy: 0.0,
            energy: 100.0,
            radius: 25.5,
            fire_cooldown: 0.0,
            dash_cooldown: 0.0,
            shield_remaining: 0.0,
            leader_angle: 1.0,
            charge_progress: 0.0,
            stealthed: false,
            revealed: false,
            airdrop_state: 0,
            airdrop_x: 0.0,
            airdrop_y: 0.0,
            airdrop_value: 0.0,
            nearest_pillar: arena_pillars()[0],
            nearest_nebula: arena_nebulae()[0],
            weapon_id: 2,
            weapon_ammo: 5,
            weapon_ttl: 18.5,
            weapon_level: 3,
            kill_streak: 4,
            combat_grace: 2.5,
            dash_timer: 0.0,
            orbit_ready_count: 2,
            max_speed: 350.0,
            accel: 980.0,
            center_x: 3200.0,
            center_y: 3200.0,
            center_radius: CENTER_ZONE_RADIUS,
            next_center_x: 2400.0,
            next_center_y: 2600.0,
            center_shift_timer: 6.5,
            pillars: arena_pillars().map(|p| VisiblePillar {
                x: p.x,
                y: p.y,
                r: p.r,
                vx: 12.0,
                vy: -8.0,
            }),
            nebulae: arena_nebulae(),
            vortices: Vec::new(),
            weapon_pickups: Vec::new(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            orbs: Vec::new(),
        }
    }

    #[test]
    fn valid_wasm_reads_and_writes_mailbox() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "mailbox_ptr") (result i32) (i32.const 1024))
              (func (export "tick")
                (f32.store offset=2560 (i32.const 0) (f32.const 1.25))
                (f32.store offset=2564 (i32.const 0) (f32.const 0.8))
                (f32.store offset=2568 (i32.const 0) (f32.const -0.5))
                (i32.store offset=2572 (i32.const 0) (i32.const 3))
              )
            )
            "#,
        )
        .unwrap();

        let mut bot = engine.validate_and_instantiate(&wasm).unwrap();
        let dec = bot.run_tick(&sample_input(2)).unwrap();
        assert!((dec.move_angle - 1.25).abs() < 1e-5);
        assert!((dec.move_speed - 0.8).abs() < 1e-5);
        assert!((dec.aim_angle + 0.5).abs() < 1e-5);
        assert!(dec.fire && dec.dash);
    }

    #[test]
    fn infinite_loop_is_terminated_by_fuel_limit() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "tick")
                (if (i32.gt_u (i32.load (i32.const 0)) (i32.const 1))
                  (then (loop $inf (br $inf)))
                )
              )
            )
            "#,
        )
        .unwrap();

        let mut bot = engine.validate_and_instantiate(&wasm).unwrap();
        let err = bot.run_tick(&sample_input(2)).unwrap_err();
        assert!(err.contains("算力超限"), "unexpected error: {err}");
    }

    #[test]
    fn runtime_trap_is_contained_without_crashing_host() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "tick")
                (if (i32.gt_u (i32.load (i32.const 0)) (i32.const 1))
                  (then (unreachable))
                )
              )
            )
            "#,
        )
        .unwrap();

        let mut bot = engine.validate_and_instantiate(&wasm).unwrap();
        let err = bot.run_tick(&sample_input(2)).unwrap_err();
        assert!(err.contains("运行时崩溃"), "unexpected error: {err}");
    }

    #[test]
    fn external_imports_are_rejected_at_upload() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (import "env" "steal_files" (func $steal))
              (memory (export "memory") 1)
              (func (export "tick") (call $steal))
            )
            "#,
        )
        .unwrap();

        let err = engine.validate_and_instantiate(&wasm).err().unwrap();
        assert!(err.contains("不允许依赖外部导入函数"), "unexpected error: {err}");
    }

    #[test]
    fn excessive_memory_declaration_is_rejected() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 64)
              (func (export "tick"))
            )
            "#,
        )
        .unwrap();

        let err = engine.validate_and_instantiate(&wasm).err().unwrap();
        assert!(err.contains("实例化失败"), "unexpected error: {err}");
    }

    #[test]
    fn abi_version_handshake_validates_supported_and_rejects_unknown() {
        let engine = WasmSandboxEngine::new().unwrap();
        let valid_v2 = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "abi_version") (result i32) (i32.const 2))
              (func (export "tick"))
            )
            "#,
        )
        .unwrap();
        let bot = engine.validate_and_instantiate(&valid_v2).unwrap();
        assert_eq!(bot.abi_version(), 2);

        let valid_v3 = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "abi_version") (result i32) (i32.const 3))
              (func (export "tick")
                (f32.store offset=1536 (i32.const 0)
                  (f32.convert_i32_u (i32.load offset=1392 (i32.const 0))))
                (f32.store offset=1540 (i32.const 0) (f32.const 1.0))
              )
            )
            "#,
        )
        .unwrap();
        let mut bot_v3 = engine.validate_and_instantiate(&valid_v3).unwrap();
        assert_eq!(bot_v3.abi_version(), 3);
        let dec = bot_v3.run_tick(&sample_input(2)).unwrap();
        assert!((dec.move_angle - 2.0).abs() < 1e-5);

        let unsupported_v99 = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "abi_version") (result i32) (i32.const 99))
              (func (export "tick"))
            )
            "#,
        )
        .unwrap();
        let err = engine.validate_and_instantiate(&unsupported_v99).err().unwrap();
        assert!(err.contains("不支持的协议版本"), "unexpected error: {err}");
    }

    #[test]
    fn abi_v4_exposes_enemy_weapon_bullet_damage_and_world_fields() {
        let engine = WasmSandboxEngine::new().unwrap();
        let wasm = wat::parse_str(
            r#"
            (module
              (memory (export "memory") 1)
              (func (export "abi_version") (result i32) (i32.const 4))
              (func (export "mailbox_ptr") (result i32) (i32.const 0))
              (func (export "tick")
                ;; move_angle = enemy[0].weapon_id as f32 (offset 1664)
                (f32.store offset=1536 (i32.const 0)
                  (f32.convert_i32_u (i32.load offset=1664 (i32.const 0))))
                ;; move_speed = 1.0
                (f32.store offset=1540 (i32.const 0) (f32.const 1.0))
                ;; aim_angle = bullet[0].damage (offset 2180)
                (f32.store offset=1544 (i32.const 0)
                  (f32.load offset=2180 (i32.const 0)))
                ;; actions = 1 if bullet[0].weapon_id == 2 && vortex_count == 1
                (i32.store offset=1548 (i32.const 0)
                  (i32.and
                    (i32.eq (i32.load offset=2176 (i32.const 0)) (i32.const 2))
                    (i32.eq (i32.load offset=1660 (i32.const 0)) (i32.const 1))))
              )
            )
            "#,
        )
        .unwrap();

        let mut bot = engine.validate_and_instantiate(&wasm).unwrap();
        assert_eq!(bot.abi_version(), 4);
        let mut input = sample_input(10);
        input.enemies.push(crate::protocol::VisibleEnemy {
            x: 1300.0,
            y: 1200.0,
            vx: 80.0,
            vy: -40.0,
            energy: 500.0,
            radius: 30.0,
            bot_id: 99,
            is_ally: false,
            weapon_id: 8,
            weapon_level: 3,
            aim_angle: 0.5,
            shield_remaining: 0.0,
            charge_progress: 0.0,
            kill_streak: 2,
            orbit_ready_count: 2,
            status_flags: 0,
        });
        input.bullets.push(crate::protocol::VisibleBullet {
            x: 1250.0,
            y: 1200.0,
            vx: -1850.0,
            vy: 0.0,
            weapon_id: 2,
            damage: 44.0,
            pct_damage: 0.045,
            radius: 10.9,
            ttl: 0.5,
            aoe_radius: 0.0,
            owner_bot_id: 99,
            flags: 1,
        });
        input.vortices.push(crate::protocol::VisibleVortex {
            x: 1400.0,
            y: 1200.0,
            r: 220.0,
            ttl: 2.0,
            dps: 24.0,
            kind: 0,
            owner_bot_id: 99,
        });
        let dec = bot.run_tick(&input).unwrap();
        assert!((dec.move_angle - 8.0).abs() < 1e-4);
        assert!((dec.aim_angle - 44.0).abs() < 1e-4);
        assert!(dec.fire);
    }
}
