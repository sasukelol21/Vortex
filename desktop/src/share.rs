use crate::api::{TrackItem, TrackSource};

pub const SHARE_PREFIX: &str = "vortex://share?id=";
const SHARE_VERSION: u8 = 1;
const FLAG_DEFLATE: u8 = 1;
const KIND_TEXT: u8 = 0;
const KIND_YOUTUBE: u8 = 1;
const KIND_SOUNDCLOUD: u8 = 2;
const TAG_NAMES: u8 = 4;
const TAG_DURATION: u8 = 8;
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn to_base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4 + 2) / 3);
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        let rem = bytes.len() - i;
        let chars = if rem >= 3 { 4 } else if rem == 2 { 3 } else { 2 };
        for c in 0..chars {
            let idx = ((n >> (18 - 6 * c)) & 63) as usize;
            out.push(B64[idx] as char);
        }
        i += 3;
    }
    out
}

fn from_base64url(text: &str) -> Option<Vec<u8>> {
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((text.len() * 6) / 8);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for b in text.bytes() {
        let v = b64_val(b)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
        acc &= (1u32 << bits) - 1;
    }
    if acc == 0 {
        Some(out)
    } else {
        None
    }
}

fn is_youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b64_val(b).is_some())
}

fn pack_youtube_id(id: &str) -> Option<[u8; 8]> {
    if !is_youtube_id(id) {
        return None;
    }
    let vals: Vec<u8> = id.bytes().filter_map(b64_val).collect();
    if vals.len() != 11 || (vals[10] & 3) != 0 {
        return None;
    }
    let mut out = [0u8; 8];
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut o = 0;
    for v in vals {
        acc = (acc << 6) | (v as u32);
        bits += 6;
        while bits >= 8 && o < 8 {
            bits -= 8;
            out[o] = ((acc >> bits) & 0xff) as u8;
            o += 1;
        }
        acc &= (1u32 << bits) - 1;
    }
    Some(out)
}

fn unpack_youtube_id(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(11);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        acc = (acc << 8) | (b as u32);
        bits += 8;
        while bits >= 6 {
            bits -= 6;
            out.push(B64[((acc >> bits) & 63) as usize] as char);
        }
        acc &= (1u32 << bits) - 1;
    }
    out.push(B64[((acc << 2) & 63) as usize] as char);
    out
}

fn clean_text(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn write_varint(buf: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        buf.push(((v & 0x7f) as u8) | 0x80);
        v >>= 7;
    }
    buf.push(v as u8);
}

fn write_text(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    write_varint(buf, bytes.len() as u64);
    buf.extend_from_slice(bytes);
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val: u64 = 0;
    let mut shift = 0u32;
    for i in 0..9 {
        let b = *bytes.get(*pos)?;
        *pos += 1;
        val |= ((b & 0x7f) as u64).checked_shl(shift)?;
        if (b & 0x80) == 0 {
            if i > 0 && b == 0 {
                return None;
            }
            return Some(val);
        }
        shift += 7;
    }
    None
}

fn read_text(bytes: &[u8], pos: &mut usize, max_bytes: usize) -> Option<String> {
    let len = read_varint(bytes, pos)? as usize;
    if len > max_bytes || *pos + len > bytes.len() {
        return None;
    }
    let s = std::str::from_utf8(&bytes[*pos..*pos + len]).ok()?.to_string();
    *pos += len;
    Some(s)
}

/// Encode 1..N tracks into Nuvo/Vortex binary compact share payload (`vortex://share?id=EA...`)
pub fn encode_share_link(title: &str, tracks: &[TrackItem]) -> Option<String> {
    if tracks.is_empty() {
        return None;
    }
    let mut body = Vec::new();
    write_text(&mut body, &clean_text(title));
    write_varint(&mut body, tracks.len() as u64);

    for tr in tracks {
        let sc_num = tr
            .id
            .strip_prefix("sc:")
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0);
        let yt_packed = if tr.source == TrackSource::YouTube {
            pack_youtube_id(&tr.id)
        } else {
            None
        };

        let kind = if yt_packed.is_some() {
            KIND_YOUTUBE
        } else if sc_num.is_some() {
            KIND_SOUNDCLOUD
        } else {
            KIND_TEXT
        };

        let dur_sec = if tr.duration_ms >= 1000 {
            Some(((tr.duration_ms + 500) / 1000).min(86_400))
        } else {
            None
        };

        let tag = kind | TAG_NAMES | if dur_sec.is_some() { TAG_DURATION } else { 0 };
        body.push(tag);

        if let Some(packed) = yt_packed {
            body.extend_from_slice(&packed);
        } else if let Some(sc_id) = sc_num {
            write_varint(&mut body, sc_id);
        }

        let names = format!("{}\t{}", clean_text(&tr.artist), clean_text(&tr.title));
        write_text(&mut body, &names);

        if let Some(s) = dur_sec {
            write_varint(&mut body, s);
        }
    }

    let mut payload = Vec::with_capacity(body.len() + 1);
    payload.push(SHARE_VERSION << 4);
    payload.extend_from_slice(&body);
    Some(format!("{SHARE_PREFIX}{}", to_base64url(&payload)))
}

/// Format Nuvo-exact share message for a single song:
/// ```text
/// Artist - Title
/// Abrir en Vortex: vortex://share?id=EA...
/// https://youtu.be/<id>   (only for YouTube tracks)
/// ```
pub fn format_track_share_message(tr: &TrackItem) -> String {
    let artist = clean_text(&tr.artist);
    let title = clean_text(&tr.title);
    let heading = if artist.is_empty() {
        title
    } else {
        format!("{artist} - {title}")
    };

    let link = encode_share_link("", std::slice::from_ref(tr))
        .unwrap_or_else(|| format!("https://youtu.be/{}", tr.id));

    let mut lines = vec![heading, format!("Abrir en Vortex: {link}")];
    if tr.source == TrackSource::YouTube && is_youtube_id(&tr.id) {
        lines.push(format!("https://youtu.be/{}", tr.id));
    }
    lines.join("\n")
}

/// Upper bound for a decompressed share payload, to reject "zip bombs".
const MAX_SHARE_PAYLOAD: u64 = 2 * 1024 * 1024;

fn inflate_limited(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(data)
        .take(MAX_SHARE_PAYLOAD + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() as u64 <= MAX_SHARE_PAYLOAD).then_some(out)
}

/// Extract & decode BOTH `vortex://share?id=...` and `nuvo://share?id=...` links!
pub fn decode_share_link(input: &str) -> Option<(String, Vec<TrackItem>)> {
    let idx = input
        .find("vortex://share?id=")
        .map(|i| i + "vortex://share?id=".len())
        .or_else(|| input.find("nuvo://share?id=").map(|i| i + "nuvo://share?id=".len()))?;
    let rest = &input[idx..];
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if token.len() < 2 {
        return None;
    }
    let bytes = from_base64url(&token)?;
    if bytes.len() < 2 {
        return None;
    }
    let version = bytes[0] >> 4;
    let flags = bytes[0] & 0x0f;
    if version == 0 || version > SHARE_VERSION || (flags & !FLAG_DEFLATE) != 0 {
        return None;
    }
    // Raw DEFLATE payloads, same framing as the Android decoder.
    let inflated;
    let body: &[u8] = if (flags & FLAG_DEFLATE) != 0 {
        inflated = inflate_limited(&bytes[1..])?;
        &inflated
    } else {
        &bytes[1..]
    };
    let mut pos = 0usize;
    let title = read_text(body, &mut pos, 200)?;
    let count = read_varint(body, &mut pos)? as usize;
    if count == 0 || count > 5_000 {
        return None;
    }

    let mut tracks = Vec::with_capacity(count.min(64));
    for _ in 0..count {
        let tag = *body.get(pos)?;
        pos += 1;
        let kind = tag & 3;
        let (id, source, cover_url) = match kind {
            KIND_YOUTUBE => {
                if pos + 8 > body.len() {
                    return None;
                }
                let yid = unpack_youtube_id(&body[pos..pos + 8]);
                pos += 8;
                let cov = Some(format!("https://i.ytimg.com/vi/{yid}/hqdefault.jpg"));
                (yid, TrackSource::YouTube, cov)
            }
            KIND_SOUNDCLOUD => {
                let sc = read_varint(body, &mut pos)?;
                (format!("sc:{sc}"), TrackSource::SoundCloud, None)
            }
            KIND_TEXT => (String::new(), TrackSource::YouTube, None),
            _ => return None,
        };

        let (artist, track_title) = if (tag & TAG_NAMES) != 0 {
            let pair = read_text(body, &mut pos, 400)?;
            let (a, t) = pair.split_once('\t')?;
            (a.to_string(), t.to_string())
        } else {
            (String::new(), id.clone())
        };

        let duration_ms = if (tag & TAG_DURATION) != 0 {
            read_varint(body, &mut pos)? * 1000
        } else {
            0
        };

        let mut item = TrackItem {
            id,
            title: track_title,
            artist,
            album: String::new(),
            duration_ms,
            source,
            cover_url,
            raw_snapshot: serde_json::Value::Null,
        };
        item.raw_snapshot = item.to_snapshot();
        tracks.push(item);
    }

    Some((title, tracks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_reencodes_exact_nuvo_share_payload() {
        let nuvo_link = "nuvo://share?id=EAABDqbY6OYEM1VzZXIgMTcwOTE4MzU2CUFkbyAvIFV0YSAtIE5ldyBHZW5lc2lzIHBpdGNoIGNoYW5nZeQB";
        let (title, tracks) = decode_share_link(nuvo_link).expect("must decode Nuvo share");
        assert_eq!(title, "");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].artist, "User 170918356");
        assert_eq!(tracks[0].title, "Ado / Uta - New Genesis pitch change");
        assert_eq!(tracks[0].source, TrackSource::SoundCloud);

        let reencoded = encode_share_link("", &tracks).expect("must encode");
        assert_eq!(
            reencoded,
            "vortex://share?id=EAABDqbY6OYEM1VzZXIgMTcwOTE4MzU2CUFkbyAvIFV0YSAtIE5ldyBHZW5lc2lzIHBpdGNoIGNoYW5nZeQB"
        );
    }

    #[test]
    fn decodes_compressed_links_and_rejects_oversized_ones() {
        use std::io::Write;
        let deflate = |data: &[u8]| {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        };
        let plain = "EAABDqbY6OYEM1VzZXIgMTcwOTE4MzU2CUFkbyAvIFV0YSAtIE5ldyBHZW5lc2lzIHBpdGNoIGNoYW5nZeQB";
        let bytes = from_base64url(plain).unwrap();
        let mut packed = vec![bytes[0] | FLAG_DEFLATE];
        packed.extend(deflate(&bytes[1..]));
        let link = format!("{SHARE_PREFIX}{}", to_base64url(&packed));
        let (_, tracks) = decode_share_link(&link).expect("compressed link");
        assert_eq!(tracks[0].title, "Ado / Uta - New Genesis pitch change");

        assert!(inflate_limited(&deflate(&vec![0u8; 3 * 1024 * 1024])).is_none());
    }
}
