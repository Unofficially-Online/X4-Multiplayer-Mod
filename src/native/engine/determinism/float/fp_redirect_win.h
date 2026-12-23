/* FP redirect on Windows: the hooks, stubs and patch sites of the fp redirect in X4 9.00 for Windows.
 * Every hook sits inside the code it watches, so no caller's pinned bytes change; the stubs live on one page.
 * Use it with fp_redirect.h; the Linux gate has its own sites in linux/gate_fp_redirect.h.
 * Turn on: native_gate_fp_redirect = 'shadow', 'writer' or 'redirect'; off by default, on in mixed play.
 * Limits: arms before the first admitted frame; any site or stub that changes stops the gate.
 * History: docs/native/history/fp_redirect_win.md */

/* How it works.
 * Inside the refresh 0xea1e80 the getter and M calls go to stubs on the page, and a jmp on its common tail
 * calls fr_tail_hook; its callers stay unpatched because other modules pin their code. The Windows-only
 * sites (the spline builders, the formation angle, the affine weight, the Linear step, the size radius) jump
 * to stubs that save the registers, call the shared fr_*_seen and go back. The attack capture and the drone
 * factors put their stubs on the same page (fp_attack_win.h, fp_drones_win.h). Included by core/gate.c. */

/* Entry points (callers in core/gate.c unless named).
 *   fr_arm(mode, ticks), fsp_arm(mode)     lua_fp_redirect and _solver, at the arm (UI thread)
 *   fr_check()                             gate_tick_body, every gate tick with checks; 0 stops the gate
 *   fr_owned()                             gate_sites_owned: every site, slot and stub still ours
 *   fr_restore()                           finish, at the stop
 *   fr_len_overlaps, fr_len_unpatch_copy   the gate's patch view: X4's bytes over our patches, any thread
 *   fr_status_win(out, size)               lua_fp_redirect_status, as fr_status: the status row
 *   fr_g4_slot_hook, fr_tail_hook, fr_v_hook, fr_mulps_hook, fr_size_hook, fsp_hook_w, fr_bl_hook
 *                                          called by X4 through the stubs and the swapped vtable slot
 *   fr_page, fr_rel, fr_write_jump         fp_attack_win.h and fp_drones_win.h */

/* ---- The platform's half of the shared header ---- */

#define FR_COMP_A 0x5f4
#define FR_COMP_B 0x5f8
#define FR_W_FROM_BUFFER (-0x58)
#define FR_M_PARAMS float a, float b, float c, uint64_t flag
#define FR_M_ARGS a, b, c, flag
/* rcx, rdx, r8b, xmm3, two on the stack */
#define FR_P_PARAMS void *o20, unsigned char *slot, uint64_t flag, double time, uint64_t a5, uint64_t a6
#define FR_P_ARGS o20, slot, flag, time, a5, a6
#include "determinism/float/fp_redirect.h"
/* The attack capture (its Windows part below, determinism/float/fp_attack_win.h). */
#include "determinism/float/fp_attack.h"

/* ---- X4 facts: the refresh, its sites and the page layout ---- */

#define FR_REFRESH 0xea1e80u
#define FR_REFRESH_SIZE 0xb9fu
#define FR_REFRESH_SHA "2db0c3a56629a30189d8112ee5e9dec726ddabec4805380cdb7e8a6ec4c2deff"
#define FR_M_RVA 0xea3dc0u
#define FR_M_SIZE 0x44u
#define FR_M_SHA "6b00884c932de1ad5daa186fd5f34fdfbae3475228f5d91230359013a21c7694"
#define FR_SITES 8u
#define FR_TAIL 0xea29bcu
#define FR_TAIL_BACK 0xea29c2u
#define FR_TAIL_STUB 0x80u
#define FR_TAIL_DONE 0x100u
#define FR_PARAMS_STUB 0xc0u
#define FR_MULPS_STUB 0xe0u
#define FR_V_STUB 0x100u
#define FR_WRITER_STUB 0x160u
#define FR_LEN_STUB 0x180u /* the two length stubs (below), 0x110 bytes each */
#define FR_LEN_STUB_SIZE 0x110u
#define FR_LEN_SITES 2u
#define FR_LEN_DONE 0x200u /* fr_done bits 9 and 10 */
#define FR_H_STUB 0x3a0u /* the four handle stubs, FR_LEN_STUB_SIZE bytes each */
#define FR_H_SITES 4u
#define FR_H_DONE 0x800u /* fr_done bits 11..14 */
#define FR_PG_STUB (FR_H_STUB + FR_H_SITES * FR_LEN_STUB_SIZE) /* the PointGuard angle stub (0x7e0) */
#define FR_PG_DONE 0x8000u /* fr_done bit 15 */
#define FR_AFF_STUB (FR_PG_STUB + FR_LEN_STUB_SIZE) /* the affine weight stub (0x8f0) */
#define FR_AFF_DONE 0x10000u /* fr_done bit 16 */
#define FR_BL_DONE 0x20000u /* fr_done bit 17: the BezierSpline vtable slot */
/* The velocity stub (0xa00): native's block, then a frame at +0x20 */
#define FR_VEL_STUB (FR_AFF_STUB + FR_LEN_STUB_SIZE)
#define FR_VEL_DONE 0x40000u /* fr_done bit 18 */
/* The facing factor stub (0xb30): native's block, k, then a frame at +0x20 */
#define FR_FAC_STUB (FR_VEL_STUB + 0x20u + FR_LEN_STUB_SIZE)
#define FR_FAC_DONE 0x80000u /* fr_done bit 19 */
/* The size radius stub (0xc60): jmp [rip] -> fr_size_hook */
#define FR_SZ_STUB (FR_FAC_STUB + 0x20u + FR_LEN_STUB_SIZE)
#define FR_SZ_DONE 0x100000u /* fr_done bit 20 */
/* The solver's entry stub (0xc80): jmp [rip] -> fsp_hook_w */
#define FR_SP_ENTRY_STUB (FR_SZ_STUB + 0x20u)
/* 0xca0: mov rax,rsp; mov [rax+0x18],rbx; jmp [rip] -> 0x14e4327 */
#define FR_SP_TRAMP (FR_SP_ENTRY_STUB + 0x20u)
/* fr_done bit 21: the solver's entry jump (not when the step chain's hook owns it) */
#define FR_SP_DONE 0x200000u
/* The attack capture's stubs (0xcc0..0xda0): one jmp [rip] -> hook per kind */
#define FR_FA_STUB (FR_SP_TRAMP + 0x20u)
/* The drone factor sites' stubs (0xda0..0xf60, FDR_STUB_SIZE each) */
#define FR_DR_STUB (FR_FA_STUB + 0x20u * (FA_KINDS - 1u))
#define FR_CODE (FR_DR_STUB + FDR_STUB_SIZE * FDR_SITES) /* bytes of stub code on the page (0xf60) */
#define FR_P_BLOCK 0x6dcbb0u /* the first call 0x6dc610 from its table load to the +0x0..+0x1c block's end */
#define FR_P_BLOCK_SIZE 0x1eeu
#define FR_P_BLOCK_SHA "120b298b57b3001f3ae6971073a4d86d63fb4822e1be030e0631c42d50c4f9b7"
/* the defaults struct's last movups to the writer's call (rel32 as the file has it) */
#define FR_W_SITE_BLOCK 0x6dca83u
#define FR_W_SITE_BLOCK_SIZE 0x31u
#define FR_W_SITE_BLOCK_SHA "845c9e9d967a86e07c60f19aa3293314c3f2d1d74f0cc0ad79c57ee469df3fdd"
#define FR_W_BODY 0x6db200u /* the writer and its multiplier helper 0x6db600, to that one's ret */
#define FR_W_BODY_SIZE 0x4fbu
#define FR_W_BODY_SHA "8aaec3da97c133118e58b96427cd2852fde5c97a6af460e9a647595e97fc09f7"
static const struct {
    uint32_t site, target;
    unsigned stub;
    const char *name;
} fr_sites[FR_SITES] = {
        {0xea22b3, 0x5f91b0, 0x00, "g4"},
        {0xea22ca, 0x5f9340, 0x20, "g0"},
        {0xea28fd, FR_M_RVA, 0x40, "m4"},
        {0xea2932, FR_M_RVA, 0x60, "m0"},
        {0xea1f2a, 0x6dc610, FR_PARAMS_STUB,
         "params"}, /* the first call, every path: rcx [owner+0x28], rdx slot, r8b flag, xmm3 time */
        {0x6dcbda, 0x6db200, FR_MULPS_STUB, "mulps"}, /* inside it: the branch that scales +0x0..+0xc and d */
        {0x6dcce6, 0x3dc040, FR_V_STUB,
         "v"}, /* inside it: v into rsp+0x40 (rdx), right before the max block */
        {0x6dcaaf, 0x6db200, FR_WRITER_STUB,
         "writer"}, /* inside it: the writer on the watched ships' path (rcx o20 = rdi, rdx r13, r8 rsp+0x70, r9 slot) */
};
static const unsigned char fr_tail_original[5] = {0x41, 0xbd, 0x00, 0x03,
                                                  0x00}; /* mov r13d,0x300 (its last byte stays) */

/* ---- The Windows-only sites ---- */

/* The spline length (fr_len_seen): the two composite-spline builders that inline BezierSpline::Set end every
 * segment with the same tail. A jmp over its mulss leads to a stub that saves the registers, calls
 * fr_len_seen with the segment record and the value, and jumps to the tail's end, where the flags are dead.
 * Arming refuses when an exact-reciprocal window overlaps a tail. Pins: each block through the original-byte
 * view. */
// clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
static const struct {uint32_t site,back,pin,pin_size;unsigned reg;const char *sha;} fr_len_sites[FR_LEN_SITES]={
    {0x857f71u,0x857f8cu,0x857e45u,0x159u,4,"24bd229b7ebe7a0474ffd3a6e2d35d1d190736d5c3addcd39c9075b3bd8f8bf5"},
    {0x31cc01u,0x31cc1cu,0x31cad5u,0x160u,9,"a117e928fccb5687bde699598f8312b7150b065e35bf0dcbf12a590c3870c565"}};
static const unsigned char fr_len_original[FR_LEN_SITES][5]={{0xf3,0x41,0x0f,0x59,0xe5},{0xf3,0x45,0x0f,0x59,0xcd}}; /* mulss V,xmm13 */
/* The handle length (determinism/float/fp_redirect.h fr_handle_seen): the same builders' Bezier handle length
 * where the caller left it 0, s = d * xmm8 with xmm8 = 0.333333343f (Linux divides by 3.0): mulss xmm2,xmm8
 * (f3 41 0f 59 d0, the whole instruction) right after an exact-reciprocal window that makes d = sqrt(...)
 * (the windows {0x857d11,8}, {0x857de8,8}, {0x31c9a1,8}, {0x31ca78,8} end at the sites; their trampolines
 * return there). 0x857d19 / 0x31c9a9 the out-handle (then jmp to its store [r9+rbx*8+4]), 0x857df0 / 0x31ca80
 * the in-handle (store [rcx+rbx*8+8] next). A jmp over the mulss leads to a stub (the length stub's frame, no
 * leading instruction): fr_handle_seen(which, xmm2[0], xmm8[0]); xmm2[0] = its result, lanes 1-3 as they
 * were; back after the site. Flags are dead there (comiss 0x857dbe / 0x31ca4e, ucomiss 0x857f76 / 0x31cc06
 * come first); no branch of either builder and no .text rel32 lands in bytes 1..4; xmm8 is written only by
 * the prologue's load (0x857c7b / 0x31c90b) and the epilogue. Pins: each builder from that load to its
 * in-handle's end, through the view (the windows and these sites as the file has them). */
// clang-format on
static const struct {
    uint32_t site, back;
    unsigned pin;
} fr_h_sites[FR_H_SITES] = {{0x857d19u, 0x857d1eu, 0},
                            {0x857df0u, 0x857df5u, 0},
                            {0x31c9a9u, 0x31c9aeu, 1},
                            {0x31ca80u, 0x31ca85u, 1}};
static const struct {
    uint32_t pin, pin_size;
    const char *sha;
} fr_h_pins[2] = {{0x857c7bu, 0x17au, "91d418701453a49e8e6dcd5a1a86fd8215a44e45903d8fe991816b7612090b25"},
                  {0x31c90bu, 0x17au, "b0540d91a5daf95243441ba3ed4109e47680e67f870dc5cdd76ce460311d67cf"}};
static const unsigned char fr_h_original[5] = {0xf3, 0x41, 0x0f, 0x59, 0xd0}; /* mulss xmm2,xmm8 */
/* The PointGuard angle (fr_pg_seen): PointGuardFormationShape's slot angle. A jmp on its movss of pi leads to
 * a stub that calls fr_pg_seen with rem and m+1 and goes back to the movaps that hands the angle on. Pins:
 * the whole function through the view, and pi. */
#define FR_PG_SITE 0xe9c4bcu
#define FR_PG_BACK 0xe9c4ccu
#define FR_PG_PIN 0xe9c380u
#define FR_PG_PIN_SIZE 0x27au
#define FR_PG_PIN_SHA "de55bc8f392aaeeae12e556805cb1d3087c641c6aa09f9e1daebeccd05aac051"
#define FR_PG_PI X4_RVA_RDATA_FLOAT_PI
#define FR_PG_PI_BITS 0x40490fdbu
static const unsigned char fr_pg_original[5] = {0xf3, 0x0f, 0x10, 0x05,
                                                0xf0}; /* movss xmm0,[rip+0x1e225f0], first 5 bytes */
/* the running build's bytes (x4/builds.h X4EXPECT; the macro names the array inside itself) */
#define fr_pg_original ((const unsigned char *)X4EXPECT(FR_PG_SITE, fr_pg_original, 5))
/* The highway splines (fr_bl_seen, fr_aff_seen): the highways' spline data, built in the load. (1)
 * BezierSpline's ComputeLength is reached only through its vtable slot, which is swapped: fr_bl_hook runs
 * native, then fr_bl_seen. (2) AffineSpline's constructor: a jmp on the knot weight's divss leads to a stub
 * that calls fr_aff_seen. Pins: the functions to their rets, the chord slot, and the constants 1.0 and 2.0.
 */
#define FR_BL_SLOT 0x2a84f20u
#define FR_BL_VTABLE X4_RVA_BEZIER_SPLINE_VTABLE
#define FR_BL_FN 0x14e4f20u
#define FR_BL_FN_SIZE 0xb6u
#define FR_BL_FN_SHA "8eb4375492e3517fce22cacdaa6930abbf28386484209a0abe81ed56da4285c6"
#define FR_BL_CHORD 0x14e4a20u
#define FR_BL_CHORD_SIZE 0x60u
#define FR_BL_CHORD_SHA "f9e05c4148fd736cd2ca9bb900444e7ce6cf24e80ec681977bd2c9bbd545d143"
#define FR_BL_CHORD_SLOT 0x2a84f08u
#define FR_BL_ONE X4_RVA_RDATA_FLOAT_ONE
#define FR_AFF_SITE 0x65a66eu
#define FR_AFF_BACK 0x65a676u
#define FR_AFF_PIN 0x65a580u
#define FR_AFF_PIN_SIZE 0x1c0u
#define FR_AFF_PIN_SHA "31a326aaa1f30ba766f7541aa404efc8ff455dfe92422dc45e3cc0fad5b70a32"
#define FR_AFF_TWO X4_RVA_RDATA_FLOAT_TWO
static const unsigned char fr_aff_original[5] = {0xf3, 0x0f, 0x5e, 0xd1,
                                                 0xf3}; /* divss xmm2,xmm1; the mulss's first byte */
/* The velocity (fr_vel_seen): the Linear step's velocity store on its flagged branch. A jmp on the block's
 * first movaps leads to a stub that runs the block as it stands, then calls fr_vel_seen with the bank and s;
 * every register leaves as native left it. Pins: the whole step through the view, and the block's bytes. */
#define FR_VEL_SITE 0xeb32fdu
#define FR_VEL_BACK 0xeb331eu
#define FR_VEL_BLOCK 27u
#define FR_VEL_PIN 0xeb27c0u
#define FR_VEL_PIN_SIZE 5212u
#define FR_VEL_PIN_SHA "7920e6e4ff99bf0d0c348eeab202b0a21f5e9d69c4005ba75d302eac7ea0c8a4"
static const unsigned char fr_vel_block[FR_VEL_BACK - FR_VEL_SITE] =
        {
                0x41, 0x0f, 0x28, 0xd3, 0x41, 0x0f, 0x28, 0xdb, 0x41, 0x0f, 0x14, 0xd4,
                0x41, 0x0f, 0x14, 0xdb, 0x0f, 0x16, 0xda, 0x0f, 0x59, 0x5e, 0x30, 0x0f,
                0x11, 0x5e, 0x40, 0xeb, 0x04, 0x0f, 0x11, 0x56, 0x40}; /* through the other branch's store */
#define fr_vel_original fr_vel_block /* the first 5 bytes: movaps xmm2,xmm11; the next movaps's first byte */
/* The facing factor (fr_fac_seen): the same step's facing factor. A jmp on the mulss by 2/pi leads to a stub
 * that runs the block with a copy of its constant, then calls fr_fac_seen with m and native's factor. Pins:
 * the step through the view, the block's bytes and the constant. */
#define FR_FAC_SITE 0xeb3a91u
#define FR_FAC_BACK 0xeb3aa1u
#define FR_FAC_K X4_RVA_RDATA_FLOAT_TWO_OVER_PI
#define FR_FAC_K_BITS 0x3f22f983u
static const unsigned char fr_fac_block[FR_FAC_BACK - FR_FAC_SITE] = {
        0xf3, 0x0f, 0x59, 0x0d, 0xeb, 0xa9, 0xe0, 0x01, 0x41, 0x0f, 0x28, 0xc5, 0xf3, 0x0f, 0x5c, 0xc1};
/* the running build's block (X4EXPECT); its first 5 bytes: the mulss's opcode, modrm and the rel32's first byte */
#define fr_fac_original ((const unsigned char *)X4EXPECT(FR_FAC_SITE, fr_fac_block, sizeof(fr_fac_block)))
/* The size radius (fr_size_seen): the script properties size and coresize read a box's cached radius, which
 * keeps Windows' approximate bits for boxes built before the gate arms. The getter's call is redirected to a
 * stub, fr_size_hook: native is the cached radius, ours the exact |half|. Pins: the block through the view,
 * the getter's bytes and 2.0. */
#define FR_SZ_SITE 0xd0042eu
#define FR_SZ_BLOCK 0xd0042bu
#define FR_SZ_BLOCK_SIZE 0x20u
#define FR_SZ_BLOCK_SHA "926312db027a670eb0baad0405a4be601a8c79e8b8c737f0f766708377365317"
#define FR_SZ_GETTER 0xb3520u
/* 'redirect' takes ours within 2^-9 of native: rcp(rsqrt) is within 3*2^-12 of |half| */
#define FR_SZ_NEAR_EXP 9
static const unsigned char fr_sz_original[5] = {0xe8, 0xed, 0x30, 0x3b, 0xff}; /* call 0xb3520 */
/* the running build's bytes (x4/builds.h X4EXPECT; the macro names the array inside itself) */
#define fr_sz_original ((const unsigned char *)X4EXPECT(FR_SZ_SITE, fr_sz_original, 5))
static const unsigned char fr_sz_getter[6] = {0xf3, 0x0f, 0x10, 0x41, 0x20, 0xc3};
static volatile LONG64 fr_sz_n, fr_sz_diff, fr_sz_max_ulp, fr_sz_hits, fr_sz_written, fr_sz_far;
/* The radius every box writer means: |half| with the products' sum in the writers' order, correctly rounded. */
static uint32_t fr_box_radius(const unsigned char *box) {
    float h[3];
    memcpy(h, box, 12);
    const float xx = h[0] * h[0], yy = h[1] * h[1], zz = h[2] * h[2];
    return fr_bits(sl_sqrt(xx + (yy + zz)));
}
/* ours within 2^-FR_SZ_NEAR_EXP (relative) of native: an approximate |half|; NaN, infinity or a radius set otherwise
 * is not. */
static int fr_size_near(uint32_t ours, uint32_t native) {
    const double a = (double)fr_f32(ours), b = (double)fr_f32(native);
    if (!isfinite(a) || !isfinite(b)) {
        return 0;
    }
    const double d = a > b ? a - b : b - a;
    return d <= ldexp(a < 0 ? -a : a, -FR_SZ_NEAR_EXP);
}
/* The radius the evaluator goes on with. Off or not comparing: native. 'shadow' / 'writer': native, ours compared
 * (size; size_far counts the differing ones that are not near). 'redirect': ours where near, counted in size_written. */
static uint32_t fr_size_seen(const unsigned char *box, uint32_t native) {
    InterlockedIncrement64(&fr_sz_hits);
    if (!fr_comparing()) {
        return native;
    }
    const uint32_t ours = fr_box_radius(box);
    InterlockedIncrement64(&fr_sz_n);
    if (ours == native) {
        return native;
    }
    InterlockedIncrement64(&fr_sz_diff);
    const LONG64 d = (LONG64)fr_ulp(ours, native);
    LONG64 now = fr_sz_max_ulp;
    while (d > now) {
        const LONG64 seen = InterlockedCompareExchange64(&fr_sz_max_ulp, d, now);
        if (seen == now) {
            break;
        }
        now = seen;
    }
    if (!fr_size_near(ours, native)) {
        InterlockedIncrement64(&fr_sz_far);
        return native;
    }
    if (fr_mode != FR_REDIRECT) {
        return native;
    }
    InterlockedIncrement64(&fr_sz_written);
    return ours;
}
static float fr_size_hook(const unsigned char *box) {
    uint32_t native;
    memcpy(&native, box + 0x20, 4);
    return fr_f32(fr_size_seen(box, native));
}
/* fr_status with Windows' own size radius fields appended: size=max_ulp:differing:compared size_hits
 * size_written size_far. The shared header stays as the Linux gate compiles it (its .so unchanged);
 * core/gate.c binds the Lua status here. */
static int fr_status_win(char *out, size_t cap) {
    const int n = fr_status(out, cap);
    if (n <= 0) {
        return 0;
    }
    status_row row = status_continue(out + n, cap - (size_t)n); /* the Windows fields after fr_status's row */
    status_key(&row, "size");
    status_append_i64(&row, fr_sz_max_ulp);
    status_append_text(&row, ":");
    status_append_i64(&row, fr_sz_diff);
    status_append_text(&row, ":");
    status_append_i64(&row, fr_sz_n);
    status_i64(&row, "size_hits", fr_sz_hits);
    status_i64(&row, "size_written", fr_sz_written);
    status_i64(&row, "size_far", fr_sz_far);
    const int m = status_end(&row);
    return m ? n + m : 0;
}

/* ---- The page, the solver's entry and the refresh's hooks ---- */

static unsigned char *fr_page;
static uint32_t fr_done;
/* The solver (fsp_run, safe_pos.h): the GetSafePos solver's entry (7 bytes) becomes a jmp to the entry stub;
 * the trampoline replays them and jumps on. With the step chain armed, its entry hook owns those bytes and
 * routes the call here. Pins: the solver through the view, the entry's original bytes raw. */
#define FR_SP_SOLVER X4_RVA_SAFE_POS_SOLVE
#define FR_SP_RESUME 0x14e4327u
#define FR_SP_SIZE 0x567u
#define FR_SP_SHA "20b7ad8293e574399b0f9478be79216349b1981a9c1a4faf7a9e4808153dde07"
static const unsigned char fr_sp_original[5] = {0x48, 0x8b, 0xc4, 0x48, 0x89};
typedef uint64_t (*fsp_w_fn)(void *, float *, float, float *, float, uint64_t, uint64_t, float *, float);
typedef struct {
    fsp_w_fn fn;
    float r;
    float *dir;
    float a5;
    uint64_t a6, a7;
    float *move;
    float a9;
} fsp_w_args;
static fsp_w_fn fsp_w_original; /* our trampoline, or the step chain's when its hook routes here */
static void fsp_w_native(const void *args, void *vec, float *p) {
    const fsp_w_args *a = (const fsp_w_args *)args;
    a->fn(vec, p, a->r, a->dir, a->a5, a->a6, a->a7, a->move, a->a9);
}
static uint64_t fsp_hook_w(void *vec, float *p, float r, float *dir, float a5, uint64_t a6, uint64_t a7,
                           float *move, float a9) {
    const fsp_w_args a = {fsp_w_original, r, dir, a5, a6, a7, move, a9};
    fsp_run(fsp_w_native, &a, vec, p, r, dir, a5, (int)(a7 & 0xffu), move, a9, 0);
    return 0; /* the solver returns nothing its callers read */
}
/* G4 with the slot: the refresh's path with the getters begins here. */
static float fr_g4_slot_hook(void *comp, void *o20, void *buf, void *slot) {
    fr_begin(slot);
    return fr_g4_hook(comp, o20, buf);
}
/* Every exit of the refresh, with its slot. */
static void fr_tail_hook(void *slot) {
    InterlockedIncrement64(&fr_calls);
    fr_ctx *c = fr_context(0);
    if (!c || !c->depth || c->slot != slot) {
        if (fr_comparing()) {
            InterlockedIncrement64(&fr_skipped);
        }
        return;
    } /* the flag or early path */
    fr_end(c);
}
/* The first call's v and branch (determinism/float/fp_redirect.h fr_p_new): 0x3dc040 at 0x6dcce6 (rcx ship, rdx v = rsp+0x40,
 * xmm2 time, r9, three on the stack; d is xmm7, callee-saved, which the stub passes as an eighth argument) and
 * 0x6db200 at 0x6dcbda (four arguments). K = [[0x146cf1538]+0x300] (r15, loaded at 0x6dcbb0). */
typedef uint64_t (*fr_v_fn)(void *, unsigned char *, double, uint64_t, uint64_t, uint64_t, uint64_t);
static fr_v_fn fr_native_v;
static uint64_t fr_v_hook(void *o20, unsigned char *buf, double time, uint64_t a4, uint64_t a5, uint64_t a6,
                          uint64_t a7, float d) {
    const uint64_t r = fr_native_v(o20, buf, time, a4, a5, a6, a7);
    fr_v_seen(buf, d);
    return r;
}
/* Both calls of the writer 0x6db200 (rcx o20, rdx D, r8 A, r9 slot) run through fr_writer_run: the 'mulps' branch's
 * at 0x6dcbda (marked first) and the watched ships' at 0x6dcaaf (its stub jumps straight there). */
static uint64_t fr_mulps_hook(void *a, void *b, void *c, void *e) {
    fr_mulps_seen();
    return fr_writer_run(a, b, c, e);
}
static uint32_t fr_k_read(void) {
    const unsigned char *table = NULL;
    uint32_t k = 0;
    if (!read_local(X4P(0x6cf1538u), &table, 8) || !table || !read_local(table + 0x300, &k, 4)) {
        return 0;
    }
    return k;
}
/* The writer's layout on Windows: table [0x146cf1538] (+0x5050 scale, +0x300 K, +0x318 clamp), D +0x904..+0x914,
 * multipliers +0x988..+0x994 (0x6db600), virtuals +0x1fe8..+0x2008. */
static int fr_w_read(void *o20, const unsigned char *data, const unsigned char *a, fr_w_in *in) {
    return fr_w_gather(o20, data, a, X4P(0x6cf1538u), 0x5050, 0x300, 0x318, 0x904, 0x988, 0x1fe8, in);
}
static void fr_write_jump(unsigned char *p, const void *target) {
    static const unsigned char code[6] = {0xff, 0x25, 0, 0, 0, 0};
    memcpy(p, code, 6);
    memcpy(p + 6, &target, 8);
}

/* ---- Stub writers ---- */

/* [REX.R] 0F op modrm(reg, [rsp+disp32]): movups loads (0x10) and stores (0x11) of the length stub's frame. */
static unsigned fr_len_sse(unsigned char *p, unsigned op, unsigned reg, uint32_t disp) {
    unsigned n = 0;
    if (reg >= 8) {
        p[n++] = 0x44;
    }
    p[n++] = 0x0f;
    p[n++] = (unsigned char)op;
    p[n++] = (unsigned char)(0x84 | (reg & 7) << 3);
    p[n++] = 0x24;
    memcpy(p + n, &disp, 4);
    return n + 4;
}
/* The length stub of site i (FR_LEN_STUB_SIZE bytes; the hook and back pointers at +0xf8 / +0x100):
 *   mulss V,xmm13; push rbp; mov rbp,rsp; and rsp,-16; sub rsp,0xd0; rax rcx rdx r8-r11 -> [rsp+0x20..0x58];
 *   xmm0-5 -> [rsp+0x60..0xb0]; V -> [rsp+0xc0]; mov ecx,i; lea rdx,[r10+rax]; mov r8d,[rsp+0xc0];
 *   call [rip] -> fr_len_seen; mov [rsp+0xc0],eax; xmm0-5 back; V <- [rsp+0xc0]; the GPRs back; mov rsp,rbp; pop rbp;
 *   jmp [rip] -> the tail's end. */
static void fr_stub_write(unsigned char *p, const unsigned char *first, unsigned first_n, unsigned v,
                          uint32_t which, const unsigned char *args, unsigned args_n, void *hook,
                          void *back) {
    unsigned n = 0;
    memset(p, 0xcc, FR_LEN_STUB_SIZE);
    if (first_n) {
        memcpy(p, first, first_n);
        n = first_n;
    }
    static const unsigned char enter[] = {0x55, 0x48, 0x89, 0xe5, 0x48, 0x83, 0xe4, 0xf0, 0x48, 0x81,
                                          0xec, 0xd0, 0x00, 0x00, 0x00, 0x48, 0x89, 0x44, 0x24, 0x20,
                                          0x48, 0x89, 0x4c, 0x24, 0x28, 0x48, 0x89, 0x54, 0x24, 0x30,
                                          0x4c, 0x89, 0x44, 0x24, 0x38, 0x4c, 0x89, 0x4c, 0x24, 0x40,
                                          0x4c, 0x89, 0x54, 0x24, 0x48, 0x4c, 0x89, 0x5c, 0x24, 0x50};
    memcpy(p + n, enter, sizeof(enter));
    n += sizeof(enter);
    for (unsigned r = 0; r < 6; r++) {
        n += fr_len_sse(p + n, 0x11, r, 0x60 + 0x10 * r);
    }
    n += fr_len_sse(p + n, 0x11, v, 0xc0);
    p[n++] = 0xb9;
    memcpy(p + n, &which, 4);
    n += 4; /* mov ecx,which */
    memcpy(p + n, args, args_n);
    n += args_n; /* ...; call [rip] (ff 15) */
    int32_t d = (int32_t)(0xf8 - (n + 4));
    memcpy(p + n, &d, 4);
    n += 4;
    static const unsigned char keep[] = {0x89, 0x84, 0x24, 0xc0, 0x00, 0x00, 0x00}; /* mov [rsp+0xc0],eax */
    memcpy(p + n, keep, sizeof(keep));
    n += sizeof(keep);
    for (unsigned r = 0; r < 6; r++) {
        n += fr_len_sse(p + n, 0x10, r, 0x60 + 0x10 * r);
    }
    n += fr_len_sse(p + n, 0x10, v, 0xc0);
    static const unsigned char leave[] = {0x48, 0x8b, 0x44, 0x24, 0x20, 0x48, 0x8b, 0x4c, 0x24, 0x28, 0x48,
                                          0x8b, 0x54, 0x24, 0x30, 0x4c, 0x8b, 0x44, 0x24, 0x38, 0x4c, 0x8b,
                                          0x4c, 0x24, 0x40, 0x4c, 0x8b, 0x54, 0x24, 0x48, 0x4c, 0x8b, 0x5c,
                                          0x24, 0x50, 0x48, 0x89, 0xec, 0x5d, 0xff, 0x25};
    memcpy(p + n, leave, sizeof(leave));
    n += sizeof(leave);
    d = (int32_t)(0x100 - (n + 4));
    memcpy(p + n, &d, 4);
    memcpy(p + 0xf8, &hook, 8);
    memcpy(p + 0x100, &back, 8);
}
static void fr_len_write_stub(unsigned char *p, unsigned i) {
    static const unsigned char args[] = {
            0x49, 0x8d, 0x14, 0x02, 0x44, 0x8b, 0x84,
            0x24, 0xc0, 0x00, 0x00, 0x00, 0xff, 0x15}; /* lea rdx,[r10+rax]; mov r8d,[rsp+0xc0] */
    fr_stub_write(p, fr_len_original[i], 5, fr_len_sites[i].reg, i, args, sizeof(args), (void *)fr_len_seen,
                  (void *)(X4P(fr_len_sites[i].back)));
}
/* The handle stub of site i: the same frame without a leading instruction, V = xmm2;
 *   mov ecx,i; movd edx,xmm2 (d); movd r8d,xmm8 (k); call [rip] -> fr_handle_seen; xmm2[0] = its result; back after the site. */
static void fr_h_write_stub(unsigned char *p, unsigned i) {
    static const unsigned char args[] = {0x66, 0x0f, 0x7e, 0xd2, 0x66, 0x45, 0x0f, 0x7e, 0xc0, 0xff, 0x15};
    fr_stub_write(p, NULL, 0, 2, i, args, sizeof(args), (void *)fr_handle_seen,
                  (void *)(X4P(fr_h_sites[i].back)));
}
/* The PointGuard angle stub: the same frame, V = xmm1;
 *   mov ecx,0; movd edx,xmm1 (rem); movd r8d,xmm2 (m+1); call [rip] -> fr_pg_seen; xmm1[0] = its result; back to 0xe9c4cc. */
static void fr_pg_write_stub(unsigned char *p) {
    static const unsigned char args[] = {0x66, 0x0f, 0x7e, 0xca, 0x66, 0x41, 0x0f, 0x7e, 0xd0, 0xff, 0x15};
    fr_stub_write(p, NULL, 0, 1, 0, args, sizeof(args), (void *)fr_pg_seen, (void *)(X4P(FR_PG_BACK)));
}
/* The affine weight stub: the same frame, V = xmm2;
 *   mov ecx,0; movd edx,xmm1 (sum); movd r8d,xmm0 (dp); call [rip] -> fr_aff_seen; xmm2[0] = its result; back to 0x65a676. */
static void fr_aff_write_stub(unsigned char *p) {
    static const unsigned char args[] = {0x66, 0x0f, 0x7e, 0xca, 0x66, 0x41, 0x0f, 0x7e, 0xc0, 0xff, 0x15};
    fr_stub_write(p, NULL, 0, 2, 0, args, sizeof(args), (void *)fr_aff_seen, (void *)(X4P(FR_AFF_BACK)));
}
/* The velocity stub: native's block (0xeb32fd..0xeb3317, without its jmp); jmp +3 to the frame at +0x20 (V = xmm3):
 *   mov ecx,0; mov rdx,rsi (the bank); movd r8d,xmm11 (s); call [rip] -> fr_vel_seen; xmm3[0] = its result (native's
 *   own lane 0); back to 0xeb331e. */
static void fr_vel_write_stub(unsigned char *p) {
    memset(p, 0xcc, 0x20);
    memcpy(p, fr_vel_block, FR_VEL_BLOCK);
    p[FR_VEL_BLOCK] = 0xeb;
    p[FR_VEL_BLOCK + 1] = (unsigned char)(0x20 - (FR_VEL_BLOCK + 2));
    static const unsigned char args[] = {0x48, 0x89, 0xf2, 0x66, 0x45, 0x0f, 0x7e, 0xd8, 0xff, 0x15};
    fr_stub_write(p + 0x20, NULL, 0, 3, 0, args, sizeof(args), (void *)fr_vel_seen,
                  (void *)(X4P(FR_VEL_BACK)));
}
/* The facing factor stub: mulss xmm1,[rip -> +0x18] (k's copy); movaps xmm0,xmm13; subss xmm0,xmm1; jmp +6 to
 * the frame at +0x20 (V = xmm0): mov ecx,0; mov edx,[rdi+0x98] (m); movd r8d,xmm0 (native); call [rip] ->
 * fr_fac_seen; xmm0[0] = its result; back to 0xeb3aa1. */
static void fr_fac_write_stub(unsigned char *p) {
    memset(p, 0xcc, 0x20);
    memcpy(p, fr_fac_block, sizeof(fr_fac_block));
    const int32_t k_at = 0x18 - 8;
    memcpy(p + 4, &k_at, 4); /* the mulss ends at +8 */
    p[16] = 0xeb;
    p[17] = (unsigned char)(0x20 - 18);
    const uint32_t k = FR_FAC_K_BITS;
    memcpy(p + 0x18, &k, 4);
    static const unsigned char args[] = {0x8b, 0x97, 0x98, 0x00, 0x00, 0x00, 0x66,
                                         0x41, 0x0f, 0x7e, 0xc0, 0xff, 0x15};
    fr_stub_write(p + 0x20, NULL, 0, 0, 0, args, sizeof(args), (void *)fr_fac_seen,
                  (void *)(X4P(FR_FAC_BACK)));
}
/* 0x00 mov r9,r15; jmp [rip] -> fr_g4_slot_hook | 0x20/0x40/0x60 jmp [rip] -> G0, M4, M0 hooks | 0x80 the tail:
 * mov rcx,r15; sub rsp,0x20; call [rip] -> fr_tail_hook; add rsp,0x20; mov r13d,0x300; jmp [rip] -> 0xea29c2 |
 * 0xc0 jmp [rip] -> fr_params_hook | 0xe0 -> fr_mulps_hook | 0x100 the v stub | 0x160 jmp [rip] -> fr_writer_run. */
static void fa_write_code(unsigned char *p);
static void fdr_write_code(unsigned char *p);
static void fr_write_code(unsigned char *p) {
    memset(p, 0xcc, FR_CODE);
    p[0] = 0x4d;
    p[1] = 0x89;
    p[2] = 0xf9;
    fr_write_jump(p + 3, (void *)fr_g4_slot_hook);
    fr_write_jump(p + 0x20, (void *)fr_g0_hook);
    fr_write_jump(p + 0x40, (void *)fr_m4_hook);
    fr_write_jump(p + 0x60, (void *)fr_m0_hook);
    static const unsigned char tail[] = {0x4c, 0x89, 0xf9, 0x48, 0x83, 0xec, 0x20, 0xff, 0x15, 0,
                                         0,    0,    0,    0x48, 0x83, 0xc4, 0x20, 0x41, 0xbd, 0x00,
                                         0x03, 0x00, 0x00, 0xff, 0x25, 0,    0,    0,    0};
    unsigned char *t = p + FR_TAIL_STUB;
    memcpy(t, tail, sizeof(tail));
    int32_t d = (int32_t)(0x30 - 13);
    memcpy(t + 9, &d, 4);
    d = (int32_t)(0x38 - (int32_t)sizeof(tail));
    memcpy(t + 25, &d, 4);
    void *hook = (void *)fr_tail_hook, *back = (void *)(X4P(FR_TAIL_BACK));
    memcpy(t + 0x30, &hook, 8);
    memcpy(t + 0x38, &back, 8);
    fr_write_jump(p + FR_PARAMS_STUB, (void *)fr_params_hook);
    fr_write_jump(p + FR_MULPS_STUB, (void *)fr_mulps_hook);
    /* 0x100: sub rsp,0x58; movss [rsp+0x38],xmm7; the three stack arguments down by 0x58; call [rip] -> fr_v_hook;
     * add rsp,0x58; ret (rsp 16-aligned at the call: the call site's alignment minus 8 minus 0x58). */
    static const unsigned char vstub[] = {
            0x48, 0x83, 0xec, 0x58, 0xf3, 0x0f, 0x11, 0x7c, 0x24, 0x38, 0x48, 0x8b, 0x84, 0x24, 0x80,
            0,    0,    0,    0x48, 0x89, 0x44, 0x24, 0x20, 0x48, 0x8b, 0x84, 0x24, 0x88, 0,    0,
            0,    0x48, 0x89, 0x44, 0x24, 0x28, 0x48, 0x8b, 0x84, 0x24, 0x90, 0,    0,    0,    0x48,
            0x89, 0x44, 0x24, 0x30, 0xff, 0x15, 0,    0,    0,    0,    0x48, 0x83, 0xc4, 0x58, 0xc3};
    unsigned char *s = p + FR_V_STUB;
    memcpy(s, vstub, sizeof(vstub));
    d = (int32_t)(0x48 - 0x37);
    memcpy(s + 0x33, &d, 4);
    void *vh = (void *)fr_v_hook;
    memcpy(s + 0x48, &vh, 8);
    fr_write_jump(p + FR_WRITER_STUB, (void *)fr_writer_run); /* 0x160 */
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        fr_len_write_stub(p + FR_LEN_STUB + FR_LEN_STUB_SIZE * i, i);
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        fr_h_write_stub(p + FR_H_STUB + FR_LEN_STUB_SIZE * i, i);
    }
    fr_pg_write_stub(p + FR_PG_STUB);
    fr_aff_write_stub(p + FR_AFF_STUB);
    fr_vel_write_stub(p + FR_VEL_STUB);
    fr_fac_write_stub(p + FR_FAC_STUB);
    fr_write_jump(p + FR_SZ_STUB,
                  (void *)fr_size_hook); /* the redirected call lands here; the hook returns to 0xd00433 */
    fr_write_jump(p + FR_SP_ENTRY_STUB, (void *)fsp_hook_w); /* the solver's entry jump lands here */
    memcpy(p + FR_SP_TRAMP, "\x48\x8b\xc4\x48\x89\x58\x18", 7);
    fr_write_jump(p + FR_SP_TRAMP + 7, (void *)(X4P(FR_SP_RESUME)));
    fa_write_code(p); /* the attack capture */
    fdr_write_code(p); /* the drone factors */
}
static int32_t fr_rel(uint32_t from, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(from) + 5));
}
static int32_t fr_rel_ours(unsigned i) {
    return fr_rel(fr_sites[i].site, fr_page + fr_sites[i].stub);
}
static int32_t fr_rel_native(unsigned i) {
    return fr_rel(fr_sites[i].site, X4P(fr_sites[i].target));
}
#include "determinism/float/fp_attack_win.h"
#include "determinism/float/fp_drones_win.h" /* the drone factors */

/* ---- Unwind entries ---- */

/* The page's unwind entries (x4/unwind.h), for every stub that calls from the page: the tail (jumped to from 0xea29bc:
 * sub rsp,0x20 after its mov), the v stub (called: sub rsp,0x58), the length-stub frames (jumped to from their sites, the
 * leading instruction first: push rbp; mov rbp,rsp, then rsp aligned and lowered, so rbp is the frame), and the drone
 * factor stubs (jumped to: lea rsp,[rsp-0x80]; push i; their op is called by fdr_common_w, a leaf). */
static int fr_unwind(unsigned char *p) {
    static const unwind_op_t tail[] = {UNWIND_ALLOC(7, 0x20)}, v[] = {UNWIND_ALLOC(4, 0x58)},
                             first[] = {UNWIND_PUSH(6, UW_RBP), UNWIND_FRAME(9, UW_RBP, 0)},
                             frame[] = {UNWIND_PUSH(1, UW_RBP), UNWIND_FRAME(4, UW_RBP, 0)},
                             drone[] = {UNWIND_ALLOC(5, 0x80), UNWIND_ALLOC(7, 8)};
    if (!unwind_stub_add("fp_redirect tail", p + FR_TAIL_STUB, 0x40, FR_TAIL, tail, 1) ||
        !unwind_stub_add("fp_redirect v", p + FR_V_STUB, 0x50, 0, v, 1)) {
        return 0;
    }
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (!unwind_stub_add("fp_redirect length", p + FR_LEN_STUB + FR_LEN_STUB_SIZE * i, FR_LEN_STUB_SIZE,
                             fr_len_sites[i].site, first, 2)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (!unwind_stub_add("fp_redirect handle", p + FR_H_STUB + FR_LEN_STUB_SIZE * i, FR_LEN_STUB_SIZE,
                             fr_h_sites[i].site, frame, 2)) {
            return 0;
        }
    }
    if (!unwind_stub_add("fp_redirect point guard", p + FR_PG_STUB, FR_LEN_STUB_SIZE, FR_PG_SITE, frame, 2) ||
        !unwind_stub_add("fp_redirect affine", p + FR_AFF_STUB, FR_LEN_STUB_SIZE, FR_AFF_SITE, frame, 2) ||
        !unwind_stub_add("fp_redirect velocity", p + FR_VEL_STUB + 0x20, FR_LEN_STUB_SIZE, FR_VEL_SITE, frame,
                         2) ||
        !unwind_stub_add("fp_redirect facing", p + FR_FAC_STUB + 0x20, FR_LEN_STUB_SIZE, FR_FAC_SITE, frame,
                         2)) {
        return 0;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        unsigned char *stub = p + FR_DR_STUB + FDR_STUB_SIZE * i;
        if (!unwind_stub_add("fp_drones", stub, FDR_MINI, fdr_sites[i].site, drone, 2) ||
            !unwind_stub_add("fp_drones op", stub + FDR_MINI, FDR_STUB_SIZE - FDR_MINI, 0, NULL, 0)) {
            return 0;
        }
    }
    return 1;
}

/* ---- Per-site state, reach, jumps and pins ---- */

/* 0 original, 1 ours, -1 anything else. */
static int fr_site_state(unsigned i) {
    unsigned char now[5];
    if (!read_local(X4P(fr_sites[i].site), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 1, 4);
    if (d == fr_rel_native(i)) {
        return 0;
    }
    if (fr_page && d == fr_rel_ours(i)) {
        return 1;
    }
    return -1;
}
static void fr_tail_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_TAIL, fr_page + FR_TAIL_STUB);
    memcpy(out + 1, &d, 4);
}
static int fr_tail_state(void) {
    unsigned char now[5], ours[5];
    if (!read_local(X4P(FR_TAIL), now, 5)) {
        return -1;
    }
    if (!memcmp(now, fr_tail_original, 5)) {
        return 0;
    }
    if (fr_page) {
        fr_tail_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
/* The length sites: 0 original, 1 our jmp, -1 anything else (the raw bytes: the view shows the original ones). */
static unsigned char *fr_len_stub(unsigned i) {
    return fr_page + FR_LEN_STUB + FR_LEN_STUB_SIZE * i;
}
static int fr_len_reach(unsigned i) {
    const intptr_t d = (intptr_t)fr_len_stub(i) - (intptr_t)(X4P(fr_len_sites[i].site) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_len_jump(unsigned i, unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(fr_len_sites[i].site, fr_len_stub(i));
    memcpy(out + 1, &d, 4);
}
static int fr_len_state(unsigned i) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(fr_len_sites[i].site)), 5);
    if (!memcmp(now, fr_len_original[i], 5)) {
        return 0;
    }
    if (fr_page && fr_len_reach(i)) {
        fr_len_jump(i, ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
/* The original-byte view (core/gate.c fp_patch_view) over an installed length site. */
static int fr_len_overlaps(const void *source, size_t bytes) {
    const uintptr_t a = (uintptr_t)source, b = a + bytes;
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        const uintptr_t s = (uintptr_t)(X4P(fr_len_sites[i].site));
        if (fr_done & (FR_LEN_DONE << i) && s < b && s + 5 > a) {
            return 1;
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        const uintptr_t s = (uintptr_t)(X4P(fr_h_sites[i].site));
        if (fr_done & (FR_H_DONE << i) && s < b && s + 5 > a) {
            return 1;
        }
    }
    const uintptr_t s = (uintptr_t)(X4P(FR_PG_SITE));
    if (fr_done & FR_PG_DONE && s < b && s + 5 > a) {
        return 1;
    }
    const uintptr_t f = (uintptr_t)(X4P(FR_AFF_SITE));
    if (fr_done & FR_AFF_DONE && f < b && f + 5 > a) {
        return 1;
    }
    const uintptr_t v = (uintptr_t)(X4P(FR_VEL_SITE));
    if (fr_done & FR_VEL_DONE && v < b && v + 5 > a) {
        return 1;
    }
    const uintptr_t c = (uintptr_t)(X4P(FR_FAC_SITE));
    if (fr_done & FR_FAC_DONE && c < b && c + 5 > a) {
        return 1;
    }
    const uintptr_t z = (uintptr_t)(X4P(FR_SZ_SITE));
    if (fr_done & FR_SZ_DONE && z < b && z + 5 > a) {
        return 1;
    }
    const uintptr_t e = (uintptr_t)(X4P(FR_SP_SOLVER));
    if (fr_done & FR_SP_DONE && e < b && e + 5 > a) {
        return 1;
    }
    return fa_overlaps(a, b) || fdr_overlaps(a, b); /* the attack capture, the drone factors */
}
static void fr_len_unpatch_copy(const void *source, void *copy, size_t bytes) {
    const uintptr_t a = (uintptr_t)source;
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (!(fr_done & (FR_LEN_DONE << i))) {
            continue;
        }
        const uintptr_t s = (uintptr_t)(X4P(fr_len_sites[i].site));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_len_original[i][k];
            }
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (!(fr_done & (FR_H_DONE << i))) {
            continue;
        }
        const uintptr_t s = (uintptr_t)(X4P(fr_h_sites[i].site));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_h_original[k];
            }
        }
    }
    if (fr_done & FR_PG_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_PG_SITE));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_pg_original[k];
            }
        }
    }
    if (fr_done & FR_AFF_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_AFF_SITE));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_aff_original[k];
            }
        }
    }
    if (fr_done & FR_VEL_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_VEL_SITE));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_vel_original[k];
            }
        }
    }
    if (fr_done & FR_FAC_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_FAC_SITE));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_fac_original[k];
            }
        }
    }
    if (fr_done & FR_SZ_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_SZ_SITE));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_sz_original[k];
            }
        }
    }
    if (fr_done & FR_SP_DONE) {
        const uintptr_t s = (uintptr_t)(X4P(FR_SP_SOLVER));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = fr_sp_original[k];
            }
        }
    }
    fa_unpatch_copy(a, (unsigned char *)copy, bytes); /* the attack capture */
    fdr_unpatch_copy(a, (unsigned char *)copy, bytes); /* the drone factors */
}
/* No other module has patched site i's tail (site..back): its raw bytes are what the original-byte view shows. (Not
 * fp_patch_overlaps: the exact-reciprocal view answers 'yes' for the whole image once it is armed, which it is
 * before this module in the boot; the spline length sites refused there.) */
static int fr_len_tail_clear(unsigned i) {
    unsigned char raw[0x20], viewed[0x20];
    const unsigned n = fr_len_sites[i].back - fr_len_sites[i].site;
    if (n > sizeof(raw) || !read_local(X4P(fr_len_sites[i].site), viewed, n)) {
        return 0;
    }
    memcpy(raw, (const void *)(X4P(fr_len_sites[i].site)), n);
    return !memcmp(raw, viewed, n);
}
/* The handle sites, as the length sites (0 original, 1 our jmp, -1 anything else; clear = raw bytes are what
 * the view shows; pins through the view). */
static unsigned char *fr_h_stub(unsigned i) {
    return fr_page + FR_H_STUB + FR_LEN_STUB_SIZE * i;
}
static int fr_h_reach(unsigned i) {
    const intptr_t d = (intptr_t)fr_h_stub(i) - (intptr_t)(X4P(fr_h_sites[i].site) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_h_jump(unsigned i, unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(fr_h_sites[i].site, fr_h_stub(i));
    memcpy(out + 1, &d, 4);
}
static int fr_h_state(unsigned i) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(fr_h_sites[i].site)), 5);
    if (!memcmp(now, fr_h_original, 5)) {
        return 0;
    }
    if (fr_page && fr_h_reach(i)) {
        fr_h_jump(i, ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_h_clear(unsigned i) {
    unsigned char viewed[5];
    return read_local(X4P(fr_h_sites[i].site), viewed, 5) &&
           !memcmp((const void *)(X4P(fr_h_sites[i].site)), viewed, 5);
}
static int fr_h_pins_ok(void) {
    static unsigned char block[0x200];
    for (unsigned i = 0; i < 2; i++) {
        if (fr_h_pins[i].pin_size > sizeof(block) ||
            !read_local(X4P(fr_h_pins[i].pin), block, fr_h_pins[i].pin_size) ||
            !hash_ok(block, fr_h_pins[i].pin_size, fr_h_pins[i].sha)) {
            return 0;
        }
    }
    return 1;
}
/* The PointGuard angle site, as the handle sites; clear = the raw bytes of site..back are what the view
 * shows. */
static unsigned char *fr_pg_stub(void) {
    return fr_page + FR_PG_STUB;
}
static int fr_pg_reach(void) {
    const intptr_t d = (intptr_t)fr_pg_stub() - (intptr_t)(X4P(FR_PG_SITE) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_pg_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_PG_SITE, fr_pg_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_pg_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_PG_SITE)), 5);
    if (!memcmp(now, fr_pg_original, 5)) {
        return 0;
    }
    if (fr_page && fr_pg_reach()) {
        fr_pg_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_pg_clear(void) {
    unsigned char viewed[FR_PG_BACK - FR_PG_SITE];
    return read_local(X4P(FR_PG_SITE), viewed, sizeof(viewed)) &&
           !memcmp((const void *)(X4P(FR_PG_SITE)), viewed, sizeof(viewed));
}
static int fr_pg_pins_ok(void) {
    static unsigned char block[FR_PG_PIN_SIZE];
    uint32_t pi = 0;
    return read_local(X4P(FR_PG_PIN), block, FR_PG_PIN_SIZE) &&
           hash_ok(block, FR_PG_PIN_SIZE, FR_PG_PIN_SHA) && read_local(X4P(FR_PG_PI), &pi, 4) &&
           pi == FR_PG_PI_BITS;
}
/* The affine weight site, as the PointGuard one. */
static unsigned char *fr_aff_stub(void) {
    return fr_page + FR_AFF_STUB;
}
static int fr_aff_reach(void) {
    const intptr_t d = (intptr_t)fr_aff_stub() - (intptr_t)(X4P(FR_AFF_SITE) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_aff_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_AFF_SITE, fr_aff_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_aff_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_AFF_SITE)), 5);
    if (!memcmp(now, fr_aff_original, 5)) {
        return 0;
    }
    if (fr_page && fr_aff_reach()) {
        fr_aff_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_aff_clear(void) {
    unsigned char viewed[FR_AFF_BACK - FR_AFF_SITE];
    return read_local(X4P(FR_AFF_SITE), viewed, sizeof(viewed)) &&
           !memcmp((const void *)(X4P(FR_AFF_SITE)), viewed, sizeof(viewed));
}
static int fr_aff_pins_ok(void) {
    static unsigned char block[FR_AFF_PIN_SIZE];
    uint32_t two = 0;
    return read_local(X4P(FR_AFF_PIN), block, FR_AFF_PIN_SIZE) &&
           hash_ok(block, FR_AFF_PIN_SIZE, FR_AFF_PIN_SHA) && read_local(X4P(FR_AFF_TWO), &two, 4) &&
           two == 0x40000000u;
}
/* The velocity site, as the affine one; its pins: the step through the view and the block site..back. */
static unsigned char *fr_vel_stub(void) {
    return fr_page + FR_VEL_STUB;
}
static int fr_vel_reach(void) {
    const intptr_t d = (intptr_t)fr_vel_stub() - (intptr_t)(X4P(FR_VEL_SITE) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_vel_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_VEL_SITE, fr_vel_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_vel_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_VEL_SITE)), 5);
    if (!memcmp(now, fr_vel_original, 5)) {
        return 0;
    }
    if (fr_page && fr_vel_reach()) {
        fr_vel_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_vel_clear(void) {
    unsigned char viewed[FR_VEL_BACK - FR_VEL_SITE];
    return read_local(X4P(FR_VEL_SITE), viewed, sizeof(viewed)) &&
           !memcmp((const void *)(X4P(FR_VEL_SITE)), viewed, sizeof(viewed));
}
static int fr_vel_pins_ok(void) {
    static unsigned char step[FR_VEL_PIN_SIZE];
    unsigned char block[FR_VEL_BACK - FR_VEL_SITE];
    return read_local(X4P(FR_VEL_PIN), step, FR_VEL_PIN_SIZE) &&
           hash_ok(step, FR_VEL_PIN_SIZE, FR_VEL_PIN_SHA) &&
           read_local(X4P(FR_VEL_SITE), block, sizeof(block)) && !memcmp(block, fr_vel_block, sizeof(block));
}
/* The facing factor site, as the velocity one; its pins: the step through the view, the block site..back, k.
 */
static unsigned char *fr_fac_stub(void) {
    return fr_page + FR_FAC_STUB;
}
static int fr_fac_reach(void) {
    const intptr_t d = (intptr_t)fr_fac_stub() - (intptr_t)(X4P(FR_FAC_SITE) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_fac_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_FAC_SITE, fr_fac_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_fac_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_FAC_SITE)), 5);
    if (!memcmp(now, fr_fac_original, 5)) {
        return 0;
    }
    if (fr_page && fr_fac_reach()) {
        fr_fac_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_fac_clear(void) {
    unsigned char viewed[FR_FAC_BACK - FR_FAC_SITE];
    return read_local(X4P(FR_FAC_SITE), viewed, sizeof(viewed)) &&
           !memcmp((const void *)(X4P(FR_FAC_SITE)), viewed, sizeof(viewed));
}
static int fr_fac_pins_ok(void) {
    static unsigned char step[FR_VEL_PIN_SIZE];
    unsigned char block[FR_FAC_BACK - FR_FAC_SITE];
    uint32_t k = 0;
    return read_local(X4P(FR_VEL_PIN), step, FR_VEL_PIN_SIZE) &&
           hash_ok(step, FR_VEL_PIN_SIZE, FR_VEL_PIN_SHA) &&
           read_local(X4P(FR_FAC_SITE), block, sizeof(block)) &&
           !memcmp(block, fr_fac_original, sizeof(block)) && read_local(X4P(FR_FAC_K), &k, 4) &&
           k == FR_FAC_K_BITS;
}
/* The size radius call: 0 the original call 0xb3520, 1 ours (call to the stub), -1 anything else (raw bytes);
 * clear = the raw bytes are what the view shows; pins: the block through the view, the getter, 2.0. */
static unsigned char *fr_sz_stub(void) {
    return fr_page + FR_SZ_STUB;
}
static int fr_sz_reach(void) {
    const intptr_t d = (intptr_t)fr_sz_stub() - (intptr_t)(X4P(FR_SZ_SITE) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_sz_call(unsigned char out[5]) {
    out[0] = 0xe8;
    const int32_t d = fr_rel(FR_SZ_SITE, fr_sz_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_sz_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_SZ_SITE)), 5);
    if (!memcmp(now, fr_sz_original, 5)) {
        return 0;
    }
    if (fr_page && fr_sz_reach()) {
        fr_sz_call(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_sz_clear(void) {
    unsigned char viewed[5];
    return read_local(X4P(FR_SZ_SITE), viewed, 5) && !memcmp((const void *)(X4P(FR_SZ_SITE)), viewed, 5);
}
static int fr_sz_pins_ok(void) {
    unsigned char block[FR_SZ_BLOCK_SIZE], getter[6];
    uint32_t two = 0;
    return read_local(X4P(FR_SZ_BLOCK), block, FR_SZ_BLOCK_SIZE) &&
           hash_ok(block, FR_SZ_BLOCK_SIZE, FR_SZ_BLOCK_SHA) && read_local(X4P(FR_SZ_GETTER), getter, 6) &&
           !memcmp(getter, fr_sz_getter, 6) && read_local(X4P(FR_AFF_TWO), &two, 4) && two == 0x40000000u;
}
/* The solver's entry: 0 original, 1 our jump, -1 anything else (raw bytes); clear = the raw bytes are what
 * the view shows (no other module's patch there); pins: the solver's bytes through the view. */
static unsigned char *fr_sp_stub(void) {
    return fr_page + FR_SP_ENTRY_STUB;
}
static int fr_sp_reach(void) {
    const intptr_t d = (intptr_t)fr_sp_stub() - (intptr_t)(X4P(FR_SP_SOLVER) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fr_sp_jump(unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(FR_SP_SOLVER, fr_sp_stub());
    memcpy(out + 1, &d, 4);
}
static int fr_sp_state(void) {
    unsigned char now[5], ours[5];
    memcpy(now, (const void *)(X4P(FR_SP_SOLVER)), 5);
    if (!memcmp(now, fr_sp_original, 5)) {
        return 0;
    }
    if (fr_page && fr_sp_reach()) {
        fr_sp_jump(ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
static int fr_sp_clear(void) {
    unsigned char viewed[5];
    return read_local(X4P(FR_SP_SOLVER), viewed, 5) && !memcmp((const void *)(X4P(FR_SP_SOLVER)), viewed, 5);
}
static int fr_sp_pins_ok(void) {
    static unsigned char body[FR_SP_SIZE];
    return read_local(X4P(FR_SP_SOLVER), body, FR_SP_SIZE) && hash_ok(body, FR_SP_SIZE, FR_SP_SHA) &&
           !memcmp(body, fr_sp_original, 5);
}
/* The BezierSpline vtable's ComputeLength slot: native first, then ours on a BezierSpline's segment. */
typedef void (*fr_bl_fn)(void *, uint32_t);
static void fr_bl_hook(unsigned char *segment, uint32_t n) {
    ((fr_bl_fn)(void *)(X4P(FR_BL_FN)))(segment, n);
    const void *vt = NULL;
    if (!segment || !read_local(segment, &vt, 8) || vt != (const void *)(X4P(FR_BL_VTABLE))) {
        InterlockedIncrement64(&fr_hits[FR_HIT_BL_FOREIGN]);
        return;
    }
    fr_bl_seen(segment, n);
}
/* 0 native, 1 ours, -1 anything else. */
static int fr_bl_state(void) {
    void *now = NULL;
    if (!read_local(X4P(FR_BL_SLOT), &now, 8)) {
        return -1;
    }
    if (now == (void *)(X4P(FR_BL_FN))) {
        return 0;
    }
    if (now == (void *)fr_bl_hook) {
        return 1;
    }
    return -1;
}
static int fr_bl_swap(void *expected, void *value) {
    unsigned char *p = X4P(FR_BL_SLOT);
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
static int fr_bl_pins_ok(void) {
    static unsigned char fn[FR_BL_FN_SIZE], chord[FR_BL_CHORD_SIZE];
    void *slot = NULL;
    uint32_t one = 0;
    return read_local(X4P(FR_BL_FN), fn, FR_BL_FN_SIZE) && hash_ok(fn, FR_BL_FN_SIZE, FR_BL_FN_SHA) &&
           read_local(X4P(FR_BL_CHORD), chord, FR_BL_CHORD_SIZE) &&
           hash_ok(chord, FR_BL_CHORD_SIZE, FR_BL_CHORD_SHA) && read_local(X4P(FR_BL_CHORD_SLOT), &slot, 8) &&
           slot == (void *)(X4P(FR_BL_CHORD)) && read_local(X4P(FR_BL_ONE), &one, 4) && one == 0x3f800000u;
}

/* ---- Pins, page, install and restore ---- */

static int fr_len_pins(void) {
    static unsigned char block[0x200];
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (fr_len_sites[i].pin_size > sizeof(block) ||
            !read_local(X4P(fr_len_sites[i].pin), block, fr_len_sites[i].pin_size) ||
            !hash_ok(block, fr_len_sites[i].pin_size, fr_len_sites[i].sha)) {
            return 0;
        }
    }
    return 1;
}
/* The refresh's bytes with the patched ones as the file has them, and M's. */
static int fr_pins(void) {
    static unsigned char copy[FR_REFRESH_SIZE];
    static unsigned char block[FR_P_BLOCK_SIZE], wsite[FR_W_SITE_BLOCK_SIZE], wbody[FR_W_BODY_SIZE];
    if (!read_local(X4P(FR_REFRESH), copy, FR_REFRESH_SIZE) ||
        !read_local(X4P(FR_P_BLOCK), block, FR_P_BLOCK_SIZE) || fr_tail_state() < 0) {
        return 0;
    }
    if (!read_local(X4P(FR_W_SITE_BLOCK), wsite, FR_W_SITE_BLOCK_SIZE) ||
        !read_local(X4P(FR_W_BODY), wbody, FR_W_BODY_SIZE)) {
        return 0;
    }
    for (unsigned i = 0; i < FR_SITES; i++) {
        if (fr_site_state(i) < 0) {
            return 0;
        }
        const uint32_t s = fr_sites[i].site;
        const int32_t d = fr_rel_native(i);
        if (s >= FR_REFRESH && s + 5 <= FR_REFRESH + FR_REFRESH_SIZE) {
            memcpy(copy + (s - FR_REFRESH) + 1, &d, 4);
        }
        if (s >= FR_P_BLOCK && s + 5 <= FR_P_BLOCK + FR_P_BLOCK_SIZE) {
            memcpy(block + (s - FR_P_BLOCK) + 1, &d, 4);
        }
        if (s >= FR_W_SITE_BLOCK && s + 5 <= FR_W_SITE_BLOCK + FR_W_SITE_BLOCK_SIZE) {
            memcpy(wsite + (s - FR_W_SITE_BLOCK) + 1, &d, 4);
        }
    }
    memcpy(copy + (FR_TAIL - FR_REFRESH), fr_tail_original, 5);
    unsigned char m[FR_M_SIZE];
    return hash_ok(copy, FR_REFRESH_SIZE, FR_REFRESH_SHA) &&
           hash_ok(block, FR_P_BLOCK_SIZE, FR_P_BLOCK_SHA) &&
           hash_ok(wsite, FR_W_SITE_BLOCK_SIZE, FR_W_SITE_BLOCK_SHA) &&
           hash_ok(wbody, FR_W_BODY_SIZE, FR_W_BODY_SHA) && read_local(X4P(FR_M_RVA), m, FR_M_SIZE) &&
           hash_ok(m, FR_M_SIZE, FR_M_SHA) && fr_len_pins() && fr_h_pins_ok() && fr_pg_pins_ok() &&
           fr_aff_pins_ok() && fr_bl_pins_ok() && fr_vel_pins_ok() && fr_fac_pins_ok() && fr_sz_pins_ok();
}
static unsigned char *fr_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(FR_REFRESH)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4P(FR_REFRESH));
            if (d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int fr_site_cas(unsigned i, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(fr_sites[i].site + 1, e, v, 4);
}
/* The solver first: back to native (our entry jump). */
static void fsp_restore(void) {
    if (!fsp_installed) {
        return;
    }
    if (fr_done & FR_SP_DONE && fr_sp_state() == 1) {
        unsigned char jump[5];
        fr_sp_jump(jump);
        if (view_cas_bytes(FR_SP_SOLVER, jump, fr_sp_original, 5)) {
            fr_done &= ~FR_SP_DONE;
            fsp_installed = 0;
            fsp_mode = FSP_OFF;
            fsp_stage = "restored";
        }
    }
}
static void fr_restore(void) {
    if (!fr_installed) {
        return;
    }
    fdr_restore(); /* the drone factors first: their sites back to their instructions */
    fa_restore(); /* the attack capture: its call sites back to the callees */
    fsp_restore();
    /* G4 first: no new refresh begins while the rest goes back. */
    for (unsigned i = 0; i < FR_SITES; i++) {
        if ((fr_done >> i) & 1u && fr_site_state(i) == 1 &&
            fr_site_cas(i, fr_rel_ours(i), fr_rel_native(i))) {
            fr_done &= ~(1u << i);
        }
    }
    if (fr_done & FR_TAIL_DONE && fr_tail_state() == 1) {
        unsigned char jump[5];
        fr_tail_jump(jump);
        if (view_cas_bytes(FR_TAIL, jump, fr_tail_original, 5)) {
            fr_done &= ~FR_TAIL_DONE;
        }
    }
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (fr_done & (FR_LEN_DONE << i) && fr_len_state(i) == 1) {
            unsigned char jump[5];
            fr_len_jump(i, jump);
            if (view_cas_bytes(fr_len_sites[i].site, jump, fr_len_original[i], 5)) {
                fr_done &= ~(FR_LEN_DONE << i);
            }
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (fr_done & (FR_H_DONE << i) && fr_h_state(i) == 1) {
            unsigned char jump[5];
            fr_h_jump(i, jump);
            if (view_cas_bytes(fr_h_sites[i].site, jump, fr_h_original, 5)) {
                fr_done &= ~(FR_H_DONE << i);
            }
        }
    }
    if (fr_done & FR_PG_DONE && fr_pg_state() == 1) {
        unsigned char jump[5];
        fr_pg_jump(jump);
        if (view_cas_bytes(FR_PG_SITE, jump, fr_pg_original, 5)) {
            fr_done &= ~FR_PG_DONE;
        }
    }
    if (fr_done & FR_AFF_DONE && fr_aff_state() == 1) {
        unsigned char jump[5];
        fr_aff_jump(jump);
        if (view_cas_bytes(FR_AFF_SITE, jump, fr_aff_original, 5)) {
            fr_done &= ~FR_AFF_DONE;
        }
    }
    if (fr_done & FR_BL_DONE && fr_bl_state() == 1 &&
        fr_bl_swap((void *)fr_bl_hook, (void *)(X4P(FR_BL_FN)))) {
        fr_done &= ~FR_BL_DONE;
    }
    if (fr_done & FR_VEL_DONE && fr_vel_state() == 1) {
        unsigned char jump[5];
        fr_vel_jump(jump);
        if (view_cas_bytes(FR_VEL_SITE, jump, fr_vel_original, 5)) {
            fr_done &= ~FR_VEL_DONE;
        }
    }
    if (fr_done & FR_FAC_DONE && fr_fac_state() == 1) {
        unsigned char jump[5];
        fr_fac_jump(jump);
        if (view_cas_bytes(FR_FAC_SITE, jump, fr_fac_original, 5)) {
            fr_done &= ~FR_FAC_DONE;
        }
    }
    if (fr_done & FR_SZ_DONE && fr_sz_state() == 1) {
        unsigned char call[5];
        fr_sz_call(call);
        if (view_cas_bytes(FR_SZ_SITE, call, fr_sz_original, 5)) {
            fr_done &= ~FR_SZ_DONE;
        }
    }
    if (!fr_done && !fa_done && !fdr_done) {
        fr_installed = 0;
        fr_restored = 1;
        fr_mode = FR_OFF;
    }
}
/* Before the snapshot load and the first admitted frame, on the MoveWorker; a rerun with the same mode is accepted. */

/* ---- Arm, ownership, check ---- */

static int fr_arm(int mode, uint64_t ticks) {
    if (fr_installed) {
        return stats.active && fr_mode == mode && fr_ticks == ticks;
    }
    if (!fr_arm_ready(mode, ticks)) {
        return 0;
    }
    if (fr_tail_state() != 0) {
        fr_stage = "pins";
        return 0;
    }
    for (unsigned i = 0; i < FR_SITES; i++) {
        if (fr_site_state(i) != 0) {
            fr_stage = "pins";
            return 0;
        }
    }
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (fr_len_state(i) != 0 || !fr_len_tail_clear(i)) {
            fr_stage = "pins";
            return 0;
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (fr_h_state(i) != 0 || !fr_h_clear(i)) {
            fr_stage = "pins";
            return 0;
        }
    }
    if (fr_pg_state() != 0 || !fr_pg_clear()) {
        fr_stage = "pins";
        return 0;
    }
    if (fr_aff_state() != 0 || !fr_aff_clear() || fr_bl_state() != 0) {
        fr_stage = "pins";
        return 0;
    }
    if (fr_vel_state() != 0 || !fr_vel_clear()) {
        fr_stage = "pins";
        return 0;
    }
    if (fr_fac_state() != 0 || !fr_fac_clear()) {
        fr_stage = "pins";
        return 0;
    }
    if (fr_sz_state() != 0 || !fr_sz_clear()) {
        fr_stage = "pins";
        return 0;
    }
    if (!fr_pins()) {
        fr_stage = "pins";
        return 0;
    }
    if (!fr_page) {
        fr_page = fr_alloc_page();
    }
    if (!fr_page) {
        fr_stage = "page";
        return 0;
    }
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (!fr_len_reach(i)) {
            fr_stage = "page";
            return 0;
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (!fr_h_reach(i)) {
            fr_stage = "page";
            return 0;
        }
    }
    if (!fr_pg_reach() || !fr_aff_reach() || !fr_vel_reach() || !fr_fac_reach() || !fr_sz_reach()) {
        fr_stage = "page";
        return 0;
    }
    fr_sz_n = fr_sz_diff = fr_sz_max_ulp = fr_sz_hits = fr_sz_written = fr_sz_far = 0;
    DWORD old, ignored;
    if (!VirtualProtect(fr_page, 0x1000, PAGE_READWRITE, &old)) {
        fr_stage = "page";
        return 0;
    }
    fr_write_code(fr_page);
    if (!VirtualProtect(fr_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        fr_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), fr_page, 0x1000);
    if (!fr_unwind(fr_page)) {
        fr_stage = "unwind";
        return 0;
    }
    fr_native_refresh = (fr_refresh_fn)(void *)(X4P(FR_REFRESH));
    fr_native_g4 = (fr_getter_fn)(void *)(X4P(0x5f91b0u));
    fr_native_g0 = (fr_getter_fn)(void *)(X4P(0x5f9340u));
    fr_native_m = (fr_m_fn)(void *)(X4P(FR_M_RVA));
    fr_native_params = (fr_params_fn)(void *)(X4P(0x6dc610u));
    fr_native_v = (fr_v_fn)(void *)(X4P(0x3dc040u));
    fr_native_writer = (fr_writer_fn)(void *)(X4P(FR_W_BODY));
    fr_mode = mode;
    fr_installed = 1;
    fr_restored = 0;
    fr_done = 0;
    /* The length sites first (independent of the refresh), then G0, the Ms and the first call, then the tail, G4
     * last: a refresh that begins finds the rest in place. */
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        unsigned char jump[5];
        fr_len_jump(i, jump);
        if (!view_cas_bytes(fr_len_sites[i].site, fr_len_original[i], jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_LEN_DONE << i;
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) { /* the handle sites likewise, independent of the refresh */
        unsigned char jump[5];
        fr_h_jump(i, jump);
        if (!view_cas_bytes(fr_h_sites[i].site, fr_h_original, jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_H_DONE << i;
    }
    { /* the PointGuard angle, likewise */
        unsigned char jump[5];
        fr_pg_jump(jump);
        if (!view_cas_bytes(FR_PG_SITE, fr_pg_original, jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_PG_DONE;
    }
    { /* the affine weight, likewise; then the BezierSpline vtable's ComputeLength slot */
        unsigned char jump[5];
        fr_aff_jump(jump);
        if (!view_cas_bytes(FR_AFF_SITE, fr_aff_original, jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_AFF_DONE;
        if (!fr_bl_swap((void *)(X4P(FR_BL_FN)), (void *)fr_bl_hook)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_BL_DONE;
    }
    { /* the velocity store, likewise */
        unsigned char jump[5];
        fr_vel_jump(jump);
        if (!view_cas_bytes(FR_VEL_SITE, fr_vel_original, jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_VEL_DONE;
    }
    { /* the facing factor, likewise */
        unsigned char jump[5];
        fr_fac_jump(jump);
        if (!view_cas_bytes(FR_FAC_SITE, fr_fac_original, jump, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_FAC_DONE;
    }
    { /* the size radius call, likewise (its rel32 to the stub) */
        unsigned char call[5];
        fr_sz_call(call);
        if (!view_cas_bytes(FR_SZ_SITE, fr_sz_original, call, 5)) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= FR_SZ_DONE;
    }
    for (unsigned k = 1; k <= FR_SITES; k++) {
        const unsigned i = k % FR_SITES;
        if (i == 0) {
            unsigned char jump[5];
            fr_tail_jump(jump);
            if (!view_cas_bytes(FR_TAIL, fr_tail_original, jump, 5)) {
                fr_stage = "cas";
                fr_restore();
                fr_installed = 0;
                fr_mode = FR_OFF;
                return 0;
            }
            fr_done |= FR_TAIL_DONE;
        }
        if (!fr_site_cas(i, fr_rel_native(i), fr_rel_ours(i))) {
            fr_stage = "cas";
            fr_restore();
            fr_installed = 0;
            fr_mode = FR_OFF;
            return 0;
        }
        fr_done |= 1u << i;
    }
    fr_stage = "armed";
    return 1;
}
static int fr_owned(void) {
    for (unsigned i = 0; i < FR_SITES; i++) {
        if ((fr_done >> i) & 1u && fr_site_state(i) != 1) {
            return 0;
        }
    }
    if (fr_done & FR_TAIL_DONE && fr_tail_state() != 1) {
        return 0;
    }
    for (unsigned i = 0; i < FR_LEN_SITES; i++) {
        if (fr_done & (FR_LEN_DONE << i) && fr_len_state(i) != 1) {
            return 0;
        }
    }
    for (unsigned i = 0; i < FR_H_SITES; i++) {
        if (fr_done & (FR_H_DONE << i) && fr_h_state(i) != 1) {
            return 0;
        }
    }
    if (fr_done & FR_PG_DONE && fr_pg_state() != 1) {
        return 0;
    }
    if (fr_done & FR_AFF_DONE && fr_aff_state() != 1) {
        return 0;
    }
    if (fr_done & FR_BL_DONE && fr_bl_state() != 1) {
        return 0;
    }
    if (fr_done & FR_VEL_DONE && fr_vel_state() != 1) {
        return 0;
    }
    if (fr_done & FR_FAC_DONE && fr_fac_state() != 1) {
        return 0;
    }
    if (fr_done & FR_SZ_DONE && fr_sz_state() != 1) {
        return 0;
    }
    if (fr_done & FR_SP_DONE && fr_sp_state() != 1) {
        return 0;
    }
    if (!fa_owned()) {
        return 0; /* the attack capture */
    }
    if (!fdr_owned()) {
        return 0; /* the drone factors */
    }
    unsigned char want[FR_CODE];
    fr_write_code(want);
    return !memcmp(fr_page, want, FR_CODE);
}
/* gate.fp_redirect_solver(mode), after fp_redirect (UI thread, before the first admitted frame). */
static int fsp_arm(int mode) {
    if (fsp_installed) {
        return fsp_mode == mode;
    }
    if (!fsp_arm_ready(mode)) {
        return 0;
    }
    if (!fr_sp_pins_ok()) {
        fsp_stage = "pins";
        return 0;
    }
    if (!fr_page || fr_sp_state() != 0 || !fr_sp_clear()) {
        fsp_stage = "pins";
        return 0;
    }
    if (!fr_sp_reach()) {
        fsp_stage = "page";
        return 0;
    }
    fsp_w_original = (fsp_w_fn)(void *)(fr_page + FR_SP_TRAMP);
    fsp_mode = mode;
    fsp_route = 0;
    unsigned char jump[5];
    fr_sp_jump(jump);
    if (!view_cas_bytes(FR_SP_SOLVER, fr_sp_original, jump, 5)) {
        fsp_mode = FSP_OFF;
        fsp_stage = "cas";
        return 0;
    }
    fr_done |= FR_SP_DONE;
    fsp_installed = 1;
    fsp_stage = "armed";
    return 1;
}
static int fr_check(void) {
    if (InterlockedCompareExchange64(&fr_failures, 0, 0)) {
        return 0;
    }
    if (!fr_owned()) {
        fr_stage = "site_changed";
        InterlockedIncrement64(&fr_failures);
        return 0;
    }
    return 1;
}
/* The Lua methods (determinism/float/lua/fp_redirect_lua.h) come with the gate's other ones, after its Lua ABI. */
