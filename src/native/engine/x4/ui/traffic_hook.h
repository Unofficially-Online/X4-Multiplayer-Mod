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

/* Who is asking: the pass leaves a mark, the address of a local of its own; whoever runs less than this many
 * bytes below it on the stack is the pass. No other thread's stack can lie there. Never ask by the thread's
 * number in a stub: `cmp eax,gs:[0x48]` says no to every thread on a Mac (0.29.1 to 0.29.5.4: the pass itself
 * was refused, and the Mac threw craft out of the traffic that the other PCs kept). 0 is no mark: everybody
 * writes. 1 is above no stack: nobody does. */
#define X4_TRAFFIC_STACK_SPAN 0x10000u

/* The movsd xmm2,[r15+0xe8] before "has this window started since the last update". Who is not the pass (in
 * view mode, `only` above 0) goes on where no window starts and reads nothing. rax is kept, no flag is live,
 * nothing is called. */
static inline unsigned x4_traffic_start_bytes(unsigned char *p, volatile LONG64 *only, void *after,
                                              void *skip) {
    static const unsigned char head[] = {0x50, 0x48, 0xb8}; /* push rax; mov rax,&only */
    /* mov rax,[rax]; test rax,rax; je read; sub rax,rsp; cmp rax,span; jb read; pop rax; jmp [rip] */
    static const unsigned char mid[] = {0x48, 0x8b, 0x00, 0x48, 0x85, 0xc0, 0x74, 0x1a, 0x48,
                                        0x2b, 0xc4, 0x48, 0x3d, 0,    0,    1,    0,    0x72,
                                        0x0f, 0x58, 0xff, 0x25, 0,    0,    0,    0};
    /* read: pop rax; movsd xmm2,[r15+0xe8]; jmp [rip] */
    static const unsigned char tail[] = {0x58, 0xf2, 0x41, 0x0f, 0x10, 0x97, 0xe8, 0,
                                         0,    0,    0xff, 0x25, 0,    0,    0,    0};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &only, 8);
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
/* The movsd [r15+0xe8],xmm12 at the update's end. Who is not the pass leaves the object's time alone and
 * counts in `kept`; every write counts in `own`, the same number on every PC in view mode. rax and the flags
 * are free here: the next instruction loads rax, the one behind it compares. */
static inline unsigned x4_traffic_end_bytes(unsigned char *p, volatile LONG64 *only, volatile LONG64 *kept,
                                            volatile LONG64 *own, void *after) {
    static const unsigned char head[] = {0x48, 0xb8}; /* mov rax,&only */
    /* mov rax,[rax]; test rax,rax; je write; sub rax,rsp; cmp rax,span; jb write; mov rax,&kept */
    static const unsigned char mid[] = {0x48, 0x8b, 0x00, 0x48, 0x85, 0xc0, 0x74, 0x27, 0x48, 0x2b, 0xc4,
                                        0x48, 0x3d, 0,    0,    1,    0,    0x72, 0x1c, 0x48, 0xb8};
    static const unsigned char count[] = {0xf0, 0x48, 0xff, 0x00}; /* lock inc qword [rax] */
    static const unsigned char jump[] = {0xff, 0x25, 0, 0, 0, 0};
    static const unsigned char write[] = {0xf2, 0x45, 0x0f, 0x11, 0xa7, 0xe8, 0, 0, 0}; /* the movsd */
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &only, 8);
    n += 8;
    memcpy(p + n, mid, sizeof(mid));
    n += sizeof(mid);
    memcpy(p + n, &kept, 8);
    n += 8;
    memcpy(p + n, count, sizeof(count));
    n += sizeof(count);
    memcpy(p + n, jump, sizeof(jump));
    n += sizeof(jump);
    memcpy(p + n, &after, 8);
    n += 8;
    /* write: mov rax,&own; lock inc; the store; back */
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &own, 8);
    n += 8;
    memcpy(p + n, count, sizeof(count));
    n += sizeof(count);
    memcpy(p + n, write, sizeof(write));
    n += sizeof(write);
    memcpy(p + n, jump, sizeof(jump));
    n += sizeof(jump);
    memcpy(p + n, &after, 8);
    n += 8;
    return n;
}
/* Replay the two moves. Skip slot 16 for the observe pass or, in view, for all but the pass. The jump targets
 * are the native call and the instruction after it. */
static inline unsigned x4_traffic_hook_bytes(unsigned char *p, volatile LONG64 *skip, volatile LONG64 *only,
                                             void *call, void *after) {
    static const unsigned char head[] = {0x41, 0x0f, 0x28, 0xd4, 0x48, 0x8b, 0xd6, 0x49, 0xbb};
    static const unsigned char second[] = {0x49, 0xba};
    /* mov r11,[r11]; sub r11,rsp; cmp r11,span; jb after; mov r10,[r10]; test r10,r10; je call; sub r10,rsp;
     * cmp r10,span; jae after; call: jmp [rip] */
    static const unsigned char mid[] = {0x4d, 0x8b, 0x1b, 0x4c, 0x2b, 0xdc, 0x49, 0x81, 0xfb, 0,    0,
                                        1,    0,    0x72, 0x22, 0x4d, 0x8b, 0x12, 0x4d, 0x85, 0xd2, 0x74,
                                        0x0c, 0x4c, 0x2b, 0xd4, 0x49, 0x81, 0xfa, 0,    0,    1,    0,
                                        0x73, 0x0e, 0xff, 0x25, 0,    0,    0,    0};
    static const unsigned char jump[] = {0xff, 0x25, 0, 0, 0, 0};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &skip, 8);
    n += 8;
    memcpy(p + n, second, sizeof(second));
    n += sizeof(second);
    memcpy(p + n, &only, 8);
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
