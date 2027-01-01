#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod app;
mod audio;
mod config;
mod i18n;
mod share;
mod smtc;
mod theme;
mod ui;
mod vortex_core;

use std::borrow::Cow;
use std::path::Path;

use app::VortexApp;

const ONEST_REGULAR: &[u8] = include_bytes!("../assets/fonts/Onest-Regular.ttf");
const ONEST_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Onest-Medium.ttf");
const ONEST_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Onest-SemiBold.ttf");
const ONEST_BOLD: &[u8] = include_bytes!("../assets/fonts/Onest-Bold.ttf");

// Tempest uses the same typeface as the phone app.
#[cfg(feature = "tempest")]
const OUTFIT: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/outfit_regular.ttf"),
    include_bytes!("../assets/fonts/outfit_medium.ttf"),
    include_bytes!("../assets/fonts/outfit_semibold.ttf"),
    include_bytes!("../assets/fonts/outfit_bold.ttf"),
];

fn load_cjk_fallback_fonts() -> Vec<Cow<'static, [u8]>> {
    let mut loaded = Vec::new();
    // Register Windows CJK fallback so Japanese/Korean/Chinese titles (唱, うっせぇわ, アイ・アイ・ア)
    // render seamlessly via Shaping::Advanced alongside Nuvo's crisp Onest UI font.
    for path in [
        r"C:\Windows\Fonts\YuGothM.ttc",
        r"C:\Windows\Fonts\YuGothR.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\malgun.ttf",
    ] {
        if Path::new(path).is_file() {
            if let Ok(bytes) = std::fs::read(path) {
                loaded.push(Cow::Owned(bytes));
                break;
            }
        }
    }
    loaded
}

pub fn main() -> iced::Result {
    // Apply user's selected graphics backend BEFORE iced initializes its renderer!
    // OpenGL (~60-80 MB on NVIDIA) or UltraLight tiny-skia (~45 MB on ANY AMD/Intel/NVIDIA PC).
    let boot_cfg = config::AppConfig::load();
    if std::env::var_os("ICED_BACKEND").is_none() && std::env::var_os("WGPU_BACKEND").is_none() {
        match boot_cfg.graphics_backend {
            config::GraphicsBackend::OpenGL => {
                std::env::set_var("WGPU_BACKEND", "gl");
            }
            config::GraphicsBackend::UltraLight => {
                std::env::set_var("ICED_BACKEND", "tiny-skia");
            }
            config::GraphicsBackend::Vulkan => {
                std::env::set_var("WGPU_BACKEND", "vulkan");
            }
            config::GraphicsBackend::Dx12 => {
                std::env::set_var("WGPU_BACKEND", "dx12");
            }
        }
    }

    let mut app = iced::daemon(VortexApp::title, VortexApp::update, VortexApp::view)
        .subscription(VortexApp::subscription)
        .theme(VortexApp::theme)
        .scale_factor(VortexApp::scale_factor)
        .default_font(iced::Font::with_name(ui::UI_FONT))
        .font(ONEST_REGULAR)
        .font(ONEST_MEDIUM)
        .font(ONEST_SEMIBOLD)
        .font(ONEST_BOLD);

    #[cfg(feature = "tempest")]
    for font_bytes in OUTFIT {
        app = app.font(font_bytes);
    }

    for font_bytes in load_cjk_fallback_fonts() {
        app = app.font(font_bytes);
    }

    app.run_with(VortexApp::new)
}
