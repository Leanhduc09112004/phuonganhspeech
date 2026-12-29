/// Pure-Rust MP3 frame utilities for concatenating Edge TTS audio and inserting exact silence
/// without requiring FFmpeg.
///
/// Edge TTS outputs `audio-24khz-48kbitrate-mono-mp3`:
/// - MPEG-2 Layer III, 24,000 Hz, 48 kbps, Mono, no CRC
/// - Frame size = floor(72 * 48000 / 24000) = 144 bytes
/// - Frame duration = 576 samples / 24000 Hz = 24 ms (0.024 seconds)

const MPEG2_24K_48K_MONO_HEADER: [u8; 4] = [0xFF, 0xF3, 0x64, 0xC4];
const MPEG2_24K_48K_MONO_FRAME_SIZE: usize = 144;
const MPEG2_24K_48K_FRAME_MS: f64 = 24.0;

/// Generate silent MP3 bytes matching Edge TTS's 24kHz 48kbps mono format.
pub fn generate_silence_mp3(duration_ms: u64) -> Vec<u8> {
    if duration_ms == 0 {
        return Vec::new();
    }

    let frame_count = ((duration_ms as f64) / MPEG2_24K_48K_FRAME_MS).round() as usize;
    if frame_count == 0 {
        return Vec::new();
    }

    let mut frame = [0u8; MPEG2_24K_48K_MONO_FRAME_SIZE];
    frame[0..4].copy_from_slice(&MPEG2_24K_48K_MONO_HEADER);

    let mut out = Vec::with_capacity(frame_count * MPEG2_24K_48K_MONO_FRAME_SIZE);
    for _ in 0..frame_count {
        out.extend_from_slice(&frame);
    }
    out
}

/// Strip leading ID3v2 tag (if any) and trailing ID3v1 tag (if any) so concatenated
/// MP3 segments form a clean, seamless MP3 stream.
pub fn strip_id3_tags(data: &[u8]) -> &[u8] {
    let mut slice = data;

    // Strip ID3v2 header at the beginning
    if slice.len() >= 10 && &slice[0..3] == b"ID3" {
        let size = (((slice[6] & 0x7F) as usize) << 21)
            | (((slice[7] & 0x7F) as usize) << 14)
            | (((slice[8] & 0x7F) as usize) << 7)
            | ((slice[9] & 0x7F) as usize);
        let total = 10 + size;
        if total < slice.len() {
            slice = &slice[total..];
        }
    }

    // Strip ID3v1 tag at the end (128 bytes starting with "TAG")
    if slice.len() >= 128 && &slice[slice.len() - 128..slice.len() - 125] == b"TAG" {
        slice = &slice[..slice.len() - 128];
    }

    slice
}

/// Estimate MP3 audio duration in milliseconds for 24kHz 48kbps mono stream
/// (48,000 bits/sec = 6,000 bytes/sec = 6 bytes/ms).
pub fn estimate_duration_ms(mp3_bytes: &[u8]) -> u64 {
    let clean = strip_id3_tags(mp3_bytes);
    if clean.is_empty() {
        return 0;
    }

    // Count valid frames if MPEG-2 24kHz 48kbps, otherwise fall back to 48kbps bitrate math
    let frames = count_mpeg_frames(clean);
    if frames > 0 {
        ((frames as f64) * MPEG2_24K_48K_FRAME_MS).round() as u64
    } else {
        // Fallback: 48 kbps = 6 bytes per millisecond
        ((clean.len() as f64) / 6.0).round() as u64
    }
}

fn count_mpeg_frames(data: &[u8]) -> usize {
    let mut i = 0;
    let mut count = 0;

    while i + 4 <= data.len() {
        if data[i] == 0xFF && (data[i + 1] & 0xE0) == 0xE0 {
            let version_bits = (data[i + 1] >> 3) & 0x03;
            let layer_bits = (data[i + 1] >> 1) & 0x03;
            let bitrate_idx = (data[i + 2] >> 4) & 0x0F;
            let sr_idx = (data[i + 2] >> 2) & 0x03;
            let padding = ((data[i + 2] >> 1) & 0x01) as usize;

            // MPEG-2 (version_bits == 2) Layer III (layer_bits == 1) 24kHz (sr_idx == 1)
            if version_bits == 2 && layer_bits == 1 && sr_idx == 1 && bitrate_idx > 0 && bitrate_idx < 15 {
                let bitrate_kbps = match bitrate_idx {
                    1 => 8,
                    2 => 16,
                    3 => 24,
                    4 => 32,
                    5 => 40,
                    6 => 48,
                    7 => 56,
                    8 => 64,
                    9 => 80,
                    10 => 96,
                    11 => 112,
                    12 => 128,
                    13 => 144,
                    14 => 160,
                    _ => 0,
                };
                if bitrate_kbps > 0 {
                    let frame_len = (72 * bitrate_kbps * 1000) / 24000 + padding;
                    if frame_len >= 4 && i + frame_len <= data.len() {
                        count += 1;
                        i += frame_len;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    count
}
