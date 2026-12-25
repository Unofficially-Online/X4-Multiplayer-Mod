/* Whose window is in front, for the keys and the cursor of two X4 on one PC (players/input/pilot_stock,
 * presentation/ui/replay/ui_keys) and for a player's report. X4 itself takes its keys from window messages, which
 * reach only the window with the keyboard, its pads and sticks behind another window too, and moves its cursor only
 * while its own window is in front. The Rust half: x4::os::front_window. */
#ifndef X4MP_FRONT_WINDOW_H
#define X4MP_FRONT_WINDOW_H

/* The numbers are gate.ui_foreground()'s second answer (native_gate_chat.lua's row FRONT_WINDOW). */
enum front_owner { FRONT_OURS, FRONT_OTHER_X4, FRONT_LAUNCHER, FRONT_NONE, FRONT_OTHER };

/* Whose a window of this class is: X4's are "X4", our launcher's loading window "X4Online..." (launcher/
 * progresswin.py; it rarely comes to the front, and every other window of ours counts as another program's). */
static enum front_owner front_class(const WCHAR *name, int length) {
    static const char ours[] = "X4Online";
    int same = 0;
    while (same < 8 && same < length && name[same] == (WCHAR)ours[same]) {
        ++same;
    }
    return same == 8 ? FRONT_LAUNCHER : same == 2 && length == 2 ? FRONT_OTHER_X4 : FRONT_OTHER;
}
/* Whose window is in front. */
static enum front_owner front_window(void) {
    const HWND now = GetForegroundWindow();
    DWORD owner = 0;
    WCHAR name[16];
    if (!now) {
        return FRONT_NONE;
    }
    GetWindowThreadProcessId(now, &owner);
    return owner == GetCurrentProcessId() ? FRONT_OURS : front_class(name, GetClassNameW(now, name, 16));
}
#endif
