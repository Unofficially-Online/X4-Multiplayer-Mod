/* Player movement and the local camera. Checked on both supported images. */
#define HOWN_UNIVERSE_PLAYER 0x230u
#define HOWN_CALL 0xe8
#define HOWN_NOP_PREFIX 0x66
#define HOWN_NOP 0x90
#define HOWN_JUDGE 0x71301fu /* Player::Move: the camera's check, up to the call after the reset */
#define HOWN_JUDGE_SIZE 0x7au
#define HOWN_JUDGE_SHA "2262656a95ac6e03d4e0d13f481e7e451ffa0fc1b2a58526a03fc2474a25379a"
#define HOWN_JUDGE_SITE 0x713085u /* mov r8b,1; movzx edx,r8b; then call 0x9f9fe0 at 0x71308c */
#define HOWN_JUDGE_SITE_SIZE 7u
#define HOWN_JUDGE_CALL 0x71308cu
#define HOWN_JUDGE_RESET 0x9f9fe0u /* the cockpit view's setter */
/* mov rcx,r15: past the reset's call, X4's own no-reset target (jne at 0x713075, 0x713083) */
#define HOWN_JUDGE_AFTER 0x713091u
/* The call returns at SITE + 5. A foreign Move skips the padding and the entire reset call. */
#define HOWN_JUDGE_RESUME_SKIP (HOWN_JUDGE_AFTER - (HOWN_JUDGE_SITE + 5u))
#define HOWN_JUDGE_STUB 0x60u
#define HOWN_JUDGE_STUB_SIZE 47u
/* Player::Move: mov rbx,[r15+0x70]; test rbx,rbx; je 0x7114b5 (the blur's block) */
#define HOWN_BLUR_SITE 0x71148au
#define HOWN_BLUR_SITE_SIZE 5u /* the call written: the mov and the test's first byte */
#define HOWN_BLUR_RESUME_SKIP 2u /* the stub's return goes past the test's last two bytes, to the je */
#define HOWN_BLUR_PAST 0x71178fu /* the block's end: movaps xmm6,xmm9 (the pause's jump target, 0x711484) */
#define HOWN_BLUR_GLOBAL 0x6adfb74u /* float: the render's speed motion blur */
#define HOWN_BLUR_STUB 0xa0u
#define HOWN_BLUR_STUB_SIZE 64u
/* U::Player's teleport handler (slot 76, 0x7052f0) resets the cockpit view for the player it moves, whoever
 * that is: the view's check, the reset and the stand-up call after it are pinned. Its player is in r13. */
#define HOWN_TELE 0x70542fu /* movzx r14d,[rbp+0x6f], up to the stand-up call after the reset */
#define HOWN_TELE_SIZE 0x30u
#define HOWN_TELE_SHA "0ec2b801638b70b50db44f43da76f6be73b2b43f4560410a85c86f1e89057778"
#define HOWN_TELE_SITE 0x70544au /* mov dl,1; call 0x9f9fe0 (both jumps of the check land here) */
#define HOWN_TELE_SITE_SIZE 7u
#define HOWN_TELE_CALL 0x70544cu
#define HOWN_TELE_STUB 0x100u
#define HOWN_TELE_STUB_SIZE 57u
/* The stand-up the handler calls next (0x716e20) resets the view again in an external view: the same
 * 'mov dl,1; call 0x9f9fe0' with its player in r13 (mov r13,rcx at its start), judged by the same stub. */
#define HOWN_STAND 0x716f02u /* test rax,rax (the universe) up to the reset's call: same in both builds */
#define HOWN_STAND_SIZE 0x24u
#define HOWN_STAND_SHA "344b07226404485887000fe7babcc447528a11741989207e15e16e00a750641e"
#define HOWN_STAND_SITE 0x716f1fu /* after xor r8d,r8d; the check's three jumps land past the call */
#define HOWN_STAND_CALL 0x716f21u
#define HOWN_TELE_CALLS 2u /* the sites above: 'mov dl,1; call' of the reset */
/* U::Player slot 114 (0x703f40, a parent change; its player in rbp) moves the camera in an external view for
 * the player it runs for, whoever that is: two resets and the camera's offset when the player itself moved,
 * a reset when the camera's watched object moved. Each block first loads the camera (mov REG,[REG+0x3d0]);
 * the judged load hands a foreign player no camera (REG 0), so X4's own null check skips the block. */
#define HOWN_EXT 0x703faau /* mov r14,[r14+0x3d0] up to the external modes' check: same in both builds */
#define HOWN_EXT_SIZE 0x23u
#define HOWN_EXT_SHA "5a9e943d135e797f7b54a9df8765440769d7b6f6a1649d5cba721c8753e4bb7e"
#define HOWN_EXT_SITE 0x703faau /* test r14,r14; je 0x7041f4 next: the end of the player's block */
#define HOWN_WATCH 0x704303u /* mov rsi,[rsi+0x3d0] up to its reset's end: same in both builds */
#define HOWN_WATCH_SIZE 0x43u
#define HOWN_WATCH_SHA "2eab80dd99bf1c4fbb8abe30f8b1ad12a7fad4383e4711b8b54c496921b6edeb"
#define HOWN_WATCH_SITE 0x704303u /* test rsi,rsi; je 0x704346 next: past the reset */
#define HOWN_EXT_STUB 0x140u /* the slot-114 sites' stubs, one each, HOWN_EXT_STUB_STEP apart */
#define HOWN_EXT_STUB_STEP 0x40u
#define HOWN_EXT_STUB_SIZE 62u
#define HOWN_EXT_LOADS 2u /* slot 114's sites, after the HOWN_TELE_CALLS resets */
/* The live stream's UI call (0x9fb870, replayed on every client for the streamer: the scope's player, read
 * from Universe+0x230, in rdx) runs this client's UI controller and, for a zoom not 1, resets this client's
 * camera zoom (0x71b0b0). The controller's load is judged: a foreign streamer sets its zoom to 1 as X4 does,
 * then returns past the zoom's call (UI and camera stay this client's); the scripts' signal after it runs. */
#define HOWN_STREAM 0x9fb8f3u /* mov rcx,[rax+0x3b8] up to the zoom's call: same in both builds */
#define HOWN_STREAM_SIZE 0x20u
#define HOWN_STREAM_SHA "ec5a4b41d3618e26b8c303a0ad9da54f9c20be8ec4b119886a7a4843bc26d76f"
#define HOWN_STREAM_SITE 0x9fb8f3u /* mov rcx,[rcx] next; rdx = the streamer (mov rdx,[rsi] at 0x9fb8e0) */
#define HOWN_STREAM_CALL 0x9fb90eu /* call 0x71b0b0 (mov rcx,rdx before it) */
#define HOWN_STREAM_ZOOM 0x71b0b0u
#define HOWN_STREAM_ZOOM_SET 0x71b0d4u /* its mov dword [rcx+0x6db8],1.0 */
#define HOWN_STREAM_PAST 0x9fb913u /* past the zoom's call: the scripts' signal */
#define HOWN_STREAM_RESUME_SKIP (HOWN_STREAM_PAST - (HOWN_STREAM_SITE + 5u)) /* from the site's return */
#define HOWN_STREAM_STUB 0x1c0u
#define HOWN_STREAM_STUB_SIZE 77u
/* The cinematic camera key's UI call (0x9fb6e0, replayed on every client for the player who pressed it) is
 * the live stream's twin from the controller's load to the zoom's call: the same load, the player in rdx,
 * the same zoom, the same distance to the code past it. A second copy of its stub judges it. */
#define HOWN_ACTIVATE 0x9fb737u /* mov rcx,[rax+0x3b8] up to the zoom's call: same in both builds */
#define HOWN_ACTIVATE_SIZE 0x20u
#define HOWN_ACTIVATE_SHA "5acf83fcee3468a162f1148a36827e2e0eaa96d07ec26dd3245a928d8613c817"
#define HOWN_ACTIVATE_SITE 0x9fb737u /* rdx = the key's player (mov rdx,[rbx] at 0x9fb724) */
#define HOWN_ACTIVATE_CALL 0x9fb752u /* call 0x71b0b0 (mov rcx,rdx before it) */
#define HOWN_ACTIVATE_PAST 0x9fb757u /* past the zoom's call: the scripts' signal */
#define HOWN_ACTIVATE_STUB 0x210u /* HOWN_STREAM_STUB_SIZE bytes */
/* The handler's, the stand-up's, slot 114's two camera loads, the live stream's, the cinematic key's. */
#define HOWN_TELE_SITES 6u
#define HOWN_TELE_OFF 4 /* gate.head_own's mode + 4: every site stays X4's (native_gate_head_own_teleport) */
