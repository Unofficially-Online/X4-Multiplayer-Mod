//! A save the session needs ends the running calls (gate.md_media_frame(1) and up): X4 saves nothing while a
//! cutscene is listed, and a story's calls can follow each other for minutes. A call goes as at its timeout: its
//! notification is removed. X4 speaks its lines on and opens a new picture with the next one, so it is asked again
//! before every try. A call that asks its player something stays, up to the last way: X4's script takes the end of the
//! picture for no answer (aiscripts/player.interaction.xml), and its own timeout is short.
use x4::Address;
use x4::data::{cutscene, notification};

use super::c_api;
use super::pictures_find::{find_listed, live, manager, notes, valid};
use super::state::STATE;

/// Ends every call whose picture has started, one that asks something only with `asking`; how many.
pub fn end(asking: bool) -> i32 {
    match (live(), manager(), notes()) {
        (true, Some(manager), Some(notes)) if !manager.is_null() => end_started(manager, notes, asking),
        _ => 0,
    }
}

/// The player can answer this call. The question comes with the script's action, so it is there on every client.
fn asks(note: Address) -> bool {
    note.offset(notification::INTERACTION).read::<Address>().is_some_and(|question| !question.is_null())
}

/// A picture that has not started yet stays: X4's older dialogue code speaks its first line at that event, and without
/// it that story would stand for ten minutes (md/lib_dialog.xml, Cutscene_Started and CutsceneTimeout).
fn end_started(manager: Address, notes: Address, asking: bool) -> i32 {
    let mut ended = 0;
    for picture in &STATE.pictures {
        let Some(e) = valid(picture) else {
            continue;
        };
        if !asking && asks(e.note.get()) {
            continue;
        }
        let running = find_listed(manager, Address::NULL, e.cutscene.get());
        if running.is_null()
            || running.offset(cutscene::STARTED).read::<u8>().is_none_or(|started| started == 0)
        {
            continue;
        }
        let id = e.id.get();
        e.clear();
        c_api::remove(notes, id);
        ended += 1;
    }
    ended
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::ffi::{c_int, c_void};
    use core::sync::atomic::{AtomicI32, AtomicUsize, Ordering::SeqCst};

    use x4::data::{cutscene_manager, std_list};

    use super::*;

    /// The ID X4 was asked to remove last.
    static REMOVED: AtomicI32 = AtomicI32::new(0);

    /// The test's notifications, IDs 0x41 on.
    static NOTES: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

    /// X4's lookup.
    extern "C" fn find(id: c_int) -> *mut c_void {
        NOTES[id as usize - 0x41].load(SeqCst) as *mut c_void
    }

    /// X4's removal.
    extern "C" fn remove(_notes: *mut c_void, id: *mut c_int) {
        let _ = REMOVED.fetch_add(Address::new(id as usize).read::<i32>().unwrap_or(-1), SeqCst);
    }

    /// Three calls are listed. The first has not started: its story would never go on. The second goes. The third asks
    /// its player something: it goes only when the save would be given up otherwise.
    #[test]
    fn a_started_call_ends_and_one_that_asks_only_at_last() {
        let mut calls = [[0u64; 0x20]; 3];
        let mut scenes = [[0u64; 0xa8]; 3];
        let mut nodes = [[0u64; 3]; 4]; // the list's sentinel and three nodes: next, previous, the cutscene
        let mut manager = [0u64; 0x20];
        let at = |words: &[u64]| words.as_ptr() as u64;
        for (i, scene) in scenes.iter_mut().enumerate() {
            scene[cutscene::ID / 8] = 0x700 + i as u64;
        }
        scenes[1][cutscene::STARTED / 8] = 1;
        scenes[2][cutscene::STARTED / 8] = 1;
        calls[2][notification::INTERACTION / 8] = at(&scenes[2]); // any address
        for i in 0..4 {
            nodes[i][0] = at(&nodes[(i + 1) % 4]);
        }
        for (i, scene) in scenes.iter().enumerate() {
            nodes[i + 1][std_list::proposed::NODE_VALUE / 8] = at(scene);
        }
        manager[cutscene_manager::CUTSCENES / 8] = at(&nodes[0]);
        let mut functions = STATE.functions.get();
        functions.find = Some(find);
        functions.remove = Some(remove);
        STATE.functions.set(functions);
        for (i, e) in STATE.pictures.iter().take(3).enumerate() {
            NOTES[i].store(at(&calls[i]) as usize, SeqCst);
            e.id.set(0x41 + i as i32);
            e.note.set(Address::new(at(&calls[i]) as usize));
            e.cutscene.set(0x700 + i as i32);
            e.used.set(1);
        }
        let manager = Address::new(at(&manager) as usize);
        let notes = Address::new(0x1000);
        let used = || [0, 1, 2].map(|i| STATE.pictures[i].used.get());
        assert_eq!((end_started(manager, notes, false), REMOVED.load(SeqCst)), (1, 0x42));
        assert_eq!(used(), [1, 0, 1]);
        assert_eq!(end_started(manager, notes, false), 0);
        assert_eq!((end_started(manager, notes, true), REMOVED.load(SeqCst)), (1, 0x42 + 0x43));
        assert_eq!(used(), [1, 0, 0]);
        STATE.pictures[0].clear();
    }
}
