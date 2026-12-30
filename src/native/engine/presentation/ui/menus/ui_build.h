/* UI build: building, crew, ship and mod menus send a player's calls as batches, run everywhere at one tick.
 * The build and assets families claim about forty stock UI exports. A claimed call goes into this client's
 * open batch and the menu gets a predicted answer; every client runs the batch record by record in the
 * probe's frame. Station plans ride the same batches (ui_construct.h); Lua records come from the Lua core.
 * Turn on: the build and assets families of native_gate_ui_replay (on in every session; stops as the replay).
 * Limits: in factions mode players 2+ may use only the claims that run in their faction scope.
 * History: docs/native/history/ui_build.md */

#ifndef X4MP_RUST_UI_BUILD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The UI guard hooks every inventoried export; these families claim some of them by name. In a local phase
 * a claimed call goes into this client's open batch instead of being refused, and X4's function does not run.
 * Every claimed call between two probe frames, with the Lua core's records, is one batch; an event of another
 * family closes it first. A batch goes out as parts through the replay's queue, all or none, and every client
 * runs it when its last part applies. The receipt UIBUILD_1 folds every batch and every record's answer. */

/* Entry points (callers by path; the Lua surface is presentation/ui/menus/ui_build/ui_build_lua.h).
 *   uibuild_arm(factions), uibuild_faction_ids(csv)  gate.ui_build(), at arming after the replay and guard
 *   uibuild_claim_decide(index, frame, ret)  presentation/ui/replay/ui_guard.h's dispatch, in the local phase
 *   uibuild_add_lua(), uibuild_flush(), uibuild_note()  gate.ui_build_add/_flush, ui_construct.h
 *   uibuild_before_push(op)              presentation/ui/replay/ui_replay.h, before every uirep_push
 *   uibuild_event_ok(slot, op, ...)      ui_replay.h, a received UIBUILD_OP_PART
 *   uibuild_part(), uibuild_step(), uibuild_lua_done()  gate.ui_build_part/_step/_lua_done, at the apply
 *   uibuild_frame_text(), uibuild_status(), uibuild_refusals_text()  the UI_BUILD_* rows
 *   the writer, the reader, uibuild_slot_refusal(), uibuild_claims  used by ui_construct.h */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_replay         the build and assets families, in every session's families
 *   native_gate_ui_build_script   'plan': scripted plans for runs without people (test key)
 *   native_gate_ui_build_fund     test credits for the build families (test key)
 * A malformed batch, differing references or a replayed call's fault stop the replay: UIREP_STOP_REASON. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/menus/ui_build/types.h           the batch format, the stock UI's structs, the types
 *   presentation/ui/menus/ui_build/c_shared.h        the claims, the scoped ones, the Lua records' families;
 *                                                    the pins; other modules' functions (C-owned)
 *   presentation/ui/menus/ui_build/state.h           the state; refusals
 *   presentation/ui/menus/ui_build/writer.h          the record writer: numbers, strings, components, arrays
 *   presentation/ui/menus/ui_build/capture.h         a claimed call's record; the slot rules; the append
 *   presentation/ui/menus/ui_build/plot.h            a plot's size: the size to reach in place of an addition
 *   presentation/ui/menus/ui_build/decide.h          a call or a Lua record into the open batch
 *   presentation/ui/menus/ui_build/batches.h         batches out; a received part's check
 *   presentation/ui/menus/ui_build/reader.h          the record reader: numbers, strings, components, arrays
 *   presentation/ui/menus/ui_build/decode.h          the arguments of a claimed call, rebuilt
 *   presentation/ui/menus/ui_build/check.h           a whole batch walked
 *   presentation/ui/menus/ui_build/apply.h           reassembly
 *   presentation/ui/menus/ui_build/records.h         the records one by one
 *   presentation/ui/menus/ui_build/apply_lua.h       a Lua record's answer
 *   presentation/ui/menus/ui_build/control.h         the rows; arming */

#include "presentation/ui/menus/ui_build/types.h"
#include "presentation/ui/menus/ui_build/c_shared.h"
#include "presentation/ui/menus/ui_build/state.h"
#include "presentation/ui/menus/ui_build/writer.h"
#include "presentation/ui/menus/ui_build/capture.h"
#include "presentation/ui/menus/ui_build/plot.h"
#include "presentation/ui/menus/ui_build/decide.h"
#include "presentation/ui/menus/ui_build/batches.h"
#include "presentation/ui/menus/ui_build/reader.h"
#include "presentation/ui/menus/ui_build/decode.h"
#include "presentation/ui/menus/ui_build/check.h"
#include "presentation/ui/menus/ui_build/apply.h"
#include "presentation/ui/menus/ui_build/records.h"
#include "presentation/ui/menus/ui_build/apply_lua.h"
#include "presentation/ui/menus/ui_build/control.h"
#include "presentation/ui/menus/ui_build/c_kept_plot.h"
#else
#include "presentation/ui/menus/ui_build/rust.h"
#endif
