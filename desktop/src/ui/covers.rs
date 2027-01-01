use std::sync::atomic::{AtomicU32, Ordering};

use iced::widget::image;
use iced::Color;

/// Active decoded cover resolution (128 = RAM saver, 256 = Crisp default, 384 = Ultra HD)
static COVER_TARGET_PX: AtomicU32 = AtomicU32::new(256);

pub fn set_cover_quality_px(px: u32) {
    let clean = match px {
        0..=160 => 128,
        161..=300 => 256,
        _ => 384,
    };
    COVER_TARGET_PX.store(clean, Ordering::Relaxed);
}

pub fn cover_quality_px() -> u32 {
    COVER_TARGET_PX.load(Ordering::Relaxed)
}

/// Processed cover image ready for GPU rendering:
/// center-cropped square 256x256 with silky anti-aliased rounded corners + dominant accent color.
#[derive(Debug, Clone)]
pub struct ProcessedCover {
    pub handle: image::Handle,
    pub accent: Color,
}

pub fn process_cover_bytes(raw: &[u8]) -> ProcessedCover {
    if let Ok(dyn_img) = ::image::load_from_memory(raw) {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w > 0 && h > 0 {
            // 1. Center-crop to square
            let side = w.min(h);
            let ox = (w - side) / 2;
            let oy = (h - side) / 2;
            let cropped = ::image::imageops::crop_imm(&rgba, ox, oy, side, side).to_image();

            // 2. Resize cleanly to user-selected Cover Quality (128 / 256 / 384 px) with crisp Lanczos3!
            let target = cover_quality_px();
            let filter = if target >= 256 {
                ::image::imageops::FilterType::Lanczos3
            } else {
                ::image::imageops::FilterType::Triangle
            };
            let mut sq = if side != target {
                ::image::imageops::resize(&cropped, target, target, filter)
            } else {
                cropped
            };

            // 3. Extract vibrant dominant accent color (ignoring very dark/bright washed pixels)
            let accent = extract_accent(&sq);

            // 4. Apply silky anti-aliased SDF rounded corners (proportional ~8% radius)
            // Tempest uses rounder covers, like the Android app.
            let corner = if crate::ui::tempest::ENABLED { 0.14 } else { 0.078 };
            round_corners_aa(&mut sq, target as f32 * corner);

            let pixels = sq.into_raw();
            return ProcessedCover {
                handle: image::Handle::from_rgba(target, target, pixels),
                accent,
            };
        }
    }

    // Graceful fallback (e.g. WebP or unusual format): let iced decode directly
    ProcessedCover {
        handle: image::Handle::from_bytes(raw.to_vec()),
        accent: Color::from_rgb(0.65, 0.50, 0.90),
    }
}

/// Profile avatar pair:
/// - `tile`: 192x192 with silky anti-aliased 30px rounded corners (matches 26/164 profile gate tile)
/// - `circle`: 192x192 circular avatar for the 24x24 top-bar switcher & artist picker chips
#[derive(Debug, Clone)]
pub struct ProcessedProfileAvatar {
    pub tile: image::Handle,
    pub circle: image::Handle,
}

pub fn process_profile_avatar_bytes(raw: &[u8]) -> Option<ProcessedProfileAvatar> {
    let dyn_img = ::image::load_from_memory(raw).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let side = w.min(h);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let cropped = ::image::imageops::crop_imm(&rgba, ox, oy, side, side).to_image();
    let target = 160u32;
    let sq = if side != target {
        ::image::imageops::resize(&cropped, target, target, ::image::imageops::FilterType::Triangle)
    } else {
        cropped
    };

    let mut tile_img = sq.clone();
    round_corners_aa(&mut tile_img, 25.0);

    let circle_sz = 64u32;
    let mut circle_img = ::image::imageops::resize(&sq, circle_sz, circle_sz, ::image::imageops::FilterType::Triangle);
    let half = circle_sz as f32 * 0.5;
    let r = half - 1.0;
    for y in 0..circle_sz {
        for x in 0..circle_sz {
            let dx = (x as f32 + 0.5) - half;
            let dy = (y as f32 + 0.5) - half;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r - 1.0 {
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                let px = circle_img.get_pixel_mut(x, y);
                px[3] = ((px[3] as f32) * cov).round() as u8;
            }
        }
    }

    Some(ProcessedProfileAvatar {
        tile: image::Handle::from_rgba(target, target, tile_img.into_raw()),
        circle: image::Handle::from_rgba(circle_sz, circle_sz, circle_img.into_raw()),
    })
}

/// Center-cropped 256x256 circular avatar with smooth anti-aliased alpha edge
/// (used for Artist avatars in "Más como ...", "Artistas similares", and Search).
pub fn process_circle_cover_bytes(raw: &[u8]) -> ProcessedCover {
    if let Ok(dyn_img) = ::image::load_from_memory(raw) {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w > 0 && h > 0 {
            let side = w.min(h);
            let ox = (w - side) / 2;
            let oy = (h - side) / 2;
            let cropped = ::image::imageops::crop_imm(&rgba, ox, oy, side, side).to_image();
            let target = cover_quality_px().min(256);
            let filter = if target >= 256 {
                ::image::imageops::FilterType::Lanczos3
            } else {
                ::image::imageops::FilterType::Triangle
            };
            let mut sq = if side != target {
                ::image::imageops::resize(&cropped, target, target, filter)
            } else {
                cropped
            };
            let accent = extract_accent(&sq);
            let half = target as f32 * 0.5;
            let r = half - 1.0;
            for y in 0..target {
                for x in 0..target {
                    let dx = (x as f32 + 0.5) - half;
                    let dy = (y as f32 + 0.5) - half;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > r - 1.0 {
                        let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                        let px = sq.get_pixel_mut(x, y);
                        px[3] = ((px[3] as f32) * cov).round() as u8;
                    }
                }
            }
            return ProcessedCover {
                handle: image::Handle::from_rgba(target, target, sq.into_raw()),
                accent,
            };
        }
    }
    process_cover_bytes(raw)
}

/// Exact 2-layer Nuvo Artist Backdrop computed 100% in pure Rust:
/// 1. `ambient_blur`: full-window heavily blurred + saturated atmospheric wash (Field.tsx `<Backdrop>`).
/// 2. `sharp_banner`: crisp wide banner anchored at `object-position: 50% 32%` with Nuvo's exact
///    `.banner` vertical mask (`46% -> 66% (0.62) -> 100% (0.0)`) and `.shade` top/bottom dark veil.
#[derive(Debug, Clone)]
pub struct ProcessedArtistBackdrop {
    pub sharp_banner: image::Handle,
    pub ambient_blur: image::Handle,
    pub accent: Color,
}

pub fn process_artist_backdrop(raw: &[u8], deep: Color) -> ProcessedArtistBackdrop {
    if let Ok(dyn_img) = ::image::load_from_memory(raw) {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w > 0 && h > 0 {
            let accent = extract_accent(&rgba);

            // === LAYER 1: Sharp wide banner framed at Nuvo's exact `object-position: 50% 32%` ===
            // Target aspect ~2.85 (960x336 saves 44% GPU atlas + RAM while staying crisp!)
            // Tempest shows the photo as a card of its own: wider, with nothing faded or darkened.
            let tempest = crate::ui::tempest::ENABLED;
            let (target_w, target_h) = if tempest { (1440u32, 360u32) } else { (960u32, 336u32) };
            let target_aspect = target_w as f32 / target_h as f32;
            let src_aspect = w as f32 / h as f32;

            let (crop_x, crop_y, crop_w, crop_h) = if src_aspect > target_aspect {
                let cw = ((h as f32) * target_aspect).round().min(w as f32) as u32;
                let cx = (w - cw) / 2;
                (cx, 0, cw.max(1), h)
            } else {
                let ch = ((w as f32) / target_aspect).round().min(h as f32) as u32;
                // Exact `object-position: 50% 32%` so forehead, bangs & both eyes stay framed!
                let cy = (((h - ch) as f32) * 0.32).round() as u32;
                (0, cy.min(h.saturating_sub(ch)), w, ch.max(1))
            };

            let cropped = ::image::imageops::crop_imm(&rgba, crop_x, crop_y, crop_w, crop_h).to_image();
            let mut sharp = ::image::imageops::resize(
                &cropped,
                target_w,
                target_h,
                ::image::imageops::FilterType::Triangle,
            );

            let dr = deep.r * 255.0;
            let dg = deep.g * 255.0;
            let db = deep.b * 255.0;
            let th_f = target_h as f32;

            for y in 0..if tempest { 0 } else { target_h } {
                let ny = y as f32 / th_f;

                // Exact Nuvo `.shade` top & bottom gradients (`Banner.module.css` lines 55-56):
                // Top: 56% deep -> 0% at 24%
                let top_shade = if ny < 0.24 {
                    0.56 * (1.0 - ny / 0.24)
                } else {
                    0.0
                };
                // Bottom: 86% deep at 100% -> 0% at 34%
                let bot_shade = if ny > 0.34 {
                    0.86 * ((ny - 0.34) / 0.66)
                } else {
                    0.0
                };
                let shade = (top_shade + bot_shade).clamp(0.0, 0.90);

                // Exact Nuvo `.banner` mask (`Banner.module.css` line 6):
                // 0..46% = 1.0, 46..66% = 1.0 -> 0.62, 66..100% = 0.62 -> 0.0
                let mask_a = if ny <= 0.46 {
                    1.0
                } else if ny <= 0.66 {
                    let t = (ny - 0.46) / 0.20;
                    1.0 - 0.38 * t
                } else {
                    let t = ((ny - 0.66) / 0.34).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    0.62 * (1.0 - s)
                };

                let inv_s = 1.0 - shade;
                for x in 0..target_w {
                    let px = sharp.get_pixel_mut(x, y);
                    px[0] = (px[0] as f32 * inv_s + dr * shade).clamp(0.0, 255.0).round() as u8;
                    px[1] = (px[1] as f32 * inv_s + dg * shade).clamp(0.0, 255.0).round() as u8;
                    px[2] = (px[2] as f32 * inv_s + db * shade).clamp(0.0, 255.0).round() as u8;
                    px[3] = (255.0 * mask_a).clamp(0.0, 255.0).round() as u8;
                }
            }

            if tempest {
                round_corners_aa(&mut sharp, 36.0);
            }

            // === LAYER 2: Full-window heavily blurred & saturated ambient wash (`Field.tsx` `<Backdrop>`) ===
            let small_w = 180u32;
            let small_h = 120u32;
            let small = ::image::imageops::resize(&rgba, small_w, small_h, ::image::imageops::FilterType::Triangle);
            let mut blurred = ::image::imageops::blur(&small, 13.0);
            let bh_f = small_h as f32;
            for y in 0..small_h {
                let ny = y as f32 / bh_f;
                // Nuvo `Field.module.css`: 0% -> 45% (0.9) -> 100% (0.0), multiplied by dark opacity 0.56
                let m = if ny <= 0.45 {
                    1.0 - 0.10 * (ny / 0.45)
                } else {
                    let t = ((ny - 0.45) / 0.55).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    0.90 * (1.0 - s)
                };
                let alpha = (255.0 * m * 0.56).clamp(0.0, 255.0).round() as u8;
                for x in 0..small_w {
                    let px = blurred.get_pixel_mut(x, y);
                    // Boost saturation 1.3x just like Nuvo's `saturate(130%)`
                    let r = px[0] as f32;
                    let g = px[1] as f32;
                    let b = px[2] as f32;
                    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
                    px[0] = (lum + (r - lum) * 1.30).clamp(0.0, 255.0).round() as u8;
                    px[1] = (lum + (g - lum) * 1.30).clamp(0.0, 255.0).round() as u8;
                    px[2] = (lum + (b - lum) * 1.30).clamp(0.0, 255.0).round() as u8;
                    px[3] = alpha;
                }
            }

            return ProcessedArtistBackdrop {
                sharp_banner: image::Handle::from_rgba(target_w, target_h, sharp.into_raw()),
                ambient_blur: image::Handle::from_rgba(small_w, small_h, blurred.into_raw()),
                accent,
            };
        }
    }

    let fallback = image::Handle::from_bytes(raw.to_vec());
    ProcessedArtistBackdrop {
        sharp_banner: fallback.clone(),
        ambient_blur: fallback,
        accent: Color::from_rgb(0.55, 0.42, 0.85),
    }
}

fn round_corners_aa(img: &mut ::image::RgbaImage, radius: f32) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;
    let r = radius.min(wf * 0.45).min(hf * 0.45);
    let r_ceil = r.ceil() as u32 + 2;

    for y in 0..h {
        let near_y = y < r_ceil || y >= h.saturating_sub(r_ceil);
        if !near_y {
            continue;
        }
        for x in 0..w {
            let near_x = x < r_ceil || x >= w.saturating_sub(r_ceil);
            if !near_x {
                continue;
            }
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(r, wf - r);
            let cy = py.clamp(r, hf - r);
            let dx = px - cx;
            let dy = py - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r - 0.8 {
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                let pixel = img.get_pixel_mut(x, y);
                pixel[3] = ((pixel[3] as f32) * cov).round() as u8;
            }
        }
    }
}

fn extract_accent(img: &::image::RgbaImage) -> Color {
    let (w, h) = img.dimensions();
    let mut r_sum = 0.0_f64;
    let mut g_sum = 0.0_f64;
    let mut b_sum = 0.0_f64;
    let mut weight_sum = 0.0_f64;

    let step = (w / 24).max(1);
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let p = img.get_pixel(x, y);
            if p[3] < 128 {
                continue;
            }
            let r = p[0] as f64 / 255.0;
            let g = p[1] as f64 / 255.0;
            let b = p[2] as f64 / 255.0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let sat = if max_c > 0.01 { (max_c - min_c) / max_c } else { 0.0 };
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            // Weight vibrant mid-tone pixels highest, similar to Nuvo's coverAccent
            let lum_w = if lum > 0.12 && lum < 0.88 { 1.0 } else { 0.2 };
            let wgt = (0.15 + sat * sat * 3.0) * lum_w;
            r_sum += r * wgt;
            g_sum += g * wgt;
            b_sum += b * wgt;
            weight_sum += wgt;
        }
    }

    if weight_sum <= 0.001 {
        return Color::from_rgb(0.65, 0.50, 0.90);
    }
    let mut r = (r_sum / weight_sum) as f32;
    let mut g = (g_sum / weight_sum) as f32;
    let mut b = (b_sum / weight_sum) as f32;

    // Gentle lift so dark album covers still produce a luminous aurora & scrubber wash
    let peak = r.max(g).max(b).max(0.01);
    if peak < 0.55 {
        let scale = 0.62 / peak;
        r = (r * scale).min(1.0);
        g = (g * scale).min(1.0);
        b = (b * scale).min(1.0);
    }
    Color::from_rgb(r, g, b)
}
