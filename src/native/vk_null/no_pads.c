/* XINPUT1_3.dll for a fresh Windows, which does not have it and without which X4.exe does not start: X4
 * takes two functions from it, by number, and hears that no game pad is there. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

__asm__(".section .drectve,\"yn\"\n"
        ".ascii \" -export:XInputGetState,@2 -export:XInputSetState,@3\"\n"
        ".text\n");

DWORD WINAPI XInputGetState(DWORD pad, void *state) {
    (void)pad, (void)state;
    return ERROR_DEVICE_NOT_CONNECTED;
}

DWORD WINAPI XInputSetState(DWORD pad, void *shake) {
    (void)pad, (void)shake;
    return ERROR_DEVICE_NOT_CONNECTED;
}
