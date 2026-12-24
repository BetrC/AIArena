mod archive;
mod admin;
mod compiler;
mod house_bots;
mod protocol;
mod sandbox;
mod storage;
mod wire_v4;
mod world;

use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::compiler::CloudRustCompiler;
use crate::protocol::{TICK_HZ, hash_u32, sanitize_color, sanitize_name, sanitize_shape};
use crate::sandbox::WasmSandboxEngine;
use crate::storage::{BotStorage, StoredBotRecord};
use crate::world::ArenaWorld;

pub(crate) struct AppState {
    world: Mutex<ArenaWorld>,
    sandbox: WasmSandboxEngine,
    compiler: CloudRustCompiler,
    storage: Mutex<BotStorage>,
    snapshot_tx: broadcast::Sender<Arc<protocol::WorldSnapshot>>,
    latest_snapshot: Mutex<Option<Arc<protocol::WorldSnapshot>>>,
    admin_token: Option<String>,
}

const MAX_BOTS_PER_OWNER: usize = 2;

#[derive(Serialize)]
struct BotCreateResponse {
    id: String,
    numeric_id: u32,
    token: String,
    name: String,
    color: String,
    shape: String,
    version: u32,
    replaced_id: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct ErrorBody {
    error: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let data_dir = PathBuf::from("data");
    let storage = BotStorage::open(&data_dir).expect("failed to initialize sqlite storage");
    let sandbox = WasmSandboxEngine::new().expect("failed to initialize wasmtime sandbox");
    let compiler = CloudRustCompiler::new(data_dir.join("cloud_compiler"))
        .expect("failed to initialize cloud rust compiler");

    let mut world = ArenaWorld::new();
    match storage.load_all_bots() {
        Ok(saved_bots) => {
            for (record, bytes) in saved_bots {
                match sandbox.validate_and_instantiate(&bytes) {
                    Ok(instance) => {
                        info!("恢复已保存玩家 AI: {} (v{})", record.name, record.version);
                        world.add_player_bot(
                            record.id,
                            record.owner_key,
                            record.name,
                            record.color,
                            record.shape,
                            record.version,
                            instance,
                        );
                    }
                    Err(err) => {
                        warn!("跳过失效的玩家 AI {}: {}", record.name, err);
                    }
                }
            }
        }
        Err(err) => warn!("读取已保存 AI 失败: {err}"),
    }

    let live_state_path = data_dir.join("live_state.json");
    if let Ok(raw) = fs::read_to_string(&live_state_path) {
        if let Ok(saved_live) = serde_json::from_str::<world::LiveWorldState>(&raw) {
            let restored = world.restore_live_state(&saved_live);
            if restored > 0 {
                info!("已从无损快照恢复 {restored} 台战机的实时位置、能量与 KDA");
            }
        }
    }

    let (snapshot_tx, _) = broadcast::channel::<Arc<protocol::WorldSnapshot>>(32);
    let state = Arc::new(AppState {
        world: Mutex::new(world),
        sandbox,
        compiler,
        storage: Mutex::new(storage),
        snapshot_tx,
        latest_snapshot: Mutex::new(None),
        admin_token: std::env::var("ADMIN_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    });

    let sim_state = Arc::clone(&state);
    let sim_live_path = live_state_path.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(1000 / TICK_HZ));
        let mut ticks_since_save = 0u64;
        let mut ticks_since_day_check = 0u64;
        let mut current_beijing_day = archive::beijing_day_index(storage::unix_now());
        let mut broadcast_div = 0u8;
        let mut pending_events = Vec::new();
        loop {
            interval.tick().await;
            let (mut snapshot, maybe_live) = {
                let mut world = sim_state.world.lock().unwrap();
                let snap = world.step();
                ticks_since_save += 1;
                let live = if ticks_since_save >= TICK_HZ * 10 {
                    ticks_since_save = 0;
                    Some(world.export_live_state())
                } else {
                    None
                };
                (snap, live)
            };
            if let Some(live_state) = maybe_live {
                save_live_state_atomic(&sim_live_path, &live_state);
            }
            ticks_since_day_check += 1;
            if ticks_since_day_check >= TICK_HZ {
                ticks_since_day_check = 0;
                let now_sec = storage::unix_now();
                let today = archive::beijing_day_index(now_sec);
                if today > current_beijing_day {
                    let settled_date = archive::beijing_date_string(current_beijing_day);
                    match perform_daily_settlement(&sim_state, &settled_date, current_beijing_day, now_sec) {
                        Ok(n) => info!("北京时间 24:00 自动结算完成: {settled_date}（Top {n} 已归档，战场已重置）"),
                        Err(e) => error!("北京时间 24:00 自动结算失败: {e}"),
                    }
                    current_beijing_day = today;
                }
            }
            broadcast_div += 1;
            if broadcast_div < 3 {
                pending_events.append(&mut snapshot.events);
                continue;
            }
            broadcast_div = 0;
            if !pending_events.is_empty() {
                pending_events.append(&mut snapshot.events);
                snapshot.events = std::mem::take(&mut pending_events);
            }
            let snap_arc = Arc::new(snapshot);
            {
                let mut latest = sim_state.latest_snapshot.lock().unwrap();
                *latest = Some(Arc::clone(&snap_arc));
            }
            if sim_state.snapshot_tx.receiver_count() > 0 {
                let _ = sim_state.snapshot_tx.send(snap_arc);
            }
        }
    });

    let web_dist = PathBuf::from("../web/dist");
    let static_service = ServeDir::new(&web_dist)
        .fallback(ServeFile::new(web_dist.join("index.html")));

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route("/api/compile", post(compile_source_handler))
        .route("/api/bots", post(create_bot_handler))
        .route(
            "/api/bots/{id}",
            put(update_bot_handler).delete(delete_bot_handler),
        )
        .route("/api/bots/{id}/status", get(bot_status_handler))
        .route("/api/rules", get(rules_handler))
        .route("/api/templates/{lang}", get(template_handler))
        .route("/api/admin/overview", get(admin::admin_overview_handler))
        .route("/api/admin/bots/batch-delete", post(admin::admin_batch_delete_handler))
        .route("/api/admin/bots/{id}", patch(admin::admin_update_bot_handler).delete(admin::admin_delete_bot_handler))
        .route("/api/admin/bots/{id}/action", post(admin::admin_bot_action_handler))
        .route("/api/history/leaderboard", get(history_leaderboard_handler))
        .route("/api/admin/bots/{id}/wasm", get(admin::admin_download_wasm_handler))
        .route("/api/admin/archives", get(admin::admin_list_archives_handler))
        .route("/api/admin/archives/{date}/download", get(admin::admin_download_archive_handler))
        .route("/api/admin/archives/{date}/restore", post(admin::admin_restore_archive_handler))
        .route("/api/admin/season/settle-now", post(admin::admin_settle_now_handler))
        .fallback_service(static_service)
        .layer(CorsLayer::permissive())
        .with_state(Arc::clone(&state));

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let addr = format!("0.0.0.0:{port}");
    info!("AI Arena 24H 服务器已启动: http://127.0.0.1:{port}");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind TCP port");
    let shutdown_state = Arc::clone(&state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            let live = shutdown_state.world.lock().unwrap().export_live_state();
            save_live_state_atomic(&live_state_path, &live);
            info!("收到停止信号，已保存最新实时战局快照");
        })
        .await
        .expect("server exited");
}

fn save_live_state_atomic(path: &PathBuf, state: &world::LiveWorldState) {
    if let Ok(json) = serde_json::to_string(state) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}

#[derive(Deserialize)]
struct WsQuery {
    v: Option<u8>,
}

#[derive(Deserialize)]
struct ClientViewportMsg {
    v: [f32; 4],
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    match query.v {
        Some(4) => ws.on_upgrade(move |socket| handle_socket_v4(socket, state)),
        Some(3) => ws.on_upgrade(move |socket| handle_socket_v4_reload(socket)),
        Some(2) => ws.on_upgrade(move |socket| handle_socket_v2_reload(socket)),
        _ => ws.on_upgrade(move |socket| handle_socket_legacy(socket)),
    }
}

async fn handle_socket_v4_reload(mut socket: WebSocket) {
    let mut buf = Vec::with_capacity(64);
    buf.push(0xA3u8);
    buf.push(1u8); // is_keyframe
    buf.extend_from_slice(&0u32.to_le_bytes()); // tick
    buf.extend_from_slice(&0u16.to_le_bytes()); // player_count
    buf.extend_from_slice(&0u16.to_le_bytes()); // viewer_count
    let bid = world::ARENA_BUILD_ID.as_bytes();
    buf.push(bid.len() as u8);
    buf.extend_from_slice(bid);
    buf.extend_from_slice(&6400.0f32.to_le_bytes());
    buf.extend_from_slice(&920.0f32.to_le_bytes());
    buf.push(0); // pillars
    buf.push(0); // nebulae
    buf.extend_from_slice(&[0u8; 14]); // meta, in_bots, off_bots, bullets, oa, or, wp, vx
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    if enc.write_all(&buf).is_ok() {
        if let Ok(bytes) = enc.finish() {
            let _ = socket.send(Message::Binary(bytes.into())).await;
        }
    }
}

async fn handle_socket_legacy(mut socket: WebSocket) {
    let reload_msg = format!(
        r#"{{"t":0,"build_id":"{}","arena_size":6400,"center_radius":920,"player_count":0,"pillars":[],"nebulae":[],"airdrop":null,"weapon_pickups":[],"vortices":[],"bots":[],"bullets":[],"orbs":[],"events":[],"leaderboard":[]}}"#,
        world::ARENA_BUILD_ID
    );
    let _ = socket.send(Message::Text(reload_msg.into())).await;
}

async fn handle_socket_v2_reload(mut socket: WebSocket) {
    let raw = format!(
        r#"{{"f":1,"t":0,"bid":"{}","pc":0,"b":[],"lb":[]}}"#,
        world::ARENA_BUILD_ID
    );
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    if enc.write_all(raw.as_bytes()).is_ok() {
        if let Ok(bytes) = enc.finish() {
            let _ = socket.send(Message::Binary(bytes.into())).await;
        }
    }
}

async fn handle_socket_v4(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.snapshot_tx.subscribe();
    let mut wire = wire_v4::ClientWireV4::new();

    let initial_snap = state.latest_snapshot.lock().unwrap().clone();
    if let Some(snap) = initial_snap {
        if let Some(bytes) = wire.encode(&snap, state.snapshot_tx.receiver_count() as u16) {
            if socket.send(Message::Binary(bytes.into())).await.is_err() {
                return;
            }
        }
    }

    loop {
        tokio::select! {
            recv = rx.recv() => {
                match recv {
                    Ok(snap) => {
                        if let Some(bytes) = wire.encode(&snap, state.snapshot_tx.receiver_count() as u16) {
                            if socket.send(Message::Binary(bytes.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        wire.reset_for_keyframe();
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(msg) = serde_json::from_str::<ClientViewportMsg>(&text) {
                            let [x0, y0, x1, y1] = msg.v;
                            if x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite() && x1 >= x0 && y1 >= y0 {
                                wire.viewport = wire_v4::Viewport {
                                    min_x: x0.clamp(0.0, 6400.0),
                                    min_y: y0.clamp(0.0, 6400.0),
                                    max_x: x1.clamp(0.0, 6400.0),
                                    max_y: y1.clamp(0.0, 6400.0),
                                };
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

struct ParsedBotUpload {
    name: Option<String>,
    color: Option<String>,
    shape: Option<String>,
    replace_bot_id: Option<String>,
    replace_bot_token: Option<String>,
    wasm: Option<Vec<u8>>,
    wasm_filename: Option<String>,
}

async fn parse_bot_multipart(mut multipart: Multipart) -> Result<ParsedBotUpload, (StatusCode, Json<ErrorBody>)> {
    let mut parsed = ParsedBotUpload {
        name: None,
        color: None,
        shape: None,
        replace_bot_id: None,
        replace_bot_token: None,
        wasm: None,
        wasm_filename: None,
    };
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("解析上传表单失败: {err}")))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        let file_name = field.file_name().map(|s| s.to_lowercase());
        match field_name.as_str() {
            "name" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取名称失败: {err}")))?;
                parsed.name = Some(text);
            }
            "color" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取颜色失败: {err}")))?;
                parsed.color = Some(text);
            }
            "shape" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取形状失败: {err}")))?;
                parsed.shape = Some(text);
            }
            "replace_bot_id" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取替换目标失败: {err}")))?;
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    parsed.replace_bot_id = Some(trimmed);
                }
            }
            "replace_bot_token" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取替换密钥失败: {err}")))?;
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    parsed.replace_bot_token = Some(trimmed);
                }
            }
            "wasm" | "source" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|err| api_err(StatusCode::BAD_REQUEST, format!("读取文件失败: {err}")))?;
                if !bytes.is_empty() {
                    parsed.wasm = Some(bytes.to_vec());
                    parsed.wasm_filename = file_name;
                }
            }
            _ => {}
        }
    }
    Ok(parsed)
}

async fn resolve_uploaded_wasm(
    state: &Arc<AppState>,
    bytes: Vec<u8>,
    filename: Option<&str>,
) -> Result<Vec<u8>, (StatusCode, Json<ErrorBody>)> {
    let is_wasm_magic = bytes.len() >= 4 && &bytes[0..4] == b"\0asm";
    let looks_like_rs = filename.is_some_and(|n| n.ends_with(".rs")) || !is_wasm_magic;
    if is_wasm_magic {
        return Ok(bytes);
    }
    if looks_like_rs {
        let source = String::from_utf8(bytes)
            .map_err(|_| api_err(StatusCode::UNPROCESSABLE_ENTITY, "无法识别的文件格式：请上传 .wasm 或 UTF-8 编码的 .rs 源码".to_string()))?;
        let state_clone = Arc::clone(state);
        let compiled = tokio::task::spawn_blocking(move || state_clone.compiler.compile_rust_source(&source))
            .await
            .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("编译任务异常: {e}")))?
            .map_err(|msg| api_err(StatusCode::UNPROCESSABLE_ENTITY, msg))?;
        return Ok(compiled);
    }
    Ok(bytes)
}

async fn compile_source_handler(
    State(state): State<Arc<AppState>>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let source = match String::from_utf8(body.to_vec()) {
        Ok(s) => s,
        Err(_) => {
            return api_err(
                StatusCode::BAD_REQUEST,
                "请求体必须是 UTF-8 编码的 Rust 源码".to_string(),
            )
            .into_response();
        }
    };

    let state_clone = Arc::clone(&state);
    let compiled = match tokio::task::spawn_blocking(move || {
        state_clone.compiler.compile_rust_source(&source)
    })
    .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(msg)) => {
            return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response();
        }
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("编译线程异常: {e}")).into_response();
        }
    };

    if let Err(msg) = state.sandbox.validate_and_instantiate(&compiled) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("编译成功但未通过沙盒安检: {msg}"),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        [
            ("content-type", "application/wasm".to_string()),
            (
                "content-disposition",
                "attachment; filename=\"my_bot.wasm\"".to_string(),
            ),
        ],
        compiled,
    )
        .into_response()
}

async fn create_bot_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<Json<BotCreateResponse>, (StatusCode, Json<ErrorBody>)> {
    let owner_key = extract_owner_key(&headers);
    let upload = parse_bot_multipart(multipart).await?;
    let name = sanitize_name(upload.name.as_deref().unwrap_or(""))
        .map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?;
    let color = sanitize_color(upload.color.as_deref().unwrap_or("#00f0ff"))
        .map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?;
    let shape = sanitize_shape(upload.shape.as_deref().unwrap_or("blade"))
        .map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?;
    let raw_bytes = upload
        .wasm
        .ok_or_else(|| api_err(StatusCode::BAD_REQUEST, "请上传 .wasm 或 .rs 源码文件".to_string()))?;
    let wasm_bytes = resolve_uploaded_wasm(&state, raw_bytes, upload.wasm_filename.as_deref()).await?;

    let existing_owned = state
        .storage
        .lock()
        .unwrap()
        .list_bots_by_owner(&owner_key)
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?;

    let mut replaced_id: Option<String> = None;
    if existing_owned.len() >= MAX_BOTS_PER_OWNER {
        let Some(target_id) = upload.replace_bot_id.as_deref() else {
            return Err(api_err(
                StatusCode::CONFLICT,
                format!("每位玩家最多同时投放 {MAX_BOTS_PER_OWNER} 个 AI，请先选择一个要替换的 AI"),
            ));
        };
        let target = state
            .storage
            .lock()
            .unwrap()
            .find_bot(target_id)
            .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?
            .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "找不到要替换的目标 AI".to_string()))?;

        let token_matches = upload.replace_bot_token.as_deref() == Some(target.token.as_str());
        if target.owner_key != owner_key && !token_matches {
            return Err(api_err(StatusCode::FORBIDDEN, "无权替换该 AI".to_string()));
        }
        replaced_id = Some(target.id);
    } else if let Some(target_id) = upload.replace_bot_id.as_deref() {
        if let Some(target) = state
            .storage
            .lock()
            .unwrap()
            .find_bot(target_id)
            .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?
        {
            let token_matches = upload.replace_bot_token.as_deref() == Some(target.token.as_str());
            if target.owner_key == owner_key || token_matches {
                replaced_id = Some(target.id);
            }
        }
    }

    let instance = state
        .sandbox
        .validate_and_instantiate(&wasm_bytes)
        .map_err(|msg| api_err(StatusCode::UNPROCESSABLE_ENTITY, msg))?;

    if let Some(old_id) = &replaced_id {
        state
            .storage
            .lock()
            .unwrap()
            .delete_bot(old_id)
            .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?;
        state.world.lock().unwrap().remove_player_bot(old_id);
    }

    let id = format!("bot-{}", &Uuid::new_v4().simple().to_string()[..12]);
    let numeric_id = hash_u32(&id);
    let token = Uuid::new_v4().simple().to_string();
    let record = StoredBotRecord {
        id: id.clone(),
        owner_key: owner_key.clone(),
        name: name.clone(),
        color: color.clone(),
        shape: shape.clone(),
        token: token.clone(),
        version: 1,
    };

    state
        .storage
        .lock()
        .unwrap()
        .insert_bot(&record, &wasm_bytes)
        .map_err(|msg| {
            error!("保存新 AI 失败: {msg}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, msg)
        })?;

    state.world.lock().unwrap().add_player_bot(
        id.clone(),
        owner_key,
        name.clone(),
        color.clone(),
        shape.clone(),
        1,
        instance,
    );

    info!("新玩家 AI 已投放: {} ({}, #{})", name, id, numeric_id);
    Ok(Json(BotCreateResponse {
        id,
        numeric_id,
        token,
        name,
        color,
        shape,
        version: 1,
        replaced_id,
    }))
}

async fn update_bot_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<Json<BotCreateResponse>, (StatusCode, Json<ErrorBody>)> {
    let token = extract_token(&headers)?;
    let existing = state
        .storage
        .lock()
        .unwrap()
        .find_bot(&id)
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "找不到指定的 AI".to_string()))?;

    if existing.token != token {
        return Err(api_err(StatusCode::FORBIDDEN, "更新密钥不正确".to_string()));
    }

    let upload = parse_bot_multipart(multipart).await?;
    let name = match upload.name {
        Some(raw) => sanitize_name(&raw).map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?,
        None => existing.name.clone(),
    };
    let color = match upload.color {
        Some(raw) => sanitize_color(&raw).map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?,
        None => existing.color.clone(),
    };
    let shape = match upload.shape {
        Some(raw) => sanitize_shape(&raw).map_err(|msg| api_err(StatusCode::BAD_REQUEST, msg))?,
        None => existing.shape.clone(),
    };

    let resolved_wasm = match upload.wasm {
        Some(raw) => Some(resolve_uploaded_wasm(&state, raw, upload.wasm_filename.as_deref()).await?),
        None => None,
    };

    let (new_instance, next_version) = match &resolved_wasm {
        Some(bytes) => {
            let instance = state
                .sandbox
                .validate_and_instantiate(bytes)
                .map_err(|msg| api_err(StatusCode::UNPROCESSABLE_ENTITY, msg))?;
            (Some(instance), existing.version + 1)
        }
        None => (None, existing.version),
    };

    let updated = StoredBotRecord {
        id: existing.id.clone(),
        owner_key: existing.owner_key.clone(),
        name: name.clone(),
        color: color.clone(),
        shape: shape.clone(),
        token: existing.token.clone(),
        version: next_version,
    };

    state
        .storage
        .lock()
        .unwrap()
        .update_bot(&updated, resolved_wasm.as_deref())
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?;

    let mut world = state.world.lock().unwrap();
    if !world.update_player_bot(
        &id,
        name.clone(),
        color.clone(),
        shape.clone(),
        next_version,
        new_instance,
    ) {
        if let Some(bytes) = resolved_wasm {
            if let Ok(inst) = state.sandbox.validate_and_instantiate(&bytes) {
                world.add_player_bot(
                    id.clone(),
                    existing.owner_key.clone(),
                    name.clone(),
                    color.clone(),
                    shape.clone(),
                    next_version,
                    inst,
                );
            }
        }
    }

    let numeric_id = hash_u32(&id);
    Ok(Json(BotCreateResponse {
        id,
        numeric_id,
        token: updated.token,
        name,
        color,
        shape,
        version: next_version,
        replaced_id: None,
    }))
}

async fn delete_bot_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let token = extract_token(&headers)?;
    let existing = state
        .storage
        .lock()
        .unwrap()
        .find_bot(&id)
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "找不到指定的 AI".to_string()))?;

    if existing.token != token {
        return Err(api_err(StatusCode::FORBIDDEN, "更新密钥不正确".to_string()));
    }

    state
        .storage
        .lock()
        .unwrap()
        .delete_bot(&id)
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?;
    state.world.lock().unwrap().remove_player_bot(&id);
    Ok(StatusCode::NO_CONTENT)
}

async fn bot_status_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<world::BotStatusResponse>, (StatusCode, Json<ErrorBody>)> {
    let token = extract_token(&headers)?;
    let existing = state
        .storage
        .lock()
        .unwrap()
        .find_bot(&id)
        .map_err(|msg| api_err(StatusCode::INTERNAL_SERVER_ERROR, msg))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "找不到指定的 AI".to_string()))?;

    if existing.token != token {
        return Err(api_err(StatusCode::FORBIDDEN, "更新密钥不正确".to_string()));
    }

    let status = state
        .world
        .lock()
        .unwrap()
        .get_bot_status(&id)
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "该 AI 当前不在战场中".to_string()))?;
    Ok(Json(status))
}

async fn template_handler(Path(lang): Path<String>, headers: HeaderMap) -> impl IntoResponse {
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1:3000");
    let server_url = format!("http://{host}");

    let compile_bat = include_str!("../../sdk/rust-bot/compile.bat")
        .replace("__ARENA_SERVER_URL__", &server_url);
    let compile_sh = include_str!("../../sdk/rust-bot/compile.sh")
        .replace("__ARENA_SERVER_URL__", &server_url);

    let (filename, files): (&str, Vec<(&str, String)>) = match lang.as_str() {
        "rust" => (
            "ai-arena-rust-starter.zip",
            vec![
                (
                    "ai-arena-rust-starter/README.md",
                    include_str!("../../sdk/rust-bot/README.md").to_string(),
                ),
                (
                    "ai-arena-rust-starter/Cargo.toml",
                    include_str!("../../sdk/rust-bot/Cargo.toml").to_string(),
                ),
                (
                    "ai-arena-rust-starter/src/lib.rs",
                    include_str!("../../sdk/rust-bot/src/lib.rs").to_string(),
                ),
                ("ai-arena-rust-starter/compile.bat", compile_bat),
                ("ai-arena-rust-starter/compile.sh", compile_sh),
            ],
        ),
        "assemblyscript" | "as" => (
            "ai-arena-ts-starter.zip",
            vec![
                (
                    "ai-arena-ts-starter/README.md",
                    include_str!("../../sdk/as-bot/README.md").to_string(),
                ),
                (
                    "ai-arena-ts-starter/package.json",
                    include_str!("../../sdk/as-bot/package.json").to_string(),
                ),
                (
                    "ai-arena-ts-starter/index.ts",
                    include_str!("../../sdk/as-bot/index.ts").to_string(),
                ),
            ],
        ),
        _ => {
            return api_err(
                StatusCode::NOT_FOUND,
                "仅支持 rust 或 assemblyscript 模板".to_string(),
            )
            .into_response();
        }
    };

    match build_template_zip(&files) {
        Ok(bytes) => (
            StatusCode::OK,
            [
                ("content-type", "application/zip".to_string()),
                ("content-disposition", format!("attachment; filename=\"{filename}\"")),
            ],
            bytes,
        )
            .into_response(),
        Err(msg) => api_err(StatusCode::INTERNAL_SERVER_ERROR, msg).into_response(),
    }
}

async fn rules_handler() -> impl IntoResponse {
    let markdown = fs::read_to_string("../sdk/rust-bot/README.md")
        .unwrap_or_else(|_| include_str!("../../sdk/rust-bot/README.md").to_string());
    (
        StatusCode::OK,
        [("content-type", "text/markdown; charset=utf-8")],
        markdown,
    )
}

fn build_template_zip(files: &[(&str, String)]) -> Result<Vec<u8>, String> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(cursor);

    for (path, content) in files {
        let mut options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        if path.ends_with(".sh") {
            options = options.unix_permissions(0o755);
        }
        writer
            .start_file(*path, options)
            .map_err(|err| format!("打包模板失败: {err}"))?;
        writer
            .write_all(content.as_bytes())
            .map_err(|err| format!("写入模板内容失败: {err}"))?;
    }

    let cursor = writer
        .finish()
        .map_err(|err| format!("完成模板压缩失败: {err}"))?;
    Ok(cursor.into_inner())
}

fn extract_owner_key(headers: &HeaderMap) -> String {
    headers
        .get("x-owner-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .unwrap_or_else(|| "default-owner".to_string())
}

fn extract_token(headers: &HeaderMap) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    headers
        .get("x-bot-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| api_err(StatusCode::UNAUTHORIZED, "缺少 X-Bot-Token 密钥头".to_string()))
}

pub(crate) fn api_err(status: StatusCode, msg: String) -> (StatusCode, Json<ErrorBody>) {
    (status, Json(ErrorBody { error: msg }))
}


pub(crate) fn perform_daily_settlement(
    state: &AppState,
    season_date: &str,
    day_index: i64,
    now_sec: u64,
) -> Result<usize, String> {
    let (top10, kill_top10, damage_top10, live_state, player_count) = {
        let world = state.world.lock().unwrap();
        (
            world.export_daily_top10(),
            world.export_daily_kill_top10(),
            world.export_daily_damage_top10(),
            world.export_live_state(),
            world.player_bot_count(),
        )
    };
    let data_dir = {
        let storage = state.storage.lock().unwrap();
        storage.save_daily_history(season_date, day_index, now_sec, player_count, &top10, &kill_top10, &damage_top10)?;
        storage.data_dir().to_path_buf()
    };
    archive::create_restorable_archive(
        &data_dir,
        season_date,
        day_index,
        now_sec,
        player_count,
        &top10,
        &kill_top10,
        &damage_top10,
        &live_state,
    )?;
    let fresh_live = {
        let mut world = state.world.lock().unwrap();
        world.reset_season();
        world.export_live_state()
    };
    save_live_state_atomic(&data_dir.join("live_state.json"), &fresh_live);
    Ok(top10.len())
}

#[derive(Deserialize)]
struct HistoryQuery {
    days: Option<usize>,
}

async fn history_leaderboard_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorBody>)> {
    let days = query.days.unwrap_or(7).clamp(1, 14);
    let now_sec = storage::unix_now();
    let today_idx = archive::beijing_day_index(now_sec);
    let seasons = state
        .storage
        .lock()
        .unwrap()
        .list_daily_history(days)
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::json!({
        "current_beijing_date": archive::beijing_date_string(today_idx),
        "next_reset_at": archive::next_beijing_midnight_unix(now_sec),
        "retention_days": archive::ARCHIVE_RETENTION_DAYS,
        "seasons": seasons,
    })))
}
