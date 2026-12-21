use super::*;
use exact_windows::{Display, Held, Input};
use std::{sync::mpsc, time::Duration};

#[path = "history.rs"]
mod history;
#[path = "../document/retry.rs"]
mod retry;
#[path = "sort.rs"]
mod sort;

fn open(text: &str) -> Display<Table> {
    open_with_wake(text).0
}

fn open_with_wake(text: &str) -> (Display<Table>, mpsc::Receiver<()>) {
    open_snapshot(Source {
        text: text.to_owned(),
        csv: false,
    })
}

fn open_snapshot(input: Source) -> (Display<Table>, mpsc::Receiver<()>) {
    start(plan().unwrap(), input)
}

fn start(plan: Plan, input: Source) -> (Display<Table>, mpsc::Receiver<()>) {
    let calls = Table::new(&plan, input).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut display = Display::with_calls(plan, calls, (640, 480), 96, move || {
        let _ = tx.send(());
    })
    .unwrap();
    let show = |frame, _| Ok(frame);
    display.dispatch(Input::Expose, show).unwrap();
    settle(&mut display, &rx);
    (display, rx)
}

fn settle(display: &mut Display<Table>, rx: &mpsc::Receiver<()>) {
    while display.host.unanswered() != 0 {
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        display.dispatch(Input::Tick, |f, _| Ok(f)).unwrap();
    }
    assert!(display.host.find("failed").is_none(), "calculation failed");
}

#[test]
fn seeded_close_keeps_newer_drafts_and_leaves_save_available() {
    let show = |frame, _| Ok(frame);
    assert!(!open("2").dispatch(Input::Close, show).unwrap());
    let (mut app, wake) = open_with_wake("2\t=A1*3");
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let edit = draft.replace(0..0, "5").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), show).unwrap();
    for _ in 0..2 {
        assert!(app.dispatch(Input::Close, show).unwrap());
        assert_eq!(app.host.focus(), Some(app.host.find("keep").unwrap()));
    }
    let stale = pointer(&app, "discard").map(|input| app.targets().capture(input));
    let edit = draft.replace(0..1, "7").unwrap().unwrap();
    assert!(app.deliver(app.targets().edit(edit), show).unwrap());
    for message in stale {
        assert!(app.deliver(message, show).unwrap());
    }
    assert!(app.host.find("discard").is_none());
    assert_eq!(app.host.field_text(face.field.node), "7");
    assert!(app.dispatch(Input::Close, show).unwrap());
    let key = |name| Input::Stroke(name, Held::default(), false);
    assert!(app.dispatch(key("Escape"), show).unwrap());
    assert!(app.host.find("discard").is_none());
    click(&mut app, "apply");
    settle(&mut app, &wake);
    assert!(app.dispatch(Input::Close, show).unwrap());
    click(&mut app, "keep");
    assert_eq!(export(&mut app), "7\t=A1*3");
    assert!(app.dispatch(Input::Close, show).unwrap());
    assert!(app.dispatch(key("Tab"), show).unwrap());
    assert_eq!(app.host.focus(), app.host.find("discard"));
    assert!(app
        .dispatch(Input::Stroke("Enter", Held::default(), true), show)
        .unwrap());
    assert!(!app.dispatch(key("Enter"), show).unwrap());
}

#[test]
fn seeded_close_discard_requires_a_current_confirmation() {
    let (mut app, wake) = open_with_wake("2");
    click(&mut app, "clear-cells");
    settle(&mut app, &wake);
    let show = |frame, _| Ok(frame);
    assert!(app.dispatch(Input::Close, show).unwrap());
    click(&mut app, "undo");
    settle(&mut app, &wake);
    assert!(app.host.find("discard").is_none());
    click(&mut app, "redo");
    settle(&mut app, &wake);
    assert!(app.dispatch(Input::Close, show).unwrap());
    let [down, up] = pointer(&app, "discard");
    assert!(app.dispatch(down, show).unwrap());
    assert!(!app.dispatch(up, show).unwrap());
}

#[test]
fn seeded_retry_recalculates_the_edit_and_preserves_the_draft() {
    let app = retry::run(
        Source {
            text: "2\t=A1*3".into(),
            csv: false,
        },
        2,
        |app| {
            let (face, shown) = app.input_face().unwrap();
            let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
            let edit = draft.replace(0..0, "5").unwrap().unwrap();
            app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
            app.host.press(app.host.find("apply").unwrap()).unwrap();
            app.dispatch(Input::Tick, |f, _| Ok(f)).unwrap();
        },
    );
    assert_eq!(app.host.text("value-B1").as_deref(), Some("15"));
    let (face, _) = app.input_face().unwrap();
    assert_eq!(app.host.field_text(face.field.node), "5");
    assert_eq!(app.host.title(), Some("Sheet — Unsaved changes"));
}

#[test]
fn seeded_sheet_calculates_a_table_and_navigates_without_editing() {
    let mut display = open("Tea\t3\t2.50\t=B1*C1\nBread\t4\t3\t=B2*C2\nTotal\t\t\t=SUM(D1:D2)");
    let show = |f, _| Ok(f);
    assert_eq!(display.host.text("value-D3").as_deref(), Some("19.5"));
    for name in [
        "ArrowDown",
        "ArrowDown",
        "ArrowRight",
        "ArrowRight",
        "ArrowRight",
    ] {
        display
            .dispatch(Input::Stroke(name, Held::default(), false), show)
            .unwrap();
    }
    assert_eq!(display.host.text("address").as_deref(), Some("D3"));
    assert_eq!(
        display.host.text("expression").as_deref(),
        Some("=SUM(D1:D2)")
    );
    display
        .dispatch(Input::Stroke("F5", Held::default(), false), show)
        .unwrap();
    assert_eq!(
        display.host.text("value-D3").as_deref(),
        Some("=SUM(D1:D2)")
    );
}

#[test]
fn seeded_numeric_columns_align_results_but_keep_formula_sources_readable() {
    let mut app = open("Item\tUnits\tPrice\tRevenue\nTea\t-12\t.75\t=B2*C2\n7kg\t0\t=1/0\t");
    let right = |app: &Display<Table>, address: &str| {
        let node = app.host.find(&format!("value-{address}")).unwrap();
        app.host
            .snapshot()
            .row::<exact_scene::TextStyle>(node)
            .is_some_and(|row| row.0.alignment == 3)
    };
    for address in ["B2", "C2", "D2", "B3"] {
        assert!(right(&app, address), "number in {address}");
    }
    for address in ["B1", "A2", "A3", "C3"] {
        assert!(!right(&app, address), "label or error in {address}");
    }
    click(&mut app, "toggle");
    assert!(!right(&app, "D2"));
    assert!(right(&app, "B2"));
    assert_eq!(app.host.text("value-D2").as_deref(), Some("=B2*C2"));
}

#[test]
fn seeded_range_functions_skip_headings_and_blanks_but_keep_zero_and_errors() {
    let display = open(concat!(
        "Price\tUnits\t=sum(A1:B3)\t=average(A1:B3)\t=MIN(A1:B3)\t=MAX(A1:B3)\n",
        "-2\t0\t=COUNT(A1:B3)\t=AVERAGE(A1:B1)\t=COUNT(A1:B1)\t=MAX(A1:B1)\n",
        "\t=3*4\t=SUM(A1:B3)/COUNT(A1:B3)\t=1/0\t=MIN(D3:D3)\t=MAX(F3:F3)\n",
        "=A1\t=AVERAGE(A2:A3)\t=MIN(B3:B3)\t=MAX(A2:A3)\t=SUM(A1:A5)\t=MIN(B3:A2)"
    ));
    for (address, expected) in [
        ("C1", "10"),
        ("D1", "3.33333333333"),
        ("E1", "-2"),
        ("F1", "12"),
        ("C2", "3"),
        ("D2", "#DIV/0!"),
        ("E2", "0"),
        ("F2", "0"),
        ("C3", "3.33333333333"),
        ("E3", "#DIV/0!"),
        ("F3", "#CYCLE!"),
        ("A4", "#VALUE!"),
        ("B4", "-2"),
        ("C4", "12"),
        ("D4", "-2"),
        ("E4", "#REF!"),
        ("F4", "#REF!"),
    ] {
        assert_eq!(
            display.host.text(&format!("value-{address}")).as_deref(),
            Some(expected),
            "{address}"
        );
    }
}

#[test]
fn seeded_fill_right_shifts_columns_then_fills_down_from_the_applied_formula() {
    let original = "5\t10\t20\t30\n7\t=SUM($A$1:a$1)+$A2\t\t\n8\tA1\t\t\n9\t=Z1\t\t";
    let (mut app, rx) = open_with_wake(original);
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    let ctrl = Held {
        control: true,
        ..Held::default()
    };
    click(&mut app, "D4");
    for key in ["ArrowLeft", "ArrowLeft", "ArrowUp", "ArrowUp"] {
        app.dispatch(Input::Stroke(key, shift, false), |f, _| Ok(f))
            .unwrap();
    }
    assert_eq!(app.host.text("range").as_deref(), Some("B2:D4"));
    app.dispatch(Input::Stroke("r", ctrl, true), |f, _| Ok(f))
        .unwrap();
    assert_eq!(app.host.title(), Some("Sheet"));
    app.dispatch(Input::Stroke("r", ctrl, false), |f, _| Ok(f))
        .unwrap();
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-D2").as_deref(), Some("42"));
    assert_eq!(app.host.text("value-D3").as_deref(), Some("A1"));
    assert_eq!(app.host.text("value-D4").as_deref(), Some("#REF!"));
    let filled = export(&mut app);
    assert!(filled.contains("\t=SUM($A$1:c$1)+$A2\n"));
    assert!(filled.ends_with("\t=Z1\t=AA1\t=AB1"));
    click(&mut app, "fill-right");
    settle(&mut app, &rx);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), original);
    click(&mut app, "redo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), filled);
    click(&mut app, "D2");
    app.dispatch(Input::Stroke("ArrowDown", shift, false), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-D3").as_deref(), Some("43"));
    assert_eq!(
        open(&export(&mut app)).host.text("value-D3").as_deref(),
        Some("43")
    );
}

#[test]
fn seeded_fill_right_checks_reference_growth_before_changing_a_whole_row() {
    let data = format!(
        "{}\n=A1*$A$1\t",
        (1..=26)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join("\t")
    );
    let (mut app, rx) = open_with_wake(&data);
    click(&mut app, "row-2");
    click(&mut app, "fill-right");
    settle(&mut app, &rx);
    assert!(export(&mut app).ends_with("\t=Z1*$A$1"));

    let data = format!("={}Z1\t{}", " ".repeat(253), "2\t".repeat(24));
    let mut app = open(&data);
    click(&mut app, "row-1");
    assert_eq!(app.host.text("range").as_deref(), Some("A1:Z1"));
    assert!(app.host.find("fill-limit").is_some());
    click(&mut app, "fill-right");
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(app.host.unanswered(), 0);
}

#[test]
fn seeded_fill_down_moves_only_relative_rows_and_undoes_the_rectangle() {
    let original = "5\t\t\t\n2\t=SUM($A$2:a2)\t=$A2*A$1\tA2\n7\t99\t\told\n3\t\t\t";
    let (mut app, rx) = open_with_wake(original);
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let change = draft.replace(0..0, "untouched").unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "D4");
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    for key in ["ArrowUp", "ArrowUp", "ArrowLeft", "ArrowLeft"] {
        app.dispatch(Input::Stroke(key, shift, false), |f, _| Ok(f))
            .unwrap();
    }
    assert_eq!(app.host.text("range").as_deref(), Some("B2:D4"));
    let ctrl = Held {
        control: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke("d", ctrl, true), |f, _| Ok(f))
        .unwrap();
    assert_eq!(app.host.title(), Some("Sheet"));
    app.dispatch(Input::Stroke("d", ctrl, false), |f, _| Ok(f))
        .unwrap();
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-B4").as_deref(), Some("12"));
    assert_eq!(app.host.text("value-C3").as_deref(), Some("35"));
    assert_eq!(app.host.field_text(face.field.node), "untouched");
    assert_eq!(app.host.text("range").as_deref(), Some("B2:D4"));
    let filled = export(&mut app);
    assert!(filled.ends_with("7\t=SUM($A$2:a3)\t=$A3*A$1\tA2\n3\t=SUM($A$2:a4)\t=$A4*A$1\tA2"));
    assert_eq!(open(&filled).host.text("value-C4").as_deref(), Some("15"));
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), original);
    click(&mut app, "redo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), filled);
}

#[test]
fn seeded_fill_down_uses_applied_sources_and_freezes_dependent_fills() {
    let (mut app, rx) = open_with_wake("1\t=A1\n2\t\n3\t\n4\t\n5\t");
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    for first in ["B1", "B3"] {
        click(&mut app, first);
        for _ in 0..2 {
            app.dispatch(Input::Stroke("ArrowDown", shift, false), |f, _| Ok(f))
                .unwrap();
        }
        click(&mut app, "fill-down");
        settle(&mut app, &rx);
    }
    assert_eq!(app.host.text("value-B5").as_deref(), Some("5"));
    click(&mut app, "B3");
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "1\t=A1\n2\t=A2\n3\t\n4\t=A4\n5\t=A5");
}

#[test]
fn seeded_delete_clears_the_selected_range_once_and_keeps_the_draft() {
    let original = "6\t=A1*2\t=SUM(A1:B2)\n4\t3\t=COUNT(A1:B2)";
    let (mut app, rx) = open_with_wake(original);
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let edit = draft.replace(0..0, "next").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    click(&mut app, "column-A");
    let delete = |app: &mut Display<Table>, shift, repeat| {
        let held = Held {
            shift,
            ..Held::default()
        };
        app.dispatch(Input::Stroke("Delete", held, repeat), |f, _| Ok(f))
            .unwrap();
        settle(app, &rx);
    };
    delete(&mut app, true, false);
    delete(&mut app, false, true);
    assert_eq!(app.host.title(), Some("Sheet"));
    delete(&mut app, false, false);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("3"));
    assert_eq!(app.host.text("value-C2").as_deref(), Some("2"));
    assert_eq!(app.host.text("range").as_deref(), Some("A1:A2"));
    assert_eq!(app.host.field_text(face.field.node), "next");
    delete(&mut app, false, false);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(export(&mut app), original);
    click(&mut app, "redo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), "\t=A1*2\t=SUM(A1:B2)\n\t3\t=COUNT(A1:B2)");
    click(&mut app, "B1");
    delete(&mut app, false, false);
    assert_eq!(app.host.text("value-C2").as_deref(), Some("1"));
}

#[test]
fn seeded_full_grid_fill_keeps_cells_intact_past_the_export_limit() {
    let field = "茶".repeat(256);
    let data = format!("{}\n{}", [field.as_str(); 12].join("\t"), "1\n".repeat(511));
    let (mut app, rx) = open_with_wake(&data);
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke("End", shift, false), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-L512").as_deref(), Some(field.as_str()));
    assert!(app.host.find("copy-limit").is_some());
    click(&mut app, "clear-cells");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), vec!["\t".repeat(11); 512].join("\n"));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-L512").as_deref(), Some(field.as_str()));
    assert!(app.host.find("copy-limit").is_some());
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert!(export(&mut app).ends_with(&format!("1{}", "\t".repeat(11))));
}

#[test]
fn seeded_fill_down_reaches_unmounted_cells_and_checks_growth_before_editing() {
    let mut data = String::from("1\t=SUM(A$1:A1)\n");
    for i in 2..=512 {
        data.push_str(&format!("{i}\n"));
    }
    let (mut app, rx) = open_with_wake(&data);
    click(&mut app, "B1");
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke("End", shift, false), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-B512").as_deref(), Some("131328"));
    assert!(app.host.presented().unwrap().controls.len() < 192);
    assert!(export(&mut app).ends_with("512\t=SUM(A$1:A512)"));

    let long = format!("1\t={}A9\n{}", " ".repeat(253), "1\t2\n".repeat(9));
    let mut app = open(&long);
    click(&mut app, "B1");
    app.dispatch(Input::Stroke("ArrowDown", shift, false), |f, _| Ok(f))
        .unwrap();
    assert!(app.host.find("fill-limit").is_some());
    click(&mut app, "fill-down");
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(app.host.unanswered(), 0);
}

#[test]
fn seeded_running_totals_reach_the_last_row_after_edit_and_undo() {
    let ledger = (1..=512)
        .map(|i| format!("{i}\t=SUM(A1:A{i})\t=AVERAGE(A1:A{i})\n"))
        .collect::<String>();
    let (mut app, rx) = open_with_wake(&ledger);
    let check = |app: &mut Display<Table>, total: &str, average: &str| {
        app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
            .unwrap();
        assert_eq!(app.host.text("value-B512").as_deref(), Some(total));
        assert_eq!(app.host.text("value-C512").as_deref(), Some(average));
        assert!(app.host.presented().unwrap().controls.len() < 192);
    };
    check(&mut app, "131328", "256.5");
    app.dispatch(Input::Stroke("Home", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let change = draft.replace(0..0, "513").unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    check(&mut app, "131840", "257.5");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    check(&mut app, "131328", "256.5");
}

#[test]
fn seeded_running_totals_only_extend_complete_matching_ranges() {
    let app = open(concat!(
        "100\t7\t=SUM(A1:B1)\t=SUM(A1:B2)\t=MIN(A1:B2)\n",
        "-5\t0\t=SUM(A1:B1)\t=SUM(A2:B2)\t=COUNT(A2:B3)\n",
        "Tea\t9\t=MAX(A2:B3)\t=SUM(A2:A3)\t=SUM(B2:B3)\n",
        "6\t=1/0\t=SUM(A2:B4)\t=SUM(A2:B4)\t=SUM(A2:B3)\n",
        "1\t=SUM(A5:B5)\t=COUNT(A5:B5)\t\t"
    ));
    for (address, expected) in [
        ("D1", "102"),
        ("E1", "-5"),
        ("C2", "107"),
        ("D2", "-5"),
        ("E2", "3"),
        ("C3", "9"),
        ("D3", "-5"),
        ("E3", "9"),
        ("C4", "#DIV/0!"),
        ("D4", "#DIV/0!"),
        ("E4", "4"),
        ("C5", "#CYCLE!"),
    ] {
        assert_eq!(
            app.host.text(&format!("value-{address}")).as_deref(),
            Some(expected),
            "{address}"
        );
    }
}

#[test]
fn seeded_running_totals_still_bound_unshared_reads_and_deep_references() {
    let ledger = (1..=512)
        .map(|i| format!("1\t=SUM(A{i}:A512)\n"))
        .collect::<String>();
    let mut app = open(&ledger);
    app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    assert_eq!(app.host.text("value-B512").as_deref(), Some("#LIMIT!"));

    let mut chain = String::from("1\t=SUM(A1:A1)\t=C2\n");
    for row in 3..=33 {
        chain.push_str(&format!("\t\t=C{row}\n"));
    }
    chain.push_str("\t\t=SUM(A1:A1)");
    let app = open(&chain);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("#LIMIT!"));
}

#[test]
fn seeded_sheet_retains_error_cells_and_rejects_invalid_tables() {
    let display = open("\u{feff}=B1\t=A1\t=1/0\t=2+3*4\t=(2+3)*4\t=0.1+0.2\r\n=ZZ9\t=2+\t=F2*3\t=SUM(D1:E1)\t  \t茶\r\n");
    for (address, expected) in [
        ("A1", "#CYCLE!"),
        ("B1", "#CYCLE!"),
        ("C1", "#DIV/0!"),
        ("D1", "14"),
        ("E1", "20"),
        ("F1", "0.3"),
        ("A2", "#REF!"),
        ("B2", "#ERROR!"),
        ("C2", "#VALUE!"),
        ("D2", "34"),
        ("F2", "茶"),
    ] {
        assert_eq!(
            display.host.text(&format!("value-{address}")).as_deref(),
            Some(expected),
            "{address}"
        );
    }
    for text in [
        "\t".repeat(26),
        format!("{}\n{}", "\t".repeat(25), "a\n".repeat(236)),
        "a\n".repeat(513),
        "x".repeat(257),
        "hello\0world".into(),
    ] {
        let display = open(&text);
        assert!(display.host.text("error").is_some());
        assert!(display.host.find("grid").is_none());
    }
}

#[test]
fn seeded_wider_cells_hold_the_selection_draft_and_undo_history() {
    let (mut app, rx) = open_with_wake("1\t2\t3\t4\t5\t6\t7\t8\n2\t3\t4\t5\t6\t7\t8\t=SUM(A$1:G2)");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let edit = draft.replace(0..0, "9").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    app.dispatch(Input::Stroke("End", shift, false), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "toggle");
    assert!(
        app.host.find("width").is_some(),
        "long formulas are clipped"
    );
    click(&mut app, "width");
    assert_eq!(app.host.text("columns").as_deref(), Some("F–H"));
    assert!(app.host.find("E2").is_none());
    let node = app.host.find("value-H2").unwrap();
    assert!(app.host.snapshot().item(node).unwrap().node.width > 160.);
    assert_eq!(app.host.text("value-H2").as_deref(), Some("=SUM(A$1:G2)"));
    click(&mut app, "prev-columns");
    assert_eq!(app.host.text("columns").as_deref(), Some("D–F"));
    click(&mut app, "show-active");
    assert_eq!(app.host.text("columns").as_deref(), Some("F–H"));
    click(&mut app, "width");
    assert_eq!(app.host.text("columns").as_deref(), Some("C–H"));
    assert_eq!(app.host.text("range").as_deref(), Some("A1:H2"));
    assert_eq!(app.host.field_text(face.field.node), "9");
    assert_eq!(app.host.unanswered(), 0);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(app.host.text("result").as_deref(), Some("63"));
}

#[test]
fn seeded_wide_sheet_keeps_global_addresses_and_ranges_while_browsing() {
    let row = format!("1\t2\t3\t4\t5\t6\t=SUM(A1:F1){}=G1*2", "\t".repeat(19));
    let (mut app, rx) = open_with_wake(&vec![row; 118].join("\n"));
    let (copy, out) = mpsc::channel();
    app.host
        .on_copy(move |text| copy.send(text.to_owned()).unwrap());
    let send = |app: &mut Display<Table>, key, shift| {
        let held = Held {
            shift,
            ..Default::default()
        };
        app.dispatch(Input::Stroke(key, held, false), |f, _| Ok(f))
            .unwrap();
    };
    assert_eq!(app.host.text("columns").as_deref(), Some("A–F"));
    assert!(app.host.find("G1").is_none());
    let bounds = |name: &str| {
        let node = app.host.find(name).unwrap();
        let frame = app.host.presented().unwrap();
        let rect = frame.controls.iter().find(|c| c.node == node).unwrap().rect;
        (rect.x, rect.w)
    };
    assert_eq!(bounds("all"), bounds("row-1"));
    assert_eq!(bounds("column-A"), bounds("A1"));
    assert_eq!(bounds("column-F"), bounds("F1"));
    for _ in 0..6 {
        send(&mut app, "ArrowRight", true);
    }
    assert_eq!(app.host.text("columns").as_deref(), Some("B–G"));
    assert_eq!(app.host.text("value-G1").as_deref(), Some("21"));
    assert!(app.host.find("A1").is_none());
    for _ in 0..4 {
        click(&mut app, "next-columns");
    }
    assert_eq!(app.host.text("columns").as_deref(), Some("U–Z"));
    assert_eq!(app.host.text("value-Z1").as_deref(), Some("42"));
    assert_eq!(app.host.text("range").as_deref(), Some("A1:G1"));
    click(&mut app, "copy");
    assert_eq!(out.try_recv().unwrap(), "1\t2\t3\t4\t5\t6\t21");
    click(&mut app, "show-active");
    assert_eq!(app.host.text("columns").as_deref(), Some("G–L"));
    click(&mut app, "G1");
    assert_eq!(app.host.text("address").as_deref(), Some("G1"));
    assert_eq!(app.host.unanswered(), 0);
    send(&mut app, "Home", false);
    click(&mut app, "next-columns");
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let edit = draft.replace(0..0, "10").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-A1").as_deref(), Some("10"));
    send(&mut app, "End", false);
    assert_eq!(app.host.text("value-Z118").as_deref(), Some("60"));
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-Z118").as_deref(), Some("42"));
    click(&mut app, "column-Z");
    assert_eq!(app.host.text("range").as_deref(), Some("Z1:Z118"));
    assert_eq!(app.host.text("address").as_deref(), Some("Z118"));
    assert_eq!(app.host.field_text(face.field.node), "10");
    click(&mut app, "copy");
    assert_eq!(out.try_recv().unwrap(), vec!["42"; 118].join("\n"));
    click(&mut app, "row-118");
    assert_eq!(app.host.text("range").as_deref(), Some("A118:Z118"));
    assert_eq!(app.host.text("columns").as_deref(), Some("U–Z"));
    click(&mut app, "copy");
    assert_eq!(
        out.try_recv().unwrap(),
        format!("1\t2\t3\t4\t5\t6\t21{}42", "\t".repeat(19))
    );
    assert_eq!(app.host.unanswered(), 0);
    click(&mut app, "all");
    assert_eq!(app.host.text("range").as_deref(), Some("A1:Z118"));
    assert_eq!(app.host.text("columns").as_deref(), Some("A–F"));
    assert!(app.host.presented().unwrap().controls.len() < 192);
}

#[test]
fn seeded_paste_across_visible_columns_preserves_hidden_sources() {
    let (mut app, rx) = open_with_wake("=SUM(F1:G1)\t2\t3\t4\t5\t6\t7");
    click(&mut app, "F1");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let edit = draft.replace(0..0, "8\t=F1+1").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    assert_eq!(app.host.text("destination").as_deref(), Some("F1:G1"));
    click(&mut app, "next-columns");
    assert_eq!(app.host.field_text(face.field.node), "8\t=F1+1");
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-G1").as_deref(), Some("9"));
    let (tx, saved) = mpsc::channel();
    app.host
        .on_text_export(move |_, text| tx.send(text.to_owned()).unwrap());
    click(&mut app, "export");
    let text = saved.try_recv().unwrap();
    assert_eq!(text, "=SUM(F1:G1)\t2\t3\t4\t5\t8\t=F1+1");
    let mut reopened = open(&text);
    assert_eq!(reopened.host.text("value-A1").as_deref(), Some("17"));
    click(&mut reopened, "next-columns");
    click(&mut reopened, "G1");
    assert_eq!(reopened.host.text("expression").as_deref(), Some("=F1+1"));
    click(&mut reopened, "prev-columns");
    assert_eq!(reopened.host.text("address").as_deref(), Some("G1"));
}

fn export(app: &mut Display<Table>) -> String {
    let (tx, rx) = mpsc::channel();
    app.host.on_text_export(move |name, text| {
        assert_eq!(name, "Table.tsv");
        tx.send(text.to_owned()).unwrap();
    });
    click(app, "export");
    rx.try_recv().unwrap()
}

#[test]
fn seeded_csv_preserves_decoded_sources_when_saved_as_tsv() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Sales.CsV");
    let csv = "\u{feff}\"Doe, Jane\",\"a\"\"b\",,\"=1+2\",\r\n茶,  two ,+7,,end\r\n";
    std::fs::write(&path, csv).unwrap();
    let (mut app, _) = open_snapshot(read(&path).unwrap());
    assert_eq!(app.host.text("value-A1").as_deref(), Some("Doe, Jane"));
    assert_eq!(app.host.text("value-B1").as_deref(), Some("a\"b"));
    assert_eq!(app.host.text("value-D1").as_deref(), Some("3"));
    assert_eq!(app.host.text("value-E2").as_deref(), Some("end"));
    let tsv = export(&mut app);
    let (copy, out) = mpsc::channel();
    app.host.on_copy(move |s| copy.send(s.to_owned()).unwrap());
    let ctrl = Held {
        control: true,
        ..Default::default()
    };
    for input in [
        Input::Stroke("F5", Held::default(), false),
        Input::Stroke("a", ctrl, false),
        Input::Stroke("c", ctrl, false),
    ] {
        app.dispatch(input, |f, _| Ok(f)).unwrap();
    }
    assert_eq!(out.try_recv().unwrap(), tsv);
    assert_eq!(tsv, "Doe, Jane\ta\"b\t\t=1+2\t\n茶\t  two \t+7\t\tend");
    let reopened = open(&tsv);
    assert_eq!(reopened.host.text("value-D1").as_deref(), Some("3"));
    assert_eq!(std::fs::read_to_string(path).unwrap(), csv);
}

#[test]
fn seeded_csv_rejects_ambiguous_records_before_showing_a_grid() {
    for (text, detail) in [
        ("a,b\r1,\"a\tb\"".to_owned(), "B2"),
        ("a,\"first\r\nsecond\"".to_owned(), "B1"),
        ("\"unclosed".to_owned(), "A1"),
        ("a,b\"c".to_owned(), "B1"),
        ("\"closed\"oops,b".to_owned(), "A1"),
        (format!("\"{}\"", "🦊".repeat(129)), "A1"),
        (",".repeat(26), "26 columns"),
        ("a\n".repeat(513), "512 rows"),
        (
            format!("{}\n{}", ",".repeat(25), "a\n".repeat(236)),
            "6,144",
        ),
    ] {
        let (app, _) = open_snapshot(Source { text, csv: true });
        let error = app.host.text("error").unwrap();
        assert!(error.contains(detail), "{error}");
        assert!(app.host.find("grid").is_none());
        assert!(app.host.find("export").is_none());
    }
    let (mut app, _) = open_snapshot(Source {
        text: format!("\"{}\",🦊\r\"=bad\"", "\"\"".repeat(256)),
        csv: true,
    });
    assert_eq!(app.host.text("value-A2").as_deref(), Some("#REF!"));
    assert_eq!(
        export(&mut app),
        format!("{}\t🦊\n=bad\t", "\"".repeat(256))
    );
    assert_eq!(export(&mut open("a,b")), "a,b");
}

#[test]
fn seeded_sheet_rejects_large_or_malformed_files() {
    let temp = tempfile::tempdir().unwrap();
    let table = temp.path().join("Sample.TSV");
    std::fs::write(&table, b"Tea\t4").unwrap();
    let source = read(&table).unwrap();
    assert!(!source.csv);
    assert_eq!(source.text, "Tea\t4");
    std::fs::write(&table, [0xff]).unwrap();
    assert!(read(&table).is_err());
    std::fs::write(&table, vec![b' '; 65537]).unwrap();
    assert!(read(&table).is_err());
}

#[test]
fn seeded_control_arrows_follow_data_and_extend_across_empty_cells() {
    let first = "0\tlabel\t=1/0\t\t\t\t\t7\t8\t9";
    let mut app = open(&format!("{first}\n1\n2\n{}\n3\n4\n", "\n".repeat(250)));
    let jump = |app: &mut Display<Table>, key, shift| {
        let held = Held {
            control: true,
            shift,
            ..Default::default()
        };
        app.dispatch(Input::Stroke(key, held, false), |f, _| Ok(f))
            .unwrap();
        assert_eq!(app.host.unanswered(), 0);
    };
    for (arrow, target) in [
        ("ArrowRight", "C1"),
        ("ArrowRight", "H1"),
        ("ArrowRight", "J1"),
        ("ArrowRight", "J1"),
        ("ArrowLeft", "H1"),
        ("ArrowLeft", "C1"),
        ("ArrowLeft", "A1"),
        ("ArrowDown", "A3"),
        ("ArrowDown", "A255"),
        ("ArrowDown", "A256"),
        ("ArrowUp", "A255"),
        ("ArrowUp", "A3"),
    ] {
        jump(&mut app, arrow, false);
        assert_eq!(app.host.text("address").as_deref(), Some(target));
        assert!(app.host.find(target).is_some(), "{target}");
    }
    jump(&mut app, "ArrowUp", true);
    jump(&mut app, "ArrowRight", true);
    assert_eq!(app.host.text("range").as_deref(), Some("A1:C3"));
    click(&mut app, "D1");
    jump(&mut app, "ArrowRight", false);
    assert_eq!(app.host.text("address").as_deref(), Some("H1"));
    jump(&mut app, "ArrowDown", false);
    assert_eq!(app.host.text("address").as_deref(), Some("H256"));
}

#[test]
fn seeded_arrow_keys_keep_the_active_row_visible() {
    let mut display = open(&"Tea\t3\t2\n".repeat(512));
    let count = display.host.presented().unwrap().controls.len();
    assert!(count < 128);
    for _ in 0..16 {
        display
            .dispatch(
                Input::Stroke("ArrowDown", Held::default(), false),
                |f, _| Ok(f),
            )
            .unwrap();
    }
    for (key, address) in [("", "A17"), ("End", "C512"), ("Home", "A1")] {
        if !key.is_empty() {
            display
                .dispatch(Input::Stroke(key, Held::default(), false), |f, _| Ok(f))
                .unwrap();
        }
        assert_eq!(display.host.text("address").as_deref(), Some(address));
        let node = display.host.find(address).expect(address);
        let shown = display.host.presented().unwrap();
        assert!(
            shown.controls.iter().any(|c| c.node == node
                && c.rect.y >= c.clip.y
                && c.rect.y + c.rect.h <= c.clip.y + c.clip.h),
            "{address}"
        );
    }
}

fn pointer(display: &Display<Table>, id: &str) -> [Input; 2] {
    let cell = display.host.find(id).unwrap();
    let clicked = display
        .host
        .presented()
        .unwrap()
        .controls
        .iter()
        .find(|control| control.node == cell)
        .unwrap()
        .rect;
    let (x, y) = (clicked.x + 8, clicked.y + 8);
    [Input::Down(x, y), Input::Up(x, y)]
}

fn click(display: &mut Display<Table>, id: &str) {
    for event in pointer(display, id) {
        display.dispatch(event, |frame, _| Ok(frame)).unwrap();
    }
}

#[test]
fn seeded_edit_a_formula_from_the_grid() {
    let (mut app, wake) = open_with_wake("2\t=A1*3");
    click(&mut app, "B1");
    assert_eq!(app.host.text("value-B1").as_deref(), Some("6"));
    assert!(
        app.host.find("edit-cell").is_some(),
        "offer Edit beside the source"
    );
    app.dispatch(Input::Stroke("F2", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    let (revision, edit) = app.take_replacement().expect("F2 requests a native edit");
    assert_eq!(revision, 0);
    assert_eq!(edit.text, "=A1*3");
    assert_eq!(edit.range, Some([0, 4096]));
    assert_eq!(edit.selection, display::ReplacementSelection::End);
    assert!(app.take_replacement().is_none());
    let (face, shown) = app.input_face().unwrap();
    assert_eq!(app.host.field_text(face.field.node), "");
    assert_eq!(app.host.title(), Some("Sheet"));

    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let mut write = |range, value: &str| {
        let edit = draft.replace(range, value).unwrap().unwrap();
        app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    };
    write(0..0, &edit.text);
    write(4..5, "5");
    assert!(app.host.find("keep-draft").is_some());
    click(&mut app, "edit-cell");
    assert!(app.take_replacement().is_none());
    assert_eq!(app.host.field_text(face.field.node), "=A1*5");
    assert_eq!(app.host.text("value-B1").as_deref(), Some("6"));
    click(&mut app, "apply");
    settle(&mut app, &wake);
    assert_eq!(app.host.text("value-B1").as_deref(), Some("10"));
    assert_eq!(app.host.focus(), app.host.find("selection"));
    click(&mut app, "A1");
    click(&mut app, "edit-cell");
    let (revision, edit) = app.take_replacement().unwrap();
    assert_eq!((revision, edit.text.as_str()), (2, "2"));
    click(&mut app, "undo");
    settle(&mut app, &wake);
    assert_eq!(app.host.text("value-B1").as_deref(), Some("6"));
    click(&mut app, "row-1");
    app.dispatch(Input::Stroke("F2", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    assert!(app.take_replacement().is_none());
}

#[test]
fn seeded_enter_after_moving_keeps_the_new_cell() {
    let mut display = open("Tea\t2\nBread\t3\nTotal\t5");
    click(&mut display, "B2");
    assert_eq!(display.host.text("address").as_deref(), Some("B2"));
    for (key, expected) in [
        ("ArrowUp", "B1"),
        ("Enter", "B1"),
        ("End", "B3"),
        (" ", "B3"),
        ("Home", "A1"),
    ] {
        display
            .dispatch(Input::Stroke(key, Held::default(), false), |frame, _| {
                Ok(frame)
            })
            .unwrap();
        assert_eq!(
            display.host.text("address").as_deref(),
            Some(expected),
            "{key}"
        );
    }
    for stop in [
        "selection",
        "edit-cell",
        "clear-cells",
        "export",
        "copy",
        "toggle",
        "draft",
        "apply",
        "selection",
    ] {
        assert_eq!(display.host.focus(), Some(display.host.find(stop).unwrap()));
        let input = if stop == "draft" {
            Input::FieldTab(false)
        } else {
            Input::Stroke("Tab", Held::default(), false)
        };
        display.dispatch(input, |f, _| Ok(f)).unwrap();
    }
}

#[test]
fn seeded_copy_uses_the_displayed_cell_and_ignores_repeat() {
    use std::{cell::RefCell, rc::Rc};
    let mut display = open("茶🦊\t=A2*3\n2\t");
    let writes = Rc::new(RefCell::new(Vec::new()));
    let captured = writes.clone();
    display
        .host
        .on_copy(move |text| captured.borrow_mut().push(text.to_owned()));
    let control = Held {
        control: true,
        ..Default::default()
    };
    let key = |name| Input::Stroke(name, Held::default(), false);
    let copy = Input::Stroke("c", control, false);
    let stale = display.targets().capture(copy);
    for event in [
        copy,
        Input::Stroke("c", control, true),
        key("ArrowRight"),
        copy,
        key("F5"),
        copy,
        key("End"),
        copy,
    ] {
        display.dispatch(event, |frame, _| Ok(frame)).unwrap();
    }
    display.deliver(stale, |frame, _| Ok(frame)).unwrap();
    click(&mut display, "B1");
    click(&mut display, "copy");
    assert_eq!(*writes.borrow(), ["茶🦊", "6", "=A2*3", "", "=A2*3"]);
}

#[test]
fn seeded_sheet_copies_rectangles_in_reading_order() {
    let mut app = open("Tea\t3\t=B1*2\n海🦊\t\t=C1+1\nSum\t2\t=SUM(C1:C2)");
    let (copy, out) = mpsc::channel();
    app.host
        .on_copy(move |text| copy.send(text.to_owned()).unwrap());
    let shift = Held {
        shift: true,
        ..Default::default()
    };
    let ctrl = Held {
        control: true,
        ..Default::default()
    };
    let plain = Held::default();
    let send = |app: &mut Display<Table>, key, held| {
        app.dispatch(Input::Stroke(key, held, false), |f, _| Ok(f))
            .unwrap();
    };
    click(&mut app, "C2");
    send(&mut app, " ", ctrl);
    assert_eq!(app.host.text("range").as_deref(), Some("C1:C3"));
    assert_eq!(app.host.text("address").as_deref(), Some("C2"));
    send(&mut app, " ", shift);
    assert_eq!(app.host.text("range").as_deref(), Some("A2:C2"));
    send(&mut app, "ArrowLeft", shift);
    send(&mut app, "ArrowUp", shift);
    send(&mut app, "c", ctrl);
    assert_eq!(out.try_recv().unwrap(), "3\t6\n\t7");
    assert_eq!(app.host.text("range").as_deref(), Some("B1:C2"));
    send(&mut app, "F5", plain);
    click(&mut app, "copy");
    assert_eq!(out.try_recv().unwrap(), "3\t=B1*2\n\t=C1+1");
    send(&mut app, "ArrowLeft", plain);
    send(&mut app, "c", ctrl);
    assert_eq!(out.try_recv().unwrap(), "Tea");
    send(&mut app, "End", shift);
    send(&mut app, "F5", plain);
    send(&mut app, "c", ctrl);
    assert_eq!(out.try_recv().unwrap(), "Tea\t3\t6\n海🦊\t\t7\nSum\t2\t13");
    click(&mut app, "B1");
    send(&mut app, "a", ctrl);
    assert_eq!(app.host.text("range").as_deref(), Some("A1:C3"));
    send(&mut app, "Escape", plain);
    assert!(app.host.find("range").is_none());
}

#[test]
fn seeded_copy_reopens_applied_sources_with_the_same_grid() {
    let (mut app, rx) = open_with_wake("茶\t2\t=B1*3\t\n🦊\t\t\t");
    click(&mut app, "B1");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let edit = draft.replace(0..0, "5").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    let saved = export(&mut app);
    assert_eq!(saved, "茶\t5\t=B1*3\t\n🦊\t\t\t");
    let (send, copy) = mpsc::channel();
    app.host
        .on_text_export(move |_, body| send.send(body.to_owned()).unwrap());
    let chord = Held {
        control: true,
        shift: true,
        ..Default::default()
    };
    for repeat in [false, true] {
        app.dispatch(Input::Stroke("s", chord, repeat), |f, _| Ok(f))
            .unwrap();
    }
    assert_eq!(copy.try_recv().unwrap(), saved);
    assert!(copy.try_recv().is_err());
    assert_eq!(app.host.title(), Some("Sheet — Unsaved changes"));
    let mut reopened = open(&saved);
    assert_eq!(reopened.host.text("value-C1").as_deref(), Some("15"));
    click(&mut reopened, "D2");
    assert_eq!(reopened.host.text("address").as_deref(), Some("D2"));
    assert_eq!(export(&mut reopened), saved);
    for input in ["\n", "\u{feff}\u{feff}a\n\n"] {
        assert_eq!(export(&mut open(input)), input);
    }
}

#[test]
fn seeded_sheet_never_truncates_a_range_at_the_clipboard_boundary() {
    let input = format!(
        "{}{}\n=1/3",
        format!("{}x\n", "茶".repeat(85)).repeat(254),
        "x".repeat(253)
    );
    assert_eq!(input.len(), 65536);
    let mut app = open(&input);
    let (copy, out) = mpsc::channel();
    app.host
        .on_copy(move |text| copy.send(text.to_owned()).unwrap());
    click(&mut app, "all");
    assert_eq!(app.host.text("range").as_deref(), Some("A1:A256"));
    assert!(app.host.find("copy-limit").is_some());
    click(&mut app, "copy");
    assert!(out.try_recv().is_err());
    click(&mut app, "toggle");
    assert!(app.host.find("copy-limit").is_none());
    click(&mut app, "copy");
    assert_eq!(out.try_recv().unwrap(), input);
    let (save, saved) = mpsc::channel();
    app.host
        .on_text_export(move |_, text| save.send(text.to_owned()).unwrap());
    click(&mut app, "export");
    assert_eq!(saved.try_recv().unwrap(), input);
    let mut wide = open(&input.replacen("x\n", "\t\n", 1));
    wide.host
        .on_text_export(|_, _| panic!("padded rows exceed 64 KiB"));
    click(&mut wide, "export");
}

#[test]
fn seeded_select_all_copies_unmounted_rows_without_mounting_them() {
    let row = "茶\t2\t\t4\t\t🦊\t8\t9\t11\t\t\t12";
    let input = vec![row; 512].join("\n");
    let mut app = open(&input);
    let (copy, out) = mpsc::channel();
    app.host
        .on_copy(move |text| copy.send(text.to_owned()).unwrap());
    click(&mut app, "column-F");
    assert_eq!(app.host.text("range").as_deref(), Some("F1:F512"));
    assert!(app.host.find("range-limit").is_none());
    click(&mut app, "copy");
    assert_eq!(out.try_recv().unwrap(), vec!["🦊"; 512].join("\n"));
    click(&mut app, "all");
    assert_eq!(app.host.text("range").as_deref(), Some("A1:L512"));
    assert!(app.host.find("range-limit").is_some());
    assert!(app.host.presented().unwrap().controls.len() < 192);
    click(&mut app, "copy");
    assert!(out.try_recv().unwrap() == input);
    assert!(app.host.presented().unwrap().controls.len() < 192);
}

#[test]
fn seeded_even_a_one_cell_column_bounds_the_paste_until_escape() {
    let (mut app, rx) = open_with_wake("Tea\t4\t5");
    click(&mut app, "column-B");
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let edit = draft.replace(0..0, "6\t7").unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    assert!(app.host.find("shape-error").is_some());
    click(&mut app, "apply");
    assert_eq!(app.host.unanswered(), 0);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("5"));
    app.dispatch(Input::Stroke("Escape", Held::default(), false), |f, _| {
        Ok(f)
    })
    .unwrap();
    assert_eq!(app.host.text("destination").as_deref(), Some("B1:C1"));
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("7"));
}

#[test]
fn seeded_edits_apply_once_recalculate_dependents_and_undo_without_reopening() {
    let (mut app, rx) = open_with_wake("2\t=A1*3\n4\t=SUM(A1:A2)");
    let (face, shown) = app.input_face().expect("enter a value or formula");
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let mut replace = |app: &mut Display<Table>, text: &str| {
        let edit = draft.replace(0..draft.units(), text).unwrap().unwrap();
        app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
        assert_eq!(app.host.unanswered(), 0, "drafts must not recalculate");
    };
    let commit = |app: &mut Display<Table>, command| {
        click(app, command);
        settle(app, &rx);
    };
    replace(&mut app, "5");
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(app.host.text("value-B1").as_deref(), Some("6"));
    commit(&mut app, "apply");
    assert_eq!(app.host.title(), Some("Sheet — Unsaved changes"));
    assert_eq!(app.host.text("value-B1").as_deref(), Some("15"));
    assert_eq!(app.host.text("value-B2").as_deref(), Some("9"));
    click(&mut app, "A2");
    replace(&mut app, "=B1+2");
    commit(&mut app, "apply");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("22"));
    replace(&mut app, "=B2");
    commit(&mut app, "apply");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("#CYCLE!"));
    let shortcut = |app: &mut Display<Table>, key| {
        let ctrl = Held {
            control: true,
            ..Held::default()
        };
        app.dispatch(Input::Stroke(key, ctrl, false), |f, _| Ok(f))
            .unwrap();
        settle(app, &rx);
    };
    shortcut(&mut app, "z");
    assert_eq!(app.host.text("expression").as_deref(), Some("=B1+2"));
    shortcut(&mut app, "y");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("#CYCLE!"));
    commit(&mut app, "undo");
    assert_eq!(app.host.text("value-B2").as_deref(), Some("22"));
    let (tx, copies) = mpsc::channel();
    app.host.on_copy(move |s| tx.send(s.to_owned()).unwrap());
    click(&mut app, "toggle");
    click(&mut app, "all");
    click(&mut app, "apply");
    assert_eq!(app.host.unanswered(), 0);
    click(&mut app, "copy");
    assert_eq!(copies.try_recv().unwrap(), "5\t=A1*3\n=B1+2\t=SUM(A1:A2)");
    commit(&mut app, "undo");
    commit(&mut app, "undo");
    assert_eq!(app.host.text("value-A1").as_deref(), Some("2"));
    assert_eq!(app.host.title(), Some("Sheet"));
    assert_eq!(app.host.text("value-A2").as_deref(), Some("4"));
    click(&mut app, "A1");
    replace(&mut app, "青茶🦊");
    commit(&mut app, "apply");
    shortcut(&mut app, "y");
    assert_eq!(app.host.text("value-A1").as_deref(), Some("青茶🦊"));
    replace(&mut app, "");
    commit(&mut app, "apply");
    click(&mut app, "all");
    click(&mut app, "copy");
    assert_eq!(copies.try_recv().unwrap(), "\t=A1*3\n4\t=SUM(A1:A2)");
}

#[test]
fn seeded_edit_at_end_keeps_the_cell_mounted_and_draft_independent() {
    let input = vec!["1\t2\t3\t4\t5\t6\t7\t8\t9\t10\t11\t12"; 512].join("\n");
    let (mut app, rx) = open_with_wake(&input);
    assert!(
        app.host.find("grid").is_some(),
        "{:?}",
        app.host.text("error")
    );
    app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
        .unwrap();
    let (face, shown) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, shown, "").unwrap();
    let change = draft.replace(0..0, "=SUM(A512:K512)").unwrap().unwrap();
    app.deliver(app.targets().edit(change), |f, _| Ok(f))
        .unwrap();
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("address").as_deref(), Some("L512"));
    assert_eq!(app.host.text("value-L512").as_deref(), Some("66"));
    assert!(app.host.presented().unwrap().controls.len() < 192);
    assert_eq!(app.input_face().unwrap().0.field, face.field);
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-L512").as_deref(), Some("12"));
    assert_eq!(export(&mut app), input);
}

#[test]
fn seeded_selected_paste_requires_the_exact_shape_in_either_direction() {
    let (mut app, rx) =
        open_with_wake("Item\tQ\tPrice\tTotal\nTea\t2\t4\t=B2*C2\nJam\t3\t5\t=B3*C3");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let mut paste = |app: &mut Display<Table>, text: &str| {
        let edit = draft.replace(0..draft.units(), text).unwrap().unwrap();
        app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
        click(app, "apply");
    };
    let extend = |app: &mut Display<Table>, key| {
        let shift = Held {
            shift: true,
            ..Held::default()
        };
        app.dispatch(Input::Stroke(key, shift, false), |f, _| Ok(f))
            .unwrap();
    };
    click(&mut app, "B2");
    extend(&mut app, "ArrowRight");
    extend(&mut app, "ArrowDown");
    assert_eq!(app.host.text("range").as_deref(), Some("B2:C3"));
    for wrong in ["8", "8\t4", "1\t2\n3", "1\t2\n3\t4\n5\t6"] {
        paste(&mut app, wrong);
        assert_eq!(app.host.unanswered(), 0);
        assert_eq!(app.host.title(), Some("Sheet"));
        assert!(app.host.find("shape-error").is_some());
    }
    paste(&mut app, "7\t=3+1\n5\t6\n");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-D2").as_deref(), Some("28"));
    assert_eq!(app.host.text("value-D3").as_deref(), Some("30"));
    assert_eq!(app.host.text("range").as_deref(), Some("B2:C3"));
    click(&mut app, "apply");
    assert_eq!(app.host.unanswered(), 0, "applied an unchanged block");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.title(), Some("Sheet"));
    click(&mut app, "C3");
    extend(&mut app, "ArrowUp");
    extend(&mut app, "ArrowLeft");
    click(&mut app, "apply");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-D2").as_deref(), Some("28"));
    assert_eq!(app.host.text("value-D3").as_deref(), Some("30"));
}

#[test]
fn seeded_paste_keeps_a_rectangle_together_through_undo_and_redo() {
    let (mut app, rx) =
        open_with_wake("Tea\t2\t4\t=B1*C1\nFruit\t3\t5\t=B2*C2\nTotal\t\t\t=SUM(D1:D2)");
    click(&mut app, "B1");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let mut enter = |app: &mut Display<Table>, text: &str| {
        let edit = draft.replace(0..draft.units(), text).unwrap().unwrap();
        app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
        assert_eq!(app.host.unanswered(), 0);
    };
    for invalid in ["1\t2\n3", "1\t2\t3\t4", "1\n2\n3\n4"] {
        enter(&mut app, invalid);
        click(&mut app, "apply");
        assert_eq!(app.host.unanswered(), 0);
        assert!(app.host.find("paste-error").is_some());
        assert_eq!(app.host.title(), Some("Sheet"));
    }
    enter(&mut app, "=3+4\t2\n5\t\n");
    assert_eq!(app.host.text("value-D3").as_deref(), Some("23"));
    assert_eq!(app.host.text("destination").as_deref(), Some("B1:C2"));
    for (command, total, fruit) in [
        ("apply", "14", "0"),
        ("undo", "23", "15"),
        ("redo", "14", "0"),
    ] {
        click(&mut app, command);
        settle(&mut app, &rx);
        assert_eq!(app.host.text("value-D3").as_deref(), Some(total));
        assert_eq!(app.host.text("value-D2").as_deref(), Some(fruit));
        if command == "apply" {
            click(&mut app, "apply");
            assert_eq!(app.host.unanswered(), 0, "unchanged paste");
        }
    }
    let (tx, copies) = mpsc::channel();
    app.host.on_copy(move |s| tx.send(s.to_owned()).unwrap());
    click(&mut app, "toggle");
    click(&mut app, "all");
    click(&mut app, "copy");
    assert_eq!(
        copies.try_recv().unwrap(),
        "Tea\t=3+4\t2\t=B1*C1\nFruit\t5\t\t=B2*C2\nTotal\t\t\t=SUM(D1:D2)"
    );
}

#[test]
fn seeded_expand_paste_replays_fills_and_reverses_the_size_change() {
    let (mut app, rx) = open_with_wake("=B1*2\t2\t=D3+1\n\t3");
    click(&mut app, "column-A");
    click(&mut app, "fill-down");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("#REF!"));
    let original = export(&mut app);
    click(&mut app, "C2");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    let text = "4\t8\n6\t9\n";
    let edit = draft.replace(0..0, text).unwrap().unwrap();
    app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
    click(&mut app, "apply");
    assert_eq!(app.host.unanswered(), 0, "Apply extended the grid");
    assert_eq!(app.host.text("destination").as_deref(), Some("C2:D3"));
    click(&mut app, "expand");
    settle(&mut app, &rx);
    let expanded = "=B1*2\t2\t=D3+1\t\n=B2*2\t3\t4\t8\n\t\t6\t9";
    assert_eq!(export(&mut app), expanded);
    assert_eq!(app.host.text("value-A2").as_deref(), Some("6"));
    assert_eq!(app.host.text("value-C1").as_deref(), Some("10"));
    click(&mut app, "D3");
    click(&mut app, "undo");
    settle(&mut app, &rx);
    assert_eq!(app.host.text("address").as_deref(), Some("C2"));
    assert!(app.host.find("D3").is_none());
    assert_eq!(app.host.field_text(face.field.node), text);
    assert_eq!(export(&mut app), original);
    assert_eq!(app.host.text("value-C1").as_deref(), Some("#REF!"));
    click(&mut app, "redo");
    settle(&mut app, &rx);
    assert_eq!(export(&mut app), expanded);
    assert_eq!(open(expanded).host.text("value-C1").as_deref(), Some("10"));
}

#[test]
fn seeded_expand_paste_respects_the_full_table_limits() {
    let eleven = "1\t2\t3\t4\t5\t6\t7\t8\t9\t10\t11\n".repeat(512);
    for (source, paste, fits) in [
        ("1\n".repeat(512), "1\n2", false),
        ("1\t".repeat(25), "1\t2", false),
        (eleven.clone(), "11\t12\t13", false),
        (eleven, "11\t12", true),
        ("1".to_string(), "1\n2\t3", false),
    ] {
        let (mut app, rx) = open_with_wake(&source);
        app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
            .unwrap();
        let (face, frame) = app.input_face().unwrap();
        let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
        let edit = draft.replace(0..0, paste).unwrap().unwrap();
        app.deliver(app.targets().edit(edit), |f, _| Ok(f)).unwrap();
        assert!(app.host.find("paste-error").is_some());
        assert_eq!(app.host.find("expand").is_some(), fits);
        assert_eq!(app.host.title(), Some("Sheet"));
        if fits {
            click(&mut app, "expand");
            settle(&mut app, &rx);
            app.dispatch(Input::Stroke("End", Held::default(), false), |f, _| Ok(f))
                .unwrap();
            assert_eq!(app.host.text("value-L512").as_deref(), Some("12"));
            click(&mut app, "undo");
            settle(&mut app, &rx);
            assert_eq!(export(&mut app), source.trim_end());
        }
    }
}

#[test]
fn seeded_replacements_keep_column_positions_in_ragged_rows() {
    let (mut app, rx) = open_with_wake("One\tTwo\tThree\n1");
    click(&mut app, "C2");
    let (face, frame) = app.input_face().unwrap();
    let mut draft = exact_windows_editor::Document::new(face.field, frame, "").unwrap();
    for text in ["3\t4", "=A2+2"] {
        let change = draft.replace(0..draft.units(), text).unwrap().unwrap();
        app.deliver(app.targets().edit(change), |f, _| Ok(f))
            .unwrap();
        click(&mut app, "apply");
        if text.contains('\t') {
            assert_eq!(app.host.unanswered(), 0);
        }
    }
    settle(&mut app, &rx);
    assert_eq!(app.host.text("value-C2").as_deref(), Some("3"));
    assert_eq!(app.host.text("address").as_deref(), Some("C2"));
}

#[test]
fn seeded_sheet_launch_chooses_only_without_a_path() {
    let name = std::path::PathBuf::from("朝の表.CSV");
    let select = || Ok(Some(name.clone()));
    assert_eq!(
        file::one_path(std::iter::empty(), select).unwrap(),
        Some(name.clone())
    );
    let explicit = || panic!("unexpected picker");
    assert_eq!(
        file::one_path([name.clone()].into_iter(), explicit).unwrap(),
        Some(name.clone())
    );
    assert!(file::one_path([name.clone(), name].into_iter(), explicit).is_err());
}
