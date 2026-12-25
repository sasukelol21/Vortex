use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;

use rand::RngCore;
use tokio::process::{Child, ChildStdin, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone)]
pub struct CoreConnection {
    pub pipe_name: String,
    pub token: String,
    pub tools_dir: PathBuf,
    pub yt_cache_dir: PathBuf,
}

pub struct CoreHost {
    pub conn: CoreConnection,
    _child: Child,
    _stdin: Option<ChildStdin>,
}

impl CoreHost {
    pub fn spawn() -> Result<Self, String> {
        let exe = find_core_binary()?;
        let mut rng = rand::thread_rng();
        let mut tok_bytes = [0u8; 32];
        rng.fill_bytes(&mut tok_bytes);
        let token: String = tok_bytes.iter().map(|b| format!("{b:02x}")).collect();

        let mut pipe_bytes = [0u8; 12];
        rng.fill_bytes(&mut pipe_bytes);
        let pipe_hex: String = pipe_bytes.iter().map(|b| format!("{b:02x}")).collect();
        let pipe_name = format!(r"\\.\pipe\vortex-{pipe_hex}");

        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Vortex");
        let data_home = base_dir.join("data");
        let cache_home = base_dir.join("cache");
        let state_home = base_dir.join("state");
        let yt_cache_dir = cache_home.join("yt_audio");
        let _ = std::fs::create_dir_all(&data_home);
        let _ = std::fs::create_dir_all(&cache_home);
        let _ = std::fs::create_dir_all(&state_home);
        let _ = std::fs::create_dir_all(&yt_cache_dir);

        let tools_dir = data_home.join("nuvo").join("tools");
        let nuvo_data_dir = data_home.join("nuvo");
        let _ = std::fs::create_dir_all(&nuvo_data_dir);

        // One-time read-only seed of an existing plain Nuvo library if Vortex has none yet
        // (or only an untouched empty 4 KB skeleton DB), so the user's songs, covers, mixes
        // and history appear immediately without touching Nuvo's original files.
        let vortex_db = nuvo_data_dir.join("library.db");
        let vortex_is_empty = !vortex_db.exists()
            || std::fs::metadata(&vortex_db).map(|m| m.len() <= 8192).unwrap_or(false);
        if vortex_is_empty {
            if let Some(local) = dirs::data_local_dir() {
                let nuvo_root = local.join("nuvo");
                let existing_db = nuvo_root.join("library.db");
                let existing_has_data = std::fs::metadata(&existing_db)
                    .map(|m| m.len() > 16_384)
                    .unwrap_or(false);
                if existing_db.is_file() && existing_has_data {
                    let _ = std::fs::remove_file(nuvo_data_dir.join("library.db-wal"));
                    let _ = std::fs::remove_file(nuvo_data_dir.join("library.db-shm"));
                    let _ = std::fs::copy(&existing_db, &vortex_db);
                    for suffix in ["library.db-wal", "library.db-shm"] {
                        let src = nuvo_root.join(suffix);
                        if src.is_file() {
                            let _ = std::fs::copy(&src, nuvo_data_dir.join(suffix));
                        }
                    }
                    // Also seed cached cover art and audio into Vortex's cache dir if empty
                    for sub in ["covers", "audio"] {
                        let src_dir = nuvo_root.join(sub);
                        let dst_dir = cache_home.join("nuvo").join(sub);
                        if src_dir.is_dir() {
                            let _ = std::fs::create_dir_all(&dst_dir);
                            if let Ok(entries) = std::fs::read_dir(&src_dir) {
                                for entry in entries.flatten() {
                                    let dst = dst_dir.join(entry.file_name());
                                    if !dst.exists() && entry.path().is_file() {
                                        let _ = std::fs::copy(entry.path(), dst);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else if let Some(local) = dirs::data_local_dir() {
            // If DB was already seeded earlier without audio cache, seed cached audio once
            let src_audio = local.join("nuvo").join("audio");
            let dst_audio = cache_home.join("nuvo").join("audio");
            if src_audio.is_dir() {
                let dst_empty = std::fs::read_dir(&dst_audio)
                    .map(|mut d| d.next().is_none())
                    .unwrap_or(true);
                if dst_empty {
                    let _ = std::fs::create_dir_all(&dst_audio);
                    if let Ok(entries) = std::fs::read_dir(&src_audio) {
                        for entry in entries.flatten() {
                            let dst = dst_audio.join(entry.file_name());
                            if !dst.exists() && entry.path().is_file() {
                                let _ = std::fs::copy(entry.path(), dst);
                            }
                        }
                    }
                }
            }
        }

        let mut cmd = Command::new(&exe);
        cmd.env("NUVO_CORE_TOKEN", &token)
            .env("NUVO_CORE_SOCKET", &pipe_name)
            .env("NUVO_CORE_EDITION", "plain")
            .env("NUVO_CORE_EXIT_ON_STDIN_EOF", "1")
            .env("NUVO_CORE_KEYRING_SERVICE", "vortex-core")
            .env("XDG_DATA_HOME", &data_home)
            .env("XDG_CACHE_HOME", &cache_home)
            .env("XDG_STATE_HOME", &state_home)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("No se pudo iniciar el motor de fondo ({}): {e}", exe.display()))?;
        let stdin = child.stdin.take();

        Ok(Self {
            conn: CoreConnection {
                pipe_name,
                token,
                tools_dir,
                yt_cache_dir,
            },
            _child: child,
            _stdin: stdin,
        })
    }

    pub fn shared_conn(&self) -> Arc<CoreConnection> {
        Arc::new(self.conn.clone())
    }
}

impl Drop for CoreHost {
    fn drop(&mut self) {
        self._stdin.take();
        let _ = self._child.start_kill();
    }
}

fn find_core_binary() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("nuvo-core.exe"));
            candidates.push(dir.join("bin").join("nuvo-core.exe"));
            candidates.push(dir.join("resources").join("bin").join("nuvo-core.exe"));
            if let Some(parent) = dir.parent() {
                if let Some(grand) = parent.parent() {
                    candidates.push(grand.join("assets").join("bin").join("nuvo-core.exe"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join("bin").join("nuvo-core.exe"));
        candidates.push(cwd.join("bin").join("nuvo-core.exe"));
        candidates.push(cwd.join("nuvo-core.exe"));
    }
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(
            local
                .join("Programs")
                .join("Nuvo")
                .join("resources")
                .join("bin")
                .join("nuvo-core.exe"),
        );
    }

    for c in &candidates {
        if c.is_file() {
            return Ok(c.clone());
        }
    }
    Err(format!(
        "No se encontró nuvo-core.exe en ninguna ruta conocida ({} rutas comprobadas)",
        candidates.len()
    ))
}

pub fn find_yt_dlp(conn: &CoreConnection) -> Option<PathBuf> {
    find_tool(Some(conn), "yt-dlp.exe")
}

pub fn find_ffmpeg(conn: Option<&CoreConnection>) -> Option<PathBuf> {
    find_tool(conn, "ffmpeg.exe")
}

fn find_tool(conn: Option<&CoreConnection>, name: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(c) = conn {
        candidates.push(c.tools_dir.join(name));
    }
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(local.join("Vortex").join("data").join("nuvo").join("tools").join(name));
        candidates.push(local.join("Nuvo").join("tools").join(name));
        candidates.push(local.join("nuvo").join("tools").join(name));
        candidates.push(local.join("Vortex").join("tools").join(name));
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
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}
