//! Only a real step with a known later render rendezvous may leave the UI entry early.
use x4::data::{game_client, game_render, thread_state, ui_controller, vbi_table};
use x4::{Address, float, gate, guard, image, tls};

use crate::perf::background::window;
use x4::perf_hooks;

/// Thread-local inputs to the complete UI call (or to a part of `perf::pipe_line`). The helper uses its own RNG storage.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    /// Current engine time, copied bit for bit.
    now: u64,
    /// Previous engine time.
    previous: u64,
    /// Simulation view selector.
    view: u32,
    /// Initial random word. Never overwrite later draws on the simulation thread.
    word: u64,
    /// SSE control and status.
    csr: u32,
}

impl Context {
    /// Read only the fields this call borrows.
    pub(crate) fn read(block: Address) -> Self {
        Self {
            now: block.offset(thread_state::GAME_TIME).load_plain(),
            previous: block.offset(thread_state::PREVIOUS_TIME).load_plain(),
            view: block.offset(thread_state::VIEW_SELECTOR).load_plain(),
            word: block.offset(thread_state::RNG_STATE).load_plain(),
            csr: float::mxcsr(),
        }
    }

    /// Install or put back the helper's local values.
    pub(crate) fn write(self, block: Address) {
        block.offset(thread_state::GAME_TIME).store_plain(self.now);
        block.offset(thread_state::PREVIOUS_TIME).store_plain(self.previous);
        block.offset(thread_state::VIEW_SELECTOR).store_plain(self.view);
        block.offset(thread_state::RNG_STATE).store_plain(self.word);
        float::set_mxcsr(self.csr);
    }

    /// Keep the Lua state and the controller together for the whole call, sequenced via Mode 6 SCOPE.
    pub(super) fn run(self, block: Address, object: Address, hud: bool) {
        self.run_with_depth(block, object, hud, gate::on_hud_thread());
    }

    /// Run an unclaimed UI move inline on the MoveWorker with explicit `enter_depth` balance.
    pub(super) fn run_inline(self, block: Address, object: Address, hud: bool, enter_depth: bool) {
        self.run_with_depth(block, object, hud, enter_depth);
    }

    /// Shared body for helper and inline-taken execution.
    fn run_with_depth(self, block: Address, object: Address, hud: bool, enter_depth: bool) {
        let old = Self::read(block);
        self.write(block);
        let held = window::ui_helper_scope_take();
        guard::finally(
            || {
                if enter_depth {
                    super::super::c_api::ui_depth_enter(); // this thread's own depth; move_body gives it back
                }
                if crate::perf::pipe_hud::requested() {
                    crate::perf::pipe_hud::view_blocks::begin();
                }
                super::super::calls_capture::move_body(object, true);
                if hud && gate::active() && !gate::loading() {
                    crate::presentation::ui::hud_boxes::frame();
                }
                crate::perf::pipe_sound::run(); // the step's sound update, when slot 9 kept it
                if perf_hooks::pres_mode_raw() != 0 {
                    perf_hooks::pres_record_ui_frame();
                }
            },
            || {
                if held {
                    window::ui_helper_scope_give();
                }
                old.write(block);
            },
        );
    }
}

/// Evidence from a normal return through the Rust render hook on the previous step.
#[derive(Clone, Copy)]
pub(super) struct Picture {
    /// Admission of the observed call.
    pub tick: u64,
    /// Handler in the active render slot.
    pub object: usize,
    /// The exact Rust wrapper that will join a pending call.
    pub hook: Address,
}

/// Refuse masked, loading, unmapped or substituted slots. The existing gate owns both pins.
pub(super) fn capture(object: Address, picture: Picture, same_step: bool) -> Option<Context> {
    if !image::mapped(vbi_table::global::INSTANCE.rva)
        || !image::mapped(game_render::proposed::site::VTABLE_MOVE_SITE.rva)
        || !image::mapped(ui_controller::global::VBI_HANDLER_VTABLE.rva)
    {
        return None;
    }
    let block = tls::x4_block();
    if block.is_null() || object.is_null() || picture.tick.checked_add(u64::from(!same_step))? != gate::tick()
    {
        return None;
    }
    let context = Context::read(block);
    if context.view != 1 {
        return None;
    }
    let table = image::read_global::<Address>(&vbi_table::global::INSTANCE)?;
    if table.is_null() || table.offset(vbi_table::proposed::LOADING).read::<i32>()? != 0 {
        return None;
    }
    let slot = |i: usize| table.offset(i * size_of::<Address>()).read::<Address>();
    let render = slot(vbi_table::proposed::slot::RENDER.0 as usize)?;
    let site = image::address(game_render::proposed::site::VTABLE_MOVE_SITE.rva);
    let ui = image::address(ui_controller::global::VBI_HANDLER_VTABLE.rva);
    if slot(vbi_table::proposed::SLOT_UI as usize)? != object
        || object.read::<Address>()? != ui
        || render.is_null()
        || render.value() != picture.object
        || render.read::<Address>()?.offset(size_of::<Address>()) != site
        || site.read::<Address>()? != picture.hook
    {
        return None;
    }
    Some(context)
}

/// The UI controller registers its render handler in the second of the four banks.
const UI_BANK: usize = 1;
/// The game client registers the camera walk in the fourth bank.
const CAMERA_BANK: usize = 3;
/// Both render handlers use the third virtual entry.
const RENDER_SLOT: usize = 2;

/// A pair of handler slots and the only values this call may exchange.
#[derive(Clone, Copy)]
struct Banks {
    /// Normally holds the UI handler.
    first: Address,
    /// Normally holds the camera handler.
    last: Address,
    /// Validated UI identity.
    ui: u64,
    /// Validated camera identity.
    camera: u64,
}

impl Banks {
    /// The same UI object as this Move and the render entry already pinned by the render wrapper.
    fn read(ui: Address) -> Option<Self> {
        if !image::mapped(vbi_table::global::INSTANCE.rva)
            || !image::mapped(game_client::proposed::global::RENDER_BANK_ENTRY.rva)
            || !image::mapped(ui_controller::global::VBI_HANDLER_VTABLE.rva)
            || !image::mapped(game_client::proposed::function::RENDER.rva)
        {
            return None;
        }
        let table = image::read_global::<Address>(&vbi_table::global::INSTANCE)?;
        if table.is_null() || table.offset(vbi_table::proposed::LOADING).read::<i32>()? != 0 {
            return None;
        }
        let base = table.offset(vbi_table::RENDER_BANKS);
        let first = base.offset(UI_BANK * size_of::<Address>());
        let last = base.offset(CAMERA_BANK * size_of::<Address>());
        let camera = last.read::<Address>()?;
        let entry = image::address(game_client::proposed::global::RENDER_BANK_ENTRY.rva);
        if first.read::<Address>()? != ui
            || ui.read::<Address>()? != image::address(ui_controller::global::VBI_HANDLER_VTABLE.rva)
            || camera.is_null()
            || camera == ui
            || camera.read::<Address>()?.offset(RENDER_SLOT * size_of::<Address>()) != entry
            || entry.read::<Address>()? != image::address(game_client::proposed::function::RENDER.rva)
        {
            return None;
        }
        Some(Self { first, last, ui: ui.value() as u64, camera: camera.value() as u64 })
    }

    /// Acquire both slots or unwind the first exchange. An unexpected value stays untouched.
    fn enter(self) -> Result<bool, ()> {
        if self.first.compare_exchange_u64(self.ui, self.camera) != self.ui {
            return Ok(false);
        }
        if self.last.compare_exchange_u64(self.camera, self.ui) == self.camera {
            return Ok(true);
        }
        let restored = self.first.compare_exchange_u64(self.camera, self.ui);
        if restored == self.camera { Ok(false) } else { Err(()) }
    }

    /// Attempt both restorations even if the first detected an intervening write.
    fn leave(self) -> bool {
        let last = self.last.compare_exchange_u64(self.ui, self.camera);
        let first = self.first.compare_exchange_u64(self.camera, self.ui);
        last == self.ui && first == self.camera
    }
}

/// Do not continue experimenting after a concurrent replacement of a borrowed handler.
fn changed(applied: bool) {
    super::timing::ordered(applied, false);
    super::super::passes_run::async_fail(x4::CText::of(c"ui_render_bank"));
}

/// Let camera preparation overlap the UI before its own Render takes the controller lock.
/// Both original callbacks still run once, inside the ordinary presentation and RNG scopes.
pub(super) fn camera_first(ui: Address, render: impl FnOnce()) {
    let Some(banks) = Banks::read(ui) else {
        super::timing::ordered(false, true);
        return render();
    };
    match banks.enter() {
        Ok(true) => guard::finally(render, || {
            if banks.leave() {
                super::timing::ordered(true, true);
            } else {
                changed(true);
            }
        }),
        Ok(false) => {
            super::timing::ordered(false, true);
            render();
        }
        Err(()) => changed(false),
    }
}

/// Real exchanges on local words. Cover success, partial rollback and a foreign replacement.
pub(super) fn selftest() -> bool {
    use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
    let ui = AtomicU64::new(1);
    let camera = AtomicU64::new(2);
    let banks = Banks {
        first: Address::new(ui.as_ptr() as usize),
        last: Address::new(camera.as_ptr() as usize),
        ui: 1,
        camera: 2,
    };
    let state = || (ui.load(Relaxed), camera.load(Relaxed));
    if banks.enter() != Ok(true) || state() != (2, 1) || !banks.leave() || state() != (1, 2) {
        return false;
    }
    camera.store(3, Relaxed);
    if banks.enter() != Ok(false) || state() != (1, 3) {
        return false;
    }
    camera.store(2, Relaxed);
    if banks.enter() != Ok(true) {
        return false;
    }
    camera.store(3, Relaxed);
    !banks.leave() && state() == (1, 3)
}
