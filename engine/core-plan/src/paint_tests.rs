use super::*;
use crate::{paint::Reader, vocab::StyleId};
use exact_core::{style_ir::literal::Literal, CoreSession};

fn plan(source: &str) -> Plan {
    Plan::decode(&contract::compile(source).unwrap().encode()).unwrap()
}

fn rows(p: &Plan) -> Option<paint::PaintRows> {
    let unit = DYNAMIC.styles.unwrap();
    (unit.paint.unwrap().prepare)(p, unit.parse, unit.metric, DYNAMIC.style_column)
}

fn reader<'a>(plan: &'a Plan, paint: &'a paint::PaintRows, core: &'a CoreSession) -> Reader<'a> {
    Reader {
        plan,
        windows: None,
        paint: Some(paint),
        core,
    }
}

#[test]
fn foreground_blur_checks_both_choices_with_the_selected_guard_reader() {
    let source = r#"component App:
  state query = " "
  view:
    text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
"#;
    let guarded = plan(source);
    let plain = plan(&source.replace("query.trim().isEmpty()", r#"query == " ""#));
    assert_eq!(guard_calls(&plain), 0);
    assert_eq!(guard_calls(&guarded), GUARD_CALLS);
    let preview = plan(&source.replace("query.trim().isEmpty()", r#"query.includes("x")"#));
    assert_eq!(guard_calls(&preview), 0);
    let decorated = plan(&source.replace(" filter=", r##" background-color="#ff0000" filter="##));
    let gap: Counts = [("style-binding.computed".into(), 1)].into();
    let invalid =
        ["blur(65px)", "brightness(2)"].map(|bad| plan(&source.replace("blur(2px)", bad)));
    let regional = plan(
        &source
            .replace("    text", "    column:\n      if true:\n        text")
            .replace("blur(2px)", "blur(65px)"),
    );
    for controls in [0, CONTROLS] {
        let mut links = DYNAMIC.in_column(StyleColumn::Ios);
        links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
        links.property_mask |= controls;
        assert!(links.admit(&guarded).unwrap().missing.is_empty());
        assert!(links.admit(&preview).unwrap().missing.is_empty());
        let projection = links.admit(&decorated).unwrap().missing;
        assert_eq!(projection.get("value.style.filter"), Some(&1));
        for p in [&guarded, &plain] {
            let missing = links
                .admit_linked::<true, { !MOUNTED_STYLE }>(p)
                .unwrap()
                .missing;
            assert_eq!(missing, gap);
        }
        let without = |p| {
            links
                .admit_linked::<true, { !GUARD_CALLS }>(p)
                .unwrap()
                .missing
        };
        for p in &invalid {
            assert_eq!(links.admit(p).unwrap().missing, gap);
            assert_eq!(without(p), gap);
        }
        assert_eq!(links.admit(&regional).unwrap().missing, gap);
        assert_eq!(without(&regional), gap);
        let other = links.admit_appkit(&regional).unwrap().missing;
        assert_eq!(other.get("regions.style-binding.computed"), Some(&1));
        assert_eq!(without(&guarded), gap);
        assert!(without(&plain).is_empty());
        links.property_mask &= !GUARD_CALLS;
        assert_eq!(links.admit(&guarded).unwrap().missing, gap);
        assert!(links.admit(&plain).unwrap().missing.is_empty());
    }
}

#[test]
fn generated_product_rechecks_an_arm_owned_view_let() {
    let plan = plan(
        r#"component App:
  state show = true
  state query = " "
  view:
    column:
      if show:
        let cleaned = query.trim()
        text "Lake" filter=(cleaned.isEmpty() ? "none" : "blur(2px)")
"#,
    );
    let generated = exact_core_link::emit_uikit(&plan, false, false, true, false).unwrap();
    assert!(generated.contains("style_in_scope::<false, false>"));
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    links.styles = Some(
        &const {
            StyleUnit {
                display_scope: Some(style_in_scope::<false, false>),
                ..*DYNAMIC.styles.unwrap()
            }
        },
    );
    assert!(links.admit(&plan).unwrap().missing.is_empty());
}

#[test]
fn open_opacity_does_not_let_a_product_read_an_open_filter() {
    let source = r#"component App:
  state query = "Lake"
  state x = 1
  view:
    column:
      text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
      text (query.trim()) opacity=(x / 2)
"#;
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    let open = plan(&source.replace(
        r#"query.trim().isEmpty() ? "none" : "blur(2px)""#,
        "query.trim()",
    ));
    assert!(links.admit(&open).unwrap().missing.is_empty());
    links.product = Some(&Product {
        flex: true,
        grid: false,
        buttons: false,
        bound_edges: &[],
    });
    let valid = links.admit(&plan(source)).unwrap().missing;
    assert!(valid.is_empty(), "{valid:?}");
    let missing = links.admit(&open).unwrap().missing;
    assert_eq!(
        missing.get("style-binding.computed"),
        Some(&1),
        "{missing:?}"
    );
}

#[test]
fn foreground_blur_checks_inputs_where_the_condition_runs() {
    let choice = r#"(query.trim().isEmpty() ? "none" : "blur(4px)")"#;
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    let check = |p: &Plan, valid| {
        let decoded = Plan::decode(&p.encode()).unwrap();
        let gaps = links.admit(&decoded).unwrap().missing;
        if valid {
            assert!(gaps.is_empty(), "{gaps:?}");
            boot_selected(
                &decoded,
                1,
                Constraints::new(320 * 64, 640 * 64),
                "/",
                0.,
                links,
            )
            .unwrap();
        } else {
            assert_eq!(gaps, [("style-binding.computed".into(), 1)].into());
        }
    };
    for (derive, value) in [
        (String::new(), choice),
        (format!("derive effect = {choice}"), "effect"),
    ] {
        let p = plan(&format!(
            r#"component App:
  state flag = true
  state query = " "
  {derive}
  view:
    column:
      text "Lake" filter={value}
      if flag:
        text "Peak"
"#
        ));
        check(&p, true);
        let mut scoped = p.clone();
        scoped.slots[1].owner = p.regions[0].arms.iter().next();
        check(&scoped, false);
        let mut wrong = p.clone();
        let b = p
            .bindings
            .iter()
            .find(|b| b.is_style(StyleId::Filter))
            .unwrap();
        let expr = code::value_expr(&p, &b).unwrap();
        assert_eq!(p.code(expr)[..2], [Opcode::LoadSlot as u8, 1]);
        wrong.code.to_mut()[expr.offset as usize + 1] = 0;
        check(&wrong, false);
        let mut late = p;
        late.slots[1].late = true;
        check(&late, derive.is_empty());
    }
}

#[test]
fn a_hidden_row_needs_its_list_in_scope_before_blur_can_read_an_item() {
    let mut p = contract::compile_at_tier(
        r#"component App:
  state shown = false
  state raw: string[] = ["Lake"]
  derive labels = raw
  view:
    column:
      Panel()
      Panel()
      if shown:
        for name in labels key=name:
          text name filter=(name.trim().isEmpty() ? "none" : "blur(2px)")
component Panel:
  state active = true
  view:
    text "Panel"
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    links.property_mask |= COMPONENTS;
    assert!(links.admit(&p).unwrap().missing.is_empty());
    assert_eq!(p.derives.len(), 1);
    p.derives[0].owner = Some(p.component_defs[0].arm);
    p.derives[0].unsettled = true;
    let decoded = Plan::decode(&p.encode()).unwrap();
    let missing = links.admit(&decoded).unwrap().missing;
    assert_eq!(
        missing.get("style-binding.computed"),
        Some(&1),
        "{missing:?}"
    );
}

#[test]
fn foreground_blur_keeps_an_outer_item_scope_through_a_nested_if() {
    let p = contract::compile(
        r#"component App:
  state shown = true
  state raw: string[] = ["Lake"]
  view:
    column:
      for name in raw key=name:
        let cleaned = name.trim()
        if shown:
          text name filter=(cleaned.isEmpty() ? "none" : "blur(2px)")
"#,
    )
    .unwrap();
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    let missing = links.admit(&p).unwrap().missing;
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn foreground_blur_checks_each_callers_text_argument() {
    let mut links = DYNAMIC.in_column(StyleColumn::Ios);
    links.property_mask |= COMPONENTS;
    links.native = Some(&native_tables::NativeTables::UIKIT_TEST);
    let check = |p: &Plan| {
        let decoded = Plan::decode(&p.encode()).unwrap();
        links.admit(&decoded).unwrap().missing
    };
    let gap: Counts = [("style-binding.computed".into(), 1)].into();
    let check_callers = |[first, second]: [&str; 2], local: &str, filter: &str| {
        let p = contract::compile_at_tier(
            &format!(
                r#"component App:
  state term = "Lake"
  state active = false
  view:
    column:
      Panel(seed={first})
      if active:
        Panel(seed={second})
component Panel(seed: string):
  {local}
  view:
    text "Lake" filter={filter}
"#
            ),
            contract::ComponentTier::Frames,
        )
        .unwrap();
        assert_eq!(p.component_uses.len(), 2);
        assert_eq!(check(&p), Counts::new(), "{local}");
        for caller in &p.component_uses {
            let mut wrong = p.clone();
            wrong.args[caller.args.start as usize].expr = p.slots[1].init;
            assert_eq!(check(&wrong), gap, "{local}");
        }
        let mut scoped = p;
        scoped.slots[0].owner = Some(scoped.component_defs[0].arm);
        assert_eq!(check(&scoped), gap);
    };
    for calls in [[r#"" ""#, "term"], ["term", r#"" ""#]] {
        let choice = r#"(seed.trim().isEmpty() ? "none" : "blur(2px)")"#;
        check_callers(calls, "", choice);
        check_callers(
            calls,
            "state query = seed",
            &choice.replace("seed", "query"),
        );
        check_callers(
            calls,
            "derive clean = seed.trim()",
            &choice.replace("seed.trim()", "clean"),
        );
        check_callers(calls, &format!("derive effect = {choice}"), "effect");
    }
}

#[test]
fn preview_keeps_column_rotations_in_paint() {
    use native_tables::NativeTables;
    const PREVIEW: NativeTables = {
        let mut tables = NativeTables::PREVIEW;
        tables.host = Some(AdmissionHost::Portable);
        tables
    };
    let preview = Links {
        native: Some(&PREVIEW),
        ..DYNAMIC
    };
    let p = plan(
        r#"component App:
  view:
    column rotate=0 testId="flat":
      column rotate="30deg" testId="turned":
        text "Hello" testId="hello"
"#,
    );
    let bounds = Constraints::new(320 * 64, 640 * 64);
    let session = boot_selected(&p, 1, bounds, "/", 0., preview).unwrap();
    assert!(session.target("hello").is_some());
    for (name, degrees) in [("flat", 0.), ("turned", 30.)] {
        let id = session.target(name).unwrap();
        let declaration = session.node_site(id).unwrap().0;
        let row = session.reader().get(id).unwrap();
        let paint = session
            .style_reader()
            .paint(declaration, &row, [0.; 2])
            .unwrap();
        let Some(paint::Rotation::Axis(axis, angle)) = paint.rotation else {
            panic!("{name} lost its rotation");
        };
        assert_eq!((axis, angle), ([0., 0., 1.], degrees));
    }
    let ordinary = DYNAMIC
        .admit_on(AdmissionHost::Portable, &p, |_, _| {})
        .unwrap();
    assert_eq!(ordinary.missing["style.rotate"], 2);

    for attr in ["rotate=angle", r#"gesture="pan" rotate="x 30deg""#] {
        let p = plan(&format!(
            "component App:\n  state angle = 0\n  view:\n    column {attr}\n"
        ));
        let report = preview.admit(&p).unwrap();
        assert!(report.missing.contains_key("value.style.rotate"), "{attr}");
    }
}

#[test]
fn paint_rows_isolate_choices_and_empty_declarations() {
    let p = plan(&format!(
        "component App\n  state dim = false\n  view\n    view\n      view scale=1.5 opacity=(dim ? 0.25 : 1)\n{}      view opacity=(dim ? 0.5 : 1)\n",
        "      view\n".repeat(64)
    ));
    let paint = rows(&p).unwrap();
    let mut core = CoreSession::new(1);
    let field = StyleId::Opacity as u16;
    let sites = core
        .turn(|turn| {
            let a = turn.create_text("a")?;
            let b = turn.create_text("b")?;
            turn.set_style_choice(a, field, 0)?;
            turn.set_style_choice(b, field, 2)?;
            Ok([a, b])
        })
        .unwrap();
    let [a, b] = sites.map(|site| core.reader().get(site).unwrap());
    let read = reader(&p, &paint, &core);
    let first = read.paint(1, &a, [0.; 2]).unwrap();
    assert_eq!((first.scale, first.opacity), (Some(1.5), Some(0.25)));
    assert_eq!(read.paint(66, &a, [0.; 2]).unwrap().opacity, Some(0.5));
    assert_eq!(read.paint(1, &b, [0.; 2]).unwrap().opacity, None);
    for id in [0, 2, 65, 130, u32::MAX] {
        assert!(read.paint(id, &a, [0.; 2]).is_none());
    }
    assert!(rows(&plan("component App\n  view\n    view\n")).is_none());
}

#[test]
fn paint_rows_resolve_regional_choices_and_root_relative_corners() {
    let p = plan(
        r#"component App
  state shown = true
  view
    view
      if shown
        view border-radius="1rem" opacity=(shown ? 0.75 : 1)
"#,
    );
    let paint = rows(&p).unwrap();
    let id = p.nodes.iter().position(|n| n.arm.is_some()).unwrap() as u32;
    let field = StyleId::Opacity as u16;
    let index = paint
        .regional_choice(&p, id, field, Literal::Number(0.75))
        .unwrap();
    assert_eq!(
        paint.regional_choice(&p, id, field, Literal::Number(0.5)),
        None
    );
    assert!(paint.reads_body(&p, id));
    let mut core = CoreSession::new(1);
    let site = core
        .turn(|turn| {
            let site = turn.create_text("")?;
            turn.set_style_choice(site, field, index)?;
            Ok(site)
        })
        .unwrap();
    let node = core.reader().get(site).unwrap();
    let result = reader(&p, &paint, &core).paint(id, &node, [0.; 2]).unwrap();
    assert_eq!(result.opacity, Some(0.75));
    assert_eq!(result.corners, [[core.body_font().points(); 2]; 4]);
}

#[test]
fn paint_rows_read_dynamic_and_inline_values_from_the_mount() {
    let p = plan(
        r#"component App
  state x = 1
  state offset = "1px 2px"
  view
    view opacity=(x / 2) translate=(x == 1 ? "0px 0px" : offset)
"#,
    );
    let paint = rows(&p).unwrap();
    let mut core = CoreSession::new(1);
    let site = core
        .turn(|turn| {
            let site = turn.create_text("")?;
            for (field, value) in [
                (StyleId::Opacity, Value::Number(0.375)),
                (StyleId::Translate, Value::str("3px 5px")),
            ] {
                paint.publish_host_style(&p, 0, field as u16, &value, turn, site)?;
            }
            Ok(site)
        })
        .unwrap();
    let node = core.reader().get(site).unwrap();
    let result = reader(&p, &paint, &core).paint(0, &node, [0.; 2]).unwrap();
    assert_eq!(result.opacity, Some(0.375));
    assert_eq!(result.translate, Some([3., 5.]));
}

#[test]
fn paint_rows_keep_the_last_operand_for_each_field() {
    let mut p = plan("component App\n  view\n    view opacity=0.25 scale=0.75\n");
    for binding in p.bindings.to_mut() {
        binding.id = StyleId::Opacity as u16;
    }
    let unit = DYNAMIC.styles.unwrap();
    let paint = (paint::FIXED.prepare)(&p, unit.parse, None, None).unwrap();
    let mut core = CoreSession::new(1);
    let site = core.turn(|turn| turn.create_text("")).unwrap();
    let node = core.reader().get(site).unwrap();
    let result = reader(&p, &paint, &core).paint(0, &node, [0.; 2]).unwrap();
    assert_eq!(result.opacity, Some(0.75));
    assert_eq!(result.scale, None);
}

#[test]
fn keyed_width_uses_the_last_binding_on_its_declaration() {
    use exact_core::style_ir::{StylePropId, StyleValue};
    use exact_plan::BindingKind;

    for (fields, dynamic) in [
        ("width=raw height=10", false),
        ("width=10 height=raw", true),
    ] {
        let mut p = plan(&format!(
            "component App\n  state raw = \"50%\"\n  view\n    column\n      for id in [1] key=id\n        row {fields}\n"
        ));
        // Give the two authored dimensions the same property after the authoring check.
        let (id, key) = p
            .nodes
            .iter()
            .enumerate()
            .find_map(|(id, node)| {
                let key = node.bindings.iter().find(|&key| {
                    let b = p.binding(key);
                    b.kind == BindingKind::Style && b.id == StyleId::Height as u16
                })?;
                Some((id as u32, key))
            })
            .unwrap();
        let height = &mut p.bindings.to_mut()[key.0 as usize];
        height.id = StyleId::Width as u16;
        let written = height.written;
        let operands = crate::baked::mount_operands(&PlanRef::new(p), DYNAMIC, true);
        for (raw, basis_points) in [("33.33%", 3333), ("66.67%", 6667)] {
            let value = operands
                .as_ref()
                .and_then(|o| o.values())
                .and_then(|v| v.get(Some(id), StylePropId::WIDTH, written, Literal::Str(raw)));
            assert_eq!(
                value,
                dynamic.then_some(StyleValue::Percent(basis_points)),
                "{fields}"
            );
        }
    }
}

#[test]
fn paint_rows_reuse_the_operation_range_for_repeated_guards() {
    let allocations = |n| {
        let p = plan(&format!(
            "component App\n  state dim = false\n  view\n    view\n{}",
            "      view opacity=(dim ? 0.25 : 1)\n".repeat(n)
        ));
        state::work_tests::allocations(|| {
            rows(&p).unwrap();
        })
    };
    let single = allocations(1);
    let repeated = allocations(512);
    assert!(repeated <= single + 2, "{single} vs {repeated}");
}

#[test]
fn translation_borrows_the_plan_when_checking_for_paint() {
    for (style, needs_session) in [("", false), (" opacity=0.5", true)] {
        let mut p = plan(&format!("component App\n  view\n    view{style}\n"));
        p.strings.push("x".repeat(128 * 1024));
        let (_, bytes) = state::work_tests::allocation_work(|| {
            let result = translate(&p, Constraints::new(640, 640), DYNAMIC);
            if needs_session {
                assert!(result.unwrap_err().contains("host style rows"));
            } else {
                result.unwrap();
            }
        });
        assert!(bytes < 128 * 1024, "translation allocated {bytes} bytes");
    }
}

#[test]
fn layout_only_rows_do_not_call_the_paint_parser() {
    let p = plan(
        "component App:\n  state wide = true\n  view:\n    view:\n      if wide:\n        view width=(wide ? 24 : 12) height=16\n",
    );
    let unit = DYNAMIC.styles.unwrap();
    let parsed = (unit.paint.unwrap().prepare)(
        &p,
        |_, _, _| panic!("layout rows reached paint"),
        None,
        DYNAMIC.style_column,
    );
    assert!(parsed.is_none());
    const LINKS: Links = Links {
        styles: Some(&StyleUnit {
            parse: |_, _, _| panic!("scalar widths need no linked parser"),
            ..*DYNAMIC.styles.unwrap()
        }),
        ..DYNAMIC
    };
    assert!(baked::prepare(&p, LINKS).is_none());
}

#[test]
fn regional_paint_rows_share_choices_across_repeated_declarations() {
    let build = |n| {
        plan(&format!(
            "component App\n  state dim = false\n  view\n    view\n      if dim\n{}",
            "        view background-color=\"#2563eb\" opacity=(dim ? 0.25 : 1)\n".repeat(n)
        ))
    };
    let allocations = |n| {
        let p = build(n);
        state::work_tests::allocations(|| {
            rows(&p).unwrap();
        })
    };
    assert_eq!(allocations(1), 0);
    assert_eq!(allocations(512), 0);

    let p = build(8);
    let paint = rows(&p).unwrap();
    let field = StyleId::Opacity as u16;
    let arm_nodes: Vec<u32> = p
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.arm.is_some())
        .map(|(i, _)| i as u32)
        .collect();
    assert_eq!(arm_nodes.len(), 8);
    for id in arm_nodes {
        assert_eq!(
            paint.regional_choice(&p, id, field, Literal::Number(0.25)),
            Some(0)
        );
        assert_eq!(
            paint.regional_choice(&p, id, field, Literal::Number(1.0)),
            Some(1)
        );
        assert_eq!(
            paint.regional_choice(&p, id, field, Literal::Number(0.5)),
            None
        );
    }
}

#[test]
fn regional_paint_keeps_key_ranges_and_exact_spellings() {
    use exact_plan::{asm::Asm, builder::PlanBuilder, BindingKind, BindingsRow, RegionKind};
    let mut b = PlanBuilder::new(1, 1);
    let flag = b.primitive(exact_plan::TypeKind::Bool);
    let yes = b.constant(&Value::Bool(true));
    let slot = b.slot("enabled", flag, yes);
    let unit = b.constant(&Value::Unit);
    b.region(RegionKind::When, None, None, 0, yes, unit, 2);
    b.theme_entry("ink", "", "#001122");
    b.theme_entry("accent", "", "#334455");
    let field = StyleId::BackgroundColor as u16;
    for (i, pair) in [["ink", "#001122"], ["accent", "é"], ["", "ink"]]
        .iter()
        .enumerate()
    {
        let mut asm = Asm::new();
        let no = asm.label();
        let end = asm.label();
        asm.load_slot(slot)
            .jump_if_false(no)
            .str(b.str(pair[0]))
            .jump(end)
            .place(no)
            .str(b.str(pair[1]))
            .place(end);
        let binding = BindingsRow {
            kind: BindingKind::Style,
            id: field,
            expr: b.code(asm),
            written: true,
        };
        b.node(0, None, None, i as u32 + 1, &[binding], &[], None);
    }
    let p = b.finish().unwrap();
    let rows = (paint::BOUND.prepare)(
        &p,
        |_, _, v| {
            let color = match v.as_str()? {
                "ink" => 1,
                "accent" | "é" => 2,
                _ => 3,
            };
            Some(Declaration::Paint(paint::PaintOp::background([color; 2])))
        },
        None,
        None,
    )
    .unwrap();
    let find = |node, s: &str| rows.choice_index(&p, node, field, &Value::str(s));
    assert_eq!(find(0, "#001122"), Some(0));
    assert_eq!(find(0, "ink"), Some(1));
    assert_eq!(find(1, "#334455"), Some(0));
    assert_eq!(find(1, "é"), Some(0));
    assert_eq!(find(1, "ink"), None);
    assert_eq!(find(2, ""), Some(0));
    assert_eq!(find(2, "#001122"), Some(1));
    assert_eq!(find(3, "ink"), None);
}

#[test]
fn a_paint_choice_can_call_a_helper_in_just_its_last_arm() {
    let choice = r#"tone == "ok" ? "-exact-secondary-label" : hue(tone)"#;
    let alternatives = |expression: &str, fallback: &str| {
        let p = plan(&format!(
            r#"fn hue(tone: string) -> string = tone == "warn" ? "-exact-system-orange" : {fallback}
fn fill(tone: string) -> string = {choice}

component App:
  state tone = "ok"
  view:
    view background-color=({expression})
"#
        ));
        let b = p
            .bindings
            .iter()
            .find(|b| {
                b.kind == exact_plan::BindingKind::Style && b.id == StyleId::BackgroundColor as u16
            })
            .unwrap();
        let mut words = Vec::new();
        crate::closed_string_words(&p, &b, |word| words.push(word.to_owned())).then_some(words)
    };
    let expected = [
        "-exact-secondary-label",
        "-exact-system-orange",
        "-exact-tertiary-label",
    ];
    let fixed = r#""-exact-tertiary-label""#;
    assert_eq!(alternatives(choice, fixed).unwrap(), expected);
    // The outer helper drops its parameter on both paths. Only the last
    // arm also drops the inner helper's parameter.
    assert_eq!(alternatives("fill(tone)", fixed).unwrap(), expected);
    assert_eq!(alternatives(choice, "tone"), None);
}

#[test]
fn fixed_scale_read_does_not_shift_dynamic_opacity_choice_index() {
    let p = plan(
        r##"component App
  state dim = false
  state x = 1
  view
    view
      view scale=1.5 background-color="#112233"
      view scale=2 opacity=(x / 2)
      view background-color=(dim ? "#445566" : "#778899") opacity=(x / 2)
"##,
    );
    let field = StyleId::Opacity as u16;
    let run = |read_fixed_first: bool| {
        let paint = rows(&p).unwrap();
        let mut core = CoreSession::new(1);
        let site = core.turn(|turn| turn.create_text("")).unwrap();
        if read_fixed_first {
            let empty = core.reader().get(site).unwrap();
            let first = reader(&p, &paint, &core).paint(1, &empty, [0.; 2]).unwrap();
            assert_eq!(first.scale.map(f32::to_bits), Some(1.5f32.to_bits()));
            assert_eq!(first.background, [0x112233ff; 2]);
            let third = reader(&p, &paint, &core).paint(3, &empty, [0.; 2]).unwrap();
            assert_eq!(third.opacity, None);
        }
        assert_eq!(
            paint.choice_index(&p, 2, field, &Value::Number(0.375)),
            Some(0)
        );
        assert_eq!(
            paint.choice_index(&p, 3, field, &Value::Number(0.625)),
            Some(1)
        );
        assert_eq!(
            paint.choice_index(&p, 2, field, &Value::Number(0.375)),
            Some(0)
        );
        let sites = core
            .turn(|turn| {
                let a = turn.create_text("a")?;
                let b = turn.create_text("b")?;
                paint.publish_host_style(&p, 2, field, &Value::Number(0.375), turn, a)?;
                paint.publish_host_style(&p, 3, field, &Value::Number(0.625), turn, b)?;
                Ok([a, b])
            })
            .unwrap();
        let [a, b] = sites.map(|s| core.reader().get(s).unwrap());
        assert_eq!(a.properties.style_choice(field), Some(0));
        assert_eq!(b.properties.style_choice(field), Some(1));
        // Grow the operation storage while the original choices are still mounted.
        for i in 1..=256 {
            let value = Value::Number(f64::from(i) / 257.);
            assert_eq!(paint.choice_index(&p, 2, field, &value), Some(i + 1));
        }
        let read = reader(&p, &paint, &core);
        let r1 = read.paint(1, &a, [0.; 2]).unwrap();
        let r2 = read.paint(2, &a, [0.; 2]).unwrap();
        let r3 = read.paint(3, &b, [0.; 2]).unwrap();
        (
            r1.scale.map(f32::to_bits),
            r1.background,
            r2.scale.map(f32::to_bits),
            r2.opacity.map(f32::to_bits),
            r3.opacity.map(f32::to_bits),
        )
    };
    let read_first = run(true);
    let publish_first = run(false);
    assert_eq!(read_first, publish_first);
    assert_eq!(
        read_first,
        (
            Some(1.5f32.to_bits()),
            [0x112233ff; 2],
            Some(2.0f32.to_bits()),
            Some(0.375f32.to_bits()),
            Some(0.625f32.to_bits()),
        )
    );
}

#[test]
fn corner_literal_scan_borrows_and_repeated_reads_reuse_scratch() {
    let p = plan(&format!(
        "component App\n  state dim = false\n  view\n    view\n{}",
        "      view border-radius=\"12px 12px 12px 12px\" opacity=(dim ? 0.25 : 1)\n".repeat(512)
    ));
    assert_eq!(
        state::work_tests::allocations(|| {
            rows(&p).unwrap();
        }),
        0
    );
    let paint = rows(&p).unwrap();
    let mut core = CoreSession::new(1);
    let site = core.turn(|turn| turn.create_text("")).unwrap();
    let node = core.reader().get(site).unwrap();
    let read = reader(&p, &paint, &core);
    let allocs = state::work_tests::allocations(|| {
        for id in 1..=512 {
            let inputs = read.paint(id, &node, [0.; 2]).unwrap();
            assert_eq!(inputs.corners, [[12.; 2]; 4]);
        }
    });
    assert!(allocs < 64, "repeated reads allocated {allocs} times");
}

#[test]
fn dynamic_colour_hits_borrow_the_lookup_text() {
    let p = plan(
        r##"component App
  state ink = "#112233"
  view
    view background-color=(ink == "" ? "#123456" : ink)
"##,
    );
    let paint = rows(&p).unwrap();
    let field = StyleId::BackgroundColor as u16;
    let value = Value::str("#445566");
    let lookup = || paint.choice_index(&p, 0, field, &value).unwrap();
    let index = lookup();
    let hits = state::work_tests::allocations(|| {
        for _ in 0..512 {
            assert_eq!(lookup(), index);
        }
    });
    assert_eq!(hits, 0);
}

#[test]
fn computed_position_checks_each_choice_before_selecting_stacking() {
    let nested = |parent: &str, badge: &str| {
        plan(&format!(
            r#"component App:
  state raised = false
  view:
    view position="relative":
      view position={parent}:
        view position={badge}
      view
"#
        ))
    };
    let unlinked = Links {
        property_mask: DYNAMIC.property_mask & !PAINT_ORDER,
        ..DYNAMIC
    };
    let mixed = r#"(raised ? "absolute" : "static")"#;
    let positioned = r#"(raised ? "relative" : "absolute")"#;
    for (parent, badge, needed) in [
        (r#""static""#, mixed, true),
        (r#""static""#, positioned, true),
        (r#""static""#, r#"(raised ? "sticky" : "sticky")"#, true),
        (r#""static""#, r#"(raised ? "static" : "static")"#, false),
        (r#""static""#, r#"(raised ? "static" : "relative")"#, true),
        (r#""static""#, r#"(raised ? "static" : "sticky")"#, true),
        (mixed, r#""relative""#, true),
        (positioned, r#""absolute""#, false),
        (r#""relative""#, mixed, false),
    ] {
        let p = nested(parent, badge);
        let report = admit(&p).unwrap();
        assert!(report.missing.is_empty(), "{:?}", report.missing);
        assert_eq!(needs_paint_order(&report.used), needed, "{parent} {badge}");
        let missing = unlinked.admit(&p).unwrap().missing;
        assert_eq!(
            missing
                .get("layout.positioned-paint-order-unlinked")
                .copied(),
            needed.then_some(1),
            "{parent} {badge}"
        );
    }
}

#[test]
fn computed_position_checks_geometry_even_when_absolute_is_inactive() {
    let p = plan(
        r#"component App:
  state raised = false
  view:
    view max-height=240:
      view position=(raised ? "absolute" : "static") align-self="end"
"#,
    );
    let missing = admit(&p).unwrap().missing;
    for key in [
        "layout.positioned-viewport-geometry",
        "layout.positioned-block-alignment",
    ] {
        assert_eq!(missing.get(key), Some(&1), "{missing:?}");
    }
}

#[test]
fn computed_position_with_an_open_domain_names_the_node() {
    let badge = |value: &str, position: &str| {
        plan(&format!(
            r#"component App:
  state mode = "static"
  state up = false
  action change(value: string):
    mode = {value}
  view:
    view position="relative":
      view:
        view testId="badge" position={position}
      view
"#
        ))
    };
    let mixed = r#"(up ? "static" : mode)"#;
    let bound = badge(r#""absolute""#, mixed);
    let report = admit(&bound).unwrap();
    assert!(report.missing.is_empty());
    assert!(needs_paint_order(&report.used));
    let mut persisted = badge(r#""absolute""#, "mode");
    assert!(admit(&persisted).unwrap().missing.is_empty());
    persisted.slots[0].persist = true;
    for p in [persisted, badge("value", "mode"), badge("value", mixed)] {
        let mut sites = Vec::new();
        let report = DYNAMIC
            .admit_with_sites(&p, |site, key| {
                if key == "style-binding.computed" {
                    sites.push(site);
                }
            })
            .unwrap();
        assert_eq!(
            report.missing.get("style-binding.computed"),
            Some(&1),
            "{report:?}"
        );
        assert!(
            matches!(
                sites.as_slice(),
                [AdmissionSite::NodeBinding(exact_plan::NodesId(2), _)]
            ),
            "{sites:?}"
        );
    }
}

#[test]
fn optional_display_and_computed_position_select_independent_readers() {
    assert!(!links::positions(BOUND_STYLE | GUARD_CALLS));
    let optional = r#"(match fixed { case some(h) => "flex", case none => "none" })"#;
    let bound = r#"(fixed == none ? "static" : "relative")"#;
    for display in [r#""flex""#, optional] {
        for position in [r#""relative""#, bound] {
            let p = plan(&format!(
                r#"component App:
  state fixed = some(24)
  action hide:
    fixed = none
  view:
    view display={display} position={position}
"#
            ));
            let product = Links {
                property_mask: optional_displays(&p) | (position_choices(&p) & POSITION_CHOICES),
                product: Some(&Product {
                    flex: true,
                    grid: false,
                    buttons: false,
                    bound_edges: &[],
                }),
                ..DYNAMIC
            };
            let selection = product.selection();
            assert_eq!(selection & OPTIONAL_DISPLAY != 0, display == optional);
            assert_eq!(links::positions(selection), position == bound);
            assert_ne!(selection & STYLE_MASK, 0);
        }
    }
}
