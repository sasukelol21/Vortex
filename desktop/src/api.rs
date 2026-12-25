use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::client::conn::http1;
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::process::Command;

use crate::core_host::{find_yt_dlp, CoreConnection};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackSource {
    Local,
    YouTube,
    SoundCloud,
}

impl TrackSource {
    pub fn label(&self) -> &'static str {
        match self {
            TrackSource::Local => "Local",
            TrackSource::YouTube => "YouTube",
            TrackSource::SoundCloud => "SoundCloud",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub source: TrackSource,
    pub cover_url: Option<String>,
    pub raw_snapshot: Value,
}

impl TrackItem {
    pub fn from_snapshot(v: &Value) -> Option<Self> {
        let id = v.get("id")?.as_str()?.to_string();
        let title = v
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("Sin título")
            .to_string();
        let artist = if let Some(arr) = v.get("artists").and_then(|x| x.as_array()) {
            let names: Vec<&str> = arr
                .iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()).or_else(|| a.as_str()))
                .collect();
            if names.is_empty() {
                "Artista desconocido".to_string()
            } else {
                names.join(", ")
            }
        } else if let Some(a) = v.get("artist").and_then(|x| x.as_str()) {
            a.to_string()
        } else {
            "Artista desconocido".to_string()
        };
        let album = v
            .get("album")
            .and_then(|x| {
                x.as_str()
                    .or_else(|| x.get("title").and_then(|t| t.as_str()))
            })
            .unwrap_or("")
            .to_string();
        let duration_ms = v
            .get("durationMs")
            .or_else(|| v.get("duration_ms"))
            .and_then(|x| x.as_f64())
            .map(|d| d.max(0.0) as u64)
            .unwrap_or(0);
        let source = if id.starts_with("local:") {
            TrackSource::Local
        } else if id.starts_with("sc:") {
            TrackSource::SoundCloud
        } else {
            TrackSource::YouTube
        };
        let cover_url = v
            .get("cover")
            .and_then(|c| c.get("url").and_then(|u| u.as_str()).or_else(|| c.as_str()))
            .map(String::from)
            .or_else(|| v.get("coverUrl").and_then(|u| u.as_str()).map(String::from));

        Some(Self {
            id,
            title,
            artist,
            album,
            duration_ms,
            source,
            cover_url,
            raw_snapshot: v.clone(),
        })
    }

    pub fn to_snapshot(&self) -> Value {
        if self.raw_snapshot.is_object() && self.raw_snapshot.get("id").is_some() {
            return self.raw_snapshot.clone();
        }
        let mut obj = json!({
            "id": self.id,
            "title": self.title,
            "artists": [{ "id": "", "name": self.artist }],
            "durationMs": self.duration_ms,
        });
        if !self.album.is_empty() {
            obj["album"] = json!({ "id": "", "title": self.album });
        }
        if let Some(c) = &self.cover_url {
            obj["cover"] = json!({ "url": c, "width": 256, "height": 256 });
        }
        obj
    }
}

#[derive(Debug, Clone)]
pub struct LocalRootInfo {
    pub id: i64,
    pub path: String,
    pub status: String,
    pub files: i64,
}

#[derive(Debug, Clone)]
pub struct PlaylistSummary {
    pub id: String,
    pub title: String,
    pub track_count: i64,
}

#[derive(Debug, Clone)]
pub struct PlaylistEntry {
    pub item_id: String,
    pub track: TrackItem,
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct CoreStatusInfo {
    pub healthy: bool,
    pub yt_dlp_ready: bool,
    pub ffmpeg_ready: bool,
}

#[derive(Debug, Clone)]
pub struct DailyMix {
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub tracks: Vec<TrackItem>,
}

#[derive(Debug, Clone, Default)]
pub struct StatsSummary {
    pub total_plays: u64,
    pub total_ms: u64,
    pub unique_tracks: u64,
    pub unique_artists: u64,
    pub active_days: u64,
    pub current_streak: u64,
    pub top_tracks: Vec<(TrackItem, u64, u64)>,
    pub top_artists: Vec<(String, u64, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEntityKind {
    Artist,
    Album,
    Playlist,
}

impl SearchEntityKind {
    pub fn label(&self) -> &'static str {
        match self {
            SearchEntityKind::Artist => "Artista",
            SearchEntityKind::Album => "Álbum",
            SearchEntityKind::Playlist => "Playlist",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SearchEntity {
    pub kind: SearchEntityKind,
    pub id: String,
    pub title: String,
    #[allow(dead_code)]
    pub subtitle: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SoundCloudHit {
    pub track: TrackItem,
    pub preview: bool,
    pub plays: Option<u64>,
    pub verified: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SearchBundle {
    pub top_entity: Option<SearchEntity>,
    pub songs: Vec<TrackItem>,
    pub entities: Vec<SearchEntity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseKind {
    Album,
    Single,
    Ep,
}

impl ReleaseKind {
    pub fn latest_label(&self) -> &'static str {
        match self {
            ReleaseKind::Album => "Último álbum",
            ReleaseKind::Single => "Último sencillo",
            ReleaseKind::Ep => "Último EP",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArtistRelease {
    pub id: String,
    pub title: String,
    pub year: Option<String>,
    pub cover_url: Option<String>,
    pub kind: ReleaseKind,
}

#[derive(Debug, Clone)]
pub struct SimilarArtist {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ArtistPageData {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
    pub banner_url: Option<String>,
    pub monthly_listeners: Option<String>,
    pub tracks: Vec<TrackItem>,
    pub albums: Vec<ArtistRelease>,
    pub singles: Vec<ArtistRelease>,
    pub similar: Vec<SimilarArtist>,
    pub top_songs_endpoint: Option<(String, Option<String>)>,
}

#[derive(Debug, Clone, Default)]
pub struct AlbumPageData {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub cover_url: Option<String>,
    pub tracks: Vec<TrackItem>,
}

static SHARED_HTTP: OnceLock<reqwest::Client> = OnceLock::new();

fn shared_http_client() -> reqwest::Client {
    SHARED_HTTP
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(45))
                .connect_timeout(Duration::from_secs(10))
                .pool_max_idle_per_host(16)
                .pool_idle_timeout(Duration::from_secs(90))
                .tcp_nodelay(true)
                .user_agent("Vortex/0.9.0")
                .build()
                .unwrap_or_default()
        })
        .clone()
}

fn fnv1a_64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn img_cache_path(conn: &CoreConnection, key: &str) -> PathBuf {
    let dir = conn.yt_cache_dir.join("img_cache");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{:016x}.img", fnv1a_64(key)))
}

pub struct CoreClient {
    conn: Arc<CoreConnection>,
    http: reqwest::Client,
}

impl CoreClient {
    pub fn new(conn: Arc<CoreConnection>) -> Self {
        Self {
            conn,
            http: shared_http_client(),
        }
    }

    pub async fn warm_visitor(&self) {
        let _ = self.fetch_youtube_visitor_data().await;
    }

    async fn pipe_request(
        &self,
        method: Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<(StatusCode, Bytes), String> {
        let mut retries = 0;
        let client = loop {
            match ClientOptions::new().open(&self.conn.pipe_name) {
                Ok(c) => break c,
                Err(e) if retries < 8 => {
                    retries += 1;
                    tokio::time::sleep(Duration::from_millis(60)).await;
                    let _ = e;
                }
                Err(e) => return Err(format!("No se pudo conectar con el motor de fondo: {e}")),
            }
        };

        let io = TokioIo::new(client);
        let (mut sender, conn) = http1::handshake(io)
            .await
            .map_err(|e| format!("Error de protocolo con el motor: {e}"))?;
        tokio::spawn(async move {
            let _ = conn.await;
        });

        let has_body = body.is_some();
        let req_body = Full::new(Bytes::from(body.unwrap_or_default()));
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "localhost")
            .header("authorization", format!("Bearer {}", self.conn.token));
        if has_body {
            builder = builder.header("content-type", "application/json");
        }
        let req = builder
            .body(req_body)
            .map_err(|e| format!("Error creando petición: {e}"))?;

        let resp = sender
            .send_request(req)
            .await
            .map_err(|e| format!("Error enviando petición al motor: {e}"))?;
        let status = resp.status();
        let collected = resp
            .into_body()
            .collect()
            .await
            .map_err(|e| format!("Error leyendo respuesta del motor: {e}"))?;
        Ok((status, collected.to_bytes()))
    }

    async fn get_json(&self, path: &str) -> Result<Value, String> {
        let (status, bytes) = self.pipe_request(Method::GET, path, None).await?;
        if !status.is_success() {
            return Err(format!("HTTP {} en {}", status.as_u16(), path));
        }
        serde_json::from_slice(&bytes).map_err(|e| format!("JSON inválido: {e}"))
    }

    async fn send_json(&self, method: Method, path: &str, payload: &Value) -> Result<Value, String> {
        let raw = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let (status, bytes) = self.pipe_request(method, path, Some(raw)).await?;
        if !status.is_success() {
            let msg = String::from_utf8_lossy(&bytes);
            return Err(format!("HTTP {}: {}", status.as_u16(), msg));
        }
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).or(Ok(Value::Null))
    }

    pub async fn wait_ready(&self) -> Result<(), String> {
        for _ in 0..80 {
            if let Ok(v) = self.get_json("/health").await {
                if v.get("status").and_then(|s| s.as_str()) == Some("ok") {
                    return Ok(());
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("El motor de fondo tardó demasiado en responder".into())
    }

    pub async fn status_info(&self) -> CoreStatusInfo {
        let healthy = self
            .get_json("/health")
            .await
            .ok()
            .and_then(|v| v.get("status").and_then(|s| s.as_str()).map(|s| s == "ok"))
            .unwrap_or(false);
        let deps = self.get_json("/v1/system/deps").await.ok();
        let mut yt = find_yt_dlp(&self.conn).is_some();
        let mut ff = false;
        if let Some(tools) = deps.as_ref().and_then(|d| d.get("tools").and_then(|t| t.as_array())) {
            for t in tools {
                let name = t.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let ok = t.get("status").and_then(|s| s.as_str()) == Some("ok");
                if name == "yt-dlp" && ok {
                    yt = true;
                }
                if name == "ffmpeg" && ok {
                    ff = true;
                }
            }
        }
        CoreStatusInfo {
            healthy,
            yt_dlp_ready: yt,
            ffmpeg_ready: ff,
        }
    }

    pub async fn download_tool(&self, name: &str) -> Result<(), String> {
        let _ = self
            .pipe_request(Method::POST, &format!("/v1/system/tools/{name}/download"), None)
            .await?;
        Ok(())
    }

    // === LOCAL MUSIC ===
    pub async fn add_local_root(&self, path: &str) -> Result<(), String> {
        self.send_json(Method::POST, "/v1/fs/local/roots", &json!({ "path": path }))
            .await?;
        Ok(())
    }

    pub async fn remove_local_root(&self, id: i64) -> Result<(), String> {
        let (st, _) = self
            .pipe_request(Method::DELETE, &format!("/v1/local/roots/{id}"), None)
            .await?;
        if st.is_success() {
            Ok(())
        } else {
            Err(format!("No se pudo quitar la carpeta (HTTP {})", st.as_u16()))
        }
    }

    pub async fn rescan_local(&self) -> Result<(), String> {
        let _ = self.pipe_request(Method::POST, "/v1/local/rescan", None).await?;
        Ok(())
    }

    pub async fn list_local_roots(&self) -> Result<Vec<LocalRootInfo>, String> {
        let v = self.get_json("/v1/local/roots").await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                out.push(LocalRootInfo {
                    id: item.get("id").and_then(|x| x.as_i64()).unwrap_or(0),
                    path: item.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    status: item.get("status").and_then(|x| x.as_str()).unwrap_or("ok").to_string(),
                    files: item.get("files").and_then(|x| x.as_i64()).unwrap_or(0),
                });
            }
        }
        Ok(out)
    }

    pub async fn list_local_tracks(&self, query: Option<&str>) -> Result<Vec<TrackItem>, String> {
        let mut path = "/v1/local/tracks?limit=500".to_string();
        if let Some(q) = query {
            if !q.trim().is_empty() {
                path.push_str(&format!("&q={}", urlencoding::encode(q.trim())));
            }
        }
        let v = self.get_json(&path).await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                if let Some(tr) = item.get("track").and_then(TrackItem::from_snapshot) {
                    out.push(tr);
                }
            }
        }
        Ok(out)
    }

    pub async fn local_track_path(&self, track_id: &str) -> Result<PathBuf, String> {
        let v = self
            .get_json(&format!(
                "/v1/fs/local/tracks/{}/path",
                urlencoding::encode(track_id)
            ))
            .await?;
        v.get("path")
            .and_then(|p| p.as_str())
            .map(PathBuf::from)
            .ok_or_else(|| "No se encontró la ruta del archivo local".into())
    }

    // === LIKES & HISTORY ===
    pub async fn list_liked(&self) -> Result<Vec<TrackItem>, String> {
        let v = self.get_json("/v1/me/library/tracks?limit=500").await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                if let Some(tr) = item.get("track").and_then(TrackItem::from_snapshot) {
                    out.push(tr);
                }
            }
        }
        Ok(out)
    }

    pub async fn like_track(&self, track: &TrackItem) -> Result<(), String> {
        self.send_json(
            Method::PUT,
            &format!("/v1/me/library/tracks/{}", urlencoding::encode(&track.id)),
            &json!({ "track": track.to_snapshot() }),
        )
        .await?;
        Ok(())
    }

    pub async fn unlike_track(&self, track_id: &str) -> Result<(), String> {
        let (st, _) = self
            .pipe_request(
                Method::DELETE,
                &format!("/v1/me/library/tracks/{}", urlencoding::encode(track_id)),
                None,
            )
            .await?;
        if st.is_success() {
            Ok(())
        } else {
            Err(format!("HTTP {}", st.as_u16()))
        }
    }

    pub async fn list_history(&self) -> Result<Vec<TrackItem>, String> {
        let v = self.get_json("/v1/me/history?limit=40").await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                if let Some(tr) = item.get("track").and_then(TrackItem::from_snapshot) {
                    out.push(tr);
                }
            }
        }
        Ok(out)
    }

    pub async fn daily_mixes(&self) -> Vec<DailyMix> {
        let Ok(v) = self.get_json("/v1/me/recommendations/daily-mixes").await else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Some(mixes) = v.get("mixes").and_then(|x| x.as_array()) {
            for (i, m) in mixes.iter().enumerate() {
                let id = m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let raw_title = m.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let title = match raw_title {
                    "For you" | "for_you" => "Para ti".to_string(),
                    "Something new" | "something_new" => "Algo nuevo".to_string(),
                    "Recently liked" | "recently_liked" => "Recién gustadas".to_string(),
                    "" => format!("Mix {}", i + 1),
                    other => other.to_string(),
                };
                let subtitle = m
                    .get("subtitle")
                    .or_else(|| m.get("description"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("Elegidas según lo que escuchas y te gusta")
                    .to_string();
                let mut tracks = Vec::new();
                if let Some(arr) = m.get("tracks").and_then(|x| x.as_array()) {
                    for t in arr {
                        if let Some(tr) = TrackItem::from_snapshot(t) {
                            tracks.push(tr);
                        }
                    }
                }
                if !tracks.is_empty() {
                    out.push(DailyMix { id, title, subtitle, tracks });
                }
            }
        }
        out
    }

    pub async fn stats_overview(&self) -> StatsSummary {
        let Ok(v) = self.get_json("/v1/stats/overview").await else {
            return StatsSummary::default();
        };
        let totals = v.get("totals").unwrap_or(&v);
        let total_plays = totals
            .get("plays")
            .or_else(|| totals.get("totalPlays"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let total_ms = totals
            .get("listenedMs")
            .or_else(|| totals.get("totalMs"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let unique_tracks = totals
            .get("tracks")
            .or_else(|| totals.get("uniqueTracks"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let unique_artists = totals
            .get("artists")
            .or_else(|| totals.get("uniqueArtists"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let active_days = totals
            .get("activeDays")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let current_streak = v
            .get("currentStreak")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);

        let top_obj = v.get("top");

        let mut top_tracks = Vec::new();
        let tracks_arr = top_obj
            .and_then(|t| t.get("tracks"))
            .or_else(|| v.get("topTracks"))
            .and_then(|x| x.as_array());
        if let Some(arr) = tracks_arr {
            for item in arr.iter().take(15) {
                let plays = item.get("plays").and_then(|x| x.as_u64()).unwrap_or(1);
                let ms = item.get("listenedMs").and_then(|x| x.as_u64()).unwrap_or(0);
                let parsed = item
                    .get("track")
                    .and_then(TrackItem::from_snapshot)
                    .or_else(|| {
                        let id = item.get("id")?.as_str()?.to_string();
                        let title = item.get("title")?.as_str()?.to_string();
                        let artist = item
                            .get("subtitle")
                            .and_then(|s| s.as_str())
                            .unwrap_or("Artista")
                            .to_string();
                        let cover_url = item.get("coverUrl").and_then(|s| s.as_str()).map(String::from);
                        let source = if id.starts_with("local:") {
                            TrackSource::Local
                        } else if id.starts_with("sc:") {
                            TrackSource::SoundCloud
                        } else {
                            TrackSource::YouTube
                        };
                        let mut tr = TrackItem {
                            id,
                            title,
                            artist,
                            album: String::new(),
                            duration_ms: 0,
                            source,
                            cover_url,
                            raw_snapshot: Value::Null,
                        };
                        tr.raw_snapshot = tr.to_snapshot();
                        Some(tr)
                    });
                if let Some(tr) = parsed {
                    top_tracks.push((tr, plays, ms));
                }
            }
        }

        let mut top_artists = Vec::new();
        let artists_arr = top_obj
            .and_then(|t| t.get("artists"))
            .or_else(|| v.get("topArtists"))
            .and_then(|x| x.as_array());
        if let Some(arr) = artists_arr {
            for item in arr.iter().take(12) {
                let name = item
                    .get("title")
                    .or_else(|| item.get("name"))
                    .or_else(|| item.get("artist"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("Artista")
                    .to_string();
                let plays = item.get("plays").and_then(|x| x.as_u64()).unwrap_or(1);
                let ms = item.get("listenedMs").and_then(|x| x.as_u64()).unwrap_or(0);
                top_artists.push((name, plays, ms));
            }
        }

        StatsSummary {
            total_plays,
            total_ms,
            unique_tracks,
            unique_artists,
            active_days,
            current_streak,
            top_tracks,
            top_artists,
        }
    }

    pub async fn record_play(&self, track: &TrackItem, played_ms: u64, completed: bool) {
        if played_ms < 5_000 && !completed {
            return;
        }
        let _ = self
            .send_json(
                Method::POST,
                "/v1/me/playback/events",
                &json!({
                    "trackId": track.id,
                    "trackSnapshot": track.to_snapshot(),
                    "playedMs": played_ms,
                    "completed": completed,
                    "source": "library"
                }),
            )
            .await;
    }

    // === PLAYLISTS ===
    pub async fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, String> {
        let v = self.get_json("/v1/me/playlists").await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                out.push(PlaylistSummary {
                    id: item.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    title: item.get("title").and_then(|x| x.as_str()).unwrap_or("Playlist").to_string(),
                    track_count: item.get("trackCount").and_then(|x| x.as_i64()).unwrap_or(0),
                });
            }
        }
        Ok(out)
    }

    pub async fn create_playlist(&self, title: &str) -> Result<PlaylistSummary, String> {
        let v = self
            .send_json(Method::POST, "/v1/me/playlists", &json!({ "title": title }))
            .await?;
        Ok(PlaylistSummary {
            id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            title: v.get("title").and_then(|x| x.as_str()).unwrap_or(title).to_string(),
            track_count: 0,
        })
    }

    pub async fn delete_playlist(&self, id: &str) -> Result<(), String> {
        let _ = self
            .pipe_request(Method::DELETE, &format!("/v1/me/playlists/{}", urlencoding::encode(id)), None)
            .await?;
        Ok(())
    }

    pub async fn get_playlist_items(&self, id: &str) -> Result<Vec<PlaylistEntry>, String> {
        let v = self
            .get_json(&format!("/v1/me/playlists/{}", urlencoding::encode(id)))
            .await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                let item_id = item.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if let Some(track) = item.get("track").and_then(TrackItem::from_snapshot) {
                    out.push(PlaylistEntry { item_id, track });
                }
            }
        }
        Ok(out)
    }

    pub async fn add_track_to_playlist(&self, playlist_id: &str, track: &TrackItem) -> Result<(), String> {
        self.send_json(
            Method::POST,
            &format!(
                "/v1/me/playlists/{}/tracks/{}",
                urlencoding::encode(playlist_id),
                urlencoding::encode(&track.id)
            ),
            &json!({ "track": track.to_snapshot() }),
        )
        .await?;
        Ok(())
    }

    pub async fn remove_playlist_item(&self, playlist_id: &str, item_id: &str) -> Result<(), String> {
        let _ = self
            .pipe_request(
                Method::DELETE,
                &format!(
                    "/v1/me/playlists/{}/items/{}",
                    urlencoding::encode(playlist_id),
                    urlencoding::encode(item_id)
                ),
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn import_playlist_file(&self, path: &str) -> Result<String, String> {
        let v = self
            .send_json(
                Method::POST,
                "/v1/fs/imports",
                &json!({ "path": path, "target": { "kind": "new" } }),
            )
            .await?;
        let count = v
            .get("items")
            .and_then(|x| x.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        Ok(format!("Importación completada ({count} lista(s) detectadas)"))
    }

    /// Real Nuvo-style playlist importer supporting YouTube/YouTube Music playlists,
    /// SoundCloud sets/likes, and Spotify/Apple Music/Deezer links.
    pub async fn import_playlist_url(&self, raw_url: &str) -> Result<(String, String, usize), String> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err("Pega un enlace válido para importar.".into());
        }
        let url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };

        let mut title = String::from("Playlist importada");
        let mut tracks: Vec<TrackItem> = Vec::new();

        // 1. YouTube / YouTube Music playlist URL (`list=...`)
        if let Some(list_id) = extract_query_param(&url, "list") {
            let visitor = self.fetch_youtube_visitor_data().await;
            let browse_id = if list_id.starts_with("VL") {
                list_id.clone()
            } else {
                format!("VL{list_id}")
            };
            let mut client = json!({
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20261027.10.00",
                "hl": "es",
                "gl": "US"
            });
            if let Some(ref v) = visitor {
                client["visitorData"] = json!(v);
            }
            let body = json!({
                "browseId": browse_id,
                "context": { "client": client, "user": { "lockedSafetyMode": false } }
            });
            let mut req = self
                .http
                .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
                .header("Content-Type", "application/json")
                .header("Origin", "https://music.youtube.com")
                .header("Referer", "https://music.youtube.com/")
                .header("X-Origin", "https://music.youtube.com")
                .header("X-YouTube-Client-Name", "67")
                .header("X-YouTube-Client-Version", "1.20261027.10.00")
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36")
                .json(&body);
            if let Some(ref v) = visitor {
                req = req.header("X-Goog-Visitor-Id", v);
            }
            if let Ok(resp) = req.send().await {
                if resp.status().is_success() {
                    if let Ok(v) = resp.json::<Value>().await {
                        if let Some(t) = find_playlist_title(&v) {
                            title = t;
                        }
                        let mut parsed = parse_ytm_search_response(&v);
                        let mut seen = std::collections::HashSet::new();
                        parsed.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
                        tracks = parsed;
                    }
                }
            }
        }

        // 2. SoundCloud playlist/set/profile URL
        if tracks.is_empty() && (url.contains("soundcloud.com") || url.contains("sndcdn.com")) {
            if let Ok(v) = self
                .get_json(&format!("/v1/sc/import?url={}", urlencoding::encode(&url)))
                .await
            {
                if let Some(t) = v.get("title").and_then(|x| x.as_str()) {
                    if !t.trim().is_empty() {
                        title = t.trim().to_string();
                    }
                }
                if let Some(arr) = v.get("tracks").or_else(|| v.get("items")).and_then(|x| x.as_array()) {
                    for item in arr {
                        let cand = item.get("track").unwrap_or(item);
                        if let Some(mut tr) = TrackItem::from_snapshot(cand) {
                            tr.source = TrackSource::SoundCloud;
                            tracks.push(tr);
                        }
                    }
                }
            }
        }

        // 3. General link fallback (Spotify, Apple Music, Deezer, single YouTube/SoundCloud links)
        if tracks.is_empty() {
            tracks = self.resolve_link(&url).await?;
            if let Some(first) = tracks.first() {
                title = format!("{} · Importada", first.artist);
            }
        }

        if tracks.is_empty() {
            return Err("No se encontraron canciones en ese enlace.".into());
        }

        let created = self.create_playlist(&title).await?;
        let mut added = 0usize;
        for tr in tracks.iter().take(150) {
            if self.add_track_to_playlist(&created.id, tr).await.is_ok() {
                added += 1;
            }
        }
        Ok((created.id, created.title, added))
    }

    pub async fn clear_audio_cache(&self) -> Result<String, String> {
        let _ = self.pipe_request(Method::DELETE, "/v1/cache/audio", None).await;
        if let Ok(entries) = std::fs::read_dir(&self.conn.yt_cache_dir) {
            for e in entries.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
        Ok("Caché de audio vaciada correctamente".into())
    }

    // === SEARCH (YOUTUBE MUSIC INNERTUBE + SOUNDCLOUD + NUVO /v1/match/rank) ===
    pub async fn search_soundcloud_hits(&self, query: &str) -> Result<Vec<SoundCloudHit>, String> {
        let v = self
            .get_json(&format!(
                "/v1/sc/search?q={}",
                urlencoding::encode(query.trim())
            ))
            .await?;
        let mut out = Vec::new();
        if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
            for item in items {
                let candidate = item.get("track").unwrap_or(item);
                if let Some(mut tr) = TrackItem::from_snapshot(candidate) {
                    tr.source = TrackSource::SoundCloud;
                    let preview = item
                        .get("preview")
                        .and_then(|x| x.as_bool())
                        .unwrap_or(false);
                    let plays = item.get("plays").and_then(|x| x.as_u64());
                    let verified = item
                        .get("verified")
                        .and_then(|x| x.as_bool())
                        .unwrap_or(false);
                    out.push(SoundCloudHit {
                        track: tr,
                        preview,
                        plays,
                        verified,
                    });
                }
            }
        }
        Ok(out)
    }

    pub async fn search_soundcloud(&self, query: &str) -> Result<Vec<TrackItem>, String> {
        Ok(self
            .search_soundcloud_hits(query)
            .await?
            .into_iter()
            .map(|h| h.track)
            .collect())
    }

    /// Calls `nuvo-core`'s exact Rust match ranker (`POST /v1/match/rank`) across YouTube,
    /// SoundCloud, and local hits — identical relevance ordering & cross-source dedupe to Nuvo!
    pub async fn rank_songs_nuvo(
        &self,
        query: &str,
        local_songs: &[TrackItem],
        yt_songs: &[TrackItem],
        sc_hits: &[SoundCloudHit],
    ) -> Vec<TrackItem> {
        let mut by_id: std::collections::HashMap<String, TrackItem> =
            std::collections::HashMap::new();
        let mut fallback_order: Vec<TrackItem> = Vec::new();
        let mut payload_songs: Vec<Value> = Vec::new();

        let mut push_candidate = |tr: &TrackItem,
                                  preview: bool,
                                  plays: Option<u64>,
                                  verified: bool| {
            if tr.id.is_empty() || by_id.contains_key(&tr.id) {
                return;
            }
            by_id.insert(tr.id.clone(), tr.clone());
            fallback_order.push(tr.clone());

            let mut obj = json!({
                "id": tr.id,
                "title": tr.title,
                "artists": [{ "name": tr.artist }],
                "durationMs": tr.duration_ms,
            });
            if !tr.album.is_empty() {
                obj["album"] = json!({ "title": tr.album });
            }
            if preview {
                obj["preview"] = json!(true);
            }
            if let Some(p) = plays {
                obj["plays"] = json!(p);
            }
            if verified {
                obj["verified"] = json!(true);
            }
            payload_songs.push(obj);
        };

        for tr in local_songs {
            push_candidate(tr, false, None, false);
        }
        for tr in yt_songs {
            push_candidate(tr, false, None, false);
        }
        for h in sc_hits {
            push_candidate(&h.track, h.preview, h.plays, h.verified);
        }

        if payload_songs.len() < 2 {
            return fallback_order;
        }

        let body = json!({
            "query": query,
            "songs": payload_songs,
        });

        if let Ok(resp) = self.send_json(Method::POST, "/v1/match/rank", &body).await {
            if let Some(ids) = resp.get("ids").and_then(|v| v.as_array()) {
                let mut ranked = Vec::with_capacity(ids.len());
                let mut used = std::collections::HashSet::new();
                for id_val in ids {
                    if let Some(id) = id_val.as_str() {
                        if used.insert(id.to_string()) {
                            if let Some(tr) = by_id.get(id) {
                                ranked.push(tr.clone());
                            }
                        }
                    }
                }
                if !ranked.is_empty() {
                    return ranked;
                }
            }
        }

        fallback_order
    }

    pub async fn search_youtube_rich(&self, query: &str) -> Result<SearchBundle, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(SearchBundle::default());
        }
        let visitor = self.fetch_youtube_visitor_data().await;

        const SONGS_PARAMS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";
        const VIDEO_PARAMS: &str = "EgWKAQIQAWoKEAkQBRAKEAMQBA%3D%3D";
        let (songs_v, mixed_v) = tokio::join!(
            self.ytm_search_raw(trimmed, Some(SONGS_PARAMS), visitor.as_deref()),
            self.ytm_search_raw(trimmed, None, visitor.as_deref()),
        );

        let mut bundle = SearchBundle::default();
        let mut seen_entities = std::collections::HashSet::new();
        let tokens = nuvo_query_tokens(trimmed);
        let q_lower = trimmed.to_lowercase();

        if let Ok(ref v) = mixed_v {
            let (top_ent, ents) = parse_ytm_entities(v);
            bundle.top_entity = top_ent;
            for e in ents {
                if seen_entities.insert(e.id.clone()) {
                    bundle.entities.push(e);
                }
            }
        }

        let raw_songs = songs_v
            .as_ref()
            .map(parse_ytm_search_response)
            .unwrap_or_default();
        let raw_mixed = mixed_v
            .as_ref()
            .map(parse_ytm_search_response)
            .unwrap_or_default();

        let good_songs: Vec<TrackItem> = raw_songs
            .iter()
            .filter(|s| nuvo_matches_well(s, &tokens))
            .cloned()
            .collect();
        let weak_songs: Vec<TrackItem> = raw_songs
            .iter()
            .filter(|s| !nuvo_matches_well(s, &tokens))
            .cloned()
            .collect();

        // Exact Nuvo rule (`src/youtube/catalog/search.ts` line 184):
        // When fewer than 3 official "Songs" match the query tokens well (remixes, covers, anime OST,
        // pitch changes, fan uploads), ALWAYS also search YouTube Music Videos!
        let good_videos: Vec<TrackItem> = if good_songs.len() < 3 {
            self.ytm_search_raw(trimmed, Some(VIDEO_PARAMS), visitor.as_deref())
                .await
                .ok()
                .map(|v| {
                    parse_ytm_search_response(&v)
                        .into_iter()
                        .filter(|vid| {
                            nuvo_matches_well(vid, &tokens) && !is_junk_track(&vid.title, &q_lower)
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        // Enrich missing durations from richer entries across songs & videos
        let mut duration_by_id: std::collections::HashMap<String, u64> =
            std::collections::HashMap::new();
        for tr in raw_songs.iter().chain(good_videos.iter()) {
            if tr.duration_ms > 0 {
                duration_by_id.entry(tr.id.clone()).or_insert(tr.duration_ms);
            }
        }

        let mut seen_tracks = std::collections::HashSet::new();
        for mut tr in good_songs
            .into_iter()
            .chain(
                raw_mixed
                    .into_iter()
                    .filter(|t| !is_junk_track(&t.title, &q_lower)),
            )
            .chain(good_videos)
            .chain(weak_songs)
        {
            if tr.id.is_empty() || !seen_tracks.insert(tr.id.clone()) {
                continue;
            }
            if tr.duration_ms == 0 {
                if let Some(&d) = duration_by_id.get(&tr.id) {
                    tr.duration_ms = d;
                    tr.raw_snapshot = tr.to_snapshot();
                }
            }
            bundle.songs.push(tr);
        }

        Ok(bundle)
    }

    pub async fn search_youtube(&self, query: &str) -> Result<Vec<TrackItem>, String> {
        let b = self.search_youtube_rich(query).await?;
        if b.songs.is_empty() {
            return Err("No se encontraron resultados en YouTube Music.".into());
        }
        Ok(b.songs)
    }

    async fn ytm_browse_raw(
        &self,
        browse_id: &str,
        params: Option<&str>,
        visitor: Option<&str>,
    ) -> Result<Value, String> {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261027.10.00",
            "hl": "es",
            "gl": "US"
        });
        if let Some(v) = visitor {
            client["visitorData"] = json!(v);
        }
        let mut body = json!({
            "browseId": browse_id,
            "context": {
                "client": client,
                "user": { "lockedSafetyMode": false }
            }
        });
        if let Some(p) = params {
            body["params"] = json!(p);
        }

        let mut req = self
            .http
            .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-Origin", "https://music.youtube.com")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20261027.10.00")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
            )
            .json(&body);
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Error de red en YouTube Music: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("YouTube Music respondió HTTP {}", resp.status().as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Respuesta inválida de YouTube Music: {e}"))
    }

    async fn ytm_next_raw(
        &self,
        video_id: &str,
        playlist_id: &str,
        visitor: Option<&str>,
    ) -> Result<Value, String> {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261027.10.00",
            "hl": "es",
            "gl": "US"
        });
        if let Some(v) = visitor {
            client["visitorData"] = json!(v);
        }
        let body = json!({
            "videoId": video_id,
            "playlistId": playlist_id,
            "isAudioOnly": true,
            "context": {
                "client": client,
                "user": { "lockedSafetyMode": false }
            }
        });
        let mut req = self
            .http
            .post("https://music.youtube.com/youtubei/v1/next?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-Origin", "https://music.youtube.com")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20261027.10.00")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
            )
            .json(&body);
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Error de red en YouTube Music radio: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("YouTube Music respondió HTTP {}", resp.status().as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Respuesta inválida de YouTube Music radio: {e}"))
    }

    /// Nuvo-style "Más como <Artista>" radio shelf via YouTube Music /next RDAMVM radio!
    pub async fn fetch_more_like(&self, seed_video_id: &str, artist_name: &str) -> Vec<TrackItem> {
        let visitor = self.fetch_youtube_visitor_data().await;
        let playlist_id = format!("RDAMVM{seed_video_id}");
        let Ok(v) = self
            .ytm_next_raw(seed_video_id, &playlist_id, visitor.as_deref())
            .await
        else {
            return Vec::new();
        };

        let mut raw = Vec::new();
        collect_playlist_panel_tracks(&v, &mut raw);

        let artist_low = artist_name.trim().to_lowercase();
        let mut seen = std::collections::HashSet::new();
        seen.insert(seed_video_id.to_string());

        let mut others = Vec::new();
        for tr in raw {
            if tr.id.is_empty() || !seen.insert(tr.id.clone()) {
                continue;
            }
            if tr.duration_ms > 9 * 60_000 {
                continue;
            }
            // Prefer tracks by *other* similar artists ("Cercanos a su sonido"), just like Nuvo's byOthers!
            let same_artist = !artist_low.is_empty()
                && tr
                    .artist
                    .to_lowercase()
                    .split(&[',', '&', '×'][..])
                    .any(|p| p.trim() == artist_low);
            if !same_artist {
                others.push(tr);
            }
            if others.len() >= 14 {
                break;
            }
        }
        others
    }

    pub async fn fetch_album_page(&self, browse_id: &str) -> Result<AlbumPageData, String> {
        let visitor = self.fetch_youtube_visitor_data().await;
        let mut bid = browse_id.to_string();
        if bid.starts_with("OLAK5uy_") {
            if let Ok(pl) = self
                .ytm_browse_raw(&format!("VL{bid}"), None, visitor.as_deref())
                .await
            {
                let dump = pl.to_string();
                if let Some(pos) = dump.find("MPREb_") {
                    let end = dump[pos..]
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                        .map(|i| pos + i)
                        .unwrap_or(dump.len());
                    bid = dump[pos..end].to_string();
                }
            }
        }
        let v = self.ytm_browse_raw(&bid, None, visitor.as_deref()).await?;
        let header = find_first_obj(&v, "musicResponsiveHeaderRenderer")
            .or_else(|| find_first_obj(&v, "musicDetailHeaderRenderer"));
        let title = header
            .and_then(|h| text_of_runs(h.get("title")))
            .unwrap_or_else(|| "Álbum".into());
        let artist = header
            .and_then(|h| {
                text_of_runs(h.get("straplineTextOne"))
                    .or_else(|| text_of_runs(h.get("subtitle")))
            })
            .unwrap_or_else(|| "YouTube Music".into());
        let year = header
            .and_then(|h| text_of_runs(h.get("subtitle")))
            .and_then(|s| extract_year(&s));
        let cover_url = header.and_then(pick_ytm_entity_cover);

        let mut tracks = parse_ytm_search_response(&v);
        let mut seen = std::collections::HashSet::new();
        tracks.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
        for tr in &mut tracks {
            if tr.cover_url.is_none() || tr.cover_url.as_deref().map(|u| u.contains("ytimg.com")).unwrap_or(false) {
                if let Some(ref c) = cover_url {
                    tr.cover_url = Some(c.clone());
                }
            }
            if tr.album.is_empty() {
                tr.album = title.clone();
            }
            if tr.artist == "YouTube Music" && !artist.is_empty() {
                tr.artist = artist.clone();
            }
            tr.raw_snapshot = tr.to_snapshot();
        }
        Ok(AlbumPageData {
            id: bid,
            title,
            artist,
            year,
            cover_url,
            tracks,
        })
    }

    pub async fn fetch_artist_page(
        &self,
        browse_id: Option<&str>,
        artist_name: &str,
        fallback_cover: Option<String>,
    ) -> ArtistPageData {
        let mut page = ArtistPageData {
            id: browse_id.unwrap_or("").to_string(),
            name: artist_name.to_string(),
            cover_url: fallback_cover,
            banner_url: None,
            monthly_listeners: None,
            tracks: Vec::new(),
            albums: Vec::new(),
            singles: Vec::new(),
            similar: Vec::new(),
            top_songs_endpoint: None,
        };

        let visitor = self.fetch_youtube_visitor_data().await;

        // 1. Resolve real YouTube Music artist browseId (UC...) if missing!
        let mut resolved_id = browse_id
            .filter(|s| !s.is_empty() && s.starts_with("UC"))
            .map(String::from);
        if resolved_id.is_none() && !artist_name.trim().is_empty() {
            const ARTISTS_PARAMS: &str = "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D";
            if let Ok(v) = self
                .ytm_search_raw(artist_name, Some(ARTISTS_PARAMS), visitor.as_deref())
                .await
            {
                let (top, ents) = parse_ytm_entities(&v);
                if let Some(t) = top.filter(|e| e.kind == SearchEntityKind::Artist) {
                    resolved_id = Some(t.id);
                    if page.cover_url.is_none() {
                        page.cover_url = t.cover_url;
                    }
                } else if let Some(first) = ents.into_iter().find(|e| e.kind == SearchEntityKind::Artist) {
                    resolved_id = Some(first.id);
                    if page.cover_url.is_none() {
                        page.cover_url = first.cover_url;
                    }
                }
            }
        }

        // 2. Call YouTube Music /youtubei/v1/browse ONCE and return IMMEDIATELY (Nuvo's fast 2-stage load!)
        //    The full 100-song list (`top_songs_endpoint`) is fetched asynchronously in the background!
        if let Some(bid) = resolved_id {
            page.id = bid.clone();
            if let Ok(v) = self.ytm_browse_raw(&bid, None, visitor.as_deref()).await {
                let header = find_first_obj(&v, "musicImmersiveHeaderRenderer")
                    .or_else(|| find_first_obj(&v, "musicVisualHeaderRenderer"))
                    .or_else(|| find_first_obj(&v, "musicHeaderRenderer"))
                    .or_else(|| find_first_obj(&v, "musicResponsiveHeaderRenderer"));

                if let Some(hdr) = header {
                    if let Some(t) = text_of_runs(hdr.get("title")) {
                        page.name = t;
                    }
                    page.monthly_listeners = extract_monthly_listeners(hdr);
                    if let Some(b) = pick_ytm_banner(hdr) {
                        page.banner_url = Some(b);
                    }
                    let mf = v.get("microformat").and_then(|m| m.get("microformatDataRenderer"));
                    if let Some(c) = mf.and_then(pick_ytm_entity_cover).or_else(|| pick_ytm_entity_cover(hdr)) {
                        page.cover_url = Some(c);
                    }
                }

                let (albums, singles) = parse_artist_releases(&v);
                page.albums = albums;
                page.singles = singles;
                page.similar = parse_similar_artists(&v, &bid);
                page.top_songs_endpoint = find_artist_top_songs_endpoint(&v);

                let mut tracks = parse_ytm_search_response(&v);
                let mut seen = std::collections::HashSet::new();
                tracks.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
                for tr in &mut tracks {
                    if tr.artist == "YouTube Music" || tr.artist.is_empty() {
                        tr.artist = page.name.clone();
                        tr.raw_snapshot = tr.to_snapshot();
                    }
                }
                page.tracks = tracks;
            }
        }

        // 3. Fallback search only if browse returned zero tracks
        if page.tracks.is_empty() {
            if let Ok(more) = self.search_youtube(&page.name).await {
                page.tracks = more.into_iter().take(24).collect();
            }
        }
        page
    }

    /// Stage 2 background fetch of an artist's full popular songs list (20-100 tracks)
    /// without blocking the initial Artist Hero paint!
    pub async fn fetch_artist_more_songs(
        &self,
        songs_bid: &str,
        songs_params: Option<&str>,
        artist_name: &str,
    ) -> Vec<TrackItem> {
        let visitor = self.fetch_youtube_visitor_data().await;
        let Ok(full_v) = self
            .ytm_browse_raw(songs_bid, songs_params, visitor.as_deref())
            .await
        else {
            return Vec::new();
        };
        let mut tracks = parse_ytm_search_response(&full_v);
        let mut seen = std::collections::HashSet::new();
        tracks.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
        for tr in &mut tracks {
            if tr.artist == "YouTube Music" || tr.artist.is_empty() {
                tr.artist = artist_name.to_string();
                tr.raw_snapshot = tr.to_snapshot();
            }
        }
        tracks
    }

    pub async fn fetch_url_bytes(&self, url: &str) -> Option<Vec<u8>> {
        if url.starts_with("http://") || url.starts_with("https://") {
            let cache_path = img_cache_path(&self.conn, url);
            if let Ok(cached) = tokio::fs::read(&cache_path).await {
                if cached.len() > 64 {
                    return Some(cached);
                }
            }
            let resp = self.http.get(url).send().await.ok()?;
            if resp.status().is_success() {
                let bytes = resp.bytes().await.ok()?.to_vec();
                if bytes.len() > 64 {
                    let _ = tokio::fs::write(&cache_path, &bytes).await;
                    return Some(bytes);
                }
            }
        }
        None
    }

    async fn ytm_search_raw(
        &self,
        query: &str,
        params: Option<&str>,
        visitor: Option<&str>,
    ) -> Result<Value, String> {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261027.10.00",
            "hl": "es",
            "gl": "US"
        });
        if let Some(v) = visitor {
            client["visitorData"] = json!(v);
        }
        let mut body = json!({
            "query": query,
            "context": {
                "client": client,
                "user": { "lockedSafetyMode": false }
            }
        });
        if let Some(p) = params {
            body["params"] = json!(p);
        }

        let mut req = self
            .http
            .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-Origin", "https://music.youtube.com")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20261027.10.00")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
            )
            .json(&body);
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Error de red en YouTube Music: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("YouTube Music respondió HTTP {}", resp.status().as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Respuesta inválida de YouTube Music: {e}"))
    }

    // === RESOLVE PASTED LINK (YouTube, SoundCloud, Spotify, Apple Music, Deezer, TikTok) ===
    pub async fn resolve_link(&self, url: &str) -> Result<Vec<TrackItem>, String> {
        let trimmed = url.trim();
        if trimmed.contains("soundcloud.com") || trimmed.contains("sndcdn.com") {
            let v = self
                .get_json(&format!("/v1/sc/lookup?url={}&type=all", urlencoding::encode(trimmed)))
                .await?;
            let mut out = Vec::new();
            if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                for item in items {
                    if let Some(tr) = TrackItem::from_snapshot(item) {
                        out.push(tr);
                    }
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }

        if trimmed.contains("youtube.com") || trimmed.contains("youtu.be") {
            if let Some(yt_dlp) = find_yt_dlp(&self.conn) {
                let mut cmd = Command::new(&yt_dlp);
                cmd.args(["--flat-playlist", "--dump-json", "--no-warnings", "--skip-download", trimmed])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                if let Ok(output) = cmd.output().await {
                    let text = String::from_utf8_lossy(&output.stdout);
                    let mut out = Vec::new();
                    for line in text.lines() {
                        if let Ok(v) = serde_json::from_str::<Value>(line) {
                            if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                                let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("Sin título").to_string();
                                let artist = v
                                    .get("artist")
                                    .or_else(|| v.get("channel"))
                                    .or_else(|| v.get("uploader"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("YouTube")
                                    .to_string();
                                let duration_ms = v
                                    .get("duration")
                                    .and_then(|x| x.as_f64())
                                    .map(|s| (s * 1000.0) as u64)
                                    .unwrap_or(0);
                                let mut item = TrackItem {
                                    id: id.to_string(),
                                    title,
                                    artist,
                                    album: String::new(),
                                    duration_ms,
                                    source: TrackSource::YouTube,
                                    cover_url: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
                                    raw_snapshot: Value::Null,
                                };
                                item.raw_snapshot = item.to_snapshot();
                                out.push(item);
                            }
                        }
                    }
                    if !out.is_empty() {
                        return Ok(out);
                    }
                }
            }
        }

        // General link inspect via nuvo-core (TikTok, Spotify, Apple Music, Deezer, etc.)
        let inspected = self
            .send_json(Method::POST, "/v1/links/inspect", &json!({ "url": trimmed }))
            .await?;
        let query = if let Some(sound) = inspected.get("sound") {
            let t = sound.get("title").and_then(|x| x.as_str()).unwrap_or("");
            let a = sound.get("author").and_then(|x| x.as_str()).unwrap_or("");
            format!("{a} {t}").trim().to_string()
        } else if let Some(media) = inspected.get("media") {
            let t = media
                .get("track")
                .or_else(|| media.get("title"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let a = media
                .get("artist")
                .or_else(|| media.get("uploader"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            format!("{a} {t}").trim().to_string()
        } else {
            String::new()
        };

        if !query.is_empty() {
            if let Ok(yt) = self.search_youtube(&query).await {
                if !yt.is_empty() {
                    return Ok(yt);
                }
            }
            return self.search_soundcloud(&query).await;
        }

        Err("No se pudo reconocer el enlace. Prueba con un enlace de YouTube, SoundCloud, TikTok o busca por nombre.".into())
    }

    // === AUDIO FETCHING ===
    pub async fn fetch_audio(&self, track: &TrackItem) -> Result<crate::audio::AudioSource, String> {
        // 0. Local tracks play directly from disk
        if track.source == TrackSource::Local {
            let path = self.local_track_path(&track.id).await?;
            return Ok(crate::audio::AudioSource::File(path));
        }

        // 1. Check nuvo-core's audio cache first (instant playback for previously cached songs)
        if let Ok((st, bytes)) = self
            .pipe_request(
                Method::GET,
                &format!("/v1/cache/audio/{}", urlencoding::encode(&track.id)),
                None,
            )
            .await
        {
            if st.is_success() && bytes.len() > 1024 {
                return Ok(crate::audio::AudioSource::Bytes(bytes.to_vec()));
            }
        }

        match track.source {
            TrackSource::Local => unreachable!(),
            TrackSource::SoundCloud => self.fetch_soundcloud_audio(&track.id).await,
            TrackSource::YouTube => match self.fetch_youtube_audio(&track.id).await {
                Ok(src) => Ok(src),
                Err(yt_err) => {
                    // Nuvo-style automatic SoundCloud fallback if YouTube restricts a track
                    let query = format!("{} {}", track.artist, track.title);
                    if let Ok(sc_hits) = self.search_soundcloud(&query).await {
                        if let Some(first) = sc_hits.first() {
                            if let Ok(sc_src) = self.fetch_soundcloud_audio(&first.id).await {
                                return Ok(sc_src);
                            }
                        }
                    }
                    Err(yt_err)
                }
            },
        }
    }

    async fn fetch_soundcloud_audio(&self, track_id: &str) -> Result<crate::audio::AudioSource, String> {
        let enc = urlencoding::encode(track_id);
        // Must call /stream first so nuvo-core resolves & caches/prepares the stream descriptor
        let desc = self
            .get_json(&format!("/v1/sc/tracks/{enc}/stream"))
            .await
            .map_err(|e| format!("No se pudo resolver el stream de SoundCloud: {e}"))?;
        let kind = desc.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "local" => {
                let (st, bytes) = self
                    .pipe_request(Method::GET, &format!("/v1/sc/tracks/{enc}/audio"), None)
                    .await?;
                if st.is_success() && bytes.len() > 512 {
                    return Ok(crate::audio::AudioSource::Bytes(bytes.to_vec()));
                }
                Err(format!("No se pudo leer el audio local de SoundCloud (HTTP {})", st.as_u16()))
            }
            "direct" => {
                let url = desc
                    .get("url")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "SoundCloud no devolvió URL de audio".to_string())?;
                let resp = self
                    .http
                    .get(url)
                    .send()
                    .await
                    .map_err(|e| format!("Error al descargar audio de SoundCloud: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("SoundCloud respondió HTTP {}", resp.status().as_u16()));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Error al leer audio de SoundCloud: {e}"))?;
                Ok(crate::audio::AudioSource::Bytes(bytes.to_vec()))
            }
            "live" => {
                let (st, bytes) = self
                    .pipe_request(Method::GET, &format!("/v1/sc/tracks/{enc}/live"), None)
                    .await?;
                if st.is_success() && bytes.len() > 512 {
                    return Ok(crate::audio::AudioSource::Bytes(bytes.to_vec()));
                }
                Err(format!("No se pudo leer el flujo HLS de SoundCloud (HTTP {})", st.as_u16()))
            }
            _ => Err("Tipo de flujo de SoundCloud no reconocido".into()),
        }
    }

    async fn fetch_youtube_audio(&self, raw_id: &str) -> Result<crate::audio::AudioSource, String> {
        let bare = raw_id.strip_prefix("yt:").unwrap_or(raw_id);
        let safe_id: String = bare
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return Err("ID de YouTube inválido".into());
        }

        // Check local disk cache first
        for ext in ["m4a", "mp3", "ogg", "opus", "webm"] {
            let cached = self.conn.yt_cache_dir.join(format!("{safe_id}.{ext}"));
            if cached.is_file() && cached.metadata().map(|m| m.len() > 4096).unwrap_or(false) {
                return Ok(crate::audio::AudioSource::File(cached));
            }
        }

        // 1. Direct Pure-Rust Innertube resolution (ANDROID_VR, then VISIONOS) with visitorData
        if let Ok(path) = self.fetch_youtube_innertube(&safe_id).await {
            return Ok(crate::audio::AudioSource::File(path));
        }

        // 2. Fallback to yt-dlp with Nuvo's guest client list (avoids web 403)
        let Some(yt_dlp) = find_yt_dlp(&self.conn) else {
            let _ = self.download_tool("yt-dlp").await;
            return Err("No se pudo obtener el audio de YouTube; descargando yt-dlp de respaldo…".into());
        };
        let target = self.conn.yt_cache_dir.join(format!("{safe_id}.m4a"));
        let _ = std::fs::remove_file(&target);
        let url = format!("https://www.youtube.com/watch?v={safe_id}");
        let mut cmd = Command::new(&yt_dlp);
        cmd.args([
            "--ignore-config",
            "--no-playlist",
            "--no-warnings",
            "--extractor-args",
            "youtube:player_client=android_vr,tv_simply,web_safari,mweb",
            "-f",
            "bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/bestaudio/best",
            "-o",
            target.to_string_lossy().as_ref(),
            "--",
            &url,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .await
            .map_err(|e| format!("Error al descargar audio de YouTube: {e}"))?;
        if output.status.success() && target.is_file() && target.metadata().map(|m| m.len() > 2048).unwrap_or(false) {
            return Ok(crate::audio::AudioSource::File(target));
        }
        let err = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "No se pudo reproducir desde YouTube: {}",
            err.lines().last().unwrap_or("error desconocido")
        ))
    }

    async fn fetch_youtube_visitor_data(&self) -> Option<String> {
        static CACHE: OnceLock<Mutex<Option<(String, Instant)>>> = OnceLock::new();
        let lock = CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = lock.lock() {
            if let Some((ref v, at)) = *guard {
                if at.elapsed() < Duration::from_secs(5 * 3600) {
                    return Some(v.clone());
                }
            }
        }
        let resp = self
            .http
            .get("https://www.youtube.com/sw.js_data")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let text = resp.text().await.ok()?;
        let found = extract_visitor_token(&text)?;
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((found.clone(), Instant::now()));
        }
        Some(found)
    }

    async fn fetch_youtube_innertube(&self, video_id: &str) -> Result<PathBuf, String> {
        let visitor = self.fetch_youtube_visitor_data().await;

        struct YtClient {
            name: &'static str,
            id: &'static str,
            version: &'static str,
            ua: &'static str,
            extra: Value,
        }
        let clients = [
            YtClient {
                name: "ANDROID_VR",
                id: "28",
                version: "1.65.10",
                ua: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
                extra: json!({
                    "osName": "Android",
                    "osVersion": "12L",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32
                }),
            },
            YtClient {
                name: "VISIONOS",
                id: "101",
                version: "1.02",
                ua: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
                extra: json!({
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1"
                }),
            },
        ];

        for c in &clients {
            let mut client_obj = c.extra.clone();
            if let Some(map) = client_obj.as_object_mut() {
                map.insert("clientName".into(), json!(c.name));
                map.insert("clientVersion".into(), json!(c.version));
                map.insert("hl".into(), json!("es"));
                map.insert("gl".into(), json!("US"));
                if let Some(ref v) = visitor {
                    map.insert("visitorData".into(), json!(v));
                }
            }
            let body = json!({
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
                "context": {
                    "client": client_obj,
                    "user": { "lockedSafetyMode": false }
                }
            });

            let mut req = self
                .http
                .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
                .header("User-Agent", c.ua)
                .header("X-YouTube-Client-Name", c.id)
                .header("X-YouTube-Client-Version", c.version)
                .header("Origin", "https://www.youtube.com")
                .json(&body);
            if let Some(ref v) = visitor {
                req = req.header("X-Goog-Visitor-Id", v);
            }

            let Ok(resp) = req.send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(v) = resp.json::<Value>().await else {
                continue;
            };
            if v.get("playabilityStatus")
                .and_then(|p| p.get("status"))
                .and_then(|s| s.as_str())
                != Some("OK")
            {
                continue;
            }
            let Some(formats) = v
                .get("streamingData")
                .and_then(|s| s.get("adaptiveFormats"))
                .and_then(|f| f.as_array())
            else {
                continue;
            };

            // Prefer audio/mp4 (native symphonia AAC/M4A decode), fallback to any audio/*
            let mut candidates: Vec<(&str, &str, u64, Option<u64>)> = formats
                .iter()
                .filter_map(|f| {
                    let mime = f.get("mimeType")?.as_str()?;
                    if !mime.starts_with("audio/") {
                        return None;
                    }
                    let url = f.get("url")?.as_str()?;
                    let bitrate = f.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0);
                    let clen = f
                        .get("contentLength")
                        .and_then(|x| x.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| x.as_u64()));
                    Some((url, mime, bitrate, clen))
                })
                .collect();

            candidates.sort_by(|a, b| {
                let a_mp4 = a.1.starts_with("audio/mp4");
                let b_mp4 = b.1.starts_with("audio/mp4");
                b_mp4.cmp(&a_mp4).then_with(|| b.2.cmp(&a.2))
            });

            for (stream_url, mime, _bitrate, clen) in candidates {
                let ext = if mime.starts_with("audio/mp4") { "m4a" } else { "webm" };
                let target = self.conn.yt_cache_dir.join(format!("{video_id}.{ext}"));
                let tmp = self.conn.yt_cache_dir.join(format!("{video_id}.{ext}.part"));
                if let Ok(bytes) = self.download_stream_ranged(stream_url, c.ua, clen).await {
                    if bytes.len() > 4096 {
                        if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &target).is_ok() {
                            return Ok(target);
                        }
                    }
                }
            }
        }

        Err("Innertube no pudo obtener un flujo reproducible".into())
    }

    async fn download_stream_ranged(&self, url: &str, ua: &str, content_len: Option<u64>) -> Result<Vec<u8>, String> {
        // Parallel 4-way HTTP 206 ranged download over the shared pooled HTTP client (~3-4x faster!)
        if let Some(total) = content_len {
            if total > 512 * 1024 && total < 64 * 1024 * 1024 {
                let parts = 4u64;
                let part_size = (total + parts - 1) / parts;
                let mut join_set = tokio::task::JoinSet::new();
                for idx in 0..parts {
                    let start = idx * part_size;
                    if start >= total {
                        break;
                    }
                    let end = ((idx + 1) * part_size - 1).min(total - 1);
                    let http = self.http.clone();
                    let u = url.to_string();
                    let user_agent = ua.to_string();
                    join_set.spawn(async move {
                        let resp = http
                            .get(&u)
                            .header("User-Agent", &user_agent)
                            .header("Range", format!("bytes={start}-{end}"))
                            .send()
                            .await
                            .map_err(|e| format!("{e}"))?;
                        if !resp.status().is_success() {
                            return Err(format!("HTTP {}", resp.status().as_u16()));
                        }
                        let data = resp.bytes().await.map_err(|e| format!("{e}"))?;
                        Ok::<(u64, Bytes), String>((idx, data))
                    });
                }
                let mut chunks: Vec<(u64, Bytes)> = Vec::with_capacity(parts as usize);
                while let Some(res) = join_set.join_next().await {
                    let pair = res.map_err(|e| format!("{e}"))??;
                    chunks.push(pair);
                }
                chunks.sort_by_key(|(idx, _)| *idx);
                let mut out = Vec::with_capacity(total as usize);
                for (_, data) in chunks {
                    out.extend_from_slice(&data);
                }
                return Ok(out);
            }
        }
        let resp = self
            .http
            .get(url)
            .header("User-Agent", ua)
            .send()
            .await
            .map_err(|e| format!("{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("{e}"))
    }

    // === COVERS (WITH INSTANT SSD DISK CACHE!) ===
    pub async fn fetch_cover_bytes(&self, track: &TrackItem) -> Option<Vec<u8>> {
        if let Some(url) = track.cover_url.as_deref() {
            if url.starts_with('/') {
                let cache_path = img_cache_path(&self.conn, url);
                if let Ok(cached) = tokio::fs::read(&cache_path).await {
                    if cached.len() > 64 {
                        return Some(cached);
                    }
                }
                if let Ok((st, bytes)) = self.pipe_request(Method::GET, url, None).await {
                    if st.is_success() && bytes.len() > 64 {
                        let v = bytes.to_vec();
                        let _ = tokio::fs::write(&cache_path, &v).await;
                        return Some(v);
                    }
                }
            } else if url.starts_with("http://") || url.starts_with("https://") {
                return self.fetch_url_bytes(url).await;
            }
        }
        if track.source == TrackSource::Local {
            let clean_id = track.id.strip_prefix("local:").unwrap_or(&track.id);
            let cache_key = format!("local_cover:{clean_id}");
            let cache_path = img_cache_path(&self.conn, &cache_key);
            if let Ok(cached) = tokio::fs::read(&cache_path).await {
                if cached.len() > 64 {
                    return Some(cached);
                }
            }
            let (st, bytes) = self
                .pipe_request(
                    Method::GET,
                    &format!("/v1/local/tracks/{}/cover?size=256", urlencoding::encode(clean_id)),
                    None,
                )
                .await
                .ok()?;
            if st.is_success() && bytes.len() > 64 {
                let v = bytes.to_vec();
                let _ = tokio::fs::write(&cache_path, &v).await;
                return Some(v);
            }
        }
        None
    }

    // === LYRICS ===
    pub async fn fetch_lyrics(&self, track: &TrackItem) -> Result<Vec<LyricLine>, String> {
        let mut path = format!(
            "/v1/lyrics/search?title={}&artist={}",
            urlencoding::encode(&track.title),
            urlencoding::encode(&track.artist)
        );
        if track.duration_ms > 0 {
            path.push_str(&format!("&durationMs={}", track.duration_ms));
        }
        let v = self.get_json(&path).await?;
        let results = v.get("results").and_then(|r| r.as_array());
        if let Some(arr) = results {
            // Prefer synced LRC first
            for item in arr {
                if let Some(synced) = item
                    .get("syncedLyrics")
                    .or_else(|| item.get("synced"))
                    .or_else(|| item.get("content"))
                    .and_then(|s| s.as_str())
                {
                    let parsed = parse_lrc(synced);
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
            for item in arr {
                if let Some(plain) = item
                    .get("plainLyrics")
                    .or_else(|| item.get("plain"))
                    .and_then(|s| s.as_str())
                {
                    let lines: Vec<LyricLine> = plain
                        .lines()
                        .map(|l| LyricLine {
                            time_ms: None,
                            text: l.trim().to_string(),
                        })
                        .filter(|l| !l.text.is_empty())
                        .collect();
                    if !lines.is_empty() {
                        return Ok(lines);
                    }
                }
            }
        }
        Ok(Vec::new())
    }
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some((ts, text)) = rest.split_once(']') {
                if let Some((min_s, sec_s)) = ts.split_once(':') {
                    if let (Ok(min), Ok(sec)) = (min_s.parse::<u64>(), sec_s.parse::<f64>()) {
                        let ms = min * 60_000 + (sec * 1000.0).round() as u64;
                        let cleaned = text.trim();
                        if !cleaned.is_empty() {
                            lines.push(LyricLine {
                                time_ms: Some(ms),
                                text: cleaned.to_string(),
                            });
                        }
                        continue;
                    }
                }
            }
        }
        if !trimmed.is_empty() && !trimmed.starts_with('[') {
            lines.push(LyricLine {
                time_ms: None,
                text: trimmed.to_string(),
            });
        }
    }
    lines.sort_by_key(|l| l.time_ms.unwrap_or(u64::MAX));
    lines
}

fn extract_visitor_token(body: &str) -> Option<String> {
    let bytes = body.as_bytes();
    let mut i = 0;
    while i + 24 < bytes.len() {
        if bytes[i] == b'"'
            && i + 3 < bytes.len()
            && bytes[i + 1] == b'C'
            && bytes[i + 2] == b'g'
            && matches!(bytes[i + 3], b's' | b't' | b'u' | b'v')
        {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j] != b'"' {
                j += 1;
            }
            if j > start + 22 && j < bytes.len() {
                let candidate = &body[start..j];
                if candidate
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'=' | b'%'))
                {
                    return Some(candidate.to_string());
                }
            }
        }
        i += 1;
    }
    None
}

fn is_junk_track(title: &str, query_lower: &str) -> bool {
    let t = title.to_lowercase();
    const JUNK: &[&str] = &[
        "reaction",
        "reacts",
        "tutorial",
        "how to play",
        "piano cover",
        "guitar cover",
        "drum cover",
        "dance cover",
        "choreography",
        "10 hours",
        "1 hour",
        "nightcore",
        "slowed",
        "sped up",
        "speed up",
        "bass boosted",
        "8d audio",
        "full album",
        "unboxing",
        "podcast",
        "interview",
    ];
    JUNK.iter()
        .any(|p| t.contains(p) && !query_lower.contains(p))
}

fn parse_ytm_search_response(root: &Value) -> Vec<TrackItem> {
    let mut out = Vec::new();
    collect_ytm_items(root, &mut out);
    out
}

fn collect_ytm_items(node: &Value, out: &mut Vec<TrackItem>) {
    match node {
        Value::Object(map) => {
            if let Some(card) = map.get("musicCardShelfRenderer") {
                if let Some(tr) = parse_ytm_card(card) {
                    out.push(tr);
                }
            }
            if let Some(row) = map.get("musicResponsiveListItemRenderer") {
                if let Some(tr) = parse_ytm_row(row) {
                    out.push(tr);
                }
            }
            for (k, v) in map {
                if k == "musicCardShelfRenderer" || k == "musicResponsiveListItemRenderer" {
                    continue;
                }
                collect_ytm_items(v, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_ytm_items(item, out);
            }
        }
        _ => {}
    }
}

fn text_of_runs(node: Option<&Value>) -> Option<String> {
    let node = node?;
    if let Some(s) = node.get("simpleText").and_then(|v| v.as_str()) {
        let t = s.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(runs) = node.get("runs").and_then(|v| v.as_array()) {
        let joined: String = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .collect();
        let t = joined.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    None
}

fn watch_video_id(ep: Option<&Value>) -> Option<String> {
    ep?
        .get("watchEndpoint")
        .and_then(|w| w.get("videoId"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn browse_page_type(ep: Option<&Value>) -> Option<&str> {
    ep?
        .get("browseEndpoint")?
        .get("browseEndpointContextSupportedConfigs")?
        .get("browseEndpointContextMusicConfig")?
        .get("pageType")?
        .as_str()
}

fn extract_artists_album_dur(runs: &[Value]) -> (Vec<String>, String, u64) {
    let mut artists = Vec::new();
    let mut album = String::new();
    let mut duration_ms = 0u64;

    for r in runs {
        let txt = r.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
        if txt.is_empty() || txt == "•" || txt == "·" || txt == "," || txt == "&" {
            continue;
        }
        if let Some(pt) = browse_page_type(r.get("navigationEndpoint")) {
            if pt == "MUSIC_PAGE_TYPE_ARTIST" || pt == "MUSIC_PAGE_TYPE_USER_CHANNEL" {
                artists.push(txt.to_string());
                continue;
            }
            if pt == "MUSIC_PAGE_TYPE_ALBUM" && album.is_empty() {
                album = txt.to_string();
                continue;
            }
        }
        if duration_ms == 0 {
            if let Some(ms) = parse_mm_ss(txt) {
                duration_ms = ms;
            }
        }
    }
    (artists, album, duration_ms)
}

fn parse_mm_ss(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    match parts.as_slice() {
        [m, sec] => {
            let m: u64 = m.parse().ok()?;
            let sec: u64 = sec.parse().ok()?;
            if sec < 60 && m < 600 {
                Some((m * 60 + sec) * 1000)
            } else {
                None
            }
        }
        [h, m, sec] => {
            let h: u64 = h.parse().ok()?;
            let m: u64 = m.parse().ok()?;
            let sec: u64 = sec.parse().ok()?;
            if m < 60 && sec < 60 && h < 12 {
                Some(((h * 3600) + (m * 60) + sec) * 1000)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn pick_ytm_cover(node: &Value, video_id: &str) -> Option<String> {
    let holder = node.get("thumbnail").or_else(|| node.get("thumbnailRenderer"));
    let thumbs = holder
        .and_then(|h| {
            h.get("musicThumbnailRenderer")
                .and_then(|m| m.get("thumbnail"))
                .and_then(|t| t.get("thumbnails"))
                .or_else(|| h.get("thumbnails"))
                .or_else(|| {
                    h.get("croppedSquareThumbnailRenderer")
                        .and_then(|c| c.get("thumbnail"))
                        .and_then(|t| t.get("thumbnails"))
                })
        })
        .and_then(|a| a.as_array());

    if let Some(arr) = thumbs {
        let best = arr
            .iter()
            .filter_map(|t| {
                let u = t.get("url")?.as_str()?;
                let w = t.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
                let h = t.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
                let full = if u.starts_with("//") {
                    format!("https:{u}")
                } else {
                    u.to_string()
                };
                Some((full, w * h))
            })
            .max_by_key(|x| x.1);
        if let Some((url, _)) = best {
            return Some(upgrade_google_art_size(&url));
        }
    }
    Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))
}

fn upgrade_google_art_size(url: &str) -> String {
    if url.contains("googleusercontent.com") || url.contains("yt3.ggpht.com") {
        if let Some(idx) = url.rfind("=w") {
            return format!("{}=w512-h512-l90-rj", &url[..idx]);
        }
        if let Some(idx) = url.rfind("=s") {
            return format!("{}=w512-h512-l90-rj", &url[..idx]);
        }
    }
    url.to_string()
}

fn parse_ytm_card(card: &Value) -> Option<TrackItem> {
    let title = text_of_runs(card.get("title"))?;
    let mut video_id = watch_video_id(card.get("onTap"))
        .or_else(|| watch_video_id(card.get("navigationEndpoint")))
        .or_else(|| {
            card.get("title")
                .and_then(|t| t.get("runs"))
                .and_then(|r| r.as_array())
                .and_then(|a| a.first())
                .and_then(|r| watch_video_id(r.get("navigationEndpoint")))
        })
        .or_else(|| {
            card.get("thumbnailOverlay")
                .and_then(|o| o.get("musicItemThumbnailOverlayRenderer"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.get("musicPlayButtonRenderer"))
                .and_then(|b| watch_video_id(b.get("playNavigationEndpoint")))
        });

    if video_id.is_none() {
        if let Some(btns) = card.get("buttons").and_then(|b| b.as_array()) {
            for b in btns {
                let br = b.get("buttonRenderer");
                if let Some(id) = br
                    .and_then(|x| watch_video_id(x.get("command")).or_else(|| watch_video_id(x.get("navigationEndpoint"))))
                {
                    video_id = Some(id);
                    break;
                }
            }
        }
    }
    let id = video_id?;
    let sub_runs = card
        .get("subtitle")
        .and_then(|s| s.get("runs"))
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let (mut artists, album, duration_ms) = extract_artists_album_dur(&sub_runs);
    if artists.is_empty() {
        for r in &sub_runs {
            let txt = r.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
            let low = txt.to_lowercase();
            if !txt.is_empty()
                && txt != "•"
                && txt != "·"
                && !matches!(low.as_str(), "song" | "canción" | "video" | "vídeo" | "episode")
                && !low.contains("views")
                && !low.contains("plays")
                && !low.contains("reproducciones")
                && parse_mm_ss(txt).is_none()
            {
                artists.push(txt.to_string());
                break;
            }
        }
    }
    let artist = if artists.is_empty() {
        "YouTube Music".to_string()
    } else {
        artists.join(", ")
    };
    let cover_url = pick_ytm_cover(card, &id);
    let mut item = TrackItem {
        id,
        title,
        artist,
        album,
        duration_ms,
        source: TrackSource::YouTube,
        cover_url,
        raw_snapshot: Value::Null,
    };
    item.raw_snapshot = item.to_snapshot();
    Some(item)
}

fn parse_ytm_row(row: &Value) -> Option<TrackItem> {
    let flex = row.get("flexColumns").and_then(|c| c.as_array())?;
    let fixed = row.get("fixedColumns").and_then(|c| c.as_array());

    let col0_text = flex
        .first()
        .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
        .and_then(|r| r.get("text"));
    let title = text_of_runs(col0_text)?;

    let id = row
        .get("playlistItemData")
        .and_then(|p| p.get("videoId"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            col0_text
                .and_then(|t| t.get("runs"))
                .and_then(|r| r.as_array())
                .and_then(|a| a.first())
                .and_then(|r| watch_video_id(r.get("navigationEndpoint")))
        })
        .or_else(|| {
            row.get("overlay")
                .and_then(|o| o.get("musicItemThumbnailOverlayRenderer"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.get("musicPlayButtonRenderer"))
                .and_then(|b| watch_video_id(b.get("playNavigationEndpoint")))
        })
        .or_else(|| watch_video_id(row.get("navigationEndpoint")))?;

    let mut all_runs: Vec<Value> = Vec::new();
    for c in flex.iter().skip(1) {
        if let Some(runs) = c
            .get("musicResponsiveListItemFlexColumnRenderer")
            .and_then(|r| r.get("text"))
            .and_then(|t| t.get("runs"))
            .and_then(|a| a.as_array())
        {
            all_runs.extend(runs.iter().cloned());
        }
    }
    if let Some(fc) = fixed {
        for c in fc {
            if let Some(runs) = c
                .get("musicResponsiveListItemFixedColumnRenderer")
                .and_then(|r| r.get("text"))
                .and_then(|t| t.get("runs"))
                .and_then(|a| a.as_array())
            {
                all_runs.extend(runs.iter().cloned());
            }
        }
    }

    let (mut artists, album, duration_ms) = extract_artists_album_dur(&all_runs);
    if artists.is_empty() {
        for r in &all_runs {
            let txt = r.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
            let low = txt.to_lowercase();
            if !txt.is_empty()
                && txt != "•"
                && txt != "·"
                && !matches!(low.as_str(), "song" | "canción" | "video" | "vídeo" | "single")
                && !low.contains("views")
                && !low.contains("plays")
                && !low.contains("reproducciones")
                && parse_mm_ss(txt).is_none()
            {
                artists.push(txt.to_string());
                break;
            }
        }
    }
    let artist = if artists.is_empty() {
        "YouTube Music".to_string()
    } else {
        artists.join(", ")
    };

    let cover_url = pick_ytm_cover(row, &id);
    let mut item = TrackItem {
        id,
        title,
        artist,
        album,
        duration_ms,
        source: TrackSource::YouTube,
        cover_url,
        raw_snapshot: Value::Null,
    };
    item.raw_snapshot = item.to_snapshot();
    Some(item)
}

fn pick_ytm_entity_cover(node: &Value) -> Option<String> {
    let holder = node.get("thumbnail").or_else(|| node.get("thumbnailRenderer"));
    let thumbs = holder
        .and_then(|h| {
            h.get("musicThumbnailRenderer")
                .and_then(|m| m.get("thumbnail"))
                .and_then(|t| t.get("thumbnails"))
                .or_else(|| h.get("thumbnails"))
                .or_else(|| {
                    h.get("croppedSquareThumbnailRenderer")
                        .and_then(|c| c.get("thumbnail"))
                        .and_then(|t| t.get("thumbnails"))
                })
        })
        .and_then(|a| a.as_array())?;

    thumbs
        .iter()
        .filter_map(|t| {
            let u = t.get("url")?.as_str()?;
            let w = t.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
            let h = t.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
            let full = if u.starts_with("//") {
                format!("https:{u}")
            } else {
                u.to_string()
            };
            Some((full, w * h))
        })
        .max_by_key(|x| x.1)
        .map(|(url, _)| upgrade_google_art_size(&url))
}

fn browse_id_and_kind(ep: Option<&Value>) -> Option<(String, SearchEntityKind)> {
    let be = ep?.get("browseEndpoint")?;
    let bid = be.get("browseId")?.as_str()?.to_string();
    let pt = be
        .get("browseEndpointContextSupportedConfigs")?
        .get("browseEndpointContextMusicConfig")?
        .get("pageType")?
        .as_str()?;
    let kind = match pt {
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => SearchEntityKind::Artist,
        "MUSIC_PAGE_TYPE_ALBUM" => SearchEntityKind::Album,
        "MUSIC_PAGE_TYPE_PLAYLIST" => SearchEntityKind::Playlist,
        _ => return None,
    };
    Some((bid, kind))
}

fn parse_ytm_entities(root: &Value) -> (Option<SearchEntity>, Vec<SearchEntity>) {
    let mut top = None;
    let mut list = Vec::new();
    collect_ytm_entities(root, &mut top, &mut list);
    (top, list)
}

fn collect_ytm_entities(
    node: &Value,
    top: &mut Option<SearchEntity>,
    list: &mut Vec<SearchEntity>,
) {
    match node {
        Value::Object(map) => {
            if let Some(card) = map.get("musicCardShelfRenderer") {
                let title = text_of_runs(card.get("title"));
                let target = browse_id_and_kind(card.get("onTap"))
                    .or_else(|| browse_id_and_kind(card.get("navigationEndpoint")))
                    .or_else(|| {
                        card.get("title")
                            .and_then(|t| t.get("runs"))
                            .and_then(|r| r.as_array())
                            .and_then(|a| a.first())
                            .and_then(|r| browse_id_and_kind(r.get("navigationEndpoint")))
                    });
                if let (Some(title), Some((id, kind))) = (title, target) {
                    let sub = text_of_runs(card.get("subtitle")).unwrap_or_else(|| kind.label().into());
                    let ent = SearchEntity {
                        kind,
                        id,
                        title,
                        subtitle: sub,
                        cover_url: pick_ytm_entity_cover(card),
                    };
                    if top.is_none() {
                        *top = Some(ent.clone());
                    }
                    list.push(ent);
                }
            }
            if let Some(row) = map.get("musicResponsiveListItemRenderer") {
                if let Some((id, kind)) = browse_id_and_kind(row.get("navigationEndpoint")) {
                    if let Some(flex) = row.get("flexColumns").and_then(|c| c.as_array()) {
                        let title = flex
                            .first()
                            .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
                            .and_then(|r| text_of_runs(r.get("text")));
                        if let Some(title) = title {
                            let sub = flex
                                .get(1)
                                .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
                                .and_then(|r| text_of_runs(r.get("text")))
                                .unwrap_or_else(|| kind.label().into());
                            list.push(SearchEntity {
                                kind,
                                id,
                                title,
                                subtitle: sub,
                                cover_url: pick_ytm_entity_cover(row),
                            });
                        }
                    }
                }
            }
            for (k, v) in map {
                if k == "musicCardShelfRenderer" || k == "musicResponsiveListItemRenderer" {
                    continue;
                }
                collect_ytm_entities(v, top, list);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_ytm_entities(item, top, list);
            }
        }
        _ => {}
    }
}

fn extract_query_param(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                let clean = v.split('#').next().unwrap_or(v).trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn find_playlist_title(root: &Value) -> Option<String> {
    if let Some(hdr) = root.get("header") {
        for key in [
            "musicDetailHeaderRenderer",
            "musicResponsiveHeaderRenderer",
            "musicEditablePlaylistDetailHeaderRenderer",
        ] {
            if let Some(node) = hdr.get(key) {
                if let Some(t) = text_of_runs(node.get("title")) {
                    return Some(t);
                }
                if let Some(t) = node
                    .get("header")
                    .and_then(|h| h.get("musicDetailHeaderRenderer").or_else(|| h.get("musicResponsiveHeaderRenderer")))
                    .and_then(|n| text_of_runs(n.get("title")))
                {
                    return Some(t);
                }
            }
        }
    }
    None
}

fn find_first_obj<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    match node {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                return Some(found);
            }
            for v in map.values() {
                if let Some(found) = find_first_obj(v, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_first_obj(item, key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn collect_all_objs<'a>(node: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match node {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                out.push(found);
            }
            for (k, v) in map {
                if k == key {
                    continue;
                }
                collect_all_objs(v, key, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_all_objs(item, key, out);
            }
        }
        _ => {}
    }
}

fn pick_ytm_banner(header: &Value) -> Option<String> {
    let holder = header.get("thumbnail").or_else(|| header.get("thumbnailRenderer"));
    let thumbs = holder
        .and_then(|h| {
            h.get("musicThumbnailRenderer")
                .and_then(|m| m.get("thumbnail"))
                .and_then(|t| t.get("thumbnails"))
                .or_else(|| h.get("thumbnails"))
        })
        .and_then(|a| a.as_array())?;

    let mut wide_best: Option<(String, u64)> = None;
    let mut any_best: Option<(String, u64)> = None;
    for t in thumbs {
        let Some(u) = t.get("url").and_then(|x| x.as_str()) else { continue };
        let w = t.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
        let h = t.get("height").and_then(|x| x.as_u64()).unwrap_or(1).max(1);
        let full = if u.starts_with("//") { format!("https:{u}") } else { u.to_string() };
        if (w as f64) >= (h as f64) * 1.55 {
            if wide_best.as_ref().map(|b| w > b.1).unwrap_or(true) {
                wide_best = Some((full.clone(), w));
            }
        }
        if any_best.as_ref().map(|b| w * h > b.1).unwrap_or(true) {
            any_best = Some((full, w * h));
        }
    }

    let raw = wide_best.map(|x| x.0).or_else(|| any_best.map(|x| x.0))?;
    if raw.contains("googleusercontent.com") || raw.contains("yt3.ggpht.com") {
        // Keep YouTube Music's exact wide panoramic banner without `-p` face-zoom!
        if let Some(idx) = raw.rfind("=w") {
            return Some(format!("{}=w1920-h800-l90-rj", &raw[..idx]));
        }
        if let Some(idx) = raw.rfind("=s") {
            return Some(format!("{}=w1920-h800-l90-rj", &raw[..idx]));
        }
    }
    Some(raw)
}

fn extract_monthly_listeners(header: &Value) -> Option<String> {
    if let Some(mc) = header.get("monthlyListenerCount") {
        if let Some(t) = text_of_runs(Some(mc)) {
            return Some(t);
        }
        if let Some(lbl) = mc
            .get("accessibility")
            .and_then(|a| a.get("accessibilityData"))
            .and_then(|d| d.get("label"))
            .and_then(|s| s.as_str())
        {
            return Some(lbl.trim().to_string());
        }
    }
    for key in ["subtitle", "secondSubtitle"] {
        if let Some(t) = text_of_runs(header.get(key)) {
            let low = t.to_lowercase();
            if low.contains("oyent") || low.contains("audienc") || low.contains("listener") || low.contains("suscriptor") {
                return Some(t);
            }
        }
    }
    None
}

fn extract_year(s: &str) -> Option<String> {
    for tok in s.split(|c: char| !c.is_ascii_digit()) {
        if tok.len() == 4 {
            if let Ok(y) = tok.parse::<u32>() {
                if (1950..=2035).contains(&y) {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}

fn parse_artist_releases(root: &Value) -> (Vec<ArtistRelease>, Vec<ArtistRelease>) {
    let mut albums = Vec::new();
    let mut singles = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let mut shelves = Vec::new();
    collect_all_objs(root, "musicCarouselShelfRenderer", &mut shelves);

    for shelf in shelves {
        let hint = shelf
            .get("header")
            .and_then(|h| h.get("musicCarouselShelfBasicHeaderRenderer"))
            .and_then(|b| text_of_runs(b.get("title")))
            .unwrap_or_default()
            .to_lowercase();

        let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) else {
            continue;
        };
        for entry in contents {
            let Some(item) = entry.get("musicTwoRowItemRenderer") else {
                continue;
            };
            let title_ep = item
                .get("title")
                .and_then(|t| t.get("runs"))
                .and_then(|r| r.as_array())
                .and_then(|a| a.first())
                .and_then(|r| r.get("navigationEndpoint"));
            let target = browse_id_and_kind(title_ep)
                .or_else(|| browse_id_and_kind(item.get("navigationEndpoint")));
            let Some((bid, kind)) = target else { continue };
            if kind != SearchEntityKind::Album || !seen.insert(bid.clone()) {
                continue;
            }
            let Some(title) = text_of_runs(item.get("title")) else { continue };
            let sub_text = text_of_runs(item.get("subtitle")).unwrap_or_default();
            let first_word = item
                .get("subtitle")
                .and_then(|s| s.get("runs"))
                .and_then(|r| r.as_array())
                .and_then(|a| a.first())
                .and_then(|r| r.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();

            let year = extract_year(&sub_text);
            let cover_url = pick_ytm_entity_cover(item);

            let is_ep = first_word == "ep";
            let is_single = first_word == "single"
                || first_word == "sencillo"
                || hint.contains("sencillo")
                || hint.contains("single");
            let is_album = first_word == "album"
                || first_word == "álbum"
                || hint.contains("álbum")
                || hint.contains("album");

            if is_ep {
                singles.push(ArtistRelease { id: bid, title, year, cover_url, kind: ReleaseKind::Ep });
            } else if is_single {
                singles.push(ArtistRelease { id: bid, title, year, cover_url, kind: ReleaseKind::Single });
            } else if is_album {
                albums.push(ArtistRelease { id: bid, title, year, cover_url, kind: ReleaseKind::Album });
            }
        }
    }
    (albums, singles)
}

fn parse_similar_artists(root: &Value, self_id: &str) -> Vec<SimilarArtist> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(self_id.to_string());

    let mut items = Vec::new();
    collect_all_objs(root, "musicTwoRowItemRenderer", &mut items);
    for item in items {
        let Some((bid, kind)) = browse_id_and_kind(item.get("navigationEndpoint")) else {
            continue;
        };
        if kind != SearchEntityKind::Artist || !seen.insert(bid.clone()) {
            continue;
        }
        let Some(name) = text_of_runs(item.get("title")) else {
            continue;
        };
        out.push(SimilarArtist {
            id: bid,
            name,
            cover_url: pick_ytm_entity_cover(item),
        });
    }
    out
}

fn find_artist_top_songs_endpoint(root: &Value) -> Option<(String, Option<String>)> {
    let mut shelves = Vec::new();
    collect_all_objs(root, "musicShelfRenderer", &mut shelves);
    for shelf in shelves {
        let title_ep = shelf
            .get("title")
            .and_then(|t| t.get("runs"))
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
            .and_then(|r| r.get("navigationEndpoint"));
        let ep = title_ep.or_else(|| shelf.get("bottomEndpoint"));
        if let Some(be) = ep.and_then(|e| e.get("browseEndpoint")) {
            if let Some(bid) = be.get("browseId").and_then(|x| x.as_str()) {
                if !bid.is_empty() {
                    let params = be.get("params").and_then(|x| x.as_str()).map(String::from);
                    return Some((bid.to_string(), params));
                }
            }
        }
    }
    None
}

fn collect_playlist_panel_tracks(node: &Value, out: &mut Vec<TrackItem>) {
    match node {
        Value::Object(map) => {
            if let Some(pvr) = map.get("playlistPanelVideoRenderer") {
                if let Some(id) = pvr.get("videoId").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    let title = text_of_runs(pvr.get("title")).unwrap_or_else(|| "Sin título".into());
                    let byline_runs = pvr
                        .get("longBylineText")
                        .or_else(|| pvr.get("shortBylineText"))
                        .and_then(|b| b.get("runs"))
                        .and_then(|r| r.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let (mut artists, album, _) = extract_artists_album_dur(&byline_runs);
                    if artists.is_empty() {
                        if let Some(first) = byline_runs
                            .first()
                            .and_then(|r| r.get("text"))
                            .and_then(|t| t.as_str())
                        {
                            if !first.trim().is_empty() {
                                artists.push(first.trim().to_string());
                            }
                        }
                    }
                    let artist = if artists.is_empty() {
                        "YouTube Music".into()
                    } else {
                        artists.join(", ")
                    };
                    let duration_ms = text_of_runs(pvr.get("lengthText"))
                        .and_then(|s| parse_mm_ss(&s))
                        .unwrap_or(0);
                    let cover_url = pick_ytm_cover(pvr, id);
                    let mut item = TrackItem {
                        id: id.to_string(),
                        title,
                        artist,
                        album,
                        duration_ms,
                        source: TrackSource::YouTube,
                        cover_url,
                        raw_snapshot: Value::Null,
                    };
                    item.raw_snapshot = item.to_snapshot();
                    out.push(item);
                }
            }
            for (k, v) in map {
                if k == "playlistPanelVideoRenderer" {
                    continue;
                }
                collect_playlist_panel_tracks(v, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_playlist_panel_tracks(item, out);
            }
        }
        _ => {}
    }
}

fn nuvo_normalise(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.to_lowercase().chars() {
        let mapped = match ch {
            'ё' => 'е',
            '!' => 'i',
            '$' => 's',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn nuvo_query_tokens(query: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "a", "an", "the", "of", "in", "on", "at", "to", "and", "or", "by", "for", "with", "feat",
        "ft", "featuring", "official", "audio", "video", "music", "lyrics", "lyric", "hd", "mv",
    ];
    nuvo_normalise(query)
        .split_whitespace()
        .filter(|w| !w.is_empty() && !STOP.contains(w))
        .map(String::from)
        .collect()
}

fn nuvo_matches_well(track: &TrackItem, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let hay = nuvo_normalise(&format!("{} {}", track.title, track.artist));
    let hits = tokens.iter().filter(|tok| hay.contains(tok.as_str())).count();
    if tokens.len() <= 2 {
        hits == tokens.len()
    } else {
        hits >= ((tokens.len() * 3 + 3) / 4)
    }
}
