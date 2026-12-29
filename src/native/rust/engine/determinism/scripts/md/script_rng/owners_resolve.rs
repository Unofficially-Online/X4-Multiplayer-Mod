//! Who owns a scope: the UI thread's caches, the native locator, AI contexts and the entry's detail (C's
//! md/script_rng/identity.h).
use core::ffi::c_char;

use x4::data::{ai_call_stack_context, ai_script, ai_script_context, component, cue, exec_state};
use x4::data::{script_event_handler, std_vector, value};
use x4::lockstep::mix;
use x4::{Address, gate, image, script_cuts};

use super::c_api;
use super::cues_resolve::resolve_cue;
use super::keys_compute::stream;
use super::memory_read::{read_into, read_word};
use super::state::STATE;
use super::types::*;

/// Empty all three caches and tie them to the current world identity table.
pub fn flush_caches() {
    for set in &STATE.ai_cache {
        for entry in set {
            entry.clear();
        }
    }
    for set in &STATE.script_name_cache {
        for entry in set {
            entry.clear();
        }
    }
    for entry in &STATE.saved_cache {
        entry.clear();
    }
    STATE.cache_table.set(c_api::world_identities());
}

/// Normalize a raw world-identity generation into a cache token; never 0 (KEY_SAVED) or GEN_CREATED.
#[inline]
fn generation_token(raw: u64) -> u64 {
    match raw.wrapping_add(1) {
        0 | GEN_CREATED => 1,
        g => g,
    }
}

/// Current generation token for negative (KEY_NONE) cache entries; never 0 (KEY_SAVED) or GEN_CREATED.
#[inline]
fn current_generation() -> u64 {
    generation_token(c_api::world_identity_generation())
}

/// Generation token to store for a resolved (owner, class) pair.
#[inline]
fn generation_for(owner: u64, class: u32) -> u64 {
    if class == KEY_SAVED {
        0
    } else if class == KEY_CREATED && owner != 0 {
        GEN_CREATED
    } else {
        current_generation()
    }
}

/// Pure validity check against a given current generation token.
#[cfg(test)]
#[inline]
fn generation_valid_at(entry_gen: u64, current_gen: u64) -> bool {
    entry_gen == 0 || entry_gen == GEN_CREATED || entry_gen == current_gen
}

/// Whether a cached generation token is still valid (permanent for KEY_SAVED and KEY_CREATED;
/// avoids calling `world_identity_generation()` completely on KEY_SAVED and KEY_CREATED hits).
#[inline]
fn generation_valid(entry_gen: u64) -> bool {
    entry_gen == 0 || entry_gen == GEN_CREATED || entry_gen == current_generation()
}

/// The caches serve only the UI thread and only the table they were filled from (flushed when it changed).
#[inline]
fn caches_usable_on_frame_thread() -> bool {
    if STATE.cache_table.get() != c_api::world_identities() {
        flush_caches();
    }
    true
}

/// A runtime ID's portable key (world_identity_key) and its class, through the saved-ID cache.
pub fn saved_with(runtime: u64, class: &mut u32) -> u64 {
    saved_with_checked(runtime, class, gate::on_frame_thread())
}

/// `saved_with` when the caller already knows whether it is on the frame thread.
fn saved_with_checked(runtime: u64, class: &mut u32, on_frame: bool) -> u64 {
    if runtime == 0 || !on_frame || !caches_usable_on_frame_thread() {
        return c_api::world_identity_key(runtime, class);
    }
    let entry = &STATE.saved_cache[(mix(runtime) & (SAVED_CACHE_SLOTS as u64 - 1)) as usize];
    let entry_gen = entry.generation.get();
    if entry.runtime.get() == runtime && generation_valid(entry_gen) {
        *class = if entry_gen == 0 {
            KEY_SAVED
        } else if entry_gen == GEN_CREATED {
            KEY_CREATED
        } else {
            KEY_NONE
        };
        return entry.saved.get();
    }
    let saved = c_api::world_identity_key(runtime, class);
    if *class == KEY_SAVED || (*class == KEY_CREATED && saved != 0) || c_api::world_identity_sealed() != 0 {
        entry.runtime.set(runtime);
        entry.saved.set(saved);
        entry.generation.set(generation_for(saved, *class));
    }
    saved
}

/// A runtime ID's portable key, its class dropped.
pub fn saved(runtime: u64) -> u64 {
    let mut class = 0u32;
    saved_with(runtime, &mut class)
}

/// The cheap native locator: the owner's kind and process-local object, and the event record's address (0 for
/// exec and range entries). The owner object decides nesting only; it never enters a key.
pub fn locate(source: u32, object: Address, id: &Identity, record: &mut usize) -> u32 {
    *record = 0;
    if object.is_null() {
        return WHY_UNREADABLE;
    }
    if source == SOURCE_EXEC || source == SOURCE_RANGE {
        // The exec state's context Value: its type tag, then the script reference.
        let mut owner = [0u8; 16];
        if !read_into(object.offset(exec_state::CONTEXT_VALUE), &mut owner) {
            return WHY_UNREADABLE;
        }
        let tag = u32::from_le_bytes([owner[0], owner[1], owner[2], owner[3]]);
        let reference = u64::from_le_bytes(word_of(&owner, 8)) as usize;
        if tag == ai_script_context::SCRIPT_REF_TYPE && reference >= ai_script_context::SCRIPT_REF_BASE {
            id.kind.set(KIND_AI);
            id.local.set(reference - ai_script_context::SCRIPT_REF_BASE);
            return WHY_OK;
        }
        if tag == cue::CONTEXT_REF_TYPE && reference >= cue::SCRIPT_REF_BASE {
            id.kind.set(KIND_MD);
            id.local.set(reference - cue::SCRIPT_REF_BASE);
            return WHY_OK;
        }
        return WHY_FOREIGN;
    }
    // A ScriptEventHandler's event record: keyword, then typed values.
    *record = object.offset(script_event_handler::EVENT_ID).value();
    if source == SOURCE_STACK {
        let Some(vtable) = read_word(object) else {
            return WHY_UNREADABLE;
        };
        if vtable as usize != image::address(ai_call_stack_context::global::VTABLE.rva).value() {
            return WHY_FOREIGN;
        }
        // A faulting copy leaves its partial bytes over the old value, as C's copy into the identity does.
        let mut context = (id.local.get() as u64).to_le_bytes();
        let read = read_into(object.offset(ai_call_stack_context::OWNER), &mut context);
        id.local.set(u64::from_le_bytes(context) as usize);
        if !read || id.local.get() == 0 {
            return WHY_UNREADABLE;
        }
        id.kind.set(KIND_AI);
        return WHY_OK;
    }
    id.kind.set(if source >= SOURCE_CUE { KIND_MD } else { KIND_AI });
    id.local.set(object.value());
    WHY_OK
}

/// Eight bytes of `bytes` from `at`.
fn word_of<const N: usize>(bytes: &[u8; N], at: usize) -> [u8; 8] {
    let mut word = [0u8; 8];
    word.copy_from_slice(&bytes[at..at + 8]);
    word
}

/// Look up a cached AI script name entry validated by `(script, header)`.
#[inline]
fn find_script_name(script: usize, header: &[u8; HEADER_BYTES]) -> Option<&'static ScriptNameEntry> {
    let set = &STATE.script_name_cache[(mix(script as u64) & (SCRIPT_NAME_SETS as u64 - 1)) as usize];
    set.iter().find(|entry| entry.script.get() == script && &entry.header.get() == header)
}

/// Store a resolved AI script name entry in the 2-way `script_name_cache`.
fn store_script_name(script: usize, hash: u64, header: [u8; HEADER_BYTES], name: [c_char; NAME_BYTES]) {
    let set = &STATE.script_name_cache[(mix(script as u64) & (SCRIPT_NAME_SETS as u64 - 1)) as usize];
    let slot = if set[0].script.get() == script || set[0].script.get() == 0 {
        &set[0]
    } else if set[1].script.get() == script || set[1].script.get() == 0 {
        &set[1]
    } else {
        let v = STATE.cache_victim.get();
        STATE.cache_victim.set(v.wrapping_add(1));
        &set[(v & 1) as usize]
    };
    slot.script.set(script);
    slot.hash.set(hash);
    slot.header.set(header);
    slot.name.set(name);
}

/// An AI context's identity (C API entry: always populates `id.name`).
pub fn resolve_ai(id: &Identity) -> u32 {
    resolve_ai_inner(id, true, gate::on_frame_thread())
}

/// Lazily populate `id.name` for an AI frame when `draw_ring` records a non-zero-draw outer exec run.
pub fn fill_ai_name(id: &Identity) {
    let context = Address::new(id.local.get());
    if context.is_null() {
        return;
    }
    if caches_usable_on_frame_thread()
        && let Some(script) = read_word(context.offset(ai_script_context::SCRIPT)).filter(|&s| s != 0)
    {
        let mut header = [0u8; HEADER_BYTES];
        if read_into(Address::new(script as usize).offset(ai_script::NAME), &mut header)
            && let Some(ne) = find_script_name(script as usize, &header)
        {
            id.name.set(ne.name.get());
            return;
        }
    }
    let mut text = [0 as c_char; AI_NAME_TEXT];
    if c_api::ai_script_named(context, &mut text) != 0 {
        id.name.set(name_of([0; NAME_BYTES], &text));
    }
}

/// An AI context's identity: its script's name and hash, and its entity's portable ID
/// (through the 2-way AI cache and compact script-name cache). Skips copying the 64-byte
/// `id.name` on hits when `copy_name` is false (no census rows or watch observer).
fn resolve_ai_inner(id: &Identity, copy_name: bool, on_frame: bool) -> u32 {
    let context = Address::new(id.local.get());
    let Some(vtable) = read_word(context) else {
        return WHY_UNREADABLE;
    };
    if vtable as usize != image::address(ai_script_context::global::VTABLE.rva).value() {
        return WHY_FOREIGN;
    }
    let Some(entity) = read_word(context.offset(ai_script_context::ENTITY)).filter(|&e| e != 0) else {
        return WHY_UNREADABLE;
    };
    let entity = entity as usize;
    let Some(runtime) =
        read_word(Address::new(entity).offset(component::RUNTIME_ID.offset)).filter(|&r| r != 0)
    else {
        return WHY_UNREADABLE;
    };
    let mut script = 0usize;
    let mut header = [0u8; HEADER_BYTES];
    let cache = on_frame && caches_usable_on_frame_thread() && {
        let mut word = [0u8; 8];
        let read = read_into(context.offset(ai_script_context::SCRIPT), &mut word);
        script = u64::from_le_bytes(word) as usize;
        read && script != 0 && read_into(Address::new(script).offset(ai_script::NAME), &mut header)
    };
    let name_entry = if cache { find_script_name(script, &header) } else { None };
    let set = &STATE.ai_cache[(mix(context.value() as u64) & (AI_CACHE_SETS as u64 - 1)) as usize];
    if cache && let Some(ne) = name_entry {
        for entry in set {
            if entry.context.get() == context.value()
                && entry.entity.get() == entity
                && entry.runtime.get() == runtime
                && entry.script.get() == script
            {
                let entry_gen = entry.generation.get();
                if generation_valid(entry_gen) {
                    STATE.ai_hits.bump();
                    let owner = entry.owner.get();
                    id.script.set(ne.hash.get());
                    if copy_name {
                        id.name.set(ne.name.get());
                    }
                    id.owner.set(owner);
                    id.created.set(u32::from(entry_gen == GEN_CREATED));
                    return if owner != 0 { WHY_OK } else { WHY_UNMAPPED };
                }
                break;
            }
        }
    }
    STATE.ai_misses.bump();
    if let Some(ne) = name_entry {
        id.script.set(ne.hash.get());
        if copy_name {
            id.name.set(ne.name.get());
        }
    } else {
        let mut text = [0 as c_char; AI_NAME_TEXT];
        let hash = c_api::ai_script_named(context, &mut text);
        id.script.set(hash);
        if hash == 0 {
            return WHY_UNNAMED;
        }
        let name = name_of([0; NAME_BYTES], &text);
        if copy_name {
            id.name.set(name);
        }
        if cache {
            store_script_name(script, hash, header, name);
        }
    }
    let mut class = 0u32;
    // A missing map is unkeyed, never a runtime-ID fallback.
    let owner = saved_with_checked(runtime, &mut class, on_frame);
    id.owner.set(owner);
    id.created.set(u32::from(class == KEY_CREATED && owner != 0));
    if cache && (owner != 0 || c_api::world_identity_sealed() != 0) {
        let slot = if set[0].context.get() == context.value() || set[0].context.get() == 0 {
            &set[0]
        } else if set[1].context.get() == context.value() || set[1].context.get() == 0 {
            &set[1]
        } else {
            let v = STATE.cache_victim.get();
            STATE.cache_victim.set(v.wrapping_add(1));
            &set[(v & 1) as usize]
        };
        slot.context.set(context.value());
        slot.entity.set(entity);
        slot.runtime.set(runtime);
        slot.script.set(script);
        slot.owner.set(owner);
        slot.generation.set(generation_for(owner, class));
    }
    if owner != 0 { WHY_OK } else { WHY_UNMAPPED }
}

/// `name` with a NUL-ended text copied over its start: at most NAME_BYTES - 1 characters, then a NUL (the bytes
/// after it stay, as C's memcpy + NUL leaves them).
pub fn name_of(mut name: [c_char; NAME_BYTES], text: &[c_char]) -> [c_char; NAME_BYTES] {
    let length = text.iter().position(|&c| c == 0).unwrap_or(text.len()).min(NAME_BYTES - 1);
    name[..length].copy_from_slice(&text[..length]);
    name[length] = 0;
    name
}

/// The owner's identity, then the entry's detail, program length and stream; WHY_OK or the reason.
pub fn resolve(entry: &Entry, record: usize, id: &Identity) -> u32 {
    let (source, object) = (entry.source, entry.object);
    if STATE.mask.get() & id.kind.get() == 0 {
        return WHY_MASKED;
    }
    let why = if id.kind.get() == KIND_AI {
        // Keep `id.name` on SOURCE_EXEC when `draw_ring` is on (find_order reads it); skip range/event/stack: whoever
        // reads the running frame's name asks `name_running` for it.
        let need_name = STATE.rows.get() != 0
            || STATE.watch.get().is_some()
            || (STATE.draw_ring.get() != 0 && (source == SOURCE_EXEC || !script_cuts::on(script_cuts::DICE)));
        resolve_ai_inner(id, need_name, true)
    } else {
        resolve_cue(id)
    };
    // An unmapped AI owner is still named when an option rows or keys it.
    if why != WHY_OK
        && !(why == WHY_UNMAPPED && STATE.options.get() & (OPTION_NATURAL | OPTION_UNMAPPED) != 0)
    {
        return why;
    }
    let mut length = 0u64;
    if source == SOURCE_EXEC || source == SOURCE_RANGE {
        let mut head = [0u8; 16];
        if !read_into(object.offset(exec_state::PROGRAM), &mut head) {
            return WHY_UNREADABLE;
        }
        let head_program = u64::from_le_bytes(word_of(&head, 0)) as usize;
        let head_counter = u64::from_le_bytes(word_of(&head, 8));
        let vector = if source == SOURCE_RANGE { entry.program.value() } else { head_program };
        let mut bounds = [0u8; 16];
        if vector == 0 || !read_into(Address::new(vector), &mut bounds) {
            return WHY_UNREADABLE;
        }
        let first = u64::from_le_bytes(word_of(&bounds, std_vector::proposed::BEGIN));
        let last = u64::from_le_bytes(word_of(&bounds, std_vector::proposed::END));
        if last < first || (last - first) & 7 != 0 || (last - first) / 8 > PROGRAM_LIMIT {
            return WHY_UNREADABLE;
        }
        length = (last - first) / 8;
        if source == SOURCE_EXEC {
            if head_counter > PROGRAM_LIMIT {
                return WHY_UNREADABLE;
            }
            id.detail.set(head_counter);
        } else {
            id.detail.set(mix(entry.begin ^ mix(entry.end ^ mix(u64::from(entry.mode)))));
        }
    } else {
        let mut event = [0u8; 24];
        if !read_into(Address::new(record), &mut event) {
            return WHY_UNREADABLE;
        }
        let keyword = u32::from_le_bytes([event[0], event[1], event[2], event[3]]);
        let tag_at = script_event_handler::proposed::EVENT_FIRST_VALUE_TYPE - script_event_handler::EVENT_ID;
        let tag =
            u32::from_le_bytes([event[tag_at], event[tag_at + 1], event[tag_at + 2], event[tag_at + 3]]);
        let payload = u64::from_le_bytes(word_of(&event, tag_at + value::SCRIPT_VALUE_PAYLOAD));
        // A component parameter contributes only its saved ID; unmapped stays 0.
        let parameter = if tag == value::TYPE_COMPONENT { saved(payload) } else { 0 };
        id.detail.set(mix((u64::from(keyword) << 32) ^ mix(parameter)));
    }
    id.program.set(length);
    id.stream.set(stream(id.script.get(), source, id.kind.get(), length));
    why
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_generation_sentinel_never_expires_on_table_generation_bumps() {
        assert_eq!(size_of::<AiEntry>(), 48);
        assert_eq!(AI_CACHE_SETS * AI_CACHE_WAYS, AI_CACHE_SLOTS);
        assert_eq!(SCRIPT_NAME_SETS * SCRIPT_NAME_WAYS, 512);
        assert_eq!(generation_for(0x1234, KEY_SAVED), 0);
        assert_eq!(generation_for(0x5678, KEY_CREATED), GEN_CREATED);
        // Both KEY_SAVED (0) and KEY_CREATED (GEN_CREATED) short-circuit without calling C world_identity_generation().
        assert!(generation_valid(0));
        assert!(generation_valid(GEN_CREATED));
        let g1 = generation_token(10);
        let g2 = generation_token(11);
        assert!(generation_valid_at(0, g2));
        assert!(generation_valid_at(GEN_CREATED, g2));
        assert!(generation_valid_at(g1, g1));
        assert!(!generation_valid_at(g1, g2));
        assert_ne!(generation_token(u64::MAX), 0);
        assert_ne!(generation_token(u64::MAX - 1), GEN_CREATED);
    }
}
