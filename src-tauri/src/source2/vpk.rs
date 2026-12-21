//! Pure-Rust Valve VPK v1/v2 reader (multi-archive) and v2 writer with full CRC32 + MD5 hashes.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crc32fast::Hasher as Crc32;
use md5::{Digest, Md5};
use thiserror::Error;

const VPK_SIGNATURE: u32 = 0x55AA_1234;
const ARCHIVE_SELF: u16 = 0x7FFF;
const ENTRY_TERMINATOR: u16 = 0xFFFF;
const CHUNK_SIZE: usize = 1024 * 1024;

#[derive(Debug, Error)]
pub enum VpkError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid VPK header or signature in {0}")]
    InvalidHeader(String),
    #[error("Entry not found in VPK: {0}")]
    NotFound(String),
    #[error("CRC32 mismatch reading {0}: expected {1:#010x}, got {2:#010x}")]
    CrcMismatch(String, u32, u32),
}

#[derive(Debug, Clone)]
pub struct VpkEntry {
    pub crc32: u32,
    pub preload: Vec<u8>,
    pub archive_index: u16,
    pub entry_offset: u32,
    pub entry_length: u32,
}

#[derive(Debug)]
pub struct VpkPackage {
    pub path: PathBuf,
    pub data_start: u64,
    pub entries: BTreeMap<String, VpkEntry>,
}

impl VpkPackage {
    /// Open and parse the directory tree of a VPK v1 or v2 file.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, VpkError> {
        let path = path.as_ref().to_path_buf();
        let mut f = File::open(&path)?;

        let mut hdr = [0u8; 12];
        f.read_exact(&mut hdr)?;
        let sig = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
        let version = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
        let tree_size = u32::from_le_bytes(hdr[8..12].try_into().unwrap()) as usize;

        if sig != VPK_SIGNATURE || (version != 1 && version != 2) {
            return Err(VpkError::InvalidHeader(path.display().to_string()));
        }

        if version == 2 {
            let mut v2_extra = [0u8; 16];
            f.read_exact(&mut v2_extra)?;
        }

        let header_len: u64 = if version == 2 { 28 } else { 12 };
        let data_start = header_len + tree_size as u64;

        let mut tree = vec![0u8; tree_size];
        f.read_exact(&mut tree)?;

        let mut entries = BTreeMap::new();
        let mut pos = 0usize;

        while let Some(ext) = read_cstr(&tree, &mut pos) {
            if ext.is_empty() {
                break;
            }
            while let Some(dir) = read_cstr(&tree, &mut pos) {
                if dir.is_empty() {
                    break;
                }
                while let Some(stem) = read_cstr(&tree, &mut pos) {
                    if stem.is_empty() {
                        break;
                    }
                    if pos + 18 > tree.len() {
                        return Err(VpkError::InvalidHeader(path.display().to_string()));
                    }
                    let crc32 = u32::from_le_bytes(tree[pos..pos + 4].try_into().unwrap());
                    let preload_len = u16::from_le_bytes(tree[pos + 4..pos + 6].try_into().unwrap()) as usize;
                    let archive_index = u16::from_le_bytes(tree[pos + 6..pos + 8].try_into().unwrap());
                    let entry_offset = u32::from_le_bytes(tree[pos + 8..pos + 12].try_into().unwrap());
                    let entry_length = u32::from_le_bytes(tree[pos + 12..pos + 16].try_into().unwrap());
                    let term = u16::from_le_bytes(tree[pos + 16..pos + 18].try_into().unwrap());
                    pos += 18;

                    if term != ENTRY_TERMINATOR || pos + preload_len > tree.len() {
                        return Err(VpkError::InvalidHeader(path.display().to_string()));
                    }
                    let preload = tree[pos..pos + preload_len].to_vec();
                    pos += preload_len;

                    let full_name = build_entry_path(&dir, &stem, &ext);
                    entries.insert(
                        full_name,
                        VpkEntry {
                            crc32,
                            preload,
                            archive_index,
                            entry_offset,
                            entry_length,
                        },
                    );
                }
            }
        }

        Ok(Self {
            path,
            data_start,
            entries,
        })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    pub fn entry_paths(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    /// Read the first `max_bytes` of an entry using a caller-owned archive handle pool so
    /// batch header scans (e.g., 1,000+ map textures) avoid reopening `.vpk` files repeatedly.
    pub fn read_prefix_pooled(
        &self,
        name: &str,
        max_bytes: usize,
        pool: &mut HashMap<PathBuf, File>,
    ) -> Result<Vec<u8>, VpkError> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| VpkError::NotFound(name.to_string()))?;

        let mut out = Vec::with_capacity(max_bytes.min(entry.preload.len() + entry.entry_length as usize));
        let take_preload = max_bytes.min(entry.preload.len());
        out.extend_from_slice(&entry.preload[..take_preload]);

        if out.len() < max_bytes && entry.entry_length > 0 {
            let need = (max_bytes - out.len()).min(entry.entry_length as usize);
            let (archive_path, offset) = self.resolve_archive(entry);
            let f = match pool.entry(archive_path) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let opened = File::open(e.key())?;
                    e.insert(opened)
                }
            };
            f.seek(SeekFrom::Start(offset))?;
            let start = out.len();
            out.resize(start + need, 0);
            f.read_exact(&mut out[start..])?;
        }
        Ok(out)
    }

    /// Read the first `max_bytes` of an entry (fast header peek without reading multi-MB textures!).
    pub fn read_prefix(&self, name: &str, max_bytes: usize) -> Result<Vec<u8>, VpkError> {
        let mut pool = HashMap::new();
        self.read_prefix_pooled(name, max_bytes, &mut pool)
    }

    /// Read full entry bytes and verify CRC32.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, VpkError> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| VpkError::NotFound(name.to_string()))?;

        let total = entry.preload.len() + entry.entry_length as usize;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&entry.preload);

        if entry.entry_length > 0 {
            let (archive_path, offset) = self.resolve_archive(entry);
            let mut f = File::open(&archive_path)?;
            f.seek(SeekFrom::Start(offset))?;
            let start = out.len();
            out.resize(start + entry.entry_length as usize, 0);
            f.read_exact(&mut out[start..])?;
        }

        let mut hasher = Crc32::new();
        hasher.update(&out);
        let actual_crc = hasher.finalize();
        if actual_crc != entry.crc32 {
            return Err(VpkError::CrcMismatch(
                name.to_string(),
                entry.crc32,
                actual_crc,
            ));
        }

        Ok(out)
    }

    fn resolve_archive(&self, entry: &VpkEntry) -> (PathBuf, u64) {
        if entry.archive_index == ARCHIVE_SELF {
            (self.path.clone(), self.data_start + entry.entry_offset as u64)
        } else {
            let file_name = self
                .path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("pak01_dir.vpk");
            let prefix = file_name.strip_suffix("_dir.vpk").unwrap_or("pak01");
            let archive_name = format!("{prefix}_{:03}.vpk", entry.archive_index);
            (self.path.with_file_name(archive_name), entry.entry_offset as u64)
        }
    }
}

/// Write a self-contained single-file VPK v2 archive (`pakXX_dir.vpk`) with valid CRC32 & MD5 hashes.
pub fn write_vpk<P: AsRef<Path>>(
    destination: P,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<(), VpkError> {
    let dest = destination.as_ref();
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }

    // Group as ext -> dir -> [(stem, data)]
    let mut grouped: BTreeMap<String, BTreeMap<String, Vec<(String, &[u8])>>> = BTreeMap::new();
    for (raw_path, data) in files {
        let norm = raw_path.replace('\\', "/");
        let (dir, filename) = match norm.rsplit_once('/') {
            Some((d, f)) => (if d.is_empty() { " ".to_string() } else { d.to_string() }, f),
            None => (" ".to_string(), norm.as_str()),
        };
        let (stem, ext) = match filename.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() && !e.is_empty() => (s.to_string(), e.to_string()),
            _ => (filename.to_string(), " ".to_string()),
        };
        grouped
            .entry(ext)
            .or_default()
            .entry(dir)
            .or_default()
            .push((stem, data.as_slice()));
    }

    let mut tree = Vec::new();
    let mut payload = Vec::new();

    for (ext, dirs) in &grouped {
        tree.extend_from_slice(ext.as_bytes());
        tree.push(0);
        for (dir, entries) in dirs {
            tree.extend_from_slice(dir.as_bytes());
            tree.push(0);
            for (stem, data) in entries {
                let mut crc = Crc32::new();
                crc.update(data);
                let crc32 = crc.finalize();
                let offset = payload.len() as u32;
                let length = data.len() as u32;

                tree.extend_from_slice(stem.as_bytes());
                tree.push(0);
                tree.extend_from_slice(&crc32.to_le_bytes());
                tree.extend_from_slice(&0u16.to_le_bytes()); // preload_bytes
                tree.extend_from_slice(&ARCHIVE_SELF.to_le_bytes());
                tree.extend_from_slice(&offset.to_le_bytes());
                tree.extend_from_slice(&length.to_le_bytes());
                tree.extend_from_slice(&ENTRY_TERMINATOR.to_le_bytes());

                payload.extend_from_slice(data);
            }
            tree.push(0);
        }
        tree.push(0);
    }
    tree.push(0);

    // Archive chunk MD5 hashes (1 MiB chunks)
    let mut archive_md5 = Vec::new();
    let mut off = 0usize;
    while off < payload.len() {
        let end = (off + CHUNK_SIZE).min(payload.len());
        let chunk = &payload[off..end];
        let digest = Md5::digest(chunk);
        archive_md5.extend_from_slice(&(ARCHIVE_SELF as u32).to_le_bytes());
        archive_md5.extend_from_slice(&(off as u32).to_le_bytes());
        archive_md5.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        archive_md5.extend_from_slice(&digest);
        off = end;
    }

    let mut header = Vec::with_capacity(28);
    header.extend_from_slice(&VPK_SIGNATURE.to_le_bytes());
    header.extend_from_slice(&2u32.to_le_bytes()); // version 2
    header.extend_from_slice(&(tree.len() as u32).to_le_bytes());
    header.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    header.extend_from_slice(&(archive_md5.len() as u32).to_le_bytes());
    header.extend_from_slice(&48u32.to_le_bytes()); // other_md5_section_size
    header.extend_from_slice(&0u32.to_le_bytes()); // signature_section_size

    let tree_md5 = Md5::digest(&tree);
    let archive_md5_hash = Md5::digest(&archive_md5);

    let mut whole_hasher = Md5::new();
    whole_hasher.update(&header);
    whole_hasher.update(&tree);
    whole_hasher.update(&payload);
    whole_hasher.update(&archive_md5);
    whole_hasher.update(&tree_md5);
    whole_hasher.update(&archive_md5_hash);
    let whole_md5 = whole_hasher.finalize();

    // Atomic write via temporary sibling file with fsync + short retry for AV scanners on Windows
    let tmp_path = dest.with_extension("vpk.tmp");
    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(&header)?;
        f.write_all(&tree)?;
        f.write_all(&payload)?;
        f.write_all(&archive_md5)?;
        f.write_all(&tree_md5)?;
        f.write_all(&archive_md5_hash)?;
        f.write_all(&whole_md5)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }

    let mut last_err = None;
    for attempt in 0..4 {
        match fs::rename(&tmp_path, dest) {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(35 * (attempt + 1)));
            }
        }
    }
    if let Some(err) = last_err {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn read_cstr(buf: &[u8], pos: &mut usize) -> Option<String> {
    if *pos >= buf.len() {
        return None;
    }
    let start = *pos;
    let rel_end = buf[start..].iter().position(|&b| b == 0)?;
    *pos = start + rel_end + 1;
    Some(String::from_utf8_lossy(&buf[start..start + rel_end]).into_owned())
}

fn build_entry_path(dir: &str, stem: &str, ext: &str) -> String {
    let base = if dir == " " {
        stem.to_string()
    } else {
        format!("{dir}/{stem}")
    };
    if ext == " " {
        base
    } else {
        format!("{base}.{ext}")
    }
}
