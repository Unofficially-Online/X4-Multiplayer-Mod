/* UI build, part: a plot's size. X4's sliders send additions; they go out as the size to reach. The numbers and the why
 * are Rust's: src/native/rust/engine/presentation/ui/menus/ui_build/plot_size.rs. */

/* ---- A resize ---- */

/* Six floats: the plot's halves in metres towards +x, +y, +z, then -x, -y, -z, as the call's two Coord3D stand. */
#define UIBUILD_HALVES 6u
#ifdef X4_RUST_BRIDGE
extern int x4plot_ask(uint64_t station, const float *change, const float *stands, uint64_t step, float *want);
extern void x4plot_sent(uint64_t station, const float *want, const float *stands, uint64_t step);
extern void x4plot_landed(uint64_t station, uint64_t step);
extern int x4plot_reach(const float *want, const float *stands, float *change);
extern int x4plot_show(uint64_t station, const float *stands, const float *least, uint64_t step,
                       float *shown);
extern int x4plot_text(char *out, unsigned room);
extern void x4plot_forget(void);
#else /* a program without the Rust library: a resize goes out as X4's own call */
static __inline int x4plot_ask(uint64_t station, const float *change, const float *stands, uint64_t step,
                               float *want) {
    (void)station, (void)change, (void)stands, (void)step, (void)want;
    return 0;
}
static __inline void x4plot_sent(uint64_t station, const float *want, const float *stands, uint64_t step) {
    (void)station, (void)want, (void)stands, (void)step;
}
static __inline void x4plot_landed(uint64_t station, uint64_t step) {
    (void)station, (void)step;
}
static __inline int x4plot_reach(const float *want, const float *stands, float *change) {
    (void)want, (void)stands, (void)change;
    return 0;
}
static __inline int x4plot_show(uint64_t station, const float *stands, const float *least, uint64_t step,
                                float *shown) {
    (void)station, (void)least, (void)step;
    memcpy(shown, stands, UIBUILD_HALVES * sizeof(*shown));
    return 0;
}
static __inline int x4plot_text(char *out, unsigned room) {
    (void)out, (void)room;
    return 0;
}
static __inline void x4plot_forget(void) {
}
#endif
static int uibuild_is_resize(const uibuild_claim *c) {
    return !strcmp(c->name, "ExtendBuildPlot");
}
/* The halves of the station's plot as it stands: 0 before X4's two functions are bound. */
static int uibuild_plot_stands(uint64_t station, float *half) {
    float size[3], center[3];
    if (!station || !uibuild_fn.plot_size || !uibuild_fn.plot_center) {
        return 0;
    }
    uibuild_fn.plot_size(size, station);
    uibuild_fn.plot_center(center, station);
    for (unsigned i = 0; i < 3; i++) {
        half[i] = size[i] * 0.5f + center[i];
        half[i + 3] = size[i] * 0.5f - center[i];
    }
    return 1;
}
/* The resize just written to `w` as a wish: 1 when the halves to reach stand in the record in the additions' place.
 * One that allows no smaller plot is no slider's: X4's own call. */
static int uibuild_plot_wish(uint64_t station, uibuild_writer *w, float *want, float *stands) {
    float change[UIBUILD_HALVES];
    if (w->n <= sizeof(change) || !w->b[w->n - 1] || !uibuild_plot_stands(station, stands)) {
        return 0;
    }
    unsigned char *const at = w->b + w->n - 1 - sizeof(change);
    memcpy(change, at, sizeof(change));
    if (!x4plot_ask(station, change, stands, stats.issued, want)) {
        return 0;
    }
    memcpy(at, want, sizeof(change));
    return 1;
}
/* At the apply: the halves to reach in the call's two Coord3D become what X4 has to add; 0 when there is nothing to add. */
static int uibuild_plot_reach(uint64_t station, void *pos, void *neg) {
    float want[UIBUILD_HALVES], stands[UIBUILD_HALVES], change[UIBUILD_HALVES];
    if (!uibuild_plot_stands(station, stands)) {
        return 0;
    }
    memcpy(want, pos, 12);
    memcpy(want + 3, neg, 12);
    if (!x4plot_reach(want, stands, change)) {
        return 0;
    }
    memcpy(pos, change, 12);
    memcpy(neg, change + 3, 12);
    return 1;
}
