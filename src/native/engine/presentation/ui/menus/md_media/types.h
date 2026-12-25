/* MD media, part: the module's types and constants; it defines no variable and no function.
 * Included first by md_media.h. */

/* ---- X4 code this module needs ---- */

#define MDV_ACTION_VTABLE 0x2c6d730u /* Cutscenes::PlayCutsceneAction */
#define MDV_ACTION 0x10d25e0u /* ...its execute (vtable slot 3) */
#define MDV_ACTION_SIZE 0xe7eu
#define MDV_ACTION_SHA "91645059656dae8e72408cf2bd99480397fae10aa70a772e42c7aa750cd28228"
#define MDV_SLOT 0x18u
#define MDV_MAKE_SITE 0x10d2adbu /* the target monitor branch: the call of the Notification's constructor */
#define MDV_MAKE 0x156980u
#define MDV_MAKE_STUB 0x300u /* on the slots' near page, after the suit's zone (0x1c0, 0x1e0) */
#define MDV_ADD 0x156f30u /* the notification's add (to the manager, the UI told), the action's and Move's */
#define MDV_CONV_SITE 0x11781d3u /* Conv::ConversationManager::Move: its call of the add (header, talk) */
#define MDV_CONV_STUB 0x980u /* on the slots' near page */
#define MDV_CONV_MOVE 0x1177d60u
#define MDV_CONV_MOVE_SIZE 0x713u
#define MDV_CONV_MOVE_SHA "19727b1f6e42e583b92ce52e1b17d453a205928a914a370a480cf1f474d0b56d"
#define MDV_LUA_START 0xb12e20u /* the UI's StartCutscene: what mdv_begin does in its place */
#define MDV_LUA_START_SIZE 0x39au
#define MDV_LUA_START_SHA "1e98264a2c335829a0329a707ec46ac368ebc96002fa6d4d1cdaa2694f2e6d81"
#define MDV_START 0x10f1310u /* the manager's start */
#define MDV_START_SIZE 0x1edu
#define MDV_START_SHA "d1436ac5b74967635bd85864495da6879483fa3a376c2f532a733c7d15cd1562"
#define MDV_STOP 0x10f1630u /* the manager's stop by cutscene ID (reason 1) */
#define MDV_STOP_SIZE 0xbdu
#define MDV_STOP_SHA "2ef41404455b430fa83cf5a3b52bb21d06ed2d6e82c57e391b344bf529fe512f"
#define MDV_NOTE_END 0x156c50u /* the Notification's destructor: stops its descriptor's cutscene */
#define MDV_NOTE_END_SIZE 0x90u
#define MDV_NOTE_END_SHA "5c59cfbe43b1fc7cae72a016f4454579ad2a6691d9d9806187896c935dca2b43"
#define MDV_FIND 0x151dc0u /* a notification by its ID */
#define MDV_FIND_SIZE 0xa8u
#define MDV_FIND_SHA "0f0c3f186afa5f3722b525be087f3e39f8e83ade0b1cb344bbe55887d298b1c3"
#define MDV_REMOVE 0x157860u /* (notification manager, &ID): the notification goes, its event is posted */
#define MDV_REMOVE_SIZE 0xe7u
#define MDV_REMOVE_SHA "f2d96dc21ef2e4d3a898426256b9c703289b55b47c25e5de92950fa4ac989a02"
#define MDV_TARGET 0x317ae0u /* a render target's ID from its name */
#define MDV_TARGET_SIZE 0x2edu
#define MDV_TARGET_SHA "5081615ccb68b6d00fd8e076d41d9ee01e073b6ead694d1909c953ef4e5061d8"
/* an interaction descriptor by its ID; a notification's +0x80 is one, its ID at +8 */
#define MDV_INTERACTION 0x151d10u
#define MDV_INTERACTION_SIZE 0xa8u
#define MDV_INTERACTION_SHA "0fdaca3ec9a92020c552ff89f3d72b22522b02cabb410df54d2b55a33cb5d6bc"
/* (notification manager, std::string *error, interaction ID): the player's answer */
#define MDV_RAISE 0x157950u
#define MDV_RAISE_SIZE 0x1e7u
#define MDV_RAISE_SHA "c183a931f80daac74542de5acd28adf4dd1a7c2148327508af9ca446f5515dc1"
/* the cutscene manager: +0x30 its cutscenes, +0xa0 on, +0xa8 the notification's, +0xc0 a mode */
#define MDV_MANAGER 0x3d19900u
#define MDV_NOTES 0x6cf1798u /* the notification manager: +0x50 the ID the UI says it displays */
#define MDV_MAX 16u
#define MDV_LIST_MAX 256u
#define MDV_SAME_KEY_MAX 32u /* running cutscenes of one key a start passes at most */
#define MDV_KEY_MAX 96u /* characters of a cutscene's key compared; X4's keys are shorter */
#define MDV_UI 4u /* the UI's Lua functions: priority, start, stop, release */
typedef struct lua_State lua_State;
typedef int (*mdv_lua_fn)(lua_State *);
typedef void (*mdv_action_fn)(void *, void *, void *);
typedef void *(*mdv_make_fn)(void *);
typedef void *(*mdv_start_fn)(void *, void *, int, int, void *, void *, uintptr_t, uintptr_t, uintptr_t,
                              uintptr_t, uintptr_t, uintptr_t, uintptr_t);
typedef void (*mdv_stop_fn)(void *, int);
typedef void *(*mdv_find_fn)(int);
typedef void (*mdv_remove_fn)(void *, int *);
/* X4 loads both fields of the target name with a single aligned vector load. */
typedef struct __attribute__((aligned(16))) {
    const char *text;
    size_t length;
} mdv_name;
_Static_assert(_Alignof(mdv_name) == 16 && sizeof(mdv_name) == 16, "render target name alignment");
typedef void *(*mdv_target_fn)(uint64_t *, const void *, int);
typedef void *(*mdv_interaction_fn)(int);
typedef void *(*mdv_raise_fn)(void *, void *, int);
typedef void (*mdv_add_fn)(void *, void *, void *, uintptr_t, uintptr_t);
/* X4's functions this module calls, in one table so tests can set their own. */
typedef struct {
    mdv_action_fn action;
    mdv_make_fn make;
    mdv_start_fn start;
    mdv_stop_fn stop;
    mdv_find_fn find;
    mdv_remove_fn remove;
    mdv_target_fn target;
    int (*now)(double *);
    mdv_interaction_fn interaction;
    mdv_raise_fn raise;
    mdv_add_fn add;
} mdv_fns;

/* ---- The picture table's entry ---- */

/* One started notification's picture (mdv, table.h). */
typedef struct {
    unsigned char *note, *desc;
    double end;
    int id, cutscene;
    unsigned owner, show, seq;
    /* Listeners for this question were registered in this scope, independent of who sees it. */
    unsigned char used, answered, scope;
} mdv_t;

/* Tests can substitute just the slot boundary. The raise and its duplicate guard stay live. */
static struct {
    int (*enter)(unsigned);
    int (*leave)(unsigned);
} mdv_scope_test;
#define mdv_scope_enter_test mdv_scope_test.enter
#define mdv_scope_leave_test mdv_scope_test.leave
static int mdv_scope_enter(unsigned slot) {
    return (mdv_scope_enter_test ? mdv_scope_enter_test : mpp_call_enter)(slot);
}
static void mdv_scope_leave(unsigned slot) {
    (void)(mdv_scope_leave_test ? mdv_scope_leave_test : mpp_call_leave)(slot);
}
