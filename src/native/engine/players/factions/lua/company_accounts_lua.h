/* Company accounts, Lua surface: gate.company_accounts(1) arms the module before the first tick,
 * gate.company_accounts_status() its row (players/factions/company_accounts.h).
 * Turn on: native_gate_company_accounts (on by default).
 * History: docs/native/history/company_accounts.md */

#ifndef X4MP_RUST_COMPANY_ACCOUNTS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming and status ---- */

static int lua_company_accounts(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && cacc_arm());
    return 1;
}
static int lua_company_accounts_status(lua_State *L) {
    char out[200];
    out[0] = 0;
    int n = srow_done("company_accounts_status", out, sizeof(out), cacc_status(out, sizeof(out)));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
/* What a company remembers of stations is the Rust module's only: the C module has no list and takes none. */
static int lua_company_prices(lua_State *L) {
    p_lua_pushlstring(L, "", 0);
    p_lua_pushnumber(L, 0);
    return 2;
}
static int lua_company_remembers(lua_State *L) {
    p_lua_pushnumber(L, -1);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/factions/company_accounts/rust_check.h"
#endif
#else
#include "players/factions/company_accounts/rust_lua.h"
#endif
