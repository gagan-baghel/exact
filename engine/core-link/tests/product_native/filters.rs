#[test]
fn uikit_blurs_standalone_text_and_refuses_other_filter_surfaces() {
    let source = "component App:\n  state active = true\n  view:\n    text \"a\" filter=(active ? \"blur(2px)\" : \"none\")\n";
    let emit = |src: &str| {
        exact_core_link::emit_uikit(&contract::compile(src).unwrap(), false, false, true, false)
    };
    let plan = contract::compile(source).unwrap();
    assert!(exact_core_link::plan_uses_foreground_blur(&plan));
    for quiet in [
        r#""none""#,
        r#""blur(0px)""#,
        r#"(active ? "none" : "blur(0px)")"#,
    ] {
        let quiet = contract::compile(&source.replace(r#"(active ? "blur(2px)" : "none")"#, quiet))
            .unwrap();
        assert!(!exact_core_link::plan_uses_foreground_blur(&quiet));
        exact_core_link::emit_uikit(&quiet, false, false, false, false).unwrap();
    }
    assert!(emit(source).unwrap().contains("PaintOp::foreground_blur("));
    for transform in [
        r#"rotate="90deg""#,
        r#"scale=1.4"#,
        r#"translate="12px 4px""#,
        r#"scale=1.4 transform-origin="left top""#,
        r#"translate="12px 4px" transition="translate 200ms linear""#,
        r#"-exact-layout-transition="250ms ease-in-out""#,
    ] {
        let transformed = source.replace(" filter=", &format!(" {transform} filter="));
        assert!(
            emit(&transformed)
                .unwrap_or_else(|e| panic!("{transform}: {e}"))
                .contains("PaintOp::foreground_blur("),
            "{transform}"
        );
    }
    for refused in [
        source.replace("blur(2px)", "brightness(2)"),
        source.replace("blur(2px)", "blur(65px)"),
        source.replace("text \"a\"", "column"),
        source.replace("text \"a\"", "text \"a\" background-color=\"#ff0000\""),
    ] {
        assert!(emit(&refused).is_err(), "{refused}");
    }
    assert!(exact_core_link::emit_appkit(
        &contract::compile(source).unwrap(),
        false,
        false,
        true,
        false
    )
    .is_err());
}

#[test]
fn blur_guards_choose_only_supported_filter_literals() {
    let source = r#"component App:
  state query = " "
  view:
    text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(64px)")
"#;
    let emit = |src: &str| {
        let plan = contract::compile(src).unwrap();
        exact_core_link::emit_uikit(&plan, false, false, true, false)
    };
    for guard in [
        "query.isEmpty()",
        r#"query.trim() == """#,
        "query.trim().isEmpty()",
    ] {
        let links = emit(&source.replace("query.trim().isEmpty()", guard)).unwrap();
        assert_eq!(links.matches("PaintOp::foreground_blur(").count(), 2);
    }
    for refused in [
        source.replace(r#""blur(64px)""#, "query.trim()"),
        source.replace("query.trim().isEmpty()", r#"query.includes("a")"#),
        source.replace("blur(64px)", "blur(65px)"),
        source.replace("blur(64px)", "brightness(2)"),
        source
            .replace("query.trim().isEmpty()", "1 + 1 == 2")
            .replace("blur(64px)", "none"),
    ] {
        assert!(emit(&refused).is_err(), "{refused}");
    }
    for value in ["none", "blur(0px)", "blur(64px)"] {
        let same = source.replace("blur(64px)", value).replace("none", value);
        assert_eq!(
            emit(&same)
                .unwrap()
                .matches("PaintOp::foreground_blur(")
                .count(),
            1
        );
    }
    let derived = source
        .replace(
            "  view:",
            r#"  derive effect = query.trim().isEmpty() ? "none" : "none"
  view:"#,
        )
        .replace(
            r#"query.trim().isEmpty() ? "none" : "blur(64px)""#,
            r#"query == "" ? effect : "none""#,
        );
    assert!(emit(&derived).unwrap().contains("style_in_scope"));
}

#[test]
fn an_unrelated_display_condition_does_not_select_a_filter_reader() {
    let source = r#"component App:
  state query = " "
  view:
    column display=(query.trim().isEmpty() ? "flex" : "none"):
      text "Lake" filter=(query == " " ? "none" : "blur(4px)")
"#;
    let emit = |src: &str| {
        let plan = contract::compile(src).unwrap();
        exact_core_link::emit_uikit(&plan, false, false, true, false)
    };
    let links = emit(source).unwrap();
    assert!(links.contains("display_in_scope::<false>"));
    assert!(!links.contains("style_in_scope"));
    let calls = source.replace(r#"query == " ""#, "query.trim().isEmpty()");
    let both = emit(&calls).unwrap();
    assert!(both.contains("style_in_scope::<false, true>"));
    let equal = source
        .replace(r#"query == " ""#, "1 + 1 == 2")
        .replace("blur(4px)", "none");
    assert!(emit(&equal).is_err());
}

#[test]
fn a_blur_guard_reads_a_component_slot_only_with_its_frame_reader() {
    use exact_core_plan::{style_in_scope, StyleColumn, StyleUnit};
    use exact_plan::{Code, Opcode, Plan};

    let plan = contract::compile_at_tier(
        r#"component App:
  view:
    column:
      Panel()
      Panel()
component Panel:
  state query = "Lake"
  view:
    text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(4px)")
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    assert!(plan.slots[0].owner.is_some());
    let generated = exact_core_link::emit_uikit(&plan, false, false, true, false).unwrap();
    assert!(generated.contains("style_in_scope::<true, false>"));
    let mut links = exact_core_link::dynamic(StyleColumn::Ios);
    links.native = Some(&exact_core_plan::native_tables::NativeTables::UIKIT_TEST);
    assert!(links.admit(&plan).unwrap().missing.is_empty());
    // Neither caller supplies a list item for the local query's initializer.
    let mut orphan = plan.clone();
    let init = [Opcode::LoadItem as u8, 0, 0, Opcode::Return as u8];
    orphan.slots[0].init = Code {
        offset: orphan.code.len() as u32,
        len: init.len() as u32,
    };
    orphan.code.to_mut().extend_from_slice(&init);
    let orphan = Plan::decode(&orphan.encode()).unwrap();
    let refusal = exact_core_plan::boot_selected(&orphan, 7, Default::default(), "/", 0., links)
        .err()
        .unwrap();
    assert!(refusal.contains("style-binding.computed"), "{refusal}");
    assert!(exact_core_link::emit_uikit(&orphan, false, false, true, false).is_err());

    const NO_FRAMES: StyleUnit = StyleUnit {
        display_scope: Some(style_in_scope::<false, false>),
        ..*exact_core_link::dynamic(StyleColumn::Ios).styles.unwrap()
    };
    links.styles = Some(&NO_FRAMES);
    let gaps = links.admit(&plan).unwrap().missing;
    assert_eq!(gaps.get("style-binding.computed"), Some(&1), "{gaps:?}");
}

#[test]
fn dynamic_sessions_can_evaluate_blur_conditions_outside_the_text_reader() {
    use exact_core_plan::{native_tables::NativeTables, StyleColumn};

    for guard in [
        r#"query.includes("a")"#,
        "names.isEmpty()",
        r#"["Lake"].isEmpty()"#,
        "query.trim().isEmpty() && 1 + 2 == 3",
    ] {
        let plan = contract::compile(&format!(
            r#"component App:
  state names: string[] = []
  state query = " "
  view:
    text "Lake" filter=({guard} ? "none" : "blur(2px)")
"#
        ))
        .unwrap();
        for mut links in [
            exact_core_link::dynamic(StyleColumn::Ios),
            exact_core_link::dynamic_images(StyleColumn::Ios),
            exact_core_link::development(&plan, StyleColumn::Ios, false),
            exact_core_link::development(&plan, StyleColumn::Web, false),
        ] {
            links.native = Some(&NativeTables::UIKIT_TEST);
            exact_core_plan::boot_selected(&plan, 7, Default::default(), "/", 0., links)
                .unwrap_or_else(|e| panic!("{guard}: {e}"));
        }
        let product = exact_core_link::emit_uikit(&plan, false, false, true, false);
        assert!(product.is_err(), "{guard}");
    }
}

#[test]
fn foreground_blur_preserves_passive_label_styles() {
    let emit = |styles: &str| {
        let source = format!(
            r#"component App:
  view:
    text "Meal" {styles} filter="blur(2px)"
"#
        );
        let plan = contract::compile(&source).unwrap();
        exact_core_link::emit_uikit(&plan, false, false, true, false)
    };
    assert!(emit(r#"user-select="none" outline-style="none""#)
        .unwrap()
        .contains("PaintOp::foreground_blur("));
    assert!(emit(r#"user-select="text""#)
        .unwrap_err()
        .contains("value.style.filter"));
}
