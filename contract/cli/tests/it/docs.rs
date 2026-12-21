//! Compile the guides' `contract` examples and parse their `contract-test`
//! blocks (LLP 1086 D10). Fence partial examples as `text`. A `forma` block
//! supplies the design for subsequent examples in its section (LLP 1121 D2).
//! Recipes must also compile without warnings (LLP 1116 D3). The async lane
//! verifies an `exact new` app with each starter pattern (LLP 1116.001 D3).

use std::path::{Path, PathBuf};

/// One fenced block: its document, the line of its opening fence, its info
/// string, its body, and the nearest `contract` block before it in the same
/// section (the one a `ts` block's types come from).
pub(crate) struct Block {
    pub(crate) doc: PathBuf,
    pub(crate) line: usize,
    pub(crate) info: String,
    pub(crate) body: String,
    pub(crate) contract: Option<String>,
    /// The nearest `forma` block before it in the same section: the app's
    /// design (`app.forma`, LLP 1121 D2), which a `contract` block names.
    pub(crate) design: Option<String>,
    /// The `<!-- check: … -->` marker on the line before the fence, if any:
    /// `app`, `route <name>` or `file`. Marked blocks are parts of one app
    /// and are compiled assembled, not one by one.
    pub(crate) check: Option<String>,
}

impl Block {
    pub(crate) fn at(&self) -> String {
        format!("{}:{}", self.doc.display(), self.line)
    }
}

fn site_page(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/site/pages")
        .join(file)
}

/// Guides with examples checked by the Contract test suite.
pub(crate) fn documents() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference");
    let mut docs: Vec<PathBuf> = ["docs", "docs/recipes"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(root.join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    docs.push(site_page("testing.md"));
    docs.push(site_page("platforms/ios.md"));
    docs.sort();
    docs
}

/// Whether a document's examples are ones a builder copies into an app:
/// `README.md`'s, a recipe's and the start-here guides'.
fn copied(doc: &Path) -> bool {
    doc == Path::new("README.md")
        || doc.parent().is_some_and(|dir| dir.ends_with("recipes"))
        || doc
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("start-here"))
}

/// The fenced blocks of every document, in order. A heading outside a fence
/// ends a section, so a `ts` block never pairs with an earlier section's
/// Contract. A `ts` block after a split app's marked blocks pairs with the
/// app they assemble, not with the last fragment.
pub(crate) fn blocks() -> Vec<Block> {
    let mut out = Vec::new();
    for doc in documents() {
        let text = std::fs::read_to_string(&doc).unwrap();
        let shown = doc
            .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .unwrap_or(&doc)
            .to_path_buf();
        let mut open: Option<(usize, String, String)> = None;
        let mut contract: Option<String> = None;
        let mut design: Option<String> = None;
        let mut marker: Option<String> = None;
        let mut pending: Option<String> = None;
        let mut split: Vec<(String, String)> = Vec::new();
        let mut after_split = false;
        for (index, line) in text.lines().enumerate() {
            match &mut open {
                Some((start, info, body)) => {
                    if line.trim() == "```" {
                        let mut block = Block {
                            doc: shown.clone(),
                            line: *start,
                            info: std::mem::take(info),
                            body: std::mem::take(body),
                            contract: contract.clone(),
                            design: design.clone(),
                            check: pending.take(),
                        };
                        if block.info == "ts" && after_split {
                            let parts: Vec<(&str, &str)> = split
                                .iter()
                                .map(|(c, b)| (c.as_str(), b.as_str()))
                                .collect();
                            block.contract = Some(assemble(&parts).0);
                        }
                        if block.info == "forma" {
                            design = Some(block.body.clone());
                        }
                        if block.info == "contract" {
                            contract = Some(block.body.clone());
                            after_split = block.check.is_some();
                            if let Some(check) = &block.check {
                                split.push((check.clone(), block.body.clone()));
                            }
                        }
                        out.push(block);
                        open = None;
                    } else {
                        body.push_str(line);
                        body.push('\n');
                    }
                }
                None => {
                    if let Some(info) = line.strip_prefix("```") {
                        pending = marker.take();
                        open = Some((index + 1, info.trim().to_string(), String::new()));
                    } else {
                        marker = line
                            .trim()
                            .strip_prefix("<!-- check:")
                            .and_then(|rest| rest.strip_suffix("-->"))
                            .map(|m| m.trim().to_string());
                        if line.starts_with('#') {
                            contract = None;
                            design = None;
                            after_split = false;
                        }
                    }
                }
            }
        }
        assert!(open.is_none(), "{}: unclosed fence", shown.display());
    }
    out
}

#[test]
fn testing_guide_covers_hostless_steps_and_each_example_parses() {
    let guide = std::fs::read_to_string(site_page("testing.md")).unwrap();
    let section = guide.split_once("## Steps\n").unwrap().1;
    let examples: Vec<_> = section
        .lines()
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|row| row.strip_prefix('|')?.split('|').next())
        .flat_map(|cell| cell.split('`').skip(1).step_by(2))
        .collect();
    for step in [
        "prefer prefers-reduced-motion",
        "prefer prefers-color-scheme",
        "prefer root-font-size",
        "prefer visibility-state",
        "prefer safe-area",
        "rotate",
        "pick",
        "expect focused",
        "expect name",
        "expect fetch",
        "expect request",
        "expect no requests",
    ] {
        let prefix = format!("{step} ");
        assert!(
            examples
                .iter()
                .any(|s| *s == step || s.starts_with(&prefix)),
            "missing `{step}` in Steps"
        );
    }
    for example in examples {
        contract::tests(&format!("test \"example\":\n  {example}\n"))
            .unwrap_or_else(|e| panic!("testing.md: `{example}`: {e}"));
    }
}

#[test]
fn keyboard_recipes_keep_typing_or_dismiss_on_submit() {
    use crate::exact_runner::from_plan_viewport;
    use exact_core_engine::{CoreEngine, HostCommand};
    use exact_engine_api::{Engine, DEFAULT_VIEWPORT};
    use exact_plan::{EventKind, Value};

    let examples = blocks();
    let boot = |recipe: &str| {
        let example = examples
            .iter()
            .find(|b| b.doc.ends_with(recipe) && b.info == "contract")
            .unwrap_or_else(|| panic!("missing example in {recipe}"));
        let plan = contract::compile(&example.body).unwrap();
        let mut engine = from_plan_viewport(plan, 1, DEFAULT_VIEWPORT).unwrap();
        engine.open("/").unwrap();
        engine
    };

    let send = |app: &mut CoreEngine, field: &str, event, text: Option<&str>| {
        app.dispatch_test_id_event(field, event, text.map(Value::str))
            .unwrap_or_else(|e| panic!("{field} {event:?}: {e}"));
    };

    let mut split = boot("recipes/number-field.md");
    send(&mut split, "bill", EventKind::Input, Some("84"));
    assert!(split.take_host_commands().is_empty());
    send(&mut split, "bill", EventKind::Submit, None);
    assert_eq!(split.take_host_commands(), [HostCommand::Blur]);
    for (typed, settled) in [("0", "2"), ("3", "3")] {
        send(&mut split, "people", EventKind::Input, Some(typed));
        send(&mut split, "people", EventKind::Change, Some(typed));
        assert!(split.take_host_commands().is_empty());
        send(&mut split, "people", EventKind::Submit, None);
        assert_eq!(split.take_host_commands(), [HostCommand::Blur]);
        let state = split.style_snapshot().unwrap();
        assert_eq!(state.slot("peopleText"), Some(&Value::str(settled)));
    }

    let mut guests = boot("recipes/keyboard-and-focus.md");
    send(&mut guests, "draft", EventKind::Focus, None);
    send(&mut guests, "draft", EventKind::Input, Some("Guest"));
    send(&mut guests, "draft", EventKind::Submit, None);
    let state = guests.style_snapshot().unwrap();
    assert!(matches!(state.slot("guests"), Some(Value::List(items)) if items.len() == 1));
    assert_eq!(state.slot("draft"), Some(&Value::str("")));
    assert!(guests.take_host_commands().is_empty());
    send(&mut guests, "done", EventKind::Press, None);
    assert_eq!(guests.take_host_commands(), [HostCommand::Blur]);
}

fn compile_module_example(doc: &str, package: &str, files: &[&str]) -> exact_plan::Plan {
    let app = super::diagnostics::App::new(package);
    let manifest = serde_json::json!({
        "app": {"name": package, "id": format!("org.example.{package}")},
        "packages": [format!("local/{package}")],
    });
    app.write("app.json", &manifest.to_string());
    let examples = blocks();
    for &file in files {
        let block = examples
            .iter()
            .find(|b| b.doc.ends_with(doc) && b.info == file)
            .unwrap_or_else(|| panic!("missing {file} in {doc}"));
        app.write(file.split_once(' ').unwrap().1, &block.body);
    }
    contract::compile_path(&app.0.join("app.contract")).unwrap()
}

#[test]
fn apple_export_guide_allows_retry_until_the_copy_succeeds() {
    use crate::exact_runner::{DataError, DataSource, Event, Kernel, Runner};
    use exact_kernel_style::PropId;
    use exact_plan::Value;

    struct Deck(Option<bool>);
    impl DataSource for Deck {
        fn query(&mut self, _: &str, args: &[Value]) -> Result<Value, DataError> {
            assert_eq!(args, [Value::record(vec![Value::str("Vocabulary.zip")])]);
            self.0
                .map(Value::Bool)
                .ok_or_else(|| DataError::Unavailable("write".into()))
        }
    }

    let plan = compile_module_example(
        "platforms/ios.md",
        "deck",
        &[
            "contract modules/deck/module.contract",
            "contract app.contract",
        ],
    );
    let mut runner = Runner::boot(
        plan,
        Deck(None),
        Kernel::with_monospace(),
        Default::default(),
        "/",
    )
    .unwrap();
    let button = runner.kernel().find_by_test_id("export")[0];
    for (result, message, disabled) in [
        (Some(false), "Cancelled. Try again.", false),
        (None, "Export failed. Try again.", false),
        (Some(true), "Saved", true),
    ] {
        runner.data().0 = result;
        runner.dispatch(button, Event::Press).unwrap();
        let nodes = runner.kernel().tree().preorder_nodes();
        let texts: Vec<_> = nodes
            .iter()
            .filter_map(|n| n.props.str(PropId::Text))
            .collect();
        assert_eq!(texts, ["Export", message]);
        let node = runner.kernel().node(button).unwrap();
        assert_eq!(node.props.bool(PropId::Disabled), Some(disabled));
    }
}

#[test]
fn native_editor_recipe_tracks_equal_edits_and_rejects_late_ones() {
    use crate::exact_runner::{Kernel, Runner};
    use exact_plan::Value;

    let plan = compile_module_example(
        "recipes/native-views.md",
        "search",
        &[
            "contract modules/search/module.contract",
            "swift modules/search/ios/Search.swift",
            "contract app.contract",
        ],
    );
    let mut runner =
        Runner::boot(plan, (), Kernel::with_monospace(), Default::default(), "/").unwrap();
    let edit = |epoch, serial, text: &str| {
        vec![Value::record(vec![
            Value::Number(epoch),
            Value::Number(serial),
            Value::str(text),
        ])]
    };
    for serial in [2., 3.] {
        runner.act("accept", edit(0., serial, "生")).unwrap();
        assert_eq!(runner.slot("ack"), Some(&Value::Number(serial)));
    }
    runner.act("accept", edit(0., 1., "old")).unwrap();
    assert_eq!(runner.slot("ack"), Some(&Value::Number(3.)));
    assert_eq!(runner.slot("query"), Some(&Value::str("生")));
    for epoch in [1., 2.] {
        runner.act("clear", vec![]).unwrap();
        assert_eq!(runner.slot("epoch"), Some(&Value::Number(epoch)));
    }
    runner.act("accept", edit(0., 4., "late")).unwrap();
    assert_eq!(runner.slot("ack"), Some(&Value::Number(0.)));
    assert_eq!(runner.slot("query"), Some(&Value::str("")));
    runner.act("accept", edit(2., 1., "new")).unwrap();
    assert_eq!(runner.slot("query"), Some(&Value::str("new")));
}

#[test]
fn intersect_help_and_paging_guide_match_native_admission() {
    use crate::vocab::{stdout, vocab};
    use exact_core_plan::{AdmissionHost, StyleColumn};

    let text = stdout(&vocab(&["intersect", "intersect-margin"]));
    let entries: serde_json::Value = serde_json::from_str(&stdout(&vocab(&[
        "--json",
        "intersect",
        "intersect-margin",
        "responsive-columns",
    ])))
    .unwrap();
    let note = entries[0]["attribute"]["note"]
        .as_str()
        .expect("intersect help");
    assert_eq!(entries[1]["attribute"]["note"], note);
    assert_eq!(text.matches(note).count(), 2, "{text}");
    let guide = entries[2]["recipe"]["text"].as_str().unwrap();
    for help in [note, guide] {
        for term in [
            "The web and macOS deliver `intersect`",
            "iOS",
            "`reachend=`",
            "`list virtualized=true`",
            "`scroll=`",
        ] {
            assert!(help.contains(term), "missing {term} in {help}");
        }
    }
    let plan = contract::compile(&paging_columns()).unwrap();
    for (name, host, column) in [
        ("iOS", AdmissionHost::UIKit, StyleColumn::Ios),
        ("macOS", AdmissionHost::AppKit, StyleColumn::Web),
        ("Android", AdmissionHost::AndroidCanvas, StyleColumn::Web),
        ("Linux", AdmissionHost::Gtk, StyleColumn::Web),
    ] {
        let admission = exact_core_link::dynamic_images(column)
            .admit_on(host, &plan, |_, _| {})
            .unwrap();
        assert_eq!(
            admission.missing.get("handlers.event.intersect"),
            (host != AdmissionHost::AppKit).then_some(&1),
            "{name}"
        );
    }
}

fn paging_columns() -> String {
    blocks()
        .into_iter()
        .find(|block| {
            block.doc.ends_with("recipes/responsive-columns.md")
                && block.info == "contract"
                && block.body.starts_with("component Feed\n")
        })
        .expect("paging columns example")
        .body
}

#[test]
fn the_paging_columns_recipe_ignores_leave_and_loads_until_the_last_page() {
    use crate::exact_runner::{Event, Runner};
    use crate::exact_runner::{Kernel, Offer};
    use exact_plan::Value;

    let mut runner = Runner::boot(
        contract::compile(&paging_columns()).unwrap(),
        (),
        Kernel::with_monospace(),
        Default::default(),
        "/",
    )
    .unwrap();
    runner
        .act(
            "loadMore",
            vec![Value::record(vec![Value::Bool(false), Value::Number(0.0)])],
        )
        .unwrap();
    let cards = |count| Value::list((0..count).map(|n| Value::Number(n as f64)).collect());
    assert_eq!(runner.slot("cards"), Some(&cards(3)));
    for count in [6, 9, 12] {
        let root = runner.kernel().roots()[0];
        runner
            .kernel_mut()
            .compute_layout(root, Offer::definite(390.0, 844.0))
            .unwrap();
        let due = runner.intersect_due();
        assert_eq!(due.len(), 1, "one marker after all columns");
        let entry = &due[0];
        assert!(entry.is_intersecting);
        assert!(runner.intersect_delivered(entry));
        runner
            .dispatch(
                entry.view,
                Event::Intersect {
                    is_intersecting: entry.is_intersecting,
                    intersection_ratio: entry.intersection_ratio,
                },
            )
            .unwrap();
        assert_eq!(runner.slot("cards"), Some(&cards(count)));
    }
    assert!(runner.intersect_due().is_empty());
    assert!(runner.kernel().find_by_test_id("load-more").is_empty());
}

#[test]
fn the_long_list_recipe_appends_pages_and_stops_at_the_last() {
    use crate::exact_runner::Kernel;
    use crate::exact_runner::{DataError, DataSource, Runner};
    use exact_plan::Value;

    #[derive(Default)]
    struct Pages(Vec<usize>);

    impl DataSource for Pages {
        fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
            assert_eq!(source, "loadCatalog");
            let [Value::Number(offset)] = args else {
                panic!("expected a row offset, got {args:?}")
            };
            let row = *offset as usize;
            self.0.push(row);
            if self.0 == [0, 1] {
                return Err(DataError::Unavailable("offline".into()));
            }
            Ok(Value::record(vec![
                Value::list(vec![Value::record(vec![
                    Value::str(&row.to_string()),
                    Value::list(vec![]),
                ])]),
                Value::Bool(row < 2),
            ]))
        }
    }
    let source = blocks()
        .into_iter()
        .find(|b| b.doc.ends_with("recipes/long-lists.md") && b.info == "contract")
        .expect("long list example")
        .body;
    let mut runner = Runner::boot(
        contract::compile(&source).unwrap(),
        Pages::default(),
        Kernel::with_monospace(),
        Default::default(),
        "/",
    )
    .unwrap();
    // The final row holds the loading and retry controls.
    assert_eq!(runner.collections()[0].count, 2);
    for (action, rows) in [
        ("loadMore", 2), // Offline. The loaded row stays in place.
        ("loadMore", 2), // Only an explicit retry can repeat the request.
        ("tryAgain", 3),
        ("loadMore", 4),
        ("loadMore", 4),
    ] {
        runner.act(action, vec![]).unwrap();
        assert_eq!(runner.collections()[0].count, rows);
    }
    assert_eq!(runner.data().0, [0, 1, 1, 2]);
}

#[test]
fn every_contract_example_in_the_guides_compiles_and_every_test_parses() {
    let dir = std::env::temp_dir().join(format!("exact-docs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("app.contract");
    let (mut compiled, mut parsed) = (0, 0);
    let mut failures = Vec::new();
    let mut termination = std::collections::BTreeMap::new();
    let all_blocks = blocks();
    for block in &all_blocks {
        // Materialize named companion data files (e.g. ```json cities.json) beside
        // `app.contract` so `data ... from "./cities.json"` recipe examples compile
        // against their exact documented fixtures.
        if let Some(file_name) = block
            .info
            .strip_prefix("json ")
            .or_else(|| block.info.strip_prefix("md "))
            .or_else(|| block.info.strip_prefix("txt "))
            .map(str::trim)
            .filter(|name| !name.is_empty() && !name.contains(".."))
        {
            let file = dir.join(file_name);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&file, &block.body).unwrap();
        }
    }
    for block in all_blocks {
        // A diagnostic's line is the block's, so the document line is the
        // fence's plus it.
        let at = |line: u32| format!("{}:{}", block.doc.display(), block.line + line as usize);
        match block.info.as_str() {
            "contract" if block.check.is_some() => {}
            "contract" => {
                compiled += 1;
                // A declared sound the example names is a short WAV here
                // (LLP 1096 D1: the compiler reads it).
                for line in block.body.lines() {
                    if let Some(src) = line
                        .strip_prefix("sound \"")
                        .and_then(|r| r.strip_suffix('"'))
                    {
                        let file = dir.join(src);
                        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                        std::fs::write(&file, wav()).unwrap();
                    }
                }
                // A design shown before it in its section is the app's.
                let forma = dir.join("app.forma");
                match &block.design {
                    Some(design) => {
                        std::fs::write(&forma, design).unwrap();
                        // An icon's SVG the design names is a one-colour
                        // triangle here (the compiler reads it).
                        for src in design.split("svg \"").skip(1) {
                            let file = dir.join("assets").join(src.split('"').next().unwrap());
                            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                            std::fs::write(&file, ICON_SVG).unwrap();
                        }
                    }
                    None => {
                        let _ = std::fs::remove_file(&forma);
                    }
                }
                if let Err(all) = contract::compile_path_source_all(&path, &block.body, false) {
                    for e in all {
                        failures.push(format!("{}: [{}] {}", at(e.span.line), e.id, e.message));
                    }
                }
                // `verify` counts a warning as a problem, so an example a
                // builder copies as written must draw none; information it
                // only says. The reference guides show some warnings on purpose.
                if copied(&block.doc) {
                    std::fs::write(&path, &block.body).unwrap();
                    let warnings = contract::compile_path_all_warned(&path, false).1;
                    for e in warnings.iter().filter(|w| !contract::information(w)) {
                        if e.id == "lower-termination-bound" {
                            let guide = block
                                .doc
                                .file_name()
                                .unwrap()
                                .to_string_lossy()
                                .into_owned();
                            *termination.entry(guide).or_insert(0) += 1;
                        } else {
                            failures.push(format!("{}: [{}] {}", at(e.span.line), e.id, e.message));
                        }
                    }
                }
            }
            "forma" => {
                parsed += 1;
                if let Err(all) = exact_forma::check(&block.body, &contract_lower::forma_vocab()) {
                    for d in all {
                        failures.push(format!("{}: [{}] {}", at(d.line), d.id, d.message));
                    }
                }
            }
            "contract-test" => {
                parsed += 1;
                if let Err(e) = contract::tests(&block.body) {
                    failures.push(format!("{}: [{}] {}", at(e.span.line), e.id, e.message));
                }
            }
            _ => {}
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        termination,
        [
            ("dates-and-days.md", 4),
            ("edit-sheet.md", 2),
            ("editable-rows.md", 3),
            ("keyboard-and-focus.md", 1),
            ("list-rows.md", 2),
            ("motion.md", 1),
            ("random-and-shuffle.md", 1),
            ("responsive-columns.md", 4),
            ("tools.md", 2),
        ]
        .into_iter()
        .map(|(name, count)| (name.to_owned(), count))
        .collect(),
        "list-step warnings in the complete guide examples",
    );
    assert!(compiled > 0 && parsed > 0, "no examples found");
    assert!(
        failures.is_empty(),
        "{} of {compiled} contract and {parsed} contract-test blocks fail; fence a deliberately partial block as `text`:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Blocks marked `<!-- check: app -->`, `<!-- check: route <name> -->` and
/// `<!-- check: file -->` are one app split across a guide (LLP 1115 D7;
/// docs/recipes/navigation-stack.md): the `app` blocks in order, each `route` block in
/// place of the placeholder under `if e.name == "<name>"`, and each `file`
/// block appended. The assembled app compiles with no diagnostics.
#[test]
fn every_split_app_in_the_guides_compiles_assembled() {
    let dir = std::env::temp_dir().join(format!("exact-docs-app-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("app.contract");
    let mut docs: Vec<(PathBuf, Vec<Block>)> = Vec::new();
    let all_blocks = blocks();
    for block in &all_blocks {
        // Materialize named companion data files (e.g. ```json cities.json) beside
        // `app.contract` so `data ... from "./cities.json"` recipe examples compile
        // against their exact documented fixtures.
        if let Some(file_name) = block
            .info
            .strip_prefix("json ")
            .or_else(|| block.info.strip_prefix("md "))
            .or_else(|| block.info.strip_prefix("txt "))
            .map(str::trim)
            .filter(|name| !name.is_empty() && !name.contains(".."))
        {
            let file = dir.join(file_name);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&file, &block.body).unwrap();
        }
    }
    for block in all_blocks {
        if block.info != "contract" || block.check.is_none() {
            continue;
        }
        match docs.last_mut() {
            Some((doc, list)) if *doc == block.doc => list.push(block),
            _ => docs.push((block.doc.clone(), vec![block])),
        }
    }
    assert!(
        !docs.is_empty(),
        "no split apps found (docs/recipes/navigation-stack.md has one)"
    );
    let mut failures = Vec::new();
    for (doc, list) in &docs {
        let parts: Vec<(&str, &str)> = list
            .iter()
            .map(|b| (b.check.as_deref().unwrap_or(""), b.body.as_str()))
            .collect();
        let (app, wrong) = assemble(&parts);
        for (i, why) in wrong {
            failures.push(format!("{}: {why}", list[i].at()));
        }
        if let Err(all) = contract::compile_path_source_all(&path, &app, false) {
            let lines: Vec<&str> = app.lines().collect();
            for e in all {
                let at = lines
                    .get(e.span.line.saturating_sub(1) as usize)
                    .copied()
                    .unwrap_or("");
                failures.push(format!(
                    "{} (assembled line {}: `{}`): [{}] {}",
                    doc.display(),
                    e.span.line,
                    at.trim(),
                    e.id,
                    e.message
                ));
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        failures.is_empty(),
        "{} failures in assembled guide apps:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The starter patterns (LLP 1116.001 D3): each directory under
/// `docs/patterns` holding an `app.contract`, by path from the repo root.
pub(crate) fn patterns() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/docs/patterns");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|dir| dir.join("app.contract").is_file())
        .collect();
    dirs.sort();
    dirs
}

/// Every retained pattern compiles with only its documented diagnostics.
#[test]
fn every_pattern_compiles_with_expected_diagnostics() {
    let mut failures = Vec::new();
    let mut termination = std::collections::BTreeMap::new();
    let all = patterns();
    assert!(all.len() >= 5, "docs/patterns has {} patterns", all.len());
    for dir in &all {
        let path = dir.join("app.contract");
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let at = |e: &contract::CompileError| {
            format!(
                "{name}/app.contract:{}: [{}] {}",
                e.span.line, e.id, e.message
            )
        };
        if let Err(all) = contract::compile_path_all(&path, false) {
            failures.extend(all.iter().map(at));
        }
        let warnings = contract::compile_path_all_warned(&path, false).1;
        for warning in &warnings {
            if warning.id == "lower-termination-bound" {
                *termination.entry(name.clone()).or_insert(0) += 1;
            } else {
                failures.push(at(warning));
            }
        }
    }
    assert_eq!(
        termination,
        [("list-detail", 6), ("rest", 5), ("site", 8), ("tabs", 7)]
            .into_iter()
            .map(|(name, count)| (name.to_owned(), count))
            .collect(),
        "list-step warnings in the complete starter patterns",
    );
    assert!(
        failures.is_empty(),
        "{} failures in docs/patterns:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The app a guide's marked blocks make, in order: the `app` blocks, each
/// `route <name>` block in place of its placeholder, each `file` block
/// appended; and what is wrong with a part, by its index.
pub(crate) fn assemble(parts: &[(&str, &str)]) -> (String, Vec<(usize, String)>) {
    let mut wrong = Vec::new();
    let mut app = String::new();
    for (_, body) in parts.iter().filter(|(check, _)| *check == "app") {
        app.push_str(body);
    }
    let mut filled = std::collections::HashSet::new();
    for (i, (check, body)) in parts.iter().enumerate() {
        let known = *check == "app"
            || *check == "file"
            || check
                .strip_prefix("route ")
                .is_some_and(|n| !n.trim().is_empty());
        if !known {
            wrong.push((
                i,
                format!("unknown check marker `{check}` (use `app`, `file` or `route <name>`)"),
            ));
            continue;
        }
        if let Some(name) = check.strip_prefix("route ") {
            let name = name.trim();
            if !filled.insert(name.to_string()) {
                wrong.push((i, format!("route `{name}` is filled twice")));
                continue;
            }
            match fill_route(&app, name, body) {
                Some(filled) => app = filled,
                None => wrong.push((
                    i,
                    format!("no `if e.name == \"{name}\"` placeholder in the app blocks"),
                )),
            }
        }
    }
    for (_, body) in parts.iter().filter(|(check, _)| *check == "file") {
        app.push('\n');
        app.push_str(body);
    }
    (app, wrong)
}

/// The app with the route's block in place of the lines under
/// `if e.name == "<name>"` (the placeholder screen and its comment).
fn fill_route(app: &str, name: &str, route: &str) -> Option<String> {
    let lines: Vec<&str> = app.lines().collect();
    let head = format!("if e.name == \"{name}\"");
    let at = lines.iter().position(|l| l.trim() == head)?;
    let depth = lines[at].len() - lines[at].trim_start().len();
    let mut end = at + 1;
    while end < lines.len() {
        let l = lines[end];
        if !l.trim().is_empty() && l.len() - l.trim_start().len() <= depth {
            break;
        }
        end += 1;
    }
    let pad = " ".repeat(depth + 2);
    let mut out: Vec<String> = lines[..=at].iter().map(|l| l.to_string()).collect();
    for l in route.lines() {
        out.push(if l.trim().is_empty() {
            String::new()
        } else {
            format!("{pad}{l}")
        });
    }
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    let mut s = out.join("\n");
    s.push('\n');
    Some(s)
}

/// A one-colour icon: one filled path under its viewBox.
const ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M8 5v14l11-7z"/></svg>"#;

/// A 10 ms, 48 kHz, 16-bit mono WAV of silence.
fn wav() -> Vec<u8> {
    let data = 480u32 * 2;
    let mut b = b"RIFF".to_vec();
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&[1, 0, 1, 0]);
    b.extend_from_slice(&48_000u32.to_le_bytes());
    b.extend_from_slice(&96_000u32.to_le_bytes());
    b.extend_from_slice(&[2, 0, 16, 0]);
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    b.resize(b.len() + data as usize, 0);
    b
}

#[test]
fn readout_examples_pass_native_admission_without_width_warnings() {
    let examples = blocks();
    let dir = std::env::temp_dir().join(format!("exact-readouts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("app.contract");
    let results = [
        "numeric-readout.md",
        "content-design.md",
        "timer-that-survives-relaunch.md",
    ]
    .map(|recipe| {
        let block = examples
            .iter()
            .find(|b| b.doc.ends_with(recipe) && b.info == "contract")
            .expect(recipe);
        std::fs::write(&path, &block.body).unwrap();
        (recipe, contract::compile_path_all_warned(&path, false))
    });
    std::fs::remove_dir_all(&dir).unwrap();
    for (recipe, (result, warnings)) in results {
        let (plan, _) = result.unwrap();
        assert!(warnings.is_empty(), "{recipe}: {warnings:?}");
        for host in ["ios", "macos", "android"] {
            let (links, target) = contract::target_links(host, &plan);
            let missing = links.admit_on(target, &plan, |_, _| {}).unwrap().missing;
            assert!(missing.is_empty(), "{recipe} on {host}: {missing:?}");
        }
    }
}
