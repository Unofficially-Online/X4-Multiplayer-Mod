/* The mesh of an object's rooms, asked for as X4 asks when the object comes near a player: the object notes
 * that it asked, and its ID goes into the wanted set of AI::NavMeshCache and among the waiting ones
 * (READING). An object without rooms asks for nothing. Used by session/join/join/mesh_requests.h. */

/* X4's function (object, priority: 0 the player's own rooms, 3 the last); its first 16 bytes' SHA-256. */
#define RMESH_ASK 0x75b3d0u
#define RMESH_ASK_SHA "79de24d6ff4bf7df06c97d8f5aad0e0806ce086b4e19ba72dfcb5384214eedfc"
#define RMESH_LAST 3u
typedef uint64_t (*rmesh_ask_fn)(unsigned char *object, uint32_t priority);
static rmesh_ask_fn rmesh_ask_x4; /* as it is in the running X4, once it is known, or as a test has it */

/* Ask for the mesh of this object's rooms; 0: this X4's function is not the one known. */
static int rmesh_ask(unsigned char *object) {
    if (!rmesh_ask_x4) {
        if (!hash_ok(X4P(RMESH_ASK), 16, RMESH_ASK_SHA)) {
            return 0;
        }
        rmesh_ask_x4 = (rmesh_ask_fn)(void *)X4P(RMESH_ASK);
    }
    (void)rmesh_ask_x4(object, RMESH_LAST);
    return 1;
}
