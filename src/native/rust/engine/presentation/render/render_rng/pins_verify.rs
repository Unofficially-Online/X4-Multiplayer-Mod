//! The X4 bytes the split relies on, and the other mod that would change what slot 10 draws (C's render_rng_pins,
//! render_rng_foreign_patch).
use x4::data::{camera, game_client, game_render, move_worker, random, universe_id_map};
use x4::{Address, image, os, require};

use crate::perf::pipe_hud::cameras;

/// The framediet DLL, which wraps this entry (rng_split) and the camera context entries (C's
/// L"x4lan_framediet_64.dll"); its skips would change what slot 10 draws and allocates.
const FRAMEDIET_DLL: [u16; 23] = wide(b"x4lan_framediet_64.dll\0");

/// An ASCII text as a UTF-16 one (the terminating 0 included in `text`).
const fn wide<const N: usize>(text: &[u8; N]) -> [u16; N] {
    let mut out = [0u16; N];
    let mut i = 0;
    while i < N {
        out[i] = text[i] as u16;
        i += 1;
    }
    out
}

/// X4's own bytes, in C's order: GameRender's Move, GameClient's render, Camera's render, the generator's step,
/// AutoIDMap's insert count and the VBI dispatch (slots 0..16 in index order).
pub fn pins() -> bool {
    let camera_render_ok = crate::perf::camera_guard::pin_view(
        Address::new(image::base() as usize),
        &camera::proposed::pin::RENDER_START,
    )
    .unwrap_or_else(|| require::pin_ok(&camera::proposed::pin::RENDER_START));
    require::pin_ok(&game_render::proposed::pin::MOVE_121C1F0)
        && require::pin_ok(&game_client::proposed::pin::RENDER_WHOLE)
        && camera_render_ok
        && require::pin_ok(&random::proposed::pin::FLOAT_RANGE_WHOLE)
        && require::pin_ok(&universe_id_map::proposed::pin::INSERT_AT_SLOT_COUNT)
        && require::pin_ok(&move_worker::proposed::pin::RUN_VBI_DISPATCH)
}

/// The framediet DLL is loaded, or GameClient's render bank entry or Camera's render entry is not X4's own (the latter
/// also holds our UI station's walk of the player's camera while that is on, and nothing else).
pub fn foreign_patch() -> bool {
    let camera = image::load_value::<usize>(&camera::proposed::global::VTABLE_RENDER_ENTRY);
    os::module_loaded(&FRAMEDIET_DLL)
        || image::load_value::<usize>(&game_client::proposed::global::RENDER_BANK_ENTRY)
            != image::address(game_client::proposed::function::RENDER.rva).value()
        || (camera != image::address(camera::proposed::function::RENDER.rva).value()
            && !cameras::holds(camera))
}
