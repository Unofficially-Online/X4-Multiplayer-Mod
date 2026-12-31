//! The wire, every client: a slot's parts reassembled into a record, the record checked whole, and its arguments
//! decoded into the arena as X4's structs (strings NUL-ended, "player" in a faction list as the slot's own ID).
use x4::Ordering::SeqCst;
use x4::{Address, CText};

use super::c_api::{self, FAMILY_FACTION, OP_PART, PLAYER_SLOTS};
use super::claims::COUNT as CLAIM_COUNT;
use super::state::STATE;
use super::tokens_resolve::is_token;
use super::types::{
    ARENA_BYTES, ARGS, Blacklist, Claim, FactionSetting, FightRule, Logo, PAD_HOLD, PART_HEAD, PARTS_MAX,
    PLACE, PRED_TOKEN, RECORD_MAX, REF_BYTES, RX_IDLE, RX_PARTS, RX_READY, Rx, STR_NULL, Supply, TradeRule,
    Weapon,
};

/// The replay's check of a part event: this family's op, a sane part index and count (uifac_event_ok).
pub fn event_ok(op: u32, data: Option<&[u8]>, n: u32, why: &mut CText) -> bool {
    if op != OP_PART || c_api::families() & FAMILY_FACTION == 0 || n <= PART_HEAD {
        *why = CText::of(c"ui_faction");
        return false;
    }
    // C reads data[2] here: a NULL data faults.
    let data = data.expect("uifac_event_ok data");
    if data[2] == 0 || u32::from(data[2]) > PARTS_MAX || data[1] >= data[2] {
        *why = CText::of(c"ui_faction");
        return false;
    }
    true
}

/// Reading a slot's record: the walk (`run` false) checks it whole without touching the world; the run builds
/// the arguments in the arena (C's uifac_reader over the slot's buffer).
pub struct Reader {
    /// The slot's index (0-based) whose buffer is read.
    pub rx: usize,
    /// The record's length.
    pub n: u32,
    /// The next byte.
    pub at: u32,
    /// The first failure, NULL none.
    pub why: CText,
    /// Building the arguments (else only the walk).
    pub run: bool,
    /// The slot faction's ID, put for "player" in faction lists (NULL in the walk).
    pub self_text: CText,
    /// The reference of a component that is not the claim's subject, 0 none.
    pub other_at: i32,
}

impl Reader {
    /// The record's byte at `at`.
    fn byte(&self, at: u32) -> u8 {
        STATE.rx[self.rx].buf.with_mut(|b| b[at as usize])
    }

    /// One byte; 0 and "truncated" past the end (uifac_g8).
    pub fn g8(&mut self) -> u32 {
        if !self.why.is_null() {
            return 0;
        }
        if self.at >= self.n {
            self.why = CText::of(c"truncated");
            return 0;
        }
        let v = self.byte(self.at);
        self.at += 1;
        u32::from(v)
    }

    /// Four bytes, least significant first (uifac_g32).
    pub fn g32(&mut self) -> u32 {
        let mut v = 0u32;
        for i in 0..4 {
            v |= self.g8() << (8 * i);
        }
        v
    }

    /// A byte that is 0 or 1; 0 and "bool" for another.
    fn flag(&mut self) -> u32 {
        let v = self.g8();
        if v > 1 {
            self.why = CText::of(c"bool");
            return 0;
        }
        v
    }

    /// `n` zeroed arena bytes, 16-aligned; None in the walk, after a failure, or "arena" when full (uifac_alloc).
    fn alloc(&mut self, n: usize) -> Option<Address> {
        let need = (n + 15) & !15usize;
        if !self.why.is_null() || !self.run {
            return None;
        }
        let used = STATE.arena_used.get() as usize;
        if need > ARENA_BYTES - used {
            self.why = CText::of(c"arena");
            return None;
        }
        STATE.arena_used.set((used + need) as u32);
        STATE.arena.bytes.with_mut(|b| b[used..used + n].fill(0));
        Some(c_api::arena_address().offset(used))
    }

    /// A string: NULL for the tag when `nullable`, `self_text` for "player" in a faction list, else a copy in the
    /// arena; NULL in the walk (uifac_gstring).
    pub fn gstring(&mut self, nullable: bool, faction: bool) -> u64 {
        let length = self.g8();
        if !self.why.is_null() {
            return 0;
        }
        if length == STR_NULL {
            if !nullable {
                self.why = CText::of(c"string");
            }
            return 0;
        }
        if length > self.n - self.at {
            self.why = CText::of(c"truncated");
            return 0;
        }
        let s = self.at as usize;
        self.at += length;
        if !self.run {
            return 0;
        }
        let len = length as usize;
        let player = STATE.rx[self.rx].buf.with_mut(|b| &b[s..s + len] == b"player");
        if faction && !self.self_text.is_null() && length == 6 && player {
            return c_api::text_address(self.self_text).value() as u64;
        }
        let Some(out) = self.alloc(len + 1) else { return 0 };
        let at = out.value() - c_api::arena_address().value();
        let mut text = [0u8; 256];
        STATE.rx[self.rx].buf.with_mut(|b| text[..len].copy_from_slice(&b[s..s + len]));
        STATE.arena.bytes.with_mut(|b| {
            b[at..at + len].copy_from_slice(&text[..len]);
            b[at + len] = 0;
        });
        out.value() as u64
    }

    /// A counted list of strings, the count into `count` (uifac_gstrings).
    fn gstrings(&mut self, count: &mut u32, faction: bool) -> Address {
        let n = self.g8();
        *count = n;
        let list = if n != 0 { self.alloc(8 * n as usize) } else { None };
        let mut i = 0u32;
        while i < n && self.why.is_null() {
            let s = self.gstring(false, faction);
            if let Some(list) = list {
                list.offset(8 * i as usize).store_plain::<u64>(s);
            }
            i += 1;
        }
        list.unwrap_or(Address::NULL)
    }
}

/// The arguments of claim `c` (a[i] by spec; `subject_at` the subject's reference in the record, or -1):
/// 1, or -1 and `r.why` (uifac_decode).
pub fn decode(
    c: &Claim,
    r: &mut Reader,
    a: &mut [u64; ARGS],
    float_bits: &mut u32,
    subject_at: &mut i32,
) -> i32 {
    *subject_at = -1;
    let spec = c.spec();
    let mut i = 0usize;
    while i < spec.len() && i < ARGS && r.why.is_null() {
        match spec[i] {
            b'C' if r.flag() == 0 => {} // none
            b'I' | b'C' => {
                if i32::from(c.subject) == i as i32 {
                    *subject_at = r.at as i32;
                } else {
                    r.other_at = r.at as i32;
                }
                if REF_BYTES as u32 > r.n - r.at {
                    r.why = CText::of(c"truncated");
                } else {
                    let at = r.at as usize;
                    let mut reference = [0u8; REF_BYTES];
                    STATE.rx[r.rx].buf.with_mut(|b| reference.copy_from_slice(&b[at..at + REF_BYTES]));
                    let mut check = 0u32;
                    a[i] = c_api::get_ref(&reference, &mut check);
                    r.at += REF_BYTES as u32;
                }
            }
            b'r' | b'i' => a[i] = i64::from(r.g32() as i32) as u64,
            b's' | b'X' => a[i] = r.gstring(false, false),
            b'F' => a[i] = r.gstring(false, false), // checked and rewritten by the run
            b'b' => a[i] = u64::from(r.flag()),
            b'f' => {
                *float_bits = r.g32();
                a[i] = u64::from(*float_bits);
            }
            letter @ (b'd' | b'U' | b'u') => {
                let low = u64::from(r.g32());
                a[i] = low | (u64::from(r.g32()) << 32);
                if letter == b'U' && a[i] == 0 && r.why.is_null() {
                    r.why = CText::of(c"unit");
                }
            }
            b'n' | b'H' | b'w' | b'v' => {}
            b'h' => a[i] = PAD_HOLD.to_bits(),
            b'P' => a[i] = decode_place(r),
            b'B' => a[i] = decode_blacklist(r),
            b'G' => a[i] = decode_fight_rule(r),
            b'T' => a[i] = decode_trade_rule(r),
            b'L' => a[i] = decode_logo(r),
            b'O' => decode_supplies(r, spec, i, a),
            b'q' => {
                let place = u64::from(r.g32());
                a[i] = place | u64::from(r.g32()) << 32; // the run finds the order's place now
            }
            b'W' => decode_weapons(r, spec, i, a),
            _ => r.why = CText::of(c"spec"),
        }
        i += 1;
    }
    if r.why.is_null() { 1 } else { -1 }
}

/// A UIPosRot into the arena ('P').
fn decode_place(r: &mut Reader) -> u64 {
    let place = r.alloc(size_of::<[u32; PLACE]>());
    let parts: [u32; PLACE] = core::array::from_fn(|_| r.g32());
    if let Some(place) = place {
        place.store_plain(parts);
    }
    place.map_or(0, |place| place.value() as u64)
}

/// A BlacklistInfo2 into the arena ('B').
fn decode_blacklist(r: &mut Reader) -> u64 {
    let b = r.alloc(size_of::<Blacklist>());
    let mut t = Blacklist::default();
    t.id = r.g32();
    t.kind = Address::new(r.gstring(false, false) as usize);
    t.name = Address::new(r.gstring(false, false) as usize);
    t.use_macro_whitelist = r.g8() as u8;
    t.macros = r.gstrings(&mut t.macro_count, false);
    t.use_faction_whitelist = r.g8() as u8;
    t.factions = r.gstrings(&mut t.faction_count, true);
    t.relation = Address::new(r.gstring(true, false) as usize);
    t.hazardous = r.g8() as u8;
    if r.why.is_null() && (t.use_macro_whitelist > 1 || t.use_faction_whitelist > 1 || t.hazardous > 1) {
        r.why = CText::of(c"bool");
    }
    if let Some(b) = b {
        b.store_plain(t);
    }
    b.map_or(0, |b| b.value() as u64)
}

/// A FightRuleInfo and its settings into the arena ('G').
fn decode_fight_rule(r: &mut Reader) -> u64 {
    let g = r.alloc(size_of::<FightRule>());
    let mut t = FightRule {
        id: r.g32() as i32,
        name: Address::new(r.gstring(false, false) as usize),
        faction_count: r.g8(),
        ..Default::default()
    };
    let list = if t.faction_count != 0 {
        r.alloc(size_of::<FactionSetting>() * t.faction_count as usize)
    } else {
        None
    };
    t.factions = list.unwrap_or(Address::NULL);
    let mut e = 0u32;
    while e < t.faction_count && r.why.is_null() {
        let faction = Address::new(r.gstring(false, true) as usize);
        let civilian = Address::new(r.gstring(true, false) as usize);
        let military = Address::new(r.gstring(true, false) as usize);
        if let Some(list) = list {
            let s = FactionSetting { faction, civilian, military };
            list.offset(size_of::<FactionSetting>() * e as usize).store_plain(s);
        }
        e += 1;
    }
    if let Some(g) = g {
        g.store_plain(t);
    }
    g.map_or(0, |g| g.value() as u64)
}

/// A TradeRuleInfo into the arena ('T').
fn decode_trade_rule(r: &mut Reader) -> u64 {
    let t = r.alloc(size_of::<TradeRule>());
    let mut v = TradeRule::default();
    v.id = r.g32();
    v.name = Address::new(r.gstring(false, false) as usize);
    v.factions = r.gstrings(&mut v.faction_count, true);
    v.is_whitelist = r.g8() as u8;
    if r.why.is_null() && v.is_whitelist > 1 {
        r.why = CText::of(c"bool");
    }
    if let Some(t) = t {
        t.store_plain(v);
    }
    t.map_or(0, |t| t.value() as u64)
}

/// A UILogo into the arena ('L').
fn decode_logo(r: &mut Reader) -> u64 {
    let l = r.alloc(size_of::<Logo>());
    let v = Logo {
        file: Address::new(r.gstring(false, false) as usize),
        icon: Address::new(r.gstring(true, false) as usize),
        is_personal: r.g8() as u8,
        ..Default::default()
    };
    if r.why.is_null() && v.is_personal > 1 {
        r.why = CText::of(c"bool");
    }
    if let Some(l) = l {
        l.store_plain(v);
    }
    l.map_or(0, |l| l.value() as u64)
}

/// SupplyOverrides into the arena, their count into the next argument ('O' then 'n').
fn decode_supplies(r: &mut Reader, spec: &[u8], i: usize, a: &mut [u64; ARGS]) {
    let n = r.g8();
    let list = if n != 0 { r.alloc(size_of::<Supply>() * n as usize) } else { None };
    let mut e = 0u32;
    while e < n && r.why.is_null() {
        let macro_name = Address::new(r.gstring(true, false) as usize);
        let amount = r.g32() as i32;
        if let Some(list) = list {
            let v = Supply { macro_name, amount, pad: [0; 4] };
            list.offset(size_of::<Supply>() * e as usize).store_plain(v);
        }
        e += 1;
    }
    a[i] = list.map_or(0, |s| s.value() as u64);
    if spec.get(i + 1) == Some(&b'n') && i + 1 < ARGS {
        a[i + 1] = u64::from(n);
    } else if r.why.is_null() {
        r.why = CText::of(c"spec");
    }
}

/// WeaponSystemInfos into the arena, their count into the next argument ('W' then 'n').
fn decode_weapons(r: &mut Reader, spec: &[u8], i: usize, a: &mut [u64; ARGS]) {
    let n = r.g8();
    let list = if n != 0 { r.alloc(size_of::<Weapon>() * n as usize) } else { None };
    for e in 0..n as usize {
        if !r.why.is_null() {
            break;
        }
        let id = Address::new(r.gstring(false, false) as usize);
        let is_active = r.flag() as u8;
        if let Some(list) = list {
            list.offset(size_of::<Weapon>() * e).store_plain(Weapon { id, is_active, ..Default::default() });
        }
    }
    a[i] = list.map_or(0, |list| list.value() as u64);
    if spec.get(i + 1) == Some(&b'n') && i + 1 < ARGS {
        a[i + 1] = u64::from(n);
    } else if r.why.is_null() {
        r.why = CText::of(c"spec");
    }
}

/// A slot's record (0-based index into the reassembly).
fn rx(slot: u32) -> &'static Rx {
    &STATE.rx[(slot - 1) as usize]
}

/// The record's head and whole walk: true well-formed (claim, token, subject), false malformed.
fn record_ok(slot: u32) -> bool {
    let x = rx(slot);
    let first = x.buf.with_mut(|b| b[0]);
    if x.length.get() == 0 || usize::from(first) >= CLAIM_COUNT {
        return false;
    }
    let c = STATE.claims.at(usize::from(first));
    let mut r = Reader {
        rx: (slot - 1) as usize,
        n: x.length.get(),
        at: 1,
        why: CText::NULL,
        run: false,
        self_text: CText::NULL,
        other_at: 0,
    };
    x.claim.set(u32::from(first));
    x.token.set(0);
    if c.pred == PRED_TOKEN {
        x.token.set(r.g32());
        let token = x.token.get();
        if !r.why.is_null()
            || !is_token(token as i32)
            || ((token >> 16) & 0xff) != slot
            || token & 0xffff == 0
        {
            return false;
        }
    }
    let mut a = [0u64; ARGS];
    let mut bits = 0u32;
    let mut subject_at = 0i32;
    let decoded = decode(&c, &mut r, &mut a, &mut bits, &mut subject_at);
    x.subject_at.set(subject_at);
    if decoded < 0 || r.at != x.length.get() {
        return false;
    }
    true
}

/// One part at its apply: 1 the record is whole and well-formed, 0 more to come, -1 dropped as torn (the same
/// everywhere), -2 stop (malformed, a record the Lua half did not run) (uifac_part).
pub fn part(slot: u32, data: Option<&[u8]>, n: u32, why: &mut CText) -> i32 {
    *why = CText::NULL;
    if !(1..=PLAYER_SLOTS).contains(&slot) || !STATE.armed.is_set() || !event_ok(OP_PART, data, n, why) {
        if why.is_null() {
            *why = CText::of(c"ui_faction");
        }
        return -2;
    }
    let x = rx(slot);
    // event_ok has read the bytes: data is there.
    let data = data.expect("uifac_part data");
    let (seq, index, count, length) = (data[0], data[1], data[2], n - PART_HEAD);
    STATE.parts_in.fetch_add(1, SeqCst);
    if x.state.get() == RX_READY {
        *why = CText::of(c"ui_faction_overlap");
        return -2;
    }
    if index == 0 {
        if x.state.get() == RX_PARTS {
            STATE.torn.fetch_add(1, SeqCst);
        }
        x.state.set(RX_PARTS);
        x.seq.set(seq);
        x.count.set(count);
        x.next.set(0);
        x.length.set(0);
    } else if x.state.get() != RX_PARTS
        || seq != x.seq.get()
        || index != x.next.get()
        || count != x.count.get()
    {
        if x.state.get() == RX_PARTS {
            STATE.torn.fetch_add(1, SeqCst);
        }
        x.state.set(RX_IDLE);
        *why = CText::of(c"torn");
        return -1;
    }
    if length > RECORD_MAX as u32 - x.length.get() {
        x.state.set(RX_IDLE);
        *why = CText::of(c"ui_faction_record");
        return -2;
    }
    let at = x.length.get() as usize;
    x.buf.with_mut(|b| b[at..at + length as usize].copy_from_slice(&data[PART_HEAD as usize..]));
    x.length.set(x.length.get() + length);
    x.next.set(x.next.get().wrapping_add(1));
    if x.next.get() < x.count.get() {
        return 0;
    }
    if !record_ok(slot) {
        x.state.set(RX_IDLE);
        *why = CText::of(c"ui_faction_record");
        return -2;
    }
    x.state.set(RX_READY);
    STATE.records_in.fetch_add(1, SeqCst);
    1
}

/// The ready record's claim name and subject: 1 resolved (`runtime`), 0 it names none, 2 gone (the same
/// everywhere), -1 the identities differ or nothing ready (stop) (uifac_ready_subject).
pub fn ready_subject(slot: u32, name: &mut CText, runtime: &mut u64) -> i32 {
    *runtime = 0;
    *name = CText::of(c"?");
    if !(1..=PLAYER_SLOTS).contains(&slot) || rx(slot).state.get() != RX_READY {
        return -1;
    }
    let x = rx(slot);
    *name = STATE.claims.at(x.claim.get() as usize).name;
    if x.subject_at.get() < 0 {
        return 0;
    }
    let at = x.subject_at.get() as usize;
    let mut reference = [0u8; REF_BYTES];
    x.buf.with_mut(|b| reference.copy_from_slice(&b[at..at + REF_BYTES]));
    let r = c_api::resolve(&reference, runtime);
    if r < 0 {
        -1
    } else if r != 0 {
        1
    } else {
        2
    }
}
