use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use iced::keyboard;
use iced::widget::{column, container, image, row, scrollable, stack, text, text_input};
use iced::{window, Background, Border, Color, Element, Length, Subscription, Task};
use rand::Rng;

use crate::api::{
    AlbumPageData, ArtistPageData, CoreClient, CoreStatusInfo, DailyMix, LocalRootInfo, LyricLine,
    PlaylistEntry, PlaylistSummary, SearchBundle, SearchEntity, StatsSummary, TrackItem,
    UpdateInfo,
};
use crate::audio::{
    linked_pitch_for_rate, moving_preset_from_str, moving_speed_from_str, AudioEngine,
    AudioSource, EQ_PRESETS, TEMPO_PRESETS,
};
use crate::config::{
    AppConfig, CustomEqPreset, GraphicsBackend, HomeLayout, NotchExpand, NotchMode, NotchPosition,
    RecentSearchItem, RepeatMode, TempoProfile, TrackMoment, UserProfile,
};
use crate::vortex_core::VortexCore;
use crate::i18n::{self, Language};
use crate::smtc::{SmtcAction, SmtcController, SmtcMetadata};
use crate::theme::{ThemeId, ThemeMode, VisualStyle};
use crate::ui::backdrop::BackdropCanvas;
use crate::ui::covers::{self, ProcessedCover};
use crate::ui::motion::{self, AnimatedPop};
use crate::ui::smooth_scroll::SmoothWheelCatcher;
use crate::ui::transition::{ScreenTransition, TransitionDir};
use crate::ui::{context_menu, notch, profiles, settings, shader_bg, sound_popover, views};

pub static SEARCH_INPUT_ID: LazyLock<text_input::Id> = LazyLock::new(text_input::Id::unique);
pub static MAIN_SCROLL_ID: LazyLock<scrollable::Id> = LazyLock::new(scrollable::Id::unique);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    Library,
    PlaylistDetail,
    MixDetail,
    AlbumDetail,
    Artist,
    Stats,
    Lyrics,
    Equalizer,
    Themes,
    #[allow(dead_code)]
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotchPage {
    Now,
    Lyrics,
    UpNext,
}

#[derive(Debug, Clone, Default)]
pub struct MixPageData {
    pub num: usize,
    pub title: String,
    pub subtitle: String,
    pub tracks: Vec<TrackItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackMenuSub {
    Main,
    Playlists,
    Note,
    Trim,
}

#[derive(Debug, Clone)]
pub struct TrackMenuState {
    pub track: TrackItem,
    pub playlist_ctx: Option<(String, String)>,
    pub pos: iced::Point,
    pub sub: TrackMenuSub,
}

/// Right-click menu of a playlist card ("liked" stands for the liked songs).
#[derive(Debug, Clone)]
pub struct PlaylistMenuState {
    pub id: String,
    pub title: String,
    pub tracks: Vec<TrackItem>,
    pub loading: bool,
    pub confirm_delete: bool,
    pub pos: iced::Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistAction {
    Open,
    Play,
    Shuffle,
    Enqueue,
    Download,
    RemoveDownload,
    AskDelete,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    All,
    Local,
    Albums,
    Liked,
    Folders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteFilter {
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundTab {
    Eq,
    Speed,
    Space,
    Sleep,
    Moments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepTarget {
    Minutes(u32),
    EndOfTrack,
    EndOfQueue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Language,
    Startup,
    Updates,
    Playback,
    BetweenSongs,
    Sound,
    Spatial,
    Lyrics,
    Theme,
    Fonts,
    Background,
    Player,
    Motion,
    Notch,
    Shortcuts,
    Youtube,
    Privacy,
    Storage,
    Network,
    System,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportTab {
    Link,
    SoundCloudLikes,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSource {
    All,
    YouTube,
    SoundCloud,
    Local,
}

#[derive(Debug, Clone)]
pub enum NavEntry {
    Screen(Screen),
    Artist {
        id: Option<String>,
        name: String,
        cover_url: Option<String>,
    },
    Playlist(String),
    Album {
        id: String,
        title: String,
        cover_url: Option<String>,
    },
    Mix(MixPageData),
}

impl NavEntry {
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Screen(a), Self::Screen(b)) => a == b,
            (Self::Artist { id: a1, name: n1, .. }, Self::Artist { id: a2, name: n2, .. }) => {
                a1 == a2 && n1.eq_ignore_ascii_case(n2)
            }
            (Self::Playlist(a), Self::Playlist(b)) => a == b,
            (Self::Album { id: a, .. }, Self::Album { id: b, .. }) => a == b,
            (Self::Mix(a), Self::Mix(b)) => a.num == b.num && a.title == b.title,
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    CoreReady(Result<(), String>),
    StatusLoaded(CoreStatusInfo),
    InitialDataLoaded {
        local: Vec<TrackItem>,
        roots: Vec<LocalRootInfo>,
        liked: Vec<TrackItem>,
        playlists: Vec<PlaylistSummary>,
        history: Vec<TrackItem>,
        mixes: Vec<DailyMix>,
        stats: StatsSummary,
    },
    RefreshHome,
    Navigate(Screen),
    SetTempestLayout(crate::ui::tempest::Layout),
    SetTempestTone(crate::ui::tempest::Tone),
    SetTempestLook(crate::ui::tempest::Look),
    PreviewTempestLook(crate::ui::tempest::Look),
    SaveTempestLook,
    PickWallpaper,
    WallpaperChosen(Option<Result<u32, String>>),
    RemoveWallpaper,
    NextWallpaper,
    ShowWallpaper(u32),
    RemoveWallpaperAt(u32),
    SkipTempestIntro,
    NavBack,
    NavForward,
    SmoothWheel(f32),
    MainScrolled(scrollable::Viewport),
    FocusSearch,
    ClosePalette,
    OpenSettings(SettingsTab),
    CloseSettings,
    SelectSettingsTab(SettingsTab),
    SettingsSearchChanged(String),
    OpenImportModal,
    CloseImportModal,
    OpenCreatePlaylistModal,
    CloseCreatePlaylistModal,
    SetImportTab(ImportTab),
    ImportUrlChanged(String),
    SubmitImportUrl,
    ImportUrlFinished(Result<(String, String, usize, usize), String>),
    ToggleReducedMotion,
    ToggleAurora,
    ToggleAuroraBassReactive,
    ToggleFullscreenLyrics,
    ToggleCoverTint,
    SetCrossfade(u8),
    ToggleNormalize,
    SetSpatialMode(String, [f32; 10]),
    SetAudioQuality(String),
    SetLyricsScale(f32),
    ToggleAutoLyrics,
    ToggleLaunchMaximized,
    ToggleRememberLastView,
    TogglePauseStats,
    ToggleOfflineMode,
    ClearAudioCache,
    SetPaletteFilter(PaletteFilter),
    CyclePaletteFilter,
    OpenFullSearch,
    SubmitTopBarQuery,
    SetLibraryTab(LibraryTab),
    LibraryFilterChanged(String),
    SearchQueryChanged(String),
    SetSearchSource(SearchSource),
    SubmitSearch,
    SearchCompleted(u64, Result<SearchBundle, String>),
    OpenArtist(Option<String>, String, Option<String>),
    OpenPlaylist(String),
    PlaylistFilterChanged(String),
    EnqueueTracks(Vec<TrackItem>),
    PlayShuffled(Vec<TrackItem>),
    ArtistLoaded(ArtistPageData),
    EntityCoverLoaded(String, Option<ProcessedCover>),
    PlayArtistTop(String),
    LinkInputChanged(String),
    SubmitLink,
    LinkResolved(Result<Vec<TrackItem>, String>),
    CarouselStep(f32),
    CarouselDrag(f32),
    CarouselDragEnd(f32),
    CarouselSelect(usize),
    PickLocalFolder,
    #[allow(dead_code)]
    PickLocalFiles,
    PickImportPlaylistFile,
    LocalPathsPicked(Vec<String>),
    ImportFilePicked(Option<String>),
    RemoveLocalRoot(i64),
    #[allow(dead_code)]
    RescanLocal,
    ActionMessage(Result<String, String>),
    NewPlaylistNameChanged(String),
    CreatePlaylist,
    SelectPlaylist(String),
    PlaylistItemsLoaded(String, Result<Vec<PlaylistEntry>, String>),
    DeletePlaylist(String),
    AddTrackToPlaylist(String, TrackItem),
    RemovePlaylistItem(String, String),
    PlayFromList(Vec<TrackItem>, usize),
    PlaySearchIndex(usize),
    PlayPlaylistIndex(usize),
    PlayPlaylistById(String),
    PlayPlaylistLoaded(Vec<TrackItem>),
    PlayQueueIndex(usize),
    EnqueueTrack(TrackItem),
    ClearQueue,
    ToggleQueue,
    AudioLoaded(String, Result<AudioSource, String>),
    CoverLoaded(String, Option<ProcessedCover>),
    BatchCoverLoaded(String, ProcessedCover),
    LyricsLoaded(String, Result<Vec<LyricLine>, String>),
    ReloadLyrics,
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    Seek(f32),
    SetVolume(f32),
    StepVolume(f32),
    ToggleMute,
    VolumeHoverEnter,
    VolumeHoverExit,
    SetAuroraFps(u8),
    SetCoverQuality(u16),
    SetGraphicsBackend(GraphicsBackend),
    SetSpeed(f32),
    ToggleShuffle,
    CycleRepeat,
    ToggleLike(TrackItem),
    ToggleEq,
    SetEqBand(usize, f32),
    ApplyEqPreset(String, [f32; 10]),
    // Full Nuvo floating Sound popover controls
    ToggleSoundPopover,
    CloseSoundPopover,
    SelectSoundTab(SoundTab),
    ToggleEqAutoGain,
    ToggleEqBypass,
    SelectEqPreset(String),
    StartNamingEqPreset,
    CancelNamingEqPreset,
    EqPresetDraftChanged(String),
    SaveCustomEqPreset,
    DeleteCustomEqPreset(String),
    ToggleRememberEqTrack,
    ToggleRememberEqArtist,
    ApplyTempoPreset(String),
    SetPitchSemitones(f32),
    TogglePitchLinked,
    ToggleKeepSpeedAcrossTracks,
    ToggleReverb,
    SetReverbLevel(f32),
    ToggleRememberTempoTrack,
    ToggleRememberTempoArtist,
    ToggleMovingSound,
    SetMovingPreset(String),
    SetMovingSpeed(String),
    ArmSleepTimer(SleepTarget),
    CancelSleepTimer,
    SleepCustomInputChanged(String),
    SubmitCustomSleepTimer,
    AddMoment,
    JumpToMoment(u64),
    RemoveMoment(String),
    SetTheme(ThemeId),
    SetThemeMode(ThemeMode),
    SetVisualStyle(VisualStyle),
    DownloadStylesPack,
    StylesPackDownloaded(Result<(), String>),
    UninstallStylesPack,
    OpenExternalUrl(String),
    SetHomeLayout(HomeLayout),
    SetCustomAccent(Option<[u8; 3]>),
    DownloadTool(String),
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    WindowClosed(window::Id),
    WindowFocused(window::Id, bool),
    WindowResized(window::Id, f32, f32),
    CursorMoved(iced::Point),
    Noop,
    OpenMix(usize, String, String, Vec<TrackItem>),
    OpenTrackMenu {
        track: TrackItem,
        playlist_ctx: Option<(String, String)>,
    },
    CloseTrackMenu,
    ContextMenuSub(TrackMenuSub),
    PlayTrackNext(TrackItem),
    EnqueueTrackAndClose(TrackItem),
    StartTrackRadio(TrackItem),
    TrackRadioLoaded(String, Vec<TrackItem>),
    AddTrackToPlaylistFromMenu(String, TrackItem),
    ShareTrack(TrackItem),
    OpenArtistFromMenu(String, Option<String>),
    NavigateFromMenu(Screen),
    OpenTrackLyrics(TrackItem),
    ChooseTrackSource(TrackItem),
    SaveTrackToFile(TrackItem),
    ToggleLikeTrackFromMenu(TrackItem),
    ToggleDislikeTrack(TrackItem),
    RemovePlaylistItemFromMenu(String, String),
    TrackNoteDraftChanged(String),
    SaveTrackNote,
    TrimStartChanged(String),
    TrimEndChanged(String),
    SaveTrackTrim,
    PlaylistPickerFilterChanged(String),
    NotchHover(bool),
    NotchToggleExpand,
    NotchSetPage(NotchPage),
    NotchFocusMain,
    SetNotchMode(NotchMode),
    SetNotchExpand(NotchExpand),
    SetNotchPosition(NotchPosition),
    SetNotchOffset(u16),
    ToggleNotchLyrics,
    ToggleNotchOnTop,
    ToggleArtistShowAll,
    ArtistBannerLoaded(String, Option<covers::ProcessedArtistBackdrop>),
    ArtistMoreSongsLoaded(String, Vec<TrackItem>),
    StatsRefreshed(StatsSummary),
    CircleCoverLoaded(String, Option<ProcessedCover>),
    OpenAlbum(String, String, Option<String>),
    AlbumLoaded(Result<AlbumPageData, String>),
    RefreshMoreLike,
    MoreLikeLoaded(String, Option<String>, Vec<TrackItem>),
    PlayLibraryShuffle,
    ClickRecentSearch(RecentSearchItem),
    ShortcutSpace,
    ShortcutLyrics,
    ShortcutSlash,
    SelectProfile(String),
    OpenProfileGate,
    ToggleProfileManage,
    StartCreateProfile,
    StartEditProfile(String),
    CancelCreateProfile,
    ProfileNameDraftChanged(String),
    ProfileColorDraftChanged([u8; 3]),
    ProfileArtistQueryChanged(String),
    SearchProfileArtist,
    ProfileArtistHitsLoaded(Vec<SearchEntity>),
    PickProfileArtistAvatar(String, String),
    ClearProfileArtistAvatar,
    ProfileAvatarLoaded(String, Option<covers::ProcessedProfileAvatar>),
    SubmitCreateProfile,
    DeleteProfile(String),
    ToggleAskProfileOnLaunch,
    SetLanguage(Language),
    CheckForUpdate(bool),
    UpdateCheckFinished(bool, Result<Option<UpdateInfo>, String>),
    InstallUpdate,
    UpdateInstallFinished(Result<(), String>),
    DownloadPlaylistOffline(Vec<TrackItem>),
    CancelOfflineDownloads,
    OpenPlaylistMenu { id: String, title: String, confirm_delete: bool },
    PlaylistMenuLoaded(String, Vec<TrackItem>),
    ClosePlaylistMenu,
    PlaylistMenuAction(PlaylistAction),
    OfflineTrackDownloaded(String, Result<(), String>),
    RemovePlaylistOffline(Vec<TrackItem>),
    Tick,
}

pub struct VortexApp {
    pub config: AppConfig,
    /// Tempest only: chosen layout and colour, spin of the record and opening animation.
    pub look: crate::ui::tempest::Look,
    pub disc_angle: f32,
    pub intro: f32,
    intro_last: Option<std::time::Instant>,
    pub show_profile_gate: bool,
    pub profile_manage_mode: bool,
    pub profile_creating: bool,
    pub profile_editing_id: Option<String>,
    pub profile_name_draft: String,
    pub profile_color_draft: [u8; 3],
    pub profile_avatar_url_draft: Option<String>,
    pub profile_avatar_artist_draft: Option<String>,
    pub profile_artist_query: String,
    pub profile_artist_searching: bool,
    pub profile_artist_hits: Vec<SearchEntity>,
    pub profile_avatars: HashMap<String, covers::ProcessedProfileAvatar>,
    pub profile_anim: f32,
    pub screen: Screen,
    pub prev_screen: Screen,
    pub nav_history: Vec<NavEntry>,
    pub nav_index: usize,
    nav_replaying: bool,
    pub scroll_current_y: f32,
    scroll_target_y: f32,
    scroll_max_y: f32,
    scroll_animating: bool,
    pub library_tab: LibraryTab,
    pub library_filter: String,
    pub search_query: String,
    pub search_source: SearchSource,
    pub searching: bool,
    pub search_results: Vec<TrackItem>,
    pub search_top_entity: Option<SearchEntity>,
    pub search_entities: Vec<SearchEntity>,
    pub palette_open: bool,
    pub palette_filter: PaletteFilter,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub settings_search: String,
    pub import_open: bool,
    pub create_playlist_open: bool,
    pub import_tab: ImportTab,
    pub import_url: String,
    pub import_busy: bool,
    pub screen_anim: f32,
    pub screen_dir: TransitionDir,
    // Nuvo 60 FPS motion springs & entrance animations
    pub top_lens_pos: f32,
    pub lib_lens_pos: f32,
    pub sound_lens_pos: f32,
    pub home_layout_lens_pos: f32,
    pub sound_width_anim: f32,
    pub eq_display_gains: [f32; 10],
    pub sound_anim: f32,
    pub sound_tab_anim: f32,
    pub sound_tab_dir: i8,
    pub palette_anim: f32,
    pub settings_anim: f32,
    pub menu_anim: f32,
    pub toast_anim: f32,
    last_toast_text: Option<String>,
    pub heart_pop_anim: f32,
    pub play_pulse_anim: f32,
    pub artist_page: ArtistPageData,
    pub artist_loading: bool,
    pub artist_backdrop: Option<covers::ProcessedArtistBackdrop>,
    pub artist_show_all: bool,
    pub album_page: AlbumPageData,
    pub album_loading: bool,
    pub mix_page: MixPageData,
    pub track_menu: Option<TrackMenuState>,
    pub playlist_menu: Option<PlaylistMenuState>,
    pub track_note_draft: String,
    pub trim_start_draft: String,
    pub trim_end_draft: String,
    pub playlist_picker_filter: String,
    // Nuvo floating Sound popover state
    pub sound_open: bool,
    sound_closing: bool,
    pub sound_tab: SoundTab,
    // Hover vertical Volume popover state
    pub vol_open: bool,
    vol_closing: bool,
    pub vol_anim: f32,
    vol_hover_count: u8,
    vol_close_grace_ms: u16,
    vol_restore: f32,
    pub boot_ultra_light: bool,
    pub eq_bypass: bool,
    pub eq_naming_preset: bool,
    pub eq_preset_draft: String,
    pub eq_spectrum_front: [f32; 16],
    pub eq_spectrum_back: [f32; 16],
    pub eq_clipping: bool,
    pub sleep_target: Option<SleepTarget>,
    sleep_deadline: Option<std::time::Instant>,
    pub sleep_custom_input: String,
    pub cursor_pos: iced::Point,
    pub more_like_artist: Option<(String, Option<String>)>,
    pub more_like_tracks: Vec<TrackItem>,
    pub more_like_loading: bool,
    pub entity_covers: HashMap<String, image::Handle>,
    pub circle_covers: HashMap<String, image::Handle>,
    artist_cache: HashMap<String, ArtistPageData>,
    artist_backdrop_cache: HashMap<String, covers::ProcessedArtistBackdrop>,
    album_cache: HashMap<String, AlbumPageData>,
    search_cache: HashMap<String, SearchBundle>,
    pub main_window: Option<window::Id>,
    pub main_focused: bool,
    pub main_width: f32,
    pub main_height: f32,
    pub notch_window: Option<window::Id>,
    pub notch_expanded: bool,
    pub notch_page: NotchPage,
    pub link_input: String,
    pub local_tracks: Vec<TrackItem>,
    pub local_roots: Vec<LocalRootInfo>,
    pub liked_tracks: Vec<TrackItem>,
    pub liked_ids: HashSet<String>,
    pub playlists: Vec<PlaylistSummary>,
    pub selected_playlist_id: Option<String>,
    pub selected_playlist_items: Vec<PlaylistEntry>,
    pub playlist_filter: String,
    pub new_playlist_name: String,
    pub history: Vec<TrackItem>,
    pub daily_mixes: Vec<DailyMix>,
    pub stats: StatsSummary,
    pub carousel_index: usize,
    pub carousel_pos: f32,
    pub carousel_target: f32,
    pub cover_cache: HashMap<String, image::Handle>,
    pub cover_colors: HashMap<String, Color>,
    pub aurora_tint: Color,
    pub bass_pulse: f32,
    pub lyrics_fullscreen: bool,
    pub lyrics_scroll_pos: f32,
    lyrics_auto_idx: Option<usize>,
    lyrics_manual_hold_ms: u32,
    cover_requested: HashSet<String>,
    /// Covers in the order they arrived, so the oldest one is dropped first.
    cover_order: std::collections::VecDeque<String>,
    search_debounce_ticks: u16,
    last_searched_query: String,
    search_generation: u64,
    pending_enter_open_artist: bool,
    pub queue: Vec<TrackItem>,
    pub queue_index: Option<usize>,
    pub show_queue: bool,
    pub queue_anim: f32,
    pub is_playing: bool,
    pub loading_audio: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub current_cover: Option<image::Handle>,
    pub lyrics: Vec<LyricLine>,
    pub lyrics_loading: bool,
    pub toast: Option<String>,
    toast_ticks: u16,
    pub core_ready: bool,
    pub status_info: CoreStatusInfo,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_available: Option<UpdateInfo>,
    pub update_status_msg: Option<String>,
    pub offline_stems: HashSet<String>,
    pub offline_dl_queue: Vec<TrackItem>,
    pub offline_dl_total: usize,
    pub offline_dl_done: usize,
    pub offline_dl_failed: usize,
    wallpaper_since: std::time::Instant,
    pub offline_dl_active: bool,
    pub styles_pack_installed: bool,
    pub styles_pack_busy: bool,
    tools_auto_checked: bool,
    pending_share_link: Option<String>,
    pub anim_phase: f32,
    last_tick: std::time::Instant,
    listened_ms_cur: u64,
    play_reported_cur: bool,
    core_conn: Option<Arc<VortexCore>>,
    audio: AudioEngine,
    smtc: SmtcController,
}

const APP_NAME: &str = if crate::ui::tempest::ENABLED { "Vortex Tempest" } else { "Vortex" };

impl VortexApp {
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load();
        i18n::set_language(config.language);
        covers::set_cover_quality_px(config.cover_quality_px as u32);
        let audio = AudioEngine::new(config.eq_enabled, config.eq_bands);
        audio.eq.set_auto_gain(config.eq_auto_gain);
        audio
            .eq
            .set_tempo(config.speed, config.pitch_semitones, config.pitch_linked);
        audio
            .eq
            .set_reverb(config.reverb_enabled, config.reverb_level);
        audio.eq.set_moving(
            config.moving_enabled,
            moving_preset_from_str(&config.moving_preset),
            moving_speed_from_str(&config.moving_speed),
        );
        audio.eq.set_bass_reactive(config.aurora_bass_reactive);

        let (conn, startup_err) = match VortexCore::new(&config.active_profile_id) {
            Ok(c) => (Some(Arc::new(c)), None),
            Err(e) => (None, Some(e)),
        };

        let app_icon = load_app_icon();
        let (main_id, open_main) = window::open(window::Settings {
            size: iced::Size::new(1280.0, 820.0),
            min_size: Some(iced::Size::new(860.0, 560.0)),
            decorations: false,
            exit_on_close_request: true,
            icon: app_icon,
            ..Default::default()
        });
        let max_task = if config.launch_maximized {
            window::maximize(main_id, true)
        } else {
            Task::none()
        };

        // Notch stays hidden on boot (no music yet & main window is focused);
        // sync_notch_visibility() opens it automatically when music plays while Vortex is unfocused!
        let notch_id: Option<window::Id> = None;
        let open_notch: Task<Message> = Task::none();

        let init_eq_bands = config.eq_bands;
        let init_home_lens = config.home_layout.index() as f32;
        let init_vol_restore = if config.volume > 0.05 { config.volume.min(1.0) } else { 0.75 };
        let boot_ultra_light = std::env::var("ICED_BACKEND")
            .map(|v| v.eq_ignore_ascii_case("tiny-skia"))
            .unwrap_or(false);
        let smtc = SmtcController::new();
        let show_profile_gate = config.ask_profile_on_launch || config.profiles.is_empty();
        let init_profile_anim = if config.reduced_motion { 1.0 } else { 0.0 };
        let app = Self {
            config,
            show_profile_gate,
            profile_manage_mode: false,
            profile_creating: false,
            profile_editing_id: None,
            profile_name_draft: String::new(),
            profile_color_draft: profiles::PROFILE_SWATCHES[0],
            profile_avatar_url_draft: None,
            profile_avatar_artist_draft: None,
            profile_artist_query: String::new(),
            profile_artist_searching: false,
            profile_artist_hits: Vec::new(),
            profile_avatars: HashMap::new(),
            profile_anim: init_profile_anim,
            screen: Screen::Home,
            prev_screen: Screen::Home,
            nav_history: vec![NavEntry::Screen(Screen::Home)],
            nav_index: 0,
            nav_replaying: false,
            scroll_current_y: 0.0,
            scroll_target_y: 0.0,
            scroll_max_y: 0.0,
            scroll_animating: false,
            library_tab: LibraryTab::All,
            library_filter: String::new(),
            search_query: String::new(),
            search_source: SearchSource::All,
            searching: false,
            search_results: Vec::new(),
            search_top_entity: None,
            search_entities: Vec::new(),
            palette_open: false,
            palette_filter: PaletteFilter::All,
            settings_open: false,
            settings_tab: SettingsTab::Language,
            settings_search: String::new(),
            import_open: false,
            create_playlist_open: false,
            import_tab: ImportTab::Link,
            import_url: String::new(),
            import_busy: false,
            screen_anim: 1.0,
            screen_dir: TransitionDir::Rise,
            top_lens_pos: 0.0,
            lib_lens_pos: 0.0,
            sound_lens_pos: 0.0,
            home_layout_lens_pos: init_home_lens,
            sound_width_anim: 476.0,
            eq_display_gains: init_eq_bands,
            sound_anim: 1.0,
            sound_tab_anim: 1.0,
            sound_tab_dir: 0,
            palette_anim: 1.0,
            settings_anim: 1.0,
            menu_anim: 1.0,
            toast_anim: 1.0,
            last_toast_text: None,
            heart_pop_anim: 1.0,
            play_pulse_anim: 1.0,
            artist_page: ArtistPageData::default(),
            artist_loading: false,
            artist_backdrop: None,
            artist_show_all: false,
            album_page: AlbumPageData::default(),
            album_loading: false,
            mix_page: MixPageData::default(),
            track_menu: None,
            playlist_menu: None,
            track_note_draft: String::new(),
            trim_start_draft: String::new(),
            trim_end_draft: String::new(),
            playlist_picker_filter: String::new(),
            sound_open: false,
            sound_closing: false,
            sound_tab: SoundTab::Eq,
            vol_open: false,
            vol_closing: false,
            vol_anim: 0.0,
            vol_hover_count: 0,
            vol_close_grace_ms: 0,
            vol_restore: init_vol_restore,
            boot_ultra_light,
            eq_bypass: false,
            eq_naming_preset: false,
            eq_preset_draft: String::new(),
            eq_spectrum_front: [0.0; 16],
            eq_spectrum_back: [0.0; 16],
            eq_clipping: false,
            sleep_target: None,
            sleep_deadline: None,
            sleep_custom_input: String::new(),
            cursor_pos: iced::Point::new(400.0, 300.0),
            more_like_artist: None,
            more_like_tracks: Vec::new(),
            more_like_loading: false,
            entity_covers: HashMap::new(),
            circle_covers: HashMap::new(),
            artist_cache: HashMap::new(),
            artist_backdrop_cache: HashMap::new(),
            album_cache: HashMap::new(),
            search_cache: HashMap::new(),
            main_window: Some(main_id),
            main_focused: true,
            main_width: 1280.0,
            main_height: 820.0,
            notch_window: notch_id,
            notch_expanded: false,
            notch_page: NotchPage::Now,
            link_input: String::new(),
            local_tracks: Vec::new(),
            local_roots: Vec::new(),
            liked_tracks: Vec::new(),
            liked_ids: HashSet::new(),
            playlists: Vec::new(),
            selected_playlist_id: None,
            selected_playlist_items: Vec::new(),
            playlist_filter: String::new(),
            new_playlist_name: String::new(),
            history: Vec::new(),
            daily_mixes: Vec::new(),
            stats: StatsSummary::default(),
            carousel_index: 0,
            carousel_pos: 0.0,
            carousel_target: 0.0,
            cover_cache: HashMap::new(),
            cover_colors: HashMap::new(),
            aurora_tint: Color::from_rgba(0.62, 0.48, 0.90, 0.0),
            bass_pulse: 0.0,
            lyrics_fullscreen: false,
            lyrics_scroll_pos: 0.0,
            lyrics_auto_idx: None,
            lyrics_manual_hold_ms: 0,
            cover_requested: HashSet::new(),
            cover_order: std::collections::VecDeque::new(),
            search_debounce_ticks: 0,
            last_searched_query: String::new(),
            search_generation: 0,
            pending_enter_open_artist: false,
            queue: Vec::new(),
            queue_index: None,
            show_queue: false,
            queue_anim: 0.0,
            is_playing: false,
            loading_audio: false,
            position_ms: 0,
            duration_ms: None,
            current_cover: None,
            lyrics: Vec::new(),
            lyrics_loading: false,
            toast: startup_err,
            toast_ticks: 0,
            core_ready: false,
            status_info: CoreStatusInfo {
                healthy: false,
                yt_dlp_ready: false,
                ffmpeg_ready: false,
            },
            update_checking: false,
            update_installing: false,
            update_available: None,
            update_status_msg: None,
            offline_stems: CoreClient::list_offline_stems(),
            offline_dl_queue: Vec::new(),
            offline_dl_total: 0,
            offline_dl_done: 0,
            offline_dl_failed: 0,
            wallpaper_since: std::time::Instant::now(),
            offline_dl_active: false,
            styles_pack_installed: CoreClient::is_styles_pack_installed(),
            styles_pack_busy: false,
            tools_auto_checked: false,
            pending_share_link: std::env::args()
                .skip(1)
                .find(|a| a.starts_with("vortex://") || a.starts_with("nuvo://")),
            anim_phase: 0.0,
            look: crate::ui::tempest::Look::load(),
            disc_angle: 0.0,
            intro: if crate::ui::tempest::ENABLED { 0.0 } else { 1.0 },
            intro_last: None,
            last_tick: std::time::Instant::now(),
            listened_ms_cur: 0,
            play_reported_cur: false,
            core_conn: conn.clone(),
            audio,
            smtc,
        };

        let boot_task = if let Some(c) = conn {
            Task::perform(
                async move {
                    let api = CoreClient::new(c);
                    api.wait_ready().await
                },
                Message::CoreReady,
            )
        } else {
            Task::none()
        };

        (app, Task::batch([open_main.discard(), max_task, open_notch, boot_task]))
    }

    /// The custom Tempest theme can draw everything a bit smaller or larger.
    pub fn scale_factor(&self, window: window::Id) -> f64 {
        use crate::ui::tempest::{Tone, ENABLED};
        if ENABLED && self.look.tone == Tone::Personalizado && self.notch_window != Some(window) {
            f64::from(self.look.custom.size.clamp(0.9, 1.1))
        } else {
            1.0
        }
    }

    pub fn title(&self, window: window::Id) -> String {
        if self.notch_window == Some(window) {
            return "Vortex Notch".to_string();
        }
        if let Some(tr) = self.current_track() {
            format!("{} — {} · {}", tr.title, tr.artist, APP_NAME)
        } else {
            APP_NAME.to_string()
        }
    }

    /// Colours in use: the user's theme, or the Tempest colour in the Tempest build.
    fn palette(&self) -> crate::theme::Palette {
        if crate::ui::tempest::ENABLED {
            return crate::ui::tempest::palette(&self.look);
        }
        let effective_style = if self.styles_pack_installed {
            self.config.visual_style
        } else {
            VisualStyle::Classic
        };
        self.config
            .theme
            .palette(self.config.mode)
            .with_custom_accent(self.config.custom_accent, self.config.mode)
            .with_visual_style(effective_style)
    }

    pub fn theme(&self, window: window::Id) -> iced::Theme {
        if self.notch_window == Some(window) {
            return iced::Theme::custom(
                "VortexNotch".to_string(),
                iced::theme::Palette {
                    background: Color::TRANSPARENT,
                    text: Color::WHITE,
                    primary: Color::from_rgb(0.68, 0.52, 0.96),
                    success: Color::from_rgb(0.32, 0.82, 0.56),
                    danger: Color::from_rgb(0.92, 0.36, 0.42),
                },
            );
        }
        let p = self.palette();
        iced::Theme::custom(
            format!("Vortex {}", self.config.theme.name()),
            iced::theme::Palette {
                background: p.field,
                text: p.ink,
                primary: p.accent,
                success: Color::from_rgb8(0x4a, 0xde, 0x80),
                danger: Color::from_rgb8(0xf8, 0x71, 0x71),
            },
        )
    }

    fn should_show_notch(&self) -> bool {
        let has_music = self.current_track().is_some();
        match self.config.notch_mode {
            NotchMode::Off => false,
            // Exact Nuvo rule: Auto only shows when music is loaded AND Vortex is NOT focused!
            NotchMode::Auto => has_music && !self.main_focused,
            NotchMode::Always => has_music,
        }
    }

    fn sync_notch_visibility(&mut self) -> Task<Message> {
        if self.should_show_notch() {
            if self.notch_window.is_none() {
                let has_track = self.current_track().is_some();
                let dims = notch::island_dims(has_track, false, NotchPage::Now);
                let (nid, task) = window::open(notch_window_settings(&self.config, dims));
                self.notch_window = Some(nid);
                self.notch_expanded = false;
                self.notch_page = NotchPage::Now;
                return task.discard();
            }
            self.sync_notch_geometry()
        } else if let Some(nid) = self.notch_window.take() {
            self.notch_expanded = false;
            self.notch_page = NotchPage::Now;
            window::close(nid)
        } else {
            Task::none()
        }
    }

    fn sync_notch_geometry(&self) -> Task<Message> {
        let Some(nid) = self.notch_window else {
            return Task::none();
        };
        let has_track = self.current_track().is_some();
        let dims = notch::island_dims(has_track, self.notch_expanded && has_track, self.notch_page);
        let sz = notch::window_size_for(dims);
        let pos = notch::window_position_for(dims, self.config.notch_position, self.config.notch_offset);
        Task::batch([window::resize(nid, sz), window::move_to(nid, pos)])
    }

    pub fn can_go_back(&self) -> bool {
        self.nav_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.nav_index + 1 < self.nav_history.len()
    }

    fn next_wallpaper(&mut self) {
        self.look.photo = (self.look.photo + 1) % self.look.photos.max(1);
        self.look.wallpaper_rev = self.look.wallpaper_rev.wrapping_add(1);
        self.wallpaper_since = std::time::Instant::now();
    }

    fn reset_scroll(&mut self) {
        self.scroll_current_y = 0.0;
        self.scroll_target_y = 0.0;
        self.scroll_max_y = 0.0;
        self.scroll_animating = true;
    }

    fn prefetch_profile_avatars(&self) -> Task<Message> {
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        let mut seen = HashSet::new();
        for prof in &self.config.profiles {
            if let Some(url) = prof.avatar_url.as_ref() {
                if !url.is_empty()
                    && !self.profile_avatars.contains_key(url)
                    && seen.insert(url.clone())
                {
                    let c = conn.clone();
                    let u = url.clone();
                    tasks.push(Task::perform(
                        async move {
                            let api = CoreClient::new(c);
                            let av = match api.fetch_url_bytes(&u).await {
                                Some(b) => tokio::task::spawn_blocking(move || {
                                    covers::process_profile_avatar_bytes(&b)
                                })
                                .await
                                .ok()
                                .flatten(),
                                None => None,
                            };
                            (u, av)
                        },
                        |(u, av)| Message::ProfileAvatarLoaded(u, av),
                    ));
                }
            }
        }
        Task::batch(tasks)
    }

    fn prefetch_artist_media(&mut self, page: &ArtistPageData) -> Task<Message> {
        // Only what the page shows at first; "Mostrar todo" loads the rest, so albums are not kept waiting.
        let initial_tracks: Vec<TrackItem> = page.tracks.iter().take(12).cloned().collect();
        let pf_tracks = self.prefetch_covers(&initial_tracks);
        let mut tasks = vec![pf_tracks];
        let Some(conn) = self.core_conn.clone() else {
            return Task::batch(tasks);
        };

        // 1. Artist Backdrop
        let bkey = page.name.to_lowercase();
        if let Some(cached_bd) = self.artist_backdrop_cache.get(&bkey).cloned() {
            self.artist_backdrop = Some(cached_bd);
        } else if let Some(burl) = page.banner_url.clone().or_else(|| page.cover_url.clone()) {
            let c = conn.clone();
            let deep = self.config.theme.palette(self.config.mode).deep;
            tasks.push(Task::perform(
                async move {
                    let api = CoreClient::new(c);
                    let raw = api.fetch_url_bytes(&burl).await;
                    let processed = match raw {
                        Some(b) => tokio::task::spawn_blocking(move || {
                            covers::process_artist_backdrop(&b, deep)
                        })
                        .await
                        .ok(),
                        None => None,
                    };
                    (bkey, processed)
                },
                |(k, bd)| Message::ArtistBannerLoaded(k, bd),
            ));
        }

        // 2. Square Artist Avatar
        if let Some(url) = page.cover_url.clone() {
            let id = format!("artist:{}", page.name);
            if !self.entity_covers.contains_key(&id) {
                let c = conn.clone();
                tasks.push(Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        let cov = match api.fetch_url_bytes(&url).await {
                            Some(b) => tokio::task::spawn_blocking(move || {
                                covers::process_cover_bytes(&b)
                            })
                            .await
                            .ok(),
                            None => None,
                        };
                        (id, cov)
                    },
                    |(id, cov)| Message::EntityCoverLoaded(id, cov),
                ));
            }
        }

        // 3. Album & Single Release Covers (load all visible albums & singles up to 36 each)
        for rel in page.albums.iter().take(36).chain(page.singles.iter().take(36)) {
            let key = format!("rel:{}", rel.id);
            if self.entity_covers.contains_key(&key) {
                continue;
            }
            if let Some(url) = rel.cover_url.clone() {
                let c = conn.clone();
                tasks.push(Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        let cov = match api.fetch_url_bytes(&url).await {
                            Some(b) => tokio::task::spawn_blocking(move || {
                                covers::process_cover_bytes(&b)
                            })
                            .await
                            .ok(),
                            None => None,
                        };
                        (key, cov)
                    },
                    |(id, cov)| Message::EntityCoverLoaded(id, cov),
                ));
            }
        }

        // 4. Circular Similar Artists Avatars (up to 24)
        for sim in page.similar.iter().take(24) {
            let key = format!("sim:{}", sim.id);
            if self.circle_covers.contains_key(&key) {
                continue;
            }
            if let Some(url) = sim.cover_url.clone() {
                let c = conn.clone();
                tasks.push(Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        let cov = match api.fetch_url_bytes(&url).await {
                            Some(b) => tokio::task::spawn_blocking(move || {
                                covers::process_circle_cover_bytes(&b)
                            })
                            .await
                            .ok(),
                            None => None,
                        };
                        (key, cov)
                    },
                    |(id, cov)| Message::CircleCoverLoaded(id, cov),
                ));
            }
        }

        // 5. Artist track covers right away
        tasks.push(self.prefetch_covers(&page.tracks));

        Task::batch(tasks)
    }

    fn push_nav(&mut self, entry: NavEntry) {
        if self.nav_replaying {
            return;
        }
        if self
            .nav_history
            .get(self.nav_index)
            .map(|cur| cur.same_as(&entry))
            .unwrap_or(false)
        {
            return;
        }
        if self.nav_index + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_index + 1);
        }
        self.nav_history.push(entry);
        if self.nav_history.len() > 60 {
            self.nav_history.remove(0);
        }
        self.nav_index = self.nav_history.len().saturating_sub(1);
    }

    fn replay_nav(&mut self, entry: NavEntry) -> Task<Message> {
        self.nav_replaying = true;
        let task = match entry {
            NavEntry::Screen(s) => self.update(Message::Navigate(s)),
            NavEntry::Artist { id, name, cover_url } => {
                self.update(Message::OpenArtist(id, name, cover_url))
            }
            NavEntry::Playlist(pid) => self.update(Message::OpenPlaylist(pid)),
            NavEntry::Album { id, title, cover_url } => {
                self.update(Message::OpenAlbum(id, title, cover_url))
            }
            NavEntry::Mix(m) => {
                self.update(Message::OpenMix(m.num, m.title, m.subtitle, m.tracks))
            }
        };
        self.nav_replaying = false;
        task
    }

    fn record_recent(&mut self, kind: &str, label: &str, id: Option<String>, cover_url: Option<String>) {
        let clean = label.trim();
        if clean.is_empty() {
            return;
        }
        let low = clean.to_lowercase();
        self.config
            .recent_searches
            .retain(|r| !(r.kind == kind && r.label.to_lowercase() == low));
        self.config.recent_searches.insert(
            0,
            RecentSearchItem {
                kind: kind.to_string(),
                label: clean.to_string(),
                id,
                cover_url,
            },
        );
        self.config.recent_searches.truncate(6);
        self.config.save();
    }

    pub fn current_track(&self) -> Option<&TrackItem> {
        self.queue_index.and_then(|i| self.queue.get(i))
    }

    pub fn active_tempo_preset_id(&self) -> Option<&'static str> {
        for pr in &TEMPO_PRESETS {
            if pr.pitch_linked != self.config.pitch_linked {
                continue;
            }
            if (pr.rate - self.config.speed).abs() > 0.015 {
                continue;
            }
            if (pr.pitch_semitones - self.config.pitch_semitones).abs() > 0.15 {
                continue;
            }
            let rev_ok = match pr.reverb {
                None => !self.config.reverb_enabled,
                Some(lvl) => {
                    self.config.reverb_enabled && (self.config.reverb_level - lvl).abs() <= 0.04
                }
            };
            if rev_ok {
                return Some(pr.id);
            }
        }
        None
    }

    pub fn sleep_remaining_ms(&self) -> Option<u64> {
        match self.sleep_target? {
            SleepTarget::Minutes(_) => {
                let dl = self.sleep_deadline?;
                let now = std::time::Instant::now();
                Some(dl.saturating_duration_since(now).as_millis() as u64)
            }
            SleepTarget::EndOfTrack => {
                let dur = self.duration_ms?;
                Some(dur.saturating_sub(self.position_ms))
            }
            SleepTarget::EndOfQueue => {
                let is_last = self
                    .queue_index
                    .map(|idx| idx + 1 >= self.queue.len())
                    .unwrap_or(true);
                if is_last {
                    let dur = self.duration_ms?;
                    Some(dur.saturating_sub(self.position_ms))
                } else {
                    None
                }
            }
        }
    }

    fn sync_audio_dsp(&self) {
        self.audio.eq.set_enabled(self.config.eq_enabled);
        self.audio.eq.set_bypass(self.eq_bypass);
        self.audio.eq.set_auto_gain(self.config.eq_auto_gain);
        self.audio.eq.set_all(self.config.eq_bands);
        self.audio.set_speed(self.config.speed);
        self.audio.eq.set_tempo(
            self.config.speed,
            self.config.pitch_semitones,
            self.config.pitch_linked,
        );
        self.audio
            .eq
            .set_reverb(self.config.reverb_enabled, self.config.reverb_level);
        self.audio.eq.set_moving(
            self.config.moving_enabled,
            moving_preset_from_str(&self.config.moving_preset),
            moving_speed_from_str(&self.config.moving_speed),
        );
    }

    fn infer_eq_preset_name(&self, gains: &[f32; 10]) -> String {
        for &(name, preset_gains) in &EQ_PRESETS {
            if preset_gains
                .iter()
                .zip(gains.iter())
                .all(|(a, b)| (a - b).abs() < 0.06)
            {
                return name.to_string();
            }
        }
        for cp in &self.config.eq_custom_presets {
            if cp
                .gains
                .iter()
                .zip(gains.iter())
                .all(|(a, b)| (a - b).abs() < 0.06)
            {
                return cp.name.clone();
            }
        }
        "Personalizado".to_string()
    }

    fn apply_remembered_sound_for_track(&mut self, tr: &TrackItem) {
        let artist_key = tr.artist.trim().to_lowercase();
        if let Some(&gains) = self
            .config
            .eq_by_track
            .get(&tr.id)
            .or_else(|| self.config.eq_by_artist.get(&artist_key))
        {
            self.config.eq_bands = gains;
            self.config.eq_preset = self.infer_eq_preset_name(&gains);
            self.config.eq_enabled = true;
        }
        if let Some(tp) = self
            .config
            .tempo_by_track
            .get(&tr.id)
            .or_else(|| self.config.tempo_by_artist.get(&artist_key))
            .cloned()
        {
            self.config.speed = tp.rate;
            self.config.pitch_semitones = tp.pitch_semitones;
            self.config.pitch_linked = tp.pitch_linked;
            self.config.reverb_enabled = tp.reverb_enabled;
            self.config.reverb_level = tp.reverb_level;
        } else if !self.config.keep_speed_across_tracks {
            self.config.speed = 1.0;
            self.config.pitch_semitones = 0.0;
            self.config.pitch_linked = true;
            self.config.reverb_enabled = false;
        }
        self.sync_audio_dsp();
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.liked_ids.contains(id)
    }

    pub fn is_track_offline(&self, track: &TrackItem) -> bool {
        if track.source == crate::api::TrackSource::Local {
            return true;
        }
        let stem = CoreClient::safe_offline_stem(&track.id);
        self.offline_stems.contains(&stem)
    }

    fn spawn_next_offline_download(&mut self) -> Task<Message> {
        let Some(next_track) = self.offline_dl_queue.first().cloned() else {
            self.offline_dl_active = false;
            self.toast = Some(match self.offline_dl_failed {
                0 => "Playlist lista para escuchar sin conexión".into(),
                n => format!("Descarga terminada: {n} canciones no se pudieron bajar"),
            });
            return Task::none();
        };
        self.offline_dl_queue.remove(0);
        let Some(c) = self.core_conn.clone() else {
            self.offline_dl_active = false;
            return Task::none();
        };
        let tid = next_track.id.clone();
        Task::perform(
            async move {
                let api = CoreClient::new(c);
                let res = api.download_track_offline(&next_track).await.map(|_| ());
                (tid, res)
            },
            |(id, res)| Message::OfflineTrackDownloaded(id, res),
        )
    }

    pub fn active_lyric_index(&self) -> Option<usize> {
        self.lyrics
            .iter()
            .enumerate()
            .rev()
            .find(|(_, l)| l.time_ms.is_some_and(|t| t <= self.position_ms + 220))
            .map(|(i, _)| i)
    }

    fn estimate_lyric_scroll_y(&self, idx: usize) -> f32 {
        let scale = self.config.lyrics_scale.clamp(0.7, 1.8);
        let mut y = 24.0_f32;
        for line in self.lyrics.iter().take(idx) {
            let chars = line.text.chars().count();
            let wraps = ((chars as f32) / 46.0).ceil().max(1.0);
            let line_h = wraps * (20.0 * scale * 1.32) + 10.0 + 14.0;
            y += line_h;
        }
        let view_h = (self.main_height - 180.0).max(240.0);
        (y - view_h * 0.34).max(0.0)
    }

    /// Unified pool of distinct songs for the Home "Algo nuevo" Discover fan & shelves
    pub fn discover_pool(&self) -> Vec<TrackItem> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut push = |tr: &TrackItem| {
            if seen.insert(tr.id.clone()) {
                out.push(tr.clone());
            }
        };
        for m in &self.daily_mixes {
            for t in &m.tracks {
                push(t);
            }
        }
        for t in &self.history {
            push(t);
        }
        for t in &self.liked_tracks {
            push(t);
        }
        for t in &self.local_tracks {
            push(t);
        }
        out.truncate(24);
        out
    }

    /// Keeps at most 400 covers. Dropping any at random could remove one that had just appeared.
    fn make_room_for_cover(&mut self, id: &str) {
        if self.cover_cache.contains_key(id) {
            return;
        }
        let playing = self.current_track().map(|t| t.id.clone());
        while self.cover_cache.len() >= 400 {
            let Some(old) = self.cover_order.pop_front() else {
                break;
            };
            if playing.as_deref() == Some(old.as_str()) {
                self.cover_order.push_back(old);
                continue;
            }
            self.cover_cache.remove(&old);
            self.cover_requested.remove(&old);
        }
        self.cover_order.push_back(id.to_string());
    }

    fn prefetch_covers(&mut self, tracks: &[TrackItem]) -> Task<Message> {
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        for tr in tracks.iter().take(300) {
            if self.cover_cache.contains_key(&tr.id) || self.cover_requested.contains(&tr.id) {
                continue;
            }
            self.cover_requested.insert(tr.id.clone());
            let c = conn.clone();
            let tr_c = tr.clone();
            let id = tr.id.clone();
            tasks.push(Task::perform(
                async move {
                    let api = CoreClient::new(c);
                    let mut raw = api.fetch_cover_bytes(&tr_c).await;
                    if raw.is_none() {
                        // One more try later: a busy moment should not leave a blank square.
                        tokio::time::sleep(std::time::Duration::from_millis(2_000)).await;
                        raw = api.fetch_cover_bytes(&tr_c).await;
                    }
                    let processed = match raw {
                        Some(b) => tokio::task::spawn_blocking(move || covers::process_cover_bytes(&b))
                            .await
                            .ok(),
                        None => None,
                    };
                    (id, processed)
                },
                |(id, opt)| {
                    if let Some(cov) = opt {
                        Message::BatchCoverLoaded(id, cov)
                    } else {
                        Message::CoverLoaded(id, None)
                    }
                },
            ));
        }
        Task::batch(tasks)
    }

    fn load_all_task(&self) -> Task<Message> {
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        let data_task = Task::perform(
            async move {
                let api = CoreClient::new(conn);
                let local = api.list_local_tracks(None).await.unwrap_or_default();
                let roots = api.list_local_roots().await.unwrap_or_default();
                let liked = api.list_liked().await.unwrap_or_default();
                let playlists = api.list_playlists().await.unwrap_or_default();
                let history = api.list_history().await.unwrap_or_default();
                let mixes = api.daily_mixes().await;
                let stats = api.stats_overview().await;
                (local, roots, liked, playlists, history, mixes, stats)
            },
            |(local, roots, liked, playlists, history, mixes, stats)| Message::InitialDataLoaded {
                local,
                roots,
                liked,
                playlists,
                history,
                mixes,
                stats,
            },
        );
        let conn2 = self.core_conn.clone().unwrap();
        let status_task = Task::perform(
            async move {
                let api = CoreClient::new(conn2);
                api.status_info().await
            },
            Message::StatusLoaded,
        );
        Task::batch([data_task, status_task])
    }

    fn flush_current_play_stats(&mut self, completed: bool) -> Task<Message> {
        if self.config.pause_stats {
            return Task::none();
        }
        let elapsed = self.listened_ms_cur;
        if elapsed < 5_000 && !completed {
            return Task::none();
        }
        let Some(track) = self.current_track().cloned() else {
            return Task::none();
        };
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        self.listened_ms_cur = 0;
        self.play_reported_cur = true;
        Task::perform(
            async move {
                let api = CoreClient::new(conn);
                api.record_play(&track, elapsed.max(5_000), completed).await;
            },
            |_| Message::RefreshHome,
        )
    }

    fn prefetch_entity_covers(&mut self, entities: &[SearchEntity]) -> Task<Message> {
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        for ent in entities.iter().take(24) {
            if self.entity_covers.contains_key(&ent.id) {
                continue;
            }
            let Some(url) = ent.cover_url.clone() else {
                continue;
            };
            let id = ent.id.clone();
            let c = conn.clone();
            let url = crate::api::sized_cover_url(&url);
            tasks.push(Task::perform(
                async move {
                    let api = CoreClient::new(c);
                    let processed = api
                        .fetch_url_bytes(&url)
                        .await
                        .map(|b| covers::process_cover_bytes(&b));
                    (id, processed)
                },
                |(id, cov)| Message::EntityCoverLoaded(id, cov),
            ));
        }
        Task::batch(tasks)
    }

    fn start_playing_current(&mut self) -> Task<Message> {
        let Some(track) = self.current_track().cloned() else {
            return Task::none();
        };
        let Some(conn) = self.core_conn.clone() else {
            return Task::none();
        };
        self.loading_audio = true;
        self.position_ms = 0;
        self.listened_ms_cur = 0;
        self.play_reported_cur = false;
        self.duration_ms = if track.duration_ms > 0 {
            Some(track.duration_ms)
        } else {
            None
        };
        self.current_cover = self.cover_cache.get(&track.id).cloned();
        self.lyrics.clear();
        self.lyrics_loading = true;
        self.audio.stop();

        let id_a = track.id.clone();
        let tr_a = track.clone();
        let c_a = conn.clone();
        let audio_task = Task::perform(
            async move {
                let api = CoreClient::new(c_a);
                let res = api.fetch_audio(&tr_a).await;
                (id_a, res)
            },
            |(id, res)| Message::AudioLoaded(id, res),
        );

        let id_c = track.id.clone();
        let tr_c = track.clone();
        let c_c = conn.clone();
        let cover_task = if self.current_cover.is_some() {
            Task::none()
        } else {
            Task::perform(
                async move {
                    let api = CoreClient::new(c_c);
                    let processed = api
                        .fetch_cover_bytes(&tr_c)
                        .await
                        .map(|b| covers::process_cover_bytes(&b));
                    (id_c, processed)
                },
                |(id, cov)| Message::CoverLoaded(id, cov),
            )
        };

        let circ_key = format!("trk:{}", track.id);
        let circle_task = if self.circle_covers.contains_key(&circ_key) {
            Task::none()
        } else {
            let tr_ci = track.clone();
            let c_ci = conn.clone();
            Task::perform(
                async move {
                    let api = CoreClient::new(c_ci);
                    let cov = match api.fetch_cover_bytes(&tr_ci).await {
                        Some(b) => tokio::task::spawn_blocking(move || {
                            covers::process_circle_cover_bytes(&b)
                        })
                        .await
                        .ok(),
                        None => None,
                    };
                    (circ_key, cov)
                },
                |(id, cov)| Message::CircleCoverLoaded(id, cov),
            )
        };

        let id_l = track.id.clone();
        let tr_l = track.clone();
        let c_l = conn;
        let lyrics_task = Task::perform(
            async move {
                let api = CoreClient::new(c_l);
                (id_l, api.fetch_lyrics(&tr_l).await)
            },
            |(id, res)| Message::LyricsLoaded(id, res),
        );

        let notch_sync = self.sync_notch_visibility();

        Task::batch([audio_task, cover_task, circle_task, lyrics_task, notch_sync])
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        let before = (self.screen, self.library_tab, self.liked_tracks.len());
        let scrolled = match &msg {
            Message::MainScrolled(vp) => Some(vp.relative_offset().y),
            _ => None,
        };
        let task = self.handle(msg);
        let changed = before != (self.screen, self.library_tab, self.liked_tracks.len());
        // Ask for the covers of what is on screen, without waiting for a click on each song.
        if changed && self.screen == Screen::Library && self.library_tab == LibraryTab::Liked {
            let liked: Vec<TrackItem> = self.liked_tracks.iter().take(300).cloned().collect();
            return Task::batch([task, self.prefetch_covers(&liked)]);
        }
        if let Some(at) = scrolled.filter(|_| self.screen == Screen::PlaylistDetail) {
            // Long playlists: follow the scroll, a window of rows around what is visible.
            let len = self.selected_playlist_items.len();
            let middle = (at.clamp(0.0, 1.0) * len as f32) as usize;
            let near: Vec<TrackItem> = self
                .selected_playlist_items
                .iter()
                .skip(middle.saturating_sub(60))
                .take(140)
                .map(|e| e.track.clone())
                .collect();
            return Task::batch([task, self.prefetch_covers(&near)]);
        }
        task
    }

    fn handle(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::CoreReady(Ok(())) => {
                self.core_ready = true;
                self.toast = None;
                apply_windows_rounded_corners();
                let warm = if let Some(c) = self.core_conn.clone() {
                    Task::perform(
                        async move {
                            CoreClient::new(c).warm_visitor().await;
                        },
                        |_| Message::Noop,
                    )
                } else {
                    Task::none()
                };
                let share_task = if let Some(link) = self.pending_share_link.take() {
                    self.search_query = link;
                    self.update(Message::SubmitTopBarQuery)
                } else {
                    Task::none()
                };
                let update_task = if !self.config.offline_mode {
                    self.update(Message::CheckForUpdate(true))
                } else {
                    Task::none()
                };
                Task::batch([
                    self.load_all_task(),
                    self.prefetch_profile_avatars(),
                    warm,
                    share_task,
                    update_task,
                ])
            }
            Message::CoreReady(Err(e)) => {
                self.toast = Some(e);
                Task::none()
            }
            Message::StatusLoaded(info) => {
                self.tools_auto_checked = true;
                self.status_info = info;
                Task::none()
            }
            Message::InitialDataLoaded {
                local,
                roots,
                liked,
                playlists,
                history,
                mixes,
                stats,
            } => {
                self.local_tracks = local;
                self.local_roots = roots;
                self.liked_ids = liked.iter().map(|t| t.id.clone()).collect();
                self.liked_tracks = liked;
                self.playlists = playlists;
                self.history = history;
                self.daily_mixes = mixes;
                self.stats = stats;

                let pool = self.discover_pool();
                let mut tasks = vec![self.prefetch_covers(&pool)];
                // Prefetch each playlist's own first-song cover into `entity_covers["pl:{id}"]`
                if let Some(conn) = self.core_conn.clone() {
                    for pl in &self.playlists {
                        let key = format!("pl:{}", pl.id);
                        if let Some(url) = pl.cover_url.clone() {
                            if !self.entity_covers.contains_key(&key) {
                                let c = conn.clone();
                                tasks.push(Task::perform(
                                    async move {
                                        let api = CoreClient::new(c);
                                        let processed = api
                                            .fetch_url_bytes(&url)
                                            .await
                                            .map(|b| covers::process_cover_bytes(&b));
                                        (key, processed)
                                    },
                                    |(id, cov)| Message::EntityCoverLoaded(id, cov),
                                ));
                            }
                        } else {
                            self.entity_covers.remove(&key);
                        }
                    }
                }
                if !self.local_tracks.is_empty() {
                    let loc = self.local_tracks.clone();
                    tasks.push(self.prefetch_covers(&loc));
                }
                if self.selected_playlist_id.is_none() {
                    if let Some(first) = self.playlists.first() {
                        let pid = first.id.clone();
                        tasks.push(self.update(Message::SelectPlaylist(pid)));
                    }
                }
                if self.more_like_tracks.is_empty() && !self.more_like_loading {
                    tasks.push(self.update(Message::RefreshMoreLike));
                }
                Task::batch(tasks)
            }
            Message::RefreshHome => {
                self.load_all_task()
            }
            Message::Navigate(s) => {
                if s != Screen::Artist {
                    self.artist_backdrop = None;
                    self.artist_backdrop_cache.clear();
                }
                if self.screen != s {
                    self.prev_screen = self.screen;
                    self.screen_dir = TransitionDir::Rise;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                    self.reset_scroll();
                }
                self.screen = s;
                self.push_nav(NavEntry::Screen(s));
                self.settings_open = false;
                self.import_open = false;
                self.create_playlist_open = false;
                self.track_menu = None;
                if self.palette_open {
                    self.palette_open = false;
                    self.search_query.clear();
                    self.search_debounce_ticks = 0;
                }
                if matches!(s, Screen::Stats) {
                    if let Some(conn) = self.core_conn.clone() {
                        return Task::perform(
                            async move { CoreClient::new(conn).stats_overview().await },
                            Message::StatsRefreshed,
                        );
                    }
                }
                Task::none()
            }
            Message::StatsRefreshed(stats) => {
                self.stats = stats;
                Task::none()
            }
            Message::NavBack => {
                if self.lyrics_fullscreen {
                    self.lyrics_fullscreen = false;
                    return Task::none();
                }
                if self.settings_open {
                    self.settings_open = false;
                    return Task::none();
                }
                if self.palette_open {
                    self.palette_open = false;
                    return Task::none();
                }
                self.track_menu = None;
                if self.nav_index > 0 {
                    self.nav_index -= 1;
                    let entry = self.nav_history[self.nav_index].clone();
                    let t = self.replay_nav(entry);
                    self.screen_dir = TransitionDir::Back;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                    return t;
                }
                if self.screen != Screen::Home {
                    let t = self.update(Message::Navigate(Screen::Home));
                    self.screen_dir = TransitionDir::Back;
                    return t;
                }
                Task::none()
            }
            Message::NavForward => {
                self.lyrics_fullscreen = false;
                self.settings_open = false;
                self.track_menu = None;
                self.palette_open = false;
                if self.nav_index + 1 < self.nav_history.len() {
                    self.nav_index += 1;
                    let entry = self.nav_history[self.nav_index].clone();
                    let t = self.replay_nav(entry);
                    self.screen_dir = TransitionDir::Forward;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                    return t;
                }
                Task::none()
            }
            Message::SmoothWheel(dy) => {
                if self.screen == Screen::Lyrics {
                    self.lyrics_manual_hold_ms = 3500;
                }
                let cap = if self.scroll_max_y > 0.0 {
                    self.scroll_max_y
                } else {
                    16_000.0
                };
                if !self.scroll_animating {
                    self.scroll_target_y = self.scroll_current_y;
                }
                self.scroll_target_y = (self.scroll_target_y + dy).clamp(0.0, cap);
                if self.config.reduced_motion {
                    self.scroll_current_y = self.scroll_target_y;
                    self.scroll_animating = false;
                    return scrollable::scroll_to(
                        MAIN_SCROLL_ID.clone(),
                        scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.scroll_current_y,
                        },
                    );
                }
                self.scroll_animating = true;
                // Instant zero-latency first step so scrolling responds on the very same frame
                self.scroll_current_y += (self.scroll_target_y - self.scroll_current_y) * 0.22;
                scrollable::scroll_to(
                    MAIN_SCROLL_ID.clone(),
                    scrollable::AbsoluteOffset {
                        x: 0.0,
                        y: self.scroll_current_y.max(0.0),
                    },
                )
            }
            Message::MainScrolled(vp) => {
                let max_y = (vp.content_bounds().height - vp.bounds().height).max(0.0);
                self.scroll_max_y = max_y;
                let actual_y = vp.absolute_offset().y;
                if !self.scroll_animating {
                    self.scroll_current_y = actual_y;
                    self.scroll_target_y = actual_y;
                } else {
                    // Never let delayed async on_scroll frames yank scroll_current_y backwards!
                    self.scroll_target_y = self.scroll_target_y.clamp(0.0, max_y);
                    self.scroll_current_y = self.scroll_current_y.clamp(0.0, max_y);
                }
                Task::none()
            }
            Message::FocusSearch => {
                self.settings_open = false;
                self.import_open = false;
                self.create_playlist_open = false;
                self.sound_open = false;
                if !self.palette_open {
                    self.palette_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.palette_open = true;
                text_input::focus(SEARCH_INPUT_ID.clone())
            }
            Message::ClosePalette => {
                if self.lyrics_fullscreen {
                    self.lyrics_fullscreen = false;
                    return Task::none();
                }
                if self.show_profile_gate && self.profile_creating {
                    self.profile_creating = false;
                    self.profile_name_draft.clear();
                    return Task::none();
                }
                if self.playlist_menu.is_some() {
                    self.playlist_menu = None;
                    return Task::none();
                }
                if self.track_menu.is_some() {
                    self.track_menu = None;
                    return Task::none();
                }
                if self.sound_open {
                    self.eq_bypass = false;
                    self.eq_naming_preset = false;
                    self.audio.eq.set_bypass(false);
                    if self.config.reduced_motion {
                        self.sound_open = false;
                        self.sound_closing = false;
                    } else {
                        self.sound_closing = true;
                    }
                    return Task::none();
                }
                if self.create_playlist_open {
                    self.create_playlist_open = false;
                    self.new_playlist_name.clear();
                    return Task::none();
                }
                if self.import_open {
                    self.import_open = false;
                    self.import_url.clear();
                    return Task::none();
                }
                if self.settings_open {
                    self.settings_open = false;
                    self.settings_search.clear();
                    return Task::none();
                }
                self.palette_open = false;
                self.search_query.clear();
                self.search_debounce_ticks = 0;
                self.palette_filter = PaletteFilter::All;
                Task::none()
            }
            Message::OpenSettings(tab) => {
                self.palette_open = false;
                self.import_open = false;
                self.sound_open = false;
                self.search_query.clear();
                if !self.settings_open {
                    self.settings_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.settings_open = true;
                self.settings_tab = tab;
                self.settings_search.clear();
                self.load_all_task()
            }
            Message::CloseSettings => {
                self.settings_open = false;
                self.settings_search.clear();
                Task::none()
            }
            Message::SelectSettingsTab(tab) => {
                self.settings_tab = tab;
                Task::none()
            }
            Message::SettingsSearchChanged(s) => {
                self.settings_search = s;
                Task::none()
            }
            Message::OpenImportModal => {
                self.palette_open = false;
                self.settings_open = false;
                self.sound_open = false;
                self.track_menu = None;
                self.search_query.clear();
                self.settings_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.import_open = true;
                self.import_tab = ImportTab::Link;
                self.import_url.clear();
                self.import_busy = false;
                Task::none()
            }
            Message::CloseImportModal => {
                self.import_open = false;
                self.import_url.clear();
                self.import_busy = false;
                Task::none()
            }
            Message::OpenCreatePlaylistModal => {
                self.settings_open = false;
                self.import_open = false;
                self.palette_open = false;
                self.sound_open = false;
                self.track_menu = None;
                self.settings_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.create_playlist_open = true;
                self.new_playlist_name.clear();
                Task::none()
            }
            Message::CloseCreatePlaylistModal => {
                self.create_playlist_open = false;
                self.new_playlist_name.clear();
                Task::none()
            }
            Message::SetImportTab(tab) => {
                self.import_tab = tab;
                Task::none()
            }
            Message::ImportUrlChanged(u) => {
                self.import_url = u;
                Task::none()
            }
            Message::SubmitImportUrl => {
                let url = self.import_url.trim().to_string();
                if url.is_empty() || self.import_busy {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.import_busy = true;
                self.toast = Some("Leyendo e importando playlist…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.import_playlist_url(&url).await
                    },
                    Message::ImportUrlFinished,
                )
            }
            Message::ImportUrlFinished(res) => {
                self.import_busy = false;
                match res {
                    Ok((pid, title, count, total)) => {
                        self.import_open = false;
                        self.import_url.clear();
                        if total > count {
                            self.toast = Some(format!(
                                "«{title}» creada ({count} listas · cargando {} más en segundo plano…)",
                                total - count
                            ));
                        } else {
                            self.toast = Some(format!("Playlist «{title}» importada ({count} pistas)"));
                        }
                        return Task::batch([
                            self.load_all_task(),
                            self.update(Message::OpenPlaylist(pid)),
                        ]);
                    }
                    Err(e) => {
                        self.toast = Some(e);
                    }
                }
                Task::none()
            }
            Message::ToggleReducedMotion => {
                self.config.reduced_motion = !self.config.reduced_motion;
                self.config.save();
                Task::none()
            }
            Message::ToggleAurora => {
                self.config.aurora_enabled = !self.config.aurora_enabled;
                self.config.save();
                Task::none()
            }
            Message::ToggleAuroraBassReactive => {
                self.config.aurora_bass_reactive = !self.config.aurora_bass_reactive;
                self.audio.eq.set_bass_reactive(self.config.aurora_bass_reactive);
                if !self.config.aurora_bass_reactive {
                    self.bass_pulse = 0.0;
                }
                self.config.save();
                Task::none()
            }
            Message::ToggleFullscreenLyrics => {
                self.lyrics_fullscreen = !self.lyrics_fullscreen;
                Task::none()
            }
            Message::ToggleCoverTint => {
                self.config.cover_tint_enabled = !self.config.cover_tint_enabled;
                self.config.save();
                Task::none()
            }
            Message::SetCrossfade(s) => {
                self.config.crossfade_sec = s;
                self.config.save();
                Task::none()
            }
            Message::ToggleNormalize => {
                self.config.normalize_volume = !self.config.normalize_volume;
                self.config.save();
                Task::none()
            }
            Message::SetSpatialMode(name, bands) => {
                self.config.spatial_mode = name.clone();
                let active = name != "Desactivado";
                self.config.eq_enabled = active;
                self.config.eq_bands = bands;
                self.config.eq_preset = name;
                self.audio.eq.set_enabled(active);
                self.audio.eq.set_all(bands);
                self.config.save();
                Task::none()
            }
            Message::SetAudioQuality(q) => {
                self.config.audio_quality = q;
                self.config.save();
                Task::none()
            }
            Message::SetLyricsScale(s) => {
                self.config.lyrics_scale = s.clamp(0.8, 1.4);
                self.config.save();
                Task::none()
            }
            Message::ToggleAutoLyrics => {
                self.config.auto_lyrics = !self.config.auto_lyrics;
                self.config.save();
                Task::none()
            }
            Message::ToggleLaunchMaximized => {
                self.config.launch_maximized = !self.config.launch_maximized;
                self.config.save();
                Task::none()
            }
            Message::ToggleRememberLastView => {
                self.config.remember_last_view = !self.config.remember_last_view;
                self.config.save();
                Task::none()
            }
            Message::TogglePauseStats => {
                self.config.pause_stats = !self.config.pause_stats;
                self.config.save();
                Task::none()
            }
            Message::ToggleOfflineMode => {
                self.config.offline_mode = !self.config.offline_mode;
                self.config.save();
                Task::none()
            }
            Message::ClearAudioCache => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.clear_audio_cache().await
                    },
                    Message::ActionMessage,
                )
            }
            Message::SetPaletteFilter(f) => {
                self.palette_filter = f;
                Task::none()
            }
            Message::CyclePaletteFilter => {
                if !self.palette_open {
                    return Task::none();
                }
                self.palette_filter = match self.palette_filter {
                    PaletteFilter::All => PaletteFilter::Songs,
                    PaletteFilter::Songs => PaletteFilter::Artists,
                    PaletteFilter::Artists => PaletteFilter::Albums,
                    PaletteFilter::Albums => PaletteFilter::Playlists,
                    PaletteFilter::Playlists => PaletteFilter::All,
                };
                Task::none()
            }
            Message::OpenFullSearch => {
                self.palette_open = false;
                self.prev_screen = self.screen;
                self.screen = Screen::Search;
                if !self.search_query.trim().is_empty() && self.search_results.is_empty() {
                    return self.update(Message::SubmitSearch);
                }
                Task::none()
            }
            Message::SubmitTopBarQuery => {
                self.search_debounce_ticks = 0;
                let q = self.search_query.trim().to_string();
                if q.is_empty() {
                    return Task::none();
                }
                if q.starts_with("http://") || q.starts_with("https://") {
                    self.palette_open = false;
                    self.link_input = q;
                    self.screen = Screen::Search;
                    return self.update(Message::SubmitLink);
                }
                // Enter in search bar: if we already have results for this exact query, open the matching Artist profile!
                if !self.searching && self.last_searched_query == q {
                    if let Some(ent) = self.search_top_entity.clone() {
                        if ent.kind == crate::api::SearchEntityKind::Artist {
                            return self.update(Message::OpenArtist(Some(ent.id), ent.title, ent.cover_url));
                        }
                    }
                    if let Some(ent) = self
                        .search_entities
                        .iter()
                        .find(|e| e.kind == crate::api::SearchEntityKind::Artist)
                        .cloned()
                    {
                        return self.update(Message::OpenArtist(Some(ent.id), ent.title, ent.cover_url));
                    }
                    if self.palette_open && !self.search_results.is_empty() {
                        self.palette_open = false;
                        return self.update(Message::PlaySearchIndex(0));
                    }
                }
                // Otherwise run search now and automatically open the Artist profile as soon as results arrive!
                self.pending_enter_open_artist = true;
                self.update(Message::SubmitSearch)
            }
            Message::CarouselStep(delta) => {
                self.carousel_target = (self.carousel_target + delta).round();
                let len = self.discover_pool().len();
                if len > 0 {
                    self.carousel_index =
                        (self.carousel_target.round() as isize).rem_euclid(len as isize) as usize;
                }
                Task::none()
            }
            Message::CarouselDrag(delta) => {
                self.carousel_pos += delta;
                self.carousel_target = self.carousel_pos;
                let len = self.discover_pool().len();
                if len > 0 {
                    self.carousel_index =
                        (self.carousel_pos.round() as isize).rem_euclid(len as isize) as usize;
                }
                Task::none()
            }
            Message::CarouselDragEnd(inertia) => {
                self.carousel_target = (self.carousel_pos + inertia).round();
                let len = self.discover_pool().len();
                if len > 0 {
                    self.carousel_index =
                        (self.carousel_target.round() as isize).rem_euclid(len as isize) as usize;
                }
                Task::none()
            }
            Message::CarouselSelect(idx) => {
                let len = self.discover_pool().len();
                if len > 0 {
                    let cur = (self.carousel_target.round() as isize).rem_euclid(len as isize) as usize;
                    let mut diff = idx as isize - cur as isize;
                    let half = (len as isize) / 2;
                    if diff > half {
                        diff -= len as isize;
                    } else if diff < -half {
                        diff += len as isize;
                    }
                    self.carousel_target = self.carousel_target.round() + diff as f32;
                    self.carousel_index = idx;
                }
                Task::none()
            }
            Message::SetLibraryTab(t) => {
                self.library_tab = t;
                Task::none()
            }
            Message::LibraryFilterChanged(v) => {
                self.library_filter = v;
                Task::none()
            }
            Message::SearchQueryChanged(q) => {
                self.search_query = q;
                let trimmed = self.search_query.trim();
                if let Some((_title, tracks)) = crate::share::decode_share_link(trimmed) {
                    if !tracks.is_empty() {
                        self.palette_open = false;
                        self.search_query.clear();
                        self.search_debounce_ticks = 0;
                        self.toast = Some(format!(
                            "Enlace compartido abierto ({} pista{})",
                            tracks.len(),
                            if tracks.len() == 1 { "" } else { "s" }
                        ));
                        return self.update(Message::PlayFromList(tracks, 0));
                    }
                }
                if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    self.link_input = trimmed.to_string();
                    self.palette_open = false;
                    self.screen = Screen::Search;
                    self.search_debounce_ticks = 0;
                    return self.update(Message::SubmitLink);
                }
                if trimmed.len() >= 2 {
                    // Open floating Nuvo-style command palette overlay (keeps Home visible behind!)
                    if self.screen != Screen::Search {
                        self.palette_open = true;
                    }
                    self.search_debounce_ticks = 8;
                } else {
                    self.search_debounce_ticks = 0;
                    if trimmed.is_empty() {
                        self.search_results.clear();
                        self.search_entities.clear();
                        self.search_top_entity = None;
                        self.last_searched_query.clear();
                    }
                }
                Task::none()
            }
            Message::SetSearchSource(s) => {
                self.search_source = s;
                if !self.search_query.trim().is_empty() {
                    self.last_searched_query.clear();
                    return self.update(Message::SubmitSearch);
                }
                Task::none()
            }
            Message::SubmitSearch => {
                let q = self.search_query.trim().to_string();
                if q.is_empty() {
                    return Task::none();
                }
                let cache_key = format!("{:?}:{}", self.search_source, q);
                if let Some(cached) = self.search_cache.get(&cache_key).cloned() {
                    self.last_searched_query = q;
                    self.searching = false;
                    let pf_tracks = self.prefetch_covers(&cached.songs);
                    let mut all_ents = cached.entities.clone();
                    if let Some(ref top) = cached.top_entity {
                        all_ents.insert(0, top.clone());
                    }
                    let pf_ents = self.prefetch_entity_covers(&all_ents);
                    self.search_top_entity = cached.top_entity.clone();
                    self.search_entities = cached.entities.clone();
                    self.search_results = cached.songs;
                    if self.pending_enter_open_artist {
                        self.pending_enter_open_artist = false;
                        if let Some(ent) = cached
                            .top_entity
                            .filter(|e| e.kind == crate::api::SearchEntityKind::Artist)
                            .or_else(|| {
                                cached
                                    .entities
                                    .into_iter()
                                    .find(|e| e.kind == crate::api::SearchEntityKind::Artist)
                            })
                        {
                            return Task::batch([
                                pf_tracks,
                                pf_ents,
                                self.update(Message::OpenArtist(Some(ent.id), ent.title, ent.cover_url)),
                            ]);
                        }
                    }
                    return Task::batch([pf_tracks, pf_ents]);
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.search_generation = self.search_generation.wrapping_add(1);
                let gen = self.search_generation;
                self.last_searched_query = q.clone();
                self.searching = true;
                self.toast = None;
                let source = self.search_source;

                // Match Nuvo's localResults: also include matching tracks from Liked & current playlist!
                let q_words: Vec<String> = q
                    .to_lowercase()
                    .split_whitespace()
                    .map(String::from)
                    .collect();
                let mut library_hits: Vec<TrackItem> = Vec::new();
                let mut lib_seen = HashSet::new();
                for tr in self
                    .liked_tracks
                    .iter()
                    .chain(self.selected_playlist_items.iter().map(|e| &e.track))
                {
                    let hay = format!("{} {}", tr.title, tr.artist).to_lowercase();
                    if !q_words.is_empty()
                        && q_words.iter().all(|w| hay.contains(w))
                        && lib_seen.insert(tr.id.clone())
                    {
                        library_hits.push(tr.clone());
                        if library_hits.len() >= 6 {
                            break;
                        }
                    }
                }

                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let run_local = matches!(source, SearchSource::All | SearchSource::Local);
                        let run_yt = matches!(source, SearchSource::All | SearchSource::YouTube);
                        let run_sc = matches!(source, SearchSource::All | SearchSource::SoundCloud);

                        let (loc_res, yt_res, sc_res) = tokio::join!(
                            async {
                                if run_local {
                                    api.list_local_tracks(Some(&q)).await
                                } else {
                                    Ok(Vec::new())
                                }
                            },
                            async {
                                if run_yt {
                                    api.search_youtube_rich(&q).await
                                } else {
                                    Ok(SearchBundle::default())
                                }
                            },
                            async {
                                if !run_sc {
                                    return Ok(Vec::new());
                                }
                                // SoundCloud can take very long, so YouTube is not kept waiting for it.
                                let wait = if source == SearchSource::SoundCloud { 15_000 } else { 2_500 };
                                api.search_soundcloud_within(&q, wait).await
                            },
                        );

                        let mut bundle = SearchBundle::default();
                        let mut first_err: Option<String> = None;

                        let mut local_all = library_hits;
                        if let Ok(local) = loc_res {
                            for t in local {
                                if !local_all.iter().any(|x| x.id == t.id) {
                                    local_all.push(t);
                                }
                            }
                        }

                        let mut yt_songs = Vec::new();
                        match yt_res {
                            Ok(yt) => {
                                bundle.top_entity = yt.top_entity;
                                bundle.entities = yt.entities;
                                yt_songs = yt.songs;
                            }
                            Err(e) => {
                                bundle.warning = Some(e.clone());
                                first_err = Some(e);
                            }
                        }

                        let sc_hits = match sc_res {
                            Ok(sc) => sc,
                            Err(e) => {
                                if first_err.is_none() {
                                    first_err = Some(e);
                                }
                                Vec::new()
                            }
                        };

                        // Rank ALL sources (Local + YouTube Music + Videos + SoundCloud) natively in Rust
                        bundle.songs = api
                            .rank_songs(&q, &local_all, &yt_songs, &sc_hits)
                            .await;
                        crate::api::demote_reuploads(&q, &mut bundle.songs);

                        if bundle.songs.is_empty() && bundle.entities.is_empty() {
                            if let Some(err) = first_err {
                                return (gen, Err(err));
                            }
                        }
                        (gen, Ok(bundle))
                    },
                    |(gen, res)| Message::SearchCompleted(gen, res),
                )
            }
            Message::SearchCompleted(gen, res) => {
                // Ignore stale search results from earlier keystrokes (fixes "ad" overwriting "ado"!)
                if gen != self.search_generation {
                    return Task::none();
                }
                self.searching = false;
                match res {
                    Ok(bundle) => {
                        let cache_key = format!(
                            "{:?}:{}",
                            self.search_source,
                            self.last_searched_query.trim()
                        );
                        if self.search_cache.len() > 40 {
                            self.search_cache.clear();
                        }
                        // An incomplete answer is not remembered, so searching again retries.
                        if let Some(warning) = &bundle.warning {
                            self.toast = Some(format!("Faltan resultados. {warning}"));
                        } else {
                            self.search_cache.insert(cache_key, bundle.clone());
                        }
                        let pf_tracks = self.prefetch_covers(&bundle.songs);
                        let mut all_ents = bundle.entities.clone();
                        if let Some(ref top) = bundle.top_entity {
                            all_ents.insert(0, top.clone());
                        }
                        let pf_ents = self.prefetch_entity_covers(&all_ents);
                        self.search_top_entity = bundle.top_entity.clone();
                        self.search_entities = bundle.entities.clone();
                        self.search_results = bundle.songs;
                        if self.pending_enter_open_artist {
                            self.pending_enter_open_artist = false;
                            if let Some(ent) = bundle
                                .top_entity
                                .filter(|e| e.kind == crate::api::SearchEntityKind::Artist)
                                .or_else(|| {
                                    bundle
                                        .entities
                                        .into_iter()
                                        .find(|e| e.kind == crate::api::SearchEntityKind::Artist)
                                })
                            {
                                return Task::batch([
                                    pf_tracks,
                                    pf_ents,
                                    self.update(Message::OpenArtist(Some(ent.id), ent.title, ent.cover_url)),
                                ]);
                            }
                        }
                        return Task::batch([pf_tracks, pf_ents]);
                    }
                    Err(e) => {
                        self.toast = Some(e);
                    }
                }
                Task::none()
            }
            Message::OpenArtist(browse_id, name, cover_url) => {
                self.palette_open = false;
                self.search_query.clear();
                self.search_debounce_ticks = 0;
                self.record_recent("artist", &name, browse_id.clone(), cover_url.clone());
                if self.screen != Screen::Artist {
                    self.prev_screen = self.screen;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.screen = Screen::Artist;
                self.reset_scroll();
                self.push_nav(NavEntry::Artist {
                    id: browse_id.clone(),
                    name: name.clone(),
                    cover_url: cover_url.clone(),
                });
                self.artist_show_all = false;

                // Instant 0 ms cache hit for previously visited Artists!
                let name_key = name.trim().to_lowercase();
                let cached_page = browse_id
                    .as_deref()
                    .and_then(|bid| self.artist_cache.get(bid))
                    .or_else(|| self.artist_cache.get(&name_key))
                    .cloned();
                if let Some(page) = cached_page {
                    self.artist_loading = false;
                    let bkey = page.name.to_lowercase();
                    self.artist_backdrop = self.artist_backdrop_cache.get(&bkey).cloned();
                    let pf = self.prefetch_artist_media(&page);
                    self.artist_page = page;
                    return pf;
                }

                self.artist_loading = true;
                self.artist_backdrop = None;
                self.artist_page = ArtistPageData {
                    id: browse_id.clone().unwrap_or_default(),
                    name: name.clone(),
                    cover_url: cover_url.clone(),
                    ..Default::default()
                };
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.fetch_artist_page(browse_id.as_deref(), &name, cover_url).await
                    },
                    Message::ArtistLoaded,
                )
            }
            Message::OpenPlaylist(pid) => {
                self.palette_open = false;
                self.search_query.clear();
                self.search_debounce_ticks = 0;
                self.playlist_filter.clear();
                if self.screen != Screen::PlaylistDetail {
                    self.prev_screen = self.screen;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.screen = Screen::PlaylistDetail;
                self.reset_scroll();
                self.push_nav(NavEntry::Playlist(pid.clone()));
                self.update(Message::SelectPlaylist(pid))
            }
            Message::PlaylistFilterChanged(q) => {
                self.playlist_filter = q;
                Task::none()
            }
            Message::EnqueueTracks(tracks) => {
                if tracks.is_empty() {
                    return Task::none();
                }
                let count = tracks.len();
                let was_empty = self.queue.is_empty();
                self.queue.extend(tracks);
                self.toast = Some(format!("{count} pistas añadidas a la cola"));
                if was_empty {
                    self.queue_index = Some(0);
                    return self.start_playing_current();
                }
                Task::none()
            }
            Message::PlayShuffled(mut tracks) => {
                if tracks.is_empty() {
                    return Task::none();
                }
                let mut rng = rand::thread_rng();
                for i in (1..tracks.len()).rev() {
                    let j = rng.gen_range(0..=i);
                    tracks.swap(i, j);
                }
                self.config.shuffle = true;
                self.config.save();
                self.update(Message::PlayFromList(tracks, 0))
            }
            Message::ArtistLoaded(page) => {
                self.artist_loading = false;
                if !page.id.is_empty() {
                    self.artist_cache.insert(page.id.clone(), page.clone());
                }
                self.artist_cache
                    .insert(page.name.trim().to_lowercase(), page.clone());

                let mut tasks = vec![self.prefetch_artist_media(&page)];
                if let Some(conn) = self.core_conn.clone() {
                    // Stage 2 background fetch: load full 20-100 popular tracks without blocking UI!
                    if let Some((songs_bid, songs_params)) = page.top_songs_endpoint.clone() {
                        let c = conn.clone();
                        let aid = page.id.clone();
                        let aname = page.name.clone();
                        tasks.push(Task::perform(
                            async move {
                                let api = CoreClient::new(c);
                                let more = api
                                    .fetch_artist_more_songs(&songs_bid, songs_params.as_deref(), &aname)
                                    .await;
                                (aid, more)
                            },
                            |(aid, tracks)| Message::ArtistMoreSongsLoaded(aid, tracks),
                        ));
                    }
                }
                self.artist_page = page;
                Task::batch(tasks)
            }
            Message::ArtistMoreSongsLoaded(aid, more) => {
                if more.len() > self.artist_page.tracks.len() && self.artist_page.id == aid {
                    let pf = self.prefetch_covers(&more);
                    self.artist_page.tracks = more.clone();
                    if !aid.is_empty() {
                        self.artist_cache.insert(aid, self.artist_page.clone());
                    }
                    self.artist_cache.insert(
                        self.artist_page.name.trim().to_lowercase(),
                        self.artist_page.clone(),
                    );
                    return pf;
                }
                Task::none()
            }
            Message::ToggleArtistShowAll => {
                self.artist_show_all = !self.artist_show_all;
                if self.artist_show_all {
                    let tracks = self.artist_page.tracks.clone();
                    return self.prefetch_covers(&tracks);
                }
                Task::none()
            }
            Message::ArtistBannerLoaded(bkey, res) => {
                if let Some(bd) = res {
                    let accent = bd.accent;
                    if !self.artist_backdrop_cache.is_empty() {
                        self.artist_backdrop_cache.clear();
                    }
                    self.artist_backdrop_cache.insert(bkey.clone(), bd.clone());
                    if self.artist_page.name.to_lowercase() == bkey {
                        self.artist_backdrop = Some(bd);
                    }
                    if self.config.cover_tint_enabled && self.current_track().is_none() {
                        self.aurora_tint = Color { a: 0.75, ..accent };
                    }
                }
                Task::none()
            }
            Message::CircleCoverLoaded(id, cov) => {
                if let Some(c) = cov {
                    if self.circle_covers.len() >= 16 {
                        if let Some(k) = self.circle_covers.keys().next().cloned() {
                            self.circle_covers.remove(&k);
                        }
                    }
                    self.circle_covers.insert(id, c.handle);
                }
                Task::none()
            }
            Message::OpenAlbum(browse_id, title, cover_url) => {
                self.palette_open = false;
                self.search_query.clear();
                self.search_debounce_ticks = 0;
                if self.screen != Screen::AlbumDetail {
                    self.prev_screen = self.screen;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.screen = Screen::AlbumDetail;
                self.reset_scroll();
                self.push_nav(NavEntry::Album {
                    id: browse_id.clone(),
                    title: title.clone(),
                    cover_url: cover_url.clone(),
                });
                if let Some(cached) = self.album_cache.get(&browse_id).cloned() {
                    self.album_loading = false;
                    let pf = self.prefetch_covers(&cached.tracks);
                    self.album_page = cached;
                    return pf;
                }
                self.album_loading = true;
                self.album_page = AlbumPageData {
                    id: browse_id.clone(),
                    title,
                    artist: self.artist_page.name.clone(),
                    year: None,
                    cover_url,
                    tracks: Vec::new(),
                };
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.fetch_album_page(&browse_id).await
                    },
                    Message::AlbumLoaded,
                )
            }
            Message::AlbumLoaded(res) => {
                self.album_loading = false;
                match res {
                    Ok(album) => {
                        self.album_cache.insert(album.id.clone(), album.clone());
                        let pf = self.prefetch_covers(&album.tracks);
                        let mut tasks = vec![pf];
                        if let Some(url) = album.cover_url.clone() {
                            if let Some(conn) = self.core_conn.clone() {
                                let key = format!("rel:{}", album.id);
                                tasks.push(Task::perform(
                                    async move {
                                        let api = CoreClient::new(conn);
                                        let cov = api
                                            .fetch_url_bytes(&url)
                                            .await
                                            .map(|b| covers::process_cover_bytes(&b));
                                        (key, cov)
                                    },
                                    |(id, cov)| Message::EntityCoverLoaded(id, cov),
                                ));
                            }
                        }
                        self.album_page = album;
                        return Task::batch(tasks);
                    }
                    Err(e) => {
                        self.toast = Some(format!("No se pudo cargar el álbum: {e}"));
                    }
                }
                Task::none()
            }
            Message::RefreshMoreLike => {
                if self.config.offline_mode {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                // Pick a real YouTube seed track from history / mixes / liked to build "Más como <Artista>"
                let pool = self.discover_pool();
                let seed = pool
                    .iter()
                    .find(|t| t.source == crate::api::TrackSource::YouTube && !t.id.is_empty() && !t.artist.is_empty())
                    .cloned();
                let Some(seed_track) = seed else {
                    return Task::none();
                };
                let artist_name = seed_track
                    .artist
                    .split(&[',', '&'][..])
                    .next()
                    .unwrap_or(&seed_track.artist)
                    .trim()
                    .to_string();
                let cover_url = seed_track.cover_url.clone();
                let seed_id = seed_track.id.clone();
                self.more_like_loading = true;
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let tracks = api.fetch_more_like(&seed_id, &artist_name).await;
                        (artist_name, cover_url, tracks)
                    },
                    |(name, cov, tracks)| Message::MoreLikeLoaded(name, cov, tracks),
                )
            }
            Message::MoreLikeLoaded(artist_name, cover_url, tracks) => {
                self.more_like_loading = false;
                let mut tasks = vec![self.prefetch_covers(&tracks)];
                if let Some(url) = cover_url.clone() {
                    let key = format!("like_artist:{artist_name}");
                    if !self.circle_covers.contains_key(&key) {
                        if let Some(conn) = self.core_conn.clone() {
                            tasks.push(Task::perform(
                                async move {
                                    let api = CoreClient::new(conn);
                                    let cov = api
                                        .fetch_url_bytes(&url)
                                        .await
                                        .map(|b| covers::process_circle_cover_bytes(&b));
                                    (key, cov)
                                },
                                |(id, cov)| Message::CircleCoverLoaded(id, cov),
                            ));
                        }
                    }
                }
                self.more_like_artist = Some((artist_name, cover_url));
                if !tracks.is_empty() {
                    self.more_like_tracks = tracks;
                }
                Task::batch(tasks)
            }
            Message::PlayLibraryShuffle => {
                let mut pool: Vec<TrackItem> = Vec::new();
                let mut seen = HashSet::new();
                for tr in self
                    .liked_tracks
                    .iter()
                    .chain(self.selected_playlist_items.iter().map(|e| &e.track))
                    .chain(self.history.iter())
                    .chain(self.local_tracks.iter())
                {
                    if seen.insert(tr.id.clone()) {
                        pool.push(tr.clone());
                    }
                }
                if pool.is_empty() {
                    self.toast = Some("Añade canciones o playlists para reproducir en aleatorio.".into());
                    return Task::none();
                }
                self.update(Message::PlayShuffled(pool))
            }
            Message::ClickRecentSearch(item) => {
                if item.kind == "artist" {
                    return self.update(Message::OpenArtist(item.id, item.label, item.cover_url));
                }
                self.search_query = item.label;
                self.palette_open = true;
                self.update(Message::SubmitSearch)
            }
            Message::ShortcutSpace => {
                if !self.palette_open
                    && !self.settings_open
                    && !self.import_open
                    && !self.create_playlist_open
                    && !matches!(self.screen, Screen::Library | Screen::PlaylistDetail)
                {
                    return self.update(Message::TogglePlayPause);
                }
                Task::none()
            }
            Message::ShortcutLyrics => {
                if !self.palette_open && !self.settings_open && !self.import_open {
                    let target = if self.screen == Screen::Lyrics {
                        self.prev_screen
                    } else {
                        Screen::Lyrics
                    };
                    return self.update(Message::Navigate(target));
                }
                Task::none()
            }
            Message::ShortcutSlash => {
                if !self.palette_open && !self.settings_open && !self.import_open {
                    return self.update(Message::FocusSearch);
                }
                Task::none()
            }
            Message::EntityCoverLoaded(id, cov) => {
                if let Some(c) = cov {
                    if self.entity_covers.len() >= 36 {
                        let keep_rel = self.screen == Screen::Artist;
                        let evict_key = self
                            .entity_covers
                            .keys()
                            .find(|k| !(keep_rel && k.starts_with("rel:")))
                            .or_else(|| self.entity_covers.keys().next())
                            .cloned();
                        if let Some(k) = evict_key {
                            self.entity_covers.remove(&k);
                        }
                    }
                    self.entity_covers.insert(id, c.handle);
                }
                Task::none()
            }
            Message::PlayArtistTop(name) => {
                self.palette_open = false;
                let matching: Vec<TrackItem> = self
                    .search_results
                    .iter()
                    .filter(|t| t.artist.to_lowercase().contains(&name.to_lowercase()))
                    .cloned()
                    .collect();
                if !matching.is_empty() {
                    return self.update(Message::PlayFromList(matching, 0));
                }
                if !self.search_results.is_empty() {
                    return self.update(Message::PlayFromList(self.search_results.clone(), 0));
                }
                Task::none()
            }
            Message::LinkInputChanged(s) => {
                self.link_input = s;
                Task::none()
            }
            Message::SubmitLink => {
                let url = self.link_input.trim().to_string();
                if url.is_empty() {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.searching = true;
                self.toast = Some("Analizando enlace…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.resolve_link(&url).await
                    },
                    Message::LinkResolved,
                )
            }
            Message::LinkResolved(res) => {
                self.searching = false;
                match res {
                    Ok(items) if !items.is_empty() => {
                        self.toast = Some(format!("{} canción(es) obtenidas del enlace", items.len()));
                        let prefetch = self.prefetch_covers(&items);
                        self.search_results = items.clone();
                        self.screen = Screen::Search;
                        self.queue = items;
                        self.queue_index = Some(0);
                        Task::batch([prefetch, self.start_playing_current()])
                    }
                    Ok(_) => {
                        self.toast = Some("No se encontraron canciones en ese enlace.".into());
                        Task::none()
                    }
                    Err(e) => {
                        self.toast = Some(e);
                        Task::none()
                    }
                }
            }
            Message::PickLocalFolder => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Añadir carpeta de música")
                        .pick_folder()
                        .await
                        .map(|h| vec![h.path().to_string_lossy().into_owned()])
                        .unwrap_or_default()
                },
                Message::LocalPathsPicked,
            ),
            Message::PickLocalFiles => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Añadir archivos de música")
                        .add_filter("Audio", &["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma"])
                        .pick_files()
                        .await
                        .map(|list| list.into_iter().map(|h| h.path().to_string_lossy().into_owned()).collect())
                        .unwrap_or_default()
                },
                Message::LocalPathsPicked,
            ),
            Message::PickImportPlaylistFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Importar lista de reproducción")
                        .add_filter("Listas", &["m3u", "m3u8", "csv", "xspf", "json", "txt"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_string_lossy().into_owned())
                },
                Message::ImportFilePicked,
            ),
            Message::LocalPathsPicked(paths) => {
                if paths.is_empty() {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.toast = Some("Escaneando música añadida…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let mut added = 0usize;
                        let mut last_err = None;
                        for p in paths {
                            match api.add_local_root(&p).await {
                                Ok(()) => added += 1,
                                Err(e) => last_err = Some(e),
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(800)).await;
                        if added > 0 {
                            Ok(format!("Se añadieron {added} elemento(s) a tu biblioteca local"))
                        } else {
                            Err(last_err.unwrap_or_else(|| "No se pudo añadir la ruta".into()))
                        }
                    },
                    Message::ActionMessage,
                )
            }
            Message::ImportFilePicked(Some(path)) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.import_open = false;
                self.import_busy = true;
                self.toast = Some("Importando playlist desde archivo (puede tardar unos segundos si tiene muchas canciones)…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.import_playlist_file(&path).await
                    },
                    Message::ActionMessage,
                )
            }
            Message::ImportFilePicked(None) => Task::none(),
            Message::RemoveLocalRoot(id) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.remove_local_root(id).await?;
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        Ok("Carpeta eliminada de la biblioteca".into())
                    },
                    Message::ActionMessage,
                )
            }
            Message::RescanLocal => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.rescan_local().await?;
                        tokio::time::sleep(Duration::from_millis(700)).await;
                        Ok("Reescaneo de carpetas iniciado".into())
                    },
                    Message::ActionMessage,
                )
            }
            Message::ActionMessage(res) => {
                self.import_busy = false;
                match res {
                    Ok(ok) => self.toast = Some(ok),
                    Err(err) => self.toast = Some(err),
                }
                self.load_all_task()
            }
            Message::NewPlaylistNameChanged(s) => {
                self.new_playlist_name = s;
                Task::none()
            }
            Message::CreatePlaylist => {
                let name = self.new_playlist_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.new_playlist_name.clear();
                self.create_playlist_open = false;
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let created = api.create_playlist(&name).await?;
                        Ok(format!("Playlist «{}» creada", created.title))
                    },
                    Message::ActionMessage,
                )
            }
            Message::SelectPlaylist(pid) => {
                self.selected_playlist_id = Some(pid.clone());
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let res = api.get_playlist_items(&pid).await;
                        (pid, res)
                    },
                    |(id, res)| Message::PlaylistItemsLoaded(id, res),
                )
            }
            Message::PlaylistItemsLoaded(pid, res) => {
                if self.selected_playlist_id.as_deref() == Some(pid.as_str()) {
                    if let Ok(items) = res {
                        let tracks: Vec<TrackItem> = items.iter().map(|e| e.track.clone()).collect();
                        let prefetch = self.prefetch_covers(&tracks);
                        self.selected_playlist_items = items;
                        return prefetch;
                    }
                }
                Task::none()
            }
            Message::DeletePlaylist(pid) => {
                self.playlists.retain(|pl| pl.id != pid);
                self.entity_covers.remove(&format!("pl:{pid}"));
                if self.selected_playlist_id.as_deref() == Some(pid.as_str()) {
                    self.selected_playlist_id = None;
                    self.selected_playlist_items.clear();
                    if self.screen == Screen::PlaylistDetail {
                        self.screen = Screen::Library;
                    }
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.delete_playlist(&pid).await?;
                        Ok("Playlist eliminada".into())
                    },
                    Message::ActionMessage,
                )
            }
            Message::AddTrackToPlaylist(pid, track) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                let title = track.title.clone();
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.add_track_to_playlist(&pid, &track).await?;
                        Ok(format!("«{title}» añadida a la playlist"))
                    },
                    Message::ActionMessage,
                )
            }
            Message::RemovePlaylistItem(pid, item_id) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                let pid_reload = pid.clone();
                Task::batch([
                    Task::perform(
                        async move {
                            let api = CoreClient::new(conn);
                            api.remove_playlist_item(&pid, &item_id).await?;
                            Ok("Canción quitada de la playlist".into())
                        },
                        Message::ActionMessage,
                    ),
                    self.update(Message::SelectPlaylist(pid_reload)),
                ])
            }
            Message::PlaySearchIndex(idx) => {
                if self.search_results.is_empty() {
                    return Task::none();
                }
                let list = self.search_results.clone();
                self.update(Message::PlayFromList(list, idx))
            }
            Message::PlayPlaylistIndex(idx) => {
                if self.selected_playlist_items.is_empty() {
                    return Task::none();
                }
                let list: Vec<TrackItem> = self
                    .selected_playlist_items
                    .iter()
                    .map(|e| e.track.clone())
                    .collect();
                self.update(Message::PlayFromList(list, idx))
            }
            Message::PlayPlaylistById(pid) => {
                if self.selected_playlist_id.as_deref() == Some(pid.as_str())
                    && !self.selected_playlist_items.is_empty()
                {
                    return self.update(Message::PlayPlaylistIndex(0));
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let items = api.get_playlist_items(&pid).await.unwrap_or_default();
                        items.into_iter().map(|e| e.track).collect::<Vec<_>>()
                    },
                    Message::PlayPlaylistLoaded,
                )
            }
            Message::PlayPlaylistLoaded(tracks) => {
                if tracks.is_empty() {
                    self.toast = Some("Esta playlist está vacía.".into());
                    return Task::none();
                }
                let pf = self.prefetch_covers(&tracks);
                Task::batch([pf, self.update(Message::PlayFromList(tracks, 0))])
            }
            Message::PlayFromList(list, idx) => {
                if list.is_empty() || idx >= list.len() {
                    return Task::none();
                }
                let flush = self.flush_current_play_stats(false);
                if self.palette_open {
                    let tr = &list[idx];
                    self.record_recent("track", &tr.title, Some(tr.id.clone()), tr.cover_url.clone());
                    self.palette_open = false;
                    self.search_query.clear();
                    self.search_debounce_ticks = 0;
                }
                let prefetch = self.prefetch_covers(&list);
                self.queue = list;
                self.queue_index = Some(idx);
                Task::batch([flush, prefetch, self.start_playing_current()])
            }
            Message::PlayQueueIndex(idx) => {
                if idx < self.queue.len() {
                    let flush = self.flush_current_play_stats(false);
                    self.queue_index = Some(idx);
                    Task::batch([flush, self.start_playing_current()])
                } else {
                    Task::none()
                }
            }
            Message::EnqueueTrack(tr) => {
                let title = tr.title.clone();
                self.queue.push(tr);
                self.toast = Some(format!("«{title}» añadida a la cola"));
                if self.queue_index.is_none() {
                    self.queue_index = Some(0);
                    return self.start_playing_current();
                }
                Task::none()
            }
            Message::ClearQueue => {
                self.queue.clear();
                self.queue_index = None;
                self.audio.stop();
                self.is_playing = false;
                self.sync_notch_visibility()
            }
            Message::ToggleQueue => {
                self.show_queue = !self.show_queue;
                if self.config.reduced_motion {
                    self.queue_anim = if self.show_queue { 1.0 } else { 0.0 };
                }
                if self.show_queue && !self.queue.is_empty() {
                    let q = self.queue.clone();
                    return self.prefetch_covers(&q);
                }
                Task::none()
            }
            Message::AudioLoaded(id, res) => {
                if self.current_track().map(|t| t.id.as_str()) != Some(id.as_str()) {
                    return Task::none();
                }
                self.loading_audio = false;
                match res {
                    Ok(src) => {
                        if let Some(tr) = self.current_track().cloned() {
                            self.apply_remembered_sound_for_track(&tr);
                        }
                        self.audio.play(src, self.config.volume, self.config.speed);
                        if let Some(&(start_s, _)) = self.config.track_trims.get(&id) {
                            if start_s > 0 {
                                self.audio.seek_ms((start_s as u64) * 1000);
                            }
                        }
                        self.is_playing = true;
                        self.toast = None;

                        // Silently prefetch the NEXT song in the queue so skipping/advancing is instant (<40 ms)!
                        if let (Some(idx), Some(conn)) = (self.queue_index, self.core_conn.clone()) {
                            if let Some(next_tr) = self.queue.get(idx + 1).cloned() {
                                if next_tr.source != crate::api::TrackSource::Local {
                                    return Task::perform(
                                        async move {
                                            let api = CoreClient::new(conn);
                                            let _ = api.fetch_audio(&next_tr).await;
                                        },
                                        |_| Message::Noop,
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => {
                        self.is_playing = false;
                        self.toast = Some(e);
                    }
                }
                Task::none()
            }
            Message::CoverLoaded(id, cov) => {
                if let Some(c) = cov {
                    self.make_room_for_cover(&id);
                    self.cover_cache.insert(id.clone(), c.handle.clone());
                    self.cover_colors.insert(id.clone(), c.accent);
                    if self.current_track().map(|t| t.id.as_str()) == Some(id.as_str()) {
                        self.current_cover = Some(c.handle);
                    }
                } else {
                    self.cover_requested.remove(&id);
                }
                Task::none()
            }
            Message::BatchCoverLoaded(id, cov) => {
                self.make_room_for_cover(&id);
                self.cover_cache.insert(id.clone(), cov.handle.clone());
                self.cover_colors.insert(id.clone(), cov.accent);
                if self.current_track().map(|t| t.id.as_str()) == Some(id.as_str())
                    && self.current_cover.is_none()
                {
                    self.current_cover = Some(cov.handle);
                }
                Task::none()
            }
            Message::LyricsLoaded(id, res) => {
                if self.current_track().map(|t| t.id.as_str()) == Some(id.as_str()) {
                    self.lyrics_loading = false;
                    self.lyrics = res.unwrap_or_default();
                }
                Task::none()
            }
            Message::ReloadLyrics => {
                let Some(tr) = self.current_track().cloned() else {
                    return Task::none();
                };
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.lyrics_loading = true;
                let id = tr.id.clone();
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        (id, api.fetch_lyrics(&tr).await)
                    },
                    |(id, res)| Message::LyricsLoaded(id, res),
                )
            }
            Message::TogglePlayPause => {
                self.play_pulse_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                if self.current_track().is_none() {
                    let pool = self.discover_pool();
                    if !pool.is_empty() {
                        return self.update(Message::PlayFromList(pool, 0));
                    }
                    return Task::none();
                }
                if self.loading_audio {
                    return Task::none();
                }
                let snap = self.audio.snapshot();
                if self.is_playing {
                    self.audio.pause();
                    self.is_playing = false;
                } else if snap.is_paused {
                    self.audio.resume();
                    self.is_playing = true;
                } else {
                    // Track was stopped/empty/failed — reload and play cleanly!
                    return self.start_playing_current();
                }
                Task::none()
            }
            Message::NextTrack => {
                if self.queue.is_empty() {
                    return Task::none();
                }
                let next = if self.config.repeat == RepeatMode::One {
                    self.queue_index
                } else if self.config.shuffle && self.queue.len() > 1 {
                    let mut rng = rand::thread_rng();
                    let cur = self.queue_index.unwrap_or(0);
                    let mut pick = rng.gen_range(0..self.queue.len());
                    if pick == cur {
                        pick = (pick + 1) % self.queue.len();
                    }
                    Some(pick)
                } else {
                    let cur = self.queue_index.unwrap_or(0);
                    if cur + 1 < self.queue.len() {
                        Some(cur + 1)
                    } else if self.config.repeat == RepeatMode::All {
                        Some(0)
                    } else {
                        None
                    }
                };
                if let Some(i) = next {
                    self.queue_index = Some(i);
                    self.start_playing_current()
                } else {
                    self.is_playing = false;
                    Task::none()
                }
            }
            Message::PrevTrack => {
                if self.position_ms > 3500 {
                    self.audio.seek_ms(0);
                    self.position_ms = 0;
                    return Task::none();
                }
                if let Some(cur) = self.queue_index {
                    if cur > 0 {
                        self.queue_index = Some(cur - 1);
                        return self.start_playing_current();
                    }
                }
                Task::none()
            }
            Message::SetTempestLayout(layout) => {
                self.look.layout = layout;
                self.look.save();
                Task::none()
            }
            Message::SkipTempestIntro => {
                self.intro = 1.0;
                Task::none()
            }
            Message::SetTempestTone(tone) => {
                self.look.tone = tone;
                self.look.save();
                Task::none()
            }
            Message::SetTempestLook(look) => {
                self.look = look;
                self.look.save();
                Task::none()
            }
            Message::PreviewTempestLook(look) => {
                self.look = look;
                Task::none()
            }
            Message::SaveTempestLook => {
                self.look.save();
                Task::none()
            }
            Message::PickWallpaper => {
                let have = if self.look.wallpaper { self.look.photos.max(1) } else { 0 };
                Task::perform(
                    async move {
                        let picked = rfd::AsyncFileDialog::new()
                            .set_title("Elige una o varias fotos")
                            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp"])
                            .pick_files()
                            .await?;
                        let paths: Vec<_> = picked.iter().map(|f| f.path().to_path_buf()).collect();
                        let done = tokio::task::spawn_blocking(move || {
                            crate::ui::tempest_look::import_wallpapers(&paths, have)
                        })
                        .await;
                        Some(done.unwrap_or_else(|_| Err("No se pudo cargar el fondo".into())))
                    },
                    Message::WallpaperChosen,
                )
            }
            Message::WallpaperChosen(result) => {
                match result {
                    Some(Ok(added)) => {
                        let have = if self.look.wallpaper { self.look.photos.max(1) } else { 0 };
                        self.look.wallpaper = true;
                        self.look.photos = have + added;
                        // Show the first of the new ones straight away.
                        self.look.photo = have;
                        self.look.wallpaper_rev = self.look.wallpaper_rev.wrapping_add(1);
                        self.wallpaper_since = std::time::Instant::now();
                        crate::ui::tempest_look::forget_thumbnails();
                        self.look.save();
                    }
                    Some(Err(e)) => self.toast = Some(e),
                    None => {}
                }
                Task::none()
            }
            Message::RemoveWallpaper => {
                crate::ui::tempest_look::delete_wallpapers();
                self.look.wallpaper = false;
                self.look.photos = 0;
                self.look.photo = 0;
                self.look.save();
                Task::none()
            }
            Message::ShowWallpaper(slot) => {
                if slot < self.look.photos.max(1) {
                    self.look.photo = slot;
                    self.look.wallpaper_rev = self.look.wallpaper_rev.wrapping_add(1);
                    self.wallpaper_since = std::time::Instant::now();
                    self.look.save();
                }
                Task::none()
            }
            Message::RemoveWallpaperAt(slot) => {
                let count = self.look.photos.max(1);
                if !self.look.wallpaper || slot >= count {
                    return Task::none();
                }
                crate::ui::tempest_look::delete_wallpaper_at(slot, count);
                self.look.photos = count - 1;
                // Keep showing the same picture when one before it goes away.
                if slot < self.look.photo {
                    self.look.photo -= 1;
                }
                self.look.photo = self.look.photo.min(self.look.photos.saturating_sub(1));
                self.look.wallpaper = self.look.photos > 0;
                self.look.wallpaper_rev = self.look.wallpaper_rev.wrapping_add(1);
                self.look.save();
                Task::none()
            }
            Message::NextWallpaper => {
                self.next_wallpaper();
                Task::none()
            }
            Message::Seek(ms) => {
                let target = ms.max(0.0) as u64;
                self.position_ms = target;
                self.lyrics_auto_idx = None;
                self.lyrics_manual_hold_ms = 0;
                self.audio.seek_ms(target);
                Task::none()
            }
            Message::SetVolume(v) => {
                let clean = v.clamp(0.0, 1.0);
                self.config.volume = clean;
                if clean > 0.02 {
                    self.vol_restore = clean;
                }
                self.audio.set_volume(self.config.volume);
                self.config.save();
                Task::none()
            }
            Message::StepVolume(delta) => {
                let next = ((self.config.volume + delta) * 20.0).round() / 20.0;
                let clean = next.clamp(0.0, 1.0);
                self.config.volume = clean;
                if clean > 0.02 {
                    self.vol_restore = clean;
                }
                self.audio.set_volume(clean);
                self.config.save();
                if !self.vol_open || self.vol_closing {
                    self.vol_open = true;
                    self.vol_closing = false;
                    self.vol_anim = if self.config.reduced_motion { 1.0 } else { self.vol_anim.max(0.01) };
                }
                if self.vol_hover_count == 0 {
                    self.vol_close_grace_ms = 900;
                }
                Task::none()
            }
            Message::ToggleMute => {
                if self.config.volume > 0.005 {
                    self.vol_restore = self.config.volume.clamp(0.1, 1.0);
                    self.config.volume = 0.0;
                } else {
                    self.config.volume = self.vol_restore.clamp(0.1, 1.0);
                }
                self.audio.set_volume(self.config.volume);
                self.config.save();
                Task::none()
            }
            Message::VolumeHoverEnter => {
                self.vol_hover_count = self.vol_hover_count.saturating_add(1);
                self.vol_close_grace_ms = 0;
                if !self.vol_open || self.vol_closing {
                    self.vol_open = true;
                    self.vol_closing = false;
                    self.vol_anim = if self.config.reduced_motion { 1.0 } else { self.vol_anim };
                }
                Task::none()
            }
            Message::VolumeHoverExit => {
                self.vol_hover_count = self.vol_hover_count.saturating_sub(1);
                if self.vol_hover_count == 0 && self.vol_open {
                    self.vol_close_grace_ms = 240;
                }
                Task::none()
            }
            Message::SetAuroraFps(fps) => {
                self.config.aurora_fps = fps;
                self.config.save();
                Task::none()
            }
            Message::SetCoverQuality(px) => {
                self.config.cover_quality_px = px;
                covers::set_cover_quality_px(px as u32);
                self.config.save();
                self.cover_cache.clear();
                self.cover_requested.clear();
                self.entity_covers.clear();
                self.circle_covers.clear();
                self.current_cover = None;
                self.toast = Some(match px {
                    128 => "Calidad de portadas: Ahorro RAM (128 px)".into(),
                    384 => "Calidad de portadas: Ultra HD (384 px)".into(),
                    _ => "Calidad de portadas: Nítida (256 px)".into(),
                });
                let pool = self.discover_pool();
                let mut tasks = vec![self.prefetch_covers(&pool)];
                // Prefetch each playlist's own first-song cover into `entity_covers["pl:{id}"]`
                if let Some(conn) = self.core_conn.clone() {
                    for pl in &self.playlists {
                        let key = format!("pl:{}", pl.id);
                        if let Some(url) = pl.cover_url.clone() {
                            if !self.entity_covers.contains_key(&key) {
                                let c = conn.clone();
                                tasks.push(Task::perform(
                                    async move {
                                        let api = CoreClient::new(c);
                                        let processed = api
                                            .fetch_url_bytes(&url)
                                            .await
                                            .map(|b| covers::process_cover_bytes(&b));
                                        (key, processed)
                                    },
                                    |(id, cov)| Message::EntityCoverLoaded(id, cov),
                                ));
                            }
                        } else {
                            self.entity_covers.remove(&key);
                        }
                    }
                }
                if !self.more_like_tracks.is_empty() {
                    let ml = self.more_like_tracks.clone();
                    tasks.push(self.prefetch_covers(&ml));
                }
                if let Some(cur) = self.current_track().cloned() {
                    tasks.push(self.prefetch_covers(&[cur]));
                }
                Task::batch(tasks)
            }
            Message::SetGraphicsBackend(bk) => {
                self.config.graphics_backend = bk;
                self.config.save();
                self.toast = Some(format!(
                    "Motor gráfico «{}» guardado — reinicia Vortex para aplicarlo",
                    bk.label()
                ));
                Task::none()
            }
            Message::SetSpeed(sp) => {
                let rate = ((sp.clamp(0.5, 2.0) * 20.0).round() / 20.0).clamp(0.5, 2.0);
                self.config.speed = rate;
                if self.config.pitch_linked {
                    self.config.pitch_semitones = linked_pitch_for_rate(rate);
                }
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::ToggleShuffle => {
                self.config.shuffle = !self.config.shuffle;
                self.config.save();
                Task::none()
            }
            Message::CycleRepeat => {
                self.config.repeat = match self.config.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                self.config.save();
                Task::none()
            }
            Message::ToggleLike(tr) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                let already = self.liked_ids.contains(&tr.id);
                if already {
                    self.liked_ids.remove(&tr.id);
                    self.liked_tracks.retain(|t| t.id != tr.id);
                } else {
                    self.liked_ids.insert(tr.id.clone());
                    self.liked_tracks.insert(0, tr.clone());
                    self.heart_pop_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        if already {
                            api.unlike_track(&tr.id).await?;
                            Ok("Quitada de Me gusta".into())
                        } else {
                            api.like_track(&tr).await?;
                            Ok("Añadida a Me gusta".into())
                        }
                    },
                    Message::ActionMessage,
                )
            }
            Message::ToggleEq => {
                self.config.eq_enabled = !self.config.eq_enabled;
                if !self.config.eq_enabled {
                    self.eq_bypass = false;
                }
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::SetEqBand(idx, db) => {
                if idx < 10 {
                    let clean = ((db.clamp(-12.0, 12.0) * 2.0).round() * 0.5).clamp(-12.0, 12.0);
                    let val = if clean.abs() < 0.05 { 0.0 } else { clean };
                    self.config.eq_bands[idx] = val;
                    self.eq_display_gains[idx] = val;
                    self.config.eq_preset = self.infer_eq_preset_name(&self.config.eq_bands);
                    self.config.eq_enabled = true;
                    self.eq_bypass = false;
                    if let Some(tr) = self.current_track().cloned() {
                        if self.config.eq_by_track.contains_key(&tr.id) {
                            self.config.eq_by_track.insert(tr.id.clone(), self.config.eq_bands);
                        }
                        let ak = tr.artist.trim().to_lowercase();
                        if self.config.eq_by_artist.contains_key(&ak) {
                            self.config.eq_by_artist.insert(ak, self.config.eq_bands);
                        }
                    }
                    self.sync_audio_dsp();
                    self.config.save();
                }
                Task::none()
            }
            Message::ApplyEqPreset(name, bands) => {
                self.config.eq_preset = name;
                self.config.eq_bands = bands;
                let active = bands.iter().any(|&g| g.abs() > 0.05);
                self.config.eq_enabled = active;
                self.eq_bypass = false;
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::ToggleSoundPopover => {
                if self.sound_open && !self.sound_closing {
                    self.eq_bypass = false;
                    self.eq_naming_preset = false;
                    self.audio.eq.set_bypass(false);
                    if self.config.reduced_motion {
                        self.sound_open = false;
                        self.sound_closing = false;
                    } else {
                        self.sound_closing = true;
                    }
                } else {
                    self.sound_open = true;
                    self.sound_closing = false;
                    self.track_menu = None;
                    self.palette_open = false;
                    self.sound_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                    self.sound_width_anim = if self.sound_tab == SoundTab::Eq { 476.0 } else { 426.0 };
                }
                Task::none()
            }
            Message::CloseSoundPopover => {
                self.eq_bypass = false;
                self.eq_naming_preset = false;
                self.audio.eq.set_bypass(false);
                if self.config.reduced_motion {
                    self.sound_open = false;
                    self.sound_closing = false;
                } else if self.sound_open {
                    self.sound_closing = true;
                }
                Task::none()
            }
            Message::SelectSoundTab(tab) => {
                if tab != self.sound_tab {
                    let idx = |t: SoundTab| match t {
                        SoundTab::Eq => 0i8,
                        SoundTab::Speed => 1,
                        SoundTab::Space => 2,
                        SoundTab::Sleep => 3,
                        SoundTab::Moments => 4,
                    };
                    self.sound_tab_dir = if idx(tab) > idx(self.sound_tab) { 1 } else { -1 };
                    self.sound_tab_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.sound_tab = tab;
                if tab != SoundTab::Eq && self.eq_bypass {
                    self.eq_bypass = false;
                    self.audio.eq.set_bypass(false);
                }
                Task::none()
            }
            Message::ToggleEqAutoGain => {
                self.config.eq_auto_gain = !self.config.eq_auto_gain;
                self.audio.eq.set_auto_gain(self.config.eq_auto_gain);
                self.config.save();
                Task::none()
            }
            Message::ToggleEqBypass => {
                self.eq_bypass = !self.eq_bypass;
                self.audio.eq.set_bypass(self.eq_bypass);
                Task::none()
            }
            Message::SelectEqPreset(name) => {
                let found = EQ_PRESETS
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, g)| *g)
                    .or_else(|| {
                        self.config
                            .eq_custom_presets
                            .iter()
                            .find(|c| c.name == name)
                            .map(|c| c.gains)
                    });
                if let Some(gains) = found {
                    self.config.eq_preset = name;
                    self.config.eq_bands = gains;
                    self.config.eq_enabled = true;
                    self.eq_bypass = false;
                    if let Some(tr) = self.current_track().cloned() {
                        if self.config.eq_by_track.contains_key(&tr.id) {
                            self.config.eq_by_track.insert(tr.id.clone(), gains);
                        }
                        let ak = tr.artist.trim().to_lowercase();
                        if self.config.eq_by_artist.contains_key(&ak) {
                            self.config.eq_by_artist.insert(ak, gains);
                        }
                    }
                    self.sync_audio_dsp();
                    self.config.save();
                }
                Task::none()
            }
            Message::StartNamingEqPreset => {
                self.eq_naming_preset = true;
                self.eq_preset_draft.clear();
                Task::none()
            }
            Message::CancelNamingEqPreset => {
                self.eq_naming_preset = false;
                self.eq_preset_draft.clear();
                Task::none()
            }
            Message::EqPresetDraftChanged(s) => {
                self.eq_preset_draft = s.chars().take(32).collect();
                Task::none()
            }
            Message::SaveCustomEqPreset => {
                let clean = self.eq_preset_draft.trim().to_string();
                if !clean.is_empty() {
                    let taken = EQ_PRESETS.iter().any(|(n, _)| n.eq_ignore_ascii_case(&clean))
                        || self
                            .config
                            .eq_custom_presets
                            .iter()
                            .any(|c| c.name.eq_ignore_ascii_case(&clean));
                    if !taken {
                        self.config.eq_custom_presets.push(CustomEqPreset {
                            name: clean.clone(),
                            gains: self.config.eq_bands,
                        });
                        self.config.eq_preset = clean.clone();
                        self.config.save();
                        self.toast = Some(format!("Preajuste «{clean}» guardado"));
                    } else {
                        self.toast = Some("Ya existe un preajuste con ese nombre".into());
                    }
                }
                self.eq_naming_preset = false;
                self.eq_preset_draft.clear();
                Task::none()
            }
            Message::DeleteCustomEqPreset(name) => {
                self.config.eq_custom_presets.retain(|c| c.name != name);
                if self.config.eq_preset == name {
                    self.config.eq_preset = self.infer_eq_preset_name(&self.config.eq_bands);
                }
                self.config.save();
                Task::none()
            }
            Message::ToggleRememberEqTrack => {
                if let Some(tr) = self.current_track().cloned() {
                    if self.config.eq_by_track.remove(&tr.id).is_none() {
                        self.config.eq_by_track.insert(tr.id, self.config.eq_bands);
                    }
                    self.config.save();
                }
                Task::none()
            }
            Message::ToggleRememberEqArtist => {
                if let Some(tr) = self.current_track().cloned() {
                    let ak = tr.artist.trim().to_lowercase();
                    if !ak.is_empty() {
                        if self.config.eq_by_artist.remove(&ak).is_none() {
                            self.config.eq_by_artist.insert(ak, self.config.eq_bands);
                        }
                        self.config.save();
                    }
                }
                Task::none()
            }
            Message::ApplyTempoPreset(id) => {
                if let Some(pr) = TEMPO_PRESETS.iter().find(|p| p.id == id) {
                    self.config.speed = pr.rate;
                    self.config.pitch_semitones = pr.pitch_semitones;
                    self.config.pitch_linked = pr.pitch_linked;
                    match pr.reverb {
                        Some(lvl) => {
                            self.config.reverb_enabled = true;
                            self.config.reverb_level = lvl;
                        }
                        None => {
                            self.config.reverb_enabled = false;
                        }
                    }
                    self.sync_audio_dsp();
                    self.config.save();
                }
                Task::none()
            }
            Message::SetPitchSemitones(st) => {
                let clean = ((st.clamp(-12.0, 12.0) * 2.0).round() * 0.5).clamp(-12.0, 12.0);
                self.config.pitch_semitones = if clean.abs() < 0.05 { 0.0 } else { clean };
                if self.config.pitch_linked {
                    self.config.speed = 2.0_f32.powf(self.config.pitch_semitones / 12.0).clamp(0.5, 2.0);
                }
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::TogglePitchLinked => {
                self.config.pitch_linked = !self.config.pitch_linked;
                if self.config.pitch_linked {
                    self.config.pitch_semitones = linked_pitch_for_rate(self.config.speed);
                }
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::ToggleKeepSpeedAcrossTracks => {
                self.config.keep_speed_across_tracks = !self.config.keep_speed_across_tracks;
                self.config.save();
                Task::none()
            }
            Message::ToggleReverb => {
                self.config.reverb_enabled = !self.config.reverb_enabled;
                if self.config.reverb_enabled && self.config.reverb_level < 0.1 {
                    self.config.reverb_level = 0.4;
                }
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::SetReverbLevel(lvl) => {
                self.config.reverb_level = lvl.clamp(0.05, 1.0);
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::ToggleRememberTempoTrack => {
                if let Some(tr) = self.current_track().cloned() {
                    if self.config.tempo_by_track.remove(&tr.id).is_none() {
                        self.config.tempo_by_track.insert(
                            tr.id,
                            TempoProfile {
                                rate: self.config.speed,
                                pitch_semitones: self.config.pitch_semitones,
                                pitch_linked: self.config.pitch_linked,
                                reverb_enabled: self.config.reverb_enabled,
                                reverb_level: self.config.reverb_level,
                            },
                        );
                    }
                    self.config.save();
                }
                Task::none()
            }
            Message::ToggleRememberTempoArtist => {
                if let Some(tr) = self.current_track().cloned() {
                    let ak = tr.artist.trim().to_lowercase();
                    if !ak.is_empty() {
                        if self.config.tempo_by_artist.remove(&ak).is_none() {
                            self.config.tempo_by_artist.insert(
                                ak,
                                TempoProfile {
                                    rate: self.config.speed,
                                    pitch_semitones: self.config.pitch_semitones,
                                    pitch_linked: self.config.pitch_linked,
                                    reverb_enabled: self.config.reverb_enabled,
                                    reverb_level: self.config.reverb_level,
                                },
                            );
                        }
                        self.config.save();
                    }
                }
                Task::none()
            }
            Message::ToggleMovingSound => {
                self.config.moving_enabled = !self.config.moving_enabled;
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::SetMovingPreset(pr) => {
                self.config.moving_preset = pr;
                self.config.moving_enabled = true;
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::SetMovingSpeed(sp) => {
                self.config.moving_speed = sp;
                self.config.moving_enabled = true;
                self.sync_audio_dsp();
                self.config.save();
                Task::none()
            }
            Message::ArmSleepTimer(target) => {
                self.sleep_target = Some(target);
                self.sleep_deadline = match target {
                    SleepTarget::Minutes(m) => {
                        Some(std::time::Instant::now() + Duration::from_secs((m as u64) * 60))
                    }
                    _ => None,
                };
                self.audio.eq.set_sleep_fade(1.0);
                Task::none()
            }
            Message::CancelSleepTimer => {
                self.sleep_target = None;
                self.sleep_deadline = None;
                self.audio.eq.set_sleep_fade(1.0);
                Task::none()
            }
            Message::SleepCustomInputChanged(v) => {
                self.sleep_custom_input = v.chars().filter(|c| c.is_ascii_digit()).take(3).collect();
                Task::none()
            }
            Message::SubmitCustomSleepTimer => {
                if let Ok(m) = self.sleep_custom_input.trim().parse::<u32>() {
                    if (1..=720).contains(&m) {
                        self.sleep_custom_input.clear();
                        return self.update(Message::ArmSleepTimer(SleepTarget::Minutes(m)));
                    }
                }
                Task::none()
            }
            Message::AddMoment => {
                if let Some(tr) = self.current_track().cloned() {
                    let entry = self.config.track_moments.entry(tr.id).or_default();
                    let n = entry.len() + 1;
                    let id = format!("m_{}_{}", self.position_ms, n);
                    entry.push(TrackMoment {
                        id,
                        position_ms: self.position_ms,
                        label: format!("Momento {n}"),
                    });
                    self.config.save();
                }
                Task::none()
            }
            Message::JumpToMoment(pos_ms) => {
                self.position_ms = pos_ms;
                self.audio.seek_ms(pos_ms);
                Task::none()
            }
            Message::RemoveMoment(id) => {
                if let Some(tr) = self.current_track().cloned() {
                    if let Some(list) = self.config.track_moments.get_mut(&tr.id) {
                        list.retain(|m| m.id != id);
                    }
                    self.config.save();
                }
                Task::none()
            }
            Message::SetTheme(id) => {
                self.config.theme = id;
                self.config.save();
                Task::none()
            }
            Message::SetThemeMode(m) => {
                self.config.mode = m;
                self.config.save();
                Task::none()
            }
            Message::SetVisualStyle(st) => {
                if st != VisualStyle::Classic && !self.styles_pack_installed {
                    self.toast = Some("Descarga el Pack de Estilos opcional en Temas para usar este acabado.".into());
                    return Task::none();
                }
                self.config.visual_style = st;
                self.config.save();
                Task::none()
            }
            Message::DownloadStylesPack => {
                if self.styles_pack_busy {
                    return Task::none();
                }
                let Some(c) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.styles_pack_busy = true;
                self.toast = Some("Descargando Pack de Estilos desde GitHub…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        api.download_styles_pack().await
                    },
                    Message::StylesPackDownloaded,
                )
            }
            Message::StylesPackDownloaded(res) => {
                self.styles_pack_busy = false;
                match res {
                    Ok(()) => {
                        self.styles_pack_installed = true;
                        self.toast = Some("Pack de Estilos instalado — ya puedes usar Liquid Glass, Glow, Aura, Arcade y 10 colores extra.".into());
                    }
                    Err(e) => {
                        self.toast = Some(format!("No se pudo descargar el Pack de Estilos: {e}"));
                    }
                }
                Task::none()
            }
            Message::UninstallStylesPack => {
                CoreClient::uninstall_styles_pack();
                self.styles_pack_installed = false;
                self.config.visual_style = VisualStyle::Classic;
                if matches!(self.config.home_layout, HomeLayout::Aura | HomeLayout::Arcade) {
                    self.config.home_layout = HomeLayout::Classic;
                }
                if self.config.theme.is_pack_color() {
                    self.config.theme = ThemeId::Violet;
                }
                self.config.save();
                self.toast = Some("Pack de Estilos desinstalado (modo ligero restaurado).".into());
                Task::none()
            }
            Message::OpenExternalUrl(url) => {
                #[cfg(windows)]
                {
                    let _ = std::process::Command::new(system32("cmd.exe"))
                        .args(["/C", "start", "", &url])
                        .spawn();
                }
                Task::none()
            }
            Message::SetHomeLayout(layout) => {
                if self.config.home_layout != layout {
                    self.config.home_layout = layout;
                    self.config.save();
                    if self.screen == Screen::Home {
                        self.screen_dir = TransitionDir::Rise;
                        self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                        self.reset_scroll();
                    }
                }
                if layout == HomeLayout::Aura {
                    if let Some(hero) = self
                        .current_track()
                        .cloned()
                        .or_else(|| self.discover_pool().into_iter().next())
                    {
                        let circ_key = format!("trk:{}", hero.id);
                        if !self.circle_covers.contains_key(&circ_key) {
                            if let Some(c) = self.core_conn.clone() {
                                return Task::perform(
                                    async move {
                                        let api = CoreClient::new(c);
                                        let cov = match api.fetch_cover_bytes(&hero).await {
                                            Some(b) => tokio::task::spawn_blocking(move || {
                                                covers::process_circle_cover_bytes(&b)
                                            })
                                            .await
                                            .ok(),
                                            None => None,
                                        };
                                        (circ_key, cov)
                                    },
                                    |(id, cov)| Message::CircleCoverLoaded(id, cov),
                                );
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::SetCustomAccent(rgb) => {
                self.config.custom_accent = rgb;
                self.config.save();
                Task::none()
            }
            Message::DownloadTool(name) => {
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.toast = Some(format!("Descargando {name} desde su fuente oficial…"));
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.download_tool(&name).await?;
                        Ok(format!("Descarga de {name} iniciada en segundo plano"))
                    },
                    Message::ActionMessage,
                )
            }
            Message::WindowDrag => {
                if let Some(id) = self.main_window {
                    window::drag(id)
                } else {
                    Task::none()
                }
            }
            Message::WindowMinimize => {
                if let Some(id) = self.main_window {
                    self.main_focused = false;
                    let notch_task = self.sync_notch_visibility();
                    Task::batch([window::minimize(id, true), notch_task])
                } else {
                    Task::none()
                }
            }
            Message::WindowToggleMaximize => {
                if let Some(id) = self.main_window {
                    window::toggle_maximize(id)
                } else {
                    Task::none()
                }
            }
            Message::WindowClose => {
                if let Some(id) = self.main_window {
                    window::close(id)
                } else {
                    iced::exit()
                }
            }
            Message::WindowClosed(id) => {
                if self.main_window == Some(id) {
                    return iced::exit();
                }
                if self.notch_window == Some(id) {
                    self.notch_window = None;
                }
                Task::none()
            }
            Message::WindowFocused(id, focused) => {
                if self.main_window == Some(id) {
                    if focused {
                        apply_windows_rounded_corners();
                    }
                    if self.main_focused != focused {
                        self.main_focused = focused;
                        return self.sync_notch_visibility();
                    }
                }
                Task::none()
            }
            Message::WindowResized(id, width, height) => {
                if self.main_window == Some(id) && width > 300.0 {
                    self.main_width = width;
                    self.main_height = height.max(300.0);
                    apply_windows_rounded_corners();
                }
                Task::none()
            }
            Message::CursorMoved(pos) => {
                self.cursor_pos = pos;
                Task::none()
            }
            Message::Noop => Task::none(),
            Message::OpenMix(num, title, subtitle, tracks) => {
                self.track_menu = None;
                self.playlist_filter.clear();
                if self.screen != Screen::MixDetail {
                    self.prev_screen = self.screen;
                    self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                }
                self.screen = Screen::MixDetail;
                self.reset_scroll();
                let pf = self.prefetch_covers(&tracks);
                let data = MixPageData {
                    num,
                    title,
                    subtitle,
                    tracks,
                };
                self.push_nav(NavEntry::Mix(data.clone()));
                self.mix_page = data;
                pf
            }
            Message::OpenTrackMenu { track, playlist_ctx } => {
                self.menu_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.track_note_draft = self
                    .config
                    .track_notes
                    .get(&track.id)
                    .cloned()
                    .unwrap_or_default();
                let (ts, te) = self
                    .config
                    .track_trims
                    .get(&track.id)
                    .copied()
                    .unwrap_or((0, 0));
                self.trim_start_draft = if ts > 0 { ts.to_string() } else { String::new() };
                self.trim_end_draft = if te > 0 { te.to_string() } else { String::new() };
                self.playlist_picker_filter.clear();
                self.track_menu = Some(TrackMenuState {
                    track,
                    playlist_ctx,
                    pos: self.cursor_pos,
                    sub: TrackMenuSub::Main,
                });
                Task::none()
            }
            Message::CloseTrackMenu => {
                self.track_menu = None;
                Task::none()
            }
            Message::ContextMenuSub(sub) => {
                if let Some(m) = self.track_menu.as_mut() {
                    m.sub = sub;
                }
                Task::none()
            }
            Message::PlayTrackNext(tr) => {
                self.track_menu = None;
                let title = tr.title.clone();
                if self.queue.is_empty() {
                    self.queue.push(tr);
                    self.queue_index = Some(0);
                    self.toast = Some(format!("Reproduciendo «{title}»"));
                    return self.start_playing_current();
                }
                let insert_at = self.queue_index.map(|i| (i + 1).min(self.queue.len())).unwrap_or(0);
                self.queue.insert(insert_at, tr);
                self.toast = Some(format!("«{title}» sonará a continuación"));
                Task::none()
            }
            Message::EnqueueTrackAndClose(tr) => {
                self.track_menu = None;
                self.update(Message::EnqueueTrack(tr))
            }
            Message::StartTrackRadio(tr) => {
                self.track_menu = None;
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.toast = Some(format!("Iniciando radio desde «{}»…", tr.title));
                let seed_id = tr.id.clone();
                let title = tr.title.clone();
                let first = tr.clone();
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let mut list = vec![first];
                        if !seed_id.starts_with("local:") && !seed_id.starts_with("sc:") {
                            let more = api.fetch_more_like(&seed_id, "").await;
                            for m in more {
                                if !list.iter().any(|x| x.id == m.id) {
                                    list.push(m);
                                }
                            }
                        } else if let Ok(more) = api.search_youtube(&title).await {
                            for m in more.into_iter().take(12) {
                                if !list.iter().any(|x| x.id == m.id) {
                                    list.push(m);
                                }
                            }
                        }
                        (title, list)
                    },
                    |(t, list)| Message::TrackRadioLoaded(t, list),
                )
            }
            Message::TrackRadioLoaded(title, list) => {
                if list.is_empty() {
                    self.toast = Some("No se pudieron cargar canciones para la radio.".into());
                    return Task::none();
                }
                self.toast = Some(format!("Radio iniciada desde «{title}» ({} pistas)", list.len()));
                self.update(Message::PlayFromList(list, 0))
            }
            Message::AddTrackToPlaylistFromMenu(pid, tr) => {
                self.track_menu = None;
                self.update(Message::AddTrackToPlaylist(pid, tr))
            }
            Message::ShareTrack(tr) => {
                self.track_menu = None;
                let msg = crate::share::format_track_share_message(&tr);
                self.toast = Some("Compartido copiado al portapapeles".into());
                iced::clipboard::write(msg)
            }
            Message::OpenArtistFromMenu(artist, cover) => {
                self.track_menu = None;
                let primary = artist
                    .split(&[',', '&'][..])
                    .next()
                    .unwrap_or(&artist)
                    .trim()
                    .to_string();
                self.update(Message::OpenArtist(None, primary, cover))
            }
            Message::NavigateFromMenu(scr) => {
                self.track_menu = None;
                self.update(Message::Navigate(scr))
            }
            Message::OpenTrackLyrics(tr) => {
                self.track_menu = None;
                let already = self.current_track().map(|c| c.id == tr.id).unwrap_or(false);
                if already {
                    return self.update(Message::Navigate(Screen::Lyrics));
                }
                let play = self.update(Message::PlayFromList(vec![tr], 0));
                let nav = self.update(Message::Navigate(Screen::Lyrics));
                Task::batch([play, nav])
            }
            Message::ChooseTrackSource(tr) => {
                self.track_menu = None;
                self.palette_open = true;
                self.palette_filter = PaletteFilter::Songs;
                self.search_query = format!("{} {}", tr.artist, tr.title);
                self.update(Message::SubmitSearch)
            }
            Message::SaveTrackToFile(tr) => {
                self.track_menu = None;
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                let safe_name: String = format!("{} - {}", tr.artist, tr.title)
                    .chars()
                    .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                    .collect();
                self.toast = Some(format!("Preparando descarga de «{}»…", tr.title));
                Task::perform(
                    async move {
                        let picked = rfd::AsyncFileDialog::new()
                            .set_title("Guardar canción como archivo")
                            .set_file_name(format!("{safe_name}.m4a"))
                            .save_file()
                            .await;
                        let Some(dest) = picked else {
                            return Ok("Guardado cancelado".into());
                        };
                        let api = CoreClient::new(conn);
                        match api.fetch_audio(&tr).await? {
                            AudioSource::Bytes(bytes) => {
                                std::fs::write(dest.path(), bytes)
                                    .map_err(|e| format!("No se pudo guardar el archivo: {e}"))?;
                            }
                            AudioSource::File(src) => {
                                std::fs::copy(&src, dest.path())
                                    .map_err(|e| format!("No se pudo copiar el archivo: {e}"))?;
                            }
                        }
                        Ok(format!("Guardada en {}", dest.file_name()))
                    },
                    Message::ActionMessage,
                )
            }
            Message::ToggleLikeTrackFromMenu(tr) => {
                self.track_menu = None;
                let was_liked = self.liked_ids.contains(&tr.id);
                let t = self.update(Message::ToggleLike(tr.clone()));
                self.toast = Some(if was_liked {
                    format!("Quitada de Me gusta: «{}»", tr.title)
                } else {
                    format!("Guardada en Me gusta: «{}»", tr.title)
                });
                t
            }
            Message::ToggleDislikeTrack(tr) => {
                self.track_menu = None;
                if let Some(pos) = self.config.disliked_ids.iter().position(|id| id == &tr.id) {
                    self.config.disliked_ids.remove(pos);
                    self.config.save();
                    self.toast = Some(format!("Quitado «No me gusta» en «{}»", tr.title));
                    Task::none()
                } else {
                    self.config.disliked_ids.push(tr.id.clone());
                    self.config.save();
                    self.toast = Some(format!("Marcada como «No me gusta»: {}", tr.title));
                    if self.current_track().map(|c| c.id == tr.id).unwrap_or(false) {
                        return self.update(Message::NextTrack);
                    }
                    Task::none()
                }
            }
            Message::RemovePlaylistItemFromMenu(pid, item_id) => {
                self.track_menu = None;
                self.update(Message::RemovePlaylistItem(pid, item_id))
            }
            Message::TrackNoteDraftChanged(s) => {
                self.track_note_draft = s;
                Task::none()
            }
            Message::SaveTrackNote => {
                if let Some(ctx) = self.track_menu.take() {
                    let note = self.track_note_draft.trim().to_string();
                    if note.is_empty() {
                        self.config.track_notes.remove(&ctx.track.id);
                        self.toast = Some("Nota eliminada".into());
                    } else {
                        self.config.track_notes.insert(ctx.track.id, note);
                        self.toast = Some("Nota guardada".into());
                    }
                    self.config.save();
                }
                Task::none()
            }
            Message::TrimStartChanged(s) => {
                self.trim_start_draft = s.chars().filter(|c| c.is_ascii_digit()).collect();
                Task::none()
            }
            Message::TrimEndChanged(s) => {
                self.trim_end_draft = s.chars().filter(|c| c.is_ascii_digit()).collect();
                Task::none()
            }
            Message::SaveTrackTrim => {
                if let Some(ctx) = self.track_menu.take() {
                    let s: u32 = self.trim_start_draft.trim().parse().unwrap_or(0);
                    let e: u32 = self.trim_end_draft.trim().parse().unwrap_or(0);
                    if s == 0 && e == 0 {
                        self.config.track_trims.remove(&ctx.track.id);
                        self.toast = Some("Recorte eliminado".into());
                    } else {
                        self.config.track_trims.insert(ctx.track.id, (s, e));
                        self.toast = Some(format!("Recorte guardado ({s}s inicio, {e}s final)"));
                    }
                    self.config.save();
                }
                Task::none()
            }
            Message::PlaylistPickerFilterChanged(s) => {
                self.playlist_picker_filter = s;
                Task::none()
            }
            Message::NotchHover(inside) => {
                if self.notch_expanded != inside {
                    self.notch_expanded = inside;
                    if !inside {
                        self.notch_page = NotchPage::Now;
                    }
                    return self.sync_notch_geometry();
                }
                Task::none()
            }
            Message::NotchToggleExpand => {
                if self.current_track().is_some() {
                    self.notch_expanded = !self.notch_expanded;
                    if !self.notch_expanded {
                        self.notch_page = NotchPage::Now;
                    }
                    return self.sync_notch_geometry();
                }
                self.update(Message::NotchFocusMain)
            }
            Message::NotchSetPage(page) => {
                self.notch_page = page;
                self.notch_expanded = true;
                self.sync_notch_geometry()
            }
            Message::NotchFocusMain => {
                if let Some(id) = self.main_window {
                    Task::batch([window::minimize(id, false), window::gain_focus(id)])
                } else {
                    Task::none()
                }
            }
            Message::SetNotchMode(mode) => {
                self.config.notch_mode = mode;
                self.config.save();
                self.sync_notch_visibility()
            }
            Message::SetNotchExpand(exp) => {
                self.config.notch_expand = exp;
                self.config.save();
                Task::none()
            }
            Message::SetNotchPosition(pos) => {
                self.config.notch_position = pos;
                self.config.save();
                self.sync_notch_geometry()
            }
            Message::SetNotchOffset(px) => {
                self.config.notch_offset = px;
                self.config.save();
                self.sync_notch_geometry()
            }
            Message::ToggleNotchLyrics => {
                self.config.notch_show_lyrics = !self.config.notch_show_lyrics;
                self.config.save();
                Task::none()
            }
            Message::ToggleNotchOnTop => {
                self.config.notch_always_on_top = !self.config.notch_always_on_top;
                self.config.save();
                if let Some(nid) = self.notch_window {
                    let lvl = if self.config.notch_always_on_top {
                        window::Level::AlwaysOnTop
                    } else {
                        window::Level::Normal
                    };
                    return window::change_level(nid, lvl);
                }
                Task::none()
            }
            Message::ToggleAskProfileOnLaunch => {
                self.config.ask_profile_on_launch = !self.config.ask_profile_on_launch;
                self.config.save();
                Task::none()
            }
            Message::SetLanguage(lang) => {
                self.config.language = lang;
                i18n::set_language(lang);
                self.config.save();
                self.toast = Some(match lang {
                    Language::Es => "Idioma cambiado a Español".into(),
                    Language::En => "Language switched to English".into(),
                });
                Task::none()
            }
            Message::CheckForUpdate(silent) => {
                if self.update_checking || self.update_installing {
                    return Task::none();
                }
                let Some(c) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.update_checking = true;
                if !silent {
                    self.update_status_msg = Some("Comprobando…".into());
                }
                let cur_ver = env!("CARGO_PKG_VERSION").to_string();
                Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        api.check_for_update(&cur_ver).await
                    },
                    move |res| Message::UpdateCheckFinished(silent, res),
                )
            }
            Message::UpdateCheckFinished(silent, res) => {
                self.update_checking = false;
                match res {
                    Ok(Some(info)) => {
                        let ver = info.version.clone();
                        self.update_available = Some(info);
                        self.update_status_msg = None;
                        let already_notified =
                            self.config.last_notified_update.as_deref() == Some(ver.as_str());
                        if !already_notified {
                            self.config.last_notified_update = Some(ver.clone());
                            self.config.save();
                            send_windows_update_notification(&ver, self.config.language);
                        }
                        if !already_notified || !silent {
                            self.toast = Some(match self.config.language {
                                Language::En => format!("New version Vortex v{ver} available (Settings → Updates)"),
                                Language::Es => format!("Nueva versión Vortex v{ver} disponible (Ajustes → Actualizaciones)"),
                            });
                        }
                    }
                    Ok(None) => {
                        self.update_available = None;
                        if !silent {
                            self.update_status_msg = Some("Ya tienes la última versión instalada.".into());
                            self.toast = Some("Ya tienes la última versión instalada.".into());
                        }
                    }
                    Err(e) => {
                        if !silent {
                            self.update_status_msg = Some(format!("No se pudo comprobar actualizaciones: {e}"));
                            self.toast = Some(format!("No se pudo comprobar actualizaciones: {e}"));
                        }
                    }
                }
                Task::none()
            }
            Message::InstallUpdate => {
                if self.update_installing {
                    return Task::none();
                }
                let Some(upd) = self.update_available.clone() else {
                    return Task::none();
                };
                let Some(c) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.update_installing = true;
                self.update_status_msg = Some("Descargando actualización…".into());
                self.toast = Some("Descargando actualización…".into());
                Task::perform(
                    async move {
                        let api = CoreClient::new(c);
                        api.download_and_run_update(&upd.download_url, &upd.sha256).await
                    },
                    Message::UpdateInstallFinished,
                )
            }
            Message::UpdateInstallFinished(res) => {
                self.update_installing = false;
                match res {
                    Ok(()) => {
                        self.config.save();
                        self.audio.stop();
                        iced::exit()
                    }
                    Err(e) => {
                        self.update_status_msg = Some(format!("Error al actualizar: {e}"));
                        self.toast = Some(format!("Error al actualizar: {e}"));
                        Task::none()
                    }
                }
            }
            Message::DownloadPlaylistOffline(tracks) => {
                let pending: Vec<TrackItem> = tracks
                    .into_iter()
                    .filter(|t| !self.is_track_offline(t))
                    .filter(|t| !self.offline_dl_queue.iter().any(|q| q.id == t.id))
                    .collect();
                // Already downloading: the new songs wait at the end of the queue.
                if self.offline_dl_active {
                    if !pending.is_empty() {
                        self.offline_dl_total += pending.len();
                        self.toast = Some(format!("{} canciones añadidas a la descarga", pending.len()));
                        self.offline_dl_queue.extend(pending);
                    }
                    return Task::none();
                }
                self.offline_dl_failed = 0;
                if pending.is_empty() {
                    self.toast = Some("Esta playlist ya está disponible sin conexión".into());
                    return Task::none();
                }
                self.offline_dl_total = pending.len();
                self.offline_dl_done = 0;
                self.offline_dl_queue = pending;
                self.offline_dl_active = true;
                self.toast = Some(format!(
                    "Descargando {} canciones sin conexión…",
                    self.offline_dl_total
                ));
                self.spawn_next_offline_download()
            }
            Message::OfflineTrackDownloaded(tid, res) => {
                if res.is_ok() {
                    self.offline_stems.insert(CoreClient::safe_offline_stem(&tid));
                } else {
                    self.offline_dl_failed += 1;
                }
                self.offline_dl_done += 1;
                self.spawn_next_offline_download()
            }
            Message::CancelOfflineDownloads => {
                // The song being downloaded right now still finishes.
                self.offline_dl_total = self.offline_dl_total.saturating_sub(self.offline_dl_queue.len());
                self.offline_dl_queue.clear();
                Task::none()
            }
            Message::OpenPlaylistMenu { id, title, confirm_delete } => {
                self.menu_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.track_menu = None;
                let liked = id == "liked";
                let tracks = if liked { self.liked_tracks.clone() } else { Vec::new() };
                self.playlist_menu = Some(PlaylistMenuState {
                    id: id.clone(),
                    title,
                    tracks,
                    loading: !liked,
                    confirm_delete,
                    pos: self.cursor_pos,
                });
                if liked {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                let pid = id.clone();
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        let items = api.get_playlist_items(&pid).await.unwrap_or_default();
                        items.into_iter().map(|e| e.track).collect::<Vec<_>>()
                    },
                    move |tracks| Message::PlaylistMenuLoaded(id.clone(), tracks),
                )
            }
            Message::PlaylistMenuLoaded(id, tracks) => {
                if let Some(menu) = self.playlist_menu.as_mut().filter(|m| m.id == id) {
                    menu.tracks = tracks;
                    menu.loading = false;
                }
                Task::none()
            }
            Message::ClosePlaylistMenu => {
                self.playlist_menu = None;
                Task::none()
            }
            Message::PlaylistMenuAction(action) => {
                if action == PlaylistAction::AskDelete {
                    if let Some(menu) = self.playlist_menu.as_mut() {
                        menu.confirm_delete = true;
                    }
                    return Task::none();
                }
                let Some(menu) = self.playlist_menu.take() else {
                    return Task::none();
                };
                match action {
                    PlaylistAction::Open if menu.id == "liked" => {
                        self.update(Message::SetLibraryTab(LibraryTab::Liked))
                    }
                    PlaylistAction::Open => self.update(Message::OpenPlaylist(menu.id)),
                    PlaylistAction::Delete if menu.id != "liked" => {
                        self.update(Message::DeletePlaylist(menu.id))
                    }
                    PlaylistAction::Play => self.update(Message::PlayPlaylistLoaded(menu.tracks)),
                    PlaylistAction::Shuffle => {
                        let prefetch = self.prefetch_covers(&menu.tracks);
                        Task::batch([prefetch, self.update(Message::PlayShuffled(menu.tracks))])
                    }
                    PlaylistAction::Enqueue => self.update(Message::EnqueueTracks(menu.tracks)),
                    PlaylistAction::Download => {
                        self.update(Message::DownloadPlaylistOffline(menu.tracks))
                    }
                    PlaylistAction::RemoveDownload => {
                        self.update(Message::RemovePlaylistOffline(menu.tracks))
                    }
                    PlaylistAction::Delete | PlaylistAction::AskDelete => Task::none(),
                }
            }
            Message::RemovePlaylistOffline(tracks) => {
                let ids: Vec<String> = tracks
                    .into_iter()
                    .filter(|t| t.source != crate::api::TrackSource::Local)
                    .map(|t| t.id)
                    .collect();
                CoreClient::remove_tracks_offline(&ids);
                for id in &ids {
                    self.offline_stems.remove(&CoreClient::safe_offline_stem(id));
                }
                self.toast = Some("Descargas offline eliminadas de esta playlist".into());
                Task::none()
            }
            Message::OpenProfileGate => {
                self.config.snapshot_active_profile();
                self.config.save();
                self.settings_open = false;
                self.palette_open = false;
                self.sound_open = false;
                self.profile_manage_mode = false;
                self.profile_creating = false;
                self.show_profile_gate = true;
                self.profile_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.prefetch_profile_avatars()
            }
            Message::ToggleProfileManage => {
                self.profile_manage_mode = !self.profile_manage_mode;
                Task::none()
            }
            Message::StartCreateProfile => {
                self.profile_creating = true;
                self.profile_editing_id = None;
                self.profile_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.profile_name_draft.clear();
                self.profile_avatar_url_draft = None;
                self.profile_avatar_artist_draft = None;
                self.profile_artist_query.clear();
                self.profile_artist_hits.clear();
                self.profile_artist_searching = false;
                let idx = self.config.profiles.len() % profiles::PROFILE_SWATCHES.len();
                self.profile_color_draft = profiles::PROFILE_SWATCHES[idx];
                Task::none()
            }
            Message::StartEditProfile(pid) => {
                if let Some(prof) = self.config.profiles.iter().find(|pr| pr.id == pid).cloned() {
                    self.profile_creating = true;
                    self.profile_editing_id = Some(prof.id);
                    self.profile_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                    self.profile_name_draft = prof.name;
                    self.profile_color_draft = prof.color_rgb;
                    self.profile_avatar_url_draft = prof.avatar_url;
                    self.profile_avatar_artist_draft = prof.avatar_artist;
                    self.profile_artist_query.clear();
                    self.profile_artist_hits.clear();
                    self.profile_artist_searching = false;
                    return self.prefetch_profile_avatars();
                }
                Task::none()
            }
            Message::CancelCreateProfile => {
                self.profile_creating = false;
                self.profile_editing_id = None;
                self.profile_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.profile_name_draft.clear();
                self.profile_artist_query.clear();
                self.profile_artist_hits.clear();
                self.profile_artist_searching = false;
                Task::none()
            }
            Message::ProfileNameDraftChanged(s) => {
                self.profile_name_draft = s.chars().take(24).collect();
                Task::none()
            }
            Message::ProfileColorDraftChanged(rgb) => {
                self.profile_color_draft = rgb;
                Task::none()
            }
            Message::ProfileArtistQueryChanged(q) => {
                self.profile_artist_query = q.chars().take(48).collect();
                Task::none()
            }
            Message::SearchProfileArtist => {
                let q = self.profile_artist_query.trim().to_string();
                if q.len() < 2 {
                    return Task::none();
                }
                let Some(conn) = self.core_conn.clone() else {
                    return Task::none();
                };
                self.profile_artist_searching = true;
                Task::perform(
                    async move {
                        let api = CoreClient::new(conn);
                        api.search_artists_for_avatar(&q).await
                    },
                    Message::ProfileArtistHitsLoaded,
                )
            }
            Message::ProfileArtistHitsLoaded(hits) => {
                self.profile_artist_searching = false;
                let mut tasks = Vec::new();
                if let Some(conn) = self.core_conn.clone() {
                    for h in &hits {
                        if let Some(url) = h.cover_url.as_ref() {
                            if !self.profile_avatars.contains_key(url) {
                                let c = conn.clone();
                                let u = url.clone();
                                tasks.push(Task::perform(
                                    async move {
                                        let api = CoreClient::new(c);
                                        let av = match api.fetch_url_bytes(&u).await {
                                            Some(b) => tokio::task::spawn_blocking(move || {
                                                covers::process_profile_avatar_bytes(&b)
                                            })
                                            .await
                                            .ok()
                                            .flatten(),
                                            None => None,
                                        };
                                        (u, av)
                                    },
                                    |(u, av)| Message::ProfileAvatarLoaded(u, av),
                                ));
                            }
                        }
                    }
                }
                self.profile_artist_hits = hits;
                Task::batch(tasks)
            }
            Message::PickProfileArtistAvatar(url, artist_name) => {
                self.profile_avatar_url_draft = Some(url.clone());
                self.profile_avatar_artist_draft = Some(artist_name);
                if !self.profile_avatars.contains_key(&url) {
                    if let Some(conn) = self.core_conn.clone() {
                        return Task::perform(
                            async move {
                                let api = CoreClient::new(conn);
                                let av = match api.fetch_url_bytes(&url).await {
                                    Some(b) => tokio::task::spawn_blocking(move || {
                                        covers::process_profile_avatar_bytes(&b)
                                    })
                                    .await
                                    .ok()
                                    .flatten(),
                                    None => None,
                                };
                                (url, av)
                            },
                            |(u, av)| Message::ProfileAvatarLoaded(u, av),
                        );
                    }
                }
                Task::none()
            }
            Message::ClearProfileArtistAvatar => {
                self.profile_avatar_url_draft = None;
                self.profile_avatar_artist_draft = None;
                Task::none()
            }
            Message::ProfileAvatarLoaded(url, av) => {
                if let Some(a) = av {
                    self.profile_avatars.insert(url, a);
                }
                Task::none()
            }
            Message::SubmitCreateProfile => {
                let name = self.profile_name_draft.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                if let Some(eid) = self.profile_editing_id.take() {
                    if let Some(prof) = self.config.profiles.iter_mut().find(|pr| pr.id == eid) {
                        prof.name = name;
                        prof.color_rgb = self.profile_color_draft;
                        prof.avatar_url = self.profile_avatar_url_draft.take();
                        prof.avatar_artist = self.profile_avatar_artist_draft.take();
                    }
                    self.config.save();
                    self.profile_creating = false;
                    self.profile_name_draft.clear();
                    self.profile_artist_query.clear();
                    self.profile_artist_hits.clear();
                    return self.prefetch_profile_avatars();
                }

                self.config.snapshot_active_profile();
                let new_id = format!(
                    "p-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(1)
                );
                self.config.profiles.push(UserProfile {
                    id: new_id.clone(),
                    name,
                    color_rgb: self.profile_color_draft,
                    avatar_url: self.profile_avatar_url_draft.take(),
                    avatar_artist: self.profile_avatar_artist_draft.take(),
                    theme: self.config.theme,
                    mode: self.config.mode,
                    home_layout: self.config.home_layout,
                    visual_style: self.config.visual_style,
                    custom_accent: None,
                    eq_enabled: false,
                    eq_preset: "Plano".to_string(),
                    eq_bands: [0.0; 10],
                    speed: 1.0,
                });
                self.profile_creating = false;
                self.profile_name_draft.clear();
                self.profile_artist_query.clear();
                self.profile_artist_hits.clear();
                let pf = self.prefetch_profile_avatars();
                let sel = self.update(Message::SelectProfile(new_id));
                Task::batch([pf, sel])
            }
            Message::DeleteProfile(pid) => {
                if let Some(c) = &self.core_conn {
                    c.delete_profile_data(&pid);
                }
                self.config.profiles.retain(|pr| pr.id != pid);
                self.config.ensure_default_profile();
                if self.config.profiles.is_empty() {
                    self.profile_manage_mode = false;
                }
                self.config.save();
                Task::none()
            }
            Message::SelectProfile(pid) => {
                self.config.snapshot_active_profile();
                if let Some(prof) = self.config.profiles.iter().find(|pr| pr.id == pid).cloned() {
                    self.config.active_profile_id = prof.id.clone();
                    if let Some(c) = &self.core_conn {
                        c.set_active_profile(&prof.id);
                    }
                    self.config.theme = prof.theme;
                    self.config.mode = prof.mode;
                    self.config.home_layout = prof.home_layout;
                    self.config.custom_accent = prof.custom_accent;
                    self.config.eq_enabled = prof.eq_enabled;
                    self.config.eq_preset = prof.eq_preset;
                    self.config.eq_bands = prof.eq_bands;
                    self.config.speed = prof.speed;
                    self.eq_display_gains = prof.eq_bands;
                    self.home_layout_lens_pos = prof.home_layout.index() as f32;
                    self.selected_playlist_id = None;
                    self.selected_playlist_items.clear();
                    self.sync_audio_dsp();
                    self.config.save();
                    self.toast = Some(format!("Perfil activo: {}", prof.name));
                }
                self.profile_manage_mode = false;
                self.profile_creating = false;
                self.show_profile_gate = false;
                self.screen_dir = TransitionDir::Rise;
                self.screen_anim = if self.config.reduced_motion { 1.0 } else { 0.0 };
                self.load_all_task()
            }
            Message::Tick => {
                // Only while the window is being used, so it costs nothing in the background.
                if self.look.wallpaper
                    && self.look.every > 0
                    && self.look.photos > 1
                    && self.main_focused
                    && self.wallpaper_since.elapsed().as_secs() >= u64::from(self.look.every)
                {
                    self.next_wallpaper();
                }
                // Real wall-clock dt so adaptive FPS (60 Hz active / 10 Hz calm / 4 Hz idle / 2 Hz bg)
                // keeps every animation, aurora drift, and listening stat 100% consistent!
                let now = std::time::Instant::now();
                let dt_ms = now
                    .duration_since(self.last_tick)
                    .as_millis()
                    .clamp(4, 500) as u64;
                self.last_tick = now;
                let dt_s = (dt_ms as f32) / 1000.0;

                // Keep DSP spectrum analyzer active ONLY when the EQ curve canvas is visible (0% CPU otherwise!)
                self.audio
                    .eq
                    .set_spectrum_active(self.sound_open && self.sound_tab == SoundTab::Eq);

                if self.config.aurora_enabled && !self.config.reduced_motion {
                    self.anim_phase = (self.anim_phase + dt_s) % 628.318;
                }
                if crate::ui::tempest::ENABLED {
                    // The record only turns while it can be seen.
                    if self.is_playing && self.main_focused && !self.config.reduced_motion {
                        self.disc_angle = (self.disc_angle + dt_s * 0.8) % std::f32::consts::TAU;
                    }
                    if self.intro < 1.0 {
                        // Follows the clock, but a stall while the app loads never skips it.
                        let now = std::time::Instant::now();
                        let step = self
                            .intro_last
                            .replace(now)
                            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.1));
                        self.intro = (self.intro + step / crate::ui::tempest::INTRO_SECONDS).min(1.0);
                    }
                }
                if self.config.aurora_enabled && self.config.aurora_bass_reactive && self.is_playing {
                    let target = self.audio.eq.read_bass_energy();
                    let rate = if target > self.bass_pulse { 0.38 } else { 0.14 };
                    self.bass_pulse += (target - self.bass_pulse) * rate;
                } else if self.bass_pulse > 0.001 {
                    self.bass_pulse *= 0.82;
                } else {
                    self.bass_pulse = 0.0;
                }

                // Smoothly glide active lyric highlight position & auto-scroll normal Lyrics view
                if self.lyrics_manual_hold_ms > 0 {
                    self.lyrics_manual_hold_ms =
                        self.lyrics_manual_hold_ms.saturating_sub(dt_ms as u32);
                }
                if let Some(idx) = self.active_lyric_index() {
                    let target = idx as f32;
                    if self.config.reduced_motion || (target - self.lyrics_scroll_pos).abs() > 14.0 {
                        self.lyrics_scroll_pos = target;
                    } else {
                        let k = 1.0 - (-9.5 * dt_s).exp();
                        self.lyrics_scroll_pos += (target - self.lyrics_scroll_pos) * k;
                        if (target - self.lyrics_scroll_pos).abs() < 0.002 {
                            self.lyrics_scroll_pos = target;
                        }
                    }
                    if self.screen == Screen::Lyrics
                        && self.lyrics_manual_hold_ms == 0
                        && self.lyrics_auto_idx != Some(idx)
                    {
                        self.lyrics_auto_idx = Some(idx);
                        let raw_y = self.estimate_lyric_scroll_y(idx);
                        let target_y = if self.scroll_max_y > 10.0 {
                            raw_y.clamp(0.0, self.scroll_max_y)
                        } else {
                            raw_y
                        };
                        self.scroll_target_y = target_y;
                        self.scroll_animating = true;
                    }
                } else {
                    self.lyrics_scroll_pos = 0.0;
                    self.lyrics_auto_idx = None;
                }
                if self.screen != Screen::Lyrics {
                    self.lyrics_auto_idx = None;
                }

                // Exact Nuvo 60 FPS motion suite (`motion.ts`: 240ms popovers, 260ms pages, sliding Lens pills!)
                let rm = self.config.reduced_motion;
                motion::advance_01(&mut self.screen_anim, 260.0, rm);
                // Exact Nuvo `Popover.module.css`: 480ms bottom-up shell-in, 160ms collapse shell-out!
                if self.sound_open {
                    if self.sound_closing {
                        if rm {
                            self.sound_anim = 0.0;
                            self.sound_open = false;
                            self.sound_closing = false;
                        } else {
                            let step_dt = (dt_ms as f32).clamp(1.0, 34.0);
                            self.sound_anim = (self.sound_anim - step_dt / 180.0).max(0.0);
                            if self.sound_anim <= 0.001 {
                                self.sound_open = false;
                                self.sound_closing = false;
                            }
                        }
                    } else {
                        motion::advance_01_dt(&mut self.sound_anim, dt_ms as f32, 320.0, rm);
                    }
                    motion::advance_01_dt(&mut self.sound_tab_anim, dt_ms as f32, 210.0, rm);
                }
                // Hover vertical Volume popover animation + 240 ms hover grace timer
                if self.vol_open {
                    if self.vol_hover_count == 0 && self.vol_close_grace_ms > 0 {
                        self.vol_close_grace_ms = self.vol_close_grace_ms.saturating_sub(dt_ms as u16);
                        if self.vol_close_grace_ms == 0 {
                            self.vol_closing = true;
                        }
                    }
                    if self.vol_closing {
                        if rm {
                            self.vol_anim = 0.0;
                            self.vol_open = false;
                            self.vol_closing = false;
                        } else {
                            let step_dt = (dt_ms as f32).clamp(1.0, 34.0);
                            self.vol_anim = (self.vol_anim - step_dt / 140.0).max(0.0);
                            if self.vol_anim <= 0.001 {
                                self.vol_open = false;
                                self.vol_closing = false;
                            }
                        }
                    } else {
                        motion::advance_01_dt(&mut self.vol_anim, dt_ms as f32, 220.0, rm);
                    }
                }
                motion::advance_01(&mut self.palette_anim, 200.0, rm);
                motion::advance_01(&mut self.settings_anim, 220.0, rm);
                motion::advance_01(&mut self.menu_anim, 170.0, rm);
                motion::advance_01(&mut self.profile_anim, 300.0, rm);
                motion::advance_01(&mut self.heart_pop_anim, 240.0, rm);
                motion::advance_01(&mut self.play_pulse_anim, 170.0, rm);
                // Smooth frame-rate-independent slide-in/out for the right-side Queue drawer
                if self.show_queue {
                    motion::advance_01_dt(&mut self.queue_anim, dt_ms as f32, 280.0, rm);
                } else if self.queue_anim > 0.0 {
                    if rm {
                        self.queue_anim = 0.0;
                    } else {
                        let step_dt = (dt_ms as f32).clamp(1.0, 34.0);
                        self.queue_anim = (self.queue_anim - step_dt / 200.0).max(0.0);
                    }
                }

                // Sliding glass `<Lens />` pill interpolation across TopBar, Biblioteca & Sonido tabs
                let top_target = match self.screen {
                    Screen::Home => 0.0_f32,
                    Screen::Library | Screen::PlaylistDetail => 1.0,
                    Screen::Stats => 2.0,
                    Screen::Equalizer => 3.0,
                    _ => self.top_lens_pos,
                };
                let lib_target = match self.library_tab {
                    LibraryTab::All => 0.0_f32,
                    LibraryTab::Local => 1.0,
                    LibraryTab::Albums => 2.0,
                    LibraryTab::Liked => 3.0,
                    LibraryTab::Folders => 4.0,
                };
                let sound_target = match self.sound_tab {
                    SoundTab::Eq => 0.0_f32,
                    SoundTab::Speed => 1.0,
                    SoundTab::Space => 2.0,
                    SoundTab::Sleep => 3.0,
                    SoundTab::Moments => 4.0,
                };
                let sound_w_target = if self.sound_tab == SoundTab::Eq { 476.0_f32 } else { 426.0 };
                let home_layout_target = self.config.home_layout.index() as f32;
                let lens_k = if rm {
                    1.0
                } else {
                    (1.0 - (-16.0_f32 * dt_s).exp()).clamp(0.08, 0.42)
                };
                motion::chase(&mut self.top_lens_pos, top_target, lens_k, 0.002);
                motion::chase(&mut self.lib_lens_pos, lib_target, lens_k, 0.002);
                motion::chase(&mut self.sound_lens_pos, sound_target, lens_k, 0.002);
                motion::chase(&mut self.home_layout_lens_pos, home_layout_target, lens_k, 0.002);
                motion::chase(&mut self.sound_width_anim, sound_w_target, lens_k, 0.4);

                // Smooth 60 FPS EQ curve & handle morphing when switching presets!
                for i in 0..10 {
                    motion::chase(&mut self.eq_display_gains[i], self.config.eq_bands[i], lens_k, 0.015);
                }

                // Auto-dismissing animated Nuvo Toaster pill (`Toaster.module.css`)
                if self.toast != self.last_toast_text {
                    self.last_toast_text = self.toast.clone();
                    if self.toast.is_some() {
                        self.toast_anim = if rm { 1.0 } else { 0.0 };
                        self.toast_ticks = 220; // ~3.5 seconds
                    } else {
                        self.toast_ticks = 0;
                    }
                }
                if self.toast.is_some() {
                    motion::advance_01(&mut self.toast_anim, 200.0, rm);
                    if self.toast_ticks > 0 && !self.loading_audio && !self.import_busy {
                        let step = ((dt_ms / 16).max(1)) as u16;
                        self.toast_ticks = self.toast_ticks.saturating_sub(step);
                        if self.toast_ticks == 0 {
                            self.toast = None;
                            self.last_toast_text = None;
                        }
                    }
                }

                // Smooth spring-eased carousel glide
                let gap = self.carousel_target - self.carousel_pos;
                if gap.abs() > 0.0015 {
                    self.carousel_pos += gap * 0.20;
                } else {
                    self.carousel_pos = self.carousel_target;
                }

                // Smoothly crossfade aurora & scrubber tint toward playing track or focused carousel cover
                if self.config.cover_tint_enabled {
                    let target_tint = self
                        .current_track()
                        .and_then(|t| self.cover_colors.get(&t.id).copied())
                        .or_else(|| {
                            let pool = self.discover_pool();
                            if pool.is_empty() {
                                None
                            } else {
                                let idx = (self.carousel_pos.round() as isize)
                                    .rem_euclid(pool.len() as isize) as usize;
                                self.cover_colors.get(&pool[idx].id).copied()
                            }
                        });
                    if let Some(tc) = target_tint {
                        let k = 0.06_f32;
                        self.aurora_tint = Color::from_rgba(
                            self.aurora_tint.r + (tc.r - self.aurora_tint.r) * k,
                            self.aurora_tint.g + (tc.g - self.aurora_tint.g) * k,
                            self.aurora_tint.b + (tc.b - self.aurora_tint.b) * k,
                            self.aurora_tint.a + (1.0 - self.aurora_tint.a) * k,
                        );
                    }
                } else {
                    self.aurora_tint.a = 0.0;
                }

                // Silky frame-rate-independent smooth scroll animation (zero backward tug-of-war!)
                let mut extra_task = if self.scroll_animating {
                    let diff = self.scroll_target_y - self.scroll_current_y;
                    if diff.abs() < 0.75 {
                        self.scroll_current_y = self.scroll_target_y;
                        self.scroll_animating = false;
                    } else {
                        let k = 1.0 - (-18.0_f32 * dt_s).exp();
                        self.scroll_current_y += diff * k.clamp(0.08, 0.45);
                    }
                    scrollable::scroll_to(
                        MAIN_SCROLL_ID.clone(),
                        scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.scroll_current_y.max(0.0),
                        },
                    )
                } else {
                    Task::none()
                };

                // Debounced live search trigger
                if self.search_debounce_ticks > 0 {
                    self.search_debounce_ticks -= 1;
                    if self.search_debounce_ticks == 0 {
                        let q = self.search_query.trim().to_string();
                        if q.len() >= 2 && q != self.last_searched_query {
                            extra_task = Task::batch([extra_task, self.update(Message::SubmitSearch)]);
                        }
                    }
                }

                let snap = self.audio.snapshot();
                if let Some(err) = snap.error {
                    self.toast = Some(err);
                }
                if !self.loading_audio && !snap.loading {
                    self.is_playing = snap.is_playing;
                    self.position_ms = snap.position_ms;
                    if self.is_playing {
                        self.listened_ms_cur = self.listened_ms_cur.saturating_add(dt_ms);
                    }
                    // AudioEngine now computes exact PCM sample duration!
                    if let Some(d) = snap.duration_ms {
                        if d > 500 && d < 3 * 3600 * 1000 {
                            self.duration_ms = Some(d);
                        }
                    } else if let Some(tr) = self.current_track() {
                        if tr.duration_ms > 0 {
                            self.duration_ms = Some(tr.duration_ms);
                        }
                    }
                    // Enforce saved end-trim ("Recortar inicio y final") automatically!
                    if self.is_playing {
                        if let (Some(tr), Some(dur)) = (self.current_track(), self.duration_ms) {
                            if let Some(&(_, end_s)) = self.config.track_trims.get(&tr.id) {
                                let end_ms = (end_s as u64) * 1000;
                                if end_ms > 0 && dur > end_ms + 1500 && self.position_ms >= dur - end_ms {
                                    let flush = self.flush_current_play_stats(true);
                                    return Task::batch([extra_task, flush, self.update(Message::NextTrack)]);
                                }
                            }
                        }
                    }
                }
                // Live 60 FPS spectrum wave smoothing for the floating Sound popover EQ plot
                if self.sound_open && self.sound_tab == SoundTab::Eq {
                    let (raw_spec, clip) = self.audio.eq.read_spectrum();
                    self.eq_clipping = self.is_playing && clip;
                    for i in 0..16 {
                        let target = if self.is_playing { raw_spec[i] } else { 0.0 };
                        let kf = if target > self.eq_spectrum_front[i] { 0.36 } else { 0.14 };
                        let kb = if target > self.eq_spectrum_back[i] { 0.18 } else { 0.08 };
                        self.eq_spectrum_front[i] += (target - self.eq_spectrum_front[i]) * kf;
                        self.eq_spectrum_back[i] += (target - self.eq_spectrum_back[i]) * kb;
                    }
                }

                // Sleep timer countdown & smooth 30-second fade-out (`SLEEP_FADE_MS = 30_000`)
                if let Some(target) = self.sleep_target {
                    if let Some(rem) = self.sleep_remaining_ms() {
                        if rem == 0 && matches!(target, SleepTarget::Minutes(_)) {
                            self.sleep_target = None;
                            self.sleep_deadline = None;
                            self.audio.pause();
                            self.is_playing = false;
                            self.audio.eq.set_sleep_fade(1.0);
                            self.toast = Some("Temporizador finalizado — reproducción pausada".into());
                        } else if rem < 30_000 {
                            self.audio.eq.set_sleep_fade((rem as f32) / 30_000.0);
                        } else {
                            self.audio.eq.set_sleep_fade(1.0);
                        }
                    } else {
                        self.audio.eq.set_sleep_fade(1.0);
                    }
                }

                // Sync Windows Media Session (SMTC -> Wallpaper Engine lyrics/cover, Win11 Flyout, media keys)
                for act in self.smtc.drain_actions() {
                    match act {
                        SmtcAction::Play => {
                            if !self.is_playing {
                                extra_task = Task::batch([extra_task, self.update(Message::TogglePlayPause)]);
                            }
                        }
                        SmtcAction::Pause => {
                            if self.is_playing {
                                extra_task = Task::batch([extra_task, self.update(Message::TogglePlayPause)]);
                            }
                        }
                        SmtcAction::Next => {
                            extra_task = Task::batch([extra_task, self.update(Message::NextTrack)]);
                        }
                        SmtcAction::Previous => {
                            extra_task = Task::batch([extra_task, self.update(Message::PrevTrack)]);
                        }
                        SmtcAction::Stop => {
                            self.audio.pause();
                            self.is_playing = false;
                        }
                    }
                }

                if let Some(tr) = self.current_track().cloned() {
                    let dur_ms = self.duration_ms.unwrap_or(tr.duration_ms);
                    let cover_url = tr.cover_url.clone().or_else(|| {
                        if !tr.id.starts_with("local:")
                            && !tr.id.starts_with("sc:")
                            && tr.id.len() == 11
                        {
                            Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", tr.id))
                        } else {
                            None
                        }
                    });
                    self.smtc.update_track(
                        Some(SmtcMetadata {
                            track_id: tr.id,
                            title: tr.title,
                            artist: tr.artist,
                            album: tr.album,
                            cover_url,
                        }),
                        self.is_playing,
                        self.position_ms,
                        dur_ms,
                    );
                } else {
                    self.smtc.update_track(None, false, 0, 0);
                }

                if snap.finished {
                    self.audio.acknowledge_finished();
                    let flush = self.flush_current_play_stats(true);
                    let sleep_stop = match self.sleep_target {
                        Some(SleepTarget::EndOfTrack) => true,
                        Some(SleepTarget::EndOfQueue) => self
                            .queue_index
                            .map(|idx| idx + 1 >= self.queue.len())
                            .unwrap_or(true),
                        _ => false,
                    };
                    if sleep_stop {
                        self.sleep_target = None;
                        self.sleep_deadline = None;
                        self.audio.eq.set_sleep_fade(1.0);
                        self.is_playing = false;
                        self.toast = Some("Temporizador finalizado — reproducción pausada".into());
                        return Task::batch([extra_task, flush]);
                    }
                    return Task::batch([extra_task, flush, self.update(Message::NextTrack)]);
                }
                extra_task
            }
        }
    }

    fn needs_high_fps(&self) -> bool {
        if crate::ui::tempest::ENABLED && self.intro < 1.0 {
            return true;
        }
        let top_target = match self.screen {
            Screen::Home => 0.0_f32,
            Screen::Library | Screen::PlaylistDetail => 1.0,
            Screen::Stats => 2.0,
            Screen::Equalizer => 3.0,
            _ => self.top_lens_pos,
        };
        let lib_target = match self.library_tab {
            LibraryTab::All => 0.0_f32,
            LibraryTab::Local => 1.0,
            LibraryTab::Albums => 2.0,
            LibraryTab::Liked => 3.0,
            LibraryTab::Folders => 4.0,
        };
        let sound_target = match self.sound_tab {
            SoundTab::Eq => 0.0_f32,
            SoundTab::Speed => 1.0,
            SoundTab::Space => 2.0,
            SoundTab::Sleep => 3.0,
            SoundTab::Moments => 4.0,
        };
        let home_target = self.config.home_layout.index() as f32;
        let sound_w_target = if self.sound_tab == SoundTab::Eq { 476.0_f32 } else { 426.0 };

        let lens_moving = (self.top_lens_pos - top_target).abs() > 0.005
            || (self.lib_lens_pos - lib_target).abs() > 0.005
            || (self.sound_lens_pos - sound_target).abs() > 0.005
            || (self.home_layout_lens_pos - home_target).abs() > 0.005
            || (self.sound_width_anim - sound_w_target).abs() > 0.6;
        let eq_morphing = self.sound_open
            && (0..10).any(|i| (self.eq_display_gains[i] - self.config.eq_bands[i]).abs() > 0.02);
        let lyrics_gliding = (self.lyrics_fullscreen || self.screen == Screen::Lyrics)
            && self
                .active_lyric_index()
                .map(|i| (i as f32 - self.lyrics_scroll_pos).abs() > 0.004)
                .unwrap_or(false);

        let queue_target = if self.show_queue { 1.0_f32 } else { 0.0 };

        self.scroll_animating
            || self.screen_anim < 0.999
            || lyrics_gliding
            || self.sound_open
            || (self.queue_anim - queue_target).abs() > 0.002
            || (self.vol_open && (self.vol_anim < 0.999 || self.vol_closing || self.vol_close_grace_ms > 0))
            || self.palette_anim < 0.999
            || self.settings_anim < 0.999
            || self.menu_anim < 0.999
            || (self.show_profile_gate && self.profile_anim < 0.999)
            || self.toast_anim < 0.999
            || self.heart_pop_anim < 0.999
            || self.play_pulse_anim < 0.999
            || (self.carousel_target - self.carousel_pos).abs() > 0.003
            || self.loading_audio
            || self.import_busy
            || self.search_debounce_ticks > 0
            || self.screen == Screen::Equalizer
            || self.notch_window.is_some()
            || lens_moving
            || eq_morphing
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // Adaptive Smart FPS:
        // - True VSync `window::frames()` (60/120/144/240 Hz, zero timer jitter!) during active
        //   scrolling, animations, transitions, or open popovers!
        // - Calm low-CPU timer when idle or unfocused (~0.1–1% CPU!)
        let timer = if self.needs_high_fps() {
            window::frames().map(|_| Message::Tick)
        } else {
            let tick_ms = if !self.main_focused {
                500
            } else if crate::ui::tempest::ENABLED {
                if self.is_playing && !self.config.reduced_motion { 50 } else { 330 }
            } else if self.config.aurora_enabled && !self.config.reduced_motion && self.config.aurora_fps > 0 {
                (1000 / self.config.aurora_fps.clamp(1, 60) as u64).max(16)
            } else {
                330
            };
            iced::time::every(Duration::from_millis(tick_ms)).map(|_| Message::Tick)
        };
        let closed = window::close_events().map(Message::WindowClosed);
        let win_events = iced::event::listen_with(|ev, _status, id| match ev {
            iced::Event::Window(window::Event::Focused) => Some(Message::WindowFocused(id, true)),
            iced::Event::Window(window::Event::Unfocused) => Some(Message::WindowFocused(id, false)),
            iced::Event::Window(window::Event::Resized(sz)) => {
                Some(Message::WindowResized(id, sz.width, sz.height))
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Message::CursorMoved(position))
            }
            // Mouse side buttons Back (Mouse4) & Forward (Mouse5) — supports standard & driver-mapped buttons
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                iced::mouse::Button::Back
                | iced::mouse::Button::Other(4)
                | iced::mouse::Button::Other(8),
            )) => Some(Message::NavBack),
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                iced::mouse::Button::Forward
                | iced::mouse::Button::Other(5)
                | iced::mouse::Button::Other(9),
            )) => Some(Message::NavForward),
            _ => None,
        });
        let keys = keyboard::on_key_press(|key, modifiers| {
            if modifiers.alt() && !modifiers.command() {
                match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => {
                        return Some(Message::NavBack);
                    }
                    keyboard::Key::Named(keyboard::key::Named::ArrowRight) => {
                        return Some(Message::NavForward);
                    }
                    _ => {}
                }
            }
            if modifiers.command() {
                if let keyboard::Key::Character(c) = key.as_ref() {
                    if c.eq_ignore_ascii_case("k") {
                        return Some(Message::FocusSearch);
                    }
                }
                match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::ArrowRight) => {
                        return Some(Message::NextTrack);
                    }
                    keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => {
                        return Some(Message::PrevTrack);
                    }
                    _ => {}
                }
            }
            match key.as_ref() {
                keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Message::ClosePalette),
                keyboard::Key::Named(keyboard::key::Named::Tab) => Some(Message::CyclePaletteFilter),
                keyboard::Key::Named(keyboard::key::Named::Space) if !modifiers.command() && !modifiers.alt() => {
                    Some(Message::ShortcutSpace)
                }
                keyboard::Key::Character(c) if !modifiers.command() && !modifiers.alt() => {
                    if c == "/" {
                        Some(Message::ShortcutSlash)
                    } else if c.eq_ignore_ascii_case("f") {
                        Some(Message::ShortcutLyrics)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        });
        Subscription::batch([timer, closed, win_events, keys])
    }

    pub fn view(&self, window: window::Id) -> Element<'_, Message> {
        let content = self.view_content(window);
        if !crate::ui::tempest::ENABLED || self.notch_window == Some(window) {
            return content;
        }
        // Always two layers, so finishing the intro does not reset any scroll position.
        let intro: Element<'_, Message> = if self.intro < 1.0 {
            crate::ui::tempest::intro(self, self.palette())
        } else {
            iced::widget::Space::with_width(0).height(0).into()
        };
        stack![content, intro].width(Length::Fill).height(Length::Fill).into()
    }

    fn view_content(&self, window: window::Id) -> Element<'_, Message> {
        let p = self.palette();

        if self.notch_window == Some(window) {
            return notch::notch_view(self, p);
        }

        let main_screen = match self.screen {
            Screen::Home => views::home_view(self, p),
            Screen::Search => views::search_view(self, p),
            Screen::Library => views::library_view(self, p),
            Screen::PlaylistDetail => views::playlist_detail_view(self, p),
            Screen::MixDetail => views::mix_detail_view(self, p),
            Screen::AlbumDetail => views::album_detail_view(self, p),
            Screen::Artist => views::artist_view(self, p),
            Screen::Stats => views::stats_view(self, p),
            Screen::Lyrics => views::lyrics_view(self, p),
            Screen::Equalizer => views::eq_view(self, p),
            Screen::Themes => views::themes_view(self, p),
            Screen::About => views::about_view(self, p),
        };

        // Keep widget tree shape constant (never unwrap ScreenTransition) so scroll state never resets!
        let animated_screen: Element<'_, Message> = ScreenTransition::new(
            main_screen,
            if self.config.reduced_motion { 1.0 } else { self.screen_anim },
            self.screen_dir,
            p.deep,
        )
        .into();

        let modal_open = self.palette_open
            || self.settings_open
            || self.import_open
            || self.create_playlist_open
            || self.sound_open
            || self.track_menu.is_some()
            || self.playlist_menu.is_some();
        // On Home (Classic layout), keep wheel spin working over the top 3D CoverArc carousel while smooth-scrolling everywhere else!
        let carousel_passthrough =
            if self.screen == Screen::Home && self.config.home_layout == HomeLayout::Classic {
                (325.0 - self.scroll_current_y).max(0.0)
            } else {
                0.0
            };
        let center_col: Element<'_, Message> = SmoothWheelCatcher::new(animated_screen, Message::SmoothWheel)
            .passthrough_top(carousel_passthrough)
            .enabled(!modal_open)
            .into();

        let center_pane: Element<'_, Message> = match p.style {
            VisualStyle::LiquidGlass | VisualStyle::Glow => {
                let shell = container(center_col)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .style(move |_| {
                        let (bg, bw, rad) = match p.style {
                            VisualStyle::LiquidGlass => (
                                Color::from_rgba(
                                    (p.raised.r * 0.65 + p.ink.r * 0.14).clamp(0.0, 1.0),
                                    (p.raised.g * 0.65 + p.ink.g * 0.14).clamp(0.0, 1.0),
                                    (p.raised.b * 0.65 + p.ink.b * 0.14).clamp(0.0, 1.0),
                                    0.22,
                                ),
                                1.3,
                                22.0,
                            ),
                            VisualStyle::Glow => (
                                Color { a: 0.36, ..p.deep },
                                1.5,
                                20.0,
                            ),
                            _ => (Color::TRANSPARENT, 0.0, 0.0),
                        };
                        container::Style {
                            background: Some(Background::Color(bg)),
                            border: Border {
                                color: crate::ui::panel_rim(p),
                                width: bw,
                                radius: rad.into(),
                            },
                            shadow: crate::ui::style_shadow(p, true),
                            ..Default::default()
                        }
                    });
                container(shell)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(iced::Padding {
                        top: 4.0,
                        right: 10.0,
                        bottom: 10.0,
                        left: 10.0,
                    })
                    .into()
            }
            _ => container(center_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        };

        let mut mid = row![center_pane].height(Length::Fill);

        if self.show_queue || self.queue_anim > 0.004 {
            mid = mid.push(motion::DrawerSlide::new(
                views::queue_panel(self, p),
                self.queue_anim,
                312.0,
                crate::ui::popover_bg(p),
                p.accent,
            ));
        }

        let hide_bottom_player = crate::ui::tempest::ENABLED
            || (self.screen == Screen::Home && self.config.home_layout == HomeLayout::Arcade);
        let bottom_bar: Element<'_, Message> = if hide_bottom_player {
            iced::widget::Space::with_height(0).into()
        } else {
            views::player_bar(self, p)
        };
        let foreground_base: Element<'_, Message> = if crate::ui::tempest::ENABLED {
            crate::ui::tempest::frame(self, p, views::top_bar(self, p), mid.into())
        } else {
            column![views::top_bar(self, p), mid, bottom_bar]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };

        // Sleek auto-dismissing animated Nuvo Toaster pill above the bottom player bar!
        // ALWAYS keep `stack![foreground_base, toast_slot]` constant so showing/hiding a toast
        // (e.g. clicking Heart / Me gusta) NEVER resets `MAIN_SCROLL_ID` back to the top!
        let toast_slot: Element<'_, Message> = if let Some(toast) = &self.toast {
            let mut toast_row = row![].align_y(iced::Alignment::Center).spacing(9);
            if self.loading_audio || self.import_busy {
                toast_row = toast_row.push(motion::spinner(
                    self.anim_phase,
                    p.ink2,
                    Color { a: 0.18, ..p.ink },
                ));
            }
            toast_row = toast_row.push(crate::ui::txt_med(toast).size(12.5).color(p.ink));

            AnimatedPop::new(
                container(
                    container(toast_row)
                        .padding([8, 16])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(crate::ui::popover_bg(p))),
                            border: Border {
                                color: crate::ui::panel_rim(p),
                                width: 1.0,
                                radius: 13.0.into(),
                            },
                            shadow: iced::Shadow {
                                color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                                offset: iced::Vector::new(0.0, 8.0),
                                blur_radius: 22.0,
                            },
                            ..Default::default()
                        }),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .align_y(iced::Alignment::End)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: if crate::ui::tempest::ENABLED { 150.0 } else { 84.0 },
                    left: 0.0,
                }),
                self.toast_anim,
                16.0,
            )
            .into()
        } else {
            iced::widget::Space::with_width(0).height(0).into()
        };
        let foreground: Element<'_, Message> = stack![foreground_base, toast_slot]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();

        let bg_base: Element<'_, Message> = if crate::ui::tempest::ENABLED {
            crate::ui::tempest::background(&self.look, p)
        } else if self.config.aurora_enabled {
            if self.boot_ultra_light {
                iced::widget::canvas(BackdropCanvas {
                    palette: p,
                    mode: self.config.mode,
                    phase: self.anim_phase,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                shader_bg::aurora_backdrop(
                    p,
                    self.config.mode,
                    self.anim_phase,
                    self.aurora_tint,
                    self.bass_pulse,
                )
            }
        } else {
            container(iced::widget::Space::new(Length::Fill, Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.deep)),
                    ..Default::default()
                })
                .into()
        };

        // Exact 2-layer Nuvo Artist Backdrop:
        // 1) Deep full-window blurred & saturated wash (`Field.tsx` `<Backdrop>`)
        // 2) Crisp wide panoramic banner anchored at `32%` vertical with `--n-hero: clamp(390px, 35vw, 640px)`!
        let bg: Element<'_, Message> = if self.screen == Screen::Artist && !crate::ui::tempest::ENABLED {
            if let Some(bd) = self.artist_backdrop.as_ref() {
                let hero_h = (self.main_width * 0.35).clamp(390.0, 640.0);
                let ambient_layer = container(
                    image(bd.ambient_blur.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(iced::ContentFit::Cover),
                )
                .width(Length::Fill)
                .height(Length::Fill);

                let sharp_layer = container(
                    image(bd.sharp_banner.clone())
                        .width(Length::Fill)
                        .height(hero_h)
                        .content_fit(iced::ContentFit::Cover),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(iced::Alignment::Start);

                let deep_base = container(iced::widget::Space::new(Length::Fill, Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.deep)),
                        ..Default::default()
                    });

                stack![deep_base, ambient_layer, sharp_layer]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            } else {
                bg_base
            }
        } else {
            bg_base
        };

        if self.show_profile_gate {
            let gate = profiles::profile_gate_view(self, p);
            return stack![bg, gate]
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }

        if self.lyrics_fullscreen {
            let stage = views::fullscreen_lyrics_overlay(self, p);
            return stack![bg, stage]
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }

        if self.playlist_menu.is_some() {
            let menu = context_menu::playlist_menu_overlay(self, p);
            stack![bg, foreground, menu]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.track_menu.is_some() {
            let menu = context_menu::track_context_menu_overlay(self, p);
            if self.palette_open {
                let overlay = views::search_palette_overlay(self, p);
                stack![bg, foreground, overlay, menu]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            } else {
                stack![bg, foreground, menu]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
        } else if self.create_playlist_open {
            let modal = settings::create_playlist_modal_overlay(self, p);
            stack![bg, foreground, modal]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.import_open {
            let modal = settings::import_modal_overlay(self, p);
            stack![bg, foreground, modal]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.settings_open {
            let modal = settings::settings_modal_overlay(self, p);
            stack![bg, foreground, modal]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.sound_open {
            let pop = sound_popover::sound_popover_overlay(self, p);
            stack![bg, foreground, pop]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.vol_open {
            let vpop = sound_popover::volume_popover_overlay(self, p);
            stack![bg, foreground, vpop]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.palette_open {
            let overlay = views::search_palette_overlay(self, p);
            stack![bg, foreground, overlay]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            stack![bg, foreground]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    }
}

fn load_app_icon() -> Option<window::Icon> {
    const ICON_PNG: &[u8] = include_bytes!("../assets/vortex_icon_64.png");
    let img = ::image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}

fn notch_window_settings(config: &AppConfig, dims: notch::IslandDims) -> window::Settings {
    let size = notch::window_size_for(dims);
    let pos = notch::window_position_for(dims, config.notch_position, config.notch_offset);
    let level = if config.notch_always_on_top {
        window::Level::AlwaysOnTop
    } else {
        window::Level::Normal
    };
    #[cfg(windows)]
    let platform_specific = window::settings::PlatformSpecific {
        skip_taskbar: true,
        undecorated_shadow: false,
        ..Default::default()
    };
    #[cfg(not(windows))]
    let platform_specific = window::settings::PlatformSpecific::default();

    window::Settings {
        size,
        position: window::Position::Specific(pos),
        resizable: false,
        decorations: false,
        transparent: true,
        level,
        exit_on_close_request: false,
        platform_specific,
        ..Default::default()
    }
}

/// Apply native Windows 11 hardware-accelerated rounded corners (`DWMWCP_ROUND`)
/// to Vortex's frameless main window (leaving the Dynamic Island Notch untouched!).
#[cfg(windows)]
fn apply_windows_rounded_corners() {
    use std::ffi::c_void;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            cb: extern "system" fn(isize, isize) -> i32,
            lparam: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attr: u32,
            val: *const c_void,
            size: u32,
        ) -> i32;
    }

    extern "system" fn enum_cb(hwnd: isize, target_pid: isize) -> i32 {
        unsafe {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == target_pid as u32 && IsWindowVisible(hwnd) != 0 {
                let mut r = Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(hwnd, &mut r) != 0 {
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    // Target main Vortex window (skip the narrow Dynamic Island Notch!)
                    if w >= 700 && h >= 420 {
                        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
                        const DWMWCP_ROUND: u32 = 2;
                        let pref: u32 = DWMWCP_ROUND;
                        let _ = DwmSetWindowAttribute(
                            hwnd,
                            DWMWA_WINDOW_CORNER_PREFERENCE,
                            (&pref as *const u32).cast::<c_void>(),
                            std::mem::size_of::<u32>() as u32,
                        );
                    }
                }
            }
        }
        1
    }

    let my_pid = std::process::id() as isize;
    unsafe {
        EnumWindows(enum_cb, my_pid);
    }
}

#[cfg(not(windows))]
fn apply_windows_rounded_corners() {}

#[cfg(windows)]
/// Absolute path of a Windows tool, so a same-named file beside our .exe is never run.
fn system32(tool: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root).join("System32").join(tool)
}

/// Show a single native Windows 10/11 system notification when a new Vortex release is found.
#[cfg(windows)]
fn send_windows_update_notification(version: &str, lang: Language) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let clean_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .take(24)
        .collect();
    let (title, body) = match lang {
        Language::En => (
            format!("New Vortex update (v{clean_ver})"),
            "Open Settings -> Updates to install the new version.".to_string(),
        ),
        Language::Es => (
            format!("Nueva actualización de Vortex (v{clean_ver})"),
            "Abre Ajustes -> Actualizaciones para instalar la nueva versión.".to_string(),
        ),
    };

    std::thread::spawn(move || {
        // Register Vortex's AppUserModelID in HKCU so Windows 10/11 actually delivers native toasts
        // (unregistered AUMIDs are silently dropped by Windows without throwing an exception!).
        let script = format!(
            r#"try {{
  $regPath = 'HKCU:\Software\Classes\AppUserModelId\Vortex.Music'
  if (-not (Test-Path $regPath)) {{ New-Item -Path $regPath -Force | Out-Null }}
  Set-ItemProperty -Path $regPath -Name 'DisplayName' -Value 'Vortex' -Force
  [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
  [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
  $xml = New-Object Windows.Data.Xml.Dom.XmlDocument
  $xml.LoadXml('<toast><visual><binding template="ToastText02"><text id="1">{title}</text><text id="2">{body}</text></binding></visual></toast>')
  $toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
  [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Vortex.Music').Show($toast)
}} catch {{
  Add-Type -AssemblyName System.Windows.Forms
  $n = New-Object System.Windows.Forms.NotifyIcon
  $n.Icon = [System.Drawing.SystemIcons]::Information
  $n.Visible = $true
  $n.ShowBalloonTip(5000, '{title}', '{body}', [System.Windows.Forms.ToolTipIcon]::Info)
  Start-Sleep -Seconds 6
  $n.Dispose()
}}"#
        );
        let _ = std::process::Command::new(system32("WindowsPowerShell\\v1.0\\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    });
}

#[cfg(not(windows))]
fn send_windows_update_notification(_version: &str, _lang: Language) {}
