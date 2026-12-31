/* Join types part: the records (records.h), the tables of one capture or one package, and the engine's
 * pointers. Included by session/join/join_parts.h in the C build, by the Rust shell rust.h otherwise. */

#include "session/join/join/records.h"

/* ---- The tables ---- */

/* Everything captured at one boundary or read from one package. */
typedef struct {
    join_gate_rec gate;
    join_ctx_rec *ctx;
    uint32_t nctx;
    join_wake_rec *wake;
    uint32_t nwake;
    join_vec_rec *vec;
    uint32_t nvec;
    join_md_rec *md;
    uint32_t nmd;
    join_id_rec *ids;
    uint32_t nids;
    char *modules;
    size_t modules_len;
    uint32_t nmodules;
    char *lua;
    size_t lua_len;
    uint32_t nlua; /* the probe's own session state (native_gate_join_core.lua providers) */
    join_health_rec *health;
    uint32_t nhealth;
    join_pose_rec *pose;
    uint32_t npose; /* the world side table (version 2) */
    join_shield_rec *shield;
    uint32_t nshield;
    join_nav_rec *nav;
    uint32_t nnav;
    join_attn_rec *attn;
    uint32_t nattn; /* version 3 */
    join_key_rec *keys;
    uint32_t nkeys;
    join_path_rec *path;
    uint32_t npath;
    join_region_rec *region;
    uint32_t nregion; /* version 4 */
    join_flight_rec *flight;
    uint32_t nflight;
    join_spline_rec *spline;
    uint32_t nspline; /* version 5 */
    join_agent_rec *agent;
    uint32_t nagent; /* version 6 */
    join_route_rec *route;
    uint32_t nroute; /* version 7 */
    join_param_rec *param;
    uint32_t nparam;
    join_dock_rec *dock;
    uint32_t ndock; /* version 8 */
    join_steer_rec *steer;
    uint32_t nsteer;
    join_route_rec *steerpt;
    uint32_t nsteerpt; /* version 9 */
    join_solver_rec *solver;
    uint32_t nsolver;
    join_bullet_rec *bullet;
    uint32_t nbullet; /* version 10 */
    join_grav_rec *grav;
    uint32_t ngrav;
    join_gravc_rec *gravc;
    uint32_t ngravc;
    join_gravs_rec *gravs;
    uint32_t ngravs; /* version 11 */
    join_splm_rec *splm;
    uint32_t nsplm;
    join_splme_rec *splme;
    uint32_t nsplme;
    join_spline_rec *splmseg;
    uint32_t nsplmseg; /* version 12 */
    join_gravn_rec *gravn;
    uint32_t ngravn;
    join_gravp_rec *gravp;
    uint32_t ngravp;
    join_gravq_rec *gravq;
    uint32_t ngravq;
    join_jobe_rec *jobe;
    uint32_t njobe;
    join_evqt_rec *evqt;
    uint32_t nevqt;
    join_gravd_rec *gravd;
    uint32_t ngravd;
    join_viewk_rec *viewk;
    uint32_t nviewk;
    join_viewkc_rec *viewkc;
    uint32_t nviewkc;
    join_viewf_rec *viewf;
    uint32_t nviewf;
    join_viewp_rec *viewp;
    uint32_t nviewp;
    join_shoot_rec *shoot;
    uint32_t nshoot;
    join_attk_rec *attk;
    uint32_t nattk;
    join_livef_rec *livef;
    uint32_t nlivef;
    join_spec_rec *spec;
    uint32_t nspec;
    join_navc_rec *navc;
    uint32_t nnavc;
    join_jobs_rec *jobs;
    uint32_t njobs;
    join_gone_rec *gone;
    uint32_t ngone;
    join_body_rec *body;
    uint32_t nbody;
    join_bupd_rec *bupd;
    uint32_t nbupd;
    join_ldc_rec *ldc;
    uint32_t nldc;
    join_navt_rec *navt;
    uint32_t nnavt;
    join_nmesh_rec *nmesh;
    uint32_t nnmesh;
    join_noct_rec *noct;
    uint32_t nnoct;
    join_agtt_rec *agtt;
    uint32_t nagtt;
    join_agcb_rec *agcb;
    uint32_t nagcb;
    join_pbnk_rec *pbnk;
    uint32_t npbnk;
    join_pend_rec *pend;
    uint32_t npend;
    join_gravb_rec *gravb;
    uint32_t ngravb;
    join_viewl_rec *viewl;
    uint32_t nviewl;
    join_ikv_rec *ikv;
    uint32_t nikv;
    join_rcnt_rec *rcnt;
    uint32_t nrcnt;
    join_ecos_rec *ecos;
    uint32_t necos;
    join_shpw_rec *shpw;
    uint32_t nshpw;
    join_trdn_rec *trdn;
    uint32_t ntrdn;
    join_npca_rec *npca;
    uint32_t nnpca;
    join_jobg_rec *jobg;
    uint32_t njobg;
    join_code_rec *code;
    uint32_t ncode;
    join_engr_rec *engr;
    uint32_t nengr;
    join_shgr_rec *shgr;
    uint32_t nshgr;
    join_bnds_rec *bnds;
    uint32_t nbnds;
    join_omgs_rec *omgs;
    uint32_t nomgs;
    join_resv_rec *resv;
    uint32_t nresv;
    join_solver_rec *pcsv;
    uint32_t npcsv;
    join_conn_rec *conn;
    uint32_t nconn;
    join_warp_rec *warp;
    uint32_t nwarp;
    join_ares_rec *ares;
    uint32_t nares;
    join_lstn_rec *lstn;
    uint32_t nlstn;
    join_undk_rec *undk;
    uint32_t nundk;
    join_srcs_rec *srcs;
    uint32_t nsrcs;
    join_fobj_rec *fobj;
    uint32_t nfobj;
    join_cuei_rec *cuei;
    uint32_t ncuei;
    join_anis_rec *anis;
    uint32_t nanis;
    join_anil_rec *anil;
    uint32_t nanil;
    join_zref_rec *zref;
    uint32_t nzref;
    join_sref_rec *sref;
    uint32_t nsref;
    join_pmod_rec *pmod;
    uint32_t npmod;
    join_need_rec *need;
    uint32_t nneed;
    join_acct_rec *acct;
    uint32_t nacct;
    join_kids_rec *kids;
    uint32_t nkids;
    join_door_rec *door;
    uint32_t ndoor;
    join_dron_rec *dron;
    uint32_t ndron;
    join_refp_rec *refp;
    uint32_t nrefp;
    join_spwn_rec *spwn;
    uint32_t nspwn;
    join_dkey_rec *dkey;
    uint32_t ndkey;
    join_defr_rec *defr;
    uint32_t ndefr;
    join_bclk_rec *bclk;
    uint32_t nbclk;
    join_hwcf_rec *hwcf;
    uint32_t nhwcf;
    join_turt_rec *turt;
    uint32_t nturt;
    join_smov_rec *smov;
    uint32_t nsmov;
    join_bayf_rec *bayf;
    uint32_t nbayf;
    join_rrcs_rec *rrcs;
    uint32_t nrrcs;
    join_viewm_rec *viewm;
    uint32_t nviewm;
    join_adapt_rec *adapt;
    uint32_t nadapt;
    join_plan_rec *plans;
    uint32_t nplans;
    join_spoken_rec *spoken;
    uint32_t nspoken;
    join_speaker_rec *speakers;
    uint32_t nspeakers;
    join_pickup_rec *pickups;
    uint32_t npickups;
    join_turn_rec *turns;
    uint32_t nturns;
    join_fuse_rec *fuses;
    uint32_t nfuses;
    join_clip_rec *clips;
    uint32_t nclips;
    uint64_t *rows;
    uint32_t nrows;
    uint64_t *scenes;
    uint32_t nscenes;
    uint64_t *cells;
    uint32_t ncells;
    unsigned char save_sha[32];
    uint64_t save_bytes;
    uint32_t flags, version;
} join_tables;
/* Where a reader of CELLS stands (package_read.h, x4/join/rock_cells.h). */
typedef struct {
    const uint64_t *w;
    uint32_t n, at;
} join_cells_cursor;

/* ---- The engine ---- */

/* The engine as the module sees it; tests build a synthetic one. */
typedef void *(*join_tree_insert_fn)(void *tree, void **out, const double *key, const uintptr_t *ctx);
typedef void *(*join_tree_erase_fn)(void *tree, void **out, void *node);
typedef struct {
    unsigned char *director, *scheduler;
    uint32_t *md_seq;
    uintptr_t ctx_vtable, cue_vtable;
    uintptr_t ctx_head, ctx_tail; /* the addresses of the context list's head and tail pointers */
    join_tree_insert_fn insert;
    join_tree_erase_fn erase;
} join_engine;

/* ---- The key caches (keys.h) ---- */

/* A root's or a static cue's key, cached by its address (keys.h; admit_ai_md.h reads the static cues'). */
typedef struct {
    uintptr_t at;
    uint64_t key;
} join_key_cache;
#define JOIN_ROOTS 4096u

/* ---- The package's buffer ---- */

/* The package's bytes as they are written (package_write.h; the callers free data). */
typedef struct {
    unsigned char *data;
    size_t size, cap;
    int failed;
    int one_sum; /* a package with one sum and no hashes (join_package_build_own); in what was room before */
} join_buf;
