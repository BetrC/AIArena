use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::protocol::LeaderboardEntry;
use crate::world::LiveWorldState;

pub const BEIJING_OFFSET_SEC: u64 = 8 * 3600;
pub const ARCHIVE_RETENTION_DAYS: i64 = 14;

#[inline]
pub fn beijing_day_index(unix_sec: u64) -> i64 {
    ((unix_sec + BEIJING_OFFSET_SEC) / 86_400) as i64
}

#[inline]
pub fn next_beijing_midnight_unix(unix_sec: u64) -> u64 {
    let next_day = (beijing_day_index(unix_sec) + 1) as u64;
    next_day * 86_400 - BEIJING_OFFSET_SEC
}

/// Howard Hinnant's civil_from_days: exact Gregorian YYYY-MM-DD from Unix day index.
pub fn beijing_date_string(day_index: i64) -> String {
    let z = day_index + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn parse_date_to_day_index(date: &str) -> Option<i64> {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    if beijing_date_string(days) == date {
        Some(days)
    } else {
        None
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailySeasonSummary {
    pub date: String,
    pub settled_at: u64,
    pub player_count: usize,
    pub top10: Vec<LeaderboardEntry>,
    #[serde(default)]
    pub kill_top10: Vec<LeaderboardEntry>,
    #[serde(default)]
    pub damage_top10: Vec<LeaderboardEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArchiveFileInfo {
    pub date: String,
    pub bytes: u64,
    pub modified_at: u64,
}

pub fn archives_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("archives")
}

/// Create a complete, self-contained restorable archive `data/archives/YYYY-MM-DD.zip`
/// containing `arena.db`, `wasms/*.wasm`, `live_state.json`, and `top10.json`,
/// then prune archives older than 14 days.
pub fn create_restorable_archive(
    data_dir: &Path,
    season_date: &str,
    current_day_index: i64,
    settled_at: u64,
    player_count: usize,
    top10: &[LeaderboardEntry],
    kill_top10: &[LeaderboardEntry],
    damage_top10: &[LeaderboardEntry],
    live_state: &LiveWorldState,
) -> Result<PathBuf, String> {
    let dir = archives_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("创建归档目录失败: {e}"))?;

    let tmp_path = dir.join(format!("{season_date}.zip.tmp"));
    let final_path = dir.join(format!("{season_date}.zip"));

    {
        let file = fs::File::create(&tmp_path).map_err(|e| format!("创建归档文件失败: {e}"))?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        // 1. arena.db
        let db_path = data_dir.join("arena.db");
        if db_path.exists() {
            let db_bytes = fs::read(&db_path).map_err(|e| format!("读取 arena.db 失败: {e}"))?;
            zip.start_file("arena.db", opts)
                .map_err(|e| format!("写入 arena.db 到归档失败: {e}"))?;
            zip.write_all(&db_bytes)
                .map_err(|e| format!("写入 arena.db 数据失败: {e}"))?;
        }

        // 2. live_state.json (exact pre-reset snapshot)
        let live_json = serde_json::to_vec_pretty(live_state)
            .map_err(|e| format!("序列化 live_state 失败: {e}"))?;
        zip.start_file("live_state.json", opts)
            .map_err(|e| format!("写入 live_state.json 到归档失败: {e}"))?;
        zip.write_all(&live_json)
            .map_err(|e| format!("写入 live_state.json 数据失败: {e}"))?;

        // 3. top10.json
        let summary = DailySeasonSummary {
            date: season_date.to_string(),
            settled_at,
            player_count,
            top10: top10.to_vec(),
            kill_top10: kill_top10.to_vec(),
            damage_top10: damage_top10.to_vec(),
        };
        let top10_json = serde_json::to_vec_pretty(&summary)
            .map_err(|e| format!("序列化 top10.json 失败: {e}"))?;
        zip.start_file("top10.json", opts)
            .map_err(|e| format!("写入 top10.json 到归档失败: {e}"))?;
        zip.write_all(&top10_json)
            .map_err(|e| format!("写入 top10.json 数据失败: {e}"))?;

        // 4. wasms/*.wasm (all player WASM binaries)
        let wasm_dir = data_dir.join("wasms");
        if wasm_dir.exists() {
            if let Ok(entries) = fs::read_dir(&wasm_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            if name.ends_with(".wasm") {
                                if let Ok(bytes) = fs::read(&path) {
                                    zip.start_file(format!("wasms/{name}"), opts)
                                        .map_err(|e| format!("写入 {name} 失败: {e}"))?;
                                    zip.write_all(&bytes)
                                        .map_err(|e| format!("写入 {name} 数据失败: {e}"))?;
                                }
                            }
                        }
                    }
                }
            }
        }

        zip.finish().map_err(|e| format!("完成归档压缩包失败: {e}"))?;
    }

    fs::rename(&tmp_path, &final_path).map_err(|e| format!("原子落盘归档失败: {e}"))?;
    prune_old_archive_files(data_dir, current_day_index);
    Ok(final_path)
}

pub fn prune_old_archive_files(data_dir: &Path, current_day_index: i64) {
    let dir = archives_dir(data_dir);
    let cutoff = current_day_index - ARCHIVE_RETENTION_DAYS;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if let Some(date_str) = name.strip_suffix(".zip") {
                    if let Some(day_idx) = parse_date_to_day_index(date_str) {
                        if day_idx < cutoff {
                            let _ = fs::remove_file(&path);
                        }
                    }
                }
            }
        }
    }
}

pub fn list_archive_files(data_dir: &Path) -> Vec<ArchiveFileInfo> {
    let dir = archives_dir(data_dir);
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if let Some(date_str) = name.strip_suffix(".zip") {
                    if parse_date_to_day_index(date_str).is_some() {
                        if let Ok(meta) = fs::metadata(&path) {
                            let modified_at = meta
                                .modified()
                                .ok()
                                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            out.push(ArchiveFileInfo {
                                date: date_str.to_string(),
                                bytes: meta.len(),
                                modified_at,
                            });
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out
}

pub fn read_archive_zip(data_dir: &Path, date: &str) -> Result<Vec<u8>, String> {
    if parse_date_to_day_index(date).is_none() {
        return Err("无效的归档日期格式（需 YYYY-MM-DD）".to_string());
    }
    let path = archives_dir(data_dir).join(format!("{date}.zip"));
    fs::read(&path).map_err(|e| format!("读取归档 {date}.zip 失败: {e}"))
}

/// Extract `arena.db`, `wasms/*.wasm`, and `live_state.json` from `data/archives/YYYY-MM-DD.zip`
/// back into `data_dir`, refreshing `saved_at` to `now_unix` so the 300s freshness guard accepts it.
pub fn extract_archive_for_restore(
    data_dir: &Path,
    date: &str,
    now_unix: u64,
) -> Result<LiveWorldState, String> {
    if parse_date_to_day_index(date).is_none() {
        return Err("无效的归档日期格式（需 YYYY-MM-DD）".to_string());
    }
    let zip_path = archives_dir(data_dir).join(format!("{date}.zip"));
    let file = fs::File::open(&zip_path).map_err(|e| format!("找不到归档 {date}.zip: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("解析归档 zip 失败: {e}"))?;

    let mut db_bytes: Option<Vec<u8>> = None;
    let mut live_bytes: Option<Vec<u8>> = None;
    let mut wasms: Vec<(String, Vec<u8>)> = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("读取归档条目失败: {e}"))?;
        let raw_name = entry.name().replace('\\', "/");
        if raw_name == "arena.db" {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| format!("读取 arena.db 失败: {e}"))?;
            db_bytes = Some(buf);
        } else if raw_name == "live_state.json" {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| format!("读取 live_state.json 失败: {e}"))?;
            live_bytes = Some(buf);
        } else if let Some(fname) = raw_name.strip_prefix("wasms/") {
            if !fname.is_empty() && !fname.contains('/') && !fname.contains("..") && fname.ends_with(".wasm") {
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).map_err(|e| format!("读取 {fname} 失败: {e}"))?;
                wasms.push((fname.to_string(), buf));
            }
        }
    }

    let db_bytes = db_bytes.ok_or_else(|| "归档中缺少 arena.db".to_string())?;
    let live_bytes = live_bytes.ok_or_else(|| "归档中缺少 live_state.json".to_string())?;
    let mut live_state: LiveWorldState =
        serde_json::from_slice(&live_bytes).map_err(|e| format!("解析归档 live_state.json 失败: {e}"))?;
    live_state.saved_at = now_unix;

    // Replace arena.db atomically
    let db_tmp = data_dir.join("arena.db.restore.tmp");
    fs::write(&db_tmp, &db_bytes).map_err(|e| format!("写入临时 arena.db 失败: {e}"))?;
    fs::rename(&db_tmp, data_dir.join("arena.db")).map_err(|e| format!("替换 arena.db 失败: {e}"))?;

    // Sync wasms/ directory cleanly
    let wasm_dir = data_dir.join("wasms");
    fs::create_dir_all(&wasm_dir).map_err(|e| format!("创建 wasms 目录失败: {e}"))?;
    if let Ok(entries) = fs::read_dir(&wasm_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("wasm") {
                let _ = fs::remove_file(p);
            }
        }
    }
    for (fname, bytes) in wasms {
        fs::write(wasm_dir.join(fname), bytes).map_err(|e| format!("恢复 wasm 文件失败: {e}"))?;
    }

    // Write refreshed live_state.json
    let live_json = serde_json::to_vec(&live_state).map_err(|e| format!("序列化 live_state 失败: {e}"))?;
    let live_tmp = data_dir.join("live_state.json.tmp");
    fs::write(&live_tmp, live_json).map_err(|e| format!("写入 live_state.json 失败: {e}"))?;
    fs::rename(&live_tmp, data_dir.join("live_state.json"))
        .map_err(|e| format!("替换 live_state.json 失败: {e}"))?;

    Ok(live_state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::SavedBotLiveState;

    #[test]
    fn beijing_date_and_midnight_calculation_is_exact() {
        // 2026-12-23 15:59:59 UTC == 2026-12-23 23:59:59 CST
        // 2026-12-23 16:00:00 UTC == 2026-12-24 00:00:00 CST
        let d_23 = parse_date_to_day_index("2026-12-23").unwrap();
        let d_24 = parse_date_to_day_index("2026-12-24").unwrap();
        assert_eq!(d_24, d_23 + 1);
        assert_eq!(beijing_date_string(d_23), "2026-12-23");
        assert_eq!(beijing_date_string(parse_date_to_day_index("2024-02-29").unwrap()), "2024-02-29");

        let cst_23_59_59 = (d_24 as u64) * 86_400 - BEIJING_OFFSET_SEC - 1;
        let cst_00_00_00 = (d_24 as u64) * 86_400 - BEIJING_OFFSET_SEC;
        assert_eq!(beijing_day_index(cst_23_59_59), d_23);
        assert_eq!(beijing_day_index(cst_00_00_00), d_24);
        assert_eq!(next_beijing_midnight_unix(cst_23_59_59), cst_00_00_00);
    }

    #[test]
    fn restorable_archive_contains_all_files_and_prunes_older_than_14_days() {
        let tmp = std::env::temp_dir().join(format!("ai_arena_arch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("wasms")).unwrap();
        fs::write(tmp.join("arena.db"), b"fake-sqlite-db").unwrap();
        fs::write(tmp.join("wasms/bot-1.wasm"), b"fake-wasm-bytes").unwrap();

        let today = parse_date_to_day_index("2026-12-23").unwrap();
        let old_date = beijing_date_string(today - 15);
        fs::create_dir_all(archives_dir(&tmp)).unwrap();
        fs::write(archives_dir(&tmp).join(format!("{old_date}.zip")), b"old").unwrap();

        let live = LiveWorldState {
            saved_at: 1_700_000_000,
            bots: vec![SavedBotLiveState {
                id: "bot-1".to_string(),
                alive: true,
                x: 1200.0,
                y: 1300.0,
                energy: 500.0,
                recent_peak_energy: 500.0,
                kills: 5,
                deaths: 1,
                assists: 2,
                kill_times: Vec::new(),
                death_times: Vec::new(),
                assist_times: Vec::new(),
                damage_buckets: Vec::new(),
                kill_streak: 3,
                alive_sec: 99.0,
                weapon: 0,
                weapon_ammo: 0,
                weapon_ttl: 0.0,
            }],
        };

        let zip_path = create_restorable_archive(&tmp, "2026-12-23", today, 1_700_000_000, 1, &[], &[], &[], &live).unwrap();
        assert!(zip_path.exists());
        assert!(!archives_dir(&tmp).join(format!("{old_date}.zip")).exists(), "15-day-old archive should be pruned");

        // Restore into clean state and verify arena.db, wasms/bot-1.wasm, and refreshed live_state.json
        fs::remove_file(tmp.join("arena.db")).unwrap();
        fs::remove_file(tmp.join("wasms/bot-1.wasm")).unwrap();
        let restored = extract_archive_for_restore(&tmp, "2026-12-23", 1_799_999_999).unwrap();
        assert_eq!(restored.saved_at, 1_799_999_999);
        assert_eq!(restored.bots.len(), 1);
        assert_eq!(fs::read(tmp.join("arena.db")).unwrap(), b"fake-sqlite-db");
        assert_eq!(fs::read(tmp.join("wasms/bot-1.wasm")).unwrap(), b"fake-wasm-bytes");

        let _ = fs::remove_dir_all(&tmp);
    }
}
