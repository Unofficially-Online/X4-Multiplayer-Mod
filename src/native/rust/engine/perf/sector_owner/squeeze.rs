//! What `pack` leaves, made smaller once more: `pack` names what stood there before, but each of its own bytes still goes with
//! eight bits. Here one that comes often gets a short code and a rare one a long one (Huffman's codes, as canonical ones: the
//! lengths alone say them all).
//! Bytes that are alike have codes of their own: the steps, what a count goes on with, how far back, and the new bytes by their
//! place in the piece. Most of these are of numbers of four or eight bytes, whose first byte is noise and whose last is nearly
//! always one of a few.
//! The form: the first byte of every piece says whether what `pack` left comes as it is (`PLAIN`) or so (`CODED`). Then, in
//! `CODED`, how many bytes that was, seven bits a byte, and a sum of them, four bytes; the codes of each kind; and the bytes
//! of what `pack` left, in order, each as its code, the highest bit first. The codes of a kind: two bits, as those of the
//! kind before (`SAME`), all of eight bits (`FLAT`) or its own (`OWN`): the length of each byte's code in half a byte, with
//! words for a length that goes on.
//! Whatever comes is read to its end or refused: a code is looked up in a table that is full, each gives one byte, and there
//! is room for as many as were said.
use core::array::from_fn;

use super::pack::{MORE, SHORTEST};
use super::values::Reader;

/// The first byte of a piece whose others are what `pack` left. What `pack` leaves without a base never begins with this or the
/// next one, for something is new before anything repeats: its first byte is 0 or above 15. And `unpack` refuses both, for
/// nothing stands before the beginning. So a PC that does not know this form, or sends without it, is found out at once.
pub(super) const PLAIN: u8 = 1;
/// The first byte of one in codes.
pub(super) const CODED: u8 = 2;

/// Bits of a code, at most.
const BITS: usize = 11;
/// Bytes there are.
const BYTES: usize = 256;

/// The kinds of bytes: a step,
const STEP: usize = 0;
/// what a count goes on with,
const COUNT: usize = 1;
/// the first byte of how far back,
const NEAR: usize = 2;
/// its others,
const FAR: usize = 3;
/// and the new ones, by their place in the piece,
const NEW: usize = 4;
/// of so many.
const PLACES: usize = 4;
/// All of them.
const KINDS: usize = NEW + PLACES;

/// Two bits before the codes of a kind: they are those of the kind before,
const SAME: u32 = 0;
/// all have eight bits,
const FLAT: u32 = 1;
/// or their lengths follow.
const OWN: u32 = 2;

/// Half a byte among the lengths: so many more as the one before, and how many more than `LEAST` says the next half.
const AGAIN: u32 = 12;
/// The same of bytes that have no code.
const NONE: u32 = 13;
/// The same of many, and a whole byte says how many more than `MANY`.
const NONE_LONG: u32 = 14;
/// No other byte has a code.
const NO_MORE: u32 = 15;
/// See `AGAIN`.
const LEAST: usize = 3;
/// See `NONE_LONG`.
const MANY: usize = LEAST + 16;

/// Bytes `squeeze` saves at least, or the piece goes as it is.
const SAVES: usize = 8;

/// The codes of a kind as they are looked up: a byte and, from bit 8 on, the bits of its code, for each `BITS` bits that may
/// come next.
type Table = [u16; 1 << BITS];
/// Those of all kinds, one behind the other.
pub(super) type Tables = [u16; KINDS << BITS];

/// The sum of what `pack` left: what does not come out as it was is refused.
fn sum_of(bytes: &[u8]) -> u32 {
    const WORD: usize = size_of::<u64>();
    let mix = |sum: u64, word: u64| (sum ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    let words = bytes.chunks_exact(WORD);
    let mut last = [0; WORD];
    last[..words.remainder().len()].copy_from_slice(words.remainder());
    let sum = words.fold(bytes.len() as u64, |sum, word| {
        word.first_chunk().map_or(sum, |word| mix(sum, u64::from_le_bytes(*word)))
    });
    let sum = mix(mix(sum, u64::from_le_bytes(last)), 0);
    (sum ^ sum >> 32) as u32
}

/// What a count of `half` a byte goes on with, next in `from`.
fn goes_on<'a>(from: &mut Reader<'a>, half: usize) -> Option<&'a [u8]> {
    let bytes = if half == MORE { from.0.iter().position(|&more| more < u8::MAX)? + 1 } else { 0 };
    from.bytes(bytes)
}

/// The count of `half` a byte that goes on so.
fn count(half: usize, on: &[u8]) -> usize {
    on.iter().fold(half, |count, &more| count + usize::from(more))
}

/// Tell `each` what `pack` left in `from`, in order: the kind of some bytes, they, and for new ones the place of the first in
/// the piece. None: it is no such form, or `each` wants no more.
#[inline(always)]
fn walk(from: &[u8], mut each: impl FnMut(usize, &[u8], usize) -> Option<()>) -> Option<()> {
    let mut from = Reader(from);
    let mut place = 0;
    loop {
        let own = from.bytes(1)?;
        each(STEP, own, 0)?;
        let step = usize::from(own[0]);
        let on = goes_on(&mut from, step >> 4)?;
        each(COUNT, on, 0)?;
        let new = from.bytes(count(step >> 4, on))?;
        each(NEW, new, place)?;
        if from.0.is_empty() {
            return Some(());
        }
        let back = from.0.iter().position(|&more| more < 0x80)? + 1;
        let (near, others) = from.bytes(back)?.split_at(1);
        each(NEAR, near, 0)?;
        each(FAR, others, 0)?;
        let on = goes_on(&mut from, step & MORE)?;
        each(COUNT, on, 0)?;
        place += new.len() + SHORTEST + count(step & MORE, on);
    }
}

/// The bits there are, highest first, as they are written.
struct Writer<'a> {
    /// The room.
    out: &'a mut [u8],
    /// Whole bytes written.
    used: usize,
    /// Bits that are not yet, from the highest on,
    held: u64,
    /// so many.
    count: u32,
}

impl Writer<'_> {
    /// The code `own` (`codes`) next: at most five of them between two calls of `flush`.
    #[inline(always)]
    fn add(&mut self, own: u32) {
        self.held |= (u64::from(own & !31) << 32) >> self.count;
        self.count += own & 31;
    }

    /// The whole bytes go out; None: no room.
    #[inline(always)]
    fn flush(&mut self) -> Option<()> {
        *self.out.get_mut(self.used..)?.first_chunk_mut()? = self.held.to_be_bytes();
        let whole = self.count >> 3;
        self.used += whole as usize;
        self.held <<= whole * 8;
        self.count &= 7;
        Some(())
    }

    /// The lowest `bits` of `value`, sixteen at most.
    fn bits(&mut self, value: u32, bits: u32) -> Option<()> {
        self.add(value << (32 - bits) | bits);
        self.flush()
    }
}

/// The bits there are, highest first, as they are read.
struct Source<'a> {
    /// Where they are,
    from: &'a [u8],
    /// and the first byte not taken yet.
    at: usize,
    /// Bits taken, from the highest on; what stands behind them is right, or 0.
    held: u64,
    /// So many.
    count: u32,
}

impl Source<'_> {
    /// At least 56 bits are held: zeros behind the last.
    #[inline(always)]
    fn fill(&mut self) {
        let next = self.from.get(self.at..).and_then(|rest| rest.first_chunk());
        let next = next.map_or_else(|| self.last(), |eight| u64::from_be_bytes(*eight));
        self.held |= next >> self.count;
        self.at += (63 - self.count as usize) >> 3;
        self.count |= 56;
    }

    /// Fewer than eight bytes are left: they, and zeros.
    #[cold]
    fn last(&self) -> u64 {
        let rest = self.from.get(self.at..).unwrap_or_default();
        let mut eight = [0; size_of::<u64>()];
        eight[..rest.len()].copy_from_slice(rest);
        u64::from_be_bytes(eight)
    }

    /// The next byte, by the codes of its kind: at most five of them between two calls of `fill`.
    #[inline(always)]
    fn byte(&mut self, table: &Table) -> u8 {
        let own = table[(self.held >> (u64::BITS as usize - BITS)) as usize];
        let bits = u32::from(own >> 8);
        self.held <<= bits;
        self.count -= bits;
        own as u8
    }

    /// The next `bits`, sixteen at most.
    fn bits(&mut self, bits: u32) -> u32 {
        self.fill();
        let value = (self.held >> (u64::BITS - bits)) as u32;
        self.held <<= bits;
        self.count -= bits;
        value
    }

    /// Every bit is read, and those that fill the last byte are zeros.
    fn is_done(&self) -> bool {
        let read = self.at * 8 - self.count as usize;
        read.div_ceil(8) == self.from.len() && self.held == 0
    }
}

/// Where the codes of each length begin among all numbers of `BITS` bits. None: they are not all of these numbers, or more.
fn begins(lengths: &[u8; BYTES]) -> Option<[usize; BITS + 1]> {
    let mut many = [0; BITS + 1];
    for &length in lengths {
        *many.get_mut(usize::from(length))? += 1;
    }
    let (mut begins, mut next) = ([0; BITS + 1], 0);
    for (length, begin) in begins.iter_mut().enumerate().skip(1) {
        *begin = next;
        next += many[length] << (BITS - length);
    }
    (next == 1 << BITS).then_some(begins)
}

/// The code of each byte, from the highest bit on, and its bits in the lowest five; 0: it has none.
fn codes(lengths: &[u8; BYTES]) -> Option<[u32; BYTES]> {
    let mut begins = begins(lengths)?;
    let mut codes = [0; BYTES];
    for (code, &length) in codes.iter_mut().zip(lengths).filter(|(_, length)| **length > 0) {
        let begin = &mut begins[usize::from(length)];
        *code = (*begin as u32) << (u32::BITS as usize - BITS) | u32::from(length);
        *begin += 1 << (BITS - usize::from(length));
    }
    Some(codes)
}

/// The same codes as they are looked up (`Tables`).
fn look_up(lengths: &[u8; BYTES], table: &mut [u16]) -> Option<()> {
    let mut begins = begins(lengths)?;
    for (byte, &length) in lengths.iter().enumerate().filter(|(_, length)| **length > 0) {
        let begin = &mut begins[usize::from(length)];
        let end = *begin + (1 << (BITS - usize::from(length)));
        table.get_mut(*begin..end)?.fill(byte as u16 | u16::from(length) << 8);
        *begin = end;
    }
    Some(())
}

/// The lengths of the shortest codes for bytes that come so often, none longer than `BITS`.
fn lengths_of(counts: &[u32; BYTES]) -> [u8; BYTES] {
    /// Bytes and pairs of them.
    const NODES: usize = 2 * BYTES;
    let mut lengths = [0; BYTES];
    let mut sorted = [0u64; BYTES];
    let mut there = 0;
    for (byte, &count) in counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        sorted[there] = u64::from(count) << 8 | byte as u64;
        there += 1;
    }
    if there < 2 {
        // One alone gets a second beside it: a code of no bits says nothing.
        let only = sorted[0] as u8;
        lengths[usize::from(only)] = 1;
        lengths[usize::from(only ^ 1)] = 1;
        return lengths;
    }
    let sorted = &mut sorted[..there];
    sorted.sort_unstable();
    // The two lightest become a pair, again and again; pairs are made in the order of their weight.
    let (mut weights, mut parents) = ([0u32; NODES], [0u16; NODES]);
    weights.iter_mut().zip(&*sorted).for_each(|(weight, own)| *weight = (own >> 8) as u32);
    let (mut byte, mut pair) = (0, there);
    let root = 2 * there - 2;
    for made in there..=root {
        for _ in 0..2 {
            let next = if byte < there && (pair >= made || weights[byte] <= weights[pair]) {
                &mut byte
            } else {
                &mut pair
            };
            weights[made] += weights[*next];
            parents[*next] = made as u16;
            *next += 1;
        }
    }
    let (mut depths, mut many) = ([0u8; NODES], [0u32; BITS + 1]);
    for own in (0..root).rev() {
        depths[own] = depths[usize::from(parents[own])] + 1;
        if own < there {
            many[usize::from(depths[own]).min(BITS)] += 1;
        }
    }
    // What was cut to `BITS` takes too much: shorter ones get longer until all have room.
    let mut all: u32 = many.iter().enumerate().skip(1).map(|(length, &many)| many << (BITS - length)).sum();
    while all > 1 << BITS {
        let Some(shorter) = (1..BITS).rev().find(|&length| many[length] > 0) else { break };
        many[BITS] -= 1;
        many[shorter] -= 1;
        many[shorter + 1] += 2;
        all -= 1;
    }
    let mut lightest = sorted.iter();
    for length in (1..=BITS).rev() {
        for &own in lightest.by_ref().take(many[length] as usize) {
            lengths[usize::from(own as u8)] = length as u8;
        }
    }
    lengths
}

/// The logarithm to base 2 of 1 and so many 256ths, in 256ths.
const LOGS: [u16; BYTES] = {
    let mut logs = [0; BYTES];
    let mut of = 0;
    while of < BYTES {
        // Squared again and again: whenever it reaches 2 the next bit is set.
        let (mut own, mut bit) = (((BYTES + of) as u64) << 22, 128);
        while bit > 0 {
            own = (own * own) >> 30;
            if own >= 1 << 31 {
                own >>= 1;
                logs[of] += bit;
            }
            bit >>= 1;
        }
        of += 1;
    }
    logs
};

/// The logarithm to base 2, in 256ths, of a number above 0.
const fn log(own: u32) -> u64 {
    let zeros = own.leading_zeros();
    let part = (own << zeros >> 23) as usize % BYTES;
    ((31 - zeros) as u64) << 8 | LOGS[part] as u64
}

/// The bits that bytes which come so often take with codes of their own, a bit each at least, and the lengths of these.
/// Nearly: no code is made.
fn weighs(counts: &[u32; BYTES]) -> u64 {
    let all: u32 = counts.iter().sum();
    if all == 0 {
        return 0;
    }
    let whole = log(all);
    let (mut bits, mut there) = (0, 0);
    for &count in counts.iter().filter(|count| **count > 0) {
        bits += u64::from(count) * (whole - log(count)).max(log(2));
        there += 1;
    }
    (bits >> 8) + 4 * there + 16
}

/// The codes of every kind of bytes that come so often; they are written to `to`. None: no room, or they save nothing.
fn choose(counts: &[[u32; BYTES]; KINDS], to: &mut Writer<'_>) -> Option<[[u32; BYTES]; KINDS]> {
    // The best up to each kind: its bits, where its last codes begin, and whether these are flat.
    let mut best = [(u64::MAX, 0, false); KINDS + 1];
    best[0].0 = 0;
    for first in 0..KINDS {
        let (before, mut sum) = (best[first].0, [0; BYTES]);
        for last in first..KINDS {
            sum.iter_mut().zip(&counts[last]).for_each(|(sum, count)| *sum += count);
            let flat = 8 * sum.iter().map(|&count| u64::from(count)).sum::<u64>();
            let own = weighs(&sum);
            let bits = before + 2 + own.min(flat);
            if bits < best[last + 1].0 {
                best[last + 1] = (bits, first, flat <= own);
            }
        }
    }
    let mut begins = [None; KINDS];
    let mut end = KINDS;
    while end > 0 {
        let (_, first, is_flat) = best[end];
        begins[first] = Some((end, is_flat));
        end = first;
    }
    let mut all = [[0; BYTES]; KINDS];
    for kind in 0..KINDS {
        let Some((end, is_flat)) = begins[kind] else {
            to.bits(SAME, 2)?;
            all[kind] = all[kind - 1];
            continue;
        };
        let lengths = if is_flat {
            to.bits(FLAT, 2)?;
            [8; BYTES]
        } else {
            to.bits(OWN, 2)?;
            let mut sum = [0; BYTES];
            counts[kind..end]
                .iter()
                .flat_map(|own| own.iter().enumerate())
                .for_each(|(at, own)| sum[at] += own);
            let lengths = lengths_of(&sum);
            write_lengths(&lengths, to)?;
            lengths
        };
        all[kind] = codes(&lengths)?;
    }
    Some(all)
}

/// Write these `lengths`, see `AGAIN` and the others.
fn write_lengths(lengths: &[u8; BYTES], to: &mut Writer<'_>) -> Option<()> {
    let end = lengths.iter().rposition(|&length| length > 0).map_or(0, |last| last + 1);
    let (mut at, mut before) = (0, 0);
    while at < end {
        let own = lengths[at];
        let alike = lengths[at..end].iter().take_while(|&&length| length == own).count();
        if own == 0 && alike >= MANY {
            to.bits(NONE_LONG << 8 | (alike - MANY) as u32, 12)?;
            at += alike;
        } else if (own == 0 || own == before) && alike >= LEAST {
            let more = alike.min(MANY - 1);
            to.bits(if own == 0 { NONE } else { AGAIN } << 4 | (more - LEAST) as u32, 8)?;
            at += more;
        } else {
            to.bits(own.into(), 4)?;
            at += 1;
        }
        if own > 0 {
            before = own;
        }
    }
    if end < BYTES { to.bits(NO_MORE, 4) } else { Some(()) }
}

/// Read what `write_lengths` wrote; None: it is no such thing.
fn read_lengths(from: &mut Source<'_>) -> Option<[u8; BYTES]> {
    let mut lengths = [0; BYTES];
    let (mut at, mut before) = (0, 0);
    while at < BYTES {
        let (own, many) = match from.bits(4) {
            AGAIN => (before, LEAST + from.bits(4) as usize),
            NONE => (0, LEAST + from.bits(4) as usize),
            NONE_LONG => (0, MANY + from.bits(8) as usize),
            NO_MORE => break,
            own => (own as u8, 1),
        };
        lengths.get_mut(at..at + many)?.fill(own);
        at += many;
        if own > 0 {
            before = own;
        }
    }
    Some(lengths)
}

/// What `pack` left in `from` in codes into `out`, as it goes; its bytes, None: it is hardly smaller so, or no such form.
pub(super) fn squeeze(from: &[u8], out: &mut [u8]) -> Option<usize> {
    let out = out.get_mut(..from.len().checked_sub(SAVES)?)?;
    let mut counts = [[0; BYTES]; KINDS];
    walk(from, |kind, bytes, place| {
        for (at, &byte) in bytes.iter().enumerate() {
            let kind = if kind == NEW { NEW + (place + at) % PLACES } else { kind };
            counts[kind][usize::from(byte)] += 1;
        }
        Some(())
    })?;
    let mut to = Writer { out, used: 0, held: 0, count: 0 };
    to.bits(CODED.into(), 8)?;
    let mut length = u32::try_from(from.len()).ok()?;
    while length > 0x7f {
        to.bits(length & 0x7f | 0x80, 8)?;
        length >>= 7;
    }
    to.bits(length, 8)?;
    let sum = sum_of(from);
    to.bits(sum >> 16, 16)?;
    to.bits(sum & 0xffff, 16)?;
    let codes = choose(&counts, &mut to)?;
    // At most five codes wait in `to` at any time: a step's, three or four new ones, and how far back.
    walk(from, |kind, bytes, place| {
        match kind {
            STEP => to.add(codes[STEP][usize::from(bytes[0])]),
            NEW => {
                let own: [_; PLACES] = from_fn(|at| &codes[NEW + (place + at) % PLACES]);
                let (fours, others) = bytes.as_chunks::<PLACES>();
                for four in fours {
                    four.iter().zip(own).for_each(|(&byte, own)| to.add(own[usize::from(byte)]));
                    to.flush()?;
                }
                others.iter().zip(own).for_each(|(&byte, own)| to.add(own[usize::from(byte)]));
            }
            _ => {
                if kind == COUNT && !bytes.is_empty() {
                    to.flush()?;
                }
                for &byte in bytes {
                    to.add(codes[kind][usize::from(byte)]);
                    to.flush()?;
                }
            }
        }
        Some(())
    })?;
    to.flush()?;
    Some(to.used + usize::from(to.count > 0))
}

/// What is written as it comes out of its codes.
struct Came<'a> {
    /// The room: just so much as was said.
    out: &'a mut [u8],
    /// Bytes written.
    used: usize,
}

impl Came<'_> {
    /// The next one; None: that is more than was said.
    #[inline(always)]
    fn byte(&mut self, byte: u8) -> Option<u8> {
        *self.out.get_mut(self.used)? = byte;
        self.used += 1;
        Some(byte)
    }

    /// The count of `half` a byte, with what it goes on with, next in `from`; None: more than was said.
    #[inline(always)]
    fn count(&mut self, from: &mut Source<'_>, table: &Table, half: usize) -> Option<usize> {
        let mut count = half;
        if half == MORE {
            loop {
                from.fill();
                let more = self.byte(from.byte(table))?;
                count += usize::from(more);
                if more < u8::MAX {
                    break;
                }
            }
            from.fill();
        }
        Some(count)
    }
}

/// What `pack` left, from its codes in `from`, without the first byte, into `out`; its bytes, None: it is no such form, or has
/// no room.
fn open(from: &[u8], tables: &mut Tables, out: &mut [u8]) -> Option<usize> {
    let most = 8 * from.len();
    let mut from = Source { from, at: 0, held: 0, count: 0 };
    let (mut length, mut bits) = (0, 0);
    loop {
        let more = from.bits(8);
        length |= (more as usize & 0x7f) << bits;
        bits += 7;
        if more < 0x80 {
            break;
        }
        if bits > 28 {
            return None;
        }
    }
    let sum = from.bits(16) << 16 | from.bits(16);
    // A code has a bit at least.
    let out = out.get_mut(..length).filter(|_| length <= most)?;
    for kind in 0..KINDS {
        let (before, table) = tables.split_at_mut(kind << BITS);
        let table = table.get_mut(..1 << BITS)?;
        match from.bits(2) {
            SAME => table.copy_from_slice(before.get(before.len().checked_sub(1 << BITS)?..)?),
            FLAT => look_up(&[8; BYTES], table)?,
            OWN => look_up(&read_lengths(&mut from)?, table)?,
            _ => return None,
        }
    }
    let tables: &[Table; KINDS] = tables.as_chunks().0.first_chunk()?;
    let mut came = Came { out, used: 0 };
    let mut place = 0;
    loop {
        // 56 bits are enough for a step, three or four new ones, and how far back.
        from.fill();
        let step = usize::from(came.byte(from.byte(&tables[STEP]))?);
        let new = came.count(&mut from, &tables[COUNT], step >> 4)?;
        let own: [_; PLACES] = from_fn(|at| &tables[NEW + (place + at) % PLACES]);
        let (fours, others) = came.out.get_mut(came.used..)?.get_mut(..new)?.as_chunks_mut::<PLACES>();
        for four in fours {
            four.iter_mut().zip(own).for_each(|(byte, own)| *byte = from.byte(own));
            from.fill();
        }
        others.iter_mut().zip(own).for_each(|(byte, own)| *byte = from.byte(own));
        came.used += new;
        if came.used == length {
            break;
        }
        let mut back = came.byte(from.byte(&tables[NEAR]))?;
        while back > 0x7f {
            from.fill();
            back = came.byte(from.byte(&tables[FAR]))?;
        }
        place += new + SHORTEST + came.count(&mut from, &tables[COUNT], step & MORE)?;
    }
    (from.is_done() && sum_of(came.out) == sum).then_some(length)
}

/// A piece as it goes: in codes, which stand in `out`, or as it is, in `from`: a byte for `PLAIN`, and behind it what `pack`
/// left. `has_codes`: see `pieces::CODES_SWITCH`.
pub(super) fn sent<'a>(from: &'a mut [u8], out: &'a mut [u8], has_codes: bool) -> Option<&'a [u8]> {
    let (mark, packed) = from.split_first_mut()?;
    match has_codes.then(|| squeeze(packed, out)).flatten() {
        Some(bytes) => out.get(..bytes),
        None => {
            *mark = PLAIN;
            Some(from)
        }
    }
}

/// What `pack` left of the piece `from`, as it came; codes are read into `room`. None: it is no piece of this form, or
/// broken.
pub(super) fn opened<'a>(from: &'a [u8], tables: &mut Tables, room: &'a mut [u8]) -> Option<&'a [u8]> {
    match from.split_first()? {
        (&PLAIN, packed) => Some(packed),
        (&CODED, codes) => {
            let bytes = open(codes, tables, room)?;
            room.get(..bytes)
        }
        _ => None,
    }
}
