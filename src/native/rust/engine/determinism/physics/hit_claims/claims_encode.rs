//! The hits payload, one claim's bytes in its first form, a projectile's portable key.
use super::c_api::lockstep_seed;
use super::types::{
    CLAIM_BYTES, CLAIM_VERSION, CLAIMS_MAX, CLAIMS_OLD_MAX, Claim, INCOMING, LOT_CLAIM, LOT_HEAD, LOT_SPREAD, LOT_TARGET,
    LOT_VERSION, OUTGOING, PROJECTILE_DOMAIN,
};

/// A projectile's portable key: the same on every client.
pub fn projectile_key(tick: u64, shooter: u64, weapon: u32, ordinal: u32) -> u64 {
    lockstep_seed(PROJECTILE_DOMAIN, tick, shooter, u64::from(weapon), u64::from(ordinal), 0) | 1
}

/// A claim as the 26 bytes of the first form.
pub fn claim_encode(claim: &Claim, out: &mut [u8; CLAIM_BYTES]) {
    out.fill(0);
    out[0] = (CLAIM_VERSION << 4 | claim.kind) as u8;
    out[1] = claim.flags as u8;
    out[2] = claim.observe16 as u8;
    out[3] = (claim.observe16 >> 8) as u8;
    for i in 0..8 {
        out[4 + i] = (claim.projectile >> (8 * i)) as u8;
        out[12 + i] = (claim.target >> (8 * i)) as u8;
    }
    for i in 0..3 {
        let v = claim.point[i] as u16;
        out[20 + 2 * i] = v as u8;
        out[21 + 2 * i] = (v >> 8) as u8;
    }
}

/// A claim from its wire bytes; `claim` is cleared first and holds what was read when the answer is false.
pub fn claim_decode(bytes: &[u8; CLAIM_BYTES], claim: &mut Claim) -> bool {
    *claim = Claim::default();
    let kind = u32::from(bytes[0] & 15);
    if u32::from(bytes[0] >> 4) != CLAIM_VERSION || (kind != INCOMING && kind != OUTGOING) || bytes[1] != 0 {
        return false;
    }
    claim.kind = kind;
    claim.observe16 = u16::from(bytes[2]) | u16::from(bytes[3]) << 8;
    for i in 0..8 {
        claim.projectile |= u64::from(bytes[4 + i]) << (8 * i);
        claim.target |= u64::from(bytes[12 + i]) << (8 * i);
    }
    for i in 0..3 {
        claim.point[i] = (u16::from(bytes[20 + 2 * i]) | u16::from(bytes[21 + 2 * i]) << 8) as i16;
        if claim.point[i] == i16::MIN {
            return false;
        }
    }
    claim.projectile != 0 && claim.target != 0
}

/// What the first hits have in common as far as they go into one lot.
struct Lot {
    /// The ships and parts they name, in the order in which they do.
    targets: [u64; CLAIMS_MAX],
    /// How many of these.
    named: usize,
    /// Which of them each hit names.
    which: [u8; CLAIMS_MAX],
    /// How many hits.
    count: usize,
    /// The oldest hit's ticks after the first one (0 or less).
    oldest: i32,
}

/// The bytes of a lot.
pub const fn lot_size(named: usize, count: usize) -> usize {
    LOT_HEAD + named * LOT_TARGET + count * LOT_CLAIM
}

/// As many of the first `claims` as go into one lot of `capacity` bytes.
fn gather(claims: &[Claim], capacity: usize) -> Lot {
    let mut lot = Lot { targets: [0; CLAIMS_MAX], named: 0, which: [0; CLAIMS_MAX], count: 0, oldest: 0 };
    let mut newest = 0;
    for (i, claim) in claims.iter().take(CLAIMS_MAX).enumerate() {
        let at = i32::from(claim.observe16.wrapping_sub(claims[0].observe16) as i16);
        let (oldest, last) = (lot.oldest.min(at), newest.max(at));
        let known = lot.targets[..lot.named].iter().position(|t| *t == claim.target).unwrap_or(lot.named);
        let named = lot.named.max(known + 1);
        if last - oldest > LOT_SPREAD || lot_size(named, i + 1) > capacity {
            break;
        }
        lot.targets[known] = claim.target;
        lot.which[i] = known as u8;
        (lot.named, lot.count, lot.oldest) = (named, i + 1, oldest);
        newest = last;
    }
    lot
}

/// How many of the first `claims` go into `capacity` bytes together.
pub fn payload_fit(claims: &[Claim], capacity: usize) -> usize {
    gather(claims, capacity).count
}

/// Encode only if all of the claims fit.
pub fn payload_encode(claims: &[Claim], out: &mut [u8]) -> usize {
    if claims.is_empty() || claims.len() > CLAIMS_MAX {
        return 0;
    }
    let lot = gather(claims, out.len());
    if lot.count != claims.len() {
        return 0;
    }
    let first = claims[0].observe16.wrapping_add(lot.oldest as u16);
    out[0] = lot.count as u8;
    out[1] = LOT_VERSION << 4 | lot.named as u8;
    out[2..4].copy_from_slice(&first.to_le_bytes());
    for (k, target) in lot.targets[..lot.named].iter().enumerate() {
        let at = lot_size(k, 0);
        out[at..at + LOT_TARGET].copy_from_slice(&target.to_le_bytes());
    }
    for (n, claim) in claims.iter().enumerate() {
        let at = lot_size(lot.named, n);
        let after = claim.observe16.wrapping_sub(first);
        let word = after | u16::from(lot.which[n]) << 5 | u16::from(claim.kind == OUTGOING) << 9;
        out[at..at + 2].copy_from_slice(&word.to_le_bytes());
        out[at + 2..at + 10].copy_from_slice(&claim.projectile.to_le_bytes());
        for (i, v) in claim.point.iter().enumerate() {
            out[at + 10 + 2 * i..at + 12 + 2 * i].copy_from_slice(&v.to_le_bytes());
        }
    }
    lot_size(lot.named, claims.len())
}

/// Eight little-endian bytes at `at`; the caller has checked the length.
fn word64(bytes: &[u8], at: usize) -> u64 {
    (0..8).fold(0, |v, i| v | u64::from(bytes[at + i]) << (8 * i))
}

/// Whether the projectile of claim `i` stands in none before it.
fn once(claims: &[Claim], i: usize) -> bool {
    claims[..i].iter().all(|c| c.projectile != claims[i].projectile)
}

/// A lot has one encoding: its targets once each, in the order in which the hits name them, its oldest hit at 0 ticks.
fn lot_decode(section: &[u8], claims: &mut [Claim]) -> Option<u32> {
    let (count, named) = (usize::from(section[0]), usize::from(section[1] & 15));
    if count > CLAIMS_MAX
        || !(1..=count).contains(&named)
        || section.len() != lot_size(named, count)
        || claims.len() < count
    {
        return None;
    }
    let first = u16::from(section[2]) | u16::from(section[3]) << 8;
    let mut targets = [0u64; CLAIMS_MAX];
    for k in 0..named {
        let target = word64(section, lot_size(k, 0));
        if target == 0 || targets[..k].contains(&target) {
            return None;
        }
        targets[k] = target;
    }
    let (mut seen, mut oldest) = (0, u16::MAX);
    for n in 0..count {
        let at = lot_size(named, n);
        let word = u16::from(section[at]) | u16::from(section[at + 1]) << 8;
        let (after, which) = (word & 31, usize::from(word >> 5 & 15));
        if word >> 10 != 0 || which > seen || which >= named {
            return None;
        }
        seen += usize::from(which == seen);
        oldest = oldest.min(after);
        let mut claim = Claim {
            kind: if word >> 9 != 0 { OUTGOING } else { INCOMING },
            observe16: first.wrapping_add(after),
            projectile: word64(section, at + 2),
            target: targets[which],
            ..Claim::default()
        };
        for (i, v) in claim.point.iter_mut().enumerate() {
            *v = (u16::from(section[at + 10 + 2 * i]) | u16::from(section[at + 11 + 2 * i]) << 8) as i16;
        }
        claims[n] = claim;
        if claim.point.contains(&i16::MIN) || claim.projectile == 0 || !once(claims, n) {
            return None;
        }
    }
    (seen == named && oldest == 0).then_some(count as u32)
}

/// Decode distinct projectile claims, leaving any partial result in place on failure.
pub fn payload_decode(section: &[u8], claims: &mut [Claim]) -> Option<u32> {
    let (count, form) = (usize::from(*section.first()?), *section.get(1)?);
    if count == 0 {
        return None;
    }
    if form >> 4 == LOT_VERSION {
        return if section.len() < LOT_HEAD { None } else { lot_decode(section, claims) };
    }
    if count > CLAIMS_OLD_MAX || section.len() != 1 + count * CLAIM_BYTES || claims.len() < count {
        return None;
    }
    for i in 0..count {
        let at = 1 + i * CLAIM_BYTES;
        let bytes = <&[u8; CLAIM_BYTES]>::try_from(&section[at..at + CLAIM_BYTES]).ok()?;
        if !claim_decode(bytes, &mut claims[i]) || !once(claims, i) {
            return None;
        }
    }
    Some(count as u32)
}
