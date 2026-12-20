//! Extracts real Deadlock visual assets directly from the user's local `pak01_dir.vpk`
//! (hero 3D renders, Vindicta's real sniper scope texture, Midtown surface palette samples),
//! renders our actual Galaxy Sky panorama preview, and computes real PCM audio waveforms.
//!
//! Zero copyrighted Valve files are stored in the repository; everything is read cleanly from
//! the user's own Deadlock install at runtime.

use std::io::Cursor;

use base64::Engine as _;
use serde::Serialize;

use crate::assets::galaxy_sky::sample_galaxy_rgb;
use crate::source2::resource::ValveResource;
use crate::source2::vpk::VpkPackage;
use crate::source2::vtex::{linear_to_srgb_u8, read_vtex_header};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSurfaceSample {
    pub category: String,
    pub name: String,
    pub hex: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewAssets {
    /// Real Deadlock 3D hero cutout (Lady Geist) from pak01_dir.vpk as PNG data URL
    pub hero_enemy_png: Option<String>,
    /// Real Deadlock 3D sandbox trooper cutout from pak01_dir.vpk as PNG data URL
    pub hero_ally_png: Option<String>,
    /// Real Deadlock Vindicta portrait card from pak01_dir.vpk as PNG data URL
    pub hero_vindicta_png: Option<String>,
    /// Real Deadlock Haze portrait card from pak01_dir.vpk as PNG data URL
    pub hero_haze_png: Option<String>,
    /// Real Deadlock settings reticle backdrop photo from pak01_dir.vpk
    pub backdrop_png: Option<String>,
    /// Real Deadlock Vindicta `scope_common_psd` texture from pak01_dir.vpk
    pub scope_overlay_png: Option<String>,
    /// Exact equirectangular render of our procedural Galaxy Sky cubemap
    pub galaxy_sky_png: String,
    /// Real Midtown architectural surface colors sampled from the user's pak01_dir.vpk
    pub map_surfaces: Vec<MapSurfaceSample>,
    pub total_map_surfaces: usize,
    pub total_hero_textures: usize,
}

pub fn load_preview_assets(game_vpk: &VpkPackage) -> PreviewAssets {
    let hero_enemy_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/main_menu/play/card_play_subject_psd.vtex_c",
        420,
    );
    let hero_ally_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/main_menu/play/card_sandbox_subject_psd.vtex_c",
        380,
    );
    let hero_vindicta_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/heroes/hornet_card_psd.vtex_c",
        280,
    );
    let hero_haze_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/heroes/haze_card_psd.vtex_c",
        280,
    );
    let backdrop_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/buttons/temp_preview_panel_reticle_png.vtex_c",
        440,
    );
    let scope_overlay_png = extract_vtex_as_data_url(
        game_vpk,
        "panorama/images/hud/crosshair/scope_common_psd.vtex_c",
        512,
    );
    let galaxy_sky_png = render_galaxy_sky_panorama_data_url(640, 220);

    let all_paths = game_vpk.entry_paths();
    let total_hero_textures = all_paths
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            (l.starts_with("models/heroes_wip/") || l.starts_with("models/heroes_staging/"))
                && l.ends_with(".vtex_c")
                && (l.contains("_color") || l.contains("g_tcolor"))
        })
        .count();

    let (map_surfaces, total_map_surfaces) = sample_midtown_surfaces(game_vpk, &all_paths);

    PreviewAssets {
        hero_enemy_png,
        hero_ally_png,
        hero_vindicta_png,
        hero_haze_png,
        backdrop_png,
        scope_overlay_png,
        galaxy_sky_png,
        map_surfaces,
        total_map_surfaces,
        total_hero_textures,
    }
}

/// Extract a BGRA8888 (`fmt=28`), RGBA8888 (`fmt=4`), or embedded PNG (`fmt=16`/`18`) VTEX as a PNG data URL.
fn extract_vtex_as_data_url(game_vpk: &VpkPackage, vpath: &str, max_dim: u32) -> Option<String> {
    let raw = game_vpk.read(vpath).ok()?;
    let res = ValveResource::parse(&raw).ok()?;
    let data = res.block(b"DATA")?;
    if data.len() < 28 {
        return None;
    }
    let width = u16::from_le_bytes(data[20..22].try_into().ok()?) as usize;
    let height = u16::from_le_bytes(data[22..24].try_into().ok()?) as usize;
    let fmt = data[26];
    let tail = &res.trailing_data;

    if fmt == 16 || fmt == 18 {
        // Already valid PNG bytes!
        if tail.starts_with(b"\x89PNG") {
            let b64 = base64::engine::general_purpose::STANDARD.encode(tail);
            return Some(format!("data:image/png;base64,{b64}"));
        }
        return None;
    }

    if fmt != 28 && fmt != 4 {
        return None;
    }

    let need = width * height * 4;
    if tail.len() < need || width == 0 || height == 0 {
        return None;
    }
    let src = &tail[tail.len() - need..];

    // Downsample cleanly with box-area averaging if larger than max_dim
    let scale = (width.max(height) as f32 / max_dim as f32).max(1.0);
    let out_w = ((width as f32 / scale).round() as usize).max(1);
    let out_h = ((height as f32 / scale).round() as usize).max(1);
    let mut rgba = vec![0u8; out_w * out_h * 4];

    for oy in 0..out_h {
        let y0 = (oy * height) / out_h;
        let y1 = (((oy + 1) * height) / out_h).max(y0 + 1).min(height);
        for ox in 0..out_w {
            let x0 = (ox * width) / out_w;
            let x1 = (((ox + 1) * width) / out_w).max(x0 + 1).min(width);
            let mut r_sum = 0u64;
            let mut g_sum = 0u64;
            let mut b_sum = 0u64;
            let mut a_sum = 0u64;
            let mut count = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let si = (sy * width + sx) * 4;
                    let (r, g, b, a) = if fmt == 28 {
                        (src[si + 2] as u64, src[si + 1] as u64, src[si] as u64, src[si + 3] as u64)
                    } else {
                        (src[si] as u64, src[si + 1] as u64, src[si + 2] as u64, src[si + 3] as u64)
                    };
                    r_sum += r * a;
                    g_sum += g * a;
                    b_sum += b * a;
                    a_sum += a;
                    count += 1;
                }
            }
            let di = (oy * out_w + ox) * 4;
            let out_a = (a_sum / count.max(1)).min(255) as u8;
            if a_sum > 0 {
                rgba[di] = (r_sum / a_sum).min(255) as u8;
                rgba[di + 1] = (g_sum / a_sum).min(255) as u8;
                rgba[di + 2] = (b_sum / a_sum).min(255) as u8;
            }
            rgba[di + 3] = out_a;
        }
    }

    encode_rgba_png_data_url(out_w as u32, out_h as u32, &rgba)
}

/// Render an authentic equirectangular panorama preview using the exact same Galaxy Sky shader as the VPK!
pub fn render_galaxy_sky_panorama_data_url(width: u32, height: u32) -> String {
    let w = width as usize;
    let h = height as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        // Upper hemisphere sky dome (elevation 0.05..0.85 rad)
        let elev = (1.0 - (y as f32 / h as f32)) * 1.15 - 0.05;
        let cos_e = elev.cos();
        let sin_e = elev.sin();
        for x in 0..w {
            let az = (x as f32 / w as f32) * std::f32::consts::TAU;
            let dx = az.cos() * cos_e;
            let dy = az.sin() * cos_e;
            let dz = sin_e;
            let (r, g, b) = sample_galaxy_rgb(dx, dy, dz);
            let idx = (y * w + x) * 4;
            rgba[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    encode_rgba_png_data_url(width, height, &rgba).unwrap_or_default()
}

fn sample_midtown_surfaces(
    game_vpk: &VpkPackage,
    all_paths: &[String],
) -> (Vec<MapSurfaceSample>, usize) {
    let categories = [
        ("materials/brick/", "Brick"),
        ("materials/asphalt/", "Asphalt"),
        ("materials/concrete/", "Concrete"),
        ("materials/stone/", "Stone"),
        ("materials/wood/", "Wood"),
        ("materials/marble/", "Marble"),
        ("materials/roofs/", "Roof"),
        ("materials/tile/", "Tile"),
    ];

    let total = crate::mods::builder::discover_map_textures(all_paths).len();

    let mut samples = Vec::new();
    for (prefix, cat_label) in categories {
        if let Some(found) = all_paths.iter().find(|p| {
            let l = p.to_ascii_lowercase();
            l.starts_with(prefix)
                && l.ends_with(".vtex_c")
                && (l.contains("_color") || l.contains("g_tcolor"))
        }) {
            if let Ok(hdr_bytes) = game_vpk.read_prefix(found, 4096) {
                if let Some(info) = read_vtex_header(&hdr_bytes) {
                    let r = linear_to_srgb_u8(info.reflectivity[0]).max(24);
                    let g = linear_to_srgb_u8(info.reflectivity[1]).max(24);
                    let b = linear_to_srgb_u8(info.reflectivity[2]).max(24);
                    let short = found
                        .rsplit('/')
                        .next()
                        .unwrap_or(found)
                        .split("_color")
                        .next()
                        .unwrap_or(cat_label)
                        .replace('_', " ");
                    samples.push(MapSurfaceSample {
                        category: cat_label.into(),
                        name: short,
                        hex: format!("#{r:02X}{g:02X}{b:02X}"),
                    });
                }
            }
        }
    }

    (samples, total)
}

/// Compute a 64-bin real peak amplitude envelope (`0.0..=1.0`) from PCM16 audio samples.
pub fn compute_waveform_peaks(samples: &[i16], bins: usize) -> Vec<f32> {
    if samples.is_empty() || bins == 0 {
        return vec![0.0; bins];
    }
    let chunk = (samples.len() as f32 / bins as f32).max(1.0);
    let mut peaks = Vec::with_capacity(bins);
    for i in 0..bins {
        let start = (i as f32 * chunk) as usize;
        let end = (((i + 1) as f32 * chunk).ceil() as usize).min(samples.len());
        let max_val = samples[start..end]
            .iter()
            .map(|&s| (s as i32).abs())
            .max()
            .unwrap_or(0) as f32;
        peaks.push((max_val / 32767.0).clamp(0.0, 1.0));
    }
    peaks
}

fn encode_rgba_png_data_url(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(Cursor::new(&mut png_bytes), width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    Some(format!("data:image/png;base64,{b64}"))
}
