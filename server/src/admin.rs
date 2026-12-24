use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::protocol::{BotErrorLog, hash_u32, sanitize_color, sanitize_name, sanitize_shape};
use crate::{AppState, ErrorBody, api_err, world};

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn require_admin(headers: &HeaderMap, state: &AppState) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let Some(expected) = state.admin_token.as_deref() else {
        return Err(api_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "服务端未配置 ADMIN_TOKEN，后台管理已禁用".to_string(),
        ));
    };
    let supplied = headers
        .get("x-admin-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim())
        .unwrap_or("");
    if !constant_time_eq(supplied.as_bytes(), expected.as_bytes()) {
        return Err(api_err(StatusCode::UNAUTHORIZED, "管理员口令错误".to_string()));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct AdminBotRow {
    pub id: String,
    pub numeric_id: u32,
    pub owner_key: String,
    pub owner_bot_count: usize,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub token: String,
    pub version: u32,
    pub created_at: u64,
    pub updated_at: u64,
    pub wasm_bytes: u64,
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

#[derive(Serialize)]
pub struct AdminOverviewResponse {
    pub build_id: &'static str,
    pub tick: u32,
    pub player_count: usize,
    pub viewer_count: usize,
    pub total_wasm_bytes: u64,
    pub bots: Vec<AdminBotRow>,
    pub weapon_stats: Vec<world::AdminWeaponStat>,
}

pub async fn admin_overview_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<AdminOverviewResponse>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let records = state
        .storage
        .lock()
        .unwrap()
        .list_all_bot_records()
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let (tick, live_map, weapon_stats) = {
        let world = state.world.lock().unwrap();
        (
            world.current_tick(),
            world.list_admin_live_states(),
            world.list_admin_weapon_stats(),
        )
    };
    let mut owner_counts: HashMap<String, usize> = HashMap::new();
    for r in &records {
        if !r.owner_key.is_empty() {
            *owner_counts.entry(r.owner_key.clone()).or_insert(0) += 1;
        }
    }
    let mut total_wasm_bytes = 0u64;
    let mut bots = Vec::with_capacity(records.len());
    for r in records {
        total_wasm_bytes += r.wasm_bytes;
        let owner_bot_count = if r.owner_key.is_empty() {
            1
        } else {
            *owner_counts.get(&r.owner_key).unwrap_or(&1)
        };
        let live = live_map.get(&r.id);
        bots.push(AdminBotRow {
            numeric_id: live.map(|l| l.numeric_id).unwrap_or_else(|| hash_u32(&r.id)),
            id: r.id,
            owner_key: r.owner_key,
            owner_bot_count,
            name: r.name,
            color: r.color,
            shape: r.shape,
            token: r.token,
            version: r.version,
            created_at: r.created_at,
            updated_at: r.updated_at,
            wasm_bytes: r.wasm_bytes,
            alive: live.map(|l| l.alive).unwrap_or(false),
            energy: live.map(|l| l.energy).unwrap_or(0.0),
            kills: live.map(|l| l.kills).unwrap_or(0),
            deaths: live.map(|l| l.deaths).unwrap_or(0),
            assists: live.map(|l| l.assists).unwrap_or(0),
            streak: live.map(|l| l.streak).unwrap_or(0),
            avg_us: live.map(|l| l.avg_us).unwrap_or(0.0),
            alive_sec: live.map(|l| l.alive_sec).unwrap_or(0.0),
            weapon: live.map(|l| l.weapon).unwrap_or(0),
            weapon_lv: live.map(|l| l.weapon_lv).unwrap_or(1),
            ammo: live.map(|l| l.ammo).unwrap_or(0),
            x: live.map(|l| l.x).unwrap_or(0.0),
            y: live.map(|l| l.y).unwrap_or(0.0),
            error_logs: live.map(|l| l.error_logs.clone()).unwrap_or_default(),
        });
    }
    Ok(Json(AdminOverviewResponse {
        build_id: world::ARENA_BUILD_ID,
        tick,
        player_count: bots.len(),
        viewer_count: state.snapshot_tx.receiver_count(),
        total_wasm_bytes,
        bots,
        weapon_stats,
    }))
}

#[derive(Deserialize)]
pub struct AdminUpdateBotReq {
    pub name: Option<String>,
    pub color: Option<String>,
    pub shape: Option<String>,
}

pub async fn admin_update_bot_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AdminUpdateBotReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let mut record = state
        .storage
        .lock()
        .unwrap()
        .find_bot(&id)
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "未找到该战机".to_string()))?;

    if let Some(n) = req.name {
        record.name = sanitize_name(&n).map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;
    }
    if let Some(c) = req.color {
        record.color = sanitize_color(&c).map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;
    }
    if let Some(s) = req.shape {
        record.shape = sanitize_shape(&s).map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;
    }

    state
        .storage
        .lock()
        .unwrap()
        .update_bot(&record, None)
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state.world.lock().unwrap().admin_update_meta(
        &id,
        record.name.clone(),
        record.color.clone(),
        record.shape.clone(),
    );
    info!("管理员修改战机元信息: {} -> {}", id, record.name);
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct AdminBotActionReq {
    pub action: String,
    pub energy: Option<f32>,
    pub weapon: Option<u8>,
}

pub async fn admin_bot_action_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AdminBotActionReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let ok = {
        let mut world = state.world.lock().unwrap();
        match req.action.as_str() {
            "respawn" => world.admin_respawn_bot(&id),
            "reset_kda" => world.admin_reset_kda(&id),
            "set_energy" => {
                let energy = req
                    .energy
                    .ok_or_else(|| api_err(StatusCode::BAD_REQUEST, "缺少 energy 参数".to_string()))?;
                world.admin_set_energy(&id, energy)
            }
            "give_weapon" => {
                let weapon = req
                    .weapon
                    .ok_or_else(|| api_err(StatusCode::BAD_REQUEST, "缺少 weapon 参数".to_string()))?;
                world.admin_give_weapon(&id, weapon)
            }
            _ => return Err(api_err(StatusCode::BAD_REQUEST, "不支持的管理员动作".to_string())),
        }
    };
    if !ok {
        return Err(api_err(
            StatusCode::NOT_FOUND,
            "战机不在当前战场中或参数无效".to_string(),
        ));
    }
    info!("管理员执行动作 {} -> {}", req.action, id);
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn admin_delete_bot_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    state.world.lock().unwrap().remove_player_bot(&id);
    state
        .storage
        .lock()
        .unwrap()
        .delete_bot(&id)
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    info!("管理员删除战机: {}", id);
    Ok(Json(serde_json::json!({ "ok": true, "deleted": id })))
}

#[derive(Deserialize)]
pub struct AdminBatchDeleteReq {
    pub ids: Vec<String>,
}

pub async fn admin_batch_delete_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AdminBatchDeleteReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let mut deleted = 0usize;
    {
        let mut world = state.world.lock().unwrap();
        let storage = state.storage.lock().unwrap();
        for id in &req.ids {
            world.remove_player_bot(id);
            if storage.delete_bot(id).is_ok() {
                deleted += 1;
            }
        }
    }
    info!("管理员批量删除战机: {} 台", deleted);
    Ok(Json(serde_json::json!({ "ok": true, "deleted": deleted })))
}

pub async fn admin_download_wasm_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let bytes = state
        .storage
        .lock()
        .unwrap()
        .read_wasm(&id)
        .map_err(|e| api_err(StatusCode::NOT_FOUND, e))?;
    let disp = format!("attachment; filename=\"{id}.wasm\"");
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "application/wasm".to_string()),
            (axum::http::header::CONTENT_DISPOSITION, disp),
        ],
        bytes,
    ))
}


pub async fn admin_list_archives_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let data_dir = state.storage.lock().unwrap().data_dir().to_path_buf();
    let files = crate::archive::list_archive_files(&data_dir);
    let history = state
        .storage
        .lock()
        .unwrap()
        .list_daily_history(14)
        .unwrap_or_default();
    Ok(Json(serde_json::json!({
        "retention_days": crate::archive::ARCHIVE_RETENTION_DAYS,
        "archives": files,
        "history": history,
    })))
}

pub async fn admin_download_archive_handler(
    State(state): State<Arc<AppState>>,
    Path(date): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let data_dir = state.storage.lock().unwrap().data_dir().to_path_buf();
    let bytes = crate::archive::read_archive_zip(&data_dir, &date)
        .map_err(|e| api_err(StatusCode::NOT_FOUND, e))?;
    let disp = format!("attachment; filename=\"ai-arena-archive-{date}.zip\"");
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "application/zip".to_string()),
            (axum::http::header::CONTENT_DISPOSITION, disp),
        ],
        bytes,
    ))
}

pub async fn admin_restore_archive_handler(
    State(state): State<Arc<AppState>>,
    Path(date): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let now = crate::storage::unix_now();
    let data_dir = state.storage.lock().unwrap().data_dir().to_path_buf();

    // Backup current live state before restoring
    {
        let live = state.world.lock().unwrap().export_live_state();
        let pre_restore = data_dir.join("live_state.before_restore.json");
        if let Ok(json) = serde_json::to_string(&live) {
            let _ = std::fs::write(&pre_restore, json);
        }
    }

    let restored_live = crate::archive::extract_archive_for_restore(&data_dir, &date, now)
        .map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;

    let loaded_bots = {
        let mut storage = state.storage.lock().unwrap();
        storage
            .reopen_connection()
            .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
        storage
            .load_all_bots()
            .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?
    };

    let restored_count = {
        let mut world = state.world.lock().unwrap();
        world.clear_player_bots();
        for (rec, wasm_bytes) in loaded_bots {
            if let Ok(instance) = state.sandbox.validate_and_instantiate(&wasm_bytes) {
                world.add_player_bot(
                    rec.id,
                    rec.owner_key,
                    rec.name,
                    rec.color,
                    rec.shape,
                    rec.version,
                    instance,
                );
            }
        }
        world.restore_live_state(&restored_live)
    };

    info!("管理员从归档 {date}.zip 恢复战场成功，恢复 {restored_count} 台战机");
    Ok(Json(serde_json::json!({
        "ok": true,
        "date": date,
        "restored_bots": restored_count,
    })))
}

pub async fn admin_settle_now_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    require_admin(&headers, &state)?;
    let now = crate::storage::unix_now();
    let day_idx = crate::archive::beijing_day_index(now);
    let date_str = crate::archive::beijing_date_string(day_idx);
    let settled = crate::perform_daily_settlement(&state, &date_str, day_idx, now)
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "date": date_str,
        "top10_count": settled,
    })))
}
