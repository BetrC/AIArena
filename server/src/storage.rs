use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

#[derive(Clone, Debug, serde::Serialize)]
pub struct StoredBotSummary {
    pub id: String,
    pub owner_key: String,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub token: String,
    pub version: u32,
    pub created_at: u64,
    pub updated_at: u64,
    pub wasm_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct StoredBotRecord {
    pub id: String,
    pub owner_key: String,
    pub name: String,
    pub color: String,
    pub shape: String,
    pub token: String,
    pub version: u32,
}

pub struct BotStorage {
    conn: Connection,
    data_dir: PathBuf,
    wasm_dir: PathBuf,
}

impl BotStorage {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        let wasm_dir = data_dir.join("wasms");
        fs::create_dir_all(&wasm_dir).map_err(|err| format!("创建存储目录失败: {err}"))?;

        let db_path = data_dir.join("arena.db");
        let conn = Connection::open(db_path).map_err(|err| format!("打开数据库失败: {err}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS bots (
                id TEXT PRIMARY KEY,
                owner_key TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                color TEXT NOT NULL,
                shape TEXT NOT NULL,
                token TEXT NOT NULL,
                version INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS daily_leaderboard_history (
                season_date TEXT PRIMARY KEY,
                day_index INTEGER NOT NULL,
                settled_at INTEGER NOT NULL,
                player_count INTEGER NOT NULL,
                top10_json TEXT NOT NULL
            );",
        )
        .map_err(|err| format!("初始化数据表失败: {err}"))?;
        let _ = conn.execute(
            "ALTER TABLE bots ADD COLUMN owner_key TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE daily_leaderboard_history ADD COLUMN kill_top10_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE daily_leaderboard_history ADD COLUMN damage_top10_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );

        Ok(Self { conn, data_dir: data_dir.to_path_buf(), wasm_dir })
    }

    pub fn insert_bot(&self, record: &StoredBotRecord, wasm_bytes: &[u8]) -> Result<(), String> {
        let path = self.wasm_path(&record.id);
        fs::write(&path, wasm_bytes).map_err(|err| format!("保存 .wasm 文件失败: {err}"))?;

        let now = unix_now();
        self.conn
            .execute(
                "INSERT INTO bots (id, owner_key, name, color, shape, token, version, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    record.id,
                    record.owner_key,
                    record.name,
                    record.color,
                    record.shape,
                    record.token,
                    record.version,
                    now,
                    now
                ],
            )
            .map_err(|err| format!("写入 AI 记录失败: {err}"))?;
        Ok(())
    }

    pub fn update_bot(
        &self,
        record: &StoredBotRecord,
        wasm_bytes: Option<&[u8]>,
    ) -> Result<(), String> {
        if let Some(bytes) = wasm_bytes {
            let path = self.wasm_path(&record.id);
            fs::write(&path, bytes).map_err(|err| format!("覆盖 .wasm 文件失败: {err}"))?;
        }
        let now = unix_now();
        self.conn
            .execute(
                "UPDATE bots SET name = ?1, color = ?2, shape = ?3, version = ?4, updated_at = ?5 WHERE id = ?6",
                params![record.name, record.color, record.shape, record.version, now, record.id],
            )
            .map_err(|err| format!("更新 AI 记录失败: {err}"))?;
        Ok(())
    }

    pub fn delete_bot(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM bots WHERE id = ?1", params![id])
            .map_err(|err| format!("删除 AI 记录失败: {err}"))?;
        let path = self.wasm_path(id);
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    pub fn find_bot(&self, id: &str) -> Result<Option<StoredBotRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, owner_key, name, color, shape, token, version FROM bots WHERE id = ?1",
                params![id],
                |row| {
                    Ok(StoredBotRecord {
                        id: row.get(0)?,
                        owner_key: row.get(1)?,
                        name: row.get(2)?,
                        color: row.get(3)?,
                        shape: row.get(4)?,
                        token: row.get(5)?,
                        version: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(|err| format!("查询 AI 记录失败: {err}"))
    }

    pub fn list_bots_by_owner(&self, owner_key: &str) -> Result<Vec<StoredBotRecord>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, owner_key, name, color, shape, token, version FROM bots WHERE owner_key = ?1 ORDER BY created_at ASC")
            .map_err(|err| format!("查询玩家 AI 列表失败: {err}"))?;
        let rows = stmt
            .query_map(params![owner_key], |row| {
                Ok(StoredBotRecord {
                    id: row.get(0)?,
                    owner_key: row.get(1)?,
                    name: row.get(2)?,
                    color: row.get(3)?,
                    shape: row.get(4)?,
                    token: row.get(5)?,
                    version: row.get(6)?,
                })
            })
            .map_err(|err| format!("读取玩家 AI 列表失败: {err}"))?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|err| format!("解析玩家 AI 失败: {err}"))?);
        }
        Ok(list)
    }

    pub fn load_all_bots(&self) -> Result<Vec<(StoredBotRecord, Vec<u8>)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, owner_key, name, color, shape, token, version FROM bots ORDER BY created_at ASC")
            .map_err(|err| format!("准备查询失败: {err}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(StoredBotRecord {
                    id: row.get(0)?,
                    owner_key: row.get(1)?,
                    name: row.get(2)?,
                    color: row.get(3)?,
                    shape: row.get(4)?,
                    token: row.get(5)?,
                    version: row.get(6)?,
                })
            })
            .map_err(|err| format!("读取 AI 列表失败: {err}"))?;

        let mut loaded = Vec::new();
        for row in rows {
            let record = row.map_err(|err| format!("解析 AI 记录失败: {err}"))?;
            let path = self.wasm_path(&record.id);
            if let Ok(bytes) = fs::read(&path) {
                loaded.push((record, bytes));
            }
        }
        Ok(loaded)
    }


    pub fn list_all_bot_records(&self) -> Result<Vec<StoredBotSummary>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, owner_key, name, color, shape, token, version, created_at, updated_at FROM bots ORDER BY created_at ASC")
            .map_err(|err| format!("准备管理员查询失败: {err}"))?;
        let rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                Ok((
                    id,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, u32>(6)?,
                    row.get::<_, u64>(7)?,
                    row.get::<_, u64>(8)?,
                ))
            })
            .map_err(|err| format!("读取管理员 AI 列表失败: {err}"))?;

        let mut list = Vec::new();
        for row in rows {
            let (id, owner_key, name, color, shape, token, version, created_at, updated_at) =
                row.map_err(|err| format!("解析 AI 列表失败: {err}"))?;
            let wasm_bytes = fs::metadata(self.wasm_path(&id)).map(|m| m.len()).unwrap_or(0);
            list.push(StoredBotSummary {
                id,
                owner_key,
                name,
                color,
                shape,
                token,
                version,
                created_at,
                updated_at,
                wasm_bytes,
            });
        }
        Ok(list)
    }

    pub fn read_wasm(&self, id: &str) -> Result<Vec<u8>, String> {
        fs::read(self.wasm_path(id)).map_err(|err| format!("读取 .wasm 失败: {err}"))
    }


    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn reopen_connection(&mut self) -> Result<(), String> {
        let db_path = self.data_dir.join("arena.db");
        let conn = Connection::open(db_path).map_err(|err| format!("重新打开数据库失败: {err}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS daily_leaderboard_history (
                season_date TEXT PRIMARY KEY,
                day_index INTEGER NOT NULL,
                settled_at INTEGER NOT NULL,
                player_count INTEGER NOT NULL,
                top10_json TEXT NOT NULL
            );",
        )
        .map_err(|err| format!("初始化历史表失败: {err}"))?;
        let _ = conn.execute(
            "ALTER TABLE daily_leaderboard_history ADD COLUMN kill_top10_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE daily_leaderboard_history ADD COLUMN damage_top10_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        self.conn = conn;
        Ok(())
    }

    pub fn save_daily_history(
        &self,
        season_date: &str,
        day_index: i64,
        settled_at: u64,
        player_count: usize,
        top10: &[crate::protocol::LeaderboardEntry],
        kill_top10: &[crate::protocol::LeaderboardEntry],
        damage_top10: &[crate::protocol::LeaderboardEntry],
    ) -> Result<(), String> {
        let top10_json = serde_json::to_string(top10)
            .map_err(|e| format!("序列化历史前十名失败: {e}"))?;
        let kill_top10_json = serde_json::to_string(kill_top10)
            .map_err(|e| format!("序列化历史击杀前十名失败: {e}"))?;
        let damage_top10_json = serde_json::to_string(damage_top10)
            .map_err(|e| format!("序列化历史伤害前十名失败: {e}"))?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO daily_leaderboard_history (season_date, day_index, settled_at, player_count, top10_json, kill_top10_json, damage_top10_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![season_date, day_index, settled_at, player_count as i64, top10_json, kill_top10_json, damage_top10_json],
            )
            .map_err(|e| format!("写入每日历史榜失败: {e}"))?;
        let cutoff = day_index - crate::archive::ARCHIVE_RETENTION_DAYS;
        let _ = self.conn.execute(
            "DELETE FROM daily_leaderboard_history WHERE day_index < ?1",
            params![cutoff],
        );
        Ok(())
    }

    pub fn list_daily_history(&self, limit: usize) -> Result<Vec<crate::archive::DailySeasonSummary>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT season_date, settled_at, player_count, top10_json, kill_top10_json, damage_top10_json FROM daily_leaderboard_history ORDER BY day_index DESC LIMIT ?1")
            .map_err(|e| format!("查询历史榜失败: {e}"))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let date: String = row.get(0)?;
                let settled_at: u64 = row.get(1)?;
                let player_count: i64 = row.get(2)?;
                let top10_json: String = row.get(3)?;
                let kill_top10_json: String = row.get::<_, Option<String>>(4)?.unwrap_or_else(|| "[]".to_string());
                let damage_top10_json: String = row.get::<_, Option<String>>(5)?.unwrap_or_else(|| "[]".to_string());
                Ok((date, settled_at, player_count.max(0) as usize, top10_json, kill_top10_json, damage_top10_json))
            })
            .map_err(|e| format!("读取历史榜失败: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            let (date, settled_at, player_count, top10_json, kill_top10_json, damage_top10_json) =
                row.map_err(|e| format!("解析历史榜行失败: {e}"))?;
            let top10: Vec<crate::protocol::LeaderboardEntry> =
                serde_json::from_str(&top10_json).unwrap_or_default();
            let kill_top10: Vec<crate::protocol::LeaderboardEntry> =
                serde_json::from_str(&kill_top10_json).unwrap_or_default();
            let damage_top10: Vec<crate::protocol::LeaderboardEntry> =
                serde_json::from_str(&damage_top10_json).unwrap_or_default();
            out.push(crate::archive::DailySeasonSummary {
                date,
                settled_at,
                player_count,
                top10,
                kill_top10,
                damage_top10,
            });
        }
        Ok(out)
    }

    fn wasm_path(&self, id: &str) -> PathBuf {
        self.wasm_dir.join(format!("{id}.wasm"))
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
