//! X4's compresssaves byte (C: periodic_save/c_kept_flag.h, psave_compress_flag): GameClass::Save reads
//! it with one rip-relative movzx, so that instruction's displacement locates it; a raw save clears it
//! around X4's save. A test may hand its own byte.
use x4::data::game_class::proposed::site::SAVE_COMPRESS_FLAG_READ_SITE;
use x4::{Address, image};

use super::state::STATE;

/// The read's form in GameClass::Save: movzx r14d, byte [rip+d32] (the 32-bit displacement follows).
const READ_FORM: [u8; 4] = [0x44, 0x0f, 0xb6, 0x35];
/// GOG's build reads it into esi: the same instruction without its prefix.
const READ_FORM_ESI: [u8; 3] = [0x0f, 0xb6, 0x35];
/// Bytes of the displacement, which counts from the instruction's end.
const DISPLACEMENT: usize = 4;

/// The byte's address: a test's own first; NULL without a verified image or where the read is not X4's form.
pub fn compress_flag() -> Address {
    let test = STATE.flag_test.get();
    if !test.is_null() {
        return test;
    }
    if Address::new(image::base() as usize).is_null() {
        return Address::NULL;
    }
    let rva = SAVE_COMPRESS_FLAG_READ_SITE.rva;
    let form = if image::bytes_are(rva, &READ_FORM) {
        READ_FORM.len()
    } else if image::bytes_are(rva, &READ_FORM_ESI) {
        READ_FORM_ESI.len()
    } else {
        return Address::NULL;
    };
    let at = image::address(rva).offset(form);
    let displacement = at.load_plain::<i32>();
    // C's at + 8 + d: the displacement sign-extended, the sum wrapping as C's pointer arithmetic
    at.offset(DISPLACEMENT).offset(displacement as usize)
}
