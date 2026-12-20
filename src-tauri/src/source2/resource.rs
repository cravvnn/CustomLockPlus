//! Valve Resource File (.v*_c) header & block table reader/rebuilder.

use thiserror::Error;

const HEADER_VERSION: u16 = 12;

#[derive(Debug, Error)]
pub enum ResourceError {
    #[error("Resource buffer too small ({0} bytes)")]
    TooSmall(usize),
    #[error("Unsupported ValveResource header version: {0}")]
    BadHeaderVersion(u16),
    #[error("Block {0:?} out of bounds")]
    BlockOutOfBounds(String),
    #[error("Missing required block {0}")]
    MissingBlock(&'static str),
}

#[derive(Debug, Clone)]
pub struct ResourceBlock {
    pub tag: [u8; 4],
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ValveResource {
    pub resource_version: u16,
    pub blocks: Vec<ResourceBlock>,
    /// Trailing streaming payload after `file_size` (used by `.vtex_c` mips & `.vsnd_c` audio).
    pub trailing_data: Vec<u8>,
}

impl ValveResource {
    pub fn parse(raw: &[u8]) -> Result<Self, ResourceError> {
        if raw.len() < 16 {
            return Err(ResourceError::TooSmall(raw.len()));
        }
        let file_size = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize;
        let header_version = u16::from_le_bytes(raw[4..6].try_into().unwrap());
        let resource_version = u16::from_le_bytes(raw[6..8].try_into().unwrap());
        let block_offset = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        let block_count = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;

        if header_version != HEADER_VERSION {
            return Err(ResourceError::BadHeaderVersion(header_version));
        }

        let table_start = 8usize.checked_add(block_offset).ok_or(ResourceError::TooSmall(raw.len()))?;
        let table_end = table_start + block_count * 12;
        if table_end > raw.len() {
            return Err(ResourceError::TooSmall(raw.len()));
        }

        let mut blocks = Vec::with_capacity(block_count);
        for i in 0..block_count {
            let entry_pos = table_start + i * 12;
            let tag: [u8; 4] = raw[entry_pos..entry_pos + 4].try_into().unwrap();
            let rel_off = u32::from_le_bytes(raw[entry_pos + 4..entry_pos + 8].try_into().unwrap()) as usize;
            let size = u32::from_le_bytes(raw[entry_pos + 8..entry_pos + 12].try_into().unwrap()) as usize;

            let data = if size == 0 {
                Vec::new()
            } else {
                let abs_off = entry_pos + 4 + rel_off;
                if abs_off + size > raw.len() {
                    return Err(ResourceError::BlockOutOfBounds(
                        String::from_utf8_lossy(&tag).into_owned(),
                    ));
                }
                raw[abs_off..abs_off + size].to_vec()
            };

            blocks.push(ResourceBlock { tag, data });
        }

        let trailing_data = if file_size < raw.len() {
            raw[file_size..].to_vec()
        } else {
            Vec::new()
        };

        Ok(Self {
            resource_version,
            blocks,
            trailing_data,
        })
    }

    pub fn block(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        self.blocks.iter().find(|b| &b.tag == tag).map(|b| b.data.as_slice())
    }

    pub fn block_mut(&mut self, tag: &[u8; 4]) -> Option<&mut Vec<u8>> {
        self.blocks.iter_mut().find(|b| &b.tag == tag).map(|b| &mut b.data)
    }

    pub fn remove_block(&mut self, tag: &[u8; 4]) {
        self.blocks.retain(|b| &b.tag != tag);
    }

    /// Serialize back to a properly 16-byte aligned Valve Resource File.
    pub fn serialize(&self) -> Vec<u8> {
        let block_count = self.blocks.len();
        let table_start = 16usize;
        let header_and_table = align_up(table_start + block_count * 12, 16);

        let mut offsets = Vec::with_capacity(block_count);
        let mut cursor = header_and_table;
        for b in &self.blocks {
            if b.data.is_empty() {
                offsets.push(cursor);
            } else {
                cursor = align_up(cursor, 16);
                offsets.push(cursor);
                cursor += b.data.len();
            }
        }
        let file_size = cursor;

        let mut out = vec![0u8; file_size + self.trailing_data.len()];
        out[0..4].copy_from_slice(&(file_size as u32).to_le_bytes());
        out[4..6].copy_from_slice(&HEADER_VERSION.to_le_bytes());
        out[6..8].copy_from_slice(&self.resource_version.to_le_bytes());
        out[8..12].copy_from_slice(&8u32.to_le_bytes()); // block_offset from byte 8 -> byte 16
        out[12..16].copy_from_slice(&(block_count as u32).to_le_bytes());

        for (i, b) in self.blocks.iter().enumerate() {
            let entry_pos = table_start + i * 12;
            let abs_off = offsets[i];
            let rel_off = (abs_off - (entry_pos + 4)) as u32;
            out[entry_pos..entry_pos + 4].copy_from_slice(&b.tag);
            out[entry_pos + 4..entry_pos + 8].copy_from_slice(&rel_off.to_le_bytes());
            out[entry_pos + 8..entry_pos + 12].copy_from_slice(&(b.data.len() as u32).to_le_bytes());
            if !b.data.is_empty() {
                out[abs_off..abs_off + b.data.len()].copy_from_slice(&b.data);
            }
        }

        if !self.trailing_data.is_empty() {
            out[file_size..].copy_from_slice(&self.trailing_data);
        }

        out
    }
}

#[inline]
pub fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) & !(align - 1)
}
