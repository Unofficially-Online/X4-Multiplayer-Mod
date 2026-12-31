//! Running a slot's ready record on every client at the same tick: ownership checked, tokens mapped to X4's IDs,
//! X4's own function called at its guard entry in the slot's faction scope, the outcome folded into the receipt.
use x4::Ordering::SeqCst;
use x4::guard::{self, Filter};
use x4::{Address, CText, Row};

use super::c_api::{self, PLAYER_SLOTS};
use super::fleets_find::unit_company;
use super::records_decode::{Reader, decode};
use super::rules_find::{Owner, rule_owner};
use super::state::STATE;
use super::tokens_resolve::{self, is_token};
use super::types::{
    ACCESS_VIOLATION, ARGS, HASH_SEED, PRED_TOKEN, REF_BYTES, RET_BOOL, RET_ID, RET_LUA, RET_VOID, RX_IDLE,
    RX_READY, STRING_MAX,
};
use super::view_set::{Relation, slot_relation};

/// A record run (1) or skipped (2) into the receipt's hash, with the skip's reason (uifac_fold).
fn fold(slot: u32, claim: u32, ran: u32, result: i32, why: CText) {
    let mut b = [0u8; 8];
    b[0] = slot as u8;
    b[1] = claim as u8;
    b[2] = ran as u8;
    b[3] = 0;
    b[4..8].copy_from_slice(&(result as u32).to_le_bytes());
    STATE.hash.set(c_api::fnv(&b, STATE.hash.get() ^ HASH_SEED));
    if let Some(text) = why.bytes() {
        STATE.hash.set(c_api::fnv(text, STATE.hash.get()));
    }
}

/// Where a claimed function is: a test's stand-in, else its guard entry in the image (uifac_entry_of).
fn entry_of(claim: u32) -> Address {
    if let Some(entry) = c_api::entry_stand_in(claim) {
        return entry;
    }
    let guard = u32::from(STATE.guard_of.at(claim as usize));
    x4::image::address_in(c_api::image_base(), c_api::guard_rva(guard))
}

/// The player slot whose company `owner` is; None: no player's (uifac_company_of).
fn company_of(owner: Address) -> Option<u32> {
    let slots = c_api::slot_count().min(PLAYER_SLOTS);
    (1..=slots).find(|&slot| !owner.is_null() && slot_relation(slot).faction() == owner)
}

/// A rule ID of a record: a token becomes X4's ID; a positive ID must name a rule of `faction`, or, `shared`, of
/// a company whose slot `holder` becomes. 1, 0 and why (skip), -1 and why (stop) (uifac_rule_ok).
fn rule_ok(
    kind: u32,
    id: &mut i32,
    faction: Address,
    shared: bool,
    holder: &mut u32,
    why: &mut CText,
) -> i32 {
    let mut v = *id;
    if is_token(v) {
        let Some(real) = tokens_resolve::find(kind, v as u32) else {
            STATE.tokens_unknown.fetch_add(1, SeqCst);
            *why = CText::of(c"token");
            return 0;
        };
        if real == 0 {
            *why = CText::of(c"depends");
            return 0;
        }
        v = real;
        *id = v;
    }
    if v <= 0 {
        return 1; // none named (-1: the controllable's own setting off), X4 answers it as it does
    }
    match rule_owner(kind, v) {
        Owner::Unreadable => {
            *why = CText::of(c"rules_unreadable");
            -1
        }
        Owner::None => {
            *why = CText::of(c"gone");
            0
        }
        Owner::Found(owner) if owner != faction => match company_of(owner) {
            // X4's pages offer a company its own rules alone; a mod that knows one player keeps one list for all
            Some(slot) if shared => {
                STATE.friends_rules.fetch_add(1, SeqCst);
                *holder = slot;
                1
            }
            _ => {
                *why = CText::of(c"not_owner");
                0
            }
        },
        Owner::Found(_) => 1,
    }
}

/// Why a fleet unit among the arguments is not the slot's to change, NULL when each is of its company's fleets.
fn units_refused(spec: &[u8], a: &[u64; ARGS], faction: Address) -> CText {
    for (letter, &number) in spec.iter().zip(a) {
        if !matches!(letter, b'U' | b'u') || number == 0 {
            continue;
        }
        match unit_company(number) {
            None => return CText::of(c"gone"),
            Some(company) if company != faction => return CText::of(c"not_owner"),
            Some(_) => {}
        }
    }
    CText::NULL
}

/// A fresh row in `what` with one word (C's `status_begin` + `status_word`).
fn answer_word(what: &mut [u8], word: &str) {
    Row::begin(what).word(word);
}

/// The answer of a skip: "<claim> skipped=<why>".
fn answer_skip(what: &mut [u8], name: CText, skip: CText) {
    Row::begin(what).word_ctext(name).ctext("skipped", skip);
}

/// Runs slot k's ready record (the apply, after the Lua half's subject check; `self_text` the slot's faction ID):
/// 1 X4's function ran, 0 skipped (the same everywhere), -1 stop; `what` says which (uifac_run).
pub fn apply(slot: u32, self_text: CText, refused: CText, what: &mut [u8]) -> i32 {
    answer_word(what, "ui_faction_run");
    if !(1..=PLAYER_SLOTS).contains(&slot) {
        return -1;
    }
    let x = &STATE.rx[(slot - 1) as usize];
    if x.state.get() != RX_READY {
        return -1;
    }
    let c = STATE.claims.at(x.claim.get() as usize);
    x.state.set(RX_IDLE);
    if STATE.view_open.is_set() {
        answer_word(what, "ui_faction_view_open");
        return -1; // an apply inside a menu's view: never
    }
    let mut skip = refused;
    let mut faction = Address::NULL;
    let mut a = [0u64; ARGS];
    let mut bits = 0u32;
    let mut subject_at = -1i32;
    let mut other_at = 0i32;
    STATE.arena_used.set(0);
    if skip.is_null() {
        let empty = match self_text.bytes() {
            None => true,
            Some(text) => text.is_empty() || text.len() > STRING_MAX as usize,
        };
        if empty {
            skip = CText::of(c"no_faction");
        }
    }
    if skip.is_null() {
        let at = 1 + if c.pred == PRED_TOKEN { 4 } else { 0 };
        let mut r = Reader {
            rx: (slot - 1) as usize,
            n: x.length.get(),
            at,
            why: CText::NULL,
            run: true,
            self_text,
            other_at,
        };
        if decode(&c, &mut r, &mut a, &mut bits, &mut subject_at) < 0 {
            answer_word(what, "ui_faction_record");
            return -1;
        }
        other_at = r.other_at;
    }
    // the components, the subject, which the Lua half checked, and another one: gone is the same everywhere, a
    // check that differs stops
    for at in [subject_at, other_at] {
        if !skip.is_null() || at <= 0 {
            continue;
        }
        let at = at as usize;
        let mut reference = [0u8; REF_BYTES];
        x.buf.with_mut(|b| reference.copy_from_slice(&b[at..at + REF_BYTES]));
        let mut runtime = 0u64;
        let resolved = c_api::resolve(&reference, &mut runtime);
        if resolved < 0 {
            answer_word(what, "ui_ref_mismatch");
            return -1;
        }
        if resolved == 0 {
            skip = CText::of(c"gone");
        }
    }
    let mut relation = 0;
    if skip.is_null() {
        let r = slot_relation(slot);
        faction = r.faction();
        relation = r.value();
        let player = self_text.is(c"player");
        match r {
            Relation::None => skip = CText::of(c"no_faction"),
            Relation::Same(_) if !player => {
                answer_word(what, "ui_faction_view");
                return -1;
            }
            Relation::Other(_) if player => {
                answer_word(what, "ui_faction_view"); // the two readings differ
                return -1;
            }
            _ => {}
        }
    }
    if skip.is_null() && c.entity != 0 && relation != 0 && c_api::settings_slot_ready(slot) == 0 {
        skip = CText::of(c"player_entity");
    }
    let spec = c.spec();
    // faction ID arguments: "player" is the slot's faction; another faction's settings are not the slot's to change
    let mut i = 0usize;
    while skip.is_null() && i < spec.len() && i < ARGS {
        if spec[i] == b'F' {
            let s = c_api::text_at(Address::new(a[i] as usize));
            if s.is(c"player") {
                a[i] = c_api::text_address(self_text).value() as u64;
            } else if s.is_null() || s.bytes() != self_text.bytes() {
                skip = CText::of(c"not_owner");
            }
        }
        i += 1;
    }
    if skip.is_null() {
        skip = units_refused(spec, &a, faction);
    }
    // an order's place: an order this player made may have come in elsewhere than their menu had it
    if let Some(i) = spec.iter().position(|&letter| letter == b'q').filter(|_| skip.is_null()) {
        let subject = usize::try_from(c.subject).ok().and_then(|at| a.get(at)).copied().unwrap_or(0);
        a[i] = u64::from(c_api::order_place(slot, subject, a[i] as u32, (a[i] >> 32) as u32));
    }
    // rule IDs: a token becomes X4's ID, a named rule must be the slot faction's; a create's is X4's. Another
    // player's company's may be given to a ship of one's own and be brought up to date, in its owner's scope:
    // X4 builds what the list lets through by whose it is. It is not removed and is nobody else's default.
    let mut scope_of = slot;
    let mut i = 0usize;
    while skip.is_null() && i < spec.len() && i < ARGS {
        let letter = spec[i];
        // B, G, T: the record's ID in the arena (its first field); r: the argument
        let record = Address::new(a[i] as usize);
        if !matches!(letter, b'r' | b'B' | b'G' | b'T') {
            i += 1;
            continue;
        }
        if c.pred == PRED_TOKEN {
            if letter != b'r' {
                record.store_plain::<i32>(0);
            }
            i += 1;
            continue;
        }
        let mut id = if letter == b'r' { a[i] as i32 } else { record.load_plain::<i32>() };
        let mut why = CText::NULL;
        let mut holder = slot;
        let shared = letter != b'r' || c.subject >= 0;
        let ok = rule_ok(u32::from(c.kind), &mut id, faction, shared, &mut holder, &mut why);
        if letter != b'r' {
            record.store_plain::<i32>(id); // C's rule_ok writes through the pointer
            scope_of = holder;
        }
        if ok < 0 {
            Row::begin(what).word("ui_faction_").append_ctext(why);
            return -1;
        }
        if ok == 0 {
            skip = why;
        }
        if letter == b'r' {
            a[i] = i64::from(id) as u64;
        }
        i += 1;
    }
    if !skip.is_null() {
        if c.pred == PRED_TOKEN && x.token.get() != 0 {
            tokens_resolve::put(u32::from(c.kind), x.token.get(), 0); // its dependants are skipped too
        }
        fold(slot, x.claim.get(), 2, 0, skip);
        STATE.skipped.fetch_add(1, SeqCst);
        answer_skip(what, c.name, skip);
        return 0;
    }
    // the Lua half makes the call, in the slot's scope and with what X4's page does around it: checked, and named
    if c.ret == RET_LUA {
        let says = spec.iter().zip(&a).rfind(|(letter, _)| matches!(letter, b's' | b'X'));
        fold(slot, x.claim.get(), 1, 0, CText::NULL);
        STATE.ran.fetch_add(1, SeqCst);
        let text = says.map_or(CText::NULL, |(_, &at)| c_api::text_at(Address::new(at as usize)));
        Row::begin(what).word_ctext(c.name).ctext("says", text);
        return 1;
    }
    let scope = c_api::trade_scope_enter(scope_of);
    if scope < 0 {
        if c.pred == PRED_TOKEN && x.token.get() != 0 {
            tokens_resolve::put(u32::from(c.kind), x.token.get(), 0);
        }
        fold(slot, x.claim.get(), 2, 0, CText::of(c"no_scope"));
        STATE.skipped.fetch_add(1, SeqCst);
        answer_skip(what, c.name, CText::of(c"no_scope"));
        return 0;
    }
    if scope != 0 {
        STATE.scopes.fetch_add(1, SeqCst);
    } else {
        STATE.scope_same.fetch_add(1, SeqCst);
    }
    // slot k's own player settings (factions mode): X4's player holds slot k's values for the call
    let settings = c.entity != 0 && relation != 0;
    if settings && c_api::settings_apply_enter(slot) == 0 {
        c_api::trade_scope_leave();
        answer_word(what, "player_settings_scope");
        return -1;
    }
    let entry = entry_of(x.claim.get());
    let f = f32::from_bits(bits);
    let called = guard::catch(Filter::AccessViolation, || call(entry, spec, &a, f));
    let fault = called.is_err();
    let result = called.unwrap_or(0);
    let held = if settings { c_api::settings_apply_leave(i32::from(!fault)) != 0 } else { true };
    let left = c_api::trade_scope_leave();
    if fault {
        answer_word(what, "ui_fault");
        return -1;
    }
    if left == 0 {
        answer_word(what, "ui_faction_scope");
        return -1;
    }
    if !held {
        answer_word(what, "player_settings_scope");
        return -1;
    }
    let value = if c.ret == RET_ID {
        result as u32 as i32
    } else if c.ret == RET_BOOL {
        (result & 0xff) as i32
    } else {
        0
    };
    if c.pred == PRED_TOKEN {
        tokens_resolve::put(u32::from(c.kind), x.token.get(), value);
    }
    fold(slot, x.claim.get(), 1, value, CText::NULL);
    STATE.ran.fetch_add(1, SeqCst);
    let mut row = Row::begin(what);
    row.word_ctext(c.name).append_text(if scope != 0 { " scope" } else { "" }).append_text(if settings {
        " settings"
    } else {
        ""
    });
    if c.ret != RET_VOID {
        row.append_text("=").append_int(value);
    }
    1
}

/// Calls X4's claimed function at `entry` in the claim's shape (float; handle, float; handle, double; the relation
/// boost's; six words). Inside the run's AV guard: a NULL entry raises the access violation C's call through NULL raises.
fn call(entry: Address, spec: &[u8], a: &[u64; ARGS], f: f32) -> u64 {
    let mut result = 0u64;
    if spec.first() == Some(&b'f') {
        match entry.as_c_fn::<extern "C" fn(f32)>() {
            Some(function) => function(f),
            None => guard::raise(ACCESS_VIOLATION),
        }
    } else if spec.get(1) == Some(&b'f') {
        match entry.as_c_fn::<extern "C" fn(u64, f32)>() {
            Some(function) => function(a[0], f),
            None => guard::raise(ACCESS_VIOLATION),
        }
    } else if spec.get(1) == Some(&b'h') {
        match entry.as_c_fn::<extern "C" fn(u64, f64)>() {
            Some(function) => function(a[0], f64::from_bits(a[1])),
            None => guard::raise(ACCESS_VIOLATION),
        }
    } else if spec == b"IFsffd" {
        // SetRelationBoostToFaction: a float in xmm3, a float and a double on the stack
        let value = f32::from_bits(a[3] as u32);
        let decay = f32::from_bits(a[4] as u32);
        let delay = f64::from_bits(a[5]);
        match entry.as_c_fn::<extern "C" fn(u64, u64, u64, f32, f32, f64)>() {
            Some(function) => function(a[0], a[1], a[2], value, decay, delay),
            None => guard::raise(ACCESS_VIOLATION),
        }
    } else {
        match entry.as_c_fn::<extern "C" fn(u64, u64, u64, u64, u64, u64) -> u64>() {
            Some(function) => result = function(a[0], a[1], a[2], a[3], a[4], a[5]),
            None => guard::raise(ACCESS_VIOLATION),
        }
    }
    result
}
