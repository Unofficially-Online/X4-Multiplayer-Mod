# View points

X4 works out every object in more detail the nearer it is to the player: close by, it runs physics, AI and hit
tests; far away, it only moves it along. In a game with several players every PC must work out exactly the same
detail, or the PCs drift apart. This module makes that so. For each object, X4's own rule (compute_attention) runs
once from every player's ship, and the object gets the highest level any of them gives it. The list of ships is
taken at the same moment of each step on every PC.

## Where to start

Open `attention_compute.rs`. It is the heart: X4 asks it for one object's level, and it asks X4's own rule once per
player's ship. The other files, in the order a session meets them:

| file | what it does |
|---|---|
| `patches_install.rs` | turns the module on: checks X4's code, takes our page, redirects X4's calls to us |
| `viewpoints_latch.rs` | each step: which ships are view points |
| `chains_refresh.rs` | when a view point moves, the levels around it are worked out again |
| `neighbours.rs` | the zones beside the one a player comes into: they are asked for their level too |
| `objects_filter.rs` | calls that only one PC makes (its camera, its menus) are kept out |
| `kept_end.rs` | such a call ends there: X4 does not tell the object anew on that one PC |
| `phantoms_arm.rs` | pretend players, for measuring a bigger game |
| `changes_log.rs`, `status_write.rs` | what we print to find a difference between two PCs |
| `lua_export.rs` | the switches the session sets from Lua |
| `state.rs`, `types.rs` | everything the module keeps, in one place |
| `c_api.rs` | how the remaining C code sees this module; it goes when the last C reader is ported |

## Before and after: one object's level from every view point

Before (C, `view_points/evaluate.h`), the loop over the players' ships:

```c
for (unsigned i = 0; i < n; i++) {
    if (!hyb_point_counts(i, x4_component_pointer(object))) {
        continue;
    }
    *player = points[i];
    *slot = standin;
    int r = native(object);
    ++view_points_counts.evaluations;
    ++view_points_counts.frame_evaluations;
    ++counted;
    if (x4_same(points[i], object) && r < VIEW_POINT_FLOOR) {
        r = VIEW_POINT_FLOOR;
        ++view_point_floors;
    }
    if (r > best) {
        best = r;
    }
}
```

The same ten lines came again for the pretend players.

After (Rust, `attention_compute.rs`):

```rust
for (index, &point) in points.iter().enumerate().take(count) {
    if c_api::hybrid_point_counts(index as u32, object) == 0 {
        continue;
    }
    best = best.max(level_from_point(point, rule, object));
    counted += 1;
}
```

`level_from_point` (one ship's view, never below "nearby" for the ship itself) is used by both loops. It does the
same reads, calls and writes in the same order as the C, which the tests and a mixed C/Rust game prove.
