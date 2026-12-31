#ifndef OWN_SNAP_HULLS_OF_H
#define OWN_SNAP_HULLS_OF_H
/* ---- A pod that sticks to a hull ----
 * X4's script of a boarding pod flies it to the ship or the station it is sent to and hangs it on the hull there
 * (attach_object_to_target, 0xb916e0): from then on the pod is in that ship, and nothing moves it. In an owned sector the
 * script runs on the owner's PC alone, so there alone the pod was on the hull. For the others it hung beside it, in its zone,
 * and a turn told no zone of it, for a ship is none. READING: no game has had one, for the sector of a boarding was
 * everybody's before a pod left. Since `boarded` opens it behind the last landing, every boarding has them.
 * So the ship or the station a pod sticks to is told as a zone or a dock is (zone_of.h), and the others hang it there with the
 * calls X4's action has: the first place it has for such a thing, which they share, and what holds it still. Where on the hull its place says,
 * which is told in the frame of what it hangs on, as every place is. The calls draw from the shared random word, which is put
 * back, and what they raise is dropped like a docking's (docks_of.h).
 * No turn takes a pod off again: X4 has nothing that does, and one that is shot dies by a record.
 * Not covered: one whose ship crosses into another sector before the turn behind its landing. It stays behind on the other PCs
 * for good, for nothing is put onto what lies in another sector (own_snap_dock_may): `sown_gl_not_on_hull` counts it at each
 * turn. Included by own_snap.h, between docks_of.h and zone_of.h. */

#define OWN_SNAP_HULL_DOES 8u /* own_snap_dock_word: which call */
/* X4: (its tag, nothing, nothing) the filter; (the thing, the filter, onto what, nothing): the thing hangs there. */
typedef void *(*own_snap_hull_filter_fn)(uint32_t, uint32_t, unsigned char);
typedef unsigned char (*own_snap_hull_connect_fn)(void *, void *, void *, void *);
#ifdef X4_RUST_BRIDGE
/* Nothing moves `pod`, which X4 has hung on `hull`, any longer (glides_of.h); 1: so it is. */
static int own_snap_hull_holds(unsigned char *hull, unsigned char *pod, uint64_t key);
/* A pod was told on a hull and hung beside it here (sector_owner/glides.rs); `is_on`: it sticks to it now. */
static void own_snap_hull_did(int is_on);
#else
static int own_snap_hull_holds(unsigned char *hull, unsigned char *pod, uint64_t key) {
    (void)hull, (void)pod, (void)key;
    return 1;
}
static void own_snap_hull_did(int is_on) {
    (void)is_on;
}
#endif

/* `pod` with the key `key` onto `hull`; 1: it is there. */
static int own_snap_hull_put_on(unsigned char *hull, unsigned char *pod, uint64_t key) {
    const x4_function *const filter = &x4_fn_hull_connection_filter_by_tag,
                      *const connect = &x4_pin_component_connect_by_filter_whole;
    unsigned char *const tls = own_snap_tls();
    uint32_t tag = 0;
    if (!tls || !hash_ok(X4P(filter->rva), filter->size, filter->sha900) ||
        !hash_ok(X4P(connect->rva), connect->size, connect->sha900) ||
        !join_read(X4P(X4_RVA_HULL_CONNECTION_LIMPET_TAG), &tag, 4)) {
        return 0;
    }
    const uint64_t before = own_snap_dock_word(tls, key, OWN_SNAP_HULL_DOES);
    void *const by = ((own_snap_hull_filter_fn)(void *)X4P(filter->rva))(tag, 0, 0);
    if (by) {
        (void)((own_snap_hull_connect_fn)(void *)X4P(connect->rva))(pod, by, hull, NULL);
    }
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return own_snap_sits_in(pod, hull) && own_snap_hull_holds(hull, pod, key);
}
/* As a test replaces it. */
static int (*own_snap_hull_enter)(unsigned char *, unsigned char *, uint64_t) = own_snap_hull_put_on;
#endif
