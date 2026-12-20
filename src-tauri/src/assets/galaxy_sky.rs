//! Seamless procedural 6-face cosmic nebula & starfield cubemap generator for Galaxy Sky.
//!
//! Samples 3D unit-sphere directions so all 6 cubemap faces stitch seamlessly with zero edges.

use rayon::prelude::*;

use crate::source2::vtex::build_vtex_cubemap_rgba8888;

/// Generate a compiled `.vtex_c` 6-face RGBA8888 Galaxy Sky cubemap (512x512 per face).
pub fn generate_galaxy_sky_vtex(face_size: u16) -> Vec<u8> {
    let s = face_size as usize;
    let faces_vec: Vec<Vec<u8>> = (0..6)
        .into_par_iter()
        .map(|face| render_face(face, s))
        .collect();
    let faces: [Vec<u8>; 6] = faces_vec.try_into().expect("6 cubemap faces");
    build_vtex_cubemap_rgba8888(face_size, &faces)
}

fn render_face(face: usize, size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        let v = ((y as f32 + 0.5) / size as f32) * 2.0 - 1.0;
        for x in 0..size {
            let u = ((x as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let (dx, dy, dz) = cube_dir(face, u, v);
            let (r, g, b) = sample_galaxy(dx, dy, dz);
            let idx = (y * size + x) * 4;
            rgba[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    rgba
}

fn cube_dir(face: usize, u: f32, v: f32) -> (f32, f32, f32) {
    let (x, y, z) = match face {
        0 => (1.0, -v, -u),  // +X
        1 => (-1.0, -v, u),  // -X
        2 => (u, 1.0, v),    // +Y
        3 => (u, -1.0, -v),  // -Y
        4 => (u, -v, 1.0),   // +Z
        _ => (-u, -v, -1.0), // -Z
    };
    let inv = (x * x + y * y + z * z).sqrt().recip();
    (x * inv, y * inv, z * inv)
}

pub fn sample_galaxy_rgb(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    sample_galaxy(x, y, z)
}

fn sample_galaxy(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    // Base deep cosmic sky gradient (slightly warmer dusk indigo near horizon, deep velvet space overhead)
    let elev = z.clamp(-1.0, 1.0); // Source 2 Z-up skybox
    let horizon = (1.0 - elev.abs()).powf(3.0);
    let mut r = 0.015 + horizon * 0.035;
    let mut g = 0.016 + horizon * 0.025;
    let mut b = 0.038 + horizon * 0.065;

    // Tilted galactic plane coordinate
    let gal_plane = (0.48 * x + 0.56 * y + 0.67 * z).abs();
    let band = (-gal_plane * gal_plane * 9.5).exp();

    let n1 = fbm3(x * 2.8 + 1.3, y * 2.8 - 0.7, z * 2.8 + 2.1);
    let n2 = fbm3(x * 6.2 - 3.1, y * 6.2 + 1.9, z * 6.2 - 0.8);
    let dust = fbm3(x * 4.5 + 4.2, y * 4.5 + 2.4, z * 4.5 - 3.3);

    // Purple/indigo & cosmic cyan-gold nebula wisps along the Milky Way arc
    let neb_violet = (band * (n1 * 0.75 + n2 * 0.45)).clamp(0.0, 1.0).powf(1.4);
    let neb_magenta = (band * (n2 * 0.85 - 0.25).max(0.0)).powf(1.5);
    let neb_teal = ((1.0 - gal_plane).powf(2.0) * (n1 * 0.6 - 0.25).max(0.0)).powf(1.6);
    let dust_lane = (band * (dust - 0.42).max(0.0) * 1.5).clamp(0.0, 0.7);

    r += neb_violet * 0.24 + neb_magenta * 0.34 + neb_teal * 0.05;
    g += neb_violet * 0.11 + neb_magenta * 0.10 + neb_teal * 0.17;
    b += neb_violet * 0.44 + neb_magenta * 0.36 + neb_teal * 0.30;

    // Dark cosmic dust occlusion inside the core
    r *= 1.0 - dust_lane * 0.55;
    g *= 1.0 - dust_lane * 0.58;
    b *= 1.0 - dust_lane * 0.48;

    // Multi-scale crisp procedural starfield on 3D integer cell grid
    let (sr1, sg1, sb1) = star_layer(x, y, z, 95.0, 0.986, 1.0);
    let (sr2, sg2, sb2) = star_layer(x, y, z, 185.0, 0.991, 0.72);
    let (sr3, sg3, sb3) = star_layer(x, y, z, 52.0, 0.994, 1.35);

    r += sr1 + sr2 + sr3;
    g += sg1 + sg2 + sg3;
    b += sb1 + sb2 + sb3;

    (r, g, b)
}

fn star_layer(x: f32, y: f32, z: f32, scale: f32, threshold: f32, boost: f32) -> (f32, f32, f32) {
    let px = x * scale;
    let py = y * scale;
    let pz = z * scale;
    let ix = px.floor() as i32;
    let iy = py.floor() as i32;
    let iz = pz.floor() as i32;

    let h = hash3(ix, iy, iz);
    if h < threshold {
        return (0.0, 0.0, 0.0);
    }

    let jx = hash3(ix.wrapping_add(17), iy, iz) * 0.7 + 0.15;
    let jy = hash3(ix, iy.wrapping_add(31), iz) * 0.7 + 0.15;
    let jz = hash3(ix, iy, iz.wrapping_add(47)) * 0.7 + 0.15;

    let fx = px - ix as f32 - jx;
    let fy = py - iy as f32 - jy;
    let fz = pz - iz as f32 - jz;
    let d2 = fx * fx + fy * fy + fz * fz;

    let bright = ((h - threshold) / (1.0 - threshold)).powf(1.5) * boost;
    let core = (-d2 * 52.0).exp() * bright;
    let halo = (-d2 * 10.0).exp() * bright * 0.22;
    let intensity = core + halo;

    // Subtle realistic star color temperature (cool blue-white, pure white, warm amber)
    let temp = hash3(ix.wrapping_add(73), iy.wrapping_add(19), iz);
    let (tr, tg, tb) = if temp < 0.33 {
        (0.76, 0.86, 1.0)
    } else if temp < 0.75 {
        (0.98, 0.96, 0.94)
    } else {
        (1.0, 0.87, 0.68)
    };
    (intensity * tr, intensity * tg, intensity * tb)
}

fn fbm3(mut x: f32, mut y: f32, mut z: f32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    for _ in 0..4 {
        sum += value_noise3(x, y, z) * amp;
        x *= 2.03;
        y *= 2.03;
        z *= 2.03;
        amp *= 0.5;
    }
    sum
}

fn value_noise3(x: f32, y: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let fx = smooth(x - ix as f32);
    let fy = smooth(y - iy as f32);
    let fz = smooth(z - iz as f32);

    let c000 = hash3(ix, iy, iz);
    let c100 = hash3(ix + 1, iy, iz);
    let c010 = hash3(ix, iy + 1, iz);
    let c110 = hash3(ix + 1, iy + 1, iz);
    let c001 = hash3(ix, iy, iz + 1);
    let c101 = hash3(ix + 1, iy, iz + 1);
    let c011 = hash3(ix, iy + 1, iz + 1);
    let c111 = hash3(ix + 1, iy + 1, iz + 1);

    let x00 = lerp(c000, c100, fx);
    let x10 = lerp(c010, c110, fx);
    let x01 = lerp(c001, c101, fx);
    let x11 = lerp(c011, c111, fx);
    let y0 = lerp(x00, x10, fy);
    let y1 = lerp(x01, x11, fy);
    lerp(y0, y1, fz)
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add((z as u32).wrapping_mul(2_147_483_647));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    (n & 0x00FF_FFFF) as f32 / 16_777_216.0
}
