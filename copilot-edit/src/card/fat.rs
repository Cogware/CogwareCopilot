// SPDX-License-Identifier: GPL-3.0-only
//! A boot card's image, built in memory: a partition table and one FAT32
//! volume with the files in its root.
//!
//! Only as much of the card as holds something is produced. The volume is
//! declared a fixed size and the clusters past the last file are free, so
//! what a card already had there is never read and need not be cleared.

/// Bytes in a sector.
const SECTOR: usize = 512;
/// Where the volume starts, which is where every card formatter puts it.
const PART_START: u32 = 2048;
/// Sectors in the volume: 256 MiB, small enough for any card and large
/// enough to be FAT32 at this cluster size.
const PART_SECTORS: u32 = 256 * 1024 * 1024 / SECTOR as u32;
/// Sectors in a cluster.
const PER_CLUSTER: u32 = 4;
/// Sectors before the first allocation table.
const RESERVED: u32 = 32;
/// The first cluster number there is; 0 and 1 are the table's own.
const FIRST_CLUSTER: u32 = 2;
/// A chain's last entry.
const END: u32 = 0x0FFF_FFFF;
/// 2026-01-01, as a directory entry packs a date. A fixed one, so the same
/// files always make the same image.
const DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;

/// One file for the root of the card.
#[derive(Clone, Copy, Debug)]
pub(crate) struct File<'a> {
    /// Its name as the firmware will ask for it.
    pub name: &'a str,
    /// Its bytes.
    pub data: &'a [u8],
}

/// Why an image could not be made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ImageError {
    /// A name was empty, too long, or held a character a card cannot store.
    BadName(String),
    /// Two files had one name, compared the way a card compares them.
    Duplicate(String),
    /// The files do not fit the volume.
    Full,
}

impl core::fmt::Display for ImageError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BadName(name) => write!(f, "\"{name}\" cannot be a file name on a card"),
            Self::Duplicate(name) => write!(f, "two files are called \"{name}\""),
            Self::Full => write!(f, "the files do not fit on the card's boot volume"),
        }
    }
}

/// Sectors in one allocation table: the fewest that cover every cluster
/// left once two tables that size are taken out.
fn table_sectors() -> u32 {
    let mut size = 1;
    loop {
        let clusters = (PART_SECTORS - RESERVED - 2 * size) / PER_CLUSTER;
        if (clusters + FIRST_CLUSTER) * 4 <= size * SECTOR as u32 {
            return size;
        }
        size += 1;
    }
}

/// Whether `c` may appear in a short name as it stands.
fn short_char(c: u8) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || b"!#$%&'()-@^_`{}~".contains(&c)
}

/// `name` as eleven bytes of 8.3, when it is one already apart from case.
fn exact_short(name: &str) -> Option<[u8; 11]> {
    let upper = name.to_ascii_uppercase();
    let (stem, ext) = upper.rsplit_once('.').unwrap_or((&upper, ""));
    let fits = |part: &str, most: usize| part.len() <= most && part.bytes().all(short_char);
    if stem.is_empty() || !fits(stem, 8) || !fits(ext, 3) {
        return None;
    }
    let mut out = [b' '; 11];
    out[..stem.len()].copy_from_slice(stem.as_bytes());
    out[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Some(out)
}

/// A short name made up for a long one: six characters of it, `~`, a digit.
fn numbered_short(name: &str, n: u32) -> [u8; 11] {
    let upper = name.to_ascii_uppercase();
    let (stem, ext) = upper.rsplit_once('.').unwrap_or((&upper, ""));
    let keep = |part: &str, most: usize| -> Vec<u8> {
        part.bytes().filter(|c| short_char(*c)).take(most).collect()
    };
    let tail = format!("~{n}");
    let mut out = [b' '; 11];
    let stem = keep(stem, 8 - tail.len());
    out[..stem.len()].copy_from_slice(&stem);
    out[stem.len()..stem.len() + tail.len()].copy_from_slice(tail.as_bytes());
    let ext = keep(ext, 3);
    out[8..8 + ext.len()].copy_from_slice(&ext);
    out
}

/// The byte a long name's entries carry to tie them to their short one.
fn checksum(short: &[u8; 11]) -> u8 {
    short
        .iter()
        .fold(0u8, |sum, c| sum.rotate_right(1).wrapping_add(*c))
}

/// The directory entries for one file: its long name's, last piece first,
/// then the short one.
fn entries(name: &str, short: &[u8; 11], long: bool, cluster: u32, size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    if long {
        let units: Vec<u16> = name.encode_utf16().collect();
        let pieces = units.len().div_ceil(13);
        for piece in (0..pieces).rev() {
            let mut chars = [0xFFFFu16; 13];
            for (k, slot) in chars.iter_mut().enumerate() {
                match (piece * 13 + k).cmp(&units.len()) {
                    core::cmp::Ordering::Less => *slot = units[piece * 13 + k],
                    core::cmp::Ordering::Equal => *slot = 0,
                    core::cmp::Ordering::Greater => {}
                }
            }
            let mut entry = [0u8; 32];
            entry[0] = (piece + 1) as u8 | if piece + 1 == pieces { 0x40 } else { 0 };
            entry[11] = 0x0F;
            entry[13] = checksum(short);
            for (k, unit) in chars.iter().enumerate() {
                let at = match k {
                    0..=4 => 1 + k * 2,
                    5..=10 => 14 + (k - 5) * 2,
                    _ => 28 + (k - 11) * 2,
                };
                entry[at..at + 2].copy_from_slice(&unit.to_le_bytes());
            }
            out.extend_from_slice(&entry);
        }
    }
    let mut entry = [0u8; 32];
    entry[..11].copy_from_slice(short);
    entry[11] = 0x20;
    for at in [16, 18, 24] {
        entry[at..at + 2].copy_from_slice(&DATE.to_le_bytes());
    }
    entry[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
    entry[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
    entry[28..32].copy_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&entry);
    out
}

/// The volume's first sector, which says how the rest is laid out.
fn boot_sector(tables: u32) -> [u8; SECTOR] {
    let mut s = [0u8; SECTOR];
    s[..3].copy_from_slice(&[0xEB, 0x58, 0x90]);
    s[3..11].copy_from_slice(b"COPILOT ");
    s[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes());
    s[13] = PER_CLUSTER as u8;
    s[14..16].copy_from_slice(&(RESERVED as u16).to_le_bytes());
    s[16] = 2;
    s[21] = 0xF8;
    s[24..26].copy_from_slice(&63u16.to_le_bytes());
    s[26..28].copy_from_slice(&255u16.to_le_bytes());
    s[28..32].copy_from_slice(&PART_START.to_le_bytes());
    s[32..36].copy_from_slice(&PART_SECTORS.to_le_bytes());
    s[36..40].copy_from_slice(&tables.to_le_bytes());
    s[44..48].copy_from_slice(&FIRST_CLUSTER.to_le_bytes());
    s[48..50].copy_from_slice(&1u16.to_le_bytes());
    s[50..52].copy_from_slice(&6u16.to_le_bytes());
    s[64] = 0x80;
    s[66] = 0x29;
    s[67..71].copy_from_slice(&0xC0C7_2026u32.to_le_bytes());
    s[71..82].copy_from_slice(b"COGWARE    ");
    s[82..90].copy_from_slice(b"FAT32   ");
    s[510..].copy_from_slice(&[0x55, 0xAA]);
    s
}

/// The sector that tells a reader how much of the volume is free.
fn info_sector(free: u32, next: u32) -> [u8; SECTOR] {
    let mut s = [0u8; SECTOR];
    s[..4].copy_from_slice(&0x4161_5252u32.to_le_bytes());
    s[484..488].copy_from_slice(&0x6141_7272u32.to_le_bytes());
    s[488..492].copy_from_slice(&free.to_le_bytes());
    s[492..496].copy_from_slice(&next.to_le_bytes());
    s[508..].copy_from_slice(&0xAA55_0000u32.to_le_bytes());
    s
}

/// The card's first sector: one FAT32 partition and nothing else.
fn partition_table() -> [u8; SECTOR] {
    let mut s = [0u8; SECTOR];
    s[440..444].copy_from_slice(&0xC0C7_0001u32.to_le_bytes());
    let entry = &mut s[446..462];
    // Addressed by sector count; the old cylinder fields say "too big to
    // express", which sends every reader to the counts beside them.
    entry[1..4].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    entry[4] = 0x0C;
    entry[5..8].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    entry[8..12].copy_from_slice(&PART_START.to_le_bytes());
    entry[12..16].copy_from_slice(&PART_SECTORS.to_le_bytes());
    s[510..].copy_from_slice(&[0x55, 0xAA]);
    s
}

/// The image of a card holding `files`: everything from its first sector to
/// the end of the last file.
pub(crate) fn image(files: &[File<'_>]) -> Result<Vec<u8>, ImageError> {
    let tables = table_sectors();
    let clusters = (PART_SECTORS - RESERVED - 2 * tables) / PER_CLUSTER;
    let cluster_bytes = PER_CLUSTER as usize * SECTOR;

    // Names first: a card compares them without case, and a short name made
    // up for one file must not be another's real one.
    let mut shorts: Vec<([u8; 11], bool)> = Vec::new();
    for (i, file) in files.iter().enumerate() {
        let bad = file.name.is_empty()
            || file.name.encode_utf16().count() > 255
            || file
                .name
                .chars()
                .any(|c| c.is_control() || "\"*/:<>?\\|".contains(c));
        // A trailing dot or space is dropped from a short name, so two
        // names differing only by one would land on the same entry.
        if bad || file.name.ends_with(['.', ' ']) {
            return Err(ImageError::BadName(file.name.to_string()));
        }
        if files[..i]
            .iter()
            .any(|f| f.name.eq_ignore_ascii_case(file.name))
        {
            return Err(ImageError::Duplicate(file.name.to_string()));
        }
        shorts.push(match exact_short(file.name) {
            Some(short) => (short, file.name != file.name.to_ascii_uppercase()),
            None => ([0; 11], true),
        });
    }
    for i in 0..files.len() {
        if shorts[i].0 != [0; 11] {
            continue;
        }
        let taken = |s: &[u8; 11]| shorts.iter().any(|(other, _)| other == s);
        let made = (1..=999_999)
            .map(|n| numbered_short(files[i].name, n))
            .find(|s| !taken(s))
            .ok_or_else(|| ImageError::BadName(files[i].name.to_string()))?;
        shorts[i].0 = made;
    }

    // The root directory takes the first clusters and each file the next
    // run after it, so every chain is simply its clusters in order.
    let needs = |bytes: usize| bytes.div_ceil(cluster_bytes).max(1) as u32;
    let mut root = [0u8; 32].to_vec();
    root[..11].copy_from_slice(b"COGWARE    ");
    root[11] = 0x08;
    let mut next = FIRST_CLUSTER;
    let mut starts = Vec::new();
    let root_entries: usize = shorts
        .iter()
        .zip(files)
        .map(|((_, long), f)| {
            1 + if *long {
                f.name.encode_utf16().count().div_ceil(13)
            } else {
                0
            }
        })
        .sum();
    let root_clusters = needs((root_entries + 2) * 32);
    next += root_clusters;
    for file in files {
        let size = u32::try_from(file.data.len()).map_err(|_| ImageError::Full)?;
        // An empty file owns no cluster and says so with a zero.
        let first = if size == 0 { 0 } else { next };
        starts.push((first, size));
        if size > 0 {
            next = next
                .checked_add(needs(file.data.len()))
                .ok_or(ImageError::Full)?;
        }
        if next > clusters + FIRST_CLUSTER {
            return Err(ImageError::Full);
        }
    }
    for ((file, (short, long)), (first, size)) in files.iter().zip(&shorts).zip(&starts) {
        root.extend(entries(file.name, short, *long, *first, *size));
    }

    let part = PART_START as usize * SECTOR;
    let data = part + (RESERVED + 2 * tables) as usize * SECTOR;
    let at = |cluster: u32| data + (cluster - FIRST_CLUSTER) as usize * cluster_bytes;
    let mut out = vec![0u8; at(next)];
    out[..SECTOR].copy_from_slice(&partition_table());
    let used = next - FIRST_CLUSTER;
    for copy in [0, 6] {
        let base = part + copy * SECTOR;
        out[base..base + SECTOR].copy_from_slice(&boot_sector(tables));
        out[base + SECTOR..base + 2 * SECTOR].copy_from_slice(&info_sector(clusters - used, next));
    }

    let mut table = vec![0u8; tables as usize * SECTOR];
    let mut put = |cluster: u32, value: u32| {
        let i = cluster as usize * 4;
        table[i..i + 4].copy_from_slice(&value.to_le_bytes());
    };
    put(0, 0x0FFF_FFF8);
    put(1, END);
    let mut chain = |first: u32, count: u32| {
        for c in first..first + count {
            put(c, if c + 1 == first + count { END } else { c + 1 });
        }
    };
    chain(FIRST_CLUSTER, root_clusters);
    for (file, (first, size)) in files.iter().zip(&starts) {
        if *size > 0 {
            chain(*first, needs(file.data.len()));
            out[at(*first)..at(*first) + file.data.len()].copy_from_slice(file.data);
        }
    }
    for copy in 0..2 {
        let base = part + (RESERVED + copy * tables) as usize * SECTOR;
        out[base..base + table.len()].copy_from_slice(&table);
    }
    out[at(FIRST_CLUSTER)..at(FIRST_CLUSTER) + root.len()].copy_from_slice(&root);
    Ok(out)
}

/// The size in bytes of the card the image declares, which is more than the
/// image holds: the least a card must be to take it.
pub(crate) const CARD_BYTES: u64 = (PART_START as u64 + PART_SECTORS as u64) * SECTOR as u64;
/// Where the volume starts, in bytes.
#[cfg(test)]
pub(crate) const VOLUME_AT: u64 = PART_START as u64 * SECTOR as u64;

#[cfg(test)]
mod tests;
