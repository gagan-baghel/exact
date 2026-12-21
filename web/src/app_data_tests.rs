use super::*;
use exact_engine_api::{Calls as _, Engine as _, Reply};
use std::{cell::Cell, rc::Rc, time::Instant};

struct Mono;
impl exact_engine_api::StyledPlatform for Mono {
    fn measure(&self, r: &exact_engine_api::Measurement<'_>) -> exact_engine_api::Metrics {
        let len: usize = r.runs.iter().map(|run| run.text.len()).sum();
        let size = r.runs[0].style.font_size;
        exact_engine_api::Metrics::new(len as f32 * size / 2., size, size * 0.8)
    }
}

const SCRIPT: &[u8] = include_bytes!("../../apps/web-fixture/data/app.ts");

#[derive(Clone, Default)]
pub(super) struct Work {
    counts: Rc<Cell<(usize, usize)>>,
    repeat: bool,
}

impl Work {
    pub(super) fn visit(&self) {
        let (asks, visits) = self.counts.get();
        self.counts.set((asks, visits + 1));
    }
}

impl Count {
    pub(super) fn observe_query(&self, text: &str) {
        let (asks, visits) = self.work.counts.get();
        self.work.counts.set((asks + 1, visits));
        if self.work.repeat {
            std::hint::black_box(self.run(text));
        }
    }
}

fn open(plan: exact_plan::Plan, mut data: Count, url: &str) -> exact_core_engine::CoreEngine {
    let column = exact_kernel_style::style::metrics::column();
    let mut links = exact_core_link::dynamic(column);
    links.property_mask = (links.property_mask & !exact_core_plan::TABS)
        | exact_core_plan::tabs(&plan)
        | exact_core_plan::IMAGES;
    let mut engine = exact_core_engine::CoreEngine::selected(
        plan,
        1,
        exact_core_engine::HostInputs {
            viewport: exact_engine_api::DEFAULT_VIEWPORT,
            platform: Box::new(Mono),
            column,
        },
        links,
    )
    .unwrap();
    engine.open(url).unwrap();
    let mut store = exact_data_seam::Store::new(data.grants(), []);
    for call in engine.take_calls() {
        let args = match exact_plan::Value::from_bytes(&call.args) {
            Ok(exact_plan::Value::List(items)) => items.to_vec(),
            _ => Vec::new(),
        };
        let reply = match data.answer(&mut store, &call.source, &args) {
            Ok(exact_data_seam::Answer::Now(v)) => Reply::Called(Ok(v.to_bytes())),
            other => panic!("unexpected app_data answer: {other:?}"),
        };
        assert_eq!(
            engine.deliver(&call.capability, reply),
            exact_engine_api::Verdict::Accepted
        );
    }
    engine
}

fn baked_guard_fixture(app: &std::path::Path, development: bool) -> crate::Compiled {
    use std::fs;
    fs::create_dir(app).unwrap();
    let app = app.canonicalize().unwrap();
    fs::write(
        app.join("app.json"),
        include_str!("../../apps/web-fixture/data/app.json"),
    )
    .unwrap();
    fs::write(
        app.join("app.forma"),
        "forma guards\n\naxes\n  density = compact | roomy\n\ntheme\n  space = 4px\n    when density=roomy: 8px\n",
    )
    .unwrap();
    let entry = app.join("app.contract");
    fs::write(
        &entry,
        include_str!("../tests/fixtures/baked-guards.contract"),
    )
    .unwrap();
    let (plan, map) = contract::compile_path_mapped_with_omissions(&entry, development).unwrap();
    let mut builder = PlanBuilder::from_plan(plan);
    let id = exact_plan::ResourcesId(0);
    builder.set_resource_initial(
        id,
        &Value::record(vec![Value::Bool(false), Value::Bool(true)]),
    );
    builder.set_resource_initial_args(id, &[]);
    let reads = resource_steps(builder.plan()).unwrap();
    (fold(builder, &reads, &[true]).unwrap(), map)
}

#[test]
fn opposite_baked_guards_resolve_in_cold_route_evaluation() {
    let temp = tempfile::tempdir().unwrap();
    let (compiled, _) = baked_guard_fixture(&temp.path().join("app"), false);
    let plan = crate::plan::Plan::new(&compiled);
    let gates = plan.baked_arms();
    assert_eq!(gates.len(), 2);
    for route in ["/", "/detail"] {
        let runner = crate::projection::boot(compiled.clone(), route).unwrap();
        for (&id, &arm) in gates {
            let actual = crate::regions::evaluate(&plan, &runner, plan.region(id).subject);
            assert_eq!(actual, Ok(Value::Bool(arm == 0)), "{route}, region {id:?}");
        }
    }
}

#[test]
#[ignore = "exports routed browser publications with an omitted first site"]
fn baked_guard_browser_publications() {
    let temp = tempfile::tempdir().unwrap();
    let out = std::env::var_os("EXACT_ARRANGEMENT_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned())
        .join("guards");
    for (mode, development) in [("release", false), ("development", true)] {
        let app = temp.path().join(mode);
        let (mut plan, map) = baked_guard_fixture(&app, development);
        // The plan already contains the source's checked answer.
        plan.sources.clear();
        // Contract requires a root element. Give the first conditional child
        // site zero at the plan boundary while keeping the view's structure.
        let root = exact_plan::NodesId(0);
        let omitted = exact_plan::NodesId(1);
        assert!(!crate::plan::Plan::new(&plan).baked_site(&plan.node(omitted)));
        plan.nodes.to_mut().swap(0, 1);
        for node in plan.nodes.to_mut() {
            if node.parent == Some(root) {
                node.parent = Some(omitted);
            }
        }
        for region in &mut plan.regions {
            if region.parent == Some(root) {
                region.parent = Some(omitted);
            }
        }
        let request = crate::Build {
            app,
            out: out.join(mode),
            development,
            fragment: None,
        };
        let mut census = crate::census::Census::default();
        let prepared = crate::prepare_checked(&request, &mut census, Some(&(plan, map))).unwrap();
        if development {
            assert!(census.sites[0].is_null());
        }
        crate::output::publish(&request.out, prepared.files).unwrap();
    }
}

fn plan_with_launch_argument(input: &str) -> exact_plan::Plan {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(
        app.join("app.json"),
        include_str!("../../apps/web-fixture/data/app.json"),
    )
    .unwrap();
    std::fs::write(
        app.join("app.contract"),
        format!(
            r#"routes nav
  home "/" render=build
  answerPage "/answer" render=build

component App
  derive raw = searchParam(top(nav), "q")
  derive text = raw == "" ? "{input}" : raw
  resource answer = countLetters(text) as shape number
  view
    text `${{answer}}`
"#
        ),
    )
    .unwrap();
    contract::compile_path(&app.join("app.contract")).unwrap()
}

#[test]
fn app_data_bake_and_launch_work() {
    for size in [8, 64, 512] {
        let input = "aaaaaabc".repeat(size / 8);
        let plan = plan_with_launch_argument(&input);
        let module = Count::read("countLetters", SCRIPT).unwrap();
        let work = &module.work.counts;
        let start = Instant::now();
        let baked = contract::bake(plan.clone(), module.clone()).unwrap();
        let bake_us = start.elapsed().as_micros();
        assert_eq!(work.replace((0, 0)), (1, size));

        let start = Instant::now();
        let same = open(baked.clone(), module.clone(), "/answer");
        let equal_us = start.elapsed().as_micros();
        assert_eq!(
            same.resource_by_name("answer"),
            Some(&Value::Number((size * 3 / 4) as f64))
        );
        assert_eq!(work.get(), (0, 0));

        let start = Instant::now();
        let new = open(
            baked,
            module.clone(),
            &format!("/answer?q={}", "ab".repeat(size / 2)),
        );
        let changed_us = start.elapsed().as_micros();
        assert_eq!(
            new.resource_by_name("answer"),
            Some(&Value::Number((size / 2) as f64))
        );
        assert_eq!(work.replace((0, 0)), (1, size));

        let mut seed = module.clone();
        seed.work.repeat = true;
        contract::bake(plan, seed).unwrap();
        let counts = work.get();
        assert_eq!(counts, (1, size * 2));
        assert_ne!(counts, (1, size), "second traversal met the work law");
        println!(
            "APP_DATA_WORK units={size} bake=1/{size}/{bake_us}us equal=0/0/{equal_us}us changed=1/{size}/{changed_us}us seed=1/{}",
            counts.1
        );
    }
}

#[test]
fn seeded_app_data_utf16_visits_and_argument_refusal() {
    let mut module = Count::read("countLetters", SCRIPT).unwrap();
    assert_eq!(
        module
            .query("countLetters", &[Value::str("aé🙂a")])
            .unwrap(),
        Value::Number(2.0)
    );
    assert_eq!(module.work.counts.replace((0, 0)), (1, 5));
    for (name, value) in [
        ("anotherSource", Value::Unit),
        ("countLetters", Value::Bool(false)),
    ] {
        assert!(module.query(name, &[value]).is_err());
        assert_eq!(module.work.counts.get(), (0, 0));
    }
}

#[path = "app_data_publication_tests.rs"]
mod publication;

const STREAM_AND_PAGES: &str = r#"
source changes() -> string:
  url "https://requests.example/changes"
component App:
  state latest = ""
  resource title = localTitle() as shape string
  resource event = changes()
  resource feed = changes()
    pages cursor: string
    next page => some(page)
    limit 2
  action record:
    latest = event
  view:
    column:
      text title
      text latest
      text feed.length.toString()
"#;

fn stream_and_pages(
    resource: &str,
) -> Result<(exact_plan::Plan, crate::live_replies::Replies), String> {
    let app = tempfile::tempdir().unwrap();
    let manifest = serde_json::json!({
        "name": "History",
        "app": {"id": "dev.exact.history", "name": "History"},
        "event_streams": {(resource): {"on_event": "record"}}
    });
    std::fs::write(app.path().join("app.json"), manifest.to_string()).unwrap();
    let entry = app.path().join("app.contract");
    std::fs::write(&entry, STREAM_AND_PAGES).unwrap();
    let (compiled, map) = contract::compile_path_mapped_with_omissions(&entry, false).unwrap();
    let replies = crate::live_replies::Replies::read(&manifest, &Plan::new(&compiled), &map)?;
    Ok((compiled, replies))
}

#[test]
fn a_fixed_get_cannot_be_both_a_page_chain_and_an_event_stream() {
    let refusal = stream_and_pages("feed")
        .err()
        .expect("a page needs one reply per request");
    assert!(refusal.contains("feed") && refusal.contains("paginated"));
}

#[test]
fn rust_bake_keeps_the_event_reader_off_the_adjacent_page_chain() {
    let (compiled, replies) = stream_and_pages("event").unwrap();
    let entry = rust_plan::Entry::new(&compiled).unwrap();
    let baked = entry.evaluate(|_| Ok(Value::str("Catalog"))).unwrap();
    let folded = entry.fold(baked).unwrap();
    let mut plan = Plan::new(&folded);
    plan.facts.replies = replies;
    assert_eq!(plan.str(plan.resources[0].name), "event");
    assert!(plan.pagination(exact_plan::ResourcesId(1)).is_some());
    let mut js = String::new();
    crate::live_replies::emit(&plan, &mut crate::census::Census::default(), &mut js);
    assert!(
        js.starts_with("const eventStreams={0:"),
        "{}",
        js.lines().next().unwrap_or_default()
    );
}

#[test]
fn rust_bake_retains_the_runtime_page_chain_after_a_fixed_answer() {
    let source = r#"type Page = { token: string? }
source catalog(after: string?) -> Page:
  url "https://requests.example/catalog"
  method "POST"
  body json
component App:
  resource title = localTitle() as shape string
  resource feed = catalog(cursor)
    pages cursor: string
    next page => page.token
    limit 3
    when !pending(title) && !failed(title)
  action advance:
    more feed
  view:
    column:
      text title
      text feed.length.toString()
      button "More" press=advance
"#;
    let compiled = contract::compile(source).unwrap();
    let entry = rust_plan::Entry::new(&compiled).unwrap();
    let baked = entry.evaluate(|_| Ok(Value::str("Catalog"))).unwrap();
    let folded = entry.fold(baked).unwrap();
    assert_eq!(folded.resources.len(), 1);
    assert_eq!(folded.str(folded.resources[0].name), "feed");
    let page = folded.pagination(exact_plan::ResourcesId(0)).unwrap();
    assert_eq!(page.max_pages, 3);
    // Both title status reads fold to the same constant.
    let mut key = instructions(folded.code(page.query_key_expr));
    assert_eq!(key.next().unwrap().unwrap().op, Opcode::LoadDerive);
    assert_eq!(key.next().unwrap().unwrap().op, Opcode::List);

    let varying = source
        .replace("    when !pending(title) && !failed(title)\n", "")
        .replace("localTitle()", "localTitle(hasMore(feed))")
        .replace("catalog(cursor)", "catalog(some(\"fixed\"))")
        .replace("page => page.token", "page => some(\"next\")");
    let compiled = contract::compile(&varying).unwrap();
    let refusal = rust_plan::Entry::new(&compiled).err().unwrap();
    assert_eq!(refusal.id, "web.rust-bake-carrier");
}

#[test]
fn rust_bake_preserves_nested_record_answers_when_folding_resources() {
    let source = r#"type Departure = { at: number, train: string }
type Station = { north: Departure[], south: Departure[], platform: number? }

component App:
  resource stations = timetable() as shape Station[]
  derive firstStation = first(stations)
  derive north = match firstStation { case some(s) => s.north, case none => [] }
  view:
    column:
      for d in north key=d.train:
        text d.train testId="train"
"#;
    let compiled = contract::compile(source).unwrap();
    let entry = rust_plan::Entry::new(&compiled).unwrap();
    let names = |fields: &[&str]| Value::list(fields.iter().copied().map(Value::str).collect());
    let departure = names(&["at", "train"]);
    let orders = Value::list(vec![
        names(&["north", "south", "platform"]),
        departure.clone(),
        departure,
    ]);
    let reply = |fields| {
        Value::record(vec![
            orders.clone(),
            Value::list(vec![Value::record(vec![
                Value::list(vec![Value::record(fields)]),
                Value::list(vec![]),
                Value::some(Value::Number(3.0)),
            ])]),
        ])
    };
    let mut fields = vec![Value::Number(1000.0), Value::str("Limited 202")];
    let answer = reply(fields.clone());
    fields.swap(0, 1);
    let wrong = reply(fields);
    let error = entry.evaluate(|_| Ok(wrong.clone())).unwrap_err();
    assert_eq!(error.id, "web.rust-bake-type");
    assert_eq!(error.source.as_deref(), Some("timetable"));

    let baked = entry.evaluate(|_| Ok(answer.clone())).unwrap();
    let folded = entry.fold(baked).unwrap();
    assert!(folded.resources.is_empty());
    let runner = crate::projection::boot(folded, "/").unwrap();
    let view = runner.find_views_by_test_id("train")[0];
    assert_eq!(
        runner
            .view_node(view)
            .unwrap()
            .props
            .str(exact_kernel_style::PropId::Text),
        Some("Limited 202")
    );
}

#[test]
fn type_only_imports_reach_the_checker_without_becoming_browser_modules() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let plan = contract::compile("component App:\n  view:\n    text \"Hello\"\n").unwrap();
    std::fs::write(root.join("types.ts"), "export type {Name} from './name'").unwrap();
    std::fs::write(root.join("name.ts"), "export type Name = string").unwrap();
    for import in [
        "import type {Name} from './types'",
        "import {type Name} from './types'",
        "type Name = import('./types').Name",
        "import type {} from './types'; type Name = string",
    ] {
        let source = format!("{import};\nexport function greet(n: Name) {{ return n }}");
        let (inputs, module) = esm::prepare(
            &root,
            &root.join("app.ts"),
            source.into_bytes(),
            &["greet".into()],
            &plan,
            &mut |p| p.canonicalize(),
            None,
        )
        .unwrap();
        assert_eq!(
            inputs.keys().collect::<Vec<_>>(),
            ["app.ts", "name.ts", "types.ts"]
        );
        let mut assets = std::collections::BTreeMap::new();
        module.attach(&mut Plan::new(&plan), &mut assets);
        assert_eq!(assets.len(), 1);
    }
}

#[test]
fn an_import_without_ts_resolves_a_file_or_a_directory_index_inside_the_app() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let app = root.join("app");
    fs::create_dir_all(app.join("lib")).unwrap();
    fs::write(app.join("lib/index.ts"), "export const v = 1").unwrap();
    fs::write(app.join("one.v2.ts"), "export const v = 2").unwrap();
    fs::write(root.join("outside.ts"), "export const v = 3").unwrap();
    fs::write(app.join("data.json"), "{}").unwrap();
    let plan = contract::compile("component App:\n  view:\n    text \"Hello\"\n").unwrap();
    let prepare = |name: &str| {
        let source = format!("import {{v}} from '{name}';\nexport function greet() {{ return v }}");
        esm::prepare(
            &app,
            &app.join("app.ts"),
            source.into_bytes(),
            &["greet".into()],
            &plan,
            &mut |p| p.canonicalize(),
            None,
        )
        .map(|(inputs, _)| inputs.into_keys().collect::<Vec<_>>())
    };
    assert_eq!(prepare("./lib").unwrap(), ["app.ts", "lib/index.ts"]);
    assert_eq!(prepare("./one.v2").unwrap(), ["app.ts", "one.v2.ts"]);
    for (name, reason) in [
        ("../outside", "inside the app directory"),
        ("./data.json", "expected a .ts module"),
        ("./absent.js", "expected a .ts module"),
        ("./lib.ts", "missing TypeScript module"),
    ] {
        let error = prepare(name).unwrap_err();
        assert!(error.contains(reason), "{name}: {error}");
    }
    fs::write(app.join("lib.ts"), "export const v = 4").unwrap();
    assert_eq!(prepare("./lib").unwrap(), ["app.ts", "lib.ts"]);
}
