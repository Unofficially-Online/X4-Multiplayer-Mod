//! A cue reference written for the wire: the ID's 8 bytes, then its check's 4, little-endian.
use super::checks_compute::compute_check;
use super::cues_find::cue;
use super::names_find;
use super::types::REF;

/// The reference of the cue `id` into `out`: false (out untouched) when the ID names no readable cue
/// (uimis_put_cue). With dynamic sector loading its lasting name in place of the ID.
pub fn encode_reference(out: &mut [u8; REF], id: u64) -> bool {
    if names_find::on() {
        let Some(name) = names_find::name(id) else {
            return false;
        };
        out[..8].copy_from_slice(&name.key.to_le_bytes());
        out[8..].copy_from_slice(&name.alike.to_le_bytes());
        return true;
    }
    encode_own(out, id)
}

/// The cue `id` as its ID and check, for this PC alone: false when the ID names no readable cue.
pub fn encode_own(out: &mut [u8; REF], id: u64) -> bool {
    let check = compute_check(cue(id), id);
    if check == 0 {
        return false;
    }
    out[..8].copy_from_slice(&id.to_le_bytes());
    out[8..].copy_from_slice(&check.to_le_bytes());
    true
}
