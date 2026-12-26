/* Pilot travel, part: the cruise under a menu: slot k's ship at its own throttle (two vtable entries). */

static volatile LONG64 ptrv_cruise_calls, ptrv_cruise_slots;
#include "players/slots/pilot_travel/c_shared_cruise.h"
static uintptr_t (*ptrv_cruise_test)(unsigned rva, void *self, float *speed);
/* The slot 2..N whose ship this behaviour flies (0: X4's own answer holds), its Agent. */
static unsigned ptrv_cruise_slot(unsigned char *self, unsigned char **agent_out) {
    unsigned char *model = NULL, *agent = NULL, *ship = NULL, own = 0;
    if (!ptrv_installed || !read_local(self + 8, &model, 8) || !model ||
        !read_local(model + 0x10, &agent, 8) || !agent || !read_local(agent + PTRV_CRUISE_OWN, &own, 1) ||
        !own || !read_local(agent + PTRV_CRUISE_SHIP, &ship, 8)) {
        return 0;
    }
    const unsigned k = ptrv_slot_of(ship);
    if (!k || pstk_scope_slot == k) {
        return 0;
    }
    *agent_out = agent;
    return k;
}
static uintptr_t ptrv_cruise_original(unsigned rva, unsigned char *self, float *speed) {
    if (ptrv_cruise_test) {
        return ptrv_cruise_test(rva, self, speed);
    }
    return ((uintptr_t (*)(void *, float *))(void *)(X4P(rva)))(self, speed);
}
/* speed: the linear velocity wanted so far (x y z and a fourth), the angular one (+0x10): X4 scales both down
 * to the cruise speed, then adds it ahead. */
static uintptr_t ptrv_cruise_speed(unsigned char *self, float *speed) {
    unsigned char *agent = NULL;
    float ahead = 0.0f, throttle = 0.0f, top = 0.0f;
    InterlockedIncrement64(&ptrv_cruise_calls);
    const unsigned k = ptrv_cruise_slot(self, &agent);
    if (!k || !uirep_store_read(&pslots[k], PTRV_CRUISE_FORWARD, &ahead, 4) ||
        !uirep_store_read(&pslots[k], PTRV_CRUISE_THROTTLE, &throttle, 4) ||
        !read_local(agent + PTRV_CRUISE_TOP, &top, 4)) {
        return ptrv_cruise_original(PTRV_CRUISE_SPEED, self, speed);
    }
    InterlockedIncrement64(&ptrv_cruise_slots);
    if (fabsf(ahead) < 0.0001f) {
        ahead = throttle;
    }
    ahead *= top;
    const float square = speed[0] * speed[0] + (speed[1] * speed[1] + speed[2] * speed[2]),
                length = sqrtf(square);
    if (length >= 0.0001f && length > ahead) {
        const float scale = ahead / length;
        for (unsigned i = 0; i < 8; i++) {
            speed[i] *= scale;
        }
    }
    speed[2] += ahead;
    return 0;
}
static uintptr_t ptrv_cruise_roll(unsigned char *self, float *unused) {
    unsigned char *agent = NULL;
    float roll = 0.0f;
    InterlockedIncrement64(&ptrv_cruise_calls);
    const unsigned k = ptrv_cruise_slot(self, &agent);
    if (!k || !uirep_store_read(&pslots[k], PTRV_CRUISE_ROLL_INPUT, &roll, 4)) {
        return ptrv_cruise_original(PTRV_CRUISE_ROLL, self, unused);
    }
    InterlockedIncrement64(&ptrv_cruise_slots);
    return fabsf(roll) < 0.0001f && pslots[k].assist[1] && pstk_fly_rolls(k);
}
/* The autopilot of slot k's ship rolls it level as slot k's player has it in the options (X4's own answer is
 * the option alone: slot 1's while the simulation runs). */
static uintptr_t ptrv_auto_roll(unsigned char *self, float *unused) {
    unsigned char *model = NULL, *agent = NULL, *ship = NULL;
    if (ptrv_installed && read_local(self + 8, &model, 8) && model && read_local(model + 0x10, &agent, 8) &&
        agent && read_local(agent + PTRV_CRUISE_SHIP, &ship, 8)) {
        const unsigned k = ptrv_slot_of(ship);
        if (k) {
            return pstk_fly_rolls(k) != 0;
        }
    }
    return ptrv_cruise_original(PTRV_AUTO_ROLL, self, unused);
}
