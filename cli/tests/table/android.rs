use super::{finding, finding_sites, run};

#[test]
fn android_check_admits_dialog_detents_and_refuses_non_dialog_targets() {
    let valid = br#"component App:
  state compact = false
  view:
    column:
      dialog id="sheet" closedby="any" navigationDetent=(compact ? "240" : "medium large") navigationGrabber=(compact ? "visible" : "auto"):
        text "Sheet"
"#;
    let (ok, _) = run(
        "exact check android app.contract",
        &[("app.contract", valid)],
    );
    assert_eq!(ok.exit_code, 0, "{:?}", ok.findings);
    assert!(ok.findings.is_empty(), "{:?}", ok.findings);

    let non_dialog = br#"component App:
  view:
    column navigationDetent="medium large" navigationGrabber="hidden":
      text "Not a dialog"
"#;
    let (bad, _) = run(
        "exact check android app.contract",
        &[("app.contract", non_dialog)],
    );
    assert_ne!(bad.exit_code, 0, "{:?}", bad.findings);
    for key in ["prop.navigationDetent", "prop.navigationGrabber"] {
        assert!(
            finding(&bad, key).is_some(),
            "missing {key}: {:?}",
            bad.findings
        );
    }
}

const ROUTED: &str = r#"routes nav:
  home "/" render=build:
    sheet "/sheet" modal render=build
  notfound render=build
component App:
  view:
    main navigationKey=`${top(nav).id}`:
      for e in stack(nav) key=e.id:
        column navigationKey=`${e.id}`:
          text e.name
"#;

fn run_app(command: &str, source: &str) -> exact_op::Envelope {
    run(
        command,
        &[
            ("app.contract", source.as_bytes()),
            (
                "app.json",
                br#"{"app":{"id":"org.exact.test","name":"Test"}}"#,
            ),
        ],
    )
    .0
}

fn binding_sites<'a>(issue: &exact_diag::Diagnostic, source: &'a str) -> Vec<(usize, &'a str)> {
    issue
        .range
        .iter()
        .chain(issue.related.iter().map(|r| &r.range))
        .map(|r| (r.line, &source[r.start..r.end]))
        .collect()
}

#[test]
fn android_locates_unbounded_keyframe_values_before_building() {
    let source = r#"keyframes wiggle:
  from rotate="0deg"
  to rotate="10deg"
component App:
  state delay = 1200
  state open = false
  action show:
    open = true
  view:
    main opacity=(1 - delay / 10000):
      button "Show" press=show
      if open:
        view animation=`wiggle 5s ease-in-out ${delay}ms infinite`
        view animation=(delay == 0 ? "none" : `wiggle 5s ${delay}ms`)
        view -exact-exit-animation=`wiggle 5s ${delay}ms`
        view animation=(delay == 0 ? "none" : "wiggle 5s")
"#;
    let fixed = source.replace("${delay}", "1200").replace('`', "\"");
    for command in [
        "exact check android",
        "exact build android --profile app-drop --plan",
    ] {
        let out = run_app(command, source);
        assert_eq!(out.exit_code, 1, "{command}: {:?}", out.findings);
        let issue = finding(&out, "host.android.animation").unwrap();
        assert_eq!(
            binding_sites(issue, source),
            [
                (13, "animation"),
                (14, "animation"),
                (15, "-exact-exit-animation")
            ]
        );
        assert!(issue.expected.as_deref().unwrap().contains("literal"));
        let ok = run_app(command, &fixed);
        assert_eq!(ok.exit_code, 0, "{command}: {:?}", ok.findings);
    }
}

#[test]
fn android_locates_range_inputs_and_accepts_buttons_for_the_same_action() {
    let source = r#"component App:
  state level = 3
  action update(value: number):
    level = value
  view:
    column:
      text `Level ${level}`
      button "Set seven" press=update(7)
      input type="range" min=0 max=10 step=1 value=level input=update aria-label="Level"
      input type="range" bind=level aria-label="Other level"
"#;
    let (buttons, _) = source.split_once("      input").unwrap();
    for command in [
        "exact check android --strict",
        "exact build android --profile app-drop --plan",
    ] {
        let out = run_app(command, source);
        assert_eq!(out.exit_code, 1, "{command}: {:?}", out.findings);
        assert_eq!(
            finding_sites(&out, "input.range"),
            [("app.contract", 9), ("app.contract", 10)]
        );
        let issue = finding(&out, "input.range").unwrap();
        assert!(issue.expected.as_deref().unwrap().contains("button"));
        let fixed = run_app(command, buttons);
        assert_eq!(fixed.exit_code, 0, "{command}: {:?}", fixed.findings);
    }
    for command in ["exact check ios", "exact check web"] {
        let other = run_app(command, source);
        assert_eq!(other.exit_code, 0, "{command}: {:?}", other.findings);
    }
}

#[test]
fn android_locates_both_refresh_attributes_and_accepts_the_button_alone() {
    let source = r#"keyframes breathe:
  0%, 100% opacity=1
  50% opacity=0.4

component App:
  state count = 0
  action reload:
    count = count + 1
  view:
    column:
      button "Refresh" press=reload -exact-press-opacity=0.5
      scroll height=120 refresh=reload refreshing=false:
        text `Refreshed ${count}` animation="breathe 1s infinite"
      list height=120 refreshing=false:
        text "Items"
"#;
    let fixed = source
        .replace(" refresh=reload", "")
        .replace(" refreshing=false", "");
    for command in [
        "exact check android --strict",
        "exact build android --profile app-drop --plan",
    ] {
        let out = run_app(command, source);
        assert_eq!(out.exit_code, 1, "{command}: {:?}", out.findings);
        let issue = finding(&out, "host.android.pull-to-refresh").unwrap();
        assert_eq!(
            binding_sites(issue, source),
            [(12, "refresh"), (12, "refreshing"), (14, "refreshing")]
        );
        assert!(issue.expected.as_deref().unwrap().contains("button"));
        let ok = run_app(command, &fixed);
        assert_eq!(ok.exit_code, 0, "{command}: {:?}", ok.findings);
    }
    let ios = run_app("exact check ios --strict", source);
    assert_eq!(ios.exit_code, 0, "{:?}", ios.findings);
}

#[test]
fn route_detent_refusal_gives_a_working_android_repair() {
    let attr = r#"navigationDetent="medium large" "#;
    let source = ROUTED.replace("column ", &format!("column {attr}"));
    let key = "prop.navigationDetent";
    let bad = run_app("exact check android", &source);
    assert_eq!(bad.exit_code, 1);
    assert_eq!(finding_sites(&bad, key), [("app.contract", 9)]);
    let issue = finding(&bad, key).unwrap();
    let hint = issue.expected.as_deref().unwrap();
    assert!(
        hint.contains("Remove `navigationDetent`") && hint.contains("dialog"),
        "{hint}"
    );
    assert!(!issue.message.contains("`detents`"), "{}", issue.message);

    let fixed = source.replace(attr, "");
    for command in [
        "exact check android",
        "exact build android --profile app-drop --plan",
    ] {
        let ok = run_app(command, &fixed);
        assert_eq!(ok.exit_code, 0, "{:?}", ok.findings);
        assert!(ok.findings.is_empty(), "{:?}", ok.findings);
    }
    let ios = run_app("exact check ios", &source);
    assert!(finding(&ios, key)
        .unwrap()
        .message
        .contains("declare `detents`"));
    assert!(run_app("exact check web", &source).findings.is_empty());
}

#[test]
fn route_detents_warn_only_on_android_and_keep_the_build_admitted() {
    let source = ROUTED.replace("modal", r#"modal detents="medium large""#);
    let checked = run_app("exact check android", &source);
    assert_eq!(checked.exit_code, 0, "{:?}", checked.findings);
    assert_eq!(checked.result["errors"], 0);
    let [warning] = checked.findings.as_slice() else {
        panic!("expected one warning, got {:?}", checked.findings);
    };
    assert_eq!(warning.severity, exact_diag::Severity::Warning);
    assert!(warning
        .message
        .contains("Android does not yet apply the sheet heights"));
    let range = warning.range.as_ref().unwrap();
    assert_eq!(&source[range.start..range.end], "detents");

    let build = run_app(
        "exact build android --profile app-drop --plan --strict",
        &source,
    );
    assert_eq!(build.exit_code, 0, "{:?}", build.findings);
    for command in ["exact check ios", "exact check web", "exact check"] {
        let other = run_app(command, &source);
        assert!(other.findings.is_empty(), "{command}: {:?}", other.findings);
    }

    let both = source
        .replace("modal", "modal-on-compact")
        .replace("column ", r#"column navigationDetent="medium" "#);
    let mixed = run_app("exact check android", &both);
    assert_eq!(mixed.exit_code, 1);
    assert_eq!(mixed.result["errors"], 1);
    assert_eq!(
        finding_sites(&mixed, "route.detents"),
        [("app.contract", 3)]
    );
    assert_eq!(
        finding_sites(&mixed, "prop.navigationDetent"),
        [("app.contract", 9)]
    );
}

#[test]
fn check_and_build_locate_unplayed_transitions_and_patterned_borders() {
    let source = r##"component App:
  state on = false
  action flip:
    on = !on
  view:
    column:
      button "Flip" press=flip
      view translate=(on ? "240px 0px" : "0px 0px") transition="translate 3000ms linear"
      view opacity=(on ? 0.1 : 1) transition="opacity 3000ms linear"
      view border-width=3 border-style="dashed" border-color="#ffffff"
      view scale=1.25 transition="scale 150ms ease"
      view transition="scale 150ms ease, opacity 1s linear"
      view border-top-style=(on ? "dotted" : "solid") border-top-color="#ffffff"
      view border="1px solid #ffffff"
      view border-left="1px dashed #ffffff"
      text "Turn" rotate=(on ? "180deg" : "0deg") transition="rotate 200ms ease"
"##;
    let files = [("app.contract", source.as_bytes())];
    for command in [
        "exact check android",
        "exact build android --profile app-drop --plan",
    ] {
        let (out, _) = run(command, &files);
        assert_eq!(out.exit_code, 1, "{command}");
        let check = |key, lines: &[usize], attr, fix: &str| {
            let sites = finding_sites(&out, key);
            assert_eq!(
                sites.iter().map(|s| s.1).collect::<Vec<_>>(),
                lines,
                "{key}"
            );
            let issue = finding(&out, key).unwrap();
            let range = issue.range.as_ref().unwrap();
            assert_eq!(&source[range.start..range.end], attr);
            assert!(issue.expected.as_deref().unwrap().contains(fix));
        };
        check(
            "host.android.transition.translate",
            &[8],
            "transition",
            "translate",
        );
        check(
            "host.android.transition.opacity",
            &[9, 12],
            "transition",
            "opacity",
        );
        check(
            "host.android.transition.rotate",
            &[16],
            "transition",
            "rotate",
        );
        check(
            "host.android.border-pattern",
            &[10, 13, 15],
            "border-style",
            "solid",
        );
    }
    let (ios, _) = run("exact check ios", &files);
    assert_eq!(ios.exit_code, 0, "{:?}", ios.findings);
}

#[test]
fn immediate_changes_and_scale_timing_pass() {
    let source = br##"component App:
  state on = false
  view:
    column:
      view translate=(on ? "240px 0px" : "0px 0px") opacity=(on ? 0.1 : 1)
      view scale=1.25 transition="scale 150ms ease" -exact-layout-transition="200ms linear"
      view transition="opacity 1s, opacity 0s, translate 0s"
      text "Turn" rotate=(on ? "180deg" : "0deg") transition="rotate 1s, rotate 0s"
      view transition="none" border-style=(on ? "solid" : "none") border-color="#ffffff"
"##;
    let (out, _) = run("exact check android", &[("app.contract", source)]);
    assert_eq!(out.exit_code, 0, "{:?}", out.findings);
}

#[test]
fn android_and_preview_admit_open_url_without_a_reply() {
    let check = |host: &str, args: &str, manifest: &[u8]| {
        let source = format!(
            "component App:\n  action go:\n    openURL(\"https://example.org\")\n    openURL({args})\n  view:\n    button id=\"status\" press=go:\n      text \"Settings\"\n"
        );
        run(
            &format!("exact check {host}"),
            &[("app.contract", source.as_bytes()), ("app.json", manifest)],
        )
        .0
    };
    let app = br#"{"app":{"id":"org.exact.settings","name":"Settings"}}"#;
    for host in ["android", "--strict"] {
        let open = check(host, "\"app-settings:\"", app);
        assert_eq!(open.verdict, super::Verdict::Pass, "{:?}", open.findings);
        let reply = check(host, "\"https://example.com\", \"status\"", app);
        let key = "command.openURL.reply";
        assert_eq!(finding_sites(&reply, key), [("app.contract", 4)]);
        assert!(
            finding(&reply, key)
                .and_then(|d| d.expected.as_deref())
                .is_some_and(|hint| hint.contains("Call openURL(url)")),
            "{:?}",
            reply.findings
        );
    }
    let world = check(
        "android",
        "\"app-settings:\"",
        br#"{"app":{"id":"org.exact.game","name":"Game"},"worlds":{"world":"game"}}"#,
    );
    assert!(
        finding(&world, "command.openURL").is_some(),
        "{:?}",
        world.findings
    );
}

#[test]
fn check_accepts_initial_end_only_on_the_standalone_host() {
    let source =
        include_bytes!("../../../android/hybrid/tests/fixtures/list-placement/app.contract");
    let (checked, _) = run("exact check android", &[("app.contract", source)]);
    assert_eq!(checked.exit_code, 0, "{:?}", checked.findings);
    let origin = include_str!("../../../contract/corpus/origin-collection.contract")
        .replace("virtualized=true", "virtualized=true scroll-start=\"end\"");
    let (refused, _) = run(
        "exact check android",
        &[("app.contract", origin.as_bytes())],
    );
    assert!(
        refused.exit_code != 0
            && refused
                .findings
                .iter()
                .any(|d| d.message.contains("lower-collection-port")),
        "{:?}",
        refused.findings
    );
}

#[test]
fn android_locates_invalid_paint_values_before_building() {
    let source = r#"component App:
  state n = 5
  state open = false
  action show:
    open = true
  view:
    main opacity=(1 - n / 100):
      button "Show" press=show
      if open:
        view background-image=(open ? `linear-gradient(${n}deg, red, blue)` : "none")
      list flex=1:
        for i in [1, 2] key=i:
          view border-width=`0.${n}`
      Tile(order=`0.${n}`)
component Tile(order: string):
  view:
    view z-index=order
"#;
    let fixed = source
        .replace(
            "`linear-gradient(${n}deg, red, blue)`",
            r#""linear-gradient(red, blue)""#,
        )
        .replace("border-width=`0.${n}`", "border-width=`0.${n}px`")
        .replace("order=`0.${n}`", "order=`${n}`");
    for command in [
        "exact check android",
        "exact build android --profile app-drop --plan",
    ] {
        let out = run_app(command, source);
        assert_eq!(out.exit_code, 1, "{command}: {:?}", out.findings);
        for (key, line, value, repair) in [
            (
                "background-image",
                10,
                r#"(open ? `linear-gradient(${n}deg, red, blue)` : "none")"#,
                "literal",
            ),
            ("border-width", 13, "`0.${n}`", "px"),
            ("z-index", 17, "order", "integer"),
        ] {
            let issue = finding(&out, &format!("host.android.paint.{key}")).unwrap();
            assert_eq!(binding_sites(issue, source), [(line, value)]);
            assert!(issue.expected.as_deref().unwrap().contains(repair));
        }
        let ok = run_app(command, &fixed);
        assert_eq!(ok.exit_code, 0, "{command}: {:?}", ok.findings);
    }
}
