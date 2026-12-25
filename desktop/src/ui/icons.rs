use iced::widget::svg::{self, Svg};
use iced::{Color, Length};

fn icon_svg<'a>(body: &str, size: f32, color: Color) -> Svg<'a> {
    let raw = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    );
    Svg::new(svg::Handle::from_memory(raw.into_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

fn filled_svg<'a>(body: &str, size: f32, color: Color) -> Svg<'a> {
    let raw = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor">{body}</svg>"#
    );
    Svg::new(svg::Handle::from_memory(raw.into_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

pub fn vortex_logo<'a>(size: f32, color: Color) -> Svg<'a> {
    let raw = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none">
        <path d="M16 3C23.18 3 29 8.82 29 16C29 21.1 26.05 25.51 21.75 27.62C24.4 24.72 25.4 20.1 23.6 16.3C22.1 13.1 18.8 11.4 15.6 12C13.3 12.4 11.7 14.3 11.9 16.5C12.1 18.5 13.8 19.9 15.8 19.7C17.1 19.6 18.1 18.5 18 17.2C17.9 16.3 17.2 15.6 16.3 15.7" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"/>
        <path d="M16 29C8.82 29 3 23.18 3 16C3 10.9 5.95 6.49 10.25 4.38C7.6 7.28 6.6 11.9 8.4 15.7C9.9 18.9 13.2 20.6 16.4 20" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"/>
        <circle cx="16" cy="16" r="2.2" fill="currentColor"/>
    </svg>"#;
    Svg::new(svg::Handle::from_memory(raw.as_bytes().to_vec()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

pub fn home<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M3 10.5L12 3l9 7.5"/><path d="M5 9.5V20a1 1 0 0 0 1 1h4v-6h4v6h4a1 1 0 0 0 1-1V9.5"/>"#,
        size,
        c,
    )
}

pub fn library<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M4 19.5V4.5"/><path d="M9 19.5V4.5"/><path d="M14 5l6 14.5"/><path d="M14 19.5V5"/>"#,
        size,
        c,
    )
}

pub fn playlists<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M21 15V6"/><path d="M18.5 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z"/><path d="M12 12H3"/><path d="M16 6H3"/><path d="M12 18H3"/>"#,
        size,
        c,
    )
}

pub fn stats<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M18 20V10"/><path d="M12 20V4"/><path d="M6 20v-6"/>"#,
        size,
        c,
    )
}

pub fn equalizer<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#,
        size,
        c,
    )
}

pub fn search<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#,
        size,
        c,
    )
}

pub fn play<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(r#"<path d="M7 5.2v13.6c0 .9 1 1.4 1.7.9l10.6-6.8c.7-.4.7-1.4 0-1.8L8.7 4.3C8 3.8 7 4.3 7 5.2Z"/>"#, size, c)
}

pub fn pause<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(r#"<rect x="6" y="4.5" width="4.2" height="15" rx="1.4"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.4"/>"#, size, c)
}

pub fn prev<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(
        r#"<rect x="5" y="5" width="2.4" height="14" rx="1.2"/><path d="M18.6 5.6v12.8c0 .8-.9 1.3-1.6.8l-8.4-6.4c-.6-.4-.6-1.2 0-1.6l8.4-6.4c.7-.5 1.6 0 1.6.8Z"/>"#,
        size,
        c,
    )
}

pub fn next<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(
        r#"<rect x="16.6" y="5" width="2.4" height="14" rx="1.2"/><path d="M5.4 5.6v12.8c0 .8.9 1.3 1.6.8l8.4-6.4c.6-.4.6-1.2 0-1.6L7 4.8c-.7-.5-1.6 0-1.6.8Z"/>"#,
        size,
        c,
    )
}

pub fn shuffle<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/>"#,
        size,
        c,
    )
}

pub fn repeat<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/>"#,
        size,
        c,
    )
}

pub fn heart<'a>(size: f32, c: Color, filled: bool) -> Svg<'a> {
    if filled {
        filled_svg(
            r#"<path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/>"#,
            size,
            c,
        )
    } else {
        icon_svg(
            r#"<path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>"#,
            size,
            c,
        )
    }
}

pub fn lyrics<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"#,
        size,
        c,
    )
}

pub fn queue<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<line x1="3" y1="6" x2="21" y2="6"/><line x1="3" y1="12" x2="15" y2="12"/><line x1="3" y1="18" x2="15" y2="18"/><polygon points="18 12 22 15 18 18 18 12"/>"#,
        size,
        c,
    )
}

pub fn volume<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"#,
        size,
        c,
    )
}

pub fn palette<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<circle cx="13.5" cy="6.5" r=".8" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".8" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".8" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".8" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.9 0 1.6-.7 1.6-1.6 0-.4-.2-.8-.4-1.1-.3-.3-.4-.7-.4-1.1 0-.9.7-1.6 1.6-1.6H16c3.3 0 6-2.7 6-6 0-4.9-4.5-8.6-10-8.6Z"/>"#,
        size,
        c,
    )
}

pub fn settings<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>"#,
        size,
        c,
    )
}

pub fn folder_plus<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/><line x1="12" y1="11" x2="12" y2="17"/><line x1="9" y1="14" x2="15" y2="14"/>"#,
        size,
        c,
    )
}

pub fn link<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#,
        size,
        c,
    )
}

pub fn plus<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#, size, c)
}

pub fn bookmark<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>"#,
        size,
        c,
    )
}

pub fn refresh<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>"#,
        size,
        c,
    )
}

#[allow(dead_code)]
pub fn chevron_left<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<polyline points="15 18 9 12 15 6"/>"#, size, c)
}

#[allow(dead_code)]
pub fn chevron_right<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<polyline points="9 18 15 12 9 6"/>"#, size, c)
}

pub fn sparkles<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/><path d="M19 16l.9 2.1L22 19l-2.1.9L19 22l-.9-2.1L16 19l2.1-.9L19 16z"/>"#,
        size,
        c,
    )
}

pub fn music_note<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"#,
        size,
        c,
    )
}

pub fn win_minimize<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<line x1="5" y1="12" x2="19" y2="12"/>"#, size, c)
}

pub fn win_maximize<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<rect x="5" y="5" width="14" height="14" rx="2"/>"#, size, c)
}

pub fn win_close<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/>"#, size, c)
}

pub fn trash<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/>"#,
        size,
        c,
    )
}

pub fn sun<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<circle cx="12" cy="12" r="4"/><line x1="12" y1="2" x2="12" y2="4"/><line x1="12" y1="20" x2="12" y2="22"/><line x1="4.93" y1="4.93" x2="6.34" y2="6.34"/><line x1="17.66" y1="17.66" x2="19.07" y2="19.07"/><line x1="2" y1="12" x2="4" y2="12"/><line x1="20" y1="12" x2="22" y2="12"/><line x1="4.93" y1="19.07" x2="6.34" y2="17.66"/><line x1="17.66" y1="6.34" x2="19.07" y2="4.93"/>"#,
        size,
        c,
    )
}

pub fn moon<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>"#, size, c)
}

pub fn radio<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/>"#,
        size,
        c,
    )
}

pub fn user<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#,
        size,
        c,
    )
}

pub fn notch_pill<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<rect x="3" y="4" width="18" height="16" rx="3"/><rect x="7.5" y="4" width="9" height="4.5" rx="2" fill="currentColor"/>"#,
        size,
        c,
    )
}

pub fn more_dots<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(
        r#"<circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/>"#,
        size,
        c,
    )
}

pub fn more_vertical<'a>(size: f32, c: Color) -> Svg<'a> {
    filled_svg(
        r#"<circle cx="12" cy="5" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="19" r="1.8"/>"#,
        size,
        c,
    )
}

pub fn play_next<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<polygon points="5 4 15 12 5 20 5 4"/><line x1="19" y1="5" x2="19" y2="19"/>"#,
        size,
        c,
    )
}

pub fn share<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8"/><polyline points="16 6 12 2 8 6"/><line x1="12" y1="2" x2="12" y2="15"/>"#,
        size,
        c,
    )
}

pub fn scissors<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><line x1="20" y1="4" x2="8.12" y2="15.88"/><line x1="14.47" y1="14.48" x2="20" y2="20"/><line x1="8.12" y1="8.12" x2="12" y2="12"/>"#,
        size,
        c,
    )
}

pub fn edit_pen<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 1 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>"#,
        size,
        c,
    )
}

pub fn download<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#,
        size,
        c,
    )
}

pub fn thumbs_down<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(
        r#"<path d="M10 15v4a3 3 0 0 0 3 3l4-9V2H5.72a2 2 0 0 0-2 1.7l-1.38 9a2 2 0 0 0 2 2.3zm7-13h2.67A2.31 2.31 0 0 1 22 4v7a2.31 2.31 0 0 1-2.33 2H17"/>"#,
        size,
        c,
    )
}

pub fn minus_line<'a>(size: f32, c: Color) -> Svg<'a> {
    icon_svg(r#"<line x1="5" y1="12" x2="19" y2="12"/>"#, size, c)
}
