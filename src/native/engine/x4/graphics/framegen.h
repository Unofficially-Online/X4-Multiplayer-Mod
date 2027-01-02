/* X4's AMD frame generation (FSR 3): pictures made between X4's own. X4 hands each picture's settings to AMD's part, and
 * "on" there is the opposite of one byte of X4's own (FRAMEGEN_OFF), which X4 reads in every picture of the world (none of a
 * loading screen alone) and never writes.
 * With the byte set AMD's part is told "off" for that picture in its own way: it makes none in between and shows the rest. */
#define FRAMEGEN_PLACE 0x6cf2bc8u /* X4's object of the upscalers and the frame generation */
#define FRAMEGEN_WIDTH 0x31cu /* the picture's size it was made for; the height behind it */
#define FRAMEGEN_ON 0x25e71au /* 1: made and in use */
#define FRAMEGEN_OFF 0x25e751u /* 1: not in this picture */
#define FRAMEGEN_HEARD 0x1cd798u /* what AMD's part was told last, with the last picture that had a view: 1 on */
#define FRAMEGEN_READ 0xfae5eau /* the one place that reads FRAMEGEN_OFF */
/* X4's own word for its window being the active one, set beside the suspend flag (WM_ACTIVATEAPP). */
#define FRAMEGEN_ACTIVE 0x38f52edu
#define FRAMEGEN_ACTIVE_SITE 0x12aef05u
static int framegen_pins(void) {
    const unsigned char *read = X4P(FRAMEGEN_READ), *on = X4P(0xfae4eau), *active = X4P(FRAMEGEN_ACTIVE_SITE);
    int32_t asked, kept;
    memcpy(&asked, active + 9, 4);
    memcpy(&kept, active + 21, 4);
    /* cmp byte [r15 + off], 0; ... sete: AMD's "on" is "the byte is 0" */
    return !memcmp(read, "\x41\x80\xbf\x51\xe7\x25\x00\x00", 8) && !memcmp(read + 27, "\x0f\x94\x45\xb8", 4) &&
           !memcmp(on, "\x80\xb9\x1a\xe7\x25\x00\x00", 7) &&
           !memcmp(active, "\x48\x83\xff\x01\x0f\x94\xc0\x38\x05", 9) && !memcmp(active + 19, "\x88\x05", 2) &&
           asked == X4P(FRAMEGEN_ACTIVE) - (active + 13) && kept == X4P(FRAMEGEN_ACTIVE) - (active + 25);
}
/* X4's object in the running game; 0: none yet. */
static unsigned char *framegen_object(void) {
    unsigned char *at = 0;
    return read_local(X4P(FRAMEGEN_PLACE), &at, 8) ? at : 0;
}
/* The size X4 wants its pictures in: kept there whenever it makes its window's images, with or without frame generation. */
static int framegen_size(uint32_t size[2]) {
    const unsigned char *object = framegen_object();
    return object && read_local(object + FRAMEGEN_WIDTH, size, 2 * sizeof(*size));
}
static int32_t framegen_screen_mode(void) {
    int32_t mode;
    memcpy(&mode, X4P(LEAVE_SCREEN_MODE), 4);
    return mode;
}
/* X4's window is left as X4 itself sees it: minimized, or in full screen and not the active one. */
static int framegen_window_left(void) {
    const int32_t mode = framegen_screen_mode();
    return *X4P(MINIMIZE_HIDDEN) == 1 || (mode == 2 && !*X4P(FRAMEGEN_ACTIVE));
}
