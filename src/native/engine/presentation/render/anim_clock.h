/* Anim clock: animated parts (turrets, doors, fences) go on to their next stage at one time on every client.
 * X4 moves a finished animation on when somebody first looks, so a client that drew a part moved it earlier.
 * Here a sequence goes on at the time its stages ended, and a client's own drawing never moves on a part the
 * simulation hears (listeners wait, or a weapon's, bay's or production module's unit takes events).
 * Turn on: native_gate_anim_clock = 'events' (on in every session, with _present and _rest; off for Linux).
 * Limits: a held part a client draws stays at its last stage until the simulation samples it. Stop 249.
 * History: docs/native/history/anim_clock.md */

#ifndef X4MP_RUST_ANIM_CLOCK /* the C module; Rust: src/native/rust/engine */
/* How it works. X4's cached sample of a sequence asks the control unit for its next state once every stage is
 * over, and the new state starts at the thread's game time. Five bytes before that call become a jump to a
 * stub, which hands the unit, the end of the finished stages and the sequence to animc_advance. That sets the
 * thread's game time to the end for the call, or holds the sample: ahead of the simulation's time, or a
 * client's own sample of a part the simulation hears. A held sample leaves nothing in the sequence's cache.
 * The unit's weighted picks of a next state are keyed. A state that an event names begins with the event, also when
 * it is the one the part has played last (perf/sector_owner/stages.rs). */

/* Entry points (callers in core/gate.c unless named;
 * the Lua surface is presentation/render/anim_clock/anim_clock_lua.h).
 *   animc_arm(rule)                     gate.anim_clock([rule]): UI thread, before the snapshot load
 *   animc_present_render, animc_rest    set by gate.anim_clock_present(1) and gate.anim_clock_rest(1)
 *   animc_check()                       every gate tick: else stop ANIMC_STOP_REASON
 *   animc_uninstall()                   at the stop
 *   animc_status(out, capacity)         gate.anim_clock_status(): the ANIM_CLOCK row
 *   animc_hold_row_text(i, out, cap)    gate.anim_clock_hold_row(i): one ANIM_CLOCK_HOLD_ROW
 *   animc_definition_row_text(i, ...)   gate.anim_clock_def_row(i): one ANIM_CLOCK_DEF_ROW, at the stop
 *   animc_now()                         display_clock, timed_sweep, fx_clock: the thread's game time
 *   animc_advance, animc_pick_a, _b     called by X4 through the stubs, on every sampler thread
 *   animc_catch_up(source, event)       determinism/scripts/event_order.h, before every due event */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_anim_clock           'events' (default) | 'any' | 'next' | 'ends': the rule for own samples
 *   native_gate_anim_clock_present   default on: the render pass inside a presentation scope counts as drawn
 *   native_gate_anim_clock_rest      default on: a sequence at rest is answered at once
 *   X4MP_ANIM_CATCH_UP=0             no catch-up before a due TriggerAnimationEvent (ANIM_CLOCK catchups=)
 * Stop reason ANIMC_STOP_REASON names why: site_lost or pick_lost. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/render/anim_clock/types.h              the constants and types of every part
 *   presentation/render/anim_clock/state.h              the state every part shares
 *   presentation/render/anim_clock/rules.h              who samples, which samples are held
 *   presentation/render/anim_clock/c_kept_advance.h     kept C: the game times, the advance with its held
 *                                                       samples' rows; the keyed picks
 *   presentation/render/anim_clock/c_kept_catch_up.h    kept C: the catch-up before a due event
 *   presentation/render/anim_clock/c_kept_install.h     kept C: the stubs, the pins, install, check, restore,
 *                                                       arming
 *   presentation/render/anim_clock/rows.h               the status row, hold rows, definitions' rows
 * In Rust (X4MP_RUST_ANIM_CLOCK, src/native/rust/engine/presentation/render/anim_clock): state, rules, rows;
 * the shell rust.h includes the three kept C parts at its end. */

#include "presentation/render/anim_clock/types.h"
#include "presentation/render/anim_clock/state.h"
#include "presentation/render/anim_clock/rules.h"
#include "presentation/render/anim_clock/c_kept_advance.h"
#include "presentation/render/anim_clock/c_kept_catch_up.h"
#include "presentation/render/anim_clock/c_kept_install.h"
#include "presentation/render/anim_clock/rows.h"
#else
#include "presentation/render/anim_clock/rust.h"
#endif
