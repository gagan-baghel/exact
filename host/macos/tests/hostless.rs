//! Hostless ABI parity, source-contract, plist, and single-archive selector tests (`LLP 1252` D5, W1).

use exact_macos::{
    build::{emit_links, preview_recipe_args, select_for_plan},
    plist::render_info_plist,
    MacosAppConfig, WindowConfig,
};
use std::{collections::BTreeMap, fs, path::Path};

#[path = "tabs/selection.rs"]
mod tab_selection;

fn parse_swift_enum(swift: &str, enum_name: &str) -> BTreeMap<String, u32> {
    let marker = format!("enum {enum_name}: UInt32 {{");
    let (_, after) = swift
        .split_once(&marker)
        .unwrap_or_else(|| panic!("missing {marker} in generated Scene.swift"));
    let (body, _) = after
        .split_once('}')
        .unwrap_or_else(|| panic!("unterminated {marker}"));
    let mut map = BTreeMap::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("case ") else {
            continue;
        };
        let Some((name, val)) = rest.split_once('=') else {
            continue;
        };
        let clean = name.trim().trim_matches('`').to_ascii_lowercase();
        let id: u32 = val.trim().parse().expect("valid enum discriminant");
        map.insert(clean, id);
    }
    map
}

fn check_scene_abi(swift: &str) -> Result<usize, String> {
    let swift_tables = parse_swift_enum(swift, "SceneTable");
    let swift_arrays = parse_swift_enum(swift, "SceneArray");
    if swift_tables.is_empty() || swift_arrays.is_empty() {
        return Err("empty SceneTable or SceneArray enum".into());
    }
    let mut matched = 0;
    for (&ref name, &swift_id) in &swift_tables {
        let Some(rust_table) = exact_scene::Table::named(name) else {
            return Err(format!("Swift SceneTable.{name} missing in Rust Table"));
        };
        let rust_id = rust_table as u32;
        if rust_id != swift_id {
            return Err(format!(
                "SceneTable.{name} mismatch: Swift={swift_id} vs Rust={rust_id}"
            ));
        }
        matched += 1;
    }
    for (name, &swift_id) in &swift_arrays {
        // Swift strips underscores in enum case names (e.g. `glyph_lines` -> `glyphlines`).
        let mut found = None;
        for wire in 0u32..128 {
            if let Some(arr) = exact_scene::Array::of(wire) {
                if arr.name().replace('_', "").eq_ignore_ascii_case(name) {
                    found = Some(wire);
                    break;
                }
            }
        }
        let Some(rust_id) = found else {
            return Err(format!("Swift SceneArray.{name} missing in Rust Array"));
        };
        if rust_id != swift_id {
            return Err(format!(
                "SceneArray.{name} mismatch: Swift={swift_id} vs Rust={rust_id}"
            ));
        }
        matched += 1;
    }
    Ok(matched)
}

#[test]
fn scene_swift_table_and_array_ids_match_rust_and_compile_under_appkit_with_w1_seed() {
    // Verify base, typography, and native catalogues (every non-extension table must match Rust).
    let base_count = check_scene_abi(exact_scene::SWIFT).unwrap();
    assert!(base_count > 10);
    assert!(
        exact_scene::SWIFT.contains("#elseif canImport(AppKit)\nimport AppKit"),
        "Scene.swift must import AppKit on macOS"
    );
    assert!(
        exact_scene::TYPOGRAPHY_SWIFT
            .contains("#if canImport(UIKit) || canImport(AppKit)\nfunc textDecoration("),
        "textDecoration must be available under AppKit"
    );
    assert!(
        exact_scene::TYPOGRAPHY_SWIFT
            .contains("#if canImport(UIKit) || canImport(AppKit)\nfunc textAlignment("),
        "textAlignment must be available under AppKit"
    );

    // Tier-2 keeps the GlyphLines ABI when new tables precede the sparse extensions (LLP 1252 D2.1).
    let (_, tier2_swift) = exact_scene::TIER2_HEADERS[0];
    let tier2_tables = parse_swift_enum(tier2_swift, "SceneTable");
    assert_eq!(tier2_tables["glyphlines"], 15);
    assert_eq!(tier2_tables["borderpattern"], 16);
    assert_eq!(
        tier2_tables.values().max(),
        Some(&tier2_tables["borderpattern"])
    );

    // W1 seeded mutation: shifting a SceneTable discriminant by +1 must be refused.
    let seeded = exact_scene::SWIFT.replacen("case `paint` = ", "case `paint` = 99", 1);
    assert_ne!(seeded, exact_scene::SWIFT);
    let err = check_scene_abi(&seeded).unwrap_err();
    assert!(err.contains("SceneTable.paint mismatch"), "{err}");
}

#[test]
fn seeded_macos_swift_source_contract_enforces_perf_and_ownership_laws() {
    let swift_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    let mut files: Vec<_> = fs::read_dir(&swift_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "swift"))
        .collect();
    files.sort();
    assert!(files.len() >= 7, "expected at least 7 Swift host files");

    fn audit(sources: &[(String, String)]) -> Result<usize, String> {
        let mut tracking_sites = 0usize;
        for (name, text) in sources {
            let lines = text.lines().count();
            if lines > 1500 {
                return Err(format!("{name} has {lines} lines (cap 1500)"));
            }
            let code_lines: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            if code_lines.contains("static var") {
                return Err(format!("{name} contains process-wide `static var` (P12)"));
            }
            if code_lines.contains("func resetCursorRects(") {
                return Err(format!(
                    "{name} overrides resetCursorRects (forbidden by LLP 1252 D3.2)"
                ));
            }
            let hits = code_lines.matches("NSTrackingArea(").count();
            if hits > 0 && name != "SessionView.swift" {
                return Err(format!(
                    "{name} constructs NSTrackingArea outside SessionView.swift (D3.2)"
                ));
            }
            tracking_sites += hits;
            // Check every `func keyDown(...)` method body in the file, not just the first one.
            let mut search_from = 0usize;
            while let Some(rel) = code_lines[search_from..].find("func keyDown(") {
                let idx = search_from + rel;
                let tail = &code_lines[idx..];
                let mut depth = 0i32;
                let mut saw_open = false;
                let mut body = String::new();
                for ch in tail.chars() {
                    body.push(ch);
                    if ch == '{' {
                        depth += 1;
                        saw_open = true;
                    } else if ch == '}' {
                        depth -= 1;
                        if saw_open && depth == 0 {
                            break;
                        }
                    }
                }
                if body.contains("rebuildKeyViewLoopIfNeeded(") {
                    return Err(format!(
                        "{name} rebuilds key-view loop eagerly inside keyDown (D3.1)"
                    ));
                }
                search_from = idx + "func keyDown(".len();
            }
            if name == "Field.swift" {
                if code_lines.contains("NSLayoutManager(") || code_lines.contains(".layoutManager")
                {
                    return Err("Field.swift forces TextKit 1 fallback (Exact2 Trap 12)".to_owned());
                }
                if !code_lines.contains("NSTextLayoutManager(") {
                    return Err(
                        "Field.swift must construct NSTextLayoutManager for TextKit 2".to_owned(),
                    );
                }
            }
        }
        if tracking_sites != 1 {
            return Err(format!(
                "expected exactly 1 NSTrackingArea construction site, found {tracking_sites}"
            ));
        }
        Ok(tracking_sites)
    }

    let sources: Vec<(String, String)> = files
        .iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(p).unwrap(),
            )
        })
        .collect();
    assert_eq!(audit(&sources).unwrap(), 1);

    // W1 seed 1: adding a per-node `resetCursorRects` override must fail.
    let mut seeded_cursor = sources.clone();
    seeded_cursor[0]
        .1
        .push_str("\noverride func resetCursorRects() {}\n");
    assert!(audit(&seeded_cursor)
        .unwrap_err()
        .contains("resetCursorRects"));

    // W1 seed 2: adding a second NSTrackingArea inside Controls.swift must fail.
    let mut seeded_tracking = sources.clone();
    let controls = seeded_tracking
        .iter_mut()
        .find(|(n, _)| n == "Controls.swift")
        .unwrap();
    controls
        .1
        .push_str("\nlet _ = NSTrackingArea(rect: .zero, options: [], owner: nil)\n");
    assert!(audit(&seeded_tracking)
        .unwrap_err()
        .contains("NSTrackingArea"));

    // W1 seed 3: calling rebuildKeyViewLoopIfNeeded inside keyDown must fail.
    let mut seeded_tab = sources.clone();
    let controls = seeded_tab
        .iter_mut()
        .find(|(n, _)| n == "Controls.swift")
        .unwrap();
    controls.1.push_str(
        "\noverride func keyDown(with event: NSEvent) { rebuildKeyViewLoopIfNeeded() }\n",
    );
    assert!(audit(&seeded_tab).unwrap_err().contains("keyDown"));

    // W1 seed 3b: reverting Field.swift to TextKit 1 (`NSLayoutManager`) must fail (`Exact2 Trap 12`).
    let mut seeded_tk1 = sources.clone();
    let field = seeded_tk1
        .iter_mut()
        .find(|(n, _)| n == "Field.swift")
        .unwrap();
    field.1.push_str("\nlet _ = NSLayoutManager()\n");
    assert!(audit(&seeded_tk1).unwrap_err().contains("TextKit 1"));

    // W1 seed 4: adding `static var` global state must fail (`P12`).
    let mut seeded_global = sources;
    seeded_global[0].1.push_str("\nstatic var leaked = 0\n");
    assert!(audit(&seeded_global).unwrap_err().contains("static var"));
}

#[test]
fn swift_sources_pass_swift_format_on_macos() {
    #[cfg(not(target_os = "macos"))]
    return;
    #[cfg(target_os = "macos")]
    {
        // Format private copies together. Spawning Xcode tooling per source dominates
        // the hostless tests as the number of optional Swift files grows.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut files = Vec::new();
        for dir in ["swift", "bench"] {
            for entry in fs::read_dir(root.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|e| e == "swift") {
                    let copy = temp.path().join(format!("{}.swift", files.len()));
                    fs::copy(&path, &copy).unwrap();
                    files.push((path, copy));
                }
            }
        }
        assert!(!files.is_empty());
        let status = std::process::Command::new("xcrun")
            .args(["swift-format", "format", "--in-place"])
            .args(files.iter().map(|(_, copy)| copy))
            .status()
            .unwrap();
        assert!(status.success());
        for (path, copy) in files {
            assert_eq!(
                fs::read_to_string(copy).unwrap(),
                fs::read_to_string(&path).unwrap(),
                "run `xcrun swift-format format -i {}`",
                path.display()
            );
        }
    }
}

#[test]
fn seeded_manifest_and_plist_validation_refuses_bad_bounds_and_escapes_xml() {
    let mut cfg = MacosAppConfig::parse_json(
        r#"{"name": "Alder & Spindle", "id": "com.example.shop", "host": {"macos": {"minimumOS": "14.2", "window": {"width": 800, "height": 600, "minWidth": 320, "minHeight": 240}}}}"#,
        "shop",
    )
    .unwrap();
    let xml = render_info_plist(&cfg).unwrap();
    assert!(xml.contains("Alder &amp; Spindle"));
    assert!(xml.contains("<string>14.2</string>"));
    assert!(xml.contains("NSAutoFillRequiresTextContentTypeForOneTimeCodeOnMac"));
    assert!(xml.contains("<real>800</real>"));

    // Missing host.macos falls back cleanly to defaults.
    let minimal = MacosAppConfig::parse_json(r#"{"name": "Shop"}"#, "shop").unwrap();
    assert_eq!(minimal.minimum_os, "14.0");
    assert_eq!(minimal.window.width, 900.0);

    // W1 seed: minWidth > width must fail loudly (`P13`).
    cfg.window = WindowConfig {
        width: 300.0,
        height: 400.0,
        min_width: 500.0,
        ..exact_macos::DEFAULT_WINDOW
    };
    assert!(render_info_plist(&cfg)
        .unwrap_err()
        .contains("cannot exceed"));
}

#[test]
fn single_archive_recipe_selector_matches_plan_capabilities_and_no_std_hello() {
    let hello = contract::compile("component App:\n  view:\n    text \"Hello world\"\n").unwrap();
    let cfg = MacosAppConfig::defaults_for("hello");
    let (sel_rel, args_rel) = preview_recipe_args(&hello, &cfg, true).unwrap();
    assert_eq!(sel_rel.archive_plan.piece, "session");
    assert!(
        sel_rel.no_std,
        "release hello must select exact_core_no_std"
    );
    assert!(!sel_rel.styled_measure);
    assert!(!sel_rel.heading);
    assert!(
        args_rel.iter().any(|a| a.contains("exact_core_no_std")),
        "{args_rel:?}"
    );
    assert!(
        args_rel
            .iter()
            .any(|a| a.contains("exact_no_scene_colours")),
        "macOS Core products must pass exact_no_scene_colours: {args_rel:?}"
    );
    let (_, links_hello) = emit_links(&sel_rel);
    assert!(links_hello.contains("exact_session_create("));
    assert!(!links_hello.contains("exact_session_create_styled("));
    assert!(!include_str!("../swift/Snapshot.swift").contains("exact_snapshot_side_text("));

    // Interactive plan with scroll selects strictly ONE archive (`inputs`) and captured ABI.
    let interactive = contract::compile(
        "component App:\n  state n = 0\n  action bump:\n    n = n + 1\n  view:\n    scroll height=200 width=300:\n      button \"Tap\" press=bump\n      text `${n}` role=\"status\"\n",
    )
    .unwrap();
    let sel_int = select_for_plan(&interactive, &cfg, true);
    assert_eq!(sel_int.archive_plan.piece, "inputs");
    assert!(!sel_int.no_std);
    assert!(sel_int.styled_measure);
    assert!(!sel_int.heading);
    let (hdr, links_int) = emit_links(&sel_int);
    assert!(!links_int.contains("ExactSceneScrollPosition"));
    assert!(hdr.contains("exact_clock_shown_scroll_quiet"));
    assert!(links_int.contains("let exact_session_press = exact_clock_shown_press"));

    // An empty dictionary can still introduce Swift type metadata in a text-only app.
    let motion = "doc.setBoundsOrigin(";
    assert!(!include_str!("../swift/Applier.swift").contains(motion));
    assert!(!links_hello.contains(motion));
    assert!(links_int.contains(motion));
    for pinned in [true, false] {
        let mut plan = sel_int.clone();
        plan.pinned_headers = pinned;
        plan.transform = !pinned;
        assert!(!emit_links(&plan).1.contains(motion));
    }

    // Tier-2 plan auto-promotes `tier2`, keeps Tier-1 (`apps/hello`) free of `MacGlyphTextView`.
    let tier2 = contract::compile(
        "component App:\n  view:\n    text \"Balanced headline\" text-wrap=\"balance\"\n",
    )
    .unwrap();
    let sel_t2 = select_for_plan(&tier2, &cfg, true);
    assert!(sel_t2.tier2, "text-wrap=balance must auto-promote Tier-2");
    assert!(sel_t2.archive_plan.tier2);
    let (hdr_t2, links_t2) = emit_links(&sel_t2);
    assert!(hdr_t2.contains("exact_session_font_ref"));
    assert!(links_t2.contains("MacGlyphTextView(frame: .zero)"));
    assert!(links_t2.contains("exact_snapshot_side_text("));

    // P9 link omission: `apps/hello` must emit zero optional host subsystem references.
    for forbidden in [
        "exact_snapshot_side_text(",
        "SceneScrollView(",
        "ExactSceneScrollPosition",
        "NSWorkspace.shared.open(",
        "let macChoiceMask:",
        "MacDialogHost(",
        "MacMenuHost(",
        "MacToolbarHost(",
        "MacMaterialView(",
        "MacDragDropHost(",
        "SceneSecureTextField(",
        "SceneTextField(",
        "SceneTextAreaScroll(",
        "SceneImageView(",
        "SceneVectorView(",
        "MacGlyphTextView(frame:",
    ] {
        assert!(
            !links_hello.contains(forbidden),
            "apps/hello Links.swift unexpectedly references `{forbidden}` (P9)"
        );
    }

    // Field plan selects `Field.swift` helpers while hello emits zero `SceneTextField` symbols.
    let field_plan = contract::compile(
        "component App:\n  state s = \"\"\n  action edit(v: string):\n    s = v\n  view:\n    input value=s input=edit placeholder=\"Search\" aria-label=\"Search\"\n",
    )
    .unwrap();
    let sel_f = select_for_plan(&field_plan, &cfg, true);
    assert!(sel_f.field);
    let (_, links_f) = emit_links(&sel_f);
    assert!(links_f.contains("@MainActor func makeMacFieldView("));
    assert!(links_f.contains("SceneTextField(nodeId:"));
    assert!(links_f.contains("SceneSecureTextField(nodeId:"));

    // Full `apps/shop` plan must admit whole under macOS literal-colour emission (`LLP 1252` D2.2).
    let shop_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/shop/app.contract");
    let (shop_plan, _, _) = exact_macos::build::compile_app_or_origin(&shop_path.parent().unwrap())
        .expect("compile apps/shop");
    let sel_shop = select_for_plan(&shop_plan, &cfg, false);
    assert!(sel_shop.heading);
    assert!(sel_shop.tier2, "apps/shop must select Tier-2 text");
    assert!(sel_shop.archive_plan.images, "apps/shop must select images");
    assert!(sel_shop.vectors, "apps/shop must select vectors");
    assert!(sel_shop.transport, "apps/shop must select transport");
    let links = emit_links(&sel_shop).1;
    assert!(links.contains(r#"["http", "https", "mailto", "tel"].contains(scheme)"#));
    let emitted_shop = exact_core_link::emit_native_with_colours(
        &shop_plan,
        sel_shop.archive_plan.images,
        sel_shop.archive_plan.tier2,
        sel_shop.native_hints,
        sel_shop.scene_admission,
        true,
    );
    assert!(
        emitted_shop.is_ok(),
        "apps/shop must admit whole under literal-colour macOS emission: {:?}",
        emitted_shop.err()
    );

    // Wave 1 B1/B2 regression: static and computed named role colours (`AccentColor`,
    // `AccentColorText`) on text `color` and `background-color` must admit whole on macOS.
    let role_plan = contract::compile(
        r##"component App:
  state on = false
  action flip:
    on = !on
  view:
    column width="100%" height="100%":
      button press=flip background-color="AccentColor":
        text "Flip" color=(on ? "AccentColorText" : "light-dark(#1D1D1F, #F5F5F7)")
      text "Role" color="AccentColor"
"##,
    )
    .unwrap();
    let sel_role = select_for_plan(&role_plan, &cfg, false);
    let emitted_role = exact_core_link::emit_native_with_colours(
        &role_plan,
        sel_role.archive_plan.images,
        sel_role.archive_plan.tier2,
        sel_role.native_hints,
        sel_role.scene_admission,
        true,
    );
    assert!(
        emitted_role.is_ok(),
        "named role colours (static and ternary) must admit whole on macOS: {:?}",
        emitted_role.err()
    );

    // Wave 2 B2 regression: short-circuit `&&` inside a style ternary guard (including inside a
    // `for` loop) and `box-shadow` must admit whole on macOS without hitting runtime refusal.
    let guard_and_shadow = contract::compile(
        r##"component App:
  state active = true
  state hoverId = "a"
  state items = ["a", "b"]
  view:
    column width="100%" height="100%" box-shadow="0 2px 8px rgba(0, 0, 0, 0.12)":
      for x in items key=x:
        view background-color=((active && x == hoverId) ? "#dcebfd" : "#ffffff"):
          text x
"##,
    )
    .unwrap();
    let sel_gs = select_for_plan(&guard_and_shadow, &cfg, false);
    assert!(
        sel_gs.box_shadow,
        "box-shadow must set SelectedPlan.box_shadow"
    );
    assert!(
        !sel_rel.box_shadow,
        "apps/hello must keep box_shadow == false (P9)"
    );
    let emitted_gs = exact_core_link::emit_native_with_colours(
        &guard_and_shadow,
        sel_gs.archive_plan.images,
        sel_gs.archive_plan.tier2,
        sel_gs.native_hints,
        sel_gs.scene_admission,
        true,
    );
    assert!(
        emitted_gs.is_ok(),
        "short-circuit && inside style ternary guard + box-shadow must admit whole: {:?}",
        emitted_gs.err()
    );

    // Wave 3b Bug #1 regression: `svg` WITHOUT `image` must set `archive_plan.images = true`
    // so Rust compiles with `exact_canvas_images` matching `exact_scene_images::VECTORS_*` Swift
    // headers (`SceneTable` / `SceneArray` ABI alignment).
    let svg_only = contract::compile(
        r##"component App:
  view:
    column width=200 height=100 box-shadow="0 2px 6px rgba(0, 0, 0, 0.2)":
      svg width=24 height=24 viewBox="0 0 24 24":
        circle cx=12 cy=12 r=10 fill="none" stroke="#0066e6" stroke-width=2
"##,
    )
    .unwrap();
    let sel_svg = select_for_plan(&svg_only, &cfg, false);
    assert!(sel_svg.vectors);
    assert!(
        sel_svg.archive_plan.images,
        "svg-without-image plan must enable archive_plan.images so Rust SceneTable ordinals match exact_scene_images::VECTORS_* Swift headers"
    );
    let (_, svg_args) = preview_recipe_args(&svg_only, &cfg, false).unwrap();
    assert!(
        svg_args.iter().any(|a| a.contains("exact_canvas_images")),
        "svg-without-image archive recipe must pass --cfg exact_canvas_images: {svg_args:?}"
    );
}

#[test]
fn macos_video_origin_image_schema_back_and_dialog_regressions_hold() {
    let cfg = MacosAppConfig::defaults_for("Check");

    // 1. `<video>` emits `ExactSceneVideoMedia`, `.videomedia`, and default paused flag `1`.
    let video_plan = contract::compile(
        "component App:\n  view:\n    video src=\"https://media.example/clip.mp4\" width=320 height=180\n",
    )
    .unwrap();
    let sel_video = select_for_plan(&video_plan, &cfg, true);
    assert!(sel_video.video);
    let (_, links_video) = emit_links(&sel_video);
    assert!(links_video.contains("let row: ExactSceneVideoMedia? = snapshot.row(id, .videomedia)"));
    assert!(links_video.contains("SceneTable.videomedia.rawValue"));
    assert!(links_video.contains("flags: row?.flags ?? 1"));
    assert!(!links_video.contains("ExactSceneVideo?"));
    assert!(!links_video.contains("snapshot.row(id, .video)"));

    // The Origin clock runs on its own session.
    let timed_plan = contract::compile(
        "component App:\n  state n = 0\n  action tick:\n    n = n + 1\n  task t mount:\n    every(1000, tick)\n  view:\n    text `n:${n}`\n",
    )
    .unwrap();
    let mut sel_origin = select_for_plan(&timed_plan, &cfg, false);
    sel_origin.origin = true;
    sel_origin.captured = None;
    sel_origin.archive_plan.catalogue = "rust".to_owned();
    sel_origin.archive_plan.piece = "origin".to_owned();
    let (hdr_origin, links_origin) = emit_links(&sel_origin);
    assert!(hdr_origin.contains("exact_origin_view_live_clock"));
    assert!(hdr_origin.contains("exact_origin_view_deadline"));
    assert!(hdr_origin.contains("exact_origin_view_wake"));
    for name in ["resize", "scrolled", "live_clock", "deadline", "wake"] {
        let alias = format!("let exact_session_{name} = exact_origin_view_{name}");
        assert!(links_origin.contains(&alias), "missing {alias}");
    }
    assert!(!links_origin.contains("exact_origin_view_take_renewed"));
    assert!(!links_origin.contains("exact_session_fixtures"));
    assert!(!links_origin.contains("exact_session_url"));
    assert!(links_origin.contains("func queryAppSessionURL("));
    let control_srv = include_str!("../swift/ControlServer.swift");
    assert!(!control_srv.contains("exact_session_url("));
    assert!(control_srv.contains("queryAppSessionURL("));

    // 3. Image-only app without typography/native_hints/vectors must generate matching
    //    `exact_typography` scene headers (schema 23) matching `core_product.rs` Rust `--cfg`.
    let img_plan = contract::compile(
        "component App:\n  view:\n    image \"https://img.example/a.png\" alt=\"Photo\" width=100 height=100\n",
    )
    .unwrap();
    let sel_img = select_for_plan(&img_plan, &cfg, true);
    assert!(sel_img.archive_plan.images);
    let (rust_match_h, _) = exact_apple_tool::build::scene_headers(
        sel_img.scene_admission,
        sel_img.archive_plan.catalogue.starts_with("rust-vectors"),
        sel_img.native_hints,
        sel_img.typography || sel_img.archive_plan.images,
        sel_img.archive_plan.images,
        sel_img.archive_plan.tier2,
    );
    let build_rs = include_str!("../src/build.rs");
    assert!(
        build_rs.contains("selected.typography || selected.archive_plan.images"),
        "build.rs must pass effective typography flag matching core_product.rs"
    );
    assert!(
        rust_match_h.contains("ExactSceneTextStyle"),
        "image-only scene header must match Rust exact_typography layout"
    );

    // 4. Routed macOS `postAppBack` runs a turn after posting `Event::Back`.
    let routed_plan = contract::compile(
        "routes nav:\n  home \"/\" Home:\n    item \"/item\" Item\n  notfound Home\ncomponent App:\n  view:\n    main:\n      outlet\ncomponent Home:\n  view:\n    text \"Home\"\ncomponent Item:\n  view:\n    text \"Item\"\n",
    )
    .unwrap();
    let sel_route = select_for_plan(&routed_plan, &cfg, true);
    assert!(sel_route.router);
    let (_, links_route) = emit_links(&sel_route);
    assert!(
        links_route.contains("exact_session_back(session) && exact_session_run(session)"),
        "postAppBack must run a turn after posting Back:\n{links_route}"
    );

    // 5. Dialog host invariants: decoupled sheet endSheet, external-host guard in Applier,
    //    sheet-aware enclosingSessionView, popover tracking, closedBy == 0 guard, NSAlert endSheet.
    let dialogs_swift = include_str!("../swift/Dialogs.swift");
    let applier_swift = include_str!("../swift/Applier.swift");
    let controls_swift = include_str!("../swift/Controls.swift");
    let menus_swift = include_str!("../swift/Menus.swift");
    assert!(dialogs_swift.contains("performImmediate"));
    assert!(dialogs_swift.contains("openPopovers"));
    assert!(dialogs_swift.contains("openAlerts"));
    assert!(dialogs_swift.contains("spec.closedBy == 0"));
    assert!(dialogs_swift.contains("isExternallyHostedDialog"));
    assert!(applier_swift.contains("isExternallyHostedAppDialog(self, id)"));
    assert!(controls_swift.contains("window?.sheetParent ?? window?.parent"));
    assert!(menus_swift.contains("onClose"));
}

#[test]
fn macos_p1_incremental_hit_testing_field_ime_and_subsystem_regressions_hold() {
    let cfg = MacosAppConfig::defaults_for("Check");
    let applier = include_str!("../swift/Applier.swift");
    let controls = include_str!("../swift/Controls.swift");
    let row_recycle = include_str!("../swift/RowRecycle.swift");
    let text = include_str!("../swift/Text.swift");
    let glyph = include_str!("../swift/GlyphText.swift");
    let fonts = include_str!("../swift/Fonts.swift");
    let input = include_str!("../swift/Input.swift");
    let drag_drop = include_str!("../swift/DragDrop.swift");
    let field = include_str!("../swift/Field.swift");
    let session = include_str!("../swift/SessionView.swift");
    let control_srv = include_str!("../swift/ControlServer.swift");
    let images = include_str!("../swift/Images.swift");
    let wake = include_str!("../swift/Wake.swift");
    let world = include_str!("../swift/WorldView.swift");
    let video = include_str!("../swift/VideoView.swift");
    let scroll = include_str!("../swift/Scroll.swift");
    let transport = include_str!("../swift/TransportHost.swift");
    let origin = include_str!("../swift/OriginStartup.swift");
    let vectors = include_str!("../swift/Vectors.swift");
    let snapshot = include_str!("../swift/Snapshot.swift");
    let build_rs = include_str!("../src/build.rs");

    // 1. Incremental side-table removals, property resets, CAShapeLayer reuse, and recycle resets.
    assert!(
        applier.contains(
            "r.table != SceneTable.node.rawValue && r.table != SceneTable.entry.rawValue"
        ),
        "Applier must dirty nodes on non-Node/non-Entry side-table removals"
    );
    assert!(
        controls.contains("!(fillLayer is CAShapeLayer)"),
        "SceneBoxView.updateLayer must not reuse a CAShapeLayer for uniform-radius CALayer fills"
    );
    assert!(controls.contains("removeAppMaterialFromBox(self)"));
    assert!(controls.contains("appearance = nil"));
    assert!(row_recycle.contains("if hoveredNode == old { hoveredNode = nil }"));
    assert!(row_recycle.contains("view.setAccessibilityIdentifier(\"\")"));
    assert!(row_recycle.contains("view.appearance = nil"));
    assert!(scroll.contains("host?.clearMacScrollReports(for: oldId)"));
    assert!(text.contains("setAccessibilityIdentifier(\"\")"));
    assert!(glyph.contains("setAccessibilityIdentifier(\"\")"));
    assert!(images.contains("setAccessibilityIdentifier(\"\")"));
    assert!(vectors.contains("setAccessibilityIdentifier(\"\")"));
    assert!(video.contains("setAccessibilityIdentifier(\"\")"));

    let full_plan = contract::compile(
        r##"routes nav:
  home "/" Home:
    detail "/detail" Detail
  notfound Home
component App:
  state query = ""
  action edit(v: string):
    query = v
  action save:
    query = ""
  view:
    main:
      header:
        button "Save" press=save
      outlet
      input value=query input=edit placeholder="Find" aria-label="Find"
      scroll height=100 width=200:
        text "Row" white-space="nowrap"
      image "https://img.example/a.png" alt="Logo" width=40 height=40
component Home:
  view:
    column color-scheme="dark" backgroundMaterial="regular":
      text "Home"
component Detail:
  view:
    text "Detail"
"##,
    )
    .unwrap();
    let mut sel_full = select_for_plan(&full_plan, &cfg, false);
    sel_full.nav_chrome = true;
    let (_, links_full) = emit_links(&sel_full);
    assert!(
        links_full.contains("field.applyPlaceholder(hints?.placeholder ?? \"\", colour: phColor"),
        "SceneTextField must reset placeholder when FieldHints is removed"
    );
    assert!(
        links_full.contains("let paint = snapshot.row(id, .paint) ?? ExactScenePaint()")
            && links_full.contains("scroll.fill = (paint.background_light, paint.background_dark)")
            && links_full.contains("scroll.applyRoundedClip("),
        "configureMacScrollView must clear the fill and clip when Paint is removed"
    );
    assert!(
        links_full.contains("removeAppMaterialFromBox(box)"),
        "applyAppMaterialOnBox must remove MacMaterialView when Material is removed"
    );
    assert!(
        links_full.contains("host.installedColourScopes.remove(id)")
            && links_full.contains("host.refreshAppearances(in:"),
        "applyAppColourScopes must reset view.appearance = nil when ColourScope is removed"
    );

    // 2. Hit-testing, modality, DragDrop Y-flip, Tab loop, nowrap/whitespace, custom fonts, Dark Mode.
    assert!(glyph.contains("override var acceptsFirstResponder: Bool { false }"));
    assert!(glyph.contains("isInsidePressableControl"));
    assert!(glyph.contains("if !sameGlyphs {"));
    assert!(
        !controls.contains("alphaValue > 0.001"),
        "SceneBoxView.hitTest must keep opacity: 0 nodes hittable"
    );
    assert!(controls.contains("zPosition"));
    assert!(controls.contains("clipMaskLayer"));
    assert!(include_str!("../swift/WindowHit.swift").contains("expandedHitBounds.contains("));
    assert!(applier.contains("SceneLinkTextView(nodeId: id, frame: .zero)"));
    assert!(drag_drop.contains("view.contentHit(at: point)"));
    assert!(input.contains("!view.isHiddenOrHasHiddenAncestor"));
    assert!(snapshot.contains("func isAccessibilityHidden(_ id: UInt32)"));
    assert!(text.contains("macWhitespaceIsPreLine(whitespace)"));
    assert!(text.contains("resolveMacCustomFont("));
    assert!(text.contains("override func viewDidChangeEffectiveAppearance()"));
    assert!(text.contains("func macViewIsDark(_ view: NSView) -> Bool"));
    assert!(
        applier.contains("macWhitespaceIsNowrap(clampInfo.whitespace) ? 1 : Int(clampInfo.clamp)")
    );
    assert!(fonts.contains("postScriptName"));
    let appearance =
        "let dark = view.superview != nil ? macViewIsDark(view) : host.isDarkAppearance";
    let (_, themed) = links_full.split_once(appearance).unwrap();
    assert!(themed.contains("applyMacFieldBox(field, node, snapshot, dark)"));
    assert!(themed.contains("applyMacFieldBox(areaScroll, node, snapshot, dark,"));
    assert!(links_full
        .contains("let drawing = macViewAppearance(imgView.superview == nil ? host : imgView)"));
    assert!(links_full.contains("macWhitespaceIsPreLine"));

    // 3. Field IME pendingValue, fieldPolicy/fieldChange, placeholder clear, and re-entrant take().
    let (_, apply) = field
        .split_once("func applyControlledValue(_ value: String)")
        .unwrap();
    let (before_update, _) = apply.split_once("lastAuthoredValue = value").unwrap();
    assert!(
        before_update.contains("if isComposing"),
        "SceneTextField.applyControlledValue must check isComposing before updating lastAuthoredValue"
    );
    assert!(field.contains("pendingValue = nil"));
    assert!(field.contains("var changeOnly = false"));
    assert!(field
        .contains("if placeholderAttributedString != nil { placeholderAttributedString = nil }"));
    assert!(links_full.contains("SceneFlag.fieldChange"));
    assert!(
        !applier.contains("updatePointerTarget("),
        "Applier.apply must not call updatePointerTarget before exact_session_acknowledge"
    );
    let ack_idx = session
        .find("acknowledgeAppRevision(self, session, &ack)")
        .unwrap();
    let ptr_idx = session.find("updatePointerTarget(windowPoint:").unwrap();
    assert!(
        ack_idx < ptr_idx,
        "SessionView.take must run updatePointerTarget after acknowledgeAppRevision"
    );
    assert!(
        session.contains("if revision.header.whole == 0 && refused {\n        take()"),
        "SessionView.take must retry take() after refusing an incremental delta"
    );

    // 4. ControlServer, Images, Wake, WorldView, VideoView, Scroll, Toolbar, Transport, Dev restamp, OriginStartup.
    assert!(control_srv.contains("SO_NOSIGPIPE"));
    assert!(control_srv.contains("setCancelHandler"));
    assert!(control_srv.contains("queue: ioQueue"));
    assert!(!control_srv.contains("makeReadSource(fileDescriptor: fd, queue: .main)"));
    assert!(images.contains("self.flights[url] === flight"));
    assert!(images.contains("decodeNextWaiterGroup"));
    assert!(images.contains("evictDiskCacheIfNeeded"));
    assert!(images.contains("parseDiskMeta"));
    assert!(links_full.contains("#if DEVELOPMENT\n    let args = ProcessInfo.processInfo.arguments\n    if let idx = args.firstIndex(of: \"--transport-origin\")"));
    assert!(wake.contains("self.timer === source"));
    assert!(wake.contains("sameAppDeadlineArm(armedToken, token)"));
    assert!(wake.contains("clampedMicros"));
    assert!(world.contains(
        "audio.attachIfReady(worldHandle: handle, active: window != nil && !suspended && visible)"
    ));
    assert!(!world.contains("?? CAMetalLayer()"));
    assert!(!world.contains("layer = CAMetalLayer()"));
    assert!(world.contains("exact_world_set_visible"));
    assert!(world.contains("exact_world_set_suspended"));
    assert!(world.contains("exact_world_ended"));
    assert!(world.contains("viewDidChangeBackingProperties"));
    assert!(world.contains("Unmanaged<MacWorldWake>.fromOpaque(wakePtr).release()"));
    assert!(video.contains("scheme == \"https\" || scheme == \"http\""));
    assert!(video.contains("$0 == \"..\""));
    assert!(video.contains("queuePlayer.observe(\\.currentItem"));
    assert!(!video.contains("natural.width / scale"));
    assert!(scroll.contains("wheelState.unsentBegan != nil"));
    assert!(scroll.contains("momentum.isEmpty && wheelState.parentIncarnation != nil"));
    assert!(scroll.contains("target.incarnation == incarnation"));
    assert!(scroll.contains("horizontalScroller?.hitPart == .knob"));
    assert!(scroll.contains("verticalScroller?.hitPart == .knob"));
    assert!(scroll.contains("axis == .horizontal && range.width > 0"));
    assert!(scroll.contains("axis == .vertical && range.height > 0"));
    assert!(links_full.contains("th.sync(items: items, showBack: showBack, search: search)"));
    assert!(links_full.contains("win.toolbar === th.toolbar"));
    assert!(!links_full.contains("snapshot.all"));
    assert!(links_full.contains("activeRoutes.contains(action.route)"));
    assert!(transport.contains("Bundle.main.bundleIdentifier"));
    assert!(transport.contains("carrier.openKept(location: location, kept: kept)"));
    assert!(session.contains("openAppSession(self, raw, startURL)"));
    assert!(build_rs.contains("let candidate_bundle = stage.path().join(&name)"));
    assert!(build_rs.contains("let contents = candidate_bundle.join(\"Contents\")"));
    assert!(build_rs.contains("compiled.stage(&app_dir, &contents,"));
    assert!(build_rs.contains("fs::write(contents.join(\"Info.plist\"), plist)"));
    assert!(origin.contains("Int(min(ns, UInt64(Int.max)))"));
}

#[test]
fn macos_wave4_dogfood_regressions_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |rel: &str| fs::read_to_string(manifest_dir.join(rel)).unwrap();
    let app = read("swift/App.swift");
    let applier = read("swift/Applier.swift");
    let materials = read("swift/Materials.swift");
    let dialogs = read("swift/Dialogs.swift");
    let field = read("swift/Field.swift");
    let session = read("swift/SessionView.swift");
    let text = read("swift/Text.swift");
    let transport = read("swift/TransportHost.swift");

    // 1. Launch-dark appearance + SceneTextView live dark-arm ink resolution.
    assert!(app.contains("view.appearance = explicitAppearance"));
    assert!(text.contains("override func viewDidMoveToWindow()"));
    assert!(text.contains("hasAuthoredInk ? packedCGColor(dark ? darkInk : lightInk)"));

    // 2. Default font size parity (`NSFont.systemFontSize`, never hardcoded 15pt).
    assert!(!applier.contains("snapshot.font(id) ?? 15"));
    assert!(applier.contains("snapshot.font(id) ?? Float(NSFont.systemFontSize)"));

    // 3. Native `<button>` face detection ignores zero-sized child text nodes.
    assert!(applier.contains("cn.width > 0.5 && cn.height > 0.5"));

    // The AppKit window checks the order after a sibling loses its paint rank.
    assert!(applier.contains("current.filter { isAppBackdropSubview($0) }"));
    assert!(applier.contains("($0.1.layer?.zPosition ?? 0) < ($1.1.layer?.zPosition ?? 0)"));
    assert!(materials.contains("override func hitTest(_ point: NSPoint) -> NSView?"));

    // 5. Rounded multi-color border wedges clip to `own[side]` with `masksToBounds = true`.
    let borders = read("swift/Borders.swift");
    assert!(borders.contains("let own: [CGRect] = ["));
    assert!(borders.contains("edge.masksToBounds = true"));

    // 6. Native `<progress>` view (determinate bar + indeterminate spinner).
    assert!(read("swift/Controls.swift").contains("final class SceneProgressView: SceneBoxView"));
    assert!(applier.contains("case .progress:\n      wantedType = SceneProgressView.self"));

    // 7. Imperative `showModal()` dialog command selector & acknowledgment link generation.
    let show_modal_src = r#"component App:
  state status = "closed"
  action openDlg:
    showModal("confirm")
  action confirmAction:
    status = "confirmed"
  view:
    column width="100%" height="100%":
      text status
      button press=openDlg:
        text "Open"
      dialog id="confirm" role="alertdialog" aria-label="Confirm":
        text "Proceed?"
        button press=confirmAction commandfor="confirm" command="close":
          text "OK"
        button commandfor="confirm" command="close":
          text "Cancel"
"#;
    let plan = contract::compile(show_modal_src).expect("compile showModal contract");
    let selected = select_for_plan(&plan, &MacosAppConfig::defaults_for("modal"), false);
    assert!(
        selected.dialog_commands,
        "showModal() must enable dialog_commands"
    );
    let (h, s) = emit_links(&selected);
    assert!(h.contains("acknowledge_dialogs"));
    assert!(h.contains("set_presented_dialogs"));
    assert!(s.contains("create_styled_dialogs"));
    assert!(s.contains("applyAppDialogCommands(host, commands)"));
    assert!(dialogs.contains("func applyDialogCommands("));
    assert!(dialogs.contains("openBackgroundOverlays[dialogId] = scrim"));

    // 8. Async probe script stepping (`runProbeScriptAsync`) + transport probe metrics + muted placeholders.
    assert!(session.contains("func runProbeScriptAsync("));
    assert!(session.contains("payload[\"transport\"] = transportMetrics"));
    assert!(transport.contains("func probeMetrics() -> [String: Any]?"));
    assert!(field.contains("let bare = !isBezeled && !isBordered"));
    assert!(field.contains("colour ?? (bare ? (dark ? macBareDark : macBareLight) : nil)"));

    // 9. Modulo (`%`) in a style ternary guard + bare `<hr>` compile cleanly and emit literal-colour links.
    let mod_hr_src = r##"component App:
  state items = ["a", "b", "c"]
  view:
    column width="100%" height="100%":
      hr
      for x, idx in items key=x:
        view background-color=(idx % 2 == 1 ? "#f0f0f0" : "#ffffff"):
          text x
"##;
    let mod_hr_plan = contract::compile(mod_hr_src).expect("compile mod+hr contract");
    let emitted =
        exact_core_link::emit_native_with_colours(&mod_hr_plan, false, false, false, false, true)
            .expect("mod style guard and bare hr must admit cleanly");
    assert!(emitted.contains("-exact-separator"));

    // 10. Live modal sheet appearance inheritance, flipped container hosting, and clean quit.
    assert!(dialogs.contains("sheetWin.appearance = parentWin.appearance"));
    assert!(dialogs.contains("final class MacSheetContainerView: NSView"));
    assert!(dialogs.contains("refreshSheetSubtreeDisplay(content)"));
    assert!(app.contains("func applicationShouldTerminate("));

    // 11. Origin builds with vectors + dialogs emit matching Origin native/dialog/image links.
    let origin_rich_src = r#"component App:
  action ask:
    showModal("dlg")
  view:
    column width="100%" height="100%":
      button press=ask aria-label="Open":
        svg width=16 height=16 viewBox="0 0 24 24":
          path d="M12 5v14"
      dialog id="dlg" width="24rem" height="16rem" aria-label="Sheet":
        text "Hello"
"#;
    let origin_rich_plan = contract::compile(origin_rich_src).expect("compile rich origin");
    let rich_config = MacosAppConfig::defaults_for("rich");
    let mut sel_origin_rich = select_for_plan(&origin_rich_plan, &rich_config, true);
    sel_origin_rich.origin = true;
    sel_origin_rich.captured = None;
    sel_origin_rich.archive_plan.piece = "origin".to_owned();
    let (oh, os) = emit_links(&sel_origin_rich);
    assert!(oh.contains("exact_origin_view_native("));
    assert!(oh.contains("exact_origin_view_acknowledge_dialogs("));
    assert!(oh.contains("exact_origin_view_set_presented_dialogs("));
    assert!(oh.contains("exact_origin_view_image_sizes("));
    assert!(os.contains("exact_origin_view_native(session"));
    assert!(os.contains("exact_origin_view_acknowledge_dialogs(session"));
    assert!(os.contains("exact_origin_view_image_sizes("));
}

#[test]
fn macos_1253_incremental_apply_and_o1_key_dispatch_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |rel: &str| fs::read_to_string(manifest_dir.join(rel)).unwrap();
    let applier = read("swift/Applier.swift");
    let input = read("swift/Input.swift");
    let field = read("swift/Field.swift");
    let session = read("swift/SessionView.swift");
    let links = read("src/links.rs");

    // 1. `O(changed)` incremental apply: no `snapshot.all.filter`, no unconditional `for id in snapshot.all` placement.
    assert!(!applier.contains("snapshot.all.filter { set.contains($0) }"));
    assert!(applier.contains("for id in placementIds {"));
    assert!(applier.contains("touched: Set<UInt32>"));
    assert!(applier.contains("onlyParents: whole ? nil : dirtyParentViews"));
    assert!(applier.contains("includeMacOwners(&set, &placementSet, parent: snapshot.parent,"));
    assert!(applier.contains("placement.insert(aid)"));
    assert!(applier.contains("deferAppScrollOrder(parent, fullDesired)"));
    let order = applier
        .split("private func orderedDirectChildren")
        .nth(1)
        .unwrap();
    let direct = order.split("for id in snapshot.all").next().unwrap();
    assert!(direct.contains("macScrollDocumentNode(parent)"));
    assert!(direct.contains("revision.children.prefix(Int(revision.header.roots))"));
    assert!(applier.contains("v.subviews.isEmpty && claimed.insert(ObjectIdentifier(v)).inserted"));
    assert!(!read("swift/Dialogs.swift").contains("snapshot.all"));
    assert!(session.contains("\"last_apply_placements\": lastApplyPlacementCount"));
    assert!(session.contains("\"last_apply_reorder_parents\": lastApplyReorderParentCount"));

    // 2. Focus follows scene ancestry. Layout-only listeners participate in document order.
    let keys = read("src/links_optional.rs");
    let tier_skip = applier.find("if tier == .nothing").unwrap();
    assert!(applier.find("syncMacKeyListeners(").unwrap() < tier_skip);
    assert!(keys.contains("for row in revision.nodes where row.flags & SceneFlag.fieldKey"));
    assert!(keys.contains("host.keyListeners.update("));
    assert!(input.contains("for id in keyListeners.order {"));
    assert!(input.contains("current = UInt32(exactly: snapshot.parent(id))"));
    assert!(!input.contains("snapshot.all"));

    // 3. `ExactWindow` tracks `becomeKey` / `resignKey` onto `SessionView.isWindowKey` without blurring focus.
    assert!(input.contains("override func becomeKey()"));
    assert!(input.contains("override func resignKey()"));
    assert!(input.contains("sessionView?.isWindowKey = false"));

    // 4. Both editors take their writing settings from the field row.
    assert!(field.contains("MacWritingSettings(field.fieldHints).apply(to: view)"));
    assert!(links.contains("areaScroll.writingSettings = MacWritingSettings(hints)"));
    assert!(links.contains("substitutionsOff: row.substitutions_off"));
    assert!(links.contains("correctionOff: row.correction_off, spellingOff: row.spelling_off"));

    // 5. Multi-window `MacMainMenuController` & `MacProjectedMenuItem` ownership (`LLP 1253.001` D2).
    let menus = read("swift/Menus.swift");
    let links_opt = read("src/links_optional.rs");
    assert!(menus.contains("struct MacProjectedMenuItem: Equatable"));
    assert!(menus.contains("final class MacMainMenuController"));
    assert!(menus.contains("func setProjectedMenuItems(_ items: [MacProjectedMenuItem])"));
    assert!(input.contains("activateAppWindowMenus(sessionView)"));
    assert!(menus.contains("NSWindow.willCloseNotification"));
    assert!(links_opt.contains("func activateAppWindowMenus(_ host: SessionView)"));
    assert!(menus.contains("NSApplication.willResignActiveNotification"));

    // 6. WebView package AppKit slice, async policy decider, and isolated WKContentWorld height (`LLP 1253.002`).
    let webview = manifest_dir.join("../../modules/packages/webview/swift");
    let webview_swift = fs::read_to_string(webview.join("ExactWebView.swift")).unwrap();
    let embed = fs::read_to_string(webview.join("ExactWebViewEmbed.swift")).unwrap();
    assert!(webview_swift.contains("#elseif canImport(AppKit)"));
    assert!(embed.contains("allowsContentJavaScript: Bool = true"));
    assert!(webview_swift.contains("asyncPolicyDecider:"));
    assert!(webview_swift.contains("WKContentWorld.world(name: \"exact.webview.measure\")"));
}

#[test]
fn menus_project_only_authored_commands() {
    let menu_src = r#"component App:
  state n = 0
  action add:
    n = n + 1
  view:
    column width="100%" height="100%":
      button press=add -exact-menu="file" aria-keyshortcuts="Meta+N" aria-label="New Item":
        text "New Item"
      text `${n}`
"#;
    let menu_plan = contract::compile(menu_src).expect("compile menu command app");
    let sel_menu = select_for_plan(&menu_plan, &MacosAppConfig::defaults_for("menu"), true);
    assert!(
        sel_menu.menus,
        "-exact-menu / aria-keyshortcuts must enable selected.menus"
    );
    assert!(
        sel_menu.native_hints,
        "selected.menus must enable native_hints"
    );
    let (_, menu_links) = emit_links(&sel_menu);
    assert!(menu_links.contains("ExactSceneMenuCommand"));
    assert!(menu_links.contains("func syncAppMenuCommands("));
    assert!(menu_links.contains("menuHost.publishCommands()"));
    assert!(!menu_links.contains("func syncAppShortcuts("));
    assert!(!menu_links.contains("snapshot.all"));

    let hello_plan = contract::compile("component App:\n  view:\n    text \"Hello\"\n").unwrap();
    let sel_hello = select_for_plan(&hello_plan, &MacosAppConfig::defaults_for("hello"), true);
    assert!(!sel_hello.menus);
    let (_, hello_links) = emit_links(&sel_hello);
    assert!(hello_links.contains("@inline(__always) func syncAppMenuCommands("));
    assert!(!hello_links.contains("ExactSceneMenuCommand"));
    assert!(hello_links.contains("@inline(__always) func syncMacKeyListeners("));
    assert!(!hello_links.contains("MacProjectionIndex"));
}

#[test]
fn macos_wave5_dogfood_regressions_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |rel: &str| fs::read_to_string(manifest_dir.join(rel)).unwrap();
    let app = read("swift/App.swift");
    let applier = read("swift/Applier.swift");
    let control = read("swift/ControlServer.swift");
    let dialogs = read("swift/Dialogs.swift");
    let input = read("swift/Input.swift");
    let origin = read("swift/OriginStartup.swift");
    let scroll = read("swift/Scroll.swift");
    let session = read("swift/SessionView.swift");
    let snapshot = include_str!("../../../apple/scene/SceneReads.swift");
    let video = read("swift/VideoView.swift");

    // 1. CSS `min()`/`max()`/`clamp()` alias `MathOp as Op, ViewportAxis as Axis` (no E0659).
    let minmax_src = r#"component App:
  view:
    column width="min(90%, 600px)" max-width="clamp(200px, 80%, 720px)" height="max(100px, 50%)":
      text "ok"
"#;
    let minmax_plan = contract::compile(minmax_src).expect("compile min/max/clamp contract");
    let emitted_math =
        exact_core_link::emit_native_with_colours(&minmax_plan, false, false, false, false, true)
            .expect("emit min/max/clamp plan");
    assert!(emitted_math.contains("MathOp as Op, ViewportAxis as Axis"));
    assert!(emitted_math.contains("Op::Min"));
    assert!(emitted_math.contains("Op::Max"));

    // 2. MacControlServer clears inherited O_NONBLOCK on accept, slices NDJSON lines, supports
    //    `scroll`/`url`, and cleans up its AF_UNIX socket on termination; Origin sessions mount it.
    assert!(control.contains("F_SETFL, cflags & ~O_NONBLOCK"));
    assert!(control.contains("requestBytes.firstIndex(of: 0x0A)"));
    assert!(control.contains("case \"scroll\":"));
    assert!(control.contains("case \"url\":"));
    assert!(app.contains("func applicationWillTerminate(_ notification: Notification)"));
    assert!(session.contains("func teardownForTermination()"));
    assert!(session.contains("stopMacControlServer(self)"));
    assert!(session.contains("startMacControlServerIfRequested(self)"));

    // 3. Origin reports startup refusals and leaves directory creation to `exact_origin_begin`.
    assert!(origin.contains("hostView.presentRefusal("));
    assert!(!origin.contains("createDirectory(atPath: dir, withIntermediateDirectories: true)"));

    // 4. Horizontal scroll-snap (`SnapPort`/`SnapArea`), scroll extent clamp/resync, and
    //    stale hover-leave cleanup before scrolling or RowRecycle view reuse.
    assert!(scroll.contains("func finishScrollSettle(scripted: Bool = true)"));
    assert!(scroll.contains("let snapped = snapMacScrollTarget(host, nodeId, self, cur)"));
    assert!(
        scroll.contains("let clamped = contentView.constrainBoundsRect(contentView.bounds).origin")
    );
    assert!(scroll.contains(
        "let originClamped = abs(clamped.x - cur.x) > 0.5 || abs(clamped.y - cur.y) > 0.5"
    ));
    assert!(scroll.contains("hovView.isDescendant(of: scroll)"));
    assert!(applier.contains("appRowRecycleContainsOld(recyclePlan, hov)"));

    // 5. Preserve toolbar hit testing and the content size across toolbar changes.
    assert!(snapshot.contains("func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool"));
    assert!(input.contains("snapshot.acceptsTarget(id, generation: node.generation)"));
    let mut sel_all = select_for_plan(&minmax_plan, &MacosAppConfig::defaults_for("links"), false);
    sel_all.nav_chrome = true;
    sel_all.native_hints = true;
    sel_all.snap = true;
    sel_all.scroll = true;
    sel_all.video = true;
    let links_all = emit_links(&sel_all).1;
    assert!(links_all.contains("win.setContentSize(prevSize)"));
    assert!(links_all.contains("func snapMacScrollTarget("));
    assert!(!links_all.contains(".all."), "snap scanned unrelated nodes");
    assert!(links_all.contains("(view as? SceneVideoView)?.prepareForSnapshot()"));

    // 6. Tier-1 multi-run fallback text, block-link default LinkText ink, video box paint +
    //    AVAssetImageGenerator snapshot stills, and clipped rounded background modal sheets.
    assert!(applier.contains("let rawText = snapshot.text(id)"));
    assert!(applier.contains("snapshot.textInk(id, link: linkText != nil)"));
    assert!(applier.contains("role(UInt32(at)) == .link { return (0x0066_CCFF, 0x409C_FFFF)"));
    assert!(video.contains("private func applyBoxChrome()"));
    assert!(video.contains("AVAssetImageGenerator(asset: asset)"));
    assert!(dialogs.contains("let shadowHost = NSView(frame: cardFrame)"));
    assert!(dialogs.contains("content.layer?.masksToBounds = true"));
}

#[test]
fn macos_wave6_dogfood_regressions_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |rel: &str| fs::read_to_string(manifest_dir.join(rel)).unwrap();
    let control = read("swift/ControlServer.swift");
    let dialogs = read("swift/Dialogs.swift");
    let field = read("swift/Field.swift");
    let images = read("swift/Images.swift");
    let input = read("swift/Input.swift");
    let router = read("swift/Router.swift");
    let session = read("swift/SessionView.swift");
    let world = read("swift/WorldView.swift");

    // 1. Static `type="password"` selects `native_hints` even without placeholders (`Wave 6a B8`).
    let pw_src = r#"component App:
  state secret = "hunter2"
  action setSecret(v: string):
    secret = v
  view:
    column padding=12:
      input type="password" value=secret input=setSecret aria-label="Password"
"#;
    let pw_plan = contract::compile(pw_src).expect("compile password-only contract");
    let pw_sel = select_for_plan(&pw_plan, &MacosAppConfig::defaults_for("pw"), false);
    assert!(
        pw_sel.native_hints,
        "password input must enable native_hints so FieldHints.secure is linked"
    );

    // 2. Open dynamic paint (`translate`, `scale`, `opacity`, `background-color`) emits
    //    `dynamic_bound_with` in `exact_core_link` (`Wave 6f P0-2`).
    let open_paint_src = r#"component App:
  state dx = 0
  state h = 64
  view:
    column padding=12:
      column height=`${h}px` translate=`${dx}px 0px` background-color="light-dark(#2563EB, #1D4ED8)":
        text "moved"
"#;
    let open_plan = contract::compile(open_paint_src).expect("compile open translate contract");
    let emitted =
        exact_core_link::emit_native_with_colours(&open_plan, false, false, false, false, true)
            .expect("open translate/height must admit cleanly");
    assert!(
        emitted.contains("dynamic_bound_with"),
        "open translate binding must emit dynamic_bound_with paint unit"
    );

    // 3. `app.version`, `app.buildNumber`, and `protocol_handlers` reach `Info.plist` (`Wave 6g Bug #3`).
    let cfg = MacosAppConfig::parse_json(
        r#"{
          "app": { "name": "Chrono", "id": "com.exact.chrono", "version": "2.4.0", "buildNumber": "99" },
          "protocol_handlers": [{ "protocol": "chrono", "url": "/open?u=%s" }]
        }"#,
        "chrono",
    )
    .expect("parse app.json with version and protocol_handlers");
    assert_eq!(cfg.version, "2.4.0");
    assert_eq!(cfg.build_number, "99");
    assert_eq!(cfg.url_schemes, vec!["chrono".to_owned()]);
    let plist = render_info_plist(&cfg).expect("render plist");
    assert!(plist.contains("<string>2.4.0</string>"));
    assert!(plist.contains("<string>99</string>"));
    assert!(plist.contains("<key>CFBundleURLTypes</key>"));
    assert!(plist.contains("<string>chrono</string>"));

    // 4. `Images.swift`: post-decode EXIC persistence, `object-fit: none` full-res decode,
    //    broken-URL clear on failure, raster tinting, and SF Symbol layout crispness (`Wave 6b`).
    assert!(images.contains("var pendingMeta: DiskMeta?"));
    assert!(images.contains("try ImagePixels.decode("));
    assert!(include_str!("../../../apple/image-pipeline/ImagePixels.swift").contains("fit == 4"));
    assert!(images.contains("if self.currentImage == nil { self.onNatural?(nil) }"));
    assert!(images.contains("private func tintedRasterImage("));
    assert!(images.contains("bounds.size != lastSymbolBounds"));

    // 5. Fields, Escape modal close, `display: none` guards, and ControlServer ergonomics.
    let mut sel_all = select_for_plan(&pw_plan, &MacosAppConfig::defaults_for("all"), false);
    sel_all.field = true;
    sel_all.native_hints = true;
    sel_all.dialogs = true;
    sel_all.worlds = true;
    sel_all.nav_chrome = true;
    let links_all = emit_links(&sel_all).1;
    assert!(!links_all.contains("else if hasPolicy ||"));
    assert!(links_all.contains("func macFieldNodeId(_ view: NSView) -> UInt32?"));
    assert!(links_all.contains("if disabled && view.alphaValue == 1 { view.alphaValue = 0.45 }"));
    assert!(field.contains("superview != nil ? macViewIsDark(self) : (host?.isDarkAppearance"));
    assert!(input.contains("if modalOpen && (event.keyCode == 53"));
    assert!(input.contains("requestCloseTopmostAppDialog(self)"));
    assert!(input.contains("var current = activeFocusedMacNodeId()"));
    assert!(session.contains("if let fid = macFieldNodeId(v)"));
    assert!(input.contains("node.width > 0 || node.height > 0 || isAppToolbarChromeNode("));
    assert!(dialogs.contains("func requestCloseTopmost()"));
    assert!(control.contains("exceeds sun_path limit"));
    assert!(control.contains("case \"key\":"));
    assert!(control.contains("case \"submit\":"));

    // 6. Router split columns, live-clock-before-open ordering, and Direct Metal World fixes.
    assert!(router.contains("SlotKey(outlet: e.outlet, column: e.column)"));
    let install_idx = session.find("installAppClock(self, raw)").unwrap();
    let open_idx = session.find("openAppSession(self, raw, startURL)").unwrap();
    assert!(
        install_idx < open_idx,
        "installAppClock must run before openAppSession so boot timers anchor to live time"
    );
    let drain_idx = session.find("drainMacWorldCommands(self)").unwrap();
    let take_idx = session
        .find("guard let raw = exact_session_take(session)")
        .unwrap();
    assert!(
        drain_idx < take_idx,
        "drainMacWorldCommands must run before exact_session_take early return"
    );
    assert!(session.contains("closeMacWorldViews(self)"));
    assert!(world.contains("func closeHandle()"));
    assert!(world.contains(".appendingPathComponent(String(bundleId), isDirectory: true)"));
    assert!(world.contains("private static func w3cCodeForKeyEvent(_ event: NSEvent) -> String"));
    assert!(links_all.contains("func closeMacWorldViews(_ host: SessionView)"));
    assert!(links_all.contains(
        "func forwardMacWorldKey(_ host: SessionView, event: NSEvent, down: Bool) -> Bool"
    ));
}

#[test]
fn llp_1258_002_dev_host_hardening_and_release_dsym_contracts_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let build_rs = fs::read_to_string(manifest_dir.join("src/build.rs")).unwrap();
    let package_rs = fs::read_to_string(manifest_dir.join("src/package.rs")).unwrap();

    // Preserve symbols until dsymutil has extracted the release archive.
    let hello = contract::compile("component App:\n  view:\n    text \"Hello\"\n").unwrap();
    let cfg = MacosAppConfig::defaults_for("hello");
    let (sel_rel, args_rel) = preview_recipe_args(&hello, &cfg, true).unwrap();
    let (sel_dev, args_dev) = preview_recipe_args(&hello, &cfg, false).unwrap();
    assert!(sel_rel.archive_plan.debug_info);
    assert!(!sel_dev.archive_plan.debug_info);
    assert!(args_rel
        .iter()
        .any(|a| a == "profile.release.debug=\"line-tables-only\""));
    assert!(!args_dev.iter().any(|a| a.contains("profile.release.debug")));

    let dsym_idx = build_rs.find("\"/usr/bin/dsymutil\"").unwrap();
    let strip_idx = build_rs.find("Command::new(\"/usr/bin/strip\")").unwrap();
    assert!(dsym_idx < strip_idx, "dsymutil must precede strip");
    assert!(build_rs[..strip_idx]
        .trim_end()
        .ends_with("package::checked("));
    let strip = build_rs[strip_idx..].split_once(';').unwrap().0;
    assert!(strip.contains("args([\"-S\", \"-x\"]") && strip.ends_with(")?"));
    assert!(build_rs.contains("dev_host_cache_key("));
    assert!(build_rs.contains("fs::copy(&template_exec"));
    assert!(build_rs.contains("codesign failed on dev host"));
    assert!(package_rs.contains("pub fn package_dmg("));
    assert!(package_rs.contains("\"--timestamp\""));

    // Cache key changes deterministically when minimumOS or Swift source content changes.
    let tmp = std::env::temp_dir().join(format!("exact-dev-key-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(tmp.join("App.swift"), "// v1\n").unwrap();
    let k1 = exact_macos::build::dev_host_cache_key("14.0", &tmp).unwrap();
    let k2 = exact_macos::build::dev_host_cache_key("15.0", &tmp).unwrap();
    assert_ne!(k1, k2, "minimumOS change must invalidate .host-key");
    fs::write(tmp.join("App.swift"), "// v2\n").unwrap();
    let k3 = exact_macos::build::dev_host_cache_key("14.0", &tmp).unwrap();
    assert_ne!(k1, k3, "Swift source change must invalidate .host-key");

    // `app_has_worlds` detects declared Metal worlds in app.json and ignores absent worlds.
    assert!(!exact_macos::build::app_has_worlds(&tmp).unwrap());
    fs::write(tmp.join("app.json"), r#"{"worlds":{"stage":"demo"}}"#).unwrap();
    assert!(exact_macos::build::app_has_worlds(&tmp).unwrap());

    // A broken module must fail before the dev host is built or launched.
    fs::remove_file(tmp.join("app.json")).unwrap();
    fs::write(
        tmp.join("app.contract"),
        "component App:\n  view:\n    text \"Hi\"\n",
    )
    .unwrap();
    fs::write(tmp.join("app.ts"), "export const x = ;\n").unwrap();
    let err = exact_macos::build::build_or_stamp_dev_host(&tmp, &tmp.join("cache")).unwrap_err();
    assert!(err.contains("app.ts") || err.contains("macOS"), "{err}");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn llp_1258_000_macos_world_lifecycle_and_snapshot_links_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let world_swift = fs::read_to_string(manifest_dir.join("swift/WorldView.swift")).unwrap();
    let session_swift = fs::read_to_string(manifest_dir.join("swift/SessionView.swift")).unwrap();

    // D1: No resign-active suspension; occlusion + focus + display-wake observers present.
    assert!(
        !world_swift.contains("willResignActiveNotification"),
        "MacWorldView must not suspend rendering on NSApplication.willResignActiveNotification"
    );
    assert!(world_swift.contains("didChangeOcclusionStateNotification"));
    assert!(world_swift.contains("didResignKeyNotification"));
    assert!(world_swift.contains("didBecomeKeyNotification"));
    assert!(world_swift.contains("exact_world_set_focus"));
    assert!(world_swift.contains("didChangeScreenNotification"));
    assert!(world_swift.contains("screensDidWakeNotification"));
    assert!(world_swift.contains("window.occlusionState.contains(.visible)"));

    let app = contract::compile("component App:\n  view:\n    column:\n      canvas surface=one()\n      canvas surface=two() aria-label=\"one\"\n").unwrap();
    let cfg = MacosAppConfig::defaults_for("world");
    let mut sel_dev = select_for_plan(&app, &cfg, false);
    sel_dev.worlds = true;
    let (h_dev, s_dev) = emit_links(&sel_dev);
    assert!(h_dev.contains("#include \"exact_world_snapshot.h\""));
    assert!(s_dev.contains("worldSurface(snapshot.row(id, .site))"));
    assert!(s_dev.contains(r#"case 1: return "one""#));
    assert!(s_dev.contains(r#"case 2: return "two""#));
    assert!(world_swift.contains("guard !surfaceName.isEmpty"));
    assert!(s_dev.contains("exact_world_enable_snapshot("));
    assert!(s_dev.contains("exact_world_take_snapshot("));
    assert!(s_dev.contains("func macWorldSnapshotSupported() -> Bool { true }"));

    let mut sel_rel = select_for_plan(&app, &cfg, true);
    sel_rel.worlds = true;
    let (h_rel, s_rel) = emit_links(&sel_rel);
    assert!(!h_rel.contains("exact_world_snapshot.h"));
    assert!(!s_rel.contains("exact_world_enable_snapshot("));
    assert!(!s_rel.contains("exact_world_take_snapshot("));
    assert!(s_rel.contains("func macWorldSnapshotSupported() -> Bool { false }"));

    assert!(session_swift.contains("\"world_snapshot_captured\""));
    assert!(session_swift.contains("cleanupMacWorldSnapshot"));
    // A snapshot must yield the main queue for pending image completions.
    assert!(!session_swift.contains("RunLoop.main.run("));
}

#[test]
fn llp_1258_003_frame_timer_display_link_selection_and_p9_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let wake_swift = fs::read_to_string(manifest_dir.join("swift/Wake.swift")).unwrap();
    assert!(wake_swift.contains("guard displayLink === link else { return }"));
    assert!(wake_swift.contains("host.displayLink("));
    assert!(wake_swift.contains("displayLink?.invalidate()"));
    assert!(wake_swift.contains("didChangeOcclusionStateNotification"));
    assert!(wake_swift.contains("window.occlusionState.contains(.visible)"));

    let cfg = MacosAppConfig::defaults_for("frame-test");

    // P9: an app without timers selects neither clock nor frame pacing (`+0 B`).
    let hello = contract::compile("component App:\n  view:\n    text \"hi\"\n").unwrap();
    let sel_hello = select_for_plan(&hello, &cfg, true);
    assert!(!sel_hello.clock);
    assert!(!sel_hello.frame_timers);
    let (_, swift_hello) = emit_links(&sel_hello);
    assert!(!swift_hello.contains("MacWakeHost("));

    // Ordinary interval timer selects clock without display-link frame pacing.
    let interval = contract::compile(
        "component App:\n  state n = 0\n  action tick:\n    n = n + 1\n  task t mount:\n    every(100, tick)\n  view:\n    text `${n}`\n",
    )
    .unwrap();
    let sel_interval = select_for_plan(&interval, &cfg, true);
    assert!(sel_interval.clock);
    assert!(!sel_interval.frame_timers);
    let (_, swift_interval) = emit_links(&sel_interval);
    assert!(swift_interval.contains("MacWakeHost(framePaced: false)"));

    // `every(frame)` selects clock + display-link frame pacing.
    let framed = contract::compile(
        "component App:\n  state n = 0\n  action tick:\n    n = n + 1\n  task f mount:\n    every(frame, tick)\n  view:\n    text `${n}`\n",
    )
    .unwrap();
    let sel_framed = select_for_plan(&framed, &cfg, true);
    assert!(sel_framed.clock);
    assert!(sel_framed.frame_timers);
    let (_, swift_framed) = emit_links(&sel_framed);
    assert!(swift_framed.contains("MacWakeHost(framePaced: true)"));
}

#[test]
fn seeded_appkit_viewport_uses_the_sessions_own_apple_bridge() {
    let cfg = MacosAppConfig::defaults_for("shop");
    for child in ["text \"Shop\"", "button \"Buy\" press=buy"] {
        let plan = contract::compile(&format!(
            "component App\n  state n = 0\n  action buy\n    n = n + 1\n  view\n    main viewport-fit=\"cover\" padding-top=\"env(safe-area-inset-top)\"\n      {child}\n"
        )).unwrap();
        let selected = select_for_plan(&plan, &cfg, true);
        let (_, links) = emit_links(&selected);
        let connected = |swift: &str| {
            swift.contains("exact_session_resize_with_insets(")
                && swift.contains("exact_session_viewport_cover(")
        };
        assert!(connected(&links), "missing AppKit safe area for {child}");
        assert!(!connected(&links.replace(
            "exact_session_resize_with_insets(",
            "exact_session_resize("
        )));
        if child.starts_with("button") {
            assert!(links.contains(
                "let exact_session_resize_with_insets = exact_clock_shown_resize_with_insets"
            ));
        }
    }
    let plain =
        contract::compile("component App\n  view\n    text \"viewport-fit=cover\"\n").unwrap();
    let (_, links) = emit_links(&select_for_plan(&plain, &cfg, true));
    assert!(!links.contains("safeAreaInsets"));
    assert!(!links.contains("exact_session_resize_with_insets"));
}
