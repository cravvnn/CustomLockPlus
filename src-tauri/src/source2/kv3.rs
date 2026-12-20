//! Pure-Rust Source 2 BinaryKV3 (v4/v5) decompressor, surgical in-place patcher, and v5 serializer.
//!
//! Designed for lossless round-tripping of Deadlock `.vdata_c`, `.vmat_c`, `.vpcf_c`, and `.vsnd_c`
//! files: every untouched field, string, binary blob, and schema byte is preserved verbatim.

use std::io::Read;
use thiserror::Error;

use crate::source2::resource::align_up;

const MAGIC_V4: u32 = 0x4B56_3304;
const MAGIC_V5: u32 = 0x4B56_3305;
const TRAILER: u32 = 0xFFEE_DD00;

/// Standard KV3 generic format GUID `{7412167c-06e9-4698-aff2-e63eb59037e7}` in mixed-endian .NET/Valve layout.
pub const KV3_FORMAT_GENERIC: [u8; 16] = [
    0x7c, 0x16, 0x12, 0x74, 0xe9, 0x06, 0x98, 0x46, 0xaf, 0xf2, 0xe6, 0x3e, 0xb5, 0x90, 0x37, 0xe7,
];

#[derive(Debug, Error)]
pub enum Kv3Error {
    #[error("KV3 buffer too short")]
    TooShort,
    #[error("Unsupported KV3 magic {0:#010x}")]
    UnsupportedMagic(u32),
    #[error("Unsupported KV3 compression method {0}")]
    UnsupportedCompression(u32),
    #[error("Decompression error: {0}")]
    Decompress(String),
    #[error("Malformed KV3 structure: {0}")]
    Malformed(String),
}

// KV3BinaryNodeType constants (matching ValveResourceFormat 21.2)
const NT_NULL: u8 = 1;
const NT_BOOLEAN: u8 = 2;
const NT_INT64: u8 = 3;
const NT_UINT64: u8 = 4;
const NT_DOUBLE: u8 = 5;
const NT_STRING: u8 = 6;
const NT_BINARY_BLOB: u8 = 7;
const NT_ARRAY: u8 = 8;
const NT_OBJECT: u8 = 9;
const NT_ARRAY_TYPED: u8 = 10;
const NT_INT32: u8 = 11;
const NT_UINT32: u8 = 12;
const NT_BOOLEAN_TRUE: u8 = 13;
const NT_BOOLEAN_FALSE: u8 = 14;
const NT_INT64_ZERO: u8 = 15;
const NT_INT64_ONE: u8 = 16;
const NT_DOUBLE_ZERO: u8 = 17;
const NT_DOUBLE_ONE: u8 = 18;
const NT_FLOAT: u8 = 19;
const NT_INT16: u8 = 20;
const NT_UINT16: u8 = 21;
const NT_INT8: u8 = 22;
const NT_UINT8: u8 = 23;
const NT_ARRAY_TYPE_BYTE_LENGTH: u8 = 24;
const NT_ARRAY_TYPE_AUXILIARY_BUFFER: u8 = 25;
const NT_UINT32_ZERO: u8 = 26;
const NT_UINT32_ONE: u8 = 27;

#[derive(Debug, Clone)]
struct Kv3Header {
    version: u8,
    format_guid: [u8; 16],
    comp_method: u32,
    comp_dict: u16,
    comp_frame_size: u16,
    count_bytes1: u32,
    count_bytes4: u32,
    count_bytes8: u32,
    count_types: u32,
    count_objects_u16: u16,
    count_arrays_u16: u16,
    size_uncompressed_total: u32,
    size_compressed_total: u32,
    count_blocks: u32,
    size_binary_blobs_bytes: u32,
    count_bytes2: u32,
    size_block_compressed_sizes_bytes: u32,
    // v5 fields
    size_uncompressed_buf1: u32,
    size_compressed_buf1: u32,
    size_uncompressed_buf2: u32,
    size_compressed_buf2: u32,
    count_bytes1_buf2: u32,
    count_bytes2_buf2: u32,
    count_bytes4_buf2: u32,
    count_bytes8_buf2: u32,
    count_nodes_v5: u32,
    count_objects_buf2: u32,
    count_arrays_v5: u32,
    count_array_elements_v5: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneBuf {
    Main,
    Aux,
}

#[derive(Debug, Clone)]
pub enum Kv3Ref {
    Scalar {
        node_type: u8,
        type_offset: usize,
        buf: LaneBuf,
        data_offset: Option<usize>,
    },
    PackedArray {
        elem_type: u8,
        buf: LaneBuf,
        data_offset: usize,
        count: usize,
    },
    StringVal(String),
    ObjectStart,
    ArrayStart,
}

/// Decompressed BinaryKV3 document ready for surgical in-place patching and uncompressed re-serialization.
#[derive(Debug, Clone)]
pub struct Kv3Doc {
    header: Kv3Header,
    buf1: Vec<u8>,
    buf2: Vec<u8>,
    binary_blobs: Vec<Vec<u8>>,
    strings: Vec<String>,
    // Exact byte ranges inside buf1 / buf2 for lane traversal
    buf1_b1: (usize, usize),
    buf1_b2: (usize, usize),
    buf1_b4: (usize, usize),
    buf1_b8: (usize, usize),
    buf2_obj_lens: (usize, usize),
    buf2_b1: (usize, usize),
    buf2_b2: (usize, usize),
    buf2_b4: (usize, usize),
    buf2_b8: (usize, usize),
    types_range: (LaneBuf, usize, usize),
}

impl Kv3Doc {
    pub fn parse(raw: &[u8]) -> Result<Self, Kv3Error> {
        if raw.len() < 28 {
            return Err(Kv3Error::TooShort);
        }
        let magic = u32::from_le_bytes(raw[0..4].try_into().unwrap());
        let version = match magic {
            MAGIC_V4 => 4u8,
            MAGIC_V5 => 5u8,
            _ => return Err(Kv3Error::UnsupportedMagic(magic)),
        };

        let mut pos = 4usize;
        let mut format_guid = [0u8; 16];
        format_guid.copy_from_slice(&raw[pos..pos + 16]);
        pos += 16;

        let comp_method = read_u32(raw, &mut pos)?;
        let comp_dict = read_u16(raw, &mut pos)?;
        let comp_frame_size = read_u16(raw, &mut pos)?;
        let count_bytes1 = read_u32(raw, &mut pos)?;
        let count_bytes4 = read_u32(raw, &mut pos)?;
        let count_bytes8 = read_u32(raw, &mut pos)?;
        let count_types = read_u32(raw, &mut pos)?;
        let count_objects_u16 = read_u16(raw, &mut pos)?;
        let count_arrays_u16 = read_u16(raw, &mut pos)?;
        let size_uncompressed_total = read_u32(raw, &mut pos)?;
        let size_compressed_total = read_u32(raw, &mut pos)?;
        let count_blocks = read_u32(raw, &mut pos)?;
        let size_binary_blobs_bytes = read_u32(raw, &mut pos)?;
        let count_bytes2 = read_u32(raw, &mut pos)?;
        let size_block_compressed_sizes_bytes = read_u32(raw, &mut pos)?;

        let (
            size_uncompressed_buf1,
            size_compressed_buf1,
            size_uncompressed_buf2,
            size_compressed_buf2,
            count_bytes1_buf2,
            count_bytes2_buf2,
            count_bytes4_buf2,
            count_bytes8_buf2,
            count_nodes_v5,
            count_objects_buf2,
            count_arrays_v5,
            count_array_elements_v5,
        ) = if version >= 5 {
            (
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
                read_u32(raw, &mut pos)?,
            )
        } else {
            (
                size_uncompressed_total,
                size_compressed_total,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            )
        };

        let header = Kv3Header {
            version,
            format_guid,
            comp_method,
            comp_dict,
            comp_frame_size,
            count_bytes1,
            count_bytes4,
            count_bytes8,
            count_types,
            count_objects_u16,
            count_arrays_u16,
            size_uncompressed_total,
            size_compressed_total,
            count_blocks,
            size_binary_blobs_bytes,
            count_bytes2,
            size_block_compressed_sizes_bytes,
            size_uncompressed_buf1,
            size_compressed_buf1,
            size_uncompressed_buf2,
            size_compressed_buf2,
            count_bytes1_buf2,
            count_bytes2_buf2,
            count_bytes4_buf2,
            count_bytes8_buf2,
            count_nodes_v5,
            count_objects_buf2,
            count_arrays_v5,
            count_array_elements_v5,
        };

        // Decompress buffer 1
        let decomp_buf1_size = if version < 5 && comp_method == 2 {
            size_uncompressed_buf1 as usize + size_binary_blobs_bytes as usize
        } else {
            size_uncompressed_buf1 as usize
        };
        let buf1_full = read_compressed(
            raw,
            &mut pos,
            comp_method,
            size_compressed_buf1 as usize,
            decomp_buf1_size,
        )?;
        let buf1 = buf1_full[..size_uncompressed_buf1 as usize].to_vec();

        // Parse buf1 lane layout
        let mut off1 = 0usize;
        let mut buf1_b1 = (0, 0);
        if count_bytes1 > 0 {
            let end = off1 + count_bytes1 as usize;
            buf1_b1 = (off1, end);
            off1 = end;
        }
        let mut buf1_b2 = (0, 0);
        if count_bytes2 > 0 {
            off1 = align_up(off1, 2);
            let end = off1 + count_bytes2 as usize * 2;
            buf1_b2 = (off1, end);
            off1 = end;
        }
        let mut buf1_b4 = (0, 0);
        if count_bytes4 > 0 {
            off1 = align_up(off1, 4);
            let end = off1 + count_bytes4 as usize * 4;
            buf1_b4 = (off1, end);
            off1 = end;
        }
        let mut buf1_b8 = (0, 0);
        if count_bytes8 > 0 {
            off1 = align_up(off1, 8);
            let end = off1 + count_bytes8 as usize * 8;
            buf1_b8 = (off1, end);
            off1 = end;
        } else if version < 5 {
            off1 = align_up(off1, 8);
        }

        if buf1_b4.1 - buf1_b4.0 < 4 {
            return Err(Kv3Error::Malformed("missing string count in buf1".into()));
        }
        let string_count =
            i32::from_le_bytes(buf1[buf1_b4.0..buf1_b4.0 + 4].try_into().unwrap()) as usize;
        buf1_b4.0 += 4;

        let mut strings = Vec::with_capacity(string_count);
        let mut buf2 = Vec::new();
        let mut buf2_obj_lens = (0, 0);
        let mut buf2_b1 = (0, 0);
        let mut buf2_b2 = (0, 0);
        let mut buf2_b4 = (0, 0);
        let mut buf2_b8 = (0, 0);
        let types_range;
        let blob_sizes_slice: Vec<u8>;

        if version >= 5 {
            // Strings live at the start of buf1.Bytes1
            let mut sp = buf1_b1.0;
            for _ in 0..string_count {
                let nul = buf1[sp..buf1_b1.1]
                    .iter()
                    .position(|&b| b == 0)
                    .ok_or_else(|| Kv3Error::Malformed("unterminated string in buf1".into()))?;
                strings.push(String::from_utf8_lossy(&buf1[sp..sp + nul]).into_owned());
                sp += nul + 1;
            }
            buf1_b1.0 = sp;

            // Decompress buffer 2
            buf2 = read_compressed(
                raw,
                &mut pos,
                comp_method,
                size_compressed_buf2 as usize,
                size_uncompressed_buf2 as usize,
            )?;

            let mut off2 = count_objects_buf2 as usize * 4;
            buf2_obj_lens = (0, off2);

            if count_bytes1_buf2 > 0 {
                let end = off2 + count_bytes1_buf2 as usize;
                buf2_b1 = (off2, end);
                off2 = end;
            }
            if count_bytes2_buf2 > 0 {
                off2 = align_up(off2, 2);
                let end = off2 + count_bytes2_buf2 as usize * 2;
                buf2_b2 = (off2, end);
                off2 = end;
            }
            if count_bytes4_buf2 > 0 {
                off2 = align_up(off2, 4);
                let end = off2 + count_bytes4_buf2 as usize * 4;
                buf2_b4 = (off2, end);
                off2 = end;
            }
            if count_bytes8_buf2 > 0 {
                off2 = align_up(off2, 8);
                let end = off2 + count_bytes8_buf2 as usize * 8;
                buf2_b8 = (off2, end);
                off2 = end;
            }

            let t_end = off2 + count_types as usize;
            if t_end > buf2.len() {
                return Err(Kv3Error::Malformed("types exceed buf2".into()));
            }
            types_range = (LaneBuf::Main, off2, t_end);
            off2 = t_end;
            blob_sizes_slice = buf2[off2..].to_vec();
        } else {
            // v4: strings live after lanes in buf1
            let strings_start = off1;
            for _ in 0..string_count {
                let nul = buf1[off1..]
                    .iter()
                    .position(|&b| b == 0)
                    .ok_or_else(|| Kv3Error::Malformed("unterminated string in v4".into()))?;
                strings.push(String::from_utf8_lossy(&buf1[off1..off1 + nul]).into_owned());
                off1 += nul + 1;
            }
            let types_len = count_types as usize - (off1 - strings_start);
            let t_end = off1 + types_len;
            if t_end > buf1.len() {
                return Err(Kv3Error::Malformed("types exceed buf1".into()));
            }
            types_range = (LaneBuf::Aux, off1, t_end);
            off1 = t_end;
            blob_sizes_slice = buf1[off1..].to_vec();
        }

        // Read binary blobs if present
        let mut binary_blobs = Vec::with_capacity(count_blocks as usize);
        if count_blocks > 0 {
            let mut bsp = 0usize;
            let mut blob_lens = Vec::with_capacity(count_blocks as usize);
            for _ in 0..count_blocks {
                let blen = u32::from_le_bytes(
                    blob_sizes_slice[bsp..bsp + 4]
                        .try_into()
                        .map_err(|_| Kv3Error::Malformed("blob lengths truncated".into()))?,
                ) as usize;
                bsp += 4;
                blob_lens.push(blen);
            }
            let tr = u32::from_le_bytes(
                blob_sizes_slice[bsp..bsp + 4]
                    .try_into()
                    .map_err(|_| Kv3Error::Malformed("blob trailer truncated".into()))?,
            );
            bsp += 4;
            if tr != TRAILER {
                return Err(Kv3Error::Malformed(format!("bad blob trailer {tr:#x}")));
            }

            match comp_method {
                0 => {
                    for blen in blob_lens {
                        if pos + blen > raw.len() {
                            return Err(Kv3Error::TooShort);
                        }
                        binary_blobs.push(raw[pos..pos + blen].to_vec());
                        pos += blen;
                    }
                }
                1 => {
                    // LZ4 chained frames per blob (frame size 16384)
                    let mut dict_window: Vec<u8> = Vec::new();
                    for blen in blob_lens {
                        let mut blob = Vec::with_capacity(blen);
                        while blob.len() < blen {
                            let csz = u16::from_le_bytes(
                                blob_sizes_slice[bsp..bsp + 2]
                                    .try_into()
                                    .map_err(|_| Kv3Error::Malformed("lz4 blob csize".into()))?,
                            ) as usize;
                            bsp += 2;
                            if pos + csz > raw.len() {
                                return Err(Kv3Error::TooShort);
                            }
                            let frame_in = &raw[pos..pos + csz];
                            pos += csz;
                            let expect = (blen - blob.len()).min(comp_frame_size as usize);
                            let dec = lz4_flex::block::decompress_with_dict(
                                frame_in,
                                expect,
                                &dict_window,
                            )
                            .map_err(|e| Kv3Error::Decompress(format!("lz4 blob: {e}")))?;
                            blob.extend_from_slice(&dec);
                            dict_window.extend_from_slice(&dec);
                            if dict_window.len() > 65536 {
                                let drop_n = dict_window.len() - 65536;
                                dict_window.drain(0..drop_n);
                            }
                        }
                        binary_blobs.push(blob);
                    }
                }
                2 => {
                    if version >= 5 {
                        let comp_blobs_len = (size_compressed_total as usize)
                            .saturating_sub(size_compressed_buf1 as usize + size_compressed_buf2 as usize);
                        if pos + comp_blobs_len > raw.len() {
                            return Err(Kv3Error::TooShort);
                        }
                        let mut dec_stream = zstd::stream::read::Decoder::new(&raw[pos..pos + comp_blobs_len])
                            .map_err(|e| Kv3Error::Decompress(e.to_string()))?;
                        for blen in blob_lens {
                            let mut blob = vec![0u8; blen];
                            dec_stream
                                .read_exact(&mut blob)
                                .map_err(|e| Kv3Error::Decompress(e.to_string()))?;
                            binary_blobs.push(blob);
                        }
                    } else {
                        let mut bo = size_uncompressed_buf1 as usize;
                        for blen in blob_lens {
                            binary_blobs.push(buf1_full[bo..bo + blen].to_vec());
                            bo += blen;
                        }
                    }
                }
                other => return Err(Kv3Error::UnsupportedCompression(other)),
            }
        }

        Ok(Self {
            header,
            buf1,
            buf2,
            binary_blobs,
            strings,
            buf1_b1,
            buf1_b2,
            buf1_b4,
            buf1_b8,
            buf2_obj_lens,
            buf2_b1,
            buf2_b2,
            buf2_b4,
            buf2_b8,
            types_range,
        })
    }

    /// Walk the KV3 tree and call `visitor(path, node_ref)` for every field/value.
    /// Collects patch actions or inspects values cleanly without borrowing conflicts.
    pub fn walk<F>(&self, mut visitor: F) -> Result<(), Kv3Error>
    where
        F: FnMut(&[&str], &Kv3Ref),
    {
        let mut cur = WalkerCursor {
            doc: self,
            types_pos: self.types_range.1,
            types_end: self.types_range.2,
            types_buf: self.types_range.0,
            obj_len_pos: self.buf2_obj_lens.0,
            main_b1: if self.header.version >= 5 { self.buf2_b1.0 } else { self.buf1_b1.0 },
            main_b2: if self.header.version >= 5 { self.buf2_b2.0 } else { self.buf1_b2.0 },
            main_b4: if self.header.version >= 5 { self.buf2_b4.0 } else { self.buf1_b4.0 },
            main_b8: if self.header.version >= 5 { self.buf2_b8.0 } else { self.buf1_b8.0 },
            aux_b1: self.buf1_b1.0,
            aux_b2: self.buf1_b2.0,
            aux_b4: self.buf1_b4.0,
            aux_b8: self.buf1_b8.0,
        };

        let (rt, t_off) = cur.read_type()?;
        let mut path: Vec<&str> = Vec::new();
        cur.walk_value(rt, t_off, LaneBuf::Main, &mut path, &mut visitor)?;
        Ok(())
    }

    /// Patch a scalar node in-place to zero (handles FLOAT, DOUBLE, INT32, UINT32, INT64, and *_ONE opcodes!).
    pub fn zero_scalar(&mut self, r: &Kv3Ref) -> bool {
        if let Kv3Ref::Scalar {
            node_type,
            type_offset,
            buf,
            data_offset,
        } = *r
        {
            match node_type {
                NT_DOUBLE_ONE => {
                    let tb = self.types_buf_mut();
                    tb[type_offset] = (tb[type_offset] & 0xC0) | NT_DOUBLE_ZERO;
                    return true;
                }
                NT_INT64_ONE => {
                    let tb = self.types_buf_mut();
                    tb[type_offset] = (tb[type_offset] & 0xC0) | NT_INT64_ZERO;
                    return true;
                }
                NT_UINT32_ONE => {
                    let tb = self.types_buf_mut();
                    tb[type_offset] = (tb[type_offset] & 0xC0) | NT_UINT32_ZERO;
                    return true;
                }
                NT_DOUBLE_ZERO | NT_INT64_ZERO | NT_UINT32_ZERO => return true,
                NT_FLOAT => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off..off + 4].copy_from_slice(&0.0f32.to_le_bytes());
                        return true;
                    }
                }
                NT_DOUBLE => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off..off + 8].copy_from_slice(&0.0f64.to_le_bytes());
                        return true;
                    }
                }
                NT_INT32 | NT_UINT32 => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off..off + 4].copy_from_slice(&0u32.to_le_bytes());
                        return true;
                    }
                }
                NT_INT64 | NT_UINT64 => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off..off + 8].copy_from_slice(&0u64.to_le_bytes());
                        return true;
                    }
                }
                NT_INT16 | NT_UINT16 => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off..off + 2].copy_from_slice(&0u16.to_le_bytes());
                        return true;
                    }
                }
                NT_INT8 | NT_UINT8 => {
                    if let Some(off) = data_offset {
                        self.lane_buf_mut(buf)[off] = 0;
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Patch a scalar float/double/int to an explicit f64 value.
    pub fn set_scalar_f64(&mut self, r: &Kv3Ref, val: f64) -> bool {
        if val == 0.0 {
            return self.zero_scalar(r);
        }
        if let Kv3Ref::Scalar {
            node_type,
            buf,
            data_offset: Some(off),
            ..
        } = *r
        {
            match node_type {
                NT_FLOAT => {
                    self.lane_buf_mut(buf)[off..off + 4]
                        .copy_from_slice(&(val as f32).to_le_bytes());
                    return true;
                }
                NT_DOUBLE => {
                    self.lane_buf_mut(buf)[off..off + 8].copy_from_slice(&val.to_le_bytes());
                    return true;
                }
                NT_INT32 => {
                    self.lane_buf_mut(buf)[off..off + 4]
                        .copy_from_slice(&(val.round() as i32).to_le_bytes());
                    return true;
                }
                NT_UINT32 => {
                    self.lane_buf_mut(buf)[off..off + 4]
                        .copy_from_slice(&(val.round().max(0.0) as u32).to_le_bytes());
                    return true;
                }
                NT_INT64 => {
                    self.lane_buf_mut(buf)[off..off + 8]
                        .copy_from_slice(&(val.round() as i64).to_le_bytes());
                    return true;
                }
                NT_UINT8 => {
                    self.lane_buf_mut(buf)[off] = val.round().clamp(0.0, 255.0) as u8;
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Patch a packed numeric array (e.g., color `[R, G, B, A]` or recoil `[min, max]`) in-place!
    pub fn set_packed_array_f64(&mut self, r: &Kv3Ref, values: &[f64]) -> bool {
        if let Kv3Ref::PackedArray {
            elem_type,
            buf,
            data_offset,
            count,
        } = *r
        {
            let n = count.min(values.len());
            let target = self.lane_buf_mut(buf);
            for i in 0..n {
                let v = values[i];
                match elem_type {
                    NT_UINT8 => target[data_offset + i] = v.round().clamp(0.0, 255.0) as u8,
                    NT_INT8 => target[data_offset + i] = (v.round().clamp(-128.0, 127.0) as i8) as u8,
                    NT_INT16 => {
                        let off = data_offset + i * 2;
                        target[off..off + 2].copy_from_slice(&(v.round() as i16).to_le_bytes());
                    }
                    NT_UINT16 => {
                        let off = data_offset + i * 2;
                        target[off..off + 2].copy_from_slice(&(v.round().max(0.0) as u16).to_le_bytes());
                    }
                    NT_INT32 => {
                        let off = data_offset + i * 4;
                        target[off..off + 4].copy_from_slice(&(v.round() as i32).to_le_bytes());
                    }
                    NT_UINT32 => {
                        let off = data_offset + i * 4;
                        target[off..off + 4].copy_from_slice(&(v.round().max(0.0) as u32).to_le_bytes());
                    }
                    NT_FLOAT => {
                        let off = data_offset + i * 4;
                        target[off..off + 4].copy_from_slice(&(v as f32).to_le_bytes());
                    }
                    NT_INT64 => {
                        let off = data_offset + i * 8;
                        target[off..off + 8].copy_from_slice(&(v.round() as i64).to_le_bytes());
                    }
                    NT_UINT64 => {
                        let off = data_offset + i * 8;
                        target[off..off + 8].copy_from_slice(&(v.round().max(0.0) as u64).to_le_bytes());
                    }
                    NT_DOUBLE => {
                        let off = data_offset + i * 8;
                        target[off..off + 8].copy_from_slice(&v.to_le_bytes());
                    }
                    _ => return false,
                }
            }
            return true;
        }
        false
    }

    /// Re-serialize the patched document as an uncompressed KV3 v4/v5 binary block.
    pub fn serialize_uncompressed(&self) -> Vec<u8> {
        let mut h = self.header.clone();
        h.comp_method = 0;
        h.comp_dict = 0;
        h.comp_frame_size = 0;

        // If the original file was LZ4-compressed with binary blobs, trim the LZ4 compressed-frame-size
        // table off the end of buf2 (or buf1 in v4) because uncompressed mode does not store it.
        let mut b1 = self.buf1.clone();
        let mut b2 = self.buf2.clone();
        if h.size_block_compressed_sizes_bytes > 0 {
            let trim = h.size_block_compressed_sizes_bytes as usize;
            if h.version >= 5 && b2.len() >= trim {
                b2.truncate(b2.len() - trim);
            } else if h.version < 5 && b1.len() >= trim {
                b1.truncate(b1.len() - trim);
            }
            h.size_block_compressed_sizes_bytes = 0;
        }

        h.size_uncompressed_buf1 = b1.len() as u32;
        h.size_compressed_buf1 = b1.len() as u32;
        h.size_uncompressed_buf2 = b2.len() as u32;
        h.size_compressed_buf2 = b2.len() as u32;
        h.size_uncompressed_total = h.size_uncompressed_buf1 + h.size_uncompressed_buf2;
        h.size_compressed_total = h.size_uncompressed_total + h.size_binary_blobs_bytes;

        let mut out = Vec::with_capacity(128 + b1.len() + b2.len() + h.size_binary_blobs_bytes as usize);
        let magic = if h.version >= 5 { MAGIC_V5 } else { MAGIC_V4 };
        out.extend_from_slice(&magic.to_le_bytes());
        out.extend_from_slice(&h.format_guid);
        out.extend_from_slice(&h.comp_method.to_le_bytes());
        out.extend_from_slice(&h.comp_dict.to_le_bytes());
        out.extend_from_slice(&h.comp_frame_size.to_le_bytes());
        out.extend_from_slice(&h.count_bytes1.to_le_bytes());
        out.extend_from_slice(&h.count_bytes4.to_le_bytes());
        out.extend_from_slice(&h.count_bytes8.to_le_bytes());
        out.extend_from_slice(&h.count_types.to_le_bytes());
        out.extend_from_slice(&h.count_objects_u16.to_le_bytes());
        out.extend_from_slice(&h.count_arrays_u16.to_le_bytes());
        out.extend_from_slice(&h.size_uncompressed_total.to_le_bytes());
        out.extend_from_slice(&h.size_compressed_total.to_le_bytes());
        out.extend_from_slice(&h.count_blocks.to_le_bytes());
        out.extend_from_slice(&h.size_binary_blobs_bytes.to_le_bytes());
        out.extend_from_slice(&h.count_bytes2.to_le_bytes());
        out.extend_from_slice(&h.size_block_compressed_sizes_bytes.to_le_bytes());

        if h.version >= 5 {
            out.extend_from_slice(&h.size_uncompressed_buf1.to_le_bytes());
            out.extend_from_slice(&h.size_compressed_buf1.to_le_bytes());
            out.extend_from_slice(&h.size_uncompressed_buf2.to_le_bytes());
            out.extend_from_slice(&h.size_compressed_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_bytes1_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_bytes2_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_bytes4_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_bytes8_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_nodes_v5.to_le_bytes());
            out.extend_from_slice(&h.count_objects_buf2.to_le_bytes());
            out.extend_from_slice(&h.count_arrays_v5.to_le_bytes());
            out.extend_from_slice(&h.count_array_elements_v5.to_le_bytes());
        }

        out.extend_from_slice(&b1);
        if h.version >= 5 {
            out.extend_from_slice(&b2);
        }
        if h.count_blocks > 0 {
            for blob in &self.binary_blobs {
                out.extend_from_slice(blob);
            }
            out.extend_from_slice(&TRAILER.to_le_bytes());
        }
        out
    }

    fn lane_buf_mut(&mut self, buf: LaneBuf) -> &mut [u8] {
        if self.header.version >= 5 && buf == LaneBuf::Main {
            &mut self.buf2
        } else {
            &mut self.buf1
        }
    }

    fn types_buf_mut(&mut self) -> &mut [u8] {
        if self.types_range.0 == LaneBuf::Main {
            &mut self.buf2
        } else {
            &mut self.buf1
        }
    }
}

struct WalkerCursor<'a> {
    doc: &'a Kv3Doc,
    types_pos: usize,
    types_end: usize,
    types_buf: LaneBuf,
    obj_len_pos: usize,
    main_b1: usize,
    main_b2: usize,
    main_b4: usize,
    main_b8: usize,
    aux_b1: usize,
    aux_b2: usize,
    aux_b4: usize,
    aux_b8: usize,
}

impl<'a> WalkerCursor<'a> {
    fn types_slice(&self) -> &'a [u8] {
        if self.types_buf == LaneBuf::Main {
            &self.doc.buf2
        } else {
            &self.doc.buf1
        }
    }

    fn lane_slice(&self, buf: LaneBuf) -> &'a [u8] {
        if self.doc.header.version >= 5 && buf == LaneBuf::Main {
            &self.doc.buf2
        } else {
            &self.doc.buf1
        }
    }

    fn read_type(&mut self) -> Result<(u8, usize), Kv3Error> {
        if self.types_pos >= self.types_end {
            return Err(Kv3Error::Malformed("unexpected EOF in types".into()));
        }
        let t_off = self.types_pos;
        let b = self.types_slice()[self.types_pos];
        self.types_pos += 1;
        if (b & 0x80) != 0 {
            if self.types_pos >= self.types_end {
                return Err(Kv3Error::Malformed("truncated kv3 flag".into()));
            }
            self.types_pos += 1;
        }
        if (b & 0x40) != 0 {
            if self.types_pos >= self.types_end {
                return Err(Kv3Error::Malformed("truncated kv3 extra flag".into()));
            }
            self.types_pos += 1;
        }
        Ok((b & 0x3F, t_off))
    }

    fn take_lane(&mut self, buf: LaneBuf, elem_size: usize, count: usize) -> Result<usize, Kv3Error> {
        let total = elem_size * count;
        let slice_len = self.lane_slice(buf).len();
        let pos_ref = match (buf, elem_size) {
            (LaneBuf::Main, 1) => &mut self.main_b1,
            (LaneBuf::Main, 2) => &mut self.main_b2,
            (LaneBuf::Main, 4) => &mut self.main_b4,
            (LaneBuf::Main, 8) => &mut self.main_b8,
            (LaneBuf::Aux, 1) => &mut self.aux_b1,
            (LaneBuf::Aux, 2) => &mut self.aux_b2,
            (LaneBuf::Aux, 4) => &mut self.aux_b4,
            (LaneBuf::Aux, 8) => &mut self.aux_b8,
            _ => return Err(Kv3Error::Malformed("invalid lane size".into())),
        };
        let start = *pos_ref;
        if start + total > slice_len {
            return Err(Kv3Error::Malformed(format!(
                "lane overrun ({buf:?}, size={elem_size}, count={count})"
            )));
        }
        *pos_ref += total;
        Ok(start)
    }

    fn read_main_i32(&mut self) -> Result<i32, Kv3Error> {
        let off = self.take_lane(LaneBuf::Main, 4, 1)?;
        let s = self.lane_slice(LaneBuf::Main);
        Ok(i32::from_le_bytes(s[off..off + 4].try_into().unwrap()))
    }

    fn read_main_u8(&mut self) -> Result<u8, Kv3Error> {
        let off = self.take_lane(LaneBuf::Main, 1, 1)?;
        Ok(self.lane_slice(LaneBuf::Main)[off])
    }

    fn read_obj_len(&mut self) -> Result<usize, Kv3Error> {
        if self.doc.header.version >= 5 {
            if self.obj_len_pos + 4 > self.doc.buf2.len() {
                return Err(Kv3Error::Malformed("obj_len overrun".into()));
            }
            let v = i32::from_le_bytes(
                self.doc.buf2[self.obj_len_pos..self.obj_len_pos + 4]
                    .try_into()
                    .unwrap(),
            );
            self.obj_len_pos += 4;
            Ok(v.max(0) as usize)
        } else {
            Ok(self.read_main_i32()?.max(0) as usize)
        }
    }

    fn get_string(&self, id: i32) -> &'a str {
        if id >= 0 && (id as usize) < self.doc.strings.len() {
            &self.doc.strings[id as usize]
        } else {
            ""
        }
    }

    fn walk_value<F>(
        &mut self,
        nt: u8,
        t_off: usize,
        lane: LaneBuf,
        path: &mut Vec<&'a str>,
        visitor: &mut F,
    ) -> Result<(), Kv3Error>
    where
        F: FnMut(&[&str], &Kv3Ref),
    {
        match nt {
            NT_NULL
            | NT_BOOLEAN_TRUE
            | NT_BOOLEAN_FALSE
            | NT_INT64_ZERO
            | NT_INT64_ONE
            | NT_DOUBLE_ZERO
            | NT_DOUBLE_ONE
            | NT_UINT32_ZERO
            | NT_UINT32_ONE => {
                let r = Kv3Ref::Scalar {
                    node_type: nt,
                    type_offset: t_off,
                    buf: lane,
                    data_offset: None,
                };
                visitor(path, &r);
            }
            NT_BOOLEAN | NT_INT8 | NT_UINT8 => {
                let off = self.take_lane(lane, 1, 1)?;
                let r = Kv3Ref::Scalar {
                    node_type: nt,
                    type_offset: t_off,
                    buf: lane,
                    data_offset: Some(off),
                };
                visitor(path, &r);
            }
            NT_INT16 | NT_UINT16 => {
                let off = self.take_lane(lane, 2, 1)?;
                let r = Kv3Ref::Scalar {
                    node_type: nt,
                    type_offset: t_off,
                    buf: lane,
                    data_offset: Some(off),
                };
                visitor(path, &r);
            }
            NT_INT32 | NT_UINT32 | NT_FLOAT => {
                let off = self.take_lane(lane, 4, 1)?;
                let r = Kv3Ref::Scalar {
                    node_type: nt,
                    type_offset: t_off,
                    buf: lane,
                    data_offset: Some(off),
                };
                visitor(path, &r);
            }
            NT_INT64 | NT_UINT64 | NT_DOUBLE => {
                let off = self.take_lane(lane, 8, 1)?;
                let r = Kv3Ref::Scalar {
                    node_type: nt,
                    type_offset: t_off,
                    buf: lane,
                    data_offset: Some(off),
                };
                visitor(path, &r);
            }
            NT_STRING => {
                let sid = self.read_main_i32()?;
                let s = self.get_string(sid).to_string();
                visitor(path, &Kv3Ref::StringVal(s));
            }
            NT_BINARY_BLOB => {
                // Binary blobs live in external blob array in v2+
            }
            NT_ARRAY => {
                let len = self.read_main_i32()?.max(0) as usize;
                visitor(path, &Kv3Ref::ArrayStart);
                for _ in 0..len {
                    let (et, e_off) = self.read_type()?;
                    self.walk_value(et, e_off, LaneBuf::Main, path, visitor)?;
                }
            }
            NT_ARRAY_TYPED | NT_ARRAY_TYPE_BYTE_LENGTH | NT_ARRAY_TYPE_AUXILIARY_BUFFER => {
                let len = if nt == NT_ARRAY_TYPED {
                    self.read_main_i32()?.max(0) as usize
                } else {
                    self.read_main_u8()? as usize
                };
                let (sub_type, sub_t_off) = self.read_type()?;
                let elem_lane = if nt == NT_ARRAY_TYPE_AUXILIARY_BUFFER {
                    LaneBuf::Aux
                } else {
                    LaneBuf::Main
                };
                if let Some(elem_sz) = packed_elem_size(sub_type) {
                    let off = self.take_lane(elem_lane, elem_sz, len)?;
                    let r = Kv3Ref::PackedArray {
                        elem_type: sub_type,
                        buf: elem_lane,
                        data_offset: off,
                        count: len,
                    };
                    visitor(path, &r);
                } else {
                    visitor(path, &Kv3Ref::ArrayStart);
                    for _ in 0..len {
                        self.walk_value(sub_type, sub_t_off, elem_lane, path, visitor)?;
                    }
                }
            }
            NT_OBJECT => {
                let len = self.read_obj_len()?;
                visitor(path, &Kv3Ref::ObjectStart);
                for _ in 0..len {
                    let (ft, f_off) = self.read_type()?;
                    let name_id = self.read_main_i32()?;
                    let name = self.get_string(name_id);
                    path.push(name);
                    self.walk_value(ft, f_off, LaneBuf::Main, path, visitor)?;
                    path.pop();
                }
            }
            other => {
                return Err(Kv3Error::Malformed(format!("unknown KV3 node type {other}")));
            }
        }
        Ok(())
    }
}

fn packed_elem_size(nt: u8) -> Option<usize> {
    match nt {
        NT_BOOLEAN | NT_INT8 | NT_UINT8 => Some(1),
        NT_INT16 | NT_UINT16 => Some(2),
        NT_INT32 | NT_UINT32 | NT_FLOAT => Some(4),
        NT_INT64 | NT_UINT64 | NT_DOUBLE => Some(8),
        _ => None,
    }
}

fn read_u32(raw: &[u8], pos: &mut usize) -> Result<u32, Kv3Error> {
    if *pos + 4 > raw.len() {
        return Err(Kv3Error::TooShort);
    }
    let v = u32::from_le_bytes(raw[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    Ok(v)
}

fn read_u16(raw: &[u8], pos: &mut usize) -> Result<u16, Kv3Error> {
    if *pos + 2 > raw.len() {
        return Err(Kv3Error::TooShort);
    }
    let v = u16::from_le_bytes(raw[*pos..*pos + 2].try_into().unwrap());
    *pos += 2;
    Ok(v)
}

fn read_compressed(
    raw: &[u8],
    pos: &mut usize,
    comp_method: u32,
    comp_size: usize,
    uncomp_size: usize,
) -> Result<Vec<u8>, Kv3Error> {
    if *pos + comp_size > raw.len() {
        return Err(Kv3Error::TooShort);
    }
    let slice = &raw[*pos..*pos + comp_size];
    *pos += comp_size;

    match comp_method {
        0 => Ok(slice.to_vec()),
        1 => lz4_flex::block::decompress(slice, uncomp_size)
            .map_err(|e| Kv3Error::Decompress(format!("lz4: {e}"))),
        2 => {
            if slice.is_empty() && uncomp_size == 0 {
                return Ok(Vec::new());
            }
            let out = zstd::bulk::decompress(slice, uncomp_size)
                .map_err(|e| Kv3Error::Decompress(format!("zstd: {e}")))?;
            if out.len() != uncomp_size {
                return Err(Kv3Error::Decompress(format!(
                    "zstd length mismatch: expected {uncomp_size}, got {}",
                    out.len()
                )));
            }
            Ok(out)
        }
        other => Err(Kv3Error::UnsupportedCompression(other)),
    }
}

/// Build an uncompressed BinaryKV3 v5 `CTRL` block for a Source 2 Sound v5 (`.vsnd_c`) file:
/// ```kv3
/// {
///     _class = "CVoiceContainerDefault"
///     m_vSound = {
///         m_nRate = <rate>
///         m_nFormat = "<format>"
///         m_nChannels = <channels>
///         m_nLoopStart = -1
///         m_nSampleCount = <sample_count>
///         m_flDuration = <duration>
///         m_Sentences = []
///         m_nStreamingSize = <streaming_size>
///         m_nSeekTable = []
///         m_nLoopEnd = 0
///         m_encodedHeader = #[]
///     }
/// }
/// ```
pub fn build_sound_ctrl_kv3_v5(
    rate: u32,
    format: &str,
    channels: u32,
    sample_count: u32,
    duration: f32,
    streaming_size: u32,
) -> Vec<u8> {
    let strings: Vec<&str> = vec![
        "_class",
        "CVoiceContainerDefault",
        "m_vSound",
        "m_nRate",
        "m_nFormat",
        format,
        "m_nChannels",
        "m_nLoopStart",
        "m_nSampleCount",
        "m_flDuration",
        "m_Sentences",
        "m_nStreamingSize",
        "m_nSeekTable",
        "m_nLoopEnd",
        "m_encodedHeader",
    ];

    // Buffer 1: strings in Bytes1 + string_count in Bytes4
    let mut b1_bytes1 = Vec::new();
    for s in &strings {
        b1_bytes1.extend_from_slice(s.as_bytes());
        b1_bytes1.push(0);
    }
    let count_bytes1 = b1_bytes1.len() as u32;

    let mut buf1 = Vec::new();
    buf1.extend_from_slice(&b1_bytes1);
    while buf1.len() % 4 != 0 {
        buf1.push(0);
    }
    buf1.extend_from_slice(&(strings.len() as i32).to_le_bytes());
    let count_bytes4 = 1u32;

    // Buffer 2:
    // Object lengths: root (2 members), m_vSound (11 members)
    let obj_lens: [i32; 2] = [2, 11];
    let mut b2_bytes4: Vec<u8> = Vec::new();
    let push_i32 = |buf: &mut Vec<u8>, v: i32| buf.extend_from_slice(&v.to_le_bytes());
    let push_u32 = |buf: &mut Vec<u8>, v: u32| buf.extend_from_slice(&v.to_le_bytes());
    let push_f32 = |buf: &mut Vec<u8>, v: f32| buf.extend_from_slice(&v.to_le_bytes());

    let mut types: Vec<u8> = Vec::new();
    // Root object
    types.push(NT_OBJECT);
    // 1. _class = "CVoiceContainerDefault"
    types.push(NT_STRING);
    push_i32(&mut b2_bytes4, 0); // key "_class"
    push_i32(&mut b2_bytes4, 1); // val "CVoiceContainerDefault"
    // 2. m_vSound = { ... }
    types.push(NT_OBJECT);
    push_i32(&mut b2_bytes4, 2); // key "m_vSound"
    //   2.1 m_nRate = rate (INT32)
    types.push(NT_INT32);
    push_i32(&mut b2_bytes4, 3);
    push_i32(&mut b2_bytes4, rate as i32);
    //   2.2 m_nFormat = format (STRING)
    types.push(NT_STRING);
    push_i32(&mut b2_bytes4, 4);
    push_i32(&mut b2_bytes4, 5);
    //   2.3 m_nChannels = channels (INT32)
    types.push(NT_INT32);
    push_i32(&mut b2_bytes4, 6);
    push_i32(&mut b2_bytes4, channels as i32);
    //   2.4 m_nLoopStart = -1 (INT32)
    types.push(NT_INT32);
    push_i32(&mut b2_bytes4, 7);
    push_i32(&mut b2_bytes4, -1);
    //   2.5 m_nSampleCount = sample_count (UINT32)
    types.push(NT_UINT32);
    push_i32(&mut b2_bytes4, 8);
    push_u32(&mut b2_bytes4, sample_count);
    //   2.6 m_flDuration = duration (FLOAT)
    types.push(NT_FLOAT);
    push_i32(&mut b2_bytes4, 9);
    push_f32(&mut b2_bytes4, duration);
    //   2.7 m_Sentences = [] (ARRAY len 0)
    types.push(NT_ARRAY);
    push_i32(&mut b2_bytes4, 10);
    push_i32(&mut b2_bytes4, 0);
    //   2.8 m_nStreamingSize = streaming_size (INT32)
    types.push(NT_INT32);
    push_i32(&mut b2_bytes4, 11);
    push_i32(&mut b2_bytes4, streaming_size as i32);
    //   2.9 m_nSeekTable = [] (ARRAY len 0)
    types.push(NT_ARRAY);
    push_i32(&mut b2_bytes4, 12);
    push_i32(&mut b2_bytes4, 0);
    //   2.10 m_nLoopEnd = 0 (INT32)
    types.push(NT_INT32);
    push_i32(&mut b2_bytes4, 13);
    push_i32(&mut b2_bytes4, 0);
    //   2.11 m_encodedHeader = #[] (BINARY_BLOB len 0)
    types.push(NT_BINARY_BLOB);
    push_i32(&mut b2_bytes4, 14);

    let count_bytes4_buf2 = (b2_bytes4.len() / 4) as u32;
    let count_types = types.len() as u32;

    let mut buf2 = Vec::new();
    for ol in obj_lens {
        buf2.extend_from_slice(&ol.to_le_bytes());
    }
    buf2.extend_from_slice(&b2_bytes4);
    buf2.extend_from_slice(&types);
    // 1 binary blob of length 0 + trailer
    buf2.extend_from_slice(&0u32.to_le_bytes());
    buf2.extend_from_slice(&TRAILER.to_le_bytes());

    let size_buf1 = buf1.len() as u32;
    let size_buf2 = buf2.len() as u32;
    let size_total = size_buf1 + size_buf2;

    let mut out = Vec::with_capacity(116 + size_total as usize + 4);
    out.extend_from_slice(&MAGIC_V5.to_le_bytes());
    out.extend_from_slice(&KV3_FORMAT_GENERIC);
    out.extend_from_slice(&0u32.to_le_bytes()); // uncompressed
    out.extend_from_slice(&0u16.to_le_bytes()); // dict
    out.extend_from_slice(&0u16.to_le_bytes()); // frame
    out.extend_from_slice(&count_bytes1.to_le_bytes());
    out.extend_from_slice(&count_bytes4.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // count_bytes8
    out.extend_from_slice(&count_types.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // countObjects
    out.extend_from_slice(&2u16.to_le_bytes()); // countArrays
    out.extend_from_slice(&size_total.to_le_bytes());
    out.extend_from_slice(&size_total.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // countBlocks = 1 (empty m_encodedHeader blob)
    out.extend_from_slice(&0u32.to_le_bytes()); // sizeBinaryBlobsBytes = 0
    out.extend_from_slice(&0u32.to_le_bytes()); // countBytes2
    out.extend_from_slice(&0u32.to_le_bytes()); // sizeBlockCompressedSizesBytes
    // v5 extra header
    out.extend_from_slice(&size_buf1.to_le_bytes());
    out.extend_from_slice(&size_buf1.to_le_bytes());
    out.extend_from_slice(&size_buf2.to_le_bytes());
    out.extend_from_slice(&size_buf2.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // countBytes1Buffer2
    out.extend_from_slice(&0u32.to_le_bytes()); // countBytes2Buffer2
    out.extend_from_slice(&count_bytes4_buf2.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // countBytes8Buffer2
    out.extend_from_slice(&14u32.to_le_bytes()); // countNodes
    out.extend_from_slice(&2u32.to_le_bytes()); // countObjectsBuffer2
    out.extend_from_slice(&2u32.to_le_bytes()); // countArrays
    out.extend_from_slice(&0u32.to_le_bytes()); // countArrayElements
    out.extend_from_slice(&buf1);
    out.extend_from_slice(&buf2);
    // Final binary-blobs end trailer
    out.extend_from_slice(&TRAILER.to_le_bytes());
    out
}
