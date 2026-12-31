//! Capture: the guard's hook in a local phase of this client's UI. A claimed call becomes one record of this
//! client's slot (claim, token, arguments by spec); the menu gets a predicted answer and X4's function does not run.
use x4::Ordering::SeqCst;
use x4::c::Word;
use x4::{Address, CText};

use super::c_api::{self, FAMILY_FACTION, GUARD_ENTRIES_MAX, PLAYER_SLOTS};
use super::fleets_find::unit_company;
use super::parts_write;
use super::reads_resolve;
use super::state::STATE;
use super::tokens_resolve;
use super::types::{
    ARRAY_MAX, Blacklist, Claim, FactionSetting, FightRule, HOSTS, Logo, PAD_AGAIN, PAD_HOLD, PLACE, POOL,
    PRED_TOKEN, PRED_TRUE, RECORD_MAX, REF_BYTES, RING, Refusal, STR_NULL, STRING_MAX, Supply, TradeRule,
    WAR_REASON, WAR_STEP, Weapon, XMM_SAVE_BELOW_FRAME,
};
use super::view_set::{Relation, slot_relation};

/// A record written into the capture's buffer; the first failure sets `why` and stops later writes.
pub struct Writer {
    /// Bytes written.
    pub n: u32,
    /// The buffer's size.
    pub cap: u32,
    /// The first failure, NULL none.
    pub why: CText,
}

impl Writer {
    /// Bytes into the record (uifac_put).
    fn put(&mut self, bytes: &[u8]) {
        if !self.why.is_null() {
            return;
        }
        let k = bytes.len() as u32;
        if k > self.cap - self.n {
            self.why = CText::of(c"too_long");
            return;
        }
        let at = self.n as usize;
        STATE.record.with_mut(|b| b[at..at + bytes.len()].copy_from_slice(bytes));
        self.n += k;
    }

    /// One byte (uifac_put8).
    fn put8(&mut self, v: u32) {
        self.put(&[v as u8]);
    }

    /// Four bytes, least significant first (uifac_put32).
    fn put32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }

    /// A record of the menu's memory by a guarded read; None and "memory" when NULL or unreadable (uifac_read).
    fn read<T: x4::mem::Plain>(&mut self, from: Address) -> Option<T> {
        if !self.why.is_null() {
            return None;
        }
        let value = if from.is_null() { None } else { from.read::<T>() };
        if value.is_none() {
            self.why = CText::of(c"memory");
        }
        value
    }

    /// A string by guarded reads, NULL as the tag when `nullable` (uifac_string).
    fn string(&mut self, s: Address, nullable: bool) {
        let mut text = [0u8; STRING_MAX as usize + 1];
        let mut length = 0u32;
        if !self.why.is_null() {
            return;
        }
        if s.is_null() {
            if nullable {
                self.put8(STR_NULL);
            } else {
                self.why = CText::of(c"string");
            }
            return;
        }
        if !cstr(s, &mut text, &mut length) {
            self.why = CText::of(c"string");
            return;
        }
        self.put8(length);
        self.put(&text[..length as usize]);
    }

    /// An array's count, "array" past the limit (uifac_count).
    fn count(&mut self, v: u64) -> u32 {
        if v > ARRAY_MAX {
            if self.why.is_null() {
                self.why = CText::of(c"array");
            }
            return 0;
        }
        v as u32
    }

    /// A counted list of strings (uifac_strings).
    fn strings(&mut self, list: Address, count: u64) {
        let n = self.count(count);
        if n != 0 && list.is_null() && self.why.is_null() {
            self.why = CText::of(c"array");
        }
        self.put8(n);
        let mut i = 0u32;
        while i < n && self.why.is_null() {
            if let Some(s) = self.read::<Address>(list.offset(8 * i as usize)) {
                self.string(s, false);
            }
            i += 1;
        }
    }
}

/// A C string from the menu's memory by guarded reads (32 bytes at a time, else one): true with `out` NUL-ended
/// and its length, false when unreadable or longer than STRING_MAX (uifac_cstr; ui_inventory.h calls it too).
pub fn cstr(s: Address, out: &mut [u8; STRING_MAX as usize + 1], length: &mut u32) -> bool {
    let mut n = 0u32;
    while !s.is_null() {
        let mut chunk = [0u8; 32];
        let mut want = 32usize;
        match s.offset(n as usize).read::<[u8; 32]>() {
            Some(read) => chunk = read,
            None => {
                let Some(one) = s.offset(n as usize).read::<u8>() else { return false };
                chunk[0] = one;
                want = 1;
            }
        }
        for &byte in &chunk[..want] {
            if byte == 0 {
                out[n as usize] = 0;
                *length = n;
                return true;
            }
            if n >= STRING_MAX {
                return false;
            }
            out[n as usize] = byte;
            n += 1;
        }
    }
    false
}

/// A float argument in xmm0..3, where the guard's shared routine saved them below its frame (uifac_xmm).
fn xmm(frame: Address, i: u32) -> u32 {
    frame.offset((16 * i as usize).wrapping_sub(XMM_SAVE_BELOW_FRAME)).load_plain::<u32>()
}

/// A double argument in xmm0..3, as `xmm`.
fn xmm_double(frame: Address, i: u32) -> f64 {
    frame.offset((16 * i as usize).wrapping_sub(XMM_SAVE_BELOW_FRAME)).load_plain::<f64>()
}

/// The call's arguments into the record by the claim's spec: true, or false and `w.why` (uifac_encode).
fn encode(c: &Claim, frame: Address, w: &mut Writer) -> bool {
    let spec = c.spec();
    let mut i = 0u32;
    while (i as usize) < spec.len() && w.why.is_null() {
        let a = c_api::guard_arg(frame, i);
        match spec[i as usize] {
            b'I' => encode_component(w, a),
            b'C' => {
                w.put8(u32::from(a != 0));
                if a != 0 {
                    encode_component(w, a);
                }
            }
            letter @ (b'U' | b'u') => encode_unit(w, a, letter == b'u'),
            b'r' | b'i' => w.put32(a as u32),
            b's' | b'F' => w.string(Address::new(a as usize), false),
            b'X' => encode_other_faction(w, Address::new(a as usize)),
            b'w' if text_is(Address::new(a as usize), WAR_REASON) => {} // the same everywhere: not sent
            b'v' if xmm(frame, i) == WAR_STEP.to_bits() => {}
            b'w' | b'v' => w.why = CText::of(c"no_war"),
            b'b' => w.put8(u32::from((a & 0xff) != 0)),
            b'f' => w.put32(if i >= 4 { a as u32 } else { xmm(frame, i) }),
            b'd' => {
                if i < 4 {
                    w.why = CText::of(c"double");
                } else {
                    w.put32(a as u32);
                    w.put32((a >> 32) as u32);
                }
            }
            b'n' | b'H' => {}
            b'h' if !(f64::MIN_POSITIVE..=PAD_HOLD).contains(&xmm_double(frame, i)) => {
                w.why = CText::of(c"duration");
            }
            b'h' => {} // the run holds it as long as we do
            // with the orders of this player's this PC has seen made, as an event of the queue family
            b'q' if a <= u64::from(u32::MAX) => {
                w.put32(a as u32);
                w.put32(c_api::orders_seen());
            }
            b'q' => w.why = CText::of(c"index"),
            b'W' => encode_weapons(w, Address::new(a as usize), c_api::guard_arg(frame, i + 1) as u32),
            b'P' => {
                if let Some(place) = w.read::<[u32; PLACE]>(Address::new(a as usize)) {
                    place.iter().for_each(|&part| w.put32(part));
                }
            }
            b'B' => encode_blacklist(w, Address::new(a as usize)),
            b'G' => encode_fight_rule(w, Address::new(a as usize)),
            b'T' => encode_trade_rule(w, Address::new(a as usize)),
            b'L' => encode_logo(w, Address::new(a as usize)),
            b'O' => encode_supplies(w, Address::new(a as usize), c_api::guard_arg(frame, i + 1)),
            _ => w.why = CText::of(c"spec"),
        }
        i += 1;
    }
    w.why.is_null()
}

/// A component as its reference ('I', and 'C' when there is one).
fn encode_component(w: &mut Writer, runtime: u64) {
    if runtime == 0 || c_api::component_of(runtime).is_null() || c_api::check_of(runtime) == 0 {
        w.why = CText::of(c"unmapped");
        return;
    }
    let mut reference = [0u8; REF_BYTES];
    c_api::put_ref(&mut reference, runtime);
    w.put(&reference);
}

/// A fleet unit's number, alike on every PC ('U'; 'u': or 0, none).
fn encode_unit(w: &mut Writer, number: u64, or_none: bool) {
    if unit_company(number).is_none() && !(or_none && number == 0) {
        w.why = CText::of(c"unmapped");
        return;
    }
    w.put32(number as u32);
    w.put32((number >> 32) as u32);
}

/// Another faction's ID ('X'); a player's company is not one: a war between players is not a click of the faction
/// page.
fn encode_other_faction(w: &mut Writer, id: Address) {
    let mut text = [0u8; STRING_MAX as usize + 1];
    let mut length = 0u32;
    if cstr(id, &mut text, &mut length) {
        let id = &text[..length as usize];
        if id == HOSTS || id.starts_with(POOL) {
            w.why = CText::of(c"company");
        }
    }
    w.string(id, false);
}

/// Whether the menu's string at `at` is `text`.
fn text_is(at: Address, text: &[u8]) -> bool {
    let mut read = [0u8; STRING_MAX as usize + 1];
    let mut length = 0u32;
    cstr(at, &mut read, &mut length) && read[..length as usize] == *text
}

/// A BlacklistInfo2 ('B').
fn encode_blacklist(w: &mut Writer, at: Address) {
    let Some(b) = w.read::<Blacklist>(at) else { return };
    w.put32(b.id);
    w.string(b.kind, false);
    w.string(b.name, false);
    w.put8(u32::from(b.use_macro_whitelist != 0));
    w.strings(b.macros, u64::from(b.macro_count));
    w.put8(u32::from(b.use_faction_whitelist != 0));
    w.strings(b.factions, u64::from(b.faction_count));
    w.string(b.relation, true);
    w.put8(u32::from(b.hazardous != 0));
}

/// A FightRuleInfo with its faction settings ('G').
fn encode_fight_rule(w: &mut Writer, at: Address) {
    let Some(g) = w.read::<FightRule>(at) else { return };
    let n = w.count(u64::from(g.faction_count));
    if n != 0 && g.factions.is_null() && w.why.is_null() {
        w.why = CText::of(c"array");
    }
    w.put32(g.id as u32);
    w.string(g.name, false);
    w.put8(n);
    let mut e = 0u32;
    while e < n && w.why.is_null() {
        let at = g.factions.offset(size_of::<FactionSetting>() * e as usize);
        let Some(s) = w.read::<FactionSetting>(at) else { break };
        w.string(s.faction, false);
        w.string(s.civilian, true);
        w.string(s.military, true);
        e += 1;
    }
}

/// A TradeRuleInfo ('T').
fn encode_trade_rule(w: &mut Writer, at: Address) {
    let Some(t) = w.read::<TradeRule>(at) else { return };
    w.put32(t.id);
    w.string(t.name, false);
    w.strings(t.factions, u64::from(t.faction_count));
    w.put8(u32::from(t.is_whitelist != 0));
}

/// A UILogo ('L').
fn encode_logo(w: &mut Writer, at: Address) {
    let Some(l) = w.read::<Logo>(at) else { return };
    w.string(l.file, false); // X4 reads it without a look
    w.string(l.icon, true);
    w.put8(u32::from(l.is_personal != 0));
}

/// WeaponSystemInfos with their count from the next argument ('W').
fn encode_weapons(w: &mut Writer, list: Address, count: u32) {
    let n = w.count(u64::from(count));
    w.put8(n);
    for e in 0..n as usize {
        let Some(weapon) = w.read::<Weapon>(list.offset(size_of::<Weapon>() * e)) else { break };
        w.string(weapon.id, false);
        w.put8(u32::from(weapon.is_active != 0));
    }
}

/// SupplyOverrides with their count from the next argument ('O').
fn encode_supplies(w: &mut Writer, list: Address, count: u64) {
    let n = w.count(count);
    if n != 0 && list.is_null() && w.why.is_null() {
        w.why = CText::of(c"array");
    }
    w.put8(n);
    let mut e = 0u32;
    while e < n && w.why.is_null() {
        let Some(s) = w.read::<Supply>(list.offset(size_of::<Supply>() * e as usize)) else { break };
        w.string(s.macro_name, true);
        w.put32(s.amount as u32);
        e += 1;
    }
}

/// A refusal of a capture: counted, and a row while the ring has room (uifac_note).
pub fn note(what: CText, why: CText) {
    STATE.refused.fetch_add(1, SeqCst);
    let head = STATE.ring_head.get();
    if head.wrapping_sub(STATE.ring_tail.get()) >= RING {
        return;
    }
    STATE.ring.set_at((head % RING) as usize, Refusal { tick: c_api::issued(), what, why });
    STATE.ring_head.set(head.wrapping_add(1));
}

/// Whether this PC makes the call though `answerer`'s gives the answer: a script's word that is nobody's, about a
/// thing of this player's company (uifac_owners_call).
fn owners_call(c: &Claim, frame: Address, slot: u32, answerer: u32) -> bool {
    // sent from the answerer's PC it is another company's thing and refused
    if answerer == 0 || c_api::owners_word() == 0 || c.subject < 0 || c.pred == PRED_TOKEN {
        return false;
    }
    let mine = slot_relation(slot).faction();
    if mine.is_null() || mine == slot_relation(answerer).faction() {
        return false;
    }
    let thing = c_api::component_of(c_api::guard_arg(frame, c.subject as u32));
    !thing.is_null() && c_api::owner_of(thing) == mine
}

/// The claimed call in a local phase: 1 handled (`ret` the menu's answer), 0 not this family's (`ret` kept).
pub fn claim_decide(index: u32, frame: Address, ret: Option<Word<u64>>) -> i32 {
    let claim = if index < GUARD_ENTRIES_MAX { STATE.claim_at.at(index as usize) } else { None };
    if !STATE.armed.is_set() || c_api::families() & FAMILY_FACTION == 0 {
        return 0;
    }
    let Some(claim) = claim else { return reads_resolve::resolve(index, frame, ret) };
    let c = STATE.claims.at(usize::from(claim));
    let slot = c_api::capture_slot();
    let ret = ret.expect("uifac_claim_decide ret");
    // captured or refused: the page reads the struct
    let is_record = c.spec().first() == Some(&b'H');
    ret.set(if is_record { c_api::empty_record(index, frame) } else { 0 });
    if !(1..=PLAYER_SLOTS).contains(&slot) {
        note(c.name, CText::of(c"slot"));
        return 1;
    }
    // X4's page asks for its pad every 4 s: the last word of this PC still holds it
    let pad = (c.spec() == b"Ih").then(|| c_api::guard_arg(frame, 0));
    if pad == Some(STATE.pad.get()) && c_api::issued() < STATE.pad_again.get() {
        return 1;
    }
    if c.entity != 0 {
        let relation = slot_relation(slot);
        let refused = match relation {
            Relation::None => true,
            Relation::Same(_) => false,
            Relation::Other(_) => c_api::settings_slot_ready(slot) == 0,
        };
        if refused {
            let why = if matches!(relation, Relation::None) { c"no_faction" } else { c"player_entity" };
            note(c.name, CText::of(why));
            return 1;
        }
    }
    let mut w = Writer { n: 0, cap: RECORD_MAX as u32, why: CText::NULL };
    let mut token = 0u32;
    // C's functions: the replay may be the C half while this module is Rust's
    let answerer = c_api::answerer();
    w.put8(u32::from(claim));
    if c.pred == PRED_TOKEN {
        // another PC makes this one for all, or has made it: its token, for the mod's Lua here to know the thing by
        token = if answerer == 0 {
            tokens_resolve::next_own(slot)
        } else {
            tokens_resolve::theirs(answerer, c_api::take_made())
        };
        w.put32(token);
    }
    if !encode(&c, frame, &mut w) {
        note(c.name, w.why);
        return 1;
    }
    let owners = owners_call(&c, frame, slot, answerer);
    // as this PC's own answer: counted, and waiting before its window opens
    let was = owners.then(|| c_api::mute_slot(-1));
    let sent = parts_write::send(w.n);
    if let Some(answerers) = was {
        c_api::mute_slot(answerers);
        STATE.owners_calls.fetch_add(1, SeqCst);
    }
    if let Err(why) = sent {
        note(c.name, why);
        return 1;
    }
    if token != 0 && answerer == 0 {
        STATE.token_seq.bump();
    }
    if let Some(pad) = pad {
        STATE.pad.set(pad);
        STATE.pad_again.set(c_api::issued() + PAD_AGAIN);
    } else if c.name.is(c"RemoveDockingBayReservation") {
        STATE.pad.set(0);
    }
    STATE.captured.fetch_add(1, SeqCst);
    if !is_record {
        ret.set(if c.pred == PRED_TOKEN {
            u64::from(token)
        } else if c.pred == PRED_TRUE {
            1
        } else {
            0
        });
    }
    1
}
