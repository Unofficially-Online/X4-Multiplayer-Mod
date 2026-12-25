//! Pure-`core` unit tests for the Fast Game-Load & Resync Pipeline (`perf::load_fast`).
//! Covers patch-index parity, template-cache invalidation, parallel tail merge, nav-octree shards, and switch defaults.

use super::{
    BoundedRing, MODE_ACTIVE, MODE_OFF, MODE_VERIFY, OctreeBuildResult, OctreeJobKind, OctreeLoadPlan,
    ParsedChunkResult, PatchIndex, READER_QUEUE_CAP, TailSection, TemplateCache, TemplateKind,
    X4_LEGACY_QUEUE_CAP, hash_norm_path, manifest_digest_from_mods, merge_canonical, parse_chunk, parse_mode,
    plan_tail_split, publish_canonical,
};

/// Verify `PatchIndex` normalizes case/separators, reports zero OS parity mismatches, and flags divergence.
#[test]
fn patch_index_exact_case_insensitive_parity_and_verify() {
    let catalog: [&[u8]; 4] = [
        b"extensions/ego_dlc_terran/assets/units/size_l/ship_ter_l_destroyer_01.xml",
        b".\\Extensions\\EGO_DLC_SPLIT\\libraries\\wares.xml",
        b"/extensions//x4mp_core/md/setup.xml/",
        b"extensions/ego_dlc_boron/macros/ship_bor_s_fighter_01_macro.xml",
    ];

    let mut index = PatchIndex::<64>::new();
    let inserted = index.build_from_paths(&catalog);
    assert_eq!(inserted, 4);
    assert!(index.is_authoritative());

    // Equivalent spellings with mixed case, backslashes, leading ./ and duplicate slashes must hash identically.
    assert_eq!(
        hash_norm_path(b"extensions/ego_dlc_split/libraries/wares.xml"),
        hash_norm_path(b".\\Extensions\\EGO_DLC_SPLIT//libraries\\WARES.XML")
    );
    assert!(index.exists(b"EXTENSIONS\\ego_dlc_terran\\Assets\\Units\\Size_L\\ship_ter_l_destroyer_01.xml"));
    assert!(index.exists(b"extensions/ego_dlc_split/libraries/wares.xml"));
    assert!(index.exists(b"extensions/x4mp_core/md/setup.xml"));
    assert!(!index.exists(b"extensions/ego_dlc_terran/libraries/missing_patch.xml"));

    let stats_active = index.stats();
    assert_eq!(stats_active.hits, 3);
    assert_eq!(stats_active.misses, 1);
    assert_eq!(stats_active.saved_stats, 4);
    assert_eq!(stats_active.v_mismatches, 0);

    // Verify mode checks index answers against OS stat results without adding saved_stats.
    assert!(
        index.verify_against_os(b"extensions/ego_dlc_boron/macros/ship_bor_s_fighter_01_macro.xml", true)
    );
    assert!(index.verify_against_os(b"extensions/ego_dlc_boron/macros/absent.xml", false));
    assert_eq!(index.stats().v_mismatches, 0);
    assert!(index.is_authoritative());

    // A simulated discrepancy against OS stat must increment v_mismatches and fail closed.
    assert!(!index.verify_against_os(b"extensions/ego_dlc_boron/macros/absent.xml", true));
    assert_eq!(index.stats().v_mismatches, 1);
    assert!(!index.is_authoritative());
}

/// Verify `TemplateCache` reuses warm templates across identical manifests and invalidates fail-closed on mod change.
#[test]
fn template_cache_reuses_warm_and_invalidates_on_manifest_change() {
    let manifest_a = manifest_digest_from_mods(&[b"ego_dlc_terran:900", b"x4mp_core:272"]);
    let manifest_b = manifest_digest_from_mods(&[b"ego_dlc_terran:900", b"x4mp_core:273"]);
    assert_ne!(manifest_a, 0);
    assert_ne!(manifest_a, manifest_b);

    let comp_hash = hash_norm_path(b"assets/units/size_s/ship_arg_s_fighter_01.xml");
    let macro_hash = hash_norm_path(b"assets/units/size_s/macros/ship_arg_s_fighter_01_a_macro.xml");

    let mut cache = TemplateCache::<64>::new();
    // Cold load #1 populates templates and macros.
    assert!(!cache.begin_load(manifest_a));
    assert!(cache.insert(comp_hash, manifest_a, TemplateKind::Component, 101, 0xaaaa_1111, 42, 2048));
    assert!(cache.insert(macro_hash, manifest_a, TemplateKind::Macro, 202, 0xbbbb_2222, 18, 912));
    assert_eq!(cache.stats().cached_templates, 1);
    assert_eq!(cache.stats().cached_macros, 1);
    assert_eq!(cache.stats().cold_inserts, 2);

    // Warm reload #2 with the exact same manifest retains and serves cached entries.
    assert!(cache.begin_load(manifest_a));
    let hit_comp = cache.lookup(comp_hash, manifest_a, TemplateKind::Component).expect("warm component hit");
    let hit_macro = cache.lookup(macro_hash, manifest_a, TemplateKind::Macro).expect("warm macro hit");
    assert_eq!(hit_comp.handle_id, 101);
    assert_eq!(hit_macro.handle_id, 202);
    assert!(cache.verify_entry(comp_hash, manifest_a, TemplateKind::Component, 0xaaaa_1111, 42));
    assert_eq!(cache.stats().warm_hits, 2);
    assert_eq!(cache.stats().invalidations, 0);
    assert_eq!(cache.stats().v_mismatches, 0);

    // Cross-manifest lookup must fail closed even before begin_load.
    assert!(cache.lookup(comp_hash, manifest_b, TemplateKind::Component).is_none());

    // Load #3 with a changed extension manifest automatically invalidates all prior entries.
    assert!(!cache.begin_load(manifest_b));
    assert!(cache.is_empty());
    assert!(cache.lookup(comp_hash, manifest_b, TemplateKind::Component).is_none());
    let stats_after = cache.stats();
    assert_eq!(stats_after.cached_templates, 0);
    assert_eq!(stats_after.cached_macros, 0);
    assert_eq!(stats_after.invalidations, 1);
}

/// Verify parallel XML tail splitting produces identical canonical document order and digests across worker counts.
#[test]
fn tail_parse_preserves_canonical_document_order_across_workers() {
    assert_eq!(READER_QUEUE_CAP, 65_536);
    assert!(READER_QUEUE_CAP >= X4_LEGACY_QUEUE_CAP * 16);

    let xml = concat!(
        "<savegame>",
        "<universe><sector id=\"sec_1\"/></universe>",
        "<!-- tail begins -->",
        "<log><entry id=\"1\" msg=\"trade &gt; ok\"/><entry id=\"2\"/></log>",
        "<scripts><script id=\"s1\"><var name=\"x\" val=\"1\"/></script></scripts>",
        "<md><cue id=\"c1\" state=\"complete\"><cue id=\"c2\"/></cue></md>",
        "<aiscripts><ai id=\"a1\" order=\"patrol\"/></aiscripts>",
        "</savegame>"
    )
    .as_bytes();

    let plan_1 = plan_tail_split::<16>(xml, 1);
    let plan_4 = plan_tail_split::<16>(xml, 4);
    assert!(!plan_1.is_truncated());
    assert!(!plan_4.is_truncated());
    assert_eq!(plan_1.chunks().len(), 4);
    assert_eq!(plan_4.chunks().len(), 4);
    assert_eq!(plan_4.chunks()[0].section, TailSection::EconomyLog);
    assert_eq!(plan_4.chunks()[1].section, TailSection::Scripts);
    assert_eq!(plan_4.chunks()[2].section, TailSection::MissionDirector);
    assert_eq!(plan_4.chunks()[3].section, TailSection::AiDirector);

    // Execute 1-worker plan in document order.
    let mut res_1 = [ParsedChunkResult::empty(); 4];
    for (i, &chunk) in plan_1.chunks().iter().enumerate() {
        res_1[i] = parse_chunk(xml, chunk);
    }
    let summary_1 = merge_canonical(&mut res_1);
    assert!(summary_1.order_valid);

    // Execute 4-worker plan in REVERSED completion order to prove merge restores canonical order.
    let mut res_4 = [ParsedChunkResult::empty(); 4];
    for (i, &chunk) in plan_4.chunks().iter().rev().enumerate() {
        res_4[i] = parse_chunk(xml, chunk);
    }
    let summary_4 = merge_canonical(&mut res_4);
    assert!(summary_4.order_valid);
    assert_eq!(summary_1.canonical_digest, summary_4.canonical_digest);
    assert_eq!(summary_1.total_elements, summary_4.total_elements);
    assert_eq!(summary_1.total_bytes, summary_4.total_bytes);
    for idx in 0..4 {
        assert_eq!(res_4[idx].doc_order, idx as u32);
    }

    // Exercise BoundedRing FIFO semantics, high-water mark, and full-ring stall accounting.
    let mut ring = BoundedRing::<u32, 4>::new(0);
    assert_eq!(ring.push_batch(&[10, 20, 30, 40, 50]), 4);
    assert_eq!(ring.high_water(), 4);
    assert_eq!(ring.stall_count(), 1);
    let mut out = [0u32; 4];
    assert_eq!(ring.pop_batch(&mut out), 4);
    assert_eq!(out, [10, 20, 30, 40]);
    assert!(ring.is_empty());
}

/// Verify parallel Nav-Octree worker shards produce bit-identical canonical `(sector_id, component_rid)` order.
#[test]
fn nav_octree_parallel_shards_produce_canonical_rid_order() {
    let inputs: [(u64, u64, OctreeJobKind, u32, u64); 8] = [
        (300, 9002, OctreeJobKind::Station, 180_000, 11),
        (100, 5004, OctreeJobKind::Ship, 12_000, 12),
        (200, 1001, OctreeJobKind::Station, 220_000, 13),
        (100, 5001, OctreeJobKind::Gate, 40_000, 14),
        (300, 9001, OctreeJobKind::Station, 150_000, 15),
        (200, 1009, OctreeJobKind::Highway, 8_000, 16),
        (100, 5002, OctreeJobKind::Ship, 15_000, 17),
        (200, 1002, OctreeJobKind::Station, 95_000, 18),
    ];

    let mut plan_1 = OctreeLoadPlan::<16>::new();
    let mut plan_6 = OctreeLoadPlan::<16>::new();
    for &(sec, rid, kind, tris, hash) in &inputs {
        assert!(plan_1.push_job(sec, rid, kind, tris, hash));
        assert!(plan_6.push_job(sec, rid, kind, tris, hash));
    }
    // Duplicate job key must be deduplicated cleanly.
    assert!(plan_6.push_job(300, 9002, OctreeJobKind::Station, 180_000, 11));

    let sum_1 = plan_1.finalize(1);
    let sum_6 = plan_6.finalize(6);
    assert_eq!(sum_1.job_count, 8);
    assert_eq!(sum_6.job_count, 8);
    assert_eq!(sum_1.plan_hash, sum_6.plan_hash);
    assert!(sum_6.max_shard_load < sum_1.max_shard_load);

    // Run single-worker build.
    let mut out_1 = [OctreeBuildResult::empty(); 8];
    let mut cur_1 = 0;
    assert_eq!(plan_1.execute_worker(0, &mut out_1, &mut cur_1), 8);
    let receipt_1 = publish_canonical(&mut out_1).expect("canonical 1-worker publish");

    // Run 6-worker shards in reversed worker completion order (5..0).
    let mut out_6 = [OctreeBuildResult::empty(); 8];
    let mut cur_6 = 0;
    for w in (0..6u8).rev() {
        let _ = plan_6.execute_worker(w, &mut out_6, &mut cur_6);
    }
    assert_eq!(cur_6, 8);
    let receipt_6 = publish_canonical(&mut out_6).expect("canonical 6-worker publish");

    assert_eq!(receipt_1, receipt_6);
    let expected_keys: [(u64, u64); 8] = [
        (100, 5001),
        (100, 5002),
        (100, 5004),
        (200, 1001),
        (200, 1002),
        (200, 1009),
        (300, 9001),
        (300, 9002),
    ];
    for (i, &expected) in expected_keys.iter().enumerate() {
        assert_eq!((out_6[i].sector_id, out_6[i].component_rid), expected);
        assert_eq!(out_6[i].canonical_index, i as u32);
        assert_eq!(out_6[i].content_hash, out_1[i].content_hash);
    }
}

/// Verify `X4MP_LOAD_FAST` parsing defaults to active (`2`) when unset and fails closed to `0` on invalid values.
#[test]
fn switch_parsing_defaults_off() {
    assert_eq!(parse_mode(0, 0), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'1'), MODE_OFF);
    assert_eq!(parse_mode(1, b'x'), MODE_OFF);
}

/// Encode ASCII bytes into a NUL-terminated UTF-16 slice buffer for Windows path tests.
fn to_wide<const N: usize>(ascii: &[u8]) -> ([u16; N], usize) {
    let mut buf = [0u16; N];
    let len = ascii.len().min(N - 1);
    for i in 0..len {
        buf[i] = u16::from(ascii[i]);
    }
    buf[len] = 0;
    (buf, len + 1)
}

/// Verify `extract_ext_rel_path` matches absolute, `\\?\`, and relative extension paths while rejecting others.
#[test]
fn patch_hook_extracts_extension_relative_paths() {
    use super::extract_ext_rel_path;

    let root = b"c:/games/x4/extensions/";
    let mut out = [0u8; 128];

    let (w1, l1) = to_wide::<128>(b"\\\\?\\C:\\Games\\X4\\Extensions\\ego_dlc_terran\\libraries\\wares.xml");
    let n1 = extract_ext_rel_path(&w1[..l1], root, &mut out).expect("extended prefix match");
    assert_eq!(&out[..n1], b"ego_dlc_terran/libraries/wares.xml");

    let (w2, l2) = to_wide::<128>(b"Extensions\\x4mp_core\\md\\setup.xml");
    let n2 = extract_ext_rel_path(&w2[..l2], root, &mut out).expect("relative match");
    assert_eq!(&out[..n2], b"x4mp_core/md/setup.xml");

    let (w3, l3) = to_wide::<128>(b"C:\\Users\\player\\Documents\\Egosoft\\X4\\save\\save_001.xml.gz");
    assert!(extract_ext_rel_path(&w3[..l3], root, &mut out).is_none());

    let (w4, l4) = to_wide::<128>(b"extensions\\ego_dlc_terran\\..\\..\\save.xml");
    assert!(extract_ext_rel_path(&w4[..l4], root, &mut out).is_none());
}

/// Verify `find_iat_slot_in_slice` locates `KERNEL32.dll!GetFileAttributesW` inside a synthetic PE64 image.
#[test]
fn patch_hook_finds_iat_slot_in_synthetic_pe64() {
    use super::find_iat_slot_in_slice;

    let mut img = [0u8; 1024];
    // DOS header: "MZ" and e_lfanew = 0x80.
    img[0..2].copy_from_slice(&0x5a4du16.to_le_bytes());
    img[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    // NT headers at 0x80: "PE\0\0", PE32+ magic 0x20b at +24, Import DataDirectory at +144.
    img[0x80..0x84].copy_from_slice(&0x0000_4550u32.to_le_bytes());
    img[0x98..0x9a].copy_from_slice(&0x020bu16.to_le_bytes());
    img[0x110..0x114].copy_from_slice(&0x200u32.to_le_bytes()); // import_dir_rva
    img[0x114..0x118].copy_from_slice(&40u32.to_le_bytes()); // import_dir_size

    // IMAGE_IMPORT_DESCRIPTOR at 0x200: OriginalFirstThunk=0x260, Name=0x2a0, FirstThunk=0x280.
    img[0x200..0x204].copy_from_slice(&0x260u32.to_le_bytes());
    img[0x20c..0x210].copy_from_slice(&0x2a0u32.to_le_bytes());
    img[0x210..0x214].copy_from_slice(&0x280u32.to_le_bytes());

    // DLL name at 0x2a0: "KERNEL32.dll\0"
    img[0x2a0..0x2ad].copy_from_slice(b"KERNEL32.dll\0");
    // OriginalFirstThunk (INT) at 0x260: entry 0 -> 0x2c0 ("CreateFileW"), entry 1 -> 0x2e0 ("GetFileAttributesW")
    img[0x260..0x268].copy_from_slice(&0x2c0u64.to_le_bytes());
    img[0x268..0x270].copy_from_slice(&0x2e0u64.to_le_bytes());
    img[0x2c2..0x2ce].copy_from_slice(b"CreateFileW\0");
    img[0x2e2..0x2f5].copy_from_slice(b"GetFileAttributesW\0");

    let slot_rva = find_iat_slot_in_slice(&img, b"kernel32.dll", b"GetFileAttributesW")
        .expect("resolved GetFileAttributesW IAT slot");
    assert_eq!(slot_rva, 0x288);
    assert!(find_iat_slot_in_slice(&img, b"kernel32.dll", b"NonExistentImport").is_none());

    // Corrupt DOS signature must fail closed.
    img[0] = 0;
    assert!(find_iat_slot_in_slice(&img, b"kernel32.dll", b"GetFileAttributesW").is_none());
}

/// Verify live `dispatch_file_attributes` parity in verify mode (`=1`) and O(1) short-circuit in active mode (`=2`).
#[test]
fn patch_hook_verify_and_active_short_circuit() {
    use super::{
        ERROR_FILE_NOT_FOUND, FILE_ATTRIBUTE_DIRECTORY, INVALID_FILE_ATTRIBUTES, clear_live_catalog,
        dispatch_file_attributes, patch_mismatches, patch_saved_stats, populate_live_catalog, reset_stats,
        set_mode,
    };

    crate::with_runtime_lock(|| {
        reset_stats();
        let count = populate_live_catalog(
            b"c:/x4/extensions/",
            &[(b"ego_dlc_terran", FILE_ATTRIBUTE_DIRECTORY), (b"ego_dlc_terran/libraries/wares.xml", 0x20)],
        );
        assert_eq!(count, 2);

        let (w_hit, l_hit) = to_wide::<128>(b"C:\\X4\\extensions\\ego_dlc_terran\\libraries\\wares.xml");
        let (w_miss, l_miss) = to_wide::<128>(b"C:\\X4\\extensions\\ego_dlc_terran\\libraries\\absent.xml");
        let (w_other, l_other) = to_wide::<128>(b"C:\\Users\\player\\save.xml.gz");

        // Verify mode (=1): calls OS query and confirms zero mismatches on exact parity.
        set_mode(MODE_VERIFY);
        let mut os_calls = 0u32;
        let mut last_err = 0u32;
        let a1 = dispatch_file_attributes(
            &w_hit[..l_hit],
            |_| {
                os_calls += 1;
                Some(0x20)
            },
            |e| last_err = e,
        );
        assert_eq!(a1, 0x20);
        let a2 = dispatch_file_attributes(
            &w_miss[..l_miss],
            |_| {
                os_calls += 1;
                None
            },
            |e| last_err = e,
        );
        assert_eq!(a2, INVALID_FILE_ATTRIBUTES);
        assert_eq!(os_calls, 2);
        assert_eq!(patch_mismatches(), 0);
        assert_eq!(patch_saved_stats(), 0);

        // Active mode (=2): both hit and miss under extensions/ short-circuit with ZERO OS calls.
        set_mode(MODE_ACTIVE);
        os_calls = 0;
        let b1 = dispatch_file_attributes(
            &w_hit[..l_hit],
            |_| {
                os_calls += 1;
                Some(0x99)
            },
            |e| last_err = e,
        );
        assert_eq!(b1, 0x20);
        assert_eq!(os_calls, 0);

        let b2 = dispatch_file_attributes(
            &w_miss[..l_miss],
            |_| {
                os_calls += 1;
                Some(0x20)
            },
            |e| last_err = e,
        );
        assert_eq!(b2, INVALID_FILE_ATTRIBUTES);
        assert_eq!(last_err, ERROR_FILE_NOT_FOUND);
        assert_eq!(os_calls, 0);
        assert_eq!(patch_saved_stats(), 2);

        // Paths outside extensions/ always pass straight through to OS.
        let b3 = dispatch_file_attributes(
            &w_other[..l_other],
            |_| {
                os_calls += 1;
                Some(0x20)
            },
            |e| last_err = e,
        );
        assert_eq!(b3, 0x20);
        assert_eq!(os_calls, 1);

        set_mode(MODE_OFF);
        clear_live_catalog();
        reset_stats();
    });
}

/// Verify `has_elf64_x86_64_header_in_slice` recognizes valid ELF64 x86-64 binaries and rejects non-ELF inputs.
#[test]
fn patch_hook_detects_elf64_x86_64_header() {
    use super::patch_hook::has_elf64_x86_64_header_in_slice;

    let mut elf = [0u8; 64];
    elf[0..4].copy_from_slice(b"\x7fELF");
    elf[4] = 2; // ELFCLASS64
    elf[5] = 1; // ELFDATA2LSB
    elf[18..20].copy_from_slice(&0x003eu16.to_le_bytes()); // EM_X86_64
    assert!(has_elf64_x86_64_header_in_slice(&elf));

    // Wrong machine (ARM64 = 0xb7) fails closed.
    elf[18..20].copy_from_slice(&0x00b7u16.to_le_bytes());
    assert!(!has_elf64_x86_64_header_in_slice(&elf));

    // PE64 ("MZ") and truncated slices fail closed.
    let pe = [b'M', b'Z', 0, 0, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x3e, 0];
    assert!(!has_elf64_x86_64_header_in_slice(&pe));
    assert!(!has_elf64_x86_64_header_in_slice(&elf[..12]));
}

/// Verify `x4_lan_lab` dynamic runtime paths always bypass `PatchIndex` while static extensions match.
#[test]
fn patch_hook_excludes_dynamic_x4_lan_lab_and_accepts_nt_prefix() {
    use super::{extract_ext_rel_path, is_dynamic_ext_path};

    assert!(is_dynamic_ext_path(b"x4_lan_lab"));
    assert!(is_dynamic_ext_path(b"x4_lan_lab/native/join-ready.lua"));
    assert!(!is_dynamic_ext_path(b"x4_lan_lab_other/file.xml"));
    assert!(!is_dynamic_ext_path(b"ego_dlc_terran/libraries/wares.xml"));

    let root = b"c:/games/x4/extensions/";
    let mut out = [0u8; 128];

    let (w_dyn, l_dyn) = to_wide::<128>(b"C:\\Games\\X4\\extensions\\x4_lan_lab\\native\\join-ready.lua");
    assert!(extract_ext_rel_path(&w_dyn[..l_dyn], root, &mut out).is_none());

    let (w_rel_dyn, l_rel_dyn) = to_wide::<128>(b"extensions\\x4_lan_lab\\ui\\config.lua");
    assert!(extract_ext_rel_path(&w_rel_dyn[..l_rel_dyn], root, &mut out).is_none());

    let (w_nt, l_nt) = to_wide::<128>(b"\\??\\C:\\Games\\X4\\extensions\\ego_dlc_boron\\md\\setup.xml");
    let n_nt = extract_ext_rel_path(&w_nt[..l_nt], root, &mut out).expect("NT prefix match");
    assert_eq!(&out[..n_nt], b"ego_dlc_boron/md/setup.xml");
}

/// Verify `GetFileAttributesExW` and read-only `CreateFileW` dispatchers short-circuit misses and preserve safety.
#[test]
fn patch_hook_attr_ex_and_create_file_dispatch() {
    use super::{
        ERROR_FILE_NOT_FOUND, GET_FILE_EX_INFO_STANDARD, INVALID_HANDLE_VALUE, OPEN_EXISTING,
        Win32FileAttrData, clear_live_catalog, dispatch_create_file_read, dispatch_file_attributes_ex,
        live_authoritative, patch_mismatches, patch_saved_stats, populate_live_catalog_meta, reset_stats,
        set_mode,
    };

    crate::with_runtime_lock(|| {
        reset_stats();
        let meta = Win32FileAttrData {
            dw_file_attributes: 0x20,
            ft_creation_time: [100, 200],
            ft_last_access_time: [300, 400],
            ft_last_write_time: [500, 600],
            n_file_size_high: 0,
            n_file_size_low: 4096,
        };
        let count = populate_live_catalog_meta(
            b"c:/x4/extensions/",
            &[(b"ego_dlc_split/libraries/wares.xml", meta)],
        );
        assert_eq!(count, 1);
        assert!(live_authoritative());
        set_mode(MODE_ACTIVE);

        let (w_hit, l_hit) = to_wide::<128>(b"C:\\X4\\extensions\\ego_dlc_split\\libraries\\wares.xml");
        let (w_miss, l_miss) = to_wide::<128>(b"C:\\X4\\extensions\\ego_dlc_split\\libraries\\missing.xml");

        // GetFileAttributesExW hit: copies exact 36-byte WIN32_FILE_ATTRIBUTE_DATA with 0 OS calls.
        let mut os_calls = 0u32;
        let mut written = [0u8; 36];
        let mut last_err = 0u32;
        let ok_hit = dispatch_file_attributes_ex(
            &w_hit[..l_hit],
            GET_FILE_EX_INFO_STANDARD,
            |b| {
                written = *b;
                true
            },
            || {
                os_calls += 1;
                Some(0x20)
            },
            |e| last_err = e,
        );
        assert_eq!(ok_hit, 1);
        assert_eq!(os_calls, 0);
        assert_eq!(written, meta.to_le_bytes());

        // GetFileAttributesExW miss: returns 0 + ERROR_FILE_NOT_FOUND with 0 OS calls.
        let ok_miss = dispatch_file_attributes_ex(
            &w_miss[..l_miss],
            GET_FILE_EX_INFO_STANDARD,
            |_| true,
            || {
                os_calls += 1;
                Some(0x20)
            },
            |e| last_err = e,
        );
        assert_eq!(ok_miss, 0);
        assert_eq!(last_err, ERROR_FILE_NOT_FOUND);
        assert_eq!(os_calls, 0);

        // CreateFileW read-only OPEN_EXISTING miss: returns INVALID_HANDLE_VALUE with 0 OS calls.
        last_err = 0;
        let h_miss = dispatch_create_file_read(
            &w_miss[..l_miss],
            0x8000_0000, // GENERIC_READ
            OPEN_EXISTING,
            || {
                os_calls += 1;
                0x1234
            },
            |e| last_err = e,
        );
        assert_eq!(h_miss, INVALID_HANDLE_VALUE);
        assert_eq!(last_err, ERROR_FILE_NOT_FOUND);
        assert_eq!(os_calls, 0);

        // CreateFileW read-only OPEN_EXISTING hit: MUST call OS to obtain a real handle.
        let h_hit = dispatch_create_file_read(
            &w_hit[..l_hit],
            0x8000_0000,
            OPEN_EXISTING,
            || {
                os_calls += 1;
                0x1234
            },
            |e| last_err = e,
        );
        assert_eq!(h_hit, 0x1234);
        assert_eq!(os_calls, 1);

        // CreateFileW write/create flags: MUST bypass fast path even on missing files.
        let h_write = dispatch_create_file_read(
            &w_miss[..l_miss],
            0x4000_0000, // GENERIC_WRITE
            OPEN_EXISTING,
            || {
                os_calls += 1;
                0x5678
            },
            |e| last_err = e,
        );
        assert_eq!(h_write, 0x5678);
        assert_eq!(os_calls, 2);

        assert_eq!(patch_saved_stats(), 3);
        assert_eq!(patch_mismatches(), 0);

        set_mode(MODE_OFF);
        clear_live_catalog();
        reset_stats();
    });
}

/// Verify `MAX_WALK_DIRS` and `LIVE_PATCH_SLOTS` comfortably exceed modded X4 extension trees (preventing the
/// former 12-frame DFS stack overflow that left `LIVE_SEALED=false` and caused `lf_patch_hits=0`), and exercise
/// 6,400 indexed entries across 80 top-level mods with 50,000 dispatch probes across all 3 hooked Win32 APIs.
#[test]
fn patch_hook_capacity_handles_wide_extension_trees() {
    extern crate std;
    use super::{
        clear_live_catalog, dispatch_create_file_read, dispatch_file_attributes,
        dispatch_file_attributes_ex, live_authoritative, patch_saved_stats,
        populate_live_catalog_meta, reset_stats, set_mode, Win32FileAttrData,
        GET_FILE_EX_INFO_STANDARD, INVALID_FILE_ATTRIBUTES, INVALID_HANDLE_VALUE, LIVE_PATCH_SLOTS,
        MAX_WALK_DIRS, MODE_ACTIVE, OPEN_EXISTING,
    };

    assert!(MAX_WALK_DIRS >= 4_096);
    assert!(LIVE_PATCH_SLOTS >= 65_536);

    crate::with_runtime_lock(|| {
        reset_stats();
        clear_live_catalog();

        let attr_file = Win32FileAttrData {
            dw_file_attributes: 0x20,
            ft_creation_time: [0, 0],
            ft_last_access_time: [0, 0],
            ft_last_write_time: [0, 0],
            n_file_size_high: 0,
            n_file_size_low: 4096,
        };
        let mut owned_paths = std::vec::Vec::with_capacity(6_400);
        for m in 0..80usize {
            for f in 0..80usize {
                owned_paths.push(std::format!("mod_{m:02}/libraries/asset_{f:02}.xml").into_bytes());
            }
        }
        let entries: std::vec::Vec<(&[u8], Win32FileAttrData)> = owned_paths
            .iter()
            .map(|p| (p.as_slice(), attr_file))
            .collect();
        let count = populate_live_catalog_meta(b"c:/x4/extensions/", &entries);
        assert_eq!(count, 6_400);
        assert!(live_authoritative());
        set_mode(MODE_ACTIVE);

        let (w_miss, l_miss) = to_wide::<128>(b"C:\\X4\\extensions\\mod_42\\libraries\\absent_file.xml");
        let (w_hit, l_hit) = to_wide::<128>(b"C:\\X4\\extensions\\mod_42\\libraries\\asset_37.xml");
        let mut os_calls = 0u64;
        let mut written = [0u8; 36];

        let t0 = std::time::Instant::now();
        for _ in 0..50_000 {
            let r = dispatch_file_attributes(
                &w_miss[..l_miss],
                |_| {
                    os_calls += 1;
                    None
                },
                |_| {},
            );
            assert_eq!(r, INVALID_FILE_ATTRIBUTES);
        }
        let d_attr_miss = t0.elapsed();

        let t1 = std::time::Instant::now();
        for _ in 0..50_000 {
            let ok = dispatch_file_attributes_ex(
                &w_miss[..l_miss],
                GET_FILE_EX_INFO_STANDARD,
                |b| {
                    written = *b;
                    true
                },
                || {
                    os_calls += 1;
                    None
                },
                |_| {},
            );
            assert_eq!(ok, 0);
        }
        let d_ex_miss = t1.elapsed();

        let t2 = std::time::Instant::now();
        for _ in 0..50_000 {
            let h = dispatch_create_file_read(
                &w_miss[..l_miss],
                0x8000_0000,
                OPEN_EXISTING,
                || {
                    os_calls += 1;
                    INVALID_HANDLE_VALUE
                },
                |_| {},
            );
            assert_eq!(h, INVALID_HANDLE_VALUE);
        }
        let d_create_miss = t2.elapsed();

        let t3 = std::time::Instant::now();
        for _ in 0..50_000 {
            let ok = dispatch_file_attributes_ex(
                &w_hit[..l_hit],
                GET_FILE_EX_INFO_STANDARD,
                |b| {
                    written = *b;
                    true
                },
                || {
                    os_calls += 1;
                    Some(0x20)
                },
                |_| {},
            );
            assert_eq!(ok, 1);
        }
        let d_ex_hit = t3.elapsed();

        assert_eq!(os_calls, 0);
        assert_eq!(patch_saved_stats(), 200_000);
        assert_eq!(written, attr_file.to_le_bytes());
        std::eprintln!(
            "load_fast 50k dispatch (6400 entries): attr_miss={:.2}ms ex_miss={:.2}ms create_miss={:.2}ms ex_hit={:.2}ms",
            d_attr_miss.as_secs_f64() * 1e3,
            d_ex_miss.as_secs_f64() * 1e3,
            d_create_miss.as_secs_f64() * 1e3,
            d_ex_hit.as_secs_f64() * 1e3,
        );

        set_mode(MODE_OFF);
        clear_live_catalog();
        reset_stats();
    });
}
