AcquireSRWLockExclusive(&unwind_lock);
unwind_entry_t *e = NULL;
const LONG used = unwind_entry_count;
for (LONG i = 0; i < used; i++) {
    unwind_entry_t *x = &unwind_entries[i];
    if (x->begin == begin && x->size == size && x->site == site && x->image == base && x->added &&
        x->info_size == info_size && !memcmp(x->info, info, info_size)) {
        ReleaseSRWLockExclusive(&unwind_lock);
        return x;
    }
    if (x->added && x->begin < begin + size && begin < x->begin + x->size) {
        unwind_drop_locked(x); /* the same bytes, anything else: replaced */
    }
    if (!e && !x->added && x->begin == begin) {
        e = x;
    }
}
if (!e) {
    for (LONG i = 0; i < used && !e; i++) {
        if (!unwind_entries[i].added && !unwind_entries[i].crossed) {
            e = &unwind_entries[i];
        }
    }
}
if (!e) {
    if (used >= (LONG)UNWIND_ENTRIES) {
        ReleaseSRWLockExclusive(&unwind_lock);
        unwind_why = "entries";
        return NULL;
    }
    e = &unwind_entries[used];
    InterlockedExchange(&unwind_entry_count, used + 1);
}
/* A record used again keeps its old room only at or above the new stub (or for the same stub): from a room below, its range
 * would cover every stub in between and Wine's lookup would refuse them (unwind_room's rule). */
const int kept_room = e->info && e->info_size >= info_size && (e->info >= begin || e->begin == begin) &&
                      unwind_reach(e->info, begin);
unsigned char *at = kept_room
                            ? e->info
                            : unwind_room(begin, info_size);
if (!at) {
    ReleaseSRWLockExclusive(&unwind_lock);
    unwind_why = "arena";
    return NULL;
}
memcpy(at, info, info_size);
const uintptr_t low = (uintptr_t)(at < begin ? at : begin),
                high = (uintptr_t)(at + info_size > begin + size ? at + info_size : begin + size);
if (high - low >= 0xffff0000u) {
    ReleaseSRWLockExclusive(&unwind_lock);
    unwind_why = "reach";
    return NULL;
}
e->base = (DWORD64)low;
e->name = name;
e->begin = begin;
e->size = size;
e->site = site;
e->function = root;
e->image = base;
e->info = at;
e->info_size = info_size;
e->fn.BeginAddress = (DWORD)((uintptr_t)begin - low);
e->fn.EndAddress = (DWORD)((uintptr_t)begin + size - low);
e->fn.UnwindData = (DWORD)((uintptr_t)at - low);
InterlockedExchange64(&e->crossed, 0);
InterlockedExchange64(&e->odd, 0);
if (!RtlAddFunctionTable(&e->fn, 1, e->base)) {
    ReleaseSRWLockExclusive(&unwind_lock);
    unwind_why = "add";
    return NULL;
}
e->added = 1;
unwind_fast_new_epoch();
ReleaseSRWLockExclusive(&unwind_lock);
DWORD64 found_base = 0, last_base = 0;
if (RtlLookupFunctionEntry((DWORD64)(uintptr_t)begin, &found_base, NULL) != &e->fn || found_base != e->base ||
    RtlLookupFunctionEntry((DWORD64)(uintptr_t)(begin + size - 1), &last_base, NULL) != &e->fn ||
    last_base != e->base) {
    AcquireSRWLockExclusive(&unwind_lock);
    unwind_drop_locked(e);
    ReleaseSRWLockExclusive(&unwind_lock);
    unwind_why = "lookup";
    return NULL;
}
if (unwind_added_hook) {
    unwind_added_hook(e, ops, count, table > 0);
}
return e;
