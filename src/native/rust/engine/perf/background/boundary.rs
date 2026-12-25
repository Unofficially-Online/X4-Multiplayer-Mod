//! The stage's join point: the last instant before X4 consumes its completion token (UniverseFrameUpdate's call of
//! WaitAndSwapBuffers). This is a CALL, so the saving stub has an entry frame and tail-jumps to the original,
//! preserving every argument. Installed at the stage's arm (path_parallel's install), restored at its stop.
use x4::hook::Code;
use x4::patch::{self, Answer, CodePage, Entry, Site, UnwindOp};
use x4::{Address, Cell, image};

use super::x4_needs::{JOIN, pinned};

/// The stage's arm, path_parallel's site check and the stage's restore own this call.
static SITE: Site = Site::new();
/// Retained across sessions, never freed out from under a return or unwind.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// Room for the register saves, the callback and the jump.
const ROOM: usize = 256;

/// Argument-free observer. The stub restores registers before entering X4.
extern "C" fn before_swap() {
    crate::perf::pipe_path::finish(); // X4MP_PIPE_PATH=2: the pathing pass's join
    super::finish();
}

/// Original target for the current build, independent of any other call redirects.
fn stub(out: &mut [u8]) -> usize {
    patch::saving_stub_into(
        out,
        &[],
        Code::of(before_swap as extern "C" fn()),
        Answer::None,
        Entry::FunctionStart,
        &[],
        image::address(JOIN.target),
    )
}

/// Called at the stage's arm (path_parallel's install), before a frame can enter the site.
pub fn install() -> bool {
    if SITE.installed() || !pinned() {
        return false;
    }
    SITE.aim_call(&JOIN, c"background_join", None);
    let mut bytes = [0; ROOM];
    let n = stub(&mut bytes);
    if n == 0 {
        return false;
    }
    let page = PAGE.get().or_else(|| {
        CodePage::near(&JOIN, |p| {
            Code::from_c(p.as_c().cast()).is_some_and(|code| SITE.reaches(code))
                && p.write(|writer| writer.copy(0, &bytes[..n]))
        })
    });
    let Some(page) = page else { return false };
    PAGE.set(Some(page));
    let Some(code) = Code::from_c(page.as_c().cast()) else { return false };
    if !page.holds(0, &bytes[..n])
        || !patch::add_unwind(
            Address::new(image::base() as usize),
            c"background_join",
            code.address(),
            n as u32,
            0,
            &UnwindOp::saving_stub(Entry::FunctionStart),
        )
    {
        return false;
    }
    SITE.aim_call(&JOIN, c"background_join", Some(code));
    SITE.reaches(code) && SITE.install()
}

/// The swap call is ours now.
pub fn installed() -> bool {
    SITE.installed()
}

/// A changed site or stub is a path_parallel ownership failure while the stage is installed.
pub fn owned() -> bool {
    let mut bytes = [0; ROOM];
    let n = stub(&mut bytes);
    SITE.owned() && n != 0 && PAGE.get().is_some_and(|page| page.holds(0, &bytes[..n]))
}

/// Never write over a foreign patch.
pub fn restore() -> bool {
    !SITE.installed() || SITE.restore()
}
