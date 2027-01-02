//! A piece made smaller for the way through the net: what stood in it before is named by its place and its length. X4's
//! ships in one sector are much alike, so three of four bytes go (MEASURED on ten carries of a busy sector).
//! What both sides have already (`Base`) stands before it, as if it were its beginning: so the last turn of a sector says little
//! more than what it has otherwise than the first one.
//! The form: a step is a byte with two counts of four bits, how many new bytes and how many repeated ones beyond
//! `SHORTEST`; a count of 15 goes on in the next bytes, up to the first below 255; the new bytes; how far back the repeated
//! ones begin, seven bits a byte, the lowest first, and 0 for as far as the last time. The last step has new bytes alone.
use super::values::Reader;

/// Bytes repeated at least: fewer cost more than they save.
pub(super) const SHORTEST: usize = 4;
/// A repeat saves so many bytes at least, beside those that say how far back it is.
const SAVES: usize = 2;
/// One so long is good enough: nobody looks for a longer one.
const ENOUGH: usize = 32;
/// A count in half a byte that goes on in the next bytes.
pub(super) const MORE: usize = 15;
/// Bits of a place in `Heads`.
const HEAD_BITS: u32 = 13;
/// The same for `BaseHeads`.
const BASE_BITS: u32 = 16;
/// Every so many bytes of a base have a place there.
const BASE_STEP: usize = 4;
/// One step further for so many bytes without a repeat, as a power of two: what does not repeat goes by quickly.
const HURRY: usize = 6;

/// Where four bytes with this number stood last, plus one; 0: nowhere.
pub(super) type Heads = [u32; 1 << HEAD_BITS];
/// The same for a base (`index`).
pub(super) type BaseHeads = [u32; 1 << BASE_BITS];

/// What both sides have.
#[derive(Clone, Copy)]
pub(super) struct Base<'a> {
    /// It,
    pub(super) bytes: &'a [u8],
    /// and what `index` found in it.
    pub(super) heads: &'a BaseHeads,
}

/// The four bytes at `at`.
fn four(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..)?.first_chunk().map(|own| u32::from_le_bytes(*own))
}

/// The place of these four bytes in a table of so many bits.
const fn head(own: u32, bits: u32) -> usize {
    (own.wrapping_mul(0x9e37_79b1) >> (u32::BITS - bits)) as usize
}

/// Note where what stands behind the first `from` bytes of a base is.
pub(super) fn index(bytes: &[u8], from: usize, heads: &mut BaseHeads) {
    for at in (from.next_multiple_of(BASE_STEP)..bytes.len()).step_by(BASE_STEP) {
        if let Some(own) = four(bytes, at) {
            heads[head(own, BASE_BITS)] = at as u32 + 1;
        }
    }
}

/// How many bytes `then` and `now` begin with alike.
fn alike(then: &[u8], now: &[u8]) -> usize {
    const LONG: usize = size_of::<u64>();
    let longs = then.chunks_exact(LONG).zip(now.chunks_exact(LONG));
    let whole = LONG * longs.take_while(|(then, now)| then == now).count();
    whole + then[whole..].iter().zip(&now[whole..]).take_while(|(then, now)| then == now).count()
}

/// What stands `back` bytes before the byte `at` of `from`, up to the end of what it is in: `base`, or `from` itself.
fn before<'a>(base: &'a [u8], from: &'a [u8], at: usize, back: usize) -> &'a [u8] {
    match at.checked_sub(back) {
        Some(then) => &from[then..],
        None => (base.len() + at).checked_sub(back).map_or(&[], |then| &base[then..]),
    }
}

/// Bytes that say how far `back`.
const fn long(back: usize) -> usize {
    (usize::BITS - back.leading_zeros()).div_ceil(7) as usize
}

/// What is written.
struct Writer<'a> {
    /// The room.
    out: &'a mut [u8],
    /// Bytes written.
    used: usize,
}

impl Writer<'_> {
    /// `bytes` next; None: no room.
    fn bytes(&mut self, bytes: &[u8]) -> Option<()> {
        self.out.get_mut(self.used..)?.get_mut(..bytes.len())?.copy_from_slice(bytes);
        self.used += bytes.len();
        Some(())
    }

    /// What of `count` had no room in half a byte.
    fn rest(&mut self, count: usize) -> Option<()> {
        let Some(mut left) = count.checked_sub(MORE) else {
            return Some(());
        };
        while left >= 255 {
            self.bytes(&[255])?;
            left -= 255;
        }
        self.bytes(&[left as u8])
    }

    /// A step: `new` bytes, then so many from so far back.
    fn step(&mut self, new: &[u8], again: Option<(usize, usize)>) -> Option<()> {
        let more = again.map_or(0, |(_, count)| count - SHORTEST);
        self.bytes(&[(new.len().min(MORE) << 4 | more.min(MORE)) as u8])?;
        self.rest(new.len())?;
        self.bytes(new)?;
        if let Some((mut back, _)) = again {
            while back > 0x7f {
                self.bytes(&[back as u8 | 0x80])?;
                back >>= 7;
            }
            self.bytes(&[back as u8])?;
            self.rest(more)?;
        }
        Some(())
    }

    /// The other way: `count` bytes as they stand `back` before the next one, behind `base`; None: there are none, or no room.
    fn again(&mut self, base: &[u8], back: usize, count: usize) -> Option<()> {
        let end = self.used.checked_add(count)?;
        let out = self.out.get_mut(..end)?;
        match self.used.checked_sub(back) {
            Some(first) if back >= count => out.copy_within(first..first + count, self.used),
            // Byte by byte: it reaches into what it writes.
            Some(first) => (first..first + count).for_each(|at| out[at + back] = out[at]),
            None => {
                let first = (base.len() + self.used).checked_sub(back)?;
                out[self.used..].copy_from_slice(base.get(first..first + count)?);
            }
        }
        self.used = end;
        Some(())
    }
}

/// `from` made smaller into `out`, behind `base`, if there is one; its bytes, None: no room.
pub(super) fn pack(base: Option<Base<'_>>, from: &[u8], heads: &mut Heads, out: &mut [u8]) -> Option<usize> {
    heads.fill(0);
    let known = base.map_or(&[][..], |base| base.bytes);
    let mut writer = Writer { out, used: 0 };
    let (mut at, mut new, mut last) = (0, 0, 0);
    while let Some(own) = four(from, at) {
        let head_here = &mut heads[head(own, HEAD_BITS)];
        // How far back they stood last, and in the base; 0: nowhere.
        let here = (*head_here as usize).checked_sub(1).map_or(0, |then| at - then);
        *head_here = at as u32 + 1;
        let there = base.and_then(|base| (base.heads[head(own, BASE_BITS)] as usize).checked_sub(1));
        let there = there.map_or(0, |then| known.len() - then + at);
        let (mut back, mut same, mut saves) = (0, 0, SAVES - 1);
        for (far, cost) in [(last, 1), (here, long(here)), (there, long(there))] {
            if far == 0 || same >= ENOUGH {
                continue;
            }
            let more = alike(before(known, from, at, far), &from[at..]);
            if more >= SHORTEST && more > saves + cost {
                (back, same, saves) = (far, more, more - cost);
            }
        }
        if same == 0 {
            at += 1 + ((at - new) >> HURRY);
            continue;
        }
        // What stands before it and is the same goes along, but not from `from` on into the base.
        while at > new && at != back && before(known, from, at - 1, back).first() == from.get(at - 1) {
            at -= 1;
            same += 1;
        }
        writer.step(&from[new..at], Some((if back == last { 0 } else { back }, same)))?;
        last = back;
        at += same;
        new = at;
    }
    writer.step(&from[new..], None)?;
    Some(writer.used)
}

/// The count of which half a byte says `half`.
fn count(from: &mut Reader<'_>, half: usize) -> Option<usize> {
    let mut count = half;
    if half == MORE {
        loop {
            let more = from.bytes(1)?[0];
            count += usize::from(more);
            if more < u8::MAX {
                break;
            }
        }
    }
    Some(count)
}

/// How far back.
fn far(from: &mut Reader<'_>) -> Option<usize> {
    let (mut far, mut bits) = (0, 0);
    loop {
        let more = from.bytes(1)?[0];
        far |= usize::from(more & 0x7f).checked_shl(bits)?;
        if more < 0x80 {
            return Some(far);
        }
        bits += 7;
    }
}

/// What was packed in `from` behind `base` into `out`; its bytes, None: it is no such form, or has no room.
pub(super) fn unpack(base: &[u8], from: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut from = Reader(from);
    let mut writer = Writer { out, used: 0 };
    let mut last = 0;
    loop {
        let step = usize::from(from.bytes(1)?[0]);
        let new = count(&mut from, step >> 4)?;
        writer.bytes(from.bytes(new)?)?;
        if from.0.is_empty() {
            return Some(writer.used);
        }
        last = Some(far(&mut from)?).filter(|&back| back > 0).unwrap_or(last);
        let again = count(&mut from, step & MORE)? + SHORTEST;
        writer.again(base, Some(last).filter(|&back| back > 0)?, again)?;
    }
}
