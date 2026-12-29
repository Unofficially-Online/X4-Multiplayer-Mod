/* Gate, part: which thread answers as X4's frame thread. Normally the MoveWorker alone (ui_thread). While X4's UI move
 * runs on the HUD helper (X4MP_PIPE_HUD, src/native/rust/engine/perf/pipe_hud) two threads do: the MoveWorker, which goes
 * on with the step's later slots, and the helper, whose calls into our modules need the same client-local answers.
 * So `ui_thread` names the caller's own ID on the helper and the MoveWorker's ID everywhere else, and the few flags that
 * say "this code runs inside the UI move" or "its presentation scope is open" have one value per thread (hud_here() is
 * their index). Where the MoveWorker needs what the helper's scope has swapped, it waits for the helper: hud_join(). */

#ifndef X4MP_GATE_HUD_THREAD_H
#define X4MP_GATE_HUD_THREAD_H
static DWORD hud_thread; /* the helper's ID while a UI move is lent to it, else 0; written by Rust (x4::gate) */
/* 1 on the HUD helper during its job, else 0. */
static __inline unsigned hud_here(void) {
    const DWORD helper = *(volatile DWORD *)&hud_thread;
    return helper && helper == GetCurrentThreadId();
}
#ifdef X4_RUST_BRIDGE
extern void x4phud_join_now(void); /* perf/pipe_hud */
/* perf/pipe_anim (X4MP_PIPE_ANIM): ahead of every question for a body; an animation update that still runs on the
 * line's helper is finished after it. One load when nothing is out. */
extern void x4panim_door(void);
/* perf/pipe_path (X4MP_V3_SCRIPTS): a player's scope is about to swap words the pathing pass reads; a pass that runs
 * beside the scripts is over after it. */
extern void x4ppath_scope_begins(void);
/* A story's teleport and the pass beside the scripts both take leave_control_position's entry: what the first has for it
 * (NULL: nothing more). 1: the entry is the pass's, which asks it; 0: the caller changes the entry itself. */
extern int x4ppath_leave_over(void *over);
#else
static void x4phud_join_now(void) {
}
static __inline void x4panim_door(void) {
}
static __inline void x4ppath_scope_begins(void) {
}
static __inline int x4ppath_leave_over(void *over) {
    (void)over;
    return 0;
}
#endif
/* On the MoveWorker: the UI move that may still run on the helper is finished after this. */
#define hud_join()                                                                   \
    do {                                                                             \
        if (*(volatile DWORD *)&hud_thread && GetCurrentThreadId() == ui_thread_move) \
            x4phud_join_now();                                                       \
    } while (0)
#ifndef X4MP_RUST_GATE
static DWORD ui_thread_move; /* the MoveWorker */
static __inline DWORD *ui_thread_mine(void) {
    return hud_here() ? &hud_thread : &ui_thread_move;
}
#define ui_thread (*ui_thread_mine())
#else
#define ui_thread_move ui_thread
#endif
#endif
