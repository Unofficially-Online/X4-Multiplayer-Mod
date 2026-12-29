//! Experimental solo overlap. Run GameRender once against the preceding bank before the
//! simulation swaps it. Only a joined call can replace the ordinary slot on the frame thread.
//! The engine can still access live state. In particular this is not a snapshot of animations,
//! visibility or Lua. Never enter the display layers which edit shared poses on a helper.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use x4::c::{Opaque, Word};
use x4::data::{component, thread_state, vbi_table};
use x4::{Address, CText, Cell, Row, gate, guard, image, os, tls};

use super::state::STATE;
use super::types::Mode;
use super::{c_api, entry_install, renders_set};
use crate::perf::v3_faction_picture;

/// The engine context to install and restore on the worker.
#[derive(Clone, Copy)]
struct Context {
    /// X4's game time.
    time: u64,
    /// Its previous frame's time.
    previous: u64,
    /// The render RNG word.
    word: u64,
    /// The view selector (1: the frame thread's view).
    view: u32,
}

impl Context {
    /// The frame thread's (or a helper's) context words from its X4 thread block.
    fn read(block: Address) -> Self {
        Self {
            time: block.offset(thread_state::GAME_TIME).load_plain(),
            previous: block.offset(thread_state::PREVIOUS_TIME).load_plain(),
            word: block.offset(thread_state::RNG_STATE).load_plain(),
            view: block.offset(thread_state::VIEW_SELECTOR).load_plain(),
        }
    }

    /// These words into the thread block `block`.
    fn install(self, block: Address) {
        block.offset(thread_state::GAME_TIME).store_plain(self.time);
        block.offset(thread_state::PREVIOUS_TIME).store_plain(self.previous);
        block.offset(thread_state::VIEW_SELECTOR).store_plain(self.view);
        block.offset(thread_state::RNG_STATE).store_plain(self.word);
    }
}

/// Only the pinned slot instance may be passed to the original Move.
#[derive(Clone, Copy)]
pub(crate) struct Call {
    /// The gate tick it is for.
    tick: u64,
    /// The picture's player: the presented slot at the freeze (0: the client's own view). With the tick, its tag.
    player: u32,
    /// The frame thread's ID.
    owner: u32,
    /// The pinned slot instance.
    object: Opaque,
    /// The view bank it draws.
    bank: u32,
    /// The frame thread's context words.
    context: Context,
    /// Client `k >= 2` read-only `PresContext` binding captured on the frame thread (`None` for Client 1).
    pres_binding: Option<crate::perf::pres_hooks::PresBinding>,
}

/// The helper never writes the frame thread's RNG or accounting.
#[derive(Clone, Copy)]
pub(crate) struct Done {
    /// The call it answers.
    call: Call,
    /// Drawn inside the display scopes; the HUD boxes still owed on the frame thread.
    scoped: bool,
    /// The RNG word after the call.
    after: u64,
    /// The call's time, ns.
    ns: u64,
}

/// Frame thread only, between the pre-swap join and slot 10 of the same tick.
static READY: Cell<Option<Done>> = Cell::new(None);
/// A receipt is waiting for slot 10.
static ARMED: AtomicBool = AtomicBool::new(false);
/// Calls frozen.
static ISSUED: AtomicU64 = AtomicU64::new(0);
/// Calls joined.
static FINISHED: AtomicU64 = AtomicU64::new(0);
/// Receipts that replaced the ordinary slot.
static USED: AtomicU64 = AtomicU64::new(0);
/// Receipts dropped (another tick, object or thread).
static STALE: AtomicU64 = AtomicU64::new(0);
/// Joined calls' time, ns.
static NS: AtomicU64 = AtomicU64::new(0);
/// HUD box projections run on the frame thread for scoped calls.
static HUD: AtomicU64 = AtomicU64::new(0);
/// Receipts refused by their tag: drawn for another player than the one presented at slot 10.
static TAG_REFUSED: AtomicU64 = AtomicU64::new(0);

/// The presented slot now (0: the client's own view).
fn presented() -> u32 {
    u32::try_from(c_api::presented_slot()).unwrap_or(u32::MAX)
}

/// True when `pilot_present` is presenting another client (`pres_active && pres_slot >= 2`).
pub(crate) fn presenting_other() -> bool {
    c_api::presenting_other() != 0
}

/// True when Client `2..N`'s `GameRender` must run inside `pres_render_call()` -> `pres_enter()` /
/// `fpres_enter(slot)` on the frame thread rather than on a `pres_hooks` helper:
/// - split-company (`factions`) mode (`faction_scope_needed`; not with `X4MP_V3_FACTION_PICTURE=2`, which leaves the map
///   scenes to slot 10 and lends the rest), where `HoloMap::Render` (`UMB_DrawFogOfWar`,
///   `UMB_GetColor` -> `IsPlayerOwned`, `RenderSector`) reads process-global `g_PlayerFaction` (`0x38f4bd0`)
///   which cannot be mutated on a helper while simulation slots `4..9` execute concurrently;
/// - fullscreen menus such as the Map (`fullscreen_menu`), where `UMB_DrawPlayer` -> `UMB_GetPlayerTarget`
///   (`0xde5925`) reads `p1 + 0x6a30` (`PRES_LAST_SHIP`).
pub(super) const fn client2_needs_frame_scope(
    presenting_other: bool,
    faction_scope_needed: bool,
    fullscreen_menu: bool,
) -> bool {
    presenting_other && (faction_scope_needed || fullscreen_menu)
}

/// Check both the slot identity and the installed wrapper before dispatch.
pub(crate) fn freeze(tick: u64, bank: u32) -> Option<Call> {
    if ARMED.swap(false, Ordering::Acquire) {
        READY.set(None);
        STALE.fetch_add(1, Ordering::Relaxed);
    }
    if tick <= 1
        || STATE.active.load(Ordering::SeqCst) == 0
        || STATE.installed.get() == 0
        || STATE.mode.get() != Mode::SPLIT
    {
        return None;
    }
    let table = image::read_global::<Address>(&vbi_table::global::INSTANCE)?;
    if table.is_null() || table.offset(vbi_table::proposed::LOADING).read::<i32>()? != 0 {
        return None;
    }
    let index = vbi_table::proposed::slot::RENDER.0 as usize;
    let object = table.offset(index * size_of::<Address>()).read::<Address>()?;
    let block = tls::x4_block();
    if block.is_null()
        || object.is_null()
        || object.read::<Address>()?.offset(size_of::<Address>()) != entry_install::entry()
        || entry_install::entry().read::<Address>()? != c_api::move_wrapped_code()
    {
        return None;
    }
    let mut context = Context::read(block);
    if context.view != 1 {
        return None;
    }
    // Client k (k >= 2) draws inside pilot_present's scope by default, which swaps SIM bytes in place and
    // cannot open on a helper during slots 4..9. Behind X4MP_PRES_HOOKS=2 with all 32 verified read hooks
    // installed (prh_refused == 0), we capture an immutable PresBinding without mutating slot 1 and unlock
    // the Presentation Window for Client k alongside a published-bank-only pilot_eye/pwcam view scope.
    let player = presented();
    let pres_binding = if c_api::presenting_other() != 0 {
        let own_company = crate::players::factions::faction_present::needs_scope(player);
        if client2_needs_frame_scope(
            true,
            own_company && !v3_faction_picture::lends(),
            crate::presentation::ui::ui_frames::fullscreen_menu_open(),
        ) {
            return None;
        }
        if !crate::perf::pres_hooks::requested() || !crate::perf::pres_hooks::install() {
            return None;
        }
        if !crate::perf::pres_hooks::active_for_client2() {
            return None;
        }
        let binding = crate::perf::pres_hooks::capture_binding(player)?;
        if own_company {
            v3_faction_picture::lent();
        }
        Some(binding)
    } else {
        None
    };
    // Retire already-finished movement controllers on player_camera synchronously on MoveWorker before
    // launching GameRender on a helper thread (GitHub #43 defense-in-depth alongside camera_guard).
    let _ = crate::perf::camera_guard::age_player_camera();
    context.word = STATE.word.get();
    crate::perf::particles_beside::before_picture();
    ISSUED.fetch_add(1, Ordering::Relaxed);
    Some(Call {
        tick,
        player,
        owner: os::thread_id(),
        object: Opaque::of_value(object.value()),
        bank,
        context,
        pres_binding,
    })
}

/// Only the stripe containing ordinal zero enters X4. Restore the helper on unwind.
pub(crate) fn run(call: Call) -> Option<Done> {
    run_with(call, false)
}

/// X4MP_PICTURE=4: the same call inside the display modules' scopes (they swap display poses in and out around
/// it), so the drawn picture matches the ordinary slot; the scopes open on a helper during the path wait.
pub(crate) fn run_scoped(call: Call) -> Option<Done> {
    run_with(call, true)
}

/// The shared body of both placements.
fn run_with(call: Call, scoped: bool) -> Option<Done> {
    let block = tls::x4_block();
    if block.is_null()
        || os::thread_id() == call.owner
        || image::read_global::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX)? != call.bank
    {
        return None;
    }
    let original = renders_set::x4_move().as_c_fn::<c_api::MoveFn>()?;
    let pres = call.pres_binding.map(|binding| (binding, call.bank));
    let saved = Context::read(block);
    let started = os::now_ns();
    let after = guard::finally(
        || {
            call.context.install(block);
            let ran = if scoped {
                renders_set::scoped(pres, || original(call.object))
            } else {
                match pres {
                    Some((binding, bank)) => {
                        crate::perf::pres_hooks::with_helper_scope(binding, bank, || original(call.object))
                            .is_some()
                    }
                    None => {
                        original(call.object);
                        true
                    }
                }
            };
            ran.then(|| block.offset(thread_state::RNG_STATE).load_plain::<u64>())
        },
        || {
            saved.install(block);
        },
    )?;
    Some(Done { call, after, scoped, ns: os::now_ns().saturating_sub(started) })
}

/// Publish independently of the HUD packet. A rejected packet must never repeat a real Move.
pub(crate) fn join(done: Done) {
    FINISHED.fetch_add(1, Ordering::Relaxed);
    NS.fetch_add(done.ns, Ordering::Relaxed);
    READY.set(Some(done));
    ARMED.store(true, Ordering::Release);
}

/// Why a waiting receipt does not replace the ordinary slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Refused {
    /// Another tick, object or thread.
    Stale,
    /// Its tag names another player than the one presented now (the 'wrong player's view').
    Tag,
}

/// An issued job alone cannot suppress an engine callback; its tag (player + tick) must match the slot's.
fn take(
    slot: &Cell<Option<Done>>,
    tick: u64,
    player: u32,
    object: Opaque,
    owner: u32,
) -> Result<Done, Refused> {
    let done = slot.get().ok_or(Refused::Stale)?;
    if done.call.owner != owner {
        return Err(Refused::Stale);
    }
    slot.set(None);
    if done.call.player != player {
        return Err(Refused::Tag);
    }
    if done.call.tick == tick && done.call.object == object { Ok(done) } else { Err(Refused::Stale) }
}

/// Retire exactly one completed call. Leave UI handling and the caller's RNG on the frame thread.
pub(super) fn consume(object: Opaque, word: Word<u64>) -> bool {
    if !ARMED.load(Ordering::Acquire) || !gate::on_frame_thread() {
        return false;
    }
    ARMED.store(false, Ordering::Release);
    let done = match take(&READY, gate::tick(), presented(), object, os::thread_id()) {
        Ok(done) => done,
        Err(why) => {
            let counter = if why == Refused::Tag { &TAG_REFUSED } else { &STALE };
            counter.fetch_add(1, Ordering::Relaxed);
            return false;
        }
    };
    renders_set::frame_note();
    STATE.entry.set(word.get());
    STATE.calls.bump();
    STATE.frame_calls.bump();
    STATE.word.set(done.after);
    STATE.exit.set(word.get());
    renders_set::counts_add(done.call.context.word, done.after, 0, None);
    c_api::slot10_done(0);
    STATE.stage.set(CText::of(c"early"));
    USED.fetch_add(1, Ordering::Relaxed);
    if done.scoped && !v3_faction_picture::maps::due() {
        // The HUD boxes need the UI Lua state on the frame thread: project them here, for
        // the next picture (one step later than the ordinary slot, like the picture itself).
        if let Some(binding) = done.call.pres_binding
            && crate::players::camera::pilot_eye::c_api::present_open() == 0
        {
            let bank = image::read_global::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX)
                .unwrap_or(done.call.bank);
            let _ = crate::perf::pres_hooks::with_helper_scope(binding, bank, || {
                crate::presentation::ui::hud_boxes::frame();
            });
        } else {
            crate::presentation::ui::hud_boxes::frame();
        }
        HUD.fetch_add(1, Ordering::Relaxed);
    }
    true
}

/// Record call coverage separately from the camera/HUD observer.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("issued", ISSUED.load(Ordering::Relaxed));
    row.u64("early", FINISHED.load(Ordering::Relaxed));
    row.u64("used", USED.load(Ordering::Relaxed));
    row.u64("stale", STALE.load(Ordering::Relaxed));
    row.u64("early_ns", NS.load(Ordering::Relaxed));
    row.u64("early_hud", HUD.load(Ordering::Relaxed));
    row.u64("early_tag_refused", TAG_REFUSED.load(Ordering::Relaxed));
}

/// Synthetic receipts, including stale generations and repeated callbacks.
pub(crate) fn selftest() -> bool {
    let object = Opaque::of_value(1);
    let context = Context { time: 2, previous: 1, word: 3, view: 1 };
    let call = Call { tick: 7, player: 0, owner: 2, object, bank: 1, context, pres_binding: None };
    let done = Some(Done { call, after: 4, scoped: false, ns: 1 });
    let slot = Cell::new(done);
    let tagged = Cell::new(done);
    take(&slot, 7, 0, object, 3).err() == Some(Refused::Stale)
        && take(&slot, 7, 0, object, 2).is_ok()
        && take(&slot, 7, 0, object, 2).err() == Some(Refused::Stale)
        && take(&Cell::new(done), 8, 0, object, 2).err() == Some(Refused::Stale)
        && take(&Cell::new(done), 7, 0, Opaque::NULL, 2).err() == Some(Refused::Stale)
        // The tag: a picture frozen for the own view never answers player 2's slot, and is dropped by it.
        && take(&tagged, 7, 2, object, 2).err() == Some(Refused::Tag)
        && tagged.get().is_none()
        // Client 1 always offloads; Client 2 offloads in coop flight, stays on frame scope in factions or map.
        && !client2_needs_frame_scope(false, true, true)
        && !client2_needs_frame_scope(true, false, false)
        && client2_needs_frame_scope(true, true, false)
        && client2_needs_frame_scope(true, false, true)
        && client2_needs_frame_scope(true, true, true)
}

#[cfg(test)]
mod tests {
    use super::{client2_needs_frame_scope, selftest};

    #[test]
    fn early_selftest_and_client2_frame_scope_guard() {
        assert!(selftest());
        assert!(!client2_needs_frame_scope(false, false, false));
        assert!(!client2_needs_frame_scope(false, true, false));
        assert!(!client2_needs_frame_scope(false, false, true));
        assert!(!client2_needs_frame_scope(true, false, false));
        assert!(client2_needs_frame_scope(true, true, false));
        assert!(client2_needs_frame_scope(true, false, true));
        assert!(client2_needs_frame_scope(true, true, true));
    }
}
