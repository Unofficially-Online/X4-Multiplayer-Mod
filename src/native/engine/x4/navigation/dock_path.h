/* Agent steering behaviours and waypoint requests before the pathing pass. */
#define PDOCK_STEER 0x2c4e9c8u          /* U::Path::SteeringFlightControlModel */
#define PDOCK_MODEL 0xf10u              /* Agent: its flight model */
#define PDOCK_ACTIVE 0x70u              /* model: the active behaviour */
#define PDOCK_DEFAULT 0x78u             /* model: the default behaviour */
#define PDOCK_WAYPOINTS 0x6a8u /* Agent: its waypoints {begin, end}; the follower flies the first */
/* Agent: the pending waypoints {begin, end}, taken over by its next full update */
#define PDOCK_PENDING 0x6c0u
#define PDOCK_WP_SIZE 0x90u /* a waypoint */
#define PDOCK_WP_TYPE 0x60u /* waypoint: the behaviour type the follower asks for (int) */
#define PDOCK_WP_SCAN 16u /* waypoints read per vector */
static const uint32_t pdock_classes[4] = {0x2c4e0b0u, 0x2c4d850u, 0x2c4dff0u, 0x2c4df30u};
static const int32_t pdock_types[4] = {
        0xc, 0xd, 0x32, 0x33}; /* the factory's types of those four classes (its case = type - 1) */
typedef struct {
    uint32_t vt;
    uint64_t dock;
    uint32_t path, slot, p28, p2c, p90, fx, fy, fz;
    unsigned char phase, ok;
} pdock_fields;
/* The agent's Steering model (NULL: none or another model). */
static unsigned char *pdock_model(const unsigned char *agent) {
    unsigned char *model = NULL;
    uintptr_t vt = 0;
    if (!agent || !read_local(agent + PDOCK_MODEL, &model, 8) || !model || !read_local(model, &vt, 8) ||
        vt != (uintptr_t)X4P(PDOCK_STEER)) {
        return NULL;
    }
    return model;
}
/* Only an active undock path on this ship's own steering agent counts during a controller handoff. */
static int pdock_undocking(const unsigned char *ship, const unsigned char *controller) {
    const unsigned char *agent = NULL, *owner = NULL, *behaviour = NULL;
    uintptr_t vt = 0;
    if (!read_local(controller + 0x40, &agent, 8) || !agent || !read_local(agent + 0xef0, &owner, 8) ||
        owner != ship) {
        return 0;
    }
    const unsigned char *model = pdock_model(agent);
    return model && read_local(model + PDOCK_ACTIVE, &behaviour, 8) && behaviour &&
           read_local(behaviour, &vt, 8) &&
           (vt == (uintptr_t)X4P(pdock_classes[0]) || vt == (uintptr_t)X4P(pdock_classes[3]));
}
/* A Steering model's dock or undock behaviour, active or default (NULL: none). Reads the model's two
 * behaviours only. */
static unsigned char *pdock_model_behaviour(const unsigned char *model) {
    unsigned char *beh = NULL;
    uintptr_t vt = 0;
    if (!model) {
        return NULL;
    }
    for (unsigned s = 0; s < 2; s++) {
        if (!read_local(model + (s ? PDOCK_DEFAULT : PDOCK_ACTIVE), &beh, 8) || !beh ||
            !read_local(beh, &vt, 8)) {
            continue;
        }
        for (unsigned c = 0; c < 4; c++) {
            if (vt == (uintptr_t)X4P(pdock_classes[c])) {
                return beh;
            }
        }
    }
    return NULL;
}
/* The behaviour of a dock path agent (NULL: none). */
static unsigned char *pdock_behaviour(const unsigned char *agent) {
    return pdock_model_behaviour(pdock_model(agent));
}
/* 1: one of the first PDOCK_WP_SCAN entries of the agent's waypoints or pending waypoints asks for a dock
 * or undock behaviour. */
static int pdock_asked(const unsigned char *agent) {
    for (unsigned v = 0; v < 2; v++) {
        const unsigned char *at = NULL, *end = NULL;
        const unsigned field = v ? PDOCK_PENDING : PDOCK_WAYPOINTS;
        if (!read_local(agent + field, &at, 8) || !read_local(agent + field + 8, &end, 8) || !at ||
            end <= at) {
            continue;
        }
        for (unsigned n = 0; n < PDOCK_WP_SCAN && (size_t)(end - at) >= PDOCK_WP_SIZE;
             n++, at += PDOCK_WP_SIZE) {
            int32_t type = 0;
            if (!read_local(at + PDOCK_WP_TYPE, &type, 4)) {
                break;
            }
            for (unsigned c = 0; c < 4; c++) {
                if (type == pdock_types[c]) {
                    return 1;
                }
            }
        }
    }
    return 0;
}
/* Check the waypoint type, pending waypoint exchange and behaviour factory before enabling. */
static int pdock_pins(void) {
    return hash_ok(X4P(0xe8d7b7), 0x25, "33c6462e4bb484b65bd46b961eaeb63367881aa4ce5a9db2d091328495bc1a7b") &&
           hash_ok(X4P(0xe8fc51), 0x33, "c2001c51e2caa9d8d2cefbad0a03f08ff4d18ece292e4a9d8f3ea29f106f7e86") &&
           hash_ok(X4P(0xec54c9), 0xe, "637eafafb9f71e5bde4b4d98769c704f9d3e8b710dd92f317acad9591dd0dda0");
}
static void pdock_read(const unsigned char *beh, pdock_fields *f) {
    memset(f, 0, sizeof(*f));
    uintptr_t vt = 0;
    if (!beh || !read_local(beh, &vt, 8)) {
        return;
    }
    f->vt = (uint32_t)X4R((const void *)vt);
    f->ok = read_local(beh + 0x18, &f->dock, 8) && read_local(beh + 0x20, &f->path, 4) &&
            read_local(beh + 0x24, &f->slot, 4) && read_local(beh + 0x28, &f->p28, 4) &&
            read_local(beh + 0x2c, &f->p2c, 4) && read_local(beh + 0x50, &f->fx, 4) &&
            read_local(beh + 0x54, &f->fy, 4) && read_local(beh + 0x58, &f->fz, 4) &&
            read_local(beh + 0x90, &f->p90, 4);
    if (f->vt == pdock_classes[0]) {
        f->ok = f->ok && read_local(beh + 0xd0, &f->phase, 1); /* UndockPathBehaviour's phase byte */
    }
}
