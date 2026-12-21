use super::*;

#[test]
fn plain_dialog_header_selects_the_row_solver_only_on_uikit() {
    let src = r#"component App:
  view:
    main:
      dialog id="sheet":
        header:
          text "Title" role="heading"
"#;
    let plan = contract::compile(src).unwrap();
    let links = emit_uikit(&plan, false, false, true, false).unwrap();
    assert!(links.contains(".with_sheet_headers()"));
    assert!(links.contains("driver_rows_without_inline"));
    assert!(links.contains("styles: Some("));
    let mut missing = crate::dynamic(StyleColumn::Ios);
    missing.product = Some(&exact_core_plan::Product {
        flex: false,
        grid: false,
        buttons: false,
        bound_edges: &[],
    });
    assert_eq!(
        missing
            .admit(&plan)
            .unwrap()
            .missing
            .get("layout.solver.flex"),
        Some(&1)
    );
    let appkit = emit_appkit(&plan, false, false, true, false).unwrap();
    assert!(!appkit.contains(".with_sheet_headers()"));
    assert!(appkit.contains("driver_block_without_inline"));
    for custom in [
        src.replace("header:", "header padding=0:"),
        src.replace(" role=", " font-size=20 role="),
        src.replace("heading", "note"),
        src.replace("header:", "text \"First\"\n        header:"),
        format!("{src}          if true:\n            text \"More\"\n"),
    ] {
        let plan = contract::compile(&custom).unwrap();
        let links = emit_uikit(&plan, false, false, true, false).unwrap();
        assert!(!links.contains(".with_sheet_headers()"), "{custom}");
        assert!(links.contains("driver_block_without_inline"), "{custom}");
    }
}

#[test]
fn wide_gamut_paint_bakes_both_appearances_on_apple_hosts() {
    let src = r#"component App:
  state on = false
  action toggle:
    on = !on
  view:
    button(
      press=toggle, appearance="none", aria-label="Toggle", width=80, height=80,
      background-color="light-dark(color(display-p3 0 1 0), oklch(0.7 0.1 200 / 50%))",
      border="1px solid color(display-p3 1 0 0)"
    ):
      :active:
        background-color="color(display-p3 0 0 1)"
"#;
    let plan = contract::compile(src).unwrap();
    admit_ios(&plan, false).unwrap();
    assert!(!crate::plan_uses_colour_roles(&plan));
    let background = [0x00ff_00ff_u32, 0x40b1_b780];
    let pressed = [0x0000_ffff_u32; 2];
    let border = [0xff00_00ff_u32; 2];
    for emit in [emit_uikit, emit_appkit] {
        let links = emit(&plan, false, false, true, false).unwrap();
        assert!(!links.contains("parse_scalar_open"));
        assert!(links.contains(&format!("PaintOp::background({background:?})")));
        assert!(links.contains(&format!("PaintOp::press_background_color({pressed:?})")));
        for side in 0..4 {
            assert!(links.contains(&format!("PaintOp::border({side}, {border:?})")));
        }
    }
}

#[test]
fn capped_bodies_check_jump_targets_after_selecting_the_handlers() {
    let mut code = exact_plan::asm::Asm::new();
    let start = code.label();
    code.place(start).jump(start);
    let wire = code.finish();
    let bodies = BTreeSet::from([exact_plan::CodeSlice::borrowed(&wire)]);
    let err = capped_bodies(&mut String::new(), bodies).unwrap_err();
    assert!(err.contains("backward jump"), "{err}");
}

fn android_targets() -> [NativeTarget; 2] {
    [AdmissionHost::AndroidCanvas, AdmissionHost::AndroidHybrid].map(|host| NativeTarget {
        host,
        scene_admission: None,
    })
}

#[test]
fn android_links_both_colours_of_a_grouped_button_with_bound_disabled() {
    let plan = contract::compile(
        r#"component App
  state busy = false
  state shown = true
  action go:
    busy = !busy
  view:
    column:
      list(listStyle="inset-grouped"):
        section:
          button((busy ? "Saving…" : "Save"), press=go, disabled=busy)
      if shown:
        list(listStyle="inset-grouped"):
          section:
            button("Delete", press=go, destructive=true, disabled=(busy == true))
"#,
    )
    .unwrap();
    let colour = plan
        .bindings
        .iter()
        .find(|b| {
            b.kind == exact_plan::BindingKind::Style
                && b.id == exact_kernel_style::StyleId::TextColor as u16
        })
        .unwrap();
    for target in android_targets() {
        let (links, _) = emit_for(&plan, false, false, false, Some(target), false, false).unwrap();
        for (name, role) in [
            ("-exact-tertiary-label", "-exact-tertiary-label"),
            ("-exact-grouped-action-color", "AccentColor"),
            ("-exact-grouped-destructive-color", "-exact-system-red"),
        ] {
            let expected =
                crate::parse_style(&plan, &colour, &exact_plan::Value::str(role)).unwrap();
            let arm = format!("Some({name:?}) => Some({expected:?})");
            assert!(links.contains(&arm), "{arm}");
        }
        assert!(!links.contains("parse_scalar_open"));
    }
}

#[test]
fn android_links_refuse_range_inputs_even_without_explicit_bounds() {
    let plan = contract::compile(
        r#"component App:
  view:
    input type="range" aria-label="Level"
"#,
    )
    .unwrap();
    for host in [AdmissionHost::AndroidCanvas, AdmissionHost::AndroidHybrid] {
        let target = NativeTarget {
            host,
            scene_admission: None,
        };
        let error = emit_for(&plan, false, false, false, Some(target), false, false)
            .expect_err("Android has no range presenter");
        assert!(
            error.contains("range") && error.contains("button"),
            "{error}"
        );
    }
}

#[test]
fn android_links_refuse_missing_canvas_effects() {
    for (style, reason) in [
        (r#"transition="translate -exact-spring()""#, "translate"),
        (r#"transition="all 1s, translate 0s, rotate 0s""#, "opacity"),
        (r#"transition="all 1s, translate 0s, opacity 0s""#, "rotate"),
        (r#"transition=(on ? "opacity 2s" : "none")"#, "opacity"),
        ("transition=timing", "literal"),
        (r#"border-right-style="dashed""#, "solid"),
    ] {
        let plan = contract::compile(&format!(
            r#"component App:
  state on = false
  state timing = "none"
  action update(value: string):
    timing = value
  view:
    view {style}
"#
        ))
        .unwrap();
        for target in android_targets() {
            let message = require_presenters(&plan, Some(target)).expect_err(style);
            assert!(message.contains(reason), "{style} received {message}");
        }
    }
}

fn feedback_plan(fixture: &str) -> Plan {
    contract::compile(&format!(
        r#"keyframes breathe:
  0%, 100% opacity=1
  50% opacity=0.4

component App:
  state count = 0
  action reload:
    count = count + 1
  view:
    column:
      {fixture}
"#
    ))
    .unwrap()
}

#[test]
fn links_without_a_refresh_presenter_refuse_either_attribute_and_suggest_a_button() {
    for owner in [
        "scroll height=120 refresh=reload",
        "list height=120 refreshing=false",
    ] {
        let plan = feedback_plan(owner);
        let [canvas, hybrid] = android_targets();
        for target in [Some(canvas), Some(hybrid), None] {
            let error =
                emit_for(&plan, false, false, false, target, false, false).expect_err(owner);
            if target.is_none() {
                assert!(error.contains("Table::Refresh"), "{error}");
            }
            assert!(
                error.contains("Remove `refresh` and `refreshing`") && error.contains("button"),
                "{error}"
            );
        }
    }
}

#[test]
fn android_product_requires_closed_keyframe_choices() {
    let open = feedback_plan(r#"text "Pulse" animation=`breathe 1s ${count}ms`"#);
    let closed = feedback_plan(r#"text "Pulse" animation=(count == 0 ? "none" : "breathe 1s")"#);
    for target in android_targets() {
        let emit = |plan| emit_for(plan, false, false, false, Some(target), false, false);
        assert!(emit(&open)
            .is_err_and(|error| error.contains("animation") && error.contains("literal")));
        let (links, _) = emit(&closed).unwrap();
        assert!(!links.contains("AnimEntry"));
        assert!(links.contains("EmptyAnim"));
    }
}

#[test]
fn android_links_press_feedback_and_omits_unplayed_keyframe_tracks() {
    for (fixture, refusal) in [
        (
            r#"button "Press" press=reload -exact-press-opacity=0.5"#,
            "Table::PressFeedback",
        ),
        (
            r#"button appearance="none" press=reload:
        :active:
          scale=0.97
        text "Press""#,
            "Table::PressFeedback",
        ),
        (
            r#"text "Pulse" animation="breathe 1s infinite""#,
            "Table::KeyframeAnim",
        ),
        (
            r#"text "Exit" -exact-exit-animation="breathe 1s""#,
            "Table::KeyframeAnim",
        ),
    ] {
        let plan = feedback_plan(fixture);
        for target in android_targets() {
            let (links, _) =
                emit_for(&plan, false, false, false, Some(target), false, false).unwrap();
            assert!(!links.contains("AnimEntry"), "{fixture}");
        }
        let refused = require_presenters(&plan, None).unwrap_err();
        assert!(refused.contains(refusal), "{fixture}: {refused}");
        if refusal == "Table::KeyframeAnim" {
            let links = emit_uikit(&plan, false, false, true, false).unwrap();
            assert!(links.contains("AnimEntry"), "{fixture}");
        }
    }
}

#[test]
fn android_placement_keeps_the_screen_and_clipboard_providers() {
    let plan = contract::compile(
        r#"component App:
  action copy:
    copyText("hi")
  view:
    column wakelock="screen"
      button "Copy" press=copy
"#,
    )
    .unwrap();
    assert_eq!(
        provider_mask(AdmissionHost::AndroidCanvas, &plan),
        exact_core_plan::WAKELOCK | exact_core_plan::CLIPBOARD_WRITER
    );
    // A build without screen support must refuse the same plan on both targets.
    let [canvas, hybrid] = android_targets()
        .map(|target| emit_for(&plan, false, false, false, Some(target), false, false));
    assert_eq!(canvas, hybrid);
}

#[test]
fn runtime_translations_select_the_place_without_a_data_source() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (file, localized) in [
        ("semantics/corpus/localized/texts.contract", true),
        ("apps/hello/app.contract", false),
    ] {
        let plan = contract::compile_path(&root.join(file)).unwrap();
        let links = emit_uikit(&plan, false, false, true, false).unwrap();
        assert_eq!(links.contains("calls::t,"), localized);
        assert!(links.contains("data: None,"));
        assert_eq!(exact_origin_state::time::reads_wall_clock(&plan), localized);
    }
}

#[test]
fn android_product_checks_paint_before_mounting() {
    let source = r#"component App:
  state open = false
  state n = 5
  state width = "1px"
  state level = "auto"
  state paint = "none"
  action show:
    width = `0.${n}px`
    level = `${n}`
    paint = `linear-gradient(${n}deg, red, blue)`
    n = n + 1
    open = true
  view:
    main opacity=(1 - n / 100):
      button "Show" press=show
      if open:
        view background-image=(open ? "linear-gradient(red, blue)" : "none")
        view z-index=level border-width=width
        view z-index=`-${n}` border-left-width=`${n}.5px`
      for item, i in [1, 2] key=item:
        view z-index=item border-bottom-width=`${item}px`
        view z-index=(1 - i) border-top-width=(n / 2)
      Tile(size=`0.${n}px`, order=(n + 2))
component Tile(size: string, order: number):
  view:
    view border-right-width=size z-index=order
"#;
    let plan = contract::compile(source).unwrap();
    let seeds = [
        (r#""linear-gradient(red, blue)""#, "paint"),
        ("width = `0.${n}px`", "width = `0.${n}`"),
        ("width = `0.${n}px`", "width = `0.${n}rem`"),
        ("width = `0.${n}px`", r#"width = "1rem""#),
        ("size=`0.${n}px`", "size=`0.${n}`"),
        ("level = `${n}`", "level = `0.${n}`"),
        ("order=(n + 2)", "order=(n / 2)"),
        ("order=(n + 2)", "order=(n + 2147483647)"),
        ("z-index=`-${n}`", "z-index=`214748365${n}`"),
        ("n = n + 1", "n = n / 2"),
        ("[1, 2] key=item", "[1, 2.5] key=item"),
        ("(1 - i)", "`0.${i}`"),
    ];
    for target in android_targets() {
        let emit = |p: &Plan| emit_for(p, false, false, false, Some(target), false, false);
        emit(&plan).unwrap();
        for (from, to) in seeds {
            let changed = contract::compile(&source.replace(from, to)).unwrap();
            assert!(emit(&changed).is_err(), "{to}");
        }
    }
}
