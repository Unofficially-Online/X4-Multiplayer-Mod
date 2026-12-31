//! The package's bytes, byte for byte native_gate_join.py write_package: the portable digest into the GATE record
//! first; a 96-byte header (magic, version, section count, the step's tick and times, the join save's SHA-256 and
//! size, the slot, the flags); every section as a 48-byte head (kind, count, bytes, the payload's SHA-256) and its
//! payload; the SHA-256 of all of it last. The buffer grows on the C heap (C's join_buf: the callers free it).
//! A package that stays inside a running game (`build_own`) may have another magic, no digests and one quick sum last
//! (`perf/sector_owner/one_sum`).
use super::c_api::{PACKAGE_VERSION, PackageBuf, Part, PortableSha, SectionView, TablesOut, sections_count};
use super::portables_digest::{self, PORTABLE_BYTES};
use crate::perf::sector_owner::{less, one_sum};

/// The package's magic (C's "X4MPJN01").
const MAGIC: &[u8; 8] = b"X4MPJN01";

/// The magic of a package with a quick sum.
pub const OWN_MAGIC: &[u8; 8] = b"X4MPOS01";

/// The header's bytes (C's header[96]).
const HEADER_BYTES: usize = 96;

/// A section head's bytes: kind 4, count 4, bytes 8, SHA-256 32 (C's head[48]).
const SECTION_HEAD_BYTES: usize = 48;

/// The buffer's first room (C's 65536).
const FIRST_ROOM: usize = 65536;

/// The sections in the package's order (C's join_section calls; JOIN_SECTIONS(JOIN_PACKAGE_VERSION) of them).
pub const PACKAGE_SECTIONS: [Part; 102] = [
    Part::Gate,
    Part::Ids,
    Part::Wake,
    Part::Wakevec,
    Part::Mdheap,
    Part::Modules,
    Part::Ctx,
    Part::Lua,
    Part::Health,
    Part::Pose,
    Part::Shield,
    Part::Nav,
    Part::Attn,
    Part::Keys,
    Part::Path,
    Part::Region,
    Part::Flight,
    Part::Spline,
    Part::Agent,
    Part::Route,
    Part::Param,
    Part::Dock,
    Part::Steer,
    Part::Steerpt,
    Part::Solver,
    Part::Bullet,
    Part::Grav,
    Part::Gravc,
    Part::Gravs,
    Part::Splm,
    Part::Splme,
    Part::Splmseg,
    Part::Gravn,
    Part::Gravp,
    Part::Gravq,
    Part::Jobe,
    Part::Evqt,
    Part::Gravd,
    Part::Viewk,
    Part::Viewkc,
    Part::Viewf,
    Part::Viewp,
    Part::Shoot,
    Part::Attk,
    Part::Livef,
    Part::Spec,
    Part::Navc,
    Part::Jobs,
    Part::Gone,
    Part::Body,
    Part::Bupd,
    Part::Ldc,
    Part::Navt,
    Part::Nmesh,
    Part::Noct,
    Part::Agtt,
    Part::Agcb,
    Part::Pbnk,
    Part::Pend,
    Part::Gravb,
    Part::Viewl,
    Part::Ikv,
    Part::Rcnt,
    Part::Ecos,
    Part::Shpw,
    Part::Trdn,
    Part::Npca,
    Part::Jobg,
    Part::Code,
    Part::Engr,
    Part::Shgr,
    Part::Bnds,
    Part::Omgs,
    Part::Resv,
    Part::Pcsv,
    Part::Conn,
    Part::Warp,
    Part::Ares,
    Part::Lstn,
    Part::Undk,
    Part::Srcs,
    Part::Fobj,
    Part::Cuei,
    Part::Anis,
    Part::Anil,
    Part::Zref,
    Part::Sref,
    Part::Pmod,
    Part::Need,
    Part::Acct,
    Part::Kids,
    Part::Door,
    Part::Dron,
    Part::Refp,
    Part::Spwn,
    Part::Dkey,
    Part::Defr,
    Part::Bclk,
    Part::Hwcf,
    Part::Turt,
    Part::Smov,
    Part::Bayf,
];

/// C's join_put: `bytes` appended, the room doubled from 64 KiB until they fit; nothing once the heap refused (the
/// buffer then stays failed).
pub fn put(buf: PackageBuf, bytes: &[u8]) {
    if buf.failed() {
        return;
    }
    let (size, room) = (buf.size(), buf.room());
    if size + bytes.len() > room {
        let mut next = if room != 0 { room } else { FIRST_ROOM };
        while next < size + bytes.len() {
            next *= 2;
        }
        if !buf.grow(next) {
            buf.fail();
            return;
        }
    }
    buf.append(bytes);
}

/// C's join_section: the section's head (kind, count, bytes, the payload's SHA-256, zeros if it `is_quick`) and its
/// payload.
fn put_section(buf: PackageBuf, section: SectionView<'_>, is_quick: bool) {
    let SectionView { kind, count, bytes, payload } = section;
    let mut sha = [0u8; 32];
    if !is_quick {
        let mut digest = PortableSha::start();
        digest.update(payload);
        digest.finish(&mut sha);
    }
    let mut head = [0u8; SECTION_HEAD_BYTES];
    head[0..4].copy_from_slice(&kind.to_le_bytes());
    head[4..8].copy_from_slice(&count.to_le_bytes());
    head[8..16].copy_from_slice(&bytes.to_le_bytes());
    head[16..48].copy_from_slice(&sha);
    put(buf, &head);
    if bytes != 0 {
        put(buf, payload);
    }
}

/// C's join_package_build: the portable digest into `tables`' GATE record, then the package into `buf`; false when
/// the digest failed, the tables are of another version or the heap refused.
pub fn build(tables: TablesOut, buf: PackageBuf) -> bool {
    build_as(tables, buf, false)
}

/// The same for a package that only the other PCs of this game read, in these steps: with a quick sum when that is on.
pub fn build_own(tables: TablesOut, buf: PackageBuf) -> bool {
    build_as(tables, buf, less::has_quick_sums())
}

/// See `build`; `is_quick`: with one quick sum, and no digests.
fn build_as(tables: TablesOut, buf: PackageBuf, is_quick: bool) -> bool {
    if is_quick {
        *tables.portable_room() = [0; PORTABLE_BYTES];
    } else if !portables_digest::portable(tables.reader(), tables.portable_room()) {
        return false;
    }
    if tables.reader().version() != PACKAGE_VERSION {
        return false; // the world side table is part of every package this build writes
    }
    let gate = tables.reader();
    let mut header = [0u8; HEADER_BYTES];
    header[0..8].copy_from_slice(if is_quick { OWN_MAGIC } else { MAGIC });
    header[8..12].copy_from_slice(&PACKAGE_VERSION.to_le_bytes());
    let recycle = gate.section(Part::Rrcs);
    let motion = gate.section(Part::Viewm);
    let adapt = gate.section(Part::Adapt);
    let count = sections_count()
        + u32::from(recycle.count != 0)
        + u32::from(motion.count != 0)
        + u32::from(adapt.count != 0);
    header[12..16].copy_from_slice(&count.to_le_bytes());
    header[16..24].copy_from_slice(&gate.tick().to_le_bytes());
    header[24..32].copy_from_slice(&gate.game_bits().to_le_bytes());
    header[32..40].copy_from_slice(&gate.real_bits().to_le_bytes());
    header[40..72].copy_from_slice(gate.save_sha());
    header[72..80].copy_from_slice(&gate.save_bytes().to_le_bytes());
    header[80..84].copy_from_slice(&gate.slot().to_le_bytes());
    header[84..88].copy_from_slice(&gate.flags().to_le_bytes());
    // header[88..96]: C's zero
    put(buf, &header);
    for part in PACKAGE_SECTIONS {
        put_section(buf, gate.section(part), is_quick);
    }
    if recycle.count != 0 {
        put_section(buf, recycle, is_quick);
    }
    if motion.count != 0 {
        put_section(buf, motion, is_quick); // only with VIEWM
    }
    if adapt.count != 0 {
        put_section(buf, adapt, is_quick); // only with ADAPT
    }
    if is_quick && !buf.failed() {
        put(buf, &one_sum::made(buf.data()));
    } else if !buf.failed() {
        let mut sha = [0u8; 32];
        let mut digest = PortableSha::start();
        digest.update(buf.data());
        digest.finish(&mut sha);
        put(buf, &sha);
    }
    !buf.failed()
}
