use super::*;

fn extend(app: &mut Display<Table>, key: &'static str) {
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke(key, shift, false), |f, _| Ok(f))
        .unwrap();
}

#[test]
fn seeded_sort_keeps_sum_in_place_when_both_commands_are_available() {
    let position = |table: &str| {
        let mut app = open(table);
        extend(&mut app, "ArrowDown");
        let [Input::Down(x, y), _] = pointer(&app, "sum") else {
            unreachable!()
        };
        (x, y)
    };
    assert_eq!(position("8\t2\n1\t3\n\t4"), position("8\t2\n1\t3\n\t=4"));
}

#[test]
fn seeded_sort_moves_whole_records_and_preserves_ties_and_spelling() {
    let heading = "Name\tPrice\tC\tD\tE\tF\tCode";
    let records = [
        "Oak\t9007199254740993\t\t\t\t\t01",
        "Ash\t02.0\t\t\t\t\t02",
        "Elm\t\t\t\t\t\t03",
        "Pine\t+2\t\t\t\t\t04",
        "Palm\t9007199254740992\t\t\t\t\t05",
    ];
    let table = |order: [usize; 5]| format!("{heading}\n{}", order.map(|i| records[i]).join("\n"));
    let original = table([0, 1, 2, 3, 4]);
    let (mut app, rx) = open_with_wake(&original);
    click(&mut app, "B2");
    for _ in 0..4 {
        app.dispatch(
            Input::Stroke("ArrowDown", Held::default(), false),
            |f, _| Ok(f),
        )
        .unwrap();
    }
    for _ in 0..4 {
        extend(&mut app, "ArrowUp");
    }
    assert_eq!(app.host.text("range").as_deref(), Some("B2:B6"));
    assert!(app.host.find("sort").is_some(), "offer whole-row sort");
    click(&mut app, "sort");
    settle(&mut app, &rx);
    assert_eq!(
        app.host.text("sort-target").as_deref(),
        Some("Sort A2:G6 by B")
    );
    assert_eq!(app.host.title(), Some("Sheet"));
    click(&mut app, "ascending");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), table([1, 3, 4, 0, 2]));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), original);
    click(&mut app, "redo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), table([1, 3, 4, 0, 2]));
    click(&mut app, "sort");
    settle(&mut app, &rx);
    assert_eq!(
        app.host.text("sort-last").as_deref(),
        Some("Last · (blank)")
    );
    click(&mut app, "descending");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), table([0, 4, 1, 3, 2]));
}

#[test]
fn seeded_sort_materializes_fills_and_checks_formulas_outside_the_selection() {
    let (mut app, rx) = open_with_wake("3\tBlue\n1\tOld\n2\tRed");
    click(&mut app, "B1");
    extend(&mut app, "ArrowDown");
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    click(&mut app, "column-A");
    click(&mut app, "sort");
    settle(&mut app, &rx);
    click(&mut app, "ascending");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "1\tBlue\n2\tRed\n3\tBlue");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "3\tBlue\n1\tBlue\n2\tRed");
    let mut other = open("3\tBlue\n1\tOld\n2\t=A1");
    extend(&mut other, "ArrowDown");
    assert!(other.host.find("sort").is_none());
}

#[test]
fn seeded_sort_cancels_on_movement_or_typing_and_never_applies_a_draft() {
    let (mut app, rx) = open_with_wake("z\nA\na\n-10.01\n-10.1\n0\n-.5");
    click(&mut app, "column-A");
    click(&mut app, "sort");
    settle(&mut app, &rx);
    let [down, up] = pointer(&app, "ascending");
    let show = |frame, _| Ok(frame);
    app.dispatch(down, show).unwrap();
    extend(&mut app, "ArrowDown");
    app.dispatch(up, show).unwrap();
    assert!(app.host.find("ascending").is_none());
    assert_eq!(app.host.title(), Some("Sheet"));
    click(&mut app, "column-A");
    click(&mut app, "sort");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let edit = draft.replace(0..0, "keep").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), show).unwrap();
    settle(&mut app, &rx);
    assert!(app.host.find("ascending").is_none());
    click(&mut app, "sort");
    settle(&mut app, &rx);
    click(&mut app, "descending");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "0\n-.5\n-10.01\n-10.1\nz\nA\na");
    assert_eq!(app.host.field_text(face.field.node), "keep");
}

#[test]
fn seeded_sort_reaches_the_last_row_and_keeps_the_next_edit_with_its_address() {
    let rows = |n| format!("{n}\tRow {n}");
    let original = (1..=512).rev().map(rows).collect::<Vec<_>>().join("\n");
    let (mut app, rx) = open_with_wake(&original);
    click(&mut app, "column-A");
    click(&mut app, "sort");
    settle(&mut app, &rx);
    click(&mut app, "ascending");
    settle(&mut app, &rx);
    let sorted = (1..=512).map(rows).collect::<Vec<_>>().join("\n");
    assert_eq!(export(&mut app), sorted);
    app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), sorted.trim_end_matches("Row 512"));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), sorted);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), original);
}

#[test]
fn seeded_sort_and_fill_keep_all_records_at_the_edit_limit() {
    let mut edits = Vec::new();
    for _ in 0..64 {
        edits.push(r#"Edit(row=0, column=1, text="", fill="down", height=512, width=11)"#);
        edits.push(r#"Edit(row=0, column=0, text="1,0", fill="sort", height=2, width=1)"#);
    }
    let source = include_str!("../../../../apps/sheet/app.contract")
        .replace(
            "state revisions: Edit[] = []",
            &format!("state revisions: Edit[] = [{}]", edits.join(",")),
        )
        .replace("state applied = 0", "state applied = 128");
    let input = Source {
        text: format!("1{}\n2\n{}", "\tA".repeat(11), "3\n".repeat(510)),
        csv: false,
    };
    let (mut app, rx) = start(contract::compile(&source).unwrap(), input);
    let table = export(&mut app);
    assert!(table.starts_with(&format!("1{}\n2", "\tA".repeat(11))));
    assert!(table.ends_with(&format!("3{}", "\tA".repeat(11))));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert!(export(&mut app).starts_with(&format!("2{}\n1", "\tA".repeat(11))));
}
