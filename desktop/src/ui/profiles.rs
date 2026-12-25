use iced::border::Radius;
use iced::widget::{
    button, column, container, horizontal_space, image, mouse_area, row, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::{Message, VortexApp};
use crate::i18n::Language;
use crate::theme::Palette;
use crate::ui::motion::AnimatedPop;
use crate::ui::{
    icons, panel_rim, play_circle_style, popover_bg, subtle_button_style, tray_rim, txt,
    txt_bold, txt_med, txt_semi,
};

pub const PROFILE_SWATCHES: [[u8; 3]; 8] = [
    [0xA7, 0x7B, 0xFF],
    [0x81, 0x8C, 0xF8],
    [0xE8, 0x79, 0xF9],
    [0x34, 0xD3, 0x99],
    [0x38, 0xBD, 0xF8],
    [0xFB, 0x71, 0x85],
    [0xFB, 0xBF, 0x24],
    [0xC0, 0x84, 0xFC],
];

const TILE_SIZE: f32 = 164.0;
const TILE_RADIUS: f32 = 26.0;

fn profile_quad_tile<'a>(
    app: &'a VortexApp,
    p: Palette,
    tint_rgb: [u8; 3],
    initial: String,
    avatar_url: Option<&str>,
) -> Element<'a, Message> {
    // 1. If the user selected a Singer/Artist photo, display the silky anti-aliased rounded RGBA tile!
    if let Some(url) = avatar_url {
        if let Some(av) = app.profile_avatars.get(url) {
            return container(
                image(av.tile.clone())
                    .width(Length::Fixed(TILE_SIZE))
                    .height(Length::Fixed(TILE_SIZE))
                    .content_fit(iced::ContentFit::Cover),
            )
            .width(Length::Fixed(TILE_SIZE))
            .height(Length::Fixed(TILE_SIZE))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: TILE_RADIUS.into(),
                },
                ..Default::default()
            })
            .into();
        }
    }

    // 2. Otherwise render the 4-quadrant frosted glass tile with EXACT rounded outer corners on each cell!
    let [r, g, b] = tint_rgb;
    let tint = Color::from_rgb8(r, g, b);
    let half = (TILE_SIZE - 1.0) * 0.5;

    let cell = |shade: f32, radius: Radius| -> Element<'a, Message> {
        let bg = Color::from_rgba(
            (tint.r * 0.48 + p.ink.r * 0.30).clamp(0.0, 1.0),
            (tint.g * 0.48 + p.ink.g * 0.30).clamp(0.0, 1.0),
            (tint.b * 0.48 + p.ink.b * 0.30).clamp(0.0, 1.0),
            shade,
        );
        container(Space::new(Length::Fixed(half), Length::Fixed(half)))
            .width(Length::Fixed(half))
            .height(Length::Fixed(half))
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius,
                },
                ..Default::default()
            })
            .into()
    };

    let tl = Radius {
        top_left: TILE_RADIUS,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    let tr = Radius {
        top_left: 0.0,
        top_right: TILE_RADIUS,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    let bl = Radius {
        top_left: 0.0,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: TILE_RADIUS,
    };
    let br = Radius {
        top_left: 0.0,
        top_right: 0.0,
        bottom_right: TILE_RADIUS,
        bottom_left: 0.0,
    };

    let hair_col = Color::from_rgba(0.0, 0.0, 0.0, 0.20);
    let h_line = container(Space::new(Length::Fixed(TILE_SIZE), Length::Fixed(1.0)))
        .width(Length::Fixed(TILE_SIZE))
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(hair_col)),
            ..Default::default()
        });
    let v_line = || {
        container(Space::new(Length::Fixed(1.0), Length::Fixed(half)))
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(half))
            .style(move |_| container::Style {
                background: Some(Background::Color(hair_col)),
                ..Default::default()
            })
    };

    let grid = column![
        row![cell(0.32, tl), v_line(), cell(0.24, tr)].spacing(0),
        h_line,
        row![cell(0.24, bl), v_line(), cell(0.32, br)].spacing(0),
    ]
    .spacing(0);

    iced::widget::stack![
        grid,
        container(txt_bold(initial).size(42).color(Color { a: 0.92, ..p.ink }))
            .width(Length::Fixed(TILE_SIZE))
            .height(Length::Fixed(TILE_SIZE))
            .center_x(Length::Fixed(TILE_SIZE))
            .center_y(Length::Fixed(TILE_SIZE)),
    ]
    .width(Length::Fixed(TILE_SIZE))
    .height(Length::Fixed(TILE_SIZE))
    .into()
}

pub fn profile_gate_view<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let win_btn = |icon: Element<'a, Message>, msg: Message, danger: bool| {
        button(icon)
            .width(34)
            .height(28)
            .padding(6)
            .style(move |_, status| {
                let bg = match status {
                    button::Status::Hovered | button::Status::Pressed => Some(Background::Color(
                        if danger {
                            Color::from_rgba(0.92, 0.25, 0.32, 0.85)
                        } else {
                            Color { a: 0.12, ..p.ink }
                        },
                    )),
                    _ => None,
                };
                button::Style {
                    background: bg,
                    text_color: p.ink2,
                    border: Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(msg)
    };

    let lang_pill = row![
        button(txt_bold("ES").size(11.5))
            .padding([5, 11])
            .style(subtle_button_style(p, app.config.language == Language::Es, 10.0))
            .on_press(Message::SetLanguage(Language::Es)),
        button(txt_bold("EN").size(11.5))
            .padding([5, 11])
            .style(subtle_button_style(p, app.config.language == Language::En, 10.0))
            .on_press(Message::SetLanguage(Language::En)),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let drag_bar = mouse_area(
        row![
            lang_pill,
            horizontal_space(),
            win_btn(icons::win_minimize(12.0, p.ink2).into(), Message::WindowMinimize, false),
            win_btn(icons::win_maximize(12.0, p.ink2).into(), Message::WindowToggleMaximize, false),
            win_btn(icons::win_close(12.0, p.ink2).into(), Message::WindowClose, true),
        ]
        .align_y(Alignment::Center)
        .spacing(4)
        .padding([10, 14]),
    )
    .on_press(Message::WindowDrag);

    let center_content: Element<'a, Message> = if app.profile_creating {
        let is_editing = app.profile_editing_id.is_some();
        let [r, g, b] = app.profile_color_draft;
        let preview_col = Color::from_rgb8(r, g, b);
        let initial = app
            .profile_name_draft
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "V".to_string());

        let preview_avatar: Element<'a, Message> = if let Some(av) = app
            .profile_avatar_url_draft
            .as_deref()
            .and_then(|u| app.profile_avatars.get(u))
        {
            image(av.tile.clone())
                .width(Length::Fixed(96.0))
                .height(Length::Fixed(96.0))
                .content_fit(iced::ContentFit::Cover)
                .into()
        } else {
            container(
                txt_bold(initial)
                    .size(40)
                    .color(Color::from_rgb8(0x0E, 0x08, 0x18)),
            )
            .width(Length::Fixed(96.0))
            .height(Length::Fixed(96.0))
            .center_x(Length::Fixed(96.0))
            .center_y(Length::Fixed(96.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(preview_col)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 26.0.into(),
                },
                ..Default::default()
            })
            .into()
        };

        let mut swatches = row![].spacing(10).align_y(Alignment::Center);
        for rgb in PROFILE_SWATCHES {
            let sw_col = Color::from_rgb8(rgb[0], rgb[1], rgb[2]);
            let sel = app.profile_color_draft == rgb && app.profile_avatar_url_draft.is_none();
            swatches = swatches.push(
                button(Space::new(26, 26))
                    .width(28)
                    .height(28)
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(sw_col)),
                        border: Border {
                            color: if sel { Color::WHITE } else { Color::TRANSPARENT },
                            width: if sel { 2.5 } else { 0.0 },
                            radius: 14.0.into(),
                        },
                        ..Default::default()
                    })
                    .on_press(Message::ProfileColorDraftChanged(rgb)),
            );
        }

        let name_box = container(
            text_input(&crate::i18n::t("Nombre del perfil…"), &app.profile_name_draft)
                .on_input(Message::ProfileNameDraftChanged)
                .on_submit(Message::SubmitCreateProfile)
                .padding([10, 14])
                .size(14)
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
        .width(380)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            border: Border {
                color: tray_rim(p),
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        });

        // Artist photo search bar
        let artist_search_row = row![
            container(
                text_input(
                    &crate::i18n::t("Buscar cantante (ej. Ado, The Weeknd)…"),
                    &app.profile_artist_query,
                )
                .on_input(Message::ProfileArtistQueryChanged)
                .on_submit(Message::SearchProfileArtist)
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
                    color: tray_rim(p),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            }),
            button(
                txt_semi(if app.profile_artist_searching {
                    "…"
                } else {
                    "Buscar"
                })
                .size(12.5)
                .color(p.ink),
            )
            .padding([8, 14])
            .style(subtle_button_style(p, false, 12.0))
            .on_press(Message::SearchProfileArtist),
        ]
        .width(380)
        .spacing(8)
        .align_y(Alignment::Center);

        let mut modal_col = column![
            txt_bold(if is_editing {
                "Editar perfil"
            } else {
                "Nuevo perfil"
            })
            .size(25)
            .color(p.ink),
            Space::with_height(4),
            txt("Cada perfil guarda su biblioteca, playlists, tema y ecualizador")
                .size(12.5)
                .color(p.ink3),
            Space::with_height(16),
            preview_avatar,
        ]
        .align_x(Alignment::Center);

        if let Some(aname) = app.profile_avatar_artist_draft.as_deref() {
            modal_col = modal_col.push(Space::with_height(8)).push(
                row![
                    txt_med(aname.to_string()).size(12).color(p.accent),
                    button(txt_med("Quitar foto").size(11).color(p.ink2))
                        .padding([3, 9])
                        .style(subtle_button_style(p, false, 10.0))
                        .on_press(Message::ClearProfileArtistAvatar),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        modal_col = modal_col
            .push(Space::with_height(14))
            .push(name_box)
            .push(Space::with_height(12))
            .push(swatches)
            .push(Space::with_height(14))
            .push(txt_med("Foto de cantante (opcional)").size(12).color(p.ink3))
            .push(Space::with_height(6))
            .push(artist_search_row);

        if !app.profile_artist_hits.is_empty() {
            let mut hits_row = row![].spacing(10).align_y(Alignment::Start);
            for hit in app.profile_artist_hits.iter().take(6) {
                let Some(url) = hit.cover_url.clone() else {
                    continue;
                };
                let picked = app.profile_avatar_url_draft.as_deref() == Some(url.as_str());
                let avatar_widget: Element<'a, Message> = if let Some(av) = app.profile_avatars.get(&url) {
                    image(av.circle.clone())
                        .width(46)
                        .height(46)
                        .content_fit(iced::ContentFit::Cover)
                        .into()
                } else {
                    container(
                        txt_bold(
                            hit.title
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "♪".into()),
                        )
                        .size(16)
                        .color(p.ink),
                    )
                    .width(46)
                    .height(46)
                    .center_x(46)
                    .center_y(46)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color { a: 0.14, ..p.ink })),
                        border: Border {
                            radius: 23.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
                };

                let short_name: String = hit.title.chars().take(10).collect();
                let artist_full = hit.title.clone();
                hits_row = hits_row.push(
                    button(
                        column![
                            avatar_widget,
                            Space::with_height(4),
                            txt(short_name).size(10.5).color(if picked { p.accent } else { p.ink2 }),
                        ]
                        .align_x(Alignment::Center)
                        .width(Length::Fixed(54.0)),
                    )
                    .padding(4)
                    .style(move |_, status| {
                        let hov = matches!(status, button::Status::Hovered);
                        button::Style {
                            background: if picked {
                                Some(Background::Color(Color { a: 0.16, ..p.accent }))
                            } else if hov {
                                Some(Background::Color(Color { a: 0.08, ..p.ink }))
                            } else {
                                None
                            },
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 14.0.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::PickProfileArtistAvatar(url, artist_full)),
                );
            }
            modal_col = modal_col.push(Space::with_height(10)).push(hits_row);
        }

        let actions = row![
            button(txt_med("Cancelar").size(13).color(p.ink2))
                .padding([10, 20])
                .style(subtle_button_style(p, false, 16.0))
                .on_press(Message::CancelCreateProfile),
            button(
                txt_semi(if is_editing {
                    "Guardar cambios"
                } else {
                    "Crear y entrar"
                })
                .size(13)
                .color(p.deep),
            )
            .padding([10, 24])
            .style(play_circle_style(p))
            .on_press(Message::SubmitCreateProfile),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(Space::with_height(20)).push(actions);

        container(modal_col)
            .padding(28)
            .style(move |_| container::Style {
                background: Some(Background::Color(popover_bg(p))),
                border: Border {
                    color: panel_rim(p),
                    width: 1.0,
                    radius: 24.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                    offset: iced::Vector::new(0.0, 20.0),
                    blur_radius: 48.0,
                },
                ..Default::default()
            })
            .into()
    } else {
        let mut cards = row![].spacing(30).align_y(Alignment::Start);
        let has_profiles = !app.config.profiles.is_empty();

        for prof in &app.config.profiles {
            let initial = prof
                .name
                .trim()
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "V".to_string());
            let pid = prof.id.clone();
            let pname = prof.name.clone();
            let is_active = app.config.active_profile_id == prof.id;
            let subtitle = if is_active {
                "Escuchando ahora"
            } else {
                "Listo para escuchar"
            };

            let tile = profile_quad_tile(
                app,
                p,
                prof.color_rgb,
                initial,
                prof.avatar_url.as_deref(),
            );

            let press_msg = if app.profile_manage_mode {
                Message::StartEditProfile(pid.clone())
            } else {
                Message::SelectProfile(pid.clone())
            };

            let mut card_col = column![
                button(tile)
                    .width(Length::Fixed(TILE_SIZE))
                    .height(Length::Fixed(TILE_SIZE))
                    .padding(0)
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered);
                        button::Style {
                            background: if hovered {
                                Some(Background::Color(Color { a: 0.08, ..p.ink }))
                            } else {
                                None
                            },
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: TILE_RADIUS.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(press_msg),
                Space::with_height(14),
                txt_semi(pname).size(15.5).color(p.ink),
                Space::with_height(3),
                txt(subtitle).size(12.5).color(p.ink3),
            ]
            .width(Length::Fixed(TILE_SIZE + 16.0))
            .align_x(Alignment::Center);

            if app.profile_manage_mode && has_profiles {
                card_col = card_col.push(Space::with_height(8)).push(
                    row![
                        button(txt_med("Editar").size(11).color(p.ink))
                            .padding([4, 11])
                            .style(subtle_button_style(p, false, 10.0))
                            .on_press(Message::StartEditProfile(pid.clone())),
                        button(txt_med("Eliminar").size(11).color(Color::WHITE))
                            .padding([4, 11])
                            .style(|_, _| button::Style {
                                background: Some(Background::Color(Color::from_rgb8(0xD9, 0x26, 0x45))),
                                text_color: Color::WHITE,
                                border: Border {
                                    radius: 10.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(Message::DeleteProfile(pid)),
                    ]
                    .spacing(6),
                );
            }

            cards = cards.push(card_col);
        }

        // "+ Nuevo perfil" 164x164 frosted glass tile
        let add_tile = container(txt_med("+").size(32).color(Color { a: 0.85, ..p.ink }))
            .width(Length::Fixed(TILE_SIZE))
            .height(Length::Fixed(TILE_SIZE))
            .center_x(Length::Fixed(TILE_SIZE))
            .center_y(Length::Fixed(TILE_SIZE))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.14, ..p.ink })),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: TILE_RADIUS.into(),
                },
                ..Default::default()
            });

        cards = cards.push(
            column![
                button(add_tile)
                    .width(Length::Fixed(TILE_SIZE))
                    .height(Length::Fixed(TILE_SIZE))
                    .padding(0)
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered);
                        button::Style {
                            background: if hovered {
                                Some(Background::Color(Color { a: 0.08, ..p.ink }))
                            } else {
                                None
                            },
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: TILE_RADIUS.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::StartCreateProfile),
                Space::with_height(14),
                txt_semi("Nuevo perfil").size(15.5).color(p.ink),
                Space::with_height(3),
                txt("Empieza con algunas favoritas").size(12.5).color(p.ink3),
            ]
            .width(Length::Fixed(TILE_SIZE + 24.0))
            .align_x(Alignment::Center),
        );

        let subtitle_main = if has_profiles {
            "Elige un perfil para escuchar música"
        } else {
            "Crea tu primer perfil para empezar a escuchar"
        };

        let mut root_col = column![
            txt_bold("¿Quién está escuchando?").size(38).color(p.ink),
            Space::with_height(8),
            txt(subtitle_main).size(14.5).color(p.ink3),
            Space::with_height(36),
            cards,
        ]
        .align_x(Alignment::Center);

        if has_profiles {
            let manage_btn = button(
                txt_med(if app.profile_manage_mode {
                    "Listo"
                } else {
                    "Gestionar perfiles"
                })
                .size(12.5)
                .color(p.ink2),
            )
            .padding([8, 18])
            .style(subtle_button_style(p, app.profile_manage_mode, 12.0))
            .on_press(Message::ToggleProfileManage);

            root_col = root_col.push(Space::with_height(36)).push(manage_btn);
        }

        root_col.into()
    };

    let animated = AnimatedPop::new(center_content, app.profile_anim, 18.0);

    column![
        drag_bar,
        container(animated)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
