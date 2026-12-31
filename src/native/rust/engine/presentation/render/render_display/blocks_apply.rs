//! Temporarily replace a view cache's block, retaining the owner's bytes for the restore.
use x4::{Address, CText};

use super::state::{bump, largest};
use super::types::{ITEMS, Item, OVERRIDES, Pose, RawPose};
use super::{c_api as c, pins_verify, pose_compute as pose, x4_needs as x};
use crate::perf::pipe_path::drawn;

/// Find an existing override in the order the predictors submitted them.
pub fn find(object: Address) -> Option<u32> {
    (0..c::override_count.get()).find(|&i| c::replacement(i).object.get() == object)
}

/// Reject a full list before checking for duplicates.
pub fn replace(object: Address, read: impl FnOnce() -> Option<[f32; 12]>) -> bool {
    if c::armed.get() == 0
        || c::active() == 0
        || c::in_window.get() == 0
        || object.is_null()
        || c::override_count.get() >= OVERRIDES
    {
        bump(&c::override_refused);
        return false;
    }
    let Some(rows) = read() else {
        bump(&c::override_refused);
        return false;
    };
    if let Some(i) = find(object) {
        c::replacement(i).pose.set(rows);
    } else {
        let index = c::override_count.get();
        let entry = c::replacement(index);
        entry.object.set(object);
        entry.pose.set(rows);
        c::override_count.set(index + 1);
    }
    true
}

/// Install a private block only while the engine pointer is still the sampled one.
pub fn install(view: Address, engine: Address, read: impl Fn(usize) -> [f32; 3]) -> bool {
    if c::swap_count.get() >= ITEMS + OVERRIDES {
        return false;
    }
    let mine = c::private_block(c::swap_count.get());
    if !c::copy_block(engine, mine) {
        return false;
    }
    for i in 0..4 {
        mine.offset(i * size_of::<[f32; 4]>()).store_plain(read(i));
    }
    let slot = view.offset(x::BLOCK);
    // Before the word: `engines_block` finds X4's by it.
    let saved = c::swap(c::swap_count.get());
    saved.slot.set(slot);
    saved.engine.set(engine);
    saved.mine.set(mine);
    if drawn::change(slot, engine, mine) != engine {
        return false;
    }
    c::swap_count.set(c::swap_count.get().wrapping_add(1));
    true
}

/// Preserve all four padding lanes from the live block.
fn install_pose(view: Address, engine: Address, pose: &RawPose) -> bool {
    install(view, engine, |i| core::array::from_fn(|j| pose[i * 4 + j]))
}

/// One of our private blocks (the address test of the picture tripwire).
pub fn private(block: Address) -> bool {
    let first = c::private_block(0).value();
    let end = c::private_block(ITEMS + OVERRIDES - 1).value().wrapping_add(x::BLOCK_BYTES);
    (first..end).contains(&block.value())
}

/// X4's block behind ours at `block` (None: not one of ours); right as long as ours stands in a view bank.
pub fn engines_block(block: Address) -> Option<Address> {
    let first = c::private_block(0).value();
    let stride = c::private_block(1).value().wrapping_sub(first);
    private(block).then(|| c::swap(((block.value() - first) / stride) as u32).engine.get())
}

/// `object`'s view cache holds one of our private blocks now, in either bank (guarded reads).
pub fn overlaid(object: Address) -> bool {
    (0..2).any(|bank| x::cache(object, bank).offset(x::BLOCK).read::<Address>().is_some_and(private))
}

/// Leave a foreign replacement alone and continue restoring the remaining blocks.
pub fn restore() {
    for i in (0..c::swap_count.get()).rev() {
        let saved = c::swap(i);
        if drawn::change(saved.slot.get(), saved.mine.get(), saved.engine.get()) != saved.mine.get() {
            bump(&c::foreign);
            pins_verify::fail(CText::of(c"block_foreign"));
        } else {
            bump(&c::restores);
        }
    }
    c::swap_count.set(0);
}

/// Require bit equality, including signed zeros, NaN payloads and padding.
pub fn same(a: &RawPose, b: &RawPose) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// Test both identity and content of the sampled block before calculating motion.
fn current(view: Address, item: &Item) -> Option<Address> {
    let block = c::pointer(view.offset(x::BLOCK))?;
    if block != item.block.get() || !same(&c::sample_pose(block)?, &item.pose.get()) {
        return None;
    }
    Some(block)
}

/// Accept a prediction even for a still component. Otherwise advance only a moving item.
fn predicted(item: &Item, steps: f64) -> Option<Pose> {
    let start = pose::decode(&item.pose.get());
    let ahead = item.ahead.get();
    if ahead != 0
        && let Some(shown) = c::ahead(u32::from(ahead), steps)
    {
        return Some(shown);
    }
    (item.moved.get() != 0).then(|| pose::advance(start, item.dp.get(), item.w.get(), steps))
}

/// Count a stale sample or unsuccessful exchange against the frame and the session.
fn stale(frame: &c::ItemOut) {
    frame.stale();
    bump(&c::stale_total);
}

/// Skip existing owners and foot claims before touching the engine's block.
fn apply(item: &Item, steps: f64, frame: &c::ItemOut) {
    if item.moved.get() == 0 && item.ahead.get() == 0 {
        return;
    }
    frame.moved();
    if find(item.object.get()).is_some() || c::owns(item.object.get()) != 0 {
        bump(&c::owned);
        return;
    }
    if c::claimed(item.id.get()) != 0 {
        bump(&c::claimed_n);
        return;
    }
    let view = x::cache(item.object.get(), c::selected_bank.get());
    let Some(block) = current(view, item) else {
        stale(frame);
        return;
    };
    let Some(next) = predicted(item, steps) else {
        return;
    };
    let mut shown = item.pose.get();
    pose::encode(next, &mut shown);
    let distance = steps.abs() * pose::norm(item.dp.get());
    let turn = steps.abs() * pose::norm(item.w.get());
    frame.observe(distance);
    largest(&c::disp_m, distance);
    largest(&c::disp_rad, turn);
    if install_pose(view, block, &shown) {
        frame.swapped();
        bump(&c::swapped_total);
    } else {
        stale(frame);
    }
}

/// Use the generation selected before the first ownership callback.
pub fn items(steps: f64, frame: &c::ItemOut) {
    let generation = c::generation.get();
    let count = c::count_at(c::generation.get());
    for i in 0..count {
        apply(c::item(generation, i), steps, frame);
    }
}

/// Restore the padding lanes from the current block before applying a compact pose.
fn explicit(index: u32) -> bool {
    let entry = c::replacement(index);
    let view = x::cache(entry.object.get(), c::selected_bank.get());
    let Some(block) = c::pointer(view.offset(x::BLOCK)).filter(|b| x::aligned(*b)) else {
        return false;
    };
    let Some(mut shown) = c::sample_pose(block) else {
        return false;
    };
    for (row, xyz) in shown.chunks_exact_mut(4).zip(entry.pose.get().chunks_exact(3)) {
        row[..3].copy_from_slice(xyz);
    }
    install_pose(view, block, &shown)
}

/// Apply explicit overrides after the ordinary zone motion.
pub fn overrides(mut swapped: impl FnMut()) {
    let mut i = 0;
    while i < c::override_count.get() {
        if explicit(i) {
            swapped();
            bump(&c::overridden);
        } else {
            bump(&c::override_refused);
        }
        i += 1;
    }
}
