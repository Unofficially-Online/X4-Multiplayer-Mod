//! The station plan record's version 2 (C's capture.h and decode.h version 2 parts; the byte-exact model and its
//! spec: tools/dev/plan_v2_model.py): varints, IDs as zigzag differences, the 24 axis rotations as one code, the
//! transform's masks, an entry up to its loadout and the loadouts a writer refers back to. Pure: the bytes go
//! through `Out` and `In` (ui_build's writer and reader, or a test's buffer).
use core::ffi::CStr;

use super::types::{F_LOADOUT, NONE, TRANSFORM_WORDS};

/// An entry head's flags (fixed, flag, bookmark, loadout).
pub const HEAD_FLAGS: u8 = 15;
/// An entry head's bit: a varint follows, the zigzag of the ID minus the previous present ID.
pub const HEAD_ID: u8 = 1 << 4;
/// An entry head's bit: a varint follows, the entry's index - 1 - its predecessor's.
pub const HEAD_PREDECESSOR: u8 = 1 << 5;
/// An entry head's bit: the rotation is one of the 24 axis rotations, a byte follows: its code.
pub const HEAD_ROTATION: u8 = 1 << 6;
/// An entry head's reserved bit (refused).
pub const HEAD_RESERVED: u8 = 1 << 7;
/// The axis rotations a code names.
pub const ROTATION_CODES: usize = 24;
/// The transform's words outside the rotation: the position, w, the rows' last words.
pub const POSITION_WORDS: [usize; 7] = [0, 1, 2, 3, 7, 11, 15];
/// The rotation's words (rows 4-6, 8-10, 12-14).
pub const ROTATION_WORDS: [usize; 9] = [4, 5, 6, 8, 9, 10, 12, 13, 14];
/// Distinct loadouts a writer keeps per record (C's UICONS_LOADOUT_CLASSES).
pub const LOADOUT_CLASSES: usize = 256;
/// Their keys' bytes (C's UICONS_LOADOUT_KEYS).
pub const LOADOUT_KEYS: usize = 64 * 1024;
/// The longest key kept; a longer loadout is never referred to (C's UICONS_LOADOUT_KEY_MAX).
pub const LOADOUT_KEY_MAX: usize = 4096;
/// The 24 axis rotations as rows of -1, 0 and 1: the permutations in order, then the sign masks 0-7, those of
/// determinant 1 (C's uicons_rotations; the model's ROTATIONS).
pub const ROTATIONS: [[i8; 9]; ROTATION_CODES] = [
    [1, 0, 0, 0, 1, 0, 0, 0, 1],
    [-1, 0, 0, 0, -1, 0, 0, 0, 1],
    [-1, 0, 0, 0, 1, 0, 0, 0, -1],
    [1, 0, 0, 0, -1, 0, 0, 0, -1],
    [-1, 0, 0, 0, 0, 1, 0, 1, 0],
    [1, 0, 0, 0, 0, -1, 0, 1, 0],
    [1, 0, 0, 0, 0, 1, 0, -1, 0],
    [-1, 0, 0, 0, 0, -1, 0, -1, 0],
    [0, -1, 0, 1, 0, 0, 0, 0, 1],
    [0, 1, 0, -1, 0, 0, 0, 0, 1],
    [0, 1, 0, 1, 0, 0, 0, 0, -1],
    [0, -1, 0, -1, 0, 0, 0, 0, -1],
    [0, 1, 0, 0, 0, 1, 1, 0, 0],
    [0, -1, 0, 0, 0, -1, 1, 0, 0],
    [0, -1, 0, 0, 0, 1, -1, 0, 0],
    [0, 1, 0, 0, 0, -1, -1, 0, 0],
    [0, 0, 1, 1, 0, 0, 0, 1, 0],
    [0, 0, -1, -1, 0, 0, 0, 1, 0],
    [0, 0, -1, 1, 0, 0, 0, -1, 0],
    [0, 0, 1, -1, 0, 0, 0, -1, 0],
    [0, 0, -1, 0, 1, 0, 1, 0, 0],
    [0, 0, 1, 0, -1, 0, 1, 0, 0],
    [0, 0, 1, 0, 1, 0, -1, 0, 0],
    [0, 0, -1, 0, -1, 0, -1, 0, 0],
];

/// Where a version 2 record's bytes and texts go (ui_build's writer; a test's buffer).
pub trait Out {
    /// A text as the writer takes it.
    type Text: Copy;
    /// A byte.
    fn byte(&mut self, value: u32);
    /// Two bytes, little-endian.
    fn half(&mut self, value: u32);
    /// Four bytes, little-endian.
    fn word(&mut self, value: u32);
    /// A text through the batch's string pool (none allowed when `nullable`).
    fn text(&mut self, text: Self::Text, nullable: bool);
}

/// A writer a loadout can be taken back from (ui_build's writer; a test's buffer).
pub trait Rewind: Out {
    /// The bytes written.
    fn length(&self) -> usize;
    /// The texts in the batch's string pool.
    fn strings(&self) -> usize;
    /// The written bytes `from..to` copied into `room`; None when they do not fit.
    fn bytes<'k>(&self, from: usize, to: usize, room: &'k mut [u8; LOADOUT_KEY_MAX]) -> Option<&'k [u8]>;
    /// The bytes from `n` on are taken back.
    fn rewind(&mut self, n: usize);
    /// The bytes from `n` on and the refusal are taken back.
    fn clear(&mut self, n: usize);
    /// The record is refused.
    fn refused(&self) -> bool;
}

/// Where a version 2 record's bytes and texts come from (ui_build's reader; a test's buffer).
pub trait In {
    /// A text as the reader gives it.
    type Text: Copy;
    /// A byte (0 once the record stopped).
    fn byte(&mut self) -> u32;
    /// Two bytes, little-endian.
    fn half(&mut self) -> u32;
    /// Four bytes, little-endian.
    fn word(&mut self) -> u32;
    /// A text from the batch's string pool (none allowed when `nullable`).
    fn text(&mut self, nullable: bool) -> Self::Text;
    /// The text is none.
    fn none(text: Self::Text) -> bool;
    /// The record stopped.
    fn stopped(&self) -> bool;
    /// The record stops for `why`, unless it stopped already.
    fn refuse(&mut self, why: &'static CStr);
}

/// An entry of a version 2 record without its loadout (the texts are the writer's or the reader's).
#[derive(Clone, Copy)]
pub struct Entry2<T> {
    /// The construction ID, 0 for an entry new to the station.
    pub id: u64,
    /// The macro's name.
    pub macro_name: T,
    /// The connection's name, or none.
    pub connection: T,
    /// The predecessor's index (earlier), NONE for none.
    pub predecessor: u32,
    /// The predecessor's connection's name, or none.
    pub predecessor_connection: T,
    /// The transform's words.
    pub transform: [u32; TRANSFORM_WORDS],
    /// The entry's flags (F_*).
    pub flags: u8,
}

/// A number as 7-bit groups, the lowest first, bit 7 set while more follow (C's uicons_varint).
pub fn varint_write<O: Out>(out: &mut O, value: u64) {
    let mut v = value;
    while v > 127 {
        out.byte((v & 127) as u32 | 128);
        v >>= 7;
    }
    out.byte(v as u32);
}

/// A number as 7-bit groups; "varint" past `limit` or past 64 bits (C's uicons_gvarint).
pub fn varint_read<I: In>(input: &mut I, limit: u64) -> u64 {
    let mut value = 0u64;
    for shift in (0u32..70).step_by(7) {
        let byte = input.byte();
        if input.stopped() {
            return 0;
        }
        if shift == 63 && byte > 1 {
            break;
        }
        value |= u64::from(byte & 127) << shift;
        if byte & 128 == 0 {
            if value > limit {
                break;
            }
            return value;
        }
    }
    input.refuse(c"varint");
    0
}

/// A difference as a number: 0, -1, 1, -2 ... become 0, 1, 2, 3 ... (wrapping 64-bit; C's uicons_zigzag).
pub fn zigzag(difference: u64) -> u64 {
    (difference << 1) ^ 0u64.wrapping_sub(difference >> 63)
}

/// A zigzag number back to its difference (C's uicons_unzigzag).
pub fn unzigzag(number: u64) -> u64 {
    (number >> 1) ^ 0u64.wrapping_sub(number & 1)
}

/// A rotation word: the float bits of 1, -1 or 0 (C's uicons_unit).
pub fn unit(value: i8) -> u32 {
    f32::from(value).to_bits()
}

/// The code of a transform's rotation when its nine words are exactly one of the 24; None keeps them raw (-0.0, a
/// NaN, a word near 1; C's uicons_rotation_code).
pub fn rotation_code(transform: &[u32; TRANSFORM_WORDS]) -> Option<u8> {
    let same = |rows: &[i8; 9]| ROTATION_WORDS.iter().zip(rows).all(|(&k, &v)| transform[k] == unit(v));
    ROTATIONS.iter().position(same).map(|code| code as u8)
}

/// Some of a transform's words: a mask of the nonzero ones (a byte for 7 words, two for 9), then those words (C's
/// uicons_words_out).
fn words_write<O: Out>(out: &mut O, transform: &[u32; TRANSFORM_WORDS], words: &[usize]) {
    let mask = words
        .iter()
        .enumerate()
        .fold(0u32, |mask, (b, &k)| if transform[k] != 0 { mask | 1 << b } else { mask });
    if words.len() > 8 {
        out.half(mask);
    } else {
        out.byte(mask);
    }
    for &k in words {
        if transform[k] != 0 {
            out.word(transform[k]);
        }
    }
}

/// Entry `index` of a version 2 record up to its loadout; `previous`: the last present ID (C's uicons_entry2_out
/// before the loadout).
pub fn entry_write<O: Out>(out: &mut O, previous: &mut u64, index: usize, entry: &Entry2<O::Text>) {
    let code = rotation_code(&entry.transform);
    let bit = |set: bool, flag: u8| if set { flag } else { 0 };
    let head = (entry.flags & HEAD_FLAGS)
        | bit(entry.id != 0, HEAD_ID)
        | bit(entry.predecessor != NONE, HEAD_PREDECESSOR)
        | bit(code.is_some(), HEAD_ROTATION);
    out.byte(u32::from(head));
    if entry.id != 0 {
        varint_write(out, zigzag(entry.id.wrapping_sub(*previous)));
        *previous = entry.id;
    }
    out.text(entry.macro_name, false);
    out.text(entry.connection, true);
    if entry.predecessor != NONE {
        varint_write(out, index.wrapping_sub(1).wrapping_sub(entry.predecessor as usize) as u64);
    }
    out.text(entry.predecessor_connection, true);
    words_write(out, &entry.transform, &POSITION_WORDS);
    match code {
        Some(code) => out.byte(u32::from(code)),
        None => words_write(out, &entry.transform, &ROTATION_WORDS),
    }
}

/// A version 2 transform: the mask and words outside the rotation, then the rotation's code or its mask and words;
/// "transform" for a mask bit past the words or a code past 23 (C's uicons_gtransform2).
fn transform_read<I: In>(input: &mut I, head: u8) -> [u32; TRANSFORM_WORDS] {
    let mut transform = [0u32; TRANSFORM_WORDS];
    let mask = input.byte();
    if mask >> 7 != 0 {
        input.refuse(c"transform");
    }
    for (b, &k) in POSITION_WORDS.iter().enumerate() {
        if (mask >> b) & 1 != 0 {
            transform[k] = input.word();
        }
    }
    if head & HEAD_ROTATION != 0 {
        let code = input.byte() as usize;
        match ROTATIONS.get(code) {
            Some(rows) => {
                for (&k, &v) in ROTATION_WORDS.iter().zip(rows) {
                    transform[k] = unit(v);
                }
            }
            None => input.refuse(c"transform"),
        }
        return transform;
    }
    let mask = input.half();
    if mask >> 9 != 0 {
        input.refuse(c"transform");
    }
    for (b, &k) in ROTATION_WORDS.iter().enumerate() {
        if (mask >> b) & 1 != 0 {
            transform[k] = input.word();
        }
    }
    transform
}

/// Entry `index` of a version 2 record up to its loadout; `previous`: the last present ID. Refused: "flags",
/// "order", "transform", "varint" (C's uicons_gentry2 before the loadout).
pub fn entry_read<I: In>(input: &mut I, previous: &mut u64, index: usize) -> Entry2<I::Text> {
    let head = input.byte() as u8;
    if head & HEAD_RESERVED != 0 {
        input.refuse(c"flags");
    }
    let mut id = 0;
    if head & HEAD_ID != 0 {
        id = previous.wrapping_add(unzigzag(varint_read(input, u64::MAX)));
        *previous = id;
    }
    let macro_name = input.text(false);
    let connection = input.text(true);
    let mut predecessor = NONE;
    if head & HEAD_PREDECESSOR != 0 {
        let back = varint_read(input, u64::MAX);
        if back >= index as u64 {
            input.refuse(c"order");
        } else {
            predecessor = (index as u64 - 1 - back) as u32;
        }
    }
    let predecessor_connection = input.text(true);
    let transform = transform_read(input, head);
    if predecessor == NONE && !I::none(predecessor_connection) {
        input.refuse(c"order");
    }
    Entry2 {
        id,
        macro_name,
        connection,
        predecessor,
        predecessor_connection,
        transform,
        flags: head & HEAD_FLAGS,
    }
}

/// A version 2 loadout's reference: Some(0) when the loadout follows, Some(k) for entry `index - k`'s; None with
/// "loadout" when that entry is not earlier or has none (`flags`: the entries' flags so far; C's uicons_gentry2).
pub fn loadout_back_read<I: In>(input: &mut I, index: usize, flags: &[u8]) -> Option<usize> {
    let back = varint_read(input, u64::MAX);
    if back == 0 {
        return Some(0);
    }
    let earlier = usize::try_from(back).ok().filter(|&k| k <= index && flags[index - k] & F_LOADOUT != 0);
    if earlier.is_none() {
        input.refuse(c"loadout");
    }
    earlier
}

/// One distinct loadout of a record being written: its key's place and length, the last entry that had it.
#[derive(Clone, Copy)]
pub struct Class {
    /// Where its key starts in the keys.
    pub at: u32,
    /// Its key's length.
    pub length: u32,
    /// The last entry that had it.
    pub last: u32,
}

/// An unused class.
pub const CLASS_EMPTY: Class = Class { at: 0, length: 0, last: 0 };

/// The distinct loadouts of a record being written (C's uicons_v2_out): a loadout's key is its bytes once every
/// string is in the batch's pool, which maps texts to indexes one to one.
pub struct Loadouts<'a> {
    /// The classes' places (LOADOUT_CLASSES).
    pub classes: &'a mut [Class],
    /// The keys' bytes (LOADOUT_KEYS).
    pub keys: &'a mut [u8],
    /// Classes in use.
    pub count: usize,
    /// Key bytes in use.
    pub used: usize,
}

impl Loadouts<'_> {
    /// How far back the last entry with this key's loadout is (that entry becomes `index`); None for a loadout new
    /// to the record (C's uicons_class_of).
    pub fn refer(&mut self, key: &[u8], index: usize) -> Option<usize> {
        let keys = &*self.keys;
        let class = self.classes[..self.count]
            .iter_mut()
            .find(|c| c.length as usize == key.len() && keys[c.at as usize..][..key.len()] == *key)?;
        let back = index - class.last as usize;
        class.last = index as u32;
        Some(back)
    }

    /// A new loadout's key as a class whose last entry is `index`, when it fits (C's uicons_class_add).
    pub fn add(&mut self, key: &[u8], index: usize) {
        if key.len() > LOADOUT_KEY_MAX
            || self.count >= self.classes.len()
            || key.len() > self.keys.len() - self.used
        {
            return;
        }
        self.keys[self.used..self.used + key.len()].copy_from_slice(key);
        self.classes[self.count] =
            Class { at: self.used as u32, length: key.len() as u32, last: index as u32 };
        self.count += 1;
        self.used += key.len();
    }
}

/// Entry `index`'s loadout (`put`: version 1's layout): how far back the last entry with the same one is, or 0 and
/// the loadout; a new string's bytes are never taken back (C's uicons_loadout2_out).
pub fn loadout_write<W: Rewind>(
    w: &mut W,
    loadouts: &mut Loadouts<'_>,
    index: usize,
    mut put: impl FnMut(&mut W),
) {
    let at = w.length();
    let strings = w.strings();
    w.byte(0);
    put(&mut *w);
    if w.refused() {
        return;
    }
    let end = w.length();
    let mut room = [0u8; LOADOUT_KEY_MAX];
    if w.strings() == strings {
        let Some(key) = w.bytes(at + 1, end, &mut room) else { return };
        match loadouts.refer(key, index) {
            Some(back) => {
                w.rewind(at);
                varint_write(&mut *w, back as u64);
            }
            None => loadouts.add(key, index),
        }
        return;
    }
    put(&mut *w);
    if !w.refused() {
        let n = w.length();
        if let Some(key) = w.bytes(end, n, &mut room) {
            loadouts.add(key, index);
        }
    }
    w.clear(end);
}

#[cfg(test)]
mod tests {
    use super::super::types::PLAN_VERSION;
    use super::*;

    /// The model's vector plan as version 2 (tools/dev/plan_v2_model.py vector: 178 bytes).
    const VECTOR: &str = concat!(
        "02887766554433221101000000020000000300000004000000050000000600000003010441ff07615f6d6163726ffefe",
        "000074d00fff07625f6d6163726fff05736e61703100ff05736e6170320500007a430000c8c209380300020002020000",
        "48425501f304353ff30435bf0000803ff304353ff304353f0000000100ff0e7475727265745f785f6d6163726fff0674",
        "757272657402000000000000000000000000000000000000fe006a010301fe000001",
    );
    /// The v1 loadout layout's lists: per row, 's' a text, '4' four bytes, '1' a byte.
    const ROWS: [&str; 9] = ["ss41", "ss41", "ss41", "ss41", "sss41", "sss41", "s41", "s41", "s"];

    /// A test record being written: its bytes, its string pool, its refusal.
    struct Writing<'a> {
        /// The bytes.
        bytes: [u8; 512],
        /// Bytes written.
        n: usize,
        /// The pool's texts.
        pool: [&'a [u8]; 16],
        /// Texts in the pool.
        strings: usize,
        /// Refused.
        refused: bool,
    }

    impl<'a> Out for Writing<'a> {
        type Text = Option<&'a [u8]>;

        /// A byte.
        fn byte(&mut self, value: u32) {
            self.bytes[self.n] = value as u8;
            self.n += 1;
        }

        /// Two bytes.
        fn half(&mut self, value: u32) {
            self.byte(value & 255);
            self.byte(value >> 8);
        }

        /// Four bytes.
        fn word(&mut self, value: u32) {
            self.half(value & 65535);
            self.half(value >> 16);
        }

        /// A text: none, an index of the pool, or new (255, length, bytes).
        fn text(&mut self, text: Self::Text, _nullable: bool) {
            let Some(text) = text else { return self.byte(254) };
            match self.pool[..self.strings].iter().position(|&known| known == text) {
                Some(i) => self.byte(i as u32),
                None => {
                    self.pool[self.strings] = text;
                    self.strings += 1;
                    self.byte(255);
                    self.byte(text.len() as u32);
                    text.iter().for_each(|&b| self.byte(u32::from(b)));
                }
            }
        }
    }

    impl Rewind for Writing<'_> {
        /// The bytes written.
        fn length(&self) -> usize {
            self.n
        }

        /// The texts in the pool.
        fn strings(&self) -> usize {
            self.strings
        }

        /// The written bytes `from..to` copied into `room`.
        fn bytes<'k>(&self, from: usize, to: usize, room: &'k mut [u8; LOADOUT_KEY_MAX]) -> Option<&'k [u8]> {
            let key = room.get_mut(..to - from)?;
            key.copy_from_slice(&self.bytes[from..to]);
            Some(key)
        }

        /// The bytes from `n` on are taken back.
        fn rewind(&mut self, n: usize) {
            self.n = n;
        }

        /// The bytes from `n` on and the refusal are taken back.
        fn clear(&mut self, n: usize) {
            self.n = n;
            self.refused = false;
        }

        /// The record is refused.
        fn refused(&self) -> bool {
            self.refused
        }
    }

    /// A test record being read: its bytes, where, its string pool, why it stopped.
    struct Reading<'a> {
        /// The bytes.
        bytes: &'a [u8],
        /// Where reading is.
        at: usize,
        /// The pool's texts.
        pool: [&'a [u8]; 16],
        /// Texts in the pool.
        strings: usize,
        /// Why it stopped.
        why: Option<&'static CStr>,
    }

    impl<'a> In for Reading<'a> {
        type Text = Option<&'a [u8]>;

        /// A byte; "truncated" past the end.
        fn byte(&mut self) -> u32 {
            let next = if self.why.is_none() { self.bytes.get(self.at).copied() } else { None };
            match next {
                Some(b) => {
                    self.at += 1;
                    u32::from(b)
                }
                None => {
                    self.refuse(c"truncated");
                    0
                }
            }
        }

        /// Two bytes.
        fn half(&mut self) -> u32 {
            self.byte() | self.byte() << 8
        }

        /// Four bytes.
        fn word(&mut self) -> u32 {
            self.half() | self.half() << 16
        }

        /// A text: none, an index of the pool, or new; "string" for an index past the pool.
        fn text(&mut self, nullable: bool) -> Self::Text {
            let bytes = self.bytes;
            let tag = self.byte();
            let text = match tag {
                254 if nullable => return None,
                255 => {
                    let n = self.byte() as usize;
                    let text = bytes.get(self.at..self.at + n);
                    if let Some(text) = text.filter(|_| self.strings < self.pool.len()) {
                        self.at += n;
                        self.pool[self.strings] = text;
                        self.strings += 1;
                    }
                    text
                }
                i => self.pool[..self.strings].get(i as usize).copied(),
            };
            if text.is_none() {
                self.refuse(c"string");
            }
            text
        }

        /// The text is none.
        fn none(text: Self::Text) -> bool {
            text.is_none()
        }

        /// The record stopped.
        fn stopped(&self) -> bool {
            self.why.is_some()
        }

        /// The record stops for `why`, unless it stopped already.
        fn refuse(&mut self, why: &'static CStr) {
            self.why = self.why.or(Some(why));
        }
    }

    /// One number or text of a test loadout.
    #[derive(Clone, Copy)]
    enum Item<'a> {
        /// A text or none.
        Text(Option<&'a [u8]>),
        /// A byte.
        Byte(u32),
        /// Two bytes.
        Half(u32),
        /// Four bytes.
        Word(u32),
    }

    /// A test loadout: the v1 layout's numbers and texts in order.
    type Items<'a> = [Option<Item<'a>>; 24];

    /// A v1 loadout's numbers and texts.
    fn items_read<'a>(r: &mut Reading<'a>) -> Items<'a> {
        let mut items: Items<'a> = [None; 24];
        let mut n = 0;
        let mut push = |item: Item<'a>| {
            items[n] = Some(item);
            n += 1;
        };
        for row in ROWS {
            let count = r.half();
            push(Item::Half(count));
            for _ in 0..count {
                for field in row.bytes() {
                    push(match field {
                        b's' => Item::Text(r.text(true)),
                        b'4' => Item::Word(r.word()),
                        _ => Item::Byte(r.byte()),
                    });
                }
            }
        }
        push(Item::Text(r.text(true)));
        push(Item::Byte(r.byte()));
        items
    }

    /// A test loadout's numbers and texts written.
    fn items_write<'a>(w: &mut Writing<'a>, items: &Items<'a>) {
        for item in items.iter().flatten() {
            match *item {
                Item::Text(text) => w.text(text, true),
                Item::Byte(v) => w.byte(v),
                Item::Half(v) => w.half(v),
                Item::Word(v) => w.word(v),
            }
        }
    }

    /// The hex text's bytes into `out`: how many.
    fn unhex(text: &str, out: &mut [u8]) -> usize {
        for (i, pair) in text.as_bytes().chunks(2).enumerate() {
            out[i] = u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap();
        }
        text.len() / 2
    }

    /// A number's varint bytes.
    fn varint_bytes(value: u64) -> ([u8; 512], usize) {
        let mut w = Writing { bytes: [0; 512], n: 0, pool: [&[]; 16], strings: 0, refused: false };
        varint_write(&mut w, value);
        (w.bytes, w.n)
    }

    /// 300 is ac 02; the largest number ten bytes; both read back; a tenth byte over 1 is refused.
    #[test]
    fn varints() {
        let (bytes, n) = varint_bytes(300);
        assert_eq!(&bytes[..n], &[0xac, 0x02]);
        let (bytes, n) = varint_bytes(u64::MAX);
        assert_eq!(&bytes[..n], &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01]);
        let mut r = Reading { bytes: &bytes[..n], at: 0, pool: [&[]; 16], strings: 0, why: None };
        assert_eq!(varint_read(&mut r, u64::MAX), u64::MAX);
        let wide = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x02];
        let mut r = Reading { bytes: &wide, at: 0, pool: [&[]; 16], strings: 0, why: None };
        assert_eq!((varint_read(&mut r, u64::MAX), r.why), (0, Some(c"varint")));
        let big = [0x80, 0x80, 0x80, 0x80, 0x10];
        let mut r = Reading { bytes: &big, at: 0, pool: [&[]; 16], strings: 0, why: None };
        assert_eq!((varint_read(&mut r, u64::from(u32::MAX)), r.why), (0, Some(c"varint")));
        assert_eq!((zigzag(0u64.wrapping_sub(2)), unzigzag(3)), (3, 0u64.wrapping_sub(2)));
    }

    /// Codes 0, 3, 9 and 23 are found again; -0.0 and 45 degrees stay raw.
    #[test]
    fn rotation_codes() {
        for code in [0usize, 3, 9, 23] {
            let mut transform = [0u32; TRANSFORM_WORDS];
            for (&k, &v) in ROTATION_WORDS.iter().zip(&ROTATIONS[code]) {
                transform[k] = unit(v);
            }
            transform[0] = 1.5f32.to_bits();
            assert_eq!(rotation_code(&transform), Some(code as u8));
            if code == 0 {
                transform[5] = (-0.0f32).to_bits();
                assert_eq!(rotation_code(&transform), None);
            }
        }
        let c = 0.707_106_77f32.to_bits();
        let mut turned = [0u32; TRANSFORM_WORDS];
        turned[4] = c;
        turned[6] = (-0.707_106_77f32).to_bits();
        turned[9] = 1.0f32.to_bits();
        turned[12] = c;
        turned[14] = c;
        assert_eq!(rotation_code(&turned), None);
        assert_eq!((unit(1), unit(-1), unit(0)), (0x3f80_0000, 0xbf80_0000, 0));
    }

    /// The model's 178-byte vector reads as the vector plan and writes back byte for byte (entry 3's loadout: a
    /// reference to entry 2's).
    #[test]
    fn vector_round_trip() {
        let mut bytes = [0u8; 178];
        assert_eq!(unhex(VECTOR, &mut bytes), 178);
        let mut r = Reading { bytes: &bytes, at: 0, pool: [&[]; 16], strings: 0, why: None };
        assert_eq!(r.byte(), PLAN_VERSION);
        let base = u64::from(r.word()) | u64::from(r.word()) << 32;
        let plot = [r.word(), r.word(), r.word(), r.word(), r.word(), r.word()];
        assert_eq!((base, plot), (0x1122_3344_5566_7788, [1, 2, 3, 4, 5, 6]));
        let bookmark = varint_read(&mut r, 0xffff_ffff);
        let flag = r.byte();
        let count = varint_read(&mut r, 0xffff_ffff);
        assert_eq!((bookmark, flag, count), (3, 1, 4));
        let mut previous = 0;
        let mut flags = [0u8; 4];
        let mut entries = [None; 4];
        let mut loadouts: [Items<'_>; 4] = [[None; 24]; 4];
        let mut backs = [0usize; 4];
        for (i, slot) in entries.iter_mut().enumerate() {
            let entry = entry_read(&mut r, &mut previous, i);
            flags[i] = entry.flags;
            if entry.flags & F_LOADOUT != 0 {
                backs[i] = loadout_back_read(&mut r, i, &flags).unwrap();
                loadouts[i] = if backs[i] == 0 { items_read(&mut r) } else { loadouts[i - backs[i]] };
            }
            *slot = Some(entry);
        }
        assert_eq!((r.why, r.at, backs), (None, 178, [0, 0, 0, 1]));
        let e = entries.map(Option::unwrap);
        let text = |name: &'static str| Some(name.as_bytes());
        assert_eq!(e.map(|e| e.id), [0, 1000, 998, 0]);
        assert_eq!(e.map(|e| e.predecessor), [NONE, 0, 1, 1]);
        assert_eq!(e.map(|e| e.flags), [1, 4, 8, 10]);
        assert_eq!(e.map(|e| e.macro_name), ["a_macro", "b_macro", "a_macro", "b_macro"].map(text));
        assert_eq!(e.map(|e| e.connection), [None, text("snap1"), text("snap1"), text("snap2")]);
        assert_eq!(e.map(|e| e.predecessor_connection), [None, text("snap2"), text("snap1"), None]);
        assert_eq!(rotation_code(&e[1].transform), Some(9));
        assert_eq!((e[1].transform[0], e[2].transform[1]), (250.0f32.to_bits(), 50.0f32.to_bits()));
        let mut w = Writing { bytes: [0; 512], n: 0, pool: [&[]; 16], strings: 0, refused: false };
        w.byte(PLAN_VERSION);
        w.word(base as u32);
        w.word((base >> 32) as u32);
        plot.iter().for_each(|&word| w.word(word));
        varint_write(&mut w, 3);
        w.byte(1);
        varint_write(&mut w, 4);
        let mut classes = [CLASS_EMPTY; LOADOUT_CLASSES];
        let mut keys = [0u8; 1024];
        let mut kept = Loadouts { classes: &mut classes, keys: &mut keys, count: 0, used: 0 };
        let mut previous = 0;
        for (i, entry) in e.iter().enumerate() {
            entry_write(&mut w, &mut previous, i, entry);
            if entry.flags & F_LOADOUT != 0 {
                let items = loadouts[i];
                loadout_write(&mut w, &mut kept, i, |w| items_write(w, &items));
            }
        }
        assert_eq!((kept.count, w.n), (1, 178));
        assert_eq!(&w.bytes[..178], &bytes[..]);
    }

    /// The reader's refusals on single-byte changes of the vector (C's test_ui_construct_plan_v2 bytes).
    #[test]
    fn vector_refusals() {
        let mut bytes = [0u8; 178];
        unhex(VECTOR, &mut bytes);
        let cases: [(usize, u8, &CStr); 8] = [
            (36, 193, c"flags"),
            (176, 24, c"transform"),
            (175, 128, c"transform"),
            (99, 3, c"transform"),
            (69, 1, c"order"),
            (173, 3, c"order"),
            (177, 2, c"loadout"),
            (177, 4, c"loadout"),
        ];
        for (at, value, why) in cases {
            let mut changed = bytes;
            changed[at] = value;
            let mut r = Reading { bytes: &changed[36..], at: 0, pool: [&[]; 16], strings: 0, why: None };
            let mut previous = 0;
            let mut flags = [0u8; 4];
            for i in 0..4 {
                let entry = entry_read(&mut r, &mut previous, i);
                flags[i] = entry.flags;
                if entry.flags & F_LOADOUT != 0 && loadout_back_read(&mut r, i, &flags) == Some(0) {
                    items_read(&mut r);
                }
            }
            assert_eq!(r.why, Some(why), "byte {at}");
        }
    }
}
