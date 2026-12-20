//! Strongly-typed ModConfig schema shared 1:1 with the React frontend.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorSetting {
    pub enabled: bool,
    pub hex: String,
    pub brightness: u8, // 10..=150 (100 = normal)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HeroColorSetting {
    pub enabled: bool,
    pub hex: String,
    pub brightness: u8,
    /// `"original"` (preserves game metal shine) or `"matte"` (flat brighter finish)
    pub finish: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SoulOrbsSetting {
    pub enabled: bool,
    /// `"single"` or `"per_team"`
    pub mode: String,
    pub hex: String,
    pub brightness: u8,
    pub enemy_hex: String,
    pub enemy_brightness: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutlinesSetting {
    pub enabled: bool,
    /// `"clean"`, `"thick"`, or `"extra_thick"`
    pub style: String,
    /// Explicit screen-pixel width (`1.5..=14.0`). Falls back to preset defaults if omitted.
    #[serde(default)]
    pub width: Option<f32>,
    pub enemy_hex: String,
    pub enemy_brightness: u8,
    pub ally_hex: String,
    pub ally_brightness: u8,
}

impl OutlinesSetting {
    pub fn effective_width(&self) -> f32 {
        let base = match self.width {
            Some(w) if w.is_finite() => w,
            _ => match self.style.as_str() {
                "extra_thick" => 11.0,
                "thick" => 7.0,
                _ => 2.5,
            },
        };
        base.clamp(1.5, 14.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HitSoundsSetting {
    pub enabled: bool,
    /// `"combo"` or `"separate"`
    pub mode: String,
    pub combo_id: String,
    pub body_id: String,
    pub head_id: String,
    pub custom_body_path: Option<String>,
    pub custom_head_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategorySoundSetting {
    pub enabled: bool,
    pub preset_id: String,
    pub custom_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToggleSetting {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModConfig {
    pub hero_color: HeroColorSetting,
    pub enemy_health_bar: ColorSetting,
    pub ally_health_bar: ColorSetting,
    pub soul_orbs: SoulOrbsSetting,
    pub outlines: OutlinesSetting,
    pub map_textures: ToggleSetting,
    pub galaxy_sky: ToggleSetting,
    pub vindicta_scope: ToggleSetting,
    pub hit_sounds: HitSoundsSetting,
    pub level_up_sound: CategorySoundSetting,
    pub wall_jump_sound: CategorySoundSetting,
    pub wooden_crates_sound: CategorySoundSetting,
    pub heavy_crates_sound: CategorySoundSetting,
    pub golden_statues_sound: CategorySoundSetting,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            hero_color: HeroColorSetting {
                enabled: false,
                hex: "#FFFF00".into(),
                brightness: 100,
                finish: "original".into(),
            },
            enemy_health_bar: ColorSetting {
                enabled: false,
                hex: "#00F5FF".into(),
                brightness: 100,
            },
            ally_health_bar: ColorSetting {
                enabled: false,
                hex: "#F5E8C7".into(),
                brightness: 100,
            },
            soul_orbs: SoulOrbsSetting {
                enabled: false,
                mode: "single".into(),
                hex: "#FF00FF".into(),
                brightness: 100,
                enemy_hex: "#FF5533".into(),
                enemy_brightness: 100,
            },
            outlines: OutlinesSetting {
                enabled: false,
                style: "clean".into(),
                width: Some(2.5),
                enemy_hex: "#FFFF00".into(),
                enemy_brightness: 100,
                ally_hex: "#00FFFF".into(),
                ally_brightness: 100,
            },
            map_textures: ToggleSetting { enabled: false },
            galaxy_sky: ToggleSetting { enabled: false },
            vindicta_scope: ToggleSetting { enabled: false },
            hit_sounds: HitSoundsSetting {
                enabled: false,
                mode: "combo".into(),
                combo_id: "pixel".into(),
                body_id: "pixel".into(),
                head_id: "pixel".into(),
                custom_body_path: None,
                custom_head_path: None,
            },
            level_up_sound: CategorySoundSetting {
                enabled: false,
                preset_id: "checkpoint".into(),
                custom_path: None,
            },
            wall_jump_sound: CategorySoundSetting {
                enabled: false,
                preset_id: "bubblegum".into(),
                custom_path: None,
            },
            wooden_crates_sound: CategorySoundSetting {
                enabled: false,
                preset_id: "clean_snap".into(),
                custom_path: None,
            },
            heavy_crates_sound: CategorySoundSetting {
                enabled: false,
                preset_id: "anvil".into(),
                custom_path: None,
            },
            golden_statues_sound: CategorySoundSetting {
                enabled: false,
                preset_id: "golden_chime".into(),
                custom_path: None,
            },
        }
    }
}

/// Parse `#RRGGBB` + brightness percent (10..=150) into `(r, g, b)`.
pub fn parse_hex_with_brightness(hex: &str, brightness: u8) -> (u8, u8, u8) {
    let clean = hex.trim().trim_start_matches('#');
    let (r, g, b) = if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        (r, g, b)
    } else {
        (255, 255, 255)
    };
    let mult = (brightness.clamp(10, 150) as f32) / 100.0;
    (
        ((r as f32) * mult).round().clamp(0.0, 255.0) as u8,
        ((g as f32) * mult).round().clamp(0.0, 255.0) as u8,
        ((b as f32) * mult).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn format_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
