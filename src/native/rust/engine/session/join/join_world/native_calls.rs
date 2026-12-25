//! Real X4 entries for the join callback table. The C-visible slots initially point at these Rust
//! implementations through c_api. A test can replace one slot without changing any other entry.

use x4::Address;
use x4::data::{self, component, event_source, gravidar, pathing_manager, state_listener, zone};
use x4::facts::Slot;
use x4::image;
use x4::sync::X4Lock;

use super::animation_capture::ANIL_COCKPIT_VT;
use super::c_api::{self, image_start, reader};
use super::capture::economy_apply;
use super::events_capture::ANIT_FENCE_VT;
use super::health_read::read_in_place;
use super::x4_needs;

/// The unguarded virtual calls use the live object's vtable just as X4 does.
fn live<F: x4::facts::CFn>(object: Address, slot: Slot) -> F {
    let table = object.load_plain::<Address>();
    table.offset(slot.offset()).load_plain::<Address>().as_c_fn().expect("live vtable entry")
}

/// Unregister the previous animation listener before changing the control unit's state.
pub fn set_state(owner: Address, unit: Address, state: Address) {
    let drop: extern "C" fn(Address, Address) = event_source::proposed::function::DROP_LISTENER.as_c_fn();
    drop(owner, unit.offset(x4_needs::UNIT_LISTENER));
    let set: extern "C" fn(Address, Address, i32) =
        data::animation_controller::proposed::function::SET_STATE.as_c_fn();
    set(unit, state, 1);
}

/// Append a copy of the stage pointer to the sequence queue.
pub fn push_stage(sequence: Address, mut stage: usize) {
    let push: extern "C" fn(Address, &mut usize) =
        x4::call::function(&data::small_vector::proposed::function::PUSH_BACK);
    push(sequence.offset(data::animation_timeline::proposed::STAGES), &mut stage);
}

/// Construct in X4's allocation and keep that address regardless of what the constructor returns.
fn listener(cockpit: bool, target: Address, flag: u32) -> Address {
    let p = economy_apply::allocate(state_listener::proposed::SIZE as usize);
    if !p.is_null() {
        let construct: extern "C" fn(Address, Address, u8) -> Address = if cockpit {
            data::cockpit_state_listener::proposed::function::CONSTRUCT.as_c_fn()
        } else {
            data::docking_bay_fence_state_listener::proposed::function::CONSTRUCT.as_c_fn()
        };
        construct(p, target, flag as u8);
    }
    p
}

/// ANIL treats a non-cockpit class as a fence and reports success once it has called AddListener.
pub fn attach_listener(unit: Address, class: u32, target: Address, flag: u32) -> bool {
    let p = listener(class == ANIL_COCKPIT_VT, target, flag);
    if p.is_null() {
        return false;
    }
    let add: extern "C" fn(Address, Address) -> u8 =
        data::sequence_control_unit::proposed::function::ADD_LISTENER.as_c_fn();
    add(unit, p);
    true
}

/// Where X4 puts a shooter: its node, 1 when it is a new one.
#[repr(C)]
struct Placed {
    /// The node.
    node: Address,
    /// Whether it is new.
    fresh: u8,
}

/// A shooter that is not in a player's list yet, put in as X4 does (0x7e6a50).
pub fn noticed_add(map: Address, shooter: u64, until: u64) {
    use super::views_weapons::{NOTICED_COUNT, NOTICED_FIRST, NOTICED_KEY, NOTICED_ROOT, NOTICED_UNTIL};
    /// A node's colour: 1 black.
    const COLOUR: usize = 0x18;
    let root = map.offset(NOTICED_ROOT).load_plain::<Address>();
    if root.is_null() {
        let make = image::address(x4_needs::NOTICED_NODE).as_c_fn::<extern "C" fn(Address) -> Address>();
        let node = make.expect("a map's node")(map);
        map.offset(NOTICED_ROOT).store_plain(node);
        map.offset(NOTICED_FIRST).store_plain(node);
        node.store_plain(map);
        node.offset(NOTICED_KEY).store_plain(shooter);
        node.offset(NOTICED_UNTIL).store_plain(until);
        map.offset(NOTICED_COUNT).store_plain(1u64);
        node.offset(COLOUR).store_plain(1u32);
        return;
    }
    type Place = extern "C" fn(Address, *mut Placed, Address, usize, *const u64) -> Address;
    let mut at = Placed { node: Address::NULL, fresh: 0 };
    let place = image::address(x4_needs::NOTICED_PLACE).as_c_fn::<Place>().expect("a map's place");
    place(map, &raw mut at, root, 0, &raw const shooter);
    at.node.offset(NOTICED_UNTIL).store_plain(until);
    if at.fresh != 0 {
        at.node.offset(NOTICED_KEY).store_plain(shooter);
        let count = map.offset(NOTICED_COUNT);
        count.store_plain(count.load_plain::<u64>() + 1);
        let level = image::address(x4_needs::NOTICED_LEVEL).as_c_fn::<extern "C" fn(Address)>();
        level.expect("a map's balance")(at.node);
    }
}

/// ANIT instead treats every non-fence class as a cockpit listener.
pub fn tick_listener(class: u32, target: Address, flag: u32) -> Address {
    listener(class != ANIT_FENCE_VT, target, flag)
}

/// Release an event or a listener through its deleting destructor.
pub fn destroy(object: Address, slot: Slot) {
    let delete: extern "C" fn(Address, i32) = live(object, slot);
    delete(object, 1);
}

/// Read the key the listener waits for only if its virtual getter supplies a pointer.
pub fn listener_key(listener: Address) -> u64 {
    let key: extern "C" fn(Address) -> Address = live(listener, state_listener::proposed::slot::STATE_KEY);
    let p = key(listener);
    if p.is_null() { 0 } else { reader().read(p).unwrap_or(0) }
}

/// Use the default event name unless both the template and its named object are available.
fn tick_name(sequence: Address) -> Address {
    let template = sequence.offset(data::animation_sequence::proposed::TEMPLATE);
    let named = reader()
        .read::<Address>(template)
        .filter(|p| !p.is_null())
        .and_then(|p| reader().read::<Address>(p.offset(data::animation_template::proposed::NAMED_OBJECT)));
    if let Some(object) = named.filter(|p| !p.is_null()) {
        let name: extern "C" fn(Address) -> Address = live(object, x4_needs::TEMPLATE_NAME);
        name(object)
    } else {
        image::address(data::animation_ticked_event::global::DEFAULT_NAME.rva)
    }
}

/// Copy the name's leading word before asking X4 to construct its string.
pub fn name_tick(sequence: Address, event: Address) {
    let name = tick_name(sequence);
    let field = event.offset(data::animation_ticked_event::NAME);
    field.store_plain(name.load_plain::<u64>());
    let copy: extern "C" fn(Address, Address) =
        data::std_string::proposed::function::COPY_CONSTRUCT.as_c_fn();
    copy(field.offset(size_of::<u64>()), name.offset(size_of::<u64>()));
}

/// The state the component currently has or the state it requires at this level.
pub fn attention_flag(object: Address, level: u32, need: bool) -> u8 {
    let slot = if need { component::slot::ATTENTION_STATE_NEEDED } else { component::slot::ATTENTION_STATE };
    let read: extern "C" fn(Address, u32, u32) -> u8 = live(object, slot);
    read(object, level, 0)
}

/// Compute the object's own attention level before a level-one request.
pub fn compute_attention(object: Address) -> u32 {
    let compute: extern "C" fn(Address) -> u32 = live(object, component::slot::COMPUTE_ATTENTION);
    compute(object)
}

/// Enter the requested attention level through the component's normal handler.
pub fn set_attention(object: Address, level: u32) {
    let set: extern "C" fn(Address, u32) = component::function::SET_ATTENTION.as_c_fn();
    set(object, level);
    crate::perf::dead_listeners::look(object);
}

/// The watch accepts an address only inside the mapped image.
fn in_image(p: Address) -> bool {
    p.value() >= image_start() && image::rva900_of(p) < image::IMAGE_SPAN as usize
}

/// Only a component with a readable in-image vtable may receive a cache specification.
pub fn engine_component(object: Address) -> bool {
    !object.is_null() && reader().read::<Address>(object).is_some_and(in_image)
}

/// Check the ancestor's class with the watch's two guarded reads and its distinct unavailable result.
pub fn is_class(object: Address, class: u32) -> i32 {
    if object.is_null() {
        return -1;
    }
    let Some(table) = reader().read::<Address>(object).filter(|p| !p.is_null()) else {
        return -1;
    };
    let entry = table.offset(component::slot::IS_CLASS.offset());
    let Some(code) = reader().read::<Address>(entry).filter(|p| in_image(*p)) else {
        return -1;
    };
    let check: extern "C" fn(Address, i32) -> u8 = code.as_c_fn().expect("class predicate");
    i32::from(check(object, class as i32) != 0)
}

/// Pass the specification's flags by local copy and always start the interval at positive zero.
pub fn add_spec(object: Address, kind: u32, flags: u32, class: u32) {
    let add: extern "C" fn(Address, i32, &u32, i32, f64) =
        x4::call::function(&component::function::ADD_CACHE_SPECIFICATION);
    add(object, kind as i32, &flags, class as i32, 0.0);
}

/// Use the game's current import cell for each zone lock operation, ignoring a failed read or null cell.
pub fn zone_lock(enter: bool) {
    let cell = if enter {
        data::image::global::IMPORT_ENTER_CRITICAL_SECTION
    } else {
        data::pathing_manager::global::ORDER_UNLOCK_IMPORT
    };
    if let Some(code) = reader().read::<Address>(image::address(cell.rva))
        && let Some(lock) = code.as_c_fn::<extern "C" fn(Address)>()
    {
        lock(image::address(zone::global::REFERENCE_LOCK.rva));
    }
}

/// Add one reference to the zone through X4.
pub fn add_zone(zone: Address) {
    let add: extern "C" fn(Address, u8) = zone::proposed::function::REFERENCE_ADD.as_c_fn();
    add(zone, 0);
}

/// Start the NPC's animation state from its character.
pub fn start_animation(npc: Address) {
    let start: extern "C" fn(Address) = data::npc::proposed::function::START_ANIMATION.as_c_fn();
    start(npc);
}

/// Enter or leave one X4 critical section. The radar and queue have independent override slots.
pub fn radar_lock(cs: Address, enter: bool) {
    let lock = X4Lock::at(cs);
    if enter {
        lock.enter();
    } else {
        lock.leave();
    }
}

/// Look up a radar unit in the worker by runtime ID.
pub fn radar_lookup(worker: Address, runtime: u64) -> Address {
    let find: extern "C" fn(Address, u64) -> Address = gravidar::function::FIND_UNIT.as_c_fn();
    find(worker, runtime)
}

/// Create a passive unit only when the admission requests one.
pub fn radar_passive(worker: Address, object: Address) -> Address {
    let new_unit: extern "C" fn(Address, Address) -> Address =
        gravidar::proposed::function::NEW_PASSIVE_UNIT.as_c_fn();
    new_unit(worker, object)
}

/// Post a deferred event at the captured time without changing its bits.
pub fn defer(listener: Address, event: Address, time: f64) {
    let post: extern "C" fn(Address, Address, f64) = event_source::function::POST_EVENT_DEFERRED.as_c_fn();
    post(listener, event, time);
}

/// Register `listener` on `source` for events of `kind` as X4's AddListener does: false when the source
/// refuses listeners (asked with the kind when the listener is the source itself) or has no list for it.
pub fn register_source(source: Address, kind: u32, listener: Address) -> bool {
    let refuses = if listener == source {
        let refuses_own: extern "C" fn(Address, u32) -> u8 =
            live(source, event_source::slot::REFUSES_OWN_TYPE);
        refuses_own(source, kind)
    } else {
        let refuses_any: extern "C" fn(Address) -> u8 = live(source, event_source::slot::REFUSES_LISTENERS);
        refuses_any(source)
    };
    if refuses != 0 {
        return false;
    }
    let flush: extern "C" fn() = data::event_system::function::FLUSH_COMMAND_QUEUE.as_c_fn();
    flush();
    let listeners: extern "C" fn(Address, u32, u8) -> Address =
        event_source::function::GET_LISTENERS_FOR_TYPE.as_c_fn();
    let entry = listeners(source, kind, 1);
    if entry.is_null() {
        return false;
    }
    let add: extern "C" fn(Address, Address, Address) =
        event_source::function::ADD_LISTENER_TO_ENTRY.as_c_fn();
    add(entry, source, listener);
    true
}

/// Drop `listener` from `source`'s listeners.
pub fn drop_source(source: Address, listener: Address) {
    let drop: extern "C" fn(Address, Address) = event_source::proposed::function::DROP_LISTENER.as_c_fn();
    drop(source, listener);
}

/// The pathing state bank the game reads now (0 or 1; 2 when unreadable).
pub fn read_selector() -> u32 {
    let global = image::address(data::pathing_manager::global::STATE_BUFFER_INDEX_READ.rva);
    reader().read::<u32>(global).unwrap_or(2)
}

/// Assign `n` bytes of text to an X4 string.
pub fn assign_text(string: Address, text: Address, n: usize) -> Address {
    let assign: extern "C" fn(Address, Address, usize) -> Address =
        data::std_string::proposed::function::ASSIGN_975A0.as_c_fn();
    assign(string, text, n)
}

/// `bytes` from X4's own allocator (the engine frees what it is given later).
pub fn engine_allocate(bytes: usize) -> Address {
    let allocate: extern "C" fn(usize) -> Address = data::allocator::proposed::function::ALLOCATE.as_c_fn();
    allocate(bytes)
}

/// Clear a path vector; each destroyed entry releases its reference's registration.
pub fn clear_route(vector: Address) {
    let clear: extern "C" fn(Address) = data::flight_point_vector::proposed::function::CLEAR.as_c_fn();
    clear(vector);
}

/// Append a copy of `point` to a path vector; the copy registers its own reference.
pub fn push_route(vector: Address, point: Address) {
    let push: extern "C" fn(Address, Address) =
        data::pathing_agent::proposed::function::POINTS_PUSH.as_c_fn();
    push(vector, point);
}

/// X4's own preparation of an Agent's solver (the one an Agent without a solver gets).
pub fn prepare_solver(agent: Address) -> Address {
    let prepare: extern "C" fn(Address, i32, i32, f32) -> Address =
        data::navigation_agent::proposed::function::PREPARE_SOLVER.as_c_fn();
    prepare(agent, 1, 0, 0.0)
}

/// x86 `mov eax, imm32`.
const MOV_EAX: u8 = 0xb8; // not-x4: an x86 opcode
/// x86 `ret`.
const RET: u8 = 0xc3; // not-x4: an x86 opcode

/// The event type ID an event class's second virtual function returns when that function is
/// `mov eax, id; ret`; 0 for no class or any other code.
pub fn event_type(class: u32) -> u32 {
    if class == 0 {
        return 0;
    }
    let reader = reader();
    let Some(code_at) = reader.read::<Address>(image::address(class).offset(size_of::<u64>())) else {
        return 0;
    };
    if code_at.value() < image_start() {
        return 0;
    }
    match reader.read::<[u8; 6]>(code_at) {
        Some([MOV_EAX, a, b, c, d, RET]) => u32::from_le_bytes([a, b, c, d]),
        _ => 0,
    }
}

/// Post an event on its source at `time` (immediately when `immediate` is set).
pub fn post_event(source: Address, event: Address, time: f64, immediate: i8) {
    let post: extern "C" fn(Address, Address, f64, i8) = event_source::function::POST_EVENT.as_c_fn();
    post(source, event, time, immediate);
}

/// Cancel the source's pending events of `kind` due before `before`.
pub fn cancel_events(source: Address, kind: i32, before: f64) {
    let cancel: extern "C" fn(Address, i32, f64) =
        event_source::proposed::function::CANCEL_PENDING_EVENTS_99A870.as_c_fn();
    cancel(source, kind, before);
}

/// Propagate a view's cache flags through the component's tree.
pub fn propagate_cache_flags(object: Address, view: u32, flags: Address) {
    let propagate: extern "C" fn(Address, u32, Address) =
        component::function::PROPAGATE_CACHE_FLAGS.as_c_fn();
    propagate(object, view, flags);
}

/// The entry of `key` in a radar bounds map, made by the map's own insert when absent.
pub fn insert_bounds(map: Address, key: Address) -> Address {
    let insert: extern "C" fn(Address, Address) -> Address =
        gravidar::proposed::function::MAPPED_BOUNDS_MAP_INSERT.as_c_fn();
    insert(map, key)
}

/// Why the path thread could not be run once for the join (each says what was found).
pub enum PrimeRefusal {
    /// The manager is not idle between passes.
    Busy {
        /// Its worker thread's state (2 idle).
        state: i32,
        /// Its waited flag (1 idle).
        waited: u8,
    },
    /// The wake semaphore did not take the release.
    Wake,
    /// The wake semaphore already held this count (a pass was pending).
    WakePrior(i32),
    /// The pass did not signal done within the wait.
    Done,
    /// The pass skipped or ran at another time than the game's.
    Stale {
        /// The skip flag after the pass (0 cleared).
        skip: u8,
        /// The pass's time.
        time: f64,
        /// The game's time.
        game: f64,
    },
}

/// How long the join waits for the primed pass, in milliseconds.
const PRIME_WAIT_MS: u32 = 5000; // not-x4: our own bound

/// Wake the idle path thread once with its skip flag set, so it takes the game's time into its clock, runs no
/// pass and clears the flag: only when the manager is idle between passes; then wait for its done event.
pub fn prime_path(manager: Address) -> Result<(), PrimeRefusal> {
    let game = image::address(data::timer::global::GAME_TIME.rva).load_plain::<f64>();
    let reader = reader();
    let (mut state, mut waited, mut wake, mut done) = (0i32, 0u8, Address::NULL, Address::NULL);
    let field = |offset: usize| manager.offset(offset);
    let read = read_in_place(reader, field(pathing_manager::WORKER_THREAD_STATE), &mut state)
        && read_in_place(reader, field(pathing_manager::WAITED), &mut waited)
        && read_in_place(reader, field(pathing_manager::START_SEMAPHORE), &mut wake)
        && read_in_place(reader, field(pathing_manager::DONE_SEMAPHORE), &mut done);
    if !read || state != 2 || waited != 1 || wake.is_null() || done.is_null() {
        return Err(PrimeRefusal::Busy { state, waited });
    }
    manager.offset(pathing_manager::SKIP_PASS).store_plain(1u8);
    let prior = c_api::release_one(wake).ok_or(PrimeRefusal::Wake)?;
    if prior != 0 {
        return Err(PrimeRefusal::WakePrior(prior));
    }
    if !c_api::wait_signalled(done, PRIME_WAIT_MS) {
        return Err(PrimeRefusal::Done);
    }
    let skip = manager.offset(pathing_manager::SKIP_PASS).load_plain::<u8>();
    let time = manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>();
    if skip != 0 || time != game {
        return Err(PrimeRefusal::Stale { skip, time, game });
    }
    Ok(())
}
