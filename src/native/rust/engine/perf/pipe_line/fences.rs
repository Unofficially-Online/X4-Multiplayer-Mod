//! The last points a part may still run at: X4 frees destroyed components in one function (0x98ada0) with two callers,
//! the step (UniverseFrameUpdate, before physics, the pose publish and a save) and the world's teardown (a load, a new
//! game, leaving). Both calls wait for the line first, so no part ever reads a freed component and none meets a save.
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, image};

use super::line::{self, Why};

/// X4's function that frees them; it answers a count.
type Drain = extern "C" fn() -> usize;

/// One call of it, ours while the line runs.
struct Fence {
    /// The call.
    fact: Fact,
    /// Our patch of it.
    site: Site,
    /// The jump to our function; kept across sessions.
    stub: Cell<Option<Stub<4096>>>,
}

impl Fence {
    /// The call at `rva`.
    const fn new(rva: u32) -> Self {
        Self {
            fact: Fact::new(rva, &[], None, DRAIN, SiteKind::Call, 0),
            site: Site::new(),
            stub: Cell::new(None),
        }
    }

    /// The call goes to `hook` from now on; false: it was not X4's.
    fn install(&'static self, hook: Drain) -> bool {
        if !image::mapped(self.fact.rva) || !image::mapped(DRAIN) {
            return false;
        }
        self.site.aim_call(&self.fact, c"pipe_line", None);
        let near = || Stub::near(&self.fact, Code::of(hook), |code| self.site.reaches(code));
        let Some(stub) = self.stub.get().or_else(near) else { return false };
        self.stub.set(Some(stub));
        self.site.aim_call(&self.fact, c"pipe_line", Some(stub.code()));
        self.site.reaches(stub.code()) && self.site.install()
    }

    /// X4's call back.
    fn restore(&self) -> bool {
        !self.site.installed() || self.site.restore()
    }
}

/// The function.
const DRAIN: u32 = 0x98_ada0;
/// The step's call.
static STEP: Fence = Fence::new(0x9f_e422);
/// The teardown's.
static TEARDOWN: Fence = Fence::new(0x9e_cf02);

/// X4's function.
fn drain() -> usize {
    image::address(DRAIN).as_c_fn::<Drain>().map_or(0, |run| run())
}

/// The step frees its dead components.
extern "C" fn step() -> usize {
    line::join(Why::Drain);
    drain()
}

/// The world goes away.
extern "C" fn teardown() -> usize {
    line::join(Why::Teardown);
    drain()
}

/// Both calls are ours, or none.
pub(super) fn install() -> bool {
    STEP.install(step) && TEARDOWN.install(teardown) || {
        let _ = restore();
        false
    }
}

/// X4's calls back; false when one is not ours any more.
pub(super) fn restore() -> bool {
    STEP.restore() & TEARDOWN.restore()
}
