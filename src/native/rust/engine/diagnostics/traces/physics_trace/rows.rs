//! Format one trace row at a time, resolving late identities on copies of the completed records.
use x4::Row;
use x4::c::c_char;

use super::c_api as c;
use super::types::{
    BODY, BODY_RING, CHILD, CHILD_RING, CONTACT, CONTACT_RING, CREATED, NONE, STEP, STEP_RING,
};
use super::types::{BodyRow, Child, Contact, Identity, Step};

/// A component created in this tick may not have had a key at the contact callback.
fn resolve(mut id: Identity) -> Identity {
    if id.key == 0 && id.runtime != 0 {
        let key = c::lookup(id.runtime);
        if key != 0 {
            id.key = key;
            id.klass = CREATED as u8;
        }
    }
    id
}

/// Resolve a child component's runtime identity before consulting the late creation index.
fn part_id(runtime: u64) -> Identity {
    let mut klass = NONE;
    let key = if runtime == 0 { 0 } else { c::world_key(runtime, &mut klass) };
    resolve(Identity { runtime, key, klass: klass as u8, which: 0 })
}

/// Eight hex digits for each word.
fn packed(row: &mut Row, key: &str, words: &[u32]) {
    row.key(key);
    for &word in words {
        row.append_hex_digits(word, 8);
    }
}

/// A common prefix in every non-evicted row.
fn prefix(row: &mut Row, index: u64, tick: u64, step: u32) {
    row.u64("index", index).u64("tick", tick).uint("step", step);
}

/// Step digests are available immediately, even before the tick boundary.
fn step(row: &mut Row, index: u64) {
    let mut r = Step::default();
    c::step_at(index % STEP_RING, &mut r);
    prefix(row, index, r.tick, r.step);
    row.uint("scene", u32::from(r.scene))
        .hex("result", r.result)
        .uint("det", u32::from(r.det))
        .uint("bodies", r.bodies)
        .uint("keyed", r.keyed)
        .uint("created", r.created)
        .uint("local", r.local)
        .uint("missing", r.missing)
        .u64("size", r.size)
        .uint("num", r.num)
        .hex64("manager", r.manager)
        .hex64("ids", r.ids)
        .hex64("active", r.active)
        .hex64("flags", r.flags)
        .hex64("shape", r.shape)
        .hex64("mass", r.mass)
        .hex64("pre", r.pre)
        .hex64("post", r.post)
        .hex64("cids", r.cids)
        .hex64("cshape", r.cshape)
        .hex64("cmass", r.cmass)
        .hex64("cpre", r.cpre)
        .hex64("cpost", r.cpost)
        .uint("contacts", r.contacts)
        .uint("ckeyed", r.ckeyed)
        .uint("ccreated", r.ccreated)
        .uint("clocal", r.clocal)
        .uint("cforeign", r.cforeign)
        .uint("flips", r.flips)
        .uint("sensors", r.sensors)
        .hex64("cset", r.cset)
        .hex64("corder", r.corder)
        .hex64("ccset", r.ccset);
}

/// Identify the owner of a body or one of its children.
fn owner(row: &mut Row, scene: u8, id: Identity) {
    row.uint("scene", u32::from(scene))
        .hex64("key", id.key)
        .uint("klass", u32::from(id.klass))
        .uint("which", u32::from(id.which));
}

/// The body record retains the pre-step identity even if the post-step pose changed.
fn body(row: &mut Row, index: u64, last: bool) {
    let mut r = BodyRow::default();
    c::body_at(index % BODY_RING, &mut r);
    if !last && r.tick >= c::issued() {
        return;
    }
    let id = resolve(r.id);
    prefix(row, index, r.tick, r.step);
    owner(row, r.scene, id);
    row.hex_digits("body", r.body_id, 8)
        .hex_digits("active", r.active, 8)
        .uint("motion", u32::from(r.motion))
        .hex_digits("flags", u32::from(r.flags), 2)
        .hex_digits("layer", u32::from(r.layer), 4)
        .uint("children", r.children)
        .hex64("shape", r.shape)
        .hex64("mass", r.mass);
    packed(row, "pre", &r.pre);
    packed(row, "post", &r.post);
}

/// Child order and the raw part identity are separate from the portable part key.
fn child(row: &mut Row, index: u64, last: bool) {
    let mut r = Child::default();
    c::child_at(index % CHILD_RING, &mut r);
    if !last && r.tick >= c::issued() {
        return;
    }
    let id = resolve(r.id);
    let part = part_id(r.part);
    prefix(row, index, r.tick, r.step);
    owner(row, r.scene, id);
    row.key("child").append_uint(r.index).append_text("/").append_uint(r.count);
    row.hex_digits("class", r.klass, 8)
        .key("type")
        .append_hex_digits(u32::from(r.kind), 2)
        .append_text("/")
        .append_hex_digits(u32::from(r.subtype), 2)
        .uint("readable", u32::from(r.readable))
        .key("part")
        .append_uint(u32::from(part.klass))
        .append_text(":")
        .append_hex64(part.key)
        .hex_u64("part_runtime", r.part);
    packed(row, "pose", &r.pose);
    row.hex_digits("user", r.user, 8);
}

/// Write one side of a contact in its original callback order.
fn side(row: &mut Row, name: &str, r: &Contact, i: usize) {
    let id = r.id[i];
    row.key(name)
        .append_uint(u32::from(id.klass))
        .append_text(":")
        .append_hex64(id.key)
        .append_text("/")
        .append_uint(u32::from(id.which))
        .append_text("/")
        .append_hex_digits(r.body_id[i], 8)
        .append_text("/")
        .append_uint(u32::from(r.motion[i]));
}

/// Base and normal contain all three words. Settings use the shorter packed format.
fn contact(row: &mut Row, index: u64, last: bool) {
    let mut r = Contact::default();
    c::contact_at(index % CONTACT_RING, &mut r);
    if !last && r.tick >= c::issued() {
        return;
    }
    r.id = r.id.map(resolve);
    prefix(row, index, r.tick, r.step);
    row.uint("ord", r.ord).uint("added", u32::from(r.added));
    side(row, "a", &r, 0);
    side(row, "b", &r, 1);
    row.key("sub")
        .append_hex_digits(r.sub[0], 8)
        .append_text("/")
        .append_hex_digits(r.sub[1], 8)
        .uint("flip", u32::from(r.flip));
    for (name, words) in [("base", r.base), ("normal", r.normal)] {
        row.key(name);
        for word in words {
            row.append_hex_digits(word, 8);
        }
    }
    row.hex_digits("depth", r.depth, 8).uint("count", r.count).hex64("points", r.points);
    packed(row, "settings", &r.settings);
    row.uint("sensor", u32::from(r.sensor));
}

/// Take the interlocked count before beginning the row, including for unrecognized kinds.
pub fn read(kind: u32, index: u64, last: bool, out: *mut c_char, cap: usize) -> i32 {
    let (count, ring) = match kind {
        STEP => (c::step_count(), STEP_RING),
        BODY => (c::body_count(), BODY_RING),
        CONTACT => (c::contact_count(), CONTACT_RING),
        _ => (c::child_count(), CHILD_RING),
    };
    let mut row = Row::begin_c(out, cap);
    if kind > CHILD
        || c::has_steps() == 0
        || (kind == CHILD && c::has_children() == 0)
        || index as i64 >= count
    {
        return 0;
    }
    if count > ring as i64 && index < count as u64 - ring {
        row.u64("index", index).text("evicted", "1");
    } else {
        match kind {
            STEP => step(&mut row, index),
            BODY => body(&mut row, index, last),
            CONTACT => contact(&mut row, index, last),
            _ => child(&mut row, index, last),
        }
    }
    row.end()
}

/// The status reader uses plain reads of the counters in the original field order.
pub fn status(out: *mut c_char, cap: usize) -> i32 {
    let mut row = Row::begin_c(out, cap);
    row.int("installed", c::installed())
        .uint("rows", c::row_ticks())
        .u64("frame", c::issued())
        .u64("steps", c::steps())
        .u64("native", c::native())
        .i64("foreign_steps", c::foreign_steps())
        .u64("contacts", c::contacts())
        .i64("foreign", c::foreign())
        .u64("stray", c::stray())
        .i64("step_rows", c::step_rows())
        .i64("body_rows", c::body_rows())
        .i64("contact_rows", c::contact_rows())
        .int("restored", c::restored())
        .ctext("stage", c::stage())
        .i64("failures", c::failures())
        .uint("child_ticks", c::child_ticks())
        .uint("child_from", c::child_from())
        .i64("child_rows", c::child_rows())
        .int("saved_rows", c::saved_rows())
        .uint("row_from", c::row_from());
    row.end()
}
