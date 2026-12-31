//! The package's read on the joiner, byte for byte native_gate_join.py read_package: the whole package's SHA-256, the
//! 96-byte header, every section's head, SHA-256 and shape, each section's records copied onto the C heap into the
//! tables (the caller frees them, also after a refusal), the sections each version must hold, then the records'
//! order and shapes (shapes_check), the header against the GATE record and the portable digest.
//! A refusal names its reason as C's `why` texts do (the tests and the joiner's notes compare them).
//! `parse_own` also reads a package with a quick sum (`packages_build::build_own`); to `parse` it is "package_own".
use x4::CText;
use x4::crt::CBlock;

use super::c_api::{MAX_RECORDS, PACKAGE_VERSION, Part, PortableSha, TablesOut, VIEWS, gate_record_bytes};
use super::packages_build::{OWN_MAGIC, PACKAGE_SECTIONS};
use super::portables_digest::{self, PORTABLE_BYTES};
use super::shapes_check;
use crate::perf::sector_owner::one_sum::{self, SUM_BYTES};

/// The package's magic (C's "X4MPJN01").
const MAGIC: &[u8; 8] = b"X4MPJN01";

/// The header's bytes (C's 96).
const HEADER_BYTES: usize = 96;

/// The package's closing SHA-256 (C's 32).
const SHA_BYTES: usize = 32;

/// A section head's bytes: kind 4, count 4, bytes 8, SHA-256 32 (C's 48).
const SECTION_HEAD_BYTES: usize = 48;

/// The most sections a header may announce (C's literal 105 in the magic check).
const SECTIONS_MAX: u32 = 105;

/// The fixture actors whose views the GATE record holds (C's 12).
const FIXTURE_ACTORS: u32 = 12;

/// The last section each package version may hold, newest first (C's `last`); version 1 ends at LUA.
const LAST_SECTION: [(u32, Part); 12] = [
    (13, Part::Adapt),
    (12, Part::Gravq),
    (11, Part::Gravs),
    (10, Part::Bullet),
    (9, Part::Steerpt),
    (8, Part::Dock),
    (7, Part::Route),
    (6, Part::Agent),
    (5, Part::Spline),
    (4, Part::Region),
    (3, Part::Keys),
    (2, Part::Pose),
];

/// The runs of sections each version must hold (C's package_layout checks): from the version on, `count` kinds
/// from `first` on, each seen.
const REQUIRED_RUNS: [(u32, Part, u32); 12] = [
    (2, Part::Health, 1), // v2: the world table, even if empty
    (2, Part::Pose, 1),
    (3, Part::Shield, 4), // v3: SHIELD, NAV, ATTN, KEYS
    (4, Part::Path, 2),   // v4: PATH, REGION
    (5, Part::Flight, 2), // v5: FLIGHT, SPLINE
    (6, Part::Agent, 1),
    (7, Part::Route, 1),
    (8, Part::Param, 2),   // v8: PARAM, DOCK
    (9, Part::Steer, 2),   // v9: STEER, STEERPT
    (10, Part::Solver, 2), // v10: SOLVER, BULLET
    (11, Part::Grav, 3),   // v11: GRAV, GRAVC, GRAVS
    (12, Part::Splm, 6),   // v12: SPLM .. GRAVQ
];

/// The version from which every section from JOBE to BAYF is required (v13: all 67).
const VERSION_ALL: u32 = 13;

/// A little-endian u32 at `at` (C's memcpy into a uint32_t on x86-64).
fn word32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().expect("4 bytes"))
}

/// A little-endian u64 at `at`.
fn word64(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(data[at..at + 8].try_into().expect("8 bytes"))
}

/// lockstep_sha256 of `bytes`.
fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut sha = [0u8; 32];
    let mut digest = PortableSha::start();
    digest.update(bytes);
    digest.finish(&mut sha);
    sha
}

/// C's join_copy: the bytes in a fresh C heap block (one byte for none); None when the heap refuses.
fn copy(bytes: &[u8]) -> Option<CBlock<u8>> {
    let block = CBlock::<u8>::allocate(bytes.len().max(1))?;
    if !bytes.is_empty() {
        block.with_mut(|room| room[..bytes.len()].copy_from_slice(bytes));
    }
    Some(block)
}

/// Whether a MODULES or LUA payload is printable lines, `count` of them, the last one ended.
fn text_shaped(payload: &[u8], count: u32) -> bool {
    let mut lines = 0u32;
    for &b in payload {
        if b == b'\n' {
            lines = lines.wrapping_add(1); // C's uint32_t count
        } else if !(32..=126).contains(&b) {
            return false;
        }
    }
    lines == count && payload.last().is_none_or(|&b| b == b'\n')
}

/// The sections by their kind number (C's JOIN_SEC_*), for a head's kind.
fn parts_by_kind() -> [Option<Part>; 128] {
    let mut parts = [None; 128];
    for part in PACKAGE_SECTIONS {
        parts[part.kind() as usize] = Some(part);
    }
    parts[Part::Rrcs.kind() as usize] = Some(Part::Rrcs);
    parts[Part::Viewm.kind() as usize] = Some(Part::Viewm);
    parts[Part::Adapt.kind() as usize] = Some(Part::Adapt);
    parts
}

/// Whether every one of `count` kinds from `first` on was seen (C's `(seen >> FIRST & mask) == mask`).
fn seen_run(seen: u128, first: Part, count: u32) -> bool {
    let mask = (1u128 << count) - 1;
    (seen >> first.kind()) & mask == mask
}

/// C's join_package_parse: the package in `data` read into `tables` (emptied first); false with `why` the
/// reason.
pub fn parse(data: &[u8], tables: TablesOut, why: &mut CText) -> bool {
    if data.starts_with(OWN_MAGIC) {
        tables.clear();
        *why = CText::of(c"package_own");
        return false;
    }
    parse_own(data, tables, why)
}

/// The same for a package another PC of this game made for these steps: with SHA-256 sums or with a quick one.
pub fn parse_own(data: &[u8], tables: TablesOut, why: &mut CText) -> bool {
    tables.clear();
    let is_quick = data.starts_with(OWN_MAGIC);
    let sum_bytes = if is_quick { SUM_BYTES } else { SHA_BYTES };
    *why = CText::of(c"package_length");
    if data.len() < HEADER_BYTES + sum_bytes {
        return false;
    }
    let end = data.len() - sum_bytes;
    let is_whole = if is_quick {
        *why = CText::of(c"package_sum");
        one_sum::holds(&data[..end], &data[end..])
    } else {
        *why = CText::of(c"package_sha");
        sha256(&data[..end]) == data[end..]
    };
    if !is_whole {
        return false;
    }
    *why = CText::of(c"package_magic");
    let version = word32(data, 8);
    let count = word32(data, 12);
    let tick = word64(data, 16);
    let game = word64(data, 24);
    let real = word64(data, 32);
    let slot = word32(data, 80);
    let flags = word32(data, 84);
    let reserved = word64(data, 88);
    if !is_quick && &data[0..8] != MAGIC
        || !(1..=PACKAGE_VERSION).contains(&version)
        || reserved != 0
        || count > SECTIONS_MAX
    {
        return false;
    }
    tables.header_set(&data[40..72], word64(data, 72), flags, version);
    let last = LAST_SECTION.iter().find(|&&(since, _)| version >= since).map_or(Part::Lua, |&(_, part)| part);
    let parts = parts_by_kind();
    let mut at = HEADER_BYTES;
    let mut seen = 0u128; // 128 bits: the section kinds pass 64
    for _ in 0..count {
        *why = CText::of(c"section_head");
        if end - at < SECTION_HEAD_BYTES {
            return false;
        }
        let kind = word32(data, at);
        let n = word32(data, at + 4);
        let bytes = word64(data, at + 8);
        if kind < Part::Gate.kind()
            || kind > last.kind()
            || (seen >> kind) & 1 != 0
            || bytes > (end - at - SECTION_HEAD_BYTES) as u64
            || n > MAX_RECORDS
        {
            return false;
        }
        seen |= 1u128 << kind;
        let start = at + SECTION_HEAD_BYTES;
        let payload = &data[start..start + bytes as usize];
        if !is_quick && sha256(payload) != data[at + 16..at + 48] {
            *why = CText::of(c"section_sha");
            return false;
        }
        *why = CText::of(c"section_shape");
        let part = parts[kind as usize].expect("every kind up to the version's last names a section");
        match part {
            Part::Modules | Part::Lua => {
                if !text_shaped(payload, n) {
                    return false;
                }
                let Some(block) = copy(payload) else {
                    *why = CText::of(c"memory");
                    return false;
                };
                tables.text_hold(part, block, payload.len(), n);
            }
            Part::Gate => {
                if n != 1 || bytes != gate_record_bytes() as u64 {
                    return false;
                }
                tables.gate_set(payload);
                *why = CText::of(c"gate_fixture");
                if (0..FIXTURE_ACTORS).any(|a| tables.reader().fixture_view(a) >= VIEWS) {
                    return false;
                }
            }
            _ => {
                if bytes != u64::from(n) * part.record_bytes() as u64 {
                    return false;
                }
                let Some(block) = copy(payload) else {
                    *why = CText::of(c"memory");
                    return false;
                };
                tables.hold(part, block, n);
            }
        }
        at = start + bytes as usize;
    }
    *why = CText::of(c"package_layout");
    if at != end || (seen >> Part::Gate.kind()) & 1 == 0 {
        return false;
    }
    if REQUIRED_RUNS.iter().any(|&(since, first, kinds)| version >= since && !seen_run(seen, first, kinds)) {
        return false;
    }
    if version >= VERSION_ALL {
        let all = (1u128 << (Part::Bayf.kind() - Part::Jobe.kind() + 1)) - 1;
        if (seen >> Part::Jobe.kind()) & all != all {
            return false;
        }
    }
    let recycle = tables.reader().section(Part::Rrcs);
    if recycle.count != 0 && !recycle_shape(recycle.payload) {
        *why = CText::of(c"rrcs_shape");
        return false;
    }
    let motion = tables.viewm_records(); // VIEWM: by portable ID, each once
    if motion
        .iter()
        .enumerate()
        .any(|(i, r)| r.portable == 0 || (i > 0 && motion[i - 1].portable >= r.portable))
    {
        *why = CText::of(c"viewm_shape");
        return false;
    }
    let adapt = tables.adapt_records(); // ADAPT: optional 1-record protocol-5 / dynamic tick-rate state
    if !adapt.is_empty() && !adapt_shape(adapt) {
        *why = CText::of(c"adapt_shape");
        return false;
    }
    if let Some(reason) = shapes_check::shapes(tables, version) {
        *why = reason;
        return false;
    }
    *why = CText::of(c"gate_header");
    let gate = tables.reader();
    if gate.tick() != tick || gate.game_bits() != game || gate.real_bits() != real || gate.slot() != slot {
        return false;
    }
    let mut portable = [0u8; PORTABLE_BYTES];
    *why = CText::of(c"portable_digest");
    if !is_quick && (!portables_digest::portable(gate, &mut portable) || portable != *tables.portable_room())
    {
        return false;
    }
    *why = CText::of(c"ok");
    true
}

/// Optional recycling records contain a length and the smallest zero-padded sequence of 16-byte records.
fn recycle_shape(payload: &[u8]) -> bool {
    if payload.len() < 16 || !payload.len().is_multiple_of(16) {
        return false;
    }
    let length = word64(payload, 0);
    if length < 4 || length > (payload.len() - 8) as u64 {
        return false;
    }
    let padding = &payload[8 + length as usize..];
    padding.len() < 16 && padding.iter().all(|&b| b == 0)
}

/// Optional ADAPT section holds exactly one valid protocol-4/5 adaptive + dynamic tick-rate snapshot.
fn adapt_shape(records: &[super::records::AdaptRecord]) -> bool {
    if records.len() != 1 {
        return false;
    }
    let a = &records[0];
    if (a.protocol_version != 4 && a.protocol_version != 5) || (a.flags & !0xf) != 0 || a.follows > 1 {
        return false;
    }
    if a.protocol_version == 5 {
        return (1..=24).contains(&a.kmax)
            && (1..=1_000_000).contains(&a.epoch)
            && (1..=a.kmax + 1).contains(&a.lag)
            && a.k == a.lag - 1
            && (1..=30).contains(&a.pilot_delay)
            && (20..=120).contains(&a.tick_hz);
    }
    true
}

#[cfg(test)]
mod recycle_tests {
    /// Accept only the shortest zero padding for the saved recycling state.
    #[test]
    fn require_minimal_zero_padding() {
        let mut records = [0; 32];
        records[0] = 4;
        assert!(super::recycle_shape(&records[..16]));
        assert!(!super::recycle_shape(&records));
        records[0] = 9;
        assert!(!super::recycle_shape(&records[..16]));
        assert!(super::recycle_shape(&records));
        records[31] = 1;
        assert!(!super::recycle_shape(&records));
    }

    #[test]
    fn validate_adapt_section_shape() {
        use super::super::records::AdaptRecord;
        let ok5 = AdaptRecord {
            entry_start: 100,
            cursor: 105,
            tick_rate_epoch: 2,
            tick_rate_start: 60,
            protocol_version: 5,
            kmax: 8,
            epoch: 3,
            k: 4,
            lag: 5,
            pilot_delay: 6,
            dropped_mask: 0,
            follows: 1,
            tick_hz: 60,
            flags: 0x3,
        };
        assert!(super::adapt_shape(&[ok5]));
        assert!(!super::adapt_shape(&[]));
        assert!(!super::adapt_shape(&[ok5, ok5]));
        assert!(!super::adapt_shape(&[AdaptRecord { k: 3, ..ok5 }])); // k != lag - 1
        assert!(!super::adapt_shape(&[AdaptRecord { epoch: 0, ..ok5 }]));
        assert!(!super::adapt_shape(&[AdaptRecord { lag: 10, k: 9, ..ok5 }])); // lag > kmax + 1
        assert!(!super::adapt_shape(&[AdaptRecord { pilot_delay: 31, ..ok5 }]));
        assert!(!super::adapt_shape(&[AdaptRecord { tick_hz: 10, ..ok5 }]));
        assert!(!super::adapt_shape(&[AdaptRecord { flags: 0x10, ..ok5 }]));
        assert!(!super::adapt_shape(&[AdaptRecord { protocol_version: 3, ..ok5 }]));
        let ok4 = AdaptRecord { protocol_version: 4, epoch: 0, pilot_delay: 0, flags: 0x2, ..ok5 };
        assert!(super::adapt_shape(&[ok4]));
    }
}
