//! The five claimed guard entries' decisions at a click (UI thread, local phase): the target system's PerformAction,
//! TransportPlayerToTarget, TeleportPlayerTo with its apply, PerformCompSlotPlayerAction and StartControlPanelHack.
use x4::c::Word;
use x4::float::to_u32_c;
use x4::guard::{self, Filter};
use x4::{Address, CText, data};

use super::c_api::{self, LuaFn, MessageDetails, REF, SLOTS, TeleportFn, Why};
use super::classes_read::{
    CLASS_AIRLOCK, CLASS_CONTROL, CLASS_HACK, CLASS_PERSON, CLASS_SCAN, CLASS_TELEPORT, CLASS_TRANSPORT,
    action, class, container_kind, is_zone, name,
};
use super::clicks_encode::{capture, hack_may, hack_question, local_scan, refuse, slot_terminal, talk_click};
use super::performs_filter::{call, position_of};
use super::state::{STATE, bump};
use super::types::{MODE_PASS, MODE_PEEK, NAME_MAX, TELEPORT_NAME, TRANSPORT_NAME, TYPE_MAX};

/// The counter of a click X4 runs as its own on this client: a hack's question, a scan's start or a menu.
fn local_counter(class: u32) -> &'static x4::AtomicI64 {
    if class == CLASS_HACK {
        &STATE.counts.hack_menus
    } else if class == CLASS_SCAN {
        &STATE.counts.scans
    } else if c_api::menu_kind(class) >= 0 {
        &STATE.counts.consoles
    } else {
        &STATE.counts.menus
    }
}

/// X4's UIComponentSlot at `arg` read as C reads it (16 bytes: the component, the connection's address).
fn slot_at(arg: Address) -> Option<(u64, Address)> {
    let words = arg.read::<[u64; 2]>()?;
    Some((words[0], Address::new(words[1] as usize)))
}

/// Lua's PerformAction(messageID, n) of the target system; frame argument 0 is the lua_State.
pub fn action_decide(index: u32, frame: Address, ret: Word<u64>) -> i32 {
    ret.set(0);
    if !STATE.arming.armed.is_set() || index != STATE.arming.action_index.get() {
        return 0;
    }
    let lua = Address::new(c_api::guard_arg(frame, 0) as usize);
    let mut name_buffer = [0u8; NAME_MAX + 1];
    bump(&STATE.counts.instant);
    // How far a refused call came, for the guard's row.
    c_api::guard_detail(CText::of(c"action/state"));
    if c_api::capture_now() == 0 || c_api::capturing() == 0 || lua.is_null() {
        return refuse(index, ret);
    }
    let (Some(lua_number), Some(message_fn), Some(details_fn)) =
        (STATE.functions.lua_number.get(), STATE.functions.message.get(), STATE.functions.details.get())
    else {
        return refuse(index, ret);
    };
    let id = c_api::lua_number(lua_number, lua, 1);
    let number = c_api::lua_number(lua_number, lua, 2);
    c_api::guard_detail(CText::of(c"action/message"));
    if !(1.0..4_294_967_296.0).contains(&id) || !(1.0..=256.0).contains(&number) {
        return refuse(index, ret);
    }
    let mut details = MessageDetails::ZERO;
    let found = guard::catch(Filter::AccessViolation, || {
        let message = c_api::message(message_fn, to_u32_c(id));
        if !message.is_null() {
            c_api::details(details_fn, &mut details, to_u32_c(id));
        }
        message
    });
    let Ok(message) = found else {
        bump(&STATE.counts.faults);
        return refuse(index, ret);
    };
    if message.is_null() || details.component == 0 {
        return refuse(index, ret);
    }
    let container = match message.offset(data::ui_message::proposed::ACTION_CONTAINER).read::<Address>() {
        Some(container) if !container.is_null() => container,
        _ => return refuse(index, ret),
    };
    let kind = container_kind(container);
    let action_index = to_u32_c(number).wrapping_sub(1);
    if kind < 0 {
        c_api::guard_detail(CText::of(c"action/container"));
        return refuse(index, ret);
    }
    bump(&STATE.counts.peeks);
    let klass = class(container, action_index, kind);
    c_api::guard_detail_class(klass);
    let act = if klass == CLASS_CONTROL { action(container, action_index, kind != 0) } else { Address::NULL };
    STATE.call.seen_position.set(position_of(act)); // as the peek notes it
    if klass == CLASS_PERSON {
        STATE.call.last.set(klass);
        let slot = c_api::capture_slot();
        let walking = c_api::capture_slot() >= 2 && c_api::own_walking() != 0;
        let person_action = action(container, action_index, kind != 0);
        return if talk_click(slot, walking, klass, person_action, details.component) {
            1
        } else {
            refuse(index, ret)
        };
    }
    if klass == CLASS_HACK && !hack_question(details.component, details.connection()) {
        STATE.call.last.set(klass);
        return refuse(index, ret);
    }
    // The menu or the scan's start: X4's own, this client's.
    if klass == CLASS_HACK
        || local_scan(c_api::capture_slot(), klass)
        || super::clicks_encode::local_workbench(c_api::capture_slot(), klass)
        || slot_terminal(c_api::capture_slot(), klass, c_api::component_of(details.component))
    {
        let original = match STATE.seams.lua_original.get() {
            Some(test) => Some(test),
            None if index < c_api::guard_max() => c_api::code::<LuaFn>(c_api::guard_trampoline(index)),
            None => None,
        };
        STATE.call.last.set(klass);
        let Some(original) = original else { return refuse(index, ret) };
        let Ok(results) = guard::catch(Filter::AccessViolation, || c_api::lua_call(original, lua)) else {
            bump(&STATE.counts.faults);
            return refuse(index, ret);
        };
        bump(local_counter(klass));
        ret.set(i64::from(results) as u64);
        return 1;
    }
    let length = name(details.connection(), &mut name_buffer);
    capture(index, ret, 0, details.component, &name_buffer, length, action_index, klass)
}

/// The transporter menu's TransportPlayerToTarget(UIComponentSlot target), by reference.
pub fn transport_decide(index: u32, frame: Address, ret: Word<u64>) -> i32 {
    ret.set(0);
    if !STATE.arming.armed.is_set() || index != STATE.arming.transport_index.get() {
        return 0;
    }
    let k = c_api::capture_slot();
    let arg = Address::new(c_api::guard_arg(frame, 0) as usize);
    if c_api::capture_now() == 0 || c_api::capturing() == 0 || arg.is_null() {
        return refuse(index, ret);
    }
    let (component, connection) = match slot_at(arg) {
        Some((component, connection)) if component != 0 => (component, connection),
        _ => return refuse(index, ret),
    };
    // X4's own player: the command itself, on every client. A zone is "Use Spacesuit"; any other target is a place
    // to travel to, sent with its transporter connection's name.
    if k == 1 {
        if !is_zone(c_api::component_of(component)) {
            let mut name_buffer = [0u8; NAME_MAX + 1];
            let length = if connection.is_null() { 0 } else { name(connection, &mut name_buffer) };
            if length == 0 || length > NAME_MAX {
                return refuse(index, ret);
            }
            bump(&STATE.counts.transports);
            bump(&STATE.counts.travels);
            return capture(index, ret, 0, component, &name_buffer, length, 0, CLASS_TRANSPORT);
        }
        bump(&STATE.counts.transports);
        return capture(index, ret, 0, component, TRANSPORT_NAME, TRANSPORT_NAME.len(), 0, CLASS_TRANSPORT);
    }
    // A walking slot 2..N and a place: the same command as slot 1's (pilot_foot_transport carries it at the apply).
    if (2..=SLOTS).contains(&k)
        && c_api::transport_installed() != 0
        && c_api::own_walking() != 0
        && !is_zone(c_api::component_of(component))
    {
        let mut name_buffer = [0u8; NAME_MAX + 1];
        let length = if connection.is_null() { 0 } else { name(connection, &mut name_buffer) };
        if length == 0 || length > NAME_MAX {
            return refuse(index, ret);
        }
        bump(&STATE.counts.transports);
        bump(&STATE.counts.travels);
        return capture(index, ret, 0, component, &name_buffer, length, 0, CLASS_TRANSPORT);
    }
    if !(2..=SLOTS).contains(&k)
        || c_api::own_walking() == 0
        || c_api::vehicle_may(k) == 0
        || c_api::slot_runtime(k) == 0
        || !is_zone(c_api::component_of(component))
    {
        return refuse(index, ret);
    }
    bump(&STATE.counts.transports);
    capture(index, ret, 0, c_api::slot_runtime(k), TRANSPORT_NAME, TRANSPORT_NAME.len(), 0, CLASS_AIRLOCK)
}

/// X4's own player holds a control position (slot 1 sits) (uics_canon_seated).
fn canon_seated() -> bool {
    match STATE.seams.canon_seated.get() {
        Some(test) => test() != 0,
        None => c_api::canon_seated() != 0,
    }
}

/// Pure suited-teleport gate: slot 1 in X4's suit, or slot 2..N in a live suit with the board ready and idle.
fn suited_allowed(suit_on: bool, k: u32, suited_one: bool, suited_slot: bool) -> bool {
    if !suit_on {
        return false;
    }
    if k == 1 {
        return suited_one;
    }
    (2..=SLOTS).contains(&k) && suited_slot
}

/// Pure arguments check for TeleportPlayerTo(ship, allowcontrolling, instant, force): passenger instant only.
fn teleport_args_ok(ship: u64, allow: u8, instant: u8) -> bool {
    ship != 0 && allow == 0 && instant != 0
}

/// Inputs to the go-to gate across slot 1 and slots 2..N.
struct GotoInput {
    /// Player slot index (1..=SLOTS).
    slot: u32,
    /// True during capture, false during apply.
    capture: bool,
    /// Whether slot 1's canonical player entity exists.
    p1_ready: bool,
    /// Whether slot 1 currently holds a control position.
    canon_seated: bool,
    /// Whether the pilot teleport module is armed, installed, and unfailed.
    teleport_live: bool,
    /// Whether the slot is currently walking on foot.
    walking: bool,
    /// Whether capture is active for this slot.
    capture_match: bool,
    /// Whether suited teleport is currently allowed for this slot.
    suited: bool,
}

/// Pure go-to gate across slot 1 and slots 2..N for both capture and apply.
fn goto_allowed(input: GotoInput) -> bool {
    if input.slot == 1 {
        return input.p1_ready && (!input.canon_seated || input.suited);
    }
    if !(2..=SLOTS).contains(&input.slot) || !input.teleport_live {
        return false;
    }
    if input.capture {
        input.walking || (input.capture_match && input.suited)
    } else {
        input.walking || input.suited
    }
}

/// May slot k take the map's Teleport from its spacesuit (native_gate_suit_teleport): no home ship required.
pub fn goto_suited(k: u32) -> bool {
    suited_allowed(
        STATE.arming.goto_suit_on.is_set(),
        k,
        if k == 1 { c_api::suited_one() != 0 } else { false },
        if (2..=SLOTS).contains(&k) { c_api::suited_slot(k) != 0 } else { false },
    )
}

/// May slot k's player go to another ship this way now: on foot, or in its own spacesuit. The capture asks it of
/// this client's slot, the apply of the event's slot: the same simulation state on every client (uics_goto_may).
pub fn goto_may(k: u32, capture: bool) -> bool {
    if k == 1 {
        return goto_allowed(GotoInput {
            slot: 1,
            capture,
            p1_ready: !c_api::player_one().is_null(),
            canon_seated: canon_seated(),
            teleport_live: false,
            walking: false,
            capture_match: false,
            suited: goto_suited(1),
        });
    }
    if !(2..=SLOTS).contains(&k) || c_api::teleport_live() == 0 {
        return false;
    }
    let walking = if capture { c_api::own_walking() != 0 } else { !c_api::walking_fpc(k).is_null() };
    let capture_match = capture && c_api::capturing() != 0 && c_api::capture_slot() == k;
    goto_allowed(GotoInput {
        slot: k,
        capture,
        p1_ready: false,
        canon_seated: false,
        teleport_live: true,
        walking,
        capture_match,
        suited: goto_suited(k),
    })
}

/// "Go to Ship": the export's TeleportPlayerTo(ship, allowcontrolling, instant, force).
pub fn teleport_decide(index: u32, frame: Address, ret: Word<u64>) -> i32 {
    ret.set(0);
    if !STATE.arming.armed.is_set() || index != STATE.arming.teleport_index.get() {
        return 0;
    }
    let ship = c_api::guard_arg(frame, 0);
    let allow = c_api::guard_arg(frame, 1) as u8;
    let instant = c_api::guard_arg(frame, 2) as u8;
    let force = c_api::guard_arg(frame, 3) as u8;
    STATE.call.last.set(CLASS_TELEPORT);
    // The open map's teleport key: X4's fade would run on this PC only, so the menu's way (c_kept_teleport.h).
    if c_api::capture_now() != 0 && ship != 0 && allow == 0 && instant == 0 && force == 0 {
        c_api::go_ask(ship);
        ret.set(1);
        return 1;
    }
    if c_api::capture_now() == 0
        || c_api::capturing() == 0
        || !teleport_args_ok(ship, allow, instant)
        || !goto_may(c_api::capture_slot(), true)
    {
        bump(&STATE.counts.goto_refused);
        return refuse(index, ret);
    }
    let mut data = [0u8; REF + 6 + TELEPORT_NAME.len()];
    c_api::put_ref(&mut data, ship);
    let mut n = REF;
    data[n] = u8::from(force != 0);
    n += 1;
    data[n..n + 4].copy_from_slice(&CLASS_TELEPORT.to_le_bytes());
    n += 4;
    data[n] = TELEPORT_NAME.len() as u8;
    n += 1;
    data[n..n + TELEPORT_NAME.len()].copy_from_slice(TELEPORT_NAME);
    n += TELEPORT_NAME.len();
    if c_api::push(&data[..n]) == 0 {
        bump(&STATE.counts.goto_refused);
        return refuse(index, ret);
    }
    bump(&STATE.counts.captured);
    bump(&STATE.counts.goto_captured);
    ret.set(1);
    1
}

/// The apply of "Go to Ship": X4's export, slot 1 canonical, slot k inside its scope; a slot that sits by then is
/// stale (uics_goto_run).
pub fn goto_run(slot: u32, runtime: u64, force: u8, why: Why) -> bool {
    let teleport_index = STATE.arming.teleport_index.get();
    let go = match STATE.seams.teleport.get() {
        Some(test) => Some(test),
        None if teleport_index < c_api::guard_max() => {
            c_api::code::<TeleportFn>(c_api::guard_trampoline(teleport_index))
        }
        None => None,
    };
    let go = match go {
        Some(go) if goto_may(slot, false) && !(slot >= 2 && c_api::scope_slot() != slot) => go,
        _ => {
            bump(&STATE.counts.stale);
            bump(&STATE.counts.goto_stale);
            return true;
        }
    };
    // The walking way first, as goto_may.
    let suited = if slot == 1 && !canon_seated() { false } else { goto_suited(slot) };
    if guard::catch(Filter::AccessViolation, || go(runtime, 0, 1, u8::from(force != 0))).is_err() {
        bump(&STATE.counts.faults);
        why.set(c"ui_compslot_fault");
        return false;
    }
    bump(&STATE.counts.applied);
    bump(&STATE.counts.goto_applied);
    if suited {
        bump(&STATE.counts.goto_suits);
    }
    true
}

/// PerformCompSlotPlayerAction(UIComponentSlot *slot, uint32_t index): its class peeked, then the menu, the scan,
/// or the event (uics_claim_decide).
pub fn claim_decide(index: u32, frame: Address, ret: Word<u64>) -> i32 {
    ret.set(0);
    if !STATE.arming.armed.is_set() || index != STATE.arming.export_index.get() {
        return 0;
    }
    let mut name_buffer = [0u8; NAME_MAX + 1];
    let arg = Address::new(c_api::guard_arg(frame, 0) as usize);
    let action = c_api::guard_arg(frame, 1) & 0xffff_ffff;
    if c_api::capture_now() == 0 || c_api::capturing() == 0 || arg.is_null() {
        return refuse(index, ret);
    }
    let (component, connection) = match slot_at(arg) {
        Some((component, connection)) if component != 0 && !connection.is_null() && action <= 255 => {
            (component, connection)
        }
        _ => return refuse(index, ret),
    };
    let mut length = 0;
    while length <= NAME_MAX {
        let Some(c) = connection.offset(length).read::<u8>() else { return refuse(index, ret) };
        name_buffer[length] = c;
        if c == 0 {
            break;
        }
        length += 1;
    }
    if length == 0 || length > NAME_MAX {
        return refuse(index, ret);
    }
    let action = action as u32;
    let name_text = c_api::buffer_text(&name_buffer);
    // The class, asked of X4 itself: the export as a peek (nothing is performed).
    bump(&STATE.counts.peeks);
    if !call(MODE_PEEK, component, name_text, action, 0) {
        return refuse(index, ret);
    }
    let seen = STATE.call.seen.get();
    c_api::guard_detail_class(seen);
    if seen == CLASS_HACK && !hack_question(component, c_api::buffer_address(&name_buffer)) {
        STATE.call.last.set(seen);
        return refuse(index, ret);
    }
    // The menu or the scan's start: X4's own, this client's.
    let seen = STATE.call.seen.get();
    if seen == CLASS_HACK
        || local_scan(c_api::capture_slot(), seen)
        || super::clicks_encode::local_workbench(c_api::capture_slot(), seen)
        || slot_terminal(c_api::capture_slot(), seen, c_api::component_of(component))
    {
        let klass = STATE.call.seen.get();
        STATE.call.last.set(klass);
        if !call(MODE_PASS, component, name_text, action, 0) {
            return refuse(index, ret);
        }
        bump(local_counter(klass));
        ret.set(1);
        return 1;
    }
    capture(index, ret, 1, component, &name_buffer, length, action, STATE.call.seen.get())
}

/// The question's Yes: StartControlPanelHack(UIComponentSlot *target, const char *paneltypeid). The event: the
/// panel's reference, 0, the class, the connection's name, then the type's id (uics_hack_decide).
pub fn hack_decide(index: u32, frame: Address, ret: Word<u64>) -> i32 {
    ret.set(0);
    if !STATE.arming.armed.is_set() || index != STATE.arming.hack_index.get() {
        return 0;
    }
    let mut name_buffer = [0u8; NAME_MAX + 1];
    let mut type_buffer = [0u8; TYPE_MAX + 1];
    let arg = Address::new(c_api::guard_arg(frame, 0) as usize);
    let kind = Address::new(c_api::guard_arg(frame, 1) as usize);
    let target = if c_api::capture_now() == 0 || c_api::capturing() == 0 || arg.is_null() {
        None
    } else {
        slot_at(arg)
    };
    let (component, connection) = match target {
        Some((component, connection))
            if component != 0
                && !connection.is_null()
                && !kind.is_null()
                && hack_may(c_api::capture_slot()) =>
        {
            (component, connection)
        }
        _ => {
            bump(&STATE.counts.hack_refused);
            return refuse(index, ret);
        }
    };
    let length = name(connection, &mut name_buffer);
    let mut typed = 0;
    while typed <= TYPE_MAX {
        let Some(c) = kind.offset(typed).read::<u8>() else {
            typed = 0;
            break;
        };
        type_buffer[typed] = c;
        if c == 0 {
            break;
        }
        typed += 1;
    }
    if length == 0 || typed == 0 || typed > TYPE_MAX {
        bump(&STATE.counts.hack_refused);
        return refuse(index, ret);
    }
    let mut data = [0u8; REF + 6 + NAME_MAX + 1 + TYPE_MAX];
    c_api::put_ref(&mut data, component);
    let mut n = REF;
    data[n] = 0;
    n += 1;
    data[n..n + 4].copy_from_slice(&CLASS_HACK.to_le_bytes());
    n += 4;
    data[n] = length as u8;
    n += 1;
    data[n..n + length].copy_from_slice(&name_buffer[..length]);
    n += length;
    data[n] = typed as u8;
    n += 1;
    data[n..n + typed].copy_from_slice(&type_buffer[..typed]);
    n += typed;
    STATE.call.last.set(CLASS_HACK);
    if c_api::push(&data[..n]) == 0 {
        bump(&STATE.counts.hack_refused);
        return refuse(index, ret);
    }
    bump(&STATE.counts.captured);
    bump(&STATE.counts.hack_captured);
    1
}

#[cfg(test)]
/// Spacesuit and passenger teleport gates for slot 1 and slots 2..N.
mod tests {
    use super::*;

    /// Slot 1 and slots 2..N allow suited teleport whenever the suit switch is on, regardless of home ship.
    #[test]
    fn suited_gate_allows_slot1_and_slots_without_home() {
        assert!(suited_allowed(true, 1, true, false));
        assert!(!suited_allowed(false, 1, true, false));
        assert!(suited_allowed(true, 2, false, true));
        assert!(suited_allowed(true, SLOTS, false, true));
        assert!(!suited_allowed(true, 2, false, false));
        assert!(!suited_allowed(false, 2, false, true));
        assert!(!suited_allowed(true, 0, true, true));
        assert!(!suited_allowed(true, SLOTS + 1, true, true));
    }

    /// Capture and apply admit walking or suited slots (including P2+ with no home ship) and reject seated ones.
    #[test]
    fn goto_gate_admits_walking_and_suited_across_slots() {
        let base = GotoInput {
            slot: 1,
            capture: true,
            p1_ready: true,
            canon_seated: true,
            teleport_live: false,
            walking: false,
            capture_match: false,
            suited: true,
        };
        // Slot 1: seated in spacesuit allowed when suited, blocked when seated in a ship.
        assert!(goto_allowed(GotoInput { ..base }));
        assert!(!goto_allowed(GotoInput { suited: false, ..base }));
        assert!(goto_allowed(GotoInput { capture: false, canon_seated: false, suited: false, ..base }));
        assert!(!goto_allowed(GotoInput { p1_ready: false, ..base }));
        // Slot 2+: suited capture needs matching capture slot; apply needs suited or walking with teleport live.
        let p2 = GotoInput {
            slot: 2,
            capture: true,
            p1_ready: false,
            canon_seated: false,
            teleport_live: true,
            walking: false,
            capture_match: true,
            suited: true,
        };
        assert!(goto_allowed(GotoInput { ..p2 }));
        assert!(!goto_allowed(GotoInput { capture_match: false, ..p2 }));
        assert!(goto_allowed(GotoInput { capture: false, capture_match: false, ..p2 }));
        assert!(!goto_allowed(GotoInput { capture: false, teleport_live: false, ..p2 }));
        assert!(goto_allowed(GotoInput { slot: 3, capture: false, walking: true, suited: false, ..p2 }));
        assert!(!goto_allowed(GotoInput { slot: 3, capture: false, walking: false, suited: false, ..p2 }));
    }

    /// TeleportPlayerTo accepts passenger instant teleports (force=0 or force=1) and refuses pilot-control takes.
    #[test]
    fn teleport_args_lock_pilot_control() {
        assert!(teleport_args_ok(0x1234, 0, 1));
        assert!(!teleport_args_ok(0x1234, 1, 1));
        assert!(!teleport_args_ok(0x1234, 0, 0));
        assert!(!teleport_args_ok(0, 0, 1));
    }
}
