use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDate};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Value};
use walkdir::WalkDir;

use crate::api::{
    DailyMix, LocalRootInfo, PlaylistEntry, PlaylistSummary, SoundCloudHit, StatsSummary,
    TrackItem, TrackSource,
};

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "mp4"];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn fnv1a_64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

const AUDIO_CACHE_LIMIT: u64 = 2 * 1024 * 1024 * 1024;

/// Delete the oldest files until the directories together fit in `limit` bytes.
fn prune_cache(dirs: &[PathBuf], limit: u64) {
    let mut files = Vec::new();
    for entry in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            files.push((modified, meta.len(), entry.path()));
        }
    }
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

fn sanitize_profile_id(pid: &str) -> String {
    let cleaned: String = pid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

/// Pure-Rust in-process Vortex Core engine:
/// - Per-profile isolated SQLite library (`vortex.db`)
/// - Local music folder scanner & embedded cover extractor (`walkdir` + `lofty`)
/// - Listening stats, streaks, daily mixes, search ranker & audio/image caches
/// Zero external sidecar processes, zero pipes, 100% Vortex native Rust.
pub struct VortexCore {
    pub base_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub tools_dir: PathBuf,
    pub yt_cache_dir: PathBuf,
    pub sc_cache_dir: PathBuf,
    pub img_cache_dir: PathBuf,
    active_profile: RwLock<String>,
    db_state: Mutex<Option<(String, Connection)>>,
    sc_client_id: RwLock<Option<(String, Instant)>>,
}

impl VortexCore {
    pub fn new(initial_profile_id: &str) -> Result<Self, String> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Vortex");
        let profiles_dir = base_dir.join("profiles");
        let tools_dir = base_dir.join("tools");
        let cache_home = base_dir.join("cache");
        let yt_cache_dir = cache_home.join("yt_audio");
        let sc_cache_dir = cache_home.join("sc_audio");
        let img_cache_dir = cache_home.join("img_cache");

        for dir in [
            &base_dir,
            &profiles_dir,
            &tools_dir,
            &yt_cache_dir,
            &sc_cache_dir,
            &img_cache_dir,
        ] {
            let _ = std::fs::create_dir_all(dir);
        }

        let safe_pid = sanitize_profile_id(initial_profile_id);
        let core = Self {
            base_dir,
            profiles_dir,
            tools_dir,
            yt_cache_dir,
            sc_cache_dir,
            img_cache_dir,
            active_profile: RwLock::new(safe_pid),
            db_state: Mutex::new(None),
            sc_client_id: RwLock::new(None),
        };

        // Keep the streaming cache bounded (offline downloads live elsewhere).
        let cache_dirs = [core.yt_cache_dir.clone(), core.sc_cache_dir.clone()];
        std::thread::spawn(move || prune_cache(&cache_dirs, AUDIO_CACHE_LIMIT));

        // Ensure DB opens cleanly right away
        core.with_db(|_| Ok(()))?;
        Ok(core)
    }

    pub fn set_active_profile(&self, profile_id: &str) {
        let safe = sanitize_profile_id(profile_id);
        if let Ok(mut guard) = self.active_profile.write() {
            *guard = safe;
        }
        if let Ok(mut db_guard) = self.db_state.lock() {
            *db_guard = None;
        }
        let _ = self.with_db(|_| Ok(()));
    }

    pub fn delete_profile_data(&self, profile_id: &str) {
        let safe = sanitize_profile_id(profile_id);
        if let Ok(mut db_guard) = self.db_state.lock() {
            if let Some((ref cur, _)) = *db_guard {
                if cur == &safe {
                    *db_guard = None;
                }
            }
        }
        let dir = self.profiles_dir.join(&safe);
        let _ = std::fs::remove_dir_all(dir);
    }

    pub fn cached_sc_client_id(&self) -> Option<String> {
        let guard = self.sc_client_id.read().ok()?;
        let (id, at) = guard.as_ref()?;
        if at.elapsed().as_secs() < 12 * 3600 {
            Some(id.clone())
        } else {
            None
        }
    }

    pub fn set_sc_client_id(&self, id: String) {
        if let Ok(mut guard) = self.sc_client_id.write() {
            *guard = Some((id, Instant::now()));
        }
    }

    fn current_profile_id(&self) -> String {
        self.active_profile
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "default".to_string())
    }

    fn open_profile_db(&self, pid: &str) -> Result<Connection, String> {
        let dir = self.profiles_dir.join(pid);
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("vortex.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Error abriendo base de datos local: {e}"))?;
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 3000;",
        );
        init_schema(&conn)?;
        self.maybe_migrate_legacy_db(&conn);
        Ok(conn)
    }

    fn with_db<T, F>(&self, f: F) -> Result<T, String>
    where
        F: FnOnce(&Connection) -> Result<T, String>,
    {
        let pid = self.current_profile_id();
        let mut guard = self
            .db_state
            .lock()
            .map_err(|_| "Bloqueo interno en base de datos".to_string())?;
        let needs_open = match *guard {
            Some((ref open_pid, _)) => open_pid != &pid,
            None => true,
        };
        if needs_open {
            let conn = self.open_profile_db(&pid)?;
            *guard = Some((pid, conn));
        }
        let (_, ref conn) = guard.as_ref().unwrap();
        f(conn)
    }

    /// One-time migration for existing Vortex users upgrading from the old sidecar DB
    /// (`%LOCALAPPDATA%\Vortex\data\nuvo\library.db`) so their likes, playlists, local folders,
    /// and playback history carry over seamlessly into their first native Vortex profile.
    fn maybe_migrate_legacy_db(&self, conn: &Connection) {
        let sentinel = self.profiles_dir.join(".legacy_v1_migrated");
        if sentinel.exists() {
            return;
        }
        let legacy_path = self.base_dir.join("data").join("nuvo").join("library.db");
        if !legacy_path.is_file() {
            return;
        }
        let existing_count: i64 = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM liked_tracks) + (SELECT COUNT(*) FROM playlists) + (SELECT COUNT(*) FROM playback_events)",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if existing_count > 0 {
            let _ = std::fs::write(&sentinel, "skipped");
            return;
        }

        let Ok(legacy) = Connection::open_with_flags(&legacy_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            return;
        };

        let mut tables: HashSet<String> = HashSet::new();
        if let Ok(mut stmt) = legacy.prepare("SELECT name FROM sqlite_master WHERE type='table'") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for name in rows.flatten() {
                    tables.insert(name);
                }
            }
        }

        // Helper to inspect columns of a legacy table safely
        let cols_of = |tbl: &str| -> HashSet<String> {
            let mut set = HashSet::new();
            if let Ok(mut stmt) = legacy.prepare(&format!("PRAGMA table_info({tbl})")) {
                if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
                    for c in rows.flatten() {
                        set.insert(c);
                    }
                }
            }
            set
        };

        // 1. Migrate liked tracks (library_tracks)
        for tbl in ["library_tracks", "liked_tracks"] {
            if !tables.contains(tbl) {
                continue;
            }
            let cols = cols_of(tbl);
            let snap_col = if cols.contains("track_snapshot") {
                Some("track_snapshot")
            } else if cols.contains("snapshot") {
                Some("snapshot")
            } else if cols.contains("track_json") {
                Some("track_json")
            } else {
                None
            };
            let id_col = if cols.contains("track_id") {
                Some("track_id")
            } else if cols.contains("id") {
                Some("id")
            } else {
                None
            };
            let ts_col = if cols.contains("added_at") {
                "added_at"
            } else if cols.contains("created_at") {
                "created_at"
            } else {
                "0"
            };
            if let (Some(ic), Some(sc)) = (id_col, snap_col) {
                let sql = format!("SELECT {ic}, {sc}, {ts_col} FROM {tbl}");
                if let Ok(mut stmt) = legacy.prepare(&sql) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2).unwrap_or(0),
                        ))
                    }) {
                        for (tid, snap, ts) in rows.flatten() {
                            let ts_fixed = if ts > 0 { ts } else { now_ms() };
                            let _ = conn.execute(
                                "INSERT OR IGNORE INTO liked_tracks (track_id, snapshot, added_at) VALUES (?1, ?2, ?3)",
                                params![tid, snap, ts_fixed],
                            );
                        }
                    }
                }
            }
        }

        // 2. Migrate playlists & playlist items
        if tables.contains("playlists") {
            let cols = cols_of("playlists");
            let title_col = if cols.contains("title") {
                "title"
            } else if cols.contains("name") {
                "name"
            } else {
                ""
            };
            if cols.contains("id") && !title_col.is_empty() {
                let ts_col = if cols.contains("created_at") {
                    "created_at"
                } else {
                    "0"
                };
                let sql = format!("SELECT id, {title_col}, {ts_col} FROM playlists");
                if let Ok(mut stmt) = legacy.prepare(&sql) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2).unwrap_or(0),
                        ))
                    }) {
                        for (pid, title, ts) in rows.flatten() {
                            let ts_fixed = if ts > 0 { ts } else { now_ms() };
                            let _ = conn.execute(
                                "INSERT OR IGNORE INTO playlists (id, title, created_at) VALUES (?1, ?2, ?3)",
                                params![pid, title, ts_fixed],
                            );
                        }
                    }
                }
            }
        }

        for tbl in ["playlist_items", "playlist_tracks"] {
            if !tables.contains(tbl) {
                continue;
            }
            let cols = cols_of(tbl);
            let snap_col = if cols.contains("track_snapshot") {
                Some("track_snapshot")
            } else if cols.contains("snapshot") {
                Some("snapshot")
            } else if cols.contains("track_json") {
                Some("track_json")
            } else {
                None
            };
            if cols.contains("playlist_id") && cols.contains("track_id") {
                if let Some(sc) = snap_col {
                    let id_expr = if cols.contains("id") {
                        "CAST(id AS TEXT)"
                    } else if cols.contains("item_id") {
                        "CAST(item_id AS TEXT)"
                    } else {
                        "CAST(rowid AS TEXT)"
                    };
                    let pos_expr = if cols.contains("position") {
                        "position"
                    } else {
                        "rowid"
                    };
                    let sql = format!(
                        "SELECT {id_expr}, playlist_id, track_id, {sc}, {pos_expr} FROM {tbl}"
                    );
                    if let Ok(mut stmt) = legacy.prepare(&sql) {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, String>(2)?,
                                r.get::<_, String>(3)?,
                                r.get::<_, i64>(4).unwrap_or(0),
                            ))
                        }) {
                            let ts = now_ms();
                            for (iid, pid, tid, snap, pos) in rows.flatten() {
                                let _ = conn.execute(
                                    "INSERT OR IGNORE INTO playlist_items (item_id, playlist_id, track_id, snapshot, position, added_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                                    params![iid, pid, tid, snap, pos, ts],
                                );
                            }
                        }
                    }
                }
            }
        }

        // 3. Migrate playback events
        if tables.contains("playback_events") {
            let cols = cols_of("playback_events");
            let snap_col = if cols.contains("track_snapshot") {
                Some("track_snapshot")
            } else if cols.contains("snapshot") {
                Some("snapshot")
            } else {
                None
            };
            if cols.contains("track_id") {
                if let Some(sc) = snap_col {
                    let ms_expr = if cols.contains("played_ms") {
                        "played_ms"
                    } else if cols.contains("listened_ms") {
                        "listened_ms"
                    } else {
                        "0"
                    };
                    let ts_expr = if cols.contains("played_at") {
                        "played_at"
                    } else if cols.contains("created_at") {
                        "created_at"
                    } else {
                        "0"
                    };
                    let sql = format!(
                        "SELECT track_id, {sc}, {ms_expr}, {ts_expr} FROM playback_events"
                    );
                    if let Ok(mut stmt) = legacy.prepare(&sql) {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, i64>(2).unwrap_or(0),
                                r.get::<_, i64>(3).unwrap_or(0),
                            ))
                        }) {
                            let fallback_day = today_key();
                            for (tid, snap, pms, pat) in rows.flatten() {
                                let (title, artist) = serde_json::from_str::<Value>(&snap)
                                    .ok()
                                    .and_then(|v| TrackItem::from_snapshot(&v))
                                    .map(|t| (t.title, t.artist))
                                    .unwrap_or_else(|| ("Sin título".into(), "Artista".into()));
                                let ts_ms = if pat > 1_000_000_000_000 {
                                    pat
                                } else if pat > 1_000_000_000 {
                                    pat * 1000
                                } else {
                                    now_ms()
                                };
                                let day = chrono::DateTime::from_timestamp_millis(ts_ms)
                                    .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d").to_string())
                                    .unwrap_or_else(|| fallback_day.clone());
                                let _ = conn.execute(
                                    "INSERT INTO playback_events (track_id, artist, title, snapshot, played_ms, completed, played_at, day_key) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7)",
                                    params![tid, artist, title, snap, pms.max(0), ts_ms, day],
                                );
                            }
                        }
                    }
                }
            }
        }

        // 4. Migrate local roots
        if tables.contains("local_roots") {
            let cols = cols_of("local_roots");
            if cols.contains("path") {
                if let Ok(mut stmt) = legacy.prepare("SELECT path FROM local_roots") {
                    if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                        for p in rows.flatten() {
                            if Path::new(&p).is_dir() {
                                let _ = conn.execute(
                                    "INSERT OR IGNORE INTO local_roots (path, status, files) VALUES (?1, 'ok', 0)",
                                    params![p],
                                );
                            }
                        }
                    }
                }
            }
        }

        // Also seed any legacy cached audio files into yt_cache_dir
        let legacy_audio = self.base_dir.join("cache").join("nuvo").join("audio");
        if legacy_audio.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&legacy_audio) {
                for entry in entries.flatten() {
                    let src = entry.path();
                    if src.is_file() {
                        let dst = self.yt_cache_dir.join(entry.file_name());
                        if !dst.exists() {
                            let _ = std::fs::copy(&src, &dst);
                        }
                    }
                }
            }
        }

        let _ = std::fs::write(&sentinel, "ok");
    }

    // =========================================================================
    // LIKES & HISTORY
    // =========================================================================

    pub fn list_liked(&self) -> Result<Vec<TrackItem>, String> {
        self.with_db(|conn| {
            let mut stmt = conn
                .prepare("SELECT snapshot FROM liked_tracks ORDER BY added_at DESC LIMIT 1000")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for snap in rows.flatten() {
                if let Ok(v) = serde_json::from_str::<Value>(&snap) {
                    if let Some(tr) = TrackItem::from_snapshot(&v) {
                        out.push(tr);
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn like_track(&self, track: &TrackItem) -> Result<(), String> {
        let snap = serde_json::to_string(&track.to_snapshot()).map_err(|e| e.to_string())?;
        self.with_db(|conn| {
            conn.execute(
                "INSERT INTO liked_tracks (track_id, snapshot, added_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(track_id) DO UPDATE SET snapshot = excluded.snapshot, added_at = excluded.added_at",
                params![track.id, snap, now_ms()],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn unlike_track(&self, track_id: &str) -> Result<(), String> {
        self.with_db(|conn| {
            conn.execute("DELETE FROM liked_tracks WHERE track_id = ?1", params![track_id])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn record_play(&self, track: &TrackItem, played_ms: u64, completed: bool) {
        if played_ms < 5_000 && !completed {
            return;
        }
        let Ok(snap) = serde_json::to_string(&track.to_snapshot()) else {
            return;
        };
        let _ = self.with_db(|conn| {
            conn.execute(
                "INSERT INTO playback_events (track_id, artist, title, snapshot, played_ms, completed, played_at, day_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    track.id,
                    track.artist,
                    track.title,
                    snap,
                    played_ms as i64,
                    if completed { 1i64 } else { 0i64 },
                    now_ms(),
                    today_key(),
                ],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        });
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<TrackItem>, String> {
        self.with_db(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT track_id, snapshot FROM playback_events
                     ORDER BY played_at DESC LIMIT ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([limit as i64 * 4], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| e.to_string())?;
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for (tid, snap) in rows.flatten() {
                if !seen.insert(tid) {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<Value>(&snap) {
                    if let Some(tr) = TrackItem::from_snapshot(&v) {
                        out.push(tr);
                        if out.len() >= limit {
                            break;
                        }
                    }
                }
            }
            Ok(out)
        })
    }

    // =========================================================================
    // PLAYLISTS
    // =========================================================================

    pub fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, String> {
        self.with_db(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT p.id, p.title, COUNT(pi.item_id) as cnt,
                            (SELECT pi2.snapshot FROM playlist_items pi2
                             WHERE pi2.playlist_id = p.id
                             ORDER BY pi2.position ASC LIMIT 1) as first_snap
                     FROM playlists p
                     LEFT JOIN playlist_items pi ON pi.playlist_id = p.id
                     GROUP BY p.id
                     ORDER BY p.created_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    let first_snap: Option<String> = r.get(3)?;
                    let (first_track_id, cover_url) = first_snap
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<Value>(s).ok())
                        .and_then(|v| TrackItem::from_snapshot(&v))
                        .map(|tr| {
                            let cov = tr.cover_url.clone().or_else(|| {
                                if tr.source == TrackSource::YouTube && !tr.id.starts_with("sp:") {
                                    let bare = tr.id.strip_prefix("yt:").unwrap_or(&tr.id);
                                    if bare.len() == 11 {
                                        return Some(format!("https://i.ytimg.com/vi/{bare}/hqdefault.jpg"));
                                    }
                                }
                                None
                            });
                            (Some(tr.id), cov)
                        })
                        .unwrap_or((None, None));
                    Ok(PlaylistSummary {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        track_count: r.get(2)?,
                        cover_url,
                        first_track_id,
                    })
                })
                .map_err(|e| e.to_string())?;
            Ok(rows.flatten().collect())
        })
    }

    pub fn create_playlist(&self, title: &str) -> Result<PlaylistSummary, String> {
        let clean = title.trim();
        let final_title = if clean.is_empty() { "Nueva playlist" } else { clean };
        let id = format!("pl-{:x}-{:x}", now_ms(), rand::random::<u32>());
        self.with_db(|conn| {
            conn.execute(
                "INSERT INTO playlists (id, title, created_at) VALUES (?1, ?2, ?3)",
                params![id, final_title, now_ms()],
            )
            .map_err(|e| e.to_string())?;
            Ok(PlaylistSummary {
                id,
                title: final_title.to_string(),
                track_count: 0,
                cover_url: None,
                first_track_id: None,
            })
        })
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), String> {
        self.with_db(|conn| {
            conn.execute("DELETE FROM playlist_items WHERE playlist_id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn get_playlist_items(&self, playlist_id: &str) -> Result<Vec<PlaylistEntry>, String> {
        self.with_db(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT item_id, snapshot FROM playlist_items
                     WHERE playlist_id = ?1
                     ORDER BY position ASC, added_at ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![playlist_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for (item_id, snap) in rows.flatten() {
                if let Ok(v) = serde_json::from_str::<Value>(&snap) {
                    if let Some(track) = TrackItem::from_snapshot(&v) {
                        out.push(PlaylistEntry { item_id, track });
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn add_track_to_playlist(&self, playlist_id: &str, track: &TrackItem) -> Result<(), String> {
        let snap = serde_json::to_string(&track.to_snapshot()).map_err(|e| e.to_string())?;
        let item_id = format!("it-{:x}-{:x}", now_ms(), rand::random::<u32>());
        self.with_db(|conn| {
            let next_pos: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_items WHERE playlist_id = ?1",
                    params![playlist_id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            conn.execute(
                "INSERT INTO playlist_items (item_id, playlist_id, track_id, snapshot, position, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![item_id, playlist_id, track.id, snap, next_pos, now_ms()],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn remove_playlist_item(&self, playlist_id: &str, item_id: &str) -> Result<(), String> {
        self.with_db(|conn| {
            conn.execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1 AND item_id = ?2",
                params![playlist_id, item_id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    // =========================================================================
    // STATS & DAILY MIXES
    // =========================================================================

    pub fn stats_overview(&self) -> StatsSummary {
        let Ok(summary) = self.with_db(|conn| {
            let (total_plays, total_ms, unique_tracks, unique_artists, active_days): (
                u64,
                u64,
                u64,
                u64,
                u64,
            ) = conn
                .query_row(
                    "SELECT
                        COUNT(*),
                        COALESCE(SUM(played_ms), 0),
                        COUNT(DISTINCT track_id),
                        COUNT(DISTINCT LOWER(TRIM(artist))),
                        COUNT(DISTINCT day_key)
                     FROM playback_events",
                    [],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0).unwrap_or(0).max(0) as u64,
                            r.get::<_, i64>(1).unwrap_or(0).max(0) as u64,
                            r.get::<_, i64>(2).unwrap_or(0).max(0) as u64,
                            r.get::<_, i64>(3).unwrap_or(0).max(0) as u64,
                            r.get::<_, i64>(4).unwrap_or(0).max(0) as u64,
                        ))
                    },
                )
                .unwrap_or((0, 0, 0, 0, 0));

            // Streak calculation (consecutive days ending today or yesterday)
            let mut days: Vec<NaiveDate> = Vec::new();
            if let Ok(mut stmt) =
                conn.prepare("SELECT DISTINCT day_key FROM playback_events ORDER BY day_key DESC")
            {
                if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                    for d in rows.flatten() {
                        if let Ok(parsed) = NaiveDate::parse_from_str(&d, "%Y-%m-%d") {
                            days.push(parsed);
                        }
                    }
                }
            }
            let current_streak = compute_streak(&days);

            // Top tracks
            let mut top_tracks = Vec::new();
            if let Ok(mut stmt) = conn.prepare(
                "SELECT track_id, MAX(snapshot), COUNT(*) as plays, COALESCE(SUM(played_ms), 0) as ms
                 FROM playback_events
                 GROUP BY track_id
                 ORDER BY plays DESC, ms DESC
                 LIMIT 15",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2).unwrap_or(0).max(0) as u64,
                        r.get::<_, i64>(3).unwrap_or(0).max(0) as u64,
                    ))
                }) {
                    for (snap, plays, ms) in rows.flatten() {
                        if let Ok(v) = serde_json::from_str::<Value>(&snap) {
                            if let Some(tr) = TrackItem::from_snapshot(&v) {
                                top_tracks.push((tr, plays, ms));
                            }
                        }
                    }
                }
            }

            // Top artists
            let mut top_artists = Vec::new();
            if let Ok(mut stmt) = conn.prepare(
                "SELECT artist, COUNT(*) as plays, COALESCE(SUM(played_ms), 0) as ms
                 FROM playback_events
                 WHERE TRIM(artist) != ''
                 GROUP BY LOWER(TRIM(artist))
                 ORDER BY ms DESC, plays DESC
                 LIMIT 12",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1).unwrap_or(0).max(0) as u64,
                        r.get::<_, i64>(2).unwrap_or(0).max(0) as u64,
                    ))
                }) {
                    for item in rows.flatten() {
                        top_artists.push(item);
                    }
                }
            }

            Ok(StatsSummary {
                total_plays,
                total_ms,
                unique_tracks,
                unique_artists,
                active_days,
                current_streak,
                top_tracks,
                top_artists,
            })
        }) else {
            return StatsSummary::default();
        };
        summary
    }

    pub fn daily_mixes(&self) -> Vec<DailyMix> {
        let liked = self.list_liked().unwrap_or_default();
        let history = self.list_history(50).unwrap_or_default();
        let stats = self.stats_overview();

        let mut pool: Vec<TrackItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for (tr, _, _) in &stats.top_tracks {
            if seen.insert(tr.id.clone()) {
                pool.push(tr.clone());
            }
        }
        for tr in &liked {
            if seen.insert(tr.id.clone()) {
                pool.push(tr.clone());
            }
        }
        for tr in &history {
            if seen.insert(tr.id.clone()) {
                pool.push(tr.clone());
            }
        }

        if pool.is_empty() {
            return Vec::new();
        }

        let mut mixes = Vec::new();

        // Mix 1: "Para ti" — blend of most played + liked
        mixes.push(DailyMix {
            id: "for_you".to_string(),
            title: "Para ti".to_string(),
            subtitle: "Elegidas según lo que escuchas y te gusta".to_string(),
            tracks: pool.iter().take(25).cloned().collect(),
        });

        // Mix 2..4: Artist mixes for top artists with >= 2 tracks in library/history
        let mut by_artist: HashMap<String, (String, Vec<TrackItem>)> = HashMap::new();
        for tr in &pool {
            let primary = tr
                .artist
                .split(&[',', '&'][..])
                .next()
                .unwrap_or(&tr.artist)
                .trim();
            if primary.is_empty()
                || primary.eq_ignore_ascii_case("Artista desconocido")
                || primary.eq_ignore_ascii_case("YouTube")
            {
                continue;
            }
            let key = primary.to_lowercase();
            let entry = by_artist
                .entry(key)
                .or_insert_with(|| (primary.to_string(), Vec::new()));
            entry.1.push(tr.clone());
        }

        let mut artist_groups: Vec<(String, Vec<TrackItem>)> = by_artist
            .into_values()
            .filter(|(_, list)| list.len() >= 2)
            .collect();
        artist_groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        for (i, (artist_name, tracks)) in artist_groups.into_iter().take(3).enumerate() {
            mixes.push(DailyMix {
                id: format!("artist_mix_{}", i + 1),
                title: format!("Mix de {artist_name}"),
                subtitle: format!("{artist_name} y artistas cercanos"),
                tracks: tracks.into_iter().take(25).collect(),
            });
        }

        if mixes.len() < 2 && liked.len() >= 2 {
            mixes.push(DailyMix {
                id: "recently_liked".to_string(),
                title: "Recién gustadas".to_string(),
                subtitle: "Tus últimas canciones guardadas".to_string(),
                tracks: liked.into_iter().take(25).collect(),
            });
        }

        mixes
    }

    // =========================================================================
    // LOCAL MUSIC SCANNER & EMBEDDED COVERS
    // =========================================================================

    pub fn add_local_root(&self, path: &str) -> Result<(), String> {
        let p = Path::new(path);
        if !p.is_dir() {
            return Err("La carpeta seleccionada no existe.".into());
        }
        let canonical = p.to_string_lossy().to_string();
        self.with_db(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO local_roots (path, status, files) VALUES (?1, 'ok', 0)",
                params![canonical],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })?;
        let _ = self.rescan_local();
        Ok(())
    }

    pub fn remove_local_root(&self, id: i64) -> Result<(), String> {
        self.with_db(|conn| {
            conn.execute("DELETE FROM local_tracks WHERE root_id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM local_roots WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn list_local_roots(&self) -> Result<Vec<LocalRootInfo>, String> {
        self.with_db(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, path, status, files FROM local_roots ORDER BY id ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(LocalRootInfo {
                        id: r.get(0)?,
                        path: r.get(1)?,
                        status: r.get(2)?,
                        files: r.get(3)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            Ok(rows.flatten().collect())
        })
    }

    pub fn rescan_local(&self) -> Result<usize, String> {
        let roots = self.list_local_roots()?;
        let mut total_scanned = 0usize;

        for root in roots {
            let root_path = Path::new(&root.path);
            if !root_path.is_dir() {
                let _ = self.with_db(|conn| {
                    conn.execute(
                        "UPDATE local_roots SET status = 'missing', files = 0 WHERE id = ?1",
                        params![root.id],
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(())
                });
                continue;
            }

            let mut found_records: Vec<(String, String, String, String, String, u64, i64)> =
                Vec::new();

            for entry in WalkDir::new(root_path).follow_links(false).into_iter().flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .unwrap_or_default();
                if !AUDIO_EXTS.contains(&ext.as_str()) {
                    continue;
                }

                let file_str = path.to_string_lossy().to_string();
                let track_id = format!("local:{:016x}", fnv1a_64(&file_str.to_lowercase()));
                let fallback_title = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Sin título")
                    .to_string();
                let fallback_album = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();

                let mut title = fallback_title;
                let mut artist = "Artista desconocido".to_string();
                let mut album = fallback_album;
                let mut duration_ms = 0u64;

                if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
                    duration_ms = tagged.properties().duration().as_millis() as u64;
                    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                        if let Some(t) = tag.title() {
                            if !t.trim().is_empty() {
                                title = t.trim().to_string();
                            }
                        }
                        if let Some(a) = tag.artist() {
                            if !a.trim().is_empty() {
                                artist = a.trim().to_string();
                            }
                        }
                        if let Some(al) = tag.album() {
                            if !al.trim().is_empty() {
                                album = al.trim().to_string();
                            }
                        }
                    }
                }

                let modified = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                found_records.push((
                    track_id,
                    file_str,
                    title,
                    artist,
                    album,
                    duration_ms,
                    modified,
                ));
            }

            let count = found_records.len() as i64;
            total_scanned += found_records.len();

            self.with_db(|conn| {
                conn.execute("DELETE FROM local_tracks WHERE root_id = ?1", params![root.id])
                    .map_err(|e| e.to_string())?;
                let mut stmt = conn
                    .prepare(
                        "INSERT OR REPLACE INTO local_tracks
                         (track_id, root_id, file_path, title, artist, album, duration_ms, modified_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    )
                    .map_err(|e| e.to_string())?;
                for (tid, fp, title, artist, album, dur, mtime) in &found_records {
                    let _ = stmt.execute(params![
                        tid,
                        root.id,
                        fp,
                        title,
                        artist,
                        album,
                        *dur as i64,
                        mtime,
                    ]);
                }
                conn.execute(
                    "UPDATE local_roots SET status = 'ok', files = ?1 WHERE id = ?2",
                    params![count, root.id],
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })?;
        }

        Ok(total_scanned)
    }

    pub fn list_local_tracks(&self, query: Option<&str>) -> Result<Vec<TrackItem>, String> {
        let q_clean = query.map(|s| s.trim().to_lowercase()).unwrap_or_default();
        self.with_db(|conn| {
            let mut stmt = if q_clean.is_empty() {
                conn.prepare(
                    "SELECT track_id, title, artist, album, duration_ms
                     FROM local_tracks
                     ORDER BY title COLLATE NOCASE ASC LIMIT 500",
                )
            } else {
                conn.prepare(
                    "SELECT track_id, title, artist, album, duration_ms
                     FROM local_tracks
                     WHERE LOWER(title) LIKE ?1 OR LOWER(artist) LIKE ?1 OR LOWER(album) LIKE ?1
                     ORDER BY title COLLATE NOCASE ASC LIMIT 200",
                )
            }
            .map_err(|e| e.to_string())?;

            let mut out = Vec::new();
            let map_row = |r: &rusqlite::Row| -> rusqlite::Result<TrackItem> {
                let id: String = r.get(0)?;
                let title: String = r.get(1)?;
                let artist: String = r.get(2)?;
                let album: String = r.get(3)?;
                let duration_ms = r.get::<_, i64>(4).unwrap_or(0).max(0) as u64;
                let mut item = TrackItem {
                    id,
                    title,
                    artist,
                    album,
                    duration_ms,
                    source: TrackSource::Local,
                    cover_url: None,
                    raw_snapshot: Value::Null,
                };
                item.raw_snapshot = item.to_snapshot();
                Ok(item)
            };

            if q_clean.is_empty() {
                let rows = stmt.query_map([], map_row).map_err(|e| e.to_string())?;
                for r in rows.flatten() {
                    out.push(r);
                }
            } else {
                let like = format!("%{q_clean}%");
                let rows = stmt
                    .query_map(params![like], map_row)
                    .map_err(|e| e.to_string())?;
                for r in rows.flatten() {
                    out.push(r);
                }
            }
            Ok(out)
        })
    }

    pub fn local_track_path(&self, track_id: &str) -> Result<PathBuf, String> {
        self.with_db(|conn| {
            let path: String = conn
                .query_row(
                    "SELECT file_path FROM local_tracks WHERE track_id = ?1",
                    params![track_id],
                    |r| r.get(0),
                )
                .map_err(|_| "No se encontró la ruta del archivo local".to_string())?;
            Ok(PathBuf::from(path))
        })
    }

    pub fn local_track_cover(&self, track_id: &str) -> Option<Vec<u8>> {
        let key = format!("local_cover:{track_id}");
        let cache_path = self.img_cache_dir.join(format!("{:016x}.img", fnv1a_64(&key)));
        if let Ok(cached) = std::fs::read(&cache_path) {
            if cached.len() > 64 {
                return Some(cached);
            }
        }
        let file_path = self.local_track_path(track_id).ok()?;

        // 1. Embedded audio tag picture via lofty
        if let Ok(tagged) = Probe::open(&file_path).and_then(|p| p.read()) {
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(pic) = tag.pictures().first() {
                    let bytes = pic.data().to_vec();
                    if bytes.len() > 64 {
                        let _ = std::fs::write(&cache_path, &bytes);
                        return Some(bytes);
                    }
                }
            }
        }

        // 2. Sidecar folder artwork (`cover.jpg`, `folder.jpg`, `front.jpg`, etc.)
        if let Some(parent) = file_path.parent() {
            for name in ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg"] {
                let candidate = parent.join(name);
                if candidate.is_file() {
                    if let Ok(bytes) = std::fs::read(&candidate) {
                        if bytes.len() > 64 {
                            let _ = std::fs::write(&cache_path, &bytes);
                            return Some(bytes);
                        }
                    }
                }
            }
        }

        None
    }

    // =========================================================================
    // AUDIO CACHE & OPTIONAL EXTERNAL TOOLS
    // =========================================================================

    pub fn clear_audio_cache(&self) -> Result<String, String> {
        for dir in [&self.yt_cache_dir, &self.sc_cache_dir] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_file() {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }
        Ok("Caché de audio vaciada correctamente".into())
    }

    pub fn find_tool(&self, name: &str) -> Option<PathBuf> {
        let mut candidates = vec![self.tools_dir.join(name)];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(name));
                candidates.push(dir.join("bin").join(name));
            }
        }
        if let Some(local) = dirs::data_local_dir() {
            candidates.push(local.join("Vortex").join("tools").join(name));
        }
        for c in candidates {
            if c.is_file() {
                return Some(c);
            }
        }
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        None
    }
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    let name = "ffmpeg.exe";
    let mut candidates = Vec::new();
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(local.join("Vortex").join("tools").join(name));
        candidates.push(local.join("Vortex").join("data").join("nuvo").join("tools").join(name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(name));
            candidates.push(dir.join("bin").join(name));
        }
    }
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS liked_tracks (
            track_id TEXT PRIMARY KEY,
            snapshot TEXT NOT NULL,
            added_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS playlists (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS playlist_items (
            item_id TEXT PRIMARY KEY,
            playlist_id TEXT NOT NULL,
            track_id TEXT NOT NULL,
            snapshot TEXT NOT NULL,
            position INTEGER NOT NULL,
            added_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_playlist_items_pl ON playlist_items(playlist_id, position);
        CREATE TABLE IF NOT EXISTS playback_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id TEXT NOT NULL,
            artist TEXT NOT NULL,
            title TEXT NOT NULL,
            snapshot TEXT NOT NULL,
            played_ms INTEGER NOT NULL,
            completed INTEGER NOT NULL,
            played_at INTEGER NOT NULL,
            day_key TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_events_played_at ON playback_events(played_at DESC);
        CREATE INDEX IF NOT EXISTS idx_events_day ON playback_events(day_key);
        CREATE TABLE IF NOT EXISTS local_roots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL UNIQUE,
            status TEXT NOT NULL DEFAULT 'ok',
            files INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS local_tracks (
            track_id TEXT PRIMARY KEY,
            root_id INTEGER NOT NULL,
            file_path TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            album TEXT NOT NULL,
            duration_ms INTEGER NOT NULL,
            modified_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_local_tracks_root ON local_tracks(root_id);",
    )
    .map_err(|e| format!("Error inicializando esquema SQLite: {e}"))
}

fn compute_streak(days_desc: &[NaiveDate]) -> u64 {
    if days_desc.is_empty() {
        return 0;
    }
    let today = Local::now().date_naive();
    let first = days_desc[0];
    let diff = (today - first).num_days();
    if diff > 1 {
        return 0;
    }
    let mut streak = 1u64;
    let mut prev = first;
    for &d in &days_desc[1..] {
        let gap = (prev - d).num_days();
        if gap == 1 {
            streak += 1;
            prev = d;
        } else if gap == 0 {
            continue;
        } else {
            break;
        }
    }
    streak
}

// =============================================================================
// PURE-RUST MULTI-SOURCE SEARCH RANKER & CROSS-SOURCE DEDUPLICATOR
// =============================================================================

fn normalize_rank_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        let mapped = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            _ => c,
        };
        if mapped.is_alphanumeric() {
            out.push(mapped);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

pub fn rank_songs_native(
    query: &str,
    local_songs: &[TrackItem],
    yt_songs: &[TrackItem],
    sc_hits: &[SoundCloudHit],
) -> Vec<TrackItem> {
    let q_norm = normalize_rank_text(query);
    let tokens: Vec<&str> = q_norm
        .split_whitespace()
        .filter(|t| t.chars().count() >= 2)
        .collect();

    struct Entry {
        track: TrackItem,
        score: i64,
        dedupe_key: String,
    }

    let mut entries: Vec<Entry> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    let mut push = |tr: &TrackItem, order_idx: usize, preview: bool, plays: Option<u64>, verified: bool| {
        if tr.id.is_empty() || !seen_ids.insert(tr.id.clone()) {
            return;
        }
        let title_norm = normalize_rank_text(&tr.title);
        let artist_norm = normalize_rank_text(&tr.artist);
        let combined = format!("{title_norm} {artist_norm}");

        let mut score: i64 = 0;

        // Preserve slight initial engine order bonus
        score += (40i64 - (order_idx as i64).min(40)) * 2;

        // Exact & prefix title matching
        if !q_norm.is_empty() {
            if title_norm == q_norm {
                score += 220;
            } else if title_norm.starts_with(&q_norm) {
                score += 130;
            } else if title_norm.contains(&q_norm) {
                score += 85;
            }
            if artist_norm == q_norm {
                score += 110;
            } else if artist_norm.contains(&q_norm) {
                score += 50;
            }
        }

        // Token coverage across title + artist
        if !tokens.is_empty() {
            let mut matched = 0usize;
            for tok in &tokens {
                if title_norm.contains(tok) {
                    score += 45;
                    matched += 1;
                } else if artist_norm.contains(tok) {
                    score += 32;
                    matched += 1;
                } else if combined.contains(tok) {
                    score += 20;
                    matched += 1;
                }
            }
            if matched == tokens.len() {
                score += 95;
            } else if matched == 0 {
                score -= 120;
            }
        }

        // Source quality signals
        match tr.source {
            TrackSource::Local => score += 35,
            TrackSource::YouTube => score += 30,
            TrackSource::SoundCloud => {
                if preview {
                    score -= 160;
                }
                if verified {
                    score += 25;
                }
                if let Some(p) = plays {
                    if p > 1_000_000 {
                        score += 28;
                    } else if p > 100_000 {
                        score += 14;
                    }
                }
            }
        }

        // Penalize noisy variants unless the user asked for them
        for bad in ["nightcore", "slowed", "reverb", "8d", "karaoke", "instrumental", "reaction", "tutorial", "cover"] {
            if title_norm.contains(bad) && !q_norm.contains(bad) {
                score -= 55;
            }
        }

        let primary_artist = artist_norm.split_whitespace().next().unwrap_or("");
        let dedupe_key = format!("{primary_artist}|{title_norm}");
        entries.push(Entry {
            track: tr.clone(),
            score,
            dedupe_key,
        });
    };

    for (i, tr) in local_songs.iter().enumerate() {
        push(tr, i, false, None, true);
    }
    for (i, tr) in yt_songs.iter().enumerate() {
        push(tr, i, false, None, true);
    }
    for (i, h) in sc_hits.iter().enumerate() {
        push(&h.track, i, h.preview, h.plays, h.verified);
    }

    entries.sort_by(|a, b| b.score.cmp(&a.score));

    // Cross-source deduplication keeping highest-scoring hit
    let mut used_keys: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        if e.dedupe_key.len() > 3 && !used_keys.insert(e.dedupe_key) {
            continue;
        }
        out.push(e.track);
    }
    out
}

/// Helper to build a minimal snapshot JSON from title/artist/id
#[allow(dead_code)]
pub fn make_basic_snapshot(id: &str, title: &str, artist: &str, duration_ms: u64) -> Value {
    json!({
        "id": id,
        "title": title,
        "artists": [{ "id": "", "name": artist }],
        "durationMs": duration_ms,
    })
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn prunes_oldest_files_first() {
        let dir = std::env::temp_dir().join(format!("vortex_prune_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["old", "mid", "new"] {
            std::fs::write(dir.join(name), [0u8; 100]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        prune_cache(&[dir.clone()], 200);
        assert!(!dir.join("old").exists());
        assert!(dir.join("mid").exists() && dir.join("new").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
