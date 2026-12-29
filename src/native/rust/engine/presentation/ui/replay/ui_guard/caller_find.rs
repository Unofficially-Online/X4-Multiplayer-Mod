//! The name of the page that calls one of X4's deeds that no road of ours shares (the group `mods`), for the row and for
//! nothing else: refused is whoever calls. The nearest file of a mod on Lua's stack, by the path X4 loaded it by; without
//! one the nearest page of X4's, which called something that has no name of its own (a text run as Lua, a file without a
//! folder). X4's pages come compiled and carry the name they were built under.
use core::ffi::{c_char, c_int};

use x4::guard::{self, Filter};
use x4::lua::{self, LuaState};
use x4::state::CText;

use super::types::ARGS_TEXT;

/// Calls looked through at most.
const LEVELS: c_int = 32;
/// How the name of a page of X4's begins.
const BUILT: &[u8] = b"@P:\\SVN\\";
/// What stands for their folder in a row.
const X4S: &[u8] = b"x4";
/// The folder of the mods and the DLCs.
const EXTENSIONS: &[u8] = b"extensions";
/// The longest path taken for one: a text run as Lua is its own name.
const PATH: usize = 260;
/// The longest folder or file in a row.
const SHOWN: usize = 36;
const _: () = assert!(2 * SHOWN + 2 <= ARGS_TEXT);

/// Words of LuaJIT's debug record, with room to spare.
const RECORD: usize = 32;
/// The word of it that points at the name of the function's file.
const SOURCE: usize = 4;
/// `lua_getstack`: 0 when there is no such level.
type GetStack = extern "C" fn(LuaState, c_int, *mut [usize; RECORD]) -> c_int;
/// `lua_getinfo`.
type GetInfo = extern "C" fn(LuaState, *const c_char, *mut [usize; RECORD]) -> c_int;

/// "folder/file" of the page that calls, looked for on `lua`'s stack, into `out`; "-" when nobody can be named.
pub fn name(lua: Option<LuaState>, out: &mut [u8; ARGS_TEXT]) {
    out[0] = b'-';
    out[1] = 0;
    let Some(lua) = lua.filter(|lua| !lua.is_null()) else {
        return;
    };
    let stack = lua::export(c"lua_getstack").and_then(|at| at.as_c_fn::<GetStack>());
    let info = lua::export(c"lua_getinfo").and_then(|at| at.as_c_fn::<GetInfo>());
    let (Some(stack), Some(info)) = (stack, info) else {
        return;
    };
    // a stack we cannot read leaves the "-", or the name found so far
    let _ = guard::catch(Filter::AccessViolation, || {
        name_in(
            |level| {
                let mut record = [0usize; RECORD];
                let is_there =
                    stack(lua, level, &mut record) != 0 && info(lua, c"S".as_ptr(), &mut record) != 0;
                is_there.then(|| CText::from_c(record[SOURCE] as *const c_char).bytes()).flatten()
            },
            out,
        );
    });
}

/// The nearest page of a mod among the files `source_at` names, level by level, else the nearest of X4's.
fn name_in(source_at: impl Fn(c_int) -> Option<&'static [u8]>, out: &mut [u8; ARGS_TEXT]) {
    let pages = || {
        (0..LEVELS).map_while(&source_at).filter_map(|source| {
            let is_x4s = source.starts_with(BUILT);
            page_of(source).map(|(folder, file)| (is_x4s, if is_x4s { X4S } else { folder }, file))
        })
    };
    let Some((_, folder, file)) = pages().find(|(is_x4s, ..)| !is_x4s).or_else(|| pages().next()) else {
        return;
    };
    let folder_end = write(folder, 0, out);
    out[folder_end] = b'/';
    let end = write(file, folder_end + 1, out);
    out[end] = 0;
}

/// The mod's folder and the file, of a path X4 or `require` loaded a page by; where no mod is named, the page's folder.
fn page_of(source: &[u8]) -> Option<(&[u8], &[u8])> {
    let is_path = source.len() <= PATH
        && source.iter().all(|&c| c >= b' ')
        && [&b".lua"[..], b".xpl"].iter().any(|end| {
            source.len() > end.len() && source[source.len() - end.len()..].eq_ignore_ascii_case(end)
        });
    if !is_path {
        return None;
    }
    let is_slash = |c: &u8| *c == b'/' || *c == b'\\';
    let mut parts = source.rsplit(is_slash);
    let file = parts.next()?;
    let mut folder = parts.next()?;
    let mut below = folder;
    for part in parts {
        if part.eq_ignore_ascii_case(EXTENSIONS) {
            folder = below;
        }
        below = part;
    }
    Some((folder, file))
}

/// `text` at `at` in `out`, what a row takes of it; where it ends.
fn write(text: &[u8], at: usize, out: &mut [u8; ARGS_TEXT]) -> usize {
    let shown = text.iter().take(SHOWN);
    shown.fold(at, |at, &c| {
        out[at] = if c.is_ascii_alphanumeric() || b"_.-".contains(&c) { c } else { b'?' };
        at + 1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lua's stack names these files: the row's text.
    fn assert_named(sources: &[&'static str], text: &str) {
        let mut out = [0u8; ARGS_TEXT];
        out[0] = b'-';
        name_in(|level| sources.get(level as usize).map(|source| source.as_bytes()), &mut out);
        let end = out.iter().position(|&c| c == 0).unwrap_or(ARGS_TEXT);
        assert_eq!(&out[..end], text.as_bytes(), "{text}");
    }

    #[test]
    fn a_mods_page_is_named_by_its_folder_and_file() {
        let named = assert_named;
        named(&["=[C]", "extensions/a_mod/ui/addons/x/menu.lua"], "a_mod/menu.lua");
        named(&["@.\\extensions\\a_mod\\ui\\page.lua", "extensions/other/ui/b.lua"], "a_mod/page.lua");
        named(&["@./Extensions/a mod,1:2/ui.xpl"], "a?mod?1?2/ui.xpl");
        // a mod's page in the place of one of X4's
        named(&["ui/addons/ego_menu/menu_interactmenu.xpl"], "ego_menu/menu_interactmenu.xpl");
        // a text run as Lua is its caller's
        named(
            &["local a=1\nreturn a -- extensions/no/b.lua", "return 1", "extensions/a_mod/c.lua"],
            "a_mod/c.lua",
        );
        // a long name is cut
        named(
            &["extensions/a23456789b23456789c23456789d23456789e23456789/f.lua"],
            "a23456789b23456789c23456789d23456789/f.lua",
        );
    }

    /// X4's page calls a mod's function back: the mod is named where it can be, else the page that called it.
    #[test]
    fn a_mod_is_named_before_x4s_page() {
        let map = "@P:\\SVN\\temp\\menu_map.lua";
        assert_named(&["=[C]", map, "extensions/a_mod/b.lua"], "a_mod/b.lua");
        assert_named(&["=[C]", "menu.lua", map], "x4/menu_map.lua");
    }

    #[test]
    fn nobody_known_has_no_name() {
        for sources in [&[][..], &["=[C]", "=?"], &["menu.lua"]] {
            assert_named(sources, "-");
        }
    }
}
