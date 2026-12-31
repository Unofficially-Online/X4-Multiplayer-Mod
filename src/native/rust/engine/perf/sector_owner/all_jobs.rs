//! All of X4's jobs in every `PERF_REST` row, to be compared between the PCs. A job keeps its own random word and its lists
//! of ships; X4 makes, places and claims ships by them, on every PC. Where one PC's word is turned once more, or a ship
//! stands on another list, nothing shows until a ship flies elsewhere, some hundred steps later. Here it shows in the
//! next row, with the job: each job counts in one row and one column of a square, and the square's row and column that
//! part name it by its place among all jobs, which stand in the order of X4's hash of their names. The words of the small
//! traffic's jobs (`masstraffic_..`) parted in every game of two sectors, as each PC has that beside its own player (MEASURED,
//! hl99-near, near15-shot), until its models came from another word (`pictures`).
//! While the log asks for the scripts' looks, `sown_aj_mains` is made of the sector each ship that is out counts for
//! (`job_places`), and `sown_aj_mains_none` counts the ships that have none noted: both the same on every PC.
use x4::data::{job, job_db, job_db_node, job_state};
use x4::{Address, Row, gate, image};

use super::job_ships::list;
use super::{asks, built, job_places};
use crate::perf::orphans;

/// Rows and columns of the square.
const SIDE: usize = 64;
/// More than this is no tree of jobs: the walk ends.
const MOST: u64 = (SIDE * SIDE) as u64;

/// The jobs of one PC.
pub(super) struct Jobs {
    /// How many, with their ships that are out and those that wait.
    pub(super) counts: [u64; 3],
    /// All of them as one number,
    pub(super) sum: u64,
    /// and those of each row of the square and of each column.
    pub(super) parts: [[u64; SIDE]; 2],
}

/// The states of the jobs in the tree at `db`, in its order; null: that job has none.
fn states(db: Address) -> impl Iterator<Item = Address> {
    let header = db.offset(job_db::TREE_HEADER);
    let mut node = db.offset(job_db::TREE_LEFTMOST).load_plain::<Address>();
    (0..db.offset(job_db::COUNT).load_plain::<u64>().min(MOST)).map_while(move |_| {
        if node.is_null() || node.value() == header.value() {
            return None;
        }
        let state = node.offset(job_db_node::proposed::JOB + job::proposed::STATE).load_plain::<Address>();
        node = Address::new(orphans::next(node.value()));
        Some(state)
    })
}

/// The jobs in the tree at `db`, read once.
pub(super) fn jobs(db: Address) -> Jobs {
    let mut own = Jobs { counts: [0; 3], sum: 0, parts: [[0; SIDE]; 2] };
    for (i, state) in (0..).zip(states(db)) {
        let [word, out, wait] = if state.is_null() {
            [0; 3]
        } else {
            let ships = |at: usize| list(state.offset(at)).1 as u64;
            let [out, wait] =
                [job_state::proposed::ACTIVE_SHIPS, job_state::proposed::WAITING_SHIPS].map(ships);
            [state.load_plain::<u64>(), out, wait]
        };
        let Jobs { counts, sum, parts: [rows, columns] } = &mut own;
        for (all, one) in counts.iter_mut().zip([1, out, wait]) {
            *all += one;
        }
        let of_job = built::more(i, word, out, wait);
        for all in [sum, &mut rows[i as usize / SIDE], &mut columns[i as usize % SIDE]] {
            *all = built::more(*all, of_job, 0, 0);
        }
    }
    own
}

/// Of the ships of the jobs in the tree at `db` that are out: one number made of what is `noted` with each, the ship and a
/// sector, in no order; and how many have no sector noted.
pub(super) fn mains(db: Address, noted: impl Fn(u64) -> Option<[u64; 2]>) -> [u64; 2] {
    let mut own = [0u64; 2];
    for state in states(db).filter(|state| !state.is_null()) {
        let (first, count) = list(state.offset(job_state::proposed::ACTIVE_SHIPS));
        let ships = (0..count).map(|i| first.offset(i * size_of::<u64>()).load_plain::<u64>());
        for [ship, sector] in ships.filter_map(&noted) {
            own[0] = own[0].wrapping_add(built::more(0, ship, sector, 0));
            own[1] += u64::from(sector == 0);
        }
    }
    own
}

/// The part of the `PERF_NEWER` row, only while the log asks for the scripts' looks.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    if cfg!(test) || !asks::wanted() || !gate::active() || gate::loading() {
        return;
    }
    let db = image::load_global(&job_db::global::INSTANCE);
    if db.is_null() {
        return;
    }
    let [sum, none] = mains(db, job_places::sector_noted);
    row.hex64("sown_aj_mains", sum);
    row.u64("sown_aj_mains_none", none);
}

/// The part of the `PERF_REST` row (frame thread, between steps): the same on every PC. `sown_aj_rows` and
/// `sown_aj_columns` have three digits for each of the 64, and nothing between them.
pub(super) fn fields(row: &mut Row<'_>) {
    if cfg!(test) || !gate::active() || gate::loading() {
        return; // the row's unit tests have no jobs
    }
    let db = image::load_global(&job_db::global::INSTANCE);
    if db.is_null() {
        return;
    }
    let own = jobs(db);
    for (name, count) in ["sown_aj_jobs", "sown_aj_out", "sown_aj_wait"].into_iter().zip(own.counts) {
        row.u64(name, count);
    }
    row.hex64("sown_aj_sum", own.sum);
    for (name, parts) in ["sown_aj_rows", "sown_aj_columns"].into_iter().zip(&own.parts) {
        row.key(name);
        for part in parts {
            row.append_hex_digits((part & 0xfff) as u32, 3);
        }
    }
}
