//! Library, artist and search pages of the Tempest edition: rounded cards and big covers,
//! the same look as the Android app.

use std::collections::BTreeMap;

use iced::widget::{
    button, column, container, horizontal_space, image, mouse_area, row, scrollable, stack,
    text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use super::{alpha, content_width, fill, fit, glass, pill_button, round_button, small};
use crate::ui::views::visible_rows;
use crate::api::{ArtistRelease, SearchEntityKind, TrackItem};
use crate::app::{
    LibraryTab, Message, PaletteFilter, SearchSource, SettingsTab, VortexApp, MAIN_SCROLL_ID,
};
use crate::theme::Palette;
use crate::ui::motion::AnimatedPop;
use crate::ui::{
    cover_box, format_ms, icons, popover_bg, thin_scrollbar_style, txt, txt_bold, txt_med, txt_semi,
};

const GAP: f32 = 14.0;
/// Rows built per list; playing still uses the whole list.
const MAX_ROWS: usize = 200;

fn inner_width(app: &VortexApp) -> f32 {
    content_width(app) - 44.0
}

fn page<'a>(app: &'a VortexApp, p: Palette, content: iced::widget::Column<'a, Message>) -> Element<'a, Message> {
    let content = content.spacing(18).padding([8, 22]).width(Length::Fill);
    let body: Element<'a, Message> = if app.look.layout == super::Layout::Movil {
        container(content.max_width(820)).width(Length::Fill).center_x(Length::Fill).into()
    } else {
        content.into()
    };
    scrollable(column![body, Space::with_height(18)])
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

fn card<'a>(app: &VortexApp, p: Palette, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(12)
        .width(Length::Fill)
        .style(glass(app, p, 30.0))
        .into()
}

fn note<'a>(app: &VortexApp, p: Palette, message: &'a str) -> Element<'a, Message> {
    card(app, p, container(txt(message).size(14).color(p.ink3)).padding(14))
}

fn heading<'a>(p: Palette, label: &'a str) -> Element<'a, Message> {
    txt_bold(label).size(20).color(p.ink).into()
}

/// Background of unselected controls: nearly solid when a photo is behind them.
fn quiet(app: &VortexApp, p: Palette) -> Color {
    if app.look.wallpaper {
        alpha(popover_bg(p), 0.86)
    } else {
        alpha(p.ink, 0.07)
    }
}

/// Rounded choice button: filled when selected.
fn chip<'a>(app: &VortexApp, p: Palette, label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
    let (bright, on_bright) = fill(app, p);
    let idle = quiet(app, p);
    let photo = app.look.wallpaper;
    button(txt_semi(label).size(13).color(if active { on_bright } else { p.ink }))
        .padding([8, 18])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if active {
                    bright
                } else if hovered && !photo {
                    alpha(p.ink, 0.14)
                } else {
                    idle
                })),
                border: Border { radius: 20.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

fn field<'a>(
    p: Palette,
    back: Color,
    placeholder: &str,
    value: &str,
    on_input: fn(String) -> Message,
    on_submit: Option<Message>,
    width: Length,
) -> Element<'a, Message> {
    let mut input = text_input(&crate::i18n::t(placeholder), value)
        .on_input(on_input)
        .padding([8, 6])
        .size(13)
        .width(Length::Fill)
        .style(move |_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: p.ink3,
            placeholder: p.ink3,
            value: p.ink,
            selection: alpha(p.accent, 0.35),
        });
    if let Some(msg) = on_submit {
        input = input.on_submit(msg);
    }
    container(
        row![icons::search(15.0, p.ink3), input]
            .align_y(Alignment::Center)
            .spacing(8),
    )
    .padding([2, 16])
    .width(width)
    .style(move |_| container::Style {
        background: Some(Background::Color(back)),
        border: Border { radius: 22.0.into(), ..Default::default() },
        ..Default::default()
    })
    .into()
}

/// How many square cards fit in a row, and the width of the cover inside each.
fn grid_size(width: f32, ideal: f32) -> (usize, f32) {
    let n = ((width + GAP) / (ideal + GAP)).floor().clamp(2.0, 8.0) as usize;
    let tile = ((width - GAP * (n as f32 - 1.0)) / n as f32).floor().min(ideal + 50.0);
    (n, tile - 20.0)
}

fn tile<'a>(
    app: &VortexApp,
    p: Palette,
    art: Element<'a, Message>,
    title: &str,
    sub: String,
    side: f32,
    open: Message,
) -> Element<'a, Message> {
    let info = column![
        txt_semi(fit(title, side - 8.0, 14.0))
            .size(14)
            .color(p.ink)
            .wrapping(iced::widget::text::Wrapping::None),
        txt(fit(&sub, side - 8.0, 12.0))
            .size(12)
            .color(p.ink3)
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(1)
    .padding([0, 4]);
    let body = container(column![art, info].spacing(8).width(side))
        .padding(10)
        .clip(true)
        .style(glass(app, p, 28.0));
    button(body)
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(open)
        .into()
}

fn grid<'a>(tiles: Vec<Element<'a, Message>>, per_row: usize) -> Element<'a, Message> {
    let mut all = column![].spacing(GAP);
    let mut line = row![].spacing(GAP);
    let mut used = 0;
    for t in tiles {
        line = line.push(t);
        used += 1;
        if used == per_row {
            all = all.push(line);
            line = row![].spacing(GAP);
            used = 0;
        }
    }
    if used > 0 {
        all = all.push(line);
    }
    all.into()
}

fn shelf<'a>(p: Palette, label: &'a str, tiles: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut strip = row![].spacing(GAP);
    for t in tiles {
        strip = strip.push(t);
    }
    let direction = scrollable::Direction::Horizontal(
        scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1),
    );
    column![
        heading(p, label),
        scrollable(container(strip).padding(iced::Padding { bottom: 12.0, ..iced::Padding::ZERO }))
            .direction(direction)
            .style(thin_scrollbar_style(p))
            .width(Length::Fill),
    ]
    .spacing(10)
    .into()
}

fn song<'a>(
    app: &'a VortexApp,
    p: Palette,
    tr: &TrackItem,
    room: f32,
    play: Message,
) -> Element<'a, Message> {
    let current = app.current_track().is_some_and(|c| c.id == tr.id);
    let liked = app.is_liked(&tr.id);
    let main = button(
        row![
            cover_box(app.cover_cache.get(&tr.id), 56.0, 16.0, p),
            container(
                column![
                    txt_semi(fit(&tr.title, room, 14.5))
                        .size(14.5)
                        .color(if current { p.accent } else { p.ink })
                        .wrapping(iced::widget::text::Wrapping::None),
                    txt(fit(&tr.artist, room, 12.0))
                        .size(12)
                        .color(p.ink3)
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(3)
            )
            .width(Length::Fill)
            .clip(true),
            txt(if tr.duration_ms > 0 { format_ms(tr.duration_ms) } else { String::new() })
                .size(11)
                .color(p.ink3),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 8])
    .style(crate::ui::nav_button_style(p, current))
    .on_press(play);
    let menu = || Message::OpenTrackMenu { track: tr.clone(), playlist_ctx: None };
    let mut line = row![
        main,
        small(
            icons::heart(15.0, if liked { p.accent } else { p.ink2 }, liked).into(),
            p,
            Message::ToggleLike(tr.clone()),
        ),
        small(icons::more_dots(14.0, p.ink2).into(), p, menu()),
    ]
    .align_y(Alignment::Center)
    .spacing(2);
    if let Some(pid) = app.selected_playlist_id.as_ref() {
        line = line.push(small(
            icons::plus(14.0, p.ink2).into(),
            p,
            Message::AddTrackToPlaylist(pid.clone(), tr.clone()),
        ));
    }
    mouse_area(line).on_right_press(menu()).into()
}

/// Height of one line of songs; lists only build the lines that are on screen.
const ROW_H: f32 = 70.0;

/// Songs in one or two columns inside a card.
fn songs<'a>(
    app: &'a VortexApp,
    p: Palette,
    list: &[&TrackItem],
    play: impl Fn(usize) -> Message,
) -> Element<'a, Message> {
    let width = inner_width(app);
    let columns = if width > 880.0 { 2 } else { 1 };
    let room = width / columns as f32 - 210.0;
    let shown = list.len().min(MAX_ROWS);
    let rows = shown.div_ceil(columns);
    let (first, last) = visible_rows(app, 250.0, ROW_H, rows);
    let mut all = column![Space::with_height(first as f32 * ROW_H)];
    for start in (first..last).map(|r| r * columns) {
        let mut line = row![].spacing(14);
        for i in start..start + columns {
            if i < shown {
                line = line.push(container(song(app, p, list[i], room, play(i))).width(Length::Fill));
            } else {
                line = line.push(Space::with_width(Length::Fill));
            }
        }
        all = all.push(container(line).height(ROW_H));
    }
    all = all.push(Space::with_height((rows - last) as f32 * ROW_H));
    if list.len() > shown {
        all = all.push(
            container(
                txt(format!("Mostrando {shown} de {} canciones", list.len()))
                    .size(12)
                    .color(p.ink3),
            )
            .padding(10),
        );
    }
    card(app, p, all)
}

fn play_buttons<'a>(app: &VortexApp, p: Palette, tracks: &[TrackItem]) -> iced::widget::Row<'a, Message> {
    let (bright, on_bright) = fill(app, p);
    row![
        pill_button("Reproducir", bright, on_bright, Message::PlayFromList(tracks.to_vec(), 0)),
        pill_button("Aleatorio", quiet(app, p), p.ink, Message::PlayShuffled(tracks.to_vec())),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

pub fn library(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let (bright, on_bright) = fill(app, p);
    let width = inner_width(app);
    let header = row![
        txt_bold("Biblioteca").size(30).color(p.ink),
        horizontal_space(),
        field(p, quiet(app, p), "Buscar en tu biblioteca", &app.library_filter, Message::LibraryFilterChanged, None, Length::Fixed(240.0)),
    ]
    .align_y(Alignment::Center)
    .spacing(10);

    let mut bar = row![].spacing(8).align_y(Alignment::Center);
    for (label, tab) in [
        ("Todo", LibraryTab::All),
        ("Me gusta", LibraryTab::Liked),
        ("En este equipo", LibraryTab::Local),
        ("Álbumes", LibraryTab::Albums),
        ("Carpetas", LibraryTab::Folders),
    ] {
        bar = bar.push(chip(app, p, label, app.library_tab == tab, Message::SetLibraryTab(tab)));
    }
    let actions = row![
        pill_button("Crear playlist", bright, on_bright, Message::OpenCreatePlaylistModal),
        pill_button("Importar playlist", quiet(app, p), p.ink, Message::OpenImportModal),
    ]
    .spacing(10);
    let actions = if app.offline_dl_active {
        actions.push(pill_button(
            "Cancelar descarga",
            quiet(app, p),
            p.ink,
            Message::CancelOfflineDownloads,
        ))
    } else {
        actions
    };
    let toolbar: Element<'_, Message> = if width > 900.0 {
        row![bar, horizontal_space(), actions].align_y(Alignment::Center).into()
    } else {
        column![bar, actions].spacing(10).into()
    };

    let q = app.library_filter.trim().to_lowercase();
    let matches = |t: &TrackItem| {
        q.is_empty()
            || t.title.to_lowercase().contains(&q)
            || t.artist.to_lowercase().contains(&q)
            || t.album.to_lowercase().contains(&q)
    };
    let (per_row, side) = grid_size(width, 190.0);

    let body: Element<'_, Message> = match app.library_tab {
        LibraryTab::All => {
            let mut tiles = Vec::new();
            if q.is_empty() || "canciones que te gustan".contains(&q) {
                let heart = container(icons::heart(side * 0.34, on_bright, true))
                    .width(side)
                    .height(side)
                    .center_x(side)
                    .center_y(side)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bright)),
                        border: Border { radius: 22.0.into(), ..Default::default() },
                        ..Default::default()
                    });
                let liked = tile(
                    app,
                    p,
                    heart.into(),
                    "Canciones que te gustan",
                    format!("{} canciones", app.liked_tracks.len()),
                    side,
                    Message::SetLibraryTab(LibraryTab::Liked),
                );
                tiles.push(
                    mouse_area(liked)
                        .on_right_press(Message::OpenPlaylistMenu {
                            id: "liked".into(),
                            title: "Canciones que te gustan".into(),
                            confirm_delete: false,
                        })
                        .into(),
                );
            }
            for pl in app.playlists.iter().filter(|pl| q.is_empty() || pl.title.to_lowercase().contains(&q)) {
                let cover = app.entity_covers.get(&format!("pl:{}", pl.id)).or_else(|| {
                    pl.first_track_id.as_deref().and_then(|id| app.cover_cache.get(id))
                });
                let open = tile(
                    app,
                    p,
                    cover_box(cover, side, 22.0, p),
                    &pl.title,
                    format!("{} canciones", pl.track_count),
                    side,
                    Message::OpenPlaylist(pl.id.clone()),
                );
                let menu = || Message::OpenPlaylistMenu {
                    id: pl.id.clone(),
                    title: pl.title.clone(),
                    confirm_delete: false,
                };
                let buttons = row![
                    round_button(
                        icons::play(12.0, on_bright).into(),
                        34.0,
                        bright,
                        alpha(bright, 0.85),
                        Message::PlayPlaylistById(pl.id.clone()),
                    ),
                    horizontal_space(),
                    round_button(
                        icons::more_dots(14.0, p.ink).into(),
                        34.0,
                        quiet(app, p),
                        alpha(p.ink, 0.14),
                        menu(),
                    ),
                ]
                .align_y(Alignment::Center)
                .padding([0, 10])
                .width(side + 20.0);
                let both = column![open, buttons].spacing(6);
                tiles.push(mouse_area(both).on_right_press(menu()).into());
            }
            grid(tiles, per_row)
        }
        LibraryTab::Liked | LibraryTab::Local => {
            let liked = app.library_tab == LibraryTab::Liked;
            let source = if liked { &app.liked_tracks } else { &app.local_tracks };
            let found: Vec<&TrackItem> = source.iter().filter(|t| matches(t)).collect();
            if found.is_empty() {
                note(
                    app,
                    p,
                    if liked {
                        "Todavía no tienes canciones en Me gusta."
                    } else {
                        "No hay canciones locales todavía. Añade una carpeta de música en Ajustes."
                    },
                )
            } else {
                let owned: Vec<TrackItem> = found.iter().map(|t| (*t).clone()).collect();
                column![
                    row![
                        play_buttons(app, p, &owned),
                        txt(format!("{} canciones", owned.len())).size(13).color(p.ink3),
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center),
                    songs(app, p, &found, move |i| Message::PlayFromList(owned.clone(), i)),
                ]
                .spacing(14)
                .into()
            }
        }
        LibraryTab::Albums => {
            let mut albums: BTreeMap<String, Vec<TrackItem>> = BTreeMap::new();
            for tr in app.local_tracks.iter().filter(|t| matches(t)) {
                let key = if tr.album.trim().is_empty() { "Sin álbum".to_string() } else { tr.album.clone() };
                albums.entry(key).or_default().push(tr.clone());
            }
            if albums.is_empty() {
                note(app, p, "Añade carpetas de música para ver tus álbumes.")
            } else {
                let tiles = albums
                    .into_iter()
                    .map(|(name, tracks)| {
                        let first = tracks.first();
                        let cover = first.and_then(|t| app.cover_cache.get(&t.id));
                        let artist = first.map(|t| t.artist.clone()).unwrap_or_default();
                        let sub = format!("{artist} · {}", tracks.len());
                        tile(app, p, cover_box(cover, side, 22.0, p), &name, sub, side, Message::PlayFromList(tracks, 0))
                    })
                    .collect();
                grid(tiles, per_row)
            }
        }
        LibraryTab::Folders => {
            if app.local_roots.is_empty() {
                note(app, p, "No has añadido carpetas locales todavía.")
            } else {
                let mut all = column![].spacing(10);
                for root in &app.local_roots {
                    all = all.push(card(
                        app,
                        p,
                        row![
                            column![
                                txt_semi(root.path.clone()).size(14).color(p.ink),
                                txt(format!("{} archivos · estado: {}", root.files, root.status)).size(12).color(p.ink3),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            small(icons::trash(15.0, p.ink2).into(), p, Message::RemoveLocalRoot(root.id)),
                        ]
                        .align_y(Alignment::Center)
                        .padding(6),
                    ));
                }
                all.into()
            }
        }
    };

    page(app, p, column![header, toolbar, body])
}

// ---------------------------------------------------------------------------
// Artist
// ---------------------------------------------------------------------------

pub fn artist<'a>(app: &'a VortexApp, p: Palette, latest: Option<&'a ArtistRelease>) -> Element<'a, Message> {
    let info = &app.artist_page;
    let width = inner_width(app);
    let (bright, on_bright) = fill(app, p);

    let mut head = column![].spacing(12).padding(6);
    if let Some(picture) = app.artist_backdrop.as_ref() {
        head = head.push(
            image(picture.sharp_banner.clone())
                .width(Length::Fill)
                .content_fit(iced::ContentFit::Contain),
        );
    }
    let listeners = info.monthly_listeners.clone().unwrap_or_else(|| {
        if info.tracks.is_empty() { String::new() } else { format!("{} canciones", info.tracks.len()) }
    });
    let buttons = row![
        play_buttons(app, p, &info.tracks),
        round_button(
            icons::plus(16.0, p.ink).into(),
            42.0,
            alpha(p.ink, 0.07),
            alpha(p.ink, 0.14),
            Message::EnqueueTracks(info.tracks.clone()),
        ),
        round_button(
            icons::more_dots(16.0, p.ink2).into(),
            42.0,
            alpha(p.ink, 0.07),
            alpha(p.ink, 0.14),
            Message::OpenSettings(SettingsTab::Youtube),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    head = head.push(
        column![
            txt_bold(info.name.clone()).size(34).color(p.ink),
            txt(listeners).size(13).color(p.ink3),
            Space::with_height(8),
            buttons,
        ]
        .spacing(2)
        .padding([0, 10]),
    );
    let mut body = column![card(app, p, head)];

    if info.tracks.is_empty() {
        body = body.push(note(
            app,
            p,
            if app.artist_loading {
                "Cargando canciones desde YouTube Music…"
            } else {
                "No se encontraron canciones para este artista."
            },
        ));
    } else {
        let first = if width > 880.0 { 10 } else { 6 };
        let limit = if app.artist_show_all { info.tracks.len() } else { first.min(info.tracks.len()) };
        let shown: Vec<&TrackItem> = info.tracks[..limit].iter().collect();
        let mut title = row![
            heading(p, "Canciones populares"),
            txt(format!("· {}", info.tracks.len())).size(13).color(p.ink3),
            horizontal_space(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if info.tracks.len() > first {
            let label = if app.artist_show_all { "Mostrar menos" } else { "Mostrar todas" };
            title = title.push(chip(app, p, label, false, Message::ToggleArtistShowAll));
        }
        // The artist page is already capped while collapsed, so the whole list is built when asked.
        let columns = if width > 880.0 { 2 } else { 1 };
        let room = width / columns as f32 - 210.0;
        let rows = shown.len().div_ceil(columns);
        // The header is the banner (four times wider than tall) plus name and buttons.
        let top = if app.artist_backdrop.is_some() { width * 0.26 + 300.0 } else { 300.0 };
        let (first, last) = visible_rows(app, top, ROW_H, rows);
        let mut all = column![Space::with_height(first as f32 * ROW_H)];
        for start in (first..last).map(|r| r * columns) {
            let mut line = row![].spacing(14);
            for i in start..start + columns {
                if let Some(tr) = shown.get(i) {
                    let play = Message::PlayFromList(info.tracks.clone(), i);
                    line = line.push(container(song(app, p, tr, room, play)).width(Length::Fill));
                } else {
                    line = line.push(Space::with_width(Length::Fill));
                }
            }
            all = all.push(container(line).height(ROW_H));
        }
        all = all.push(Space::with_height((rows - last) as f32 * ROW_H));
        body = body.push(column![title, card(app, p, all)].spacing(10));
    }

    let side = 160.0;
    let open_release = |r: &ArtistRelease| Message::OpenAlbum(r.id.clone(), r.title.clone(), r.cover_url.clone());
    let release = |r: &ArtistRelease, sub: String| {
        let cover = app.entity_covers.get(&format!("rel:{}", r.id));
        tile(app, p, cover_box(cover, side, 22.0, p), &r.title, sub, side, open_release(r))
    };

    if let Some(new) = latest {
        let cover = app.entity_covers.get(&format!("rel:{}", new.id));
        let sub = match &new.year {
            Some(y) => format!("{}, {y}", new.kind.latest_label()),
            None => new.kind.latest_label().to_string(),
        };
        body = body.push(card(
            app,
            p,
            row![
                cover_box(cover, 120.0, 22.0, p),
                column![
                    txt_bold("LO ÚLTIMO").size(11).color(p.accent),
                    txt_bold(fit(&new.title, width - 320.0, 22.0)).size(22).color(p.ink),
                    txt(sub).size(13).color(p.ink3),
                    Space::with_height(8),
                    pill_button("Abrir", bright, on_bright, open_release(new)),
                ]
                .spacing(2),
            ]
            .spacing(18)
            .align_y(Alignment::Center),
        ));
    }

    for (label, list) in [("Álbumes", &info.albums), ("Sencillos y EP", &info.singles)] {
        if !list.is_empty() {
            let tiles = list.iter().map(|r| release(r, r.year.clone().unwrap_or_default())).collect();
            body = body.push(shelf(p, label, tiles));
        }
    }

    if !info.similar.is_empty() {
        let tiles = info
            .similar
            .iter()
            .map(|s| {
                let cover = app.circle_covers.get(&format!("sim:{}", s.id));
                tile(
                    app,
                    p,
                    cover_box(cover, 130.0, 65.0, p),
                    &s.name,
                    "Artista".to_string(),
                    130.0,
                    Message::OpenArtist(Some(s.id.clone()), s.name.clone(), s.cover_url.clone()),
                )
            })
            .collect();
        body = body.push(shelf(p, "Artistas similares", tiles));
    }

    page(app, p, body)
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

pub fn search(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let (bright, on_bright) = fill(app, p);

    let mut sources = row![].spacing(8);
    for (label, source) in [
        ("Todo", SearchSource::All),
        ("YouTube Music", SearchSource::YouTube),
        ("SoundCloud", SearchSource::SoundCloud),
        ("Local", SearchSource::Local),
    ] {
        sources = sources.push(chip(app, p, label, app.search_source == source, Message::SetSearchSource(source)));
    }
    let link = row![
        field(
            p,
            quiet(app, p),
            "Pega un enlace de YouTube, SoundCloud, Spotify, Apple Music, Deezer o TikTok…",
            &app.link_input,
            Message::LinkInputChanged,
            Some(Message::SubmitLink),
            Length::Fill,
        ),
        pill_button("Abrir enlace", bright, on_bright, Message::SubmitLink),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut body = column![txt_bold("Buscar").size(30).color(p.ink), sources, link];

    if !app.search_entities.is_empty() {
        let side = 130.0;
        let tiles = app
            .search_entities
            .iter()
            .take(16)
            .filter_map(|e| {
                let (radius, open) = match e.kind {
                    SearchEntityKind::Artist => (
                        side / 2.0,
                        Message::OpenArtist(Some(e.id.clone()), e.title.clone(), e.cover_url.clone()),
                    ),
                    SearchEntityKind::Album => (
                        22.0,
                        Message::OpenAlbum(e.id.clone(), e.title.clone(), e.cover_url.clone()),
                    ),
                    SearchEntityKind::Playlist => return None,
                };
                let cover = app.entity_covers.get(&e.id);
                let art = cover_box(cover, side, radius, p);
                Some(tile(app, p, art, &e.title, e.kind.label().to_string(), side, open))
            })
            .collect::<Vec<_>>();
        if !tiles.is_empty() {
            body = body.push(shelf(p, "Artistas y álbumes", tiles));
        }
    }

    if app.search_results.is_empty() {
        body = body.push(note(
            app,
            p,
            if app.searching {
                "Buscando en YouTube, SoundCloud y tu biblioteca…"
            } else {
                "Escribe en el buscador de arriba (Ctrl K) o pega un enlace."
            },
        ));
    } else {
        let found: Vec<&TrackItem> = app.search_results.iter().collect();
        body = body.push(
            row![
                heading(p, "Canciones"),
                txt(format!("· {}", found.len())).size(13).color(p.ink3),
                horizontal_space(),
                pill_button("Reproducir todo", bright, on_bright, Message::PlaySearchIndex(0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        body = body.push(songs(app, p, &found, Message::PlaySearchIndex));
    }

    page(app, p, body)
}

// ---------------------------------------------------------------------------
// Search popup (what shows while typing in the top bar)
// ---------------------------------------------------------------------------

const POPUP_WIDTH: f32 = 720.0;
const POPUP_ROOM: f32 = POPUP_WIDTH - 260.0;

/// A whole row that reacts to the mouse, used for the best result.
fn soft<'a>(p: Palette, content: impl Into<Element<'a, Message>>, msg: Message) -> Element<'a, Message> {
    button(content)
        .width(Length::Fill)
        .padding(12)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(alpha(
                p.ink,
                if matches!(status, button::Status::Hovered) { 0.11 } else { 0.06 },
            ))),
            border: Border { radius: 24.0.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

fn small_label<'a>(p: Palette, label: &'a str) -> Element<'a, Message> {
    txt_bold(label).size(13).color(p.ink3).into()
}

/// Round pictures for artists, rounded squares for albums, side by side.
fn popup_entities<'a>(app: &'a VortexApp, p: Palette) -> Option<Element<'a, Message>> {
    let side = 92.0;
    let mut strip = row![].spacing(14);
    let mut count = 0;
    for e in &app.search_entities {
        let (radius, open, keep) = match e.kind {
            SearchEntityKind::Artist => (
                side / 2.0,
                Message::OpenArtist(Some(e.id.clone()), e.title.clone(), e.cover_url.clone()),
                matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Artists),
            ),
            SearchEntityKind::Album => (
                18.0,
                Message::OpenAlbum(e.id.clone(), e.title.clone(), e.cover_url.clone()),
                matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Albums),
            ),
            SearchEntityKind::Playlist => continue,
        };
        if !keep || count == 6 {
            continue;
        }
        count += 1;
        let art = cover_box(app.entity_covers.get(&e.id), side, radius, p);
        strip = strip.push(
            button(
                column![
                    art,
                    txt_semi(fit(&e.title, side, 12.5))
                        .size(12.5)
                        .color(p.ink)
                        .wrapping(iced::widget::text::Wrapping::None),
                    txt(e.kind.label()).size(11).color(p.ink3),
                ]
                .width(side)
                .spacing(3)
                .align_x(Alignment::Center),
            )
            .padding(0)
            .style(|_, _| button::Style::default())
            .on_press(open),
        );
    }
    (count > 0).then(|| {
        let direction = scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(0).scroller_width(0),
        );
        scrollable(strip).direction(direction).width(Length::Fill).into()
    })
}

fn popup_body<'a>(app: &'a VortexApp, p: Palette) -> iced::widget::Column<'a, Message> {
    let q = app.search_query.trim();
    let (bright, on_bright) = fill(app, p);
    let mut body = column![].spacing(12);

    if q.is_empty() {
        let recents = &app.config.recent_searches;
        if !recents.is_empty() {
            let mut chips = row![].spacing(8);
            for item in recents.iter().take(5) {
                chips = chips.push(
                    button(txt_med(fit(&item.label, 110.0, 13.0)).size(13).color(p.ink))
                        .padding([8, 16])
                        .style(crate::ui::subtle_button_style(p, false, 20.0))
                        .on_press(Message::ClickRecentSearch(item.clone())),
                );
            }
            body = body.push(small_label(p, "Búsquedas recientes")).push(chips);
        }
        if app.history.is_empty() {
            body = body.push(txt("Escribe el nombre de una canción o un artista.").size(14).color(p.ink3));
        } else {
            body = body.push(small_label(p, "Escuchado hace poco"));
            let mut list = column![].spacing(2);
            for (i, tr) in app.history.iter().take(5).enumerate() {
                list = list.push(song(app, p, tr, POPUP_ROOM, Message::PlayFromList(app.history.clone(), i)));
            }
            body = body.push(list);
        }
        return body;
    }

    let mut filters = row![].spacing(8);
    for (label, filter) in [
        ("Todo", PaletteFilter::All),
        ("Canciones", PaletteFilter::Songs),
        ("Artistas", PaletteFilter::Artists),
        ("Álbumes", PaletteFilter::Albums),
        ("Playlists", PaletteFilter::Playlists),
    ] {
        filters = filters.push(chip(app, p, label, app.palette_filter == filter, Message::SetPaletteFilter(filter)));
    }
    body = body.push(filters);

    if app.searching && app.search_results.is_empty() && app.search_entities.is_empty() {
        return body.push(container(txt("Buscando…").size(14).color(p.ink3)).padding(16));
    }

    // Best result, big: an artist if there is one, otherwise the first song.
    if app.palette_filter == PaletteFilter::All {
        let artist = app
            .search_top_entity
            .as_ref()
            .filter(|e| e.kind == SearchEntityKind::Artist);
        let best = if let Some(a) = artist {
            let cover = app
                .entity_covers
                .get(&a.id)
                .or_else(|| app.search_results.first().and_then(|t| app.cover_cache.get(&t.id)));
            Some((
                cover_box(cover, 88.0, 44.0, p),
                a.title.as_str(),
                a.kind.label(),
                Message::OpenArtist(Some(a.id.clone()), a.title.clone(), a.cover_url.clone()),
                Message::PlayArtistTop(a.title.clone()),
            ))
        } else {
            app.search_results.first().map(|t| {
                (
                    cover_box(app.cover_cache.get(&t.id), 88.0, 18.0, p),
                    t.title.as_str(),
                    t.artist.as_str(),
                    Message::PlayFromList(app.search_results.clone(), 0),
                    Message::PlayFromList(app.search_results.clone(), 0),
                )
            })
        };
        if let Some((art, title, sub, open, play)) = best {
            let info = column![
                txt_bold("MEJOR RESULTADO").size(10).color(p.accent),
                txt_bold(fit(title, POPUP_ROOM, 20.0))
                    .size(20)
                    .color(p.ink)
                    .wrapping(iced::widget::text::Wrapping::None),
                txt(fit(sub, POPUP_ROOM, 13.0))
                    .size(13)
                    .color(p.ink3)
                    .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(3);
            let main = soft(
                p,
                row![art, container(info).width(Length::Fill).clip(true)]
                    .spacing(16)
                    .align_y(Alignment::Center),
                open,
            );
            body = body.push(
                row![
                    main,
                    round_button(
                        icons::play(20.0, on_bright).into(),
                        60.0,
                        bright,
                        alpha(bright, 0.85),
                        play,
                    ),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
    }

    if let Some(entities) = popup_entities(app, p) {
        body = body.push(entities);
    }

    if matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Songs) && !app.search_results.is_empty() {
        let limit = if app.palette_filter == PaletteFilter::Songs { 8 } else { 4 };
        let mut list = column![].spacing(2);
        for (i, tr) in app.search_results.iter().take(limit).enumerate() {
            list = list.push(song(app, p, tr, POPUP_ROOM, Message::PlayFromList(app.search_results.clone(), i)));
        }
        body = body.push(small_label(p, "Canciones")).push(list);
    }

    if matches!(app.palette_filter, PaletteFilter::All | PaletteFilter::Playlists) {
        let low = q.to_lowercase();
        for pl in app.playlists.iter().filter(|pl| pl.title.to_lowercase().contains(&low)).take(4) {
            body = body.push(soft(
                p,
                row![
                    txt_semi(pl.title.clone()).size(14).color(p.ink),
                    horizontal_space(),
                    txt(format!("Playlist · {} canciones", pl.track_count)).size(12).color(p.ink3),
                ]
                .align_y(Alignment::Center),
                Message::OpenPlaylist(pl.id.clone()),
            ));
        }
    }

    body.push(
        container(pill_button("Ver todos los resultados", alpha(p.ink, 0.09), p.ink, Message::OpenFullSearch))
            .center_x(Length::Fill),
    )
}

pub fn popup(app: &VortexApp, p: Palette) -> Element<'_, Message> {
    let list = scrollable(container(popup_body(app, p)).padding(18))
        .style(thin_scrollbar_style(p));
    let panel = container(list)
        .width(POPUP_WIDTH)
        .max_height(660.0)
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(popover_bg(p))),
            border: Border { radius: 32.0.into(), ..Default::default() },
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
    let placed = container(mouse_area(panel).on_press(Message::Noop))
        .center_x(Length::Fill)
        .padding(iced::Padding { top: 8.0, bottom: 16.0, ..iced::Padding::ZERO });
    AnimatedPop::new(
        column![
            Space::with_height(52),
            stack![click_away, placed].width(Length::Fill).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
        app.palette_anim,
        -10.0,
    )
    .into()
}
