//! Pure-Rust Source 2 VTEX v1 reader (reflectivity / header) and RGBA8888 2D + Cubemap generator.

use crate::source2::resource::{ResourceBlock, ValveResource};

pub const VTEX_FMT_RGBA8888: u8 = 4;
pub const VTEX_FLAG_CUBE_TEXTURE: u16 = 1 << 4;

#[derive(Debug, Clone, Copy)]
pub struct VtexHeaderInfo {
    pub flags: u16,
    pub reflectivity: [f32; 4],
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub format: u8,
    pub num_mip_levels: u8,
}

/// Fast header-only read of a `.vtex_c` file (works on just the first ~4 KiB prefix!).
pub fn read_vtex_header(prefix: &[u8]) -> Option<VtexHeaderInfo> {
    if prefix.len() < 16 {
        return None;
    }
    let header_ver = u16::from_le_bytes(prefix[4..6].try_into().ok()?);
    if header_ver != 12 {
        return None;
    }
    let block_offset = u32::from_le_bytes(prefix[8..12].try_into().ok()?) as usize;
    let block_count = u32::from_le_bytes(prefix[12..16].try_into().ok()?) as usize;
    let table_start = 8usize.checked_add(block_offset)?;

    for i in 0..block_count {
        let ep = table_start + i * 12;
        if ep + 12 > prefix.len() {
            return None;
        }
        if &prefix[ep..ep + 4] == b"DATA" {
            let rel = u32::from_le_bytes(prefix[ep + 4..ep + 8].try_into().ok()?) as usize;
            let sz = u32::from_le_bytes(prefix[ep + 8..ep + 12].try_into().ok()?) as usize;
            let abs = ep + 4 + rel;
            if sz < 40 || abs + 40 > prefix.len() {
                return None;
            }
            let d = &prefix[abs..abs + 40];
            let flags = u16::from_le_bytes(d[2..4].try_into().ok()?);
            let r = f32::from_le_bytes(d[4..8].try_into().ok()?);
            let g = f32::from_le_bytes(d[8..12].try_into().ok()?);
            let b = f32::from_le_bytes(d[12..16].try_into().ok()?);
            let a = f32::from_le_bytes(d[16..20].try_into().ok()?);
            let width = u16::from_le_bytes(d[20..22].try_into().ok()?);
            let height = u16::from_le_bytes(d[22..24].try_into().ok()?);
            let depth = u16::from_le_bytes(d[24..26].try_into().ok()?);
            let format = d[26];
            let num_mip_levels = d[27];
            return Some(VtexHeaderInfo {
                flags,
                reflectivity: [r, g, b, a],
                width,
                height,
                depth,
                format,
                num_mip_levels,
            });
        }
    }
    None
}

/// Build a valid compiled Source 2 `.vtex_c` (v1) from RGBA8888 pixel data with full mip chain.
/// Mips are stored smallest-to-largest (Source 2 convention) after the DATA block.
pub fn build_vtex_rgba8888_2d(width: u16, height: u16, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(rgba.len(), width as usize * height as usize * 4);
    let mips = generate_mip_chain_rgba8888(width as usize, height as usize, rgba);
    let num_mips = mips.len() as u8;
    let refl = average_linear_reflectivity(rgba);

    // Mips stored smallest -> largest in Source 2 VTEX
    let mut pixel_stream = Vec::new();
    for mip in mips.iter().rev() {
        pixel_stream.extend_from_slice(mip);
    }

    build_vtex_raw(width, height, 1, 0, num_mips, refl, pixel_stream)
}

/// Build a solid-color 4x4 RGBA8888 `.vtex_c` (tiny, instant, zero compression artifacts).
pub fn build_solid_vtex(r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(4 * 4 * 4);
    for _ in 0..16 {
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    build_vtex_rgba8888_2d(4, 4, &rgba)
}

/// Build a subtle Quake-style 16x16 flat-shaded `.vtex_c` preserving the surface's average palette tone.
pub fn build_simplified_surface_vtex(r: u8, g: u8, b: u8) -> Vec<u8> {
    let w = 16usize;
    let h = 16usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            // Very subtle architectural tile edge (2% darker on 1px seam) so geometry planes stay legible
            let edge = x == 0 || y == 0;
            let mult = if edge { 0.94f32 } else { 1.0f32 };
            let pr = ((r as f32) * mult).clamp(0.0, 255.0) as u8;
            let pg = ((g as f32) * mult).clamp(0.0, 255.0) as u8;
            let pb = ((b as f32) * mult).clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[pr, pg, pb, 255]);
        }
    }
    build_vtex_rgba8888_2d(w as u16, h as u16, &rgba)
}

/// Build a valid 6-face Source 2 cubemap `.vtex_c` (`CUBE_TEXTURE` flag, RGBA8888, full mip chain).
/// `faces` order: [+X, -X, +Y, -Y, +Z, -Z], each `size x size x 4` RGBA8888.
pub fn build_vtex_cubemap_rgba8888(size: u16, faces: &[Vec<u8>; 6]) -> Vec<u8> {
    let s = size as usize;
    let face_chains: Vec<Vec<Vec<u8>>> = faces
        .iter()
        .map(|f| {
            assert_eq!(f.len(), s * s * 4);
            generate_mip_chain_rgba8888(s, s, f)
        })
        .collect();
    let num_mips = face_chains[0].len();

    // Average reflectivity across all 6 faces
    let mut avg = [0.0f64; 4];
    for f in faces {
        let r = average_linear_reflectivity(f);
        for c in 0..4 {
            avg[c] += r[c] as f64;
        }
    }
    let refl = [
        (avg[0] / 6.0) as f32,
        (avg[1] / 6.0) as f32,
        (avg[2] / 6.0) as f32,
        (avg[3] / 6.0) as f32,
    ];

    // Source 2 cubemap layout: smallest mip -> largest mip; within each mip level, all 6 faces in order
    let mut pixel_stream = Vec::new();
    for mip_idx in (0..num_mips).rev() {
        for face_idx in 0..6 {
            pixel_stream.extend_from_slice(&face_chains[face_idx][mip_idx]);
        }
    }

    build_vtex_raw(
        size,
        size,
        1,
        VTEX_FLAG_CUBE_TEXTURE,
        num_mips as u8,
        refl,
        pixel_stream,
    )
}

fn build_vtex_raw(
    width: u16,
    height: u16,
    depth: u16,
    flags: u16,
    num_mips: u8,
    refl: [f32; 4],
    pixel_stream: Vec<u8>,
) -> Vec<u8> {
    // VTEX DATA block holds the 40-byte header; pixel mip stream lives in trailing_data after file_size.
    let mut data = Vec::with_capacity(40);
    data.extend_from_slice(&1u16.to_le_bytes()); // vtex version = 1
    data.extend_from_slice(&flags.to_le_bytes());
    for c in refl {
        data.extend_from_slice(&c.to_le_bytes());
    }
    data.extend_from_slice(&width.to_le_bytes());
    data.extend_from_slice(&height.to_le_bytes());
    data.extend_from_slice(&depth.to_le_bytes());
    data.push(VTEX_FMT_RGBA8888);
    data.push(num_mips);
    data.extend_from_slice(&0u32.to_le_bytes()); // picmip0_res
    data.extend_from_slice(&0i32.to_le_bytes()); // extra_data_offset
    data.extend_from_slice(&0i32.to_le_bytes()); // extra_data_count

    let res = ValveResource {
        resource_version: 1,
        blocks: vec![ResourceBlock {
            tag: *b"DATA",
            data,
        }],
        trailing_data: pixel_stream,
    };
    res.serialize()
}

fn generate_mip_chain_rgba8888(mut w: usize, mut h: usize, base: &[u8]) -> Vec<Vec<u8>> {
    let mut chain = vec![base.to_vec()];
    while w > 1 || h > 1 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let prev = chain.last().unwrap();
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0u32; 4];
                let mut cnt = 0u32;
                for dy in 0..2 {
                    let sy = (y * 2 + dy).min(h - 1);
                    for dx in 0..2 {
                        let sx = (x * 2 + dx).min(w - 1);
                        let idx = (sy * w + sx) * 4;
                        for c in 0..4 {
                            sum[c] += prev[idx + c] as u32;
                        }
                        cnt += 1;
                    }
                }
                let out_idx = (y * nw + x) * 4;
                for c in 0..4 {
                    next[out_idx + c] = (sum[c] / cnt) as u8;
                }
            }
        }
        chain.push(next);
        w = nw;
        h = nh;
    }
    chain
}

fn average_linear_reflectivity(rgba: &[u8]) -> [f32; 4] {
    let n = (rgba.len() / 4).max(1) as f64;
    let mut sum = [0.0f64; 4];
    for px in rgba.chunks_exact(4) {
        sum[0] += srgb_to_linear(px[0] as f64 / 255.0);
        sum[1] += srgb_to_linear(px[1] as f64 / 255.0);
        sum[2] += srgb_to_linear(px[2] as f64 / 255.0);
        sum[3] += px[3] as f64 / 255.0;
    }
    [
        (sum[0] / n) as f32,
        (sum[1] / n) as f32,
        (sum[2] / n) as f32,
        (sum[3] / n) as f32,
    ]
}

#[inline]
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb_u8(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}
