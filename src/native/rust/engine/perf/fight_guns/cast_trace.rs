//! WHAT A GUN'S RAY WENT THROUGH, with the guns' log alone (`X4MP_FIGHT_GUNS_LOG=1`; it reads only). Once a second X4 casts a ray along a
//! gun's line of fire, or at the point of the target it aims at, through the physics of the PC itself, and the gun shoots by what
//! that met (READING, 0x816d20).
//! MEASURED why (row 551, yardbox-0595w16-off, 7,967): one gun looked in the same step on both PCs, with its own place, its joints, its
//! target's place, size and first two bodies alike in `aim step=`, and the ray met the destroyer it aimed at on one PC and nothing on
//! the other. So here are the numbers of the cast itself, and what the scene it went through has of the target.
//!
//! One line a cast in the client's note file, in the step it was made, each number by itself, so that two PCs' lines name the first one
//! that is unlike:
//! `cast step=N <gun>:<target>:<met>:<near>:<from>:<way>:<anchor>,<zone>:<body>:<body>:<body>`
//! - gun, target and what was met by their keys, 0: none; `near`: how far along the ray, below 0 nothing was met;
//! - `from`, `way`: where the ray begins and how far it goes, three floats each, in the zone of the gun;
//! - `anchor`: the key of the zone the scene's places are counted from, `zone`: where the gun's zone is from there, 16 bits;
//! - for each of the three bodies a big thing can have, `-` for none: `s` it is in the scene of the cast, `o` in another one; its layers
//!   (four bytes from 0x74 on: layer, kind, layer of the search tree); its way to move and its flags (two bytes; the flag 4: it is in
//!   the search tree); its group, two numbers; its place, three floats; its turning, four; the bounds the physics has for it, six; the
//!   kinds of its parts and their places, 16 bits each; whom it lets touch it, a bit for each group.
//! A gun that has `ray step=` and no such line: its zone has no scene on that PC, and no ray was cast.
//! The numbers of bodies and groups are each PC's own where X4 hands them out as things are made.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::{collision_group_filter, jolt_body, physics_body_record, physics_scene};
use x4::{Address, Cell, Row};

use super::{aim_trace, batch, guns};
use crate::session::join::join_body::find_body;

/// Casts of one step that are kept.
const CASTS: usize = 64;
/// Bodies of a thing.
const BODIES: usize = 3;
/// Words of a body: whether it is there and where, its layers, its flags, its group, its place, its turning, its bounds, its parts,
/// whom it lets touch it.
const WORDS: usize = 20;
/// In X4's result: how near, and the thing.
const NEARNESS: usize = 0x20;
/// See `NEARNESS`.
const THING: usize = 0x28;
/// It is there, in the scene of the cast;
const SAME: u32 = 1;
/// in another one.
const OTHER: u32 = 2;

/// A cast.
#[derive(Clone, Copy)]
struct Cast {
    /// Keys: the gun, the target, what was met, the scene's anchor.
    keys: [u64; 4],
    /// How near.
    near: u32,
    /// From where and how far.
    line: [u32; 6],
    /// The gun's zone from the anchor.
    zone: u32,
    /// The target's bodies.
    bodies: [[u32; WORDS]; BODIES],
}

impl Cast {
    /// None.
    const NONE: Self = Self { keys: [0; 4], near: 0, line: [0; 6], zone: 0, bodies: [[0; WORDS]; BODIES] };
}

/// The step's casts,
static KEPT: [Cell<Cast>; CASTS] = [const { Cell::new(Cast::NONE) }; CASTS];
/// how many there were.
static MANY: AtomicUsize = AtomicUsize::new(0);

/// A thing's key; 0: no thing.
fn key_of(thing: Address) -> u64 {
    if thing.is_null() { 0 } else { batch::portable(thing) }
}

/// The body `which` of the live `thing`, seen from a cast in `scene`.
fn body(thing: Address, which: usize, scene: Address) -> [u32; WORDS] {
    let mut words = [0; WORDS];
    let Some(own) = find_body(thing, which as u32) else { return words };
    let its = own.record.offset(physics_body_record::proposed::SCENE).load_plain::<Address>();
    words[0] = if its == scene { SAME } else { OTHER };
    words[1] = own.body.offset(jolt_body::proposed::OBJECT_LAYER).load_plain::<u32>();
    words[2] = u32::from(own.body.offset(jolt_body::proposed::MOTION_TYPE).load_plain::<u16>());
    let filter = own.body.offset(jolt_body::proposed::COLLISION_GROUP).load_plain::<Address>();
    if !filter.is_null() {
        words[19] = filter.offset(collision_group_filter::proposed::MAY_MEET).load_plain::<u32>();
    }
    let group = own.body.offset(jolt_body::proposed::COLLISION_GROUP + 8).load_plain::<[u32; 2]>();
    words[3..5].copy_from_slice(&group);
    let all = own.body.load_plain::<[u32; 16]>(); // place, turning, the bounds' two corners, four floats each
    words[5..8].copy_from_slice(&all[..3]);
    words[8..12].copy_from_slice(&all[4..8]);
    words[12..15].copy_from_slice(&all[8..11]);
    words[15..18].copy_from_slice(&all[12..15]);
    words[18] = aim_trace::parts_of(thing, which);
    words
}

/// X4 cast a ray for the gun this thread has (any thread): in `scene`, from `from` along `way` in `zone`, at `target`; what came of it
/// is at `result`.
pub(crate) fn note([scene, zone, from, way]: [Address; 4], target: Address, result: Address) {
    if !aim_trace::on() {
        return;
    }
    let Some(gun) = guns::at_work() else { return };
    let Some(free) = KEPT.get(MANY.fetch_add(1, Relaxed)) else { return };
    let near = result.offset(NEARNESS).load_plain::<f32>();
    let met = if near < 0.0 { Address::NULL } else { result.offset(THING).load_plain::<Address>() };
    let anchor = scene.offset(physics_scene::proposed::ANCHOR).load_plain::<Address>();
    let mut line = [0; 6];
    line[..3].copy_from_slice(&from.load_plain::<[u32; 3]>());
    line[3..].copy_from_slice(&way.load_plain::<[u32; 3]>());
    let bodies = core::array::from_fn(|which| {
        if target.is_null() || !aim_trace::has_bodies(target) {
            [0; WORDS]
        } else {
            body(target, which, scene)
        }
    });
    free.set(Cast {
        keys: [gun, key_of(target), key_of(met), key_of(anchor)],
        near: near.to_bits(),
        line,
        zone: (aim_trace::lives(zone, anchor) >> 48) as u32,
        bodies,
    });
}

/// Main thread, the guns' two parts over: the step's casts into `row`, and they are forgotten.
pub(super) fn give(tick: u64, row: &mut Row<'_>) {
    let many = MANY.swap(0, Relaxed);
    for own in KEPT.iter().take(many).map(Cell::get) {
        tell(&own, tick, row);
    }
    if many > CASTS {
        row.append_text("casts over step=").append_u64(tick).append_text(" ").append_u64(many as u64);
        row.append_text("\n");
    }
}

/// The line of one.
fn tell(own: &Cast, tick: u64, row: &mut Row<'_>) {
    let [gun, target, met, anchor] = own.keys;
    row.append_text("cast step=").append_u64(tick).append_text(" ").append_hex_u64(gun);
    for key in [target, met] {
        row.append_text(":").append_hex_u64(key);
    }
    row.append_text(":").append_hex_digits(own.near, 8);
    for three in own.line.chunks_exact(3) {
        row.append_text(":");
        three.iter().for_each(|&word| _ = row.append_hex_digits(word, 8));
    }
    row.append_text(":").append_hex_u64(anchor).append_text(",").append_hex_digits(own.zone, 4);
    for words in &own.bodies {
        row.append_text(":");
        match words[0] {
            0 => _ = row.append_text("-"),
            SAME => _ = row.append_text("s"),
            _ => _ = row.append_text("o"),
        }
        if words[0] != 0 {
            words[1..].iter().for_each(|&word| _ = row.append_hex_digits(word, 8));
        }
    }
    row.append_text("\n");
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// A line names each number by itself, and a body that is not there is a dash.
    #[test]
    fn a_line() {
        let mut own = Cast::NONE;
        own.keys = [0xa, 0xb, 0, 0xc];
        own.near = (-1.0_f32).to_bits();
        own.line = [1, 2, 3, 4, 5, 6];
        own.zone = 0x1234;
        own.bodies[1] = [7; WORDS];
        own.bodies[1][0] = SAME;
        let mut held = [0_u8; 1024];
        let mut row = Row::begin(&mut held);
        tell(&own, 9, &mut row);
        let length = row.end() as usize;
        let line = String::from_utf8(held[..length].to_vec()).unwrap();
        let sevens = "00000007".repeat(WORDS - 1);
        let (from, way) = ("000000010000000200000003", "000000040000000500000006");
        assert_eq!(line, std::format!("cast step=9 a:b:0:bf800000:{from}:{way}:c,1234:-:s{sevens}:-\n"));
    }
}
