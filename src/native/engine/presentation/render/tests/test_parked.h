/* presentation/render/parked.h (native_gate_parked): a parked host's draw branch in FrameTick.
 * test_park is synthetic: it writes X4's two bytes into the test image and drives the module's step, check, view and
 * restore; nothing of X4 runs. test_park_native_image reads the real X4.exe (either build): the pin, the flag test,
 * the branch and both paths behind it. That X4 keeps simulating the same without the draw is a live run's proof. */
static void test_park(void) {
    unsigned char *site = park_site();
    const unsigned char was0 = site[0], was1 = site[1];
    const int pins_was = park_pins_checked;
    site[0] = 0x74;
    site[1] = 0x1f;
    park_pins_checked = 1;   /* X4's je; the pin is the native image test's */
    assert(!park_armed && park_step(5, 0) == 1 && site[0] == 0x74 && park_check());   /* off: nothing */
    assert(!park_configure(-1, 0) && !park_configure(0.5, 0) && !park_configure(3601, 0) && !park_armed);
    assert(park_configure(0, 0) && park_armed && !park_stride && park_configure(0, 1) &&
           !park_configure(30, 1));
    /* no picture at all: every step takes X4's path without the draw */
    assert(park_step(1, 0) && site[0] == 0xeb && site[1] == 0x1f && park_patched == 1 && park_skipped == 1);
    assert(park_step(2, 0) && site[0] == 0xeb && park_skipped == 2 && !park_drawn && park_check());
    {   /* a view of the code for a pin shows X4's byte */
        unsigned char copy[4];
        memcpy(copy, site - 1, 4);
        assert(park_overlaps(site - 1, 4) && fp_patch_overlaps(site - 1, 4) && !park_overlaps(site + 1, 4) &&
               !park_overlaps(site - 4, 4));
        fp_patch_view(site - 1, copy, 4);
        assert(copy[1] == 0x74 && copy[2] == 0x1f && site[0] == 0xeb);
    }
    {
        char text[256];
        int n = park_status(text, sizeof(text));
        assert(n > 0 && strstr(text, "stage=active stride=0 patched=1 skipped=2 drawn=0 failures=0 why=-"));
    }
    assert(park_restore() && site[0] == 0x74 && !park_patched && !park_armed &&
           !strcmp(park_stage, "restored"));
    assert(park_step(3, 0) == 1 && site[0] == 0x74);   /* after the stop: X4 draws every frame */
    /* one step of every 3 is drawn */
    assert(park_configure(3, 0) && !park_skipped);
    assert(park_step(1, 0) && site[0] == 0xeb);
    assert(park_step(2, 0) && site[0] == 0xeb);
    assert(park_step(3, 0) && site[0] == 0x74 && park_drawn == 1 && !park_patched && !park_overlaps(site, 1));
    assert(park_step(4, 0) && site[0] == 0xeb && park_skipped == 3);
    assert(park_draws(30, 0) && park_draws(30, 60) && !park_draws(30, 61) && !park_draws(0, 0) &&
           park_draws(1, 7));
    /* a byte that is not the module's any more: the gate stops (245), the byte stays */
    site[0] = 0x75;
    assert(!park_step(5, 0) && !park_check() && !strcmp(park_why, "site_lost") && site[0] == 0x75);
    assert(!park_step(6, 0) && site[0] == 0x75);
    assert(!park_restore() && site[0] == 0x75 && !strcmp(park_stage, "restore_failed"));
    InterlockedExchange(&park_patched, 0);
    site[0] = 0x74;
    /* a byte that was never X4's: refused, not written */
    assert(park_configure(0, 0) && park_check());
    site[0] = 0x90;
    assert(!park_step(1, 0) && !strcmp(park_why, "site_foreign") && site[0] == 0x90 && !park_patched);
    assert(park_restore() && !strcmp(park_stage, "failed"));
    site[0] = 0x74;
    /* the gate's extra frames beside it: refused before anything is written */
    assert(park_configure(0, 0));
    assert(!park_step(1, 1) && !strcmp(park_why, "extra_frames") && site[0] == 0x74 && !park_patched);
    assert(park_restore());
    /* a pin that does not match: off, X4's byte untouched */
    assert(park_configure(0, 0));
    park_pins_checked = -1;
    assert(!park_step(1, 0) && !strcmp(park_why, "pins") && site[0] == 0x74);
    assert(park_restore());
    park_pins_checked = pins_was;
    park_stage = "off";
    park_why = "-";
    park_skipped = park_drawn = 0;
    InterlockedExchange64(&park_failures, 0);
    site[0] = was0;
    site[1] = was1;
    printf("parked host: no picture, one step of every N, the pin's view, restore, foreign and lost bytes, extra frames refused PASS (synthetic)\n");
}
#include "x4/tests/graphics/minimize.h"
static void test_minimize_native_image(void) {
    unsigned char *site = minimize_site(), *pause = test_minimize_pause(), *leave = leave_site();
    unsigned char size_before[30], pause_before[25], leave_before[60];
    memcpy(size_before, site - 20, sizeof(size_before));
    memcpy(leave_before, leave - 33, sizeof(leave_before));
    memcpy(pause_before, pause, sizeof(pause_before));
    assert(!minimize_installed && minimize_owned() && minimize_pins());
    test_minimize_sites(site, pause);
    test_leave_sites(leave);
    /* The window is left already: X4's flags go, the one its way back asks for stays; a second call leaves all as it is. */
    unsigned char *suspended = X4P(MINIMIZE_SUSPEND), *paused = X4P(MINIMIZE_PAUSED), *hidden = X4P(MINIMIZE_HIDDEN);
    const unsigned char flags_before[3] = {*suspended, *paused, *hidden};
    const unsigned found_before = minimize_found;
    *suspended = *paused = *hidden = 1;
    assert(minimize_pins() && minimize_arm() && minimize_installed && minimize_owned());
    assert(!*suspended && !*paused && *hidden == 1 && minimize_found == found_before + 1);
    *suspended = 1; /* dragged by its frame, say: that is not ours */
    assert(minimize_arm() && *suspended == 1 && minimize_found == found_before + 1);
    test_minimize_destination(site, pause);
    assert(!memcmp(site - 20, size_before, 20) && !memcmp(site + 5, size_before + 25, 5));
    assert(!memcmp(pause, pause_before,
                   sizeof(pause_before))); /* other suspension paths still use both stores */
    /* Full screen left: X4 writes 0 into its suspend flag, the rest of the branch (screen mode, minimize) is X4's. */
    assert(leave[0] == 0 && !memcmp(leave - 33, leave_before, 33) &&
           !memcmp(leave + 1, leave_before + 34, sizeof(leave_before) - 34));
    site[1] ^= 1;
    assert(!minimize_owned() && !minimize_restore() && minimize_installed);
    assert(site[1] == (minimize_joined[1] ^ 1));
    site[1] ^= 1;
    leave[0] = 2;
    assert(!minimize_owned() && !minimize_restore() && minimize_installed);
    assert(leave[0] == 2 && !memcmp(site, minimize_joined, sizeof(minimize_joined)));
    leave[0] = 0;
    *suspended = 0;
    assert(minimize_restore() && !minimize_installed && minimize_restore() && minimize_pins());
    /* Nobody left it: nothing is counted. */
    assert(minimize_arm() && !*suspended && minimize_found == found_before + 1 && minimize_restore());
    /* As soon as the library is there: the two places alone, and the flags of a window left before; the arming finds them. */
    *suspended = *paused = 1;
    assert(minimize_early() && minimize_installed && !minimize_armed && minimize_owned() && !*suspended && !*paused);
    assert(minimize_early() && minimize_found == found_before + 2);
    assert(minimize_arm() && minimize_armed && minimize_owned() && minimize_found == found_before + 2);
    assert(minimize_restore() && !minimize_installed && !minimize_armed);
    assert(!memcmp(site - 20, size_before, sizeof(size_before)));
    /* A session called off before it was armed: the next copy of the library knows nothing of these places and takes them over. */
    assert(minimize_early());
    minimize_installed = 0;
    assert(minimize_early() && minimize_installed && minimize_arm() && minimize_restore());
    assert(!memcmp(site - 20, size_before, sizeof(size_before)) && !memcmp(leave - 33, leave_before, sizeof(leave_before)));
    /* One of the two only is nobody's work of ours: refused, and left as it is. */
    leave[0] = 0;
    assert(!minimize_early() && !minimize_installed && !minimize_arm() && !minimize_armed);
    assert(leave[0] == 0 && !memcmp(site - 20, size_before, sizeof(size_before)));
    leave[0] = 1;
    *suspended = flags_before[0], *paused = flags_before[1], *hidden = flags_before[2];
    assert(!memcmp(site - 20, size_before, sizeof(size_before)));
    assert(!memcmp(leave - 33, leave_before, sizeof(leave_before)));
    printf("minimized or left in full screen: WM_SIZE branch, WM_ACTIVATEAPP store, other suspend stores preserved, "
           "refusal, ownership and restore PASS\n");
}
#include "presentation/render/tests/test_streamline.h"
static void test_park_native_image(const char *path) {
    unsigned char *prior = image;
    const int pins_was = park_pins_checked;
    int32_t rel = 0;
    test_sl_setup_native_image(path);
    image = test_pmath_map(path);
    park_pins_checked = 0;
    test_minimize_native_image();
    test_picture_native_image();
    test_picture_make_image();
    test_framegen_native_image();
    test_held_sound_native_image();
    test_call_open_native_image();
    assert(hash_ok(X4P(PARK_PIN), PARK_PIN_SIZE, PARK_PIN_SHA));
    const unsigned char *at = park_site();
    assert(at == X4P(0xfa344du));
    assert(!memcmp(at - 7, "\x80\xbf\xe4\x01\x00\x00\x00",
                   7));              /* cmp byte [rdi+0x1e4],0: the frame's render flag */
    assert(at[0] == 0x74 && at[1] == 0x1f);                                    /* je 0xfa346e */
    memcpy(&rel, at + 3, 4);
    assert(at[2] == 0xe8 && X4REL(0xfa3454u, rel) == 0xfa23a0u);        /* flag 1: begin */
    memcpy(&rel, at + 13, 4);
    assert(at[12] == 0xe8 && X4REL(0xfa345eu, rel) == 0xf9ff40u);      /* the draw */
    memcpy(&rel, at + 27, 4);
    assert(at[26] == 0xe8 && X4REL(0xfa346cu, rel) == 0xfa2ba0u);      /* the present */
    assert(at[31] == 0xeb && at[32] == 0x1b); /* jmp 0xfa3489: both paths meet */
    assert(at[33] == 0x48 && at[34] == 0x8b &&
           at[35] == 0x0d); /* flag 0 (the je's target): mov rcx,[rip+...] */
    memcpy(&rel, at + 48, 4);
    assert(at[47] == 0xe8 && X4REL(0xfa3481u, rel) == 0x104d460u); /* X4's frame end without a picture */
    memcpy(&rel, at + 56, 4);
    assert(at[55] == 0xe8 && X4REL(0xfa3489u, rel) == 0xfa4030u);
    /* the first test of the flag (uploads, the render list buffer's clear and flip) is not the module's: je 0xfa33dc */
    {
        const unsigned char *first = X4P(0xfa339eu);
        assert(!memcmp(first, "\x80\xbf\xe4\x01\x00\x00\x00\x74", 8));
    }
    park_pins_checked = pins_was;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("parked host native image: the pin, the render flag's test, je over begin / draw / present, X4's path without a picture PASS\n");
}
