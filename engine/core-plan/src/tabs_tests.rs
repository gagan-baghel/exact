//! The panel link's passes at boot (LLP 1190 C4).
use crate::*;

/// The family's recipe with `tabs` tabs, its tablist in order or reversed, with or without
/// `aria-selected`.
#[cfg(debug_assertions)]
fn plan(tabs: usize, reversed: bool, selected: bool) -> exact_plan::Plan {
    contract::compile(&source(tabs, reversed, selected)).unwrap()
}

#[cfg(debug_assertions)]
fn source(tabs: usize, reversed: bool, selected: bool) -> String {
    document(
        tabs,
        reversed,
        selected,
        "              text `Panel ${entry.name}`\n",
    )
}

fn document(tabs: usize, reversed: bool, selected: bool, content: &str) -> String {
    let mut s = String::from("routes nav\n");
    for t in 0..tabs {
        let url = if t == 0 {
            "/".to_owned()
        } else {
            format!("/t{t}")
        };
        s.push_str(&format!("  tab t{t} \"{url}\"\n"));
    }
    s.push_str("  notfound\ncomponent App\n  action pick(name: string)\n    nav = select(nav, name)\n  view\n    main navigationKey=`${top(nav).id}` navigationBack=\"back\" position=\"relative\" width=320 height=480\n      row role=\"tablist\"\n");
    let order: Vec<usize> = match reversed {
        true => (0..tabs).rev().collect(),
        false => (0..tabs).collect(),
    };
    for t in order {
        let state = match selected {
            true => format!(" aria-selected=(nav.tab == \"t{t}\")"),
            false => String::new(),
        };
        s.push_str(&format!("        button role=\"tab\" aria-controls=\"panel-t{t}\"{state} press=pick(\"t{t}\")\n          text \"T{t}\"\n"));
    }
    s.push_str("      for tab in nav.tabs key=tab.name\n        column position=\"absolute\" inset=0 role=\"tabpanel\" id=`panel-${tab.name}`\n          for entry in tab.stack key=entry.id\n            column navigationKey=`${entry.id}` position=\"absolute\" inset=0\n");
    s.push_str(content);
    s
}

/// The passes of the boot's whole render, and the panels it leaves waiting.
#[cfg(debug_assertions)]
fn boot_passes(p: &exact_plan::Plan) -> String {
    let links = Links {
        regions: Some(TAB_REGIONS),
        columns: Some(&TAB_COLUMNS),
        ..DYNAMIC
    };
    let s = boot_selected(p, 7, Default::default(), "/", 0., links).unwrap();
    let retained = s.retained();
    let line = retained.lines().find(|l| l.starts_with("panels waiting"));
    line.unwrap_or_else(|| panic!("{retained}")).to_owned()
}

/// Opened on the first route, a tablist with `aria-selected` makes the first panel in one
/// pass and a second finds it holds the route. A reversed one without makes the panels in
/// tab order, the last first, until the first holds it: one pass for each panel made and
/// one, never more than the panels and one, each checked before it renders.
#[test]
#[cfg(debug_assertions)]
fn a_boot_renders_once_for_each_panel_it_makes_and_once_more() {
    for tabs in [2, 3, 5] {
        let waiting: Vec<String> = (1..tabs).map(|t| format!("\"/0:4:s:t{t}/0\"")).collect();
        let selected = boot_passes(&plan(tabs, false, true));
        assert_eq!(
            selected,
            format!("panels waiting [{}] whole in 2 passes", waiting.join(", "))
        );
        let reversed = boot_passes(&plan(tabs, true, false));
        assert_eq!(
            reversed,
            format!("panels waiting [] whole in {} passes", tabs + 1)
        );
        println!("{tabs} tabs: {selected}; reversed, unselected: {reversed}");
    }
}

/// The public region links hold the whole admission table: a session that is given
/// them beside the dynamic loader's boots a panel whose arm declares a row with no unit.
#[test]
#[cfg(debug_assertions)]
fn a_panel_arm_may_declare_a_row_with_no_unit() {
    for row in [
        "content-visibility=\"auto\"",
        "contain-intrinsic-height=\"auto 36px\"",
    ] {
        let panel = format!("role=\"tabpanel\" {row}");
        let source = source(2, false, true).replace("role=\"tabpanel\"", &panel);
        assert!(source.contains(row));
        let passes = boot_passes(&contract::compile(&source).unwrap());
        assert_eq!(passes, boot_passes(&plan(2, false, true)), "{row}");
    }
}

/// A region makes nothing of a row with no unit that an arm declares, no key and no
/// value: its shape and its lowering allocate as they do for the arm without the row.
#[test]
#[cfg(debug_assertions)]
fn a_region_makes_nothing_of_a_row_with_no_unit() {
    let arm = |row: &str| {
        let source = format!(
            "component App\n  state on = true\n  view\n    column\n      if on\n        view height=24{row}\n          text \"a\"\n"
        );
        contract::compile(&source).unwrap()
    };
    let regions = DYNAMIC.regions.unwrap();
    let styles = DYNAMIC.styles.map(|s| (DYNAMIC.admission_host(), *s));
    let work = |p: &exact_plan::Plan| {
        let shape = state::work_tests::allocations(|| {
            (regions.shape)(p, styles.as_ref(), DYNAMIC.columns).unwrap();
        });
        let lower = state::work_tests::allocations(|| {
            (regions.lower)(p, DYNAMIC.body.lower, DYNAMIC.styles, DYNAMIC.columns, None).unwrap();
        });
        (shape, lower)
    };
    let bare = work(&arm(""));
    for row in [
        " content-visibility=\"auto\"",
        " contain-intrinsic-height=\"auto 36px\"",
    ] {
        assert_eq!(
            work(&arm(row)),
            bare,
            "{row}: allocations of shape and lowering"
        );
    }
}

#[test]
fn each_tab_makes_its_window_on_first_selection_and_keeps_it_afterward() {
    let source = document(
        2,
        false,
        true,
        r#"              list virtualized=true estimated-item-height=24 height=96 width=120 testId=`window-${tab.name}`
                for i in range(32) key=i
                  text tab.name height=24 testId=`item-${tab.name}-${i}`
"#,
    );
    let p = contract::compile(&source).unwrap();
    let links = Links {
        regions: Some(TAB_REGIONS),
        columns: Some(&TAB_COLUMNS),
        ..DYNAMIC
    };
    let mut s = boot_selected(
        &p,
        7,
        exact_core::layout_seam::Constraints::new(320 * 64, 480 * 64),
        "/",
        0.,
        links,
    )
    .unwrap();
    let first = s.target("window-t0").unwrap();
    assert!(s.target("window-t1").is_none());
    s.report_window(first, 240.).unwrap();
    let position = s.window_position(first).unwrap();
    assert_eq!(position.0, 240.);
    let pick = exact_plan::ActionsId(0);
    s.action(pick, &[exact_plan::Value::str("t1")]).unwrap();
    let second = s.target("window-t1").unwrap();
    assert_ne!(first, second);
    assert_eq!(s.window_position(second).unwrap().0, 0.);
    s.action(pick, &[exact_plan::Value::str("t0")]).unwrap();
    assert_eq!(s.target("window-t0"), Some(first));
    assert_eq!(s.window_position(first), Some(position));
    assert_eq!(s.target("window-t1"), Some(second));
}

const CROSS_WINDOW_PANELS: &str = r#"component App
  state selected = "a"
  action pick(name: string)
    selected = name
  view
    main navigationKey="none" navigationBack="back" position="relative" width=240 height=480
      row role="tablist"
        button height=24 role="tab" aria-controls="panel-a" aria-selected=(selected == "a") press=pick("a") aria-label="A"
        button height=24 role="tab" aria-controls="panel-b" aria-selected=(selected == "b") press=pick("b") aria-label="B"
      list virtualized=true estimated-item-height=24 height=96 width=120 testId="first"
        for i in range(100) key=i
          column height=24
            if i == 0
              column position="static" role="tabpanel" id="panel-a" height=12
                view navigationKey="none" height=12 testId="body-a"
      list virtualized=true estimated-item-height=24 height=96 width=120 testId="second"
        for i in range(100) key=i
          column height=24
            if i == 0
              column position="static" role="tabpanel" id="panel-b" height=12 testId="panel-b"
                view navigationKey="none" height=12 testId="body-b"
"#;

fn panel_windows(p: &exact_plan::Plan) -> Session {
    panel_windows_with(p, DYNAMIC)
}

fn panel_windows_with(p: &exact_plan::Plan, links: Links) -> Session {
    boot_selected(
        p,
        7,
        exact_core::layout_seam::Constraints::new(240 * 64, 480 * 64),
        "/",
        0.,
        Links {
            regions: Some(TAB_REGIONS),
            columns: Some(&TAB_COLUMNS),
            ..links
        },
    )
    .unwrap()
}

#[test]
fn scrolling_one_window_opens_the_waiting_panel_in_another() {
    for rows in [100, 800] {
        let p = contract::compile(
            &CROSS_WINDOW_PANELS.replace("range(100)", &format!("range({rows})")),
        )
        .unwrap();
        let mut s = panel_windows(&p);
        let first = s.target("first").unwrap();
        let second = s.target("second").unwrap();
        let panel = s.target("panel-b").unwrap();
        let second_position = s.window_position(second);
        assert!(s.target("body-a").is_some());
        assert!(s.target("body-b").is_none());
        let work = s.core().table_work().read();
        let now = std::time::Instant::now();
        s.report_window(first, 1_200.).unwrap();
        let count = s.core().table_work().read();
        let renders = count.rows_rendered - work.rows_rendered;
        let ports = count.ports_visited - work.ports_visited;
        eprintln!(
            "{rows} rows: {renders} renders at {ports} ports in {:?}",
            now.elapsed()
        );
        if cfg!(debug_assertions) {
            assert_eq!(ports, 2);
            assert!(renders <= 17, "{renders}");
        }
        assert!(s.target("body-a").is_none());
        let body = s.target("body-b").unwrap();
        assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
        assert_eq!(s.window_position(first).unwrap().0, 1_200.);
        assert_eq!(s.window_position(second), second_position);
    }
}

#[test]
fn a_refused_panel_opening_keeps_both_windows_at_their_previous_rows_and_offsets() {
    let source = CROSS_WINDOW_PANELS.replace(
        r#"                view navigationKey="none" height=12 testId="body-b""#,
        r#"                for j in [1] key=(j / i)
                  view height=12 testId="body-b""#,
    );
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    while let Some(revision) = s.take_revision() {
        s.acknowledge(revision.epoch).unwrap();
    }
    let epoch = s.reader().epoch();
    let ports = ["first", "second"].map(|name| s.target(name).unwrap());
    let positions = ports.map(|id| s.window_position(id));
    let body = s.target("body-a").unwrap();
    let at = p
        .regions
        .iter()
        .position(|row| {
            row.kind == exact_plan::RegionKind::Each
                && !row.parent.is_some_and(|id| crate::lists::enabled(&p, id))
        })
        .unwrap() as u32;
    let refused = s
        .report_window(ports[0], 1_200.)
        .err()
        .expect("refused window");
    assert!(
        matches!(refused, ActionError::Trap(Trap::Reader {
        site: exact_core_eval::ReadSite::Region(region), ref cause,
    }) if region == at && matches!(**cause, Trap::NonFiniteKey { .. })),
        "{refused:?}"
    );
    assert_eq!(s.target("body-a"), Some(body));
    assert!(s.target("body-b").is_none());
    assert_eq!(ports.map(|id| s.window_position(id)), positions);
    assert_eq!(s.reader().epoch(), epoch);
    assert!(s.take_revision().is_none());
    s.report_window(ports[0], 0.).unwrap();
    assert_eq!(s.target("body-a"), Some(body));
}

#[test]
fn a_panel_opened_in_a_kept_list_reads_the_local_written_on_that_turn() {
    use exact_plan::EventKind;
    let source = r#"component App:
  view:
    column navigationKey="none" navigationBack="back" position="relative":
      for group in ["one"] key=group:
        LocalTabs()

component LocalTabs:
  state selected = "a"
  state label = "old"
  action open:
    label = "new"
    selected = "b"
  view:
    column:
      row role="tablist":
        button role="tab" aria-controls="panel-a" aria-selected=(selected == "a") aria-label="A" height=24
        button role="tab" aria-controls="panel-b" aria-selected=(selected == "b") aria-label="B" height=24 press=open testId="open"
      if selected == "a":
        column role="tabpanel" id="panel-a" position="static" height=12:
          view navigationKey="none" height=12 testId="body-a"
      list virtualized=true listStyle="none" estimated-item-height=24 height=96 width=120 testId="feed":
        for item in range(100) key=item:
          column height=24 testId=`item-${item}`:
            if item == 0:
              column role="tabpanel" id="panel-b" position="static" height=12 testId="waiting":
                text label navigationKey="none" testId="body-b"
"#;
    let eager = source.replace("virtualized=true", "virtualized=true padding=4");
    let mixed = eager.clone()
        + r#"      list virtualized=true listStyle="none" estimated-item-height=24 height=96 width=120 testId="sibling":
        for j in range(100) key=j:
          view height=24 testId=`sibling-${j}`
"#;
    let deepen = |s: &str| {
        s.replace(
            "        LocalTabs()",
            "        column:\n          for leaf in [1] key=leaf:\n            LocalTabs()",
        )
    };
    let nested = deepen(&mixed);
    let nested_eager = deepen(&eager);
    let selected = nested.replace("state selected = \"a\"", "state selected = \"b\"");
    let development = Links {
        theme: Some(FULL_THEME),
        ..DYNAMIC
    };
    for (source, links, padded, sibling, starts_open) in [
        (source, DYNAMIC, false, false, false),
        (mixed.as_str(), development, true, true, false),
        (eager.as_str(), development, true, false, false),
        (selected.as_str(), development, true, true, true),
        (nested.as_str(), development, true, true, false),
        (nested_eager.as_str(), development, true, false, false),
    ] {
        let plan = contract::compile(source).unwrap();
        assert_eq!(crate::tab_panels(&plan), 2);
        assert!(plan.slots.iter().all(|s| s.owner.is_some()));
        let mut live = panel_windows_with(&plan, links);
        assert_eq!(live.target("item-99").is_some(), padded);
        assert_eq!(live.target("sibling-0").is_some(), sibling);
        assert!(live.target("sibling-99").is_none());
        let port = live.target("feed").unwrap();
        let panel = live.target("waiting").unwrap();
        assert_eq!(live.target("body-a").is_none(), starts_open);
        assert_eq!(live.target("body-b").is_some(), starts_open);
        if let Some(body) = live.target("body-b") {
            assert_eq!(live.reader().get(body).unwrap().text, "old");
            assert_eq!(live.core().layout_output(body).unwrap().parent, Some(panel));
        }
        let open = live.target("open").unwrap();
        live.dispatch(open, EventKind::Press, None).unwrap();
        assert!(live.target("body-a").is_none());
        let body = live
            .target("body-b")
            .unwrap_or_else(|| panic!("missing panel with padded={padded}, sibling={sibling}"));
        assert_eq!(live.reader().get(body).unwrap().text, "new");
        assert_eq!(live.core().layout_output(body).unwrap().parent, Some(panel));
        assert_eq!(live.target("feed"), Some(port));
    }
}

#[test]
fn an_action_removing_a_window_panel_opens_its_siblings_waiting_panel() {
    let source = CROSS_WINDOW_PANELS
        .replace("  state selected", "  state shown = true\n  state selected")
        .replace(
            "  action pick",
            "  action hide\n    shown = false\n  action pick",
        )
        .replacen("if i == 0", "if i == 0 && shown", 1);
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    let second = s.target("second").unwrap();
    let panel = s.target("panel-b").unwrap();
    assert!(s.target("body-a").is_some());
    assert!(s.target("body-b").is_none());
    s.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert!(s.target("body-a").is_none());
    let body = s.target("body-b").unwrap();
    assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
    assert_eq!(s.target("second"), Some(second));
}

fn ordinary_sibling_panel() -> String {
    let second = CROSS_WINDOW_PANELS.find("      list virtualized=true estimated-item-height=24 height=96 width=120 testId=\"second\"").unwrap();
    format!(
        "{}{}",
        &CROSS_WINDOW_PANELS[..second],
        r#"      column position="static" role="tabpanel" id="panel-b" height=12 testId="panel-b"
        view navigationKey="none" height=12 testId="body-b"
"#,
    )
}

#[test]
fn scrolling_opens_an_ordinary_sibling_panel() {
    let source = ordinary_sibling_panel();
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    let port = s.target("first").unwrap();
    let panel = s.target("panel-b").unwrap();
    assert!(s.target("body-a").is_some());
    assert!(s.target("body-b").is_none());
    s.report_window(port, 1_200.).unwrap();
    assert!(s.target("body-a").is_none());
    let body = s.target("body-b").unwrap();
    assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
    assert_eq!(s.window_position(port).unwrap().0, 1_200.);
    s.report_window(port, 0.).unwrap();
    assert_eq!(s.target("body-b"), Some(body));
}

#[test]
fn an_action_opens_an_ordinary_sibling_panel() {
    let source = ordinary_sibling_panel()
        .replace("  state selected", "  state shown = true\n  state selected")
        .replace(
            "  action pick",
            "  action hide\n    shown = false\n  action pick",
        )
        .replacen("if i == 0", "if i == 0 && shown", 1);
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    let port = s.target("first").unwrap();
    let panel = s.target("panel-b").unwrap();
    let position = s.window_position(port);
    assert!(s.target("body-a").is_some());
    assert!(s.target("body-b").is_none());
    s.action(exact_plan::ActionsId(0), &[]).unwrap();
    let body = s.target("body-b").unwrap();
    assert!(s.target("body-a").is_none());
    assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
    assert_eq!(s.window_position(port), position);
}

#[test]
fn a_scroll_checks_its_window_charge_before_opening_a_siblings_panel() {
    let source = CROSS_WINDOW_PANELS
        .replace(
            "  state selected",
            "  state weight = \"\"\n  state selected",
        )
        .replace(
            "  action pick",
            "  action fill(value: string)\n    weight = value\n  action pick",
        )
        .replacen(
            "          column height=24",
            "          column height=24 testId=(i >= 32 ? weight : \"light\")",
            1,
        )
        .replace(
            r#"                view navigationKey="none" height=12 testId="body-b""#,
            r#"                for j in [1] key=(j / i)
                  view height=12 testId="body-b""#,
        )
        + r#"      list virtualized=true estimated-item-height=24 initial-item-count=12 height=96 width=120 testId="retained"
        for i in range(32) key=i
          view height=24 testId=weight
"#;
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    s.action(
        exact_plan::ActionsId(0),
        &[exact_plan::Value::str(&"x".repeat(4 * 1024 * 1024))],
    )
    .unwrap();
    while let Some(revision) = s.take_revision() {
        s.acknowledge(revision.epoch).unwrap();
    }
    let epoch = s.reader().epoch();
    let port = s.target("first").unwrap();
    let at = p
        .regions
        .iter()
        .position(|row| row.parent.is_some_and(|id| crate::lists::enabled(&p, id)))
        .unwrap() as u32;
    let anchor = s.window_position(port);
    let panel = s.target("body-a").unwrap();
    let refused = s.report_window(port, 1_200.).err().expect("refused window");
    assert!(
        matches!(refused, ActionError::Trap(Trap::Reader {
        site: exact_core_eval::ReadSite::Region(region), ref cause,
    }) if region == at && matches!(**cause, Trap::ValueTooLarge { .. })),
        "{refused:?}"
    );
    assert_eq!(s.window_position(port), anchor);
    assert_eq!(s.target("body-a"), Some(panel));
    assert!(s.target("body-b").is_none());
    assert_eq!(s.reader().epoch(), epoch);
    assert!(s.take_revision().is_none());
    s.report_window(port, 24.).unwrap();
}

#[test]
fn a_gated_arm_reports_the_window_that_crosses_the_render_budget() {
    let source = r#"component App
  state shown = false
  state weight = ""
  action show(value: string)
    shown = true
    weight = value
  view
    main navigationKey="none" navigationBack="back" position="relative" width=240 height=480
      row role="tablist"
        button height=24 role="tab" aria-controls="panel-a" aria-selected=true aria-label="A"
      if shown
        column position="relative" role="tabpanel" id="panel-a"
          list listStyle="none" virtualized=true estimated-item-height=24 initial-item-count=12 height=96 width=120 testId="first"
            for i in range(32) key=i
              view height=24 testId=weight
          list listStyle="none" virtualized=true estimated-item-height=24 initial-item-count=12 height=96 width=120 testId="second"
            for i in range(32) key=i
              view height=24 testId=weight
"#;
    let second = r#"          list listStyle="none" virtualized=true estimated-item-height=24 initial-item-count=12 height=96 width=120 testId="second"
            for i in range(32) key=i
              view height=24 testId=weight
"#;
    assert_eq!(source.matches(second).count(), 1);
    // One window with earlier enclosing bytes exercises the gate's own charge.
    let with_outer = source.replace(second, "").replace(
        r#"role="tabpanel" id="panel-a""#,
        r#"role="tabpanel" id="panel-a" testId=(weight + weight + weight + weight + weight + weight)"#,
    );
    for (source, two_windows) in [(source, true), (with_outer.as_str(), false)] {
        let p = contract::compile(source).unwrap();
        let mut s = panel_windows(&p);
        let epoch = s.reader().epoch();
        let at = p
            .regions
            .iter()
            .rposition(|r| r.parent.is_some_and(|id| crate::lists::enabled(&p, id)))
            .unwrap() as u32;
        let refused = s
            .action(
                exact_plan::ActionsId(0),
                &[exact_plan::Value::str(&"x".repeat(4 * 1024 * 1024))],
            )
            .unwrap_err();
        assert!(
            matches!(refused, ActionError::Trap(Trap::Reader {
        site: exact_core_eval::ReadSite::Region(region), ref cause,
    }) if region == at && matches!(**cause, Trap::ValueTooLarge { .. })),
            "{refused:?}"
        );
        assert!(s.target("first").is_none());
        assert!(s.target("second").is_none());
        assert_eq!(s.reader().epoch(), epoch);
        s.action(exact_plan::ActionsId(0), &[exact_plan::Value::str("small")])
            .unwrap();
        assert!(s.target("first").is_some());
        assert_eq!(s.target("second").is_some(), two_windows);
    }
}

#[test]
fn scrolling_merges_the_outgoing_and_new_windows_subscriptions() {
    let source = ordinary_sibling_panel()
        .replace(
            r#"position="static" role="tabpanel" id="panel-b""#,
            r#"position="relative" role="tabpanel" id="panel-b""#,
        )
        .replace(
            "  state selected",
            "  state label = \"old\"\n  state selected",
        )
        .replace(
            "  action pick",
            "  action rename\n    label = \"new\"\n  action pick",
        )
        .replace(
            r#"view navigationKey="none" height=12 testId="body-a""#,
            r#"text label navigationKey="none" height=12 testId="body-a""#,
        )
        .replace(
            r#"        view navigationKey="none" height=12 testId="body-b""#,
            r#"
        column position="relative" navigationKey="none" height=96
          list virtualized=true estimated-item-height=24 height=96 width=120 testId="mounted"
            for j in [1] key=j
              text label height=24 testId="body-b""#,
        );
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    let first = s.target("first").unwrap();
    assert!(s.target("body-a").is_some());
    assert!(s.target("mounted").is_none());
    s.report_window(first, 1_200.).unwrap();
    let body = s.target("body-b").unwrap();
    assert!(s.target("body-a").is_none());
    assert_eq!(s.reader().get(body).unwrap().text, "old");
    s.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert_eq!(s.target("body-b"), Some(body));
    assert_eq!(s.reader().get(body).unwrap().text, "new");
}

#[test]
fn an_enclosing_panel_opens_its_selected_nested_panel_in_the_same_turn() {
    use exact_plan::StrId;
    use exact_schema::PropId;

    let source = ordinary_sibling_panel()
        .replace("  state selected", "  state shown = true\n  state selected")
        .replace("  action pick", "  action hide\n    shown = false\n  action pick")
        .replacen("if i == 0", "if i == 0 && shown", 1)
        .replace(r#"        view navigationKey="none" height=12 testId="body-b""#, r#"
        column height=96 testId="inner-root"
          row role="tablist"
            button height=12 role="tab" aria-controls="inner-a" aria-label="Inner A"
            button height=12 role="tab" aria-controls="inner-b" aria-selected=true aria-label="Inner B"
          column position="static" role="tabpanel" id="inner-a"
            view height=12 testId="inner-a-body"
          column position="static" role="tabpanel" id="inner-b" testId="inner-b-panel"
            view height=12 testId="inner-b-body""#);
    let mut p = contract::compile(&source).unwrap();
    // The source surface admits one explicit root. Give the lowered forest a nested
    // root to check selection over all roots it can represent.
    let property = |prop: PropId| p.bindings.iter().find(|row| row.id == prop as u16).unwrap();
    let (key, back) = (
        property(PropId::NavigationKey),
        property(PropId::NavigationBack),
    );
    for name in ["inner-root", "inner-a-body", "inner-b-body"] {
        let node = p
            .nodes
            .iter()
            .position(|node| {
                node.bindings.iter().any(|id| {
                    let binding = p.binding(id);
                    binding.id == PropId::TestId as u16
                        && crate::direct(p.code(binding.expr), Opcode::Str)
                            .is_some_and(|id| p.str(StrId(id)) == name)
                })
            })
            .unwrap();
        let mut bindings: Vec<_> = p
            .node(exact_plan::NodesId(node as u32))
            .bindings
            .iter()
            .map(|id| p.binding(id))
            .collect();
        bindings.push(key);
        if name == "inner-root" {
            bindings.push(back);
        }
        p.nodes.to_mut()[node].bindings = exact_plan::BindingsRange {
            start: p.bindings.len() as u32,
            len: bindings.len() as u32,
        };
        p.bindings.to_mut().extend(bindings);
    }
    assert_eq!(tab_panels(&p), 4);
    for scroll in [false, true] {
        let mut s = panel_windows(&p);
        assert!(s.target("body-a").is_some());
        assert!(s.target("inner-b-panel").is_none());
        if scroll {
            let first = s.target("first").unwrap();
            s.report_window(first, 1_200.).unwrap();
        } else {
            s.action(exact_plan::ActionsId(0), &[]).unwrap();
        }
        let panel = s.target("inner-b-panel").unwrap();
        let body = s
            .target("inner-b-body")
            .expect("the selected nested panel opened");
        assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
        assert!(s.target("inner-a-body").is_none());
        assert!(s.target("body-a").is_none());
    }
}

#[test]
fn opening_a_panel_by_scroll_publishes_the_same_journal_as_an_action() {
    let source = "routes nav\n  tab home \"/\"\n  tab away \"/away\"\n  notfound\n".to_owned()
        + &ordinary_sibling_panel()
            .replace("  state selected", "  state shown = true\n  state selected")
            .replace("  action pick", "  action hide\n    shown = false\n  action pick")
            .replacen("if i == 0", "if i == 0 && shown", 1)
            .replace(r#"view navigationKey="none" height=12 testId="body-b""#,
                  r#"text top(select(nav, "missing")).url navigationKey="none" height=12 testId="body-b""#);
    let p = contract::compile(&source).unwrap();
    let mut action_lines = Vec::new();
    for scroll in [false, true] {
        let mut s = panel_windows(&p);
        let before = s.journal().len();
        assert!(s.target("body-b").is_none());
        let epoch = s.reader().epoch();
        let aborted = state::work_tests::abort_action(&mut s, exact_plan::ActionsId(0));
        assert!(matches!(
            aborted,
            ActionError::Core(exact_core::CoreVerdict::Refused(
                exact_core::RefusalCause::Fault(exact_core::CoreFault::BudgetExceeded)
            ))
        ));
        assert_eq!(s.journal().len(), before);
        assert!(s.target("body-b").is_none());
        assert_eq!(s.reader().epoch(), epoch);
        if scroll {
            let port = s.target("first").unwrap();
            s.report_window(port, 1_200.).unwrap();
        } else {
            s.action(exact_plan::ActionsId(0), &[]).unwrap();
        }
        let body = s.target("body-b").unwrap();
        assert_eq!(s.reader().get(body).unwrap().text, "/");
        let lines = &s.journal()[before..];
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("router select refused:"), "{lines:?}");
        assert!(lines[0].contains("missing"), "{lines:?}");
        if scroll {
            assert_eq!(lines, action_lines);
        } else {
            action_lines.extend_from_slice(lines);
        }
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn a_tab_fact_has_no_window_path_storage() {
    use super::{Fact, Facts};

    // The five property strings and the two panel and keyed-region sites.
    assert_eq!(std::mem::size_of::<Fact>(), 184);
    assert_eq!(
        std::mem::size_of::<Facts>(),
        std::mem::size_of::<(Vec<Fact>, Vec<u32>, Vec<String>)>(),
    );
}

/// Kept groups, the first holding a window whose fiftieth row holds panel B and the
/// second holding panel A, which holds the route.
const KEPT_GROUP_PANELS: &str = r#"component App
  state groups = [1, 2]
  state selected = "a"
  action hide
    groups = [1]
  action pick(name: string)
    selected = name
  view
    main navigationKey="none" navigationBack="back" position="relative" width=240 height=480
      row role="tablist"
        button height=24 role="tab" aria-controls="panel-a" aria-selected=(selected == "a") press=pick("a") aria-label="A"
        button height=24 role="tab" aria-controls="panel-b" aria-selected=(selected == "b") press=pick("b") aria-label="B"
      column position="relative"
        for group in groups key=group
          column position="relative"
            if group == 1
              list virtualized=true estimated-item-height=24 height=96 width=120 testId="first"
                for i in range(100) key=i
                  column height=24
                    if i == 50
                      column position="static" role="tabpanel" id="panel-b" height=12 testId="panel-b"
                        view navigationKey="none" height=12 testId="body-b"
            else
              column position="static" role="tabpanel" id="panel-a" height=12
                view navigationKey="none" height=12 testId="body-a"
"#;

/// A panel a scroll mounts waits while another holds the route. When the holder goes,
/// the kept groups' turn reads the window's rows as they stand and opens it.
#[test]
fn a_scroll_revealed_panel_opens_when_the_kept_holder_goes() {
    let p = contract::compile(KEPT_GROUP_PANELS).unwrap();
    let mut s = panel_windows(&p);
    let port = s.target("first").unwrap();
    assert!(s.target("body-a").is_some());
    assert!(s.target("panel-b").is_none());
    s.report_window(port, 1_200.).unwrap();
    let panel = s.target("panel-b").unwrap();
    assert!(s.target("body-b").is_none());
    s.action(exact_plan::ActionsId(0), &[]).unwrap();
    assert!(s.target("body-a").is_none());
    let body = s.target("body-b").expect("the revealed panel opens");
    assert_eq!(s.core().layout_output(body).unwrap().parent, Some(panel));
    assert_eq!(s.window_position(port).unwrap().0, 1_200.);
}

/// Which of the two panel bodies are made.
fn bodies(s: &Session) -> [bool; 2] {
    ["body-a", "body-b"].map(|name| s.target(name).is_some())
}

/// `source` booted with `selected` set to `pick` from the start.
fn picked(source: &str, pick: &str) -> exact_plan::Plan {
    let source = source.replace(
        r#"  state selected = "a""#,
        &format!(r#"  state selected = "{pick}""#),
    );
    contract::compile(&source).unwrap()
}

/// A panel a scroll mounted waits while another holds the route; its tab picked after the
/// scroll runs the windows' selection again, since it read the tab, and the session equals
/// one that had the tab picked before it scrolled. When the holder goes, the panel opens.
#[test]
fn picking_the_tab_of_a_scroll_revealed_panel_equals_picking_it_first() {
    let p = contract::compile(KEPT_GROUP_PANELS).unwrap();
    let mut s = panel_windows(&p);
    let port = s.target("first").unwrap();
    s.report_window(port, 1_200.).unwrap();
    assert!(s.target("panel-b").is_some());
    s.action(exact_plan::ActionsId(1), &[exact_plan::Value::str("b")])
        .unwrap();
    let mut cold = panel_windows(&picked(KEPT_GROUP_PANELS, "b"));
    let port = cold.target("first").unwrap();
    cold.report_window(port, 1_200.).unwrap();
    assert_eq!(bodies(&s), bodies(&cold));
    for s in [&mut s, &mut cold] {
        s.action(exact_plan::ActionsId(0), &[]).unwrap();
    }
    assert_eq!(bodies(&s), [false, true]);
    assert_eq!(bodies(&s), bodies(&cold));
}

/// A scroll that takes the route's panel out of its window opens the ordinary sibling
/// panel; picking a tab neither panel answers then leaves the session as one that had it
/// picked before the scroll.
#[test]
fn picking_an_unanswered_tab_after_a_scroll_equals_picking_it_first() {
    let source = ordinary_sibling_panel();
    let p = contract::compile(&source).unwrap();
    let mut s = panel_windows(&p);
    let port = s.target("first").unwrap();
    s.report_window(port, 1_200.).unwrap();
    assert_eq!(bodies(&s), [false, true]);
    s.action(exact_plan::ActionsId(0), &[exact_plan::Value::str("c")])
        .unwrap();
    let mut cold = panel_windows(&picked(&source, "c"));
    let port = cold.target("first").unwrap();
    cold.report_window(port, 1_200.).unwrap();
    assert_eq!(bodies(&s), bodies(&cold));
    s.report_window(s.target("first").unwrap(), 0.).unwrap();
    cold.report_window(cold.target("first").unwrap(), 0.)
        .unwrap();
    assert_eq!(bodies(&s), bodies(&cold));
}

/// Panel B scrolled out of its window, its tab picked, and scrolled back: the session
/// equals one that had the tab picked before it scrolled.
#[test]
fn a_panel_picked_while_scrolled_out_equals_picking_it_first() {
    let p = contract::compile(CROSS_WINDOW_PANELS).unwrap();
    let mut s = panel_windows(&p);
    let second = s.target("second").unwrap();
    s.report_window(second, 1_200.).unwrap();
    assert!(s.target("panel-b").is_none());
    s.action(exact_plan::ActionsId(0), &[exact_plan::Value::str("b")])
        .unwrap();
    s.report_window(second, 0.).unwrap();
    let mut cold = panel_windows(&picked(CROSS_WINDOW_PANELS, "b"));
    let port = cold.target("second").unwrap();
    cold.report_window(port, 1_200.).unwrap();
    cold.report_window(port, 0.).unwrap();
    assert_eq!(bodies(&s), bodies(&cold));
}

/// A banner beside a tablist, its first panel in a window's first row and its second
/// beside the window; every row reads a route the router refuses.
const BANNER_BESIDE_WINDOW_PANELS: &str = r#"routes nav:
  tab home "/"
  tab away "/away"
  notfound
component App:
  state selected = "a"
  state banner = false
  state count = 0
  action pick(name: string):
    selected = name
  action toggle:
    banner = !banner
  action increment:
    count = count + 1
  view:
    main navigationKey="none" navigationBack="back" position="relative" width=240 height=480:
      if banner:
        view height=12 testId="banner"
      text `${count}` height=12 testId="count"
      row role="tablist":
        button height=24
          role="tab"
          aria-controls="panel-a"
          aria-selected=(selected == "a")
          press=pick("a")
          aria-label="A"
        button height=24
          role="tab"
          aria-controls="panel-b"
          aria-selected=(selected == "b")
          press=pick("b")
          aria-label="B"
      list virtualized=true estimated-item-height=24 height=96 width=120 testId="first":
        for i in range(100) key=i:
          column height=24:
            text top(select(nav, "missing")).url height=12 testId=`row-${i}`
            if i == 0:
              column position="static" role="tabpanel" id="panel-a" height=12:
                view navigationKey="none" height=12 testId="body-a"
      column position="static" role="tabpanel" id="panel-b" height=12 testId="panel-b":
        view navigationKey="none" height=12 testId="body-b"
"#;

/// Toggling the banner or counting beside an untouched window renders the enclosing
/// region again, and the selection reads the window's rows from their retained facts: no
/// window row renders, the rows' refused route journals nothing, and the session equals one
/// booted with the banner shown.
#[test]
fn a_banner_beside_a_tabbed_window_renders_no_window_row() {
    let turns = banner_beside_a_tabbed_window(false);
    for (action, journaled, previewed) in turns {
        assert_eq!(journaled, 0, "{action:?}: lines journaled");
        assert_eq!(previewed, 0, "{action:?}: window rows previewed");
    }
}

/// Seed: a whole render that previews the window's rows for the selection renders them and
/// journals their refused route again.
#[test]
fn seeded_window_previews_render_rows_and_journal() {
    let turns = banner_beside_a_tabbed_window(true);
    assert!(
        turns.iter().all(|(_, journaled, _)| *journaled == 1),
        "{turns:?}"
    );
    assert!(
        turns.iter().all(|(_, _, previewed)| *previewed >= 4),
        "{turns:?}"
    );
}

/// Each turn's action, the lines it journaled and the window rows its renders previewed.
fn banner_beside_a_tabbed_window(seed: bool) -> Vec<(exact_plan::ActionsId, usize, usize)> {
    let p = contract::compile(BANNER_BESIDE_WINDOW_PANELS).unwrap();
    let mut s = panel_windows(&p);
    if seed {
        s.preview_window_panels();
    }
    assert_eq!(bodies(&s), [true, false]);
    let refused = |s: &Session| {
        let lines = s.journal().iter();
        lines
            .filter(|l| l.starts_with("router select refused:"))
            .count()
    };
    assert_eq!(refused(&s), 1, "{:?}", s.journal());
    let mounted: Vec<_> = (0..4)
        .map(|i| s.target(&format!("row-{i}")).unwrap())
        .collect();
    let mut turns = Vec::new();
    for action in [1, 2, 1, 1].map(exact_plan::ActionsId) {
        let (journal, previews) = (s.journal().len(), s.window_previews());
        s.action(action, &[]).unwrap();
        let journaled = s.journal().len() - journal;
        turns.push((action, journaled, s.window_previews() - previews));
        assert_eq!(bodies(&s), [true, false], "{action:?}");
        let rows: Vec<_> = (0..4)
            .map(|i| s.target(&format!("row-{i}")).unwrap())
            .collect();
        assert_eq!(rows, mounted, "{action:?}");
    }
    assert!(s.target("banner").is_some());
    let shown =
        BANNER_BESIDE_WINDOW_PANELS.replace("  state banner = false", "  state banner = true");
    let mut cold = panel_windows(&contract::compile(&shown).unwrap());
    assert!(cold.target("banner").is_some());
    assert_eq!(bodies(&s), bodies(&cold));
    // Picking B after the kept renders equals picking it in a session booted with the
    // banner shown.
    let pick = [exact_plan::Value::str("b")];
    for s in [&mut s, &mut cold] {
        s.action(exact_plan::ActionsId(0), &pick).unwrap();
    }
    assert_eq!(bodies(&s), bodies(&cold));
    turns
}

/// [`KEPT_GROUP_PANELS`] with the root's route key read from the picked tab: picking B
/// moves the route off panel A's body, so the panel a scroll mounted no longer waits on a
/// holder.
fn rekeyed_group_panels() -> String {
    KEPT_GROUP_PANELS.replace(
        r#"main navigationKey="none""#,
        r#"main navigationKey=(selected == "b" ? "b" : "none")"#,
    )
}

/// Scroll until panel B is mounted, then pick B: no outer row changes and no window's facts
/// change, and only the cells the last selection read show that it must run again. Panel B
/// opens, as in a session that picked B before it scrolled.
#[test]
fn picking_a_rekeyed_tab_after_a_scroll_opens_its_mounted_panel() {
    assert_eq!(scroll_then_pick_rekeyed(false), [true, true]);
}

/// Seed: without the cells the last selection read, the pick runs no selection and panel B
/// stays shut.
#[test]
fn seeded_selection_without_its_cells_leaves_the_panel_shut() {
    assert_eq!(scroll_then_pick_rekeyed(true), [true, false]);
}

fn scroll_then_pick_rekeyed(seed: bool) -> [bool; 2] {
    let source = rekeyed_group_panels();
    let mut s = panel_windows(&contract::compile(&source).unwrap());
    if seed {
        s.forget_selection_cells();
    }
    let port = s.target("first").unwrap();
    s.report_window(port, 1_200.).unwrap();
    assert!(s.target("panel-b").is_some());
    assert_eq!(bodies(&s), [true, false]);
    s.action(exact_plan::ActionsId(1), &[exact_plan::Value::str("b")])
        .unwrap();
    let mut cold = panel_windows(&picked(&source, "b"));
    let port = cold.target("first").unwrap();
    cold.report_window(port, 1_200.).unwrap();
    assert_eq!(bodies(&cold), [true, true]);
    bodies(&s)
}
