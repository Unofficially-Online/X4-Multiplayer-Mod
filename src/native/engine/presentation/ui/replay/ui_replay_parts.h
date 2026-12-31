/* UI replay, its parts in include order (ui_replay.h names what each holds). Included by ui_replay.h after
 * its switch, in both builds. A part in Rust keeps its C inside its file under #ifndef X4MP_RUST_UI_REPLAY
 * (capture.h, section.h, status.h, queue.h and most of state.h); the other parts stay C. */

#ifndef X4MP_RUST_UI_REPLAY /* in Rust: rust.h includes it */
#include "presentation/ui/replay/ui_replay/types.h"
#endif
#include "presentation/ui/replay/ui_replay/state.h"
#include "presentation/ui/replay/ui_replay/hooks.h"
#include "presentation/ui/replay/ui_replay/sites.h"
#include "presentation/ui/replay/ui_replay/capture.h"
#include "presentation/ui/replay/ui_replay/travel.h"
#include "presentation/ui/replay/ui_replay/target.h"
#include "presentation/ui/replay/ui_replay/calls.h"
#include "presentation/ui/replay/ui_replay/section.h"
#include "presentation/ui/replay/ui_replay/apply.h"
#include "presentation/ui/replay/ui_replay/queue.h"
#include "presentation/ui/replay/ui_replay/wait.h"
#include "presentation/ui/replay/ui_replay/frame.h"
#include "presentation/ui/replay/ui_replay/install.h"
#include "presentation/ui/replay/ui_replay/status.h"
