/* MD full screen, types: X4 code this module needs (pins, sites, offsets), our stubs' bytes, the table of
 * X4's functions, and the scene entry. Included first by presentation/ui/menus/md_fullscreen.h; the Rust
 * module's shell includes it too. */

/* ---- X4 code this module needs ---- */

#define MFS_ENTER 0x10ea140u /* the presentation of one cutscene of the list (rcx: the cutscene) */
#define MFS_ENTER_SIZE 0x376u
#define MFS_ENTER_SHA "9b39fc8641f8de54fc29873524d453db983f89b9df8cff42d68ab1ecb86f2eb3"
#define MFS_UPDATE 0x10f1930u /* the manager's frame update */
#define MFS_UPDATE_SIZE 0x11bu
#define MFS_UPDATE_SHA "7ccdec616bd2aa0b537f47f7cc7c208573da921a22a967f6b09e6f2d9c6d8b10"
#define MFS_ENTER_SITE 0x10f1974u /* its call of the presentation, for each cutscene of the list */
#define MFS_PASS 0x10f1a50u /* a list's pass: ends a stopped cutscene, the presentation's end inside */
#define MFS_PASS_SIZE 0x6aeu
#define MFS_PASS_SHA "be0843248361e2291e0adb7f3e9db3274e19a9a47e572d52cd93908fdd2e3774"
/* mov edx,2: the end's first instruction, after cmp [r15+0x4e9],0; je 0x10f1d9f */
#define MFS_LEAVE_SITE 0x10f1c00u
#define MFS_LEAVE_RESUME 0x10f1c05u
#define MFS_DONE_SITE 0x10f1d98u /* mov [r15+0x450],rdi: the end's last instruction */
#define MFS_DONE_RESUME 0x10f1d9fu
#define MFS_LISTENER 0x9f9ee0u /* the listener's camera */
#define MFS_LISTENER_SIZE 0xa7u
#define MFS_LISTENER_SHA "88edccf45ac7987d3eedf7fb58c8f94855ec2b6edf58e1fa9392095f99d3df9d"
#define MFS_LISTENER_SITE 0x9f9f42u /* call 0x10f2110 (rcx: the manager; r9..r11 live across it) */
#define MFS_LISTENER_RESUME 0x9f9f47u
#define MFS_SELECT 0x10f2110u /* the camera of the first cutscene with a letterbox or cinematic mode */
#define MFS_SELECT_SIZE 0x64u
#define MFS_SELECT_SHA "5734bf374c4abffa2a023492e09e69d4ccbd20f660f9c38aea6c2dcb308c46cb"
#define MFS_INSERT 0xa4deb0u /* an activity tree's entry for a key (tree, &key): {int priority, byte on} */
#define MFS_INSERT_SIZE 0x7fu
#define MFS_INSERT_SHA "a2a6d54cc2387f5182c7029a202a34780c37a7b1efc5bcd5bae4efa5e93a80b0"
#define MFS_RECOMPUTE 0x9829f0u /* a camera's +0x870 from its tree's entry of the highest priority */
#define MFS_RECOMPUTE_SIZE 0xc3u
#define MFS_RECOMPUTE_SHA "3f0e4000d842d8fce6b8338d621c20418375453423d53764796f1c6c11e2c6ab"
/* a cutscene's update: its shots' trees +0x2d0 / +0x310, a node's +0x40 */
#define MFS_CUTSCENE_UPDATE 0x10e9a60u
#define MFS_CUTSCENE_UPDATE_SIZE 0x6dbu
#define MFS_CUTSCENE_UPDATE_SHA "4b5a72fe94799b0155bd38739149c6b628b3e4c507027e47cfd5bbec06fdfc00"
#define MFS_SHOT_UPDATE 0x10d7f60u /* a camera shot's update up to its cameras' entries (+0x18, +0x48) */
#define MFS_SHOT_UPDATE_SIZE 0x214u
#define MFS_SHOT_UPDATE_SHA "38a4b85f09197ffefabab2b6a5a48c26ed5bb2a5acb7de6919ebfde9c52096d5"
#define MFS_ANIMATED_UPDATE 0x10e22f0u /* an animated camera shot's, the same */
#define MFS_ANIMATED_UPDATE_SIZE 0x390u
#define MFS_ANIMATED_UPDATE_SHA "7541741b4d38e2704b18e3a6a41b301b7e0962c7111a007444b22b692c57abc8"
#define MFS_OVERLAY_VTABLE 0x2bae0b8u /* U::OverlayCamera: a shot's camera */
#define MFS_ENVIRONMENT_VTABLE 0x2bae0f8u /* U::EnvironmentCamera: a shot's environment camera */
#define MFS_MANAGER 0x3d19900u
#define MFS_UNIVERSE 0x3d198f8u
#define MFS_PLAYER_CAMERA 0x3d0u
#define MFS_LIST 0x30u /* the manager's cutscenes (sentinel pointer; node[0] next, node[2] the cutscene) */
#define MFS_FINISHED 0x50u /* the ones that end in the next pass */
#define MFS_ID 8u
#define MFS_FULL 0x4e9u
#define MFS_LETTERBOX 0x4eau
#define MFS_CINEMATIC 0x4ebu
#define MFS_ENTERED 0x4ecu
#define MFS_SHOTS 0x2d0u /* the camera shots' tree (header; +8 its root) */
#define MFS_NODE_LEFT 8u
#define MFS_NODE_RIGHT 0x10u
#define MFS_NODE_SHOT 0x40u
#define MFS_SHOT_CAMERA 0x18u
#define MFS_SHOT_ENVIRONMENT 0x48u
#define MFS_SHOT_PLAYBACK 0x50u
#define MFS_PLAYBACK_CUTSCENE 0x70u
#define MFS_ACTIVITY 0x790u /* a camera's activity tree */
#define MFS_ACTIVE 0x870u /* ...its highest entry's answer: 0, and the camera draws nothing */
#define MFS_HIDE_PRIORITY 0x7fffffffu /* above every shot's 100 */
#define MFS_KEY_ID 0xfffffff0u /* the tree orders by the key's +8 (an ID of a cutscene or shot elsewhere) */
#define MFS_LEAVE_STUB 0x640u /* on the slots' near page: three stubs of PSND_STUB_ROOM and a jump */
#define MFS_DONE_STUB 0x720u
#define MFS_LISTENER_STUB 0x7e0u
#define MFS_ENTER_STUB 0x8a0u
#define MFS_RAISE_STUB 0x8c0u
#define MFS_KEY 0x10f2180u /* the cutscene's keys' handler (id) */
#define MFS_KEY_SIZE 0x54eu /* with its two jump tables */
#define MFS_KEY_SHA "5aefe6a2051cfe0e200d4272c180ae4e41da5f1b9e279ed425c0bd07275b6cc7"
#define MFS_CLIENT_KEY 0x122c070u /* GameClient::OnInputAction: handles 0x163 and 0x169 (cinematic camera signals) */
#define MFS_STOP_FIRST 0x10f1800u /* stop the first abortable cutscene (+0x4ed) of the list */
#define MFS_STOP_FIRST_SIZE 0xb1u
#define MFS_STOP_FIRST_SHA "873182c2870bfb0e958db5f83630a71b4b4c2b243699b21eb6b4a7b19ba9ed08"
#define MFS_STOP_CINEMATIC 0x10f16f0u /* stop the abortable cinematic ones */
#define MFS_STOP_CINEMATIC_SIZE 0x10bu
#define MFS_STOP_CINEMATIC_SHA "6efc74bf6b68640dfca94b023914e30008913c953ec7ecb67a39e2129e217226"
#define MFS_DEACTIVATE 0x9fbd40u /* deactivate_cinematic_camera: the post, then the UI's event */
#define MFS_DEACTIVATE_SIZE 0x1a4u
#define MFS_DEACTIVATE_SHA "59f3459e916876907bd805fd542f9ac8b1fa2affe29df4156b5b35d783d846f7"
#define MFS_RAISE_SITE 0x9fbed0u /* ...its call of UI::LuaEventSink_Raise (sink, &name) */
#define MFS_RAISE 0xb3af30u
#define MFS_ABORTABLE 0x4edu
#define MFS_KEY_STOP 0xa5
#define MFS_KEY_MAP 0x71
#define MFS_KEY_LOCK_TARGET 0x163
#define MFS_KEY_LETTERBOX 0x164
#define MFS_KEY_SWITCH_CHANNEL 0x169
#define MFS_MAX 16u
#define MFS_CAMERAS 16u
#define MFS_LIST_MAX 256u
#define MFS_TREE_MAX 256u
typedef void (*mfs_enter_fn)(void *);
typedef void *(*mfs_insert_fn)(void *, void **);
typedef void (*mfs_recompute_fn)(void *);
typedef void *(*mfs_select_fn)(void *);
typedef void (*mfs_key_fn)(int);
typedef void (*mfs_raise_fn)(void *, void *);
/* X4's functions this module calls, in one table so tests can set their own. */
typedef struct {
    mfs_enter_fn enter;
    mfs_insert_fn insert;
    mfs_recompute_fn recompute;
    mfs_select_fn select;
    mfs_key_fn key;
    mfs_key_fn client_key;
    mfs_raise_fn raise;
} mfs_fns;
/* X4's instructions at the end's two sites, and the pieces of our stub there. */
static const unsigned char mfs_leave_head[5] = {0xba, 0x02, 0x00, 0x00, 0x00}; /* mov edx,2 */
static const unsigned char mfs_done_head[7] = {0x49, 0x89, 0xbf, 0x50,
                                               0x04, 0x00, 0x00}; /* mov [r15+0x450],rdi */
static const unsigned char mfs_leave_load[3] = {0x4c, 0x89, 0xf9}; /* mov rcx,r15: the cutscene */
/* The end's stub tail: test al,al; jnz over X4's mov edx,2 and the jump back, to the jump past the block. */
static const unsigned char mfs_leave_tail[9] = {0x84, 0xc0, 0x75, 0x13, 0xba, 0x02, 0x00, 0x00, 0x00};
/* The ids X4's cutscene and cinematic-camera handlers take: the map key, Escape, target lock, letterbox,
 * the cinematic camera's four channels, switch channel and channel lock. */
static const uint16_t mfs_key_ids[] = {0x71, 0xa5, 0x163, 0x164, 0x165, 0x166, 0x167, 0x168, 0x169, 0x16a};
/* One scene: a full-screen cutscene with its owner and the cameras hidden here. */
typedef struct {
    unsigned char *cutscene;
    int id;
    unsigned owner, cameras;
    unsigned char used, counted;
    unsigned char *camera[MFS_CAMERAS];
} mfs_t;
