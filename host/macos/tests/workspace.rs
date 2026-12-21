//! Mac desktop opt-ins, LLP 1115.002.
use exact_macos::{plist::render_info_plist, MacosAppConfig};
use serde_json::{json, Value};

fn config(workspace: Value) -> Result<MacosAppConfig, String> {
    MacosAppConfig::parse_json(
        &json!({"host":{"macos":{"workspace":workspace}}}).to_string(),
        "sample",
    )
}

fn workspace() -> Value {
    json!({
      "panes": ["source", "items", "detail"],
      "dividers": ["source-width", "items-width"],
      "documentField": "body",
      "documentTitle": "title",
      "rows": "rows"
    })
}

#[test]
fn seeded_workspace_requires_one_unique_binding_per_divider() {
    for (key, bad) in [
        ("dividers", json!(["only"])),
        ("panes", json!(["source", "source", "detail"])),
        ("rows", json!("body")),
        ("documentTitle", json!(" ")),
        ("documentField", json!(false)),
        ("unknown", json!(1)),
    ] {
        let mut input = workspace();
        input[key] = bad;
        assert!(config(input).is_err(), "accepted malformed {key}");
    }
}

#[test]
fn window_flags_are_independent_and_opt_in() {
    use exact_macos::build::{emit_links, select_for_plan};

    let plan = contract::compile("component App:\n  view:\n    text \"Window\"\n").unwrap();
    let parse = |window: &Value| {
        let input = json!({"host":{"macos":{"window":window}}});
        MacosAppConfig::parse_json(&input.to_string(), "sample")
    };
    for window in [
        json!({}),
        json!({"keepRunning":false, "compactToolbar":false}),
        json!({"keepRunning":true}),
        json!({"compactToolbar":true}),
        json!({"keepRunning":true, "compactToolbar":true}),
    ] {
        let config = parse(&window).unwrap();
        let keep = window["keepRunning"] == true;
        assert_eq!(config.window.keep_running, keep);
        let xml = render_info_plist(&config).unwrap();
        for key in ["keepRunning", "compactToolbar"] {
            let tag = format!("<key>{key}</key>");
            assert_eq!(xml.contains(&tag), window[key] == true);
        }
        let (_, links) = emit_links(&select_for_plan(&plan, &config, true));
        assert_eq!(links.contains("applicationShouldHandleReopen"), keep);
        assert!(!links.contains("unifiedCompact"));
    }
    for key in ["keepRunning", "compactToolbar"] {
        for bad in [json!(null), json!(1), json!("true")] {
            assert!(parse(&json!({(key):bad}))
                .unwrap_err()
                .contains(&format!("window.{key}")));
        }
    }
}

#[test]
fn accessory_launch_is_explicit_and_excludes_document_windows() {
    let parse = |macos, mode| {
        MacosAppConfig::parse_json(
            &json!({"host":{"macos":macos},"launch_handler":{"client_mode":mode}}).to_string(),
            "sample",
        )
    };
    for (policy, expected) in [
        (json!({}), false),
        (json!({"activationPolicy":"regular"}), false),
        (json!({"activationPolicy":"accessory"}), true),
    ] {
        let config = parse(policy, json!(["navigate-existing", "navigate-new"])).unwrap();
        assert_eq!(
            render_info_plist(&config)
                .unwrap()
                .contains("<key>LSUIElement</key>\n  <true/>"),
            expected
        );
    }
    for bad in [json!(null), json!(true), json!("hidden")] {
        assert!(parse(json!({"activationPolicy":bad}), json!("auto"))
            .unwrap_err()
            .contains("activationPolicy"));
    }
    for new in [json!("navigate-new"), json!(["unknown", "navigate-new"])] {
        assert!(parse(json!({"activationPolicy":"accessory"}), new.clone())
            .unwrap_err()
            .contains("manifest-accessory-documents"));
        assert!(parse(json!({}), new).is_ok());
    }
}

#[test]
fn only_workspace_apps_declare_the_document_class() {
    let standard = render_info_plist(&MacosAppConfig::defaults_for("hello")).unwrap();
    assert!(!standard.contains("CFBundleDocumentTypes"));
    assert!(!standard.contains("ExactWorkspace"));
    let mut input = workspace();
    input["documentTitle"] = json!("file&title");
    let desktop = render_info_plist(&config(input).unwrap()).unwrap();
    assert!(desktop.contains("ExactTextDocument"));
    assert!(desktop.contains("file&amp;title"));
}

#[cfg(target_os = "macos")]
fn run_swift(dir: &std::path::Path, sources: &[&str]) {
    use std::process::Command;
    let bin = dir.join("check");
    let status = Command::new("xcrun")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["swiftc", "-o"])
        .arg(&bin)
        .args(sources)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(Command::new(bin).status().unwrap().success());
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "executes the native Swift rules without a window server"]
fn seeded_workspace_native_rules() {
    let dir = tempfile::tempdir().unwrap();
    let rules = "swift/WorkspaceRules.swift";
    run_swift(dir.path(), &[rules, "tests/WorkspaceRulesTests.swift"]);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "executes native AppKit layer, placement, key-listener and scroll-extent parity"]
fn appkit_hot_path_layer_placement_keys_and_scroll_extent_parity() {
    use exact_macos::build::{emit_links, select_for_plan};
    // Exercise the generated fallbacks for a plain scroll without placement rows or pins.
    let plan =
        contract::compile("component App:\n  view:\n    scroll height=180:\n      text \"Row\"\n")
            .unwrap();
    let selected = select_for_plan(&plan, &MacosAppConfig::defaults_for("plain"), true);
    assert!(selected.scroll && !selected.native_hints && !selected.pinned_headers);
    let (_, plain) = emit_links(&selected);
    let start = plain.find("struct MacHeaderFace").unwrap();
    let end = plain.find("func applyMacSectionHeaders(").unwrap();
    let headers = &plain[start..end + plain[end..].find('\n').unwrap()];
    let scroll_links = plain
        .lines()
        .filter(|line| {
            line.contains("func appList")
                || line.contains("func setAppScrollActive(")
                || line.contains("typealias ListPlacementRow")
                || line.contains("typealias MacGeometryClip")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let host = include_str!("../swift/SessionView.swift");
    let focus = &host[host.find("  func acceptsMacEditor(").unwrap()
        ..host.find("  func deliverMacNodeFocus(").unwrap()];
    let text = include_str!("../swift/Text.swift");
    let zoom = include_str!("../swift/PageZoom.swift");
    let appearance = &text[text.find("func macViewAppearance(").unwrap()..];
    let links = include_str!("../src/links_optional.rs");
    let alias = "typealias MacKeyListeners = MacProjectionIndex<UInt32>";
    let keys = &links[links.find(alias).unwrap()..];
    let (key_sync, _) = keys.split_once("\n\"#").unwrap();
    use exact_scene::shadow::{encode_base64_wire, ShadowLayer};
    let outer = ShadowLayer {
        inset: false,
        offset_x: 1.,
        offset_y: 2.,
        blur: 8.,
        spread: 1.5,
        light_rgba: 0x28,
        dark_rgba: 0x55,
    };
    let wire = encode_base64_wire(&[outer]).unwrap();
    let inset = ShadowLayer {
        inset: true,
        ..outer
    };
    let layered = encode_base64_wire(&[
        inset,
        outer,
        ShadowLayer {
            offset_x: -3.,
            ..inset
        },
    ])
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("main.swift");
    std::fs::write(
        &source,
        [
            &zoom[zoom.find("@MainActor func macRasterScale(").unwrap()..],
            include_str!("../swift/IdentifiedView.swift"),
            include_str!("../swift/Borders.swift"),
            include_str!("../swift/Controls.swift"),
            include_str!("../swift/TabStrip.swift"),
            include_str!("../swift/WorkspaceRules.swift"),
            &scroll_links,
            include_str!("../swift/Scroll.swift"),
            include_str!("../swift/ScrollReports.swift"),
            include_str!("../../../apple/list-placement/AppliedPlacement.swift"),
            include_str!("../swift/StripReader.swift"),
            include_str!("../swift/DeferredDisplays.swift"),
            include_str!("../swift/NoInspectorReader.swift"),
            headers,
            include_str!("../swift/GroupedLines.swift"),
            include_str!("../swift/DocumentMotion.swift"),
            include_str!("../swift/Applier.swift"),
            appearance,
            key_sync,
            "extension SessionView {",
            focus,
            "}",
            include_str!("../swift/Router.swift"),
            include_str!("../swift/Transform.swift"),
            include_str!("../swift/BitmapCache.swift"),
            include_str!("../swift/BoxShadow.swift"),
            exact_scene::SHADOW_SWIFT,
            &format!("let shadowWire = {wire:?}, layeredWire = {layered:?}"),
            &format!(
                "let macDisplayNoneMask: UInt32 = {}\n\
                 let macSelectedMask: UInt32 = {}\n\
                 let macCheckedMask: UInt32 = {}",
                exact_scene::state::DISPLAYNONE,
                exact_scene::state::SELECTED,
                exact_scene::state::CHECKED
            ),
            include_str!("HiddenViews.swift"),
            include_str!("HotPathReuse.swift"),
            include_str!("HotPathParity.swift"),
        ]
        .join("\n"),
    )
    .unwrap();
    run_swift(dir.path(), &[source.to_str().unwrap()]);
}

#[test]
fn seeded_workspace_requires_mounted_control_kinds() {
    let plan = contract::compile(r#"
component App:
  state primary = 216
  state secondary = 280
  state body = ""
  state title = ""
  view:
    row:
      box(testId="source"):
        input(type="range", min=128, max=420, bind=primary, aria-label="primary", testId="source-width")
        input(type="range", min=160, max=520, bind=secondary, aria-label="secondary", testId="items-width")
      box(testId="items"):
        scroll(testId="rows", height=180):
          text "Empty"
      box(testId="detail"):
        input(testId="title", bind=title, aria-label="title")
        textarea(testId="body", bind=body, aria-label="body")
"#).unwrap();
    config(workspace())
        .unwrap()
        .validate_workspace(&plan)
        .unwrap();
    for (a, b) in [
        ("/dividers/0", "/panes/0"),
        ("/rows", "/documentField"),
        ("/documentTitle", "/panes/2"),
    ] {
        let mut wrong = workspace();
        let first = wrong.pointer(a).unwrap().clone();
        let second = wrong.pointer(b).unwrap().clone();
        *wrong.pointer_mut(a).unwrap() = second;
        *wrong.pointer_mut(b).unwrap() = first;
        assert!(
            config(wrong).unwrap().validate_workspace(&plan).is_err(),
            "accepted swapped {a} and {b}"
        );
    }
    let mut missing = workspace();
    missing["rows"] = json!("absent");
    assert!(config(missing).unwrap().validate_workspace(&plan).is_err());
}

#[test]
fn seeded_workspace_table_requires_a_rectangular_keyed_page() {
    use exact_macos::build::{emit_links, preview_recipe_args};
    let source = include_str!("words/app.contract");
    let plan = contract::compile(source).unwrap();
    let mut config = MacosAppConfig::parse_json(include_str!("words/app.json"), "Words").unwrap();
    for (old, new) in [
        (" id=\"word-heading\"", ""),
        ("id=\"meaning-heading\"", "id=\"reads\""),
        ("thead:", "thead:\n              tr:\n                th id=\"extra\":\n                  text \"Second\""),
        ("                  td:\n                    text w.last\n", ""),
        ("text \"Meaning\"", "button press=sort(\"reads\"):\n                    text \"A\"\n                  button press=sort(\"last\"):\n                    text \"B\""),
        ("text w.meaning", "button press=select(w.id, w.meaning):\n                      text w.meaning"),
        ("button press=select(w.id, w.meaning)", "column"),
    ] {
        let bad = source.replacen(old, new, 1);
        assert_ne!(bad, source);
        let mutated = contract::compile(&bad).unwrap();
        let error = config.validate_workspace(&mutated).unwrap_err();
        assert!(error.contains("workspace.rows"), "{error}");
    }
    for root in [Some("vocabulary"), Some("words"), None] {
        if let Some(id) = root {
            config.workspace.as_mut().unwrap().rows = id.into();
        } else {
            config.workspace = None;
        }
        config.validate_workspace(&plan).unwrap();
        for release in [true, false] {
            let (selected, args) = preview_recipe_args(&plan, &config, release).unwrap();
            let (_, swift) = emit_links(&selected);
            let explicit = root == Some("vocabulary");
            assert_eq!(selected.workspace, root.is_some());
            assert_eq!(args.iter().any(|s| s.contains("exact_mac_table")), explicit);
            assert_eq!(swift.contains("macAscending"), explicit);
            assert_eq!(
                swift.contains(r#"["word-heading","meaning-heading","reads","last"]"#),
                explicit
            );
        }
    }
}
