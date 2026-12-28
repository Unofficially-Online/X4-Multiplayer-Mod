/* Join part: X4's code as shipped and as it runs, the engine's globals, and the AI watch rows.
 * Included by session/join/join.h only. */

/* ---- Pins: X4's code as shipped, and as it runs ---- */

/* The functions the save and the side table rely on. The session's own modules patch inside several of them,
 * so the live bytes are not the pins at the save tick. Two checks instead:
 *   pristine  each range read from the executable file hashes to its pin; once per process, on the UI thread
 *   live      at the save and at the admission, every byte that differs from the file lies inside a hook of
 *             this gate (a call or jump with a 32-bit displacement into this gate's memory) or a data patch
 *             of ours
 * A refusal names its place: pins:<rva>, pins:file (the executable could not be read) or patch:<rva>. */
#define JOIN_IMAGE_SIZE 0x6fa9000u
typedef struct {
    unsigned rva, size;
    const char *sha;
} join_pin;
static const join_pin join_pin_table[] = {
        {0x9fe7a7, 40,
         "9c2e21b664b8abe8790d57211e7c3be0229791a1e22846e179731353d90c5d9b"}, /* the save's only call (UniverseFrameUpdate) */
        {JOIN_SAVE, 0x15b4, "b4befd8f2dfb9400c23b256b455591f78723fd3ab6d4d99220bf71f6ef142198"},
        {JOIN_SAVE_POSSIBLE, 0xff, "efdee4badfae42d36a47071a0b7736715f5b229130c4d84c339df51800e41a5d"},
        {0x106d250, 0x140e,
         "360cdc20473b7acde457f95c71540da76295a706b8e7509d9b8466a19e706018"}, /* AIDirector::Move */
        {0x10668b0, 153,
         "bb690671b43c8f40ebaf0bff539cf960d47c384ccdca73a964304ae1df2fd851"}, /* SetTimedWake */
        {0x10669c0, 0xb5, "ee0472216b11cfa19adbabf701c6147d6841e62850c6704ba0274b1e890c0a8f"}, /* ClearWake */
        {0x106f910, 0x67,
         "da5cdd3e66f63039820bd06f8bca198ad6bc7f02433361157f54f695af893c91"}, /* RequestWake */
        {JOIN_TREE_INSERT, 0x150, "369102d595edfaeca8559e98165bc2388e1255ac94bf53e2e285cf42eb25b407"},
        {JOIN_TREE_ERASE, 0x9b, "98acc37fb6f3a7e341940cee2fe4f639036d76d6cb7e2d5927cbe0d54b6fe558"},
        {0x1121f80, 0x18a,
         "1a73fd8bd775643c09f921a2b0e956b23ff8d934f524067466f34b93d3e2b8d1"}, /* MDScheduler_Update */
        /* the walking controller: its end, its copy, the maker of its body, the setter of its floor; X4's free
         * (pilot_join_modules/walk.h) */
        {0xd7cc30, 0x179, "ec71c20ce29b58773fb8a25c5a9ee09050ac255bf17684a753d68580a332e099"},
        {0xd66e30, 0x4ab, "d2f12504794a57a508e16224d4423786a4010a18a8c87df8abc283e199c4b5fb"},
        {0xd7cf00, 0x3dd, "1b5268dbe620fda76831a10c4237d282c9e8c8106c41bf771bb3e33ffa7c3fbd"},
        {PJOIN_WALK_FLOOR_SET, 0x31a, "bd6c2c4e3d02b24a2c26e3458e72831727259ff61a4ba17f06a5c669499e7c39"},
        {PJOIN_WALK_FREE, 0xc1, "f1df3f5407f75569a0f9e4ec6caf6f15195fe01a7a32846480ad8ac02ad93ec4"},
        {0x3e5680, 0x4b, "d1c44b3cdb0b0b7d967ad953737258f1d36b985105a4ce175ba2f201fb6bfe44"}, /* a hold less: spare_ships.h */
        {0x91d4f0, 0xf4, "d914c4e485bae806fd6988d890fe3c91841b259e9bad13849d529bf1f2a1498a"}, /* spare_ships.h */
        {0x1122ae0, 0x100,
         "9acbac02ca1639f3d78a4fd37f0f8638017d139af34120972e1fd763dc58b192"}, /* MDScheduler_Schedule */
        {0x115a6f0, 0x150, "d109575979f9971f9eca2a5cb0d5484a06fc9b05c11e2e488f6acf3fe5aebc79"}, /* heap pop */
        {0x1111a40, 0x389,
         "bde488a4463be31fa0a9d096c61c1b5922d2b1e3191a939bf11302905e688ee4"}, /* Cue_CreateInstance */
        {0x1115960, 0x2cc,
         "13f50df874238bf75f8b6ed321847b42ef380e507775f419843ede0aefc93439"}, /* Cue_ResumeAfterLoad */
        /* The layouts the keys read: the context list, a cue's created list and an instance's sub-cue
         * slots. */
        {0x10631b0, 0x1d8,
         "b5468455eb7534da2330706d124b3e70c1aedf137869208687e6686adfb2917d"}, /* AIScriptContext constructor */
        {0x1063410, 0x1dd,
         "eb81b4738530b6dff8707786035e1bde29f761691381b2ebcf9b92151ed4027e"}, /* its destructor */
        {0x111c290, 0x2c8,
         "5f9346c838fde113044bdca972ea8c18f13dadf33fb48dde50e69664ac5688d1"}, /* Cue_CheckConditions */
        {0x1113900, 0x64f,
         "2df542fc69291a980fcab15044f09a3458ce5bf9f1efed7ec79d5f34d4a63914"}, /* Cue_Destroy */
        {0x111dbb0, 0x181,
         "2936e25735e703b06b9563d494dfe8588e4865a14a87890b575d50e608a6ceb5"}, /* an instance's sub-cue instances */
        CUE_PATH_PIN_IMPORT, /* MD cue import */
        {0x111a260, 0x1163,
         "59e960f1280ec1c151182e97eba2c3c8f85e8945e4449aa2f1a4e3cce18f1632"}, /* MD cue export */
        /* The static cue path key's fields as the static cues' writers leave them
         * (determinism/scripts/md/cue_name.h CUE_PATH_PINS, which the modules' cue names check live). */
        CUE_PATH_PIN_XML, /* static cue from XML */
        CUE_PATH_PIN_COPY, /* library sub-cue copy */
        CUE_PATH_PIN_SECOND, /* MD import, second pass */
        CUE_PATH_PIN_SCRIPT_XML, /* MD script from XML */
        CUE_PATH_PIN_SCRIPT_SAVE, /* MD script from a save */
        /* The world side table: the pure transform getters whose vectors POSE carries, and the shield read
         * whose fields HEALTH carries (determinism/physics/shield_state.h). */
        {JOIN_POSE_GETTER_10, 0x25, "59916bde73b664f995fc0abd6ec35bd3a27996e03eed8b116f8575cde9c1df04"},
        {JOIN_POSE_GETTER_20, 0x2d, "d8d240c4c09c717cd26f198a3dc9917b96cb64649408cf4a0a93259604cbb193"},
        {JOIN_POSE_GETTER_LINEAR, 0x7f,
         "ae2fd9b00826875e9111523b94aa2226d5806eb97b4ae6bef5caa4d47c4777d6"}, /* form 3: its start transform +0x20..+0x5f */
        {JOIN_POSE_GETTER_LINEARV, 0x6a,
         "87749b1e0063ad5112d5f8fd4d2cbb2a9320908dd3cbe6f92493a7cf53f5b31c"}, /* form 3 (a linear velocity): +0x20..+0x5f too */
        {JOIN_POSE_GETTER_LINEARD, 0xe4,
         "f2bcfb54396a41b9e33766dc074482cdcf9cc99244d223b7aebf3ed87d553758"}, /* form 3 (a linear deceleration) */
        {JOIN_POSE_GETTER_TSPEED, 0xe3,
         "f0923ec3d09539484d32d3a0d65f9e69997eb7db104de80ff74ce818f6d52bf5"}, /* form 3 (a target speed) */
        {0x576b70, 0x8c,
         "420b5eabb71a39e1d2e95c95017d910a3a8bdffd9dce16298cfe5f3bfdf22159"}, /* PMOD: a processing module's update: due +0x390, then now + the interval */
        {JOIN_NEED_FILL, 0xa6,
         "d9adda9b0ad0720f4a9c52d65d4241f0125234b695247f151a84af4ba288c3b6"}, /* NEED: the container's resource needs (container, horizon, 1, 0) */
        {0x41ac7c, 0x27,
         "a91d58f056668d7465e097f6cd4e238e0a66b128007be0b9aff810d2c200f0f2"}, /* NEED: its caller's test of +0x931, the horizon, the map +0x940 */
        {0x422187, 0x39,
         "6c4028e86224372a3bae707937d4ee1d692e996aa4330015e7079e9d994e09ae"}, /* NEED: the map +0x940 made: 0x30 bytes, capacity 2, count 0 */
        {0x40d406, 0x3d,
         "94855a36d4fccc501b2980a9112fc09818554bfd6ff9739573c90fb0f095325b"}, /* ACCT: a deal is virtual when both sides' accounts (+0x700) are one */
        {JOIN_ACCT_RESOLVE, 0xb3,
         "7cb7fe44dd2e4c1730bcdf14b1cf9f67c8d600d4764d6a2762b92b41d302c2b0"}, /* ACCT: an account by its handle */
        {0x42dce0, 0x1f,
         "3c82ce892684c515967756b81cd37699d05fce74cd3ee2bd107d187a1290201b"}, /* DOOR: the doors' opening asks the byte +0x9c9 first */
        {0x417350, 0x1c,
         "7e9446fc5fb3d891d17c00c71ad41c264e24993741631976ac0562799771e5a0"}, /* DOOR: the set-up, once per container: the byte +0x9c9 */
        {0x3f5cf6, 0x18,
         "e57b44669981fcc2a515920902f1a1af77bfd64c7c07d7de7edaeb63f22fb25f"}, /* DOOR: set up or taken down as the container's state changes */
        {0x99a720, 0xed,
         "58b80a15cd07746aeb8e15c6b91230adeb30b3355fe80f58dc1b93b5c72925c3"}, /* DEFR: PostEventDeferred, {3, ID, event, time} on the list */
        {0x99ac47, 0x4e,
         "4020a3eea47b63416ac7660f0c742a5ff64c07a12978298fd9772ce456e5738b"}, /* DEFR: the drain takes the list whole */
        {0x99b189, 0x12,
         "e739cc87f11171071df5c4ab78e8f040fd6bf4aed248354bbf4636057a030094"}, /* DEFR: a post's event +0x20 and time +0x28 */
        {0x89eb51, 0x31,
         "3a9df728d43e18919407c24bbc14404049c7e23c16f0340302480353bcb3929c"}, /* DEFR: a flight's TradeCargoArrivedEvent */
        {0x89ed7b, 0x33,
         "f9e5d7f426c975058027edec1e3b6a876e167649950f4b4472c19afd238d44d3"}, /* DEFR: a flight's ReturnUnitEvent */
        {0x88fd06, 0x16,
         "d49a03b87edcc066d8cb331f20e56e6d66cf2a91cd3ad9714293061de8d1f66b"}, /* DEFR: a trade's vtable and parties */
        {0x40e84d, 0x2c,
         "f916eff1b81ed775d44f5700413ea76a1a11d9727d523fc9d77282bda312bd79"}, /* DEFR: an arrival finds its trade in the registry */
        {0x33d420, 0xb8,
         "60bad9f6942f799aad1afa992e6c3e114ddc9d404dda1d4a24481af443cd001f"}, /* DEFR: the registry's banks, groups and flags */
        {0x42de30, 0x5b,
         "f5422eca717f172fdf71daac9320593a027125d9c3d9c52e6df5925f78185543"}, /* DKEY: the door map's removal, its search */
        {0x42dedc, 0x66,
         "32d38007138ea880c1c224ea84bd102f002d4dac2d37a6055aa4609af7bdb793"}, /* DKEY: the erase, free and count */
        {0x6cfd2b, 0x15,
         "d50f5bf456e3dabe5e676e5443b632a88f1984fbd8b43d5ef42b1a44c97e4645"}, /* SPWN: a warp's yield from origin +0x18 */
        {0xedf64b, 0x1d,
         "73da07a4a93eff17b9de6a96a15bf28d73e4fbce61f6e602f4c7284ca6b2c65a"}, /* SPWN: the spawn sets the four fields */
        {0xeef181, 0x1e,
         "4dcf5573096139145cc6fbe4ac5a20ccdaf27bbbad4d3a933a438ce49aa2d360"}, /* SPWN: the load zeroes field and area */
        {0xeef2ad, 0x5d,
         "256f91d6b14898c63e77378cb402f9f14d18ef12fc5b4fc1ea0f5532411375d2"}, /* SPWN: the save writes region, persistent */
        {0x491965, 0x2e,
         "bf76181a9a2406b09a05bfbbd66366f42f277ca6b1daf24ce294bcd7c44d0836"}, /* REFP: the save writes a price / 100 */
        {0x490c60, 0x20,
         "c9ca1555ea3d235aa8af2a7262086d131cf387beded632d1af24dc8a2ac0e597"}, /* REFP: the load reads it * 100 */
        {0x4cbec0, 0x4c,
         "dfd6e3e124fcf0a8c926a24c1be0c76059a17f10d01c2c490f6f445619217055"}, /* DRON: the load reads the pending and user modes */
        {0x4cdaf3, 0x68,
         "d898e703ec099d8c372df9f7f477c3708ce4cd70a568bf85b498380a01b7d014"}, /* DRON: the save writes the current ones for them */
        {0x3f5d24, 0x12f,
         "56958ea267b0f589d9c77e4835d758a2634a4fbd498c76300e2e8de2502eb1ce"}, /* DOOR: the take-down the joiner mirrors */
        {0x79ddb0, 376, "3902e1ea32691f964ebafb2d5d930c34b96a6f4058ffe83de28df3cdc0504a21"},
        /* Version 3: NAV's layout as RefreshFromPathingState reads it, and WaitAndSwapBuffers, the only
         * writer of both selectors; ATTN's: SetAttention's level and the attention timer's due, past the
         * bytes other modules patch. */
        {0xea2a20, 537,
         "d301bea94b279ddce92ced403bafdd17a90ed2eb83c5cc5944cf2ae600fc4a4f"}, /* RefreshFromPathingState */
        /* native_gate_join_keep_stamps: the republication, the cache walk that calls it, the query. */
        {0x3d46b0, 0x3cc,
         "84f77bb26750e1f20ccb53d4bc8863a9aa18119da21e6d1648e4659fdedc7784"}, /* PropagateCacheFlags */
        {0x3d4a80, 0x6ff,
         "c8bd534299f639285476f5738e8674a4e14dec04d8004b792eadfa11d92ec91c"}, /* BuildCache */
        {0xea5a90, 0x7e9,
         "1d90a6295a8658de5d2ba9cf75b16d37cb74bfcc5f9a517eec08202c3f4dcfd4"}, /* GetTransformImpl */
        {0xeac170, 123,
         "8487d9a8922f92b790f68759933ac3011a10746f828a634ffc5fcb68ab24bd36"}, /* WaitAndSwapBuffers */
        {0x3d5660, 0x64,
         "8e948a0788bbacca91415cb51e228e73bc416c608d2398b07f05312fb19b56eb"}, /* SetAttention */
        {0x116a1f0, 0xf5,
         "e094b23d8f4910001c2f058a997727102fb6823fe38a8ae39c9e7fee07883ea8"}, /* SequenceControlUnit: a state entered (join_anis_restate) */
        {0x999ef0, 0xa8,
         "c2763f6b67b945333fd182b132c6bccc7f0fb9189298ea9179369e85b4d94d66"}, /* a listener off its source's events (the same) */
        {0xcb8c0, 0x65,
         "b2f9352e8770022e5f4f53684e661cddb5b653ecf1ef4987d5d94d27acc1dee9"}, /* a pointer appended to a small vector (a sequence's queue; join_anis_restate) */
        {0x116a4e0, 0x3a,
         "7abac26436d7c1538f1882d1732961c72bf80361e7536c4ec1d98e4d702dd252"}, /* SequenceControlUnit vtable +0x58: a waiting listener added (ANIL) */
        {0x116e130, 0x5c,
         "2f107538017d7aff9be0d11b6d249ff22070cd63b60339ce1eb2ca5455f19d41"}, /* CockpitStateListener's constructor (ANIL) */
        {0x116e5e0, 0x5c,
         "69da7f3e0449a84b115dc6b8351f61f3e486e825df606b0a2b42d32b63612630"}, /* DockingBayFenceStateListener's constructor (ANIL) */
        {0x116e9d0, 0x7b,
         "f6f82d135515e70de190c25f9a2e957d9dd68b392710d453da6efb483ff69395"}, /* DockDoorStateListener's constructor (capture/dock_doors.h) */
        {0x116e510, 0x5c,
         "b759555aee4b0dee0646fa947e47d838c83ec923c73cf47a4260029438eda25a"}, /* CockpitActivationStateListener's constructor (the same) */
        {0x116ea70, 0x9d,
         "7222b4a560d5b52df90f4ab15a94bb721feae064429197ac8bbf6fcde23f5d58"}, /* DockDoorStateListener, its state begins: the door's state +0x60 is 1 or 3 */
        {0x843810, 0x111,
         "fc442530461bd8deb047f1136990ef3cc97376540fd48dee59562c6dfeee1ec0"}, /* a zone reference taken: the table's node (ZREF) */
        {0x843930, 0x9e,
         "bca4560484aea022f018e743e61195d74595a3a70b53d98a86958f547f0c0a6c"}, /* a zone reference given back (ZREF) */
        {0x51bb90, 0xef,
         "9c81bb958eb4ae13a5ad69aa480e66d39e99c922f0eca66398578a42d0802546"}, /* Destructible::vfunc904: the two XPhys records' maker calls (rid_body_route's frames) */
        {0x6d1ff8, 180,
         "740c43de64e569c5d869023ebc90074b6a2d97e07590404c989698f488111b2e"}, /* the attention timer */
        /* Version 4: PATH's pathing manager as its own code keeps it (Run's wake, the load reset,
         * CreateAgent, RunPass, RemoveAgent, AssignAgentToBatch, a batch's push); REGION's field vector and
         * the damage field's pass. */
        {0xeabf00, 610,
         "ab33c0bdd8e30609ba6f21c60741387dcec42558efd38d3e7749185ef2d937ce"}, /* PathingManager::Run */
        {0xeac1f0, 399,
         "409c903c925c7aede481a550bb03366fa2f72edc6cfd4f761a423b6cdcae596a"}, /* its load reset */
        {0xeac530, 582, "7b02058e82f6d8acf92e189f5982eae449af06dc045fcb41be1d182ea374267c"}, /* CreateAgent */
        {0xeae3c0, 0x4a0,
         "920a0a0d1197d92359d52e994cc3fe5936cbc95ec8b6267ac98560adbdd677e2"}, /* RunPass to 0xeae860 */
        {0xeaeee0, 965, "80abfe30324640bc8b4df4c40109aa24dca2c8e06d2dbfe01df9e1e9bd5dcd27"}, /* RemoveAgent */
        {0xeaf2b0, 216,
         "c44bc6f94a518ef5613a518587617c01250558926488dac7a80f14a970039e11"}, /* AssignAgentToBatch */
        {0xf16880, 153,
         "766550e3932535daf39462a8745cfe37ce6100816fba549819158e95cf0fffb1"}, /* a batch's push */
        {0x767410, 477,
         "2881619c10d25c81e817fb6a142740b71fe32c99d4ec22ebd43c0a838a9a4ef7"}, /* U::Region::Move */
        {0xee16a0, 940,
         "9717109c4eaf193fe03575f6cf27297cca1600a766d94820327ead9bd275fc79"}, /* DamageField's pass */
        /* Version 5: FLIGHT's linear model as its own code keeps it: the Agent update, the model's step and
         * constructor, the leg spline's destructor, knots, segments and frees, and the allocator the joiner
         * calls. */
        {0xe8f250, 10613,
         "ae0d8b729a39a75f83b1c3d783585f587de1cc2e5eff846620f2f0c482504f52"}, /* the Agent update */
        {0xe848c0, 46,
         "ed0c1d6a7560bbadeea18ce0b32fe3ca943d8b2e6d3980e8230da9799470ad60"}, /* its type 3 predicate */
        {0xeb27c0, 5212,
         "7920e6e4ff99bf0d0c348eeab202b0a21f5e9d69c4005ba75d302eac7ea0c8a4"}, /* LinearFlightControlModel's step */
        {0xeb1a10, 735,
         "6692d3e753b9a9d481c7321f77aae910a1213c4826d562c21e0fdffdae64078d"}, /* its constructor */
        {0x173ab0, 132,
         "67f9f1a1f820bcf16fda4408b9c00fff86c5a36be81bf694068ed85f0326a44f"}, /* CompositeSpline<5>'s destructor */
        {0x31c430, 391, "94b7060e713882c16cf9e26c73bdb9c1ec4a91d6095b37038d6a948e002f55d2"}, /* its knots */
        {0x337280, 155,
         "d81cd46b07335a375e6ff448895c715c2a099b7ea5e012d0643c7fbe40160e02"}, /* the segment constructor */
        {0x31c3b0, 121,
         "05e7c4785bf8fcf6400013178fc6740ea514525f2dd620bebe6ba0a0f010b2b9"}, /* the segments' free */
        {0x96c40, 90,
         "5852fe2c1852fbfdc8b2d7146a92a52d62d864aa6f2c3ddc7a644fc0341118ef"}, /* the pairs' free */
        {0x974c0, 154,
         "d8b2ea6264b11514092183c7fb1feb553cd7510eb73bc48cc8e57e60ff3508df"}, /* the allocator */
        /* Version 7: ROUTE's waypoint entries as the engine keeps them: the waypoint follower, SetState, the
         * waypoint's copy, assignment and destructors, and the vector's clear, push_back and growth, which
         * the joiner rebuilds through. */
        {0xe8c380, 5290,
         "dc87fd5afeef267174e674d1aa60a25e803c6571822ecbc7f4aa91344fbe6f49"}, /* the waypoint follower */
        {0xeaf620, 49,
         "0d2c642e7809f6d293ce4b5bcaee47a8443e49fb4ab7c644df2b8f0a0f475e73"}, /* FlightControlModel::SetState */
        {0xeaa6f0, 109,
         "3585026bc4afdb07fa3d1af3488c353d92cf47ec4da0da825cdab13fb5c33c6d"}, /* FlightPoint copy constructor */
        {0xeaa980, 514,
         "852c64f8a3a26286d79d736f680c0d34ea571479e47d59deb60c017eaa7fabc0"}, /* its assignment */
        {0xeaa760, 532,
         "81929fcf527e7fd9d5e5a205ed338ab015a68cd1ff1b1ccf63b96d00d42857e7"}, /* its destructor body */
        {0xea9fa0, 119,
         "8a7b1a970ecadaf6d7084eab2e78f3092627f654fb702c9f3d7ea3131ad15f9e"}, /* its scalar destructor (vtable slot 0) */
        {0xf169e0, 97,
         "2eab285d2aa89fdd0ab61f4a50896ddb631cb8d2e31c26088049b6d1c8fae697"}, /* the vector's clear */
        {0xe89ed0, 64,
         "b7312b7b79cb534eb7027a6cc05ac040dcef8e828de0101bc9995c975390a39a"}, /* its push_back */
        {0xf23060, 372, "f13c17d0897d026e30d99c2b95cc9f6069c6219b625b77aede79b1c167fbfc47"}, /* its growth */
        {0xf29770, 215,
         "a1aee962e3113a15651978cfbb7cebac33656a20612e1c3ee44d1d1b217a11dc"}, /* the relocation */
        {0xf29690, 212,
         "e7064d1e8a8383c9964d84b536df2ffeb4b882e560ae4b23298b41539777de60"}, /* the relocation's tail */
        {0x93e910, 224,
         "f24d80c8c790d067d54fee24d7e7c144efc3374918f4165c14d383b3b04b0721"}, /* the old buffer's destroy and free */
        /* Version 8: PARAM's slots as the engine keeps them (the slot copy, the update's tail, the reset, the
         * parameter object's constructor); DOCK's controllers as the census reads them
         * (determinism/flight/dock.h). */
        {0xe84970, 339,
         "e7de06a26a4d967bd189b2635da0cee6f0b97eba01bc7c84a906ab248f65b9d1"}, /* the flight parameter slot copy */
        {0xe8f020, 557,
         "9e011538ae051f6bd3e6d97a6f9ca4d6c5134114eeba5e209c9d34dbafbaa7f9"}, /* the update's tail (the own copy's refresh) */
        {0x69ef40, 170,
         "913dc723b45c793c63fbf9a4930adfc09243896054e532b50dba26a78b930b8b"}, /* the slot reset */
        {0x153730, 396,
         "86960136fc20a5e424af084da994fb294e68890779b860b698219e6546dc6e84"}, /* the flight parameter object's constructor */
        {0xd6e810, 3856,
         "8912c157e4d54e76b1a72b830f2c08bd43c7e155c32577c8e30bd9d122c1cf75"}, /* the dock transform evaluator */
        {0xd6e150, 660,
         "e64ee51008d97447e33dc24ee6769f6e3a18af68d1f3c6ce597885f5ac54ee55"}, /* the undock transform evaluator */
        {0xd6fdf0, 2275,
         "22d737103007e0e041ec43fd33ba5714a01b80aecc676e52778cc1cff2678cea"}, /* the dock controller's reader */
        /* Version 9: STEER's model and behaviours as their own code keeps them: the step, SetState and the
         * behaviours' base constructors. Not pinned: the model's constructor and the behaviour factory, which
         * other modules patch; the classes are checked by vtable instead. */
        {0xec7200, 10109,
         "bff420d07fb655ff195560b395af5decc0ab5b2ecf9691481e578eb3282eb796"}, /* the steering model's step */
        {0xec5170, 817,
         "c85544125d12764df08c3c112d7a751fe184f63e122527bbf7e9fa85630ed08e"}, /* its SetState */
        {0xed1560, 609,
         "6e98eec2082a777e49b5daeb190c0468f6cd7659d2e56414b1b38cb5727b3370"}, /* DogfightBehaviour1's constructor */
        {0xed22e0, 501,
         "9c6d738c2ffa3756aa86198ecd53c73d3a6934ccfa683d68ce53b088db5d30e0"}, /* GainDistanceBehaviour's constructor */
        /* Version 10: SOLVER's object as the engine keeps it: the preparation the joiner calls, the
         * constructors and the core of its step. BULLET's census: the children walker, the zone's create, the
         * bullet's Move and its setup. */
        {0xe95fb0, 2048,
         "c72b49324fed4c46ad78a1b40c100ec7c710e9ae636e6f5cfe6ccd19d258e20d"}, /* the solver's preparation */
        {0xd47ac0, 1676,
         "b6ca142e4a9713bdd14f9f9676bdc1621b6185186d0aec7572d0cf7e014ca396"}, /* the solver's constructor */
        {0xd48150, 1304,
         "a09a28c2fd3af96b704f6e3a8abd3576a0a0b171585a3949578299ae932253d7"}, /* PathControl's */
        {0xd489a0, 559,
         "84313847d310d5f49166c6cf764b41eb0c8eb68eb445c37015ea532ba85d9992"}, /* LinControlA's */
        {0xd48bd0, 155, "d101e98f9a583fbcbabef0d916a5fd3ff4c4ea396f64fe6a4914b57b56abaf74"}, /* motion3's */
        {0xd48e60, 517,
         "661d555620ee1925943c15671c56ba532646b0aff399918a6ccee6e72f01d250"}, /* RotControlA's */
        {0xd49070, 571,
         "fc6441660bd9f3192e77882df6a06fe0f25a798bdd93b4f8996e0534b636d2a9"}, /* VelControl's */
        {0x1197970, 1635,
         "9c1b408beba4208821aa973fc2d1e729389872624a533e0105766e0cab09fe9b"}, /* the solver's core */
        {0x10c9910, 408,
         "c04ae79587b778da261dd7ff375943a080a2e40ce40b932b6663294f07ca982c"}, /* the children walker */
        {0x83b500, 159,
         "e1fc6990a8a63c8cc44476ef678b7ea8a1bb5e0275695a10d7da0f2118ceb54e"}, /* the zone's bullet create */
        {0xd4f090, 428,
         "1690c279aeac79136f9234dd4f6144e59e653bb06a3c6dc101d3b4b67b397a5f"}, /* the bullet's Move */
        {0xd50f30, 2726,
         "aea405f11901e0a3de8ff4a80837708e1a829cd2480296ca363243ecf469cec2"}, /* the bullet's setup */
        {0xced70, 184,
         "3209f7be0616de6d0ecc20ce3cfd82fd16d0524c09635d86995210598b0a5f36"}, /* ComponentRegistry::Find: BULLET walks its slots */
        /* Version 11: the Gravidar lookup the joiner calls for each unit, and the passive unit maker for the
         * units its scans have not made yet. */
        {0x10b2dc0, 181,
         "43ced4fa9f55c0b96d47b6f3252a10fe3fcf3c7d6b9d95042f242ff9d9671840"}, /* AI::Gravidar lookup */
        {0x10b2aa0, 555,
         "3a4635c46f9ca1a6aeb62d46cd02ceed6e7a9fa05b437e7cb80b3768928d3248"}, /* its passive unit maker */
        /* Version 12 JOBE: the job engine's update and the std::string assign the joiner calls. */
        {0xf0b870, 1337,
         "43e3076f45f0350110bb54bedb3673c60fcf9f2760332cb9bd8e4b00d70410ce"}, /* U::JobEngine::vfunc1 */
        {0x975a0, 266,
         "f5bb7819b2592ba6d7f6e097700da97dc4e357ea11ca89567919568d85df3e7d"}, /* std::string::assign(const char *, size_t) */
        /* Version 13 EVQT: the post the joiner calls for the session's events and the removal of its own of a
         * type. */
        {0x99a3f0, 807,
         "5ca12a5d17041238645af6d6028c718bb3714cc53e9dd6963769d51827087c0d"}, /* U::EventSource::PostEvent */
        {0x99a870, 543,
         "89f7a46ec199ad14ddf041c5b9ceefba36518a2e87fd3b1565c9f93efcde51b6"}, /* the removal of a source's pending events of a type */
        {0xf0b340, 846,
         "1fee6c342524cc824017ef281edc187327421134ac685329f9547dc2ce5aa5e2"}, /* JobEngine::Init (the joiner calls it with an empty filter) */
        /* Version 13 SRCS: the listener registration the joiner calls (with their .pdata fragments). */
        {0x999ae0, 0x265,
         "084258cbc58aec67bc26725e55bf8b8af8e2a3294900f6dda6cda4df102e6954"}, /* a source's vector of a type */
        {0x999120, 0x11b,
         "c4f267c8a2081d152d2742cc150477fdcf04a2e72aa46d46fcaf13f3dcb76b4c"}, /* the append (and the listener's entry) */
        {0x999ef0, 0xba,
         "f772f31784fdbe542b34a8fd0c32224e73484ef9c73fe763294f56ef9e7cc5ed"}, /* a listener dropped from a source */
        {0x99abe0, 0x86c,
         "aa0a4bd8af4a026a868b5ac1fc810def6f9f3e547cdc0b984cc945fc4f10ec3e"}, /* the pending listener changes */
        /* ATTK's list of a player's shooters: the three calls the joiner makes as X4 does. */
        {0xb31e0, 250,
         "58bbc23e192e54cd15b9fe09c57bbd832dd5a7c76869b8f7c3fe30a4778d22f8"}, /* a node for a map of number to time */
        {0x345640, 180,
         "95496d5b6c529b5bba53122b1e5ea48ef644c3d0daaaff45c522e3c705c37a51"}, /* a number's place in such a map */
        {0xb32e0, 330,
         "c99184f30576e70e6fb45c9a30770f58296bb49b398080d1f14f56dc604034f0"}}; /* the map's balance after a new node */
#define JOIN_PINS (sizeof(join_pin_table) / sizeof(*join_pin_table))
static unsigned char *join_pristine[JOIN_PINS];
/* The pinned ranges as they were at the arming, about 30 ticks before T: every module has installed its
 * patches by then, and those bytes are kept. */
static unsigned char *join_armed_bytes[JOIN_PINS];
static unsigned join_armed_kept;
static int join_pins_state; /* 0 unchecked, 1 the file's ranges are the pins, -1 not */
static char join_pins_why[24] = "-";
static unsigned join_patched; /* hooks of ours the last live check found */
static char join_patched_text[80] = "-";
static const WCHAR *join_exe_override; /* tests: the executable file to read instead of this process's */
/* A range of the executable file, through its own section table: a 9.00 RVA, read at the running build's. */
static int join_pristine_native(unsigned rva900, unsigned size, unsigned char *out) {
    const unsigned rva = (unsigned)x4_rva(rva900);
    WCHAR path[32768];
    const WCHAR *name = join_exe_override;
    if (!name) {
        DWORD n = GetModuleFileNameW(NULL, path, 32768);
        if (!n || n >= 32768) {
            return 0;
        }
        name = path;
    }
    HANDLE f = CreateFileW(name, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL,
                           NULL);
    if (f == INVALID_HANDLE_VALUE) {
        return 0;
    }
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    DWORD got = 0;
    int ok = 0;
    LARGE_INTEGER at;
    if (!ReadFile(f, &dos, sizeof(dos), &got, NULL) || got != sizeof(dos) ||
        dos.e_magic != IMAGE_DOS_SIGNATURE || dos.e_lfanew < 0 || dos.e_lfanew > 4096) {
        goto done;
    }
    at.QuadPart = dos.e_lfanew;
    if (!SetFilePointerEx(f, at, NULL, FILE_BEGIN) || !ReadFile(f, &nt, sizeof(nt), &got, NULL) ||
        got != sizeof(nt) || nt.Signature != IMAGE_NT_SIGNATURE ||
        nt.OptionalHeader.SizeOfImage != x4_builds[x4_build].image_size) {
        goto done;
    }
    at.QuadPart = dos.e_lfanew + (LONGLONG)offsetof(IMAGE_NT_HEADERS64, OptionalHeader) +
                  nt.FileHeader.SizeOfOptionalHeader;
    if (!SetFilePointerEx(f, at, NULL, FILE_BEGIN)) {
        goto done;
    }
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections && i < 96; i++) {
        IMAGE_SECTION_HEADER s;
        if (!ReadFile(f, &s, sizeof(s), &got, NULL) || got != sizeof(s)) {
            goto done;
        }
        if (rva < s.VirtualAddress || (uint64_t)rva + size > (uint64_t)s.VirtualAddress + s.SizeOfRawData) {
            continue;
        }
        at.QuadPart = (LONGLONG)s.PointerToRawData + (rva - s.VirtualAddress);
        ok = SetFilePointerEx(f, at, NULL, FILE_BEGIN) && ReadFile(f, out, size, &got, NULL) && got == size;
        break;
    }
done:
    CloseHandle(f);
    return ok;
}
static int (*join_pristine_read)(unsigned, unsigned, unsigned char *) = join_pristine_native;
/* This gate's memory: its DLL, or a private committed page outside X4's image; code: executable. */
static int join_ours_native(const unsigned char *p, int code) {
    HMODULE mine = NULL, there = NULL;
    MEMORY_BASIC_INFORMATION m;
    if (!p || (p >= image && p < X4P(JOIN_IMAGE_SIZE))) {
        return 0;
    }
    const DWORD flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    if (GetModuleHandleExW(flags, (LPCWSTR)(const void *)p, &there)) {
        return GetModuleHandleExW(flags, (LPCWSTR)(void *)join_ours_native, &mine) && there == mine;
    }
    if (!VirtualQuery(p, &m, sizeof(m)) || m.State != MEM_COMMIT || m.Type != MEM_PRIVATE) {
        return 0;
    }
    return !code ||
           (m.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY));
}
static int (*join_ours)(const unsigned char *, int) = join_ours_native;
__attribute__((unused)) static void join_pins_reset(void) { /* tests */
    for (unsigned i = 0; i < JOIN_PINS; i++) {
        free(join_pristine[i]);
        join_pristine[i] = NULL;
        free(join_armed_bytes[i]);
        join_armed_bytes[i] = NULL;
    }
    join_armed_kept = 0;
    join_pins_state = 0;
    snprintf(join_pins_why, sizeof(join_pins_why), "-");
    join_patched = 0;
    snprintf(join_patched_text, sizeof(join_patched_text), "-");
}
static int join_pins_pristine(void) {
    if (join_pins_state) {
        return join_pins_state > 0;
    }
    for (unsigned i = 0; i < JOIN_PINS; i++) {
        const join_pin *pin = &join_pin_table[i];
        char hex[65];
        if (!join_pristine[i] && !(join_pristine[i] = malloc(pin->size))) {
            snprintf(join_pins_why, sizeof(join_pins_why), "memory");
            join_pins_state = -1;
            return 0;
        }
        if (!join_pristine_read(pin->rva, pin->size, join_pristine[i])) {
            snprintf(join_pins_why, sizeof(join_pins_why), "file");
            join_pins_state = -1;
            return 0;
        }
        if (!digest_hex(join_pristine[i], pin->size, hex) ||
            strcmp(hex, x4_pin_sha(x4_rva(pin->rva), pin->size, pin->sha))) {
            snprintf(join_pins_why, sizeof(join_pins_why), "%x", pin->rva);
            join_pins_state = -1;
            return 0;
        }
    }
    join_pins_state = 1;
    return 1;
}
/* A hook of ours over image offset at: its first byte and its end. */
static int join_hook_at(unsigned at, unsigned *start, unsigned *end) {
    for (unsigned back = 0; back < 6 && back <= at; back++) {
        unsigned s = at - back;
        const unsigned char *p = X4P(s);
        int32_t rel;
        if ((p[0] == 0xe8 || p[0] == 0xe9) && back < 5) {
            memcpy(&rel, p + 1, 4);
            if (join_ours((const unsigned char *)((uintptr_t)p + 5 + (intptr_t)rel), 1)) {
                *start = s;
                *end = s + 5;
                return 1;
            }
        }
        if (p[0] == 0xff && (p[1] == 0x15 || p[1] == 0x25)) {
            const unsigned char *slot, *target = NULL;
            memcpy(&rel, p + 2, 4);
            slot = (const unsigned char *)((uintptr_t)p + 6 + (intptr_t)rel);
            if (join_ours(slot, 0) && read_local(slot, &target, 8) && join_ours(target, 1)) {
                *start = s;
                *end = s + 6;
                return 1;
            }
        }
    }
    return 0;
}
/* Our data patches, not jumps or calls: a byte inside one is ours while its module reports it installed and
 * the live window holds exactly what the module wrote (determinism/navigation/travel_snapshot.h's rewrites in
 * the Agent update). */
static int join_data_patch_at(unsigned at, unsigned *start, unsigned *end) {
    if (tsnap_read_installed && at >= TSNAP_READ_WORD && at < TSNAP_READ_WORD + 8u &&
        !memcmp(X4P(TSNAP_READ_WORD), &tsnap_read_patched, 8)) {
        *start = TSNAP_READ_WORD;
        *end = TSNAP_READ_WORD + 8u;
        return 1;
    }
    static const unsigned lea[2] = {TSNAP_LEA_A, TSNAP_LEA_B};
    for (unsigned i = 0; i < 2; i++) {
        if (tsnap_lea_installed[i] && at >= lea[i] && at < lea[i] + 16u &&
            !memcmp(X4P(lea[i]), &tsnap_lea_patched[i], 16)) {
            *start = lea[i];
            *end = lea[i] + 16u;
            return 1;
        }
    }
    return 0;
}
/* The live pinned ranges at the arming (join_arm): what our modules had patched by then. 0 when memory
 * fails. */
static int join_pins_baseline(void) {
    for (unsigned i = 0; i < JOIN_PINS; i++) {
        const join_pin *pin = &join_pin_table[i];
        if (!join_armed_bytes[i] && !(join_armed_bytes[i] = malloc(pin->size))) {
            return 0;
        }
        memcpy(join_armed_bytes[i], X4P(pin->rva), pin->size);
    }
    return 1;
}
/* Both checks; why = pins:<rva>, pins:file or patch:<rva> on a refusal. */
static int join_pins_check(char *why, size_t capacity) {
    if (!join_pins_pristine()) {
        snprintf(why, capacity, "pins:%s", join_pins_why);
        return 0;
    }
    unsigned found = 0;
    size_t used = 0;
    char text[sizeof(join_patched_text)];
    text[0] = 0;
    join_armed_kept = 0;
    for (unsigned i = 0; i < JOIN_PINS; i++) {
        const join_pin *pin = &join_pin_table[i];
        for (unsigned off = 0; off < pin->size;) {
            unsigned at = pin->rva + off, start = 0, end = 0;
            const unsigned char now =
                    X4P(pin->rva)[off]; /* the range as read from the file: from the pin's own start */
            if (now == join_pristine[i][off]) {
                ++off;
                continue;
            }
            /* Unchanged since the arming: a patch of ours installed before it, kept and counted. */
            if (join_armed_bytes[i] && now == join_armed_bytes[i][off]) {
                ++join_armed_kept;
                ++off;
                continue;
            }
            if (!(join_hook_at(at, &start, &end) || join_data_patch_at(at, &start, &end)) || end <= at) {
                snprintf(why, capacity, "patch:%x", at);
                return 0;
            }
            int n = snprintf(text + used, sizeof(text) - used, "%s%x", found ? "," : "", start);
            if (n > 0 && used + (size_t)n < sizeof(text)) {
                used += (size_t)n;
            }
            ++found;
            off = end - pin->rva;
        }
    }
    join_patched = found;
    snprintf(join_patched_text, sizeof(join_patched_text), "%s", found ? text : "-");
    return 1;
}

/* ---- The engine's globals ---- */

static join_engine join_engine_native(void) {
    join_engine e;
    memset(&e, 0, sizeof(e));
    e.director = *(unsigned char **)(X4P(JOIN_AI_DIRECTOR));
    e.scheduler = *(unsigned char **)(X4P(JOIN_MD_SCHEDULER));
    e.md_seq = (uint32_t *)(X4P(JOIN_MD_SEQ));
    e.ctx_vtable = (uintptr_t)(X4P(JOIN_CTX_VTABLE));
    e.cue_vtable = (uintptr_t)(X4P(JOIN_CUE_VTABLE));
    e.ctx_head = (uintptr_t)(X4P(JOIN_CTX_LIST));
    e.ctx_tail = (uintptr_t)(X4P(JOIN_CTX_TAIL));
    e.insert = (join_tree_insert_fn)(X4P(JOIN_TREE_INSERT));
    e.erase = (join_tree_erase_fn)(X4P(JOIN_TREE_ERASE));
    return e;
}
static join_engine (*join_engine_get)(void) = join_engine_native;
static join_engine join_lstn_engine(void) {
    return join_engine_get();
}
