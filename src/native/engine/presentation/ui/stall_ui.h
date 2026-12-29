/* Stall UI: while a step permit is late the HUD shows how long the game waits and flashes this player's own
 * clicks and menu keys (native_gate_stall_notice, native_gate_stall_echo: off unless a test sets true; the
 * probe hands both to gate.ui_frames). A missing permit can leave the HUD frozen even as render-only frames keep
 * coming: this observes the game's own window messages on its main thread during a late gap. It never
 * dequeues or dispatches one; X4's input pass and the probe still run once per admitted step. The snapshot
 * below travels only to the extra UI pass (presentation/ui/ui_frames.h) and to gate.stall_view
 * (lua/stall_ui_lua.h). C only (a window message hook): core/gate.c includes it before render_frames and
 * ui_frames, which call it from their C twins and, when Rust, through x4/rust_imports.h. */
#ifndef X4_STALL_UI_H
#define X4_STALL_UI_H

/* Entry points.
 *   stall_before_render(now, elapsed, missing)  render_frames rf_admit: before a gap frame
 *   stall_end_gap()                             render_frames rf_close_gap: the permit came
 *   stall_unlisten()                            render_frames rf_restore: the stop (any thread)
 *   stall_frame.draw                            ui_frames uif_frame: the HUD needs a UI pass */

#define STALL_NOTICE_MS 2000u
#define STALL_LISTEN_MS 100u
#define STALL_FLASH_MS 500u
enum {
    STALL_LEFT = 1,
    STALL_RIGHT,
    STALL_MIDDLE,
    STALL_MENU,
    STALL_ACCEPT,
    STALL_CONTEXT
};
typedef struct {
    unsigned kind, serial;
    DWORD at;
    double x, y; /* fraction of the client area, negative for a menu key */
} stall_press;
typedef struct {
    unsigned wait_ms;
    stall_press press;
    int draw;
} stall_picture;
static int stall_notice, stall_echo;
static stall_press stall_pending;
static stall_picture stall_frame;
static PVOID volatile stall_listener;
static int stall_listening;

/* Only button downs and non-repeating menu keys. No text, cursor tracking or key polling. */
static unsigned stall_button(const MSG *m) {
    switch (m->message) {
        case WM_LBUTTONDOWN:
        case WM_LBUTTONDBLCLK:
            return STALL_LEFT;
        case WM_RBUTTONDOWN:
        case WM_RBUTTONDBLCLK:
            return STALL_RIGHT;
        case WM_MBUTTONDOWN:
        case WM_MBUTTONDBLCLK:
            return STALL_MIDDLE;
        case WM_KEYDOWN:
            if (m->lParam & (1u << 30)) {
                return 0;
            }
            if (m->wParam == VK_ESCAPE) {
                return STALL_MENU;
            }
            if (m->wParam == VK_RETURN) {
                return STALL_ACCEPT;
            }
            if (m->wParam == VK_APPS) {
                return STALL_CONTEXT;
            }
            break;
    }
    return 0;
}
static void stall_press_note(stall_press *p, const MSG *m, unsigned kind, LONG width, LONG height) {
    double x = -1, y = -1;
    if (kind <= STALL_MIDDLE) {
        LONG px = (short)LOWORD(m->lParam), py = (short)HIWORD(m->lParam);
        if (px < 0 || px >= width || py < 0 || py >= height) {
            return;
        }
        x = (double)px / width;
        y = (double)py / height;
    }
    p->kind = kind;
    p->at = m->time;
    p->x = x;
    p->y = y;
    ++p->serial;
}
static LRESULT CALLBACK stall_message(int code, WPARAM removed, LPARAM param) {
    if (code == HC_ACTION && removed == PM_REMOVE && param) {
        const MSG *m = (const MSG *)param;
        unsigned kind = stall_button(m);
        RECT r;
        if (kind && m->hwnd && GetWindowThreadProcessId(m->hwnd, NULL) == GetCurrentThreadId() &&
            GetClientRect(m->hwnd, &r)) {
            stall_press_note(&stall_pending, m, kind, r.right - r.left, r.bottom - r.top);
        }
    }
    return CallNextHookEx(NULL, code, removed, param);
}
static void stall_unlisten(void) {
    HHOOK listener = (HHOOK)InterlockedExchangePointer(&stall_listener, NULL);
    if (listener) {
        UnhookWindowsHookEx(listener);
    }
}
/* Publish on the main thread before rf_frame_open. The first picture after a flash
 * expires gets a UI pass too, to remove it even while the permit is still missing. */
static stall_picture stall_snapshot(int notice, int echo, DWORD now, unsigned elapsed,
                                    const stall_press *press, int was_visible) {
    stall_picture pic = {0};
    if (notice && elapsed >= STALL_NOTICE_MS) {
        pic.wait_ms = elapsed;
    }
    DWORD age = now - press->at; /* MSG.time wraps */
    if (echo && press->kind && age < STALL_FLASH_MS && age <= elapsed) {
        pic.press = *press;
    }
    pic.draw = was_visible || pic.wait_ms || pic.press.kind;
    return pic;
}
static void stall_before_render(ULONGLONG now, ULONGLONG elapsed, int missing) {
    if (!stall_notice && !stall_echo) {
        return;
    }
    if (missing && stall_echo && elapsed >= STALL_LISTEN_MS && !stall_listening) {
        stall_listening = 1; /* at most one attempt per gap, on this thread only */
        HHOOK listener = SetWindowsHookExW(WH_GETMESSAGE, stall_message, NULL, GetCurrentThreadId());
        InterlockedExchangePointer(&stall_listener, listener);
    }
    const int was_visible = stall_frame.wait_ms || stall_frame.press.kind;
    const int notice = stall_notice && missing, echo = stall_echo && missing;
    stall_frame = stall_snapshot(notice, echo, (DWORD)now, (unsigned)elapsed, &stall_pending, was_visible);
}
static void stall_end_gap(void) {
    if (stall_listening) {
        stall_unlisten();
        stall_listening = 0;
    }
    stall_pending.kind = 0;
    stall_frame = (stall_picture){0};
}
/* ui_frames' arming (gate.ui_frames' 2nd and 3rd arguments, before the start); only with ui_frames on. */
static void stall_configure(int notice, int echo) {
    stall_notice = notice;
    stall_echo = echo;
}

#endif /* X4_STALL_UI_H */
