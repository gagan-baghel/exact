use super::*;
use exact_plan::BindingKind;
use std::fs;

fn compile_ios_plan(source: &str) -> (tempfile::TempDir, exact_plan::Plan) {
    let dir = tempfile::tempdir().unwrap();
    let entry = dir.path().join("app.contract");
    fs::write(&entry, source).unwrap();
    fs::write(
        dir.path().join("app.json"),
        r#"{"app":{"id":"org.exact.test","name":"Test"}}"#,
    )
    .unwrap();
    let compiled = contract::compile_path_ported_for_target(&entry, "ios").unwrap();
    let plan = match compiled {
        contract::PortCompiled::Ordinary(plan, _) => plan,
        contract::PortCompiled::Collection(_) => panic!("expected ordinary plan"),
    };
    (dir, plan)
}

#[path = "blur_tests.rs"]
mod blur;

#[test]
fn uikit_optional_gesture_keeps_the_translation_presenter() {
    let (app, plan) = compile_ios_plan(
        r#"component App:
  state spec: string? = none
  view:
    view gesture=spec translate="8px 0px"
"#,
    );
    assert!(crate::selection::uses_box_transforms(&plan));
    assert!(exact_apple_stamp::gesture::needs_gesture_bridge(&plan));
    check_ios_plan(&plan, app.path(), false, true).unwrap();
}

#[test]
fn uikit_rotation_preflight_accounts_for_a_requested_canvas_drawer() {
    let (app, plan) = compile_ios_plan(
        r#"component App:
  state turned = true
  view:
    column:
      canvas surface=rectangle(2) width=12 height=12
      view rotate=(turned ? "x 40deg" : "none")
      view -exact-layout-transition="120ms ease"
"#,
    );
    assert!(crate::selection::style_refusals(&plan).is_empty());
    fs::create_dir(app.path().join("data")).unwrap();
    fs::write(app.path().join("data/Cargo.toml"), "").unwrap();
    for links in [false, true] {
        let errors = check_ios_plan(&plan, app.path(), false, links).unwrap_err();
        for (field, attr) in [
            ("host.ios.node.2.style.rotate", "rotate"),
            (
                "host.ios.node.3.style.layout_transition",
                "-exact-layout-transition",
            ),
        ] {
            let failure = errors.iter().find(|r| r.key.as_deref() == Some(field));
            assert!(
                failure
                    .and_then(|r| r.guidance.as_deref())
                    .is_some_and(|hint| hint.contains(attr) && hint.contains("drawer")),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn uikit_rotation_checks_the_box_of_a_vector_root() {
    for (style, expected) in [
        (r#"scale=2 transform-origin="left""#, &[][..]),
        (r#"rotate=(on ? "90deg" : "none")"#, &[]),
        (r#"rotate=(angle.trim().isEmpty() ? "none" : "90deg")"#, &[]),
        ("rotate=angle", &[(0, "rotate"), (0, "rotate_axis")]),
        (
            r#"rotate=(on ? "90deg" : "none") transform-origin="left""#,
            &[(0, "transform_origin")],
        ),
    ] {
        let (app, plan) = compile_ios_plan(&format!(
            r##"component App:
  state on = true
  state angle = "45deg"
  view:
    svg viewBox="0 0 10 10" width="10" height="10" {style}:
      path d="M0 0 L10 10" stroke="#000" stroke-width=2
"##
        ));
        assert!(crate::selection::vector_sites(&plan).contains(&0));
        let valid = expected.is_empty();
        assert_eq!(crate::selection::style_refusals(&plan), expected);
        assert_eq!(
            exact_apple_stamp::classify::uikit_style_refusals(&plan),
            expected
        );
        let admission = exact_core_link::admit_ios(&plan, true);
        assert_eq!(admission.is_ok(), valid, "{admission:?}");
        for &(_, name) in expected {
            assert!(
                admission.as_ref().unwrap_err().contains(name),
                "{admission:?}"
            );
        }
        for links in [false, true] {
            let preflight = check_ios_plan(&plan, app.path(), false, links);
            assert_eq!(preflight.is_ok(), valid, "{preflight:?}");
            for &(_, name) in expected {
                let key = format!("host.ios.node.0.style.{name}");
                let (_, guidance) = format_refusal_guidance(&format!("value.style.{name}"));
                if name == "transform_origin" {
                    let hint = guidance.as_deref().expect("missing scale pivot guidance");
                    assert!(
                        hint.contains("transform-origin") && hint.contains("wrapper"),
                        "{hint}"
                    );
                }
                assert!(
                    preflight
                        .as_ref()
                        .unwrap_err()
                        .iter()
                        .any(|r| r.key.as_ref() == Some(&key) && r.guidance == guidance),
                    "{preflight:?}"
                );
            }
        }
        if valid && style.starts_with("rotate") {
            assert_eq!(
                crate::selection::style_refusals_for_product(&plan, false, true),
                [(0, "rotate")]
            );
        }
    }
}

#[test]
fn uikit_rotation_guides_a_component_prop_to_its_caller() {
    let source = |wrapper, label| {
        format!(
            r#"component App:
  state turned = true
  view:
    column:
      view {wrapper}:
        Chevron(open=turned)
      Chevron(open=false)
component Chevron(open: bool):
  view:
    text (open ? "Up" : "Down") {label}
"#
        )
    };
    let body = source("", r#"rotate=(open ? "90deg" : "none")"#);
    let caller = source(r#"rotate=(turned ? "90deg" : "none")"#, "");
    let (app, _) = compile_ios_plan(&body);
    let framed = |s: &str| contract::compile_at_tier(s, contract::ComponentTier::Frames).unwrap();
    let plan = framed(&body);
    assert!(!plan.component_defs.is_empty());
    let errors = check_ios_plan(&plan, app.path(), false, false).unwrap_err();
    assert!(
        errors.iter().any(|r| {
            r.key
                .as_deref()
                .is_some_and(|k| k.ends_with(".style.rotate"))
                && r.guidance
                    .as_deref()
                    .is_some_and(|s| s.contains("caller") && s.contains("prop"))
        }),
        "{errors:?}"
    );
    check_ios_plan(&framed(&caller), app.path(), false, true).unwrap();
}

#[test]
fn uikit_rotation_refusals_agree_before_product_links_are_checked() {
    use exact_plan::Opcode;
    use exact_schema::StyleId::{Rotate, RotateAxis};
    let (app, base) = compile_ios_plan(
        r#"component App:
  state turned = false
  state raw = "{}"
  view:
    view gesture="pan" rotate=(turned ? "90deg" : "none")
"#,
    );
    let mut builder = exact_plan::builder::PlanBuilder::from_plan(base);
    let opacity = builder.constant(&exact_plan::Value::Number(1.));
    let other = builder.constant(&exact_plan::Value::str("-30deg"));
    let mut opaque = exact_plan::asm::Asm::new();
    opaque.load_slot(exact_plan::SlotsId(1));
    let dataset = builder.code(opaque);
    let plan = builder.finish().unwrap();
    let field = |style| {
        plan.bindings
            .iter()
            .position(|b| b.kind == BindingKind::Style && b.id == style as u16)
            .unwrap()
    };
    let (angle, axis) = (field(Rotate), field(RotateAxis));
    let check =
        |plan: &Plan, expected: &[(u32, &str)]| {
            let wire = Plan::decode(&plan.encode()).unwrap();
            assert_eq!(crate::selection::style_refusals(&wire), expected);
            let preflight = check_ios_plan(&wire, app.path(), false, false);
            assert_eq!(preflight.is_ok(), expected.is_empty(), "{preflight:?}");
            for &(node, field) in expected {
                let key = format!("value.style.{field}");
                let (reported, guidance) = format_refusal_guidance(&key);
                assert_eq!(reported.as_deref(), Some(key.as_str()));
                let hint = guidance.unwrap();
                assert!(hint.contains("literal") && hint.contains("z axis"));
                let site = format!("host.ios.node.{node}.style.{field}");
                assert!(preflight.as_ref().unwrap_err().iter().any(|r| {
                    r.key.as_ref() == Some(&site) && r.guidance.as_ref() == Some(&hint)
                }));
            }
            assert_eq!(
                exact_apple_stamp::classify::uikit_style_refusals(&wire),
                expected
            );
            assert_eq!(
                exact_core_link::admit_ios(&wire, false).is_ok(),
                expected.is_empty()
            );
        };
    check(&plan, &[]);
    let mut missing = plan.clone();
    missing.bindings.to_mut()[axis].id = exact_schema::StyleId::Opacity as u16;
    missing.bindings.to_mut()[axis].expr = opacity;
    check(&missing, &[(0, "rotate")]);
    let both = [(0, "rotate"), (0, "rotate_axis")];
    let mut mismatch = plan.clone();
    mismatch.bindings.to_mut()[axis].expr = other;
    check(&mismatch, &both);
    let mut invalid = plan.clone();
    let pc = plan
        .binding(exact_plan::BindingsId(angle as u32))
        .expr
        .offset as usize;
    assert_eq!(plan.code[pc], Opcode::LoadSlot as u8);
    invalid.code.to_mut()[pc] = Opcode::Str as u8;
    check(&invalid, &both);
    let mut unknown = plan;
    unknown
        .bindings
        .to_mut()
        .iter_mut()
        .find(|b| b.kind == BindingKind::Prop && b.id == exact_schema::PropId::Dataset as u16)
        .unwrap()
        .expr = dataset;
    check(&unknown, &both);
    let hints = check_ios_plan(&unknown, app.path(), false, false).unwrap_err();
    assert!(hints.iter().any(|r| r
        .guidance
        .as_ref()
        .is_some_and(|hint| hint.contains("dataset"))));
}

#[test]
fn uikit_rotation_on_a_photo_target_reports_the_affected_node() {
    let (app, plan) = compile_ios_plan(
        r#"component App:
  state width = 0
  action measure(w: number, h: number, pw: number, ph: number):
    width = w
  action release(dx: number, dy: number, scale: number, vx: number, vy: number, vs: number):
    width = scale
  view:
    column overflow="hidden":
      column id="target" width="100%" height="100%" box-sizing="border-box" rotate=(width > 0 ? "30deg" : "none"):
        column transformDragFor="target" transformgeometry=measure transformrelease=release
"#,
    );
    let preflight = check_ios_plan(&plan, app.path(), false, false);
    let expected = vec![(1, "rotate")];
    assert_eq!(crate::selection::style_refusals(&plan), expected);
    assert_eq!(
        exact_apple_stamp::classify::uikit_style_refusals(&plan),
        expected
    );
    assert!(preflight.unwrap_err().iter().any(|r| {
        r.key.as_deref() == Some("host.ios.node.1.style.rotate")
            && r.guidance
                .as_ref()
                .is_some_and(|hint| hint.contains("transformDragFor"))
    }));
}

#[test]
fn date_picker_admits_a_controlled_time_and_refuses_canvas() {
    let source = r#"component App:
  state meal = "12:30"
  action choose(v: string):
    meal = v
  view:
    main:
      input type="time" value=meal input=choose change=choose aria-label="Meal time"
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    check_ios_plan(&plan, dir.path(), false, false).unwrap();

    let (_, canvas) = compile_ios_plan(&format!(
        "{source}      canvas surface=rectangle(20,\"#14954a\") width=40 height=32\n"
    ));
    let drawers = crate::root().join("apple/tool/tests/canvas/resident");
    let refusals = admit_ios_plan(&canvas, &drawers, false).unwrap_err();
    assert_eq!(
        refusals[0].key.as_deref(),
        Some("host.ios.unpresented-control.time")
    );
    assert_eq!(refusals[0].nodes, [NodesId(1)]);
    assert!(inspect_scene(&canvas, true, false)
        .refusals
        .iter()
        .any(|r| r.message.contains("time")));
}

#[test]
fn date_picker_rejects_unsupported_clock_precision_and_overnight_bounds() {
    for attrs in [
        r#"value="10:20:30""#,
        r#"min="20:00" max="06:00""#,
        r#"step="30""#,
    ] {
        let source = format!(
            "component App:\n  view:\n    input type=\"time\" {attrs} aria-label=\"Time\"\n"
        );
        let (dir, plan) = compile_ios_plan(&source);
        let refusals = admit_ios_plan(&plan, dir.path(), false).unwrap_err();
        assert!(refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.time-precision")));
    }
}

#[test]
fn date_picker_admits_a_controlled_date_and_refuses_canvas() {
    let source = r#"component App:
  state day = "2024-02-29"
  action choose(v: string):
    day = v
  view:
    main:
      input type="date" value=day input=choose change=choose aria-label="Sample date"
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    check_ios_plan(&plan, dir.path(), false, false).unwrap();

    let (_, canvas) = compile_ios_plan(&format!(
        "{source}      canvas surface=rectangle(20,\"#14954a\") width=40 height=32\n"
    ));
    let drawers = crate::root().join("apple/tool/tests/canvas/resident");
    let refusals = admit_ios_plan(&canvas, &drawers, false).unwrap_err();
    assert_eq!(
        refusals[0].key.as_deref(),
        Some("host.ios.unpresented-control.date")
    );
    assert_eq!(refusals[0].nodes, [NodesId(1)]);
    assert!(inspect_scene(&canvas, true, false)
        .refusals
        .iter()
        .any(|r| r.message.contains("date")));
}

#[test]
fn select_uses_the_native_control_catalogue_during_admission() {
    let (dir, plan) = compile_ios_plan(
        r#"component App:
  state sort = "a"
  action choose(v: string):
    sort = v
  view:
    select value=sort change=choose aria-label="Sort":
      option "A" value="a"
      option "B" value="b"
"#,
    );
    assert!(exact_core_link::plan_uses_select(&plan));
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    check_ios_plan(&plan, dir.path(), false, false).unwrap();

    let (_dir, canvas) = compile_ios_plan(
        r##"component App:
  view:
    main:
      select aria-label="Sort":
        option "A" value="a"
      canvas surface=rectangle(20,"#14954a") width=40 height=32
"##,
    );
    assert!(inspect_scene(&plan, false, false).refusals.is_empty());
    let build = inspect_scene(&canvas, true, false).refusals;
    assert_eq!(build.len(), 1);
    assert!(build[0].message.contains("select"), "{build:?}");
    let drawers = crate::root().join("apple/tool/tests/canvas/resident");
    let refusals = admit_ios_plan(&canvas, &drawers, false).unwrap_err();
    assert_eq!(refusals.len(), 1);
    assert_eq!(
        refusals[0].key.as_deref(),
        Some("host.ios.unpresented-control.select")
    );
    assert_eq!(refusals[0].nodes, [NodesId(1)]);

    let (dir, mixed) = compile_ios_plan(
        r#"component App:
  view:
    main:
      select aria-label="Sort":
        option "A" value="a"
      row role="combobox":
        text "Other"
"#,
    );
    let rejected = admit_ios_plan(&mixed, dir.path(), false).unwrap_err();
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].key.as_deref(),
        Some("host.ios.unpresented-role.combobox")
    );
    assert_eq!(rejected[0].nodes, [NodesId(3)]);
}

#[test]
fn checked_buttons_use_accessibility_without_linking_the_native_switch() {
    let switch = r#"component App:
  state on = false
  action toggle(v: bool):
    on = v
  view:
    main:
      input type="checkbox" switch checked=on change=toggle aria-label="Wi-Fi"
"#;
    let (dir, plan) = compile_ios_plan(switch);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    check_ios_plan(&plan, dir.path(), false, false).unwrap();
    assert!(inspect_scene(&plan, false, false).refusals.is_empty());
    let build = inspect_scene(&plan, true, false).refusals;
    assert!(
        build.len() == 1 && build[0].message.contains("Switch"),
        "{build:?}"
    );

    for source in [
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    button "Include" role="checkbox" aria-checked=on press=flip
"#,
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    button "Include" role=(on ? "checkbox" : "radio") appearance="none" aria-checked=on press=flip
"#,
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    button "Enabled" role="switch" aria-checked=on press=flip
"#,
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    main:
      button role="switch" aria-checked=on press=flip:
        text "Wi-Fi"
"#,
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    main:
      button role="switch" aria-checked=on appearance="none" press=flip:
        text "Wi-Fi"
"#,
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    button "Enabled" role=(on ? "switch" : "button") aria-checked=on press=flip
"#,
    ] {
        let (dir, button) = compile_ios_plan(source);
        admit_ios_plan(&button, dir.path(), false).unwrap();
        check_ios_plan(&button, dir.path(), false, false).unwrap();
        assert!(inspect_scene(&button, true, false).refusals.is_empty());
        assert!(!crate::selection::switch_control(&button, false, false));
        assert!(crate::selection::accessibility(&button));
    }

    let (dir, mixed) = compile_ios_plan(
        r#"component App:
  state on = false
  action flip:
    on = !on
  view:
    button "Enabled" role=(on ? "switch" : "article") aria-checked=on press=flip
"#,
    );
    let refused = admit_ios_plan(&mixed, dir.path(), false).unwrap_err();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(
        refused[0].key.as_deref(),
        Some("host.ios.unpresented-role.article")
    );
}

#[test]
fn labelled_artwork_uses_accessibility_without_image_assets() {
    for role in ["img", "image", "unknown IMG heading"] {
        let (dir, plan) = compile_ios_plan(&format!(
            "component App:\n  view:\n    column role=\"{role}\" aria-label=\"Chart\":\n      text \"Example\"\n"
        ));
        check_ios_plan(&plan, dir.path(), false, false).unwrap();
        assert!(crate::selection::accessibility(&plan));
        assert!(!crate::selection::native(&plan, "Image"));
    }
}

#[test]
fn paragraph_repairs_distinguish_the_tag_from_a_written_role() {
    let (dir, plan) = compile_ios_plan(
        r#"component App:
  view:
    column:
      p "First"
      text "Second" role="paragraph"
      p "Third"
"#,
    );
    let errors = admit_ios_plan(&plan, dir.path(), false).unwrap_err();
    let [implicit, explicit] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert_eq!(implicit.nodes, [NodesId(1), NodesId(3)]);
    assert!(implicit.message.contains("`p`"));
    assert!(implicit.guidance.as_deref().unwrap().contains("`text`"));
    assert_eq!(explicit.nodes, [NodesId(2)]);
    assert!(explicit
        .guidance
        .as_deref()
        .unwrap()
        .contains("remove `role=\"paragraph\"`"));
}

#[test]
fn refuses_uikit_unpresented_aria_roles_and_admits_presented_roles() {
    let (dir, alert_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      row(role=\"alert\"):\n        text(\"Failed\")\n",
    );
    admit_ios_plan(&alert_plan, dir.path(), false).unwrap();
    let (dir, article_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      row(role=\"article\"):\n        text(\"Read\")\n",
    );
    let refusals = admit_ios_plan(&article_plan, dir.path(), false).unwrap_err();
    assert!(
        refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-role.article")),
        "expected unpresented-role.article refusal, got: {refusals:?}"
    );

    let (dir_dyn, dyn_plan) = compile_ios_plan(
        "component App:\n  state urgent = false\n  view:\n    main:\n      row(role=(urgent ? \"article\" : \"status\")):\n        text(\"Notice\")\n",
    );
    let dyn_refusals = admit_ios_plan(&dyn_plan, dir_dyn.path(), false).unwrap_err();
    assert!(
        dyn_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-role.article")),
        "dynamic ternary role reaching article must be refused, got: {dyn_refusals:?}"
    );

    let (dir_invalid, invalid_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      row(role=\"doc-noteref\"):\n        text(\"Note\")\n",
    );
    let invalid_refusals = admit_ios_plan(&invalid_plan, dir_invalid.path(), false).unwrap_err();
    assert!(
        invalid_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.invalid-role")),
        "excluded role must be refused, got: {invalid_refusals:?}"
    );

    let (dir_ok, status_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      text(\"Saved\", role=\"status\")\n",
    );
    admit_ios_plan(&status_plan, dir_ok.path(), false).unwrap();
}

#[test]
fn ios_admits_grabber_on_keyed_sheet_routes() {
    let source = r#"routes nav:
  home "/":
    detail "/detail" modal
component App:
  state show = true
  view:
    main navigationKey=`${top(nav).id}` navigationBack="back":
      for e in stack(nav) key=e.id:
        column navigationKey=`${e.id}` navigationGrabber=(show ? "visible" : "auto"):
          text "Content"
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    for invalid in [
        source.replace(" modal", ""),
        source
            .replace(
                " navigationGrabber=",
                ":\n          column navigationGrabber=",
            )
            .replace("          text", "            text"),
    ] {
        let (dir, plan) = compile_ios_plan(&invalid);
        let refused = admit_ios_plan(&plan, dir.path(), false).expect_err(&invalid);
        assert!(
            refused
                .iter()
                .any(|r| r.key.as_deref() == Some("prop.navigationGrabber")),
            "{refused:?}"
        );
    }
}

#[test]
fn ios_accepts_dialog_sheet_options_and_refuses_plain_columns() {
    let source = r#"component App:
  view:
    main:
      button commandfor="sheet" command="show-modal":
        text "Open"
      dialog id="sheet" navigationDetent="medium large" navigationGrabber="visible":
        text "Contents"
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    let (dir, column) = compile_ios_plan(
        r#"component App:
  view:
    main:
      column navigationDetent="medium large" navigationGrabber="visible":
        text "Contents"
"#,
    );
    let refused = admit_ios_plan(&column, dir.path(), false).unwrap_err();
    assert!(
        refused
            .iter()
            .any(|r| r.key.as_deref() == Some("prop.navigationDetent")
                && r.message.contains("prop.navigationGrabber")),
        "{refused:?}"
    );
}

#[test]
fn a_button_opener_cannot_mask_an_invalid_popover_command() {
    for command in [
        r#"showPopover("details", source="absent")"#,
        r#"showPopover("details", source=(on ? "absent" : "anchor"))"#,
        r#"showPopover(on ? "missing" : "details")"#,
        r#"hidePopover("missing")"#,
    ] {
        let source = format!(
            r#"component App:
  state on = true
  action invoke:
    {command}
  view:
    main:
      button "Open" popovertarget="details"
      button "Invoke" id="anchor" press=invoke
      column id="details" popover="manual":
        text "Details"
"#
        );
        let (dir, plan) = compile_ios_plan(&source);
        let errors = admit_ios_plan(&plan, dir.path(), false).expect_err(command);
        assert!(
            errors
                .iter()
                .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
            "{command}: {errors:?}"
        );
    }
}

#[test]
fn uikit_admits_anchored_panels_and_rejects_unresolved_popover_targets() {
    let (dir, popover_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      button(popovertarget=\"menu\"):\n        text(\"Open\")\n      column(id=\"menu\", popover=\"auto\"):\n        text(\"Item\")\n",
    );
    admit_ios_plan(&popover_plan, dir.path(), false).unwrap();

    let anchored = r#"component App:
  view:
    main:
      button "Open" popovertarget="details" popovertargetaction="show"
      column id="details" popover="manual" position-area="bottom span-right" width=240 height=120:
        text "Details"
        button "Done" popovertarget="details" popovertargetaction="hide"
"#;
    let (dir, plan) = compile_ios_plan(anchored);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    assert!(!crate::selection::appearance(&plan));
    for invalid in [
        anchored.replace(
            "Open\" popovertarget=\"details",
            "Open\" popovertarget=\"missing",
        ),
        anchored.replace(
            "    main:",
            "    main:\n      row id=\"details\":\n        text \"Shadow\"",
        ),
        anchored.replace("action=\"show\"", "action=\"hide\""),
    ] {
        let (dir, plan) = compile_ios_plan(&invalid);
        let errors = admit_ios_plan(&plan, dir.path(), false).unwrap_err();
        assert!(errors.iter().any(|r| r.message.contains("position_area")));
        assert!(errors
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")));
    }

    // Popover root with mixed-case "AlertDialog" does not match native.rs exact `== "alertdialog"`.
    let (dir_case, case_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=\"AlertDialog\"):\n        text(\"Warn\")\n",
    );
    let case_refusals = admit_ios_plan(&case_plan, dir_case.path(), false).unwrap_err();
    assert!(
        case_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "mixed-case AlertDialog popover must be refused to match Dialogs::entry, got: {case_refusals:?}"
    );

    // `popovertarget` + `popovertargetaction="hide"` without an alertdialog popover target must fail.
    let (dir_orphan, orphan_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      button(popovertarget=\"missing\", popovertargetaction=\"hide\"):\n        text(\"Hide\")\n",
    );
    let orphan_refusals = admit_ios_plan(&orphan_plan, dir_orphan.path(), false).unwrap_err();
    assert!(
        orphan_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "popovertarget hide targeting missing/non-alertdialog must be refused, got: {orphan_refusals:?}"
    );

    // `popovertarget` combined with `commandfor` is refused by native.rs (`popover_close_of` returns None).
    let (dir_both, both_plan) = compile_ios_plan(
        "component App:\n  state closed = false\n  action dismiss:\n    closed = true\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n        button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\", commandfor=\"warn\", command=\"close\"):\n          text(\"Dismiss\")\n",
    );
    let both_refusals = admit_ios_plan(&both_plan, dir_both.path(), false).unwrap_err();
    assert!(
        both_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "popovertarget + commandfor must be refused to match Dialogs::publish, got: {both_refusals:?}"
    );

    // `popovertargetaction="hide"` targeting a declared alertdialog popover without commandfor is admitted.
    let (dir_alert_hide, alert_hide_plan) = compile_ios_plan(
        "component App:\n  state closed = false\n  action dismiss:\n    closed = true\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n        button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n          text(\"OK\")\n",
    );
    admit_ios_plan(&alert_hide_plan, dir_alert_hide.path(), false).unwrap();

    // `command="toggle-popover"` (static or dynamic branch) is refused.
    let (dir_cmd, cmd_plan) = compile_ios_plan(
        "component App:\n  state pop = false\n  view:\n    main:\n      button(commandfor=\"d\", command=(pop ? \"toggle-popover\" : \"show-modal\")):\n        text(\"Toggle\")\n      dialog(id=\"d\"):\n        text(\"Body\")\n",
    );
    let cmd_refusals = admit_ios_plan(&cmd_plan, dir_cmd.path(), false).unwrap_err();
    assert!(
        cmd_refusals
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "dynamic command reaching toggle-popover must be refused, got: {cmd_refusals:?}"
    );

    let (dir_dlg, dlg_plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      button(commandfor=\"d\", command=\"show-modal\"):\n        text(\"Open\")\n      dialog(id=\"d\"):\n        text(\"Body\")\n",
    );
    admit_ios_plan(&dlg_plan, dir_dlg.path(), false).unwrap();

    // Conditional empty/non-matching arms on popover role, action, and target fail closed (`closed_string_words`).
    let (dir_null_role, null_role_plan) = compile_ios_plan(
        "component App:\n  state active = true\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=(active ? \"alertdialog\" : \"\")):\n        text(\"Warn\")\n",
    );
    assert!(
        admit_ios_plan(&null_role_plan, dir_null_role.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "conditional empty role on popover root must be refused"
    );

    let (dir_null_act, null_act_plan) = compile_ios_plan(
        "component App:\n  state active = true\n  action dismiss:\n    active = false\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n        button(press=dismiss, popovertarget=\"warn\", popovertargetaction=(active ? \"hide\" : \"\")):\n          text(\"OK\")\n",
    );
    assert!(
        admit_ios_plan(&null_act_plan, dir_null_act.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "conditional empty popovertargetaction must be refused"
    );

    let (dir_null_tgt, null_tgt_plan) = compile_ios_plan(
        "component App:\n  state active = true\n  action dismiss:\n    active = false\n  view:\n    main:\n      column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n        button(press=dismiss, popovertarget=(active ? \"warn\" : \"\"), popovertargetaction=\"hide\"):\n          text(\"OK\")\n",
    );
    assert!(
        admit_ios_plan(&null_tgt_plan, dir_null_tgt.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "conditional empty popovertarget must be refused"
    );

    // Conditional multi-branch alertdialog ID, shadowed ID, and out-of-scope conditional alertdialog must be refused.
    let (dir_branch_id, branch_id_plan) = compile_ios_plan(
        "component App:\n  state active = false\n  action dismiss:\n    active = true\n  view:\n    main:\n      column(id=(active ? \"warn\" : \"other\"), popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n      button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n        text(\"OK\")\n",
    );
    assert!(
        admit_ios_plan(&branch_id_plan, dir_branch_id.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "multi-branch conditional alertdialog ID must be refused"
    );

    let (dir_shadow, shadow_plan) = compile_ios_plan(
        "component App:\n  state closed = false\n  action dismiss:\n    closed = true\n  view:\n    main:\n      row(id=\"warn\"):\n        text(\"Shadow\")\n      column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n        button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n          text(\"OK\")\n",
    );
    assert!(
        admit_ios_plan(&shadow_plan, dir_shadow.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "shadowed alertdialog ID must be refused"
    );

    let (dir_scope_bad, scope_bad_plan) = compile_ios_plan(
        "component App:\n  state show = false\n  action dismiss:\n    show = false\n  view:\n    main:\n      if show:\n        column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n          text(\"Warn\")\n          button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n            text(\"Inside\")\n      button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n        text(\"Outside\")\n",
    );
    assert!(
        admit_ios_plan(&scope_bad_plan, dir_scope_bad.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "unconditional button targeting conditional alertdialog must be refused"
    );

    let (dir_scope_ok, scope_ok_plan) = compile_ios_plan(
        "component App:\n  state show = false\n  action dismiss:\n    show = false\n  view:\n    main:\n      if show:\n        column(id=\"warn\", popover=\"auto\", role=\"alertdialog\"):\n          text(\"Warn\")\n          button(press=dismiss, popovertarget=\"warn\", popovertargetaction=\"hide\"):\n            text(\"OK\")\n",
    );
    admit_ios_plan(&scope_ok_plan, dir_scope_ok.path(), false).unwrap();

    // Unproven dynamic role, open command domain, and orphan literal hide target alongside dynamic alertdialog ID.
    let (dir_open_role, open_role_plan) = compile_ios_plan(
        "component App:\n  state raw = \"status\"\n  action edit(v: string):\n    raw = v\n  view:\n    main:\n      input(aria-label=\"Role\", value=raw, input=edit)\n      row(role=raw):\n        text(\"Body\")\n",
    );
    assert!(
        admit_ios_plan(&open_role_plan, dir_open_role.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unproven-role")),
        "open dynamic role domain must be refused"
    );

    let (dir_open_cmd, open_cmd_plan) = compile_ios_plan(
        "component App:\n  state raw = \"show-modal\"\n  action edit(v: string):\n    raw = v\n  view:\n    main:\n      input(aria-label=\"Cmd\", value=raw, input=edit)\n      button(commandfor=\"d\", command=raw):\n        text(\"Open\")\n      dialog(id=\"d\"):\n        text(\"Body\")\n",
    );
    assert!(
        admit_ios_plan(&open_cmd_plan, dir_open_cmd.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "open dynamic command domain must be refused"
    );

    let (dir_dyn_orphan, dyn_orphan_plan) = compile_ios_plan(
        "component App:\n  state dyn_id = \"warn\"\n  action edit(v: string):\n    dyn_id = v\n  view:\n    main:\n      input(aria-label=\"Id\", value=dyn_id, input=edit)\n      column(id=dyn_id, popover=\"auto\", role=\"alertdialog\"):\n        text(\"Warn\")\n      button(popovertarget=\"orphan\", popovertargetaction=\"hide\"):\n        text(\"Hide\")\n",
    );
    assert!(
        admit_ios_plan(&dyn_orphan_plan, dir_dyn_orphan.path(), false)
            .unwrap_err()
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "orphan literal popovertarget alongside dynamic alertdialog ID must be refused"
    );

    let (dir, plan) = compile_ios_plan(
        "component App:\n  view:\n    main:\n      input(aria-label=\"Field\", type=\"datetime-local\")\n",
    );
    assert!(admit_ios_plan(&plan, dir.path(), false)
        .unwrap_err()
        .iter()
        .any(|r| r.key.as_deref() == Some("host.ios.unpresented-control.datetime-local")));
}

#[test]
fn file_picker_selects_only_uikit_and_delivers_a_typed_list() {
    let (dir, plan) = compile_ios_plan(
        r#"component App:
  state n = 0
  action picked(files: Picked[]):
    n = files.length
  view:
    input type="file" accept="image/*" multiple change=picked aria-label="Choose Photos"
"#,
    );
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    assert!(crate::selection::file_picker(&plan, false, false));
    assert!(!crate::selection::file_picker(&plan, true, false));
    let (_, plain) = compile_ios_plan("component App:\n  view:\n    text \"hello\"\n");
    assert!(!crate::selection::file_picker(&plain, false, false));
}

#[path = "bar_menu_tests.rs"]
mod bar_menu;

#[test]
fn context_popover_refusal_locates_the_button_even_without_a_menu() {
    let (dir, plan) = compile_ios_plan(
        r#"component App:
  state aimed = false
  action aim:
    aimed = true
  view:
    button "Hold me" contextmenu=aim contextPopover="menu"
"#,
    );
    for origin in [false, true] {
        let refusals = check_ios_plan(&plan, dir.path(), origin, false).unwrap_err();
        assert!(
            refusals.iter().any(|r| {
                r.key.as_deref() == Some("host.ios.unpresented-popover") && r.nodes == [NodesId(0)]
            }),
            "{refusals:?}"
        );
    }
}

#[test]
fn context_menu_requires_a_link_and_actionable_submenu() {
    let source = r#"routes nav:
  home "/"
component App:
  state aimed = ""
  state saved = ""
  action aim(item: string):
    aimed = item
  action save:
    saved = aimed
  view:
    main:
      for e in stack(nav) key=e.id:
        column navigationKey=`${e.id}`:
          for item in ["Lake", "City"] key=item:
            link href="/" contextmenu=aim(item) contextPopover=`card-${e.id}` testId=item:
              text item
          column:
            column id=`card-${e.id}` popover="auto" role="menu" testId="root":
              button press=save popovertarget=`card-${e.id}` popovertargetaction="hide":
                image "symbol:heart"
                text "Save"
              button popovertarget=`inner-${e.id}` testId="opener":
                text "Collections"
              column id=`inner-${e.id}` popover="auto" role="menu" testId="inner":
                for trip in ["Lake", "City"] key=trip:
                  button role="menuitemcheckbox" aria-checked=(saved == aimed) press=save popovertarget=`inner-${e.id}` popovertargetaction="hide" testId=trip:
                    text trip
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    for (from, to) in [
        ("link href=\"/\"", "column"),
        ("contextPopover=`card-${e.id}`", "contextPopover=\"other\""),
        (
            "contextPopover=`card-${e.id}`",
            "contextPopover=`other-${e.id}`",
        ),
        (
            "button popovertarget=`inner-${e.id}`",
            "button popovertarget=`card-${e.id}`",
        ),
        (
            "press=save popovertarget=`inner-${e.id}`",
            "press=save popovertarget=`other-${e.id}`",
        ),
        ("contextmenu=aim(item) ", ""),
        ("action=\"hide\"", "action=\"show\""),
        ("press=save ", ""),
        ("button popovertarget=", "button press=save popovertarget="),
        ("text trip", "text trip\n                    text \"Other\""),
    ] {
        let (dir, plan) = compile_ios_plan(&source.replace(from, to));
        assert!(
            admit_ios_plan(&plan, dir.path(), false).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn range_requires_the_native_slider_and_its_own_role() {
    let (dir, plan) = compile_ios_plan(
        r#"component App:
  state level = 4
  view:
    input type="range" min=2 max=9 step=2 bind=level aria-label="Level"
"#,
    );
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    check_ios_plan(&plan, dir.path(), false, false).unwrap();
    assert!(inspect_scene(&plan, false, false).refusals.is_empty());

    let (_, canvas) = compile_ios_plan(
        r##"component App:
  view:
    main:
      input type="range" aria-label="Level"
      canvas surface=rectangle(20,"#14954a") width=40 height=32
"##,
    );
    assert!(inspect_scene(&canvas, true, false)
        .refusals
        .iter()
        .any(|r| r.message.contains("range")));
    let drawers = crate::root().join("apple/tool/tests/canvas/resident");
    let refused = admit_ios_plan(&canvas, &drawers, false).unwrap_err();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0].key.as_deref(),
        Some("host.ios.unpresented-control.range")
    );
    assert_eq!(refused[0].nodes, [NodesId(1)]);

    let (dir, mixed) = compile_ios_plan(
        r#"component App:
  view:
    main:
      input type="range" aria-label="Level"
      row role="slider" aria-label="Other":
        text "Other"
"#,
    );
    let refused = admit_ios_plan(&mixed, dir.path(), false).unwrap_err();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0].key.as_deref(),
        Some("host.ios.unpresented-role.slider")
    );
    assert_eq!(refused[0].nodes, [NodesId(2)]);
}

#[test]
fn range_with_default_bounds_still_selects_the_form_control_row() {
    let (_, plan) = compile_ios_plan(
        "component App:\n  view:\n    input type=\"range\" value=33 aria-label=\"Level\"\n",
    );
    assert!(exact_core_plan::needs_columns(&plan));
}

#[test]
fn check_ios_refuses_url_opens_the_build_cannot_run() {
    let source = |call: &str| {
        format!(
            "component App:\n  action go:\n    {call}\n  view:\n    column:\n      text \"Status\" id=\"status\"\n      button press=go:\n        text \"Open\"\n"
        )
    };
    let keys = |refusals: Vec<IosAdmissionRefusal>| {
        refusals
            .into_iter()
            .filter_map(|r| r.key)
            .collect::<Vec<_>>()
    };
    let (dir, open) = compile_ios_plan(&source("openURL(\"https://example.com/\")"));
    check_ios_plan(&open, dir.path(), false, false).unwrap();
    let origin = keys(check_ios_plan(&open, dir.path(), true, false).unwrap_err());
    assert!(origin.iter().any(|k| k == "command.openURL"), "{origin:?}");
    let (_, canvas) = compile_ios_plan(&format!(
        "{}      canvas surface=rectangle(20,\"#14954a\") width=40 height=32\n",
        source("openURL(\"https://example.com/\")")
    ));
    let drawers = crate::root().join("apple/tool/tests/canvas/resident");
    let canvas = keys(check_ios_plan(&canvas, &drawers, false, false).unwrap_err());
    assert!(canvas.iter().any(|k| k == "command.openURL"), "{canvas:?}");
    let (dir, reply) = compile_ios_plan(&source("openURL(\"https://example.com/\", \"status\")"));
    let reply = keys(check_ios_plan(&reply, dir.path(), false, false).unwrap_err());
    assert!(
        reply.iter().any(|k| k == "command.openURL.reply"),
        "{reply:?}"
    );
}

#[test]
fn svg_path_admission_accepts_bound_data_with_and_without_paint() {
    for paint in ["", " fill=\"gray\""] {
        let source = format!(
            "component App:\n  state pathData = \"M0 0 L100 100\"\n  view:\n    svg width=40 height=40 viewBox=\"0 0 100 100\":\n      path d=pathData{paint}\n"
        );
        let (dir, plan) = compile_ios_plan(&source);
        admit_ios_plan(&plan, dir.path(), false).unwrap();
        let (dir, fixed) = compile_ios_plan(&source.replace("d=pathData", "d=\"M0 0 L100 100\""));
        admit_ios_plan(&fixed, dir.path(), false).unwrap();
    }
}

#[test]
fn linked_fresh_window_entry() {
    let (dir, plan) = compile_ios_plan(
        r#"routes nav:
  home "/"
  gallery "/gallery"
component App:
  view:
    text "Entry"
"#,
    );
    for (raw, allowed) in [
        ("/", true),
        ("/gallery", true),
        ("/missing", false),
        ("//foreign.example/gallery", false),
        ("https://foreign.example/gallery", false),
        ("/\\foreign.example/gallery", false),
    ] {
        let app = serde_json::json!({
            "app":{"id":"org.exact.test","name":"Test"},
            "start_url":raw
        });
        fs::write(dir.path().join("app.json"), app.to_string()).unwrap();
        let result = admit_ios_plan(&plan, dir.path(), false);
        assert_eq!(result.is_ok(), allowed, "{raw}: {result:?}");
        if let Err(errors) = result {
            assert!(errors.iter().any(|e| e.key.as_deref() == Some("start_url")));
        }
    }
}

#[test]
fn page_button_opens_the_menu_beside_it() {
    let source = r#"component App:
  state picked = "First"
  action pick(value: string):
    picked = value
  view:
    main:
      row:
        button popovertarget="picker" aria-haspopup="menu" testId="choose":
          text "Choose"
        column id="picker" popover="auto" role="menu":
          for a in ["First", "Second"] key=a:
            button press=pick(a) popovertarget="picker" popovertargetaction="hide" role="menuitemradio" aria-checked=(a == picked) testId=a:
              text a
      text picked
"#;
    let (dir, plan) = compile_ios_plan(source);
    admit_ios_plan(&plan, dir.path(), false).unwrap();
    assert!(product_menus(&plan).unwrap());
    for (from, to) in [
        (
            "        button popovertarget=",
            "        button \"More\" popovertarget=\"picker\"\n        button popovertarget=",
        ),
        ("      row:", "      for n in [1, 2] key=n:"),
        ("\"picker\"", "\"\""),
        ("press=pick(a) ", ""),
        ("action=\"hide\"", "action=\"show\""),
        ("aria-checked=(a == picked) ", ""),
        ("popover=\"auto\"", "popover=\"manual\""),
        (
            "button popovertarget=",
            "button press=pick(\"x\") popovertarget=",
        ),
        ("text a", "text a\n              text a"),
        (
            "      text picked",
            "      column id=\"picker\" popover=\"auto\" role=\"menu\":\n        text \"x\"",
        ),
        ("        column id=", "      row:\n        column id="),
    ] {
        let (dir, plan) = compile_ios_plan(&source.replace(from, to));
        assert!(
            admit_ios_plan(&plan, dir.path(), false).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn uikit_admits_popover_panels_alongside_disjoint_dynamic_template_ids_and_refuses_collisions() {
    // Disjoint template ids (tab panels, per-visit dialogs) cannot shadow constant popover or source ids
    let disjoint = r#"component App:
  state tab = "status"
  state visit = 1
  state prefix = "session-"
  state on = true
  action edit(v: string):
    tab = v
    prefix = v
  action openFromAnchor:
    showPopover("sync-details", source="anchor-status")
  action dismiss:
    on = false
  view:
    main:
      input aria-label="Tab" value=tab input=edit
      column role="tabpanel" id=`panel-${tab}`:
        button id=`trigger-${visit}` "Info" popovertarget="sync-details"
        button id="anchor-status" "Show" press=openFromAnchor
      dialog id=`confirm-${tab}-${visit}` role="alertdialog" aria-label="Confirm":
        text "Proceed?"
        button commandfor=`confirm-${tab}-${visit}` command="close":
          text "OK"
      dialog id=`${prefix}maps-chooser` role="alertdialog" aria-label="Maps":
        text "Choose"
        button commandfor=`${prefix}maps-chooser` command="close":
          text "OK"
      column id=`a-${tab}-b`:
        text "Suffix"
      column id="sync-details" popover="auto":
        text "Sync details"
      column id="a-foo-c" popover="auto":
        text "Suffix-disjoint"
      button "Open C" popovertarget="a-foo-c"
      column id="warn" popover="auto" role="alertdialog":
        text "Warn"
        button press=dismiss popovertarget="warn" popovertargetaction="hide":
          text "Dismiss"
"#;
    let (dir, plan) = compile_ios_plan(disjoint);
    admit_ios_plan(&plan, dir.path(), false).unwrap();

    // Mutually exclusive if/else alertdialog popovers sharing a constant id are admitted alongside disjoint open ids
    let mutex_alerts = r#"component App:
  state tab = "status"
  state alt = false
  action edit(v: string):
    tab = v
  action dismiss:
    alt = !alt
  view:
    main:
      input aria-label="Tab" value=tab input=edit
      row id=`row-${tab}`:
        text "Row"
      if alt:
        column id="warn" popover="auto" role="alertdialog":
          text "Alt"
          button press=dismiss popovertarget="warn" popovertargetaction="hide":
            text "OK"
      else:
        column id="warn" popover="auto" role="alertdialog":
          text "Main"
          button press=dismiss popovertarget="warn" popovertargetaction="hide":
            text "OK"
"#;
    let (dir_m, plan_m) = compile_ios_plan(mutex_alerts);
    admit_ios_plan(&plan_m, dir_m.path(), false).unwrap();

    // Colliding with panel, named source, alert hide, suffix literal, duplicate sibling alerts, or open id must refuse
    let dup_alerts = r#"component App:
  state tab = "status"
  action edit(v: string):
    tab = v
  action dismiss:
    tab = "done"
  view:
    main:
      input aria-label="Tab" value=tab input=edit
      row id=`row-${tab}`:
        text "Row"
      column id="warn" popover="auto" role="alertdialog":
        text "First"
        button press=dismiss popovertarget="warn" popovertargetaction="hide":
          text "OK"
      column id="warn" popover="auto" role="alertdialog":
        text "Second"
        button press=dismiss popovertarget="warn" popovertargetaction="hide":
          text "OK"
"#;
    let renamed_alerts = dup_alerts
        .replacen("id=\"warn\"", "id=\"warn-a\"", 1)
        .replacen("popovertarget=\"warn\"", "popovertarget=\"warn-a\"", 1);
    let (dir_r, plan_r) = compile_ios_plan(&renamed_alerts);
    admit_ios_plan(&plan_r, dir_r.path(), false).unwrap();

    for colliding in [
        disjoint.replace("sync-details", "panel-status"),
        disjoint.replace("sync-details", "confirm-lock-1"),
        disjoint.replace("sync-details", "session-maps-chooser"),
        disjoint.replace("a-foo-c", "a-foo-b"),
        disjoint.replace("anchor-status", "panel-anchor"),
        disjoint
            .replace("id=\"warn\"", "id=\"panel-warn\"")
            .replace("popovertarget=\"warn\"", "popovertarget=\"panel-warn\""),
        disjoint.replace(
            "      column id=\"sync-details\"",
            "      row id=tab:\n        text \"Open\"\n      column id=\"sync-details\"",
        ),
        dup_alerts.to_owned(),
    ] {
        let (dir, plan) = compile_ios_plan(&colliding);
        let errors = admit_ios_plan(&plan, dir.path(), false).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
            "colliding, duplicate, or open dynamic id must be refused: {errors:?}"
        );
    }

    // Repeated component slot and duplicated slot outlet must refuse ambiguous alert targets
    let slot_in_loop = r#"component App:
  state tab = "status"
  action edit(v: string):
    tab = v
  action dismiss:
    tab = "done"
  view:
    main:
      input aria-label="Tab" value=tab input=edit
      row id=`row-${tab}`:
        text "Row"
      for i in [1, 2] key=i:
        Wrapper():
          column id="warn" popover="auto" role="alertdialog":
            text "Warn"
            button press=dismiss popovertarget="warn" popovertargetaction="hide":
              text "OK"
        Wrapper():
          text "Other"

component Wrapper:
  slot
  view:
    column:
      children
"#;
    let (dir_loop, plan_loop) = compile_ios_plan(slot_in_loop);
    fn framed_slot_use(plan: &exact_plan::Plan) -> Option<&exact_plan::ComponentUsesRow> {
        plan.nodes.iter().enumerate().find_map(|(i, n)| {
            let id = exact_plan::NodesId(i as u32);
            let is_warn =
                exact_apple_stamp::popovers::last_prop(plan, &n, exact_schema::PropId::Id)
                    .and_then(|b| exact_apple_stamp::popovers::single_constant_word(plan, &b))
                    .as_deref()
                    == Some("warn");
            if !is_warn {
                return None;
            }
            let (_, arms) = exact_apple_stamp::popovers::node_scope(plan, id)?;
            arms.into_iter().find_map(|arm| {
                plan.component_use_frames
                    .iter()
                    .find(|f| f.slot_arm == Some(arm))
                    .map(|f| plan.component_use(f.use_id))
            })
        })
    }
    let loop_use = framed_slot_use(&plan_loop).expect("expected alert in framed shared slot");
    assert!(
        loop_use.arm.is_some_and(
            |a| plan_loop.region(plan_loop.arm(a).region).kind == exact_plan::RegionKind::Each
        ),
        "expected Each region directly above looped Wrapper call"
    );
    let loop_errs = admit_ios_plan(&plan_loop, dir_loop.path(), false).unwrap_err();
    assert!(
        loop_errs
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "alert inside looped component slot must be refused: {loop_errs:?}"
    );
    let slot_single = r#"component App:
  state tab = "status"
  action edit(v: string):
    tab = v
  action dismiss:
    tab = "done"
  view:
    main:
      input aria-label="Tab" value=tab input=edit
      row id=`row-${tab}`:
        text "Row"
      Wrapper():
        column id="warn" popover="auto" role="alertdialog":
          text "Warn"
          button press=dismiss popovertarget="warn" popovertargetaction="hide":
            text "OK"
      Wrapper():
        text "Other"

component Wrapper:
  slot
  view:
    column:
      children
"#;
    let (dir_single, plan_single) = compile_ios_plan(slot_single);
    assert!(
        framed_slot_use(&plan_single).is_some(),
        "expected framed shared slot outside loop"
    );
    admit_ios_plan(&plan_single, dir_single.path(), false).unwrap();
    let slot_dup_outlet =
        slot_single.replace("      children\n", "      children\n      children\n");
    let (dir_dup_out, plan_dup_out) = compile_ios_plan(&slot_dup_outlet);
    let dup_use = framed_slot_use(&plan_dup_out).expect("expected framed shared slot for dup");
    assert_eq!(
        plan_dup_out
            .component_slots
            .iter()
            .filter(|s| s.def == dup_use.def)
            .count(),
        2
    );
    let dup_out_errs = admit_ios_plan(&plan_dup_out, dir_dup_out.path(), false).unwrap_err();
    assert!(
        dup_out_errs
            .iter()
            .any(|r| r.key.as_deref() == Some("host.ios.unpresented-popover")),
        "alert inside duplicated slot outlet must be refused: {dup_out_errs:?}"
    );
}
