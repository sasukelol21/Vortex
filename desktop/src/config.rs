use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::theme::{ThemeId, ThemeMode, VisualStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotchMode {
    Auto,
    Always,
    Off,
}

impl Default for NotchMode {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotchExpand {
    Hover,
    Click,
}

impl Default for NotchExpand {
    fn default() -> Self {
        Self::Hover
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotchPosition {
    Left,
    Center,
    Right,
}

impl Default for NotchPosition {
    fn default() -> Self {
        Self::Center
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsBackend {
    OpenGL,
    UltraLight,
    Vulkan,
    Dx12,
}

impl Default for GraphicsBackend {
    fn default() -> Self {
        Self::OpenGL
    }
}

impl GraphicsBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenGL => "OpenGL (GPU ligero)",
            Self::UltraLight => "Ultra-ligero (~45 MB)",
            Self::Vulkan => "Vulkan",
            Self::Dx12 => "DirectX 12",
        }
    }
}

fn default_aurora_fps() -> u8 {
    15
}

fn default_cover_quality_px() -> u16 {
    256
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeLayout {
    Classic,
    Bento,
    Editorial,
    Compact,
    Aura,
    Arcade,
}

impl Default for HomeLayout {
    fn default() -> Self {
        Self::Classic
    }
}

impl HomeLayout {
    pub const ALL: &'static [HomeLayout] = &[
        HomeLayout::Classic,
        HomeLayout::Bento,
        HomeLayout::Editorial,
        HomeLayout::Compact,
        HomeLayout::Aura,
        HomeLayout::Arcade,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HomeLayout::Classic => "Clásico",
            HomeLayout::Bento => "Bento",
            HomeLayout::Editorial => "Editorial",
            HomeLayout::Compact => "Compacto",
            HomeLayout::Aura => "Aura",
            HomeLayout::Arcade => "Arcade",
        }
    }

    #[allow(dead_code)]
    pub fn subtitle(self) -> &'static str {
        match self {
            HomeLayout::Classic => "Carrusel 3D + Mixes + Canciones (por defecto)",
            HomeLayout::Bento => "Mosaico moderno con destacado y accesos rápidos",
            HomeLayout::Editorial => "Portada hero centrada con ambiente inmersivo",
            HomeLayout::Compact => "Tarjetas rápidas y lista densa de pistas",
            HomeLayout::Aura => "3 paneles flotantes con vinilo circular, reloj y cola",
            HomeLayout::Arcade => "Deck lateral + selector curvo de canciones estilo ritmo",
        }
    }

    pub fn index(self) -> usize {
        match self {
            HomeLayout::Classic => 0,
            HomeLayout::Bento => 1,
            HomeLayout::Editorial => 2,
            HomeLayout::Compact => 3,
            HomeLayout::Aura => 4,
            HomeLayout::Arcade => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentSearchItem {
    /// "artist" | "track" | "query"
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomEqPreset {
    pub name: String,
    pub gains: [f32; 10],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempoProfile {
    pub rate: f32,
    pub pitch_semitones: f32,
    pub pitch_linked: bool,
    pub reverb_enabled: bool,
    pub reverb_level: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackMoment {
    pub id: String,
    pub position_ms: u64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_profile_color")]
    pub color_rgb: [u8; 3],
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub avatar_artist: Option<String>,
    #[serde(default = "default_theme_id")]
    pub theme: ThemeId,
    #[serde(default = "default_theme_mode")]
    pub mode: ThemeMode,
    #[serde(default)]
    pub home_layout: HomeLayout,
    #[serde(default)]
    pub visual_style: VisualStyle,
    #[serde(default)]
    pub custom_accent: Option<[u8; 3]>,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_eq_preset")]
    pub eq_preset: String,
    #[serde(default)]
    pub eq_bands: [f32; 10],
    #[serde(default = "default_one")]
    pub speed: f32,
}

fn default_profile_color() -> [u8; 3] {
    [0xA7, 0x7B, 0xFF]
}

fn default_theme_id() -> ThemeId {
    ThemeId::Violet
}

fn default_theme_mode() -> ThemeMode {
    ThemeMode::Dark
}

fn default_eq_preset() -> String {
    "Plano".to_string()
}

fn default_one() -> f32 {
    1.0
}

fn default_profile_id() -> String {
    String::new()
}

fn default_reverb_level() -> f32 {
    0.35
}

fn default_moving_preset() -> String {
    "8d".to_string()
}

fn default_moving_speed() -> String {
    "medium".to_string()
}

fn default_true() -> bool {
    true
}

fn default_lyrics_scale() -> f32 {
    1.0
}

fn default_spatial() -> String {
    "Desactivado".to_string()
}

fn default_quality() -> String {
    "Alta (AAC/Opus)".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemeId,
    pub mode: ThemeMode,
    pub volume: f32,
    pub speed: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands: [f32; 10],
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub aurora_enabled: bool,
    #[serde(default = "default_true")]
    pub aurora_bass_reactive: bool,
    #[serde(default = "default_true")]
    pub cover_tint_enabled: bool,
    #[serde(default)]
    pub crossfade_sec: u8,
    #[serde(default = "default_true")]
    pub normalize_volume: bool,
    #[serde(default = "default_spatial")]
    pub spatial_mode: String,
    #[serde(default = "default_quality")]
    pub audio_quality: String,
    #[serde(default = "default_lyrics_scale")]
    pub lyrics_scale: f32,
    #[serde(default = "default_true")]
    pub auto_lyrics: bool,
    #[serde(default)]
    pub launch_maximized: bool,
    #[serde(default = "default_true")]
    pub remember_last_view: bool,
    #[serde(default)]
    pub pause_stats: bool,
    #[serde(default)]
    pub offline_mode: bool,
    #[serde(default)]
    pub notch_mode: NotchMode,
    #[serde(default)]
    pub notch_expand: NotchExpand,
    #[serde(default)]
    pub notch_position: NotchPosition,
    #[serde(default)]
    pub notch_offset: u16,
    #[serde(default = "default_true")]
    pub notch_show_lyrics: bool,
    #[serde(default = "default_true")]
    pub notch_always_on_top: bool,
    #[serde(default)]
    pub recent_searches: Vec<RecentSearchItem>,
    #[serde(default)]
    pub track_notes: HashMap<String, String>,
    #[serde(default)]
    pub track_trims: HashMap<String, (u32, u32)>,
    #[serde(default)]
    pub disliked_ids: Vec<String>,
    // Full Nuvo Sound popover persistence
    #[serde(default = "default_true")]
    pub eq_auto_gain: bool,
    #[serde(default)]
    pub eq_custom_presets: Vec<CustomEqPreset>,
    #[serde(default)]
    pub eq_by_track: HashMap<String, [f32; 10]>,
    #[serde(default)]
    pub eq_by_artist: HashMap<String, [f32; 10]>,
    #[serde(default)]
    pub pitch_semitones: f32,
    #[serde(default = "default_true")]
    pub pitch_linked: bool,
    #[serde(default = "default_true")]
    pub keep_speed_across_tracks: bool,
    #[serde(default)]
    pub reverb_enabled: bool,
    #[serde(default = "default_reverb_level")]
    pub reverb_level: f32,
    #[serde(default)]
    pub tempo_by_track: HashMap<String, TempoProfile>,
    #[serde(default)]
    pub tempo_by_artist: HashMap<String, TempoProfile>,
    #[serde(default)]
    pub moving_enabled: bool,
    #[serde(default = "default_moving_preset")]
    pub moving_preset: String,
    #[serde(default = "default_moving_speed")]
    pub moving_speed: String,
    #[serde(default)]
    pub track_moments: HashMap<String, Vec<TrackMoment>>,
    #[serde(default)]
    pub home_layout: HomeLayout,
    #[serde(default)]
    pub visual_style: VisualStyle,
    #[serde(default)]
    pub custom_accent: Option<[u8; 3]>,
    #[serde(default = "default_aurora_fps")]
    pub aurora_fps: u8,
    #[serde(default = "default_cover_quality_px")]
    pub cover_quality_px: u16,
    #[serde(default)]
    pub graphics_backend: GraphicsBackend,
    #[serde(default)]
    pub profiles: Vec<UserProfile>,
    #[serde(default = "default_profile_id")]
    pub active_profile_id: String,
    #[serde(default = "default_true")]
    pub ask_profile_on_launch: bool,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub last_notified_update: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::Violet,
            mode: ThemeMode::Dark,
            volume: 0.85,
            speed: 1.0,
            shuffle: false,
            repeat: RepeatMode::Off,
            eq_enabled: false,
            eq_preset: "Plano".to_string(),
            eq_bands: [0.0; 10],
            reduced_motion: false,
            aurora_enabled: true,
            aurora_bass_reactive: true,
            cover_tint_enabled: true,
            crossfade_sec: 0,
            normalize_volume: true,
            spatial_mode: default_spatial(),
            audio_quality: default_quality(),
            lyrics_scale: 1.0,
            auto_lyrics: true,
            launch_maximized: false,
            remember_last_view: true,
            pause_stats: false,
            offline_mode: false,
            notch_mode: NotchMode::Auto,
            notch_expand: NotchExpand::Hover,
            notch_position: NotchPosition::Center,
            notch_offset: 0,
            notch_show_lyrics: true,
            notch_always_on_top: true,
            recent_searches: Vec::new(),
            track_notes: HashMap::new(),
            track_trims: HashMap::new(),
            disliked_ids: Vec::new(),
            eq_auto_gain: true,
            eq_custom_presets: Vec::new(),
            eq_by_track: HashMap::new(),
            eq_by_artist: HashMap::new(),
            pitch_semitones: 0.0,
            pitch_linked: true,
            keep_speed_across_tracks: true,
            reverb_enabled: false,
            reverb_level: 0.35,
            tempo_by_track: HashMap::new(),
            tempo_by_artist: HashMap::new(),
            moving_enabled: false,
            moving_preset: default_moving_preset(),
            moving_speed: default_moving_speed(),
            track_moments: HashMap::new(),
            home_layout: HomeLayout::Classic,
            visual_style: VisualStyle::Classic,
            custom_accent: None,
            aurora_fps: default_aurora_fps(),
            cover_quality_px: default_cover_quality_px(),
            graphics_backend: GraphicsBackend::OpenGL,
            profiles: Vec::new(),
            active_profile_id: String::new(),
            ask_profile_on_launch: true,
            language: Language::Es,
            last_notified_update: None,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("Vortex").join("config.json")
    }

    pub fn ensure_default_profile(&mut self) {
        if self.profiles.is_empty() {
            self.active_profile_id.clear();
        } else if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
    }

    pub fn snapshot_active_profile(&mut self) {
        self.ensure_default_profile();
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == self.active_profile_id) {
            p.theme = self.theme;
            p.mode = self.mode;
            p.home_layout = self.home_layout;
            p.custom_accent = self.custom_accent;
            p.eq_enabled = self.eq_enabled;
            p.eq_preset = self.eq_preset.clone();
            p.eq_bands = self.eq_bands;
            p.speed = self.speed;
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let mut cfg: Self = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        cfg.ensure_default_profile();
        cfg
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            // Write then rename, so a crash mid-write can't leave a truncated file.
            let tmp = path.with_extension("tmp");
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }
}
