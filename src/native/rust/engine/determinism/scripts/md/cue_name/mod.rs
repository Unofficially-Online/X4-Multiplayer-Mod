//! Cue name: the static path "<script>.<root>.<...>.<cue>" of an MD cue, read from the cue's own fields through the
//! caller's reader. One implementation for the hot join's static cue key, the script RNG's cue identity and the NPC
//! traces: the FNV-1a 64 key of the raw text and the percent-encoded text. Neither holds an address. A level that is
//! not as expected is refused and counted (cue_refused=, cue_refusal=), never guessed. Always on.
//! C: determinism/scripts/md/cue_name.h; card RESHAPE/inventory/port/cards/determinism-scripts-md-cue_name.md.
//! History: docs/native/history/cue_name.md
mod c_api;
mod names_read;
mod paths_walk;
mod refusals_write;
mod state;
mod strings_read;
pub(super) mod types;

/// The static cue `s`'s path key, None when a level is refused (counted): for a module that names cues in Rust.
pub fn path_key(read: types::ReadFn, vtable: usize, s: usize) -> Option<u64> {
    let mut path = types::Path::default();
    paths_walk::path_with(read, vtable, s, None, &mut path).then_some(path.key)
}

/// The static cue `s`'s path in words into `out`: its length, None when a level is refused or it does not fit.
pub fn path_text(read: types::ReadFn, vtable: usize, s: usize, out: &mut [u8]) -> Option<usize> {
    let mut path = types::Path::default();
    paths_walk::path_with(read, vtable, s, Some(out), &mut path).then_some(path.length)
}
