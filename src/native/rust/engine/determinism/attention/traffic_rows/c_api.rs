//! Hooks called by the region camera, join package entry points and C-owned test and pass state.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::{Address, Row, image, mem};

use super::types::{self, Event, Kept, Note, Record};
use super::{
    calls_filter, lanes_log, networks_read, notes_decode, notes_encode, notes_set, queues_log,
    restarts_apply, status_write, targets_settle, transforms_compute, views_apply, watch_log, x4_needs,
};

/// Zone movement's simulation call.
pub const SIM: u32 = 44;
/// Zone movement's ready check.
pub const CHECK: u32 = 45;
/// Late insertion into the pending tree.
pub const LATE: u32 = 46;
/// First of three relative transforms.
const RELATIVE: u32 = 47;
/// First of two placements.
const PLACE: u32 = 50;
/// Collision filter.
pub const FILTER: u32 = 52;
/// Draw one instance.
pub const DRAW: u32 = 53;
/// Arrival transform.
const ARRIVE: u32 = 55;
/// Zone render call to the network update.
pub const RENDER: u32 = 70;
/// First of the two questions "is a player near this zone": the network update's, then the traffic task's.
pub const NEAR: u32 = 101;

/// The gate's opaque pointer as an address, including null.
fn address(p: Opaque) -> Address {
    Address::new(p.value())
}

/// Read into the caller's initialized word, retaining partial writes on a failed read.
pub fn read_into<T: mem::Plain>(at: Address, value: &mut T) -> bool {
    mem::read_into(at.as_c(), value)
}

/// Supply only the output elements the C walk actually finds.
fn objects(network: Address, out: *mut Address, cap: u32) -> u32 {
    networks_read::walk(network, cap, |i, object| {
        assert!(!out.is_null(), "tq_objects output");
        put(out.wrapping_add(i as usize), object);
    })
}

/// One slot of the saver's table under the active lock.
pub fn note(index: usize) -> &'static Note {
    refer(note_at(index)).expect("traffic note")
}

/// One received record during restore or the later join pass.
pub fn received(index: usize) -> &'static Record {
    refer(received_at(index)).expect("received traffic network")
}

/// Publish the watch event after reserving its index.
pub fn save_event(index: i32, event: Event) {
    put(event_at(index), event);
}

/// The watch record as sampled for status.
pub fn event(index: i32) -> Event {
    *refer(event_at(index)).expect("watch event")
}

/// The zone key test override, when installed.
pub fn test_key() -> Option<extern "C" fn(Address) -> u64> {
    key_entry().as_c_fn()
}

/// The pass's test override, when installed.
pub fn traffic_override() -> Option<extern "C" fn(Address, Address, Address)> {
    traffic_entry().as_c_fn()
}

/// The network switch-on test override, when installed.
pub fn switch_override() -> Option<extern "C" fn(Address)> {
    on_entry().as_c_fn()
}

/// The network switch-off test override, when installed.
pub fn off_override() -> Option<extern "C" fn(Address)> {
    off_entry().as_c_fn()
}

/// A test supplies a replacement before the native target is looked up.
fn entry(replacement: Address, call: u32) -> Address {
    if replacement.is_null() { image::address(target(call)) } else { replacement }
}

/// Run the simulation queue before sampling it again.
pub fn simulate(network: Address, zone: Address) {
    type Sim = extern "C" fn(Address, Address);
    entry(sim_entry(), SIM).as_c_fn::<Sim>().expect("traffic simulation")(network, zone);
}

/// Keep the native readiness byte intact.
pub fn ready(network: Address) -> c_char {
    type Ready = extern "C" fn(Address) -> c_char;
    entry(check_entry(), CHECK).as_c_fn::<Ready>().expect("traffic ready")(network)
}

/// During observation return the tree itself in the output, otherwise pass every argument through.
fn late_queue(tree: Opaque, out: *mut Opaque, record: Opaque) -> *mut Opaque {
    if queues_log::suppress_late(address(tree), address(record)) {
        assert!(!out.is_null(), "tq_late output");
        put(out, tree);
        return out;
    }
    type Insert = extern "C" fn(Opaque, *mut Opaque, Opaque) -> *mut Opaque;
    entry(late_entry(), LATE).as_c_fn::<Insert>().expect("late queue")(tree, out, record)
}

/// Read the arrival data only after the native transform returns.
fn arrive(ship: Opaque, out: *mut f32, time: f64, space: Opaque, flag: u8) {
    type Arrive = extern "C" fn(Opaque, *mut f32, f64, Opaque, u8);
    count_call(ARRIVE);
    let native = entry(arrive_entry(), ARRIVE).as_c_fn::<Arrive>().expect("traffic arrival");
    native(ship, out, time, space, flag);
    lanes_log::arrival(address(ship), Address::new(out as usize), time);
}

/// Return the simulated transform's exact destination or the original call's result.
fn relative_at(a: Opaque, out: *mut f32, b: Opaque, flag: u8, call: u32) -> Opaque {
    count_call(call);
    if let Some(result) = transforms_compute::relative(address(a), address(b)) {
        assert!(!out.is_null(), "traffic transform");
        put(out.cast::<[f32; 16]>(), result);
        return Opaque::of_value(out as usize);
    }
    type Relative = extern "C" fn(Opaque, *mut f32, Opaque, u8) -> Opaque;
    let native = entry(relative_entry(), call).as_c_fn::<Relative>().expect("traffic transform");
    native(a, out, b, flag)
}

/// One of this step's kept targets.
pub fn kept(index: i32) -> &'static Kept {
    refer(kept_at(index)).expect("kept target")
}

/// Fill the place this thread was given.
pub fn put_kept(index: i32, value: Kept) {
    put(kept_at(index), value);
}

/// Look up the placement target only after recording the row.
pub fn place(call: u32, ship: Address, position: Address, pose: Address, parent: Address) {
    type Place = extern "C" fn(Address, Address, Address, Address);
    let native = entry(place_entry(), call).as_c_fn::<Place>().expect("traffic placement");
    native(ship, position, pose, parent);
}

/// Pass the native filter its original three times and lane.
pub fn filter(traffic: Address, ship: Address, now: f64, start: f64, end: f64, lane: Address) -> Address {
    type Filter = extern "C" fn(Address, Address, f64, f64, f64, Address) -> Address;
    let native = entry(filter_entry(), FILTER).as_c_fn::<Filter>().expect("traffic filter");
    native(traffic, ship, now, start, end, lane)
}

/// X4's own question about a zone: from the picture's copy with 1, from the zone itself with 0.
pub fn near(zone: Address, copy: c_char, call: u32) -> c_char {
    type Near = extern "C" fn(Address, c_char) -> c_char;
    entry(near_entry(), call).as_c_fn::<Near>().expect("traffic near")(zone, copy)
}

/// Forward all eight words of the render call.
pub fn draw([a, b, c, d, e, f, g, h]: [u64; 8]) {
    type Draw = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64);
    let native = entry(draw_entry(), DRAW).as_c_fn::<Draw>().expect("traffic draw");
    native(a, b, c, d, e, f, g, h);
}

/// The arrival policy row uses the ship kind.
pub fn arrival_row(ship: Address, delta: &[f32; 3], words: &[u32; 3]) {
    arrival_note(ship, delta.as_ptr(), words.as_ptr());
}

/// The switch-on header and RNG rows do not carry a position.
pub fn build_row(site: u32, object: Address, words: &[u32; 3]) {
    build_note(site, object, words.as_ptr());
}

/// The lane start is the position of the policy row.
pub fn lane_row(object: Address, start: &[f32; 4], words: &[u32; 3]) {
    lane_note(object, start.as_ptr(), words.as_ptr());
}

/// Transform an object at the calling thread's time in its common cluster.
pub fn transform(object: Address, out: &mut [f32; 16], time: f64, cluster: Address) {
    gtr(object, out.as_mut_ptr(), time, cluster);
}

/// A nonempty snprintf destination must be writable even for a truncated prefix.
fn active_state(out: *mut c_char, capacity: usize) -> c_int {
    assert!(capacity == 0 || !out.is_null(), "traffic active state output");
    notes_encode::encode(&mut Row::begin_c(out, capacity))
}

/// The cursor for a C join-package string. Scan only what the current operation needs.
pub struct Input(*const c_char);

impl Input {
    /// Check the prefix before advancing over it.
    pub fn header(&mut self) -> bool {
        if self.0.is_null() || has_header(self.0) == 0 {
            return false;
        }
        self.0 = self.0.wrapping_add(3);
        true
    }

    /// A dash counts only when it is the entire remaining string.
    pub fn empty_marker(&self) -> bool {
        get(self.0) == b'-' as c_char && get(self.0.wrapping_add(1)) == 0
    }

    /// The zero terminator ends the loop, even directly after a separator.
    pub fn done(&self) -> bool {
        get(self.0) == 0
    }

    /// Read one record with C's scanner, including its consumed character count.
    pub fn record(&mut self) -> Option<(u64, u32, u64)> {
        let (mut zone, mut count, mut mask, mut used) = (0, 0, 0, 0);
        if scan(self.0, &mut zone, &mut count, &mut mask, &mut used) != 3 {
            return None;
        }
        self.0 = self.0.wrapping_add(used as usize);
        Some((zone, count, mask))
    }

    /// Consume one separator or accept the string terminator.
    pub fn separator(&mut self) -> bool {
        if get(self.0) == b';' as c_char {
            self.0 = self.0.wrapping_add(1);
            true
        } else {
            self.done()
        }
    }
}

x4::c_api! {
    module "determinism/attention/traffic_rows" prefix x4traffic;
    functions {
        fn tq_reset() = queues_log::reset();
        fn tp_reset() = views_apply::reset();
        fn tq_objects(network: Address, out: *mut Address, cap: c_uint) -> c_uint = objects(network, out, cap);
        fn tp_settle() = targets_settle::settle();
        fn tp_camera() -> Opaque = Opaque::of_value(x4_needs::camera().value());
        fn tp_thread_word() -> u64 = lanes_log::thread_word();
        fn tp_build_dump(traffic: Address) = lanes_log::dump(traffic);
        fn tp_watch_join(tick: u64) = { let _ = tick; watch_log::join() };
        fn tp_rebuild_mark(network: Address, zone: Opaque) = restarts_apply::mark(network, address(zone));
        fn tp_active_note_network(network: Address, zone: Opaque) = notes_set::observe(network, address(zone));
        fn tp_active_state(out: *mut c_char, capacity: usize) -> c_int =
            active_state(out, capacity);
        fn tp_active_restore(text: *const c_char) -> c_int = flag(notes_decode::restore(Input(text)));
        fn tp_status(out: *mut c_char, capacity: usize) = status_write::write(&mut Row::begin_c(out, capacity));
        #[hook] fn tq_sim(network: Opaque, zone: Opaque) = queues_log::simulate(address(network), address(zone));
        #[hook] fn tq_check(network: Opaque, zone: Opaque) -> c_char = restarts_apply::check(address(network), address(zone));
        #[hook] fn tq_late(tree: Opaque, out: *mut Opaque, record: Opaque) -> *mut Opaque =
            late_queue(tree, out, record);
        #[hook] fn tq_tracked(member: Opaque, entry: Opaque, header: Opaque) -> c_char =
            queues_log::tracked(address(member), address(entry), address(header));
        #[hook] fn tq_arrive(ship: Opaque, out: *mut f32, time: f64, space: Opaque, flag: u8) =
            arrive(ship, out, time, space, flag);
        #[hook] fn tp_relative_a(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            relative_at(a, out, b, flag, RELATIVE);
        #[hook] fn tp_relative_b(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            relative_at(a, out, b, flag, RELATIVE + 1);
        #[hook] fn tp_relative_c(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            relative_at(a, out, b, flag, RELATIVE + 2);
        #[hook] fn tp_place_a(ship: Opaque, pos: Opaque, posrot: Opaque, parent: Opaque) =
            calls_filter::place(PLACE, address(ship), address(pos), address(posrot), address(parent));
        #[hook] fn tp_place_b(ship: Opaque, pos: Opaque, posrot: Opaque, parent: Opaque) =
            calls_filter::place(PLACE + 1, address(ship), address(pos), address(posrot), address(parent));
        #[hook] fn tp_filter_call(traffic: Opaque, ship: Opaque, now: f64, start: f64, end: f64, lane: Opaque) -> Opaque =
            Opaque::of_value(calls_filter::filter(address(traffic), address(ship), now, start, end, address(lane)).value());
        #[hook] fn tp_draw(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64) =
            calls_filter::draw([a, b, c, d, e, f, g, h]);
        #[hook] fn tp_near_view(zone: Opaque, copy: c_char) -> c_char =
            calls_filter::near(address(zone), copy, views_apply::ours(), NEAR);
        #[hook] fn tp_near_task(zone: Opaque, copy: c_char) -> c_char =
            calls_filter::near(address(zone), copy, mode.get() != types::OFF, NEAR + 1);
        #[hook] fn tp_render(network: Opaque, zone: Opaque, view: Opaque) =
            views_apply::render(address(network), address(zone), address(view));
    }
    imports {
        fn issued() -> u64 = "stats.issued";
        fn identity(runtime: u64, klass: *mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn quiet(tick: u64) -> c_int = "mt_quiet(tick)";
        fn quiet_from() -> u64 = "mt_quiet_from";
        fn quiet_to() -> u64 = "mt_quiet_to";
        fn quiet_holds() -> u64 = "mt_quiet_holds";
        fn install_watch() = "(mt_join_watch = tp_watch_join)";
        fn target(call: c_uint) -> u32 = "rc_calls[call].target";
        fn count_call(call: c_uint) = "InterlockedIncrement64(&rc_stub_calls[call])";
        fn page() -> Address = "rc_page";
        fn manager() -> Address = "rc_page + RC_MANAGER";
        fn shadow() -> Address = "rc_page + RC_SHADOW";
        fn views_installed() -> c_int = "!!(rc_installed_groups & (1u << RC_TRAFFIC_VIEWS))";
        fn pass_installed() -> c_int = "!!(rc_installed_groups & (1u << RC_TRAFFIC_PASS))";
        fn read_camera(at: Address, out: *mut Address) = "x4_cutscene_manager_read_camera_at(at, out, 8)";
        fn ancestor(object: Address, klass: c_int) -> Address = "rc_ancestor(object, klass)";
        fn shape_count() -> c_long = "InterlockedCompareExchange(&rc_shape_count, 0, 0)";
        fn point(index: c_uint) -> Address = "rc_shape_points[index]";
        fn point_sector(index: c_uint) -> Address = "rc_shape_sectors[index]";
        fn clear_view(index: c_uint) -> Address = "memset(&tp_views[index], 0, sizeof(tp_views[index]))";
        fn clear_eye(index: c_uint) -> Address = "memset(tp_eyes[index], 0, sizeof(tp_eyes[index]))";
        fn thread_time() -> f64 = "rc_thread_time()";
        fn gtr(object: Address, out: *mut f32, time: f64, cluster: Address) = "rc_gtr(object, out, time, cluster)";
        fn rows() -> c_uint = "rc_pick_rows_ticks";
        fn queue_row(site: u32, object: Address, a: u32, b: u32, index: u32) =
            "rc_pick_note_ab(site, object, RC_OBJ_R12_TRAFFIC, 0, a, b, index)";
        fn position_row(ship: Address, pos: Address, ours: c_int) =
            "rc_pick_note_pos(271u, ship, RC_OBJ_R12, ours, (const float *)pos)";
        fn arrival_note(ship: Address, pos: *const f32, words: *const u32) =
            "rc_pick_note_full(275u, ship, RC_OBJ_RDI, 0, pos, words)";
        fn build_note(site: u32, object: Address, words: *const u32) =
            "rc_pick_note_full(site, object, RC_OBJ_R12_TRAFFIC, 1, NULL, words)";
        fn lane_note(object: Address, pos: *const f32, words: *const u32) =
            "rc_pick_note_full(278u, object, RC_OBJ_R12_TRAFFIC, 1, pos, words)";
        fn watched() -> Address = "tp_watch_network";
        fn set_watched(network: Address) = "(tp_watch_network = network)";
        fn watched_object(i: c_uint) -> Address = "tp_watch_objects[i]";
        fn set_watched_object(i: c_uint, object: Address) = "(tp_watch_objects[i] = object)";
        fn reserve_event() -> c_long = "InterlockedIncrement(&tp_watch_nevents)";
        fn event_count() -> c_long = "InterlockedCompareExchange(&tp_watch_nevents, 0, 0)";
        fn event_at(index: c_long) -> *mut Event = "&tp_watch_events[index]";
        fn restart_tick() -> i64 = "InterlockedCompareExchange64(&tp_rebuild_tick, 0, 0)";
        fn add_wait(ms: i64) = "InterlockedAdd64(&tp_active_wait_ms, ms)";
        fn note_at(index: usize) -> *mut Note = "&tp_active_notes[index]";
        fn received_at(index: usize) -> *mut Record = "&tp_active_rx[index]";
        fn has_header(text: *const c_char) -> c_int = "strncmp(text, \"v1|\", 3) == 0";
        fn scan(text: *const c_char, zone: *mut u64, count: *mut c_uint, mask: *mut u64, used: *mut c_int) -> c_int =
            "sscanf(text, \"%llx:%x:%llx%n\", (unsigned long long *)zone, count, (unsigned long long *)mask, used)";
        fn clear_pair(k: c_uint) = "(tp_late[k] = tp_early[k] = tp_place[k] = tp_filter[k] = 0)";
        fn key_entry() -> Address = "(unsigned char *)(void *)tp_zone_key_test";
        fn traffic_entry() -> Address = "(unsigned char *)(void *)tp_traffic_native";
        fn on_entry() -> Address = "(unsigned char *)(void *)tp_switch_on_native";
        fn off_entry() -> Address = "(unsigned char *)(void *)tp_network_off_native";
        fn sim_entry() -> Address = "(unsigned char *)(void *)tq_sim_native";
        fn check_entry() -> Address = "(unsigned char *)(void *)tq_check_native";
        fn late_entry() -> Address = "(unsigned char *)(void *)tq_late_native";
        fn arrive_entry() -> Address = "(unsigned char *)(void *)tq_arrive_native";
        fn relative_entry() -> Address = "(unsigned char *)(void *)tp_relative_native";
        fn place_entry() -> Address = "(unsigned char *)(void *)tp_place_native";
        fn filter_entry() -> Address = "(unsigned char *)(void *)tp_filter_native";
        fn draw_entry() -> Address = "(unsigned char *)(void *)tp_draw_native";
        fn near_entry() -> Address = "(unsigned char *)(void *)tp_near_native";
        fn note_early(k: c_uint) = "InterlockedIncrement64(&tp_early[k])";
        fn early(k: c_uint) -> i64 = "tp_early[k]";
        fn note_late(k: c_uint) = "InterlockedIncrement64(&tp_late[k])";
        fn late(k: c_uint) -> i64 = "tp_late[k]";
        fn note_place(k: c_uint) = "InterlockedIncrement64(&tp_place[k])";
        fn placed(k: c_uint) -> i64 = "tp_place[k]";
        fn note_filter(k: c_uint) = "InterlockedIncrement64(&tp_filter[k])";
        fn filtered(k: c_uint) -> i64 = "tp_filter[k]";
        fn count_zones() = "InterlockedIncrement64(&tp_zones)";
        fn count_calls() = "InterlockedIncrement64(&tp_calls)";
        fn set_hook_skip(mark: i64) = "tp_render_state.skip = mark";
        fn set_hook_only(mark: i64) = "tp_render_state.only = mark";
        fn clear_render() = "tp_render_state.calls = tp_render_state.held = tp_render_state.full = tp_render_state.kept = tp_render_state.own = tp_render_state.refused = tp_render_state.met = 0";
        fn enter_render(network: Address) -> Address = "InterlockedExchangePointer(&tp_render_state.inside, network)";
        fn render_inside() -> Address = "tp_render_state.inside";
        fn count_met() = "InterlockedIncrement64(&tp_render_state.met)";
        fn render_met() -> i64 = "tp_render_state.met";
        fn render_kept() -> i64 = "tp_render_state.kept";
        fn render_own() -> i64 = "tp_render_state.own";
        fn render_refused() -> i64 = "tp_render_state.refused";
        fn add_refused(count: i64) = "InterlockedExchangeAdd64(&tp_render_state.refused, count)";
        fn render_calls() -> i64 = "tp_render_state.calls";
        fn render_held() -> i64 = "tp_render_state.held";
        fn render_full() -> i64 = "tp_render_state.full";
        fn count_render() = "InterlockedIncrement64(&tp_render_state.calls)";
        fn add_held(count: i64) = "InterlockedExchangeAdd64(&tp_render_state.held, count)";
        fn count_render_full() = "InterlockedIncrement64(&tp_render_state.full)";
        fn count_place_skipped() = "InterlockedIncrement64(&tp_place_skipped)";
        fn count_kept() -> c_long = "InterlockedIncrement(&tp_kept_count)";
        fn take_kept() -> c_long = "InterlockedExchange(&tp_kept_count, 0)";
        fn kept_at(index: c_long) -> *mut Kept = "&tp_kept[index]";
        fn count_kept_full() = "InterlockedIncrement64(&tp_turned_full)";
        fn component_by_id(id: u64) -> Address =
            "tp_component_native ? tp_component_native(id) : (unsigned char *)x4_registry_find(id).raw";
        fn count_filter_skipped() = "InterlockedIncrement64(&tp_filter_skipped)";
        fn count_draw_skipped() = "InterlockedIncrement64(&tp_draw_skipped)";
        fn count_relative() = "InterlockedIncrement64(&tp_relative)";
        fn count_grown() = "InterlockedIncrement64(&tp_grown)";
        fn count_near() = "InterlockedIncrement64(&tp_near)";
        fn count_near_apart() = "InterlockedIncrement64(&tp_near_apart)";
        fn count_rebuilt() = "InterlockedIncrement64(&tp_rebuilt)";
        fn count_rebuild_networks() = "InterlockedIncrement64(&tp_rebuild_networks)";
        fn count_quiet_checks() = "InterlockedIncrement64(&tp_quiet_checks)";
        fn count_quiet_offs() = "InterlockedIncrement64(&tp_quiet_offs)";
        fn count_switched() = "InterlockedIncrement64(&tp_active_switched)";
        fn count_extra() = "InterlockedIncrement64(&tp_active_extra)";
        fn count_mismatch() = "InterlockedIncrement64(&tp_active_mismatch)";
        fn count_full() = "InterlockedIncrement64(&tp_active_full)";
        fn count_built() = "InterlockedIncrement64(&tp_active_built)";
        fn count_unbuilt() = "InterlockedIncrement64(&tp_active_unbuilt)";
        fn count_tries() = "InterlockedIncrement64(&tp_active_tries)";
        fn count_checks() = "InterlockedIncrement64(&tp_watch_checks)";
        fn count_ready() = "InterlockedIncrement64(&tp_watch_ready)";
        fn count_passes() = "InterlockedIncrement64(&tp_watch_passes)";
        fn count_nopoint() = "InterlockedIncrement64(&tp_watch_nopoint)";
        fn count_early() = "InterlockedIncrement64(&tq_early_count)";
        fn count_late() = "InterlockedIncrement64(&tq_late_count)";
        fn count_outside() = "InterlockedIncrement64(&tq_outside_count)";
        fn count_sim() = "InterlockedIncrement64(&tq_sim_count)";
        fn count_arrive() = "InterlockedIncrement64(&tq_arrive_count)";
    }
    c_vars {
        mode: c_int = "tp_mode";
        still: c_int = "tp_still";
        stretch: c_uint = "tp_stretch";
        pass_thread: Volatile<c_ulong> = "tp_thread";
        watch_len: c_uint = "tp_watch_nobjects";
        wait_ms: c_uint = "tp_switch_wait_ms";
        active_lock: SRWLOCK = "tp_active_lock";
        note_count: c_uint = "tp_active_nnotes";
        received_count: c_uint = "tp_active_nrx";
        active_wait_ms: Volatile<i64> = "tp_active_wait_ms";
        rebuild_tick: Volatile<i64> = "tp_rebuild_tick";
        zones: Volatile<i64> = "tp_zones";
        calls: Volatile<i64> = "tp_calls";
        place_skipped: Volatile<i64> = "tp_place_skipped";
        turned_kept: i64 = "tp_turned_kept";
        turned_righted: i64 = "tp_turned_righted";
        turned_left: i64 = "tp_turned_left";
        turned_step: i64 = "tp_turned_step";
        turned_full: Volatile<i64> = "tp_turned_full";
        turned_metres: f64 = "tp_turned_metres";
        filter_skipped: Volatile<i64> = "tp_filter_skipped";
        draw_skipped: Volatile<i64> = "tp_draw_skipped";
        relative: Volatile<i64> = "tp_relative";
        grown: Volatile<i64> = "tp_grown";
        near_count: Volatile<i64> = "tp_near";
        near_apart: Volatile<i64> = "tp_near_apart";
        rebuilt: Volatile<i64> = "tp_rebuilt";
        rebuild_networks: Volatile<i64> = "tp_rebuild_networks";
        quiet_checks: Volatile<i64> = "tp_quiet_checks";
        quiet_offs: Volatile<i64> = "tp_quiet_offs";
        switched: Volatile<i64> = "tp_active_switched";
        extra: Volatile<i64> = "tp_active_extra";
        mismatch: Volatile<i64> = "tp_active_mismatch";
        built: Volatile<i64> = "tp_active_built";
        unbuilt: Volatile<i64> = "tp_active_unbuilt";
        tries: Volatile<i64> = "tp_active_tries";
        checks: Volatile<i64> = "tp_watch_checks";
        ready_count: Volatile<i64> = "tp_watch_ready";
        passes: Volatile<i64> = "tp_watch_passes";
        nopoint: Volatile<i64> = "tp_watch_nopoint";
        early_count: Volatile<i64> = "tq_early_count";
        late_count: Volatile<i64> = "tq_late_count";
        outside_count: Volatile<i64> = "tq_outside_count";
        sim_count: Volatile<i64> = "tq_sim_count";
    }
    constants {
        TQ_SIM_CALL = SIM;
        TQ_CHECK_CALL = CHECK;
        TQ_LATE_CALL = LATE;
        TQ_ARRIVE_CALL = ARRIVE;
        TP_RELATIVE_CALL = RELATIVE;
        TP_PLACE_CALL = PLACE;
        TP_FILTER_CALL = FILTER;
        TP_DRAW_CALL = DRAW;
        TP_RENDER_CALL = RENDER;
        TP_NEAR_CALL = NEAR;
        TQ_TABLE = types::QUEUES;
        TP_OFF = types::OFF;
        TP_OBSERVE = types::OBSERVE;
        TP_VIEW = types::VIEW;
        VIEW_MAX = types::VIEWS;
        TP_WATCH_OBJECTS = types::WATCHED;
        TP_WATCH_EVENTS = types::EVENTS;
        TP_ACTIVE_SLOTS = types::NOTES;
        TP_ACTIVE_RX = types::RECEIVED;
        TP_KEPT = types::KEPT;
    }
    layouts {
        type tp_active_note = Note { network: network, zone: zone, mask: mask, count: count, used: used };
        type tp_active_rec = Record { zone: zone, mask: mask, count: count };
        type tp_kept_t = Kept { craft: craft, zone: zone, bank: bank, pad: pad, target: target };
        type tp_watch_event = Event {
            tick: tick, thread: thread, stage: stage, on: on, marked: marked, ready: ready
        };
    }
    c_includes {
        "determinism/attention/traffic_rows/c_shared_queue.h";
        "determinism/attention/traffic_rows/c_shared_arrival.h";
        "determinism/attention/traffic_rows/c_shared_watch.h";
        "determinism/attention/traffic_rows/c_shared_restart.h";
        "determinism/attention/traffic_rows/c_shared_active.h";
        "determinism/attention/traffic_rows/c_kept_early.h";
        "determinism/attention/traffic_rows/c_kept_hook.h";
    }
}
