use std::collections::BTreeMap;

use iced::widget::{
    button, canvas, column, container, horizontal_space, mouse_area, row, scrollable, slider,
    stack, text, text_input, vertical_slider, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::api::{ArtistRelease, SearchEntityKind, TrackItem};
use crate::app::{
    LibraryTab, Message, PaletteFilter, Screen, SearchSource, SettingsTab, VortexApp,
    MAIN_SCROLL_ID, SEARCH_INPUT_ID,
};
use crate::audio::{EQ_LABELS, EQ_PRESETS};
use crate::config::{HomeLayout, RecentSearchItem, RepeatMode};
use crate::theme::{Palette, ThemeId, ThemeMode, VisualStyle};
use crate::ui::backdrop::{SpectrumCanvas, ThemeTileCanvas};
use crate::ui::carousel::CoverArc;
use crate::ui::motion::{self, AnimatedPop, SlidingLensBar};
use crate::ui::scrubber::IslandScrubber;
use crate::ui::{
    accent_button_style, cover_box, format_ms, ghost_icon_style, glass_bar_style, glass_card_style,
    icons, nav_button_style, panel_rim, pill_tray_style, play_circle_style, popover_bg,
    subtle_button_style, thin_scrollbar_style, toggle_accent_button_style, track_row,
    transparent_row_style, tray_rim, txt, txt_bold, txt_med, txt_semi,
};

/// Frameless transparent top navigation bar floating cleanly over the GPU aurora
pub fn top_bar<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let brand_btn = button(icons::vortex_logo(24.0, p.ink))
        .width(36)
        .height(36)
        .padding(6)
        .style(ghost_icon_style(p, false, 18.0))
        .on_press(Message::Navigate(Screen::Home));

    let nav_circle = |scr: Screen, icon: Element<'a, Message>| {
        let active = app.screen == scr;
        button(icon)
            .width(34)
            .height(34)
            .padding(8)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: if !active && hovered {
                        Some(Background::Color(Color { a: 0.08, ..p.ink }))
                    } else {
                        None
                    },
                    text_color: if active || hovered { p.ink } else { p.ink2 },
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 17.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::Navigate(scr))
    };

    let top_lens_visible = matches!(
        app.screen,
        Screen::Home
            | Screen::Library
            | Screen::PlaylistDetail
            | Screen::Stats
            | Screen::Equalizer
    );

    let nav_pill: Element<'a, Message> = container(
        SlidingLensBar::new(
            vec![
                nav_circle(
                    Screen::Home,
                    icons::home(16.0, if app.screen == Screen::Home { p.ink } else { p.ink2 }).into(),
                )
                .into(),
                nav_circle(
                    Screen::Library,
                    icons::library(
                        16.0,
                        if matches!(app.screen, Screen::Library | Screen::PlaylistDetail) {
                            p.ink
                        } else {
                            p.ink2
                        },
                    )
                    .into(),
                )
                .into(),
                nav_circle(
                    Screen::Stats,
                    icons::stats(16.0, if app.screen == Screen::Stats { p.ink } else { p.ink2 }).into(),
                )
                .into(),
                nav_circle(
                    Screen::Equalizer,
                    icons::equalizer(16.0, if app.screen == Screen::Equalizer { p.ink } else { p.ink2 }).into(),
                )
                .into(),
            ],
            app.top_lens_pos,
        )
        .show_lens(top_lens_visible)
        .spacing(2.0)
        .padding(2.0, 4.0)
        .lens_style(
            if p.style == VisualStyle::LiquidGlass {
                Color { a: 0.26, ..p.ink }
            } else {
                Color { a: 0.18, ..p.ink }
            },
            Color::TRANSPARENT,
            16.0,
        )
        .tray_style(
            match p.style {
                VisualStyle::LiquidGlass => Color { a: 0.20, ..p.raised },
                VisualStyle::Glow => Color { a: 0.56, ..p.deep },
                _ => Color { a: 0.44, ..p.deep },
            },
            Color::TRANSPARENT,
            18.0,
        ),
    )
    .style(move |_| {
        let (rim, bw) = match p.style {
            VisualStyle::LiquidGlass => (panel_rim(p), 1.1),
            VisualStyle::Glow => (panel_rim(p), 1.3),
            _ => (Color::TRANSPARENT, 0.0),
        };
        container::Style {
            border: Border {
                color: rim,
                width: bw,
                radius: 18.0.into(),
            },
            shadow: crate::ui::style_shadow(p, false),
            ..Default::default()
        }
    })
    .into();

    // Tempest has its own navigation; only the "bubble" layout keeps it up here.
    let mut left_nav = if crate::ui::tempest::ENABLED {
        if app.look.layout == crate::ui::tempest::Layout::Burbuja {
            row![brand_btn, Space::with_width(8), crate::ui::tempest::horizontal_nav(app, p, 40.0)]
        } else {
            row![]
        }
    } else {
        row![brand_btn, Space::with_width(8), nav_pill]
    }
    .align_y(Alignment::Center)
    .spacing(4);

    if app.can_go_back() {
        left_nav = left_nav.push(Space::with_width(8)).push(
            button(
                row![icons::chevron_left(14.0, p.ink), txt("Atrás").size(12).color(p.ink)]
                    .align_y(Alignment::Center)
                    .spacing(4),
            )
            .padding([6, 12])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::NavBack),
        );
    }
    if app.can_go_forward() {
        left_nav = left_nav.push(Space::with_width(if app.can_go_back() { 4 } else { 8 })).push(
            button(icons::chevron_right(14.0, p.ink))
                .width(30)
                .height(30)
                .padding(7)
                .style(subtle_button_style(p, false, 15.0))
                .on_press(Message::NavForward),
        );
    }

    // Centered floating glass search pill ("Busca canciones, artistas o pega un enlace · Ctrl K" / "Esc")
    let keycap: Element<'a, Message> = if app.palette_open {
        button(text("Esc").size(10).color(p.ink2))
            .padding([2, 7])
            .style(subtle_button_style(p, false, 6.0))
            .on_press(Message::ClosePalette)
            .into()
    } else if crate::ui::tempest::ENABLED {
        // One soft label without outlines, which look jagged at this size.
        container(txt_semi("Ctrl K").size(10.5).color(p.ink3))
            .padding([4, 9])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.07, ..p.ink })),
                border: Border { radius: 9.0.into(), ..Default::default() },
                ..Default::default()
            })
            .into()
    } else {
        row![
            container(txt_semi("Ctrl").size(10).color(p.ink2))
                .padding([2, 6])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.09, ..p.ink })),
                    border: Border {
                        color: Color { a: 0.10, ..p.ink },
                        width: 1.0,
                        radius: 5.0.into(),
                    },
                    ..Default::default()
                }),
            container(txt_semi("K").size(10).color(p.ink2))
                .padding([2, 6])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.09, ..p.ink })),
                    border: Border {
                        color: Color { a: 0.10, ..p.ink },
                        width: 1.0,
                        radius: 5.0.into(),
                    },
                    ..Default::default()
                }),
        ]
        .spacing(4)
        .into()
    };

    let tempest = crate::ui::tempest::ENABLED;
    let light = tempest && app.look.is_light();
    let placeholder = if tempest {
        "¿Qué quieres escuchar?"
    } else {
        "Busca canciones, artistas o pega un enlace"
    };

    let search_pill = container(
        row![
            icons::search(if tempest { 16.0 } else { 14.0 }, if tempest { p.accent } else { p.ink3 }),
            text_input(&crate::i18n::t(placeholder), &app.search_query)
                .id(SEARCH_INPUT_ID.clone())
                .on_input(Message::SearchQueryChanged)
                .on_submit(Message::SubmitTopBarQuery)
                .padding(if tempest { [7, 6] } else { [5, 6] })
                .size(if tempest { 14 } else { 12 })
                .width(Length::Fill)
                .style(move |_theme, _status| text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    icon: p.ink3,
                    placeholder: p.ink3,
                    value: p.ink,
                    selection: Color { a: 0.35, ..p.accent },
                }),
            keycap,
        ]
        .align_y(Alignment::Center)
        .spacing(if tempest { 10 } else { 8 })
        .padding(if tempest { [2, 14] } else { [3, 12] }),
    )
    .width(Length::Fixed(if tempest { 380.0 } else { 390.0 }))
    .style(move |_| {
        if tempest {
            return container::Style {
                background: Some(Background::Color(if light {
                    Color { a: 0.80, ..Color::WHITE }
                } else {
                    Color { a: 0.75, ..p.raised }
                })),
                border: Border { radius: 22.0.into(), ..Default::default() },
                ..Default::default()
            };
        }
        let (bg, rim, bw) = match p.style {
            VisualStyle::LiquidGlass => (Color { a: 0.24, ..p.raised }, panel_rim(p), 1.15),
            VisualStyle::Glow => (Color { a: 0.62, ..p.deep }, panel_rim(p), 1.3),
            _ => (Color { a: 0.62, ..p.deep }, Color::TRANSPARENT, 0.0),
        };
        container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: rim,
                width: bw,
                radius: 18.0.into(),
            },
            shadow: crate::ui::style_shadow(p, false),
            ..Default::default()
        }
    });

    let active_profile = app
        .config
        .profiles
        .iter()
        .find(|pr| pr.id == app.config.active_profile_id);
    let prof_initial = active_profile
        .and_then(|pr| pr.name.trim().chars().next())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "V".to_string());
    let [pr_r, pr_g, pr_b] = active_profile
        .map(|pr| pr.color_rgb)
        .unwrap_or([0xA7, 0x7B, 0xFF]);
    let prof_col = Color::from_rgb8(pr_r, pr_g, pr_b);

    let prof_avatar_elem: Element<'a, Message> = if let Some(av) = active_profile
        .and_then(|pr| pr.avatar_url.as_deref())
        .and_then(|u| app.profile_avatars.get(u))
    {
        iced::widget::image(av.circle.clone())
            .width(24)
            .height(24)
            .content_fit(iced::ContentFit::Cover)
            .into()
    } else {
        container(txt_bold(prof_initial).size(11).color(Color::from_rgb8(0x0E, 0x08, 0x18)))
            .width(24)
            .height(24)
            .center_x(24)
            .center_y(24)
            .style(move |_| container::Style {
                background: Some(Background::Color(prof_col)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into()
    };

    let profile_btn = button(prof_avatar_elem)
        .width(30)
        .height(30)
        .padding(3)
        .style(ghost_icon_style(p, false, 15.0))
        .on_press(Message::OpenProfileGate);

    // Tempest reaches folders, colours and settings from its own menu, so the bar stays clean.
    let shortcuts: Element<'a, Message> = if crate::ui::tempest::ENABLED {
        Space::with_width(0).into()
    } else {
        row![
            button(icons::folder_plus(15.0, p.ink2))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::PickLocalFolder),
            button(icons::palette(15.0, if app.settings_open && app.settings_tab == SettingsTab::Theme { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, app.settings_open && app.settings_tab == SettingsTab::Theme, 15.0))
                .on_press(Message::OpenSettings(SettingsTab::Theme)),
            button(icons::settings(15.0, if app.settings_open { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, app.settings_open, 15.0))
                .on_press(Message::OpenSettings(SettingsTab::Language)),
        ]
        .spacing(2)
        .into()
    };

    let right_controls = container(
        row![
            profile_btn,
            shortcuts,
            Space::with_width(4),
            button(icons::win_minimize(13.0, p.ink2))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::WindowMinimize),
            button(icons::win_maximize(12.0, p.ink2))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::WindowToggleMaximize),
            button(icons::win_close(13.0, p.ink2))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::WindowClose),
        ]
        .align_y(Alignment::Center)
        .spacing(2)
        .padding([2, 6]),
    )
    .style(move |_| {
        let (bg, rim, bw) = match p.style {
            VisualStyle::LiquidGlass => (Color { a: 0.24, ..p.raised }, panel_rim(p), 1.1),
            VisualStyle::Glow => (Color { a: 0.62, ..p.deep }, panel_rim(p), 1.3),
            _ => (Color { a: 0.44, ..p.deep }, Color::TRANSPARENT, 0.0),
        };
        container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: rim,
                width: bw,
                radius: 18.0.into(),
            },
            shadow: crate::ui::style_shadow(p, false),
            ..Default::default()
        }
    });

    let drag_left = mouse_area(Space::with_width(Length::Fill).height(34))
        .on_press(Message::WindowDrag);
    let drag_right = mouse_area(Space::with_width(Length::Fill).height(34))
        .on_press(Message::WindowDrag);

    container(
        row![left_nav, drag_left, search_pill, drag_right, right_controls]
            .align_y(Alignment::Center)
            .padding(if tempest { [6, 16] } else { [10, 16] }),
    )
    .width(Length::Fill)
    .height(52)
    .into()
}

/// Compact Nuvo frosted SlidingLensBar switcher on the Home header to pick between Home layouts live!
fn home_layout_switcher<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = Vec::with_capacity(HomeLayout::ALL.len());
    for &hl in HomeLayout::ALL {
        if !app.styles_pack_installed && matches!(hl, HomeLayout::Aura | HomeLayout::Arcade) {
            continue;
        }
        let active = app.config.home_layout == hl;
        items.push(
            button(
                txt_med(hl.label())
                    .size(11.5)
                    .color(if active { p.ink } else { p.ink2 }),
            )
            .padding([5, 11])
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: if !active && hovered {
                        Some(Background::Color(Color { a: 0.06, ..p.ink }))
                    } else {
                        None
                    },
                    text_color: if active || hovered { p.ink } else { p.ink2 },
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 13.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SetHomeLayout(hl))
            .into(),
        );
    }

    SlidingLensBar::new(items, app.home_layout_lens_pos)
        .spacing(2.0)
        .padding(2.0, 3.0)
        .lens_style(Color { a: 0.16, ..p.ink }, Color { a: 0.10, ..p.ink }, 13.0)
        .tray_style(Color { a: 0.055, ..p.ink }, tray_rim(p), 16.0)
        .into()
}

/// Home screen supporting 4 selectable layouts (Classic = default Nuvo view, Bento, Editorial, Compact)
pub fn home_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let discover = app.discover_pool();

    if crate::ui::tempest::ENABLED && !discover.is_empty() {
        return crate::ui::tempest::home(app, p, discover);
    }

    if !discover.is_empty() {
        match app.config.home_layout {
            HomeLayout::Classic => {}
            HomeLayout::Bento => return home_bento_view(app, &discover, p),
            HomeLayout::Editorial => return home_editorial_view(app, &discover, p),
            HomeLayout::Compact => return home_compact_view(app, &discover, p),
            HomeLayout::Aura if app.styles_pack_installed => return home_aura_view(app, &discover, p),
            HomeLayout::Arcade if app.styles_pack_installed => return home_arcade_view(app, &discover, p),
            _ => {}
        }
    }

    let mut content = column![].spacing(18).padding([8, 28]);

    // Section title "Algo nuevo" (Nuvo Image 3 proportions & radio icon) + live Home layout selector
    content = content.push(
        row![
            icons::radio(18.0, p.ink),
            txt_bold("Algo nuevo").size(20).color(p.ink),
            horizontal_space(),
            home_layout_switcher(app, p),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    );

    if discover.is_empty() {
        let empty = container(
            column![
                icons::vortex_logo(48.0, p.accent),
                txt_bold("Bienvenido a Vortex").size(26).color(p.ink),
                txt("Añade tus carpetas de música, busca canciones en YouTube y SoundCloud o pega cualquier enlace arriba.")
                    .size(14)
                    .color(p.ink2),
                Space::with_height(8),
                row![
                    button(
                        row![icons::folder_plus(15.0, p.on_accent), txt("Añadir carpeta de música").size(13)]
                            .align_y(Alignment::Center)
                            .spacing(8),
                    )
                    .padding([10, 18])
                    .style(accent_button_style(p, 20.0))
                    .on_press(Message::PickLocalFolder),
                    button(
                        row![icons::search(15.0, p.ink), txt("Buscar o pegar enlace").size(13)]
                            .align_y(Alignment::Center)
                            .spacing(8),
                    )
                    .padding([10, 18])
                    .style(subtle_button_style(p, false, 20.0))
                    .on_press(Message::Navigate(Screen::Search)),
                    button(
                        row![icons::palette(15.0, p.ink), txt("Temas morados").size(13)]
                            .align_y(Alignment::Center)
                            .spacing(8),
                    )
                    .padding([10, 18])
                    .style(subtle_button_style(p, false, 20.0))
                    .on_press(Message::Navigate(Screen::Themes)),
                ]
                .spacing(10),
            ]
            .align_x(Alignment::Center)
            .spacing(10),
        )
        .padding(36)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .style(glass_card_style(p));
        content = content.push(empty);
    } else {
        // === OVERLAPPING 9-COVER CURVED 3D ARC CAROUSEL (SMOOTH 60 FPS GLIDE + DRAG) ===
        let len = discover.len();
        let base_slot = app.carousel_pos.round() as isize;
        let center_idx = base_slot.rem_euclid(len as isize) as usize;

        // Build 9 visible slots around the continuous float position and sort BACK-TO-FRONT
        let mut slot_specs: Vec<(f32, usize)> = (-4..=4)
            .map(|k| {
                let slot_num = base_slot + k;
                let off = slot_num as f32 - app.carousel_pos;
                let idx = slot_num.rem_euclid(len as isize) as usize;
                (off, idx)
            })
            .collect();
        slot_specs.sort_by(|a, b| {
            b.0.abs()
                .partial_cmp(&a.0.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut arc_slots: Vec<(f32, Element<'_, Message>)> = Vec::with_capacity(9);
        for (off, idx) in slot_specs {
            let tr = &discover[idx];
            let cover = app.cover_cache.get(&tr.id);
            let tile_msg = if off.abs() < 0.35 {
                Message::PlayFromList(discover.clone(), idx)
            } else {
                Message::CarouselSelect(idx)
            };

            let corner = if off.abs() < 0.5 { 13.0 } else { 10.0 };
            let art: Element<'_, Message> = if let Some(h) = cover {
                iced::widget::image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Cover)
                    .into()
            } else {
                container(icons::music_note(48.0, p.accent))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.raised)),
                        border: Border {
                            color: Color { a: 0.14, ..p.ink },
                            width: 0.5,
                            radius: corner.into(),
                        },
                        ..Default::default()
                    })
                    .into()
            };

            let btn: Element<'_, Message> = button(art)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(tile_msg)
                .into();

            arc_slots.push((off, btn));
        }

        let arc = CoverArc::new(arc_slots)
            .height(250.0)
            .on_scroll(Message::CarouselStep)
            .on_drag(Message::CarouselDrag)
            .on_drag_end(Message::CarouselDragEnd);

        let focused = &discover[center_idx];
        let carousel_block = column![
            Space::with_height(18),
            arc,
            column![
                button(txt_semi(focused.title.clone()).size(16).color(p.ink))
                    .padding([1, 10])
                    .style(ghost_icon_style(p, false, 8.0))
                    .on_press(Message::PlayFromList(discover.clone(), center_idx)),
                txt(focused.artist.clone()).size(12).color(p.ink3),
            ]
            .align_x(Alignment::Center)
            .spacing(2),
            Space::with_height(16),
        ]
        .align_x(Alignment::Center)
        .spacing(4)
        .width(Length::Fill);

        content = content.push(carousel_block);

        // === MIX CARDS ("Para ti" — MIX 1, MIX 2, ...) ===
        let mut mix_cards: Vec<(usize, String, String, Vec<TrackItem>)> = Vec::new();
        for (i, m) in app.daily_mixes.iter().take(4).enumerate() {
            mix_cards.push((
                i + 1,
                if i == 0 { "Para ti".into() } else { m.title.clone() },
                if i == 0 && m.subtitle.is_empty() {
                    "Elegidas según lo que escuchas y te gusta".into()
                } else {
                    m.subtitle.clone()
                },
                m.tracks.clone(),
            ));
        }
        if mix_cards.is_empty() {
            if !app.liked_tracks.is_empty() || !app.history.is_empty() {
                let mut combined = app.liked_tracks.clone();
                for h in &app.history {
                    if !combined.iter().any(|t| t.id == h.id) {
                        combined.push(h.clone());
                    }
                }
                mix_cards.push((
                    1,
                    "Para ti".into(),
                    "Elegidas según lo que escuchas y te gusta".into(),
                    combined,
                ));
            }
            if !app.local_tracks.is_empty() {
                mix_cards.push((
                    mix_cards.len() + 1,
                    "En este equipo".into(),
                    "Tu música guardada en carpetas locales".into(),
                    app.local_tracks.clone(),
                ));
            }
        }

        // Synthesize "Mix de <Artista>" (MIX 2) just like Nuvo Image 3 when only 1 mix is present!
        if mix_cards.len() == 1 {
            if let Some((ref art_name, _)) = app.more_like_artist {
                let mut mix2_tracks: Vec<TrackItem> = discover
                    .iter()
                    .filter(|t| t.artist.to_lowercase().contains(&art_name.to_lowercase()))
                    .cloned()
                    .collect();
                for t in &app.more_like_tracks {
                    if !mix2_tracks.iter().any(|x| x.id == t.id) {
                        mix2_tracks.push(t.clone());
                    }
                }
                if !mix2_tracks.is_empty() {
                    mix_cards.push((
                        2,
                        format!("Mix de {art_name}"),
                        format!("{art_name} y artistas cercanos"),
                        mix2_tracks,
                    ));
                }
            }
        }

        if !mix_cards.is_empty() {
            let mut mix_row = row![].spacing(22).align_y(Alignment::End);
            for (num, title, subtitle, tracks) in mix_cards {
                let sz = if num == 1 { 236.0 } else { 176.0 };
                let distinct_covers: Vec<&iced::widget::image::Handle> = tracks
                    .iter()
                    .filter_map(|t| app.cover_cache.get(&t.id))
                    .take(4)
                    .collect();

                // Nuvo Image 3: MIX 1 uses a crisp 2x2 four-cover mosaic when >= 4 covers are loaded!
                let base_art: Element<'_, Message> = if num == 1 && distinct_covers.len() >= 4 {
                    let half = sz * 0.5;
                    let quad_tile = |h: &iced::widget::image::Handle| {
                        iced::widget::image(h.clone())
                            .width(half)
                            .height(half)
                            .content_fit(iced::ContentFit::Cover)
                    };
                    container(
                        column![
                            row![quad_tile(distinct_covers[0]), quad_tile(distinct_covers[1])].spacing(0),
                            row![quad_tile(distinct_covers[2]), quad_tile(distinct_covers[3])].spacing(0),
                        ]
                        .spacing(0),
                    )
                    .width(sz)
                    .height(sz)
                    .clip(true)
                    .style(|_| container::Style {
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
                } else {
                    cover_box(distinct_covers.first().copied(), sz, 12.0, p)
                };

                let card_art = stack![
                    base_art,
                    container(Space::new(Length::Fill, Length::Fill))
                        .width(sz)
                        .height(sz)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.24))),
                            border: Border {
                                radius: 12.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    container(
                        column![
                            row![icons::vortex_logo(18.0, Color::from_rgba(1.0, 1.0, 1.0, 0.82))]
                                .padding([10, 12]),
                            Space::with_height(Length::Fill),
                            row![
                                txt_bold("MIX").size(if num == 1 { 28 } else { 24 }).color(Color::WHITE),
                                horizontal_space(),
                                txt_bold(format!("{num}")).size(if num == 1 { 28 } else { 24 }).color(Color::WHITE),
                            ]
                            .align_y(Alignment::End)
                            .padding([10, 14]),
                        ]
                        .height(Length::Fill)
                    )
                    .width(sz)
                    .height(sz),
                ];

                let open_mix = Message::OpenMix(num, title.clone(), subtitle.clone(), tracks);
                mix_row = mix_row.push(
                    button(
                        column![
                            card_art,
                            Space::with_height(8),
                            txt_semi(title).size(if num == 1 { 16 } else { 14 }).color(p.ink),
                            txt(subtitle).size(11).color(p.ink3),
                        ]
                        .spacing(2)
                        .width(sz),
                    )
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(open_mix),
                );
            }
            content = content.push(mix_row);
        }

        // === "Canciones para ti" borderless transparent shelf ===
        let shelf_tracks: Vec<TrackItem> = discover.iter().take(9).cloned().collect();
        if !shelf_tracks.is_empty() {
            let mut shelf_col = column![
                Space::with_height(6),
                row![
                    icons::music_note(16.0, p.ink),
                    txt_bold("Canciones para ti").size(18).color(p.ink),
                    horizontal_space(),
                    button(icons::refresh(14.0, p.ink2))
                        .width(30)
                        .height(30)
                        .padding(7)
                        .style(ghost_icon_style(p, false, 15.0))
                        .on_press(Message::RefreshHome),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
            ]
            .spacing(6);

            for chunk in shelf_tracks.chunks(3) {
                let mut r = row![].spacing(14);
                for tr in chunk {
                    let pos = shelf_tracks.iter().position(|x| x.id == tr.id).unwrap_or(0);
                    let cover = app.cover_cache.get(&tr.id);
                    let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
                    let row_btn = button(
                        row![
                            cover_box(cover, 42.0, 7.0, p),
                            column![
                                txt_med(tr.title.clone())
                                    .size(13)
                                    .color(if is_cur { p.accent } else { p.ink }),
                                txt(tr.artist.clone()).size(11).color(p.ink3),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(transparent_row_style(p, is_cur))
                    .on_press(Message::PlayFromList(shelf_tracks.clone(), pos));

                    r = r.push(
                        mouse_area(row_btn).on_right_press(Message::OpenTrackMenu {
                            track: tr.clone(),
                            playlist_ctx: None,
                        }),
                    );
                }
                for _ in chunk.len()..3 {
                    r = r.push(Space::with_width(Length::Fill));
                }
                shelf_col = shelf_col.push(r);
            }
            content = content.push(shelf_col);
        }

        // === "Más como <Artista>" horizontal cover shelf with circular artist lead (Image 1!) ===
        if let Some((artist_name, _)) = &app.more_like_artist {
            if !app.more_like_tracks.is_empty() {
                let horiz = scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(2),
                );
                let artist_circle = app
                    .circle_covers
                    .get(&format!("like_artist:{artist_name}"))
                    .or_else(|| app.cover_cache.get(&discover[0].id));

                let mut strip = row![].spacing(14);
                // First item: Circular artist lead card ("Ado · Cercanos a su sonido")
                strip = strip.push(
                    button(
                        column![
                            cover_box(artist_circle, 140.0, 70.0, p),
                            Space::with_height(6),
                            txt_semi(artist_name.clone()).size(13).color(p.ink),
                            txt("Cercanos a su sonido").size(11).color(p.ink3),
                        ]
                        .align_x(Alignment::Center)
                        .spacing(2)
                        .width(140),
                    )
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::OpenArtist(None, artist_name.clone(), None)),
                );

                // Similar tracks by other artists
                let tracks_owned = app.more_like_tracks.clone();
                for (idx, tr) in app.more_like_tracks.iter().take(12).enumerate() {
                    let cov = app.cover_cache.get(&tr.id);
                    let title_cut = truncate_chars(&tr.title, 20);
                    let artist_cut = truncate_chars(&tr.artist, 20);
                    strip = strip.push(
                        button(
                            column![
                                cover_box(cov, 140.0, 10.0, p),
                                Space::with_height(6),
                                txt_semi(title_cut).size(13).color(p.ink),
                                txt(artist_cut).size(11).color(p.ink3),
                            ]
                            .spacing(2)
                            .width(140),
                        )
                        .padding(0)
                        .style(|_, _| button::Style {
                            background: None,
                            ..Default::default()
                        })
                        .on_press(Message::PlayFromList(tracks_owned.clone(), idx)),
                    );
                }

                let more_like_section = column![
                    Space::with_height(10),
                    row![
                        icons::radio(16.0, p.ink),
                        txt_bold(format!("Más como {artist_name}")).size(18).color(p.ink),
                        horizontal_space(),
                        button(icons::refresh(14.0, p.ink2))
                            .width(30)
                            .height(30)
                            .padding(7)
                            .style(ghost_icon_style(p, false, 15.0))
                            .on_press(Message::RefreshMoreLike),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                    scrollable(strip)
                        .direction(horiz)
                        .style(thin_scrollbar_style(p))
                        .width(Length::Fill),
                ]
                .spacing(10);

                content = content.push(more_like_section);
            }
        }

        // === "Tu música en aleatorio" wide frosted card with fanned 3-cover stack (Image 1!) ===
        let mut shuffle_artists: Vec<String> = Vec::new();
        for tr in app
            .liked_tracks
            .iter()
            .chain(app.selected_playlist_items.iter().map(|e| &e.track))
            .chain(discover.iter())
        {
            let first_art = tr.artist.split(&[',', '&'][..]).next().unwrap_or(&tr.artist).trim();
            if !first_art.is_empty()
                && !shuffle_artists.iter().any(|a| a.eq_ignore_ascii_case(first_art))
            {
                shuffle_artists.push(first_art.to_string());
                if shuffle_artists.len() >= 3 {
                    break;
                }
            }
        }
        let artists_line = if shuffle_artists.is_empty() {
            "Tus canciones favoritas en orden aleatorio".to_string()
        } else {
            format!("{} y más", shuffle_artists.join(", "))
        };
        let deck_covers: Vec<Option<&iced::widget::image::Handle>> = discover
            .iter()
            .take(3)
            .map(|t| app.cover_cache.get(&t.id))
            .collect();
        let c0 = deck_covers.first().copied().flatten();
        let c1 = deck_covers.get(1).copied().flatten();
        let c2 = deck_covers.get(2).copied().flatten();

        // Fanned 3-cover deck matching Nuvo's ShuffleCard!
        let fanned_deck = stack![
            container(cover_box(c2, 96.0, 10.0, p))
                .padding(iced::Padding { top: 14.0, left: 40.0, right: 0.0, bottom: 0.0 }),
            container(cover_box(c1, 108.0, 10.0, p))
                .padding(iced::Padding { top: 8.0, left: 20.0, right: 0.0, bottom: 0.0 }),
            cover_box(c0, 122.0, 12.0, p),
        ]
        .width(156)
        .height(126);

        let shuffle_card = container(
            row![
                fanned_deck,
                Space::with_width(24),
                column![
                    txt("De tus Me gusta y playlists").size(12).color(p.ink3),
                    txt_bold(artists_line).size(16).color(p.ink),
                    Space::with_height(10),
                    button(
                        row![
                            icons::play(12.0, p.deep),
                            txt_semi("Reproducir").size(12).color(p.deep),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(6),
                    )
                    .padding([8, 18])
                    .style(play_circle_style(p))
                    .on_press(Message::PlayLibraryShuffle),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center)
            .padding([16, 22]),
        )
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.10, ..p.ink })),
            border: Border {
                color: Color { a: 0.08, ..p.ink },
                width: 1.0,
                radius: 16.0.into(),
            },
            ..Default::default()
        });

        let shuffle_section = column![
            Space::with_height(12),
            row![
                icons::shuffle(16.0, p.ink),
                txt_bold("Tu música en aleatorio").size(18).color(p.ink),
                horizontal_space(),
                button(icons::refresh(14.0, p.ink2))
                    .width(30)
                    .height(30)
                    .padding(7)
                    .style(ghost_icon_style(p, false, 15.0))
                    .on_press(Message::PlayLibraryShuffle),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            shuffle_card,
            Space::with_height(8),
            txt("Oculto en recomendaciones").size(11).color(p.ink3),
            Space::with_height(14),
        ]
        .spacing(10);

        content = content.push(shuffle_section);
    }

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

/// Alternative Home Layout 2: Bento / Mosaico (featured spotlight card + 2×2 quick-mix grid + shelves)
fn home_bento_view<'a>(app: &'a VortexApp, discover: &[TrackItem], p: Palette) -> Element<'a, Message> {
    let featured = app.current_track().unwrap_or(&discover[0]);
    let feat_cov = app.cover_cache.get(&featured.id);
    let feat_idx = discover
        .iter()
        .position(|t| t.id == featured.id)
        .unwrap_or(0);

    let header = row![
        icons::sparkles(18.0, p.accent),
        txt_bold("Inicio · Mosaico").size(20).color(p.ink),
        horizontal_space(),
        home_layout_switcher(app, p),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // Left hero spotlight card
    let hero_left = container(
        row![
            cover_box(feat_cov, 134.0, 14.0, p),
            column![
                txt_semi(if app.current_track().is_some() {
                    "ESCUCHANDO AHORA"
                } else {
                    "DESTACADO PARA TI"
                })
                .size(10.5)
                .color(p.accent),
                txt_bold(truncate_chars(&featured.title, 34)).size(22).color(p.ink),
                button(txt_med(featured.artist.clone()).size(13).color(p.ink2))
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::OpenArtist(
                        None,
                        featured.artist.clone(),
                        featured.cover_url.clone(),
                    )),
                Space::with_height(10),
                row![
                    button(
                        row![icons::play(13.0, p.deep), txt_semi("Reproducir").size(12.5).color(p.deep)]
                            .align_y(Alignment::Center)
                            .spacing(6),
                    )
                    .padding([8, 16])
                    .style(play_circle_style(p))
                    .on_press(Message::PlayFromList(discover.to_vec(), feat_idx)),
                    button(
                        row![icons::radio(13.0, p.ink), txt_med("Radio").size(12).color(p.ink)]
                            .align_y(Alignment::Center)
                            .spacing(6),
                    )
                    .padding([8, 14])
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::StartTrackRadio(featured.clone())),
                ]
                .spacing(8),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .spacing(18),
    )
    .padding(20)
    .width(Length::FillPortion(6))
    .height(Length::Fixed(186.0))
    .style(glass_card_style(p));

    // Right 2×2 quick-action Bento tiles
    let mix1_tracks: Vec<TrackItem> = discover.iter().take(24).cloned().collect();
    let mix1_cov = mix1_tracks.first().and_then(|t| app.cover_cache.get(&t.id));
    let top_artist = app
        .more_like_artist
        .as_ref()
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| featured.artist.clone());
    let mix2_tracks: Vec<TrackItem> = if !app.more_like_tracks.is_empty() {
        app.more_like_tracks.clone()
    } else {
        discover.iter().skip(1).take(18).cloned().collect()
    };
    let mix2_cov = mix2_tracks.first().and_then(|t| app.cover_cache.get(&t.id));
    let liked_cov = app.liked_tracks.first().and_then(|t| app.cover_cache.get(&t.id));

    let bento_tile = |title: String, sub: String, cov: Option<&iced::widget::image::Handle>, msg: Message| {
        button(
            row![
                cover_box(cov, 52.0, 10.0, p),
                column![
                    txt_semi(truncate_chars(&title, 18)).size(13.5).color(p.ink),
                    txt(truncate_chars(&sub, 22)).size(11).color(p.ink3),
                ]
                .spacing(2)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fixed(88.0))
        .padding([10, 12])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(Color {
                    a: if hov { 0.13 } else { 0.065 },
                    ..p.ink
                })),
                text_color: p.ink,
                border: Border {
                    color: tray_rim(p),
                    width: 1.0,
                    radius: 16.0.into(),
                },
                ..Default::default()
            }
        })
        .on_press(msg)
    };

    let bento_right = column![
        row![
            bento_tile(
                "MIX 1 · Para ti".into(),
                format!("{} canciones", mix1_tracks.len()),
                mix1_cov,
                Message::OpenMix(
                    1,
                    "Para ti".into(),
                    "Elegidas según lo que escuchas y te gusta".into(),
                    mix1_tracks.clone(),
                ),
            ),
            bento_tile(
                format!("Mix de {top_artist}"),
                "Artista y cercanos".into(),
                mix2_cov,
                Message::OpenMix(
                    2,
                    format!("Mix de {top_artist}"),
                    format!("{top_artist} y artistas cercanos"),
                    mix2_tracks.clone(),
                ),
            ),
        ]
        .spacing(10),
        row![
            bento_tile(
                "Me gusta".into(),
                format!("{} favoritas", app.liked_tracks.len()),
                liked_cov,
                Message::SetLibraryTab(LibraryTab::Liked),
            ),
            bento_tile(
                "Aleatorio total".into(),
                "Mezcla toda tu música".into(),
                feat_cov,
                Message::PlayLibraryShuffle,
            ),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .width(Length::FillPortion(6));

    // Horizontal Discovery cover shelf
    let mut shelf_strip = row![].spacing(14);
    for (idx, tr) in discover.iter().take(14).enumerate() {
        let cov = app.cover_cache.get(&tr.id);
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
        let card = mouse_area(
            button(
                column![
                    cover_box(cov, 132.0, 12.0, p),
                    Space::with_height(6),
                    txt_semi(truncate_chars(&tr.title, 18))
                        .size(12.5)
                        .color(if is_cur { p.accent } else { p.ink }),
                    txt(truncate_chars(&tr.artist, 18)).size(11).color(p.ink3),
                ]
                .spacing(1)
                .width(132),
            )
            .padding(6)
            .style(transparent_row_style(p, is_cur))
            .on_press(Message::PlayFromList(discover.to_vec(), idx)),
        )
        .on_right_press(Message::OpenTrackMenu {
            track: tr.clone(),
            playlist_ctx: None,
        });
        shelf_strip = shelf_strip.push(card);
    }

    // 2-column quick songs grid
    let mut two_col = column![].spacing(6);
    for chunk in discover.iter().take(12).enumerate().collect::<Vec<_>>().chunks(2) {
        let mut r = row![].spacing(14);
        for &(idx, tr) in chunk {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let cov = app.cover_cache.get(&tr.id);
            let mut trow = row![
                txt_med(truncate_chars(&tr.title, 34))
                    .size(13.5)
                    .color(if is_cur { p.accent } else { p.ink }),
            ]
            .align_y(Alignment::Center)
            .spacing(8);
            if is_cur {
                trow = trow.push(motion::playing_bars(app.anim_phase, app.is_playing, p.accent));
            }
            let btn = mouse_area(
                button(
                    row![
                        cover_box(cov, 44.0, 8.0, p),
                        column![trow, txt(truncate_chars(&tr.artist, 30)).size(11.5).color(p.ink3)]
                            .spacing(2)
                            .width(Length::Fill),
                        txt(if tr.duration_ms > 0 { format_ms(tr.duration_ms) } else { String::new() })
                            .size(11.5)
                            .color(p.ink3),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(transparent_row_style(p, is_cur))
                .on_press(Message::PlayFromList(discover.to_vec(), idx)),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            });
            r = r.push(btn);
        }
        if chunk.len() == 1 {
            r = r.push(Space::with_width(Length::Fill));
        }
        two_col = two_col.push(r);
    }

    let content = column![
        header,
        row![hero_left, bento_right].spacing(14),
        row![
            icons::music_note(16.0, p.ink),
            txt_semi("Descubrimientos y recientes").size(16).color(p.ink),
            horizontal_space(),
            button(icons::refresh(15.0, p.ink2))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::RefreshHome),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        scrollable(shelf_strip)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Length::Fill),
        txt_semi("Canciones para ti").size(16).color(p.ink),
        two_col,
        Space::with_height(16),
    ]
    .spacing(16)
    .padding([8, 28]);

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

/// Alternative Home Layout 3: Editorial / Enfoque (big centered spotlight hero + horizontal shelves)
fn home_editorial_view<'a>(app: &'a VortexApp, discover: &[TrackItem], p: Palette) -> Element<'a, Message> {
    let featured = app.current_track().unwrap_or(&discover[0]);
    let feat_cov = app.cover_cache.get(&featured.id);
    let feat_idx = discover
        .iter()
        .position(|t| t.id == featured.id)
        .unwrap_or(0);

    let header = row![
        icons::sparkles(18.0, p.accent),
        txt_bold("Inicio · Editorial").size(20).color(p.ink),
        horizontal_space(),
        home_layout_switcher(app, p),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let spotlight = container(
        row![
            cover_box(feat_cov, 176.0, 18.0, p),
            column![
                container(txt_semi("SELECCIÓN EDITORIAL").size(10.5).color(p.accent))
                    .padding([3, 10])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color { a: 0.14, ..p.accent })),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                Space::with_height(4),
                txt_bold(truncate_chars(&featured.title, 42)).size(28).color(p.ink),
                button(txt_med(featured.artist.clone()).size(15).color(p.ink2))
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::OpenArtist(
                        None,
                        featured.artist.clone(),
                        featured.cover_url.clone(),
                    )),
                Space::with_height(12),
                row![
                    button(
                        row![icons::play(14.0, p.deep), txt_semi("Reproducir ahora").size(13).color(p.deep)]
                            .align_y(Alignment::Center)
                            .spacing(7),
                    )
                    .padding([10, 20])
                    .style(play_circle_style(p))
                    .on_press(Message::PlayFromList(discover.to_vec(), feat_idx)),
                    button(
                        row![icons::shuffle(14.0, p.ink), txt_med("Aleatorio").size(12.5).color(p.ink)]
                            .align_y(Alignment::Center)
                            .spacing(6),
                    )
                    .padding([10, 16])
                    .style(subtle_button_style(p, false, 20.0))
                    .on_press(Message::PlayLibraryShuffle),
                    button(
                        row![icons::radio(14.0, p.ink), txt_med("Iniciar radio").size(12.5).color(p.ink)]
                            .align_y(Alignment::Center)
                            .spacing(6),
                    )
                    .padding([10, 16])
                    .style(subtle_button_style(p, false, 20.0))
                    .on_press(Message::StartTrackRadio(featured.clone())),
                ]
                .spacing(10),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .spacing(26),
    )
    .padding([24, 28])
    .width(Length::Fill)
    .style(glass_card_style(p));

    let mut cover_strip = row![].spacing(16);
    for (idx, tr) in discover.iter().take(16).enumerate() {
        let cov = app.cover_cache.get(&tr.id);
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
        cover_strip = cover_strip.push(
            mouse_area(
                button(
                    column![
                        cover_box(cov, 152.0, 14.0, p),
                        Space::with_height(7),
                        txt_semi(truncate_chars(&tr.title, 20))
                            .size(13)
                            .color(if is_cur { p.accent } else { p.ink }),
                        txt(truncate_chars(&tr.artist, 20)).size(11.5).color(p.ink3),
                    ]
                    .spacing(1)
                    .width(152),
                )
                .padding(6)
                .style(transparent_row_style(p, is_cur))
                .on_press(Message::PlayFromList(discover.to_vec(), idx)),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            }),
        );
    }

    let content = column![
        header,
        spotlight,
        row![
            icons::music_note(16.0, p.ink),
            txt_bold("Explora tu colección").size(18).color(p.ink),
            horizontal_space(),
            button(icons::refresh(15.0, p.ink2))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::RefreshHome),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        scrollable(cover_strip)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Length::Fill),
        Space::with_height(16),
    ]
    .spacing(18)
    .padding([8, 28]);

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

/// Alternative Home Layout 4: Compacto / Lista rápida (Spotify-style 6 quick-resume pills + dense tracklist)
fn home_compact_view<'a>(app: &'a VortexApp, discover: &[TrackItem], p: Palette) -> Element<'a, Message> {
    let header = row![
        icons::music_note(18.0, p.accent),
        txt_bold("Inicio · Compacto").size(20).color(p.ink),
        horizontal_space(),
        home_layout_switcher(app, p),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // 2 rows × 3 quick-resume horizontal pills
    let mut quick_grid = column![].spacing(10);
    for chunk in discover.iter().take(6).enumerate().collect::<Vec<_>>().chunks(3) {
        let mut r = row![].spacing(10);
        for &(idx, tr) in chunk {
            let cov = app.cover_cache.get(&tr.id);
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            r = r.push(
                mouse_area(
                    button(
                        row![
                            cover_box(cov, 54.0, 8.0, p),
                            column![
                                txt_semi(truncate_chars(&tr.title, 24))
                                    .size(13)
                                    .color(if is_cur { p.accent } else { p.ink }),
                                txt(truncate_chars(&tr.artist, 22)).size(11).color(p.ink3),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(12),
                    )
                    .width(Length::Fill)
                    .padding([6, 10])
                    .style(move |_, status| {
                        let hov = matches!(status, button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(Color {
                                a: if is_cur { 0.14 } else if hov { 0.11 } else { 0.06 },
                                ..p.ink
                            })),
                            text_color: p.ink,
                            border: Border {
                                color: tray_rim(p),
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::PlayFromList(discover.to_vec(), idx)),
                )
                .on_right_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: None,
                }),
            );
        }
        for _ in chunk.len()..3 {
            r = r.push(Space::with_width(Length::Fill));
        }
        quick_grid = quick_grid.push(r);
    }

    // Dense full-width interactive tracklist
    let mut rows_col = column![].spacing(2);
    for (idx, tr) in discover.iter().take(20).enumerate() {
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
        let cov = app.cover_cache.get(&tr.id);
        let mut title_row = row![
            txt_med(tr.title.clone())
                .size(13.5)
                .color(if is_cur { p.accent } else { p.ink }),
        ]
        .align_y(Alignment::Center)
        .spacing(8);
        if is_cur {
            title_row = title_row.push(motion::playing_bars(app.anim_phase, app.is_playing, p.accent));
        }
        let main_btn = button(
            row![
                txt(format!("{:>2}", idx + 1)).size(11.5).color(p.ink3),
                cover_box(cov, 40.0, 7.0, p),
                column![title_row, txt(tr.artist.clone()).size(11.5).color(p.ink3)]
                    .spacing(1)
                    .width(Length::Fill),
                txt(if tr.duration_ms > 0 {
                    format_ms(tr.duration_ms)
                } else {
                    String::new()
                })
                .size(11.5)
                .color(p.ink3),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .style(transparent_row_style(p, is_cur))
        .on_press(Message::PlayFromList(discover.to_vec(), idx));

        let more_btn = button(icons::more_vertical(14.0, p.ink3))
            .width(28)
            .height(28)
            .padding(6)
            .style(ghost_icon_style(p, false, 14.0))
            .on_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            });

        rows_col = rows_col.push(
            mouse_area(
                row![main_btn, more_btn]
                    .align_y(Alignment::Center)
                    .spacing(4)
                    .width(Length::Fill),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            }),
        );
    }

    let content = column![
        header,
        quick_grid,
        row![
            txt_semi("Tu música lista para sonar").size(16).color(p.ink),
            horizontal_space(),
            button(
                row![icons::shuffle(13.0, p.deep), txt_semi("Aleatorio").size(12).color(p.deep)]
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .padding([6, 14])
            .style(play_circle_style(p))
            .on_press(Message::PlayLibraryShuffle),
        ]
        .align_y(Alignment::Center),
        rows_col,
        Space::with_height(16),
    ]
    .spacing(16)
    .padding([8, 28]);

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

#[cfg(windows)]
fn local_clock_and_date() -> (String, String) {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    extern "system" {
        fn GetLocalTime(lp: *mut SystemTime);
    }
    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    let days = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
    let months = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let dow = days.get(st.day_of_week as usize).copied().unwrap_or("Hoy");
    let mon = months
        .get(st.month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    (
        format!("{:02}:{:02}", st.hour, st.minute),
        format!("{dow}, {} {mon}", st.day),
    )
}

#[cfg(not(windows))]
fn local_clock_and_date() -> (String, String) {
    ("--:--".into(), String::new())
}

/// Home Layout #5 ("Aura"): 3 large floating dark-glass panels with live clock, true circular vinyl cover & Up Next!
fn home_aura_view<'a>(app: &'a VortexApp, discover: &[TrackItem], p: Palette) -> Element<'a, Message> {
    let header = row![
        icons::sparkles(16.0, p.accent),
        txt_bold("Aura").size(18).color(p.ink),
        txt("· After Hours").size(13).color(p.ink3),
        horizontal_space(),
        home_layout_switcher(app, p),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let (clock_str, date_str) = local_clock_and_date();
    let hero_track = app.current_track().cloned().or_else(|| discover.first().cloned());

    let left_card = container(
        column![
            button(
                row![
                    icons::search(14.0, p.ink3),
                    txt("Buscar…").size(13).color(p.ink3),
                ]
                .align_y(Alignment::Center)
                .spacing(9),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(subtle_button_style(p, false, 12.0))
            .on_press(Message::FocusSearch),
            Space::with_height(14),
            button(
                row![icons::play(13.0, p.on_accent), txt_semi("Sonando").size(13.5).color(p.on_accent)]
                    .align_y(Alignment::Center)
                    .spacing(9),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(accent_button_style(p, 12.0))
            .on_press(Message::TogglePlayPause),
            button(
                row![icons::lyrics(14.0, p.ink2), txt_med("Letras").size(13.5).color(p.ink2)]
                    .align_y(Alignment::Center)
                    .spacing(9),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(transparent_row_style(p, false))
            .on_press(Message::Navigate(Screen::Lyrics)),
            button(
                row![icons::library(14.0, p.ink2), txt_med("Biblioteca").size(13.5).color(p.ink2)]
                    .align_y(Alignment::Center)
                    .spacing(9),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(transparent_row_style(p, false))
            .on_press(Message::Navigate(Screen::Library)),
            button(
                row![icons::heart(14.0, p.accent, true), txt_med("Me gusta").size(13.5).color(p.ink2)]
                    .align_y(Alignment::Center)
                    .spacing(9),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(transparent_row_style(p, false))
            .on_press(Message::SetLibraryTab(LibraryTab::Liked)),
            Space::with_height(Length::Fill),
            txt_bold(clock_str).size(38).color(p.ink),
            txt(date_str).size(13).color(p.ink3),
        ]
        .spacing(6)
        .height(Length::Fill),
    )
    .width(Length::Fixed(256.0))
    .height(Length::Fixed(480.0))
    .padding(20)
    .style(glass_card_style(p));

    let center_card: Element<'a, Message> = if let Some(tr) = hero_track {
        let circ_cov = app
            .circle_covers
            .get(&format!("trk:{}", tr.id))
            .or_else(|| {
                app.current_cover
                    .as_ref()
                    .filter(|_| app.current_track().map(|c| c.id == tr.id).unwrap_or(false))
            })
            .or_else(|| app.cover_cache.get(&tr.id));
        let liked = app.liked_ids.contains(&tr.id);
        let vinyl_ring = container(cover_box(circ_cov, 236.0, 118.0, p))
            .padding(16)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.72, ..p.deep })),
                border: Border {
                    color: Color { a: 0.34, ..p.accent },
                    width: 2.2,
                    radius: 136.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color { a: 0.48, ..Color::BLACK },
                    offset: iced::Vector::new(0.0, 12.0),
                    blur_radius: 28.0,
                },
                ..Default::default()
            });

        let status_pill = container(
            txt_semi(if app.is_playing {
                "● Reproduciendo"
            } else {
                "Pausado"
            })
            .size(12)
            .color(if app.is_playing { p.accent } else { p.ink3 }),
        )
        .padding([5, 12])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.14, ..p.ink })),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        let info_col = column![
            status_pill,
            Space::with_height(12),
            txt_bold(truncate_chars(&tr.title, 32)).size(28).color(p.ink),
            txt_med(truncate_chars(&tr.artist, 32)).size(17).color(p.ink2),
            txt(truncate_chars(&tr.album, 36)).size(13).color(p.ink3),
            Space::with_height(20),
            row![
                button(
                    row![
                        if app.is_playing {
                            icons::pause(14.0, p.on_accent)
                        } else {
                            icons::play(14.0, p.on_accent)
                        },
                        txt_semi(if app.is_playing { "Pausar" } else { "Reproducir" })
                            .size(13.5)
                            .color(p.on_accent),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([11, 22])
                .style(accent_button_style(p, 18.0))
                .on_press(if app.current_track().is_some() {
                    Message::TogglePlayPause
                } else {
                    Message::PlayFromList(discover.to_vec(), 0)
                }),
                button(icons::heart(16.0, if liked { p.accent } else { p.ink2 }, liked))
                    .padding([11, 13])
                    .style(subtle_button_style(p, liked, 16.0))
                    .on_press(Message::ToggleLike(tr.clone())),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        ]
        .width(Length::Fill);

        container(
            row![vinyl_ring, Space::with_width(30), info_col]
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fixed(616.0))
        .height(Length::Fixed(480.0))
        .padding(32)
        .style(glass_card_style(p))
        .into()
    } else {
        container(txt("Reproduce una canción para iniciar Aura").size(15).color(p.ink3))
            .width(Length::Fixed(616.0))
            .height(Length::Fixed(480.0))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(glass_card_style(p))
            .into()
    };

    let list_src: Vec<TrackItem> = if !app.queue.is_empty() {
        app.queue.clone()
    } else {
        discover.to_vec()
    };
    let mut next_col = column![].spacing(6);
    for (idx, tr) in list_src.iter().take(20).enumerate() {
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
        let cov = app.cover_cache.get(&tr.id);
        let play_msg = if !app.queue.is_empty() {
            Message::PlayQueueIndex(idx)
        } else {
            Message::PlayFromList(discover.to_vec(), idx)
        };
        next_col = next_col.push(
            button(
                row![
                    cover_box(cov, 42.0, 10.0, p),
                    column![
                        txt_med(truncate_chars(&tr.title, 22))
                            .size(13)
                            .color(if is_cur { p.accent } else { p.ink }),
                        txt(truncate_chars(&tr.artist, 22)).size(11.5).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .align_y(Alignment::Center)
                .spacing(10),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(transparent_row_style(p, is_cur))
            .on_press(play_msg),
        );
    }

    let right_card = container(
        column![
            row![
                icons::queue(14.0, p.accent),
                txt_semi("A continuación").size(15).color(p.ink),
                horizontal_space(),
                txt(format!("{}", list_src.len())).size(12).color(p.ink3),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            Space::with_height(10),
            scrollable(next_col)
                .style(thin_scrollbar_style(p))
                .height(Length::Fill),
        ]
        .height(Length::Fill),
    )
    .width(Length::Fixed(308.0))
    .height(Length::Fixed(480.0))
    .padding(18)
    .style(glass_card_style(p));

    let trio = container(
        row![left_card, center_card, right_card]
            .align_y(Alignment::Center)
            .spacing(22),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill);

    column![header, trio]
        .spacing(10)
        .padding([8, 28])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Home Layout #6 ("Arcade"): Full-screen osu!/rhythm-style top-left player deck (no bottom bar!) + curved song banners!
fn home_arcade_view<'a>(app: &'a VortexApp, discover: &[TrackItem], p: Palette) -> Element<'a, Message> {
    let header = row![
        icons::music_note(17.0, p.accent),
        txt_bold("Arcade").size(18).color(p.ink),
        txt(format!("· {} canciones", discover.len())).size(12.5).color(p.ink3),
        horizontal_space(),
        home_layout_switcher(app, p),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let hero = app.current_track().cloned().or_else(|| discover.first().cloned());
    let active_idx = hero
        .as_ref()
        .and_then(|h| discover.iter().position(|t| t.id == h.id))
        .unwrap_or(0);

    // Full top-left Arcade Player Deck (cover + mini queue side-by-side, scrubber, PLAY/PAUSE, all controls!)
    let left_deck: Element<'a, Message> = if let Some(tr) = hero {
        let cov = app
            .current_cover
            .as_ref()
            .filter(|_| app.current_track().map(|c| c.id == tr.id).unwrap_or(false))
            .or_else(|| app.cover_cache.get(&tr.id));
        let liked = app.liked_ids.contains(&tr.id);

        let mini_src: Vec<TrackItem> = if !app.queue.is_empty() {
            app.queue.clone()
        } else {
            discover.to_vec()
        };
        let mut mini_q = column![].spacing(4);
        for (qi, qtr) in mini_src.iter().take(5).enumerate() {
            let qcov = app.cover_cache.get(&qtr.id);
            let qcur = app.current_track().map(|c| c.id == qtr.id).unwrap_or(false);
            let qmsg = if !app.queue.is_empty() {
                Message::PlayQueueIndex(qi)
            } else {
                Message::PlayFromList(discover.to_vec(), qi)
            };
            mini_q = mini_q.push(
                button(
                    row![
                        txt(format!("#{}", qi + 1)).size(10).color(p.ink3).width(18),
                        cover_box(qcov, 24.0, 12.0, p),
                        column![
                            txt_med(truncate_chars(&qtr.title, 18))
                                .size(10.5)
                                .color(if qcur { p.accent } else { p.ink }),
                            txt(truncate_chars(&qtr.artist, 18)).size(9.5).color(p.ink3),
                        ]
                        .width(Length::Fill),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([3, 4])
                .style(transparent_row_style(p, qcur))
                .on_press(qmsg),
            );
        }

        let top_cover_and_queue = row![
            cover_box(cov, 168.0, 12.0, p),
            container(mini_q).width(Length::Fill).padding([2, 0]),
        ]
        .align_y(Alignment::Start)
        .spacing(12)
        .width(Length::Fill);

        let dur_ms = app
            .duration_ms
            .or_else(|| app.current_track().map(|t| t.duration_ms).filter(|&d| d > 0))
            .unwrap_or(tr.duration_ms.max(1));
        let pos_ms = app.position_ms.min(dur_ms);
        let scrubber_row = row![
            txt(format_ms(pos_ms)).size(10.5).color(p.ink3),
            slider(0.0..=(dur_ms.max(1) as f32), pos_ms as f32, Message::Seek)
                .width(Length::Fill),
            txt(format_ms(dur_ms)).size(10.5).color(p.ink3),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .width(Length::Fill);

        let play_big = button(
            container(
                txt_bold(if app.is_playing { "PAUSE" } else { "PLAY" })
                    .size(14)
                    .color(p.ink),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(subtle_button_style(p, app.is_playing, 10.0))
        .on_press(if app.current_track().is_some() {
            Message::TogglePlayPause
        } else {
            Message::PlayFromList(discover.to_vec(), 0)
        });

        let arcade_controls = row![
            button(txt_bold("S").size(12).color(if app.config.shuffle { p.on_accent } else { p.ink2 }))
                .width(36)
                .height(34)
                .padding([6, 0])
                .style(toggle_accent_button_style(p, app.config.shuffle, 8.0))
                .on_press(Message::ToggleShuffle),
            button(txt_bold("RP").size(11).color(if app.config.repeat != RepeatMode::Off { p.on_accent } else { p.ink2 }))
                .width(38)
                .height(34)
                .padding([6, 0])
                .style(toggle_accent_button_style(p, app.config.repeat != RepeatMode::Off, 8.0))
                .on_press(Message::CycleRepeat),
            button(icons::prev(13.0, p.ink))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, false, 8.0))
                .on_press(Message::PrevTrack),
            button(icons::next(13.0, p.ink))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, false, 8.0))
                .on_press(Message::NextTrack),
            button(icons::queue(13.0, if app.show_queue { p.accent } else { p.ink2 }))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, app.show_queue, 8.0))
                .on_press(Message::ToggleQueue),
            button(icons::equalizer(13.0, if app.sound_open { p.accent } else { p.ink2 }))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, app.sound_open, 8.0))
                .on_press(Message::ToggleSoundPopover),
            button(icons::volume(13.0, if app.config.volume <= 0.005 { Color::from_rgb8(248, 113, 113) } else { p.ink2 }))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, app.config.volume <= 0.005, 8.0))
                .on_press(Message::ToggleMute),
            button(icons::lyrics(13.0, p.ink2))
                .width(36)
                .height(34)
                .padding(8)
                .style(subtle_button_style(p, false, 8.0))
                .on_press(Message::Navigate(Screen::Lyrics)),
        ]
        .align_y(Alignment::Center)
        .spacing(5);

        container(
            column![
                top_cover_and_queue,
                Space::with_height(14),
                txt_bold(truncate_chars(&format!("{} - {}", tr.artist, tr.title), 38))
                    .size(16)
                    .color(p.ink),
                txt(format!("< {} >", if tr.album.is_empty() { &tr.artist } else { &tr.album }))
                    .size(12)
                    .color(p.ink3),
                Space::with_height(6),
                row![
                    button(
                        row![
                            icons::heart(12.0, if liked { p.accent } else { p.ink3 }, liked),
                            txt(if liked { "Guardada" } else { "Me gusta" }).size(11.5).color(if liked { p.accent } else { p.ink3 }),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(5),
                    )
                    .padding([3, 8])
                    .style(ghost_icon_style(p, false, 8.0))
                    .on_press(Message::ToggleLike(tr.clone())),
                    horizontal_space(),
                    txt(format!("Vol {}%", (app.config.volume * 100.0).round() as u32))
                        .size(11)
                        .color(p.ink3),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
                Space::with_height(8),
                scrubber_row,
                Space::with_height(10),
                play_big,
                Space::with_height(8),
                arcade_controls,
            ]
            .align_x(Alignment::Center)
            .spacing(2),
        )
        .width(Length::Fixed(388.0))
        .padding(18)
        .style(glass_card_style(p))
        .into()
    } else {
        Space::with_width(388).into()
    };

    // Right osu!-style Curved Song Carousel (playing track is noticeably BIGGER & juts left!)
    let mut banners = column![].spacing(10);
    for (idx, tr) in discover.iter().take(40).enumerate() {
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false)
            || (app.current_track().is_none() && idx == 0);
        let dist = (idx as isize - active_idx as isize).unsigned_abs().min(4) as f32;
        let indent = if is_cur { 0.0 } else { 26.0 + (dist - 1.0).max(0.0) * 24.0 };
        let cov = app.cover_cache.get(&tr.id);
        let banner_bg = if is_cur {
            Color::from_rgba(0.24, 0.28, 0.38, 0.94)
        } else {
            Color {
                r: (p.accent.r * 0.50 + 0.16).clamp(0.0, 1.0),
                g: (p.accent.g * 0.44 + 0.11).clamp(0.0, 1.0),
                b: (p.accent.b * 0.24 + 0.03).clamp(0.0, 1.0),
                a: 0.80,
            }
        };
        let border_c = if is_cur {
            Color::from_rgba(0.85, 0.92, 1.0, 0.92)
        } else {
            Color { a: 0.62, ..p.accent }
        };

        let cov_sz = if is_cur { 64.0 } else { 50.0 };
        let pad_v = if is_cur { 14 } else { 9 };
        let title_sz = if is_cur { 17 } else { 14 };

        let card_btn = button(
            row![
                cover_box(cov, cov_sz, 9.0, p),
                column![
                    txt_bold(format!(
                        "{}{} - {}",
                        if is_cur { "♪ " } else { "" },
                        truncate_chars(&tr.artist, 24),
                        truncate_chars(&tr.title, 38)
                    ))
                    .size(title_sz)
                    .color(Color::WHITE),
                    txt(format!(
                        "{}  ·  {}",
                        truncate_chars(if tr.album.is_empty() { &tr.artist } else { &tr.album }, 30),
                        if tr.duration_ms > 0 { format_ms(tr.duration_ms) } else { "--:--".into() }
                    ))
                    .size(if is_cur { 12.5 } else { 11.5 })
                    .color(Color::from_rgba(1.0, 1.0, 1.0, 0.82)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center)
            .spacing(14),
        )
        .width(Length::Fill)
        .padding([pad_v, 16])
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(Color {
                    a: if hov { (banner_bg.a + 0.10).min(1.0) } else { banner_bg.a },
                    ..banner_bg
                })),
                text_color: Color::WHITE,
                border: Border {
                    color: if hov { Color::WHITE } else { border_c },
                    width: if is_cur { 2.2 } else { 1.3 },
                    radius: 10.0.into(),
                },
                shadow: if is_cur {
                    iced::Shadow {
                        color: Color { a: 0.45, ..p.accent },
                        offset: iced::Vector::new(0.0, 6.0),
                        blur_radius: 22.0,
                    }
                } else {
                    iced::Shadow::default()
                },
            }
        })
        .on_press(Message::PlayFromList(discover.to_vec(), idx));

        banners = banners.push(
            mouse_area(row![Space::with_width(Length::Fixed(indent)), card_btn].width(Length::Fill))
                .on_right_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: None,
                }),
        );
    }

    let right_scroll = scrollable(banners.padding([4, 6]))
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .width(Length::Fill);

    column![
        header,
        row![left_deck, right_scroll]
            .align_y(Alignment::Start)
            .spacing(24)
            .height(Length::Fill),
    ]
    .spacing(12)
    .padding([6, 24])
    .height(Length::Fill)
    .into()
}

pub fn search_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    if crate::ui::tempest::ENABLED {
        return crate::ui::tempest::search(app, p);
    }
    let controls = container(
        column![
            row![
                txt_bold("Buscar y enlaces").size(26).color(p.ink),
                horizontal_space(),
                source_chip("Todo", SearchSource::All, app.search_source, p),
                source_chip("YouTube Music", SearchSource::YouTube, app.search_source, p),
                source_chip("SoundCloud", SearchSource::SoundCloud, app.search_source, p),
                source_chip("Local", SearchSource::Local, app.search_source, p),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            row![
                icons::link(15.0, p.ink3),
                text_input(&crate::i18n::t("Pega un enlace de YouTube, SoundCloud, Spotify, Apple Music, Deezer o TikTok…"), &app.link_input)
                    .on_input(Message::LinkInputChanged)
                    .on_submit(Message::SubmitLink)
                    .padding(9)
                    .size(13)
                    .width(Length::Fill),
                button(txt("Abrir enlace").size(13))
                    .padding([9, 16])
                    .style(accent_button_style(p, 10.0))
                    .on_press(Message::SubmitLink),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(glass_card_style(p));

    let mut results_col = column![].spacing(4);
    if app.search_results.is_empty() {
        results_col = results_col.push(
            container(
                text(if app.searching {
                    "Buscando en YouTube, SoundCloud y tu biblioteca…"
                } else {
                    "Escribe en el buscador superior (Ctrl K) o pega un enlace para escuchar al instante."
                })
                .size(14)
                .color(p.ink3),
            )
            .padding(24),
        );
    } else {
        results_col = results_col.push(
            row![
                text(format!("{} resultados", app.search_results.len())).size(15).color(p.ink2),
                horizontal_space(),
                button(txt("Reproducir todo").size(12))
                    .padding([6, 14])
                    .style(accent_button_style(p, 14.0))
                    .on_press(Message::PlaySearchIndex(0)),
            ]
            .align_y(Alignment::Center),
        );
        for (idx, tr) in app.search_results.iter().take(250).enumerate() {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let is_liked = app.is_liked(&tr.id);
            let cover = app.cover_cache.get(&tr.id);
            let add_pl_btn = app.selected_playlist_id.as_ref().map(|pid| {
                button(txt("+Lista").size(11))
                    .padding([6, 9])
                    .style(subtle_button_style(p, false, 8.0))
                    .on_press(Message::AddTrackToPlaylist(pid.clone(), tr.clone()))
                    .into()
            });
            results_col = results_col.push(track_row(
                tr,
                cover,
                idx,
                is_cur,
                is_liked,
                p,
                Message::PlaySearchIndex(idx),
                add_pl_btn,
            ));
        }
        if app.search_results.len() > 250 {
            results_col = results_col.push(
                container(
                    txt(format!(
                        "Mostrando 250 de {} canciones · Al reproducir se añaden todas a la cola (o impórtala en Biblioteca).",
                        app.search_results.len()
                    ))
                    .size(12)
                    .color(p.ink3),
                )
                .padding([10, 12]),
            );
        }
    }

    scrollable(
        column![
            controls,
            container(results_col).padding(16).width(Length::Fill).style(glass_card_style(p)),
        ]
        .spacing(16)
        .padding([16, 28]),
    )
    .id(MAIN_SCROLL_ID.clone())
    .on_scroll(Message::MainScrolled)
    .style(thin_scrollbar_style(p))
    .height(Length::Fill)
    .into()
}

fn source_chip<'a>(label: &'a str, src: SearchSource, active: SearchSource, p: Palette) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([6, 12])
        .style(subtle_button_style(p, src == active, 16.0))
        .on_press(Message::SetSearchSource(src))
        .into()
}

pub fn library_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    if crate::ui::tempest::ENABLED {
        return crate::ui::tempest::library(app, p);
    }
    let header = row![
        txt_bold("Biblioteca").size(28).color(p.ink),
        horizontal_space(),
    ]
    .align_y(Alignment::Center);

    let lib_lens_tabs: Element<'_, Message> = SlidingLensBar::new(
        vec![
            lib_tab("Todo", LibraryTab::All, app.library_tab, p),
            lib_tab("En este equipo", LibraryTab::Local, app.library_tab, p),
            lib_tab("Álbumes", LibraryTab::Albums, app.library_tab, p),
            lib_tab("Me gusta", LibraryTab::Liked, app.library_tab, p),
            lib_tab("Carpetas", LibraryTab::Folders, app.library_tab, p),
        ],
        app.lib_lens_pos,
    )
    .spacing(2.0)
    .padding(3.0, 3.0)
    .lens_style(
        Color { a: 0.17, ..p.ink },
        Color { a: 0.11, ..p.ink },
        14.0,
    )
    .tray_style(Color { a: 0.055, ..p.ink }, tray_rim(p), 17.0)
    .into();

    let tabs = row![
        lib_lens_tabs,
        horizontal_space(),
        container(
            row![
                icons::search(13.0, p.ink3),
                text_input(&crate::i18n::t("Buscar en tu biblioteca"), &app.library_filter)
                    .on_input(Message::LibraryFilterChanged)
                    .padding([4, 6])
                    .size(12)
                    .width(180)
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
            .spacing(6)
            .padding([3, 10]),
        )
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.07, ..p.ink })),
            border: Border {
                color: tray_rim(p),
                width: 1.0,
                radius: 16.0.into(),
            },
            ..Default::default()
        }),
        button(txt_med("Importar playlist").size(12))
            .padding([7, 14])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::OpenImportModal),
        button(
            row![icons::plus(13.0, p.deep), txt_med("Crear playlist").size(12).color(p.deep)]
                .align_y(Alignment::Center)
                .spacing(5),
        )
        .padding([7, 14])
        .style(play_circle_style(p))
        .on_press(Message::OpenCreatePlaylistModal),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let q = app.library_filter.trim().to_lowercase();
    let matches = |t: &TrackItem| -> bool {
        if q.is_empty() {
            return true;
        }
        t.title.to_lowercase().contains(&q)
            || t.artist.to_lowercase().contains(&q)
            || t.album.to_lowercase().contains(&q)
    };

    let body: Element<'_, Message> = match app.library_tab {
        LibraryTab::All => {
            // Nuvo-style visual Library Grid: "Canciones que te gustan" + Playlist cover cards!
            let mut cards: Vec<Element<'_, Message>> = Vec::new();

            if q.is_empty() || "canciones que te gustan".contains(&q) {
                let heart_tile = container(icons::heart(56.0, p.accent, false))
                    .width(172)
                    .height(172)
                    .center_x(172)
                    .center_y(172)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color { a: 0.28, ..p.accent })),
                        border: Border {
                            color: Color { a: 0.25, ..p.accent },
                            width: 1.0,
                            radius: 14.0.into(),
                        },
                        ..Default::default()
                    });
                cards.push(
                    button(
                        column![
                            heart_tile,
                            Space::with_height(8),
                            txt_semi("Canciones que te gustan").size(14).color(p.ink),
                            txt(format!("{} canciones", app.liked_tracks.len()))
                                .size(11)
                                .color(p.ink3),
                        ]
                        .spacing(2)
                        .width(172),
                    )
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::SetLibraryTab(LibraryTab::Liked))
                    .into(),
                );
            }

            for pl in &app.playlists {
                if !q.is_empty() && !pl.title.to_lowercase().contains(&q) {
                    continue;
                }
                let pid = pl.id.clone();
                let pid_play = pl.id.clone();
                let pid_del = pl.id.clone();
                let cov = app
                    .entity_covers
                    .get(&format!("pl:{}", pl.id))
                    .or_else(|| {
                        pl.first_track_id
                            .as_deref()
                            .and_then(|tid| app.cover_cache.get(tid))
                    });
                cards.push(
                    column![
                        button(cover_box(cov, 172.0, 14.0, p))
                            .padding(0)
                            .style(|_, _| button::Style {
                                background: None,
                                ..Default::default()
                            })
                            .on_press(Message::OpenPlaylist(pid.clone())),
                        Space::with_height(6),
                        row![
                            button(
                                column![
                                    txt_semi(pl.title.clone()).size(13.5).color(p.ink),
                                    txt(format!("{} pistas", pl.track_count))
                                        .size(11)
                                        .color(p.ink3),
                                ]
                                .spacing(2)
                                .width(Length::Fill),
                            )
                            .padding(0)
                            .width(Length::Fill)
                            .style(|_, _| button::Style {
                                background: None,
                                ..Default::default()
                            })
                            .on_press(Message::OpenPlaylist(pid)),
                            button(icons::play(11.0, p.deep))
                                .width(28)
                                .height(28)
                                .padding(7)
                                .style(play_circle_style(p))
                                .on_press(Message::PlayPlaylistById(pid_play)),
                            button(icons::trash(12.0, p.ink3))
                                .width(28)
                                .height(28)
                                .padding(7)
                                .style(ghost_icon_style(p, false, 14.0))
                                .on_press(Message::DeletePlaylist(pid_del)),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(4)
                        .width(172),
                    ]
                    .width(172)
                    .into(),
                );
            }

            let mut grid = column![].spacing(22);
            let mut row_items = row![].spacing(20);
            let mut in_row = 0usize;
            for card in cards {
                row_items = row_items.push(card);
                in_row += 1;
                if in_row == 6 {
                    grid = grid.push(row_items);
                    row_items = row![].spacing(20);
                    in_row = 0;
                }
            }
            if in_row > 0 {
                grid = grid.push(row_items);
            }

            grid.into()
        }
        LibraryTab::Local => {
            let filtered: Vec<&TrackItem> = app.local_tracks.iter().filter(|t| matches(t)).collect();
            let owned_list: Vec<TrackItem> = filtered.iter().map(|t| (*t).clone()).collect();
            let mut col = column![].spacing(4);
            if filtered.is_empty() {
                col = col.push(
                    txt("No hay canciones locales todavía. Pulsa «Añadir carpeta» para escanear tu música.")
                        .size(14)
                        .color(p.ink3),
                );
            } else {
                for (idx, tr) in filtered.into_iter().enumerate() {
                    let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
                    let is_liked = app.is_liked(&tr.id);
                    let cover = app.cover_cache.get(&tr.id);
                    col = col.push(track_row(
                        tr,
                        cover,
                        idx,
                        is_cur,
                        is_liked,
                        p,
                        Message::PlayFromList(owned_list.clone(), idx),
                        None,
                    ));
                }
            }
            container(col).padding(16).width(Length::Fill).style(glass_card_style(p)).into()
        }
        LibraryTab::Liked => {
            let filtered: Vec<&TrackItem> = app.liked_tracks.iter().filter(|t| matches(t)).collect();
            let owned_list: Vec<TrackItem> = filtered.iter().map(|t| (*t).clone()).collect();
            let mut col = column![].spacing(4);
            if filtered.is_empty() {
                col = col.push(txt("Todavía no tienes canciones en Me gusta.").size(14).color(p.ink3));
            } else {
                for (idx, tr) in filtered.into_iter().enumerate() {
                    let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
                    let cover = app.cover_cache.get(&tr.id);
                    col = col.push(track_row(
                        tr,
                        cover,
                        idx,
                        is_cur,
                        true,
                        p,
                        Message::PlayFromList(owned_list.clone(), idx),
                        None,
                    ));
                }
            }
            container(col).padding(16).width(Length::Fill).style(glass_card_style(p)).into()
        }
        LibraryTab::Albums => {
            let mut albums: BTreeMap<String, Vec<TrackItem>> = BTreeMap::new();
            for tr in app.local_tracks.iter().filter(|t| matches(t)) {
                let key = if tr.album.trim().is_empty() {
                    "Sin álbum".to_string()
                } else {
                    tr.album.clone()
                };
                albums.entry(key).or_default().push(tr.clone());
            }
            let list: Vec<(String, Vec<TrackItem>)> = albums.into_iter().collect();
            let mut grid = column![].spacing(16);
            if list.is_empty() {
                grid = grid.push(
                    container(txt("Añade carpetas de música para ver tus álbumes en cuadrícula.").size(14).color(p.ink3))
                        .padding(24)
                        .width(Length::Fill)
                        .style(glass_card_style(p)),
                );
            } else {
                for chunk in list.chunks(4) {
                    let mut r = row![].spacing(16);
                    for (album_name, tracks) in chunk {
                        let artist = tracks.first().map(|t| t.artist.clone()).unwrap_or_default();
                        let count = tracks.len();
                        let cover = tracks.first().and_then(|t| app.cover_cache.get(&t.id));
                        r = r.push(
                            button(
                                column![
                                    cover_box(cover, 170.0, 12.0, p),
                                    Space::with_height(6),
                                    txt(album_name.clone()).size(14).color(p.ink),
                                    txt(format!("{artist} · {count}")).size(11).color(p.ink3),
                                ]
                                .spacing(2)
                                .width(Length::Fill),
                            )
                            .width(Length::Fill)
                            .padding(10)
                            .style(subtle_button_style(p, false, 14.0))
                            .on_press(Message::PlayFromList(tracks.clone(), 0)),
                        );
                    }
                    for _ in chunk.len()..4 {
                        r = r.push(Space::with_width(Length::Fill));
                    }
                    grid = grid.push(r);
                }
            }
            grid.into()
        }
        LibraryTab::Folders => {
            let mut col = column![].spacing(8);
            if app.local_roots.is_empty() {
                col = col.push(
                    container(txt("No has añadido carpetas locales todavía.").size(14).color(p.ink3))
                        .padding(20)
                        .width(Length::Fill)
                        .style(glass_card_style(p)),
                );
            } else {
                for root in &app.local_roots {
                    col = col.push(
                        container(
                            row![
                                column![
                                    text(&root.path).size(14).color(p.ink),
                                    text(format!("{} archivos · estado: {}", root.files, root.status))
                                        .size(12)
                                        .color(p.ink3),
                                ]
                                .spacing(2)
                                .width(Length::Fill),
                                button(icons::trash(15.0, p.ink2))
                                    .padding([7, 10])
                                    .style(subtle_button_style(p, false, 8.0))
                                    .on_press(Message::RemoveLocalRoot(root.id)),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .padding(14)
                        .width(Length::Fill)
                        .style(glass_card_style(p)),
                    );
                }
            }
            col.into()
        }
    };

    scrollable(column![header, tabs, body].spacing(16).padding([16, 28]))
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

fn lib_tab<'a>(label: &'a str, tab: LibraryTab, active: LibraryTab, p: Palette) -> Element<'a, Message> {
    let is_active = tab == active;
    button(txt_med(label).size(13).color(if is_active { p.ink } else { p.ink2 }))
        .padding([6, 13])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: if !is_active && hovered {
                    Some(Background::Color(Color { a: 0.06, ..p.ink }))
                } else {
                    None
                },
                text_color: if is_active || hovered { p.ink } else { p.ink2 },
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 14.0.into(),
                },
                ..Default::default()
            }
        })
        .on_press(Message::SetLibraryTab(tab))
        .into()
}

#[allow(dead_code)]
pub fn playlists_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let create_bar = container(
        row![
            text_input(&crate::i18n::t("Nombre de nueva playlist…"), &app.new_playlist_name)
                .on_input(Message::NewPlaylistNameChanged)
                .on_submit(Message::CreatePlaylist)
                .padding(10)
                .size(13)
                .width(Length::Fill),
            button(txt("+ Crear playlist").size(13))
                .padding([10, 16])
                .style(accent_button_style(p, 16.0))
                .on_press(Message::CreatePlaylist),
            button(txt_med("Importar playlist").size(12))
                .padding([10, 14])
                .style(subtle_button_style(p, false, 16.0))
                .on_press(Message::OpenImportModal),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(glass_card_style(p));

    let mut left_list = column![txt_bold("Tus playlists").size(18).color(p.ink)].spacing(6);
    if app.playlists.is_empty() {
        left_list = left_list.push(txt("Crea tu primera playlist arriba.").size(13).color(p.ink3));
    } else {
        for pl in &app.playlists {
            let active = app.selected_playlist_id.as_deref() == Some(pl.id.as_str());
            left_list = left_list.push(
                row![
                    button(
                        column![
                            txt(&pl.title).size(14),
                            text(format!("{} canciones", pl.track_count)).size(11).color(p.ink3),
                        ]
                        .spacing(2),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(nav_button_style(p, active))
                    .on_press(Message::SelectPlaylist(pl.id.clone())),
                    button(icons::trash(14.0, p.ink2))
                        .padding([8, 9])
                        .style(ghost_icon_style(p, false, 8.0))
                        .on_press(Message::DeletePlaylist(pl.id.clone())),
                ]
                .align_y(Alignment::Center)
                .spacing(4),
            );
        }
    }

    let mut right_items = column![].spacing(6);
    if let Some(pid) = &app.selected_playlist_id {
        let title = app
            .playlists
            .iter()
            .find(|pl| &pl.id == pid)
            .map(|pl| pl.title.clone())
            .unwrap_or_else(|| "Playlist".into());
        let tracks: Vec<TrackItem> = app.selected_playlist_items.iter().map(|e| e.track.clone()).collect();
        right_items = right_items.push(
            row![
                txt_bold(title).size(20).color(p.ink),
                horizontal_space(),
                button(txt("Reproducir todo").size(12))
                    .padding([7, 14])
                    .style(accent_button_style(p, 14.0))
                    .on_press(Message::PlayFromList(tracks.clone(), 0)),
            ]
            .align_y(Alignment::Center),
        );
        if app.selected_playlist_items.is_empty() {
            right_items = right_items.push(
                txt("Esta playlist está vacía. Busca canciones y pulsa «+Lista» para añadirlas.")
                    .size(13)
                    .color(p.ink3),
            );
        } else {
            for (idx, entry) in app.selected_playlist_items.iter().enumerate() {
                let is_cur = app.current_track().map(|c| c.id == entry.track.id).unwrap_or(false);
                let is_liked = app.is_liked(&entry.track.id);
                let cover = app.cover_cache.get(&entry.track.id);
                let del_btn = button(icons::trash(14.0, p.ink2))
                    .padding([7, 9])
                    .style(ghost_icon_style(p, false, 8.0))
                    .on_press(Message::RemovePlaylistItem(pid.clone(), entry.item_id.clone()));
                right_items = right_items.push(track_row(
                    &entry.track,
                    cover,
                    idx,
                    is_cur,
                    is_liked,
                    p,
                    Message::PlayFromList(tracks.clone(), idx),
                    Some(del_btn.into()),
                ));
            }
        }
    } else {
        right_items = right_items.push(txt("Selecciona una playlist a la izquierda.").size(14).color(p.ink3));
    }

    let split = row![
        container(scrollable(left_list).height(Length::Fill))
            .width(260)
            .height(Length::Fill)
            .padding(14)
            .style(glass_card_style(p)),
        container(scrollable(right_items).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(16)
            .style(glass_card_style(p)),
    ]
    .spacing(16)
    .height(Length::Fill);

    column![txt_bold("Playlists").size(28).color(p.ink), create_bar, split]
        .spacing(16)
        .padding([16, 28])
        .height(Length::Fill)
        .into()
}

pub fn stats_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let total_sec = app.stats.total_ms / 1000;
    let time_label = if total_sec >= 3600 {
        format!("{} h {} min", total_sec / 3600, (total_sec % 3600) / 60)
    } else if total_sec >= 60 {
        format!("{} min {} s", total_sec / 60, total_sec % 60)
    } else {
        format!("{total_sec} s")
    };

    let kpis = row![
        kpi_card("Tiempo escuchado", time_label, p),
        kpi_card("Reproducciones", app.stats.total_plays.to_string(), p),
        kpi_card("Canciones distintas", app.stats.unique_tracks.to_string(), p),
        kpi_card("Artistas distintos", app.stats.unique_artists.to_string(), p),
        kpi_card(
            "Racha / Días",
            format!("{} d · {} activos", app.stats.current_streak, app.stats.active_days),
            p
        ),
    ]
    .spacing(12);

    let mut top_tracks_col = column![txt_bold("Canciones más escuchadas").size(18).color(p.ink)].spacing(6);
    if app.stats.top_tracks.is_empty() {
        top_tracks_col = top_tracks_col.push(
            txt("Escucha canciones al menos 30 s o hasta el final para ver tu top aquí.")
                .size(13)
                .color(p.ink3),
        );
    } else {
        let track_list: Vec<TrackItem> = app.stats.top_tracks.iter().map(|(t, _, _)| t.clone()).collect();
        for (idx, (tr, plays, ms)) in app.stats.top_tracks.iter().enumerate() {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let is_liked = app.is_liked(&tr.id);
            let cover = app.cover_cache.get(&tr.id);
            let mins = ms / 60_000;
            let badge_txt = if mins > 0 {
                format!("{plays}× · {mins} min")
            } else {
                format!("{plays}×")
            };
            let badge = container(text(badge_txt).size(11).color(p.accent))
                .padding([4, 8])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..p.accent })),
                    border: Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            top_tracks_col = top_tracks_col.push(track_row(
                tr,
                cover,
                idx,
                is_cur,
                is_liked,
                p,
                Message::PlayFromList(track_list.clone(), idx),
                Some(badge.into()),
            ));
        }
    }

    let mut top_artists_col = column![txt_bold("Artistas más escuchados").size(18).color(p.ink)].spacing(6);
    if app.stats.top_artists.is_empty() {
        top_artists_col = top_artists_col.push(txt("Sin datos de artistas todavía.").size(13).color(p.ink3));
    } else {
        for (idx, (name, plays, ms)) in app.stats.top_artists.iter().enumerate() {
            let mins = ms / 60_000;
            let meta = if mins > 0 {
                format!("{plays} reprod. · {mins} min")
            } else {
                format!("{plays} reprod.")
            };
            top_artists_col = top_artists_col.push(
                button(
                    row![
                        text(format!("{:>2}.", idx + 1)).size(13).color(p.ink3).width(26),
                        txt(name).size(14).color(p.ink).width(Length::Fill),
                        text(meta).size(12).color(p.accent),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 8])
                .style(transparent_row_style(p, false))
                .on_press(Message::OpenArtist(None, name.clone(), None)),
            );
        }
    }

    let content = column![
        txt_bold("Estadísticas").size(28).color(p.ink),
        kpis,
        row![
            container(top_tracks_col).padding(18).width(Length::FillPortion(6)).style(glass_card_style(p)),
            container(top_artists_col).padding(18).width(Length::FillPortion(4)).style(glass_card_style(p)),
        ]
        .spacing(16),
    ]
    .spacing(18)
    .padding([16, 28]);

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}


pub fn playlist_detail_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let pl_title = app
        .selected_playlist_id
        .as_ref()
        .and_then(|pid| app.playlists.iter().find(|pl| &pl.id == pid))
        .map(|pl| pl.title.clone())
        .unwrap_or_else(|| "Playlist".into());

    let all_tracks: Vec<TrackItem> = app
        .selected_playlist_items
        .iter()
        .map(|e| e.track.clone())
        .collect();

    let total_ms: u64 = all_tracks.iter().map(|t| t.duration_ms).sum();
    let total_min = total_ms / 60_000;
    let dur_label = if total_min >= 60 {
        format!("{} h {} min", total_min / 60, total_min % 60)
    } else if total_min > 0 {
        format!("{total_min} min")
    } else {
        "0 min".into()
    };

    let hero_cover = all_tracks
        .iter()
        .find_map(|t| app.cover_cache.get(&t.id));

    let offline_count = all_tracks.iter().filter(|t| app.is_track_offline(t)).count();
    let all_offline = !all_tracks.is_empty() && offline_count == all_tracks.len();
    let offline_btn: Element<'_, Message> = if app.offline_dl_active {
        button(
            txt_med(format!(
                "Descargando {}/{}…",
                app.offline_dl_done, app.offline_dl_total
            ))
            .size(12.5)
            .color(p.on_accent),
        )
        .padding([9, 16])
        .style(accent_button_style(p, 18.0))
        .into()
    } else if all_offline {
        button(
            txt_med("Sin conexión ✓").size(12.5).color(p.accent),
        )
        .padding([9, 16])
        .style(subtle_button_style(p, true, 18.0))
        .on_press(Message::RemovePlaylistOffline(all_tracks.clone()))
        .into()
    } else {
        let lbl = if offline_count > 0 {
            format!("Descargar sin conexión ({}/{})", offline_count, all_tracks.len())
        } else {
            "Descargar sin conexión".to_string()
        };
        button(txt_med(lbl).size(12.5).color(p.ink))
            .padding([9, 16])
            .style(subtle_button_style(p, false, 18.0))
            .on_press(Message::DownloadPlaylistOffline(all_tracks.clone()))
            .into()
    };

    let hero = row![
        cover_box(hero_cover, 156.0, 14.0, p),
        Space::with_width(22),
        column![
            txt_bold(pl_title).size(34).color(p.ink),
            txt(format!("{} pistas  ·  {}", all_tracks.len(), dur_label))
                .size(13)
                .color(p.ink3),
            Space::with_height(14),
            row![
                button(
                    row![
                        icons::play(13.0, p.deep),
                        txt_semi("Reproducir todo").size(13).color(p.deep),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(7),
                )
                .padding([9, 18])
                .style(play_circle_style(p))
                .on_press(Message::PlayPlaylistIndex(0)),
                button(icons::shuffle(15.0, p.ink))
                    .width(36)
                    .height(36)
                    .padding(10)
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::PlayShuffled(all_tracks.clone())),
                offline_btn,
                if let Some(pid) = app.selected_playlist_id.clone() {
                    Element::from(
                        button(icons::trash(15.0, p.ink2))
                            .width(36)
                            .height(36)
                            .padding(10)
                            .style(subtle_button_style(p, false, 18.0))
                            .on_press(Message::DeletePlaylist(pid)),
                    )
                } else {
                    Space::with_width(0).into()
                },
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        ]
        .spacing(4)
        .width(Length::Fill),
        row![
            container(
                row![
                    icons::search(13.0, p.ink3),
                    text_input(&crate::i18n::t("Buscar en esta playlist"), &app.playlist_filter)
                        .on_input(Message::PlaylistFilterChanged)
                        .padding([4, 6])
                        .size(12)
                        .width(170)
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
                .spacing(6)
                .padding([3, 10]),
            )
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.07, ..p.ink })),
                border: Border {
                    color: tray_rim(p),
                    width: 1.0,
                    radius: 16.0.into(),
                },
                ..Default::default()
            }),
            button(
                row![icons::plus(13.0, p.ink), txt("Añadir a la cola").size(12).color(p.ink)]
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .padding([7, 14])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::EnqueueTracks(all_tracks.clone())),
        ]
        .align_y(Alignment::Center)
        .spacing(10),
    ]
    .align_y(Alignment::End);

    let q = app.playlist_filter.trim().to_lowercase();
    let active_pid = app.selected_playlist_id.clone();
    let mut rows_col = column![].spacing(2);
    if app.selected_playlist_items.is_empty() {
        rows_col = rows_col.push(
            txt("Esta playlist está vacía.")
                .size(14)
                .color(p.ink3),
        );
    } else {
        let matching: Vec<_> = app
            .selected_playlist_items
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                q.is_empty()
                    || e.track.title.to_lowercase().contains(&q)
                    || e.track.artist.to_lowercase().contains(&q)
            })
            .collect();
        const ROW_H: f32 = 60.0;
        let (first, last) = visible_rows(app, 300.0, ROW_H, matching.len());
        rows_col = rows_col.spacing(0).push(Space::with_height(first as f32 * ROW_H));
        for &(idx, entry) in &matching[first..last] {
            let tr = &entry.track;
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let cover = app.cover_cache.get(&tr.id);
            let note = app.config.track_notes.get(&tr.id);
            let pl_ctx = active_pid.clone().map(|pid| (pid, entry.item_id.clone()));

            let subtitle_txt = if let Some(n) = note {
                format!("{}  ·  ✎ {}", tr.artist, truncate_chars(n, 28))
            } else {
                tr.artist.clone()
            };

            let mut title_row = row![
                txt_med(tr.title.clone())
                    .size(14)
                    .color(if is_cur { p.accent } else { p.ink })
                    .wrapping(iced::widget::text::Wrapping::None),
            ]
            .align_y(Alignment::Center)
            .spacing(8);
            if is_cur {
                title_row = title_row.push(motion::playing_bars(app.anim_phase, app.is_playing, p.accent));
            }

            let main_btn = button(
                row![
                    cover_box(cover, 44.0, 8.0, p),
                    container(
                        column![
                            title_row,
                            txt(subtitle_txt)
                                .size(12)
                                .color(p.ink3)
                                .wrapping(iced::widget::text::Wrapping::None),
                        ]
                        .spacing(2)
                    )
                    .width(Length::Fill)
                    .clip(true),
                    txt(if tr.duration_ms > 0 {
                        format_ms(tr.duration_ms)
                    } else {
                        String::new()
                    })
                    .size(12)
                    .color(p.ink3),
                ]
                .align_y(Alignment::Center)
                .spacing(12),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(transparent_row_style(p, is_cur))
            .on_press(Message::PlayPlaylistIndex(idx));

            let more_btn = button(icons::more_vertical(14.0, p.ink3))
                .width(30)
                .height(30)
                .padding(7)
                .style(ghost_icon_style(p, false, 15.0))
                .on_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: pl_ctx.clone(),
                });

            let full_row = mouse_area(
                row![main_btn, more_btn]
                    .align_y(Alignment::Center)
                    .spacing(4)
                    .width(Length::Fill),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: pl_ctx,
            });

            rows_col = rows_col.push(container(full_row).height(ROW_H));
        }
        rows_col = rows_col.push(Space::with_height((matching.len() - last) as f32 * ROW_H));
    }

    scrollable(
        column![hero, Space::with_height(10), rows_col]
            .spacing(12)
            .padding([14, 28]),
    )
    .id(MAIN_SCROLL_ID.clone())
    .on_scroll(Message::MainScrolled)
    .style(thin_scrollbar_style(p))
    .height(Length::Fill)
    .into()
}

/// Which rows of a long list to build: the ones on screen plus a margin above and below.
/// `top` is roughly where the list starts inside the page; every row must be `row_h` tall.
pub fn visible_rows(app: &VortexApp, top: f32, row_h: f32, rows: usize) -> (usize, usize) {
    const MARGIN: f32 = 700.0;
    let count = ((app.main_height + 2.0 * MARGIN) / row_h).ceil() as usize;
    if rows <= count {
        return (0, rows);
    }
    let first = ((app.scroll_current_y - top - MARGIN) / row_h).floor().max(0.0) as usize;
    // The list can shrink while the page is scrolled far down: never end up past it.
    let first = first.min(rows - count);
    (first, first + count)
}

/// Dedicated Nuvo-style Mix Detail page (opened when clicking MIX 1 / MIX 2 on Home!)
pub fn mix_detail_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let mix = &app.mix_page;
    let all_tracks = &mix.tracks;

    let total_ms: u64 = all_tracks.iter().map(|t| t.duration_ms).sum();
    let total_min = total_ms / 60_000;
    let dur_label = if total_min >= 60 {
        format!("{} h {} min", total_min / 60, total_min % 60)
    } else if total_min > 0 {
        format!("{total_min} min")
    } else {
        "0 min".into()
    };

    let sz = 166.0_f32;
    let distinct_covers: Vec<&iced::widget::image::Handle> = all_tracks
        .iter()
        .filter_map(|t| app.cover_cache.get(&t.id))
        .take(4)
        .collect();

    let base_art: Element<'_, Message> = if mix.num == 1 && distinct_covers.len() >= 4 {
        let half = sz * 0.5;
        let q = |h: &iced::widget::image::Handle| {
            iced::widget::image(h.clone())
                .width(half)
                .height(half)
                .content_fit(iced::ContentFit::Cover)
        };
        container(
            column![
                row![q(distinct_covers[0]), q(distinct_covers[1])].spacing(0),
                row![q(distinct_covers[2]), q(distinct_covers[3])].spacing(0),
            ]
            .spacing(0),
        )
        .width(sz)
        .height(sz)
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 14.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        cover_box(distinct_covers.first().copied(), sz, 14.0, p)
    };

    let mix_cover = stack![
        base_art,
        container(Space::new(Length::Fill, Length::Fill))
            .width(sz)
            .height(sz)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.24))),
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        container(
            column![
                row![icons::vortex_logo(16.0, Color::from_rgba(1.0, 1.0, 1.0, 0.82))].padding([8, 10]),
                Space::with_height(Length::Fill),
                row![
                    txt_bold("MIX").size(22).color(Color::WHITE),
                    horizontal_space(),
                    txt_bold(format!("{}", mix.num)).size(22).color(Color::WHITE),
                ]
                .align_y(Alignment::End)
                .padding([8, 12]),
            ]
            .height(Length::Fill),
        )
        .width(sz)
        .height(sz),
    ];

    let hero = row![
        mix_cover,
        Space::with_width(22),
        column![
            txt_bold(&mix.title).size(34).color(p.ink),
            txt(format!("{}  ·  {} pistas  ·  {}", mix.subtitle, all_tracks.len(), dur_label))
                .size(13)
                .color(p.ink3),
            Space::with_height(14),
            row![
                button(
                    row![
                        icons::play(13.0, p.deep),
                        txt_semi("Reproducir todo").size(13).color(p.deep),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(7),
                )
                .padding([9, 18])
                .style(play_circle_style(p))
                .on_press(Message::PlayFromList(all_tracks.clone(), 0)),
                button(icons::shuffle(15.0, p.ink))
                    .width(36)
                    .height(36)
                    .padding(10)
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::PlayShuffled(all_tracks.clone())),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        ]
        .spacing(4)
        .width(Length::Fill),
        row![
            container(
                row![
                    icons::search(13.0, p.ink3),
                    text_input(&crate::i18n::t("Buscar en este mix"), &app.playlist_filter)
                        .on_input(Message::PlaylistFilterChanged)
                        .padding([4, 6])
                        .size(12)
                        .width(170)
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
                .spacing(6)
                .padding([3, 10]),
            )
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.07, ..p.ink })),
                border: Border {
                    color: tray_rim(p),
                    width: 1.0,
                    radius: 16.0.into(),
                },
                ..Default::default()
            }),
            button(
                row![icons::plus(13.0, p.ink), txt_med("Añadir a la cola").size(12).color(p.ink)]
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .padding([7, 14])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::EnqueueTracks(all_tracks.clone())),
        ]
        .align_y(Alignment::Center)
        .spacing(10),
    ]
    .align_y(Alignment::End);

    let q = app.playlist_filter.trim().to_lowercase();
    let mut rows_col = column![].spacing(2);
    for (idx, tr) in all_tracks.iter().enumerate() {
        if !q.is_empty()
            && !tr.title.to_lowercase().contains(&q)
            && !tr.artist.to_lowercase().contains(&q)
        {
            continue;
        }
        let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
        let cover = app.cover_cache.get(&tr.id);
        let main_btn = button(
            row![
                cover_box(cover, 44.0, 8.0, p),
                column![
                    txt_med(tr.title.clone())
                        .size(14)
                        .color(if is_cur { p.accent } else { p.ink }),
                    txt(tr.artist.clone()).size(12).color(p.ink3),
                ]
                .spacing(2)
                .width(Length::Fill),
                txt(if tr.duration_ms > 0 {
                    format_ms(tr.duration_ms)
                } else {
                    String::new()
                })
                .size(12)
                .color(p.ink3),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(transparent_row_style(p, is_cur))
        .on_press(Message::PlayFromList(all_tracks.clone(), idx));

        let more_btn = button(icons::more_vertical(14.0, p.ink3))
            .width(30)
            .height(30)
            .padding(7)
            .style(ghost_icon_style(p, false, 15.0))
            .on_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            });

        rows_col = rows_col.push(
            mouse_area(
                row![main_btn, more_btn]
                    .align_y(Alignment::Center)
                    .spacing(4)
                    .width(Length::Fill),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            }),
        );
    }

    scrollable(
        column![hero, Space::with_height(10), rows_col]
            .spacing(12)
            .padding([14, 28]),
    )
    .id(MAIN_SCROLL_ID.clone())
    .on_scroll(Message::MainScrolled)
    .style(thin_scrollbar_style(p))
    .height(Length::Fill)
    .into()
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        s.to_string()
    }
}

fn latest_artist_release<'a>(
    albums: &'a [ArtistRelease],
    singles: &'a [ArtistRelease],
) -> Option<&'a ArtistRelease> {
    // Match Nuvo's latestRelease: newest album first (keeping YouTube's newest-first order on year ties),
    // only picking a single if it is strictly newer in year or no albums exist.
    let best_album = albums.iter().fold(None::<&ArtistRelease>, |acc, r| match acc {
        None => Some(r),
        Some(b) if r.year.as_deref().unwrap_or("") > b.year.as_deref().unwrap_or("") => Some(r),
        _ => acc,
    });
    let best_single = singles.iter().fold(None::<&ArtistRelease>, |acc, r| match acc {
        None => Some(r),
        Some(b) if r.year.as_deref().unwrap_or("") > b.year.as_deref().unwrap_or("") => Some(r),
        _ => acc,
    });
    match (best_album, best_single) {
        (Some(a), Some(s)) => {
            if s.year.as_deref().unwrap_or("") > a.year.as_deref().unwrap_or("") {
                Some(s)
            } else {
                Some(a)
            }
        }
        (Some(a), None) => Some(a),
        (None, s) => s,
    }
}

/// Full-bleed Artist Hero & Discography page matching Nuvo's Artist screen (Image 4!)
pub fn artist_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let page = &app.artist_page;
    if crate::ui::tempest::ENABLED {
        let latest = latest_artist_release(&page.albums, &page.singles);
        return crate::ui::tempest::artist(app, p, latest);
    }

    let artist_plays = app
        .stats
        .top_artists
        .iter()
        .find(|(n, _, _)| n.eq_ignore_ascii_case(&page.name))
        .map(|(_, plays, _)| *plays)
        .unwrap_or(0);

    let heard_count = page
        .tracks
        .iter()
        .filter(|tr| {
            app.history.iter().any(|h| h.id == tr.id)
                || app.liked_ids.contains(&tr.id)
                || app.stats.top_tracks.iter().any(|(t, _, _)| t.id == tr.id)
        })
        .count();

    let stats_aside: Element<'_, Message> = if artist_plays > 0 {
        column![
            txt_bold(format!("{artist_plays} reproducciones")).size(13).color(p.ink),
            txt(format!(
                "Has escuchado {heard_count} de sus {} canciones principales",
                page.tracks.len()
            ))
            .size(12)
            .color(p.ink2),
        ]
        .align_x(Alignment::End)
        .spacing(3)
        .into()
    } else if let Some(ref ml) = page.monthly_listeners {
        column![
            txt_semi(ml.clone()).size(13).color(p.ink),
            txt(format!("{} canciones principales", page.tracks.len()))
                .size(12)
                .color(p.ink3),
        ]
        .align_x(Alignment::End)
        .spacing(3)
        .into()
    } else {
        column![
            txt_semi(format!("{} canciones principales", page.tracks.len()))
                .size(13)
                .color(p.ink2),
        ]
        .align_x(Alignment::End)
        .into()
    };

    // Exact Nuvo `--n-hero: clamp(390px, 35vw, 640px)` hero spacing & commanding title scale!
    let hero_h = (app.main_width * 0.35).clamp(390.0, 640.0);
    let title_sz = (app.main_width * 0.062).clamp(64.0, 118.0);
    let top_pad = (hero_h - title_sz - 146.0).max(150.0);
    let hero = container(
        column![
            Space::with_height(top_pad),
            txt_bold(&page.name).size(title_sz).color(Color::WHITE),
            Space::with_height(12),
            row![
                button(
                    row![
                        icons::play(14.0, p.deep),
                        txt_semi("Reproducir").size(13).color(p.deep),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([9, 22])
                .style(play_circle_style(p))
                .on_press(Message::PlayFromList(page.tracks.clone(), 0)),
                button(
                    row![
                        icons::shuffle(14.0, p.ink),
                        txt_med("Aleatorio").size(13).color(p.ink),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([9, 18])
                .style(subtle_button_style(p, false, 20.0))
                .on_press(Message::PlayShuffled(page.tracks.clone())),
                button(icons::plus(15.0, p.ink))
                    .width(36)
                    .height(36)
                    .padding(10)
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::EnqueueTracks(page.tracks.clone())),
                button(icons::more_dots(15.0, p.ink2))
                    .width(36)
                    .height(36)
                    .padding(10)
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::OpenSettings(SettingsTab::Youtube)),
                horizontal_space(),
                stats_aside,
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        ]
        .padding([0, 28]),
    )
    .width(Length::Fill);

    // === LEAD SECTION: Featured Latest Release (left) + Responsive 1/2-column "Canciones populares" (right) ===
    let two_cols = app.main_width >= 1560.0 && !app.artist_show_all;
    let default_limit = if two_cols { 10 } else { 6 };
    let limit = if app.artist_show_all {
        page.tracks.len()
    } else {
        default_limit.min(page.tracks.len())
    };
    let shown_tracks = &page.tracks[..limit];

    let mut songs_header = row![
        txt_bold("Canciones populares").size(20).color(p.ink),
        horizontal_space(),
    ]
    .align_y(Alignment::Center);

    if page.tracks.len() > default_limit {
        songs_header = songs_header.push(
            button(
                txt_med(if app.artist_show_all {
                    "Mostrar menos"
                } else {
                    "Mostrar todo"
                })
                .size(12)
                .color(p.ink2),
            )
            .padding([5, 10])
            .style(ghost_icon_style(p, false, 10.0))
            .on_press(Message::ToggleArtistShowAll),
        );
    }

    let mut songs_col = column![songs_header].spacing(8).width(Length::Fill);

    if app.artist_loading && page.tracks.is_empty() {
        songs_col = songs_col.push(
            txt("Cargando discografía y canciones populares desde YouTube Music…")
                .size(14)
                .color(p.ink3),
        );
    } else if page.tracks.is_empty() {
        songs_col = songs_col.push(
            txt("No se encontraron canciones para este artista.")
                .size(14)
                .color(p.ink3),
        );
    } else {
        let half = (shown_tracks.len() + 1) / 2;
        let max_title = if two_cols { 30 } else { 54 };
        let mut left_col = column![].spacing(6).width(Length::Fill);
        let mut right_col = column![].spacing(6).width(Length::Fill);

        for (idx, tr) in shown_tracks.iter().enumerate() {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let is_liked = app.liked_ids.contains(&tr.id);
            let cover = app.cover_cache.get(&tr.id);
            let play_btn = button(
                row![
                    cover_box(cover, 46.0, 8.0, p),
                    column![
                        txt_med(truncate_chars(&tr.title, max_title))
                            .size(14)
                            .color(if is_cur { p.accent } else { p.ink }),
                        txt(truncate_chars(
                            if tr.album.is_empty() {
                                &tr.artist
                            } else {
                                &tr.album
                            },
                            max_title
                        ))
                        .size(12)
                        .color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    txt(if tr.duration_ms > 0 {
                        format_ms(tr.duration_ms)
                    } else {
                        String::new()
                    })
                    .size(12)
                    .color(p.ink3),
                ]
                .align_y(Alignment::Center)
                .spacing(12),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(transparent_row_style(p, is_cur))
            .on_press(Message::PlayFromList(page.tracks.clone(), idx));

            let like_btn = button(icons::heart(
                14.5,
                if is_liked { p.accent } else { p.ink2 },
                is_liked,
            ))
            .padding([7, 8])
            .style(ghost_icon_style(p, false, 8.0))
            .on_press(Message::ToggleLike(tr.clone()));

            let queue_btn = button(icons::plus(14.5, p.ink2))
                .padding([7, 8])
                .style(ghost_icon_style(p, false, 8.0))
                .on_press(Message::EnqueueTrack(tr.clone()));

            let more_btn = button(icons::more_dots(14.0, p.ink2))
                .padding([7, 8])
                .style(ghost_icon_style(p, false, 8.0))
                .on_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: None,
                });

            let item = mouse_area(
                row![play_btn, like_btn, queue_btn, more_btn]
                    .align_y(Alignment::Center)
                    .spacing(3),
            )
            .on_right_press(Message::OpenTrackMenu {
                track: tr.clone(),
                playlist_ctx: None,
            });

            if two_cols && idx >= half {
                right_col = right_col.push(item);
            } else {
                left_col = left_col.push(item);
            }
        }
        if two_cols && shown_tracks.len() > 1 {
            songs_col = songs_col.push(row![left_col, right_col].spacing(22));
        } else {
            songs_col = songs_col.push(left_col);
        }
    }

    let lead_section: Element<'_, Message> =
        if let Some(latest) = latest_artist_release(&page.albums, &page.singles) {
            let lcov = app.entity_covers.get(&format!("rel:{}", latest.id));
            let subtitle = match &latest.year {
                Some(y) => format!("{}, {y}", latest.kind.latest_label()),
                None => latest.kind.latest_label().to_string(),
            };
            let open_msg = Message::OpenAlbum(
                latest.id.clone(),
                latest.title.clone(),
                latest.cover_url.clone(),
            );
            let latest_card = column![
                button(cover_box(lcov, 258.0, 14.0, p))
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(open_msg.clone()),
                Space::with_height(8),
                row![
                    button(
                        column![
                            txt_semi(truncate_chars(&latest.title, 25)).size(14).color(p.ink),
                            txt(subtitle).size(12).color(p.ink3),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(open_msg.clone()),
                    button(icons::play(13.0, p.ink))
                        .width(30)
                        .height(30)
                        .padding(8)
                        .style(ghost_icon_style(p, false, 15.0))
                        .on_press(open_msg),
                ]
                .align_y(Alignment::Center),
            ]
            .width(258);

            row![latest_card, Space::with_width(30), songs_col]
                .align_y(Alignment::Start)
                .width(Length::Fill)
                .into()
        } else {
            songs_col.into()
        };

    let horiz = scrollable::Direction::Horizontal(
        scrollable::Scrollbar::new()
            .width(4)
            .scroller_width(4)
            .margin(2),
    );

    let mut body = column![lead_section].spacing(26).padding([12, 28]);

    // === "Álbumes" horizontal scrollable shelf (Image 4!) ===
    if !page.albums.is_empty() {
        let mut strip = row![].spacing(16);
        for alb in &page.albums {
            let cov = app.entity_covers.get(&format!("rel:{}", alb.id));
            strip = strip.push(
                button(
                    column![
                        cover_box(cov, 166.0, 11.0, p),
                        Space::with_height(6),
                        txt_semi(truncate_chars(&alb.title, 22)).size(13).color(p.ink),
                        txt(alb.year.clone().unwrap_or_default()).size(11).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(166),
                )
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::OpenAlbum(
                    alb.id.clone(),
                    alb.title.clone(),
                    alb.cover_url.clone(),
                )),
            );
        }
        body = body.push(
            column![
                txt_bold("Álbumes").size(20).color(p.ink),
                scrollable(strip)
                    .direction(horiz)
                    .style(thin_scrollbar_style(p))
                    .width(Length::Fill),
            ]
            .spacing(12),
        );
    }

    // === "Sencillos y EP" horizontal scrollable shelf (Image 4!) ===
    if !page.singles.is_empty() {
        let mut strip = row![].spacing(16);
        for rel in &page.singles {
            let cov = app.entity_covers.get(&format!("rel:{}", rel.id));
            strip = strip.push(
                button(
                    column![
                        cover_box(cov, 166.0, 11.0, p),
                        Space::with_height(6),
                        txt_semi(truncate_chars(&rel.title, 22)).size(13).color(p.ink),
                        txt(rel.year.clone().unwrap_or_default()).size(11).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(166),
                )
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::OpenAlbum(
                    rel.id.clone(),
                    rel.title.clone(),
                    rel.cover_url.clone(),
                )),
            );
        }
        body = body.push(
            column![
                txt_bold("Sencillos y EP").size(20).color(p.ink),
                scrollable(strip)
                    .direction(horiz)
                    .style(thin_scrollbar_style(p))
                    .width(Length::Fill),
            ]
            .spacing(12),
        );
    }

    // === "Artistas similares" circular avatar horizontal shelf (Image 4!) ===
    if !page.similar.is_empty() {
        let mut strip = row![].spacing(18);
        for sim in &page.similar {
            let cov = app.circle_covers.get(&format!("sim:{}", sim.id));
            strip = strip.push(
                button(
                    column![
                        cover_box(cov, 132.0, 66.0, p),
                        Space::with_height(6),
                        txt_semi(truncate_chars(&sim.name, 18)).size(13).color(p.ink),
                    ]
                    .align_x(Alignment::Center)
                    .spacing(2)
                    .width(132),
                )
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::OpenArtist(
                    Some(sim.id.clone()),
                    sim.name.clone(),
                    sim.cover_url.clone(),
                )),
            );
        }
        body = body.push(
            column![
                txt_bold("Artistas similares").size(20).color(p.ink),
                scrollable(strip)
                    .direction(horiz)
                    .style(thin_scrollbar_style(p))
                    .width(Length::Fill),
            ]
            .spacing(12),
        );
    }

    // === "Todas las canciones" full catalog section below Similar Artists ===
    if !page.tracks.is_empty() {
        let visible_cap = if app.artist_show_all { page.tracks.len() } else { 25.min(page.tracks.len()) };
        let mut all_list = column![].spacing(4);
        for (idx, tr) in page.tracks.iter().take(visible_cap).enumerate() {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let cov = app.cover_cache.get(&tr.id);
            let liked = app.liked_ids.contains(&tr.id);
            let more_btn: Element<'_, Message> = button(icons::more_dots(14.0, p.ink2))
                .padding([7, 8])
                .style(ghost_icon_style(p, false, 8.0))
                .on_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: None,
                })
                .into();
            all_list = all_list.push(track_row(
                tr,
                cov,
                idx,
                liked,
                is_cur,
                p,
                Message::PlayFromList(page.tracks.clone(), idx),
                Some(more_btn),
            ));
        }
        if page.tracks.len() > visible_cap {
            let rem = page.tracks.len() - visible_cap;
            all_list = all_list.push(
                container(
                    button(
                        txt_semi(format!("Mostrar las {rem} canciones restantes"))
                            .size(12.5)
                            .color(p.ink),
                    )
                    .padding([8, 18])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::ToggleArtistShowAll),
                )
                .padding([8, 0])
                .center_x(Length::Fill)
                .width(Length::Fill),
            );
        }

        body = body.push(
            column![
                row![
                    txt_bold("Todas las canciones").size(20).color(p.ink),
                    txt(format!("· {}", page.tracks.len())).size(13).color(p.ink3),
                    horizontal_space(),
                    button(
                        row![
                            icons::play(11.0, p.on_accent),
                            txt_semi("Reproducir todo").size(12).color(p.on_accent),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(6),
                    )
                    .padding([6, 14])
                    .style(accent_button_style(p, 14.0))
                    .on_press(Message::PlayFromList(page.tracks.clone(), 0)),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
                all_list,
            ]
            .spacing(12),
        );
    }

    body = body.push(Space::with_height(18));

    scrollable(column![hero, body].spacing(10))
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

/// Dedicated Nuvo-style Album / Single Detail page (when clicking any album or single!)
pub fn album_detail_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let alb = &app.album_page;
    let cov = app
        .entity_covers
        .get(&format!("rel:{}", alb.id))
        .or_else(|| alb.tracks.first().and_then(|t| app.cover_cache.get(&t.id)));

    let total_ms: u64 = alb.tracks.iter().map(|t| t.duration_ms).sum();
    let total_min = total_ms / 60_000;
    let meta = match &alb.year {
        Some(y) if total_min > 0 => format!("{} · {y} · {} pistas · {total_min} min", alb.artist, alb.tracks.len()),
        Some(y) => format!("{} · {y} · {} pistas", alb.artist, alb.tracks.len()),
        None => format!("{} · {} pistas", alb.artist, alb.tracks.len()),
    };

    let hero = row![
        cover_box(cov, 168.0, 14.0, p),
        Space::with_width(24),
        column![
            txt("Álbum").size(12).color(p.ink3),
            txt_bold(&alb.title).size(34).color(p.ink),
            button(txt_med(meta).size(13).color(p.ink2))
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::OpenArtist(None, alb.artist.clone(), None)),
            Space::with_height(12),
            row![
                button(
                    row![
                        icons::play(13.0, p.deep),
                        txt_semi("Reproducir todo").size(13).color(p.deep),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([9, 20])
                .style(play_circle_style(p))
                .on_press(Message::PlayFromList(alb.tracks.clone(), 0)),
                button(icons::shuffle(15.0, p.ink))
                    .width(36)
                    .height(36)
                    .padding(10)
                    .style(subtle_button_style(p, false, 18.0))
                    .on_press(Message::PlayShuffled(alb.tracks.clone())),
                button(
                    row![icons::plus(13.0, p.ink2), txt_med("Añadir a la cola").size(12).color(p.ink2)]
                        .align_y(Alignment::Center)
                        .spacing(6),
                )
                .padding([8, 14])
                .style(subtle_button_style(p, false, 16.0))
                .on_press(Message::EnqueueTracks(alb.tracks.clone())),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(4)
        .width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    let mut rows_col = column![].spacing(4);
    if app.album_loading && alb.tracks.is_empty() {
        rows_col = rows_col.push(txt("Cargando pistas del álbum…").size(14).color(p.ink3));
    } else {
        for (idx, tr) in alb.tracks.iter().enumerate() {
            let is_cur = app.current_track().map(|c| c.id == tr.id).unwrap_or(false);
            let tcov = app.cover_cache.get(&tr.id).or(cov);
            let row_btn = button(
                row![
                    txt(format!("{:>2}", idx + 1)).size(12).color(p.ink3).width(24),
                    cover_box(tcov, 42.0, 8.0, p),
                    column![
                        txt_med(&tr.title).size(14).color(if is_cur { p.accent } else { p.ink }),
                        txt(&tr.artist).size(12).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    txt(if tr.duration_ms > 0 { format_ms(tr.duration_ms) } else { String::new() })
                        .size(12)
                        .color(p.ink3),
                ]
                .align_y(Alignment::Center)
                .spacing(12),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(transparent_row_style(p, is_cur))
            .on_press(Message::PlayFromList(alb.tracks.clone(), idx));

            rows_col = rows_col.push(
                mouse_area(row_btn).on_right_press(Message::OpenTrackMenu {
                    track: tr.clone(),
                    playlist_ctx: None,
                }),
            );
        }
    }

    scrollable(
        column![hero, Space::with_height(12), rows_col]
            .spacing(10)
            .padding([18, 28]),
    )
    .id(MAIN_SCROLL_ID.clone())
    .on_scroll(Message::MainScrolled)
    .style(thin_scrollbar_style(p))
    .height(Length::Fill)
    .into()
}

/// Floating Nuvo-style Ctrl+K Command Palette search overlay directly beneath the top search bar!
pub fn search_palette_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    if crate::ui::tempest::ENABLED {
        return crate::ui::tempest::popup(app, p);
    }
    let q = app.search_query.trim();
    let q_low = q.to_lowercase();

    let keycap = |label: &'static str| {
        container(txt_med(label).size(11).color(p.ink2))
            .padding([3, 8])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
                border: Border {
                    color: Color { a: 0.12, ..p.ink },
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            })
    };

    // === EMPTY-QUERY STATE (Image 2!): "Recientes" pills + "Sugerencias" command rows + shortcut badges ===
    if q.is_empty() {
        // Build recent chips from saved recent_searches, or seed from user's top artists/history so it's alive!
        let mut recents: Vec<RecentSearchItem> = app.config.recent_searches.clone();
        if recents.is_empty() {
            for (art, _, _) in app.stats.top_artists.iter().take(2) {
                recents.push(RecentSearchItem {
                    kind: "artist".into(),
                    label: art.clone(),
                    id: None,
                    cover_url: None,
                });
            }
            for tr in app.history.iter().take(2) {
                if !recents.iter().any(|r| r.label.eq_ignore_ascii_case(&tr.title)) {
                    recents.push(RecentSearchItem {
                        kind: "track".into(),
                        label: tr.title.clone(),
                        id: None,
                        cover_url: tr.cover_url.clone(),
                    });
                }
            }
        }

        let mut body = column![].spacing(6).padding([14, 18]);

        if !recents.is_empty() {
            let mut chips = row![txt_med("Recientes").size(12).color(p.ink3)]
                .align_y(Alignment::Center)
                .spacing(8);
            for item in recents.into_iter().take(4) {
                let icon: Element<'_, Message> = if item.kind == "artist" {
                    icons::user(12.0, p.ink2).into()
                } else {
                    icons::music_note(12.0, p.ink2).into()
                };
                let lbl = truncate_chars(&item.label, 18);
                chips = chips.push(
                    button(
                        row![icon, txt_med(lbl).size(12).color(p.ink)]
                            .align_y(Alignment::Center)
                            .spacing(6),
                    )
                    .padding([5, 12])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::ClickRecentSearch(item)),
                );
            }
            body = body.push(chips).push(Space::with_height(8));
        }

        let sug_row = |label: &'static str, keys: Element<'a, Message>, msg: Message| -> Element<'a, Message> {
            button(
                row![txt_med(label).size(14).color(p.ink), horizontal_space(), keys]
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 8])
            .style(transparent_row_style(p, false))
            .on_press(msg)
            .into()
        };

        body = body
            .push(txt_med("Sugerencias").size(12).color(p.ink3))
            .push(Space::with_height(2))
            .push(sug_row(
                "Reproducir o pausar",
                keycap("Space").into(),
                Message::TogglePlayPause,
            ))
            .push(sug_row(
                "Mostrar letras",
                keycap("F").into(),
                Message::Navigate(Screen::Lyrics),
            ))
            .push(sug_row(
                "Buscar",
                keycap("/").into(),
                Message::FocusSearch,
            ))
            .push(sug_row(
                "Siguiente canción",
                row![keycap("Ctrl"), keycap("→")].spacing(4).into(),
                Message::NextTrack,
            ))
            .push(sug_row(
                "Ajustes",
                Space::with_width(0).into(),
                Message::OpenSettings(SettingsTab::Language),
            ));

        let hint_bar = container(
            row![
                txt_semi("Enter").size(11).color(p.ink),
                txt("abrir").size(11).color(p.ink3),
                Space::with_width(12),
                txt_semi("Shift Enter").size(11).color(p.ink),
                txt("añadir a la cola").size(11).color(p.ink3),
                Space::with_width(12),
                txt_semi("Tab").size(11).color(p.ink),
                txt("siguiente sección").size(11).color(p.ink3),
                horizontal_space(),
                txt_semi("Esc").size(11).color(p.ink),
                txt("cerrar").size(11).color(p.ink3),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([9, 18])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.22))),
            border: Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_left: 16.0,
                    bottom_right: 16.0,
                },
                ..Default::default()
            },
            ..Default::default()
        });

        let panel = container(column![body, hint_bar].spacing(0))
            .width(640)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(popover_bg(p))),
                border: Border {
                    color: panel_rim(p),
                    width: 1.0,
                    radius: 16.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                    offset: iced::Vector::new(0.0, 18.0),
                    blur_radius: 42.0,
                },
                ..Default::default()
            });

        let click_away = mouse_area(
            container(Space::new(Length::Fill, Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                    ..Default::default()
                }),
        )
        .on_press(Message::ClosePalette);

        let positioned = container(mouse_area(panel).on_press(Message::Noop))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(iced::Padding {
                top: 6.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });

        return AnimatedPop::new(
            column![
                Space::with_height(52),
                stack![click_away, positioned]
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
            app.palette_anim,
            -10.0,
        )
        .into();
    }

    // Filter tabs across top of right pane ("Todo | Canciones | Artistas | Álbumes | Playlists")
    let ftab = |label: &'static str, f: PaletteFilter| {
        let active = app.palette_filter == f;
        button(text(label).size(12).color(if active { p.ink } else { p.ink3 }))
            .padding([5, 11])
            .style(subtle_button_style(p, active, 14.0))
            .on_press(Message::SetPaletteFilter(f))
    };
    let tabs_row = row![
        ftab("Todo", PaletteFilter::All),
        ftab("Canciones", PaletteFilter::Songs),
        ftab("Artistas", PaletteFilter::Artists),
        ftab("Álbumes", PaletteFilter::Albums),
        ftab("Playlists", PaletteFilter::Playlists),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    // === LEFT COLUMN: "Acciones" + "Mejor resultado" card ===
    let mut left_col = column![
        txt_med("Acciones").size(11).color(p.ink3),
        button(txt("Ajustes: Ecualizador").size(12).color(p.ink2))
            .width(Length::Fill)
            .padding([5, 8])
            .style(transparent_row_style(p, false))
            .on_press(Message::OpenSettings(SettingsTab::Sound)),
        button(txt("Ajustes: Temas y colores").size(12).color(p.ink2))
            .width(Length::Fill)
            .padding([5, 8])
            .style(transparent_row_style(p, false))
            .on_press(Message::OpenSettings(SettingsTab::Theme)),
        button(txt("Añadir carpeta local").size(12).color(p.ink2))
            .width(Length::Fill)
            .padding([5, 8])
            .style(transparent_row_style(p, false))
            .on_press(Message::PickLocalFolder),
        button(txt("Importar playlist").size(12).color(p.ink2))
            .width(Length::Fill)
            .padding([5, 8])
            .style(transparent_row_style(p, false))
            .on_press(Message::OpenImportModal),
    ]
    .spacing(3)
    .width(210);

    // "Mejor resultado" card — when filtering by Songs, showcase the #1 ranked song cleanly!
    let top_ent_opt = if app.palette_filter == PaletteFilter::Songs {
        None
    } else {
        app.search_top_entity.as_ref()
    };
    if let Some(top) = top_ent_opt {
        let cov = app
            .entity_covers
            .get(&top.id)
            .or_else(|| app.search_results.first().and_then(|t| app.cover_cache.get(&t.id)));
        let open_msg = if top.kind == SearchEntityKind::Artist {
            Message::OpenArtist(Some(top.id.clone()), top.title.clone(), top.cover_url.clone())
        } else {
            Message::OpenFullSearch
        };
        let top_card = container(
            column![
                button(
                    column![
                        cover_box(cov, 74.0, 37.0, p),
                        Space::with_height(8),
                        txt_bold(&top.title).size(18).color(p.ink),
                        txt(top.kind.label()).size(11).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(open_msg.clone()),
                Space::with_height(10),
                row![
                    button(
                        row![icons::play(11.0, p.deep), txt_med("Reproducir").size(12).color(p.deep)]
                            .align_y(Alignment::Center)
                            .spacing(5),
                    )
                    .padding([6, 13])
                    .style(play_circle_style(p))
                    .on_press(Message::PlayArtistTop(top.title.clone())),
                    button(txt_med("Abrir").size(12).color(p.ink))
                        .padding([6, 12])
                        .style(subtle_button_style(p, false, 16.0))
                        .on_press(open_msg),
                ]
                .spacing(6),
            ]
            .spacing(2),
        )
        .padding(14)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            border: Border {
                color: Color { a: 0.11, ..p.ink },
                width: 1.0,
                radius: 14.0.into(),
            },
            ..Default::default()
        });
        left_col = left_col
            .push(Space::with_height(10))
            .push(txt_med("Mejor resultado").size(11).color(p.ink3))
            .push(top_card);
    } else if let Some(first_song) = app.search_results.first() {
        let cov = app.cover_cache.get(&first_song.id);
        let open_art = Message::OpenArtist(
            None,
            first_song.artist.clone(),
            first_song.cover_url.clone(),
        );
        let top_card = container(
            column![
                button(
                    column![
                        cover_box(cov, 74.0, 10.0, p),
                        Space::with_height(8),
                        txt_bold(&first_song.title).size(16).color(p.ink),
                        txt(&first_song.artist).size(11).color(p.ink3),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(open_art.clone()),
                Space::with_height(10),
                row![
                    button(
                        row![icons::play(11.0, p.deep), txt_med("Reproducir").size(12).color(p.deep)]
                            .align_y(Alignment::Center)
                            .spacing(5),
                    )
                    .padding([6, 13])
                    .style(play_circle_style(p))
                    .on_press(Message::PlayFromList(app.search_results.clone(), 0)),
                    button(txt_med("Abrir").size(12).color(p.ink))
                        .padding([6, 12])
                        .style(subtle_button_style(p, false, 16.0))
                        .on_press(open_art),
                ]
                .spacing(6),
            ]
            .spacing(2),
        )
        .padding(14)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            border: Border {
                color: Color { a: 0.10, ..p.ink },
                width: 1.0,
                radius: 14.0.into(),
            },
            ..Default::default()
        });
        left_col = left_col
            .push(Space::with_height(10))
            .push(txt("Mejor resultado").size(11).color(p.ink3))
            .push(top_card);
    }

    // === RIGHT COLUMN: Songs + "Artistas, álbumes y playlists" + "Todos los resultados" ===
    let mut right_col = column![tabs_row, Space::with_height(6)].spacing(4).width(Length::Fill);

    if q.len() < 2 {
        right_col = right_col.push(
            txt("Escribe para buscar canciones, artistas, álbumes o pega un enlace…")
                .size(13)
                .color(p.ink3),
        );
    } else if app.searching && app.search_results.is_empty() && app.search_entities.is_empty() {
        right_col = right_col.push(txt("Buscando en YouTube Music y SoundCloud…").size(13).color(p.ink3));
    } else {
        let show_songs = matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Songs);
        let song_limit = if app.palette_filter == PaletteFilter::Songs { 7 } else { 4 };

        if show_songs {
            for (idx, tr) in app.search_results.iter().take(song_limit).enumerate() {
                let cov = app.cover_cache.get(&tr.id);
                let artist_line = if tr.source == crate::api::TrackSource::SoundCloud {
                    format!("{} · SoundCloud", tr.artist)
                } else {
                    tr.artist.clone()
                };
                let song_btn = button(
                    row![
                        cover_box(cov, 36.0, 7.0, p),
                        column![
                            txt_med(&tr.title).size(13).color(p.ink),
                            txt(artist_line).size(11).color(p.ink3),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        text(if tr.duration_ms > 0 {
                            format_ms(tr.duration_ms)
                        } else {
                            String::new()
                        })
                        .size(11)
                        .color(p.ink3),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .style(transparent_row_style(p, false))
                .on_press(Message::PlayFromList(app.search_results.clone(), idx));

                right_col = right_col.push(
                    mouse_area(song_btn).on_right_press(Message::OpenTrackMenu {
                        track: tr.clone(),
                        playlist_ctx: None,
                    }),
                );
            }
        }

        let show_ents = !matches!(app.palette_filter, PaletteFilter::Songs);
        if show_ents {
            let mut ent_rows: Vec<Element<'_, Message>> = Vec::new();

            // Matching user playlists first (like "ado · Playlist")
            if matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Playlists) {
                for pl in &app.playlists {
                    if pl.title.to_lowercase().contains(&q_low) {
                        ent_rows.push(
                            button(
                                row![
                                    cover_box(None, 32.0, 6.0, p),
                                    column![
                                        txt(&pl.title).size(13).color(p.ink),
                                        text(format!("Playlist · {} pistas", pl.track_count))
                                            .size(11)
                                            .color(p.ink3),
                                    ]
                                    .spacing(1)
                                    .width(Length::Fill),
                                ]
                                .align_y(Alignment::Center)
                                .spacing(10),
                            )
                            .width(Length::Fill)
                            .padding([4, 8])
                            .style(transparent_row_style(p, false))
                            .on_press(Message::OpenPlaylist(pl.id.clone()))
                            .into(),
                        );
                    }
                }
            }

            // Matching YouTube Music entities (Artists, Albums, Playlists)
            for ent in &app.search_entities {
                let keep = match app.palette_filter {
                    PaletteFilter::All => true,
                    PaletteFilter::Artists => ent.kind == SearchEntityKind::Artist,
                    PaletteFilter::Albums => ent.kind == SearchEntityKind::Album,
                    PaletteFilter::Playlists => ent.kind == SearchEntityKind::Playlist,
                    PaletteFilter::Songs => false,
                };
                if !keep {
                    continue;
                }
                if ent_rows.len() >= 4 {
                    break;
                }
                let cov = app.entity_covers.get(&ent.id);
                let msg = match ent.kind {
                    SearchEntityKind::Artist => {
                        Message::OpenArtist(Some(ent.id.clone()), ent.title.clone(), ent.cover_url.clone())
                    }
                    SearchEntityKind::Album => {
                        Message::OpenAlbum(ent.id.clone(), ent.title.clone(), ent.cover_url.clone())
                    }
                    SearchEntityKind::Playlist => Message::OpenFullSearch,
                };
                ent_rows.push(
                    button(
                        row![
                            cover_box(cov, 32.0, if ent.kind == SearchEntityKind::Artist { 16.0 } else { 6.0 }, p),
                            column![
                                txt_med(&ent.title).size(13).color(p.ink),
                                txt(ent.kind.label()).size(11).color(p.ink3),
                            ]
                            .spacing(1)
                            .width(Length::Fill),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(transparent_row_style(p, false))
                    .on_press(msg)
                    .into(),
                );
            }

            if !ent_rows.is_empty() {
                right_col = right_col
                    .push(Space::with_height(6))
                    .push(txt("Artistas, álbumes y playlists").size(11).color(p.ink3));
                for r in ent_rows {
                    right_col = right_col.push(r);
                }
            }
        }

        // Footer link: "Todos los resultados para "ado"  →"
        right_col = right_col.push(Space::with_height(6)).push(
            button(
                row![
                    txt(format!("Todos los resultados para «{q}»")).size(12).color(p.ink),
                    horizontal_space(),
                    icons::chevron_right(14.0, p.ink2),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(transparent_row_style(p, false))
            .on_press(Message::OpenFullSearch),
        );
    }

    let hint_bar = container(
        row![
            text("Enter").size(11).color(p.ink),
            txt("abrir").size(11).color(p.ink3),
            Space::with_width(12),
            text("Tab").size(11).color(p.ink),
            txt("siguiente filtro").size(11).color(p.ink3),
            horizontal_space(),
            text("Esc").size(11).color(p.ink),
            txt("cerrar").size(11).color(p.ink3),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([8, 16])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color { a: 0.25, ..p.deep })),
        border: Border {
            color: Color { a: 0.08, ..p.ink },
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_left: 16.0,
                bottom_right: 16.0,
            },
        },
        ..Default::default()
    });

    let panel = container(
        column![
            row![left_col, right_col]
                .spacing(16)
                .padding([14, 16]),
            hint_bar,
        ]
        .spacing(0),
    )
    .width(640)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(popover_bg(p))),
        border: Border {
            color: panel_rim(p),
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
            offset: iced::Vector::new(0.0, 18.0),
            blur_radius: 42.0,
        },
        ..Default::default()
    });

    // Dimmed click-away backdrop beneath the top bar so underlying text never bleeds through
    let click_away = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                ..Default::default()
            }),
    )
    .on_press(Message::ClosePalette);

    let positioned_panel = container(mouse_area(panel).on_press(Message::Noop))
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding(iced::Padding {
            top: 6.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

    AnimatedPop::new(
        column![
            Space::with_height(52),
            stack![click_away, positioned_panel]
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
        app.palette_anim,
        -10.0,
    )
    .into()
}

fn kpi_card<'a>(label: &'a str, val: String, p: Palette) -> Element<'a, Message> {
    container(
        column![
            text(label).size(12).color(p.ink3),
            txt_bold(val).size(24).color(p.accent),
        ]
        .spacing(4),
    )
    .padding(16)
    .width(Length::Fill)
    .style(glass_card_style(p))
    .into()
}

pub fn lyrics_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let left_col: Element<'_, Message> = if let Some(tr) = app.current_track() {
        let cover = app.current_cover.as_ref().or_else(|| app.cover_cache.get(&tr.id));
        column![
            Space::with_height(24),
            if crate::ui::tempest::ENABLED {
                crate::ui::tempest::disc(app, p, 280.0)
            } else {
                cover_box(cover, 240.0, 18.0, p).into()
            },
            Space::with_height(16),
            txt_bold(&tr.title).size(if crate::ui::tempest::ENABLED { 26 } else { 20 }).color(p.ink),
            txt(&tr.artist).size(14).color(p.ink2),
            Space::with_height(12),
            button(
                row![icons::refresh(14.0, p.ink2), txt("Recargar letra").size(12).color(p.ink2)]
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .padding([8, 14])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::ReloadLyrics),
            Space::with_height(8),
            button(
                row![icons::lyrics(14.0, p.on_accent), txt_semi("Pantalla completa").size(12.5).color(p.on_accent)]
                    .align_y(Alignment::Center)
                    .spacing(7),
            )
            .padding([9, 16])
            .style(accent_button_style(p, 16.0))
            .on_press(Message::ToggleFullscreenLyrics),
        ]
        .align_x(Alignment::Center)
        .width(290)
        .into()
    } else {
        column![
            Space::with_height(40),
            icons::lyrics(48.0, p.accent),
            Space::with_height(12),
            txt_bold("Letras sincronizadas").size(20).color(p.ink),
        ]
        .align_x(Alignment::Center)
        .width(290)
        .into()
    };

    let active_idx = app.active_lyric_index();

    let mut lines_col = column![].spacing(14).padding([24, 16]);
    if app.lyrics_loading {
        lines_col = lines_col.push(txt("Buscando letra sincronizada…").size(18).color(p.ink3));
    } else if app.lyrics.is_empty() {
        lines_col = lines_col.push(
            text(if app.current_track().is_some() {
                "No se encontró letra para esta canción."
            } else {
                "Reproduce una canción para ver su letra aquí."
            })
            .size(18)
            .color(p.ink3),
        );
    } else {
        for (i, line) in app.lyrics.iter().enumerate() {
            let dist = ((i as f32) - app.lyrics_scroll_pos).abs();
            let focus = (1.0 - dist).clamp(0.0, 1.0);
            let eased = focus * focus * (3.0 - 2.0 * focus);
            let is_active = active_idx == Some(i) || eased > 0.55;
            let col = Color {
                r: p.ink3.r + (p.ink.r - p.ink3.r) * eased,
                g: p.ink3.g + (p.ink.g - p.ink3.g) * eased,
                b: p.ink3.b + (p.ink.b - p.ink3.b) * eased,
                a: 0.48 + 0.52 * eased,
            };
            let sz = ((19.0 + 7.5 * eased) * app.config.lyrics_scale).round() as u16;
            let el: Element<'_, Message> = if let Some(ts) = line.time_ms {
                button(
                    if is_active {
                        txt_bold(&line.text)
                    } else {
                        txt(&line.text)
                    }
                    .size(sz)
                    .color(col),
                )
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered);
                    let bg_a = if eased > 0.04 {
                        eased * 0.14
                    } else if hov {
                        0.08
                    } else {
                        0.0
                    };
                    button::Style {
                        background: if bg_a > 0.005 {
                            Some(Background::Color(Color { a: bg_a, ..p.accent }))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        text_color: col,
                        ..Default::default()
                    }
                })
                .padding([5, 12])
                .on_press(Message::Seek(ts as f32))
                .into()
            } else {
                txt(&line.text).size(19).color(p.ink2).into()
            };
            lines_col = lines_col.push(el);
        }
        lines_col = lines_col.push(Space::with_height(220));
    }

    row![
        left_col,
        container(
            scrollable(lines_col)
                .id(MAIN_SCROLL_ID.clone())
                .on_scroll(Message::MainScrolled)
                .style(thin_scrollbar_style(p))
                .height(Length::Fill)
        )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(16)
            .style(glass_card_style(p)),
    ]
    .spacing(22)
    .padding([16, 28])
    .height(Length::Fill)
    .into()
}

/// Immersive Full-Screen Karaoke / 2nd-Monitor Synced Lyrics Stage over the live bass-reactive aurora
pub fn fullscreen_lyrics_overlay(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let top_bar = mouse_area(
        row![
            row![
                icons::vortex_logo(22.0, p.accent),
                txt_bold("Vortex").size(14).color(p.ink),
                txt("· Modo Letras").size(13).color(p.ink3),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            Space::with_width(Length::Fill),
            button(
                txt_med("Salir (Esc)").size(12.5).color(p.ink),
            )
            .padding([8, 16])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::ToggleFullscreenLyrics),
        ]
        .padding([16, 28])
        .align_y(Alignment::Center),
    )
    .on_press(Message::WindowDrag);

    let dur_ms = app
        .duration_ms
        .or_else(|| app.current_track().map(|t| t.duration_ms).filter(|&d| d > 0))
        .unwrap_or(1)
        .max(1);
    let pos_ms = app.position_ms.min(dur_ms);

    let left_stage: Element<'_, Message> = if let Some(tr) = app.current_track() {
        let cover = app.current_cover.as_ref().or_else(|| app.cover_cache.get(&tr.id));
        let liked = app.is_liked(&tr.id);
        column![
            cover_box(cover, 286.0, 24.0, p),
            Space::with_height(20),
            txt_bold(&tr.title).size(24).color(p.ink),
            txt_med(&tr.artist).size(15).color(p.accent),
            Space::with_height(16),
            slider(0.0_f32..=(dur_ms as f32), pos_ms as f32, Message::Seek)
                .width(Length::Fixed(286.0)),
            row![
                txt(format_ms(pos_ms)).size(11.5).color(p.ink3),
                Space::with_width(Length::Fill),
                txt(format_ms(dur_ms)).size(11.5).color(p.ink3),
            ]
            .width(Length::Fixed(286.0)),
            Space::with_height(14),
            row![
                button(icons::heart(16.0, if liked { p.accent } else { p.ink2 }, liked))
                    .width(40)
                    .height(40)
                    .padding(10)
                    .style(subtle_button_style(p, liked, 20.0))
                    .on_press(Message::ToggleLike(tr.clone())),
                button(icons::prev(18.0, p.ink))
                    .width(44)
                    .height(44)
                    .padding(12)
                    .style(subtle_button_style(p, false, 22.0))
                    .on_press(Message::PrevTrack),
                button(if app.is_playing {
                    icons::pause(22.0, p.on_accent)
                } else {
                    icons::play(22.0, p.on_accent)
                })
                .width(56)
                .height(56)
                .padding(16)
                .style(accent_button_style(p, 28.0))
                .on_press(Message::TogglePlayPause),
                button(icons::next(18.0, p.ink))
                    .width(44)
                    .height(44)
                    .padding(12)
                    .style(subtle_button_style(p, false, 22.0))
                    .on_press(Message::NextTrack),
                button(icons::refresh(15.0, p.ink2))
                    .width(40)
                    .height(40)
                    .padding(10)
                    .style(subtle_button_style(p, false, 20.0))
                    .on_press(Message::ReloadLyrics),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .align_x(Alignment::Center)
        .width(Length::Fixed(340.0))
        .into()
    } else {
        column![
            icons::lyrics(56.0, p.accent),
            Space::with_height(14),
            txt_bold("Modo Letras").size(24).color(p.ink),
        ]
        .align_x(Alignment::Center)
        .width(Length::Fixed(340.0))
        .into()
    };

    // Auto-centered sliding karaoke window so the active lyric ALWAYS stays dead-center!
    let has_synced = app.lyrics.iter().any(|l| l.time_ms.is_some());
    let active_idx = app
        .lyrics
        .iter()
        .enumerate()
        .rev()
        .find(|(_, l)| l.time_ms.is_some_and(|t| t <= app.position_ms + 220))
        .map(|(i, _)| i);

    let lyrics_stage: Element<'_, Message> = if app.lyrics_loading {
        container(txt_semi("Buscando letra sincronizada…").size(22).color(p.ink2))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    } else if app.lyrics.is_empty() {
        container(
            txt_semi(if app.current_track().is_some() {
                "No se encontró letra para esta canción."
            } else {
                "Reproduce una canción para iniciar el modo letras."
            })
            .size(22)
            .color(p.ink3),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else if has_synced {
        let pos = app.lyrics_scroll_pos.clamp(0.0, (app.lyrics.len().saturating_sub(1)) as f32);
        let base = pos.floor() as usize;
        let frac = pos - pos.floor();
        let start = base.saturating_sub(2);
        let end = (base + 6).min(app.lyrics.len());

        // Smooth vertical glide offset so the entire lyric column slides gracefully upward between verses!
        let glide_top = ((1.0 - frac) * 44.0).max(0.0);
        let mut col = column![Space::with_height(glide_top)]
            .spacing(16)
            .width(Length::Fill);

        for i in start..end {
            let line = &app.lyrics[i];
            let dist = ((i as f32) - pos).abs();
            let focus = (1.0 - dist).clamp(0.0, 1.0);
            let eased = focus * focus * (3.0 - 2.0 * focus);
            let near = (1.0 - (dist * 0.45)).clamp(0.0, 1.0);

            let alpha = 0.28 + 0.72 * (eased * 0.75 + near * 0.25);
            let col_txt = Color {
                r: p.ink2.r + (1.0 - p.ink2.r) * eased,
                g: p.ink2.g + (1.0 - p.ink2.g) * eased,
                b: p.ink2.b + (1.0 - p.ink2.b) * eased,
                a: alpha.clamp(0.24, 1.0),
            };
            let base_sz = 19.0 + 15.0 * eased + 3.0 * near;
            let sz = (base_sz * app.config.lyrics_scale).round() as u16;
            let pad_v = (4.0 + 7.0 * eased).round() as u16;
            let text_el = if eased > 0.45 {
                txt_bold(&line.text).size(sz).color(col_txt)
            } else {
                txt_med(&line.text).size(sz).color(col_txt)
            };

            let item: Element<'_, Message> = if let Some(ts) = line.time_ms {
                button(text_el)
                    .padding([pad_v, 18])
                    .style(move |_, status| {
                        let hov = matches!(status, button::Status::Hovered);
                        let bg_a = (eased * 0.17).max(if hov { 0.08 } else { 0.0 });
                        button::Style {
                            background: if bg_a > 0.005 {
                                Some(Background::Color(Color { a: bg_a, ..p.accent }))
                            } else {
                                None
                            },
                            border: Border {
                                radius: 16.0.into(),
                                color: Color {
                                    a: eased * 0.38,
                                    ..p.accent
                                },
                                width: if eased > 0.08 { 1.0 } else { 0.0 },
                            },
                            text_color: col_txt,
                            ..Default::default()
                        }
                    })
                    .on_press(Message::Seek(ts as f32))
                    .into()
            } else {
                container(text_el).padding([pad_v, 18]).into()
            };
            col = col.push(item);
        }

        container(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .clip(true)
            .padding([16, 28])
            .into()
    } else {
        let mut col = column![].spacing(14).padding([24, 24]);
        for line in &app.lyrics {
            col = col.push(txt_med(&line.text).size(22).color(p.ink));
        }
        scrollable(col)
            .style(thin_scrollbar_style(p))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    let stage = row![
        container(left_stage)
            .height(Length::Fill)
            .align_y(Alignment::Center),
        lyrics_stage,
    ]
    .spacing(42)
    .padding([12, 48])
    .height(Length::Fill);

    container(column![top_bar, stage].height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.28, ..p.deep })),
            ..Default::default()
        })
        .into()
}

pub fn eq_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let top = row![
        column![
            txt_bold("Ecualizador de 10 bandas").size(28).color(p.ink),
            txt("Diez bandas DSP biquad nativas en Rust sobre espectro en vivo").size(13).color(p.ink3),
        ]
        .spacing(4),
        horizontal_space(),
        button(text(if app.config.eq_enabled { "Activado" } else { "Desactivado" }).size(13))
            .padding([8, 16])
            .style(toggle_accent_button_style(p, app.config.eq_enabled, 16.0))
            .on_press(Message::ToggleEq),
        button(txt("Restablecer").size(13))
            .padding([8, 14])
            .style(subtle_button_style(p, false, 16.0))
            .on_press(Message::ApplyEqPreset("Plano".into(), [0.0; 10])),
    ]
    .align_y(Alignment::Center)
    .spacing(10);

    let mut preset_rows = column![txt_semi("Preajustes").size(14).color(p.ink2)].spacing(8);
    for chunk in EQ_PRESETS.chunks(6) {
        let mut r = row![].spacing(8);
        for &(name, bands) in chunk {
            let active = app.config.eq_preset == name;
            r = r.push(
                button(text(name).size(12))
                    .padding([7, 12])
                    .style(subtle_button_style(p, active, 14.0))
                    .on_press(Message::ApplyEqPreset(name.to_string(), bands)),
            );
        }
        preset_rows = preset_rows.push(r);
    }

    let spectrum = canvas(SpectrumCanvas {
        palette: p,
        bands: app.config.eq_bands,
        enabled: app.config.eq_enabled,
        playing: app.is_playing,
        phase: app.anim_phase,
    })
    .width(Length::Fill)
    .height(110);

    let mut sliders_row = row![].spacing(16).align_y(Alignment::Center);
    for i in 0..10 {
        let db = app.config.eq_bands[i];
        sliders_row = sliders_row.push(
            column![
                text(format!("{:+.1} dB", db)).size(11).color(p.accent),
                vertical_slider(-12.0_f32..=12.0_f32, db, move |v| Message::SetEqBand(i, v))
                    .step(0.5_f32)
                    .height(170),
                text(EQ_LABELS[i]).size(12).color(p.ink2),
            ]
            .align_x(Alignment::Center)
            .spacing(8)
            .width(Length::Fill),
        );
    }

    let speed_box = container(
        row![
            column![
                txt_semi("Velocidad y tono").size(15).color(p.ink),
                text(format!("{:.2}× (slowed / normal / nightcore)", app.config.speed))
                    .size(12)
                    .color(p.ink3),
            ]
            .spacing(3),
            horizontal_space(),
            slider(0.5_f32..=1.75_f32, app.config.speed, Message::SetSpeed)
                .step(0.05_f32)
                .width(240),
            button(text("1.0×").size(12))
                .padding([6, 12])
                .style(subtle_button_style(p, (app.config.speed - 1.0).abs() < 0.01, 14.0))
                .on_press(Message::SetSpeed(1.0)),
        ]
        .align_y(Alignment::Center)
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(glass_card_style(p));

    let content = column![
        top,
        container(preset_rows).padding(16).width(Length::Fill).style(glass_card_style(p)),
        container(column![spectrum, Space::with_height(10), sliders_row])
            .padding(20)
            .width(Length::Fill)
            .style(glass_card_style(p)),
        speed_box,
    ]
    .spacing(16)
    .padding([16, 28]);

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}


pub fn themes_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let header = row![
        column![
            txt_bold("Tema").size(28).color(p.ink),
            txt("Estilos visuales (Liquid Glass, Glow, OLED), modo claro/oscuro y 27 paletas de color")
                .size(13)
                .color(p.ink3),
        ]
        .spacing(4),
        horizontal_space(),
        button(
            row![icons::moon(14.0, if app.config.mode == ThemeMode::Dark { p.on_accent } else { p.ink }), txt("Oscuro").size(13)]
                .align_y(Alignment::Center)
                .spacing(6),
        )
        .padding([8, 16])
        .style(toggle_accent_button_style(p, app.config.mode == ThemeMode::Dark, 16.0))
        .on_press(Message::SetThemeMode(ThemeMode::Dark)),
        button(
            row![icons::sun(14.0, if app.config.mode == ThemeMode::Light { p.on_accent } else { p.ink }), txt("Claro").size(13)]
                .align_y(Alignment::Center)
                .spacing(6),
        )
        .padding([8, 16])
        .style(toggle_accent_button_style(p, app.config.mode == ThemeMode::Light, 16.0))
        .on_press(Message::SetThemeMode(ThemeMode::Light)),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // Optional Downloadable Styles Pack (DLC) card with clear performance notice + GitHub/Web link
    let dlc_actions: Element<'_, Message> = if app.styles_pack_installed {
        row![
            container(txt_semi("Pack instalado ✓").size(12).color(p.accent))
                .padding([7, 12])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..p.accent })),
                    border: Border {
                        color: Color { a: 0.45, ..p.accent },
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..Default::default()
                }),
            button(txt_med("Desinstalar pack").size(12).color(Color::from_rgb8(248, 113, 113)))
                .padding([7, 14])
                .style(subtle_button_style(p, false, 12.0))
                .on_press(Message::UninstallStylesPack),
            button(txt_med("Ver en la web / GitHub").size(12).color(p.ink2))
                .padding([7, 14])
                .style(subtle_button_style(p, false, 12.0))
                .on_press(Message::OpenExternalUrl("https://sasukelol21.github.io/Vortex/#packs".into())),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .into()
    } else {
        row![
            button(
                txt_semi(if app.styles_pack_busy {
                    "Descargando pack…"
                } else {
                    "Descargar Pack de Estilos (Gratis)"
                })
                .size(12.5)
                .color(p.on_accent),
            )
            .padding([9, 18])
            .style(accent_button_style(p, 14.0))
            .on_press(Message::DownloadStylesPack),
            button(txt_med("Ver en la web / GitHub").size(12).color(p.ink2))
                .padding([9, 14])
                .style(subtle_button_style(p, false, 14.0))
                .on_press(Message::OpenExternalUrl("https://sasukelol21.github.io/Vortex/#packs".into())),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .into()
    };

    let dlc_card = container(
        column![
            row![
                icons::sparkles(16.0, p.accent),
                txt_semi("Contenido descargable · Pack de Estilos").size(16).color(p.ink),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            txt("Desbloquea Liquid Glass, Glow, OLED, los modos de inicio Aura y Arcade, y 10 paletas de color extra.")
                .size(12.5)
                .color(p.ink2),
            txt("Aviso: estos estilos y efectos visuales opcionales pueden consumir un poco más de GPU y RAM que el modo clásico.")
                .size(11.5)
                .color(p.ink3),
            Space::with_height(8),
            dlc_actions,
        ]
        .spacing(4),
    )
    .padding(20)
    .width(Length::Fill)
    .style(glass_card_style(p));

    let purples: Vec<ThemeId> = ThemeId::ALL.iter().copied().filter(|t| t.is_purple_family()).collect();
    let base_others: Vec<ThemeId> = ThemeId::ALL
        .iter()
        .copied()
        .filter(|t| !t.is_purple_family() && !t.is_pack_color())
        .collect();
    let pack_colors: Vec<ThemeId> = ThemeId::ALL
        .iter()
        .copied()
        .filter(|t| t.is_pack_color())
        .collect();

    let mut content = column![header, dlc_card].spacing(16).padding([16, 28]);

    if app.styles_pack_installed {
        let mut style_row = row![].spacing(10);
        for &st in VisualStyle::ALL {
            let active = app.config.visual_style == st;
            style_row = style_row.push(
                button(
                    column![
                        txt_semi(st.label())
                            .size(14)
                            .color(if active { p.accent } else { p.ink }),
                        txt(st.subtitle()).size(11.5).color(p.ink3),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding([12, 14])
                .style(subtle_button_style(p, active, 14.0))
                .on_press(Message::SetVisualStyle(st)),
            );
        }

        content = content.push(
            container(
                column![
                    txt_semi("Estilo visual").size(16).color(p.accent),
                    txt("Aplica Liquid Glass, resplandor Glow o contraste OLED a toda la interfaz")
                        .size(12)
                        .color(p.ink3),
                    Space::with_height(10),
                    style_row,
                ]
                .spacing(4),
            )
            .padding(20)
            .width(Length::Fill)
            .style(glass_card_style(p)),
        );

        content = content.push(
            container(
                column![
                    txt_semi("Paletas del Pack de Estilos (10 colores extra)").size(16).color(p.accent),
                    txt("Rosa Neón, Carmesí, Coral, Atardecer, Oro, Esmeralda, Salvia, Turquesa, Cian y Cobalto")
                        .size(12)
                        .color(p.ink3),
                    Space::with_height(10),
                    theme_tile_grid(&pack_colors, app.config.theme, app.config.mode, p),
                ]
                .spacing(4),
            )
            .padding(20)
            .width(Length::Fill)
            .style(glass_card_style(p)),
        );
    }

    content = content
        .push(
            container(
                column![
                    txt_semi("Variaciones de morado").size(16).color(p.accent),
                    txt("Un aspecto listo para usar en toda la aplicación").size(12).color(p.ink3),
                    Space::with_height(10),
                    theme_tile_grid(&purples, app.config.theme, app.config.mode, p),
                ]
                .spacing(4),
            )
            .padding(20)
            .width(Length::Fill)
            .style(glass_card_style(p)),
        )
        .push(
            container(
                column![
                    txt_semi("Otros estilos").size(16).color(p.ink),
                    Space::with_height(10),
                    theme_tile_grid(&base_others, app.config.theme, app.config.mode, p),
                ]
                .spacing(4),
            )
            .padding(20)
            .width(Length::Fill)
            .style(glass_card_style(p)),
        );

    scrollable(content)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}


fn theme_tile_grid<'a>(ids: &[ThemeId], active: ThemeId, mode: ThemeMode, p: Palette) -> Element<'a, Message> {
    let mut rows_col = column![].spacing(18);
    for chunk in ids.chunks(4) {
        let mut r = row![].spacing(18);
        for &id in chunk {
            let is_active = id == active;
            let tp = id.palette(mode);
            let tile_art = container(
                canvas(ThemeTileCanvas { id, mode, active: is_active })
                    .width(Length::Fixed(104.0))
                    .height(Length::Fixed(72.0)),
            )
            .width(104)
            .height(72)
            .clip(true)
            .style(move |_| container::Style {
                border: Border {
                    color: if is_active { p.ink } else { tp.hair },
                    width: if is_active { 2.5 } else { 1.0 },
                    radius: 18.0.into(),
                },
                ..Default::default()
            });

            r = r.push(
                button(
                    column![
                        tile_art,
                        text(id.name())
                            .size(13)
                            .color(if is_active { p.accent } else { p.ink2 }),
                    ]
                    .align_x(Alignment::Center)
                    .spacing(8)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding([10, 6])
                .style(ghost_icon_style(p, is_active, 16.0))
                .on_press(Message::SetTheme(id)),
            );
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::with_width(Length::Fill));
        }
        rows_col = rows_col.push(r);
    }
    rows_col.into()
}

pub fn about_view(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let info = container(
        column![
            row![
                icons::vortex_logo(34.0, p.accent),
                column![
                    txt_bold(concat!("Vortex ", env!("CARGO_PKG_VERSION"))).size(24).color(p.ink),
                    txt("Reproductor de música de escritorio 100 % Rust nativo (iced GPU + rodio/symphonia + Vortex Core)")
                        .size(13)
                        .color(p.ink2),
                ]
                .spacing(2),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
            Space::with_height(10),
            txt_semi("Estado del motor y herramientas").size(15).color(p.accent),
            text(format!(
                "• Vortex Core: {}",
                if app.status_info.healthy { "Activo y conectado" } else { "Iniciando…" }
            ))
            .size(13)
            .color(p.ink),
            text(format!(
                "• Decodificador nativo (Symphonia): {}",
                if app.status_info.ffmpeg_ready { "Integrado" } else { "Integrado" }
            ))
            .size(13)
            .color(p.ink),
            text(format!(
                "• yt-dlp (respaldo opcional): {}",
                if app.status_info.yt_dlp_ready { "Listo" } else { "No instalado" }
            ))
            .size(13)
            .color(p.ink),
            Space::with_height(8),
            row![
                button(txt("Descargar / actualizar yt-dlp").size(12))
                    .padding([8, 14])
                    .style(subtle_button_style(p, false, 14.0))
                    .on_press(Message::DownloadTool("yt-dlp".into())),
            ]
            .spacing(10),
        ]
        .spacing(6),
    )
    .padding(22)
    .width(Length::Fill)
    .style(glass_card_style(p));

    let license = container(
        column![
            txt_bold("Licencia y autoría").size(18).color(p.ink),
            txt("Copyright (C) 2026 sasukelol21 · Todos los derechos reservados (Source-Available).")
                .size(13)
                .color(p.ink2),
            Space::with_height(4),
            text("https://github.com/sasukelol21/Vortex")
                .size(13)
                .color(p.accent),
            Space::with_height(4),
            txt("Código visible públicamente para transparencia y uso personal. Sin redistribución ni uso comercial sin permiso.")
                .size(12)
                .color(p.ink3),
        ]
        .spacing(6),
    )
    .padding(22)
    .width(Length::Fill)
    .style(glass_card_style(p));

    scrollable(column![info, license].spacing(16).padding([16, 28]))
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

pub fn queue_panel(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let mut col = column![
        row![
            txt_semi("Cola de reproducción").size(15).color(p.ink),
            horizontal_space(),
            button(txt("Limpiar").size(11))
                .padding([4, 10])
                .style(subtle_button_style(p, false, 10.0))
                .on_press(Message::ClearQueue),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if app.queue.is_empty() {
        col = col.push(txt("La cola está vacía.").size(13).color(p.ink3));
    } else {
        for (idx, tr) in app.queue.iter().enumerate() {
            let active = app.queue_index == Some(idx);
            let cover = app.cover_cache.get(&tr.id);
            col = col.push(
                button(
                    row![
                        cover_box(cover, 34.0, 6.0, p),
                        column![
                            txt_med(&tr.title).size(13).color(if active { p.accent } else { p.ink }),
                            txt(&tr.artist).size(11).color(p.ink3),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(nav_button_style(p, active))
                .on_press(Message::PlayQueueIndex(idx)),
            );
        }
    }

    let card = container(
        scrollable(col)
            .style(thin_scrollbar_style(p))
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(crate::ui::popover_bg(p))),
        border: Border {
            color: panel_rim(p),
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: iced::Shadow {
            color: Color { a: 0.42, ..Color::BLACK },
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    });

    container(card)
        .width(312)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: 8.0,
            right: 14.0,
            bottom: 16.0,
            left: 6.0,
        })
        .into()
}

/// Nuvo-style floating bottom Player Island:
/// The ENTIRE 64 px bar IS the interactive progress scrubber (colored wash on the played side
/// with a soft feathered leading edge, deep dark glass on the unplayed side), with 3 floating
/// frosted pill capsules on top for controls.
pub fn player_bar(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let dur_ms = app
        .duration_ms
        .or_else(|| app.current_track().map(|t| t.duration_ms).filter(|&d| d > 0))
        .unwrap_or(0);
    let pos_clamped = if dur_ms > 0 {
        app.position_ms.min(dur_ms)
    } else {
        app.position_ms
    };
    let progress = if dur_ms > 0 {
        (pos_clamped as f32 / dur_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Cover-tinted played wash (matches Nuvo's `coverWash(coverAccent, light)`)
    let tint_base = app
        .current_track()
        .and_then(|t| app.cover_colors.get(&t.id).copied())
        .unwrap_or(p.accent);
    let wash_alpha = if app.config.mode == ThemeMode::Dark { 0.28 } else { 0.16 };
    let played_wash = Color {
        a: wash_alpha,
        ..tint_base
    };
    let base_island = match p.style {
        VisualStyle::LiquidGlass => Color::from_rgba(
            (p.raised.r * 0.65 + p.ink.r * 0.14).clamp(0.0, 1.0),
            (p.raised.g * 0.65 + p.ink.g * 0.14).clamp(0.0, 1.0),
            (p.raised.b * 0.65 + p.ink.b * 0.14).clamp(0.0, 1.0),
            0.34,
        ),
        VisualStyle::Oled => Color::from_rgba(0.04, 0.04, 0.05, 0.96),
        _ => Color { a: 0.84, ..p.deep },
    };
    let island_border = tray_rim(p);

    let scrubber_bg: Element<'_, Message> = IslandScrubber::new(
        progress,
        dur_ms,
        base_island,
        played_wash,
        island_border,
        Message::Seek,
    )
    .into();

    let (cover, title_str, artist_str, liked, cur_clone) = if let Some(tr) = app.current_track() {
        (
            app.current_cover.as_ref().or_else(|| app.cover_cache.get(&tr.id)),
            tr.title.clone(),
            tr.artist.clone(),
            app.is_liked(&tr.id),
            Some(tr.clone()),
        )
    } else {
        (
            None,
            "Nada reproduciéndose".into(),
            "Elige una canción para escuchar".into(),
            false,
            None,
        )
    };

    let sub_line = if dur_ms > 0 {
        format!("{}  ·  {} / {}", artist_str, format_ms(pos_clamped), format_ms(dur_ms))
    } else {
        artist_str
    };

    let mut left = row![
        cover_box(cover, 44.0, 8.0, p),
        column![
            txt_med(title_str).size(14).color(p.ink),
            txt(sub_line).size(11).color(p.ink3),
        ]
        .spacing(2)
        .width(Length::Shrink),
    ]
    .align_y(Alignment::Center)
    .spacing(12);

    if let Some(tr) = cur_clone {
        // Snappy Nuvo spring heart bounce when liking a track (`16px -> 20.5px -> 16px`)
        let heart_bump = if app.heart_pop_anim < 1.0 {
            (app.heart_pop_anim * std::f32::consts::PI).sin() * 4.5
        } else {
            0.0
        };
        let heart_sz = 16.0 + heart_bump;
        let rate_pill = container(
            row![
                button(icons::heart(heart_sz, if liked { p.accent } else { p.ink2 }, liked))
                    .width(32)
                    .height(32)
                    .padding(((32.0 - heart_sz) * 0.5).max(4.0))
                    .style(ghost_icon_style(p, false, 16.0))
                    .on_press(Message::ToggleLike(tr)),
            ]
            .align_y(Alignment::Center)
            .spacing(2),
        )
        .padding([2, 4])
        .style(pill_tray_style(p));
        left = left.push(rate_pill);
    }

    let play_pulse = if app.play_pulse_anim < 1.0 {
        (app.play_pulse_anim * std::f32::consts::PI).sin() * 2.4
    } else {
        0.0
    };
    let play_icon: Element<'_, Message> = if app.loading_audio {
        motion::spinner(app.anim_phase, p.deep, Color { a: 0.25, ..p.deep })
    } else if app.is_playing {
        icons::pause((16.0 - play_pulse).max(13.0), p.deep).into()
    } else {
        icons::play((16.0 - play_pulse).max(13.0), p.deep).into()
    };

    // Center transport controls inside Nuvo's rounded glass pill tray
    let center_pill = container(
        row![
            button(icons::prev(15.0, p.ink2))
                .width(32)
                .height(32)
                .padding(8)
                .style(ghost_icon_style(p, false, 16.0))
                .on_press(Message::PrevTrack),
            button(play_icon)
                .width(36)
                .height(36)
                .padding(10)
                .style(play_circle_style(p))
                .on_press(Message::TogglePlayPause),
            button(icons::next(15.0, p.ink2))
                .width(32)
                .height(32)
                .padding(8)
                .style(ghost_icon_style(p, false, 16.0))
                .on_press(Message::NextTrack),
        ]
        .align_y(Alignment::Center)
        .spacing(4),
    )
    .padding([3, 5])
    .style(pill_tray_style(p));

    let repeat_active = app.config.repeat != RepeatMode::Off;
    let right_pill = container(
        row![
            button(icons::shuffle(14.0, if app.config.shuffle { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, app.config.shuffle, 15.0))
                .on_press(Message::ToggleShuffle),
            button(icons::repeat(14.0, if repeat_active { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, repeat_active, 15.0))
                .on_press(Message::CycleRepeat),
            button(icons::equalizer(
                14.0,
                if app.sound_open
                    || app.config.eq_enabled
                    || app.config.moving_enabled
                    || app.sleep_target.is_some()
                {
                    p.accent
                } else {
                    p.ink2
                },
            ))
            .width(30)
            .height(30)
            .padding(8)
            .style(ghost_icon_style(p, app.sound_open, 15.0))
            .on_press(Message::ToggleSoundPopover),
            button(icons::queue(14.0, if app.show_queue { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, app.show_queue, 15.0))
                .on_press(Message::ToggleQueue),
            button(icons::lyrics(14.0, if app.screen == Screen::Lyrics { p.accent } else { p.ink2 }))
                .width(30)
                .height(30)
                .padding(8)
                .style(ghost_icon_style(p, app.screen == Screen::Lyrics, 15.0))
                .on_press(Message::Navigate(Screen::Lyrics)),
            crate::ui::sound_popover::VolumeTrigger::new(
                mouse_area(
                    button(icons::volume(
                        14.0,
                        if app.config.volume <= 0.005 {
                            Color::from_rgb8(248, 113, 113)
                        } else if app.vol_open {
                            p.accent
                        } else {
                            p.ink2
                        },
                    ))
                    .width(30)
                    .height(30)
                    .padding(8)
                    .style(ghost_icon_style(p, app.vol_open, 15.0))
                    .on_press(Message::ToggleMute),
                )
                .on_enter(Message::VolumeHoverEnter)
                .on_exit(Message::VolumeHoverExit),
                Message::StepVolume,
            ),
        ]
        .align_y(Alignment::Center)
        .spacing(2),
    )
    .padding([3, 6])
    .style(pill_tray_style(p));

    let overlay = row![
        container(left).width(Length::FillPortion(4)).align_y(Alignment::Center),
        container(center_pill)
            .width(Length::FillPortion(2))
            .center_x(Length::FillPortion(2))
            .align_y(Alignment::Center),
        row![horizontal_space(), right_pill]
            .align_y(Alignment::Center)
            .width(Length::FillPortion(4)),
    ]
    .align_y(Alignment::Center)
    .padding([0, 14])
    .width(Length::Fill)
    .height(Length::Fill);

    let island = container(
        stack![scrubber_bg, overlay]
            .width(Length::Fill)
            .height(64),
    )
    .width(Length::Fill)
    .clip(true)
    .style(move |_| {
        let (rim, bw) = match p.style {
            VisualStyle::LiquidGlass => (panel_rim(p), 1.2),
            VisualStyle::Glow => (panel_rim(p), 1.5),
            _ => (Color::TRANSPARENT, 0.0),
        };
        container::Style {
            border: Border {
                color: rim,
                width: bw,
                radius: 18.0.into(),
            },
            shadow: crate::ui::style_shadow(p, true),
            ..Default::default()
        }
    });

    container(island)
        .width(Length::Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        })
        .into()
}
