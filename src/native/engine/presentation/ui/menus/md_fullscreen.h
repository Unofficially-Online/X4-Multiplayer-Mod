/* MD full screen: a mission's full-screen cutscene shows on its owner's screen only.
 * X4 presents a story scene's camera shot to the local player, so every player lost their view, HUD and
 * controls to another player's scene. Here only the owner's client presents it; the others keep their own
 * view, and the scene's cameras draw nothing there. Its keys (Escape, letterbox) ride the stock record.
 * Turn on: native_gate_md_fullscreen (on in every session; needs native_gate_md_media).
 * Limits: a joiner during a scene presents it (the join package carries no owner).
 * History: docs/native/history/md_fullscreen.md */

#ifndef X4MP_RUST_MD_FULLSCREEN /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * md_media.h's action hook notes the slot whose cue made each full-screen cutscene. On another slot's client
 * the manager's call of the presentation comes here and X4's presentation does not run. The shots' cameras
 * get an entry that turns them off, the presentation's end is jumped over, and the listener keeps this
 * client's camera. The owner's client runs X4's own presentation, with the simulation's RNG word held
 * around it. The scene's keys run X4's handler on every client at the record's tick; other slots' scenes
 * are masked. */

/* Entry points (callers in core/gate.c unless named;
 * the Lua surface is presentation/ui/menus/md_fullscreen/md_fullscreen_lua.h).
 *   mfs_arm()                          gate.md_fullscreen(1): the probe, after gate.md_media(1)
 *   mfs_frame()                        gate.md_media_frame(): once per step, the install and table upkeep
 *   mfs_live_owner(), mfs_stream_owner()  gate.md_fullscreen_owner(): the probe's waiting save
 *   mfs_status(out, capacity)          gate.md_fullscreen_status(): the MD_FULLSCREEN row
 *   mfs_restore()                      at the stop
 *   mfs_before(), mfs_after(marked, owner)  presentation/ui/menus/md_media.h mdv_action, in MD frames
 *   mfs_key_replayed(kind, id)         players/input/pilot_stock.h: the record's verdict for an id
 *   mfs_key_local(map, id, scripted)   players/input/pilot_stock.h: this client's dispatch of a scene key
 *   mfs_key_apply(id)                  players/input/pilot_stock.h: the record's apply, every client
 *   mfs_enter, mfs_leave, mfs_leave_done, mfs_listener, mfs_raise  called by X4 through near-page stubs */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_md_fullscreen   default on; needs native_gate_md_media
 * No stop reason: pins that do not hold refuse the arm, and X4 keeps its own way. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/menus/md_fullscreen/types.h     X4's code, offsets and our stubs' bytes, the entry type
 *   presentation/ui/menus/md_fullscreen/sites.h     the state
 *   presentation/ui/menus/md_fullscreen/table.h     the scene table, the owner from the action
 *   presentation/ui/menus/md_fullscreen/hide.h      another slot's scene: its cameras, end and listener
 *   presentation/ui/menus/md_fullscreen/keys.h      the scene's keys through the stock record
 *   presentation/ui/menus/md_fullscreen/install.h   arm, install, the frame, restore, the status row */

#include "presentation/ui/menus/md_fullscreen/types.h"
#include "presentation/ui/menus/md_fullscreen/sites.h"
#include "presentation/ui/menus/md_fullscreen/table.h"
#include "presentation/ui/menus/md_fullscreen/hide.h"
#include "presentation/ui/menus/md_fullscreen/keys.h"
#include "presentation/ui/menus/md_fullscreen/install.h"
#else
#include "presentation/ui/menus/md_fullscreen/rust.h"
#endif
