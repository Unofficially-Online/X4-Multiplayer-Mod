/* Join part: the people who walk at T. Included by session/join/join.h only. */

/* A person near a player walks as an agent of X4's crowd (Detour) in the room's nav helper, through a
 * U::CrowdAgentController. No save and no package holds the agent, and the joiner's room has no crowd before
 * its first step: the session's walker went on at T+1, the joiner's stood still. The save is asked for again
 * while someone walks (path_questions.h counts the asks). A walker moves only with an active agent that has
 * a target (0x5732d0), so those are counted, in every room of the AI::NavMeshCache. */
#define JOIN_WALKER_CACHE_LOCK 0xa0u
/* helpers by object: root +8; a node's children +8 and +0x10, its helper +0x28 */
#define JOIN_WALKER_CACHE_MAP 0xd0u
#define JOIN_WALKER_HELPER_CROWD 0x10u /* {int agents; agent *} */
#define JOIN_WALKER_AGENT_SIZE 0x270u  /* dtCrowdAgent: active +0, its target's state +0x250 (0 none) */
#define JOIN_WALKER_AGENT_TARGET 0x250u
#define JOIN_WALKER_AGENTS_MAX 4096
#define JOIN_WALKER_ROOMS_MAX 65536u
static const unsigned char *join_walker_cache_test; /* tests: the cache in place of X4's */

static uint32_t join_walkers_room(const unsigned char *helper) {
    const unsigned char *crowd = NULL, *agents = NULL;
    int32_t count = 0;
    uint32_t walking = 0;
    if (!helper || !join_read(helper + JOIN_WALKER_HELPER_CROWD, &crowd, 8) || !crowd ||
        !join_read(crowd, &count, 4) || !join_read(crowd + 8, &agents, 8) || !agents || count < 0 ||
        count > JOIN_WALKER_AGENTS_MAX) {
        return 0;
    }
    for (int32_t i = 0; i < count; i++) {
        const unsigned char *agent = agents + (size_t)i * JOIN_WALKER_AGENT_SIZE;
        unsigned char active = 0, target = 0;
        walking += join_read(agent, &active, 1) && active &&
                   join_read(agent + JOIN_WALKER_AGENT_TARGET, &target, 1) && target;
    }
    return walking;
}
static uint32_t join_walkers(void) {
    const unsigned char *cache = join_walker_cache_test, *stack[128];
    unsigned depth = 0;
    uint32_t walking = 0;
    if (!cache && (!join_read(X4P(X4_RVA_NAV_MESH_CACHE_INSTANCE), &cache, 8) || !cache)) {
        return 0;
    }
    /* X4's own lookups take the lock: its mesh thread adds rooms */
    CRITICAL_SECTION *lock =
            join_walker_cache_test ? NULL : (CRITICAL_SECTION *)(void *)(cache + JOIN_WALKER_CACHE_LOCK);
    if (lock) {
        EnterCriticalSection(lock);
    }
    const unsigned char *node = NULL;
    if (join_read(cache + JOIN_WALKER_CACHE_MAP + 8, &node, 8) && node) {
        stack[depth++] = node;
    }
    for (uint32_t seen = 0; depth && seen < JOIN_WALKER_ROOMS_MAX; seen++) {
        const unsigned char *child[2] = {NULL, NULL}, *helper = NULL;
        node = stack[--depth];
        if (!join_read(node + 8, child, sizeof(child)) || !join_read(node + 0x28, &helper, 8)) {
            continue;
        }
        walking += join_walkers_room(helper);
        for (unsigned k = 0; k < 2; k++) {
            if (child[k] && depth < sizeof(stack) / sizeof(stack[0])) {
                stack[depth++] = child[k];
            }
        }
    }
    if (lock) {
        LeaveCriticalSection(lock);
    }
    return walking;
}
