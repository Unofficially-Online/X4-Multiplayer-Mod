/* X4's PostEvent on the main thread behind a step: those who wait for the event have it at once, at the
 * step's time; what they throw comes from key. In Rust: post_now of threads/area_jobs/c_api.rs. */
static void x4_post_now(void *source, void *event, double now, uint64_t key) {
    typedef void (*post_fn)(void *, void *, double, unsigned);
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    unsigned char *const tls = slots[0];
    uint64_t time, rng;
    memcpy(&time, tls + 0x300, 8);
    memcpy(&rng, tls + 0x318, 8);
    __try {
        memcpy(tls + 0x300, &now, 8);
        memcpy(tls + 0x318, &key, 8);
        ((post_fn)(void *)(X4P(X4_RVA_EVENT_SOURCE_POST_EVENT)))(source, event, now, 1);
    } __finally {
        memcpy(tls + 0x300, &time, 8);
        memcpy(tls + 0x318, &rng, 8);
    }
}
