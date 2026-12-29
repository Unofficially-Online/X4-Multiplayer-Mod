/* Step watch part: the constants and types tests and the kept C part use. Included first by
 * diagnostics/watches/step_watch.h and by the generated rust.h. */

#include <psapi.h>

/* Where the main thread is (the marks). */
#define SWATCH_PERIOD_MS 250u
#define SWATCH_SAMPLES 6u
#define SWATCH_HANGS 64u /* a periodic save (about 3 s) is one; a session of hours has dozens */
#define SWATCH_DEPTH 24u
#define SWATCH_MODULES 384u
#define SWATCH_FRAME 1 /* X4's frame function (the original) */
#define SWATCH_LOOP 2 /* X4's main loop, between two of the gate's frames */
#define SWATCH_GATE 3 /* the gate's own code, not its relay wait */
#define SWATCH_PASS 4 /* waiting for a traffic or region pass to park */

/* The module table's rows, a watched thread, and one look at the process's figures. */
typedef struct {
    uintptr_t base, end;
    char name[40];
} swatch_module;
typedef struct {
    DWORD id;
    HANDLE handle;
    unsigned char *teb;
} swatch_thread;
typedef struct {
    uint64_t ws, peak_ws, commit, faults, avail_phys, load;
    uint64_t io_read, io_write, io_other, io_reads, io_writes;
    uint64_t kernel, user, main_cpu, frame_cpu; /* 100 ns */
    int64_t at; /* performance counter */
} swatch_figures;
/* Windows functions resolved at arming (psapi, ntdll). */
typedef BOOL(WINAPI *swatch_enum_fn)(HANDLE, HMODULE *, DWORD, LPDWORD);
typedef DWORD(WINAPI *swatch_name_fn)(HANDLE, HMODULE, LPSTR, DWORD);
typedef BOOL(WINAPI *swatch_memory_fn)(HANDLE, PPROCESS_MEMORY_COUNTERS, DWORD);
typedef LONG(NTAPI *swatch_query_fn)(HANDLE, int, PVOID, ULONG, PULONG);
typedef LONG(NTAPI *swatch_system_fn)(ULONG, PVOID, ULONG, PULONG);
/* The busy notice: from 3 s into a stretch, once a second, up to 120 s (the watch thread). */
#define SWATCH_BUSY_AFTER_MS 3000u
#define SWATCH_BUSY_EVERY_MS 1000u
#define SWATCH_BUSY_MAX_MS 120000u

/* The process's threads with their CPU times, from SystemProcessInformation. The 64-bit layout read: the
 * process entry is 0x100 bytes (HardFaultCount +0x10, UniqueProcessId +0x50), then thread entries of 0x50
 * bytes (KernelTime +0, UserTime +8, the thread id +0x30, ContextSwitches +0x40, ThreadState +0x44,
 * WaitReason +0x48). */
#define SWATCH_THREADS 1024u
#define SWATCH_TOP 3u
#define SWATCH_EXTRA 3u
#define SWATCH_KERNEL_PCT 10u
#define SWATCH_CPU_LIST 8u
#define SWATCH_LOADERS 3u
#define SWATCH_STAND_MS 1000u /* a stretch this long gets its STEP_HANG_STAND row */
#define SWATCH_STAND_STACKS 48u /* the sleeping threads whose stacks a stand compares, at most */
#define SWATCH_RELAY_MS 2000u /* a wait for the relay this long gets a STEP_HANG_RELAY row */
#define SWATCH_RELAY_EVERY_MS 10000u /* one row at most this often; the next counts the others */
#define SWATCH_RELAY_ROWS 512u /* a process writes at most (about 80 KB) */
#define SWATCH_SYS_FIRST (4u << 20)
#define SWATCH_SYS_MAX (64u << 20)
typedef struct {
    DWORD id;
    uint32_t switches, state, wait;
    uint64_t kernel, user;
} swatch_tinfo;
typedef struct {
    swatch_tinfo t[SWATCH_THREADS];
    unsigned n;
    uint64_t hard_faults;
    int64_t at;
} swatch_ttable;

/* After a world teardown: TEARDOWN_SAMPLE lines up to this many polls (20 s). */
#define SWATCH_TEARDOWN_SAMPLES 80u
