/* The shakes' age in the tests: slot 54 answers a link's byte at +0x10 (2: a fault); the detach counts and gives the next. */
static volatile LONG64 test_pwcam_detached;
static unsigned char test_pwcam_finished(void *link) {
    const unsigned char v = ((unsigned char *)link)[0x10];
    if (v == 2) {
        *(volatile int *)(uintptr_t)8 = 1;
    }
    return v == 1;
}
static unsigned char test_pwcam_never(void *link) {
    (void)link;
    return 0;
}
static void *test_pwcam_detach(void *link, unsigned char free) {
    unsigned char *next = NULL;
    memcpy(&next, (unsigned char *)link + PWCAM_NEXT, 8);
    assert(free == 1);
    InterlockedIncrement64(&test_pwcam_detached);
    return next;
}
/* A walking slot's camera (players/camera/pilot_walk_camera.h): in the scope the camera's chain is empty while the eye presents
 * a walk and every link is one of the two seated controllers; slot 1's chain back at the exit; other links, a seated
 * slot, a chain X4 changed in the scope, a long chain; slots 2 and 3 alike. The image test reads what the module relies on. */
static void test_pilot_walk_camera(void) {
    static unsigned char camera[0x900], head[0x100], cockpit[0x100], anim[0x100],
            links[PWCAM_LINKS + 1][0x100];
    static void *vt_anchor[64], *vt_head[64], *vt_anim[64], *vt_shake[64];
    vt_anchor[1 + PWCAM_FINISHED_SLOT] = (void *)test_pwcam_never;
    vt_head[1 + PWCAM_FINISHED_SLOT] = (void *)test_pwcam_never;
    vt_shake[1 + PWCAM_FINISHED_SLOT] = (void *)test_pwcam_finished;
    const pwcam_detach_fn saved_detach = pwcam_detach;
    pwcam_detach = test_pwcam_detach;
    static unsigned char fpc[0x40];
    unsigned char *saved_vt[3] = {pwcam_vtables[0], pwcam_vtables[1], pwcam_vtables[2]};
    int saved_on = pwcam_on;
    unsigned char *saved_walk = peye_walk_fpc;
    int saved_published = peye_published;
    pwcam_reset();
    void *const anchor_vt = &vt_anchor[1], *const head_vt = &vt_head[1], *const shake_vt = &vt_shake[1];
    pwcam_vtables[0] = anchor_vt;
    pwcam_vtables[1] = head_vt;
    pwcam_vtables[2] = shake_vt;
    pwcam_on = 1;
    void *a = &vt_anchor[1], *h = &vt_head[1], *x = &vt_anim[1], *none = NULL;
    unsigned char *link = cockpit;
    /* slot 1's seated chain: the UI anchor controller, then the cockpit head controller */
    memcpy(head, &a, 8);
    memcpy(head + PWCAM_NEXT, &link, 8);
    memcpy(cockpit, &h, 8);
    memcpy(cockpit + PWCAM_NEXT, &none, 8);
    link = head;
    memcpy(camera + PWCAM_CHAIN, &link, 8);
    unsigned char *const first_link = head; /* the chain as X4 holds it: a pointer to the first link */
    for (unsigned k = 2; k <= 3; k++) { /* slots 2 and 3: the same scope rules */
        pslot_slot s;
        memset(&s, 0, sizeof(s));
        s.seated = 1;
        s.walking = 1;
        peye_walk_fpc = fpc;
        peye_published = 1;
        const LONG64 scopes = pwcam_scopes, lost0 = pwcam_lost;
        pwcam_enter(camera, &s);
        unsigned char *now = NULL;
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(pwcam_open && !now && pwcam_scopes == scopes + 1); /* as after X4's own stand-up: no chain */
        pwcam_leave();
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(!pwcam_open && now == head && pwcam_lost == lost0); /* slot 1's chain back, nothing unlinked */
        memcpy(&now, head + PWCAM_NEXT, 8);
        assert(now == cockpit);
        /* seated (the eye's stage 'seat'): X4's seated path skips the chain, nothing changes */
        s.walking = 0;
        pwcam_enter(camera, &s);
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(!pwcam_open && now == head);
        s.walking = 1;
        peye_walk_fpc = NULL;
        pwcam_enter(camera, &s);
        assert(!pwcam_open);
        peye_walk_fpc = fpc;
        peye_published = 0;
        pwcam_enter(camera, &s);
        assert(!pwcam_open);
        peye_published = 1;
        /* a cutscene's animation controller on the chain: left as it is, named */
        {
            unsigned char *third = anim;
            memcpy(anim, &x, 8);
            memcpy(anim + PWCAM_NEXT, &none, 8);
            memcpy(cockpit + PWCAM_NEXT, &third, 8);
            const LONG64 other = pwcam_other;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(!pwcam_open && now == head && pwcam_other == other + 1);
            memcpy(cockpit + PWCAM_NEXT, &none, 8);
        }
        /* X4 wrote the chain inside the scope: its value stays, counted */
        {
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            unsigned char *mine = anim;
            memcpy(camera + PWCAM_CHAIN, &mine, 8);
            const LONG64 lost = pwcam_lost;
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == anim && pwcam_lost == lost + 1);
            memcpy(camera + PWCAM_CHAIN, &first_link, 8);
        }
        /* off, no chain, no camera */
        pwcam_on = 0;
        pwcam_enter(camera, &s);
        assert(!pwcam_open);
        pwcam_on = 1;
        memcpy(camera + PWCAM_CHAIN, &none, 8);
        pwcam_enter(camera, &s);
        assert(!pwcam_open);
        memcpy(camera + PWCAM_CHAIN, &first_link, 8);
        pwcam_enter(NULL, &s);
        assert(!pwcam_open);
        (void)k;
    }
    /* a chain longer than the walk's bound (a battle's shakes, or a loop): off whole as well, counted, back at the exit */
    {
        for (unsigned i = 0; i <= PWCAM_LINKS; i++) {
            unsigned char *next = i < PWCAM_LINKS ? links[i + 1] : NULL;
            memcpy(links[i], &a, 8);
            memcpy(links[i] + PWCAM_NEXT, &next, 8);
        }
        unsigned char *first = links[0], *now = NULL;
        memcpy(camera + PWCAM_CHAIN, &first, 8);
        pslot_slot s;
        memset(&s, 0, sizeof(s));
        s.seated = 1;
        s.walking = 1;
        peye_walk_fpc = fpc;
        peye_published = 1;
        pwcam_enter(camera, &s);
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(pwcam_open && !now && pwcam_long == 1);
        pwcam_leave();
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(now == first);
        {
            unsigned char *loop = links[0];
            memcpy(links[1] + PWCAM_NEXT, &loop, 8);
        } /* a loop: the same */
        pwcam_enter(camera, &s);
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(pwcam_open && !now && pwcam_long == 2);
        pwcam_leave();
        memcpy(&now, camera + PWCAM_CHAIN, 8);
        assert(now == first);
        memcpy(camera + PWCAM_CHAIN, &first_link, 8);
    }
    {
        char row[128];
        assert(pwcam_status(row, sizeof(row)) && !strncmp(row, " walk_cam=1/4/2/2", 17) &&
               strstr(row, " seat_cam=0/0/0/0/2"));
    }
    /* seated (the eye's stage 'seat'): the head link off the chain, nothing written into a link */
    {
        static unsigned char hl[0x100], al[0x100];
        const int saved_seat_on = pwcam_seat_on, saved_seat_mode = peye_seat_mode;
        pwcam_reset();
        pwcam_seat_on = 1;
        unsigned char *now = NULL, *p_hl = hl, *p_al = al;
        for (unsigned k = 2; k <= 3; k++) { /* slots 2 and 3 */
            pslot_slot s;
            memset(&s, 0, sizeof(s));
            s.seated = 1;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            peye_published = 1;
            /* X4's seated chain: the CockpitHead link first, then the UIAnchorCamera link */
            memcpy(hl, &h, 8);
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            memcpy(al, &a, 8);
            memcpy(al + PWCAM_NEXT, &none, 8);
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            const LONG64 seat0 = pwcam_seat_scopes, whole0 = pwcam_seat_whole, lost0 = pwcam_lost,
                         other0 = pwcam_other;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && now == al &&
                   pwcam_seat_scopes == seat0 + 1); /* the chain from the head's next link */
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(!pwcam_open && now == hl && pwcam_lost == lost0);
            memcpy(&now, hl + PWCAM_NEXT, 8);
            assert(now == al);
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(!now);
            /* the head link second: the whole chain off, then back */
            memcpy(al + PWCAM_NEXT, &p_hl, 8);
            memcpy(hl + PWCAM_NEXT, &none, 8);
            memcpy(camera + PWCAM_CHAIN, &p_al, 8);
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_whole == whole0 + 1);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == al);
            /* no head link: nothing to take off */
            memcpy(al + PWCAM_NEXT, &none, 8);
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(!pwcam_open && now == al);
            /* the head alone: the chain empty */
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_scopes == seat0 + 2);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            /* a zoom or a cutscene on the chain: left as it is */
            {
                unsigned char *third = anim;
                memcpy(anim, &x, 8);
                memcpy(anim + PWCAM_NEXT, &none, 8);
                memcpy(al + PWCAM_NEXT, &third, 8);
                pwcam_enter(camera, &s);
                memcpy(&now, camera + PWCAM_CHAIN, 8);
                assert(!pwcam_open && now == hl && pwcam_other == other0 + 1);
                memcpy(al + PWCAM_NEXT, &none, 8);
            }
            /* X4 wrote the chain in the scope: its value stays, counted */
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            {
                unsigned char *mine = anim;
                memcpy(camera + PWCAM_CHAIN, &mine, 8);
            }
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == anim && pwcam_lost == lost0 + 1);
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            /* off; the eye with X4's head movement (the D pose); not published: X4's chain */
            pwcam_seat_on = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            pwcam_seat_on = 1;
            peye_seat_mode = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            peye_seat_mode = 1;
            peye_published = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            peye_published = 1;
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            /* walking with both on: the walking rule, the whole chain */
            s.walking = 1;
            peye_seat_mode = 0;
            peye_walk_fpc = fpc;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            (void)k;
        }
        {
            char row[128];
            assert(pwcam_status(row, sizeof(row)) && !strncmp(row, " walk_cam=1/2/2/2", 17) &&
                   strstr(row, " seat_cam=1/6/2/0/0"));
        } /* head first: 3 per slot */
        pwcam_seat_on = saved_seat_on;
        peye_seat_mode = saved_seat_mode;
    }
    /* An effect's shake on the chain: slot 1's shots shook client k's UI. Seated, the chain with the shake comes off
     * whole in the scope and goes back as it was; walking, the walking rule takes it off; X4's own chain otherwise. Slots 2,
     * 3 and 8: the same. */
    {
        static unsigned char hl[0x100], al[0x100], sk[0x100];
        const int saved_seat_on = pwcam_seat_on, saved_seat_mode = peye_seat_mode;
        pwcam_reset();
        pwcam_seat_on = 1;
        void *k_vt = &vt_shake[1];
        unsigned char *now = NULL, *p_hl = hl, *p_al = al, *p_sk = sk;
        for (unsigned k = 2; k <= 8; k += (k == 3 ? 5 : 1)) {
            pslot_slot s;
            memset(&s, 0, sizeof(s));
            s.seated = 1;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            peye_published = 1;
            /* a shake pushed in front: shake, head, UI anchor */
            memcpy(sk, &k_vt, 8);
            memcpy(sk + PWCAM_NEXT, &p_hl, 8);
            memcpy(hl, &h, 8);
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            memcpy(al, &a, 8);
            memcpy(al + PWCAM_NEXT, &none, 8);
            memcpy(camera + PWCAM_CHAIN, &p_sk, 8);
            const LONG64 shake0 = pwcam_seat_shake, other0 = pwcam_other, lost0 = pwcam_lost;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_shake == shake0 + 1 &&
                   pwcam_other == other0); /* the whole chain off */
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(!pwcam_open && now == sk && pwcam_lost == lost0);
            memcpy(&now, sk + PWCAM_NEXT, 8);
            assert(now == hl);
            memcpy(&now, hl + PWCAM_NEXT, 8);
            assert(now == al); /* no link written */
            /* the shake behind the head and the UI anchor: the same */
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            memcpy(al + PWCAM_NEXT, &p_sk, 8);
            memcpy(sk + PWCAM_NEXT, &none, 8);
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_shake == shake0 + 2);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            /* a shake without a head link: off as well */
            memcpy(camera + PWCAM_CHAIN, &p_al, 8);
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_shake == shake0 + 3);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == al);
            /* with a cutscene's link beside the shake: left as it is, named */
            {
                unsigned char *third = anim;
                memcpy(anim, &x, 8);
                memcpy(anim + PWCAM_NEXT, &none, 8);
                memcpy(sk + PWCAM_NEXT, &third, 8);
                pwcam_enter(camera, &s);
                memcpy(&now, camera + PWCAM_CHAIN, 8);
                assert(!pwcam_open && now == al && pwcam_other == other0 + 1);
                memcpy(sk + PWCAM_NEXT, &none, 8);
            }
            /* the seated rule off, or the eye with X4's head movement: X4's chain, shake and all */
            pwcam_seat_on = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            pwcam_seat_on = 1;
            peye_seat_mode = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            peye_seat_mode = 1;
            /* walking: the walking rule takes the chain off with the shake on it */
            s.walking = 1;
            peye_seat_mode = 0;
            peye_walk_fpc = fpc;
            const LONG64 walk0 = pwcam_scopes;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_scopes == walk0 + 1);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == al);
            memcpy(al + PWCAM_NEXT, &none, 8);
            (void)k;
        }
        {
            char row[128];
            assert(pwcam_status(row, sizeof(row)) && strstr(row, " seat_cam=1/0/0/9/0"));
        } /* three per slot */
        /* a fight's chain: the head, the UI anchor and more shakes than the walk's bound (seated): off whole, counted long */
        {
            static unsigned char many[PWCAM_LINKS + 4][0x100];
            pslot_slot s;
            memset(&s, 0, sizeof(s));
            s.seated = 1;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            peye_published = 1;
            unsigned char *p = many[0];
            memcpy(hl, &h, 8);
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            memcpy(al, &a, 8);
            memcpy(al + PWCAM_NEXT, &p, 8);
            for (unsigned i = 0; i < PWCAM_LINKS + 4; i++) {
                unsigned char *next = i + 1 < PWCAM_LINKS + 4 ? many[i + 1] : NULL;
                memcpy(many[i], &k_vt, 8);
                memcpy(many[i] + PWCAM_NEXT, &next, 8);
            }
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            const LONG64 long0 = pwcam_long;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_long == long0 + 1);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(now == many[0]);
            /* twenty shakes, under the bound: off whole, counted shake */
            {
                unsigned char *end = NULL;
                memcpy(many[19] + PWCAM_NEXT, &end, 8);
            }
            const LONG64 shake1 = pwcam_seat_shake;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_shake == shake1 + 1);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl);
            memcpy(al + PWCAM_NEXT, &none, 8);
        }
        pwcam_seat_on = saved_seat_on;
        peye_seat_mode = saved_seat_mode;
    }
    /* The shakes' age at the exit (the render ran without the chain): finished shakes off through the detach, at the head
     * of the chain or after the link before; unfinished ones, the head and the anchor stay; nothing when the scope did not
     * take the chain or X4 wrote it; a fault ends the ageing. Slots 2, 3 and 8 alike. */
    {
        static unsigned char s1[0x100], hl[0x100], al[0x100], s2[0x100], s3[0x100];
        const int saved_seat_on = pwcam_seat_on, saved_seat_mode = peye_seat_mode;
        pwcam_reset();
        pwcam_seat_on = 1;
        void *k_vt = &vt_shake[1];
        unsigned char *now = NULL, *p_s1 = s1, *p_hl = hl, *p_al = al, *p_s2 = s2, *p_s3 = s3;
        for (unsigned k = 2; k <= 8; k += (k == 3 ? 5 : 1)) {
            pslot_slot s;
            memset(&s, 0, sizeof(s));
            s.seated = 1;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            peye_published = 1;
            /* a fight's chain: shake 1 (over), head, anchor, shake 2 (not yet), shake 3 (over) */
            memcpy(s1, &k_vt, 8);
            memcpy(s1 + PWCAM_NEXT, &p_hl, 8);
            memcpy(hl, &h, 8);
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            memcpy(al, &a, 8);
            memcpy(al + PWCAM_NEXT, &p_s2, 8);
            memcpy(s2, &k_vt, 8);
            memcpy(s2 + PWCAM_NEXT, &p_s3, 8);
            memcpy(s3, &k_vt, 8);
            memcpy(s3 + PWCAM_NEXT, &none, 8);
            s1[0x10] = 1;
            s2[0x10] = 0;
            s3[0x10] = 1;
            memcpy(camera + PWCAM_CHAIN, &p_s1, 8);
            const LONG64 aged0 = pwcam_aged, detached0 = test_pwcam_detached, shake0 = pwcam_seat_shake;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now && pwcam_seat_shake == shake0 + 1);
            assert(pwcam_aged == aged0 && test_pwcam_detached == detached0); /* nothing aged in the scope */
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl && pwcam_aged == aged0 + 2 &&
                   test_pwcam_detached == detached0 + 2); /* shake 1 off the head of the chain */
            memcpy(&now, hl + PWCAM_NEXT, 8);
            assert(now == al);
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(now == s2);
            memcpy(&now, s2 + PWCAM_NEXT, 8);
            assert(!now); /* shake 3 off after shake 2 */
            /* the next scope: nothing over, nothing off */
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl && pwcam_aged == aged0 + 2);
            /* walking: the same at its exit */
            s2[0x10] = 1;
            s.walking = 1;
            peye_seat_mode = 0;
            peye_walk_fpc = fpc;
            pwcam_enter(camera, &s);
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(pwcam_open && !now);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl && pwcam_aged == aged0 + 3);
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(!now);
            s.walking = 0;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            /* the scope did not take the chain (the rule off): X4's render ages it itself, nothing here */
            memcpy(al + PWCAM_NEXT, &p_s2, 8);
            memcpy(s2 + PWCAM_NEXT, &none, 8);
            pwcam_seat_on = 0;
            pwcam_enter(camera, &s);
            assert(!pwcam_open);
            pwcam_leave();
            assert(pwcam_aged == aged0 + 3);
            pwcam_seat_on = 1;
            /* X4 wrote the chain in the scope: its value stays, nothing aged */
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            {
                unsigned char *mine = s2;
                memcpy(camera + PWCAM_CHAIN, &mine, 8);
            }
            const LONG64 lost0 = pwcam_lost;
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == s2 && pwcam_lost == lost0 + 1 && pwcam_aged == aged0 + 3);
            memcpy(al + PWCAM_NEXT, &none, 8);
            memcpy(camera + PWCAM_CHAIN, &p_hl, 8);
            (void)k;
        }
        {
            char row[160];
            assert(pwcam_status(row, sizeof(row)) && strstr(row, " cam_aged=9/0"));
        }
        /* a fault in slot 54: the chain stays as it is, the ageing ends, counted */
        {
            pslot_slot s;
            memset(&s, 0, sizeof(s));
            s.seated = 1;
            peye_walk_fpc = NULL;
            peye_seat_mode = 1;
            peye_published = 1;
            memcpy(hl + PWCAM_NEXT, &p_al, 8);
            memcpy(al + PWCAM_NEXT, &p_s2, 8);
            memcpy(s2 + PWCAM_NEXT, &none, 8);
            s2[0x10] = 2;
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            pwcam_leave();
            memcpy(&now, camera + PWCAM_CHAIN, 8);
            assert(now == hl && pwcam_age_faults == 1 && pwcam_age_stopped);
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(now == s2);
            s2[0x10] = 1;
            pwcam_enter(camera, &s);
            assert(pwcam_open);
            pwcam_leave();
            memcpy(&now, al + PWCAM_NEXT, 8);
            assert(now == s2); /* stopped */
            {
                char row[160];
                assert(pwcam_status(row, sizeof(row)) && strstr(row, " cam_aged=9/1"));
            }
            memcpy(al + PWCAM_NEXT, &none, 8);
        }
        pwcam_seat_on = saved_seat_on;
        peye_seat_mode = saved_seat_mode;
    }
    pwcam_detach = saved_detach;
    pwcam_reset();
    pwcam_vtables[0] = saved_vt[0];
    pwcam_vtables[1] = saved_vt[1];
    pwcam_vtables[2] = saved_vt[2];
    pwcam_on = saved_on;
    peye_walk_fpc = saved_walk;
    peye_published = saved_published;
    printf("pilot walk camera: a walking slot's camera without slot 1's seated chain, a seated slot's without the head link, and "
           "without an effect's shake (slots 2, 3 and 8), in the scope; every pointer back; the shakes aged at its exit\n");
}
/* The image: the pinned routines, the two controllers' classes and slots, and GetOffset's test of the chain. */
static void test_pilot_walk_camera_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    unsigned count = nt.FileHeader.NumberOfSections;
    assert(fread(sections, sizeof(*sections), count, f) == count);
    static unsigned char bytes[0x400];
    for (unsigned i = 0; i < PWCAM_PIN_COUNT; i++) {
        assert(test_pnat_file_bytes(f, sections, count, pwcam_pin_table[i].rva, pwcam_pin_table[i].size,
                                    bytes) &&
               hash_ok(bytes, pwcam_pin_table[i].size, pwcam_pin_table[i].sha));
    }
/* the two vtables: their class names (the column object's type descriptor), IsOfClass and the pose */
#define TEST_PWCAM_CLASS(vt_va, name)                                                                       \
    do {                                                                                                    \
        uint64_t col_va = 0;                                                                                \
        unsigned td = 0;                                                                                    \
        char text[64];                                                                                      \
        assert(test_pnat_file_raw(f, sections, count, (unsigned)((vt_va) - 0x140000000ULL) - 8, 8, bytes)); \
        memcpy(&col_va, bytes, 8);                                                                          \
        assert(test_pnat_file_raw(f, sections, count, (unsigned)(col_va - 0x140000000ULL) + 12, 4, bytes)); \
        memcpy(&td, bytes, 4);                                                                              \
        assert(test_pnat_file_raw(f, sections, count, td + 16, sizeof(text), (unsigned char *)text));       \
        text[sizeof(text) - 1] = 0;                                                                         \
        assert(!strcmp(text, name));                                                                        \
    } while (0)
    TEST_PWCAM_CLASS(0x140000000ULL + x4_rva(PWCAM_UIANCHOR_VTABLE),
                     ".?AVUIAnchorCameraMovementController@U@@");
    TEST_PWCAM_CLASS(0x140000000ULL + x4_rva(PWCAM_HEAD_VTABLE),
                     ".?AVCockpitHeadCameraMovementController@U@@");
    TEST_PWCAM_CLASS(0x140000000ULL + x4_rva(PWCAM_SHAKE_VTABLE), ".?AVShakingCameraMovementController@U@@");
    {
        uint64_t v;
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_UIANCHOR_VTABLE, 8 * 8, bytes));
        memcpy(&v, bytes + 8 * PWCAM_ISA_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(0x6f7d90u));
        memcpy(&v, bytes + 8 * PWCAM_POSE_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_POSE_FN));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_HEAD_VTABLE, 8 * 8, bytes));
        memcpy(&v, bytes + 8 * PWCAM_ISA_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(0x9778e0u));
        memcpy(&v, bytes + 8 * PWCAM_POSE_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_POSE_FN));
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
        assert(test_pnat_file_bytes(f,sections,count,PWCAM_SHAKE_VTABLE,8*8,bytes));
        memcpy(&v,bytes+8*PWCAM_ISA_SLOT,8);assert(v==0x140000000ULL+x4_rva(PWCAM_SHAKE_ISA));memcpy(&v,bytes+8*PWCAM_POSE_SLOT,8);assert(v==0x140000000ULL+x4_rva(PWCAM_POSE_FN));}
    /* the effect element that makes the shake: 0xb0 bytes (mov ecx,0xb0 / call the allocator), its vtable stored at 0xd65231 */
    {   static const unsigned char size[]={0xb9,0xb0,0x00,0x00,0x00};int32_t rel;
        assert(test_pnat_file_bytes(f,sections,count,0xd651b4u,sizeof(size),bytes) && !memcmp(bytes,size,sizeof(size)));
        // clang-format on
        assert(test_pnat_file_bytes(f, sections, count, 0xd65231u, 7, bytes) && bytes[0] == 0x48 &&
               bytes[1] == 0x8d && bytes[2] == 0x05);
        memcpy(&rel, bytes + 3, 4);
        assert(X4REL(0xd65238u, rel) == PWCAM_SHAKE_VTABLE);
    }
    /* the hit jolt (made at 0xd7a63e): its class, the chain's pose every link class shares in slot 6, its own pose
     * in slot 49 (which fpc_base swaps) and slot 54, over */
    TEST_PWCAM_CLASS(0x140000000ULL + x4_rva(0x2bae460u), ".?AVTranslationCameraMovementController@U@@");
    {
        uint64_t v;
        assert(test_pnat_file_bytes(f, sections, count, 0x2bae460u, 55 * 8, bytes));
        memcpy(&v, bytes + 8 * PWCAM_POSE_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_POSE_FN));
        memcpy(&v, bytes + 8 * 49, 8);
        assert(v == 0x140000000ULL + x4_rva(0x989a10u));
        memcpy(&v, bytes + 8 * PWCAM_FINISHED_SLOT, 8);
        assert(v == 0x140000000ULL + x4_rva(0x977ce0u));
    }
    /* class 0xc and class 7: the classes 7176f0 and d89840 take off (IsOfClass: bt imm64 with the class) */
    {
        uint64_t mask;
        assert(test_pnat_file_bytes(f, sections, count, 0x6f7d90u, 0x1b, bytes));
        unsigned at = 0;
        for (; at + 10 <= 0x1b; at++) {
            if (bytes[at] == 0x48 && bytes[at + 1] == 0xb9) {
                break;
            }
        }
        assert(at + 10 <= 0x1b);
        memcpy(&mask, bytes + at + 2, 8);
        assert(mask == 0x3004001028ULL && (mask >> 0xc & 1));
        assert(test_pnat_file_bytes(f, sections, count, 0x9778e0u, 0x1b, bytes));
        for (at = 0; at + 10 <= 0x1b; at++) {
            if (bytes[at] == 0x48 && bytes[at + 1] == 0xb9) {
                break;
            }
        }
        assert(at + 10 <= 0x1b);
        memcpy(&mask, bytes + at + 2, 8);
        assert(mask == 0x30040000a8ULL && (mask >> 7 & 1));
    }
    /* GetOffset: cmp qword [rsi+0x20],0 / je (no chain: the anchor's pose only), then d7d2e0's answer */
    {
        static const unsigned char test[] = {0x48, 0x83, 0x7e, 0x20, 0x00, 0x0f, 0x84};
        assert(test_pnat_file_bytes(f, sections, count, 0x97a413u, sizeof(test), bytes) &&
               !memcmp(bytes, test, sizeof(test)));
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
        assert(test_pnat_file_bytes(f,sections,count,0x97a468u,5,bytes) && bytes[0]==0xe8);
        int32_t rel;memcpy(&rel,bytes+1,4);assert(X4REL(0x97a46du,rel)==0xd7d2e0u);}
    /* 9828a0 unlinks through the camera's +0x20 (mov rax,[rcx+0x20]) and each link's +0x80 (lea rbx,[rax+0x80]) */
    {   static const unsigned char head[]={0x48,0x8b,0x41,0x20},next[]={0x48,0x8d,0x98,0x80,0x00,0x00,0x00};
        assert(test_pnat_file_bytes(f,sections,count,0x9828b9u,sizeof(head),bytes) && !memcmp(bytes,head,sizeof(head)));
        assert(test_pnat_file_bytes(f,sections,count,0x9828e0u,sizeof(next),bytes) && !memcmp(bytes,next,sizeof(next)));}
    /* d83220, a seated head: the camera's +0x590 (movups xmm0,[rax+0x590]), then its chain (mov rsi,[rax+0x20]);
     * 574ef0, the HUD scene seated: the seat's UI anchor (two calls of 75d110), GetOffset otherwise */
    {   static const unsigned char local[]={0x0f,0x10,0x80,0x90,0x05,0x00,0x00},chain[]={0x48,0x8b,0x70,0x20};
        assert(test_pnat_file_bytes(f,sections,count,0xd83244u,sizeof(local),bytes) && !memcmp(bytes,local,sizeof(local)));
        // clang-format on
        assert(test_pnat_file_bytes(f, sections, count, 0xd83280u, sizeof(chain), bytes) &&
               !memcmp(bytes, chain, sizeof(chain)));
        static const unsigned calls[][2] = {
                {0x57506bu, 0x97a300u}, {0x5750fau, 0x75d110u}, {0x575138u, 0x75d110u}};
        for (unsigned i = 0; i < 3; i++) {
            int32_t rel;
            assert(test_pnat_file_bytes(f, sections, count, calls[i][0], 5, bytes) && bytes[0] == 0xe8);
            memcpy(&rel, bytes + 1, 4);
            assert(X4REL(calls[i][0] + 5u, rel) == calls[i][1]);
        }
    }
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    /* the render ages the chain first: mov rbx,[rcx+0x20] / call [rax+0x1b0] (slot 54), U::Camera slot 3; slot 54 of the shake
     * (0x977bf0), of the head and of the UI anchor (0xb38c0: xor al,al / ret); 0x675f50 takes the link's next (+0x80) */
    {   uint64_t v;static const unsigned char render[]={0x48,0x8b,0x59,0x20},slot54[]={0xff,0x90,0xb0,0x01,0x00,0x00},never[]={0x32,0xc0,0xc3},
            next[]={0x48,0x8b,0xb1,0x80,0x00,0x00,0x00},detach[]={0xb2,0x01,0x48,0x8b,0xc8,0xe8};
        assert(test_pnat_file_bytes(f,sections,count,0x983172u,sizeof(render),bytes) && !memcmp(bytes,render,sizeof(render)));
        // clang-format on
        assert(test_pnat_file_bytes(f, sections, count, 0x983186u, sizeof(slot54), bytes) &&
               !memcmp(bytes, slot54, sizeof(slot54)));
        assert(test_pnat_file_bytes(f, sections, count, 0x983199u, 10, bytes) &&
               !memcmp(bytes, detach, sizeof(detach)));
        int32_t rel;
        memcpy(&rel, bytes + 6, 4);
        assert(X4REL(0x9831a3u, rel) == PWCAM_DETACH);
        assert(test_pnat_file_bytes(f, sections, count, 0x2bae1b8u, 8, bytes));
        memcpy(&v, bytes, 8);
        assert(v == 0x140000000ULL + x4_rva(0x983160u));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_SHAKE_VTABLE + 8 * PWCAM_FINISHED_SLOT, 8,
                                    bytes));
        memcpy(&v, bytes, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_SHAKE_FINISHED));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_HEAD_VTABLE + 8 * PWCAM_FINISHED_SLOT, 8,
                                    bytes));
        memcpy(&v, bytes, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_NEVER));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_UIANCHOR_VTABLE + 8 * PWCAM_FINISHED_SLOT, 8,
                                    bytes));
        memcpy(&v, bytes, 8);
        assert(v == 0x140000000ULL + x4_rva(PWCAM_NEVER));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_NEVER, sizeof(never), bytes) &&
               !memcmp(bytes, never, sizeof(never)));
        assert(test_pnat_file_bytes(f, sections, count, PWCAM_DETACH + 0xa, sizeof(next), bytes) &&
               !memcmp(bytes, next, sizeof(next)));
    }
#undef TEST_PWCAM_CLASS
    fclose(f);
    printf("pilot walk camera image: GetOffset's chain test, the two seated controllers' and the effects' shake class, the seated "
           "head offset, the render's ageing of the chain and pins\n");
}
