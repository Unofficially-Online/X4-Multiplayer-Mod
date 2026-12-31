/* Area jobs: the types, limits and X4 numbers the tests and core/gate.c use (both builds). */

#define AREAJ_QUEUE 0x14bc2d0u /* JobThreadManager's QueueJob: the call of the three sites */
#define AREAJ_DOMAIN 0x58344c415245414aULL /* "X4LAREAJ" */
#define AREAJ_SITES 3u
typedef int (*areaj_queue_fn)(void *, void *, void *, unsigned, unsigned);
typedef void (*areaj_job_fn)(void *, void *);
/* A site: its QueueJob call and the pinned code around it (written at arm and stop; inlined Interlocked). */
typedef struct {
    const char *name;
    unsigned site, stub; /* the QueueJob call; its stub on the slots' near page */
    unsigned ask, ask_size;
    const char *ask_sha; /* the code that builds the payload and queues */
    unsigned thunk, thunk_size;
    const char *thunk_sha; /* the callback: body(object), then the cleanup */
    unsigned body, body_size;
    const char *body_sha;
    int installed;
    unsigned char patched[5];
    volatile LONG64 inlined;
} areaj_site;

#define AREAJ_POST 0x99a720u /* U::EventSource::PostEventDeferred(source, event, time) */
#define AREAJ_POST_SITE 0x77e693u /* the area body's only post: the sector's event */
#define AREAJ_DEFER_TICKS 600u /* a request's post is made this many ticks later (13 to 20 s; most jobs: 12 ms) */
#define AREAJ_DEFER_MAX 64u /* jobs in flight at most */
#define AREAJ_SAVES 8u /* saves asked for and not reached yet, at most */
#define AREAJ_JOIN_MS 30000u /* the longest wait for a job at its release */
#define AREAJ_STOP_REASON 259u
#define AREAJ_PAYLOAD 0x98u /* QueueJob copies this much of a payload */
#define AREAJ_ROWS 256u
typedef void (*areaj_post_fn)(void *, void *, double);
typedef void (*areaj_body_fn)(void *);
enum {
    AREAJ_FREE,
    AREAJ_QUEUED,
    AREAJ_DONE,
    AREAJ_FAILED
};
/* A deferred job: the request writes a free one (simulation thread), a job thread runs it, the main thread
 * releases it; `state` hands it over (Interlocked). */
typedef struct {
    volatile LONG state;
    uint64_t tick, release, key, hash;
    uint32_t ordinal, us;
    unsigned char result[0x48]; /* the query +0x38..+0x80 after the body (rows: q=) */
    void *cb;
    unsigned char payload[AREAJ_PAYLOAD], jtm[AREAJ_PAYLOAD];
    void *sector, *event;
    double time;
    int posted;
} areaj_job;
typedef struct {
    uint64_t tick, release, done_tick, hash;
    uint32_t ordinal, us, wait_us;
    uint8_t posted, failed;
    unsigned char result[0x48];
} areaj_row;
