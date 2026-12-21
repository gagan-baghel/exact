use super::{finding, finding_sites, run};

#[test]
fn ios_locates_a_refused_filter_and_accepts_the_suggested_blur() {
    let source = r#"component App:
  state query = " "
  view:
    column:
      text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(65px)")
"#;
    let check = |src: &str| run("exact check ios", &[("app.contract", src.as_bytes())]).0;
    let key = "style-binding.computed";
    let repair = r#"filter=(query.trim().isEmpty() ? "none" : "blur(4px)")"#;
    for refused in [
        source.to_owned(),
        source.replace(r#""blur(65px)""#, "query.trim()"),
        source
            .replace(
                "  state query",
                "  state names: string[] = []\n  state query",
            )
            .replace("query.trim().isEmpty()", "names.isEmpty()")
            .replace("blur(65px)", "blur(2px)"),
    ] {
        let out = check(&refused);
        let error = finding(&out, key).unwrap();
        let range = error.range.as_ref().unwrap();
        assert_eq!(&refused[range.start..range.end], "filter");
        assert!(error.message.contains("filter"), "{error:?}");
        assert!(
            error
                .expected
                .as_deref()
                .is_some_and(|s| s.contains(repair)),
            "{error:?}"
        );
        let fixed = format!("{}{repair}\n", &refused[..range.start]);
        assert_eq!(check(&fixed).exit_code, 0);
    }
    let mixed = check(&source.replace("column:", "column display=query:"));
    assert_eq!(
        finding_sites(&mixed, key),
        [("app.contract", 4), ("app.contract", 5)]
    );
    assert!(!finding(&mixed, key)
        .unwrap()
        .expected
        .as_deref()
        .is_some_and(|s| s.contains(repair)));
}

#[test]
fn ios_accepts_a_shared_filter_and_marks_a_bad_arm_once() {
    let source = r#"component App:
  state term = "Lake"
  view:
    column:
      Panel(query=" ")
      Panel(query=term)
component Panel(query: string):
  view:
    text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
"#;
    let check = |src: &str| run("exact check ios", &[("app.contract", src.as_bytes())]).0;
    let bad = check(&source.replace("blur(2px)", "blur(65px)"));
    assert_eq!(
        finding_sites(&bad, "style-binding.computed"),
        [("app.contract", 9)]
    );
    assert!(
        finding(&bad, "regions.style-binding.computed").is_none(),
        "{:?}",
        bad.findings
    );
    assert_eq!(check(source).exit_code, 0);
}

#[test]
fn two_finger_world_refusal_points_to_the_undeclared_entry() {
    let manifest = br#"{
      "app": {"id":"org.exact.game","name":"Game"},
      "worlds": {"garden":"exact-game-plant-life"},
      "apple": {"twoFingerWorlds":["garden","w\u006frld"]}
    }"#;
    let files: super::Files = &[
        ("app.json", manifest),
        (
            "app.contract",
            b"component App:\n  view:\n    text \"Ready\"\n",
        ),
    ];
    for cmd in [
        "exact check ios --strict",
        "exact build ios --plan",
        "exact build ios --release --plan",
    ] {
        let (out, _) = run(cmd, files);
        assert_eq!(out.exit_code, 1, "{cmd}: {:?}", out.findings);
        let error = finding(&out, "apple.twoFingerWorlds").unwrap();
        assert_eq!(error.id, "check.finding");
        let range = error.range.as_ref().unwrap();
        assert_eq!(range.file, "app.json");
        assert_eq!(&manifest[range.start..range.end], br#""w\u006frld""#);
    }
}

#[test]
fn intersect_refusal_points_to_an_admitted_list_edge() {
    let source = r#"component App:
  state count = 10
  action loadMore:
    count = min(count + 10, 50)
  view:
    list virtualized=true height=200 estimated-item-height=44:
      for i in range(min(count, 50)) key=i:
        text `Row ${i}` height=44 intersect=loadMore
"#;
    let (web, _) = run(
        "exact check web",
        &[
            (
                "app.json",
                br#"{"app":{"id":"com.example.feed","name":"Feed"}}"#,
            ),
            ("app.contract", source.as_bytes()),
        ],
    );
    assert_eq!(web.exit_code, 0, "{:?}", web.findings);
    let (ios, _) = run("exact check ios", &[("app.contract", source.as_bytes())]);
    let key = "handlers.event.intersect";
    assert_eq!(ios.exit_code, 1);
    assert_eq!(finding_sites(&ios, key), [("app.contract", 8)]);
    let error = finding(&ios, key).unwrap();
    let hint = error.expected.as_deref().expect("intersect repair");
    for term in ["`reachend=`", "`list virtualized=true`", "`scroll=`"] {
        assert!(hint.contains(term), "{error:?}");
    }
    let fixed = source
        .replace(" intersect=loadMore", "")
        .replace("list virtualized", "list reachend=loadMore virtualized");
    let offsets = r#"component App:
  state top = 0
  action moved(x: number, y: number):
    top = y
  view:
    scroll height=200 scroll=moved:
      text `Offset ${top}` height=600
"#;
    for repair in [fixed.as_str(), offsets] {
        let (ios, _) = run("exact check ios", &[("app.contract", repair.as_bytes())]);
        assert_eq!(ios.exit_code, 0, "{:?}", ios.findings);
    }
}

#[test]
fn module_refusal_names_only_unlinked_calls_and_explains_the_repair() {
    let entry = br#"use PhotoAsset, pickMedia as attach from "@exact/photos"
use scheduleLocal from "@exact/notifications"
use writeText from "@exact/clipboard"
component Recorder:
  mutation saved as shape PhotoAsset[]
  action record:
    writeText(text="Recording")
    send saved = attach()
    scheduleLocal(id="meal", title="Log a meal")
  view:
    button "Record" press=record
"#;
    let manifest = br#"{
      "app": {"id": "com.example.sample", "name": "Sample"},
      "host": {"ios": {}},
      "packages": ["@exact/photos", "@exact/notifications", "@exact/clipboard"],
      "grants": ["notifications.deliver", "clipboard.write"]
    }"#;
    let (out, _) = run(
        "exact check ios",
        &[("app.json", manifest), ("app.contract", entry)],
    );
    assert_eq!(out.exit_code, 1);
    assert_eq!(finding_sites(&out, "modules.send"), [("app.contract", 8)]);
    let d = finding(&out, "modules.send").unwrap();
    assert_eq!(out.result["errors"], 1);
    let consequences: Vec<_> = d
        .consequences
        .iter()
        .map(|c| c.actual.as_deref().unwrap())
        .collect();
    assert_eq!(consequences, ["completion.modules", "send.modules"]);
    for detail in ["no linked provider", "`pickMedia` from `@exact/photos`"] {
        assert!(d.message.contains(detail), "{d:?}");
    }
    assert!(!d.message.contains("clipboard") && !d.message.contains("scheduleLocal"));
    let repair = d.expected.as_deref().unwrap();
    assert!(repair.contains("exact module new") && repair.contains("modules/<slug>/ios/"));
    let exact_diag::Action::Command { argv } = &d.fixes[0].action else {
        panic!("expected module help in {d:?}");
    };
    assert_eq!(argv, &["exact", "help", "module"]);
}

#[test]
fn names_the_refused_touch_action_and_admits_each_literal_repair() {
    let source = r#"component App:
  view:
    row touch-action="pan-left pan-y":
      text "Entry"
"#;
    let files = [("app.contract", source.as_bytes())];
    let (out, _) = run("exact check ios", &files);
    assert_eq!(out.exit_code, 1);
    let [error] = out.findings.as_slice() else {
        panic!("{:?}", out.findings)
    };
    let range = error.range.as_ref().unwrap();
    assert_eq!(
        (range.file.as_str(), range.line, range.column),
        ("app.contract", 3, 9)
    );
    assert_eq!(&source[range.start..range.end], "touch-action");
    assert_eq!(
        error.actual.as_deref(),
        Some("host.ios.node.0.style.touch_action")
    );
    assert!(
        error.message.contains(r#"touch-action="pan-left pan-y""#),
        "{error:?}"
    );
    let repair = error.expected.as_deref().unwrap();
    for value in ["auto", "none", "pan-x", "pan-y"] {
        assert!(repair.contains(value), "{repair}");
        let fixed = source.replace("pan-left pan-y", value);
        let (out, _) = run("exact check ios", &[("app.contract", fixed.as_bytes())]);
        assert_eq!(out.exit_code, 0, "{:?}", out.findings);
    }
    let (plan, _) = run("exact build ios --plan", &files);
    let reasons = plan.result["native_reasons"].as_array().unwrap();
    let reason = reasons
        .iter()
        .find(|r| r["kind"] == "uikit_style_unsupported")
        .unwrap();
    let detail = reason["detail"].as_str().unwrap();
    assert!(detail.contains("app.contract:3:9"), "{detail}");
    assert!(
        detail.contains(&error.message) && detail.contains(repair),
        "{detail}"
    );
}

#[test]
fn refused_touch_action_keeps_the_controls_own_error() {
    let app = br#"component App:
  view:
    input type="time" step="30" touch-action="pan-left pan-y" aria-label="Time"
"#;
    let (out, _) = run("exact check ios", &[("app.contract", app)]);
    assert!(finding(&out, "host.ios.node.0.style.touch_action").is_some());
    assert!(finding(&out, "host.ios.time-precision").is_some());
}

#[test]
fn percentage_choices_name_only_inexact_literals_and_offer_admitted_values() {
    let source = r#"component App:
  state wide = false
  view:
    row(width=300):
      column(width=wide ? "50%" : "33.333%", height=8)
"#;
    let check = |text: &str| run("exact check ios", &[("app.contract", text.as_bytes())]).0;
    let out = check(source);
    assert_eq!(out.exit_code, 1);
    let key = "style-binding.computed";
    let error = finding(&out, key).unwrap();
    let range = error.range.as_ref().unwrap();
    assert_eq!(&source[range.start..range.end], "width");
    assert_eq!(range.line, 5);
    assert!(error.message.contains("33.333%"), "{error:?}");
    assert!(!error.message.contains("50%"));
    let hint = error.expected.as_deref().unwrap();
    assert!(
        hint.contains("hundredths of a percent") && hint.contains("33.33%"),
        "{hint}"
    );
    let (plan, _) = run(
        "exact build ios --plan",
        &[("app.contract", source.as_bytes())],
    );
    let reason = &plan.result["native_reasons"][0];
    assert_eq!(reason["kind"], "core_engine_unsupported");
    assert!(
        reason["detail"].as_str().unwrap().contains(hint),
        "{reason}"
    );
    for value in ["33.33%", "33.330%", "3333e-2%"] {
        let fixed = check(&source.replace("33.333%", value));
        assert_eq!(fixed.exit_code, 0, "{value}: {:?}", fixed.findings);
    }

    let mixed = source.replace("50%", "66.667%")
        + "      column(overflow-x=wide ? \"hidden\" : \"scroll\")\n";
    let out = check(&mixed);
    let [width, overflow] = out.findings.as_slice() else {
        panic!("{:?}", out.findings);
    };
    assert_eq!(width.range.as_ref().unwrap().line, 5);
    assert!(width.related.is_empty());
    for value in ["33.333%", "66.667%", "66.67%"] {
        assert!(width.message.contains(value), "{width:?}");
    }
    assert_eq!(overflow.range.as_ref().unwrap().line, 6);
    assert_eq!(overflow.actual.as_deref(), Some(key));
    assert!(!overflow.message.contains("percent"));
    assert!(overflow.expected.is_none());
}

#[test]
fn percentage_advice_keeps_the_other_refused_choice() {
    let source = r#"component App:
  state wide = false
  view:
    column(width=wide ? "21474836.48%" : "33.333%")
"#;
    let check = |text: &str| run("exact check ios", &[("app.contract", text.as_bytes())]).0;
    let out = check(source);
    let [precision, range] = out.findings.as_slice() else {
        panic!("{:?}", out.findings);
    };
    assert_eq!(precision.actual.as_deref(), Some("style-binding.computed"));
    assert!(precision.message.contains("33.33%"));
    assert!(!precision.message.contains("21474836.48%"));
    assert_eq!(range.range, precision.range);
    let rounded = check(&source.replace("33.333%", "33.33%"));
    assert_eq!(rounded.findings.as_slice(), std::slice::from_ref(range));
}

#[test]
fn percentage_advice_names_the_authored_shorthand_once() {
    let source = r#"component App:
  state wide = false
  view:
    column(padding=wide ? "50%" : "33.333%")
"#;
    let literal = source.replace(r#"wide ? "50%" : "#, "");
    for text in [source, &literal] {
        let files = &[("app.contract", text.as_bytes())];
        let (check, _) = run("exact check ios", files);
        let [error] = check.findings.as_slice() else {
            panic!("{:?}", check.findings);
        };
        assert!(error.message.contains("1 occurrence"), "{error:?}");
        assert!(error.related.is_empty());
        if text == literal {
            let keys: Vec<_> = std::iter::once(error)
                .chain(&error.consequences)
                .map(|d| d.actual.as_deref().unwrap())
                .collect();
            assert_eq!(
                keys,
                [
                    "value.style.padding_bottom",
                    "value.style.padding_left",
                    "value.style.padding_right",
                    "value.style.padding_top"
                ]
            );
        }
        let (plan, _) = run("exact build ios --plan", files);
        let detail = plan.result["native_reasons"][0]["detail"].as_str().unwrap();
        let rendered = exact_cli::render::envelope(&check);
        for message in [rendered.as_str(), detail] {
            assert!(message.contains("`padding`"), "{message}");
            assert_eq!(message.matches("33.333%").count(), 1, "{message}");
            assert_eq!(message.matches("33.33%").count(), 1, "{message}");
        }
    }
}

#[test]
fn percentage_plan_locates_the_imported_property_in_json_and_text() {
    let files: super::Files = &[
        (
            "app.contract",
            b"use Panel from \"./Panel.contract\"\ncomponent App:\n  view:\n    Panel()\n",
        ),
        (
            "Panel.contract",
            b"component Panel:\n  view:\n    column(width=\"33.333%\")\n",
        ),
    ];
    let (plan, _) = run("exact build ios --plan --json", files);
    let reason = &plan.result["native_reasons"][0];
    assert_eq!(reason["path"], "Panel.contract", "{reason}");
    let text = exact_cli::render::envelope(&plan);
    for message in [reason["detail"].as_str().unwrap(), &text] {
        for term in ["Panel.contract:3:12", "33.333%", "33.33%"] {
            assert_eq!(message.matches(term).count(), 1, "{message}");
        }
    }
}

#[test]
fn percentage_precision_advice_excludes_out_of_range_literals() {
    let source = r#"component App:
  view:
    column:
      row max-width="1.2347e1%"
      row max-width="21474836.48%"
"#;
    let (out, _) = run("exact check ios", &[("app.contract", source.as_bytes())]);
    let [precision, range] = out.findings.as_slice() else {
        panic!("{:?}", out.findings);
    };
    assert_eq!(precision.actual.as_deref(), Some("value.style.max_width"));
    assert_eq!(precision.range.as_ref().unwrap().line, 4);
    for term in ["max-width", "1.2347e1%", "12.35%"] {
        assert!(precision.message.contains(term), "{precision:?}");
    }
    assert!(precision.related.is_empty());
    assert_eq!(range.range.as_ref().unwrap().line, 5);
    assert_eq!(range.actual, precision.actual);
    assert!(range.expected.is_none());
}

#[test]
fn distinguishes_computed_touch_action_from_other_computed_styles() {
    let source = r#"component App:
  state active = false
  state custom = "visible"
  view:
    column:
      row touch-action=(active ? "auto" : "pan-left pan-y")
      row touch-action="pan-y"
"#;
    let overflow = r#"      row overflow-x=(active ? "hidden" : custom)"#;
    let mixed = format!("{source}{overflow}\n");
    let (out, _) = run("exact check ios", &[("app.contract", mixed.as_bytes())]);
    let key = "host.ios.node.1.style.touch_action";
    let refusal = finding(&out, key).unwrap();
    for choice in ["auto", "pan-left pan-y"] {
        assert!(refusal.message.contains(choice), "{refusal:?}");
    }
    assert!(refusal.expected.as_deref().unwrap().contains("literal"));
    assert_eq!(finding_sites(&out, key), [("app.contract", 6)]);
    assert_eq!(
        finding_sites(&out, "style-binding.computed"),
        [("app.contract", 8)]
    );
    assert_eq!(out.result["errors"], 2);
    let (single, _) = run("exact check ios", &[("app.contract", source.as_bytes())]);
    assert_eq!(single.result["errors"], 1);
    assert!(finding(&single, key).is_some());
}

#[test]
fn ios_warns_only_for_purposes_missing_from_the_selected_providers() {
    let source = br#"use allowed from "local/where"
use scan from "local/camera"
component App:
  mutation answer as shape bool
  action locate:
    send answer = allowed()
  action capture:
    send answer = scan()
  view:
    column:
      button "Locate" press=locate
      button "Scan" press=capture
"#;
    let manifest = br#"{
      "app": {"id": "com.example.map", "name": "Map"},
      "packages": ["local/where", "local/camera"],
      "grants": ["geolocation", "media.camera"],
      "apple": {"permissions": {
        "NSCameraUsageDescription": "Scan an item.",
        "NSMicrophoneUsageDescription": "Record a note.",
        "NSLocationWhenInUseUsageDescription": "Show nearby items."
      }}
    }"#;
    let files: super::Files = &[
        ("app.contract", source),
        ("app.json", manifest),
        (
            "modules/where/module.contract",
            b"module:\n  requires geolocation\n  async allowed() -> bool\n",
        ),
        ("modules/where/ios/Where.swift", b""),
        (
            "modules/camera/module.contract",
            b"module:\n  requires media.camera\n  present scan() -> bool\n",
        ),
        ("modules/camera/ios/Camera.swift", b""),
    ];
    let microphone = "apple.permissions.NSMicrophoneUsageDescription";
    for cmd in ["exact check ios", "exact build ios --release --plan"] {
        let (out, _) = run(cmd, files);
        assert_eq!(out.exit_code, 0, "{cmd}: {:?}", out.findings);
        let [warning] = out.findings.as_slice() else {
            panic!("{cmd} expected one omitted purpose, got {:?}", out.findings);
        };
        assert_eq!(warning.id, "check.warning");
        assert_eq!(warning.actual.as_deref(), Some(microphone));
        assert!(warning.message.contains(microphone));
        assert!(warning.message.contains("Info.plist"));
    }
    assert_eq!(run("exact check ios --strict", files).0.exit_code, 1);
    assert!(run("exact check", files).0.findings.is_empty());

    let mut unused = files.to_vec();
    unused[0].1 = b"component App:\n  view:\n    text \"Items\"\n";
    let (out, _) = run("exact check ios", &unused);
    assert_eq!(out.findings.len(), 3, "{:?}", out.findings);
    assert!(finding(&out, "apple.permissions.NSCameraUsageDescription").is_some());
    let location = "apple.permissions.NSLocationWhenInUseUsageDescription";
    assert!(finding(&out, location).is_some());
    assert!(finding(&out, microphone).is_some());
}

#[test]
fn stateless_fetch_grant_is_one_warning_for_checks_and_mobile_builds() {
    let contract = b"component App:\n  resource answer = probe() as shape string else empty()\n  view:\n    text answer\n";
    let entry = br#"export function probe() { return typeof fetch; }
export const grants = "net.fetch https://api.example.test";"#;
    let files: super::Files = &[("app.contract", contract), ("app.ts", entry)];
    for cmd in [
        "exact check",
        "exact check ios",
        "exact check android",
        "exact build ios --plan",
        "exact build android --plan",
    ] {
        let (out, _) = run(cmd, files);
        assert_eq!(out.exit_code, 0, "{cmd}: {:?}", out.findings);
        assert_eq!(out.findings.len(), 1, "{cmd}: {:?}", out.findings);
        assert_eq!(out.findings[0].id, "check.warning");
        assert_eq!(
            finding_sites(&out, "[grant-stateless-fetch]"),
            [("app.ts", 2)]
        );
    }
    let (strict, _) = run("exact build ios --plan --strict", files);
    assert_eq!(strict.exit_code, 1);
    assert_eq!(strict.findings[0].id, "check.warning");
    let plain = b"component App:\n  view:\n    text \"Ready\"\n";
    let (out, _) = run("exact check ios", &[("app.contract", plain), files[1]]);
    assert!(out.findings.is_empty(), "{:?}", out.findings);
}

#[test]
fn notifications_are_linked_on_standalone_apple_hosts_and_web() {
    let entry = br#"use scheduleLocal from "@exact/notifications"
component App:
  action remind:
    scheduleLocal(id="review", title="Read", body="Chapter 3", requestPermission=true)
  view:
    button "Notify" press=remind
"#;
    let manifest = br#"{
      "app": {"id": "dev.exact.sample", "name": "Sample"},
      "packages": ["@exact/notifications"],
      "grants": ["notifications.deliver"]
    }"#;
    for op in ["exact check ios", "exact check macos", "exact check web"] {
        let (out, _) = run(op, &[("app.json", manifest), ("app.contract", entry)]);
        assert_eq!(out.exit_code, 0, "{op}: {:?}", out.findings);
    }
}

#[test]
fn notification_permission_is_scoped_to_the_authored_case() {
    let manifest = br#"{"app":{"id":"dev.exact.read","name":"Read"},"packages":["@exact/notifications"],"grants":["notifications.deliver"]}"#;
    let entry = br#"use scheduleLocal from "@exact/notifications"
component App:
  action remind:
    scheduleLocal(id="review", title="Read", body="Chapter 3", requestPermission=true)
  view:
    button "Notify" press=remind testId="notify"
"#;
    let tests = br#"test "approved":
  prefer permission.notifications granted
  tap "notify"
  expect no failures
test "blocked":
  prefer permission.notifications denied
  tap "notify"
  expect no failures
test "absent":
  tap "notify"
  expect no failures
"#;
    let (out, _) = run(
        "exact test",
        &[
            ("app.json", manifest),
            ("app.contract", entry),
            ("app.test.contract", tests),
        ],
    );
    let rows = out.result["tests"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{:?}", out.findings);
    assert_eq!(rows[0]["failures"], serde_json::json!([]), "{rows:?}");
    assert!(
        rows[1]["failures"].to_string().contains("PermissionDenied"),
        "{rows:?}"
    );
    assert!(
        !rows[2]["failures"].as_array().unwrap().is_empty(),
        "{rows:?}"
    );
}
