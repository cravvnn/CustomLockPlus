//! 100% original clean-room procedural DSP sound library + custom WAV/MP3/OGG/FLAC decoder.
//!
//! Every preset is synthesized mathematically in 44.1 kHz mono PCM16 with smooth anti-click
//! envelopes and loudness normalization so in-app previews match the installed `.vsnd_c` exactly.

use std::f32::consts::TAU;
use std::fs::File;
use std::path::Path;

use serde::Serialize;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPresetInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitComboInfo {
    pub id: String,
    pub name: String,
    pub body_desc: String,
    pub head_desc: String,
}

pub fn hit_combos() -> Vec<HitComboInfo> {
    vec![
        HitComboInfo { id: "ceramic".into(), name: "Ceramic".into(), body_desc: "Bright porcelain tap".into(), head_desc: "Shimmering glass chime".into() },
        HitComboInfo { id: "vinyl".into(), name: "Vinyl".into(), body_desc: "Quick pitch-chirp scratch".into(), head_desc: "Crisp resonant vocal ping".into() },
        HitComboInfo { id: "chiptune".into(), name: "8-Bit".into(), body_desc: "Tight retro square blip".into(), head_desc: "Rising 8-bit triad jingle".into() },
        HitComboInfo { id: "fracture".into(), name: "Fracture".into(), body_desc: "Sharp metal plate tick".into(), head_desc: "Brittle snap and crack".into() },
        HitComboInfo { id: "tuc".into(), name: "Classic Tuc".into(), body_desc: "Short dry percussive tuc".into(), head_desc: "Crisper overtone tuc".into() },
        HitComboInfo { id: "marble".into(), name: "Marble".into(), body_desc: "Glassy marble click".into(), head_desc: "Double rising bounce".into() },
        HitComboInfo { id: "cork".into(), name: "Cork".into(), body_desc: "Soft hollow knock".into(), head_desc: "Rising cork pop".into() },
        HitComboInfo { id: "bamboo".into(), name: "Bamboo".into(), body_desc: "Low wooden clack".into(), head_desc: "Twin hollow bamboo taps".into() },
        HitComboInfo { id: "spring".into(), name: "Spring".into(), body_desc: "Deep droplet plop".into(), head_desc: "Elastic rising spring".into() },
        HitComboInfo { id: "pixel".into(), name: "Pixel".into(), body_desc: "Light ping-pong tap".into(), head_desc: "Three rising synth notes".into() },
        HitComboInfo { id: "arcade".into(), name: "Arcade".into(), body_desc: "Low digital pulse".into(), head_desc: "Three-step arcade burst".into() },
        HitComboInfo { id: "bubble".into(), name: "Bubble".into(), body_desc: "Warm water drop".into(), head_desc: "Three quick bubble pops".into() },
        HitComboInfo { id: "crystal".into(), name: "Crystal".into(), body_desc: "Pure FM bell ping".into(), head_desc: "Harmonic dual chime".into() },
    ]
}

pub fn category_presets(category: &str) -> Vec<SoundPresetInfo> {
    let items: &[(&str, &str, &str)] = match category {
        "level_up" => &[
            ("checkpoint", "Checkpoint", "Warm two-note brass chord"),
            ("arcane", "Arcane Chime", "Bright ascending fifth shimmer"),
            ("octave", "Octave Lift", "Clean bell octave rise"),
            ("crystal_bloom", "Crystal Bloom", "Sparkling harmonic triad"),
            ("pixel_up", "Pixel Chime", "Classic 4-note retro arpeggio"),
            ("vault", "Vault Unlock", "Mechanical latch into resonant chord"),
            ("synth_swell", "Synth Swell", "Smooth analog fifth rise"),
            ("brass", "Brass Fanfare", "Short bold horn triad"),
            ("warm_chord", "Warm Chord", "Gentle Rhodes major ninth"),
            ("minimal", "Minimal Ping", "Single clean high confirmation"),
        ],
        "wall_jump" => &[
            ("air_snap", "Air Snap", "Crisp aerodynamic whoosh snap"),
            ("bubblegum", "Bubble Pop", "Elastic hollow pop"),
            ("spring_coil", "Spring Coil", "Bouncy upward pitch sweep"),
            ("parkour", "Parkour Kick", "Tight boot-off-brick thump"),
            ("whoosh", "Synth Whoosh", "Filtered upward air sweep"),
            ("glass_flick", "Glass Flick", "Light high crystalline flick"),
            ("wood_tap", "Wood Tap", "Hollow percussive knock"),
            ("click", "Crisp Click", "Minimal mechanical tick"),
            ("pulse", "Soft Pulse", "Subtle sub-bass hop"),
            ("arcade_hop", "Arcade Hop", "Quick 8-bit jump chirp"),
        ],
        "wooden_crates" => &[
            ("clean_snap", "Clean Snap", "Tight dry splinter pop"),
            ("crisp_pop", "Crisp Pop", "Punchy mid-high pop"),
            ("hollow_thump", "Hollow Thump", "Warm wooden box knock"),
            ("coin_chime", "Coin Chime", "Bright loot pickup chime"),
            ("retro_crunch", "Retro Crunch", "Short lo-fi noise burst"),
            ("glass_clink", "Glass Clink", "Light bottle clink"),
            ("bamboo_crack", "Bamboo Crack", "Snappy double wood hit"),
            ("soft_pluck", "Soft Pluck", "Muted marimba pluck"),
            ("bubble_burst", "Bubble Burst", "Quick bubbly pop"),
            ("spark_tap", "Spark Tap", "Bright metallic tick"),
        ],
        "heavy_crates" => &[
            ("anvil", "Anvil Thud", "Heavy metallic strike + sub"),
            ("brass_gong", "Brass Gong", "Deep resonant brass swell"),
            ("deep_impact", "Deep Impact", "Sub-bass slam with crisp crack"),
            ("shatter", "Shatter Crunch", "Layered rock and crystal break"),
            ("bass_drop", "Bass Drop", "Pitch-dropping low impact"),
            ("vault_slam", "Vault Slam", "Heavy bolted chest break"),
            ("bell", "Resonant Bell", "Low cathedral bell strike"),
            ("power_chord", "Power Chord", "Punchy fifth synth hit"),
            ("thunder_pop", "Thunder Pop", "Filtered crackle and boom"),
            ("steel_ring", "Steel Ring", "Bright industrial clang"),
        ],
        "golden_statues" => &[
            ("golden_chime", "Golden Chime", "Rich shimmering gold triad"),
            ("treasure", "Treasure Shimmer", "Ascending metallic sparkle"),
            ("coins", "Coin Cascade", "Rapid bright coin pings"),
            ("relic", "Relic Bell", "Warm occult bronze bell"),
            ("harp", "Harp Gliss", "Quick 5-note golden arpeggio"),
            ("crown", "Crystal Crown", "High radiant harmonic ring"),
            ("arcane_gong", "Arcane Gong", "Mystic shimmer resonance"),
            ("starlight", "Starlight Spark", "Delicate twinkling cluster"),
            ("triumph", "Triumph Triad", "Bold major chord burst"),
            ("crisp_ding", "Crisp Ding", "Pure single golden ding"),
        ],
        _ => &[],
    };

    items
        .iter()
        .map(|(id, name, desc)| SoundPresetInfo {
            id: (*id).into(),
            name: (*name).into(),
            description: (*desc).into(),
        })
        .collect()
}

/// Synthesize a body-shot or headshot hit sound (mono 44.1 kHz PCM16).
pub fn synthesize_hit_sound(id: &str, is_headshot: bool) -> Vec<i16> {
    let mut buf = match (id, is_headshot) {
        ("ceramic", false) => synth_tones(0.11, &[(2150.0, 2150.0, 0.0, 0.09, 0.7, Wave::Sine), (4480.0, 4480.0, 0.0, 0.045, 0.4, Wave::Sine)], 0.15, 0.012),
        ("ceramic", true) => synth_tones(0.24, &[(2600.0, 2600.0, 0.0, 0.18, 0.55, Wave::Sine), (3920.0, 3920.0, 0.015, 0.19, 0.5, Wave::Sine), (5280.0, 5280.0, 0.03, 0.17, 0.45, Wave::Sine)], 0.28, 0.025),
        ("vinyl", false) => synth_tones(0.10, &[(320.0, 1450.0, 0.0, 0.055, 0.65, Wave::Saw), (1450.0, 520.0, 0.045, 0.05, 0.4, Wave::Tri)], 0.22, 0.02),
        ("vinyl", true) => synth_tones(0.20, &[(680.0, 1380.0, 0.0, 0.08, 0.6, Wave::Saw), (1180.0, 1760.0, 0.06, 0.12, 0.55, Wave::Sine)], 0.15, 0.015),
        ("chiptune", false) => synth_tones(0.085, &[(587.0, 440.0, 0.0, 0.075, 0.65, Wave::Square)], 0.0, 0.0),
        ("chiptune", true) => synth_tones(0.22, &[(659.0, 659.0, 0.0, 0.065, 0.5, Wave::Square), (880.0, 880.0, 0.055, 0.065, 0.55, Wave::Square), (1318.0, 1318.0, 0.11, 0.10, 0.65, Wave::Square)], 0.0, 0.0),
        ("fracture", false) => synth_tones(0.095, &[(1680.0, 1200.0, 0.0, 0.06, 0.6, Wave::Tri), (3400.0, 2900.0, 0.0, 0.035, 0.45, Wave::Sine)], 0.35, 0.015),
        ("fracture", true) => synth_tones(0.22, &[(2200.0, 1600.0, 0.0, 0.07, 0.6, Wave::Saw), (3100.0, 1900.0, 0.045, 0.11, 0.55, Wave::Tri), (920.0, 420.0, 0.06, 0.12, 0.45, Wave::Sine)], 0.45, 0.045),
        ("tuc", false) => synth_tones(0.08, &[(420.0, 170.0, 0.0, 0.065, 0.85, Wave::Sine), (1250.0, 620.0, 0.0, 0.025, 0.35, Wave::Tri)], 0.18, 0.008),
        ("tuc", true) => synth_tones(0.11, &[(620.0, 260.0, 0.0, 0.08, 0.85, Wave::Sine), (1950.0, 980.0, 0.0, 0.04, 0.45, Wave::Tri)], 0.22, 0.01),
        ("marble", false) => synth_tones(0.10, &[(1780.0, 1720.0, 0.0, 0.08, 0.7, Wave::Sine), (3560.0, 3500.0, 0.0, 0.05, 0.35, Wave::Sine)], 0.08, 0.006),
        ("marble", true) => synth_tones(0.20, &[(1650.0, 1650.0, 0.0, 0.075, 0.6, Wave::Sine), (2280.0, 2280.0, 0.065, 0.11, 0.75, Wave::Sine)], 0.08, 0.008),
        ("cork", false) => synth_tones(0.095, &[(360.0, 520.0, 0.0, 0.07, 0.8, Wave::Sine)], 0.12, 0.012),
        ("cork", true) => synth_tones(0.16, &[(440.0, 1180.0, 0.0, 0.12, 0.8, Wave::Sine), (1180.0, 1540.0, 0.05, 0.08, 0.4, Wave::Tri)], 0.14, 0.015),
        ("bamboo", false) => synth_tones(0.10, &[(540.0, 490.0, 0.0, 0.08, 0.75, Wave::Sine), (1380.0, 1290.0, 0.0, 0.04, 0.4, Wave::Tri)], 0.14, 0.008),
        ("bamboo", true) => synth_tones(0.19, &[(620.0, 590.0, 0.0, 0.07, 0.65, Wave::Sine), (890.0, 850.0, 0.055, 0.10, 0.75, Wave::Sine), (1780.0, 1700.0, 0.055, 0.05, 0.35, Wave::Tri)], 0.12, 0.01),
        ("spring", false) => synth_tones(0.11, &[(290.0, 610.0, 0.0, 0.09, 0.85, Wave::Sine)], 0.0, 0.0),
        ("spring", true) => synth_tones(0.21, &[(380.0, 1420.0, 0.0, 0.17, 0.75, Wave::Sine), (760.0, 2100.0, 0.02, 0.14, 0.35, Wave::Tri)], 0.0, 0.0),
        ("pixel", false) => synth_tones(0.09, &[(1046.0, 987.0, 0.0, 0.07, 0.75, Wave::Tri)], 0.05, 0.005),
        ("pixel", true) => synth_tones(0.23, &[(880.0, 880.0, 0.0, 0.06, 0.5, Wave::Tri), (1174.0, 1174.0, 0.055, 0.06, 0.58, Wave::Tri), (1760.0, 1760.0, 0.11, 0.10, 0.8, Wave::Tri)], 0.0, 0.0),
        ("arcade", false) => synth_tones(0.085, &[(330.0, 290.0, 0.0, 0.07, 0.65, Wave::Square)], 0.0, 0.0),
        ("arcade", true) => synth_tones(0.24, &[(523.0, 523.0, 0.0, 0.065, 0.5, Wave::Square), (659.0, 659.0, 0.06, 0.065, 0.55, Wave::Square), (1046.0, 1046.0, 0.12, 0.10, 0.7, Wave::Square)], 0.0, 0.0),
        ("bubble", false) => synth_tones(0.11, &[(260.0, 580.0, 0.0, 0.085, 0.85, Wave::Sine)], 0.0, 0.0),
        ("bubble", true) => synth_tones(0.22, &[(420.0, 780.0, 0.0, 0.06, 0.6, Wave::Sine), (560.0, 1040.0, 0.055, 0.06, 0.65, Wave::Sine), (740.0, 1480.0, 0.11, 0.085, 0.75, Wave::Sine)], 0.0, 0.0),
        ("crystal", false) => synth_tones(0.13, &[(1568.0, 1568.0, 0.0, 0.11, 0.65, Wave::Sine), (3136.0, 3136.0, 0.0, 0.08, 0.35, Wave::Sine)], 0.0, 0.0),
        ("crystal", true) => synth_tones(0.25, &[(1568.0, 1568.0, 0.0, 0.14, 0.55, Wave::Sine), (2349.0, 2349.0, 0.045, 0.18, 0.65, Wave::Sine), (4698.0, 4698.0, 0.045, 0.12, 0.3, Wave::Sine)], 0.0, 0.0),
        _ => synth_tones(0.10, &[(1200.0, 900.0, 0.0, 0.08, 0.75, Wave::Sine)], 0.1, 0.01),
    };
    normalize_pcm(&mut buf, if is_headshot { 0.90 } else { 0.82 });
    buf
}

/// Synthesize a sound preset for level_up, wall_jump, wooden_crates, heavy_crates, or golden_statues.
pub fn synthesize_category_sound(category: &str, preset_id: &str) -> Vec<i16> {
    let mut buf = match (category, preset_id) {
        // Level Up
        ("level_up", "checkpoint") => synth_tones(0.45, &[(440.0, 440.0, 0.0, 0.16, 0.5, Wave::Tri), (659.25, 659.25, 0.11, 0.32, 0.7, Wave::Tri), (880.0, 880.0, 0.11, 0.30, 0.4, Wave::Sine)], 0.0, 0.0),
        ("level_up", "arcane") => synth_tones(0.50, &[(523.25, 523.25, 0.0, 0.25, 0.45, Wave::Sine), (783.99, 783.99, 0.07, 0.36, 0.6, Wave::Sine), (1567.98, 1567.98, 0.12, 0.34, 0.35, Wave::Sine)], 0.0, 0.0),
        ("level_up", "octave") => synth_tones(0.42, &[(587.33, 587.33, 0.0, 0.16, 0.55, Wave::Sine), (1174.66, 1174.66, 0.10, 0.30, 0.75, Wave::Sine)], 0.0, 0.0),
        ("level_up", "crystal_bloom") => synth_tones(0.52, &[(659.25, 659.25, 0.0, 0.28, 0.45, Wave::Sine), (987.77, 987.77, 0.06, 0.32, 0.5, Wave::Sine), (1318.5, 1318.5, 0.12, 0.38, 0.6, Wave::Sine)], 0.0, 0.0),
        ("level_up", "pixel_up") => synth_tones(0.40, &[(523.0, 523.0, 0.0, 0.08, 0.45, Wave::Square), (659.0, 659.0, 0.075, 0.08, 0.5, Wave::Square), (784.0, 784.0, 0.15, 0.08, 0.55, Wave::Square), (1046.0, 1046.0, 0.225, 0.16, 0.65, Wave::Square)], 0.0, 0.0),
        ("level_up", "vault") => synth_tones(0.44, &[(220.0, 330.0, 0.0, 0.08, 0.6, Wave::Tri), (554.37, 554.37, 0.09, 0.30, 0.55, Wave::Sine), (880.0, 880.0, 0.12, 0.30, 0.5, Wave::Sine)], 0.2, 0.02),
        ("level_up", "synth_swell") => synth_tones(0.48, &[(329.63, 493.88, 0.0, 0.38, 0.55, Wave::Saw), (659.25, 987.77, 0.04, 0.38, 0.45, Wave::Sine)], 0.0, 0.0),
        ("level_up", "brass") => synth_tones(0.44, &[(392.0, 392.0, 0.0, 0.13, 0.55, Wave::Saw), (493.88, 493.88, 0.10, 0.13, 0.55, Wave::Saw), (587.33, 587.33, 0.20, 0.22, 0.65, Wave::Saw)], 0.0, 0.0),
        ("level_up", "warm_chord") => synth_tones(0.50, &[(349.23, 349.23, 0.0, 0.45, 0.4, Wave::Sine), (440.0, 440.0, 0.02, 0.44, 0.4, Wave::Sine), (523.25, 523.25, 0.04, 0.42, 0.4, Wave::Sine), (659.25, 659.25, 0.06, 0.40, 0.4, Wave::Sine)], 0.0, 0.0),
        ("level_up", "minimal") => synth_tones(0.32, &[(1318.5, 1318.5, 0.0, 0.28, 0.75, Wave::Sine)], 0.0, 0.0),

        // Wall Jump
        ("wall_jump", "air_snap") => synth_tones(0.14, &[(280.0, 680.0, 0.0, 0.11, 0.65, Wave::Sine)], 0.35, 0.045),
        ("wall_jump", "bubblegum") => synth_tones(0.15, &[(310.0, 880.0, 0.0, 0.12, 0.85, Wave::Sine)], 0.0, 0.0),
        ("wall_jump", "spring_coil") => synth_tones(0.18, &[(240.0, 960.0, 0.0, 0.15, 0.75, Wave::Tri)], 0.0, 0.0),
        ("wall_jump", "parkour") => synth_tones(0.12, &[(190.0, 85.0, 0.0, 0.09, 0.85, Wave::Sine)], 0.42, 0.022),
        ("wall_jump", "whoosh") => synth_tones(0.17, &[(220.0, 740.0, 0.0, 0.14, 0.45, Wave::Tri)], 0.38, 0.07),
        ("wall_jump", "glass_flick") => synth_tones(0.13, &[(1960.0, 2600.0, 0.0, 0.10, 0.7, Wave::Sine)], 0.05, 0.008),
        ("wall_jump", "wood_tap") => synth_tones(0.11, &[(480.0, 390.0, 0.0, 0.08, 0.8, Wave::Sine), (1120.0, 950.0, 0.0, 0.035, 0.35, Wave::Tri)], 0.18, 0.01),
        ("wall_jump", "click") => synth_tones(0.08, &[(1500.0, 900.0, 0.0, 0.04, 0.7, Wave::Tri)], 0.25, 0.01),
        ("wall_jump", "pulse") => synth_tones(0.14, &[(140.0, 260.0, 0.0, 0.11, 0.85, Wave::Sine)], 0.0, 0.0),
        ("wall_jump", "arcade_hop") => synth_tones(0.14, &[(330.0, 990.0, 0.0, 0.11, 0.6, Wave::Square)], 0.0, 0.0),

        // Wooden Crates & Holiday Gifts
        ("wooden_crates", "clean_snap") => synth_tones(0.16, &[(420.0, 210.0, 0.0, 0.10, 0.65, Wave::Tri), (1320.0, 660.0, 0.01, 0.07, 0.4, Wave::Sine)], 0.42, 0.03),
        ("wooden_crates", "crisp_pop") => synth_tones(0.13, &[(580.0, 980.0, 0.0, 0.09, 0.8, Wave::Sine)], 0.15, 0.015),
        ("wooden_crates", "hollow_thump") => synth_tones(0.15, &[(310.0, 170.0, 0.0, 0.12, 0.85, Wave::Sine)], 0.2, 0.015),
        ("wooden_crates", "coin_chime") => synth_tones(0.24, &[(1318.5, 1318.5, 0.0, 0.09, 0.55, Wave::Sine), (1975.5, 1975.5, 0.055, 0.16, 0.7, Wave::Sine)], 0.0, 0.0),
        ("wooden_crates", "retro_crunch") => synth_tones(0.15, &[(260.0, 110.0, 0.0, 0.10, 0.55, Wave::Square)], 0.48, 0.04),
        ("wooden_crates", "glass_clink") => synth_tones(0.20, &[(2489.0, 2489.0, 0.0, 0.15, 0.6, Wave::Sine), (3729.0, 3729.0, 0.02, 0.14, 0.4, Wave::Sine)], 0.15, 0.018),
        ("wooden_crates", "bamboo_crack") => synth_tones(0.16, &[(660.0, 580.0, 0.0, 0.06, 0.7, Wave::Sine), (880.0, 760.0, 0.045, 0.08, 0.7, Wave::Sine)], 0.2, 0.015),
        ("wooden_crates", "soft_pluck") => synth_tones(0.18, &[(523.25, 523.25, 0.0, 0.14, 0.75, Wave::Tri)], 0.05, 0.008),
        ("wooden_crates", "bubble_burst") => synth_tones(0.15, &[(480.0, 1120.0, 0.0, 0.11, 0.8, Wave::Sine)], 0.08, 0.01),
        ("wooden_crates", "spark_tap") => synth_tones(0.14, &[(2200.0, 1800.0, 0.0, 0.09, 0.65, Wave::Tri), (4100.0, 3600.0, 0.0, 0.06, 0.35, Wave::Sine)], 0.15, 0.012),

        // Heavy Crates
        ("heavy_crates", "anvil") => synth_tones(0.36, &[(150.0, 68.0, 0.0, 0.22, 0.8, Wave::Sine), (1120.0, 1080.0, 0.0, 0.30, 0.45, Wave::Tri), (2420.0, 2380.0, 0.0, 0.22, 0.3, Wave::Sine)], 0.38, 0.03),
        ("heavy_crates", "brass_gong") => synth_tones(0.48, &[(220.0, 212.0, 0.0, 0.42, 0.65, Wave::Saw), (330.0, 324.0, 0.01, 0.38, 0.45, Wave::Sine), (660.0, 650.0, 0.02, 0.30, 0.3, Wave::Sine)], 0.25, 0.025),
        ("heavy_crates", "deep_impact") => synth_tones(0.32, &[(130.0, 44.0, 0.0, 0.26, 0.9, Wave::Sine)], 0.5, 0.045),
        ("heavy_crates", "shatter") => synth_tones(0.34, &[(180.0, 75.0, 0.0, 0.18, 0.7, Wave::Tri), (1850.0, 1400.0, 0.02, 0.20, 0.45, Wave::Sine), (2950.0, 2200.0, 0.05, 0.18, 0.4, Wave::Sine)], 0.55, 0.06),
        ("heavy_crates", "bass_drop") => synth_tones(0.36, &[(240.0, 48.0, 0.0, 0.32, 0.9, Wave::Sine)], 0.18, 0.02),
        ("heavy_crates", "vault_slam") => synth_tones(0.34, &[(175.0, 82.0, 0.0, 0.22, 0.8, Wave::Tri), (520.0, 410.0, 0.03, 0.18, 0.45, Wave::Saw)], 0.4, 0.035),
        ("heavy_crates", "bell") => synth_tones(0.46, &[(293.66, 293.66, 0.0, 0.42, 0.65, Wave::Sine), (587.33, 587.33, 0.0, 0.34, 0.4, Wave::Sine), (880.0, 880.0, 0.0, 0.25, 0.25, Wave::Sine)], 0.12, 0.015),
        ("heavy_crates", "power_chord") => synth_tones(0.36, &[(196.0, 196.0, 0.0, 0.30, 0.6, Wave::Saw), (293.66, 293.66, 0.0, 0.30, 0.55, Wave::Saw), (392.0, 392.0, 0.0, 0.26, 0.4, Wave::Tri)], 0.15, 0.015),
        ("heavy_crates", "thunder_pop") => synth_tones(0.34, &[(115.0, 52.0, 0.0, 0.28, 0.85, Wave::Sine)], 0.6, 0.065),
        ("heavy_crates", "steel_ring") => synth_tones(0.38, &[(780.0, 760.0, 0.0, 0.32, 0.55, Wave::Tri), (1560.0, 1520.0, 0.0, 0.26, 0.4, Wave::Sine), (220.0, 95.0, 0.0, 0.16, 0.6, Wave::Sine)], 0.3, 0.02),

        // Golden Statues
        ("golden_statues", "golden_chime") => synth_tones(0.42, &[(880.0, 880.0, 0.0, 0.34, 0.5, Wave::Sine), (1108.73, 1108.73, 0.04, 0.34, 0.5, Wave::Sine), (1318.51, 1318.51, 0.08, 0.32, 0.6, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "treasure") => synth_tones(0.44, &[(1046.5, 1046.5, 0.0, 0.22, 0.45, Wave::Sine), (1318.5, 1318.5, 0.05, 0.24, 0.5, Wave::Sine), (1568.0, 1568.0, 0.10, 0.26, 0.55, Wave::Sine), (2093.0, 2093.0, 0.15, 0.28, 0.65, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "coins") => synth_tones(0.36, &[(1760.0, 1760.0, 0.0, 0.12, 0.5, Wave::Sine), (2349.3, 2349.3, 0.05, 0.14, 0.55, Wave::Sine), (3136.0, 3136.0, 0.10, 0.22, 0.65, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "relic") => synth_tones(0.46, &[(587.33, 587.33, 0.0, 0.42, 0.6, Wave::Sine), (880.0, 880.0, 0.02, 0.38, 0.45, Wave::Tri), (1760.0, 1760.0, 0.04, 0.30, 0.3, Wave::Sine)], 0.08, 0.012),
        ("golden_statues", "harp") => synth_tones(0.45, &[(659.25, 659.25, 0.0, 0.24, 0.4, Wave::Tri), (783.99, 783.99, 0.04, 0.24, 0.42, Wave::Tri), (987.77, 987.77, 0.08, 0.26, 0.45, Wave::Tri), (1318.5, 1318.5, 0.12, 0.28, 0.5, Wave::Tri), (1568.0, 1568.0, 0.16, 0.28, 0.55, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "crown") => synth_tones(0.42, &[(1568.0, 1568.0, 0.0, 0.36, 0.55, Wave::Sine), (2349.3, 2349.3, 0.03, 0.34, 0.5, Wave::Sine), (3136.0, 3136.0, 0.06, 0.30, 0.4, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "arcane_gong") => synth_tones(0.46, &[(440.0, 444.0, 0.0, 0.42, 0.55, Wave::Sine), (659.25, 663.0, 0.02, 0.38, 0.45, Wave::Sine), (1318.5, 1324.0, 0.05, 0.34, 0.35, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "starlight") => synth_tones(0.40, &[(2093.0, 2093.0, 0.0, 0.16, 0.45, Wave::Sine), (2637.0, 2637.0, 0.06, 0.18, 0.5, Wave::Sine), (3136.0, 3136.0, 0.12, 0.24, 0.6, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "triumph") => synth_tones(0.42, &[(523.25, 523.25, 0.0, 0.36, 0.5, Wave::Tri), (659.25, 659.25, 0.0, 0.36, 0.5, Wave::Tri), (783.99, 783.99, 0.0, 0.36, 0.5, Wave::Tri), (1046.5, 1046.5, 0.06, 0.34, 0.55, Wave::Sine)], 0.0, 0.0),
        ("golden_statues", "crisp_ding") => synth_tones(0.32, &[(1975.5, 1975.5, 0.0, 0.28, 0.8, Wave::Sine), (3951.0, 3951.0, 0.0, 0.16, 0.3, Wave::Sine)], 0.0, 0.0),

        _ => synth_tones(0.22, &[(880.0, 880.0, 0.0, 0.18, 0.7, Wave::Sine)], 0.0, 0.0),
    };
    normalize_pcm(&mut buf, 0.86);
    buf
}

/// Decode a user-provided `.wav`, `.mp3`, `.ogg`, or `.flac` into mono 44.1 kHz PCM16.
pub fn decode_custom_audio<P: AsRef<Path>>(path: P) -> Result<Vec<i16>, String> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|e| format!("Failed to open audio file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported audio format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "No audio track found in file".to_string())?;
    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.unwrap_or(SAMPLE_RATE);
    let src_channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(1)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to create audio decoder: {e}"))?;

    let mut mono_f32: Vec<f32> = Vec::new();
    let max_src_samples = src_rate as usize * 8; // cap at 8 seconds for UI/hit sounds

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
        sbuf.copy_interleaved_ref(decoded);
        let samples = sbuf.samples();
        for frame in samples.chunks(src_channels) {
            let avg = frame.iter().sum::<f32>() / frame.len() as f32;
            mono_f32.push(avg);
        }
        if mono_f32.len() >= max_src_samples {
            mono_f32.truncate(max_src_samples);
            break;
        }
    }

    if mono_f32.is_empty() {
        return Err("Audio file decoded to 0 samples".to_string());
    }

    // Linear resample to 44100 Hz if needed
    let resampled: Vec<f32> = if src_rate == SAMPLE_RATE {
        mono_f32
    } else {
        let ratio = src_rate as f64 / SAMPLE_RATE as f64;
        let out_len = ((mono_f32.len() as f64) / ratio).round().max(1.0) as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let idx = (pos as usize).min(mono_f32.len() - 1);
            let next = (idx + 1).min(mono_f32.len() - 1);
            let frac = (pos - idx as f64) as f32;
            out.push(mono_f32[idx] * (1.0 - frac) + mono_f32[next] * frac);
        }
        out
    };

    let mut pcm: Vec<i16> = resampled
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
        .collect();
    normalize_pcm(&mut pcm, 0.90);
    Ok(pcm)
}

/// Encode mono 44.1 kHz PCM16 as a standard RIFF WAV byte buffer for instant in-app browser playback.
pub fn encode_wav_pcm16(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Tri,
    Saw,
    Square,
}

fn synth_tones(
    total_sec: f32,
    tones: &[(f32, f32, f32, f32, f32, Wave)],
    noise_amp: f32,
    noise_decay: f32,
) -> Vec<i16> {
    let n = (total_sec * SAMPLE_RATE as f32).ceil() as usize;
    let mut mix = vec![0.0f32; n];

    for &(f0, f1, start_s, dur_s, amp, wave) in tones {
        let start_i = (start_s * SAMPLE_RATE as f32) as usize;
        let len_i = (dur_s * SAMPLE_RATE as f32).max(1.0) as usize;
        let mut phase = 0.0f32;
        for j in 0..len_i {
            let idx = start_i + j;
            if idx >= n {
                break;
            }
            let u = j as f32 / len_i as f32;
            let freq = f0 + (f1 - f0) * u;
            phase += freq / SAMPLE_RATE as f32;
            let raw = match wave {
                Wave::Sine => (phase * TAU).sin(),
                Wave::Tri => 4.0 * (phase - (phase + 0.5).floor()).abs() - 1.0,
                Wave::Saw => 2.0 * (phase - (phase + 0.5).floor()),
                Wave::Square => if (phase.fract()) < 0.5 { 0.8 } else { -0.8 },
            };
            // Smooth 2ms attack + exponential decay
            let attack = ((j as f32) / (SAMPLE_RATE as f32 * 0.002)).min(1.0);
            let decay = (-5.2 * u).exp() * (1.0 - u.powi(6));
            mix[idx] += raw * amp * attack * decay;
        }
    }

    if noise_amp > 0.0 && noise_decay > 0.0 {
        let mut seed = 0x1234_5678u32;
        let decay_samples = noise_decay * SAMPLE_RATE as f32;
        for (i, sample) in mix.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((seed >> 9) as f32 / 4_194_304.0) - 1.0;
            let env = (-(i as f32) / decay_samples).exp();
            *sample += white * noise_amp * env;
        }
    }

    mix.into_iter()
        .map(|s| (s.tanh() * 32767.0) as i16)
        .collect()
}

fn normalize_pcm(samples: &mut [i16], target_peak: f32) {
    let peak = samples
        .iter()
        .map(|&s| (s as i32).abs())
        .max()
        .unwrap_or(1) as f32;
    if peak < 1.0 {
        return;
    }
    let scale = (target_peak * 32767.0) / peak;
    for s in samples.iter_mut() {
        *s = ((*s as f32) * scale).clamp(-32767.0, 32767.0) as i16;
    }
}
