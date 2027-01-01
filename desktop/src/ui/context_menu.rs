use iced::widget::{
    button, column, container, horizontal_space, mouse_area, row, scrollable, stack, text_input,
    Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::{Message, PlaylistAction, TrackMenuSub, VortexApp};
use crate::theme::Palette;
use crate::ui::{
    accent_button_style, cover_box, icons, panel_rim, popover_bg, subtle_button_style,
    thin_scrollbar_style, transparent_row_style, tray_rim, txt, txt_bold, txt_med, txt_semi,
};

/// Exact Nuvo right-click floating track context menu (Image 4!)
/// Supports inline sub-views for: Añadir a playlist, Recortar inicio y final, Añadir una nota,
/// plus Reproducir a continuación, Añadir a la cola, Iniciar radio, Compartir, Ir al artista,
/// Estadísticas de escucha, Letras, Elegir fuente, Guardar como archivo, No me gusta, and Quitar de la playlist!
pub fn track_context_menu_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let Some(ctx) = app.track_menu.as_ref() else {
        return Space::new(0, 0).into();
    };
    let tr = &ctx.track;
    let is_liked = app.liked_ids.contains(&tr.id);
    let is_disliked = app.config.disliked_ids.iter().any(|id| id == &tr.id);
    let existing_note = app.config.track_notes.get(&tr.id);
    let existing_trim = app.config.track_trims.get(&tr.id);

    // Crisp 1px whisper-thin hairline divider inside transparent vertical padding (NO thick grey bar!)
    let sep = || {
        container(
            container(Space::new(Length::Fill, 1))
                .width(Length::Fill)
                .height(1)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.09, ..p.ink })),
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .padding([4, 8])
    };

    let item = |icon: Element<'a, Message>,
                label: &'a str,
                chevron: bool,
                danger: bool,
                msg: Message|
     -> Element<'a, Message> {
        let fg = if danger {
            Color::from_rgb(0.95, 0.44, 0.49)
        } else {
            p.ink
        };
        let mut r = row![icon, txt_med(label).size(12.5).color(fg)]
            .align_y(Alignment::Center)
            .spacing(10)
            .width(Length::Fill);
        if chevron {
            r = r
                .push(horizontal_space())
                .push(icons::chevron_right(11.0, p.ink3));
        }
        button(r)
            .width(Length::Fill)
            .padding([6, 11])
            .style(move |_, status| {
                let bg = if matches!(status, button::Status::Hovered) {
                    if danger {
                        Some(Background::Color(Color::from_rgba(0.95, 0.35, 0.42, 0.14)))
                    } else {
                        Some(Background::Color(Color { a: 0.09, ..p.ink }))
                    }
                } else {
                    None
                };
                button::Style {
                    background: bg,
                    text_color: fg,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(msg)
            .into()
    };

    let body: Element<'a, Message> = match ctx.sub {
        TrackMenuSub::Main => {
            let mut col = column![
                item(
                    icons::play_next(14.0, p.ink2).into(),
                    "Reproducir a continuación",
                    false,
                    false,
                    Message::PlayTrackNext(tr.clone()),
                ),
                item(
                    icons::queue(14.0, p.ink2).into(),
                    "Añadir a la cola",
                    false,
                    false,
                    Message::EnqueueTrackAndClose(tr.clone()),
                ),
                item(
                    icons::radio(14.0, p.ink2).into(),
                    "Iniciar radio",
                    false,
                    false,
                    Message::StartTrackRadio(tr.clone()),
                ),
                sep(),
                item(
                    icons::heart(14.0, if is_liked { p.accent } else { p.ink2 }, is_liked).into(),
                    if is_liked {
                        "Quitar de Me gusta"
                    } else {
                        "Guardar en Me gusta"
                    },
                    false,
                    false,
                    Message::ToggleLikeTrackFromMenu(tr.clone()),
                ),
                item(
                    icons::playlists(14.0, p.ink2).into(),
                    "Añadir a playlist",
                    true,
                    false,
                    Message::ContextMenuSub(TrackMenuSub::Playlists),
                ),
                item(
                    icons::share(14.0, p.ink2).into(),
                    "Compartir",
                    false,
                    false,
                    Message::ShareTrack(tr.clone()),
                ),
                sep(),
                item(
                    icons::user(14.0, p.ink2).into(),
                    "Ir al artista",
                    false,
                    false,
                    Message::OpenArtistFromMenu(tr.artist.clone(), tr.cover_url.clone()),
                ),
                item(
                    icons::stats(14.0, p.ink2).into(),
                    "Estadísticas de escucha",
                    false,
                    false,
                    Message::NavigateFromMenu(crate::app::Screen::Stats),
                ),
                sep(),
                item(
                    icons::lyrics(14.0, p.ink2).into(),
                    "Letras",
                    true,
                    false,
                    Message::OpenTrackLyrics(tr.clone()),
                ),
                item(
                    icons::scissors(14.0, p.ink2).into(),
                    if existing_trim.is_some() {
                        "Recortar inicio y final ✓"
                    } else {
                        "Recortar inicio y final"
                    },
                    false,
                    false,
                    Message::ContextMenuSub(TrackMenuSub::Trim),
                ),
                item(
                    icons::edit_pen(14.0, p.ink2).into(),
                    if existing_note.is_some() {
                        "Editar nota ✓"
                    } else {
                        "Añadir una nota"
                    },
                    false,
                    false,
                    Message::ContextMenuSub(TrackMenuSub::Note),
                ),
                item(
                    icons::link(14.0, p.ink2).into(),
                    "Elegir fuente",
                    false,
                    false,
                    Message::ChooseTrackSource(tr.clone()),
                ),
                sep(),
                item(
                    icons::download(14.0, p.ink2).into(),
                    "Guardar como archivo",
                    false,
                    false,
                    Message::SaveTrackToFile(tr.clone()),
                ),
                item(
                    icons::thumbs_down(14.0, if is_disliked { p.accent } else { p.ink2 }).into(),
                    if is_disliked {
                        "Quitar «No me gusta»"
                    } else {
                        "No me gusta"
                    },
                    false,
                    false,
                    Message::ToggleDislikeTrack(tr.clone()),
                ),
            ]
            .spacing(1);

            if let Some((pid, item_id)) = &ctx.playlist_ctx {
                col = col.push(sep()).push(item(
                    icons::minus_line(14.0, Color::from_rgb(0.95, 0.44, 0.49)).into(),
                    "Quitar de la playlist",
                    false,
                    true,
                    Message::RemovePlaylistItemFromMenu(pid.clone(), item_id.clone()),
                ));
            }
            col.into()
        }
        TrackMenuSub::Playlists => {
            // Exact Nuvo "Añadir a playlist" floating card (Image 2!)
            let track_cov = app.cover_cache.get(&tr.id);
            let track_preview = row![
                cover_box(track_cov, 36.0, 6.0, p),
                column![
                    txt_semi(&tr.title).size(13).color(p.ink),
                    txt(&tr.artist).size(11).color(p.ink3),
                ]
                .spacing(1)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center)
            .spacing(10);

            let search_box = container(
                row![
                    icons::search(13.0, p.ink3),
                    text_input(&crate::i18n::t("Buscar una playlist"), &app.playlist_picker_filter)
                        .on_input(Message::PlaylistPickerFilterChanged)
                        .padding([5, 6])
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
                .padding([2, 10]),
            )
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.06, ..p.ink })),
                border: Border {
                    color: tray_rim(p),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            });

            let fq = app.playlist_picker_filter.trim().to_lowercase();
            let mut plist = column![].spacing(4);
            let mut shown_any = false;
            for pl in &app.playlists {
                if !fq.is_empty() && !pl.title.to_lowercase().contains(&fq) {
                    continue;
                }
                shown_any = true;
                let is_selected_pl = app.selected_playlist_id.as_deref() == Some(pl.id.as_str());
                let already_in = is_selected_pl
                    && app
                        .selected_playlist_items
                        .iter()
                        .any(|e| e.track.id == tr.id);
                let pl_cov = if is_selected_pl {
                    app.selected_playlist_items
                        .iter()
                        .find_map(|e| app.cover_cache.get(&e.track.id))
                } else {
                    None
                };
                let sub_label = if already_in {
                    "Ya está en esta playlist".to_string()
                } else {
                    format!("{} pistas", pl.track_count)
                };

                plist = plist.push(
                    button(
                        row![
                            cover_box(pl_cov, 38.0, 7.0, p),
                            column![
                                txt_semi(&pl.title).size(13).color(p.ink),
                                txt(sub_label).size(11).color(p.ink3),
                            ]
                            .spacing(1)
                            .width(Length::Fill),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(transparent_row_style(p, false))
                    .on_press(Message::AddTrackToPlaylistFromMenu(
                        pl.id.clone(),
                        tr.clone(),
                    )),
                );
            }
            if !shown_any {
                plist = plist.push(
                    container(
                        txt(if app.playlists.is_empty() {
                            "No tienes playlists aún."
                        } else {
                            "Sin playlists que coincidan."
                        })
                        .size(12)
                        .color(p.ink3),
                    )
                    .padding([8, 6]),
                );
            }

            let footer = row![
                button(
                    row![
                        icons::plus(13.0, p.ink2),
                        txt_med("Nueva playlist").size(12).color(p.ink),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(6),
                )
                .padding([6, 8])
                .style(transparent_row_style(p, false))
                .on_press(Message::OpenCreatePlaylistModal),
                horizontal_space(),
                button(
                    row![
                        icons::link(13.0, p.ink2),
                        txt_med("Importar enlace").size(12).color(p.ink),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(6),
                )
                .padding([6, 8])
                .style(transparent_row_style(p, false))
                .on_press(Message::OpenImportModal),
            ]
            .align_y(Alignment::Center);

            column![
                container(
                    column![
                        txt_bold("Añadir a playlist").size(14).color(p.ink),
                        Space::with_height(8),
                        track_preview,
                        Space::with_height(10),
                        search_box,
                        Space::with_height(8),
                        scrollable(plist)
                            .style(thin_scrollbar_style(p))
                            .height(Length::Shrink),
                    ]
                    .spacing(0),
                )
                .padding([10, 12]),
                sep(),
                container(footer).padding([4, 8]),
            ]
            .spacing(0)
            .into()
        }
        TrackMenuSub::Note => {
            let note_input = container(
                text_input(&crate::i18n::t("Escribe una nota para esta canción…"), &app.track_note_draft)
                    .on_input(Message::TrackNoteDraftChanged)
                    .on_submit(Message::SaveTrackNote)
                    .padding([7, 10])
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
            )
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
                border: Border {
                    color: Color { a: 0.14, ..p.ink },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            });

            column![
                button(
                    row![
                        icons::chevron_left(13.0, p.ink2),
                        txt_semi("Nota de la canción").size(13).color(p.ink),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(transparent_row_style(p, false))
                .on_press(Message::ContextMenuSub(TrackMenuSub::Main)),
                sep(),
                container(
                    column![
                        txt(&tr.title).size(11).color(p.ink3),
                        note_input,
                        row![
                            horizontal_space(),
                            button(txt_med("Cancelar").size(12).color(p.ink2))
                                .padding([5, 11])
                                .style(subtle_button_style(p, false, 10.0))
                                .on_press(Message::CloseTrackMenu),
                            button(txt_semi("Guardar").size(12))
                                .padding([5, 12])
                                .style(accent_button_style(p, 10.0))
                                .on_press(Message::SaveTrackNote),
                        ]
                        .spacing(6),
                    ]
                    .spacing(8),
                )
                .padding([8, 10]),
            ]
            .spacing(2)
            .into()
        }
        TrackMenuSub::Trim => {
            let styled_box = |ph: &'static str, val: &str, on_in: fn(String) -> Message| {
                container(
                    text_input(ph, val)
                        .on_input(on_in)
                        .on_submit(Message::SaveTrackTrim)
                        .padding([6, 8])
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
                )
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
                    border: Border {
                        color: Color { a: 0.14, ..p.ink },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                })
            };

            column![
                button(
                    row![
                        icons::chevron_left(13.0, p.ink2),
                        txt_semi("Recortar inicio y final").size(13).color(p.ink),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(transparent_row_style(p, false))
                .on_press(Message::ContextMenuSub(TrackMenuSub::Main)),
                sep(),
                container(
                    column![
                        txt("Segundos a omitir al principio y al final").size(11).color(p.ink3),
                        row![
                            column![
                                txt("Inicio (s)").size(11).color(p.ink2),
                                styled_box("0", &app.trim_start_draft, Message::TrimStartChanged),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            column![
                                txt("Final (s)").size(11).color(p.ink2),
                                styled_box("0", &app.trim_end_draft, Message::TrimEndChanged),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                        ]
                        .spacing(8),
                        row![
                            horizontal_space(),
                            button(txt_med("Cancelar").size(12).color(p.ink2))
                                .padding([5, 11])
                                .style(subtle_button_style(p, false, 10.0))
                                .on_press(Message::CloseTrackMenu),
                            button(txt_semi("Guardar").size(12))
                                .padding([5, 12])
                                .style(accent_button_style(p, 10.0))
                                .on_press(Message::SaveTrackTrim),
                        ]
                        .spacing(6),
                    ]
                    .spacing(8),
                )
                .padding([8, 10]),
            ]
            .spacing(2)
            .into()
        }
    };

    let menu_w = match ctx.sub {
        TrackMenuSub::Playlists => 316.0_f32,
        _ => 240.0_f32,
    };
    // Exact rendered heights with 1px hairlines + [6, 11] item padding so flip math is pixel-accurate!
    let est_h = match ctx.sub {
        TrackMenuSub::Main => {
            if ctx.playlist_ctx.is_some() {
                478.0
            } else {
                436.0
            }
        }
        TrackMenuSub::Playlists => (200.0 + (app.playlists.len().min(5) as f32) * 52.0).max(248.0),
        TrackMenuSub::Note | TrackMenuSub::Trim => 184.0,
    };

    // Reserve top navigation bar (56px) and bottom floating player bar (92px) so menu NEVER overlaps them!
    let safe_top = 56.0_f32;
    let safe_bottom = (app.main_height - 92.0).max(safe_top + 120.0);
    let safe_right = (app.main_width - 16.0).max(menu_w + 16.0);

    // Flip horizontally to the left of the cursor when clicked near the right edge (e.g. `⋮` button!)
    let x = if ctx.pos.x + menu_w > safe_right {
        (ctx.pos.x - menu_w).clamp(16.0, (safe_right - menu_w).max(16.0))
    } else {
        ctx.pos.x.clamp(16.0, (safe_right - menu_w).max(16.0))
    };

    // Smart Nuvo vertical flip:
    // - Opens DOWNWARD when there is enough room above the player bar;
    // - Flips UPWARD (bottom anchored right at cursor) when in the lower part of the screen!
    let flipped_up = !(ctx.pos.y + est_h <= safe_bottom) && (ctx.pos.y - est_h >= safe_top || ctx.pos.y > (safe_top + safe_bottom) * 0.5);
    let y = if ctx.pos.y + est_h <= safe_bottom {
        ctx.pos.y.max(safe_top)
    } else if ctx.pos.y - est_h >= safe_top {
        ctx.pos.y - est_h
    } else {
        // On shorter windows, pick whichever side has more room and clamp safely above player bar
        if ctx.pos.y > (safe_top + safe_bottom) * 0.5 {
            (ctx.pos.y - est_h).max(safe_top)
        } else {
            (safe_bottom - est_h).max(safe_top)
        }
    };

    let menu_card = mouse_area(
        container(body)
            .width(menu_w)
            .padding([6, 5])
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(popover_bg(p))),
                border: Border {
                    color: panel_rim(p),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                    offset: iced::Vector::new(0.0, 14.0),
                    blur_radius: 36.0,
                },
                ..Default::default()
            }),
    )
    .on_press(Message::Noop);

    let backdrop = mouse_area(Space::new(Length::Fill, Length::Fill))
        .on_press(Message::CloseTrackMenu)
        .on_right_press(Message::CloseTrackMenu);

    let positioned = container(menu_card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: y,
            left: x,
            right: 0.0,
            bottom: 0.0,
        });

    crate::ui::motion::AnimatedPop::new(
        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill),
        app.menu_anim,
        if flipped_up { 8.0 } else { -8.0 },
    )
    .into()
}

/// Right-click menu of a playlist: play, queue, offline download and delete.
pub fn playlist_menu_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let Some(menu) = app.playlist_menu.as_ref() else {
        return Space::new(0, 0).into();
    };
    let danger_color = Color::from_rgb(0.85, 0.22, 0.28);
    let item = |icon: Element<'a, Message>, label: String, danger: bool, msg: Option<Message>| -> Element<'a, Message> {
        let enabled = msg.is_some();
        let fg = if !enabled {
            p.ink3
        } else if danger {
            danger_color
        } else {
            p.ink
        };
        let content = row![icon, txt_med(label).size(13).color(fg)]
            .align_y(Alignment::Center)
            .spacing(10);
        let mut b = button(content)
            .width(Length::Fill)
            .padding([9, 12])
            .style(move |_, status| button::Style {
                background: matches!(status, button::Status::Hovered)
                    .then(|| Background::Color(Color { a: 0.10, ..p.ink })),
                text_color: fg,
                border: Border { radius: 12.0.into(), ..Default::default() },
                ..Default::default()
            });
        if let Some(msg) = msg {
            b = b.on_press(msg);
        }
        b.into()
    };
    let act = |a: PlaylistAction| Some(Message::PlaylistMenuAction(a));
    let has = !menu.tracks.is_empty();
    let songs = menu
        .tracks
        .iter()
        .filter(|t| t.source != crate::api::TrackSource::Local)
        .count();
    let saved = menu
        .tracks
        .iter()
        .filter(|t| t.source != crate::api::TrackSource::Local && app.is_track_offline(t))
        .count();

    let subtitle = if menu.loading {
        "Cargando…".to_string()
    } else if saved > 0 {
        format!("{} canciones · {saved} sin conexión", menu.tracks.len())
    } else {
        format!("{} canciones", menu.tracks.len())
    };
    let mut body = column![
        column![
            txt_bold(menu.title.clone())
                .size(14)
                .color(p.ink)
                .wrapping(iced::widget::text::Wrapping::None),
            txt(subtitle).size(11.5).color(p.ink3),
        ]
        .spacing(2)
        .padding([6, 12])
        .width(Length::Fill),
        item(icons::play(13.0, p.ink2).into(), "Reproducir".into(), false, act(PlaylistAction::Play).filter(|_| has)),
        item(icons::play_next(14.0, p.ink2).into(), "Aleatorio".into(), false, act(PlaylistAction::Shuffle).filter(|_| has)),
        item(icons::queue(14.0, p.ink2).into(), "Añadir a la cola".into(), false, act(PlaylistAction::Enqueue).filter(|_| has)),
        item(icons::playlists(14.0, p.ink2).into(), "Abrir".into(), false, act(PlaylistAction::Open)),
    ]
    .spacing(1);

    if saved < songs {
        let label = if saved > 0 {
            format!("Descargar las que faltan ({})", songs - saved)
        } else {
            "Descargar para sin conexión".to_string()
        };
        body = body.push(item(icons::plus(14.0, p.ink2).into(), label, false, act(PlaylistAction::Download)));
    }
    if saved > 0 {
        body = body.push(item(
            icons::trash(13.0, p.ink2).into(),
            "Quitar descargas".into(),
            false,
            act(PlaylistAction::RemoveDownload),
        ));
    }
    if menu.id != "liked" {
        let (label, action) = if menu.confirm_delete {
            ("¿Seguro? Pulsa para eliminar", PlaylistAction::Delete)
        } else {
            ("Eliminar playlist", PlaylistAction::AskDelete)
        };
        body = body.push(item(icons::trash(13.0, danger_color).into(), label.into(), true, act(action)));
    }

    let width = 270.0_f32;
    let height = 360.0_f32;
    let x = menu.pos.x.min(app.main_width - width - 16.0).max(16.0);
    let flipped = menu.pos.y + height > app.main_height - 92.0;
    let y = if flipped { (menu.pos.y - height).max(56.0) } else { menu.pos.y.max(56.0) };

    let card = mouse_area(
        container(body)
            .width(width)
            .padding(6)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(popover_bg(p))),
                border: Border { radius: 18.0.into(), ..Default::default() },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                    offset: iced::Vector::new(0.0, 12.0),
                    blur_radius: 32.0,
                },
                ..Default::default()
            }),
    )
    .on_press(Message::Noop);
    let backdrop = mouse_area(Space::new(Length::Fill, Length::Fill))
        .on_press(Message::ClosePlaylistMenu)
        .on_right_press(Message::ClosePlaylistMenu);
    let positioned = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });

    crate::ui::motion::AnimatedPop::new(
        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill),
        app.menu_anim,
        if flipped { 8.0 } else { -8.0 },
    )
    .into()
}
