use iced::widget::{
    button, canvas, column, container, horizontal_space, mouse_area, row, scrollable, slider,
    stack, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::{ImportTab, Message, Screen, SettingsTab, VortexApp};
use crate::audio::EQ_PRESETS;
use crate::config::{GraphicsBackend, HomeLayout, NotchExpand, NotchMode, NotchPosition, RepeatMode};
use crate::i18n::Language;
use crate::theme::{Palette, ThemeId, ThemeMode, VisualStyle};
use crate::ui::backdrop::{HomeLayoutPreviewCanvas, ThemeTileCanvas};
use crate::ui::{
    accent_button_style, icons, panel_rim, play_circle_style, popover_bg, subtle_button_style,
    thin_scrollbar_style, toggle_accent_button_style, transparent_row_style, tray_rim, txt,
    txt_bold, txt_med, txt_semi,
};

fn settings_nav_style(p: Palette, active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let tempest = crate::ui::tempest::ENABLED;
        let bg = if active {
            Some(Background::Color(if tempest {
                Color { a: 0.22, ..p.accent }
            } else {
                Color { a: 0.12, ..p.ink }
            }))
        } else if matches!(status, button::Status::Hovered) {
            Some(Background::Color(Color { a: 0.06, ..p.ink }))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active { p.ink } else { p.ink2 },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: if tempest { 17.0 } else { 10.0 }.into(),
            },
            ..Default::default()
        }
    }
}

/// Sleek floating Nuvo-style "Crear playlist" modal opened from Biblioteca
pub fn create_playlist_modal_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let input = container(
        text_input(&crate::i18n::t("Nombre de la playlist…"), &app.new_playlist_name)
            .on_input(Message::NewPlaylistNameChanged)
            .on_submit(Message::CreatePlaylist)
            .padding([9, 12])
            .size(13)
            .width(Length::Fill)
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: p.ink3,
                placeholder: p.ink3,
                value: p.ink,
                selection: Color { a: 0.35, ..p.accent },
            }),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color { a: 0.07, ..p.ink })),
        border: Border {
            color: tray_rim(p),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    });

    let footer = row![
        horizontal_space(),
        button(txt_med("Cancelar").size(12).color(p.ink2))
            .padding([8, 16])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::CloseCreatePlaylistModal),
        button(txt_semi("Crear").size(12).color(p.deep))
            .padding([8, 18])
            .style(play_circle_style(p))
            .on_press(Message::CreatePlaylist),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let modal = container(
        column![
            txt_bold("Nueva playlist").size(19).color(p.ink),
            Space::with_height(12),
            input,
            Space::with_height(16),
            footer,
        ]
        .spacing(0),
    )
    .width(420)
    .padding(22)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(popover_bg(p))),
        border: Border {
            color: panel_rim(p),
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.68),
            offset: iced::Vector::new(0.0, 18.0),
            blur_radius: 44.0,
        },
        ..Default::default()
    });

    let backdrop = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.56))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseCreatePlaylistModal);

    let centered = container(mouse_area(modal).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    crate::ui::motion::AnimatedPop::new(
        stack![backdrop, centered]
            .width(Length::Fill)
            .height(Length::Fill),
        app.settings_anim,
        14.0,
    )
    .into()
}

/// Floating Nuvo-style "Importar" modal (`Enlace` | `Me gusta de SoundCloud` | `Archivo`)
pub fn import_modal_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let tab_btn = |label: &'static str, tab: ImportTab| {
        let active = app.import_tab == tab;
        button(
            txt_med(label)
                .size(12)
                .color(if active { p.deep } else { p.ink2 }),
        )
        .padding([7, 14])
        .style(move |theme, status| {
            if active {
                play_circle_style(p)(theme, status)
            } else {
                subtle_button_style(p, false, 12.0)(theme, status)
            }
        })
        .on_press(Message::SetImportTab(tab))
    };

    let tabs = row![
        tab_btn("Enlace", ImportTab::Link),
        tab_btn("Me gusta de SoundCloud", ImportTab::SoundCloudLikes),
        tab_btn("Archivo", ImportTab::File),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let body: Element<'a, Message> = match app.import_tab {
        ImportTab::Link | ImportTab::SoundCloudLikes => {
            let placeholder = if app.import_tab == ImportTab::Link {
                "Pega un enlace de Spotify, YouTube Music, SoundCloud…"
            } else {
                "Pega un perfil de SoundCloud (ej. soundcloud.com/usuario)…"
            };
            let input = container(
                text_input(placeholder, &app.import_url)
                    .on_input(Message::ImportUrlChanged)
                    .on_submit(Message::SubmitImportUrl)
                    .padding([8, 12])
                    .size(13)
                    .width(Length::Fill)
                    .style(move |_, _| text_input::Style {
                        background: Background::Color(Color::TRANSPARENT),
                        border: Border::default(),
                        icon: p.ink3,
                        placeholder: p.ink3,
                        value: p.ink,
                        selection: Color { a: 0.35, ..p.accent },
                    }),
            )
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
                border: Border {
                    color: Color { a: 0.14, ..p.ink },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            });

            let action_label = if app.import_busy { "Importando…" } else { "Leer" };
            let footer = row![
                horizontal_space(),
                button(txt_med("Cerrar").size(12).color(p.ink2))
                    .padding([8, 16])
                    .style(subtle_button_style(p, false, 16.0))
                    .on_press(Message::CloseImportModal),
                button(txt_semi(action_label).size(12).color(p.deep))
                    .padding([8, 18])
                    .style(play_circle_style(p))
                    .on_press(Message::SubmitImportUrl),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let hint = txt("Importa playlists públicas de Spotify (incluso de más de 100 canciones con paginación automática), YouTube Music y SoundCloud.")
                .size(11.5)
                .color(p.ink3);

            column![input, Space::with_height(8), hint, Space::with_height(12), footer]
                .spacing(4)
                .into()
        }
        ImportTab::File => {
            let footer = row![
                button(
                    row![
                        icons::folder_plus(14.0, p.deep),
                        txt_semi("Elegir archivo (.m3u8, .csv, .xspf, .json)")
                            .size(12)
                            .color(p.deep),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([9, 16])
                .style(play_circle_style(p))
                .on_press(Message::PickImportPlaylistFile),
                horizontal_space(),
                button(txt_med("Cerrar").size(12).color(p.ink2))
                    .padding([8, 16])
                    .style(subtle_button_style(p, false, 16.0))
                    .on_press(Message::CloseImportModal),
            ]
            .align_y(Alignment::Center);

            column![
                txt("Importa playlists de hasta 2.000 canciones sin límite de Spotify (CSV de Exportify, M3U, M3U8, XSPF, JSON o TXT).")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(6),
                button(txt_med("Abrir Exportify para exportar tu playlist de Spotify a .csv").size(11.5).color(p.accent))
                    .padding([5, 10])
                    .style(subtle_button_style(p, false, 10.0))
                    .on_press(Message::OpenExternalUrl("https://exportify.net".into())),
                Space::with_height(12),
                footer,
            ]
            .spacing(4)
            .into()
        }
    };

    let modal = container(
        column![
            txt_bold("Importar").size(19).color(p.ink),
            Space::with_height(10),
            tabs,
            Space::with_height(14),
            body,
        ]
        .spacing(0),
    )
    .width(480)
    .padding(22)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(popover_bg(p))),
        border: Border {
            color: panel_rim(p),
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.68),
            offset: iced::Vector::new(0.0, 18.0),
            blur_radius: 44.0,
        },
        ..Default::default()
    });

    let backdrop = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.56))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseImportModal);

    // Absorb clicks inside the modal so clicking empty space NEVER falls through to CloseImportModal!
    let centered = container(mouse_area(modal).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    crate::ui::motion::AnimatedPop::new(
        stack![backdrop, centered]
            .width(Length::Fill)
            .height(Length::Fill),
        app.settings_anim,
        14.0,
    )
    .into()
}

/// Complete Nuvo-style Floating Settings Modal (`900 x 610`) with all General, Music, Appearance & System sections
pub fn settings_modal_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let q = app.settings_search.trim().to_lowercase();

    let search_box = container(
        row![
            icons::search(13.0, p.ink3),
            text_input(&crate::i18n::t("Buscar ajustes"), &app.settings_search)
                .on_input(Message::SettingsSearchChanged)
                .padding([4, 6])
                .size(12)
                .width(Length::Fill)
                .style(move |_, _| text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    icon: p.ink3,
                    placeholder: p.ink3,
                    value: p.ink,
                    selection: Color { a: 0.35, ..p.accent },
                }),
        ]
        .align_y(Alignment::Center)
        .spacing(7)
        .padding([3, 10]),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
        border: Border {
            color: Color { a: 0.12, ..p.ink },
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    });

    let nav_item = |label: &'static str,
                    tab: SettingsTab,
                    icon: Element<'a, Message>,
                    active: bool|
     -> Option<Element<'a, Message>> {
        if !q.is_empty() && !label.to_lowercase().contains(&q) {
            return None;
        }
        Some(
            button(
                row![icon, txt_med(label).size(13).color(if active { p.ink } else { p.ink2 })]
                    .align_y(Alignment::Center)
                    .spacing(10),
            )
            .width(Length::Fill)
            .padding([7, 12])
            .style(settings_nav_style(p, active))
            .on_press(Message::SelectSettingsTab(tab))
            .into(),
        )
    };

    let mut side = column![search_box, Space::with_height(6)].spacing(2);

    // General (Idioma, Inicio y ventana, Actualizaciones)
    for (label, tab, icon) in [
        ("Idioma", SettingsTab::Language, icons::sparkles(14.0, if app.settings_tab == SettingsTab::Language { p.accent } else { p.ink2 }).into()),
        ("Inicio y ventana", SettingsTab::Startup, icons::home(14.0, if app.settings_tab == SettingsTab::Startup { p.accent } else { p.ink2 }).into()),
        ("Actualizaciones", SettingsTab::Updates, icons::refresh(14.0, if app.settings_tab == SettingsTab::Updates { p.accent } else { p.ink2 }).into()),
    ] {
        if let Some(el) = nav_item(label, tab, icon, app.settings_tab == tab) {
            side = side.push(el);
        }
    }

    // Música
    side = side
        .push(Space::with_height(8))
        .push(container(txt_med("Música").size(11).color(p.ink3)).padding([0, 10]));
    for (label, tab, icon) in [
        ("Reproducción", SettingsTab::Playback, icons::play(13.0, if app.settings_tab == SettingsTab::Playback { p.accent } else { p.ink2 }).into()),
        ("Entre canciones", SettingsTab::BetweenSongs, icons::shuffle(14.0, if app.settings_tab == SettingsTab::BetweenSongs { p.accent } else { p.ink2 }).into()),
        ("Sonido", SettingsTab::Sound, icons::equalizer(14.0, if app.settings_tab == SettingsTab::Sound { p.accent } else { p.ink2 }).into()),
        ("Sonido espacial", SettingsTab::Spatial, icons::volume(14.0, if app.settings_tab == SettingsTab::Spatial { p.accent } else { p.ink2 }).into()),
        ("Letras", SettingsTab::Lyrics, icons::lyrics(14.0, if app.settings_tab == SettingsTab::Lyrics { p.accent } else { p.ink2 }).into()),
    ] {
        if let Some(el) = nav_item(label, tab, icon, app.settings_tab == tab) {
            side = side.push(el);
        }
    }

    // Apariencia
    side = side
        .push(Space::with_height(8))
        .push(container(txt_med("Apariencia").size(11).color(p.ink3)).padding([0, 10]));
    for (label, tab, icon) in [
        ("Tema", SettingsTab::Theme, icons::palette(14.0, if app.settings_tab == SettingsTab::Theme { p.accent } else { p.ink2 }).into()),
        ("Fuentes", SettingsTab::Fonts, icons::lyrics(14.0, if app.settings_tab == SettingsTab::Fonts { p.accent } else { p.ink2 }).into()),
        ("Fondo", SettingsTab::Background, icons::sparkles(14.0, if app.settings_tab == SettingsTab::Background { p.accent } else { p.ink2 }).into()),
        ("Reproductor", SettingsTab::Player, icons::music_note(14.0, if app.settings_tab == SettingsTab::Player { p.accent } else { p.ink2 }).into()),
        ("Movimiento", SettingsTab::Motion, icons::refresh(14.0, if app.settings_tab == SettingsTab::Motion { p.accent } else { p.ink2 }).into()),
        ("Notch", SettingsTab::Notch, icons::notch_pill(14.0, if app.settings_tab == SettingsTab::Notch { p.accent } else { p.ink2 }).into()),
        ("Atajos", SettingsTab::Shortcuts, icons::search(14.0, if app.settings_tab == SettingsTab::Shortcuts { p.accent } else { p.ink2 }).into()),
    ] {
        if let Some(el) = nav_item(label, tab, icon, app.settings_tab == tab) {
            side = side.push(el);
        }
    }

    // Servicios
    side = side
        .push(Space::with_height(8))
        .push(container(txt_med("Servicios").size(11).color(p.ink3)).padding([0, 10]));
    for (label, tab, icon) in [
        ("YouTube", SettingsTab::Youtube, icons::play(13.0, if app.settings_tab == SettingsTab::Youtube { p.accent } else { p.ink2 }).into()),
    ] {
        if let Some(el) = nav_item(label, tab, icon, app.settings_tab == tab) {
            side = side.push(el);
        }
    }

    // Aplicación
    side = side
        .push(Space::with_height(8))
        .push(container(txt_med("Aplicación").size(11).color(p.ink3)).padding([0, 10]));
    for (label, tab, icon) in [
        ("Privacidad", SettingsTab::Privacy, icons::heart(14.0, if app.settings_tab == SettingsTab::Privacy { p.accent } else { p.ink2 }, false).into()),
        ("Almacenamiento", SettingsTab::Storage, icons::library(14.0, if app.settings_tab == SettingsTab::Storage { p.accent } else { p.ink2 }).into()),
        ("Red", SettingsTab::Network, icons::link(14.0, if app.settings_tab == SettingsTab::Network { p.accent } else { p.ink2 }).into()),
        ("Herramientas", SettingsTab::System, icons::settings(14.0, if app.settings_tab == SettingsTab::System { p.accent } else { p.ink2 }).into()),
        ("Acerca de Vortex", SettingsTab::About, icons::vortex_logo(14.0, if app.settings_tab == SettingsTab::About { p.accent } else { p.ink2 }).into()),
    ] {
        if let Some(el) = nav_item(label, tab, icon, app.settings_tab == tab) {
            side = side.push(el);
        }
    }

    let thin_dir = scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(4)
            .scroller_width(4)
            .margin(2),
    );

    let sidebar = container(
        scrollable(side)
            .direction(thin_dir)
            .style(thin_scrollbar_style(p))
            .height(Length::Fill),
    )
    .width(232)
    .height(Length::Fill)
    .padding([14, 10])
    .style(move |_| container::Style {
        background: Some(Background::Color(if crate::ui::tempest::ENABLED {
            Color { a: 0.05, ..p.ink }
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.22)
        })),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: if crate::ui::tempest::ENABLED { 34.0 } else { 18.0 },
                bottom_left: if crate::ui::tempest::ENABLED { 34.0 } else { 18.0 },
                top_right: 0.0,
                bottom_right: 0.0,
            },
        },
        ..Default::default()
    });

    let divider = container(Space::new(1, Length::Fill))
        .width(1)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            ..Default::default()
        });

    let right_body: Element<'_, Message> = match app.settings_tab {
        SettingsTab::Language => language_pane(app, p),
        SettingsTab::Startup => startup_pane(app, p),
        SettingsTab::Updates => updates_pane(app, p),
        SettingsTab::Playback => playback_pane(app, p),
        SettingsTab::BetweenSongs => between_songs_pane(app, p),
        SettingsTab::Sound => sound_pane(app, p),
        SettingsTab::Spatial => spatial_pane(app, p),
        SettingsTab::Lyrics => lyrics_pane(app, p),
        SettingsTab::Theme => theme_pane(app, p),
        SettingsTab::Fonts => fonts_pane(p),
        SettingsTab::Background if crate::ui::tempest::ENABLED => column![
            crate::ui::tempest_look::picture_settings(app, p),
            Space::with_height(18),
            background_pane(app, p),
        ]
        .into(),
        SettingsTab::Background => background_pane(app, p),
        SettingsTab::Player => player_pane(p),
        SettingsTab::Motion => motion_pane(app, p),
        SettingsTab::Notch => notch_pane(app, p),
        SettingsTab::Shortcuts => shortcuts_pane(p),
        SettingsTab::Youtube => youtube_pane(p),
        SettingsTab::Privacy => privacy_pane(app, p),
        SettingsTab::Storage => storage_pane(p),
        SettingsTab::Network => network_pane(app, p),
        SettingsTab::System => system_pane(app, p),
        SettingsTab::About => about_pane(p),
    };

    let close_btn = button(icons::win_close(14.0, p.ink2))
        .width(32)
        .height(32)
        .padding(9)
        .style(subtle_button_style(p, false, 16.0))
        .on_press(Message::CloseSettings);

    let right_col = column![
        row![horizontal_space(), close_btn].padding([12, 14]),
        scrollable(container(right_body).padding([0, 26]).width(Length::Fill))
            .direction(thin_dir)
            .style(thin_scrollbar_style(p))
            .height(Length::Fill),
        Space::with_height(16),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    let modal = container(row![sidebar, divider, right_col].height(Length::Fill))
    .width(900)
    .height(610)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(popover_bg(p))),
        border: Border {
            color: panel_rim(p),
            width: 1.0,
            radius: if crate::ui::tempest::ENABLED { 34.0 } else { 18.0 }.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.68),
            offset: iced::Vector::new(0.0, 20.0),
            blur_radius: 48.0,
        },
        ..Default::default()
    });

    let backdrop = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.54))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseSettings);

    // Absorb clicks inside Settings so clicking non-button areas NEVER closes the Settings modal!
    let centered = container(mouse_area(modal).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    crate::ui::motion::AnimatedPop::new(
        stack![backdrop, centered]
            .width(Length::Fill)
            .height(Length::Fill),
        app.settings_anim,
        14.0,
    )
    .into()
}

fn card_box<'a>(content: impl Into<Element<'a, Message>>, p: Palette) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.42, ..p.raised })),
            border: Border {
                color: tray_rim(p),
                width: 1.0,
                radius: 14.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn language_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let is_es = app.config.language == Language::Es;
    let is_en = app.config.language == Language::En;

    let lang_row = |native: &'static str, sub: &'static str, selected: bool, target: Language| {
        button(
            row![
                column![
                    txt_semi(native).size(14).color(if selected { p.ink } else { p.ink2 }),
                    txt(sub).size(12).color(p.ink3),
                ]
                .spacing(2)
                .width(Length::Fill),
                if selected {
                    txt_bold("✓").size(15).color(p.accent)
                } else {
                    txt("").size(15).color(p.ink3)
                },
            ]
            .align_y(Alignment::Center)
            .padding([6, 8]),
        )
        .width(Length::Fill)
        .style(transparent_row_style(p, selected))
        .on_press(Message::SetLanguage(target))
    };

    let list = column![
        lang_row("Español", "Spanish", is_es, Language::Es),
        lang_row("English", "Inglés", is_en, Language::En),
    ]
    .spacing(6);

    column![
        txt_bold("Idioma").size(24).color(p.ink),
        txt("Menús, botones y mensajes").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(list, p),
    ]
    .spacing(6)
    .into()
}

fn startup_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let active_name = app
        .config
        .profiles
        .iter()
        .find(|pr| pr.id == app.config.active_profile_id)
        .map(|pr| pr.name.as_str())
        .unwrap_or("Sin perfil");

    column![
        txt_bold("Inicio y ventana").size(24).color(p.ink),
        txt("Perfiles y comportamiento de la ventana sin bordes al abrir Vortex").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi(format!("Perfil activo: {active_name}")).size(14).color(p.ink),
                        txt("Cada perfil guarda su propio tema, diseño de inicio y ecualizador")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med("Cambiar perfil").size(12))
                        .padding([6, 14])
                        .style(accent_button_style(p, 14.0))
                        .on_press(Message::OpenProfileGate),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    column![
                        txt_semi("Elegir perfil al abrir Vortex").size(14).color(p.ink),
                        txt("Muestra la pantalla de selección y creación de perfiles antes de entrar")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.ask_profile_on_launch { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.ask_profile_on_launch, 14.0))
                        .on_press(Message::ToggleAskProfileOnLaunch),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(6),
            p,
        ),
        card_box(
            column![
                row![
                    column![
                        txt_semi("Recordar última pantalla").size(14).color(p.ink),
                        txt("Conserva tus preferencias de biblioteca y tema al volver a abrir")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.remember_last_view { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.remember_last_view, 14.0))
                        .on_press(Message::ToggleRememberLastView),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    column![
                        txt_semi("Abrir ventana maximizada").size(14).color(p.ink),
                        txt("Arranca Vortex ocupando toda la pantalla")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.launch_maximized { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.launch_maximized, 14.0))
                        .on_press(Message::ToggleLaunchMaximized),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(6),
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn youtube_pane<'a>(p: Palette) -> Element<'a, Message> {
    column![
        txt_bold("YouTube Music").size(24).color(p.ink),
        txt("Catálogo y reproducción directa sin inicio de sesión").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                txt_semi("Modo invitado nativo en Rust activo").size(14).color(p.ink),
                txt("Vortex consulta YouTube Music directamente mediante Innertube con cliente invitado, decodificación DASH/AAC automática y respaldo a SoundCloud.")
                    .size(12)
                    .color(p.ink3),
            ]
            .spacing(6),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn privacy_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    column![
        txt_bold("Privacidad").size(24).color(p.ink),
        txt("Controla tu historial local y registro de estadísticas").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                column![
                    txt_semi("Pausar registro de historial y estadísticas").size(14).color(p.ink),
                    txt("Cuando está activado, tus reproducciones no se guardan en Estadísticas")
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.pause_stats { "Pausado" } else { "Activo" }).size(12))
                    .padding([6, 14])
                    .style(toggle_accent_button_style(p, app.config.pause_stats, 14.0))
                    .on_press(Message::TogglePauseStats),
            ]
            .align_y(Alignment::Center),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn network_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    column![
        txt_bold("Red").size(24).color(p.ink),
        txt("Modo sin conexión y comportamiento en red").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                column![
                    txt_semi("Modo sin conexión").size(14).color(p.ink),
                    txt("Reproduce únicamente tu biblioteca local y canciones ya cacheadas")
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.offline_mode { "Activado" } else { "Desactivado" }).size(12))
                    .padding([6, 14])
                    .style(toggle_accent_button_style(p, app.config.offline_mode, 14.0))
                    .on_press(Message::ToggleOfflineMode),
            ]
            .align_y(Alignment::Center),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn updates_pane<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let cur_ver = env!("CARGO_PKG_VERSION");
    let badge_text = if let Some(ref upd) = app.update_available {
        format!("v{} disponible", upd.version)
    } else if app.update_checking {
        "Comprobando…".to_string()
    } else {
        "Al día".to_string()
    };

    let mut col = column![
        txt_bold("Actualizaciones").size(24).color(p.ink),
        txt("Versión instalada de Vortex").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi(format!("Vortex {cur_ver} (100 % Rust nativo)")).size(15).color(p.ink),
                        txt("Compilación nativa 100 % Rust con motor Vortex Core integrado y soporte AAC/Opus/FLAC/MP3.")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    txt_med(badge_text).size(12).color(p.accent),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    button(
                        txt_med(if app.update_checking {
                            "Comprobando…"
                        } else {
                            "Buscar actualizaciones"
                        })
                        .size(12)
                        .color(p.ink),
                    )
                    .padding([8, 14])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::CheckForUpdate(false)),
                ]
                .spacing(10),
            ]
            .spacing(4),
            p,
        ),
    ]
    .spacing(8);

    if let Some(ref upd) = app.update_available {
        let mut upd_col = column![
            txt_bold("Nueva versión disponible").size(16).color(p.accent),
            txt_semi(format!("Vortex v{}", upd.version)).size(14).color(p.ink),
            txt("Se descargará el instalador, se actualizará Vortex sin perder tus perfiles ni playlists y se reabrirá automáticamente.")
                .size(12)
                .color(p.ink2),
        ]
        .spacing(5);

        if !upd.notes.trim().is_empty() {
            upd_col = upd_col
                .push(Space::with_height(4))
                .push(txt(upd.notes.clone()).size(11.5).color(p.ink3));
        }

        upd_col = upd_col.push(Space::with_height(8)).push(
            button(
                txt_semi(if app.update_installing {
                    "Descargando actualización…"
                } else {
                    "Actualizar ahora"
                })
                .size(12.5)
                .color(p.on_accent),
            )
            .padding([9, 18])
            .style(accent_button_style(p, 14.0))
            .on_press(Message::InstallUpdate),
        );

        col = col.push(card_box(upd_col, p));
    } else if let Some(ref msg) = app.update_status_msg {
        col = col.push(txt(msg.clone()).size(12).color(p.ink2));
    }

    col.into()
}

fn playback_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let repeat_label = match app.config.repeat {
        RepeatMode::Off => "Desactivado",
        RepeatMode::All => "Repetir lista",
        RepeatMode::One => "Repetir canción",
    };

    let quality_card = card_box(
        column![
            txt_semi("Calidad de audio en streaming").size(14).color(p.ink),
            txt("Selecciona la calidad preferida al reproducir desde YouTube Music y SoundCloud")
                .size(12)
                .color(p.ink3),
            Space::with_height(8),
            row![
                button(txt_med("Alta (AAC/Opus)").size(12))
                    .padding([6, 14])
                    .style(subtle_button_style(p, app.config.audio_quality == "Alta (AAC/Opus)", 14.0))
                    .on_press(Message::SetAudioQuality("Alta (AAC/Opus)".into())),
                button(txt_med("Equilibrada").size(12))
                    .padding([6, 14])
                    .style(subtle_button_style(p, app.config.audio_quality == "Equilibrada", 14.0))
                    .on_press(Message::SetAudioQuality("Equilibrada".into())),
                button(txt_med("Ahorro de datos").size(12))
                    .padding([6, 14])
                    .style(subtle_button_style(p, app.config.audio_quality == "Ahorro de datos", 14.0))
                    .on_press(Message::SetAudioQuality("Ahorro de datos".into())),
            ]
            .spacing(8),
        ]
        .spacing(4),
        p,
    );

    let speed_card = card_box(
        column![
            row![
                column![
                    txt_semi("Velocidad de reproducción").size(14).color(p.ink),
                    txt("Ajusta el ritmo en tiempo real").size(12).color(p.ink3),
                ]
                .spacing(2)
                .width(Length::Fill),
                txt_bold(format!("{:.2}×", app.config.speed)).size(15).color(p.accent),
            ]
            .align_y(Alignment::Center),
            Space::with_height(8),
            slider(0.5_f32..=2.0_f32, app.config.speed, Message::SetSpeed)
                .step(0.05_f32)
                .width(Length::Fill),
            row![
                button(txt("0.75×").size(12))
                    .padding([5, 12])
                    .style(subtle_button_style(p, (app.config.speed - 0.75).abs() < 0.03, 12.0))
                    .on_press(Message::SetSpeed(0.75)),
                button(txt("1.00× (Normal)").size(12))
                    .padding([5, 12])
                    .style(subtle_button_style(p, (app.config.speed - 1.0).abs() < 0.03, 12.0))
                    .on_press(Message::SetSpeed(1.0)),
                button(txt("1.25×").size(12))
                    .padding([5, 12])
                    .style(subtle_button_style(p, (app.config.speed - 1.25).abs() < 0.03, 12.0))
                    .on_press(Message::SetSpeed(1.25)),
                button(txt("1.50×").size(12))
                    .padding([5, 12])
                    .style(subtle_button_style(p, (app.config.speed - 1.5).abs() < 0.03, 12.0))
                    .on_press(Message::SetSpeed(1.5)),
            ]
            .spacing(8),
        ]
        .spacing(6),
        p,
    );

    let mode_card = card_box(
        column![
            row![
                column![
                    txt_semi("Modo aleatorio").size(14).color(p.ink),
                    txt("Mezcla el orden de la cola").size(12).color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.shuffle { "Activado" } else { "Desactivado" }).size(12))
                    .padding([6, 14])
                    .style(toggle_accent_button_style(p, app.config.shuffle, 14.0))
                    .on_press(Message::ToggleShuffle),
            ]
            .align_y(Alignment::Center),
            Space::with_height(10),
            row![
                column![
                    txt_semi("Repetición").size(14).color(p.ink),
                    txt("Comportamiento al terminar la canción o cola").size(12).color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(repeat_label).size(12))
                    .padding([6, 14])
                    .style(subtle_button_style(p, app.config.repeat != RepeatMode::Off, 14.0))
                    .on_press(Message::CycleRepeat),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(6),
        p,
    );

    column![
        txt_bold("Reproducción").size(24).color(p.ink),
        txt("Calidad, velocidad, repetición y cola").size(13).color(p.ink3),
        Space::with_height(8),
        quality_card,
        speed_card,
        mode_card,
    ]
    .spacing(10)
    .into()
}

fn between_songs_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    column![
        txt_bold("Entre canciones").size(24).color(p.ink),
        txt("Fundido cruzado y nivelación de volumen entre pistas").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi("Fundido entre canciones").size(14).color(p.ink),
                        txt("Suaviza el cambio al pasar a la siguiente pista").size(12).color(p.ink3),
                    ]
                    .width(Length::Fill),
                    txt_bold(if app.config.crossfade_sec == 0 {
                        "Desactivado".into()
                    } else {
                        format!("{} s", app.config.crossfade_sec)
                    })
                    .size(13)
                    .color(p.accent),
                ]
                .align_y(Alignment::Center),
                Space::with_height(8),
                row![
                    for_cf_btn(0, "0 s", app.config.crossfade_sec, p),
                    for_cf_btn(2, "2 s", app.config.crossfade_sec, p),
                    for_cf_btn(4, "4 s", app.config.crossfade_sec, p),
                    for_cf_btn(6, "6 s", app.config.crossfade_sec, p),
                    for_cf_btn(8, "8 s", app.config.crossfade_sec, p),
                ]
                .spacing(8),
            ]
            .spacing(4),
            p,
        ),
        card_box(
            row![
                column![
                    txt_semi("Normalizar volumen").size(14).color(p.ink),
                    txt("Mantiene un nivel de sonoridad uniforme entre canciones distintas")
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.normalize_volume { "Activado" } else { "Desactivado" }).size(12))
                    .padding([6, 14])
                    .style(toggle_accent_button_style(p, app.config.normalize_volume, 14.0))
                    .on_press(Message::ToggleNormalize),
            ]
            .align_y(Alignment::Center),
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn for_cf_btn<'a>(sec: u8, label: &'static str, active: u8, p: Palette) -> Element<'a, Message> {
    button(txt_med(label).size(12))
        .padding([6, 12])
        .style(subtle_button_style(p, sec == active, 12.0))
        .on_press(Message::SetCrossfade(sec))
        .into()
}

fn sound_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let mut presets = column![].spacing(8);
    for chunk in EQ_PRESETS.chunks(4) {
        let mut r = row![].spacing(8);
        for &(name, bands) in chunk {
            let active = app.config.eq_preset == name;
            r = r.push(
                button(txt_med(name).size(12))
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(subtle_button_style(p, active, 12.0))
                    .on_press(Message::ApplyEqPreset(name.into(), bands)),
            );
        }
        presets = presets.push(r);
    }

    column![
        txt_bold("Sonido").size(24).color(p.ink),
        txt("Ecualizador biquad de 10 bandas en Rust en tiempo real").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                column![
                    txt_semi("Ecualizador de 10 bandas").size(14).color(p.ink),
                    txt(format!("Preajuste actual: {}", app.config.eq_preset))
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.eq_enabled { "Activado" } else { "Desactivado" }).size(12))
                    .padding([7, 14])
                    .style(toggle_accent_button_style(p, app.config.eq_enabled, 14.0))
                    .on_press(Message::ToggleEq),
                button(txt_med("Abrir espectro").size(12))
                    .padding([7, 14])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::Navigate(Screen::Equalizer)),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            p,
        ),
        card_box(
            column![
                txt_semi("Preajustes rápidos").size(14).color(p.ink),
                Space::with_height(6),
                presets,
            ]
            .spacing(4),
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn spatial_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let modes = [
        ("Desactivado", "Audio estéreo directo sin coloración", [0.0; 10]),
        ("Estudio", "Presencia clara y escena equilibrada", [1.0, 0.5, 0.0, 0.5, 1.5, 1.5, 1.0, 1.5, 2.0, 1.5]),
        ("Sala amplia", "Calidez envolvente con agudos aireados", [3.0, 2.0, 1.0, 0.0, -0.5, 0.5, 1.5, 2.5, 3.0, 2.5]),
        ("Concierto", "Escenario amplio con graves profundos y brillo", [4.5, 3.5, 1.5, 0.0, -1.0, 0.5, 2.0, 3.5, 4.0, 3.5]),
    ];

    let mut list = column![].spacing(8);
    for (name, desc, bands) in modes {
        let active = app.config.spatial_mode == name;
        list = list.push(
            button(
                row![
                    column![
                        txt_semi(name).size(14).color(if active { p.accent } else { p.ink }),
                        txt(desc).size(12).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    txt_bold(if active { "✓" } else { "" }).size(14).color(p.accent),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(subtle_button_style(p, active, 12.0))
            .on_press(Message::SetSpatialMode(name.into(), bands)),
        );
    }

    column![
        txt_bold("Sonido espacial").size(24).color(p.ink),
        txt("Perfiles de escena sonora y amplitud estéreo").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(list, p),
    ]
    .spacing(8)
    .into()
}

fn lyrics_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    column![
        txt_bold("Letras").size(24).color(p.ink),
        txt("Letras sincronizadas en tiempo real (LRCLIB y archivos .lrc locales)")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi("Buscar letras automáticamente").size(14).color(p.ink),
                        txt("Carga la letra sincronizada al empezar cada canción")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.auto_lyrics { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.auto_lyrics, 14.0))
                        .on_press(Message::ToggleAutoLyrics),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                row![
                    txt_semi("Tamaño de texto en Letras").size(14).color(p.ink).width(Length::Fill),
                    txt_bold(format!("{} %", (app.config.lyrics_scale * 100.0).round() as i32))
                        .size(13)
                        .color(p.accent),
                ],
                slider(0.8_f32..=1.4_f32, app.config.lyrics_scale, Message::SetLyricsScale)
                    .step(0.05_f32)
                    .width(Length::Fill),
            ]
            .spacing(6),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn theme_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    if crate::ui::tempest::ENABLED {
        return crate::ui::tempest::settings_pane(app, p);
    }
    let mode_row = card_box(
        row![
            column![
                txt_semi("Claro y oscuro").size(14).color(p.ink),
                txt("Cambia entre apariencia nocturna y clara en cualquier tema")
                    .size(12)
                    .color(p.ink3),
            ]
            .width(Length::Fill),
            button(
                row![
                    icons::moon(13.0, if app.config.mode == ThemeMode::Dark { p.on_accent } else { p.ink2 }),
                    txt_med("Oscuro").size(12),
                ]
                .align_y(Alignment::Center)
                .spacing(6),
            )
            .padding([7, 15])
            .style(toggle_accent_button_style(p, app.config.mode == ThemeMode::Dark, 14.0))
            .on_press(Message::SetThemeMode(ThemeMode::Dark)),
            button(
                row![
                    icons::sun(13.0, if app.config.mode == ThemeMode::Light { p.on_accent } else { p.ink2 }),
                    txt_med("Claro").size(12),
                ]
                .align_y(Alignment::Center)
                .spacing(6),
            )
            .padding([7, 15])
            .style(toggle_accent_button_style(p, app.config.mode == ThemeMode::Light, 14.0))
            .on_press(Message::SetThemeMode(ThemeMode::Light)),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        p,
    );

    // Optional Downloadable Styles Pack (DLC) + Visual Style selector
    let style_card = if app.styles_pack_installed {
        let mut style_row = row![].spacing(8);
        for &st in VisualStyle::ALL {
            let active = app.config.visual_style == st;
            style_row = style_row.push(
                button(
                    column![
                        txt_semi(st.label())
                            .size(12.5)
                            .color(if active { p.accent } else { p.ink }),
                        txt(match st {
                            VisualStyle::Classic => "Equilibrado",
                            VisualStyle::LiquidGlass => "Cristal líquido",
                            VisualStyle::Glow => "Bordes neón",
                            VisualStyle::Oled => "Negro puro",
                        })
                        .size(10.5)
                        .color(p.ink3),
                    ]
                    .align_x(Alignment::Center)
                    .spacing(2),
                )
                .width(Length::Fill)
                .padding([10, 8])
                .style(subtle_button_style(p, active, 12.0))
                .on_press(Message::SetVisualStyle(st)),
            );
        }
        card_box(
            column![
                row![
                    txt_semi("Estilo visual (Pack de Estilos ✓)").size(14).color(p.ink),
                    horizontal_space(),
                    button(txt_med("Desinstalar pack").size(11).color(Color::from_rgb8(248, 113, 113)))
                        .padding([4, 10])
                        .style(subtle_button_style(p, false, 10.0))
                        .on_press(Message::UninstallStylesPack),
                ]
                .align_y(Alignment::Center),
                txt("Liquid Glass y Glow pueden consumir un poco más de GPU/RAM.")
                    .size(11.5)
                    .color(p.ink3),
                Space::with_height(10),
                style_row,
            ]
            .spacing(2),
            p,
        )
    } else {
        card_box(
            column![
                txt_semi("Contenido descargable · Pack de Estilos").size(14).color(p.ink),
                txt("Añade Liquid Glass, Glow, OLED, modos Aura y Arcade, y 10 colores extra. Aviso: puede consumir un poco más de GPU/RAM.")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(10),
                row![
                    button(
                        txt_semi(if app.styles_pack_busy {
                            "Descargando…"
                        } else {
                            "Descargar Pack de Estilos"
                        })
                        .size(12)
                        .color(p.on_accent),
                    )
                    .padding([8, 16])
                    .style(accent_button_style(p, 12.0))
                    .on_press(Message::DownloadStylesPack),
                    button(txt_med("Ver en la web / GitHub").size(12).color(p.ink2))
                        .padding([8, 14])
                        .style(subtle_button_style(p, false, 12.0))
                        .on_press(Message::OpenExternalUrl("https://sasukelol21.github.io/Vortex/#packs".into())),
                ]
                .spacing(8),
            ]
            .spacing(3),
            p,
        )
    };

    // Selectable Home Screen Layouts right inside Tema too!
    let visible_layouts: Vec<HomeLayout> = HomeLayout::ALL
        .iter()
        .copied()
        .filter(|hl| app.styles_pack_installed || !matches!(hl, HomeLayout::Aura | HomeLayout::Arcade))
        .collect();
    let mut layout_col = column![].spacing(8);
    for chunk in visible_layouts.chunks(3) {
        let mut layout_row = row![].spacing(10);
        for &hl in chunk {
            let active = app.config.home_layout == hl;
            let preview = canvas(HomeLayoutPreviewCanvas {
                layout: hl,
                palette: p,
                active,
            })
            .width(Length::Fill)
            .height(Length::Fixed(72.0));

            layout_row = layout_row.push(
                button(
                    column![
                        preview,
                        Space::with_height(6),
                        txt_semi(hl.label())
                            .size(12)
                            .color(if active { p.accent } else { p.ink }),
                        txt(match hl {
                            HomeLayout::Classic => "Por defecto",
                            HomeLayout::Bento => "Mosaico",
                            HomeLayout::Editorial => "Inmersivo",
                            HomeLayout::Compact => "Lista rápida",
                            HomeLayout::Aura => "3 paneles + reloj",
                            HomeLayout::Arcade => "Estilo ritmo",
                        })
                        .size(10.5)
                        .color(p.ink3),
                    ]
                    .align_x(Alignment::Center)
                    .spacing(1),
                )
                .width(Length::Fill)
                .padding([6, 6])
                .style(transparent_row_style(p, active))
                .on_press(Message::SetHomeLayout(hl)),
            );
        }
        layout_col = layout_col.push(layout_row);
    }

    let layout_card = card_box(
        column![
            txt_semi("Diseño de la pantalla principal").size(14).color(p.ink),
            txt("También puedes cambiarlo en vivo desde la esquina superior derecha de Inicio")
                .size(12)
                .color(p.ink3),
            Space::with_height(10),
            layout_col,
        ]
        .spacing(2),
        p,
    );

    // Custom Accent Swatch Overrides
    let accent_swatches: [[u8; 3]; 9] = [
        [0xc8, 0x9e, 0xff],
        [0xf5, 0x7a, 0xe8],
        [0xb6, 0xa8, 0xff],
        [0x82, 0x94, 0xff],
        [0xff, 0x70, 0xa6],
        [0x67, 0xd8, 0xf7],
        [0x6e, 0xe7, 0xb7],
        [0xff, 0xbe, 0x55],
        [0xf5, 0xf3, 0xff],
    ];
    let mut swatch_row = row![
        button(
            txt_med("Del tema")
                .size(11.5)
                .color(if app.config.custom_accent.is_none() { p.on_accent } else { p.ink2 }),
        )
        .padding([6, 12])
        .style(toggle_accent_button_style(p, app.config.custom_accent.is_none(), 14.0))
        .on_press(Message::SetCustomAccent(None)),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    for rgb in accent_swatches {
        let selected = app.config.custom_accent == Some(rgb);
        let sw_c = Color::from_rgb8(rgb[0], rgb[1], rgb[2]);
        swatch_row = swatch_row.push(
            button(
                container(Space::with_width(20).height(20)).style(move |_| container::Style {
                    background: Some(Background::Color(sw_c)),
                    border: Border {
                        color: if selected { p.ink } else { Color { a: 0.25, ..Color::WHITE } },
                        width: if selected { 2.2 } else { 1.0 },
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                }),
            )
            .padding(2)
            .style(move |_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .on_press(Message::SetCustomAccent(Some(rgb))),
        );
    }

    let accent_card = card_box(
        column![
            txt_semi("Color de acento personalizado").size(14).color(p.ink),
            txt("Combina cualquier tema con tu color de acento favorito en toda la app")
                .size(12)
                .color(p.ink3),
            Space::with_height(10),
            swatch_row,
        ]
        .spacing(2),
        p,
    );

    let tile_grid = |items: &[ThemeId]| -> Element<'_, Message> {
        let mut grid = column![].spacing(12);
        for chunk in items.chunks(3) {
            let mut r = row![].spacing(12);
            for &tid in chunk {
                let active = app.config.theme == tid;
                let tp = tid.palette(app.config.mode);
                let preview = canvas(ThemeTileCanvas {
                    id: tid,
                    mode: app.config.mode,
                    active,
                })
                .width(Length::Fill)
                .height(Length::Fixed(86.0));

                let dot = |c: Color| {
                    container(Space::with_width(7).height(7)).style(move |_| container::Style {
                        background: Some(Background::Color(c)),
                        border: Border {
                            color: Color { a: 0.18, ..p.ink },
                            width: 0.6,
                            radius: 4.0.into(),
                        },
                        ..Default::default()
                    })
                };

                r = r.push(
                    button(
                        column![
                            preview,
                            Space::with_height(6),
                            row![
                                txt_semi(tid.name())
                                    .size(12)
                                    .color(if active { p.accent } else { p.ink }),
                                horizontal_space(),
                                row![dot(tp.field), dot(tp.raised), dot(tp.accent)].spacing(3),
                            ]
                            .align_y(Alignment::Center)
                            .width(Length::Fill)
                            .padding([0, 2]),
                        ],
                    )
                    .width(Length::Fill)
                    .padding([6, 6])
                    .style(transparent_row_style(p, active))
                    .on_press(Message::SetTheme(tid)),
                );
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::with_width(Length::Fill));
            }
            grid = grid.push(r);
        }
        grid.into()
    };

    let purples = [
        ThemeId::Violet,
        ThemeId::Velvet,
        ThemeId::Amethyst,
        ThemeId::Obsidian,
        ThemeId::Lavender,
        ThemeId::Orchid,
        ThemeId::Plum,
        ThemeId::Nebula,
        ThemeId::Lilac,
    ];
    let classics = [
        ThemeId::Midnight,
        ThemeId::Ink,
        ThemeId::Frost,
        ThemeId::Moss,
        ThemeId::Matcha,
        ThemeId::Amber,
        ThemeId::Dusk,
        ThemeId::Blossom,
    ];

    column![
        txt_bold("Tema y apariencia").size(24).color(p.ink),
        txt("Estilos de la pantalla principal, 9 tonos morados, temas clásicos y acento personalizado")
            .size(13)
            .color(p.ink3),
        Space::with_height(8),
        mode_row,
        style_card,
        layout_card,
        card_box(
            column![
                txt_semi("Colección morada (9 tonos)").size(14).color(p.ink),
                Space::with_height(8),
                tile_grid(&purples),
            ],
            p,
        ),
        accent_card,
        card_box(
            column![
                txt_semi("Temas clásicos").size(14).color(p.ink),
                Space::with_height(8),
                tile_grid(&classics),
            ],
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn fonts_pane<'a>(p: Palette) -> Element<'a, Message> {
    column![
        txt_bold("Fuentes").size(24).color(p.ink),
        txt("Tipografía geométrica moderna integrada con soporte multilingüe")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                txt_semi("Onest (Regular · Medium · SemiBold · Bold)").size(15).color(p.ink),
                txt("Incrustada directamente en Vortex con respaldo automático a Yu Gothic para japonés y CJK.")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(12),
                txt_bold("Vista previa · 唱 - Show · うっせぇわ · Take Me to the Beach")
                    .size(16)
                    .color(p.accent),
            ]
            .spacing(4),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn background_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let fps_choices: [(u8, &'static str); 5] = [
        (0, "Estático"),
        (8, "8 FPS"),
        (15, "15 FPS"),
        (30, "30 FPS"),
        (60, "60 FPS"),
    ];
    let mut fps_row = row![].spacing(6);
    for (fps, lbl) in fps_choices {
        let active = app.config.aurora_fps == fps;
        fps_row = fps_row.push(
            button(txt_med(lbl).size(11.5))
                .padding([6, 12])
                .style(toggle_accent_button_style(p, active, 12.0))
                .on_press(Message::SetAuroraFps(fps)),
        );
    }

    let cover_choices: [(u16, &'static str); 3] = [
        (128, "Ahorro RAM (128 px)"),
        (256, "Nítida (256 px)"),
        (384, "Ultra HD (384 px)"),
    ];
    let mut cover_row = row![].spacing(6);
    for (px, lbl) in cover_choices {
        let active = app.config.cover_quality_px == px;
        cover_row = cover_row.push(
            button(txt_med(lbl).size(11.5))
                .padding([6, 12])
                .style(toggle_accent_button_style(p, active, 12.0))
                .on_press(Message::SetCoverQuality(px)),
        );
    }

    let backends = [
        GraphicsBackend::OpenGL,
        GraphicsBackend::UltraLight,
        GraphicsBackend::Vulkan,
        GraphicsBackend::Dx12,
    ];
    let mut gpu_row = row![].spacing(6);
    for bk in backends {
        let active = app.config.graphics_backend == bk;
        gpu_row = gpu_row.push(
            button(txt_med(bk.label()).size(11.5))
                .padding([6, 11])
                .style(toggle_accent_button_style(p, active, 12.0))
                .on_press(Message::SetGraphicsBackend(bk)),
        );
    }

    column![
        txt_bold("Fondo y rendimiento").size(24).color(p.ink),
        txt("Aurora en GPU, FPS del fondo, tinte de portada y motor gráfico de bajo consumo")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi("Aurora animada de fondo").size(14).color(p.ink),
                        txt("Desactívala para un fondo estático de consumo mínimo")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.aurora_enabled { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.aurora_enabled, 14.0))
                        .on_press(Message::ToggleAurora),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    column![
                        txt_semi("Aurora reactiva a los graves").size(14).color(p.ink),
                        txt("El brillo del fondo pulsa suavemente al ritmo real de la música")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.aurora_bass_reactive { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.aurora_bass_reactive, 14.0))
                        .on_press(Message::ToggleAuroraBassReactive),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    column![
                        txt_semi("Tinte dinámico de portada").size(14).color(p.ink),
                        txt("Adapta suavemente el color de la aurora y la barra a la portada actual")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.cover_tint_enabled { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.cover_tint_enabled, 14.0))
                        .on_press(Message::ToggleCoverTint),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                txt_semi("FPS del fondo (Aurora)").size(14).color(p.ink),
                txt("Controla la fluidez del fondo animado frente al uso de CPU/GPU (las animaciones de menús y scroll siempre van a 60 FPS)")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(6),
                fps_row,
            ]
            .spacing(4),
            p,
        ),
        card_box(
            column![
                txt_semi("Calidad de portadas e imágenes").size(14).color(p.ink),
                txt("Elige entre máxima nitidez (Lanczos HD) o consumo mínimo de memoria. Se aplica al instante.")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(8),
                cover_row,
            ]
            .spacing(4),
            p,
        ),
        card_box(
            column![
                txt_semi("Motor gráfico (consumo de RAM)").size(14).color(p.ink),
                txt("Si en tu tarjeta gráfica (AMD / Intel) el consumo supera los 120 MB, elige «Ultra-ligero (~45 MB)» y reinicia Vortex.")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(8),
                gpu_row,
            ]
            .spacing(4),
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn player_pane<'a>(p: Palette) -> Element<'a, Message> {
    column![
        txt_bold("Reproductor").size(24).color(p.ink),
        txt("Isla inferior interactiva e integración con Windows Media (SMTC)")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                txt_semi("Barra completa interactiva (Scrubber)").size(14).color(p.ink),
                txt("Haz clic o arrastra en cualquier parte de la barra inferior para adelantar o retroceder sin cortes. El lado izquierdo se colorea con el tono de la portada y el derecho muestra el resto de la canción.")
                    .size(12)
                    .color(p.ink3),
            ]
            .spacing(6),
            p,
        ),
        card_box(
            column![
                txt_semi("Windows Media Session (SMTC) activo").size(14).color(p.ink),
                txt("Publica título, artista, portada y progreso en vivo al sistema de Windows para Wallpaper Engine (fondos reactivos y letras), la pantalla de bloqueo y las teclas multimedia.")
                    .size(12)
                    .color(p.ink3),
            ]
            .spacing(6),
            p,
        ),
    ]
    .spacing(10)
    .into()
}

fn motion_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    column![
        txt_bold("Movimiento").size(24).color(p.ink),
        txt("Animaciones de cambio de pestaña, carrusel con inercia y aurora")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                column![
                    txt_semi("Reducir movimiento").size(14).color(p.ink),
                    txt("Desactiva transiciones suaves entre pantallas y el movimiento continuo de la aurora")
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med(if app.config.reduced_motion { "Activado" } else { "Desactivado" }).size(12))
                    .padding([6, 14])
                    .style(toggle_accent_button_style(p, app.config.reduced_motion, 14.0))
                    .on_press(Message::ToggleReducedMotion),
            ]
            .align_y(Alignment::Center),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn shortcuts_pane<'a>(p: Palette) -> Element<'a, Message> {
    let shortcut = |keys: &'static str, desc: &'static str| {
        row![
            txt(desc).size(13).color(p.ink2).width(Length::Fill),
            container(txt_med(keys).size(11).color(p.ink))
                .padding([4, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.12, ..p.ink })),
                    border: Border {
                        color: Color { a: 0.16, ..p.ink },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
        ]
        .align_y(Alignment::Center)
        .padding([4, 2])
    };

    column![
        txt_bold("Atajos").size(24).color(p.ink),
        txt("Navega más rápido por Vortex").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                shortcut("Ctrl + K", "Abrir el buscador flotante o pegar enlace"),
                shortcut("Tab", "Cambiar filtro en el buscador (Todo / Canciones / Artistas…)"),
                shortcut("Esc", "Cerrar buscador, importador o ajustes"),
                shortcut("Rueda / Arrastrar", "Girar el carrusel curvo «Algo nuevo» con inercia"),
                shortcut("Clic / Arrastrar barra", "Adelantar o retroceder en la barra inferior"),
            ]
            .spacing(8),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn storage_pane<'a>(p: Palette) -> Element<'a, Message> {
    column![
        txt_bold("Almacenamiento").size(24).color(p.ink),
        txt("Caché local de canciones reproducidas y portadas")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                column![
                    txt_semi("Caché de audio local").size(14).color(p.ink),
                    txt("Las canciones reproducidas se guardan temporalmente para arrancar al instante la próxima vez.")
                        .size(12)
                        .color(p.ink3),
                ]
                .width(Length::Fill),
                button(txt_med("Limpiar caché").size(12))
                    .padding([8, 16])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::ClearAudioCache),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn system_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let core_status = if app.status_info.healthy {
        "Activo y conectado"
    } else {
        "Iniciando…"
    };
    let yt_status = if app.status_info.yt_dlp_ready {
        "Instalado y listo"
    } else {
        "No instalado (respaldo opcional)"
    };
    let ff_status = if app.status_info.ffmpeg_ready {
        "Integrado (Symphonia nativo)"
    } else {
        "Integrado"
    };

    column![
        txt_bold("Herramientas").size(24).color(p.ink),
        txt("Estado de Vortex Core y utilidades de audio locales").size(13).color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    txt_semi("Motor Vortex Core (Rust integrado)").size(14).color(p.ink).width(Length::Fill),
                    txt_med(core_status).size(12).color(p.accent),
                ],
                row![
                    txt_semi("Decodificador de audio (Symphonia)").size(14).color(p.ink).width(Length::Fill),
                    txt_med(ff_status).size(12).color(p.ink2),
                ],
                row![
                    txt_semi("yt-dlp (respaldo opcional de enlaces)").size(14).color(p.ink).width(Length::Fill),
                    txt_med(yt_status).size(12).color(p.ink2),
                ],
                Space::with_height(10),
                row![
                    button(txt_med("Descargar / actualizar yt-dlp").size(12))
                        .padding([8, 14])
                        .style(accent_button_style(p, 14.0))
                        .on_press(Message::DownloadTool("yt-dlp".into())),
                ]
                .spacing(10),
            ]
            .spacing(10),
            p,
        ),
    ]
    .spacing(8)
    .into()
}

fn notch_pane(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let mode_btn = |label: &'static str, m: NotchMode| {
        button(txt_med(label).size(12))
            .padding([6, 13])
            .style(toggle_accent_button_style(p, app.config.notch_mode == m, 12.0))
            .on_press(Message::SetNotchMode(m))
    };
    let exp_btn = |label: &'static str, e: NotchExpand| {
        button(txt_med(label).size(12))
            .padding([6, 13])
            .style(toggle_accent_button_style(p, app.config.notch_expand == e, 12.0))
            .on_press(Message::SetNotchExpand(e))
    };
    let pos_btn = |label: &'static str, pos: NotchPosition| {
        button(txt_med(label).size(12))
            .padding([6, 13])
            .style(toggle_accent_button_style(p, app.config.notch_position == pos, 12.0))
            .on_press(Message::SetNotchPosition(pos))
    };
    let off_btn = |px: u16| {
        button(txt_med(format!("{px} px")).size(12))
            .padding([6, 11])
            .style(toggle_accent_button_style(p, app.config.notch_offset == px, 12.0))
            .on_press(Message::SetNotchOffset(px))
    };

    column![
        txt_bold("Notch (Dynamic Island)").size(24).color(p.ink),
        txt("Isla flotante nativa en el borde superior de tu pantalla")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            column![
                row![
                    column![
                        txt_semi("Mostrar Notch").size(14).color(p.ink),
                        txt("Isla compacta con portada, ondas en directo y controles al expandir")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    row![
                        mode_btn("Auto", NotchMode::Auto),
                        mode_btn("Siempre", NotchMode::Always),
                        mode_btn("No", NotchMode::Off),
                    ]
                    .spacing(6),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                row![
                    column![
                        txt_semi("Expandir isla").size(14).color(p.ink),
                        txt("Cómo abrir los controles completos, letras y cola")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    row![
                        exp_btn("Al pasar", NotchExpand::Hover),
                        exp_btn("Al pulsar", NotchExpand::Click),
                    ]
                    .spacing(6),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                row![
                    column![
                        txt_semi("Posición superior").size(14).color(p.ink),
                        txt("Alineación horizontal en el borde superior del monitor")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    row![
                        pos_btn("Izquierda", NotchPosition::Left),
                        pos_btn("Centro", NotchPosition::Center),
                        pos_btn("Derecha", NotchPosition::Right),
                    ]
                    .spacing(6),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                row![
                    column![
                        txt_semi("Separación superior").size(14).color(p.ink),
                        txt("Distancia desde el borde superior de la pantalla")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    row![off_btn(0), off_btn(4), off_btn(8), off_btn(16)].spacing(6),
                ]
                .align_y(Alignment::Center),
                Space::with_height(12),
                row![
                    column![
                        txt_semi("Siempre visible encima").size(14).color(p.ink),
                        txt("Mantiene la Dynamic Island sobre el resto de ventanas")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.notch_always_on_top { "Activado" } else { "Normal" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.notch_always_on_top, 14.0))
                        .on_press(Message::ToggleNotchOnTop),
                ]
                .align_y(Alignment::Center),
                Space::with_height(10),
                row![
                    column![
                        txt_semi("Mostrar letras en el Notch").size(14).color(p.ink),
                        txt("Permite ver la letra sincronizada dentro de la isla expandida")
                            .size(12)
                            .color(p.ink3),
                    ]
                    .width(Length::Fill),
                    button(txt_med(if app.config.notch_show_lyrics { "Activado" } else { "Desactivado" }).size(12))
                        .padding([6, 14])
                        .style(toggle_accent_button_style(p, app.config.notch_show_lyrics, 14.0))
                        .on_press(Message::ToggleNotchLyrics),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(4),
            p,
        ),
    ]
    .spacing(6)
    .into()
}

fn about_pane<'a>(p: Palette) -> Element<'a, Message> {
    column![
        txt_bold("Acerca de Vortex").size(24).color(p.ink),
        txt("Reproductor de música de escritorio 100 % Rust nativo")
            .size(13)
            .color(p.ink3),
        Space::with_height(10),
        card_box(
            row![
                icons::vortex_logo(38.0, p.accent),
                column![
                    txt_bold(concat!("Vortex ", env!("CARGO_PKG_VERSION"))).size(20).color(p.ink),
                    txt_semi("Creado por sasukelol21").size(13).color(p.accent),
                    txt("Sin Electron · Sin Chromium · Sin procesos externos (iced wgpu + rodio + symphonia + Vortex Core)")
                        .size(12)
                        .color(p.ink3),
                ]
                .spacing(3),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
            p,
        ),
        card_box(
            column![
                txt_semi("Licencia y autoría").size(15).color(p.ink),
                txt("Copyright (C) 2026 sasukelol21 · Todos los derechos reservados (Source-Available).")
                    .size(12)
                    .color(p.ink2),
                Space::with_height(4),
                txt("Código visible públicamente para transparencia y uso personal. Sin redistribución ni uso comercial sin permiso.")
                    .size(12)
                    .color(p.ink3),
                Space::with_height(4),
                txt("https://github.com/sasukelol21/Vortex")
                    .size(12)
                    .color(p.accent),
            ]
            .spacing(5),
            p,
        ),
    ]
    .spacing(10)
    .into()
}
