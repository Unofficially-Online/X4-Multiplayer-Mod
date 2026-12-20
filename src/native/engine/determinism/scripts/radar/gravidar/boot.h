/* Gravidar, part: the boot drain and the publish X4 calls, deferred while the session runs. */

static uint64_t gravidar_boot_skipped, gravidar_boot_resets, gravidar_boot_drains;
/* A pass in flight when frame 1 was admitted posted load-time events around tick 1: wait once for an idle
 * worker when boot phase 3 is entered, before frame 1 runs. */
static int gravidar_boot_drain(void) {
    void *worker = *(void **)(X4P(0x6cf1650));
    if (!worker) {
        return 0;
    }
    int ok = gravidar_wait(worker, 5000);
    if (ok) {
        gravidar_again_queue_dropped += gravidar_clear_command_list_locked(worker);
        ++gravidar_boot_drains;
    }
    return ok;
}
static void gravidar_defer(void *worker, unsigned char reset) {
    if (stats.active && boot_phase == 3) {
        if (reset) {
            InterlockedIncrement64(&gravidar_failures);
        }
        return;
    }
    /* An ungated pass while the load completes raced the first gated frame: with the time sync, it waits. */
    if (gravidar_time_sync && stats.active && boot_mode && (boot_phase == 1 || boot_phase == 2)) {
        if (!reset) {
            ++gravidar_boot_skipped;
            return;
        }
        ++gravidar_boot_resets;
    }
    gravidar_early_clamp();
    ((gravidar_publish_fn)(X4P(GRAVIDAR_PUBLISH)))(worker, reset);
}
