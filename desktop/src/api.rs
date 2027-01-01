use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::process::Command;

use crate::vortex_core::{fnv1a_64, rank_songs_native, VortexCore};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static YT_VISITOR_CACHE: OnceLock<Mutex<Option<(String, Instant)>>> = OnceLock::new();
static SP_TO_YT_CACHE: OnceLock<Mutex<std::collections::HashMap<String, String>>> = OnceLock::new();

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
    pub cover_url: Option<String>,
    pub first_track_id: Option<String>,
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
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    /// SHA-256 (hex) published by GitHub for the installer asset.
    pub sha256: String,
    pub notes: String,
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
    /// Set when a source did not answer, so the results are incomplete.
    pub warning: Option<String>,
}

/// SoundCloud copies posted by someone else ("Ado - Odo" uploaded by another user) go last.
pub fn demote_reuploads(query: &str, songs: &mut [TrackItem]) {
    let q = query.trim().to_lowercase();
    songs.sort_by_key(|t| {
        if t.source != TrackSource::SoundCloud {
            return false;
        }
        let title = t.title.to_lowercase();
        [" - ", " – ", " — "]
            .iter()
            .filter_map(|sep| title.split_once(sep))
            .any(|(who, _)| who.trim() == q && !t.artist.to_lowercase().contains(&q))
    });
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

/// The shared client times out after 45 s, too short for installers on slow links.
const LARGE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

fn sha256_matches(bytes: &[u8], expected_hex: &str) -> bool {
    use sha2::{Digest, Sha256};
    let actual: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

/// Parse a `sha256sum` style listing: `<hash>  <file name>`.
fn find_checksum<'a>(listing: &'a str, file: &str) -> Option<&'a str> {
    listing.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        (parts.next()?.trim_start_matches('*') == file && hash.len() == 64).then_some(hash)
    })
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

fn img_cache_path(conn: &VortexCore, key: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(&conn.img_cache_dir);
    conn.img_cache_dir.join(format!("{:016x}.img", fnv1a_64(key)))
}

pub struct CoreClient {
    conn: Arc<VortexCore>,
    http: reqwest::Client,
}

impl CoreClient {
    pub fn new(conn: Arc<VortexCore>) -> Self {
        Self {
            conn,
            http: shared_http_client(),
        }
    }

    pub async fn warm_visitor(&self) {
        let _ = self.fetch_youtube_visitor_data().await;
    }

    pub async fn wait_ready(&self) -> Result<(), String> {
        Ok(())
    }

    pub async fn status_info(&self) -> CoreStatusInfo {
        CoreStatusInfo {
            healthy: true,
            yt_dlp_ready: self.conn.find_tool("yt-dlp.exe").is_some(),
            ffmpeg_ready: true,
        }
    }

    pub async fn check_for_update(&self, current_version: &str) -> Result<Option<UpdateInfo>, String> {
        let resp = self
            .http
            .get("https://api.github.com/repos/sasukelol21/Vortex/releases/latest")
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", format!("Vortex/{current_version}"))
            .send()
            .await
            .map_err(|e| format!("No se pudo comprobar actualizaciones: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GitHub respondió HTTP {}", resp.status().as_u16()));
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let tag = v
            .get("tag_name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .trim_start_matches(['v', 'V']);
        if tag.is_empty() || !is_newer_semver(tag, current_version) {
            return Ok(None);
        }
        let assets = v.get("assets").and_then(|x| x.as_array());
        let mut download_url = String::new();
        let mut exe_name = String::new();
        let mut sha256 = String::new();
        if let Some(arr) = assets {
            for a in arr {
                let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let dl = a.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or("");
                if is_own_installer(name, cfg!(feature = "tempest")) && !dl.is_empty() {
                    download_url = dl.to_string();
                    exe_name = name.to_string();
                    sha256 = a
                        .get("digest")
                        .and_then(|x| x.as_str())
                        .and_then(|d| d.strip_prefix("sha256:"))
                        .unwrap_or("")
                        .to_string();
                    if name.to_ascii_lowercase().contains("setup") {
                        break;
                    }
                }
            }
        }
        // Only offer a PC update if the attached .exe asset itself is newer than current_version
        // (avoids prompting PC users on mobile-only releases!)
        let mut effective_ver = tag.to_string();
        if !exe_name.is_empty() {
            if let Some(stem) = exe_name.strip_suffix(".exe") {
                if let Some(candidate) = stem.rsplit('-').next() {
                    if candidate.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                        && candidate.contains('.')
                    {
                        if !is_newer_semver(candidate, current_version) {
                            return Ok(None);
                        }
                        effective_ver = candidate.to_string();
                    }
                }
            }
        } else {
            return Ok(None);
        }
        let notes = v
            .get("body")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .lines()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n");
        Ok(Some(UpdateInfo {
            version: effective_ver,
            download_url,
            sha256,
            notes,
        }))
    }

    pub async fn download_and_run_update(&self, download_url: &str, sha256: &str) -> Result<(), String> {
        if !download_url.starts_with("https://github.com/") {
            return Err("La dirección de la actualización no es de GitHub.".into());
        }
        if sha256.is_empty() {
            return Err("La publicación no incluye huella SHA-256; descarga el instalador a mano.".into());
        }
        let resp = self
            .http
            .get(download_url)
            .timeout(LARGE_DOWNLOAD_TIMEOUT)
            .header("User-Agent", format!("Vortex/{}", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .map_err(|e| format!("Error descargando la actualización: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("No se pudo descargar el instalador (HTTP {})", resp.status().as_u16()));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Error leyendo el instalador: {e}"))?;
        if bytes.len() < 1_000_000 || &bytes[..2] != b"MZ" {
            return Err("El archivo descargado no es un instalador válido de Windows.".into());
        }
        if !sha256_matches(&bytes, sha256) {
            return Err("La huella SHA-256 del instalador no coincide; actualización cancelada.".into());
        }
        let tmp_exe = std::env::temp_dir().join("Vortex-Update-Setup.exe");
        tokio::fs::write(&tmp_exe, &bytes)
            .await
            .map_err(|e| format!("No se pudo guardar el instalador temporal: {e}"))?;

        let mut cmd = std::process::Command::new(&tmp_exe);
        cmd.args(["--silent", "--relaunch"]);
        cmd.spawn()
            .map_err(|e| format!("No se pudo iniciar el actualizador: {e}"))?;
        Ok(())
    }

    pub async fn download_tool(&self, name: &str) -> Result<(), String> {
        if name.eq_ignore_ascii_case("ffmpeg") {
            return Ok(());
        }
        if name.eq_ignore_ascii_case("yt-dlp") {
            let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
            let resp = self
                .http
                .get(url)
                .timeout(LARGE_DOWNLOAD_TIMEOUT)
                .send()
                .await
                .map_err(|e| format!("Error descargando yt-dlp: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("GitHub devolvió HTTP {} al descargar yt-dlp", resp.status().as_u16()));
            }
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("Error leyendo descarga de yt-dlp: {e}"))?;
            if bytes.len() < 100_000 {
                return Err("Descarga de yt-dlp incompleta.".into());
            }
            let sums_url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
            let sums = self
                .http
                .get(sums_url)
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| format!("No se pudo verificar yt-dlp: {e}"))?
                .text()
                .await
                .map_err(|e| format!("No se pudo verificar yt-dlp: {e}"))?;
            let expected = find_checksum(&sums, "yt-dlp.exe")
                .ok_or_else(|| "No se encontró la huella de yt-dlp.exe.".to_string())?;
            if !sha256_matches(&bytes, expected) {
                return Err("La huella SHA-256 de yt-dlp no coincide; no se ha instalado.".into());
            }
            let _ = std::fs::create_dir_all(&self.conn.tools_dir);
            let target = self.conn.tools_dir.join("yt-dlp.exe");
            let tmp = self.conn.tools_dir.join("yt-dlp.exe.part");
            tokio::fs::write(&tmp, &bytes)
                .await
                .map_err(|e| format!("No se pudo guardar yt-dlp: {e}"))?;
            tokio::fs::rename(&tmp, &target)
                .await
                .map_err(|e| format!("No se pudo instalar yt-dlp: {e}"))?;
        }
        Ok(())
    }

    // === LOCAL MUSIC (NATIVE RUST SCANNER) ===
    pub async fn add_local_root(&self, path: &str) -> Result<(), String> {
        let c = self.conn.clone();
        let p = path.to_string();
        tokio::task::spawn_blocking(move || c.add_local_root(&p))
            .await
            .map_err(|e| format!("Error escaneando carpeta: {e}"))?
    }

    pub async fn remove_local_root(&self, id: i64) -> Result<(), String> {
        self.conn.remove_local_root(id)
    }

    pub async fn rescan_local(&self) -> Result<(), String> {
        let c = self.conn.clone();
        tokio::task::spawn_blocking(move || c.rescan_local().map(|_| ()))
            .await
            .map_err(|e| format!("Error reescaneando biblioteca: {e}"))?
    }

    pub async fn list_local_roots(&self) -> Result<Vec<LocalRootInfo>, String> {
        self.conn.list_local_roots()
    }

    pub async fn list_local_tracks(&self, query: Option<&str>) -> Result<Vec<TrackItem>, String> {
        self.conn.list_local_tracks(query)
    }

    pub async fn local_track_path(&self, track_id: &str) -> Result<PathBuf, String> {
        self.conn.local_track_path(track_id)
    }

    // === LIKES, HISTORY, MIXES & STATS (NATIVE SQLITE) ===
    pub async fn list_liked(&self) -> Result<Vec<TrackItem>, String> {
        self.conn.list_liked()
    }

    pub async fn like_track(&self, track: &TrackItem) -> Result<(), String> {
        self.conn.like_track(track)
    }

    pub async fn unlike_track(&self, track_id: &str) -> Result<(), String> {
        self.conn.unlike_track(track_id)
    }

    pub async fn list_history(&self) -> Result<Vec<TrackItem>, String> {
        self.conn.list_history(40)
    }

    pub async fn daily_mixes(&self) -> Vec<DailyMix> {
        self.conn.daily_mixes()
    }

    pub async fn stats_overview(&self) -> StatsSummary {
        self.conn.stats_overview()
    }

    pub async fn record_play(&self, track: &TrackItem, played_ms: u64, completed: bool) {
        self.conn.record_play(track, played_ms, completed);
    }

    // === PLAYLISTS (NATIVE SQLITE) ===
    pub async fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, String> {
        self.conn.list_playlists()
    }

    pub async fn create_playlist(&self, title: &str) -> Result<PlaylistSummary, String> {
        self.conn.create_playlist(title)
    }

    pub async fn delete_playlist(&self, id: &str) -> Result<(), String> {
        self.conn.delete_playlist(id)
    }

    pub async fn get_playlist_items(&self, id: &str) -> Result<Vec<PlaylistEntry>, String> {
        self.conn.get_playlist_items(id)
    }

    pub async fn add_track_to_playlist(&self, playlist_id: &str, track: &TrackItem) -> Result<(), String> {
        self.conn.add_track_to_playlist(playlist_id, track)
    }

    pub async fn remove_playlist_item(&self, playlist_id: &str, item_id: &str) -> Result<(), String> {
        self.conn.remove_playlist_item(playlist_id, item_id)
    }

    pub async fn import_playlist_file(&self, path: &str) -> Result<String, String> {
        let content = tokio::fs::read_to_string(path)
            .await
            .map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
        let file_path = std::path::Path::new(path);
        let default_title = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Playlist importada")
            .to_string();
        let ext = file_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let queries = parse_playlist_file_queries(&content, &ext);
        if queries.is_empty() {
            return Err("No se detectaron canciones en el archivo.".into());
        }

        let created = self.create_playlist(&default_title).await?;
        let total = queries.len().min(2000);
        let initial_n = total.min(50);
        let first_batch = self.match_queries_fast(&queries[..initial_n], 12).await;
        let mut added = 0usize;
        for tr in &first_batch {
            if self.add_track_to_playlist(&created.id, tr).await.is_ok() {
                added += 1;
            }
        }
        if total > initial_n {
            let remaining: Vec<String> = queries[initial_n..total].to_vec();
            let pid = created.id.clone();
            let conn = self.conn.clone();
            tokio::spawn(async move {
                let bg = CoreClient::new(conn);
                for chunk in remaining.chunks(40) {
                    let matched = bg.match_queries_fast(chunk, 6).await;
                    for tr in &matched {
                        let _ = bg.add_track_to_playlist(&pid, tr).await;
                    }
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            });
            return Ok(format!(
                "«{}» creada ({added} listas · cargando {} más en segundo plano…)",
                created.title,
                total - initial_n
            ));
        }
        Ok(format!("Importada «{}» ({added} canciones)", created.title))
    }

    /// Native playlist importer supporting Spotify (playlists/albums/tracks), YouTube / YouTube Music,
    /// SoundCloud sets/likes, and Apple Music / Deezer / TikTok links.
    pub async fn import_playlist_url(&self, raw_url: &str) -> Result<(String, String, usize, usize), String> {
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

        // 0. Spotify playlists, albums, tracks, and short links (`spotify.link` / `open.spotify.com`)
        // Loads ALL tracks (up to 2,000) directly from Spotify Pathfinder v2 in ~4 seconds with HD covers & durations,
        // and resolves YouTube audio lazily on-the-fly when played!
        if url.contains("spotify.com") || url.contains("spotify.link") || url.contains("spoti.fi") {
            let (sp_title, sp_tracks) = self.fetch_spotify_track_items(&url).await?;
            if !sp_title.is_empty() {
                title = sp_title;
            }
            if !sp_tracks.is_empty() {
                let created = self.create_playlist(&title).await?;
                let mut added = 0usize;
                for tr in sp_tracks.iter().take(2000) {
                    if self.add_track_to_playlist(&created.id, tr).await.is_ok() {
                        added += 1;
                    }
                }
                return Ok((created.id, created.title, added, added));
            }
        }

        // 1. YouTube / YouTube Music playlist URL (`list=...`)
        if tracks.is_empty() {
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
        }

        // 2. SoundCloud playlist/set/profile URL
        if tracks.is_empty() && (url.contains("soundcloud.com") || url.contains("sndcdn.com")) {
            if let Ok((sc_title, sc_tracks)) = self.soundcloud_resolve(&url).await {
                if !sc_title.is_empty() {
                    title = sc_title;
                }
                tracks = sc_tracks;
            }
        }

        // 3. General link fallback (Apple Music, Deezer, TikTok, single YouTube/SoundCloud links)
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
        for tr in tracks.iter().take(2000) {
            if self.add_track_to_playlist(&created.id, tr).await.is_ok() {
                added += 1;
            }
        }
        Ok((created.id, created.title, added, added))
    }

    pub async fn clear_audio_cache(&self) -> Result<String, String> {
        self.conn.clear_audio_cache()
    }

    // === NATIVE SOUNDCLOUD CLIENT (`api-v2.soundcloud.com`) ===
    async fn soundcloud_client_id(&self) -> Option<String> {
        if let Some(cached) = self.conn.cached_sc_client_id() {
            return Some(cached);
        }
        let html = self
            .http
            .get("https://soundcloud.com")
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
            )
            .send()
            .await
            .ok()?
            .text()
            .await
            .ok()?;

        // Extract script URLs (`https://a-v2.sndcdn.com/assets/...js`) and scan last ones first
        let mut js_urls: Vec<String> = Vec::new();
        let mut rest = html.as_str();
        while let Some(pos) = rest.find("https://a-v2.sndcdn.com/assets/") {
            let sub = &rest[pos..];
            if let Some(end) = sub.find('"').or_else(|| sub.find('\'')) {
                let u = &sub[..end];
                if u.ends_with(".js") {
                    js_urls.push(u.to_string());
                }
                rest = &sub[end..];
            } else {
                break;
            }
        }
        for js_url in js_urls.into_iter().rev().take(6) {
            let Ok(resp) = self.http.get(&js_url).send().await else {
                continue;
            };
            let Ok(js) = resp.text().await else {
                continue;
            };
            if let Some(cid) = extract_sc_client_id(&js) {
                self.conn.set_sc_client_id(cid.clone());
                return Some(cid);
            }
        }
        None
    }

    pub async fn search_soundcloud_hits(&self, query: &str) -> Result<Vec<SoundCloudHit>, String> {
        let Some(cid) = self.soundcloud_client_id().await else {
            return Ok(Vec::new());
        };
        let url = format!(
            "https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=12",
            urlencoding::encode(query.trim()),
            urlencoding::encode(&cid)
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Error de red SoundCloud: {e}"))?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        if let Some(col) = v.get("collection").and_then(|x| x.as_array()) {
            for item in col {
                if let Some(hit) = parse_sc_track_hit(item) {
                    out.push(hit);
                }
            }
        }
        Ok(out)
    }

    /// Gives up after `wait_ms`; the request goes on behind, so the SoundCloud key is ready next time.
    pub async fn search_soundcloud_within(
        &self,
        query: &str,
        wait_ms: u64,
    ) -> Result<Vec<SoundCloudHit>, String> {
        let (client, query) = (
            Self { conn: self.conn.clone(), http: self.http.clone() },
            query.to_string(),
        );
        let job = tokio::spawn(async move { client.search_soundcloud_hits(&query).await });
        match tokio::time::timeout(Duration::from_millis(wait_ms), job).await {
            Ok(Ok(result)) => result,
            _ => Ok(Vec::new()),
        }
    }

    pub async fn search_soundcloud(&self, query: &str) -> Result<Vec<TrackItem>, String> {
        Ok(self
            .search_soundcloud_hits(query)
            .await?
            .into_iter()
            .map(|h| h.track)
            .collect())
    }

    async fn soundcloud_resolve(&self, raw_url: &str) -> Result<(String, Vec<TrackItem>), String> {
        let cid = self
            .soundcloud_client_id()
            .await
            .ok_or_else(|| "No se pudo inicializar SoundCloud.".to_string())?;
        let api_url = format!(
            "https://api-v2.soundcloud.com/resolve?url={}&client_id={}",
            urlencoding::encode(raw_url.trim()),
            urlencoding::encode(&cid)
        );
        let resp = self
            .http
            .get(&api_url)
            .send()
            .await
            .map_err(|e| format!("Error de red en SoundCloud: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("SoundCloud respondió HTTP {}", resp.status().as_u16()));
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("");
        match kind {
            "track" => {
                if let Some(hit) = parse_sc_track_hit(&v) {
                    return Ok((hit.track.title.clone(), vec![hit.track]));
                }
            }
            "playlist" => {
                let title = v
                    .get("title")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Playlist de SoundCloud")
                    .to_string();
                let mut tracks = Vec::new();
                let mut missing_ids: Vec<u64> = Vec::new();
                if let Some(arr) = v.get("tracks").and_then(|x| x.as_array()) {
                    for item in arr {
                        if let Some(hit) = parse_sc_track_hit(item) {
                            tracks.push(hit.track);
                        } else if let Some(id) = item.get("id").and_then(|x| x.as_u64()) {
                            missing_ids.push(id);
                        }
                    }
                }
                for chunk in missing_ids.chunks(40) {
                    let ids_str: String = chunk
                        .iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    let batch_url = format!(
                        "https://api-v2.soundcloud.com/tracks?ids={ids_str}&client_id={}",
                        urlencoding::encode(&cid)
                    );
                    if let Ok(r) = self.http.get(&batch_url).send().await {
                        if let Ok(arr) = r.json::<Vec<Value>>().await {
                            for item in &arr {
                                if let Some(hit) = parse_sc_track_hit(item) {
                                    tracks.push(hit.track);
                                }
                            }
                        }
                    }
                }
                return Ok((title, tracks));
            }
            "user" => {
                if let Some(uid) = v.get("id").and_then(|x| x.as_u64()) {
                    let uname = v.get("username").and_then(|x| x.as_str()).unwrap_or("SoundCloud");
                    let likes_url = format!(
                        "https://api-v2.soundcloud.com/users/{uid}/likes?limit=100&client_id={}",
                        urlencoding::encode(&cid)
                    );
                    if let Ok(r) = self.http.get(&likes_url).send().await {
                        if let Ok(lv) = r.json::<Value>().await {
                            let mut tracks = Vec::new();
                            if let Some(col) = lv.get("collection").and_then(|x| x.as_array()) {
                                for entry in col {
                                    if let Some(t) = entry.get("track") {
                                        if let Some(hit) = parse_sc_track_hit(t) {
                                            tracks.push(hit.track);
                                        }
                                    }
                                }
                            }
                            return Ok((format!("Me gusta de {uname}"), tracks));
                        }
                    }
                }
            }
            _ => {}
        }
        Err("No se encontraron pistas en ese enlace de SoundCloud.".into())
    }

    /// Pure-Rust multi-source relevance ranker across local, YouTube, and SoundCloud results.
    pub async fn rank_songs(
        &self,
        query: &str,
        local_songs: &[TrackItem],
        yt_songs: &[TrackItem],
        sc_hits: &[SoundCloudHit],
    ) -> Vec<TrackItem> {
        rank_songs_native(query, local_songs, yt_songs, sc_hits)
    }

    /// Single-request lightweight YouTube Music track matcher (3x faster than `search_youtube_rich`
    /// and never saturates the UI or network when importing 100–2,000 track playlists).
    async fn search_youtube_fast_single(&self, query: &str, visitor: Option<&str>) -> Option<TrackItem> {
        const SONGS_PARAMS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";
        if let Ok(v) = self.ytm_search_raw(query, Some(SONGS_PARAMS), visitor).await {
            if let Some(tr) = parse_ytm_search_response(&v).into_iter().find(|t| !t.id.is_empty()) {
                return Some(tr);
            }
        }
        if let Ok(v) = self.ytm_search_raw(query, None, visitor).await {
            if let Some(tr) = parse_ytm_search_response(&v).into_iter().find(|t| !t.id.is_empty()) {
                return Some(tr);
            }
        }
        None
    }

    async fn match_queries_fast(&self, queries: &[String], concurrency: usize) -> Vec<TrackItem> {
        let cap = queries.len().min(2000);
        let mut results: Vec<Option<TrackItem>> = vec![None; cap];
        let capped = &queries[..cap];
        let visitor = self.cached_youtube_visitor_data();
        let sem = Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
        let mut set = tokio::task::JoinSet::new();

        for (idx, q) in capped.iter().enumerate() {
            let permit_sem = sem.clone();
            let client = Self {
                conn: self.conn.clone(),
                http: self.http.clone(),
            };
            let query = q.clone();
            let vis = visitor.clone();
            set.spawn(async move {
                let _permit = permit_sem.acquire_owned().await.ok();
                let found = client.search_youtube_fast_single(&query, vis.as_deref()).await;
                (idx, found)
            });
        }
        while let Some(res) = set.join_next().await {
            if let Ok((idx, Some(tr))) = res {
                results[idx] = Some(tr);
            }
        }
        let mut seen = std::collections::HashSet::new();
        results
            .into_iter()
            .flatten()
            .filter(|t| !t.id.is_empty() && seen.insert(t.id.clone()))
            .collect()
    }

    async fn match_queries_concurrently(&self, queries: &[String]) -> Vec<TrackItem> {
        self.match_queries_fast(queries, 12).await
    }

    /// Instant Spotify playlist/album/track loader (~4 seconds for 1,700+ tracks!):
    /// Fetches all track metadata (ID, title, artist, album, HD cover, duration) in parallel via
    /// Spotify Pathfinder v2 without doing thousands of upfront YouTube searches.
    /// Tracks use `id: "sp:<spotify_id>"` and resolve YouTube audio lazily on-the-fly in `fetch_audio`.
    async fn fetch_spotify_track_items(&self, raw_url: &str) -> Result<(String, Vec<TrackItem>), String> {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36";
        let final_url = if raw_url.contains("spotify.link") || raw_url.contains("spoti.fi") {
            self.http
                .get(raw_url)
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .map(|r| r.url().to_string())
                .unwrap_or_else(|_| raw_url.to_string())
        } else {
            raw_url.to_string()
        };

        let (kind, id) = parse_spotify_url(&final_url)
            .ok_or_else(|| "Enlace de Spotify no reconocido (usa playlist, álbum o canción).".to_string())?;

        let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
        let html = self
            .http
            .get(&embed_url)
            .timeout(Duration::from_secs(10))
            .header("User-Agent", ua)
            .send()
            .await
            .map_err(|e| format!("Error conectando con Spotify: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta de Spotify: {e}"))?;

        let next_json = extract_next_data_json(&html)
            .ok_or_else(|| "Spotify no devolvió los datos de esta playlist (comprueba que sea pública).".to_string())?;
        let root: Value = serde_json::from_str(&next_json)
            .map_err(|e| format!("JSON inválido de Spotify: {e}"))?;

        let entity = root
            .pointer("/props/pageProps/state/data/entity")
            .ok_or_else(|| "No se encontraron canciones en este enlace de Spotify.".to_string())?;

        let title = entity
            .get("name")
            .or_else(|| entity.get("title"))
            .and_then(|x| x.as_str())
            .unwrap_or("Playlist de Spotify")
            .trim()
            .to_string();

        let fallback_cover = entity
            .pointer("/visualIdentity/image/0/url")
            .or_else(|| entity.pointer("/coverArt/sources/0/url"))
            .and_then(|x| x.as_str())
            .map(String::from);

        let token = root
            .pointer("/props/pageProps/state/settings/session/accessToken")
            .or_else(|| root.pointer("/props/pageProps/state/settings/accessToken"))
            .and_then(|x| x.as_str())
            .map(String::from)
            .or_else(|| find_json_string_field(&root, "accessToken"));

        // Helper to parse Pathfinder v2 `items` into rich TrackItems
        fn parse_pf_items(items: &[Value], fallback_album: &str, fallback_cov: &Option<String>) -> Vec<TrackItem> {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(data) = item.pointer("/itemV2/data") else {
                    continue;
                };
                let name = data.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
                if name.is_empty() {
                    continue;
                }
                let uri = data.get("uri").and_then(|x| x.as_str()).unwrap_or("");
                let sp_id = uri.rsplit(':').next().unwrap_or("");
                let artists = data
                    .pointer("/artists/items")
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.pointer("/profile/name").and_then(|n| n.as_str()))
                            .take(3)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Spotify".to_string());
                let album = data
                    .pointer("/albumOfTrack/name")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(fallback_album)
                    .to_string();
                let cover_url = data
                    .pointer("/albumOfTrack/coverArt/sources")
                    .and_then(|s| s.as_array())
                    .and_then(|arr| {
                        arr.iter()
                            .find(|c| c.get("width").and_then(|w| w.as_u64()) == Some(300))
                            .or_else(|| arr.first())
                            .and_then(|c| c.get("url").and_then(|u| u.as_str()))
                    })
                    .map(String::from)
                    .or_else(|| fallback_cov.clone());
                let duration_ms = data
                    .pointer("/trackDuration/totalMilliseconds")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0);
                let tid = if !sp_id.is_empty() {
                    format!("sp:{sp_id}")
                } else {
                    format!("sp:{:016x}", fnv1a_64(&format!("{artists}-{name}")))
                };
                out.push(TrackItem {
                    id: tid,
                    title: name.to_string(),
                    artist: artists,
                    album,
                    duration_ms,
                    cover_url,
                    source: TrackSource::YouTube,
                    raw_snapshot: Value::Null,
                });
            }
            out
        }

        // Fast path for Spotify playlists: parallel Pathfinder v2 pages starting at offset 0 (300/page, up to 2,000!)
        if kind == "playlist" {
            if let Some(ref tok) = token {
                let hash = "a65e12194ed5fc443a1cdebed5fabe33ca5b07b987185d63c72483867ad13cb4";
                let first_body = json!({
                    "operationName": "fetchPlaylistContents",
                    "variables": { "uri": format!("spotify:playlist:{id}"), "offset": 0, "limit": 300 },
                    "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } }
                });
                if let Ok(resp) = self
                    .http
                    .post("https://api-partner.spotify.com/pathfinder/v2/query")
                    .timeout(Duration::from_secs(10))
                    .header("Authorization", format!("Bearer {tok}"))
                    .header("app-platform", "WebPlayer")
                    .header("User-Agent", ua)
                    .json(&first_body)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(v) = resp.json::<Value>().await {
                            if let Some(content) = v.pointer("/data/playlistV2/content") {
                                let total = (content
                                    .get("totalCount")
                                    .and_then(|x| x.as_u64())
                                    .unwrap_or(0) as usize)
                                    .min(2000);
                                let page0 = content
                                    .get("items")
                                    .and_then(|x| x.as_array())
                                    .map(|arr| parse_pf_items(arr, &title, &fallback_cover))
                                    .unwrap_or_default();

                                if !page0.is_empty() {
                                    let mut pages: Vec<(usize, Vec<TrackItem>)> = vec![(0, page0)];
                                    let mut set = tokio::task::JoinSet::new();
                                    let mut off = 300usize;
                                    while off < total {
                                        let http = self.http.clone();
                                        let tok_c = tok.clone();
                                        let pl_uri = format!("spotify:playlist:{id}");
                                        let title_c = title.clone();
                                        let cov_c = fallback_cover.clone();
                                        let page_off = off;
                                        set.spawn(async move {
                                            let body = json!({
                                                "operationName": "fetchPlaylistContents",
                                                "variables": { "uri": pl_uri, "offset": page_off, "limit": 300 },
                                                "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } }
                                            });
                                            let r = http
                                                .post("https://api-partner.spotify.com/pathfinder/v2/query")
                                                .timeout(Duration::from_secs(10))
                                                .header("Authorization", format!("Bearer {tok_c}"))
                                                .header("app-platform", "WebPlayer")
                                                .header("User-Agent", ua)
                                                .json(&body)
                                                .send()
                                                .await
                                                .ok()?;
                                            if !r.status().is_success() {
                                                return None;
                                            }
                                            let pv = r.json::<Value>().await.ok()?;
                                            let arr = pv.pointer("/data/playlistV2/content/items")?.as_array()?;
                                            Some((page_off, parse_pf_items(arr, &title_c, &cov_c)))
                                        });
                                        off += 300;
                                    }
                                    while let Some(res) = set.join_next().await {
                                        if let Ok(Some(pair)) = res {
                                            pages.push(pair);
                                        }
                                    }
                                    pages.sort_by_key(|(o, _)| *o);
                                    let mut seen = std::collections::HashSet::new();
                                    let mut all = Vec::with_capacity(total);
                                    for (_, list) in pages {
                                        for tr in list {
                                            if seen.insert(tr.id.clone()) {
                                                all.push(tr);
                                            }
                                        }
                                    }
                                    if !all.is_empty() {
                                        return Ok((title, all));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Fallback (tracks, albums, or if Pathfinder is temporarily unavailable): parse embed entity directly
        let mut tracks = Vec::new();
        if kind == "track" {
            let artists = entity
                .get("artists")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Spotify".to_string());
            let duration_ms = entity.get("duration").and_then(|x| x.as_u64()).unwrap_or(0);
            tracks.push(TrackItem {
                id: format!("sp:{id}"),
                title: title.clone(),
                artist: artists,
                album: title.clone(),
                duration_ms,
                cover_url: fallback_cover,
                source: TrackSource::YouTube,
                raw_snapshot: Value::Null,
            });
        } else if let Some(list) = entity.get("trackList").and_then(|x| x.as_array()) {
            for item in list {
                let t = item.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
                if t.is_empty() {
                    continue;
                }
                let sub = item
                    .get("subtitle")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Spotify")
                    .trim();
                let uri = item.get("uri").and_then(|x| x.as_str()).unwrap_or("");
                let sp_id = uri.rsplit(':').next().unwrap_or("");
                let tid = if !sp_id.is_empty() {
                    format!("sp:{sp_id}")
                } else {
                    format!("sp:{:016x}", fnv1a_64(&format!("{sub}-{t}")))
                };
                let duration_ms = item.get("duration").and_then(|x| x.as_u64()).unwrap_or(0);
                tracks.push(TrackItem {
                    id: tid,
                    title: t.to_string(),
                    artist: sub.to_string(),
                    album: title.clone(),
                    duration_ms,
                    cover_url: fallback_cover.clone(),
                    source: TrackSource::YouTube,
                    raw_snapshot: Value::Null,
                });
            }
        }

        if tracks.is_empty() {
            return Err("La playlist de Spotify está vacía o es privada.".into());
        }
        Ok((title, tracks))
    }

    async fn fetch_spotify_tracks(&self, raw_url: &str) -> Result<(String, Vec<String>), String> {
        // Resolve short links (`spotify.link` / `spoti.fi`) via redirect
        let final_url = if raw_url.contains("spotify.link") || raw_url.contains("spoti.fi") {
            self.http
                .get(raw_url)
                .send()
                .await
                .map(|r| r.url().to_string())
                .unwrap_or_else(|_| raw_url.to_string())
        } else {
            raw_url.to_string()
        };

        let (kind, id) = parse_spotify_url(&final_url)
            .ok_or_else(|| "Enlace de Spotify no reconocido (usa playlist, álbum o canción).".to_string())?;

        let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
        let html = self
            .http
            .get(&embed_url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
            )
            .send()
            .await
            .map_err(|e| format!("Error conectando con Spotify: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta de Spotify: {e}"))?;

        let next_json = extract_next_data_json(&html)
            .ok_or_else(|| "Spotify no devolvió los datos de esta playlist (comprueba que sea pública).".to_string())?;
        let root: Value = serde_json::from_str(&next_json)
            .map_err(|e| format!("JSON inválido de Spotify: {e}"))?;

        let entity = root
            .pointer("/props/pageProps/state/data/entity")
            .ok_or_else(|| "No se encontraron canciones en este enlace de Spotify.".to_string())?;

        let title = entity
            .get("name")
            .or_else(|| entity.get("title"))
            .and_then(|x| x.as_str())
            .unwrap_or("Playlist de Spotify")
            .trim()
            .to_string();

        let mut queries = Vec::new();
        if kind == "track" {
            let artists = entity
                .get("artists")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let q = format!("{artists} {title}").trim().to_string();
            if !q.is_empty() {
                queries.push(q);
            }
        } else if let Some(list) = entity.get("trackList").and_then(|x| x.as_array()) {
            for item in list {
                let t = item.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
                let sub = item.get("subtitle").and_then(|x| x.as_str()).unwrap_or("").trim();
                let q = format!("{sub} {t}").trim().to_string();
                if !q.is_empty() {
                    queries.push(q);
                }
            }
        }

        // Paginate beyond Spotify's 100-track embed preview using Spotify's Pathfinder v2 GraphQL API
        // with the anonymous session accessToken (zero login, zero 429 rate-limit, up to 2,000 tracks!).
        if (kind == "playlist" || kind == "album") && queries.len() >= 95 {
            let token = root
                .pointer("/props/pageProps/state/settings/session/accessToken")
                .or_else(|| root.pointer("/props/pageProps/state/settings/accessToken"))
                .and_then(|x| x.as_str())
                .map(String::from)
                .or_else(|| find_json_string_field(&root, "accessToken"));

            if let Some(tok) = token {
                let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36";
                let mut got_extra = false;

                if kind == "playlist" {
                    let mut offset = queries.len();
                    let hashes = [
                        ("fetchPlaylistContents", "a65e12194ed5fc443a1cdebed5fabe33ca5b07b987185d63c72483867ad13cb4", false),
                        ("fetchPlaylist", "7982b11e21535cd2594badc40030b745671b61a1fa66766e569d45e6364f3422", true),
                    ];
                    let mut active_hash_idx = 0usize;

                    while queries.len() < 2000 && active_hash_idx < hashes.len() {
                        let (op_name, hash, include_watch) = hashes[active_hash_idx];
                        let vars = if include_watch {
                            json!({
                                "uri": format!("spotify:playlist:{id}"),
                                "offset": offset,
                                "limit": 300,
                                "enableWatchFeedEntrypoint": false
                            })
                        } else {
                            json!({
                                "uri": format!("spotify:playlist:{id}"),
                                "offset": offset,
                                "limit": 300
                            })
                        };
                        let pf_body = json!({
                            "operationName": op_name,
                            "variables": vars,
                            "extensions": {
                                "persistedQuery": {
                                    "version": 1,
                                    "sha256Hash": hash
                                }
                            }
                        });
                        let resp_ok = self
                            .http
                            .post("https://api-partner.spotify.com/pathfinder/v2/query")
                            .timeout(Duration::from_secs(9))
                            .header("Authorization", format!("Bearer {tok}"))
                            .header("app-platform", "WebPlayer")
                            .header("User-Agent", ua)
                            .json(&pf_body)
                            .send()
                            .await;
                        let Ok(resp) = resp_ok else {
                            active_hash_idx += 1;
                            continue;
                        };
                        if !resp.status().is_success() {
                            active_hash_idx += 1;
                            continue;
                        }
                        let Ok(v) = resp.json::<Value>().await else {
                            active_hash_idx += 1;
                            continue;
                        };
                        let Some(content) = v.pointer("/data/playlistV2/content") else {
                            active_hash_idx += 1;
                            continue;
                        };
                        let total = content
                            .get("totalCount")
                            .and_then(|x| x.as_u64())
                            .unwrap_or(0) as usize;
                        let Some(items) = content.get("items").and_then(|x| x.as_array()) else {
                            break;
                        };
                        if items.is_empty() {
                            break;
                        }
                        for item in items {
                            let Some(data) = item.pointer("/itemV2/data") else {
                                continue;
                            };
                            let t = data.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
                            if t.is_empty() {
                                continue;
                            }
                            let artists = data
                                .pointer("/artists/items")
                                .and_then(|a| a.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.pointer("/profile/name").and_then(|n| n.as_str()))
                                        .take(2)
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .unwrap_or_default();
                            let q = format!("{artists} {t}").trim().to_string();
                            if !q.is_empty() {
                                queries.push(q);
                                got_extra = true;
                            }
                        }
                        offset += items.len();
                        if offset >= total || items.len() < 10 {
                            break;
                        }
                    }
                }

                // Secondary fallback: official REST v1 pagination (works for albums or if Pathfinder rotates)
                if !got_extra {
                    let mut offset = queries.len();
                    let mut next_url: Option<String> = Some(if kind == "playlist" {
                        format!(
                            "https://api.spotify.com/v1/playlists/{id}/tracks?offset={offset}&limit=100&fields=items(track(name,artists(name))),next,total"
                        )
                    } else {
                        format!(
                            "https://api.spotify.com/v1/albums/{id}/tracks?offset={offset}&limit=50"
                        )
                    });

                    while let Some(url) = next_url.take() {
                        if queries.len() >= 2000 {
                            break;
                        }
                        let Ok(resp) = self
                            .http
                            .get(&url)
                            .timeout(Duration::from_secs(8))
                            .header("Authorization", format!("Bearer {tok}"))
                            .header("Accept", "application/json")
                            .send()
                            .await
                        else {
                            break;
                        };
                        if !resp.status().is_success() {
                            break;
                        }
                        let Ok(v) = resp.json::<Value>().await else {
                            break;
                        };
                        let Some(items) = v.get("items").and_then(|x| x.as_array()) else {
                            break;
                        };
                        if items.is_empty() {
                            break;
                        }
                        for item in items {
                            let tr_obj = if kind == "playlist" {
                                match item.get("track") {
                                    Some(t) if t.is_object() => t,
                                    _ => continue,
                                }
                            } else {
                                item
                            };
                            let t = tr_obj.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
                            let artists = tr_obj
                                .get("artists")
                                .and_then(|a| a.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                                        .take(2)
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .unwrap_or_default();
                            let q = format!("{artists} {t}").trim().to_string();
                            if !q.is_empty() {
                                queries.push(q);
                            }
                        }
                        offset += items.len();
                        next_url = v
                            .get("next")
                            .and_then(|x| x.as_str())
                            .filter(|s| !s.is_empty())
                            .map(String::from);
                    }
                }
            }
        }

        if queries.is_empty() {
            return Err("La playlist de Spotify está vacía o es privada.".into());
        }
        Ok((title, queries))
    }

    pub async fn search_youtube_rich(&self, query: &str) -> Result<SearchBundle, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(SearchBundle::default());
        }
        // Use cached visitorData instantly (0 ms) and warm it in the background if missing
        let visitor = self.cached_youtube_visitor_data();
        if visitor.is_none() {
            let bg = Self::new(self.conn.clone());
            tokio::spawn(async move {
                let _ = bg.fetch_youtube_visitor_data().await;
            });
        }

        const SONGS_PARAMS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";
        const VIDEO_PARAMS: &str = "EgWKAQIQAWoKEAkQBRAKEAMQBA%3D%3D";
        let (songs_v, mixed_v, video_v) = tokio::join!(
            self.ytm_search_raw(trimmed, Some(SONGS_PARAMS), visitor.as_deref()),
            self.ytm_search_raw(trimmed, None, visitor.as_deref()),
            self.ytm_search_raw(trimmed, Some(VIDEO_PARAMS), visitor.as_deref()),
        );

        // With nothing from YouTube the person has to be told, not shown a half-empty list.
        if let (Err(e), Err(_)) = (&songs_v, &mixed_v) {
            return Err(e.clone());
        }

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

        // Always merge well-matching YouTube Music Videos in parallel (essential for game OSTs, remixes, covers & live tracks!)
        let good_videos: Vec<TrackItem> = video_v
            .ok()
            .map(|v| {
                parse_ytm_search_response(&v)
                    .into_iter()
                    .filter(|vid| {
                        nuvo_matches_well(vid, &tokens) && !is_junk_track(&vid.title, &q_lower)
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Enrich missing durations from richer entries across songs & videos
        let mut duration_by_id: std::collections::HashMap<String, u64> =
            std::collections::HashMap::new();
        for tr in raw_songs.iter().chain(good_videos.iter()) {
            if tr.duration_ms > 0 {
                duration_by_id.entry(tr.id.clone()).or_insert(tr.duration_ms);
            }
        }

        let mut seen_tracks = std::collections::HashSet::new();
        let (good_mixed, weak_mixed): (Vec<TrackItem>, Vec<TrackItem>) = raw_mixed
            .into_iter()
            .filter(|t| !is_junk_track(&t.title, &q_lower))
            .partition(|t| nuvo_matches_well(t, &tokens));
        for mut tr in good_songs
            .into_iter()
            .chain(good_mixed)
            .chain(good_videos)
            .chain(weak_songs)
            .chain(weak_mixed)
        {
            if tr.id.is_empty() || is_podcast(&tr) || !seen_tracks.insert(tr.id.clone()) {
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
            .timeout(Duration::from_secs(9))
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

    /// "Más como <Artista>" shelf:
    /// 1. Looks up the artist's REAL "Fans might also like" similar artists on YouTube Music
    ///    and fetches top songs from those genuinely similar artists (so a cover song like
    ///    Ado's "La Gata Bajo La Lluvia" never pulls unrelated Spanish ballads!).
    /// 2. Falls back to RDAMVM radio seeded from the artist's own top original song if needed.
    pub async fn fetch_more_like(&self, seed_video_id: &str, artist_name: &str) -> Vec<TrackItem> {
        let artist_clean = artist_name
            .split(&[',', '&', '×'][..])
            .next()
            .unwrap_or(artist_name)
            .trim();
        let artist_low = artist_clean.to_lowercase();
        let mut seen_ids = std::collections::HashSet::new();
        seen_ids.insert(seed_video_id.to_string());
        let mut out: Vec<TrackItem> = Vec::new();
        let mut best_seed_id = seed_video_id.to_string();

        // 1. Fetch real YouTube Music similar artists for `artist_clean`
        if !artist_clean.is_empty() {
            let page = self.fetch_artist_page(None, artist_clean, None).await;
            // Pick the artist's own #1 hit (prefer non-cover) as fallback radio seed
            if let Some(top_tr) = page.tracks.first() {
                if !top_tr.id.is_empty() {
                    best_seed_id = top_tr.id.clone();
                }
            }

            // Fetch top 2 songs from up to 6 genuinely similar artists in parallel!
            let sim_artists: Vec<String> = page
                .similar
                .into_iter()
                .map(|s| s.name)
                .filter(|n| !n.trim().is_empty() && n.trim().to_lowercase() != artist_low)
                .take(6)
                .collect();

            if !sim_artists.is_empty() {
                let mut set = tokio::task::JoinSet::new();
                for (idx, sim_name) in sim_artists.into_iter().enumerate() {
                    let conn = self.conn.clone();
                    set.spawn(async move {
                        let cli = CoreClient::new(conn);
                        let hits = cli.search_youtube(&sim_name).await.unwrap_or_default();
                        let sim_low = sim_name.to_lowercase();
                        let filtered: Vec<TrackItem> = hits
                            .into_iter()
                            .filter(|t| {
                                t.duration_ms > 45_000
                                    && t.duration_ms < 8 * 60_000
                                    && t.artist.to_lowercase().contains(&sim_low)
                            })
                            .take(2)
                            .collect();
                        (idx, filtered)
                    });
                }

                let mut buckets: Vec<(usize, Vec<TrackItem>)> = Vec::new();
                while let Some(res) = set.join_next().await {
                    if let Ok(pair) = res {
                        buckets.push(pair);
                    }
                }
                buckets.sort_by_key(|(idx, _)| *idx);

                // Interleave round-robin so every similar artist gets variety right up front!
                for round in 0..2 {
                    for (_, list) in &buckets {
                        if let Some(tr) = list.get(round) {
                            if !tr.id.is_empty() && seen_ids.insert(tr.id.clone()) {
                                out.push(tr.clone());
                            }
                        }
                    }
                }
            }
        }

        if out.len() >= 8 {
            out.truncate(12);
            return out;
        }

        // 2. Supplement / fallback via YouTube Music /next RDAMVM radio on artist's top track
        let visitor = self.fetch_youtube_visitor_data().await;
        let playlist_id = format!("RDAMVM{best_seed_id}");
        if let Ok(v) = self
            .ytm_next_raw(&best_seed_id, &playlist_id, visitor.as_deref())
            .await
        {
            let mut raw = Vec::new();
            collect_playlist_panel_tracks(&v, &mut raw);
            for tr in raw {
                if tr.id.is_empty() || !seen_ids.insert(tr.id.clone()) {
                    continue;
                }
                if tr.duration_ms > 9 * 60_000 {
                    continue;
                }
                let same_artist = !artist_low.is_empty()
                    && tr
                        .artist
                        .to_lowercase()
                        .split(&[',', '&', '×'][..])
                        .any(|p| p.trim() == artist_low);
                if !same_artist {
                    out.push(tr);
                }
                if out.len() >= 12 {
                    break;
                }
            }
        }
        out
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

    async fn ytm_continue_raw(&self, token: &str, visitor: Option<&str>) -> Result<Value, String> {
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261027.10.00",
            "hl": "es",
            "gl": "US"
        });
        if let Some(v) = visitor {
            client["visitorData"] = json!(v);
        }
        let body = json!({ "continuation": token, "context": { "client": client } });
        let mut req = self
            .http
            .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
            .timeout(Duration::from_secs(9))
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .json(&body);
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        let resp = req.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        resp.json::<Value>().await.map_err(|e| e.to_string())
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
        // YouTube hands out 100 songs at a time; follow the "more" key for the rest.
        let mut next = find_continuation(&full_v);
        for _ in 0..15 {
            let Some(token) = next else {
                break;
            };
            let Ok(page) = self.ytm_continue_raw(&token, visitor.as_deref()).await else {
                break;
            };
            let more = parse_ytm_search_response(&page);
            if more.is_empty() {
                break;
            }
            tracks.extend(more);
            next = find_continuation(&page);
        }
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

    pub async fn search_artists_for_avatar(&self, query: &str) -> Vec<SearchEntity> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let visitor = self.fetch_youtube_visitor_data().await;
        const ARTISTS_PARAMS: &str = "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D";
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for params in [Some(ARTISTS_PARAMS), None] {
            if let Ok(v) = self.ytm_search_raw(trimmed, params, visitor.as_deref()).await {
                let (top, ents) = parse_ytm_entities(&v);
                for ent in top.into_iter().chain(ents.into_iter()) {
                    if ent.kind == SearchEntityKind::Artist
                        && ent.cover_url.is_some()
                        && seen.insert(ent.title.to_lowercase())
                    {
                        out.push(ent);
                        if out.len() >= 6 {
                            return out;
                        }
                    }
                }
            }
            if out.len() >= 4 {
                break;
            }
        }
        out
    }

    pub async fn fetch_url_bytes(&self, url: &str) -> Option<Vec<u8>> {
        static IMG_SEM: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
        if url.starts_with("http://") || url.starts_with("https://") {
            let cache_path = img_cache_path(&self.conn, url);
            if let Ok(cached) = tokio::fs::read(&cache_path).await {
                if cached.len() > 64 {
                    return Some(cached);
                }
            }
            let sem = IMG_SEM
                .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(20)))
                .clone();
            let _permit = sem.acquire_owned().await.ok()?;
            for attempt in 0..2 {
                if attempt > 0 {
                    tokio::time::sleep(Duration::from_millis(180)).await;
                }
                let Ok(resp) = self
                    .http
                    .get(url)
                    .timeout(Duration::from_secs(9))
                    .header(
                        "User-Agent",
                        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
                    )
                    .header("Accept", "image/webp,image/png,image/jpeg,*/*;q=0.8")
                    .send()
                    .await
                else {
                    continue;
                };
                if resp.status().is_success() {
                    if let Ok(raw) = resp.bytes().await {
                        let bytes = raw.to_vec();
                        if bytes.len() > 64 {
                            let _ = tokio::fs::write(&cache_path, &bytes).await;
                            return Some(bytes);
                        }
                    }
                }
            }
        }
        None
    }

    /// One quick retry: a dropped connection usually works the second time.
    async fn ytm_search_raw(
        &self,
        query: &str,
        params: Option<&str>,
        visitor: Option<&str>,
    ) -> Result<Value, String> {
        match self.ytm_search_once(query, params, visitor).await {
            Ok(v) => Ok(v),
            Err(_) => self.ytm_search_once(query, params, visitor).await,
        }
    }

    async fn ytm_search_once(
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
            .timeout(Duration::from_secs(6))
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

        // 1. SoundCloud URLs
        if trimmed.contains("soundcloud.com") || trimmed.contains("sndcdn.com") {
            if let Ok((_, tracks)) = self.soundcloud_resolve(trimmed).await {
                if !tracks.is_empty() {
                    return Ok(tracks);
                }
            }
        }

        // 2. Spotify URLs — instant metadata load via parallel Pathfinder v2 (~4s for 1,700+ tracks!)
        if trimmed.contains("spotify.com") || trimmed.contains("spotify.link") || trimmed.contains("spoti.fi") {
            let (_, tracks) = self.fetch_spotify_track_items(trimmed).await?;
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }

        // 3. YouTube / YouTube Music URLs (pure native Innertube — no yt-dlp required!)
        if trimmed.contains("youtube.com") || trimmed.contains("youtu.be") {
            if let Some(vid) = extract_youtube_video_id(trimmed) {
                if let Ok(tr) = self.fetch_youtube_single_track(&vid).await {
                    return Ok(vec![tr]);
                }
            }
            if let Some(yt_dlp) = self.conn.find_tool("yt-dlp.exe") {
                let mut cmd = Command::new(&yt_dlp);
                cmd.args(["--ignore-config", "--flat-playlist", "--dump-json", "--no-warnings", "--skip-download", "--", trimmed])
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

        // 4. General link inspect (Apple Music, Deezer, TikTok, etc.) via oEmbed / page metadata
        if let Some(query) = self.inspect_page_title_query(trimmed).await {
            if let Ok(yt) = self.search_youtube(&query).await {
                if !yt.is_empty() {
                    return Ok(yt);
                }
            }
            if let Ok(sc) = self.search_soundcloud(&query).await {
                if !sc.is_empty() {
                    return Ok(sc);
                }
            }
        }

        Err("No se pudo reconocer el enlace. Prueba con un enlace de YouTube, Spotify, SoundCloud o busca por nombre.".into())
    }

    async fn fetch_youtube_single_track(&self, video_id: &str) -> Result<TrackItem, String> {
        let oembed_url = format!(
            "https://www.youtube.com/oembed?url=https://www.youtube.com/watch?v={}&format=json",
            urlencoding::encode(video_id)
        );
        let resp = self
            .http
            .get(&oembed_url)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let title = v
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("Sin título")
            .to_string();
        let artist = v
            .get("author_name")
            .and_then(|x| x.as_str())
            .unwrap_or("YouTube")
            .trim_end_matches(" - Topic")
            .to_string();
        let mut item = TrackItem {
            id: video_id.to_string(),
            title,
            artist,
            album: String::new(),
            duration_ms: 0,
            source: TrackSource::YouTube,
            cover_url: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
            raw_snapshot: Value::Null,
        };
        item.raw_snapshot = item.to_snapshot();
        Ok(item)
    }

    async fn inspect_page_title_query(&self, url: &str) -> Option<String> {
        if url.contains("tiktok.com") {
            let oe = format!("https://www.tiktok.com/oembed?url={}", urlencoding::encode(url));
            if let Ok(resp) = self.http.get(&oe).send().await {
                if let Ok(v) = resp.json::<Value>().await {
                    let t = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
                    let a = v.get("author_name").and_then(|x| x.as_str()).unwrap_or("");
                    let q = format!("{a} {t}").trim().to_string();
                    if !q.is_empty() {
                        return Some(q);
                    }
                }
            }
        }
        let html = self
            .http
            .get(url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
            )
            .send()
            .await
            .ok()?
            .text()
            .await
            .ok()?;
        let raw_title = extract_html_meta_or_title(&html)?;
        let cleaned = raw_title
            .replace(" - Apple Music", "")
            .replace(" on Apple Music", "")
            .replace(" | Deezer", "")
            .replace(" - Deezer", "")
            .replace(" | Spotify", "")
            .replace(" - song and lyrics by ", " ")
            .replace(" - canción y letra de ", " ")
            .trim()
            .to_string();
        if cleaned.len() >= 2 {
            Some(cleaned)
        } else {
            None
        }
    }

    // === OFFLINE STORAGE ===
    pub fn offline_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Vortex")
            .join("offline")
    }

    pub fn safe_offline_stem(track_id: &str) -> String {
        track_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    pub fn offline_track_path(track_id: &str) -> Option<PathBuf> {
        let dir = Self::offline_dir();
        let stem = Self::safe_offline_stem(track_id);
        for ext in ["m4a", "mp3", "ogg", "opus", "wav", "flac", "bin"] {
            let p = dir.join(format!("{stem}.{ext}"));
            if p.metadata().map(|m| m.len() > 8_192).unwrap_or(false) {
                return Some(p);
            }
        }
        None
    }

    pub fn styles_pack_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
        base.join("Vortex").join("packs").join("styles-pack.json")
    }

    pub fn is_styles_pack_installed() -> bool {
        let p = Self::styles_pack_path();
        if let Ok(raw) = std::fs::read_to_string(&p) {
            raw.contains("vortex-styles-pack")
        } else {
            false
        }
    }

    pub async fn download_styles_pack(&self) -> Result<(), String> {
        let urls = [
            "https://sasukelol21.github.io/Vortex/packs/styles-pack.json",
            "https://raw.githubusercontent.com/sasukelol21/Vortex/main/docs/packs/styles-pack.json",
        ];
        let mut last_err = String::from("No se pudo conectar con GitHub");
        for url in urls {
            match self
                .http
                .get(url)
                .header("User-Agent", concat!("Vortex/", env!("CARGO_PKG_VERSION")))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(txt) = resp.text().await {
                        if txt.contains("vortex-styles-pack") {
                            let dest = Self::styles_pack_path();
                            if let Some(parent) = dest.parent() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                            std::fs::write(&dest, txt.as_bytes())
                                .map_err(|e| format!("No se pudo guardar el pack: {e}"))?;
                            return Ok(());
                        }
                    }
                }
                Ok(resp) => {
                    last_err = format!("HTTP {}", resp.status().as_u16());
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
        }
        Err(last_err)
    }

    pub fn uninstall_styles_pack() {
        let _ = std::fs::remove_file(Self::styles_pack_path());
    }

    pub fn list_offline_stems() -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        let dir = Self::offline_dir();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.metadata().map(|m| m.len() > 8_192).unwrap_or(false) {
                    if let Some(stem) = e.path().file_stem().and_then(|s| s.to_str()) {
                        out.insert(stem.to_string());
                    }
                }
            }
        }
        out
    }

    pub fn remove_tracks_offline(track_ids: &[String]) {
        let dir = Self::offline_dir();
        for tid in track_ids {
            let stem = Self::safe_offline_stem(tid);
            for ext in ["m4a", "mp3", "ogg", "opus", "wav", "flac", "bin"] {
                let p = dir.join(format!("{stem}.{ext}"));
                let _ = std::fs::remove_file(p);
            }
        }
    }

    pub async fn download_track_offline(&self, track: &TrackItem) -> Result<PathBuf, String> {
        if track.source == TrackSource::Local {
            return self.local_track_path(&track.id).await;
        }
        if let Some(existing) = Self::offline_track_path(&track.id) {
            return Ok(existing);
        }
        let src = self.fetch_audio(track).await?;
        let dir = Self::offline_dir();
        let _ = std::fs::create_dir_all(&dir);
        let stem = Self::safe_offline_stem(&track.id);
        match src {
            crate::audio::AudioSource::File(src_path) => {
                let ext = src_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("m4a");
                let dst = dir.join(format!("{stem}.{ext}"));
                tokio::fs::copy(&src_path, &dst)
                    .await
                    .map_err(|e| format!("Error guardando offline: {e}"))?;
                Ok(dst)
            }
            crate::audio::AudioSource::Bytes(bytes) => {
                let dst = dir.join(format!("{stem}.m4a"));
                tokio::fs::write(&dst, &bytes)
                    .await
                    .map_err(|e| format!("Error guardando offline: {e}"))?;
                Ok(dst)
            }
        }
    }

    // === AUDIO FETCHING ===
    pub async fn fetch_audio(&self, track: &TrackItem) -> Result<crate::audio::AudioSource, String> {
        // 0. Local tracks play directly from disk
        if track.source == TrackSource::Local {
            let path = self.local_track_path(&track.id).await?;
            return Ok(crate::audio::AudioSource::File(path));
        }

        // 0b. Permanent Offline downloaded tracks play instantaneously with ZERO network!
        if let Some(off_path) = Self::offline_track_path(&track.id) {
            return Ok(crate::audio::AudioSource::File(off_path));
        }

        // 0c. Lazy Spotify track (`sp:...`): resolve exact YouTube audio on-the-fly (~250 ms, cached in RAM)
        if track.id.starts_with("sp:") {
            let cached_yt = SP_TO_YT_CACHE
                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                .lock()
                .ok()
                .and_then(|m| m.get(&track.id).cloned());
            let yt_id = if let Some(id) = cached_yt {
                id
            } else {
                let query = format!("{} {}", track.artist, track.title);
                let vis = self.cached_youtube_visitor_data();
                let matched = self
                    .search_youtube_fast_single(&query, vis.as_deref())
                    .await
                    .ok_or_else(|| format!("No se encontró audio para «{}»", track.title))?;
                if let Ok(mut map) = SP_TO_YT_CACHE
                    .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                    .lock()
                {
                    map.insert(track.id.clone(), matched.id.clone());
                }
                matched.id
            };
            return match self.fetch_youtube_audio(&yt_id).await {
                Ok(src) => Ok(src),
                Err(yt_err) => {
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
            };
        }

        match track.source {
            TrackSource::Local => unreachable!(),
            TrackSource::SoundCloud => match self.fetch_soundcloud_audio(&track.id).await {
                Ok(src) => Ok(src),
                Err(sc_err) => {
                    // Automatic YouTube fallback if a SoundCloud track is geo-blocked or Go+ restricted
                    let query = format!("{} {}", track.artist, track.title);
                    if let Ok(yt_hits) = self.search_youtube(&query).await {
                        if let Some(first) = yt_hits.first() {
                            if let Ok(yt_src) = self.fetch_youtube_audio(&first.id).await {
                                return Ok(yt_src);
                            }
                        }
                    }
                    Err(sc_err)
                }
            },
            TrackSource::YouTube => match self.fetch_youtube_audio(&track.id).await {
                Ok(src) => Ok(src),
                Err(yt_err) => {
                    // Automatic SoundCloud fallback if YouTube restricts a track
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

    pub async fn fetch_soundcloud_audio(&self, track_id: &str) -> Result<crate::audio::AudioSource, String> {
        let num_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
        let safe_id: String = num_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if safe_id.is_empty() {
            return Err("ID de SoundCloud inválido".into());
        }

        // Check local SoundCloud disk cache first
        for ext in ["m4a", "mp3", "ogg"] {
            let cached = self.conn.sc_cache_dir.join(format!("{safe_id}.{ext}"));
            if cached.is_file() && cached.metadata().map(|m| m.len() > 2048).unwrap_or(false) {
                return Ok(crate::audio::AudioSource::File(cached));
            }
        }

        let cid = self
            .soundcloud_client_id()
            .await
            .ok_or_else(|| "No se pudo conectar con SoundCloud".to_string())?;
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36";
        let meta_url = format!(
            "https://api-v2.soundcloud.com/tracks/{safe_id}?client_id={}",
            urlencoding::encode(&cid)
        );
        let meta_resp = self
            .http
            .get(&meta_url)
            .header("User-Agent", ua)
            .send()
            .await
            .map_err(|e| format!("Error consultando pista de SoundCloud: {e}"))?;
        if !meta_resp.status().is_success() {
            return Err(format!("SoundCloud respondió HTTP {}", meta_resp.status().as_u16()));
        }
        let v: Value = meta_resp.json().await.map_err(|e| e.to_string())?;
        let track_auth = v
            .get("track_authorization")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let transcodings = v
            .pointer("/media/transcodings")
            .and_then(|x| x.as_array())
            .ok_or_else(|| "SoundCloud no ofreció flujos de audio".to_string())?;

        // Rank transcodings: prefer non-snipped progressive MP3, then HLS AAC/fMP4 (160k), then HLS MP3
        let mut candidates: Vec<(u8, String, String, String)> = Vec::new();
        for tc in transcodings {
            let proto = tc
                .pointer("/format/protocol")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let mime = tc
                .pointer("/format/mime_type")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let snipped = tc.get("snipped").and_then(|x| x.as_bool()).unwrap_or(false);
            // Reject 30-second Go+ preview snippets so fetch_audio automatically falls back to the full YouTube track!
            if snipped {
                continue;
            }
            let Some(u) = tc.get("url").and_then(|x| x.as_str()) else {
                continue;
            };
            let base_rank: u8 = if proto == "progressive" && mime.contains("mpeg") {
                0
            } else if proto == "hls" && mime.contains("mp4") {
                1
            } else if proto == "hls" && mime.contains("mpeg") {
                2
            } else {
                continue;
            };
            candidates.push((base_rank, proto, mime, u.to_string()));
        }
        candidates.sort_by_key(|c| c.0);

        for (_, proto, mime, tc_url) in candidates {
            let sep = if tc_url.contains('?') { '&' } else { '?' };
            let mut resolve_u = format!("{tc_url}{sep}client_id={}", urlencoding::encode(&cid));
            if !track_auth.is_empty() {
                resolve_u.push_str(&format!(
                    "&track_authorization={}",
                    urlencoding::encode(&track_auth)
                ));
            }
            let Ok(r_resp) = self.http.get(&resolve_u).header("User-Agent", ua).send().await else {
                continue;
            };
            if !r_resp.status().is_success() {
                continue;
            }
            let Ok(rv) = r_resp.json::<Value>().await else {
                continue;
            };
            let Some(stream_url) = rv.get("url").and_then(|x| x.as_str()) else {
                continue;
            };

            if proto == "progressive" {
                let Ok(b_resp) = self.http.get(stream_url).header("User-Agent", ua).send().await else {
                    continue;
                };
                if !b_resp.status().is_success() {
                    continue;
                }
                if let Ok(bytes) = b_resp.bytes().await {
                    if bytes.len() > 2048 {
                        let target = self.conn.sc_cache_dir.join(format!("{safe_id}.mp3"));
                        let tmp = self.conn.sc_cache_dir.join(format!("{safe_id}.mp3.part"));
                        if tokio::fs::write(&tmp, &bytes).await.is_ok()
                            && tokio::fs::rename(&tmp, &target).await.is_ok()
                        {
                            return Ok(crate::audio::AudioSource::File(target));
                        }
                    }
                }
            } else if proto == "hls" {
                let Ok(m_resp) = self.http.get(stream_url).header("User-Agent", ua).send().await else {
                    continue;
                };
                if !m_resp.status().is_success() {
                    continue;
                }
                let Ok(m3u8) = m_resp.text().await else {
                    continue;
                };

                // Extract optional `#EXT-X-MAP:URI="..."` init segment (required for fMP4 AAC!) + all media segments
                let mut part_urls: Vec<String> = Vec::new();
                for line in m3u8.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("#EXT-X-MAP:") {
                        if let Some(uri_pos) = rest.find("URI=\"") {
                            let after = &rest[uri_pos + 5..];
                            if let Some(end) = after.find('"') {
                                let init_u = &after[..end];
                                if init_u.starts_with("http") {
                                    part_urls.push(init_u.to_string());
                                }
                            }
                        }
                    } else if !trimmed.is_empty() && !trimmed.starts_with('#') && trimmed.starts_with("http") {
                        part_urls.push(trimmed.to_string());
                    }
                }
                if part_urls.is_empty() {
                    continue;
                }

                // Download all HLS segments in parallel (up to 6 concurrent connections) preserving exact order!
                let sem = Arc::new(tokio::sync::Semaphore::new(6));
                let mut set = tokio::task::JoinSet::new();
                for (idx, seg_url) in part_urls.into_iter().enumerate() {
                    let permit_sem = sem.clone();
                    let http = self.http.clone();
                    set.spawn(async move {
                        let _permit = permit_sem.acquire_owned().await.ok();
                        let r = http.get(&seg_url).header("User-Agent", ua).send().await.ok()?;
                        if !r.status().is_success() {
                            return None;
                        }
                        let b = r.bytes().await.ok()?;
                        Some((idx, b))
                    });
                }
                let mut parts: Vec<(usize, Bytes)> = Vec::new();
                while let Some(res) = set.join_next().await {
                    if let Ok(Some(pair)) = res {
                        parts.push(pair);
                    }
                }
                parts.sort_by_key(|(idx, _)| *idx);
                let mut combined = Vec::new();
                for (_, b) in parts {
                    combined.extend_from_slice(&b);
                }

                if combined.len() > 4096 {
                    let ext = if mime.contains("mp4") { "m4a" } else { "mp3" };
                    let target = self.conn.sc_cache_dir.join(format!("{safe_id}.{ext}"));
                    let tmp = self.conn.sc_cache_dir.join(format!("{safe_id}.{ext}.part"));
                    if tokio::fs::write(&tmp, &combined).await.is_ok()
                        && tokio::fs::rename(&tmp, &target).await.is_ok()
                    {
                        return Ok(crate::audio::AudioSource::File(target));
                    }
                }
            }
        }

        Err("No se pudo obtener el audio desde SoundCloud".into())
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

        // Check local disk cache first (only accept webm/opus if ffmpeg is available so Symphonia never fails silently)
        let has_ffmpeg = self.conn.find_tool("ffmpeg.exe").is_some();
        let exts: &[&str] = if has_ffmpeg {
            &["m4a", "mp3", "ogg", "opus", "webm"]
        } else {
            &["m4a", "mp3", "ogg"]
        };
        for ext in exts {
            let cached = self.conn.yt_cache_dir.join(format!("{safe_id}.{ext}"));
            if cached.is_file() && cached.metadata().map(|m| m.len() > 4096).unwrap_or(false) {
                return Ok(crate::audio::AudioSource::File(cached));
            }
        }

        // 1. Direct Pure-Rust Innertube resolution (ANDROID_VR, then VISIONOS) with visitorData
        if let Ok(path) = self.fetch_youtube_innertube(&safe_id).await {
            return Ok(crate::audio::AudioSource::File(path));
        }

        // 2. Fallback to optional yt-dlp if installed
        let Some(yt_dlp) = self.conn.find_tool("yt-dlp.exe") else {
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

    fn cached_youtube_visitor_data(&self) -> Option<String> {
        let lock = YT_VISITOR_CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = lock.lock() {
            if let Some((ref v, at)) = *guard {
                if at.elapsed() < Duration::from_secs(5 * 3600) {
                    return Some(v.clone());
                }
            }
        }
        None
    }

    async fn fetch_youtube_visitor_data(&self) -> Option<String> {
        if let Some(v) = self.cached_youtube_visitor_data() {
            return Some(v);
        }
        let resp = self
            .http
            .get("https://www.youtube.com/sw.js_data")
            .timeout(Duration::from_secs(4))
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let text = resp.text().await.ok()?;
        let found = extract_visitor_token(&text)?;
        let lock = YT_VISITOR_CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((found.clone(), Instant::now()));
        }
        Some(found)
    }

    async fn fetch_youtube_player_visitor_id(&self, force_refresh: bool) -> Option<String> {
        static PLAYER_VISITOR_CACHE: OnceLock<Mutex<Option<(String, Instant)>>> = OnceLock::new();
        let lock = PLAYER_VISITOR_CACHE.get_or_init(|| Mutex::new(None));
        if !force_refresh {
            if let Ok(guard) = lock.lock() {
                if let Some((ref v, at)) = *guard {
                    if at.elapsed() < Duration::from_secs(4 * 3600) {
                        return Some(v.clone());
                    }
                }
            }
        }
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250219.01.00",
                    "hl": "en"
                }
            }
        });
        let resp = self
            .http
            .post("https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
            .timeout(Duration::from_secs(5))
            .header(
                "User-Agent",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
            )
            .json(&body)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let v: Value = resp.json().await.ok()?;
        let found = v
            .pointer("/responseContext/visitorData")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())?
            .to_string();
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((found.clone(), Instant::now()));
        }
        Some(found)
    }

    async fn fetch_youtube_innertube(&self, video_id: &str) -> Result<PathBuf, String> {
        let has_ffmpeg = self.conn.find_tool("ffmpeg.exe").is_some();
        let vision_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
        let vr_ua = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

        struct YtAttempt<'a> {
            name: &'a str,
            id: &'a str,
            version: &'a str,
            ua: &'a str,
            html5_pref: bool,
            visitor: Option<String>,
            extra: Value,
        }

        let vis1 = self.fetch_youtube_player_visitor_id(false).await;
        let mut attempts = vec![
            YtAttempt {
                name: "VISIONOS",
                id: "101",
                version: "1.02",
                ua: vision_ua,
                html5_pref: true,
                visitor: vis1,
                extra: json!({
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "userAgent": vision_ua,
                    "timeZone": "UTC"
                }),
            },
            YtAttempt {
                name: "IOS",
                id: "5",
                version: "20.10.4",
                ua: ios_ua,
                html5_pref: false,
                visitor: None,
                extra: json!({
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2"
                }),
            },
            YtAttempt {
                name: "ANDROID_VR",
                id: "28",
                version: "1.65.10",
                ua: vr_ua,
                html5_pref: false,
                visitor: None,
                extra: json!({
                    "osName": "Android",
                    "osVersion": "12L",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32
                }),
            },
        ];

        // If the first VISIONOS attempt gets a 403/failed download, regenerate visitorData once and retry VISIONOS!
        let mut retried_vision = false;
        let mut idx = 0usize;
        while idx < attempts.len() {
            let c = &attempts[idx];
            idx += 1;

            let mut client_obj = c.extra.clone();
            if let Some(map) = client_obj.as_object_mut() {
                map.insert("clientName".into(), json!(c.name));
                map.insert("clientVersion".into(), json!(c.version));
                map.insert("hl".into(), json!("en"));
                map.insert("utcOffsetMinutes".into(), json!(0));
                if let Some(ref v) = c.visitor {
                    map.insert("visitorData".into(), json!(v));
                }
            }
            let mut body = json!({
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
                "context": {
                    "client": client_obj,
                    "user": { "lockedSafetyMode": false }
                }
            });
            if c.html5_pref {
                body["playbackContext"] = json!({
                    "contentPlaybackContext": { "html5Preference": "HTML5_PREF_WANTS" }
                });
            }

            let mut req = self
                .http
                .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
                .timeout(Duration::from_secs(7))
                .header("User-Agent", c.ua)
                .header("X-YouTube-Client-Name", c.id)
                .header("X-YouTube-Client-Version", c.version)
                .header("Origin", "https://www.youtube.com")
                .json(&body);
            if let Some(ref v) = c.visitor {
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

            // Prefer audio/mp4 (itag 140 mp4a.40.2 AAC-LC native symphonia decode)
            let mut candidates: Vec<(&str, &str, u64, Option<u64>)> = formats
                .iter()
                .filter_map(|f| {
                    let mime = f.get("mimeType")?.as_str()?;
                    if !mime.starts_with("audio/") {
                        return None;
                    }
                    if !mime.starts_with("audio/mp4") && !has_ffmpeg {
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

            for (stream_url, mime, _bitrate, clen) in candidates.into_iter().take(2) {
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

            if c.name == "VISIONOS" && !retried_vision {
                retried_vision = true;
                if let Some(fresh_vis) = self.fetch_youtube_player_visitor_id(true).await {
                    attempts.insert(
                        idx,
                        YtAttempt {
                            name: "VISIONOS",
                            id: "101",
                            version: "1.02",
                            ua: vision_ua,
                            html5_pref: true,
                            visitor: Some(fresh_vis),
                            extra: json!({
                                "osName": "visionOS",
                                "osVersion": "26.5.23O471",
                                "deviceMake": "Apple",
                                "deviceModel": "RealityDevice17,1",
                                "userAgent": vision_ua,
                                "timeZone": "UTC"
                            }),
                        },
                    );
                }
            }
        }

        Err("Innertube no pudo obtener un flujo reproducible".into())
    }

    async fn download_stream_ranged(&self, url: &str, ua: &str, content_len: Option<u64>) -> Result<Vec<u8>, String> {
        // Bounded 512 KB HTTP 206 parallel ranged download (up to 4 concurrent chunks)
        // Verified start-to-end against YouTube's googlevideo CDN!
        if let Some(total) = content_len {
            if total > 256 * 1024 && total < 64 * 1024 * 1024 {
                const CHUNK: u64 = 512 * 1024;
                let parts = (total + CHUNK - 1) / CHUNK;
                let sem = Arc::new(tokio::sync::Semaphore::new(4));
                let mut join_set = tokio::task::JoinSet::new();
                for idx in 0..parts {
                    let start = idx * CHUNK;
                    if start >= total {
                        break;
                    }
                    let end = ((idx + 1) * CHUNK - 1).min(total - 1);
                    let http = self.http.clone();
                    let u = url.to_string();
                    let user_agent = ua.to_string();
                    let permit_sem = sem.clone();
                    join_set.spawn(async move {
                        let _permit = permit_sem.acquire_owned().await.map_err(|e| format!("{e}"))?;
                        let resp = http
                            .get(&u)
                            .timeout(Duration::from_secs(12))
                            .header("User-Agent", &user_agent)
                            .header("Range", format!("bytes={start}-{end}"))
                            .send()
                            .await
                            .map_err(|e| format!("{e}"))?;
                        if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                            return Err(format!("HTTP {}", resp.status().as_u16()));
                        }
                        let data = resp.bytes().await.map_err(|e| format!("{e}"))?;
                        Ok::<(u64, Bytes), String>((idx, data))
                    });
                }
                let mut chunks: Vec<(u64, Bytes)> = Vec::with_capacity(parts as usize);
                let mut ranged_ok = true;
                while let Some(res) = join_set.join_next().await {
                    match res {
                        Ok(Ok(pair)) => chunks.push(pair),
                        _ => {
                            ranged_ok = false;
                            break;
                        }
                    }
                }
                if ranged_ok {
                    chunks.sort_by_key(|(idx, _)| *idx);
                    let mut out = Vec::with_capacity(total as usize);
                    for (_, data) in chunks {
                        out.extend_from_slice(&data);
                    }
                    if out.len() as u64 >= total / 2 {
                        return Ok(out);
                    }
                }
                return Err("Descarga por bloques falló (HTTP 403/incompleta)".into());
            }
        }
        let resp = self
            .http
            .get(url)
            .timeout(Duration::from_secs(15))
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

    // === COVERS (WITH INSTANT SSD DISK CACHE + NATIVE LOCAL ARTWORK!) ===
    pub async fn fetch_cover_bytes(&self, track: &TrackItem) -> Option<Vec<u8>> {
        if let Some(url) = track.cover_url.as_deref() {
            if url.starts_with("http://") || url.starts_with("https://") {
                // Lists only need a small picture, which downloads much faster than the big one.
                let small = sized_cover_url(url);
                if let Some(bytes) = self.fetch_url_bytes(&small).await {
                    return Some(bytes);
                }
                if small != url {
                    if let Some(bytes) = self.fetch_url_bytes(url).await {
                        return Some(bytes);
                    }
                }
            }
        }
        // Guaranteed fallback for YouTube tracks when lh3.googleusercontent.com fails or cover_url is missing
        if track.source == TrackSource::YouTube && !track.id.starts_with("sp:") {
            let bare = track.id.strip_prefix("yt:").unwrap_or(&track.id);
            if bare.len() == 11 {
                let fallback_u = format!("https://i.ytimg.com/vi/{bare}/hqdefault.jpg");
                if let Some(bytes) = self.fetch_url_bytes(&fallback_u).await {
                    return Some(bytes);
                }
            }
        }
        if track.source == TrackSource::Local {
            let c = self.conn.clone();
            let tid = track.id.clone();
            return tokio::task::spawn_blocking(move || c.local_track_cover(&tid))
                .await
                .ok()
                .flatten();
        }
        None
    }

    // === LYRICS (LOCAL .LRC SIDECAR + LRCLIB.NET) ===
    pub async fn fetch_lyrics(&self, track: &TrackItem) -> Result<Vec<LyricLine>, String> {
        // 1. Check local sidecar `.lrc` file if track is local
        if track.source == TrackSource::Local {
            if let Ok(audio_path) = self.conn.local_track_path(&track.id) {
                let lrc_path = audio_path.with_extension("lrc");
                if let Ok(raw) = tokio::fs::read_to_string(&lrc_path).await {
                    let parsed = parse_lrc(&raw);
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
        }

        // 2. Query LRCLIB exact match
        let clean_title = clean_lyrics_title(&track.title);
        let clean_artist = track
            .artist
            .split(&[',', '&'][..])
            .next()
            .unwrap_or(&track.artist)
            .trim();
        let mut get_url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            urlencoding::encode(&clean_title),
            urlencoding::encode(clean_artist)
        );
        if track.duration_ms >= 5_000 {
            get_url.push_str(&format!("&duration={}", track.duration_ms / 1000));
        }

        if let Ok(resp) = self.http.get(&get_url).send().await {
            if resp.status().is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    let lines = extract_lrclib_lines(&v);
                    if !lines.is_empty() {
                        return Ok(lines);
                    }
                }
            }
        }

        // 3. Fallback to LRCLIB search
        let q = format!("{clean_artist} {clean_title}").trim().to_string();
        let search_url = format!("https://lrclib.net/api/search?q={}", urlencoding::encode(&q));
        if let Ok(resp) = self.http.get(&search_url).send().await {
            if resp.status().is_success() {
                if let Ok(arr) = resp.json::<Vec<Value>>().await {
                    // Prefer entries with synced lyrics first
                    for item in &arr {
                        if item.get("syncedLyrics").and_then(|s| s.as_str()).is_some() {
                            let lines = extract_lrclib_lines(item);
                            if !lines.is_empty() {
                                return Ok(lines);
                            }
                        }
                    }
                    for item in &arr {
                        let lines = extract_lrclib_lines(item);
                        if !lines.is_empty() {
                            return Ok(lines);
                        }
                    }
                }
            }
        }

        Ok(Vec::new())
    }
}

fn clean_lyrics_title(raw: &str) -> String {
    let mut s = raw.to_string();
    for marker in ["(Official Video)", "(Official Music Video)", "(Official Audio)", "(Lyric Video)", "[Official Video]", "[MV]"] {
        if let Some(pos) = s.to_lowercase().find(&marker.to_lowercase()) {
            s.replace_range(pos..pos + marker.len(), "");
        }
    }
    s.trim().to_string()
}

fn extract_lrclib_lines(v: &Value) -> Vec<LyricLine> {
    if let Some(synced) = v.get("syncedLyrics").and_then(|s| s.as_str()) {
        let parsed = parse_lrc(synced);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(plain) = v.get("plainLyrics").and_then(|s| s.as_str()) {
        return plain
            .lines()
            .map(|l| LyricLine {
                time_ms: None,
                text: l.trim().to_string(),
            })
            .filter(|l| !l.text.is_empty())
            .collect();
    }
    Vec::new()
}

fn extract_sc_client_id(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\"", "client_id:'"] {
        if let Some(pos) = js.find(needle) {
            let rest = &js[pos + needle.len()..];
            let end_quote = needle.chars().last().unwrap_or('"');
            if let Some(end) = rest.find(end_quote) {
                let candidate = &rest[..end];
                if candidate.len() >= 20
                    && candidate.len() <= 48
                    && candidate.chars().all(|c| c.is_ascii_alphanumeric())
                {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    None
}

fn parse_sc_track_hit(item: &Value) -> Option<SoundCloudHit> {
    let id_num = item.get("id")?.as_u64()?;
    let title = item.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let user = item.get("user");
    let artist = user
        .and_then(|u| u.get("username").and_then(|x| x.as_str()))
        .unwrap_or("SoundCloud")
        .trim()
        .to_string();
    let duration_ms = item
        .get("full_duration")
        .or_else(|| item.get("duration"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let policy = item.get("policy").and_then(|x| x.as_str()).unwrap_or("");
    let preview = policy.eq_ignore_ascii_case("SNIP")
        || item.get("monetization_model").and_then(|x| x.as_str()) == Some("SUB_HIGH_TIER");
    let plays = item.get("playback_count").and_then(|x| x.as_u64());
    let verified = user
        .and_then(|u| u.get("verified").and_then(|x| x.as_bool()))
        .unwrap_or(false);
    let cover_url = item
        .get("artwork_url")
        .and_then(|x| x.as_str())
        .or_else(|| user.and_then(|u| u.get("avatar_url").and_then(|x| x.as_str())))
        .map(|u| u.replace("-large.", "-t500x500."));

    let mut tr = TrackItem {
        id: format!("sc:{id_num}"),
        title,
        artist,
        album: String::new(),
        duration_ms,
        source: TrackSource::SoundCloud,
        cover_url,
        raw_snapshot: Value::Null,
    };
    tr.raw_snapshot = tr.to_snapshot();
    Some(SoundCloudHit {
        track: tr,
        preview,
        plays,
        verified,
    })
}

fn parse_spotify_url(url: &str) -> Option<(&'static str, String)> {
    for (needle, kind) in [
        ("/playlist/", "playlist"),
        ("/album/", "album"),
        ("/track/", "track"),
    ] {
        if let Some(pos) = url.find(needle) {
            let rest = &url[pos + needle.len()..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if id.len() >= 16 {
                return Some((kind, id));
            }
        }
    }
    None
}

fn find_json_string_field(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(s) = map.get(key).and_then(|x| x.as_str()) {
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
            for val in map.values() {
                if let Some(found) = find_json_string_field(val, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for val in arr {
                if let Some(found) = find_json_string_field(val, key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_next_data_json(html: &str) -> Option<String> {
    let marker = "id=\"__NEXT_DATA__\"";
    let pos = html.find(marker)?;
    let after = &html[pos..];
    let gt = after.find('>')?;
    let json_start = &after[gt + 1..];
    let end = json_start.find("</script>")?;
    Some(json_start[..end].trim().to_string())
}

fn extract_youtube_video_id(url: &str) -> Option<String> {
    if let Some(v) = extract_query_param(url, "v") {
        let id: String = v
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.len() == 11 {
            return Some(id);
        }
    }
    if let Some(pos) = url.find("youtu.be/") {
        let rest = &url[pos + "youtu.be/".len()..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.len() == 11 {
            return Some(id);
        }
    }
    None
}

fn extract_html_meta_or_title(html: &str) -> Option<String> {
    for needle in ["property=\"og:title\" content=\"", "name=\"twitter:title\" content=\""] {
        if let Some(pos) = html.find(needle) {
            let rest = &html[pos + needle.len()..];
            if let Some(end) = rest.find('"') {
                let t = decode_html_entities(&rest[..end]);
                if !t.trim().is_empty() {
                    return Some(t);
                }
            }
        }
    }
    let lower = html.to_lowercase();
    if let Some(start) = lower.find("<title>") {
        let after = &html[start + 7..];
        if let Some(end) = after.to_lowercase().find("</title>") {
            let t = decode_html_entities(&after[..end]);
            if !t.trim().is_empty() {
                return Some(t);
            }
        }
    }
    None
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn parse_playlist_file_queries(content: &str, ext: &str) -> Vec<String> {
    let mut out = Vec::new();
    if ext == "json" {
        if let Ok(v) = serde_json::from_str::<Value>(content) {
            let arr = v
                .as_array()
                .or_else(|| v.get("tracks").and_then(|x| x.as_array()))
                .or_else(|| v.get("items").and_then(|x| x.as_array()));
            if let Some(items) = arr {
                for item in items {
                    let obj = item.get("track").unwrap_or(item);
                    let t = obj.get("title").or_else(|| obj.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                    let a = obj.get("artist").and_then(|x| x.as_str()).unwrap_or("");
                    let q = format!("{a} {t}").trim().to_string();
                    if !q.is_empty() {
                        out.push(q);
                    }
                }
            }
        }
        return out;
    }

    if ext == "csv" {
        let mut lines = content.lines();
        let header = lines.next().unwrap_or("").trim_start_matches('\u{feff}');
        let cols: Vec<String> = split_csv_line(header)
            .into_iter()
            .map(|c| c.trim().to_lowercase())
            .collect();
        // Prefer exact Exportify/Spotify columns ("Track Name", "Artist Name(s)") and never match "Track URI"
        let title_idx = cols
            .iter()
            .position(|c| c == "track name" || c == "title" || c == "song" || c == "song name")
            .or_else(|| {
                cols.iter().position(|c| {
                    (c.contains("track") || c.contains("title") || c.contains("name"))
                        && !c.contains("uri")
                        && !c.contains("id")
                        && !c.contains("url")
                        && !c.contains("artist")
                        && !c.contains("album")
                })
            })
            .unwrap_or(0);
        let artist_idx = cols
            .iter()
            .position(|c| c.contains("artist") && !c.contains("uri") && !c.contains("id"))
            .unwrap_or(1);
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let fields = split_csv_line(line);
            let t = fields.get(title_idx).map(|s| s.trim()).unwrap_or("");
            let a_raw = fields.get(artist_idx).map(|s| s.trim()).unwrap_or("");
            // Exportify separates multiple artists with ';' -> take first 2 cleanly
            let a = a_raw.replace(';', " ");
            let q = format!("{a} {t}").trim().to_string();
            if !q.is_empty() {
                out.push(q);
            }
        }
        return out;
    }

    // M3U / M3U8 / plain text lines
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("#EXTM3U") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("#EXTINF:") {
            if let Some((_, label)) = rest.split_once(',') {
                let clean = label.trim();
                if !clean.is_empty() {
                    out.push(clean.to_string());
                }
            }
        } else if !trimmed.starts_with('#') && out.is_empty() {
            let stem = std::path::Path::new(trimmed)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(trimmed);
            if !stem.trim().is_empty() {
                out.push(stem.trim().to_string());
            }
        }
    }
    out
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn parse_semver_tuple(s: &str) -> (u32, u32, u32) {
    let clean = s
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn is_newer_semver(candidate: &str, current: &str) -> bool {
    parse_semver_tuple(candidate) > parse_semver_tuple(current)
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

/// Asks Google's image server for the size the app actually draws.
pub fn sized_cover_url(url: &str) -> String {
    if url.contains("googleusercontent.com/") {
        if let Some((base, size)) = url.rsplit_once("=w") {
            if size.starts_with(|c: char| c.is_ascii_digit()) && size.contains("-h") {
                let px = crate::ui::covers::cover_quality_px().max(256);
                return format!("{base}=w{px}-h{px}-l90-rj");
            }
        }
    }
    url.to_string()
}

/// Podcast episodes show up among mixed results; this is a music search.
fn is_podcast(track: &TrackItem) -> bool {
    let who = track.artist.trim().to_lowercase();
    ["episodio", "episode", "podcast"]
        .iter()
        .any(|w| who == *w || who.starts_with(&format!("{w} •")))
}

/// The key for the next batch of a long song list, if there is one.
fn find_continuation(root: &Value) -> Option<String> {
    // Only look inside the song list: other parts of the page have keys of their own.
    let list = [
        "appendContinuationItemsAction",
        "musicPlaylistShelfContinuation",
        "musicShelfContinuation",
        "musicPlaylistShelfRenderer",
        "musicShelfRenderer",
    ]
    .iter()
    .find_map(|name| find_first_obj(root, name))?;
    find_first_obj(list, "continuationCommand")
        .and_then(|c| c.get("token"))
        .or_else(|| find_first_obj(list, "nextContinuationData").and_then(|c| c.get("continuation")))
        .and_then(|t| t.as_str())
        .map(String::from)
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

#[cfg(test)]
mod download_check_tests {
    use super::*;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn accepts_only_the_matching_hash() {
        assert!(sha256_matches(b"abc", ABC));
        assert!(sha256_matches(b"abc", &ABC.to_uppercase()));
        assert!(!sha256_matches(b"abd", ABC));
        assert!(!sha256_matches(b"abc", ""));
    }

    #[test]
    fn reads_the_exact_file_from_a_checksum_list() {
        let list = format!("{}  yt-dlp.exe.sig\n{ABC}  yt-dlp.exe\n", "0".repeat(64));
        assert_eq!(find_checksum(&list, "yt-dlp.exe"), Some(ABC));
        assert_eq!(find_checksum(&list, "missing.exe"), None);
    }
}

/// Vortex and Vortex Tempest ship in the same GitHub release. Tempest installers are named
/// `Vortex-Tempest-Instalador-X.Y.Z.exe` (without the word "setup", so that 1.2.9, which takes
/// the first asset containing it, never picks Tempest by mistake).
fn is_own_installer(name: &str, tempest: bool) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".exe") && n.contains("tempest") == tempest
}

#[cfg(test)]
mod edition_tests {
    use super::is_own_installer;

    #[test]
    fn each_edition_takes_only_its_installer() {
        let classic = "Vortex-Setup-1.3.0.exe";
        let tempest = "Vortex-Tempest-Instalador-1.3.0.exe";
        assert!(is_own_installer(classic, false) && !is_own_installer(tempest, false));
        assert!(is_own_installer(tempest, true) && !is_own_installer(classic, true));
        assert!(!tempest.to_ascii_lowercase().contains("setup"));
    }
}

#[cfg(test)]
mod reupload_tests {
    use super::*;

    fn track(source: TrackSource, title: &str, artist: &str) -> TrackItem {
        TrackItem {
            id: title.into(),
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            duration_ms: 1,
            source,
            cover_url: None,
            raw_snapshot: serde_json::Value::Null,
        }
    }

    #[test]
    fn long_lists_say_how_to_continue() {
        let first = serde_json::json!({"contents": {"musicPlaylistShelfRenderer": {"contents": [
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "abc"}}}}
        ]}}});
        let old = serde_json::json!({"continuationContents": {"musicPlaylistShelfContinuation": {
            "continuations": [{"nextContinuationData": {"continuation": "def"}}]
        }}});
        let last = serde_json::json!({"contents": {"musicPlaylistShelfRenderer": {"contents": []}}});
        assert_eq!(find_continuation(&first).as_deref(), Some("abc"));
        assert_eq!(find_continuation(&old).as_deref(), Some("def"));
        assert_eq!(find_continuation(&last), None);
    }

    #[test]
    fn copies_uploaded_by_others_go_last() {
        let mut songs = vec![
            track(TrackSource::SoundCloud, "Ado - Odo", "_yuuki_370_"),
            track(TrackSource::SoundCloud, "Ado - Show", "Ado Official"),
            track(TrackSource::YouTube, "Usseewa", "Ado"),
        ];
        demote_reuploads("ado", &mut songs);
        assert_eq!(songs[0].title, "Ado - Show");
        assert_eq!(songs[1].title, "Usseewa");
        assert_eq!(songs[2].artist, "_yuuki_370_");
    }
}
