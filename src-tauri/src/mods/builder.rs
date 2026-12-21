//! Master VPK mod builder: generates exact, VPK-safe Source 2 overrides directly from the user's
//! live Deadlock `pak01_dir.vpk` so updates and new heroes work automatically.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

use rayon::prelude::*;
use serde::Serialize;

use crate::assets::audio_synth::{
    decode_custom_audio, synthesize_category_sound, synthesize_hit_sound, SAMPLE_RATE,
};
use crate::assets::galaxy_sky::generate_galaxy_sky_vtex;
use crate::mods::config::{format_hex, parse_hex_with_brightness, ModConfig};
use crate::source2::kv3::{Kv3Doc, Kv3Ref};
use crate::source2::resource::ValveResource;
use crate::source2::vcss::PanoramaCss;
use crate::source2::vpk::VpkPackage;
use crate::source2::vsnd::build_vsnd_pcm16;
use crate::source2::vtex::{build_solid_vtex, linear_to_srgb_u8, read_vtex_header};

pub const MANIFEST_PATH: &str = "customlock_plus_manifest.json";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFileSummary {
    pub mod_id: String,
    pub label: String,
    pub file_count: usize,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildOutput {
    pub files: BTreeMap<String, Vec<u8>>,
    pub summaries: Vec<ModFileSummary>,
}

/// Compute the exact VPK internal file paths each enabled mod will touch (fast preview for Review & Conflict Scanner!).
pub fn plan_mod_paths(game_vpk: &VpkPackage, cfg: &ModConfig) -> Vec<ModFileSummary> {
    let mut out = Vec::new();
    let all_paths = game_vpk.entry_paths();

    if cfg.hero_color.enabled {
        let paths = discover_hero_textures(&all_paths, cfg.hero_color.finish == "matte");
        out.push(ModFileSummary {
            mod_id: "heroColor".into(),
            label: "Hero color".into(),
            file_count: paths.len(),
            paths,
        });
    }

    if cfg.enemy_health_bar.enabled || cfg.ally_health_bar.enabled {
        let mut paths = vec!["panorama/styles/unit_status_v2.vcss_c".into()];
        if game_vpk.contains("scripts/generic_data.vdata_c") {
            paths.push("scripts/generic_data.vdata_c".into());
        }
        if cfg.enemy_health_bar.enabled {
            out.push(ModFileSummary {
                mod_id: "enemyHealthBar".into(),
                label: "Enemy health bar".into(),
                file_count: paths.len(),
                paths: paths.clone(),
            });
        }
        if cfg.ally_health_bar.enabled {
            out.push(ModFileSummary {
                mod_id: "allyHealthBar".into(),
                label: "Ally health bar".into(),
                file_count: paths.len(),
                paths,
            });
        }
    }

    if cfg.soul_orbs.enabled {
        let paths = discover_soul_orb_paths(&all_paths);
        out.push(ModFileSummary {
            mod_id: "soulOrbs".into(),
            label: "Soul orbs".into(),
            file_count: paths.len(),
            paths,
        });
    }

    if cfg.outlines.enabled {
        let mut paths = Vec::new();
        if game_vpk.contains("scripts/generic_data.vdata_c") {
            paths.push("scripts/generic_data.vdata_c".into());
        }
        out.push(ModFileSummary {
            mod_id: "outlines".into(),
            label: "Outlines".into(),
            file_count: paths.len(),
            paths,
        });
    }

    if cfg.map_textures.enabled {
        let paths = discover_map_textures(&all_paths);
        out.push(ModFileSummary {
            mod_id: "mapTextures".into(),
            label: "Map textures".into(),
            file_count: paths.len(),
            paths,
        });
    }

    if cfg.galaxy_sky.enabled {
        let paths = discover_skybox_textures(&all_paths);
        out.push(ModFileSummary {
            mod_id: "galaxySky".into(),
            label: "Galaxy sky".into(),
            file_count: paths.len(),
            paths,
        });
    }

    if cfg.vindicta_scope.enabled {
        out.push(ModFileSummary {
            mod_id: "vindictaScope".into(),
            label: "Vindicta scope".into(),
            file_count: 1,
            paths: vec!["panorama/styles/hud_screen_effects_scope.vcss_c".into()],
        });
    }

    if cfg.hit_sounds.enabled {
        let paths = hit_sound_paths();
        out.push(ModFileSummary {
            mod_id: "hitSounds".into(),
            label: "Hit sounds".into(),
            file_count: paths.len(),
            paths,
        });
    }
    if cfg.level_up_sound.enabled {
        let paths = level_up_sound_paths();
        out.push(ModFileSummary {
            mod_id: "levelUpSound".into(),
            label: "Ability point".into(),
            file_count: paths.len(),
            paths,
        });
    }
    if cfg.wall_jump_sound.enabled {
        let paths = wall_jump_sound_paths();
        out.push(ModFileSummary {
            mod_id: "wallJumpSound".into(),
            label: "Wall jump".into(),
            file_count: paths.len(),
            paths,
        });
    }
    if cfg.wooden_crates_sound.enabled {
        let paths = wooden_crate_sound_paths();
        out.push(ModFileSummary {
            mod_id: "woodenCratesSound".into(),
            label: "Wooden crates".into(),
            file_count: paths.len(),
            paths,
        });
    }
    if cfg.heavy_crates_sound.enabled {
        let paths = heavy_crate_sound_paths();
        out.push(ModFileSummary {
            mod_id: "heavyCratesSound".into(),
            label: "Heavy crates".into(),
            file_count: paths.len(),
            paths,
        });
    }
    if cfg.golden_statues_sound.enabled {
        let paths = golden_statue_sound_paths();
        out.push(ModFileSummary {
            mod_id: "goldenStatuesSound".into(),
            label: "Golden statues".into(),
            file_count: paths.len(),
            paths,
        });
    }

    out
}

/// Build all enabled mods cleanly into a single composed file map ready for VPK writing.
pub fn build_all_mods(game_vpk: &VpkPackage, cfg: &ModConfig) -> Result<BuildOutput, String> {
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let summaries = plan_mod_paths(game_vpk, cfg);
    let all_paths = game_vpk.entry_paths();

    // 1. Hero Color (Original or Matte)
    if cfg.hero_color.enabled {
        let (r, g, b) = parse_hex_with_brightness(&cfg.hero_color.hex, cfg.hero_color.brightness);
        let solid_color = build_solid_vtex(r, g, b, 255);
        let flat_normal_rough = build_solid_vtex(128, 128, 255, 255);
        let flat_zero_metal = build_solid_vtex(0, 0, 0, 255);
        let matte = cfg.hero_color.finish == "matte";

        for path in discover_hero_textures(&all_paths, matte) {
            let lower = path.to_ascii_lowercase();
            if is_hero_color_tex(&lower) {
                files.insert(path, solid_color.clone());
            } else if matte && (lower.contains("_normal") || lower.contains("normalroughness")) {
                files.insert(path, flat_normal_rough.clone());
            } else if matte && lower.contains("_metal") {
                files.insert(path, flat_zero_metal.clone());
            }
        }
    }

    // 2. Enemy & Ally Health Bars (Panorama VCSS)
    if cfg.enemy_health_bar.enabled || cfg.ally_health_bar.enabled {
        let vpath = "panorama/styles/unit_status_v2.vcss_c";
        let raw = game_vpk.read(vpath).map_err(|e| e.to_string())?;
        let mut pcss = PanoramaCss::parse(&raw).map_err(|e| e.to_string())?;

        if cfg.enemy_health_bar.enabled {
            let (r, g, b) =
                parse_hex_with_brightness(&cfg.enemy_health_bar.hex, cfg.enemy_health_bar.brightness);
            let hex = format_hex(r, g, b);
            pcss.css = replace_define_color(&pcss.css, "TeamEnemyColor", &hex);
        }
        if cfg.ally_health_bar.enabled {
            let (r, g, b) =
                parse_hex_with_brightness(&cfg.ally_health_bar.hex, cfg.ally_health_bar.brightness);
            let hex = format_hex(r, g, b);
            pcss.css = replace_define_color(&pcss.css, "TeamFriendColor", &hex);
        }
        files.insert(vpath.to_string(), pcss.serialize());
    }

    // 3. Composed scripts/generic_data.vdata_c (Health bar team colors + Outlines)
    if cfg.outlines.enabled || cfg.enemy_health_bar.enabled || cfg.ally_health_bar.enabled {
        let vpath = "scripts/generic_data.vdata_c";
        if game_vpk.contains(vpath) {
            let patched = patch_generic_data(game_vpk, cfg)?;
            files.insert(vpath.to_string(), patched);
        }
    }

    // 4. Soul Orbs (single color or separate Ally / Enemy)
    if cfg.soul_orbs.enabled {
        let (ar, ag, ab) = parse_hex_with_brightness(&cfg.soul_orbs.hex, cfg.soul_orbs.brightness);
        let (er, eg, eb) = if cfg.soul_orbs.mode == "per_team" {
            parse_hex_with_brightness(&cfg.soul_orbs.enemy_hex, cfg.soul_orbs.enemy_brightness)
        } else {
            (ar, ag, ab)
        };
        let ally_tex = build_solid_vtex(ar, ag, ab, 255);
        let enemy_tex = build_solid_vtex(er, eg, eb, 255);

        for path in discover_soul_orb_paths(&all_paths) {
            let is_enemy = path.to_ascii_lowercase().contains("enemy");
            if path.ends_with(".vtex_c") {
                files.insert(path, if is_enemy { enemy_tex.clone() } else { ally_tex.clone() });
            } else if path.ends_with(".vmat_c") {
                let (r, g, b) = if is_enemy { (er, eg, eb) } else { (ar, ag, ab) };
                if let Ok(patched) = patch_soul_orb_vmat(game_vpk, &path, r, g, b) {
                    files.insert(path, patched);
                }
            }
        }
    }

    // 5. Map Textures (FPS-friendly Quake-style flat Midtown surfaces across materials/ and models/)
    // Replaces 2K color, normal, roughness, AO, metalness, and displacement maps with tiny 4x4 flat VTEXs.
    if cfg.map_textures.enabled {
        let map_paths = discover_map_textures(&all_paths);
        let flat_normal = build_solid_vtex(128, 128, 255, 220);
        let flat_rough = build_solid_vtex(220, 220, 220, 255);
        let flat_metal = build_solid_vtex(0, 0, 0, 255);
        let flat_ao = build_solid_vtex(255, 255, 255, 255);
        let flat_disp = build_solid_vtex(128, 128, 128, 255);

        let generated: Vec<(String, Vec<u8>)> = map_paths
            .par_iter()
            .map_init(HashMap::new, |pool, p| {
                let l = p.to_ascii_lowercase();
                if is_world_color_tex(&l) {
                    let prefix = game_vpk.read_prefix_pooled(p, 4096, pool).ok()?;
                    let info = read_vtex_header(&prefix)?;
                    let r = linear_to_srgb_u8(info.reflectivity[0]).max(26);
                    let g = linear_to_srgb_u8(info.reflectivity[1]).max(26);
                    let b = linear_to_srgb_u8(info.reflectivity[2]).max(26);
                    Some((p.clone(), build_solid_vtex(r, g, b, 255)))
                } else if l.contains("_normal") || l.contains("normalroughness") {
                    Some((p.clone(), flat_normal.clone()))
                } else if l.contains("_rough") {
                    Some((p.clone(), flat_rough.clone()))
                } else if l.contains("_metal") {
                    Some((p.clone(), flat_metal.clone()))
                } else if l.contains("_ao") || l.contains("ambientocclusion") {
                    Some((p.clone(), flat_ao.clone()))
                } else if l.contains("_disp") {
                    Some((p.clone(), flat_disp.clone()))
                } else {
                    None
                }
            })
            .filter_map(|x| x)
            .collect();
        for (p, data) in generated {
            files.insert(p, data);
        }
    }

    // 6. Galaxy Sky (procedural seamless 6-face cosmic nebula cubemap, cached across repacks)
    if cfg.galaxy_sky.enabled {
        static SKY_CACHE: OnceLock<Vec<u8>> = OnceLock::new();
        let sky_vtex = SKY_CACHE.get_or_init(|| generate_galaxy_sky_vtex(512));
        for p in discover_skybox_textures(&all_paths) {
            files.insert(p, sky_vtex.clone());
        }
    }

    // 7. Vindicta Scope (clean scope — removes black bars & border, keeps reticle + zoom)
    if cfg.vindicta_scope.enabled {
        let vpath = "panorama/styles/hud_screen_effects_scope.vcss_c";
        let raw = game_vpk.read(vpath).map_err(|e| e.to_string())?;
        let mut pcss = PanoramaCss::parse(&raw).map_err(|e| e.to_string())?;
        pcss.css = "#scope{opacity:0;width:100%;height:100%;}.scoped #scope{opacity:0;width:100%;height:100%;}#scope_left_bar,#scope_right_bar,#scope_left,#scope_right,#scope_img{opacity:0;visibility:collapse;}".into();
        files.insert(vpath.to_string(), pcss.serialize());
    }

    // 8. Sounds (Hit sounds + 5 gameplay categories)
    if cfg.hit_sounds.enabled {
        let body_id = if cfg.hit_sounds.mode == "combo" {
            &cfg.hit_sounds.combo_id
        } else {
            &cfg.hit_sounds.body_id
        };
        let head_id = if cfg.hit_sounds.mode == "combo" {
            &cfg.hit_sounds.combo_id
        } else {
            &cfg.hit_sounds.head_id
        };

        let body_pcm = resolve_pcm(
            "Hit sounds (body)",
            cfg.hit_sounds.custom_body_path.as_deref(),
            || synthesize_hit_sound(body_id, false),
        )?;
        let head_pcm = resolve_pcm(
            "Hit sounds (headshot)",
            cfg.hit_sounds.custom_head_path.as_deref(),
            || synthesize_hit_sound(head_id, true),
        )?;

        let body_vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &body_pcm);
        let head_vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &head_pcm);
        for i in 1..=6 {
            // Deadlock plays damage_receive_default_01..06 for bullet body hits (Player.Bullet.Impact.* &
            // Damage.Receive.Default) and damage_send_default_01..06 for DOT / send events.
            files.insert(
                format!("sounds/hit_indicators/damage_receive_default_0{i}.vsnd_c"),
                body_vsnd.clone(),
            );
            files.insert(
                format!("sounds/hit_indicators/damage_send_default_0{i}.vsnd_c"),
                body_vsnd.clone(),
            );
            files.insert(
                format!("sounds/hit_indicators/damage_send_crit_0{i}.vsnd_c"),
                head_vsnd.clone(),
            );
        }
    }

    if cfg.level_up_sound.enabled {
        let pcm = resolve_pcm(
            "Ability point",
            cfg.level_up_sound.custom_path.as_deref(),
            || synthesize_category_sound("level_up", &cfg.level_up_sound.preset_id),
        )?;
        let vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &pcm);
        for p in level_up_sound_paths() {
            files.insert(p, vsnd.clone());
        }
    }

    if cfg.wall_jump_sound.enabled {
        let pcm = resolve_pcm(
            "Wall jump",
            cfg.wall_jump_sound.custom_path.as_deref(),
            || synthesize_category_sound("wall_jump", &cfg.wall_jump_sound.preset_id),
        )?;
        let vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &pcm);
        for p in wall_jump_sound_paths() {
            files.insert(p, vsnd.clone());
        }
    }

    if cfg.wooden_crates_sound.enabled {
        let pcm = resolve_pcm(
            "Wooden crates",
            cfg.wooden_crates_sound.custom_path.as_deref(),
            || synthesize_category_sound("wooden_crates", &cfg.wooden_crates_sound.preset_id),
        )?;
        let vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &pcm);
        for p in wooden_crate_sound_paths() {
            files.insert(p, vsnd.clone());
        }
    }

    if cfg.heavy_crates_sound.enabled {
        let pcm = resolve_pcm(
            "Heavy crates",
            cfg.heavy_crates_sound.custom_path.as_deref(),
            || synthesize_category_sound("heavy_crates", &cfg.heavy_crates_sound.preset_id),
        )?;
        let vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &pcm);
        for p in heavy_crate_sound_paths() {
            files.insert(p, vsnd.clone());
        }
    }

    if cfg.golden_statues_sound.enabled {
        let pcm = resolve_pcm(
            "Golden statues",
            cfg.golden_statues_sound.custom_path.as_deref(),
            || synthesize_category_sound("golden_statues", &cfg.golden_statues_sound.preset_id),
        )?;
        let vsnd = build_vsnd_pcm16(SAMPLE_RATE, 1, &pcm);
        for p in golden_statue_sound_paths() {
            files.insert(p, vsnd.clone());
        }
    }

    // Embed a small JSON marker so CustomLock+ always recognizes its own VPKs reliably
    if !files.is_empty() {
        let manifest = serde_json::json!({
            "generator": "CustomLock+",
            "version": env!("CARGO_PKG_VERSION"),
            "config": cfg,
            "mods": summaries.iter().map(|s| &s.mod_id).collect::<Vec<_>>(),
        });
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        files.insert(MANIFEST_PATH.to_string(), manifest_bytes);
    }

    Ok(BuildOutput { files, summaries })
}

/// Build a single isolated mod for the "Export VPK" button.
pub fn build_single_mod(
    game_vpk: &VpkPackage,
    cfg: &ModConfig,
    mod_id: &str,
) -> Result<BuildOutput, String> {
    let mut single = ModConfig::default();
    match mod_id {
        "heroColor" => { single.hero_color = cfg.hero_color.clone(); single.hero_color.enabled = true; }
        "enemyHealthBar" => { single.enemy_health_bar = cfg.enemy_health_bar.clone(); single.enemy_health_bar.enabled = true; }
        "allyHealthBar" => { single.ally_health_bar = cfg.ally_health_bar.clone(); single.ally_health_bar.enabled = true; }
        "soulOrbs" => { single.soul_orbs = cfg.soul_orbs.clone(); single.soul_orbs.enabled = true; }
        "outlines" => { single.outlines = cfg.outlines.clone(); single.outlines.enabled = true; }
        "mapTextures" => { single.map_textures.enabled = true; }
        "galaxySky" => { single.galaxy_sky.enabled = true; }
        "vindictaScope" => { single.vindicta_scope.enabled = true; }
        "hitSounds" => { single.hit_sounds = cfg.hit_sounds.clone(); single.hit_sounds.enabled = true; }
        "levelUpSound" => { single.level_up_sound = cfg.level_up_sound.clone(); single.level_up_sound.enabled = true; }
        "wallJumpSound" => { single.wall_jump_sound = cfg.wall_jump_sound.clone(); single.wall_jump_sound.enabled = true; }
        "woodenCratesSound" => { single.wooden_crates_sound = cfg.wooden_crates_sound.clone(); single.wooden_crates_sound.enabled = true; }
        "heavyCratesSound" => { single.heavy_crates_sound = cfg.heavy_crates_sound.clone(); single.heavy_crates_sound.enabled = true; }
        "goldenStatuesSound" => { single.golden_statues_sound = cfg.golden_statues_sound.clone(); single.golden_statues_sound.enabled = true; }
        _ => return Err(format!("Unknown mod id: {mod_id}")),
    }
    build_all_mods(game_vpk, &single)
}

fn resolve_pcm<F>(label: &str, custom_path: Option<&str>, fallback: F) -> Result<Vec<i16>, String>
where
    F: FnOnce() -> Vec<i16>,
{
    if let Some(p) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        if !Path::new(p).is_file() {
            return Err(format!(
                "Custom audio file for {label} was moved or deleted ({p}). Pick a new file or click 'Use preset'."
            ));
        }
        return decode_custom_audio(p);
    }
    Ok(fallback())
}

fn patch_generic_data(game_vpk: &VpkPackage, cfg: &ModConfig) -> Result<Vec<u8>, String> {
    let raw = game_vpk
        .read("scripts/generic_data.vdata_c")
        .map_err(|e| e.to_string())?;
    let mut res = ValveResource::parse(&raw).map_err(|e| e.to_string())?;
    let data_blk = res.block(b"DATA").ok_or("generic_data missing DATA block")?;
    let mut doc = Kv3Doc::parse(data_blk).map_err(|e| e.to_string())?;

    let mut targets: Vec<(String, Kv3Ref)> = Vec::new();
    doc.walk(|path, r| {
        if let Some(&key) = path.last() {
            if matches!(
                key,
                "m_OutlineColorFriend"
                    | "m_OutlineColorEnemy"
                    | "m_OutlineColorEnemyHero"
                    | "m_ColorFriend"
                    | "m_ColorEnemy"
            ) {
                targets.push((key.to_string(), r.clone()));
            }
        }
    })
    .map_err(|e| e.to_string())?;

    for (key, r) in targets {
        match key.as_str() {
            "m_OutlineColorEnemy" | "m_OutlineColorEnemyHero" if cfg.outlines.enabled => {
                let (cr, cg, cb) = parse_hex_with_brightness(
                    &cfg.outlines.enemy_hex,
                    cfg.outlines.enemy_brightness,
                );
                doc.set_packed_array_f64(&r, &[cr as f64, cg as f64, cb as f64, 255.0]);
            }
            "m_OutlineColorFriend" if cfg.outlines.enabled => {
                let (cr, cg, cb) = parse_hex_with_brightness(
                    &cfg.outlines.ally_hex,
                    cfg.outlines.ally_brightness,
                );
                doc.set_packed_array_f64(&r, &[cr as f64, cg as f64, cb as f64, 255.0]);
            }
            "m_ColorEnemy" if cfg.enemy_health_bar.enabled => {
                let (cr, cg, cb) = parse_hex_with_brightness(
                    &cfg.enemy_health_bar.hex,
                    cfg.enemy_health_bar.brightness,
                );
                doc.set_packed_array_f64(&r, &[cr as f64, cg as f64, cb as f64, 255.0]);
            }
            "m_ColorFriend" if cfg.ally_health_bar.enabled => {
                let (cr, cg, cb) = parse_hex_with_brightness(
                    &cfg.ally_health_bar.hex,
                    cfg.ally_health_bar.brightness,
                );
                doc.set_packed_array_f64(&r, &[cr as f64, cg as f64, cb as f64, 255.0]);
            }
            _ => {}
        }
    }

    if let Some(blk) = res.block_mut(b"DATA") {
        *blk = doc.serialize_uncompressed();
    }
    Ok(res.serialize())
}

fn patch_soul_orb_vmat(
    game_vpk: &VpkPackage,
    vpath: &str,
    r: u8,
    g: u8,
    b: u8,
) -> Result<Vec<u8>, String> {
    let raw = game_vpk.read(vpath).map_err(|e| e.to_string())?;
    let mut res = ValveResource::parse(&raw).map_err(|e| e.to_string())?;
    let data_blk = res.block(b"DATA").ok_or("vmat missing DATA block")?;
    let mut doc = Kv3Doc::parse(data_blk).map_err(|e| e.to_string())?;

    let mut pending_name = String::new();
    let mut to_patch: Vec<Kv3Ref> = Vec::new();
    doc.walk(|path, r_ref| {
        if path.contains(&"m_vectorParams") {
            match (path.last().copied(), r_ref) {
                (Some("m_name"), Kv3Ref::StringVal(s)) => pending_name = s.clone(),
                (Some("m_value"), Kv3Ref::PackedArray { .. }) => {
                    if matches!(
                        pending_name.as_str(),
                        "g_vColorTint1" | "g_vSelfIllumTint1" | "g_vSelfIllumFresnelMaskTint1"
                    ) {
                        to_patch.push(r_ref.clone());
                    }
                }
                _ => {}
            }
        }
    })
    .map_err(|e| e.to_string())?;

    let fr = r as f64 / 255.0;
    let fg = g as f64 / 255.0;
    let fb = b as f64 / 255.0;
    for item in to_patch {
        doc.set_packed_array_f64(&item, &[fr, fg, fb, 1.0]);
    }

    if let Some(blk) = res.block_mut(b"DATA") {
        *blk = doc.serialize_uncompressed();
    }
    Ok(res.serialize())
}

fn replace_define_color(css: &str, var_name: &str, hex: &str) -> String {
    let needle = format!("@define {var_name}:");
    let mut out = String::with_capacity(css.len() + 16);
    let mut rest = css;
    while let Some(idx) = rest.find(&needle) {
        out.push_str(&rest[..idx]);
        let after = &rest[idx..];
        if let Some(semi) = after.find(';') {
            out.push_str(&format!("@define {var_name}: {hex};"));
            rest = &after[semi + 1..];
        } else {
            out.push_str(after);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn is_hero_color_tex(lower: &str) -> bool {
    (lower.contains("_color") || lower.contains("g_tcolor") || lower.contains("albedo"))
        && !lower.contains("_mask")
        && !lower.contains("_trans")
        && !lower.contains("_normal")
        && !lower.contains("_rough")
        && !lower.contains("_ao")
        && !lower.contains("_metal")
        && !lower.contains("eye")
        && !lower.contains("fx")
}

fn discover_hero_textures(all_paths: &[String], include_matte: bool) -> Vec<String> {
    all_paths
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            (l.starts_with("models/heroes_wip/") || l.starts_with("models/heroes_staging/"))
                && l.ends_with(".vtex_c")
                && (is_hero_color_tex(&l)
                    || (include_matte
                        && (l.contains("_normal")
                            || l.contains("normalroughness")
                            || l.contains("_metal"))))
        })
        .cloned()
        .collect()
}

fn discover_soul_orb_paths(all_paths: &[String]) -> Vec<String> {
    all_paths
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            (l.starts_with("materials/models/particle/generic_soul_orb")
                && (l.ends_with(".vmat_c")
                    || (l.ends_with(".vtex_c") && l.contains("g_tcolor"))))
                || (l.starts_with("models/particle/materials/soul_gem")
                    && (l.ends_with(".vmat_c")
                        || (l.ends_with(".vtex_c")
                            && (l.contains("g_tcolor") || l.contains("_color")))))
        })
        .cloned()
        .collect()
}

fn is_world_color_tex(lower: &str) -> bool {
    (lower.contains("_color") || lower.contains("g_tcolor") || lower.contains("_albedo"))
        && !lower.contains("_normal")
        && !lower.contains("_rough")
        && !lower.contains("_metal")
        && !lower.contains("_ao")
        && !lower.contains("_disp")
}

pub fn discover_map_textures(all_paths: &[String]) -> Vec<String> {
    const MAT_EXCL: &[&str] = &[
        "materials/skybox/",
        "materials/particle/",
        "materials/particles/",
        "materials/dev/",
        "materials/default/",
        "materials/effects/",
        "materials/models/",
        "materials/vgui/",
        "materials/panorama/",
        "materials/tools/",
        "materials/decals/",
        "materials/decaltests/",
        "materials/overlays/",
        "materials/signage/",
        "materials/glass/",
        "materials/water/",
        "materials/foliage/",
        "materials/lights/",
        "materials/cards/",
        "materials/hotspot_overlay/",
        "materials/status/",
        "materials/window/",
        "materials/minimap/",
        "materials/voting/",
    ];
    const MODEL_WORLD_INCL: &[&str] = &[
        "models/architecture/",
        "models/props_structures/",
        "models/props_street/",
        "models/props_city/",
        "models/props_vehicles/",
        "models/props_market/",
        "models/props/",
        "models/buildings_background/",
        "models/street/",
        "models/props_barricades/",
        "models/props_retainingwalls/",
        "models/pipes/",
        "models/backdrop/",
        "models/hideout/",
    ];
    all_paths
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            if !l.ends_with(".vtex_c") {
                return false;
            }
            if l.contains("_vmorf")
                || l.contains("_trans")
                || l.contains("_alpha")
                || l.contains("_mask")
                || l.contains("selfillum")
                || l.contains("glass")
                || l.contains("window")
                || l.contains("sign")
                || l.contains("decal")
                || l.contains("overlay")
                || l.contains("foliage")
                || l.contains("leaf")
                || l.contains("leaves")
                || l.contains("grass")
                || l.contains("flower")
                || l.contains("banner")
            {
                return false;
            }
            let in_mat = l.starts_with("materials/")
                && !MAT_EXCL.iter().any(|ex| l.starts_with(ex));
            let in_world_model = MODEL_WORLD_INCL.iter().any(|inc| l.starts_with(inc));
            if !(in_mat || in_world_model) {
                return false;
            }
            is_world_color_tex(&l)
                || l.contains("_normal")
                || l.contains("normalroughness")
                || l.contains("_rough")
                || l.contains("_disp")
                || l.contains("_metal")
                || l.contains("_ao")
                || l.contains("ambientocclusion")
        })
        .cloned()
        .collect()
}

fn discover_skybox_textures(all_paths: &[String]) -> Vec<String> {
    all_paths
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            l.starts_with("materials/skybox/dl_midtown_") && l.ends_with(".vtex_c")
        })
        .cloned()
        .collect()
}

fn hit_sound_paths() -> Vec<String> {
    let mut v = Vec::with_capacity(18);
    for i in 1..=6 {
        v.push(format!("sounds/hit_indicators/damage_receive_default_0{i}.vsnd_c"));
        v.push(format!("sounds/hit_indicators/damage_send_default_0{i}.vsnd_c"));
        v.push(format!("sounds/hit_indicators/damage_send_crit_0{i}.vsnd_c"));
    }
    v
}

fn level_up_sound_paths() -> Vec<String> {
    vec![
        "sounds/ui/ui_hud_acquire_ap_01.vsnd_c".into(),
        "sounds/ui/ui_hud_acquire_ap_02.vsnd_c".into(),
        "sounds/ui/ui_hud_acquire_ap_03.vsnd_c".into(),
        "sounds/ui/ui_hud_acquire_ap_04.vsnd_c".into(),
        "sounds/ui/tutorial/popup_level_up.vsnd_c".into(),
    ]
}

fn wall_jump_sound_paths() -> Vec<String> {
    (1..=6)
        .map(|i| format!("sounds/player/wall_jump_0{i}.vsnd_c"))
        .collect()
}

fn wooden_crate_sound_paths() -> Vec<String> {
    let mut v: Vec<String> = (1..=6)
        .map(|i| format!("sounds/world/breakables/wood/wood_crate_break_0{i}.vsnd_c"))
        .collect();
    for i in 1..=4 {
        v.push(format!(
            "sounds/world/breakables/present/seasonal_present_smash_0{i}.vsnd_c"
        ));
    }
    v
}

fn heavy_crate_sound_paths() -> Vec<String> {
    (1..=3)
        .map(|i| format!("sounds/world/breakables/tough_crate/tough_crate_break_0{i}.vsnd_c"))
        .collect()
}

fn golden_statue_sound_paths() -> Vec<String> {
    let mut v: Vec<String> = (1..=6)
        .map(|i| format!("sounds/world/breakables/pottery/ceramic_satue_break_0{i}.vsnd_c"))
        .collect();
    for i in 1..=6 {
        v.push(format!(
            "sounds/world/breakables/pottery/powerup_statue_paper_burst_0{i}.vsnd_c"
        ));
    }
    v
}
