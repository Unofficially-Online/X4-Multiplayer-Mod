/* UI build, part: the arguments of one claimed call, walked
 * by the check pass and built by the run. */

/* ---- The arguments of a claimed call ---- */

/* presentation/ui/menus/ui_construct.h: a plan record into uicons_rx_plan. */
static int uicons_gplan(uibuild_reader *r);
/* The arguments of one claimed call (the check pass walks them, the run builds them): 1, 0 (skip: *gone), -1
 * stop. */
static int uibuild_decode(const uibuild_claim *c, uibuild_reader *r, unsigned record,
                          uint64_t a[UIBUILD_ARGS], uint32_t *float_bits, int *gone) {
    static __attribute__((aligned(16))) unsigned char hidden[64];
    unsigned arrays_seen = 0; /* W/w: the n slots a count was set in */
    for (unsigned i = 0; c->spec[i] && !r->why; i++) {
        switch (c->spec[i]) {
            case 'h':
                a[i] = (uint64_t)(uintptr_t)hidden;
                memset(hidden, 0, sizeof(hidden));
                break;
            case 'Q':
                uicons_gplan(r);
                a[i] = 0;
                break; /* the plan is uicons_rx_plan (the run), the holomap stays this client's */
            case 'k':
                a[i] = 0;
                break;
            case 'n':
                break; /* set by the array in front of it */
            case 'I':
            case 'i':
            case 'B':
            case 't':
                if (uibuild_gcomponent(r, record, &a[i], gone) < 0) {
                    return -1;
                }
                break;
            case 'U':
            case 'u':
                a[i] = uibuild_g64(r);
                break;
            case 'K': {
                const unsigned byte = uibuild_g8(r), list = byte & ~UIBUILD_TASK_MARKED;
                const uint32_t index = uibuild_g32(r),
                               mark = (byte & UIBUILD_TASK_MARKED) ? uibuild_g32(r) : 0;
                if (!r->why && (list >= UIBUILD_TASK_LISTS || ((byte & UIBUILD_TASK_MARKED) && !mark))) {
                    r->why = "task";
                }
                if (!r->why && r->run) {
                    /* marked: only a task with its mark, never the place's other task (gone) */
                    a[i] = !a[0]  ? 0
                           : mark ? uibuild_task_pick(uirep_component(a[0]), list, index, mark)
                                  : uibuild_task_at(uirep_component(a[0]), list, index);
                    if (!a[i] && !*gone) {
                        *gone = 1;
                    }
                }
                break;
            }
            case 'b':
                a[i] = uibuild_g8(r);
                break;
            case 's':
                a[i] = (uint64_t)(uintptr_t)uibuild_gstring(r, 0);
                break;
            case 'z':
                a[i] = (uint64_t)(uintptr_t)uibuild_gstring(r, 1);
                break;
            case 'f':
                *float_bits = uibuild_g32(r);
                a[i] = *float_bits;
                break;
            case 'F':
                a[i] = uibuild_g32(r);
                break;
            case 'P': {
                void *p = uibuild_alloc(r, 24);
                uibuild_gbytes(r, r->run ? p : NULL, 24);
                a[i] = (uint64_t)(uintptr_t)p;
                break;
            }
            case 'C': {
                void *p = uibuild_alloc(r, 12);
                uibuild_gbytes(r, r->run ? p : NULL, 12);
                a[i] = (uint64_t)(uintptr_t)p;
                break;
            }
            case 'L': {
                uibuild_loadout2 *l = uibuild_alloc(r, sizeof(*l)), tmp;
                memset(&tmp, 0, sizeof(tmp));
                tmp.weapons = uibuild_gmacro2(r, &tmp.nweapons);
                tmp.turrets = uibuild_gmacro2(r, &tmp.nturrets);
                tmp.shields = uibuild_gmacro2(r, &tmp.nshields);
                tmp.engines = uibuild_gmacro2(r, &tmp.nengines);
                tmp.turretgroups = uibuild_ggroup2(r, &tmp.nturretgroups);
                tmp.shieldgroups = uibuild_ggroup2(r, &tmp.nshieldgroups);
                tmp.ammo = uibuild_gammo(r, &tmp.nammo);
                tmp.units = uibuild_gammo(r, &tmp.nunits);
                tmp.nsoftware = uibuild_g16(r);
                tmp.software =
                        tmp.nsoftware ? uibuild_alloc(r, sizeof(uibuild_software) * tmp.nsoftware) : NULL;
                for (unsigned e = 0; e < tmp.nsoftware && !r->why; e++) {
                    const char *ware = uibuild_gstring(r, 1);
                    if (r->run && tmp.software) {
                        tmp.software[e].ware = ware;
                    }
                }
                tmp.thruster.macro = uibuild_gstring(r, 1);
                tmp.thruster.optional = (unsigned char)uibuild_g8(r);
                tmp.ncrew = uibuild_g16(r);
                tmp.crew = tmp.ncrew ? uibuild_alloc(r, sizeof(uibuild_crewdata) * tmp.ncrew) : NULL;
                for (unsigned e = 0; e < tmp.ncrew && !r->why; e++) {
                    uibuild_crewdata d;
                    memset(&d, 0, sizeof(d));
                    d.role = uibuild_gstring(r, 1);
                    d.count = uibuild_g32(r);
                    d.optional = (unsigned char)uibuild_g8(r);
                    if (r->run && tmp.crew) {
                        tmp.crew[e] = d;
                    }
                }
                tmp.hascrewexperience = (unsigned char)uibuild_g8(r);
                if (!r->run) {
                    tmp.software = NULL;
                    tmp.crew = NULL;
                }
                if (r->run && l) {
                    *l = tmp;
                }
                a[i] = (uint64_t)(uintptr_t)l;
                break;
            }
            case 'T': {
                uibuild_xferinfo2 *t = uibuild_alloc(r, sizeof(*t)), tmp;
                memset(&tmp, 0, sizeof(tmp));
                tmp.removed = uibuild_gxfer2(r, &tmp.nremoved);
                tmp.added = uibuild_gxfer2(r, &tmp.nadded);
                tmp.transferred = uibuild_gxfer2(r, &tmp.ntransferred);
                if (r->run && t) {
                    *t = tmp;
                }
                a[i] = (uint64_t)(uintptr_t)t;
                break;
            }
            case 'X': {
                unsigned present = uibuild_g8(r);
                if (r->why || !present) {
                    if (present > 1) {
                        r->why = "tag";
                    }
                    a[i] = 0;
                    break;
                }
                uibuild_task6info *x = uibuild_alloc(r, sizeof(*x)), tmp;
                memset(&tmp, 0, sizeof(tmp));
                tmp.blacklists = uibuild_gtypeids(r, &tmp.nblacklists);
                tmp.fightrules = uibuild_gtypeids(r, &tmp.nfightrules);
                tmp.paint = uibuild_gstring(r, 1);
                if (r->run && x) {
                    *x = tmp;
                }
                a[i] = (uint64_t)(uintptr_t)x;
                break;
            }
            case 'G': {
                uibuild_actor *g = uibuild_alloc(r, sizeof(*g)), tmp;
                memset(&tmp, 0, sizeof(tmp));
                if (uibuild_gcomponent(r, record, &tmp.entity, gone) < 0 ||
                    uibuild_gcomponent(r, record, &tmp.personcontrollable, gone) < 0) {
                    return -1;
                }
                tmp.seed = uibuild_g64(r);
                if (r->run && g) {
                    *g = tmp;
                }
                a[i] = (uint64_t)(uintptr_t)g;
                break;
            }
            case 'N': {
                unsigned n = uibuild_g16(r);
                uint64_t *seeds = n ? uibuild_alloc(r, 8 * n) : NULL;
                if (n > UIBUILD_ARRAY_MAX && !r->why) {
                    r->why = "array";
                }
                for (unsigned e = 0; e < n && !r->why; e++) {
                    uint64_t s = uibuild_g64(r);
                    if (r->run && seeds) {
                        seeds[e] = s;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)(r->run ? seeds : NULL);
                if (c->spec[i + 1] == 'n') {
                    a[i + 1] = n;
                } else if (!r->why) {
                    r->why = "spec";
                }
                break;
            }
            case 'R': {
                unsigned n = uibuild_g16(r);
                uibuild_xfer *x = n ? uibuild_alloc(r, sizeof(*x) * n) : NULL;
                if (n > UIBUILD_ARRAY_MAX && !r->why) {
                    r->why = "array";
                }
                for (unsigned e = 0; e < n && !r->why; e++) {
                    uibuild_xfer d;
                    memset(&d, 0, sizeof(d));
                    d.role = uibuild_gstring(r, 1);
                    d.seed = uibuild_g64(r);
                    d.amount = uibuild_g32(r);
                    if (r->run && x) {
                        x[e] = d;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)(r->run ? x : NULL);
                if (c->spec[i + 1] == 'n') {
                    a[i + 1] = n;
                } else if (!r->why) {
                    r->why = "spec";
                }
                break;
            }
            case 'W':
            case 'w': { /* the spec's next n takes the count; every array before it must have the same */
                const char *at = strchr(c->spec + i, 'n');
                unsigned n = uibuild_g16(r);
                uint32_t *v = n ? uibuild_alloc(r, 4 * n) : NULL;
                if (!at && !r->why) {
                    r->why = "spec";
                }
                if (n > UIBUILD_ARRAY_MAX && !r->why) {
                    r->why = "array";
                }
                for (unsigned e = 0; e < n && !r->why; e++) {
                    uint32_t x = uibuild_g32(r);
                    if (r->run && v) {
                        v[e] = x;
                    }
                }
                if (!r->why) {
                    const unsigned k = (unsigned)(at - c->spec);
                    if (arrays_seen & (1u << k)) {
                        if (a[k] != n) {
                            r->why = "array";
                        }
                    } else {
                        a[k] = n;
                        arrays_seen |= 1u << k;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)(r->run ? v : NULL);
                break;
            }
            default:
                r->why = "spec";
                break;
        }
    }
    return r->why ? -1 : 1;
}
