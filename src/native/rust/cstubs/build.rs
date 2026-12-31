//! Writes $OUT_DIR/stubs.rs: one panicking stand-in per C function the core crate `x4` imports from the gate's C
//! remainder, read from x4/src's `unsafe extern "C"` blocks (the one list the build already has; no hand list).
//! Taken: functions named `x4...` or `crypto_...` (the gate's C prefixes); skipped: blocks written by a macro (`$`),
//! `static`s, names the core defines itself (`.globl name` in its asm), and every other name (the C runtime's,
//! another OS's), which the test binary's own runtime provides.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Every .rs file under `dir`, recursively.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir).expect("x4/src").map(|e| e.expect("entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The text of each `unsafe extern "C" { ... }` block of `text`, line comments removed.
fn extern_blocks(text: &str) -> Vec<String> {
    let code: String =
        text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    let mut blocks = Vec::new();
    let mut rest = code.as_str();
    while let Some(at) = rest.find("extern \"C\" {") {
        let body = &rest[at + "extern \"C\" {".len()..];
        let mut depth = 1usize;
        let mut end = body.len();
        for (i, c) in body.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        blocks.push(body[..end].to_string());
        rest = &body[end..];
    }
    blocks
}

/// The names after `fn` in a block.
fn functions(block: &str) -> Vec<String> {
    let words: Vec<&str> =
        block.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
    words.windows(2).filter(|w| w[0] == "fn").map(|w| w[1].to_string()).collect()
}

/// Whether `fn name() -> c_int;` is in a block: a C answer without arguments (a flag: x4c_row_widest, x4c_accept_ui,
/// x4c_lua_has_*). Its stand-in answers 0, as a C flag never set; a getter of an address or offset still panics.
fn flag_getter(block: &str, name: &str) -> bool {
    block.split(&format!("fn {name}()")).nth(1).and_then(|r| r.split(';').next()).is_some_and(|r| {
        r.trim().strip_prefix("->").is_some_and(|t| t.trim().rsplit("::").next() == Some("c_int"))
    })
}

/// Reads x4/src and writes $OUT_DIR/stubs.rs.
fn main() {
    let core = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("../x4/src");
    println!("cargo:rerun-if-changed={}", core.display());
    // The core's `extern "system"` imports are Windows' own: the test binary links the system libraries the gate's
    // DLL gets (build_native_gate.py: -lbcrypt -lws2_32; user32 for the input calls), the real functions.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        for lib in ["bcrypt", "ws2_32", "user32"] {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
    }
    let mut files = Vec::new();
    sources(&core, &mut files);
    let texts: Vec<String> = files.iter().map(|p| fs::read_to_string(p).expect("read")).collect();
    let mut names = BTreeSet::new();
    let mut getters = BTreeSet::new();
    for text in &texts {
        for block in extern_blocks(text).iter().filter(|b| !b.contains('$')) {
            for name in
                functions(block).into_iter().filter(|n| n.starts_with("x4") || n.starts_with("crypto_"))
            {
                if flag_getter(block, &name) {
                    getters.insert(name.clone());
                }
                names.insert(name);
            }
        }
    }
    names.retain(|n| !texts.iter().any(|t| t.contains(&format!(".globl {n}\""))));
    // Sibling perf_engine bridge symbols (`x4perf_*`): lib.rs provides safe no-op unit-test defaults.
    names.retain(|n| !n.starts_with("x4perf_"));
    // Names a ported module exports (c_api! `prefix p;` + `fn f` = `p_f`) are Rust's own when linking `engine` tests;
    // sibling crates (`perf_engine`) enable `engine-stubs` so they link without `engine`.
    if std::env::var_os("CARGO_FEATURE_ENGINE_STUBS").is_none() {
        let engine = core.join("../../engine");
        println!("cargo:rerun-if-changed={}", engine.display());
        let mut apis = Vec::new();
        sources(&engine, &mut apis);
        for api in apis.iter().filter(|p| p.file_name().is_some_and(|f| f == "c_api.rs")) {
            let text = fs::read_to_string(api).expect("read c_api.rs");
            let Some(prefix) = text.split("\" prefix ").nth(1).and_then(|r| r.split(';').next()) else {
                continue;
            };
            for f in functions(&text) {
                names.remove(&format!("{}_{f}", prefix.trim()));
            }
        }
    }
    // mem_count's counting wrappers are plain VirtualAlloc / VirtualFree in a test: lib.rs defines them on Windows
    // (a RunTable a test allocates, world_hash's gone_rows_tests), and the C runtime's malloc, realloc, free (a CBlock);
    // the guarded read is Windows' ReadProcessMemory of this process.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        names.remove("x4c_virtual_alloc");
        names.remove("x4c_virtual_free");
        names.remove("x4c_malloc");
        names.remove("x4c_realloc");
        names.remove("x4c_free");
        names.remove("x4c_read");
    }
    // C's __try and __finally: lib.rs runs the body, then the cleanup (no exception in a unit test).
    names.remove("x4c_try");
    names.remove("x4c_try_finally");
    names.remove("x4c_try_finally_flow");
    let mut out = String::new();
    for name in &names {
        // A C flag without arguments answers 0, as a C flag never set (x4c_row_widest: rows not widened).
        if getters.contains(name) {
            out += &format!(
                "/// Stand-in for C's `{name}` (unit tests only): 0, a C flag never set.\n#[unsafe(no_mangle)]\n\
                 pub extern \"C\" fn {name}() -> i32 {{\n    0\n}}\n"
            );
            continue;
        }
        out += &format!(
            "/// Stand-in for C's `{name}` (unit tests only).\n#[unsafe(no_mangle)]\npub extern \"C\" fn {name}() \
             -> ! {{\n    panic!(\"C function {name} called in a unit test\")\n}}\n"
        );
    }
    let dest = Path::new(&std::env::var("OUT_DIR").expect("out dir")).join("stubs.rs");
    fs::write(dest, out).expect("write stubs.rs");
}
