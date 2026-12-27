//! Run one native build with its take time in TLS and account for it at the release join.
use x4::c::Opaque;
use x4::data::{nav_mesh_cache::proposed::function, thread_state};
use x4::{Address, image, os, thread};

use super::types::{ASYNC, BUILD_WAIT, BuildRow, DEFERRED, GENERATE, JOIN_MAX, REGENERATE, RUN, SNAPSHOT};
use super::{boxes_merge, c_api as c, publication_wait, release_wait, tiles_apply, worker_gate};

/// The join must see exactly the busy predicate the cache worker was given.
pub type Busy = extern "C" fn(Opaque, u64) -> u8;

/// A generation receives two arguments. A regeneration also sees the loop's copy of the parameters.
#[derive(Clone, Copy)]
pub struct Build {
    /// Generate a new helper or regenerate an existing one.
    pub kind: u32,
    /// Cache on whose worker the build runs.
    pub cache: Opaque,
    /// Runtime ID of the object being built.
    pub id: u64,
    /// Rebuild parameters, absent for generation.
    pub params: Opaque,
    /// Native entry with the signature selected by the build kind.
    pub original: Address,
    /// Optional predicate shared with the join during the take.
    pub busy: Option<Busy>,
}

/// Time and membership are sampled when the worker claims the build under the lock.
struct Take {
    /// Whether the active join claimed the build.
    joined: bool,
    /// Simulation time sampled on taking the build.
    time: f64,
    /// Tick charged to the build, updated at release for background work.
    tick: u64,
}

impl Build {
    /// Forward the exact signature of the intercepted site, including an interposed test entry.
    fn invoke(self) -> u64 {
        if self.kind == u32::from(GENERATE) {
            let generate = self.original.as_c_fn::<extern "C" fn(Opaque, u64) -> u64>();
            generate.expect("mesh generation")(self.cache, self.id)
        } else {
            let rebuild = self.original.as_c_fn::<extern "C" fn(Opaque, u64, Opaque) -> u64>();
            rebuild.expect("mesh regeneration")(self.cache, self.id, self.params)
        }
    }

    /// Count a closed-gate wait only once across all busy-ID retries.
    fn wait(self) {
        c::held.set(1);
        c::held_id.set(self.id);
        c::set_busy(self.busy);
        c::deferred.set(0);
        c::thread_state.set(BUILD_WAIT);
        let mut waited = false;
        loop {
            worker_gate::wait_closed(Address::new(self.cache.value()), || {
                if !waited {
                    c::waited.set(c::waited.get().wrapping_add(1));
                    waited = true;
                }
            });
            if !worker_gate::gated()
                || !self.busy.is_some_and(|busy| c::joining.get() != 0 && busy(self.cache, self.id) != 0)
            {
                return;
            }
            defer();
        }
    }

    /// Free any prior tile array before clearing the build, then expose this take to the join.
    fn begin(self) -> Option<Take> {
        if worker_gate::before_load() {
            c::pre_gate.set(c::pre_gate.get().wrapping_add(1));
            return None;
        }
        self.wait();
        let joined = worker_gate::gated() && c::joining.get() != 0;
        let time = c::game_time.get();
        let tick = if joined { c::join_tick.get() } else { c::issued_volatile() };
        c::busy_now.set(1);
        c::free_tiles();
        c::clear_build();
        c::active.set(1);
        c::build_cache.set(Address::new(self.cache.value()));
        c::build_id.set(self.id);
        c::build_kind.set(self.kind);
        c::release_tick.set(tick);
        c::take.set(tick);
        c::background.set(i32::from(c::mode.get() == ASYNC && joined));
        c::build_start.set(os::performance_counter());
        c::thread_state.set(if c::background.get() != 0 { SNAPSHOT } else { RUN });
        if c::background.get() != 0 {
            c::async_builds.set(c::async_builds.get().wrapping_add(1));
        }
        Some(Take { joined, time, tick })
    }

    /// Whose mesh this is, for the receipt, inside the take's join: the object has the same key on every client and is
    /// there on all or on none. At the release it may have ended, and how soon a dead object leaves X4's map (and the
    /// created identities) is each PC's own matter.
    fn ask(self, joined: bool) {
        let mut class = super::types::KEY_NONE;
        if joined {
            c::build_key.set(c::world_key(self.id, &mut class));
        }
        c::build_class.set(class);
        c::build_here.set(i32::from(!joined || c::exists_now(self.id) != 0));
    }

    /// Only a background rebuild can consume later requests for this ID.
    fn boxes(self) {
        if self.kind == REGENERATE && !self.params.is_null() {
            let params = Address::new(self.params.value());
            if c::background.get() != 0 {
                boxes_merge::coalesce(Address::new(self.cache.value()), self.id, params);
            } else if boxes_merge::first(params) {
                c::members.set(1);
            }
        }
    }

    /// Attribute a completed build even if it returned without a publish or event.
    fn finish(self, mut take: Take, has_tls: bool, mut seen: f64) {
        publication_wait::mark_ready();
        if c::background.get() != 0 && c::snapped.get() != 0 && c::build_released.get() == 0 {
            release_wait::wait(Address::new(self.cache.value()));
            c::build_released.set(1);
        }
        if c::held_count.get() != 0 {
            tiles_apply::discard();
            c::held_count.set(0);
        }
        let inside = c::background.get() != 0 && worker_gate::gated() && c::joining.get() != 0;
        if c::background.get() != 0 {
            if inside {
                take.tick = c::join_tick.get();
                seen = c::release_time.get();
                if c::snapped.get() == 0 {
                    seen = take.time;
                }
            } else {
                take.joined = false;
            }
        }
        c::busy_now.set(0);
        c::held.set(0);
        c::deferred.set(0);
        if self.kind == u32::from(GENERATE) {
            c::generated.set(c::generated.get().wrapping_add(1));
        } else {
            c::regenerated.set(c::regenerated.get().wrapping_add(1));
        }
        let work = c::work_us.get();
        c::build_us.set(c::build_us.get().wrapping_add(work));
        if work > c::max_build_us.get() {
            c::max_build_us.set(work);
        }
        if take.joined {
            self.remember(has_tls);
        } else {
            c::free_builds.set(c::free_builds.get().wrapping_add(1));
        }
        self.record(take, work, if has_tls { seen.to_bits() } else { 0 });
        c::active.set(0);
        c::thread_state.set(RUN);
    }

    /// A full receipt stops the module but still leaves the build visible in the ring.
    /// Zero-tile, zero-geometry no-op builds stay in the diagnostic ring but are excluded from the receipt.
    fn remember(self, has_tls: bool) {
        c::join_builds.set(c::join_builds.get().wrapping_add(1));
        if has_tls {
            c::tls_set.set(c::tls_set.get().wrapping_add(1));
        } else {
            c::tls_missing.set(c::tls_missing.get().wrapping_add(1));
        }
        if c::tiles.get() != 0 || c::geoms.get() != 0 {
            if c::join_count.get() >= JOIN_MAX {
                c::fail(c"join_full");
            } else {
                c::add_join_id(self.id);
                c::add_join_key(c::build_key.get());
                c::add_join_class(c::build_class.get());
                c::add_join_here(c::build_here.get());
                c::add_join_kind(self.kind as u8);
            }
        }
    }

    /// Reserve the row before reading the remaining fields of the shared build.
    fn record(self, take: Take, work: u64, bits: u64) {
        let at = c::add_row().wrapping_sub(1) as u64;
        let row = BuildRow {
            tick: take.tick,
            id: self.id,
            micros: work,
            time: bits,
            take: c::take.get(),
            gather_us: c::gather_us.get(),
            prep_us: c::prep_us.get(),
            wait_us: c::build_wait.get(),
            stall_us: c::build_stall.get(),
            tiles: c::tiles.get(),
            kept: c::kept.get(),
            skipped: c::skipped_tiles.get(),
            geoms: c::geoms.get(),
            est_us: c::estimate_us.get(),
            k: c::delay.get(),
            merged: c::build_merged.get(),
            snap: c::snap.get(),
            kind: self.kind as u8,
            joined: u8::from(take.joined),
            background: c::background.get() as u8,
            pad: [0; 5],
        };
        c::write_build(at, row);
    }

    /// Save the worker time before stamping, read it back before the native call, restore after unlocking.
    pub fn run(self) -> u64 {
        if c::lock_ready() == 0 {
            return self.invoke();
        }
        let Some(take) = c::locked(|| self.begin()) else {
            return self.invoke();
        };
        self.ask(take.joined);
        self.boxes();
        let tls = c::tls_block();
        let mut saved = 0.0;
        let mut seen = 0.0;
        if !tls.is_null() {
            let clock = tls.offset(thread_state::GAME_TIME);
            saved = clock.load_plain::<f64>();
            if take.joined {
                clock.store_plain(take.time);
            }
            seen = clock.load_plain();
        }
        let result = self.invoke();
        c::locked(|| self.finish(take, !tls.is_null(), seen));
        if !tls.is_null() {
            tls.offset(thread_state::GAME_TIME).store_plain(saved);
        }
        result
    }
}

/// Retry a busy object when the current join closes or another join opens.
fn defer() {
    let seq = c::join_sequence.get();
    c::deferred.set(1);
    c::deferred_sequence.set(seq);
    c::deferrals.set(c::deferrals.get().wrapping_add(1));
    c::thread_state.set(DEFERRED);
    while worker_gate::gated()
        && c::closed.get() == 0
        && c::joining.get() != 0
        && c::join_sequence.get() == seq
    {
        c::leave();
        thread::sleep(1);
        c::enter();
    }
    c::deferred.set(0);
    c::thread_state.set(BUILD_WAIT);
}

/// Sites 0 and 1 supply the native busy test and the matching build function.
pub fn native(kind: u32, cache: Opaque, id: u64, params: Opaque) -> u64 {
    let rva = if kind == REGENERATE { function::REGENERATE.rva } else { function::GENERATE.rva };
    Build {
        kind,
        cache,
        id,
        params,
        original: image::address(rva),
        busy: image::address(function::IS_BUSY.rva).as_c_fn(),
    }
    .run()
}
