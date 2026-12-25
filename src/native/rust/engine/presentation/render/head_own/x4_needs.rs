//! Player Move sites absent from the generated data. The C pin checks validate their instructions.

/// First instruction of the reset decision overwritten by the local-player check.
pub const fn camera_reset_site() -> u32 {
    0x713085
}

/// U::Player's teleport handler: the cockpit view reset's `mov dl,1; call` for the player it moves (r13).
pub const fn teleport_reset_site() -> u32 {
    0x70544a
}

/// The stand-up the handler calls next: its reset's `mov dl,1; call` in an external view, its player in r13.
pub const fn stand_reset_site() -> u32 {
    0x716f1f
}

/// U::Player slot 114 (a parent change; its player in rbp): the camera's load before the player's own block.
pub const fn ext_load_site() -> u32 {
    0x703faa
}

/// U::Player slot 114: the camera's load before the watched object's reset.
pub const fn watch_load_site() -> u32 {
    0x704303
}

/// The live stream's UI call (0x9fb870): the UI controller's load, its streamer in rdx.
pub const fn stream_load_site() -> u32 {
    0x9fb8f3
}

/// The cinematic camera key's UI call (0x9fb6e0), the live stream's twin: the same load, its player in rdx.
pub const fn activate_load_site() -> u32 {
    0x9fb737
}

/// First instruction of the speed-blur block.
pub const fn speed_blur_site() -> u32 {
    0x71148a
}

/// Render speed-blur value, the common target of the three checked stores.
pub const fn speed_blur_global() -> u32 {
    0x6adfb74
}
