/* Mission owners, part: a script's payment in a slot's name (the Rust twin: pay_apply.rs). */

/* X4's pay action (Scripts::TransferMoneyAction) takes a constant payer or receiver as it was folded at the
 * load, past both literal hooks (hooks.h), so 'the player's company' alone in it was player 1's in whoever's
 * name the script ran. Its Execute stands in one table, and the entry is ours: inside a slot's faction scope
 * X4's own runs on a copy of the action whose constants name the slot's company. A payer or receiver read from
 * anywhere else (a variable, an object's owner) is no constant and stays as it is. */
typedef uintptr_t (*mpp_pay_fn)(void *action, void *state, void *frame);
static int mpp_pay_installed; /* 1 while the entry is ours: the frame thread */
/* Payments in a slot's name, the cents its company got and the cents it gave. */
static volatile LONG64 mpp_pays, mpp_pay_in, mpp_pay_out;
static int uitrade_balance(void *faction, int64_t *cents);
static int pnat_swap8(void *slot, void *expected, void *value, int protect);

/* 1: `named` is the action with its constants in the open slot's name; 0: X4's own action does. */
static int mpp_pay_named(const unsigned char *action, unsigned char *named) {
    static const uint32_t at[2] = {MPP_PAY_PAYER, MPP_PAY_RECEIVER};
    int changed = 0;
    memcpy(named, action, MPP_PAY_ACTION_BYTES);
    for (unsigned i = 0; i < 2; i++) {
        uint32_t tag = 0;
        uintptr_t company = 0;
        memcpy(&tag, action + at[i], 4);
        memcpy(&company, action + at[i] + 8, 8);
        const uintptr_t slots = tag == MPP_FACTION_VALUE_TAG ? mpp_faction_literal(company) : company;
        if (slots != company) {
            memcpy(named + at[i] + 8, &slots, 8);
            changed = 1;
        }
    }
    return changed;
}
/* One payment in a slot's name: what its company got or gave, in cents. */
static void mpp_pay_note(int64_t before, int64_t after) {
    InterlockedIncrement64(&mpp_pays);
    if (after >= before) {
        InterlockedAdd64(&mpp_pay_in, after - before);
    } else {
        InterlockedAdd64(&mpp_pay_out, before - after);
    }
}
static __attribute__((noinline)) uintptr_t mpp_pay_execute(void *action, void *state, void *frame) {
    _Alignas(16) unsigned char named[MPP_PAY_ACTION_BYTES];
    const mpp_pay_fn own = (mpp_pay_fn)(X4P(MPP_PAY_EXECUTE));
    if (!mpp_pay_named(action, named)) {
        return own(action, state, frame);
    }
    void *company = mpp_faction_put;
    int64_t before = 0, after = 0;
    const int read = uitrade_balance(company, &before) == 1;
    const uintptr_t out = own(named, state, frame);
    if (!read || uitrade_balance(company, &after) != 1) {
        before = after = 0;
    }
    mpp_pay_note(before, after);
    return out;
}
/* The entry ours, on a build whose action is laid out as the copy needs it; otherwise X4's stays. */
static void mpp_pay_install(void) {
    static const unsigned char payer[4] = {0x4c, 0x8d, 0x69, 0x28}, receiver[4] = {0x4d, 0x8d, 0x7e, 0x38};
    static const unsigned char companies[21] = {0x83, 0x7d, 0xd0, 0x49, 0x4c, 0x0f, 0x44,
                                                0x65, 0xd8, 0x4c, 0x8b, 0xf3, 0x83, 0x7d,
                                                0xc0, 0x49, 0x4c, 0x0f, 0x44, 0x75, 0xc8};
    void *entry = NULL;
    if (mpp_pay_installed || !read_local(X4P(MPP_PAY_ENTRY), &entry, 8) || entry != X4P(MPP_PAY_EXECUTE) ||
        memcmp(X4P(0xc0250cu), payer, sizeof(payer)) || memcmp(X4P(0xc0258cu), receiver, sizeof(receiver)) ||
        memcmp(X4P(0xc02607u), companies, sizeof(companies))) {
        return;
    }
    mpp_pay_installed = pnat_swap8(X4P(MPP_PAY_ENTRY), entry, (void *)mpp_pay_execute, 1);
}
/* X4's entry back, only where ours still is. */
static void mpp_pay_uninstall(void) {
    if (mpp_pay_installed &&
        pnat_swap8(X4P(MPP_PAY_ENTRY), (void *)mpp_pay_execute, X4P(MPP_PAY_EXECUTE), 1)) {
        mpp_pay_installed = 0;
    }
}
/* ` pay_word=<the entry is ours>/<payments in a slot's name>/<cents its company got>/<gave>`: the same on
 * every PC. */
static void mpp_status_pay(status_row *row) {
    status_key(row, "pay_word");
    status_append_int(row, mpp_pay_installed);
    status_append_text(row, "/");
    status_append_i64(row, mpp_pays);
    status_append_text(row, "/");
    status_append_i64(row, mpp_pay_in);
    status_append_text(row, "/");
    status_append_i64(row, mpp_pay_out);
}
