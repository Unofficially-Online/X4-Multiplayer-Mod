#ifndef OWN_SNAP_DRIVES_OF_H
#define OWN_SNAP_DRIVES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What the engines of an owned sector's ships do ----
 * Boost and travel are the engine's own state, and a ship's flight parameters are worked out from it anew when it crosses
 * into another sector. The sections say what the ship is doing, not that: a ship its owner had in travel left with 2,292 m/s
 * there and with 24 m/s on the PC that had never started its travel. So with a ship that crosses, and with what a turn tells,
 * go its engines, and the moments of what waits in X4's own queues, of which only the owner has the right ones: when a travel
 * begins after its charge, when an engine's boost is over (without that it never was), and when X4 next works the ship's
 * parameters out anew: every 8 to 10 s, drawn from the step of the last time, so two PCs that are once apart stay so, and
 * the ship's speed with them. Its weapons go, too: a ship's update draws from the shared word when a weapon's next mode
 * update is due, and that moment stands still where nobody updates the ship. It changes every second or two, so a turn tells
 * the weapons only when it hands the sector over. With that moment go when the weapon last shot, what is left in its magazine
 * and whether a turret is out: no section has them, and a launcher with another magazine launches in another step, with
 * another runtime ID (MEASURED in the two saves of q65-first, 138 sectors with an owner: 16 magazines, 34 last shots, 276
 * turrets). Whether a turret is folded out goes with them, too: X4 folds it out with the ship's next mode update, so on a PC
 * where nobody updates the ship it stays as it was (MEASURED in the two saves of s77-first: 134 guns of 41 ships, all in
 * sectors with an owner). And so does what a weapon is set to (attack, defend, tow ...): a pilot's script sets it where the
 * ship is worked out, and every fight script asks for it. And whether it can shoot at all: a ship that begins or ends a tow
 * takes up or lays up the gun that tows, and a gun that is laid up has no reach. MEASURED 12 times in 11 games of kits 0511
 * to 0514 (near14-jump 3,026 one of them): a fight script, which every PC runs, was told another reach on each, the same two
 * answers every time. INFERENCE from their sums: 4,364 m, that of the beam a tug tows with, and 0; the script flies and turns
 * by that number. READING: a tow that began and ended between two turns nobody else hears of, so there the gun stayed taken
 * up. Whom it aims at goes with it as well, how it is turned, and from which barrel it shoots next (aims_of.h), and how hot it
 * is (heats_of.h). A ship's next refresh changes, too, while the ship lies still: alone
 * it is no reason for a turn to tell the ship. It goes with every ship a turn tells, and with all of them when the sector is
 * handed over. One the owner has had between that turn's reading and its taking in is told to nobody: every PC plans the next
 * one of each ship anew in the step of the hand-over (perf/sector_owner/zones.rs, `handed`).
 * A crate or a part that drifts has its record among them, too (drifts_of.h), and so has the last attack on an object
 * (hits_of.h), and what keeps a ship from travelling (halts_of.h), what a ship tows and when a wreck goes (tows_of.h), and
 * how a ship flies that nobody steers (glides_of.h), and how much room a station takes up (boxes_of.h). With a ship goes what it has left for its boost and its travel drive
 * (stores_of.h).
 * In a crossing the list rides behind the package, in a turn it is the piece's last part. Included by own_snap.h. */
typedef struct {
    uint64_t key;
    double from, until;       /* an engine: when its boost began and ended; -1: never. A ship: until is its next refresh. A
                               * weapon: from is its last shot; until is one number for what it aims with (aims_of.h) */
    double ramp_time;         /* when its boost factor was last worked out, */
    uint64_t ramp;            /* the factor, and a flag behind it. A weapon: whom it aims at. A ship: stores_of.h */
    double travel_time;       /* the same for travel. A weapon: this and ramp_time are its barrels, whole numbers */
    uint32_t travel, on;      /* and whether it travels. A weapon: what is left in its magazine; it is out,
                               * OWN_SNAP_GUN_DEPLOYED, its mode from OWN_SNAP_GUN_MODE_AT on, what it shoots with, and how it
                               * aims */
    double start;             /* what waits, -1: nothing. A ship: its travel starts; an engine: its boost ends. A weapon: its
                               * next mode update. A ship's other places: stores_of.h */
} own_snap_drive_rec;
_Static_assert(sizeof(own_snap_drive_rec) == 64, "own_snap_drive_rec: the bytes in a piece");
static int (*own_snap_drive_class)(const unsigned char *, unsigned) = own_snap_is_class; /* a test has its own */
#include "session/own_snap/drifts_of.h"
#include "session/own_snap/speed_of.h"
_Static_assert(sizeof(own_snap_drift_rec) == sizeof(own_snap_drive_rec), "own_snap_drift_rec: the same place in a piece");
#define OWN_SNAP_DRIVES_MAGIC 0x3130565249444f53ull /* "SODRIV01" */
#define OWN_SNAP_DRIVES_MAX 65536u
#define OWN_SNAP_DRIVES_SEED (OWN_SNAP_SECTIONS + 2u) /* the zones have the one before */
/* U::Engine, beside the four the join carries (join_capture_engr): the boost's begin and end, travel on. */
#define OWN_SNAP_DRIVE_FROM 0x2e0u
#define OWN_SNAP_DRIVE_UNTIL 0x2e8u
#define OWN_SNAP_DRIVE_ON 0x340u
/* U::Weapon, as its load writes them (0x812ba0), beside when it last shot: it is out, a byte; and its magazine. */
#define OWN_SNAP_GUN_OUT 0x30du
#define OWN_SNAP_GUN_LEFT 0x350u
/* U::Turret: it is folded out, a byte, which its load writes and nothing else with it (0x60aa70); and in `on`. */
#define OWN_SNAP_TURRET_DEPLOYED 0x368u
#define OWN_SNAP_GUN_DEPLOYED 0x100u
/* U::Weapon: what it is set to, a number below 16, which its load writes and nothing else with it (0x812ba0). */
#define OWN_SNAP_GUN_MODE 0x308u
#define OWN_SNAP_GUN_MODE_AT 16u
#define OWN_SNAP_GUN_MODES 0xffu
/* Of what a weapon aims with, in `on`: it has said that it aims, its joints are on their way, this is told here, and of what
 * kind its controller is (aims_of.h). Its barrels, the last shot's and the next one's: 8 bytes each (0x7c6ed0). */
#define OWN_SNAP_GUN_AIMING 0x200u
#define OWN_SNAP_GUN_TURNS 0x400u
#define OWN_SNAP_GUN_AIM_TOLD 0x800u
#define OWN_SNAP_GUN_AIM_AT 24u
#define OWN_SNAP_GUN_AIM_KINDS 0xffu
#define OWN_SNAP_GUN_BARRELS 0x2e8u
/* U::Weapon: what it shoots with, a macro; 0: it is laid up. Its own bullet is in what its own macro has for all of its kind
 * (0x7c7350, 0x814f80). And in `on` which of these it is; 0: it could not be read. */
#define OWN_SNAP_GUN_LOADED 0x2e0u
#define OWN_SNAP_GUN_KIND 0x18u    /* in a macro, */
#define OWN_SNAP_GUN_BULLET 0x790u /* and in that */
#define OWN_SNAP_GUN_LOAD_AT 12u
#define OWN_SNAP_GUN_LOADS 3u
#define OWN_SNAP_GUN_READY 1u /* its own bullet, */
#define OWN_SNAP_GUN_LAID_UP 2u
#define OWN_SNAP_GUN_OTHER 3u /* and something else, as a launcher has it: that goes by its name (perf/sector_owner/loaded.rs) */
/* With OWN_SNAP_GUN_AIM_TOLD: it is warm, and a record of its own says how (heats_of.h); without this it is cold. In no sum. */
#define OWN_SNAP_GUN_WARM 0x8000u
/* posted to a ship for the end of the charge, */
#define OWN_SNAP_TRAVEL_STARTED X4_RVA_TRAVEL_MODE_STARTED_EVENT_VTABLE
/* to a ship for the next time its parameters are worked out, and to an engine for the end of its boost */
#define OWN_SNAP_REFRESH X4_RVA_UPDATE_ENGINE_PARAMETERS_EVENT_VTABLE
#define OWN_SNAP_BOOST_ENDS X4_RVA_STOP_BOOST_EVENT_VTABLE
#define OWN_SNAP_EVENT_BYTES 0x18u
#define OWN_SNAP_EVENTS_MAX 4096u /* that wait for one object */
/* In `on` of an engine: its owner's had not changed since it was told, and it is told all the same (own_snap_turn_engines).
 * Not one of the marks other records have there, nor OWN_SNAP_DRIFT_LIVES. */
#define OWN_SNAP_DRIVE_STILL 0x4000u
/* what a record is of */
#define OWN_SNAP_DRIVES 1 /* an engine */
#define OWN_SNAP_GUNS 2   /* a weapon or a turret */
#define OWN_SNAP_SHIPS 4  /* a ship: what waits for it */
#define OWN_SNAP_DRIFTS 8 /* what drifts, the wreck of a ship too: its record is an own_snap_drift_rec */
#define OWN_SNAP_HITS 16 /* what was attacked, asked for by itself: its record is an own_snap_hit_rec */
#define OWN_SNAP_HALTS 32 /* what keeps a ship from travelling, asked for by itself: an own_snap_halt_rec */
#define OWN_SNAP_TOWS 64 /* what a ship tows and when a wreck goes, asked for by itself: an own_snap_tow_rec */
#define OWN_SNAP_HEATS 256 /* a gun that is warm, asked for by itself: an own_snap_heat_rec */
#define OWN_SNAP_PARKS 512 /* where a large ship is parked, asked for by itself: an own_snap_park_rec */
#define OWN_SNAP_GLIDES 128 /* a ship that nobody steers, asked for by itself: an own_snap_drift_rec */
#include "session/own_snap/hits_of.h"
#include "session/own_snap/halts_of.h"
#include "session/own_snap/stores_of.h"
#include "session/own_snap/glides_of.h"

/* Of the last list taken in: told, not here (the state's own records count that), events that wait again, those that could
 * not be made. */
static struct {
    uint32_t told, absent, waits, lost;
} own_snap_dr;
/* The game's time. */
static double own_snap_now(void) {
    const unsigned char *tls = own_snap_tls();
    double now = 0.0;
    if (tls) {
        memcpy(&now, tls + OWN_SNAP_TLS_TIME, 8);
    }
    return now;
}
/* Since the start: weapons whose last shot, magazine or being out was another one here than at their owner. */
static uint64_t own_snap_guns_taken;
/* And turrets that were folded out here and not there, or the other way round. */
static uint64_t own_snap_deployed_taken;
/* And weapons that were set to something else. */
static uint64_t own_snap_modes_taken;
/* And weapons that were laid up here and not there, or the other way round. */
static uint64_t own_snap_loads_taken;
static double (*own_snap_drive_now)(void) = own_snap_now; /* a test has its own time */

/* The event of the class `vtable` that waits for `object`, and when it is due into `due`. NULL, and -1: none waits. */
static const unsigned char *own_snap_event_of(const unsigned char *object, uint32_t vtable, double *due) {
    unsigned char *queue = NULL, *at = NULL;
    uint64_t n = 0;
    *due = -1.0;
    if (!join_read(object + 0x20, &queue, 8) || !queue || !join_read(queue + 0x28, &n, 8) ||
        !join_read(queue + 0x20, &at, 8)) {
        return NULL;
    }
    for (uint64_t i = 0; i < n && i < OWN_SNAP_EVENTS_MAX && at; i++, at = join_evq_next(at)) {
        const unsigned char *event = NULL;
        uintptr_t is = 0;
        double then = -1.0;
        if (!join_read(at + 0x28, &event, 8) || !join_read(event, &is, 8) || !join_read(at + 0x20, &then, 8)) {
            return NULL;
        }
        if (is == (uintptr_t)X4P(vtable)) {
            *due = then;
            return event;
        }
    }
    return NULL;
}
/* When the event of the class `vtable` is due that waits for `object`, -1: none waits. */
static double own_snap_due_of(const unsigned char *object, uint32_t vtable) {
    double due = -1.0;
    (void)own_snap_event_of(object, vtable, &due);
    return due;
}
#include "session/own_snap/tows_of.h"
#include "session/own_snap/parks_of.h"
#include "session/own_snap/aims_of.h"
#include "session/own_snap/folds_of.h"
#include "session/own_snap/heats_of.h"
#include "session/own_snap/boxes_of.h"

/* What the weapon `gun` shoots with, OWN_SNAP_GUN_READY and so on, 0: it could not be read; into `bullet` its own. */
static unsigned own_snap_gun_load(const unsigned char *gun, uintptr_t *bullet) {
    const unsigned char *macro = NULL, *kind = NULL;
    uintptr_t has = 0;
    *bullet = 0;
    if (!join_read(gun + X4_OFF_COMPONENT_MACRO, &macro, 8) || !macro || !join_read(macro + OWN_SNAP_GUN_KIND, &kind, 8) ||
        !kind || !join_read(kind + OWN_SNAP_GUN_BULLET, bullet, 8) || !join_read(gun + OWN_SNAP_GUN_LOADED, &has, 8)) {
        return 0;
    }
    return has == *bullet ? OWN_SNAP_GUN_READY : has ? OWN_SNAP_GUN_OTHER : OWN_SNAP_GUN_LAID_UP;
}
/* It shoots with its own bullet, or is laid up, as `on` of its record says. X4's own way (0x814d10) fills its magazine as well,
 * lets it aim anew and tells its ship: the record has the first two, and its owner's ship has heard it. */
static void own_snap_gun_load_put(unsigned char *gun, uint32_t on) {
    const unsigned load = on >> OWN_SNAP_GUN_LOAD_AT & OWN_SNAP_GUN_LOADS;
    uintptr_t bullet;
    if ((load != OWN_SNAP_GUN_READY && load != OWN_SNAP_GUN_LAID_UP) || !own_snap_gun_load(gun, &bullet)) {
        return;
    }
    const uintptr_t has = load == OWN_SNAP_GUN_READY ? bullet : 0;
    own_snap_loads_taken += join_poke((uintptr_t)(gun + OWN_SNAP_GUN_LOADED), &has, 8) != 0;
}

static void own_snap_macro_name(const unsigned char *object, char *out, size_t size); /* own_snap.h */
/* What the weapon `gun` aims with, as one number and in short, into its record from own_snap_drive_of. In that number is what
 * a launcher has loaded, too. */
static void own_snap_gun_aims(unsigned char *gun, own_snap_drive_rec *r) {
    own_snap_aim a;
    uint64_t barrels[2] = {0, 0};
    unsigned char is_aiming = 0;
    if (!own_snap_aims_on()) {
        return;
    }
    const unsigned kind = own_snap_aim_of(gun, &a);
    uint64_t sum = own_snap_aim_sum(&a);
    if ((r->on >> OWN_SNAP_GUN_LOAD_AT & OWN_SNAP_GUN_LOADS) == OWN_SNAP_GUN_OTHER) {
        char name[128]; /* its macro stands in the gun as a component's own does */
        own_snap_macro_name(gun + OWN_SNAP_GUN_LOADED - X4_OFF_COMPONENT_MACRO, name, sizeof(name));
        sum += own_snap_bytes(name, strlen(name), OWN_SNAP_DRIVES_SEED);
    }
    (void)join_read(gun + OWN_SNAP_GUN_BARRELS, barrels, sizeof(barrels));
    (void)join_read(gun + JOIN_GUN_AIMING, &is_aiming, 1);
    memcpy(&r->until, &sum, 8);
    memcpy(&r->ramp_time, &barrels[0], 8);
    memcpy(&r->travel_time, &barrels[1], 8);
    r->ramp = kind != OWN_SNAP_AIM_NONE && kind != OWN_SNAP_AIM_PLAYERS ? a.words[1] : 0;
    r->on |= OWN_SNAP_GUN_AIM_TOLD | (is_aiming ? OWN_SNAP_GUN_AIMING : 0u) |
             (own_snap_aim_rests(gun) ? 0u : OWN_SNAP_GUN_TURNS) | (uint32_t)kind << OWN_SNAP_GUN_AIM_AT;
}
/* The weapon `gun` goes on from there. What it aims with is in its records of their own (own_snap_aims_put). */
static void own_snap_gun_aims_put(unsigned char *gun, const own_snap_drive_rec *r) {
    const unsigned char is_aiming = (r->on & OWN_SNAP_GUN_AIMING) != 0;
    if (!own_snap_aims_on() || !(r->on & OWN_SNAP_GUN_AIM_TOLD)) {
        return;
    }
    (void)join_poke((uintptr_t)(gun + OWN_SNAP_GUN_BARRELS), &r->ramp_time, 8);
    (void)join_poke((uintptr_t)(gun + OWN_SNAP_GUN_BARRELS + 8u), &r->travel_time, 8);
    (void)join_poke((uintptr_t)(gun + JOIN_GUN_AIMING), &is_aiming, 1);
    own_snap_aim_rest(gun, (r->on & OWN_SNAP_GUN_TURNS) != 0);
}

/* What `object` has to tell: OWN_SNAP_DRIVES, OWN_SNAP_GUNS, OWN_SNAP_SHIPS, or 0: nothing, or it could not be read. */
static int own_snap_drive_of(uint64_t key, unsigned char *object, own_snap_drive_rec *r) {
    unsigned char on = 0, is_deployed = 0;
    uint32_t mode = 0;
    uintptr_t bullet;
    memset(r, 0, sizeof(*r));
    r->key = key;
    r->start = -1.0;
    if (!object || !key) {
        return 0;
    }
    if (join_shoot_rva(object, join_shoot_weapon_vt, 5u)) {
        const int is_read = (!join_turt_is(object) || (join_read(object + JOIN_TURT_NEXT, &r->start, 8) &&
                                                       join_read(object + OWN_SNAP_TURRET_DEPLOYED, &is_deployed, 1))) &&
                            join_read(object + JOIN_SHOOT_LASTSHOT, &r->from, 8) &&
                            join_read(object + OWN_SNAP_GUN_LEFT, &r->travel, 4) &&
                            join_read(object + OWN_SNAP_GUN_MODE, &mode, 4) &&
                            join_read(object + OWN_SNAP_GUN_OUT, &on, 1);
        r->on = on | (is_deployed ? OWN_SNAP_GUN_DEPLOYED : 0u) |
                own_snap_gun_load(object, &bullet) << OWN_SNAP_GUN_LOAD_AT |
                (mode & OWN_SNAP_GUN_MODES) << OWN_SNAP_GUN_MODE_AT;
        return is_read ? OWN_SNAP_GUNS : 0;
    }
    if (!join_engr_type(object)) {
        if (own_snap_drift_of(object, r)) {
            return OWN_SNAP_DRIFTS;
        }
        const int ship = own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS);
        r->start = ship ? own_snap_due_of(object, OWN_SNAP_TRAVEL_STARTED) : -1.0;
        r->until = ship ? own_snap_due_of(object, OWN_SNAP_REFRESH) : 0.0;
        if (ship) {
            own_snap_stores_of(object, r);
        }
        return ship ? OWN_SNAP_SHIPS : 0;
    }
    const int read = join_read(object + OWN_SNAP_DRIVE_FROM, &r->from, 8) &&
                     join_read(object + OWN_SNAP_DRIVE_UNTIL, &r->until, 8) &&
                     join_read(object + 0x2f0, &r->ramp_time, 8) && join_read(object + 0x2f8, &r->ramp, 8) &&
                     join_read(object + 0x338, &r->travel_time, 8) && join_read(object + 0x330, &r->travel, 4) &&
                     join_read(object + OWN_SNAP_DRIVE_ON, &on, 1);
    r->ramp &= 0xffffffffffull; /* the factor and its flag; what lies behind is nothing */
    r->on = on;
    r->start = own_snap_due_of(object, OWN_SNAP_BOOST_ENDS);
    return read ? OWN_SNAP_DRIVES : 0;
}

/* What the engines and the ships of `t` do into their sums in `e` (`n`, sorted by key); the weapons and a ship's next
 * refresh and stores are in no sum. */
static void own_snap_drives_sum(const join_tables *t, own_snap_ix *e, uint32_t n) {
    for (uint32_t i = 0; n && i < t->nids; i++) {
        const own_snap_ix wanted = {t->ids[i].portable, 0, 0};
        own_snap_ix *own = bsearch(&wanted, e, n, sizeof(*e), own_snap_ix_cmp);
        own_snap_drive_rec r;
        const int kind = own ? own_snap_drive_of(wanted.key, join_object(t->ids[i].runtime), &r) : 0;
        if (kind == OWN_SNAP_SHIPS) {
            own_snap_drive_rec glide;
            if (own_snap_glide_of(wanted.key, join_object(t->ids[i].runtime), &glide)) {
                own->hash += own_snap_bytes(&glide, sizeof(glide), OWN_SNAP_DRIVES_SEED);
            }
            r.until = 0.0;
            own_snap_stores_out(&r);
        }
        if (kind & (OWN_SNAP_DRIVES | OWN_SNAP_SHIPS | OWN_SNAP_DRIFTS)) {
            own->hash += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
        }
    }
}

/* One number for the last shots and the magazines of the weapons of `t`, which of them are out, what they aim with, and what
 * they may shoot at. When each is updated next is a part of its own (TURT). */
static uint64_t own_snap_guns_sum(const join_tables *t) {
    uint64_t sum = own_snap_aim_lists_sum(t);
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *const object = join_object(t->ids[i].runtime);
        own_snap_drive_rec r;
        if (own_snap_drive_of(t->ids[i].portable, object, &r) == OWN_SNAP_GUNS) {
            r.start = 0.0;
            own_snap_gun_aims(object, &r);
            sum += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}

/* The records of `kinds` of the objects of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has
 * room for `nw`; how many. */
static uint32_t own_snap_drives_tell(const join_tables *t, const uint64_t *w, uint32_t nw, int kinds,
                                     own_snap_drive_rec *out) {
    uint32_t n = 0;
    if (kinds == OWN_SNAP_HITS) {
        return own_snap_hits_tell(t, w, nw, out);
    }
    if (kinds == OWN_SNAP_HALTS) {
        return own_snap_halts_tell(t, w, nw, out);
    }
    if (kinds == OWN_SNAP_TOWS) {
        return own_snap_tows_tell(t, w, nw, out);
    }
    if (kinds == OWN_SNAP_PARKS) {
        return own_snap_parks_tell(t, w, nw, out);
    }
    if (kinds == OWN_SNAP_GLIDES) {
        return own_snap_glides_tell(t, w, nw, out);
    }
    if (kinds == OWN_SNAP_HEATS) {
        return own_snap_heats_tell(t, w, nw, out);
    }
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        unsigned char *const object = !w || own_snap_has(w, nw, key) ? join_object(t->ids[i].runtime) : NULL;
        const int kind = object ? own_snap_drive_of(key, object, &out[n]) & kinds : 0;
        if (kind == OWN_SNAP_GUNS) { /* only here: every step asks what the others do */
            own_snap_heat_rec heat;
            own_snap_gun_aims(object, &out[n]);
            out[n].on |= own_snap_heat_of(key, object, &heat) ? OWN_SNAP_GUN_WARM : 0u;
        }
        n += kind != 0;
    }
    return n;
}

/* The event of the class `vtable` waits for `object` until `due` (-1: none does) and for no other moment. */
static void own_snap_due_put(unsigned char *object, uint32_t vtable, double due) {
    const int waits = own_snap_due_of(object, vtable) >= 0.0;
    const uint32_t type = waits || due >= 0.0 ? join_evqt_type(vtable) : 0;
    uint64_t *event = NULL;
    if (!waits && due < 0.0) {
        return;
    }
    if (!type) {
        own_snap_dr.lost++;
        return;
    }
    if (waits) {
        join_evqt_remove(object, (int)type, -1.0);
    }
    if (due < 0.0) {
        return;
    }
    event = (uint64_t *)join_flight_alloc(OWN_SNAP_EVENT_BYTES);
    if (!event) {
        own_snap_dr.lost++;
        return;
    }
    event[0] = (uintptr_t)X4P(vtable);
    event[1] = 0;
    event[2] = 0;
    join_evqt_post(object, event, due, 0);
    own_snap_dr.waits++;
}
/* The player at the controls of `ship`, 0: nobody; and: their own travel's start was put, and had another moment here
 * (perf/sector_owner/theirs.rs). */
extern uintptr_t x4sown_flier_of(uintptr_t ship);
extern void x4sown_flier_put(int32_t was_else);
static unsigned char *own_snap_flier_of(unsigned char *ship) {
    return (unsigned char *)x4sown_flier_of((uintptr_t)ship);
}
static unsigned char *(*own_snap_flier)(unsigned char *) = own_snap_flier_of; /* a test has its own */
/* The travel of `ship` starts at `due`, -1: it does not. X4 posts that twice for one moment, on the ship and on the player who
 * flies it, and takes both away when the charge is called off (0x6d8bf0, 0x6d9190). So both go where the ship's owner has it. */
static void own_snap_travel_put(unsigned char *ship, double due) {
    unsigned char *const flier = own_snap_flier(ship);
    own_snap_due_put(ship, OWN_SNAP_TRAVEL_STARTED, due);
    if (flier) {
        const double was = own_snap_due_of(flier, OWN_SNAP_TRAVEL_STARTED);
        own_snap_due_put(flier, OWN_SNAP_TRAVEL_STARTED, due);
        if (was >= 0.0 || due >= 0.0) {
            x4sown_flier_put(was < due || due < was);
        }
    }
}
/* A ship's travel start and next refresh. A crossing is written on every PC in one step, and a refresh that was due since it
 * was told comes in the next one everywhere. A turn (`by_turn`) is written on the others only: a refresh the owner has had
 * since then this PC has had with it, and the next one was drawn from the same step. */
static void own_snap_ship_waits(unsigned char *ship, const own_snap_drive_rec *r, int by_turn) {
    own_snap_travel_put(ship, r->start);
    if (!by_turn || r->until < 0.0 || r->until > own_snap_drive_now()) {
        own_snap_due_put(ship, OWN_SNAP_REFRESH, r->until);
    }
}

/* The weapon `gun` is as its record `r` says. */
static void own_snap_gun_put(unsigned char *gun, const own_snap_drive_rec *r) {
    const unsigned char on = (unsigned char)r->on, is_deployed = (r->on & OWN_SNAP_GUN_DEPLOYED) != 0;
    if (join_turt_is(gun)) {
        (void)join_poke((uintptr_t)(gun + JOIN_TURT_NEXT), &r->start, 8);
        own_snap_deployed_taken += join_poke((uintptr_t)(gun + OWN_SNAP_TURRET_DEPLOYED), &is_deployed, 1) != 0;
    }
    const uint32_t mode = r->on >> OWN_SNAP_GUN_MODE_AT & OWN_SNAP_GUN_MODES;
    own_snap_modes_taken += join_poke((uintptr_t)(gun + OWN_SNAP_GUN_MODE), &mode, 4) != 0;
    int is_new = join_poke((uintptr_t)(gun + JOIN_SHOOT_LASTSHOT), &r->from, 8);
    is_new |= join_poke((uintptr_t)(gun + OWN_SNAP_GUN_LEFT), &r->travel, 4);
    is_new |= join_poke((uintptr_t)(gun + OWN_SNAP_GUN_OUT), &on, 1);
    own_snap_guns_taken += is_new != 0;
    own_snap_gun_load_put(gun, r->on);
    own_snap_gun_aims_put(gun, r);
    if ((r->on & (OWN_SNAP_GUN_AIM_TOLD | OWN_SNAP_GUN_WARM)) == OWN_SNAP_GUN_AIM_TOLD) { /* not what ends_of.h noted here */
        own_snap_heat_ends(gun);
    }
}
/* Since the start: engines that boosted or travelled here and not at their owner, or the other way round, or for another time,
 * though the owner's had not changed since it was told (OWN_SNAP_DRIVE_STILL). */
static uint64_t own_snap_engines_taken;
/* Engines that boosted, were to, or travelled when they were summed (sums.h), and ships that charged for a travel. */
static uint64_t own_snap_busy_summed;
/* An engine's records `a` and `b` say that it does the same. */
static int own_snap_does_same(const own_snap_drive_rec *a, const own_snap_drive_rec *b) {
    const own_snap_drive_rec x = {.from = a->from, .until = a->until, .start = a->start, .on = a->on & 0xffu},
                             y = {.from = b->from, .until = b->until, .start = b->start, .on = b->on & 0xffu};
    return !memcmp(&x, &y, sizeof(x));
}
/* The engine at `object` does what its record `r` says. */
static void own_snap_engine_put(unsigned char *object, const own_snap_drive_rec *r) {
    const unsigned char on = (unsigned char)r->on;
    const uintptr_t at = (uintptr_t)object;
    (void)join_poke(at + OWN_SNAP_DRIVE_FROM, &r->from, 8);
    (void)join_poke(at + OWN_SNAP_DRIVE_UNTIL, &r->until, 8);
    (void)join_poke(at + 0x2f0, &r->ramp_time, 8);
    (void)join_poke(at + 0x2f8, &r->ramp, 5);
    (void)join_poke(at + 0x338, &r->travel_time, 8);
    (void)join_poke(at + 0x330, &r->travel, 4);
    (void)join_poke(at + OWN_SNAP_DRIVE_ON, &on, 1);
    own_snap_due_put(object, OWN_SNAP_BOOST_ENDS, r->start);
}

/* The `n` records at `bytes` (at any address) taken in, but those of tows, of parked ships and of what guns aim with, which
 * go in before (own_snap_tows_put, own_snap_parks_put, own_snap_aims_put), and of a station's boxes, which wait (own_snap_boxes_keep). `sector`
 * (NULL: anywhere): only those of objects that are in it, for a ship that left it since is worked out elsewhere. */
static void own_snap_drives_put(const void *bytes, uint32_t n, const unsigned char *sector) {
    uint64_t steered = 0;
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
    own_snap_dr.told = n;
    for (uint32_t i = 0; i < n; i++) {
        own_snap_drive_rec r, mine;
        uint64_t runtime = 0;
        memcpy(&r, (const unsigned char *)bytes + (size_t)i * sizeof(r), sizeof(r));
        own_snap_runtimes(&r.key, 1, &runtime);
        unsigned char *object = runtime ? join_object(runtime) : NULL;
        if (r.on == OWN_SNAP_TOW_MARK || r.on == OWN_SNAP_PARK_MARK || r.on == OWN_SNAP_AIM_MARK ||
            r.on == OWN_SNAP_BOX_MARK) {
            own_snap_dr.absent += !object || (sector && !own_snap_within(object, (uintptr_t)sector));
            continue;
        }
        if (r.on == OWN_SNAP_HIT_MARK || r.on == OWN_SNAP_HALT_MARK) {
            int is_put = object && (!sector || own_snap_within(object, (uintptr_t)sector));
            is_put = is_put && (r.on == OWN_SNAP_HIT_MARK ? own_snap_hit_put(object, &r) : own_snap_halt_put(object, &r));
            own_snap_dr.absent += !is_put;
            continue;
        }
        if (r.on == OWN_SNAP_HEAT_MARK) {
            const int is_here = object && (!sector || own_snap_within(object, (uintptr_t)sector));
            own_snap_dr.absent += !(is_here && own_snap_heat_put(object, &r));
            continue;
        }
        if (own_snap_is_glide(&r)) {
            const int is_here = object && (!sector || own_snap_within(object, (uintptr_t)sector));
            own_snap_dr.absent += !is_here;
            if (is_here && !own_snap_is_newer(r.key)) {
                own_snap_glide_put(object, &r);
            }
            continue;
        }
        const int kind = own_snap_drive_of(r.key, object, &mine);
        const int is_here = kind && (!sector || own_snap_within(object, (uintptr_t)sector));
        if (is_here && kind == OWN_SNAP_SHIPS && !(r.on & OWN_SNAP_DRIFT_SHIP)) {
            steered += own_snap_steered_put(object, r.on); /* quick.h does not tell it either */
        }
        if (!is_here) {
            own_snap_dr.absent++;
        } else if (kind != OWN_SNAP_GUNS && own_snap_is_newer(r.key)) {
            continue; /* the rest quick.h does not tell: guns, who attacked it, what keeps it, what it tows */
        } else if (kind == OWN_SNAP_GUNS) {
            own_snap_gun_put(object, &r);
        } else if (kind == OWN_SNAP_SHIPS && (r.on & OWN_SNAP_DRIFT_SHIP)) {
            own_snap_dr.absent++; /* told as a wreck: it lives here still, and its death is on its way */
        } else if (kind == OWN_SNAP_SHIPS) {
            own_snap_ship_waits(object, &r, sector != NULL);
            own_snap_stores_taken += (uint64_t)own_snap_stores_put(object, &r);
            if (!sector) { /* a crossing */
                own_snap_dr.lost += !own_snap_speed_note(object);
            }
        } else if (kind == OWN_SNAP_DRIFTS) {
            own_snap_drift_put(object, &r);
        } else {
            own_snap_engines_taken += (r.on & OWN_SNAP_DRIVE_STILL) && !own_snap_does_same(&mine, &r);
            own_snap_engine_put(object, &r);
        }
    }
    x4sown_hands_put(0, steered);
}

/* The state of a ship at `out` (`size` bytes of `room`) with the engines of its objects behind it, who attacked them,
 * what keeps it from travelling, what it tows and what its guns aim with: its bytes, -1: no room. When only that last part
 * has none it stays out: its guns choose anew then, and the next look at the ship sees it. */
static int64_t own_snap_drives_behind(const join_tables *t, const uint64_t *w, uint32_t nw, uint64_t tick,
                                      unsigned char *out, size_t size, size_t room) {
    const uint32_t aims = own_snap_aims_tell(t, w, nw, NULL, 0);
    own_snap_drive_rec *records = malloc(((size_t)(nw ? nw : 1u) * 7u + aims) * sizeof(*records));
    const int all_kinds = OWN_SNAP_DRIVES | OWN_SNAP_GUNS | OWN_SNAP_SHIPS | OWN_SNAP_DRIFTS;
    uint32_t n = records ? own_snap_drives_tell(t, w, nw, all_kinds, records) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_HITS, records + n) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_HALTS, records + n) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_TOWS, records + n) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_PARKS, records + n) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_GLIDES, records + n) : 0;
    n += records ? own_snap_drives_tell(t, w, nw, OWN_SNAP_HEATS, records + n) : 0;
    if (records && n + aims <= OWN_SNAP_DRIVES_MAX && size + ((size_t)n + aims) * sizeof(*records) + 24u <= room) {
        n += own_snap_aims_tell(t, w, nw, records + n, aims);
    } else {
        own_snap_aims_left += aims;
    }
    size_t with = size;
    unsigned char *all = n ? own_snap_trailer_append(out, size, records, sizeof(*records), n, tick, OWN_SNAP_DRIVES_MAGIC,
                                                     &with)
                           : NULL;
    const int ok = records && (all || !n) && n <= OWN_SNAP_DRIVES_MAX && with <= room;
    if (ok && all) {
        memcpy(out + size, all + size, with - size);
    }
    free(all);
    free(records);
    return ok ? (int64_t)with : -1;
}
/* A ship was hit here that had never been when its owner wrote it for a crossing. 1: it goes back, 0: it stays (hit_here.rs). */
extern int32_t x4sown_hit_unsaid(void);
/* Who was hit for the first time between the writing and the crossing. What was written can not say that a ship never was attacked,
 * it has no record of it then; so a hit of those steps stayed, and it was at the owner alone. MEASURED (row 528,
 * yard535-0595w8-3, both logs): b1395 was hit first in 1,252, crossed in 1,267, and when its next sector got an owner in 1,314 it
 * brought that time on PC 1 and none on PC 2; from there on a script that asks heard two answers. So a ship among these `n` records
 * of a crossing that has none of a hit counts as never attacked, on every PC.
 * NO PIECE WITHOUT THE HITS MAY HAVE A SHIP IN IT: the guns of a station, told in a look (guns_of.h), come in here too, and have no
 * record of a hit; a ship among those would lose its time at each look. None is: forts.rs takes what is no ship. */
static void own_snap_hits_unsaid(const own_snap_drive_rec *all, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        own_snap_hit_rec never = {.key = all[i].key, .times = {-1.0, -1.0, -1.0}, .mark = OWN_SNAP_HIT_MARK}, own;
        own_snap_drive_rec put;
        uint64_t runtime = 0;
        uint32_t said = 0;
        own_snap_runtimes(&never.key, 1, &runtime);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL;
        if (!ship || !own_snap_drive_class(ship, OWN_SNAP_SHIP_CLASS) || !own_snap_hit_of(never.key, ship, &own)) {
            continue;
        }
        while (said < n && !(all[said].key == never.key && all[said].on == OWN_SNAP_HIT_MARK)) {
            said++;
        }
        if (said == n && x4sown_hit_unsaid()) {
            memcpy(&put, &never, sizeof(put));
            (void)own_snap_hit_put(ship, &put);
        }
    }
}
/* The list behind the state of a ship is taken in; *size: the bytes of the state before it. 0: it does not fit. */
static int own_snap_drives_from(const unsigned char *bytes, size_t *size) {
    own_snap_drive_rec *records = malloc(*size ? *size : 1u);
    uint64_t tick = 0;
    uint32_t n = 0;
    if (*size >= 24u) {
        memcpy(&tick, bytes + *size - 16u, 8); /* the piece has its own step in its record */
    }
    const int found = records ? own_snap_trailer_strip(bytes, size, tick, OWN_SNAP_DRIVES_MAGIC, sizeof(*records),
                                                       OWN_SNAP_DRIVES_MAX, records, &n)
                              : -1;
    own_snap_tows_put(records, found > 0 ? n : 0, NULL);
    own_snap_parks_put(records, found > 0 ? n : 0, NULL);
    own_snap_aims_put(records, found > 0 ? n : 0, NULL);
    own_snap_hits_unsaid(records, found > 0 ? n : 0);
    own_snap_drives_put(records, found > 0 ? n : 0, NULL);
    free(records);
    return found >= 0;
}

/* What a ship's guns keep, into the log's text in plain numbers: " kept=" guns that have shot from another barrel than
 * the first : which, a sum / guns with a controller that aims / where X4 goes on among the guns of a ship with more than 25.
 * X4 moves all of it where a player is near, and there every PC works the ship out: so the PCs have the same (READING). */
#define OWN_SNAP_GUN_CONTROLLER 0x318u
#define OWN_SNAP_SHIP_GUN_LISTS 0x6b0u /* U::Defensible: what its guns may shoot at, */
#define OWN_SNAP_LISTS_CURSOR 0xa8u    /* and the gun X4 goes on with (0x4f0bc0) */
static void own_snap_kept_put(char *text, size_t room, const join_tables *t) {
    uint64_t sum = 0, cursor = 0;
    uint32_t moved = 0, aim = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *object = join_object(t->ids[i].runtime), *at = NULL;
        uint64_t barrels[2] = {0, 0};
        if (!object) {
            continue;
        }
        if (join_shoot_rva(object, join_shoot_weapon_vt, 5u)) {
            if (join_read(object + OWN_SNAP_GUN_BARRELS, barrels, sizeof(barrels)) && (barrels[0] | barrels[1])) {
                sum += own_snap_bytes(barrels, sizeof(barrels), t->ids[i].portable);
                moved++;
            }
            aim += join_read(object + OWN_SNAP_GUN_CONTROLLER, &at, 8) && at;
        } else if (own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS) &&
                   join_read(object + OWN_SNAP_SHIP_GUN_LISTS, &at, 8) && at) {
            (void)join_read(at + OWN_SNAP_LISTS_CURSOR, &cursor, 8);
        }
    }
    const size_t used = strlen(text);
    snprintf(text + used, room - used, " kept=%u:%04x/%u/%llu", moved, (unsigned)(sum & 0xffffu), aim,
             (unsigned long long)cursor);
}

/* " <name>=" and two digits for each `each` bytes of the record at `bytes`, to the end of `text`: two PCs' rows side by side
 * name the first field that is apart. */
static void own_snap_marks_put(char *text, size_t room, const char *name, const void *bytes, size_t length, size_t each) {
    size_t used = strlen(text);
    snprintf(text + used, room - used, " %s=", name);
    for (size_t at = 0; at + each <= length; at += each) {
        used = strlen(text);
        snprintf(text + used, room - used, "%02x",
                 (unsigned)(own_snap_bytes((const unsigned char *)bytes + at, each, 1) & 0xffu));
    }
}
#endif
#endif
