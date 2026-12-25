/* The zone render call and the traffic member hook at the start of a time window. */
#pragma once
#define X4_ZONE_RENDER_NETWORK_SITE 0x842a58u

/* X4 network, object and queue callback signatures. */
typedef void (*tp_traffic_fn)(void *, void *, void *);
typedef void *(*tp_relative_fn)(void *, float *, void *, unsigned char);
typedef void (*tp_place_fn)(void *, void *, void *, void *);
typedef void *(*tp_filter_fn)(void *, void *, double, double, double, void *);
typedef void (*tp_draw_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
typedef char (*tp_near_fn)(void *, char);
typedef void (*tq_sim_fn)(void *, void *);
typedef char (*tq_check_fn)(void *);
typedef void **(*tq_late_fn)(void *, void **, void *);
typedef char (*tq_member_fn)(void *);
typedef void (*tq_arrive_fn)(void *, float *, double, void *, unsigned char);

/* The movsd xmm2,[r15+0xe8] before "has this window started since the last update". A thread that is not the
 * pass (in view mode, `only_thread` above 0) goes on where no window starts and reads nothing. rax is kept, no
 * flag is live, nothing is called. */
static inline unsigned x4_traffic_start_bytes(unsigned char *p, volatile DWORD *only_thread, void *after,
                                              void *skip) {
    static const unsigned char head[] = {0x50, 0x48, 0xb8}; /* push rax; mov rax,&only */
    /* mov eax,[rax]; test eax,eax; je read; cmp eax,gs:[0x48]; je read; pop rax; jmp [rip] */
    static const unsigned char mid[] = {0x8b, 0x00, 0x85, 0xc0, 0x74, 0x19, 0x65, 0x3b, 0x04, 0x25, 0x48, 0,
                                        0,    0,    0x74, 0x0f, 0x58, 0xff, 0x25, 0,    0,    0,    0};
    /* read: pop rax; movsd xmm2,[r15+0xe8]; jmp [rip] */
    static const unsigned char tail[] = {0x58, 0xf2, 0x41, 0x0f, 0x10, 0x97, 0xe8, 0,
                                         0,    0,    0xff, 0x25, 0,    0,    0,    0};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &only_thread, 8);
    n += 8;
    memcpy(p + n, mid, sizeof(mid));
    n += sizeof(mid);
    memcpy(p + n, &skip, 8);
    n += 8;
    memcpy(p + n, tail, sizeof(tail));
    n += sizeof(tail);
    memcpy(p + n, &after, 8);
    n += 8;
    return n;
}
/* The movsd [r15+0xe8],xmm12 at the update's end. Such a thread leaves the object's time alone and counts it.
 * rax and the flags are free here: the next instruction loads rax, the one behind it compares. */
static inline unsigned x4_traffic_end_bytes(unsigned char *p, volatile DWORD *only_thread, volatile LONG64 *kept,
                                            void *after) {
    static const unsigned char head[] = {0x48, 0xb8}; /* mov rax,&only */
    /* mov eax,[rax]; test eax,eax; je write; cmp eax,gs:[0x48]; je write; mov rax,&kept */
    static const unsigned char mid[] = {0x8b, 0x00, 0x85, 0xc0, 0x74, 0x26, 0x65, 0x3b, 0x04,
                                        0x25, 0x48, 0,    0,    0,    0x74, 0x1c, 0x48, 0xb8};
    static const unsigned char count[] = {0xf0, 0x48, 0xff, 0x00, 0xff, 0x25, 0, 0, 0, 0};
    /* write: movsd [r15+0xe8],xmm12; jmp [rip] */
    static const unsigned char tail[] = {0xf2, 0x45, 0x0f, 0x11, 0xa7, 0xe8, 0, 0,
                                         0,    0xff, 0x25, 0,    0,    0,    0};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &only_thread, 8);
    n += 8;
    memcpy(p + n, mid, sizeof(mid));
    n += sizeof(mid);
    memcpy(p + n, &kept, 8);
    n += 8;
    memcpy(p + n, count, sizeof(count));
    n += sizeof(count);
    memcpy(p + n, &after, 8);
    n += 8;
    memcpy(p + n, tail, sizeof(tail));
    n += sizeof(tail);
    memcpy(p + n, &after, 8);
    n += 8;
    return n;
}
/* Replay the two moves. Skip slot 16 for the observe thread or, in view, for all but the pass
 * thread. The jump targets are the native call and the instruction after it. */
static inline unsigned x4_traffic_hook_bytes(unsigned char *p, volatile DWORD *skip,
                                             volatile DWORD *only_thread, void *call, void *after) {
    static const unsigned char head[] = {0x41, 0x0f, 0x28, 0xd4, 0x48, 0x8b, 0xd6, 0x49, 0xbb};
    static const unsigned char only[] = {0x49, 0xba};
    static const unsigned char mid[] = {0x45, 0x8b, 0x1b, 0x45, 0x8b, 0x12, 0x65, 0x44, 0x3b, 0x1c,
                                        0x25, 0x48, 0,    0,    0,    0x74, 0x1e, 0x45, 0x85, 0xd2,
                                        0x74, 0x0b, 0x65, 0x44, 0x3b, 0x14, 0x25, 0x48, 0,    0,
                                        0,    0x75, 0x0e, 0xff, 0x25, 0,    0,    0,    0};
    static const unsigned char jump[] = {0xff, 0x25, 0, 0, 0, 0};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &skip, 8);
    n += 8;
    memcpy(p + n, only, sizeof(only));
    n += sizeof(only);
    memcpy(p + n, &only_thread, 8);
    n += 8;
    memcpy(p + n, mid, sizeof(mid));
    n += sizeof(mid);
    memcpy(p + n, &call, 8);
    n += 8;
    memcpy(p + n, jump, sizeof(jump));
    n += sizeof(jump);
    memcpy(p + n, &after, 8);
    n += 8;
    return n;
}
