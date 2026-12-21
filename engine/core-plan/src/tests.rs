use super::*;
use exact_plan::{Code, Opcode, Stdlib, Value};
use std::{collections::BTreeSet, path::Path};

#[path = "admission_tests.rs"]
mod admission_tests;
#[path = "code_pool_tests.rs"]
mod code_pool_tests;
#[path = "computed_tests.rs"]
mod computed_tests;
#[path = "../../core-link/src/style.rs"]
mod dynamic_style;
#[path = "../../core-link/src/grid.rs"]
mod grid;
#[path = "inspection_tests.rs"]
mod inspection_tests;
#[path = "paint_tests.rs"]
mod paint_tests;

#[test]
fn the_uikit_viewport_follows_the_presenter_even_with_shared_web_metrics() {
    let web = Some(StyleColumn::Web);
    let ios = Some(StyleColumn::Ios);
    assert!(AdmissionHost::UIKit.uikit_viewport(web));
    assert!(AdmissionHost::Portable.uikit_viewport(ios));
    assert!(!AdmissionHost::Portable.uikit_viewport(web));
    assert!(!AdmissionHost::AppKit.uikit_viewport(ios));
}

/// The dynamic loader's links, for this crate's own tests.
pub(crate) const DYNAMIC: Links = Links {
    decoder: Decoder::with_timer_delays(u32::MAX, true, true),
    product: None,
    clipboard: Some(admit_clipboard::<true>),
    opcodes: exact_core_eval::supports,
    property_mask: PAINT_ORDER
        | VIEWPORT_MINIMA
        | PROPERTY_WORDS
        | LISTS
        | UNREAD_ROWS
        | GUARD_CALLS
        | DISPLAY_TOGGLE
        | OPTIONAL_DISPLAY
        | NATIVE_BAR
        | CENTERED_CAPTION
        | TABS
        | WINDOWS
        | SCROLL_ACTIONS
        | TIMERS,
    style_column: Some(StyleColumn::Web),
    uikit_row_inset: None,
    layout: Some(exact_core_layout::driver_all_without_inline),
    body: Bodies {
        admits: None,
        lower: exact_core_eval::lower,
    },
    run: Some(exact_core_eval::run),
    styles: Some(&StyleUnit {
        borders: Some(exact_core::layout_seam::read_border),
        block: Some(unsupported_blocks::<true>),
        display_scope: Some(style_in_scope::<true, true>),
        grid: Some(grid::LINK),
        offsets: Some(&OFFSET_BASES),
        math: Some(dynamic_style::math::attach),
        font_math: Some(dynamic_style::math::resolve_font),
        typography: Some(exact_core_layout::with_typography),
        insets: Some(exact_core::layout_seam::enable_insets),
        named: Some(NAMED_STYLES),
        metric: Some(dynamic_style::metric),
        baked: Some(baked::prepare_with::<{ GUARD_CALLS | DISPLAY_TOGGLE | OPTIONAL_DISPLAY }>),
        paint: Some(
            const {
                &paint::dynamic_bound_with::<{ UNREAD_ROWS | GUARD_CALLS }>()
                    .rotation_checks::<{ presentation::ROTATION_GUARDS }, true>()
                    .with_scale_origin()
            },
        ),
        parse: dynamic_style::parse,
        line_height: Some(LineHeights::with_theme(dynamic_style::parse)),
        bind: Some(bind_painted_style),
    }),
    routes: Some(ROUTES),
    regions: Some(KEYED_REGIONS.with_descriptions()),
    clips: Some(bound_clips::<true>()),
    data: Some(
        &SOURCES
            .with_members()
            .with_failures()
            .with_viewport()
            .with_host_facts()
            .with_page(),
    ),
    fetches: None,
    theme: Some(THEME),
    columns: Some(&COLUMNS),
    native: Some(const { &native_tables::NativeTables::select::<{ u8::MAX }>() }),
};

pub(crate) fn admit(plan: &Plan) -> Result<Admission, String> {
    DYNAMIC.admit(plan)
}

pub(crate) fn boot(plan: &Plan, session_id: u64, space: Constraints) -> Result<Session, String> {
    boot_selected(plan, session_id, space, "/", 0.0, DYNAMIC)
}

#[test]
fn mounted_handlers_keep_distinct_programs_across_slot_pages() {
    use exact_plan::{EventKind, SlotsId};
    let mut source = String::from(
        r#"component App
  state total = 0
  action set(n: number)
    total = n
  action add(n: number)
    total = total + n
  view
    column
      button "Set" press=set(5) testId="set"
"#,
    );
    for _ in 0..exact_core::slot::PAGE_SIZE {
        source.push_str("      text \"gap\"\n");
    }
    source.push_str("      button \"Add\" press=add(total + 2) testId=\"add\"\n");
    let plan = contract::compile(&source).unwrap();
    let mut session = boot(&plan, 1, Constraints::new(20480, 40960)).unwrap();
    let set = session.target("set").unwrap();
    let add = session.target("add").unwrap();
    assert!(add.slot - set.slot >= exact_core::slot::PAGE_SIZE as u32);
    let stale = exact_core::SlotId {
        generation: add.generation + 1,
        ..add
    };
    assert_eq!(session.node_site(stale), None);
    for (site, want) in [(set, 5.), (add, 12.), (add, 26.), (set, 5.)] {
        session.dispatch(site, EventKind::Press, None).unwrap();
        assert_eq!(session.slot(SlotsId(0)), Some(&Value::Number(want)));
    }
}

fn hello() -> Plan {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/hello/app.contract");
    Plan::decode(&contract::compile_path(&path).unwrap().encode()).unwrap()
}

#[test]
fn android_controls_cannot_present_motion_on_an_overlay() {
    for (node, leaf) in [("view", true), (r#"input aria-label="Title""#, false)] {
        let plan = contract::compile(&format!(
            "component App:\n  view:\n    {node} rotate=\"30deg\" -exact-layout-transition=\"1s linear\"\n"
        ))
        .unwrap();
        for controls in [0, CONTROLS] {
            let mut links = DYNAMIC;
            links.property_mask |= controls;
            let report = links
                .admit_on(AdmissionHost::AndroidCanvas, &plan, |_, _| {})
                .unwrap();
            for key in [
                "value.style.rotate",
                "value.style.rotate_axis",
                "value.style.layout_transition",
            ] {
                assert_eq!(
                    report.missing.contains_key(key),
                    !leaf,
                    "{node} {controls} {key}"
                );
            }
        }
    }
}

#[test]
fn list_seeks_leave_element_reveals_in_order_with_field_commands() {
    let plan = contract::compile(
        "component App:\n  state count = 0\n  view:\n    text `Count ${count}`\n",
    )
    .unwrap();
    let mut session = boot(&plan, 1, Constraints::new(640, 640)).unwrap();
    let command = |name: &str, n: usize| (name.to_owned(), vec![Value::Number(0.); n]);
    let focus = command("focus", 1);
    let reveal = command("scrollIntoView", 4);
    let seek = command("scrollIntoView", 7);
    let blur = command("blur", 0);
    session.restore_commands(vec![
        focus.clone(),
        seek.clone(),
        reveal.clone(),
        blur.clone(),
    ]);
    let seeks = session.drain_command_overloads(|name, n| name == "scrollIntoView" && n == 7);
    assert_eq!(seeks, [seek]);
    assert_eq!(session.drain_commands(), [focus, reveal, blur]);
}

#[test]
fn a_page_table_requires_explicit_admission_even_without_tail_opcodes() {
    let plan = contract::compile(
        "component App:\n  resource feed = fetch() pages c: string next p => none limit 3 as shape string\n  view:\n    text \"ready\"\n",
    ).unwrap();
    let links = Links {
        property_mask: DYNAMIC.property_mask | CONTROLS,
        ..DYNAMIC
    };
    assert!(links.admit(&plan).is_err());

    let key = "table.resource_pages";
    assert!(support::lookup(key).is_none());
    let pages = Links {
        property_mask: links.property_mask | PAGINATED,
        data: Some(const { &SOURCES.with_pages() }),
        ..links
    };
    assert!(pages.lookup::<0>()(key).is_none());
    let admission = pages.admit(&plan).unwrap();
    assert_eq!(admission.used.get(key), Some(&1));
    assert!(!admission.missing.contains_key(key));
}

#[test]
fn seeded_opcode_claim_is_refused_by_translation() {
    let mut p = Plan::decode(
        &contract::compile(
            "type R = {\n  x: string,\n}\ncomponent App:\n  resource r = items() as shape R\n  view:\n    text \"hi\"\n",
        )
        .unwrap()
        .encode(),
    )
    .unwrap();
    let start = p.code.len();
    // An opcode refused by a restricted link set, then claimed without a matching lowerer.
    p.code.to_mut().extend([
        Opcode::CurrentResource as u8,
        0,
        0,
        0,
        0,
        Opcode::Return as u8,
    ]);
    p.bindings.to_mut()[0].expr = Code {
        offset: start as u32,
        len: 6,
    };
    let plan = Plan::decode(&p.encode()).unwrap();
    let without = Links {
        opcodes: |name| name != "CurrentResource" && exact_core_eval::supports(name),
        ..DYNAMIC
    };
    let report = without.admit(&plan).unwrap();
    assert_eq!(
        report.missing,
        Counts::from([("opcode.CurrentResource".into(), 1)])
    );
    // Links that claim the opcode while their lowerer refuses it: admission accepts an opcode
    // by the links' names, and translation refuses the body.
    let claimed = Links {
        opcodes: |name| name == "CurrentResource" || exact_core_eval::supports(name),
        body: Bodies {
            admits: None,
            lower: |bytes| {
                if bytes.first() == Some(&(Opcode::CurrentResource as u8)) {
                    Err("translation lacks opcode.CurrentResource".into())
                } else {
                    exact_core_eval::lower(bytes)
                }
            },
        },
        ..DYNAMIC
    };
    assert!(inspect(
        &plan,
        support::lookup,
        &mut code::Scan::default(),
        Links {
            styles: None,
            regions: None,
            ..claimed
        }
    )
    .unwrap()
    .missing
    .is_empty());
    let reason = translate::scene::<{ u32::MAX }>(
        &plan,
        Constraints::new(640, 640),
        support::lookup,
        &mut code::Scan::default(),
        claimed,
        false,
        &translate::mount_order(&plan, claimed.regions),
    )
    .unwrap_err();
    assert_eq!(reason, "translation lacks opcode.CurrentResource");
    println!("{reason}");
}

const APPKIT_WHEEL_KEYS: &str =
    "prop.navigationHistory handlers.event.wheel handlers.event.historyswipe";

#[test]
fn appkit_wheel_events_require_native_rows_in_products() {
    let lookup = DYNAMIC.target_lookup::<UNREAD_ROWS>(AdmissionHost::AppKit);
    for key in APPKIT_WHEEL_KEYS.split_whitespace() {
        assert_eq!(
            lookup(key).is_some(),
            cfg!(any(not(exact_core_product), exact_native)),
            "{key}"
        );
    }
}

#[test]
fn schema_entries_have_one_disposition_and_no_stale_positive_rows() {
    use exact_core::style_ir::StylePropId;
    let format: serde_json::Value =
        serde_json::from_str(include_str!("../../../plan/tables/format.json")).unwrap();
    let p = hello();
    let mut keys = BTreeSet::new();
    for (kind, group) in [
        ("opcode", "opcodes"),
        ("stdlib", "stdlib"),
        ("table", "tables"),
        ("header", "header"),
    ] {
        for row in format[group].as_array().unwrap() {
            assert!(keys.insert(format!("{kind}.{}", row["name"].as_str().unwrap())));
        }
    }
    for (kind, schema) in [
        ("node", catalog::NODES),
        ("style", catalog::STYLES),
        ("prop", catalog::PROPS),
    ] {
        for &(id, name) in schema {
            assert!(keys.insert(ordinal(kind, schema, id)));
            assert_eq!(catalog::name(schema, id), Some(name));
        }
    }
    keys.extend(["pool.code", "pool.strings", "pool.data"].map(String::from));
    for op in Opcode::ALL {
        assert!(keys.contains(&format!("opcode.{op:?}")));
    }
    for f in Stdlib::ALL {
        assert!(keys.contains(&format!("stdlib.{}", f.name())));
    }
    let sections = catalog::section_counts(&p);
    let known: BTreeSet<_> = keys
        .iter()
        .map(String::as_str)
        .filter(|key| key.starts_with("table.") || key.starts_with("pool."))
        .collect();
    assert_eq!(
        sections
            .iter()
            .map(|(key, _)| *key)
            .collect::<BTreeSet<_>>(),
        known
    );
    // The corpus independently inventories active field values and derived constructs.
    keys.extend(
        include_str!("../tests/census.tsv")
            .lines()
            .filter_map(|line| {
                let mut columns = line.split('\t');
                (columns.next()? == "used").then(|| columns.next().unwrap().to_owned())
            })
            .filter(|key| support::keys().any(|name| name == key)),
    );
    let source = include_str!("../tests/fixtures/declared-source.contract");
    let plan = contract::compile(source).unwrap();
    let plan = Plan::decode(&plan.encode()).unwrap();
    let fixture = Links {
        fetches: Some(exact_core_fetch::FETCHES),
        ..DYNAMIC
    }
    .admit(&plan)
    .unwrap();
    assert!(fixture.missing.is_empty(), "{:?}", fixture.missing);
    for key in ["fetches.document", "mutations.mode.parallel"] {
        assert_eq!(fixture.used.get(key), Some(&1), "{key}");
        keys.insert(key.into());
    }
    let transfer = contract::compile(
        r#"component App:
  state label = "Bay & Ridge"
  resource receipt = preview() with escapeHtml(label) as shape string else empty()
  state x = 0
  action settled:
    x = 0
  action measured(w: number, h: number, pw: number, ph: number):
    x = w
  action released(dx: number, dy: number, scale: number, vx: number, vy: number, vs: number):
    x = dx
  view:
    main keyboardgeometrychange=settled:
      list height=120 scrollend=settled:
        text receipt
      link href="/detail" draggable=true dragstart=settled dragend=settled dataTransfer=DataTransfer(text=label, type="x-exact/thread", data=label):
        text label
      row dropAccept="x-exact/thread" dragenter=settled dragover=settled dragleave=settled drop=settled:
        text "Move here"
      column overflow="hidden":
        column id="photo" width="100%" height="100%" box-sizing="border-box":
          column transformDragFor="photo" transformgeometry=measured transformrelease=released
"#,
    )
    .unwrap();
    let transfer = Plan::decode(&transfer.encode()).unwrap();
    let transfer = DYNAMIC.admit(&transfer).unwrap();
    assert!(transfer.missing.is_empty(), "{:?}", transfer.missing);
    for key in [
        "resources.context",
        "stdlib.escapeHtml",
        "handlers.event.scrollend",
        "handlers.event.keyboardgeometrychange",
        "handlers.event.transformgeometry",
        "handlers.event.dragstart",
        "handlers.event.dragend",
        "handlers.event.dragenter",
        "handlers.event.dragover",
        "handlers.event.dragleave",
        "handlers.event.drop",
    ] {
        assert_eq!(transfer.used.get(key), Some(&1), "{key}");
        keys.insert(key.into());
    }
    // Exercise declarative typed routing metadata rows and commands (`LLP 1212`, `LLP 1212.000`).
    let route_src = r#"
enum Sort = Top
routes nav:
  home "/" split Home width=300 minWidth=600
    sheet "/s" modal Sheet detents="medium"
    full "/f" fullscreen Full
    compact "/c" modal-on-compact Compact
    item "/i/:id: uint" ?flag: bool = false & offset: int = 0 & sort: Sort = Top & q: string = "" Item window=reuse
      when ok else redirect home
    page "/p/:slug" render=build pages=["intro"] Page
  redirect "/old/:id: uint" -> item status=301
component App
  state ok = true
  action goOut(id: number)
    openWindow(path("item", id))
  action quit
    close()
  view
    main navigationKey=`${top(nav).id}`
      button press=quit
        text "Close"
      outlet
component Home
  view
    text "Home"
component Sheet
  view
    text "Sheet"
component Full
  view
    text "Full"
component Compact
  view
    text "Compact"
component Item
  props
    id: number
  view
    text `${id}`
component Page
  props
    slug: string
  view
    text slug
"#;
    let route_plan = Plan::decode(&contract::compile(route_src).unwrap().encode()).unwrap();
    let route_adm = DYNAMIC.admit(&route_plan).unwrap();
    assert!(route_adm.missing.is_empty(), "{:?}", route_adm.missing);
    keys.extend(
        route_adm
            .used
            .keys()
            .filter(|k| support::keys().any(|name| name == k.as_str()))
            .cloned(),
    );
    let poll_src = r#"
type Reading = {
  timestamp: number,
}
component App:
  state count = 0
  resource reading = readClock() with count as shape Reading else empty()
  action tick:
    count = count + 1
  task changed key=1:
    change(tick)
  task frameBeat mount:
    every(frame, tick)
  task retry key=count:
    after(count + 1, tick)
  view:
    column contextmenu=tick:
      text `${count}/${reading.timestamp}`
"#;
    let mut poll_plan = contract::compile(poll_src).unwrap();
    poll_plan.slots[0].persist = true;
    let source_index = poll_plan
        .sources
        .iter()
        .position(|row| poll_plan.str(row.name) == "readClock")
        .unwrap();
    let mut poll_builder = exact_plan::builder::PlanBuilder::from_plan(poll_plan);
    let reading = exact_plan::generated::ResourcesId(0);
    poll_builder.set_resource_initial(reading, &Value::record(vec![Value::Number(0.0)]));
    poll_builder.set_resource_initial_args(reading, &[Value::Number(0.0)]);
    poll_builder.module(
        exact_plan::generated::SourcesId(source_index as u32),
        ("fixture", "@fixture/meters"),
        "readClock",
        false,
        true,
        "always",
        "",
        r#"{"takes":[],"default":{"timestamp":0},"poll":{"option":"period","default":5},"samples":{"rate":1000}}"#,
    );
    poll_builder.set_resource_reader(reading, true);
    let poll_plan = Plan::decode(&poll_builder.finish().unwrap().encode()).unwrap();
    let clock = &poll_plan.resources[0];
    assert_eq!((clock.args.len, clock.context), (1, 1));
    let literals = Links {
        decoder: Decoder::new(TIMERS, false),
        ..DYNAMIC
    };
    assert_eq!(
        literals.admitted_tables_mask() & exact_plan::table_id::TIMER_MASK,
        0
    );
    assert!(literals.admit(&poll_plan).is_err());
    let poll_adm = DYNAMIC.admit(&poll_plan).unwrap();
    assert_eq!(poll_adm.used.get("table.timer_delays"), Some(&1));
    assert_eq!(poll_adm.used.get("resources.context"), Some(&1));
    assert!(poll_adm.missing.is_empty(), "{:?}", poll_adm.missing);
    keys.extend(
        poll_adm
            .used
            .keys()
            .filter(|k| support::keys().any(|name| name == k.as_str()))
            .cloned(),
    );
    let refresh_src = r#"
component App:
  state busy = false
  action reload:
    busy = true
  view:
    scroll refresh=reload refreshing=busy height=200:
      text "Feed"
"#;
    let refresh_plan = Plan::decode(&contract::compile(refresh_src).unwrap().encode()).unwrap();
    let refresh_adm = DYNAMIC.admit(&refresh_plan).unwrap();
    assert!(refresh_adm.missing.is_empty(), "{:?}", refresh_adm.missing);
    keys.extend(
        refresh_adm
            .used
            .keys()
            .filter(|k| support::keys().any(|name| name == k.as_str()))
            .cloned(),
    );
    let popover = contract::compile(
        r#"component App:
  state count = 0
  action show:
    showPopover("options", source="anchor")
  action hide:
    hidePopover("options")
  action changed:
    count = count + 1
  action measure(w: number, h: number):
    count = w + h
  action observe(e: IntersectionObserverEntry):
    count = e.intersectionRatio
  view:
    column resize=measure intersect=observe:
      button id="anchor" press=show:
        text "Open"
      column id="options" popover="auto" toggle=changed:
        button press=hide:
          text "Close"
"#,
    )
    .unwrap();
    let popover = DYNAMIC
        .admit_on(AdmissionHost::AppKit, &popover, |_, _| {})
        .unwrap();
    assert!(popover.missing.is_empty(), "{:?}", popover.missing);
    let appkit_keys = [
        "command.showPopover",
        "command.hidePopover",
        "handlers.event.toggle",
        "handlers.event.resize",
        "handlers.event.intersect",
    ];
    for key in appkit_keys {
        assert_eq!(popover.used.get(key), Some(&1), "{key}");
        keys.insert(key.into());
    }
    let mut positive = BTreeSet::new();
    let stale: Vec<_> = support::keys().filter(|key| !keys.contains(*key)).collect();
    assert!(stale.is_empty(), "stale support declarations {stale:?}");
    for key in support::keys() {
        assert!(
            positive.insert(key.to_owned()),
            "duplicate support declaration {key}"
        );
    }
    positive.extend(
        Opcode::ALL
            .into_iter()
            .filter(|op| exact_core_eval::handler(*op).is_some())
            .map(|op| format!("opcode.{op:?}")),
    );
    positive.insert("opcode.Call".into());
    positive.insert("table.mutation_failures".into());
    positive.extend(
        Stdlib::ALL
            .into_iter()
            .filter(|f| exact_core_eval::calls::handler(*f).is_some())
            .map(|f| format!("stdlib.{}", f.name())),
    );
    let pan = ["handlers.event.pan", "handlers.event.pancancel"];
    keys.extend(pan.map(String::from));
    keys.extend(APPKIT_WHEEL_KEYS.split_whitespace().map(String::from));
    for host in [
        AdmissionHost::AppKit,
        AdmissionHost::UIKit,
        AdmissionHost::Gtk,
        AdmissionHost::AndroidCanvas,
        AdmissionHost::Portable,
    ] {
        let lookup = DYNAMIC.target_lookup::<UNREAD_ROWS>(host);
        let mut classified = Admission::default();
        for k in &keys {
            let supported = match k.strip_prefix("opcode.") {
                Some(name) => (DYNAMIC.opcodes)(name),
                None => lookup(k).is_some(),
            };
            classified.count(k.clone(), 1, supported);
        }
        for key in ["style.r", "style.stroke_width", "style.stroke_opacity"] {
            if cfg!(any(not(exact_core_product), exact_vectors)) {
                assert!(matches!(lookup(key), Some(Lower::Paint(_))), "{key}");
            } else {
                assert!(lookup(key).is_none(), "{key}");
            }
        }
        let mut expected = positive.clone();
        let apple = matches!(host, AdmissionHost::UIKit | AdmissionHost::AppKit);
        if host == AdmissionHost::AndroidCanvas && cfg!(any(not(exact_core_product), exact_vectors))
        {
            assert!(matches!(lookup("style.transform"), Some(Lower::Metadata)));
        } else {
            expected.remove("style.transform");
            assert!(lookup("style.transform").is_none());
        }
        if !apple {
            assert!(matches!(lookup("style.transition"), Some(Lower::Metadata)));
        } else {
            expected.extend(pan.map(String::from));
            assert!(matches!(lookup("style.transition"), Some(Lower::Paint(_))));
        }
        if matches!(host, AdmissionHost::Portable | AdmissionHost::Gtk) {
            for key in [
                "style.background_image",
                "style.field_sizing",
                "style.layout_transition",
                "style.rotate",
                "style.rotate_axis",
            ] {
                assert!(expected.remove(key), "{key}");
                assert!(lookup(key).is_none(), "{key}");
            }
        } else {
            assert!(matches!(
                lookup("style.field_sizing"),
                Some(Lower::Style(StylePropId::FIELD_SIZING))
            ));
            for key in [
                "style.background_image",
                "style.layout_transition",
                "style.rotate",
            ] {
                assert!(matches!(lookup(key), Some(Lower::Paint(_))), "{key}");
            }
            assert!(matches!(lookup("style.rotate_axis"), Some(Lower::Metadata)));
        }
        assert!(matches!(
            lookup("style.control_size"),
            Some(Lower::Style(StylePropId::CONTROL_SIZE))
        ));
        if host != AdmissionHost::UIKit {
            assert!(matches!(
                lookup("style.press_haptic"),
                Some(Lower::Metadata)
            ));
            for key in ["style.filter", "style.scroll_snap_stop"] {
                assert!(expected.remove(key), "{key}");
                assert!(lookup(key).is_none(), "{key}");
            }
        } else {
            assert!(matches!(
                lookup("style.scroll_snap_stop"),
                Some(Lower::Style(StylePropId::SCROLL_SNAP_STOP))
            ));
        }
        if !matches!(host, AdmissionHost::AppKit | AdmissionHost::Gtk) {
            assert!(expected.remove("style.caret_color"));
        }
        if host != AdmissionHost::AppKit {
            assert!(expected.remove("stdlib.rangeFrame"));
            assert!(lookup("stdlib.rangeFrame").is_none());
            // UIKit also presents commanded popovers; the toggle event stays AppKit's.
            let uikit = host == AdmissionHost::UIKit;
            for key in appkit_keys
                .into_iter()
                .filter(|k| !uikit || !k.starts_with("command."))
            {
                assert!(expected.remove(key), "{key}");
                assert!(lookup(key).is_none(), "{key}");
            }
            assert!(expected.remove("style.resize"));
            assert!(lookup("style.resize").is_none());
        } else {
            if cfg!(any(not(exact_core_product), exact_native)) {
                expected.extend(APPKIT_WHEEL_KEYS.split_whitespace().map(String::from));
            }
            assert!(matches!(lookup("style.resize"), Some(Lower::Metadata)));
        }
        if host == AdmissionHost::Portable {
            for edge in ["top", "right", "bottom", "left"] {
                assert!(expected.remove(&format!("style.scroll_margin_{edge}")));
                assert!(expected.remove(&format!("style.scroll_padding_{edge}")));
            }
        }
        assert_eq!(classified.used.len(), keys.len());
        assert_eq!(
            classified.missing.keys().cloned().collect::<BTreeSet<_>>(),
            keys.difference(&expected).cloned().collect(),
            "appkit={}, uikit={}, gtk={}",
            host == AdmissionHost::AppKit,
            host == AdmissionHost::UIKit,
            host == AdmissionHost::Gtk
        );
    }
}

#[test]
fn image_errors_require_a_provider_and_an_image_target() {
    let source = r#"component App:
  state result = ""
  action failed(message: string):
    result = message
  view:
    column:
      image "https://example.com/photo.png" error=failed
      text result
"#;
    let image = contract::compile(source).unwrap();
    let mut images = DYNAMIC;
    images.property_mask |= IMAGES;
    let mut driver = images;
    driver.property_mask |= IMAGE_ERRORS;
    let iframe = contract::compile(&source.replace("image \"", "iframe src=\"")).unwrap();
    for (host, links) in [
        (AdmissionHost::UIKit, DYNAMIC),
        (AdmissionHost::AppKit, DYNAMIC),
        (AdmissionHost::Gtk, DYNAMIC),
        (AdmissionHost::Portable, driver),
        (AdmissionHost::AndroidCanvas, images),
        (AdmissionHost::AndroidCanvas, driver),
    ] {
        let inspect = |plan: &Plan| links.admit_on(host, plan, |_, _| {}).unwrap();
        let accepted = inspect(&image);
        assert_eq!(accepted.used.get("handlers.event.error"), Some(&1));
        assert!(!accepted.missing.contains_key("handlers.event.error"));
        assert!(!accepted.missing.contains_key("handlers.error-target"));
        assert_eq!(
            inspect(&iframe).missing.get("handlers.error-target"),
            Some(&1)
        );
    }
    for (host, links) in [
        (AdmissionHost::Portable, DYNAMIC),
        (AdmissionHost::Portable, images),
    ] {
        let refused = links.admit_on(host, &image, |_, _| {}).unwrap();
        assert_eq!(refused.missing.get("handlers.event.error"), Some(&1));
    }
    let android = DYNAMIC
        .admit_on(AdmissionHost::AndroidCanvas, &image, |_, _| {})
        .unwrap();
    assert_eq!(
        android.missing.contains_key("handlers.event.error"),
        !IMAGE_NODES
    );
}

#[test]
fn census_and_lowering_counts_charge_each_reference_to_a_shared_body() {
    let mut p = hello();
    let one = p.bindings.get(0).unwrap();
    for n in [8, 64] {
        p.bindings.to_mut().resize(n, one);
        p.nodes.to_mut()[0].bindings.len = n as u32;
        // The census recognizes a scalar directly. Only the literal check walks
        // its two instructions per binding. Translation walks them once more.
        let mut scan = code::Scan::default();
        let probes = std::cell::Cell::new(0);
        let lookup = |key: &str| {
            if key == "prop.text" {
                probes.set(probes.get() + 1);
            }
            support::lookup(key)
        };
        let usage = inspect(&p, lookup, &mut scan, DYNAMIC).unwrap().used;
        assert_eq!(usage["opcode.Str"], n);
        assert_eq!(usage["opcode.Return"], n);
        assert_eq!(usage["prop.text"], n);
        // One support check and one lowering lookup for the shared property.
        assert!(
            probes.get() <= 2,
            "{} probes for {n} bindings",
            probes.get()
        );
        let within_admission = |scan: &code::Scan| scan.instructions <= 2 * n;
        assert!(within_admission(&scan));
        assert_eq!(scan.instructions, 2 * n);
        p.each_code(&mut |c| scan.walk(p.code(c), |_| {}));
        assert!(
            !within_admission(&scan),
            "walking every scalar again exceeds the binding budget"
        );
        let mut scan = code::Scan::default();
        translate::with_support(
            &p,
            Constraints::new(640, 640),
            support::lookup,
            &mut scan,
            DYNAMIC,
        )
        .unwrap();
        assert_eq!(scan.instructions, 4 * n);
    }
}

#[test]
fn schema_mismatch_and_out_of_catalog_ordinals_are_named() {
    let mut p = hello();
    p.nodes.to_mut()[0].node_type = 255;
    p.bindings.to_mut()[0].id = u16::MAX;
    let gaps = admit(&p).unwrap().missing;
    assert_eq!(gaps.get("node.unknown-255"), Some(&1));
    assert_eq!(gaps.get("prop.unknown-65535"), Some(&1));
    p.kernel_schema_digest ^= 1;
    assert!(admit(&p).unwrap_err().contains("kernel schema digest"));
}

#[test]
fn shared_text_uses_one_wire_constant() {
    let mut plan = hello();
    let text = "a".repeat(32 * 1024);
    let binding = plan.bindings.get(0).unwrap();
    let code = plan.code(binding.expr);
    let string = u32::from_le_bytes(code[1..5].try_into().unwrap()) as usize;
    plan.strings.set(string, text.clone());
    let node = plan.nodes.get(0).unwrap();
    for n in [8, 128] {
        let mut candidate = plan.clone();
        let nodes = candidate.nodes.to_mut();
        nodes.resize(n, node);
        for (order, node) in nodes.iter_mut().enumerate() {
            node.order = order as u32;
        }
        let candidate = Plan::decode(&candidate.encode()).unwrap();
        let start = std::time::Instant::now();
        let bytes = translate(&candidate, Constraints::new(640, 640), DYNAMIC).unwrap();
        let pool = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert_eq!(pool, text.len() + 5, "one constant for {n} references");
        assert_eq!(
            u32::from_le_bytes(bytes[16..20].try_into().unwrap()),
            10 * n as u32
        );
        println!(
            "{n} text references, {pool} pool bytes, {n} constant loads, {:?}",
            start.elapsed()
        );
    }
}

#[test]
fn request_and_timer_features_follow_active_plan_fields() {
    let source = r#"type Result = {
  value: string,
}

source get() -> Result:
  url "https://requests.example/read"

component App:
  state tick = 0
  resource result = get() as shape Result
  action advance:
    tick = tick + 1
  task beat mount:
    every(1000, advance)
  view:
    text result.value
"#;
    let inspect = |source: &str| {
        let plan = contract::compile(source).unwrap();
        admit(&Plan::decode(&plan.encode()).unwrap()).unwrap().used
    };
    let plain = inspect(source);
    let request = source.replace(
        "read\"\n",
        "read\"\n  method \"POST\"\n  header \"X-Client\" \"page\"\n  body json\n  pointer \"/value\"\n",
    );
    let active =
        inspect(&request.replace("task beat mount:\n", "task beat when tick < 2 key=tick:\n"));
    for feature in [
        "fetches.method",
        "fetches.headers",
        "fetches.body",
        "fetches.pointer",
        "timers.gate",
        "timers.key",
    ] {
        assert_eq!(plain.get(feature), None, "plain {feature}");
        assert_eq!(active.get(feature), Some(&1), "active {feature}");
    }
}

#[test]
fn decimal_percent_parses_exact_basis_points_and_admits() {
    let source = "component App\n  view\n    view width=\"0.29%\"\n";
    let inspect = |source: &str| {
        let plan = contract::compile(source).unwrap();
        admit(&Plan::decode(&plan.encode()).unwrap())
            .unwrap()
            .missing
    };
    for value in ["0.29%", ".2900%", "29e-2%", "21474836.47%"] {
        let missing = inspect(&source.replace("0.29%", value));
        assert!(missing.is_empty(), "{value}: {missing:?}");
    }
    for value in ["0.291%", "21474836.48%"] {
        assert!(
            inspect(&source.replace("0.29%", value)).contains_key("value.style.width"),
            "{value}"
        );
    }
}

#[test]
fn each_schema_property_reaches_its_wire_disposition() {
    use exact_core::scene_delta::columns::Kind;
    let mut plain = hello();
    // Native admission checks both the command word and its target.
    let mut command =
        contract::compile("component App:\n  view:\n    text \"close\" id=\"close\"").unwrap();
    let check = |plan: &Plan, id, name: &str, lookup: fn(&str) -> Option<Lower>| {
        let key = format!("prop.{name}");
        let report = inspect(plan, lookup, &mut code::Scan::default(), DYNAMIC).unwrap();
        assert_eq!(plan.bindings.get(0).unwrap().id, id);
        report.used.get(&key) == Some(&1)
            && report.missing.contains_key(&key)
                == (matches!(name, "navigationDetent" | "navigationGrabber")
                    || support::lookup(&key).is_none() && support::carried(id).is_none())
    };
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../kernel/tables/schema.json")).unwrap();
    let (mut carried, mut refused) = (0, vec![]);
    let props = schema["props"].as_array().unwrap();
    for row in props {
        let id = u16::try_from(row["id"].as_u64().unwrap()).unwrap();
        let name = row["name"].as_str().unwrap();
        let p = match name {
            "command" | "commandfor" => &mut command,
            _ => &mut plain,
        };
        p.bindings.to_mut()[0].id = id;
        let wire = Plan::decode(&p.encode()).unwrap();
        assert!(check(&wire, id, name, support::lookup), "{name}");
        // A carried property is a column of its own ordinal and of the schema's kind.
        match crate::rule_of(&wire.bindings.get(0).unwrap(), Some(&crate::COLUMNS)) {
            Some(Lower::Column(column, kind)) => {
                let named = match kind {
                    Kind::Str => "str",
                    Kind::Bool => "bool",
                    Kind::Int => "int",
                    Kind::Float => "float",
                };
                let expected = (id, row["kind"].as_str().unwrap());
                assert_eq!((column, named), expected, "{name}");
                assert_eq!(crate::carried_kind(id), Some(kind), "{name}");
                carried += 1;
            }
            Some(_) => assert_eq!(crate::carried_kind(id), None, "{name}"),
            None => refused.push(name),
        }
        if name == "accessibilityRole" {
            let omit_role =
                |key: &str| support::lookup(key).filter(|_| key != "prop.accessibilityRole");
            assert!(!check(&wire, id, name, omit_role));
        }
    }
    // Every refused property is named with its reason in the awaited record, by its own
    // row or in a row for its group; a property that joins the schema is carried unless a
    // row of the admission table refuses it.
    let awaited = include_str!("../tests/awaited.tsv");
    for name in &refused {
        let (key, word) = (format!("prop.{name}\t"), format!("`{name}`"));
        let stated = (awaited.lines().filter(|l| l.starts_with("prop.")))
            .any(|l| l.starts_with(&key) || l.contains(&word));
        assert!(stated, "{name} is refused for no stated reason");
    }
    assert_eq!(
        carried + refused.len() + 16,
        props.len() - usize::from(catalog::IMAGE_NODES)
    );
}

/// Boot takes admission only from the plan it admitted: counts are held with the plan and
/// links that made them, so a plan whose kernel schema digest differs is refused at
/// admission as at a direct boot, and the admitted plan is the one that boots.
#[test]
fn boot_takes_admission_only_from_the_plan_it_admitted() {
    let p = crate::PlanRef::new(hello());
    let admitted = Admitted::<true, { u32::MAX }>::new(&p, DYNAMIC).unwrap();
    let mut other = Plan::clone(&p);
    other.kernel_schema_digest ^= 1;
    let space = Constraints::new(640, 640);
    let refused = boot_linked::<true, { u32::MAX }>(&other, 1, space, "/", 0., DYNAMIC);
    let why = refused.err().expect("the changed digest is refused");
    assert!(why.contains("schema digest"), "{why}");
    let refused = Admitted::<true, { u32::MAX }>::new(&other, DYNAMIC);
    assert_eq!(refused.err().as_deref(), Some(why.as_str()));
    assert!(std::ptr::eq(admitted.plan(), &*p));
    admitted.boot(1, space, "/", 0.).unwrap();
}

#[test]
fn chained_and_resource_guarded_computed_styles_admit_and_refuse_open_arms() {
    let source = r##"type Status = {
  ready: bool,
}

source status() -> Status:
  url "https://status.example/read"

component App:
  state stage = 0
  derive active = stage != 0
  resource state_res = status() as shape Status
  view:
    view background-color=(stage == 0 ? "#111111" : stage < 2 ? "#222222" : "#333333"):
      text "ok" color=(active ? "#444444" : "#555555")
      text "res" color=(pending(state_res) ? "#666666" : failed(state_res) ? "#777777" : "#888888")
"##;
    let plan = Plan::decode(&contract::compile(source).unwrap().encode()).unwrap();
    let report = Links {
        fetches: Some(exact_core_fetch::FETCHES),
        ..DYNAMIC
    }
    .admit(&plan)
    .unwrap();
    assert!(report.missing.is_empty(), "{:?}", report.missing);

    // An open computed paint expression is now admitted dynamically, while an open
    // unsupported style (such as overflow-x) is still refused as style-binding.computed.
    let open = r##"component App
  state stage = 0
  state custom = "#999999"
  view
    view background-color=(stage == 0 ? "#111111" : custom)
"##;
    let open_plan = Plan::decode(&contract::compile(open).unwrap().encode()).unwrap();
    let open_report = admit(&open_plan).unwrap();
    assert!(open_report.missing.is_empty(), "{:?}", open_report.missing);

    let refused_open = r##"component App
  state stage = 0
  state custom = "visible"
  view
    view overflow-x=(stage == 0 ? "hidden" : custom)
"##;
    let refused_plan = Plan::decode(&contract::compile(refused_open).unwrap().encode()).unwrap();
    let refused_report = admit(&refused_plan).unwrap();
    assert_eq!(
        refused_report.missing.get("style-binding.computed"),
        Some(&1),
        "{:?}",
        refused_report.missing
    );

    // web-fixture/viewport-pointer is now admitted whole and boots cleanly.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/web-fixture/viewport-pointer/app.contract");
    let vp = Plan::decode(&contract::compile_path(&path).unwrap().encode()).unwrap();
    let vp_report = admit(&vp).unwrap();
    assert!(vp_report.missing.is_empty(), "{:?}", vp_report.missing);
    let space = Constraints::new(640, 640);
    boot_linked::<true, { u32::MAX }>(&vp, 1, space, "/", 0., DYNAMIC).unwrap();
}

#[test]
fn catalog_roles_match_scene_role_ordinals() {
    let mut covered = std::collections::BTreeSet::new();
    for &(token, ordinal) in catalog::ROLES {
        let scene_role = exact_scene::Role::of(ordinal).unwrap_or_else(|| {
            panic!("core-plan role {token:?} ordinal {ordinal} missing in exact_scene::Role")
        });
        let expected = exact_scene::Role::named(token)
            .or_else(|| {
                exact_scene::ROLE_ALIASES
                    .iter()
                    .find(|(alias, _)| alias.eq_ignore_ascii_case(token))
                    .map(|(_, role)| *role)
            })
            .unwrap_or_else(|| panic!("core-plan role {token:?} is unknown to exact_scene::Role"));
        assert_eq!(
            scene_role, expected,
            "role {token:?}: core-plan ordinal {ordinal} decoded as {scene_role:?}, expected {expected:?} ({})",
            expected as u32
        );
        covered.insert(ordinal);
    }
    let mut expected_count = 0u32;
    while let Some(role) = exact_scene::Role::of(expected_count) {
        assert!(
            covered.contains(&expected_count),
            "exact_scene::Role::{role:?} (ordinal {expected_count}) missing from core-plan ROLES"
        );
        expected_count += 1;
    }
    assert_eq!(
        catalog::ROLES
            .iter()
            .find(|(n, _)| *n == "table")
            .map(|(_, i)| *i),
        Some(exact_scene::Role::Table as u32)
    );
    assert_eq!(
        catalog::ROLES
            .iter()
            .find(|(n, _)| *n == "tablist")
            .map(|(_, i)| *i),
        Some(exact_scene::Role::Tablist as u32)
    );
    assert_eq!(
        catalog::ROLES
            .iter()
            .find(|(n, _)| *n == "tabpanel")
            .map(|(_, i)| *i),
        Some(exact_scene::Role::Tabpanel as u32)
    );
    for token in ["image", "img"] {
        assert!(catalog::ROLES.contains(&(token, exact_scene::Role::Image as u32)));
    }
}

#[test]
fn shape_metrics_follow_the_vector_catalogue_in_app_products() {
    let enabled = cfg!(any(not(exact_core_product), exact_vectors));
    for name in ["r", "stroke_width", "stroke_opacity"] {
        assert!(crate::paint_field::field::<false>(name).is_none(), "{name}");
        assert_eq!(paint::field(name).is_some(), enabled, "{name}");
        assert_eq!(support::lookup(&format!("style.{name}")).is_some(), enabled);
    }
}

#[test]
fn spellcheck_selects_the_native_field_reader() {
    let readers = |attr| {
        let plan = contract::compile(&format!(
            "component App:\n  state draft = \"\"\n  view:\n    input bind=draft aria-label=\"Draft\" {attr}\n"
        ))
        .unwrap();
        native_tables::selection_for_native(&plan, false)
    };
    let default = readers("");
    let field = readers(r#"autocorrect="off""#);
    assert_ne!(default, field);
    assert_eq!(readers("spellcheck=false"), field);
    assert_eq!(readers(r#"spellcheck="true""#), field);
}

/// LLP 1172.008.001, Delivery 1: `wakelock` is admitted only where a consumer of the wake
/// result is linked and the target delivers it.
#[test]
fn wakelock_is_admitted_only_beside_a_linked_consumer() {
    let plan = contract::compile(
        "component App\n  state on = true\n  view\n    column wakelock=(on ? \"screen\" : \"none\")\n      text \"a\"\n",
    )
    .unwrap();
    assert!(wakelock_required(&plan));
    for (name, host) in SCREEN_HOSTS {
        for linked in [false, true] {
            let links = DYNAMIC.with_wakelock(linked);
            let missing = links
                .admit_on(host, &plan, |_, _| {})
                .unwrap()
                .missing
                .contains_key("prop.wakelock");
            let admitted = linked && support::WAKE_ROWS && host != AdmissionHost::Gtk;
            assert_eq!(missing, !admitted, "{name} linked={linked}");
        }
    }
    check_screen_column(crate::vocab::PropId::Wakelock, support::WAKE_ROWS);
}

const SCREEN_HOSTS: [(&str, AdmissionHost); 5] = [
    ("UIKit", AdmissionHost::UIKit),
    ("hostless", AdmissionHost::Portable),
    ("AppKit", AdmissionHost::AppKit),
    ("Android", AdmissionHost::AndroidCanvas),
    ("GTK", AdmissionHost::Gtk),
];

fn check_screen_column(prop: crate::vocab::PropId, available: bool) {
    let column = prop as u16;
    assert!(support::carried(column).is_none());
    assert_eq!(
        support::held_kind(column),
        available.then_some(exact_core::scene_delta::columns::Kind::Str)
    );
}

#[cfg(any(not(exact_core_product), exact_vectors))]
#[test]
fn android_bakes_only_literal_transforms_inside_an_svg() {
    let plan = contract::compile(
        r#"component App:
  state matrix = "scale(2)"
  view:
    svg width=24 height=24 transform="scale(2)":
      g transform="scale(2)":
        path transform="skewX(20)" d="M0 0L4 4"
        rect width=2 height=2 transform=matrix
"#,
    )
    .unwrap();
    for controls in [0, CONTROLS] {
        let mut sites = Vec::new();
        let mut links = DYNAMIC;
        links.property_mask |= controls;
        let report = links
            .admit_on(AdmissionHost::AndroidCanvas, &plan, |site, key| {
                if let (AdmissionSite::NodeBinding(node, _), "value.style.transform") = (site, key)
                {
                    sites.push(node.0);
                }
            })
            .unwrap();
        assert_eq!(report.used["style.transform"], 4);
        assert!(!report.missing.contains_key("style.transform"));
        assert_eq!(report.missing["value.style.transform"], 2);
        assert_eq!(sites, [0, 3]);
    }
}

#[test]
fn clip_rule_needs_a_literal_on_a_vector_node() {
    let inspect = |body: &str| {
        let plan = contract::compile(&format!(
            "component App:\n  state rule = \"evenodd\"\n  view:\n    {body}\n"
        ))
        .unwrap();
        DYNAMIC
            .admit_on(AdmissionHost::AppKit, &plan, |_, _| {})
            .unwrap()
            .missing
    };
    let svg = |rule| {
        format!(
            r#"svg width=24 height=24 viewBox="0 0 24 24" clip-rule="nonzero":
      path d="M0 0H1V1Z" clip-rule={rule}"#
        )
    };
    let accepted = inspect(&svg(r#""evenodd""#));
    assert!(accepted.is_empty(), "{accepted:?}");
    for body in [svg("rule"), r#"view clip-rule="nonzero""#.into()] {
        let missing = inspect(&body);
        assert_eq!(
            missing.get("value.style.clip_rule"),
            Some(&1),
            "{missing:?}"
        );
    }
}

#[test]
fn bundled_actions_borrow_the_validated_pool_through_dispatch() {
    use exact_plan::{ActionsId, SlotsId};
    const TABLES: u128 = DYNAMIC.inspection_tables::<{ u32::MAX }>();
    let mut plan = contract::compile(
        r#"component App
  state n = 0
  action add
    n = n + 1
  action reset
    n = 0
  view
    text "Ready"
"#,
    )
    .unwrap();
    plan.data.to_mut().extend(Value::Number(7.).to_bytes());
    let bytes: &'static [u8] = plan.encode().leak();
    let input = PlanInput::decode_mapped::<TABLES>(bytes).unwrap();
    let admitted = Admitted::<true, { u32::MAX }>::new(input, DYNAMIC).unwrap();
    let decoded = admitted.plan();
    assert!(bytes.as_ptr_range().contains(&decoded.code.as_ptr()));
    assert!(bytes.as_ptr_range().contains(&decoded.data.as_ptr()));
    assert!(decoded.strings.is_lent());
    assert!(decoded
        .strings
        .iter()
        .all(|s| bytes.as_ptr_range().contains(&s.as_ptr())));
    assert!(decoded.nodes.is_lent() && !decoded.bindings.is_lent());
    assert_eq!(decoded.encode(), bytes);
    plan.each_code(&mut |range| {
        assert_eq!(decoded.code(range), plan.code(range));
    });
    let mut session = admitted
        .boot(1, Constraints::new(20480, 40960), "/", 0.)
        .unwrap();
    drop(admitted);
    for (id, expected) in [(0, 1.), (0, 2.), (1, 0.), (0, 1.)] {
        session.action(ActionsId(id), &[]).unwrap();
        assert_eq!(session.slot(SlotsId(0)), Some(&Value::Number(expected)));
    }

    let pc = plan.actions[1].body.offset as usize;
    plan.code.to_mut()[pc] = u8::MAX;
    for offset in [pc as u32, plan.code.len() as u32, u32::MAX] {
        plan.actions[1].body.offset = offset;
        let bad: &'static [u8] = plan.encode().leak();
        let expected = PlanInput::decode::<TABLES>(bad).err().unwrap();
        assert_eq!(
            PlanInput::decode_mapped::<TABLES>(bad).err(),
            Some(expected)
        );
    }
}

#[test]
fn decoded_input_rechecks_the_selected_mask_and_any_detached_plan() {
    use exact_plan::table_id::ALL_MASK;
    type Product = Admitted<true, { u32::MAX }>;
    const TABLES: u128 = DYNAMIC.inspection_tables::<{ u32::MAX }>();
    let bytes = hello().encode();
    let input = PlanInput::decode::<TABLES>(&bytes).unwrap();
    let mut copy = input.plan().clone();
    PlanRef::make_mut(&mut copy).bindings.to_mut()[0].expr.len = u32::MAX;
    let refused = Product::new(copy, DYNAMIC).err().unwrap();
    assert!(refused.contains("invalid format-7 plan"), "{refused}");
    let admitted = Product::new(input, DYNAMIC).unwrap();
    assert_eq!(admitted.used(), &DYNAMIC.admit(&hello()).unwrap().used);
    let mut extracted = PlanInput::decode::<TABLES>(&bytes).unwrap().into_plan();
    PlanRef::make_mut(&mut extracted).nodes.to_mut()[0].parent =
        Some(exact_plan::NodesId(u32::MAX));
    assert!(Product::new(extracted, DYNAMIC).is_err());

    let mut bad = hello();
    bad.kernel_schema_digest ^= 1;
    let wrong_schema = PlanInput::decode::<TABLES>(&bad.encode()).unwrap();
    assert!(Product::new(wrong_schema, DYNAMIC)
        .err()
        .unwrap()
        .contains("schema digest"));
    let pc = bad.binding(exact_plan::BindingsId(0)).expr.offset as usize;
    bad.code.to_mut()[pc] = u8::MAX;
    assert!(matches!(
        PlanInput::decode::<TABLES>(&bad.encode()),
        Err(exact_plan::PlanError::BadCode { .. })
    ));

    let pages = contract::compile(
        r#"type Page = { token: string? }
source feed(c: string?) -> Page:
  url "https://requests.example/feed"
component App:
  resource rows = feed(c) pages c: string next p => p.token limit 2
  view:
    text "Feed"
"#,
    )
    .unwrap()
    .encode();
    assert!(PlanInput::decode::<TABLES>(&pages).is_err());
    let wide = PlanInput::decode::<ALL_MASK>(&pages).unwrap();
    let expected = DYNAMIC.admit(wide.plan()).err().unwrap();
    assert!(expected.contains("resource_pages"), "{expected}");
    assert_eq!(Product::new(wide, DYNAMIC).err(), Some(expected));
}

fn framed_calls() -> Plan {
    let source = include_str!("../tests/fixtures/display-length-fill.contract");
    let p = contract::compile_at_tier(source, contract::ComponentTier::Frames).unwrap();
    Plan::decode(&p.encode()).unwrap()
}

#[test]
fn component_indexes_keep_fill_regions_and_first_definition_and_call_order() {
    let mut p = framed_calls();
    let def = p.component_defs[0].clone();
    let root = p
        .nodes
        .iter()
        .find(|n| n.arm == Some(def.arm) && n.parent.is_none())
        .unwrap();
    let expected = p
        .region(p.arm(p.component_uses[0].arm.unwrap()).region)
        .parent;
    assert!(expected.is_some());
    p.component_uses[1].arm = None;
    p.component_uses[1].parent = None;
    p.validate().unwrap();
    assert_eq!(p.layout_parents()(&root), expected);
    let check = |p: &Plan| {
        let marks = p.component_regions();
        assert!(marks.iter().filter(|&&x| x).count() >= 3);
        for (i, &mark) in marks.iter().enumerate() {
            assert_eq!(mark, p.is_component_region(exact_plan::RegionsId(i as u32)));
        }
        let parent = p.layout_parents();
        for node in p.nodes.iter() {
            assert_eq!(
                parent(&node),
                exact_core_regions::template::layout_parent(p, &node)
            );
        }
    };
    check(&p);
    p.component_defs.push(def);
    for site in &mut p.component_uses {
        site.def = exact_plan::ComponentDefsId(1);
    }
    p.validate().unwrap();
    assert_eq!(p.layout_parents()(&root), None);
    check(&p);
}

#[test]
fn display_sources_follow_a_single_fill_but_refuse_ambiguous_callers() {
    let mut p = framed_calls();
    let fill = p.component_use_frames[0].slot_arm;
    let arm = p.component_uses[0].arm.unwrap();
    let source =
        |p: &Plan, arm| display_scope::guard_source::<true>(p, arm, 0, Opcode::LoadItem).cloned();
    let expected = Some(p.region(p.arm(arm).region).clone());
    assert_eq!(source(&p, Some(arm)), expected);
    assert_eq!(source(&p, fill), expected);
    assert!(display_scope::guard_source::<true>(&p, fill, 1, Opcode::LoadItem).is_none());
    p.component_use_frames[1].slot_arm = fill;
    p.validate().unwrap();
    assert_eq!(source(&p, fill), None);
    assert_eq!(source(&p, Some(arm)), expected);
}

#[test]
fn component_frame_arity_uses_the_first_definition_frame() {
    let mut p = framed_calls();
    let empty = exact_plan::ComponentDefFramesRow {
        def: p.component_uses[0].def,
        slots: Default::default(),
        action_props: Default::default(),
    };
    let mut one = empty.clone();
    one.action_props.len = 1;
    p.component_def_frames = vec![empty, one];
    p.validate().unwrap();
    p.component_def_frames.reverse();
    assert!(matches!(
        p.validate(),
        Err(exact_plan::PlanError::BadReference {
            table: "component_use_frames",
            field: "action_args",
            ..
        })
    ));
}
