//! ABI of the character hooks, the fixture entry points, and the shared C state.
#![expect(clippy::type_complexity, reason = "the C shell needs the full Play signature")]

use x4::c::*;
use x4::hook::Code;
use x4::image::address;
use x4::patch::CodePage;
use x4::thread::Handle;
use x4::{Address, CText, Row};

use super::idle_install::{self as idle, PAGE};
use super::types::{self, Activate, Args, Idle, Overlay, Play, PlayRow, QUEUE_SYNC, WAIT_MS};
use super::{activation_track as asker, assets_keep as keep, draws_split as draws_api, hooks_arm as hooks};
use super::{instance_find, lua_export, play_execute, status_write as status, x4_needs as facts};

/// Manager instance lookup with a caller-owned result cell.
type Lookup = extern "C" fn(Opaque, *mut Opaque, u64, u64, u64, u64) -> Opaque;

/// Shape ordering supplies this descriptor. Tests can pass their own queue, lock and semaphore.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Loader {
    /// Queue a single key using the manager's synchronous load flags.
    pub queue: Option<extern "C" fn(Opaque, *const u64, u32) -> u8>,
    /// Asset manager used for both the queue and the residency check.
    pub manager: Address,
    /// Critical section held from enqueue through the completion wait.
    pub lock: Address,
    /// Completion semaphore shared by synchronous requests.
    pub done: Option<Handle>,
    /// Bounds used by the C entry lookup to validate the key.
    pub limits: Address,
    /// Shape ordering's direct collision request; character loads always queue and only copy it.
    pub direct: Option<extern "C" fn(Opaque, *const u32)>,
}

/// Pass a local key copy to the queue, leaving the key for the residency recheck intact.
pub fn queue_load(loader: &Loader, key: u64) -> bool {
    let queue = loader.queue.expect("asset load queue");
    queue(Opaque::of_value(loader.manager.value()), &key, QUEUE_SYNC) != 0
}

/// The world creation reader treats a fault differently from a successful null asset read.
pub fn read_asset(at: Address) -> Option<Address> {
    let mut asset = Address::NULL;
    (created(at, &mut asset) != 0).then_some(asset)
}

/// Preserve lazy argument access. A declined play needs neither the loader nor the original callback.
pub struct PlayCall {
    /// Original manager play entry, required only when forwarding the call.
    function: Option<Play>,
    /// Loader supplied by the caller for any missing assets.
    descriptor: *const Loader,
    /// Receiver of the original call and the animation clock notification.
    object: Opaque,
    /// First asset key to check, identifying the character.
    pub character: u64,
    /// Second asset key to check, identifying the motion.
    pub motion: u64,
    /// Unmodified argument words read only if the play reaches the manager.
    args: *const Args,
}

impl PlayCall {
    /// Read the manager descriptor only after the near test.
    pub fn loader(&self) -> Loader {
        *refer(self.descriptor).expect("play loader")
    }

    /// Forward all stack arguments without converting their floating-point bit patterns.
    pub fn original(&self) -> u64 {
        let f = self.function.expect("manager play");
        let [a, b, c, d, e, g, h, i, j] = refer(self.args).expect("play arguments").words;
        f(self.object, self.character, self.motion, a, b, c, d, e, g, h, i, j)
    }

    /// Let the movement clock see the decision before the row is published.
    pub fn played(&self, started: bool, sim: bool) {
        played(self.object, self.character, self.motion, flag(started), flag(sim));
    }
}

/// The output pointer is both writable by the original and the return value for a masked lookup.
pub struct LookupCall {
    /// Original manager lookup used for the first attempt and any retry.
    function: Option<Lookup>,
    /// Optional replacement for the native loader.
    descriptor: *const Loader,
    /// Instance manager receiving both attempts.
    object: Opaque,
    /// Result cell written by the original lookup or cleared for a masked request.
    out: *mut Opaque,
    /// Character asset key used to resolve a miss.
    pub key: u64,
    /// Final three arguments, forwarded unchanged on each attempt.
    args: [u64; 3],
}

impl LookupCall {
    /// Acquire the native loader only after a miss with no supplied descriptor.
    pub fn loader(&self) -> Loader {
        refer(self.descriptor).copied().unwrap_or_else(|| native_loader())
    }

    /// Whether the caller supplied an output cell, independent of its current value.
    pub fn has_output(&self) -> bool {
        !self.out.is_null()
    }

    /// Read the result after the call with no borrow held across it.
    pub fn found(&self) -> bool {
        !Word::<Address>::from_c(self.out.cast()).expect("instance output").get().is_null()
    }

    /// Clear a supplied output and return its address.
    pub fn clear(&self) -> Opaque {
        Word::<Address>::from_c(self.out.cast()).expect("instance output").set(Address::NULL);
        Opaque::of_value(self.out as usize)
    }

    /// The retry uses the same pointer, key and trailing arguments.
    pub fn original(&self) -> Opaque {
        let [a, b, c] = self.args;
        self.function.expect("instance lookup")(self.object, self.out, self.key, a, b, c)
    }
}

/// Capture up to sixteen return addresses using the view scope's own stack walk.
pub fn stack(frames: &mut [u32; 16]) -> u32 {
    view_stack(frames.as_mut_ptr(), frames.len() as u32)
}

/// The actual export address used in the manager play slot and compared by C.
pub fn play_hook() -> Address {
    Code::of::<Play>(c_functions::cplay_play).address()
}

/// The manager lookup hook, including when the caller passed a null output.
pub fn lookup_hook() -> Address {
    Code::of::<Lookup>(c_functions::cplay_lookup).address()
}

/// The activation hook shared with the NPC vtable check.
pub fn activation_hook() -> Address {
    Code::of::<Activate>(c_functions::cplay_activate).address()
}

/// The overlay entry patch targets the exported function itself.
pub fn overlay_hook() -> Address {
    Code::of::<Overlay>(c_functions::cplay_overlay).address()
}

/// The idle jump and its ownership check use the same target.
pub fn idle_hook() -> Code {
    Code::of::<Idle>(c_functions::cplay_idle)
}

/// The fixture asks for a copy of the same absolute jump written by CodeWriter.
fn idle_stub(out: *mut u8) {
    let stub = slice_mut(out, 14);
    stub[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    stub[6..].copy_from_slice(&idle_hook().address().value().to_le_bytes());
}

/// The view patcher expects two little-endian byte arrays for the displacement.
pub fn change_displacement(rva: u32, old: i32, new: i32) -> bool {
    cas(rva, old.to_le_bytes().as_ptr(), new.to_le_bytes().as_ptr()) != 0
}

/// Read the overlay arguments only when forwarding to the original inside the guarded call.
fn overlay_call(f: Option<Overlay>, word: *mut u64, object: Opaque, args: *const u64) -> u64 {
    draws_api::overlay(Word::from_c(word), || {
        let a = refer_slice(args, 8);
        f.expect("start overlay")(object, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7])
    })
}

/// Collect both level lists before beginning the status row.
fn summary(out: *mut c_char, cap: usize) -> c_int {
    let mut missing = [0; 280];
    let mut present = [0; 280];
    let left = status::levels(&mut missing, level_absent);
    let right = status::levels(&mut present, level_resident);
    row(out, cap, |r| status::summary(r, left, right))
}

/// Read the row count before initializing the output, even when the index is past the last row.
fn row_text(index: u64, out: *mut c_char, cap: usize) -> c_int {
    let count = row_count();
    status::detail(&mut Row::begin_c(out, cap), index, count)
}

/// Lua sends even the refused status through the status registry.
pub fn status_done(out: &mut [u8; 4096]) -> usize {
    out[0] = 0;
    let ptr = out.as_mut_ptr().cast();
    let answer = if accept_ui() != 0 { summary(ptr, out.len()) } else { 0 };
    srow_done(CText::of(c"character_play_status"), ptr, out.len(), answer) as usize
}

/// The selected play row has its own smaller buffer and no status registry entry.
pub fn detail(index: u64, out: &mut [u8; 384]) -> usize {
    row_text(index, out.as_mut_ptr().cast(), out.len()) as usize
}

x4::c_api! {
    module "presentation/render/character_play" prefix x4cplay;
    functions {
        #[hook]
        fn cplay_activate(object: Opaque, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64,
                          a7: u64, a8: u64) -> u64 =
            asker::activate(object, [a2, a3, a4, a5, a6, a7, a8]);
        fn cplay_asker_level() -> c_int = asker::level();
        fn cplay_level_far(level: c_int) -> c_int = flag(asker::far(level));
        fn cplay_near_set(level: f64) -> c_int = flag(asker::set_near(level));
        fn cplay_near_activation_set(level: f64) -> c_int = flag(asker::set_activation(level));
        fn cplay_keep(on: c_int) -> c_int = flag(keep::enable(on != 0));
        fn cplay_keep_add(key: u64) = keep::add(key);
        fn cplay_keep_frame_with(loader: *const Loader, frame: u64) =
            keep::touch(|| *refer(loader).expect("keep loader"), frame);
        fn cplay_keep_frame(frame: u64) = keep::frame(frame);
        fn cplay_execute(
            original: Option<extern "C" fn(Opaque, u64, u64, u64, u64, u64, u64,
                                           u64, u64, u64, u64, u64) -> u64>,
            loader: *const Loader, word: *mut u64, object: Opaque, character: u64, motion: u64,
            args: *const Args, timeout: c_uint
        ) -> u64 = play_execute::execute(
            PlayCall { function: original, descriptor: loader, object, character, motion, args },
            Word::from_c(word),
            timeout,
        );
        #[hook]
        fn cplay_play(object: Opaque, character: u64, motion: u64, a4: u64, a5: u64, a6: u64, a7: u64,
                      a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) -> u64 = {
            let args = Args { words: [a4, a5, a6, a7, a8, a9, a10, a11, a12] };
            let loader = native_loader();
            cplay_execute(
                address(facts::PLAY).as_c_fn::<Play>(), &loader, rng(), object, character, motion,
                &args, WAIT_MS,
            )
        };
        fn cplay_lookup_with(
            original: Option<extern "C" fn(Opaque, *mut Opaque, u64, u64, u64, u64) -> Opaque>,
            loader: *const Loader, object: Opaque, out: *mut Opaque, key: u64, a: u64, b: u64, d: u64
        ) -> Opaque = instance_find::lookup(LookupCall {
            function: original, descriptor: loader, object, out, key, args: [a, b, d],
        });
        #[hook]
        fn cplay_lookup(object: Opaque, out: *mut Opaque, key: u64, a: u64, b: u64, d: u64) -> Opaque = {
            crate::perf::pipe_anim::door();
            cplay_lookup_with(
                address(facts::LOOKUP).as_c_fn::<Lookup>(), core::ptr::null(), object, out, key, a, b, d,
            )
        };
        fn cplay_apart_seed(caller: u64, kind: c_uint) -> u64 = draws_api::seed(caller, kind);
        fn cplay_overlay_with(
            original: Option<extern "C" fn(Opaque, u64, u64, u64, u64, u64, u64, u64, u64) -> u64>,
            word: *mut u64, object: Opaque, args: *const u64
        ) -> u64 = overlay_call(original, word, object, args);
        #[hook]
        fn cplay_overlay(object: Opaque, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64,
                         a6: u64, a7: u64, a8: u64) -> u64 = {
            let args = [a1, a2, a3, a4, a5, a6, a7, a8];
            overlay_call(address(facts::OVERLAY).as_c_fn::<Overlay>(), rng(), object, args.as_ptr())
        };
        fn cplay_idle_with(original: Option<extern "C" fn(f64) -> f64>, word: *mut u64, mean: f64) -> f64 =
            draws_api::idle(Word::from_c(word), || original.expect("idle draw")(mean));
        #[hook]
        fn cplay_idle(mean: f64) -> f64 =
            cplay_idle_with(address(facts::IDLE).as_c_fn::<Idle>(), rng(), mean);
        fn cplay_idle_stub(out: *mut u8) = idle_stub(out);
        fn cplay_idle_state() -> c_int = idle::state();
        fn cplay_apart_pins() -> c_int = flag(idle::pins());
        fn cplay_apart_restore() -> c_int = flag(idle::restore());
        fn cplay_apart_install() -> c_int = flag(idle::install());
        fn cplay_apart_owned() -> c_int = flag(idle::owned());
        fn cplay_pins_ok() -> c_int = flag(hooks::pins());
        fn cplay_object_ok() -> c_int = flag(hooks::object());
        fn cplay_swap(expected: Opaque, value: Opaque) -> c_int =
            flag(hooks::swap(Address::new(expected.value()), Address::new(value.value())));
        fn cplay_arm(requested: c_int) -> c_int = flag(hooks::arm(requested));
        fn cplay_owned() -> c_int = flag(hooks::owned());
        fn cplay_check() -> c_int = flag(hooks::check());
        fn cplay_restore() = hooks::restore();
        fn cplay_status(out: *mut c_char, cap: usize) -> c_int = summary(out, cap);
        fn cplay_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int = row_text(index, out, cap);
    }
    lua {
        lua_character_play = lua_export::play;
        lua_character_keep = lua_export::keep;
        lua_character_near = lua_export::near;
        lua_character_near_activation = lua_export::near_activation;
        lua_character_play_noload = lua_export::noload;
        lua_character_view_loads = lua_export::view_loads;
        lua_character_play_status = lua_export::status;
        lua_character_play_row = lua_export::row;
    }
    imports {
        fn session_active() -> c_int = "stats.active";
        fn worker_id() -> u32 = "ui_thread";
        fn boot_mode() -> c_int = "boot_mode";
        fn phase() -> c_int = "boot_phase";
        fn issued() -> u64 = "stats.issued";
        fn accept_ui() -> c_int = "accept_ui()";
        fn srow_done(name: CText, out: *mut c_char, cap: usize, n: c_int) -> c_int =
            "srow_done(name, out, cap, n)";
        fn stage() -> CText = "cplay_stage";
        fn set_stage(name: CText) = "(void)(cplay_stage = name)";
        fn failure_count() -> i64 = "InterlockedCompareExchange64(&cplay_failures, 0, 0)";
        fn count_failure() = "(void)InterlockedIncrement64(&cplay_failures)";
        fn count_foreign() = "(void)InterlockedIncrement64(&cplay_foreign)";
        fn row_count() -> i64 = "InterlockedCompareExchange64(&cplay_rows, 0, 0)";
        fn reserve_row() -> i64 = "InterlockedIncrement64(&cplay_rows)";
        fn publish_row(i: u64, record: &PlayRow) = "(void)(cplay_ring[i] = *record)";
        fn get_row(i: u64) -> PlayRow = "cplay_ring[i]";
        fn pin_matches(i: u32, at: Address) -> c_int = "hash_ok(at, cplay_pins[i].size, cplay_pins[i].sha)";
        fn activating() -> Opaque = "cplay_activating";
        fn set_activating(object: Opaque) = "(void)(cplay_activating = object)";
        fn activation_override() -> Option<extern "C" fn(Opaque, u64, u64, u64, u64, u64, u64, u64) -> u64> =
            "cplay_activate_override";
        fn inside_move() -> c_int = "bclk_inside";
        fn moving_body() -> Opaque = "bclk_self";
        fn moving_npc() -> u64 = "bclk_npc";
        fn moving_site() -> u32 = "bclk_site";
        fn identity_key(id: u64, klass: &mut c_uint) -> u64 = "world_identity_key(id, klass)";
        fn played(object: Opaque, character: u64, motion: u64, started: c_int, sim: c_int) =
            "bclk_played(object, character, motion, started, sim)";
        fn level_absent(i: u32) -> u64 = "cplay_level_absent[i]";
        fn level_resident(i: u32) -> u64 = "cplay_level_resident[i]";
        fn scope_absent(i: u32) -> u64 = "cplay_scope_absent[i]";
        fn count_absent(i: u32) = "(void)++cplay_level_absent[i]";
        fn count_resident(i: u32) = "(void)++cplay_level_resident[i]";
        fn count_scope(i: u32) = "(void)++cplay_scope_absent[i]";
        fn count_lookup_absent() = "(void)InterlockedIncrement64(&cplay_lookup_absent)";
        fn count_lookup_loaded() = "(void)InterlockedIncrement64(&cplay_lookup_loaded)";
        fn scope_override() -> Option<extern "C" fn() -> c_uint> = "cplay_view_scope_override";
        fn scope() -> u32 = "view_ui_scope()";
        fn view_stack(out: *mut u32, n: c_uint) -> c_uint = "view_ui_stack(out, n)";
        fn miss_key(i: u32) -> u64 = "cplay_noload_keys[i]";
        fn set_miss_key(i: u32, key: u64) = "(void)(cplay_noload_keys[i] = key)";
        fn seen(i: u32) -> u8 = "cplay_noload_seen[i]";
        fn mark_seen(i: u32) = "(void)(cplay_noload_seen[i] = 1)";
        fn keep_key(i: u32) -> u64 = "cplay_keep_keys[i]";
        fn set_keep_key(i: u32, key: u64) = "(void)(cplay_keep_keys[i] = key)";
        fn getter() -> Option<extern "C" fn(Opaque, u64, u32, u32) -> u64> = "cplay_keep_get";
        fn set_getter(get: Option<extern "C" fn(Opaque, u64, u32, u32) -> u64>) =
            "(void)(cplay_keep_get = get)";
        fn native_loader() -> Loader = "sorder_native_loader()";
        fn entry(loader: &Loader, key: u64) -> Address = "sorder_entry(loader, key)";
        fn created(at: Address, dest: &mut Address) -> c_int = "created_read(at, dest, 8)";
        fn rng() -> *mut u64 = "interrupt_rng()";
        fn steps(first: u64, last: u64) -> u32 = "script_rng_steps(first, last)";
        fn seed(domain: u64, frame: u64, caller: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, frame, caller, stream, ordinal, detail)";
        fn caller_word(i: u32) -> u64 = "cplay_callers[i].caller";
        fn next_caller(i: u32) -> u32 = "cplay_callers[i].count++";
        fn set_caller(i: u32, word: u64) = "(void)(cplay_callers[i].caller = word)";
        fn start_caller(i: u32) = "(void)(cplay_callers[i].count = 1)";
        fn pair_character(i: u32) -> u64 = "cplay_pairs[i].character";
        fn pair_motion(i: u32) -> u64 = "cplay_pairs[i].motion";
        fn next_pair(i: u32) -> u32 = "cplay_pairs[i].count++";
        fn set_character(i: u32, key: u64) = "(void)(cplay_pairs[i].character = key)";
        fn set_motion(i: u32, key: u64) = "(void)(cplay_pairs[i].motion = key)";
        fn start_pair(i: u32) = "(void)(cplay_pairs[i].count = 1)";
        fn idle_page() -> Address = "cplay_idle_page";
        fn page() -> Option<CodePage<PAGE>> = "cplay_idle_page";
        fn save_page(value: Option<CodePage<PAGE>>) = "(void)(cplay_idle_page = value)";
        fn cas(rva: u32, old: *const u8, new: *const u8) -> c_int = "view_cas_bytes(rva, old, new, 4)";
    }
    c_vars {
        installed: c_int = "cplay_installed";
        restored: c_int = "cplay_restored";
        mode: c_int = "cplay_mode";
        noload: c_int = "cplay_noload";
        near: c_int = "cplay_near";
        near_activation: c_int = "cplay_near_activation";
        activate_installed: c_int = "cplay_activate_installed";
        keep_on: c_int = "cplay_keep_on";
        lookup_installed: c_int = "cplay_lookup_installed";
        view_pass: c_int = "cplay_view_pass";
        apart: c_int = "cplay_apart";
        pair_count: c_uint = "cplay_pair_count";
        caller_count: c_uint = "cplay_caller_count";
        noload_count: c_uint = "cplay_noload_count";
        noload_resident: c_uint = "cplay_noload_resident";
        keep_count: c_uint = "cplay_keep_count";
        keep_next: c_uint = "cplay_keep_next";
        failures: Volatile<i64> = "cplay_failures";
        rows: Volatile<i64> = "cplay_rows";
        foreign: Volatile<i64> = "cplay_foreign";
        lookup_absent: Volatile<i64> = "cplay_lookup_absent";
        lookup_loaded: Volatile<i64> = "cplay_lookup_loaded";
        lookup_late: u64 = "cplay_lookup_late";
        calls: u64 = "cplay_calls";
        frame_calls: u64 = "cplay_frame_calls";
        native: u64 = "cplay_native";
        resident: u64 = "cplay_resident";
        absent: u64 = "cplay_absent";
        invalid: u64 = "cplay_invalid";
        loads: u64 = "cplay_loads";
        unloaded: u64 = "cplay_unloaded";
        load_us: u64 = "cplay_load_us";
        load_max_us: u64 = "cplay_load_max_us";
        keyed: u64 = "cplay_keyed";
        declined: u64 = "cplay_declined";
        draws: u64 = "cplay_draws";
        uncounted: u64 = "cplay_uncounted";
        overflow: u64 = "cplay_overflow";
        tick: u64 = "cplay_tick";
        near_masked_lookups: u64 = "cplay_near_masked_lookups";
        near_masked_plays: u64 = "cplay_near_masked_plays";
        activations: u64 = "cplay_activations";
        noload_last: u64 = "cplay_noload_last";
        keep_touches: u64 = "cplay_keep_touches";
        keep_dropped: u64 = "cplay_keep_dropped";
        keep_last: u64 = "cplay_keep_last";
        view_passed: u64 = "cplay_view_passed";
        lookup_missed_key: u64 = "cplay_lookup_missed_key";
        lookup_missed_tick: u64 = "cplay_lookup_missed_tick";
        overlay_calls: u64 = "cplay_overlay_calls";
        overlay_drew: u64 = "cplay_overlay_drew";
        idle_calls: u64 = "cplay_idle_calls";
    }
    constants {
        CPLAY_OFF = types::OFF;
        CPLAY_OBSERVE = types::OBSERVE;
        CPLAY_SYNC = types::SYNC;
        CPLAY_ABSENT = types::ABSENT;
        CPLAY_RESIDENT = types::RESIDENT;
        CPLAY_INVALID = types::INVALID;
        CPLAY_LEVEL_NONE = types::UNKNOWN;
        CPLAY_LEVEL_PLAYER = types::PLAYER;
        MRNG_PLAYER = types::PLAYER_MOVE;
        VIEW_UI_NONE = types::VIEW_NONE;
        VIEW_UI_SCOPES = types::SCOPES;
        CPLAY_RING = types::RING;
        CPLAY_PAIRS = types::PAIRS;
        CPLAY_NOLOAD_KEYS = types::MEASURE;
        CPLAY_KEEP = types::KEEP;
        CPLAY_KEEP_TICKS = types::INTERVAL;
        CPLAY_WAIT_MS = WAIT_MS;
        SORDER_SYNC_FLAGS = QUEUE_SYNC;
        CPLAY_DOMAIN = types::PLAY_DOMAIN;
        CPLAY_APART_DOMAIN = types::LOOKS_DOMAIN;
        CPLAY_OBJECT = facts::MANAGER;
        CPLAY_VTABLE = facts::TABLE;
        CPLAY_PLAY = facts::PLAY;
        CPLAY_START = facts::START;
        CPLAY_QUEUED = facts::QUEUED;
        CPLAY_LOOKUP = facts::LOOKUP;
        CPLAY_OVERLAY = facts::OVERLAY;
        CPLAY_SLOT = facts::PLAY_SLOT;
        CPLAY_LOOKUP_SLOT = facts::LOOKUP_SLOT;
        CPLAY_OVERLAY_SLOT = facts::OVERLAY_SLOT;
        CPLAY_ACTIVATE = facts::ACTIVATE;
        CPLAY_NPC_VTABLE = facts::NPC_TABLE;
        CPLAY_ACTIVATE_SLOT = facts::ACTIVATE_OFFSET;
        CPLAY_GET_ASSET = facts::GET;
        CPLAY_IDLE_SITE = facts::IDLE_CALL.rva;
        CPLAY_IDLE_DRAW = facts::IDLE;
        CPLAY_IDLE_BLOCK = facts::IDLE_BLOCK;
        CPLAY_IDLE_BLOCK_SIZE = facts::IDLE_BYTES;
    }
    layouts {
        type sorder_loader = Loader { queue: queue, manager: manager, lock: lock,
                                          done: done, limits: limits, direct: direct };
        type cplay_args = Args { a: words };
        type cplay_row = PlayRow {
            tick: tick, character: character, motion: motion, caller: caller, seed: seed, exit: exit,
            ordinal: ordinal, pair: pair, draws: draws, load_us: load_us, before: before, loaded: loaded,
            result: result, mode: mode, level: level, scope: scope, from: from, npc: npc
        };
    }
}
