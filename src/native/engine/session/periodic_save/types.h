/* Periodic save, part: X4's compress-flag read, the gzip volume's free space, the states, the arming's and
 * the jobs' records and the job count; it defines no variable and no function. Included first by
 * periodic_save.h, and by periodic_save/rust.h when the module is Rust. */

#include <winioctl.h> /* the save folder's volume: StorageDeviceSeekPenaltyProperty (WIN32_LEAN_AND_MEAN leaves it out) */
#define PSAVE_FLAG_READ 0x9f0f3au /* in GameClass::Save (JOIN_SAVE): movzx r14d or esi, byte [rip+d32] */
/* free bytes the save folder's volume needs for the raw XML (the largest saves: ~1.6 GB) */
#define PSAVE_GZIP_FREE ((uint64_t)8u << 30)
enum {
    PSAVE_IDLE,
    PSAVE_ARMED,
    PSAVE_DONE,
    PSAVE_FAILED,
    PSAVE_SAVED,
    PSAVE_HASHING
};
/* psave_quit's answer: nothing armed or hashing, the save and its jobs done, the armed save not made (the
 * row says why), a job still running at PSAVE_QUIT_WAIT_MS. */
enum {
    PSAVE_QUIT_NONE,
    PSAVE_QUIT_WRITTEN,
    PSAVE_QUIT_CANCELLED,
    PSAVE_QUIT_UNFINISHED
};
#define PSAVE_QUIT_WAIT_MS 8000u /* the quit's longest wait for the save jobs (X4's own save: about 5 s) */
#define PSAVE_QUIT_POLL_MS 20u /* the quit's sleep between two looks at the jobs */
typedef struct {
    int state, raw, level, gzip;
    uint64_t tick, drop, save_us;
    uintptr_t mw_tls;
    WCHAR folder[MAX_PATH];
    char name[32], why[64];
} psave_state;
/* A save X4 made: its hash and the older save's drop, on its own thread. The job's thread writes the result first and
 * the state last (interlocked); the step's side reads the state first. */
typedef struct {
    volatile LONG state;
    int first_gz, written_raw, gzip;
    unsigned seq;
    uint64_t tick, drop, bytes, save_us, gzip_us;
    WCHAR folder[MAX_PATH];
    char name[32], why[64];
    unsigned char sha[32];
    HANDLE thread;
} psave_job;
/* with threads; one more (the last) for a save while all eight still hash, on the step */
#define PSAVE_JOBS 8
/* The save folder's mpsave folder made (or there already), through dir (WCHAR[MAX_PATH]): the Rust
 * build's boundary (an import); the C module's boundary makes it inline. */
#define PSAVE_MPSAVE_FOLDER(dir, folder)                         \
    (_snwprintf((dir), MAX_PATH, L"%lsmpsave", (folder)) >= 0 && \
     (CreateDirectoryW((dir), NULL) || GetLastError() == ERROR_ALREADY_EXISTS))
