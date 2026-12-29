use std::sync::Arc;
use msedge_tts::tts::{client::tokio_runtime::connect_async, SpeechConfig};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::mp3::{estimate_duration_ms, generate_silence_mp3, strip_id3_tags};
use crate::splitter::split_text;

#[derive(Debug, Clone, Serialize)]
pub struct VoiceOption {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: &'static str,
    pub flag: &'static str,
    pub gender: &'static str,
    pub style: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct SamplePassage {
    pub id: &'static str,
    pub title: &'static str,
    pub topic: &'static str,
    pub level: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct SynthesizeRequest {
    #[serde(default)]
    pub text: String,
    /// Optional pre-split segments (used by client-side batching for ultra-long documents)
    #[serde(default)]
    pub segments: Option<Vec<String>>,
    /// Whether this batch is the last batch of a multi-batch document
    #[serde(default = "default_true")]
    pub is_last_batch: bool,
    #[serde(default = "default_voice")]
    pub voice: String,
    /// Speaking rate offset in percentage: -40 to +40 (0 = 1.0x)
    #[serde(default)]
    pub rate: i32,
    /// Pitch offset in Hz: -20 to +20 (0 = normal)
    #[serde(default)]
    pub pitch: i32,
    /// "none" | "fixed" | "dynamic"
    #[serde(default = "default_pause_mode")]
    pub pause_mode: String,
    /// Seconds of pause for "fixed" mode (0.5 to 15.0)
    #[serde(default = "default_pause_seconds")]
    pub pause_seconds: f32,
    /// Multiplier of sentence audio length for "dynamic" mode (0.5 to 2.5)
    #[serde(default = "default_pause_multiplier")]
    pub pause_multiplier: f32,
    /// Number of times to read each segment (1 or 2)
    #[serde(default = "default_repeat_count")]
    pub repeat_count: u8,
    /// When repeat_count == 2, read first pass slower (-15% offset) for comprehension
    #[serde(default)]
    pub repeat_slow_first: bool,
    /// Split long sentences (>18 words) into sense-group clauses
    #[serde(default)]
    pub split_clauses: bool,
}

fn default_true() -> bool {
    true
}

fn default_voice() -> String {
    "en-GB-SoniaNeural".to_string()
}

fn default_pause_mode() -> String {
    "dynamic".to_string()
}

fn default_pause_seconds() -> f32 {
    3.5
}

fn default_pause_multiplier() -> f32 {
    1.2
}

fn default_repeat_count() -> u8 {
    1
}

pub struct SynthesisResult {
    pub mp3_bytes: Vec<u8>,
    pub segment_count: usize,
    pub total_duration_ms: u64,
}

pub fn curated_c1_voices() -> Vec<VoiceOption> {
    vec![
        VoiceOption {
            id: "en-GB-SoniaNeural",
            name: "Sonia (UK)",
            accent: "Anh-Anh (British)",
            flag: "🇬🇧",
            gender: "Nữ",
            style: "Chuẩn BBC / Học thuật C1",
        },
        VoiceOption {
            id: "en-GB-RyanNeural",
            name: "Ryan (UK)",
            accent: "Anh-Anh (British)",
            flag: "🇬🇧",
            gender: "Nam",
            style: "Trầm ấm / IELTS & Phiên dịch",
        },
        VoiceOption {
            id: "en-GB-LibbyNeural",
            name: "Libby (UK)",
            accent: "Anh-Anh (British)",
            flag: "🇬🇧",
            gender: "Nữ",
            style: "Tự nhiên / Giao tiếp chuyên nghiệp",
        },
        VoiceOption {
            id: "en-US-AndrewNeural",
            name: "Andrew (US)",
            accent: "Anh-Mỹ (American)",
            flag: "🇺🇸",
            gender: "Nam",
            style: "TED Talk / Thuyết trình C1",
        },
        VoiceOption {
            id: "en-US-AriaNeural",
            name: "Aria (US)",
            accent: "Anh-Mỹ (American)",
            flag: "🇺🇸",
            gender: "Nữ",
            style: "Tin tức / Diễn giải rõ ràng",
        },
        VoiceOption {
            id: "en-US-EmmaNeural",
            name: "Emma (US)",
            accent: "Anh-Mỹ (American)",
            flag: "🇺🇸",
            gender: "Nữ",
            style: "Đa ngữ cảnh / Rất tự nhiên",
        },
        VoiceOption {
            id: "en-US-BrianNeural",
            name: "Brian (US)",
            accent: "Anh-Mỹ (American)",
            flag: "🇺🇸",
            gender: "Nam",
            style: "Chuyên sâu / Podcast & Báo chí",
        },
        VoiceOption {
            id: "en-AU-NatashaNeural",
            name: "Natasha (AU)",
            accent: "Anh-Úc (Australian)",
            flag: "🇦🇺",
            gender: "Nữ",
            style: "Rõ ràng / Luyện đa giọng",
        },
        VoiceOption {
            id: "en-AU-WilliamNeural",
            name: "William (AU)",
            accent: "Anh-Úc (Australian)",
            flag: "🇦🇺",
            gender: "Nam",
            style: "Chững chạc / Hội nghị quốc tế",
        },
        VoiceOption {
            id: "en-IE-EmilyNeural",
            name: "Emily (IE)",
            accent: "Anh-Ireland",
            flag: "🇮🇪",
            gender: "Nữ",
            style: "Mềm mại / Mở rộng phản xạ nghe",
        },
    ]
}

pub fn sample_c1_passages() -> Vec<SamplePassage> {
    vec![
        SamplePassage {
            id: "ai-ethics",
            title: "Trí tuệ nhân tạo & Thị trường lao động",
            topic: "Technology",
            level: "C1 Advanced",
            text: "While artificial intelligence promises unprecedented gains in productivity, its rapid integration into knowledge-based industries has sparked intense debate among economists. Rather than rendering human expertise obsolete overnight, automation is progressively reshaping the nature of cognitive work. Consequently, educational institutions must pivot away from rote memorization and cultivate critical reasoning, ethical judgment, and cross-disciplinary adaptability.",
        },
        SamplePassage {
            id: "climate-policy",
            title: "Chuyển dịch năng lượng & Chính sách khí hậu",
            topic: "Environment",
            level: "C1 Advanced",
            text: "Transitioning to a low-carbon economy requires far more than technological breakthroughs; it demands sustained political will and equitable financial mechanisms. Developing nations, which have historically contributed the least to global emissions, often bear the brunt of extreme weather events. Unless international climate funds bridge this disparity, global consensus on carbon neutrality will remain perilously fragile.",
        },
        SamplePassage {
            id: "global-economy",
            title: "Chuỗi cung ứng toàn cầu thời hậu biến động",
            topic: "Economics",
            level: "C1 Advanced",
            text: "For decades, multinational corporations prioritized cost efficiency above all else, constructing intricate supply chains that stretched across continents. However, recent geopolitical tensions and logistical bottlenecks have exposed the inherent vulnerability of this just-in-time model. Today, boardrooms are increasingly embracing resilience over sheer speed, diversifying manufacturing hubs even at the expense of higher operational overhead.",
        },
        SamplePassage {
            id: "decision-psychology",
            title: "Thiên kiến nhận thức trong ra quyết định",
            topic: "Psychology",
            level: "C1 Advanced",
            text: "Human beings like to believe that their choices are guided by rational deliberation, yet behavioral research consistently demonstrates otherwise. Under conditions of uncertainty, our brains rely heavily on mental shortcuts that conserve energy but frequently distort objective reality. Recognizing these subtle cognitive biases does not eliminate them entirely; nevertheless, it equips leaders to design fairer processes and challenge their own assumptions.",
        },
    ]
}

fn escape_ssml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control() && !matches!(ch, '\n' | '\r' | '\t') {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn to_edge_full_voice_name(short_or_full: &str) -> String {
    if short_or_full.starts_with("Microsoft Server Speech Text to Speech Voice") {
        return short_or_full.to_string();
    }
    // Convert e.g. "en-GB-SoniaNeural" -> "Microsoft Server Speech Text to Speech Voice (en-GB, SoniaNeural)"
    let parts: Vec<&str> = short_or_full.splitn(3, '-').collect();
    if parts.len() == 3 {
        format!(
            "Microsoft Server Speech Text to Speech Voice ({}-{}, {})",
            parts[0], parts[1], parts[2]
        )
    } else {
        short_or_full.to_string()
    }
}

async fn synthesize_single_chunk(
    text: String,
    voice: String,
    rate: i32,
    pitch: i32,
) -> Result<Vec<u8>, String> {
    let safe_text = escape_ssml_text(&text);
    let config = SpeechConfig {
        voice_name: to_edge_full_voice_name(&voice),
        audio_format: "audio-24khz-48kbitrate-mono-mp3".to_string(),
        pitch,
        rate,
        volume: 0,
    };

    let mut last_err = String::new();
    for attempt in 0..5 {
        let attempt_res = tokio::time::timeout(std::time::Duration::from_secs(20), async {
            let mut client = connect_async()
                .await
                .map_err(|e| format!("TTS connect error: {e}"))?;
            let audio = client
                .synthesize(&safe_text, &config)
                .await
                .map_err(|e| format!("TTS synthesize error: {e}"))?;
            if audio.audio_bytes.is_empty() {
                return Err("Empty audio returned from Edge TTS".to_string());
            }
            Ok(audio.audio_bytes)
        })
        .await;

        match attempt_res {
            Ok(Ok(bytes)) => return Ok(bytes),
            Ok(Err(e)) => last_err = e,
            Err(_) => last_err = "TTS request timed out after 20s".to_string(),
        }

        if attempt < 4 {
            let backoff_ms = 400 * (attempt as u64 + 1) * (attempt as u64 + 1);
            tokio::time::sleep(std::time::Duration::from_millis(backoff_ms.min(4000))).await;
        }
    }

    Err(last_err)
}

pub async fn synthesize_practice_mp3(req: SynthesizeRequest) -> Result<SynthesisResult, String> {
    let segments: Vec<String> = if let Some(pre_split) = req.segments {
        let cleaned: Vec<String> = pre_split
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Err("Không tìm thấy câu hợp lệ để đọc.".to_string());
        }
        let total_chars: usize = cleaned.iter().map(|s| s.chars().count()).sum();
        if total_chars > 20_000 {
            return Err("Mỗi phần gửi lên tối đa 20.000 ký tự.".to_string());
        }
        cleaned
    } else {
        let trimmed = req.text.trim();
        if trimmed.is_empty() {
            return Err("Vui lòng nhập nội dung tiếng Anh cần chuyển đổi.".to_string());
        }
        if trimmed.chars().count() > 20_000 {
            return Err("Văn bản gửi 1 lần tối đa 20.000 ký tự.".to_string());
        }
        let segs = split_text(trimmed, req.split_clauses);
        if segs.is_empty() {
            return Err("Không tìm thấy câu hợp lệ để đọc.".to_string());
        }
        segs
    };

    let rate = req.rate.clamp(-40, 40);
    let pitch = req.pitch.clamp(-20, 20);
    let repeat_count = req.repeat_count.clamp(1, 2);
    let pause_seconds = req.pause_seconds.clamp(0.5, 15.0);
    let pause_multiplier = req.pause_multiplier.clamp(0.5, 2.5);

    // Limit to 2 concurrent WebSocket connections to avoid Microsoft Edge connection resets (os error 104)
    let semaphore = Arc::new(Semaphore::new(2));

    // Build synthesis jobs: each segment may have 1 or 2 passes (if repeat_count == 2 & repeat_slow_first)
    let mut handles = Vec::with_capacity(segments.len());

    for segment in &segments {
        let sem = Arc::clone(&semaphore);
        let seg_text = segment.clone();
        let voice = req.voice.clone();
        let slow_first = repeat_count == 2 && req.repeat_slow_first;
        let first_rate = if slow_first { (rate - 15).clamp(-45, 40) } else { rate };

        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.map_err(|e| e.to_string())?;
            let primary = synthesize_single_chunk(seg_text.clone(), voice.clone(), rate, pitch).await?;
            let slow_pass = if slow_first {
                Some(synthesize_single_chunk(seg_text, voice, first_rate, pitch).await?)
            } else {
                None
            };
            Ok::<(Vec<u8>, Option<Vec<u8>>), String>((primary, slow_pass))
        });
        handles.push(handle);
    }

    let mut combined = Vec::new();
    let mut total_duration_ms: u64 = 0;
    let total_segments = handles.len();

    for (idx, handle) in handles.into_iter().enumerate() {
        let (primary_raw, slow_raw) = handle
            .await
            .map_err(|e| format!("Task join error: {e}"))??;

        let primary_clean = strip_id3_tags(&primary_raw);
        let primary_ms = estimate_duration_ms(primary_clean);

        let pause_ms: u64 = match req.pause_mode.as_str() {
            "none" => {
                // Natural brief sentence gap (350ms) between sentences (and between batches)
                if idx + 1 < total_segments || !req.is_last_batch { 350 } else { 0 }
            }
            "fixed" => (pause_seconds * 1000.0).round() as u64,
            _ => {
                // "dynamic": proportional to speaking duration + 1.0s buffer for consecutive interpreting
                let calc = ((primary_ms as f64) * (pause_multiplier as f64)).round() as u64 + 1000;
                calc.clamp(1500, 20_000)
            }
        };

        if repeat_count == 2 {
            // Pass 1 (either slow pass or normal pass)
            if let Some(ref slow_bytes) = slow_raw {
                let slow_clean = strip_id3_tags(slow_bytes);
                let slow_ms = estimate_duration_ms(slow_clean);
                combined.extend_from_slice(slow_clean);
                total_duration_ms += slow_ms;
            } else {
                combined.extend_from_slice(primary_clean);
                total_duration_ms += primary_ms;
            }

            // Pause after pass 1
            let between_repeat_ms = if req.pause_mode == "none" {
                700
            } else {
                pause_ms
            };
            if between_repeat_ms > 0 {
                let silence = generate_silence_mp3(between_repeat_ms);
                combined.extend_from_slice(&silence);
                total_duration_ms += between_repeat_ms;
            }

            // Pass 2 (target rate)
            combined.extend_from_slice(primary_clean);
            total_duration_ms += primary_ms;

            // Pause after pass 2
            if pause_ms > 0 {
                let silence = generate_silence_mp3(pause_ms);
                combined.extend_from_slice(&silence);
                total_duration_ms += pause_ms;
            }
        } else {
            // Single pass
            combined.extend_from_slice(primary_clean);
            total_duration_ms += primary_ms;

            if pause_ms > 0 {
                let silence = generate_silence_mp3(pause_ms);
                combined.extend_from_slice(&silence);
                total_duration_ms += pause_ms;
            }
        }
    }

    Ok(SynthesisResult {
        mp3_bytes: combined,
        segment_count: total_segments,
        total_duration_ms,
    })
}
