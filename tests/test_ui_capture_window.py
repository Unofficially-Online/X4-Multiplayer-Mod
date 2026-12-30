"""Exercise both real Lua capture adapters without a game, a relay or a native gate build."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ENGINE = Path(__file__).resolve().parents[1] / 'src/native/engine'
ADAPTERS = ('presentation/ui/replay/ui_replay/ui_replay_kept_lua.h', 'linux/gate_ui_replay.h')

# One event ready. Count even a size query, since it would reserve room in the mux's first pass.
STUBS = r"""
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#define UIREP_SECTION_MAX 255
#define LX_UIREP_SECTION_MAX UIREP_SECTION_MAX
#define uirep_armed 1
#define lx_uirep_armed 1
#define accept_ui() 1
typedef struct { double tick, mode; int result; } lua_State;
#define p_lua_tonumber(L,i) ((i)==1 ? (L)->tick : (i)==2 ? 128 : (L)->mode)
#define p_lua_pushnumber(L,n) ((L)->result=(int)(n))
#define p_lua_pushnil(L) ((L)->result=0)
#define p_lua_pushlstring(L,h,n) ((L)->result=(int)(n)/2)
#define pilot_hex(section,n,hex) ((void)(hex))
#define lx_pilot_hex pilot_hex
static uint64_t pilot_stop;
static unsigned pilot_delay;
static unsigned adapted(uint64_t tick) { return tick == 10837 ? 3 : 4; }
static unsigned (*lx_pilot_delay_of)(uint64_t);
#define lx_pilot_stop pilot_stop
#define lx_pilot_delay pilot_delay
#define pilot_delay_for(t) (lx_pilot_delay_of ? lx_pilot_delay_of(t) : pilot_delay)
static int calls;
static unsigned record(int mode) { calls++; return 7 + mode; }
#define uirep_take_room(t,b) record(2)
#define uirep_take_fill(t,b,s) record(1)
#define uirep_take(t,b,s) record(0)
#define lx_uirep_take_as(t,b,s,m) record(m)
"""
CASES = r"""
static int check(uint64_t stop, unsigned delay, int adaptive, double tick, int fits) {
    pilot_stop=stop;
    pilot_delay=delay;
    lx_pilot_delay_of=adaptive ? adapted : NULL;
    for (int mode=0; mode<=2; mode++) {
        lua_State L = {tick, mode, -1};
        calls=0;
        if (lua_ui_replay_take(&L)!=1 || calls!=fits || L.result!=(fits ? 7+mode : 0)) {
            fprintf(stderr, "tick %.0f mode %d calls %d result %d expected calls %d\n",
                    tick, mode, calls, L.result, fits);
            return 1;
        }
    }
    return 0;
}
int main(void) {
    return check(10840,3,0,10837,1) || check(10840,3,0,10838,0) || check(10840,3,0,10839,0)
        || check(10840,3,0,10841,0) || check(10840,5,1,10837,1) || check(10840,1,1,10838,0)
        || check(0,3,0,10839,1) || check(10840,0,0,10840,1) || check(1,3,0,1,0)
        || check(0,3,0,0x1p64,0) || check(10840,3,0,10837.5,0);
}
"""


class UiCaptureWindowTests(unittest.TestCase):
    def test_only_captures_due_in_the_window_can_reserve_or_take_bytes(self):
        compiler = shutil.which('cc') or shutil.which('clang')
        zig = os.environ.get('X4LAN_ZIG') or shutil.which('zig')
        if not compiler and not zig:
            self.skipTest('the UI capture adapters need cc, clang or X4LAN_ZIG')
        command = [compiler] if compiler else [zig, 'cc']
        for adapter in ADAPTERS:
            with self.subTest(adapter=adapter), tempfile.TemporaryDirectory() as folder:
                source = (ENGINE / adapter).read_text(encoding='utf-8')
                start = source.index('static int lua_ui_replay_take(')
                function = source[start:source.index('\n}', start) + 2]
                path = Path(folder) / 'capture.c'
                exe = path.with_suffix('.exe')
                path.write_text(STUBS + function + CASES, encoding='utf-8')
                libs = [] if os.name == 'nt' else ['-lm']
                subprocess.run([*command, '-std=c11', str(path), '-o', str(exe), *libs], check=True)
                result = subprocess.run([str(exe)], capture_output=True, text=True, timeout=5)
                self.assertEqual(result.returncode, 0, result.stderr)
