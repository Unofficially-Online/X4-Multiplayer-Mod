//! The FACTION_PRESENT row, written as C's status calls wrote it, and the COMPANY_VISION row.
use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::COMPANIES;
use super::vision_apply::{CREDITED, OWN_KNOWN, SEEN, SOURCES};

/// The FACTION_PRESENT row: "armed= .. target=" as before, then "left= moves= restored= kept= tick_moved=
/// why=" (fpres_status).
pub fn status(row: &mut Row) {
    row.int("armed", STATE.armed.raw());
    row.int("open", c_api::open());
    row.uint("slot", STATE.slot_last.get());
    row.i64("swaps", STATE.swaps.load(Ordering::SeqCst));
    row.i64("refused", STATE.refused.load(Ordering::SeqCst));
    row.i64("changed", STATE.changed.load(Ordering::SeqCst));
    row.i64("broken", STATE.broken.load(Ordering::SeqCst));
    row.i64("known", STATE.known_shared.load(Ordering::SeqCst));
    row.i64("info", STATE.info_own.load(Ordering::SeqCst));
    row.i64("sim", STATE.sim_scopes.load(Ordering::SeqCst));
    row.i64("cast", STATE.cast_player.load(Ordering::SeqCst));
    row.i64("discovered", STATE.discovered.load(Ordering::SeqCst));
    row.int("ui_owner", STATE.ui_owner_installed.raw());
    row.i64("owner", STATE.ui_owner_answers.load(Ordering::SeqCst));
    row.int("ui_hostile", STATE.hostile_installed.raw());
    row.i64("hostile", STATE.hostile_answers.load(Ordering::SeqCst));
    row.i64("hostile_scoped", STATE.hostile_scoped.load(Ordering::SeqCst));
    row.int("ui_target", STATE.target_installed.raw());
    row.i64("target", STATE.target_answers.load(Ordering::SeqCst));
    row.i64("left", STATE.left.load(Ordering::SeqCst));
    row.i64("moves", STATE.moves.load(Ordering::SeqCst));
    row.i64("restored", STATE.restored.load(Ordering::SeqCst));
    row.i64("kept", STATE.kept.load(Ordering::SeqCst));
    row.i64("tick_moved", STATE.tick_moved.load(Ordering::SeqCst));
    row.ctext("why", STATE.why.get());
}

/// One per-company list: "name=c1,c2,..,c8".
pub(super) fn companies(row: &mut Row, name: &'static str, table: &[x4::AtomicI64; COMPANIES]) {
    row.i64(name, table[0].load(Ordering::SeqCst));
    for counter in &table[1..] {
        row.append_text(",");
        row.append_i64(counter.load(Ordering::SeqCst));
    }
}

/// The COMPANY_VISION row, "on= installed= .. why=": sources, seen, credited and own_known per company 1..8, each view_
/// field this PC's own, view_pictures a PICTURES_ value.
pub fn vision_status(row: &mut Row) {
    row.int("on", STATE.vision_on.raw());
    row.int("installed", STATE.vision_installed.raw());
    companies(row, "sources", &SOURCES);
    companies(row, "seen", &SEEN);
    companies(row, "credited", &CREDITED);
    row.i64("credited_nobody", STATE.credited_nobody.load(Ordering::SeqCst));
    row.i64("view_company", STATE.view_company.load(Ordering::SeqCst));
    row.i64("view_shared", STATE.view_shared.load(Ordering::SeqCst));
    row.i64("view_other", STATE.view_other.load(Ordering::SeqCst));
    row.uint("view_pictures", STATE.pictures.get());
    row.i64("view_unnamed", STATE.view_unnamed.load(Ordering::SeqCst));
    row.i64("full", STATE.vision_full.load(Ordering::SeqCst));
    row.i64("known_full", STATE.known_full.load(Ordering::SeqCst));
    row.int("own", STATE.own_known.raw());
    companies(row, "own_known", &OWN_KNOWN);
    crate::perf::sector_owner::price_memory::fields(row);
    row.ctext("why", STATE.vision_why.get());
}
