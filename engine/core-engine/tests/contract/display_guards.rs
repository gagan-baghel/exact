use super::{host, received, Engine, Event, Snapshot, Verdict, VIEWPORT};

#[test]
fn display_empty_guards_reflow_search_and_results_independently() {
    let plan = contract::compile(
        r#"component App:
  state query = "   "
  state items = ["one"]
  action edit:
    query = (query == "   " ? "train" : "   ")
  action refill:
    items = (items.isEmpty() ? ["one"] : [])
  view:
    column:
      view height=24 display=(query.trim().isEmpty() ? "flex" : "none")
      view height=40 display=(items.isEmpty() ? "flex" : "none")
      button "Edit" press=edit
      button "Refill" press=refill
"#,
    )
    .unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let edit = root.children[2];
        assert_eq!(scene.item(edit).unwrap().node.y, y);
        (edit, root.children[3])
    };
    let (edit, refill) = check(&mut engine, 24.);
    for (node, y) in [(edit, 0.), (refill, 40.), (edit, 64.), (refill, 24.)] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y), (edit, refill));
    }
}

#[test]
fn display_membership_keeps_the_same_card_on_another_visit() {
    let source = r#"component App:
  state visits = [7, 17]
  state cards = ["peak", "lake"]
  state gap = 7
  state lifted: string[] = []
  action toggle:
    lifted = (lifted.isEmpty() ? ["peak@7", "lake@17"] : [])
  view:
    column:
      for visit in visits key=visit:
        for card in cards key=card:
          view height=24 display=(gap == visit && lifted.includes(`${card}@${visit}`) ? "none" : "flex")
      button "Toggle" press=toggle
"#;
    let plan = contract::compile(source).unwrap();
    let links = exact_core_link::emit(&plan).unwrap();
    assert!(links.contains("calls::to_string"));
    assert!(links.contains("calls::includes"));
    super::check_display_plan([&plan, &plan], &[24., 24., 24., 24.], &[0., 24., 24., 24.]);
}

#[test]
fn display_first_swaps_panels_when_the_list_empties_and_refills() {
    super::check_display_swap(
        include_str!("../../../core-plan/tests/fixtures/display-first.contract"),
        &[24., 0.],
        &[0., 36.],
    );
}

#[test]
fn display_at_reflows_when_the_index_or_the_list_changes() {
    let source = include_str!("../../../core-plan/tests/fixtures/display-at.contract");
    super::check_display_swap(source, &[24., 0.], &[0., 36.]);
    super::check_display_swap(&source.replace("? 2 :", "? 0 :"), &[24., 0.], &[0., 0.]);
    let first = include_str!("../../../core-plan/tests/fixtures/display-first.contract");
    super::check_display_swap(
        &first.replace("first(items)", "items.at(0)"),
        &[24., 0.],
        &[0., 36.],
    );
}

#[test]
fn display_length_guard_reflows_siblings_when_a_list_empties_and_refills() {
    super::check_display_swap(
        r#"component App:
  state items = [1]
  action toggle:
    items = (items.length == 0 ? [1] : [])
  view:
    column:
      view height=24 display=(items.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        &[24.],
        &[0.],
    );
}

#[test]
fn display_length_guard_counts_items_in_a_nonempty_list() {
    super::check_display_swap(
        r#"component App:
  state items = [1]
  action toggle:
    items = (items.length == 1 ? [1, 2] : [1])
  view:
    column:
      view height=24 display=(items.length > 1 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        &[0.],
        &[24.],
    );
}

#[test]
fn display_length_guard_counts_utf16_units_when_numbers_share_the_keywords() {
    let plan = contract::compile(
        r#"component App:
  state query = "𝄞"
  action toggle:
    query = (query == "𝄞" ? "é" : "𝄞")
  view:
    view display="block":
      view height=24 display=(query.length > 1 ? "flex" : "none"):
        text query display="block"
      button "Toggle" display=(query.length > 0 ? "flex" : "none") press=toggle
"#,
    )
    .unwrap();
    let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan);
    for word in ["flex", "none"] {
        builder.theme_token(word, "", "12", 2, &[]);
    }
    let plan = builder.finish().unwrap();
    super::check_display_plan([&plan, &plan], &[24.], &[0.]);
}

#[test]
fn display_length_guard_reflows_siblings_when_a_query_clears_and_refills() {
    super::check_display_swap(
        r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      view height=24 display=(query.length > 0 ? "flex" : "none")
      button "Toggle" press=toggle
"#,
        &[24.],
        &[0.],
    );
}

#[test]
fn display_length_guard_reads_each_callers_query() {
    super::check_display_swap(
        r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      Panel(query="")
      Panel(query=query)
      button "Toggle" press=toggle
component Panel(query: string):
  view:
    view height=24 display=(query.length > 0 ? "flex" : "none")
"#,
        &[0., 24.],
        &[0., 0.],
    );
}

#[test]
fn display_length_guard_reflows_a_retained_row_when_its_item_changes() {
    super::check_display_swap(
        include_str!("../../../core-plan/tests/fixtures/display-length-row.contract"),
        &[24.],
        &[0.],
    );
}

#[test]
fn display_outside_a_region_keeps_its_keyword_when_a_colour_shares_the_name() {
    let source = include_str!("../../../core-plan/tests/fixtures/display-length.contract");
    for guard in ["query.length > 0", r#"query != """#] {
        let plan = contract::compile(&source.replace("query.length > 0", guard)).unwrap();
        let design = |colour| {
            let mut builder = exact_plan::builder::PlanBuilder::from_plan(plan.clone());
            builder.theme_entry("flex", "", colour);
            builder.finish().unwrap()
        };
        let plan = design("#123456");
        let edited = design("#abcdef");
        assert_eq!(plan.structure(), edited.structure());
        exact_core_link::emit(&plan).unwrap();
        super::check_display_plan([&plan, &edited], &[24.], &[0.]);
    }
}

fn without_guard_calls(plan: &exact_plan::Plan) -> Result<exact_core_engine::CoreEngine, String> {
    exact_core_engine::CoreEngine::new_with_mask(
        plan,
        1,
        host(VIEWPORT),
        !exact_core_plan::GUARD_CALLS,
    )
}

#[cfg(exact_native)]
#[test]
fn uikit_blur_tracks_the_query_on_the_same_label() {
    use exact_core_plan::{native_tables::NativeTables, StyleColumn};
    let source = r#"component App:
  state query = "Cedar"
  action change:
    query = query == "Cedar" ? " " : "Cedar"
  view:
    column:
      text "Lake" testId="place" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
      button "Change" press=change testId="change"
"#;
    for (column, guard) in [
        (StyleColumn::Ios, "query.trim().isEmpty()"),
        (StyleColumn::Web, "query.trim().isEmpty() && 1 + 2 == 3"),
    ] {
        let plan = contract::compile(&source.replace("query.trim().isEmpty()", guard)).unwrap();
        let mut inputs = host(VIEWPORT);
        inputs.column = column;
        let mut links = if column == StyleColumn::Ios {
            exact_core_link::emit_uikit(&plan, false, false, true, false).unwrap();
            exact_core_link::dynamic(column)
        } else {
            exact_core_link::development(&plan, column, false)
        };
        links.native = Some(&NativeTables::UIKIT_TEST);
        let mut engine = exact_core_engine::CoreEngine::selected(&plan, 1, inputs, links).unwrap();
        let mut scene = Snapshot::default();
        engine.open("/").unwrap();
        super::present(&mut engine, &mut scene);
        let [node, label] = ["change", "place"].map(|id| super::find(&mut engine, id).unwrap());
        let radius = |scene: &Snapshot| {
            scene
                .row::<exact_scene::ForegroundBlur>(label)
                .unwrap()
                .0
                .radius
        };
        assert_eq!(radius(&scene), 2.);
        for expected in [0., 2.] {
            assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
            assert_eq!(engine.run(), Verdict::Accepted);
            super::present(&mut engine, &mut scene);
            assert_eq!(radius(&scene), expected);
        }
    }
}

#[test]
fn a_silent_press_cue_needs_only_the_calls_in_its_condition() {
    let source = include_str!("../../../core-plan/tests/fixtures/silent-cue.contract");
    let guarded = contract::compile(source).unwrap();
    let plain = contract::compile(&source.replace("query.isEmpty()", r#"query == """#)).unwrap();
    exact_core_engine::CoreEngine::new(&guarded, 1, host(VIEWPORT)).unwrap();
    without_guard_calls(&plain).unwrap();
    let error = without_guard_calls(&guarded)
        .err()
        .expect("the cue needs its guard");
    assert!(error.contains("value.style.press_haptic"), "{error}");
}

#[test]
fn display_length_guard_needs_the_dynamic_guard_link() {
    let source = r#"component App:
  state query = "a"
  state shown = true
  view:
    view display=(query.length > 0 ? "flex" : "none")
"#;
    let shown = contract::compile(&source.replace("query.length > 0", "shown")).unwrap();
    without_guard_calls(&shown).unwrap();
    let trimmed = source.replace("query.length > 0", "query.trim().isEmpty()");
    for guarded in [
        source,
        &trimmed,
        include_str!("../../../core-plan/tests/fixtures/display-includes.contract"),
        include_str!("../../../core-plan/tests/fixtures/display-prefix-suffix.contract"),
        include_str!("../../../core-plan/tests/fixtures/display-index-of.contract"),
        include_str!("../../../core-plan/tests/fixtures/display-first.contract"),
        include_str!("../../../core-plan/tests/fixtures/display-at.contract"),
        r#"routes nav:
  home "/"
  cart "/cart"
  notfound
component App:
  view:
    view display=(top(nav).name == "home" ? "flex" : "none")
"#,
    ] {
        let plan = contract::compile(guarded).unwrap();
        exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
        let error = without_guard_calls(&plan)
            .err()
            .expect("the guard needs GUARD_CALLS");
        assert!(
            error.contains("style-binding.computed"),
            "{guarded}: {error}"
        );
    }
}

fn with_tab_panel(source: &str) -> String {
    source.replacen(
        "    column:",
        r#"    column navigationKey="none" navigationBack="back" position="relative":
      column position="static" role="tabpanel" id="panel" height=0:
        view height=0"#,
        1,
    )
}

#[test]
fn display_window_reads_the_latest_local_when_a_row_first_appears() {
    use super::find;
    use exact_engine_api::ScrollMotion;

    let source = r#"component App:
  view:
    column:
      for i in range(1) key=i:
        Panel()
component Panel:
  state word = "hi"
  action toggle:
    word = (word == "" ? "hi" : "")
  view:
    column:
      button "Toggle" press=toggle testId="toggle"
      view height=1 display=(word.length > 0 ? "flex" : "none") testId="marker"
      list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="list":
        for k in range(100) key=k:
          view width=160 height=24 testId=`row-${k}`:
            view height=12 display=(k > 50 && word.length > 0 ? "flex" : "none") testId=`child-${k}`
"#;
    let gated = with_tab_panel(source);
    for (src, panels) in [(source, 0), (&gated, 1)] {
        let plan = contract::compile(src).unwrap();
        assert_eq!(exact_core_plan::tab_panels(&plan), panels);
        assert!(plan.slots.iter().any(|s| s.owner.is_some()));
        exact_core_link::emit(&plan).unwrap();
        let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
        engine.open("/").unwrap();
        let mut scene = Snapshot::default();
        let mut check = |engine: &mut exact_core_engine::CoreEngine, marker, child| {
            let ack = received(engine, &mut scene);
            assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
            for (id, height) in [("marker", Some(marker)), ("child-99", child)] {
                let actual = find(engine, id).map(|node| scene.item(node).unwrap().node.height);
                assert_eq!(actual, height, "{id}, panel count {panels}");
            }
        };
        check(&mut engine, 1., None);
        let toggle = find(&mut engine, "toggle").unwrap();
        let list = find(&mut engine, "list").unwrap();
        let scroll = |motion| Event::Scroll {
            node: list,
            motion,
            position: None,
        };
        for (event, marker, child) in [
            (Event::Press { node: toggle }, 0., None),
            (scroll(ScrollMotion::End), 0., Some(0.)),
            (scroll(ScrollMotion::Offset(0.)), 0., None),
            (Event::Press { node: toggle }, 1., None),
            (scroll(ScrollMotion::End), 1., Some(12.)),
        ] {
            assert_eq!(engine.post(event), Verdict::Queued);
            assert_eq!(engine.run(), Verdict::Accepted);
            check(&mut engine, marker, child);
        }
    }
}

#[test]
fn display_window_tracks_the_callers_local_in_a_visible_fill() {
    use super::find;

    let source = r#"component App:
  view:
    column:
      for i in range(1) key=i:
        Panel()
component Panel:
  state word = "hi"
  action toggle:
    word = (word == "" ? "hi" : "")
  view:
    column:
      button "Toggle" press=toggle testId="toggle"
      Wrapper():
        view height=1 display=(word.length > 0 ? "flex" : "none") testId="marker"
      list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="list":
        for k in range(100) key=k:
          view width=160 height=24 testId=`row-${k}`:
            Wrapper():
              view height=12 display=(word.length > 0 ? "flex" : "none") testId=`child-${k}`
component Wrapper:
  slot
  view:
    view:
      children
"#;
    let gated = with_tab_panel(source);
    for (src, panels) in [(source, 0), (&gated, 1)] {
        let plan = contract::compile_at_tier(src, contract::ComponentTier::Frames).unwrap();
        assert_eq!(exact_core_plan::tab_panels(&plan), panels);
        assert!(plan.slots.iter().any(|s| s.owner.is_some()));
        assert_eq!(plan.component_slots.len(), 1);
        exact_core_link::emit(&plan).unwrap();
        let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
        engine.open("/").unwrap();
        let mut scene = Snapshot::default();
        let mut check = |engine: &mut exact_core_engine::CoreEngine, visible: f32| {
            let ack = received(engine, &mut scene);
            assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
            assert!(find(engine, "child-99").is_none());
            let marker = find(engine, "marker").unwrap();
            let child = find(engine, "child-0").unwrap();
            assert_eq!(scene.item(marker).unwrap().node.height, visible);
            assert_eq!(
                scene.item(child).unwrap().node.height,
                12. * visible,
                "panels {panels}"
            );
            child
        };
        let child = check(&mut engine, 1.);
        let node = find(&mut engine, "toggle").unwrap();
        for visible in [0., 1.] {
            assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
            assert_eq!(engine.run(), Verdict::Accepted);
            assert_eq!(check(&mut engine, visible), child);
        }
    }
}

#[test]
fn display_nested_rows_keep_the_callers_query_on_update() {
    let source = r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      for i in range(1) key=i:
        Panel(query=query)
        Panel(query="")
      button "Toggle" press=toggle
component Panel(query: string):
  view:
    view:
      for j in range(1) key=j:
        view height=12 display=(query.length > 0 ? "flex" : "none")
"#;
    let plan = contract::compile(source).unwrap();
    assert_eq!(plan.component_defs.len(), 1);
    assert!(plan.component_def_frames.is_empty());
    super::check_display_plan([&plan, &plan], &[12., 0.], &[0., 0.]);
}

#[test]
fn display_nested_rows_keep_slot_fills_and_props_with_a_tab_panel() {
    let source = include_str!("../../../core-plan/tests/fixtures/display-length-nested.contract")
        .replace(
            "    column:",
            r#"    column navigationKey="none" navigationBack="back" position="relative":"#,
        )
        .replace(
            r#"      button "Query""#,
            r#"        column position="static" role="tabpanel" id="panel" height=0:
          view height=0
      button "Query""#,
        );
    let plan = contract::compile(&source).unwrap();
    assert_eq!(exact_core_plan::tab_panels(&plan), 1);
    assert_eq!(plan.component_defs.len(), 2);
    assert_eq!(
        plan.component_use_frames
            .iter()
            .filter(|f| f.slot_arm.is_some())
            .count(),
        2
    );
    let mut engine = exact_core_engine::CoreEngine::new(&plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check = |engine: &mut exact_core_engine::CoreEngine, y| {
        let ack = received(engine, &mut scene);
        assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
        let root = scene.item(scene.tables().roots[0]).unwrap();
        let [.., query, row] = root.children.as_slice() else {
            panic!("missing buttons")
        };
        assert_eq!(scene.item(*query).unwrap().node.y, y);
        (*query, *row)
    };
    let (query, row) = check(&mut engine, 44.);
    for (node, y) in [(query, 32.), (row, 8.), (query, 20.), (row, 44.)] {
        assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, y), (query, row));
    }
}

#[test]
fn display_nested_rows_in_a_fill_read_the_callers_item_on_update() {
    let source = r#"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    column:
      for name, i in ["outer"] key=i:
        Wrapper():
          view:
            for k in range(1) key=k:
              view height=12 display=(query.length > 0 && name.length > 0 ? "flex" : "none")
        Wrapper():
          view height=8
      button "Toggle" press=toggle
component Wrapper:
  slot
  view:
    view:
      for j in range(1) key=j:
        children
"#;
    let plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
    assert_eq!(plan.component_defs.len(), 1);
    super::check_display_plan([&plan, &plan], &[12., 8.], &[0., 8.]);
}

#[test]
fn display_window_in_a_slot_fill_keeps_the_callers_item_on_scroll() {
    let source = r#"component App:
  state rows = range(100)
  view:
    column:
      for name, i in ["outer"] key=i:
        Wrapper():
          list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="list":
            for k in rows key=k:
              view width=160 height=24 testId=`row-${k}`:
                view height=12 display=(name.length > 0 ? "flex" : "none") testId=`child-${k}`
                view height=8 display=(name.length == 0 ? "flex" : "none") testId=`empty-${k}`
        Wrapper():
          view height=8
component Wrapper:
  slot
  view:
    view:
      for j, n in [""] key=n:
        children
"#;
    let gated = source
        .replace(
            "    column:",
            r#"    column navigationKey="none" navigationBack="back" position="relative":"#,
        )
        .replace(
            "        Wrapper():\n          view height=8",
            r#"        Wrapper():
          view height=8
        column position="static" role="tabpanel" id="panel" height=0:
          view height=0"#,
        );
    for (src, panels) in [(source, 0), (&gated, 1)] {
        let plan = contract::compile_at_tier(src, contract::ComponentTier::Frames).unwrap();
        assert_eq!(exact_core_plan::tab_panels(&plan), panels);
        assert_eq!(plan.component_defs.len(), 1);
        assert_eq!(
            plan.component_use_frames
                .iter()
                .filter(|f| f.slot_arm.is_some())
                .count(),
            2
        );
        check_display_window(&plan, [12., 0.], [12., 0.]);
    }
}

#[test]
fn display_window_recreates_the_component_call_inside_each_row() {
    let source = r#"component App:
  state extra = false
  view:
    column:
      if extra:
        Panel(query="", index=333):
          view height=8
      list virtualized=true listStyle="none" width=160 height=96 estimated-item-height=24 testId="list":
        for k in range(100) key=k:
          view width=160 height=24 testId=`row-${k}`:
            Panel(query=(k == 0 ? "" : "yes"), index=k):
              view height=8 display=(k == 0 ? "flex" : "none") testId=`empty-${k}`
component Panel(query: string, index: number):
  slot
  view:
    view:
      view height=12 display=(query.length > 0 ? "flex" : "none") testId=`child-${index}`
      children
"#;
    let plan = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
    assert_eq!(plan.component_defs.len(), 1);
    assert_eq!(plan.component_slots.len(), 1);
    check_display_window(&plan, [0., 8.], [12., 0.]);
}

fn check_display_window(plan: &exact_plan::Plan, first: [f32; 2], last: [f32; 2]) {
    use super::find;
    use exact_engine_api::ScrollMotion;

    let panels = exact_core_plan::tab_panels(plan);
    exact_core_link::emit(plan).unwrap();
    let mut engine = exact_core_engine::CoreEngine::new(plan, 1, host(VIEWPORT)).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    let mut check =
        |engine: &mut exact_core_engine::CoreEngine, row, absent, [child, empty]: [f32; 2]| {
            let ack = received(engine, &mut scene);
            assert_eq!(engine.acknowledge(ack), Verdict::Accepted);
            assert_eq!(find(engine, &format!("row-{absent}")), None);
            for (id, height) in [("row", 24.), ("child", child), ("empty", empty)] {
                let node = find(engine, &format!("{id}-{row}")).unwrap();
                assert_eq!(
                    scene.item(node).unwrap().node.height,
                    height,
                    "{id}-{row}, panels {panels}"
                );
            }
            find(engine, "list").unwrap()
        };
    let node = check(&mut engine, 0, 99, first);
    for (motion, row, absent, heights) in [
        (ScrollMotion::End, 99, 0, last),
        (ScrollMotion::Offset(0.), 0, 99, first),
    ] {
        assert_eq!(
            engine.post(Event::Scroll {
                node,
                motion,
                position: None
            }),
            Verdict::Queued
        );
        assert_eq!(engine.run(), Verdict::Accepted);
        assert_eq!(check(&mut engine, row, absent, heights), node);
    }
}
