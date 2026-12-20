//! Pure-Rust Panorama Style (`.vcss_c` v3) reader and patcher.

use crc32fast::Hasher as Crc32;
use thiserror::Error;

use crate::source2::resource::{ResourceError, ValveResource};

#[derive(Debug, Error)]
pub enum VcssError {
    #[error("Resource error: {0}")]
    Resource(#[from] ResourceError),
    #[error("Malformed Panorama VCSS DATA block")]
    Malformed,
}

#[derive(Debug, Clone)]
pub struct PanoramaImageEntry {
    pub name: String,
    pub width: u16,
    pub height: u16,
    pub crc32: u32,
}

#[derive(Debug, Clone)]
pub struct PanoramaCss {
    pub resource: ValveResource,
    pub images: Vec<PanoramaImageEntry>,
    pub css: String,
}

impl PanoramaCss {
    pub fn parse(raw: &[u8]) -> Result<Self, VcssError> {
        let resource = ValveResource::parse(raw)?;
        let data = resource
            .block(b"DATA")
            .ok_or(ResourceError::MissingBlock("DATA"))?;
        if data.len() < 6 {
            return Err(VcssError::Malformed);
        }

        let has_img_crc = resource.resource_version >= 3;
        let image_count = u16::from_le_bytes(data[4..6].try_into().unwrap()) as usize;
        let mut pos = 6usize;
        let mut images = Vec::with_capacity(image_count);

        for _ in 0..image_count {
            let nul = data[pos..]
                .iter()
                .position(|&b| b == 0)
                .ok_or(VcssError::Malformed)?;
            let name = String::from_utf8_lossy(&data[pos..pos + nul]).into_owned();
            pos += nul + 1;
            let meta_len = if has_img_crc { 8 } else { 4 };
            if pos + meta_len > data.len() {
                return Err(VcssError::Malformed);
            }
            let width = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap());
            let height = u16::from_le_bytes(data[pos + 2..pos + 4].try_into().unwrap());
            let crc32 = if has_img_crc {
                u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap())
            } else {
                0
            };
            pos += meta_len;
            images.push(PanoramaImageEntry {
                name,
                width,
                height,
                crc32,
            });
        }

        let css = String::from_utf8_lossy(&data[pos..]).into_owned();
        Ok(Self {
            resource,
            images,
            css,
        })
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut res = self.resource.clone();
        // Drop stale source map if CSS changed in length so Panorama never indexes past EOF
        res.remove_block(b"SrMa");

        let css_bytes = self.css.as_bytes();
        let mut hasher = Crc32::new();
        hasher.update(css_bytes);
        let crc = hasher.finalize();

        let has_img_crc = res.resource_version >= 3;
        let mut data = Vec::with_capacity(64 + css_bytes.len());
        data.extend_from_slice(&crc.to_le_bytes());
        data.extend_from_slice(&(self.images.len() as u16).to_le_bytes());
        for img in &self.images {
            data.extend_from_slice(img.name.as_bytes());
            data.push(0);
            data.extend_from_slice(&img.width.to_le_bytes());
            data.extend_from_slice(&img.height.to_le_bytes());
            if has_img_crc {
                data.extend_from_slice(&img.crc32.to_le_bytes());
            }
        }
        data.extend_from_slice(css_bytes);

        if let Some(blk) = res.block_mut(b"DATA") {
            *blk = data;
        }
        res.serialize()
    }
}
