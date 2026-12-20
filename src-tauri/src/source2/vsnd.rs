//! Pure-Rust Source 2 Sound v5 (`.vsnd_c`) generator.
//!
//! Writes a valid `CVoiceContainerDefault` Sound resource (Version 5) carrying either
//! uncompressed 16-bit signed little-endian PCM (`PCM16`) or raw `MP3` frames.

use crate::source2::kv3::build_sound_ctrl_kv3_v5;
use crate::source2::resource::{ResourceBlock, ValveResource};

/// Build a Source 2 `.vsnd_c` (Version 5) from mono or stereo 16-bit PCM samples.
pub fn build_vsnd_pcm16(sample_rate: u32, channels: u32, samples: &[i16]) -> Vec<u8> {
    let mut pcm_bytes = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        pcm_bytes.extend_from_slice(&s.to_le_bytes());
    }
    let frames_per_channel = (samples.len() / channels.max(1) as usize) as u32;
    let duration = frames_per_channel as f32 / sample_rate.max(1) as f32;

    let ctrl_kv3 = build_sound_ctrl_kv3_v5(
        sample_rate,
        "PCM16",
        channels,
        frames_per_channel,
        duration,
        pcm_bytes.len() as u32,
    );

    let res = ValveResource {
        resource_version: 5,
        blocks: vec![
            ResourceBlock {
                tag: *b"DATA",
                data: Vec::new(),
            },
            ResourceBlock {
                tag: *b"CTRL",
                data: ctrl_kv3,
            },
        ],
        trailing_data: pcm_bytes,
    };
    res.serialize()
}
