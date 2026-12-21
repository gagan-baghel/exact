use super::*;

#[test]
fn seeded_copy_keeps_the_last_blank_when_pasting_a_column() {
    let table = "4\t1\n\t2\n\t3";
    let (mut app, rx) = open_with_wake(table);
    let (send, copied) = mpsc::channel();
    app.host
        .on_copy(move |text| send.send(text.to_owned()).unwrap());
    click(&mut app, "column-A");
    click(&mut app, "copy");
    let text = copied.try_recv().unwrap();
    assert_eq!(text, "4\n\n\n");
    click(&mut app, "column-B");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let change = draft.replace(0..0, &text).unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "4\t4\n\t\n\t");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), table);
}

#[test]
fn seeded_copy_counts_the_last_blank_at_the_byte_limit() {
    let rows = format!("{}x\n", "茶".repeat(85)).repeat(254);
    for length in [241, 242] {
        let input = format!("{rows}{}\n=1/3\n\n", "x".repeat(length));
        let mut app = open(&input);
        let (send, copied) = mpsc::channel();
        app.host
            .on_copy(move |text| send.send(text.to_owned()).unwrap());
        click(&mut app, "all");
        assert_eq!(app.host.find("copy-limit").is_some(), length == 242);
        click(&mut app, "copy");
        if length == 241 {
            let text = copied.try_recv().unwrap();
            assert_eq!(text.len(), 65536);
            assert!(text.ends_with("\n\n"));
        } else {
            assert!(copied.try_recv().is_err());
        }
        click(&mut app, "toggle");
        click(&mut app, "copy");
        assert_eq!(copied.try_recv().unwrap(), input);
    }
}

#[test]
fn seeded_overlapping_fills_keep_the_last_source_at_the_edit_limit() {
    let mut edits = Vec::new();
    for n in 1..=64 {
        edits.push(format!(
            r#"Edit(row=0, column=0, text="{n}", fill="", height=1, width=1)"#
        ));
        edits.push(
            r#"Edit(row=0, column=0, text="", fill="down", height=512, width=12)"#.to_owned(),
        );
    }
    let app = include_str!("../../../../apps/sheet/app.contract")
        .replace(
            "state revisions: Edit[] = []",
            &format!("state revisions: Edit[] = [{}]", edits.join(",")),
        )
        .replace("state applied = 0", "state applied = 128");
    let input = Source {
        text: format!("0\t=A1*2{}\n{}", "\t".repeat(10), "1\n".repeat(511)),
        csv: false,
    };
    let (mut app, rx) = start(contract::compile(&app).unwrap(), input);
    assert_eq!(app.host.text("value-B2").as_deref(), Some("128"));
    assert!(export(&mut app).ends_with(&format!("64\t=A512*2{}", "\t".repeat(10))));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-B2").as_deref(), Some("126"));
}

#[test]
fn seeded_a_covering_fill_in_the_other_direction_needs_the_previous_edge() {
    let (mut app, rx) = open_with_wake("1\t2\t3\n4\t5\t6");
    let ctrl = Held {
        control: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke("a", ctrl, false), |f, _| Ok(f))
        .unwrap();
    for id in ["fill-down", "fill-right"] {
        click(&mut app, id);
        settle(&mut app, &rx);
    }
    assert_eq!(export(&mut app), "1\t1\t1\n1\t1\t1");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "1\t2\t3\n1\t2\t3");
}

#[test]
fn seeded_sum_writes_one_live_formula_only_after_an_explicit_range() {
    let source = "2\t=A1*3\t\n8\t1\t4\n\t5\t=C4\n0\t0\t";
    let (mut app, rx) = open_with_wake(source);
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    let select = |app: &mut Display<Table>, cell, key| {
        click(app, cell);
        app.dispatch(Input::Stroke(key, shift, false), |f, _| Ok(f))
            .unwrap();
    };
    select(&mut app, "A2", "ArrowUp");
    click(&mut app, "sum");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("address").as_deref(), Some("A3"));
    assert_eq!(app.host.text("result").as_deref(), Some("10"));
    assert_eq!(app.host.focus(), app.host.find("selection"));
    assert!(export(&mut app).contains("\n=SUM(A1:A2)\t"));
    select(&mut app, "A1", "ArrowDown");
    assert!(app.host.find("sum").is_none());
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), source);
    select(&mut app, "A1", "ArrowRight");
    click(&mut app, "sum");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("expression").as_deref(), Some("=SUM(A1:B1)"));
    assert_eq!(app.host.text("result").as_deref(), Some("8"));
    click(&mut app, "A1");
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("0"));
    select(&mut app, "C2", "ArrowDown");
    click(&mut app, "sum");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("result").as_deref(), Some("#CYCLE!"));
}

#[test]
fn seeded_sum_does_not_redirect_a_pending_paste() {
    let (mut app, _) = open_with_wake("2\t3\t");
    app.dispatch(
        Input::Stroke(
            "ArrowRight",
            Held {
                shift: true,
                ..Held::default()
            },
            false,
        ),
        |f, _| Ok(f),
    )
    .unwrap();
    let stale = pointer(&app, "sum").map(|input| app.targets().capture(input));
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let edit = draft.replace(0..0, "4\t5").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    assert!(app.host.find("sum").is_none());
    for message in stale {
        app.deliver(message, |f, _| Ok(f)).unwrap();
    }
    assert_eq!(app.host.text("range").as_deref(), Some("A1:B1"));
    assert_eq!(app.host.field_text(face.field.node), "4\t5");
    assert_eq!(app.host.title(), Some("Sheet"));
}

#[test]
fn seeded_sheet_returns_rows_from_the_first_change_or_formula() {
    // Show the actual worker row count without changing the shipping UI.
    let plan = include_str!("../../../../apps/sheet/app.contract").replace(
        "text active.address color=",
        "text `${sheet.rows.length}:${active.address}` color=",
    );
    let source = "Item,Price,Qty\n\"朝,茶\",4,7\n🦊,6,2\nSum,3,=B2*B3\nEnd,8,9";
    let (mut app, rx) = start(
        contract::compile(&plan).unwrap(),
        Source {
            text: source.into(),
            csv: true,
        },
    );
    let check = |app: &Display<Table>, expected: &str| {
        assert_eq!(app.host.text("address").as_deref(), Some(expected));
    };
    check(&app, "5:A1");
    click(&mut app, "B3");
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    check(&app, "3:B3");
    assert_eq!(app.host.text("value-C4").as_deref(), Some("0"));
    let cleared = export(&mut app);
    assert_eq!(
        cleared,
        "Item\tPrice\tQty\n朝,茶\t4\t7\n🦊\t\t2\nSum\t3\t=B2*B3\nEnd\t8\t9"
    );
    click(&mut app, "B5");
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    check(&app, "2:B5");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    check(&app, "2:B5");
    assert_eq!(export(&mut app), cleared);
    click(&mut app, "redo");
    settle(&mut app, &rx);
    check(&app, "2:B5");
    assert!(export(&mut app).ends_with("End\t\t9"));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    click(&mut app, "B2");
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let change = draft.replace(0..0, "=B5*2").unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    app.host.press(app.host.find("apply").unwrap()).unwrap();
    if app.host.unanswered() != 0 {
        assert_eq!(app.host.text("value-B2").as_deref(), Some("4"));
    }
    app.dispatch(Input::Tick, |f, _| Ok(f)).unwrap();
    settle(&mut app, &rx);
    check(&app, "5:B2");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("16"));
    click(&mut app, "B5");
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    check(&app, "5:B5");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("0"));
}

#[test]
fn seeded_last_row_edit_counts_the_retained_utf8_bytes_for_copy_and_export() {
    let row = format!("{}xy{}\n", "茶".repeat(38), "\t".repeat(11));
    let source = format!("{}{}1", row.repeat(511), "\t".repeat(11));
    let (mut app, rx) = open_with_wake(&source);
    app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let change = draft.replace(0..0, &"茶".repeat(40)).unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("address").as_deref(), Some("L512"));
    click(&mut app, "all");
    assert!(app.host.find("copy-limit").is_some());
    click(&mut app, "toggle");
    assert!(app.host.find("copy-limit").is_some());
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert!(app.host.find("copy-limit").is_none());
    assert_eq!(export(&mut app), source);
}

fn pair(app: &mut Display<Table>, first: &'static str, second: Input) -> bool {
    let targets = app.targets();
    let mut next = Some(targets.capture(second));
    let mut pending = None;
    let event = app
        .sample(
            targets.capture(Input::Stroke(first, Held::default(), false)),
            &mut pending,
            || next.take(),
        )
        .unwrap();
    app.deliver(event, |f, _| Ok(f)).unwrap();
    if let Some(input) = pending.or(next) {
        app.deliver(input, |f, _| Ok(f)).unwrap();
        return false;
    }
    true
}

#[test]
fn seeded_grid_takes_end_and_left_from_one_frame() {
    let data = "1\t2\t3\t4\t5\t6\t7\t8\t9\t10\t4\t=K512*2\n".repeat(512);
    let mut app = open(&data);
    click(&mut app, "B2");
    assert_eq!(app.host.focus(), app.host.find("selection"));
    for (first, second, address) in [
        ("End", "ArrowLeft", "K512"),
        ("Home", "ArrowRight", "B1"),
        ("ArrowDown", "ArrowDown", "B3"),
        ("End", "ArrowUp", "L511"),
        ("Home", "ArrowDown", "A2"),
    ] {
        assert!(pair(
            &mut app,
            first,
            Input::Stroke(second, Held::default(), false)
        ));
        assert_eq!(app.host.text("address").as_deref(), Some(address));
    }
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    for other in [
        Input::Stroke("ArrowLeft", shift, false),
        Input::Stroke("ArrowLeft", Held::default(), true),
        Input::Stroke("Delete", Held::default(), false),
        Input::Tick,
    ] {
        click(&mut app, "B2");
        assert!(!pair(&mut app, "End", other));
        assert_eq!(app.host.text("address").as_deref(), Some("L512"));
        assert_eq!(app.host.title(), Some("Sheet"));
        app.dispatch(Input::Stroke("Home", Held::default(), false), |f, _| Ok(f))
            .unwrap();
    }
}

#[test]
fn seeded_grid_respects_the_focused_owner_and_other_shortcuts() {
    let source = include_str!("../../../../apps/sheet/app.contract");
    let left = || Input::Stroke("ArrowLeft", Held::default(), false);
    for plan in [
        source.replace(
            "      activeRow = r\n",
            "      refresh sheet\n      activeRow = r\n",
        ),
        source.replace(
            "aria-keyshortcuts=\"F5\"",
            "aria-keyshortcuts=\"ArrowLeft\"",
        ),
        source.replace(
            "focus(\"selection\")\n      scrollIntoView",
            "focus(\"draft\")\n      scrollIntoView",
        ),
    ] {
        assert_ne!(source, plan);
        let (mut app, _) = start(
            contract::compile(&plan).unwrap(),
            Source {
                text: "1\t2\n3\t4".into(),
                csv: false,
            },
        );
        click(&mut app, "A2");
        assert!(!pair(&mut app, "End", left()));
        assert_eq!(app.host.text("address").as_deref(), Some("B2"));
    }
    let mut app = open("1\t2\n3\t4");
    click(&mut app, "draft");
    assert!(!pair(&mut app, "End", left()));
    assert_eq!(app.host.text("address").as_deref(), Some("A1"));
}
