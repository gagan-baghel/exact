//! Each arm checks distinct bodies once and shares steps across equal bindings.
use exact_core_eval::{lower, Step};
use exact_core_link::{admit, boot};
use exact_plan::{ActionsId, Code, Opcode, Plan};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

struct Counting;
thread_local! {
    /// Allocations, and the bytes they hold now.
    static COUNT: Cell<(usize, isize)> = const { Cell::new((0, 0)) };
}
fn charge(calls: usize, size: isize) {
    let _ = COUNT.try_with(|c| {
        let (n, bytes) = c.get();
        c.set((n + calls, bytes + size));
    });
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        charge(1, layout.size() as isize);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        charge(0, -(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        charge(1, size as isize - layout.size() as isize);
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

const ROWS: usize = 2000;

/// A document of `rows` rows in a branch, and a keyed list beside it. A row's text is one
/// of four when `distinct` is false.
fn source(rows: usize, distinct: bool) -> String {
    let mut s = String::from(
        "component App:\n  state visible = false\n  state items = [\"a\", \"b\", \"c\"]\n  action show:\n    visible = true\n    items = [\"c\", \"a\"]\n  view:\n    view:\n      for item in items key=item:\n        text item testId=\"item\"\n      if visible:\n",
    );
    for i in 0..rows {
        s.push_str(&format!(
            "        text \"{}\" testId=\"row\"\n",
            if distinct { i } else { i % 4 }
        ));
    }
    s.push_str("      else:\n        text \"hidden\" testId=\"row\"\n");
    s
}
fn compile(source: &str) -> Plan {
    let p = contract::compile(source).unwrap();
    let p = Plan::decode(&p.encode()).unwrap();
    assert!(admit(&p).unwrap().missing.is_empty());
    p
}
fn visible(s: &exact_core_plan::Session) -> Vec<String> {
    let scene = s.reader();
    let order = scene.child_order(scene.node_at(0).unwrap().id);
    (0..order.len())
        .map(|i| {
            scene
                .get(order.get(i).unwrap())
                .unwrap()
                .text
                .try_string()
                .unwrap()
        })
        .collect()
}
fn start(p: &Plan) -> Result<exact_core_plan::Session, String> {
    boot(p, 1, Default::default(), exact_core_plan::StyleColumn::Web)
}

#[test]
fn shared_bodies_render_every_row_in_order_through_regions() {
    for distinct in [false, true] {
        let p = compile(&source(ROWS, distinct));
        let mut s = start(&p).unwrap();
        assert_eq!(visible(&s), ["a", "b", "c", "hidden"]);
        s.action(ActionsId(0), &[]).unwrap();
        let expected = ["c", "a"]
            .into_iter()
            .map(String::from)
            .chain((0..ROWS).map(|i| (if distinct { i } else { i % 4 }).to_string()))
            .collect::<Vec<_>>();
        assert_eq!(visible(&s), expected);
    }
}

#[test]
fn a_malformed_shared_body_is_refused_at_boot() {
    let mut p = compile(&source(8, false));
    assert!(start(&p).is_ok());
    let offset = p.code.len() as u32;
    p.code.to_mut().extend([0xff, Opcode::Return as u8]);
    let bindings = p.bindings.iter().collect::<Vec<_>>();
    let last = p.code(bindings[bindings.len() - 1].expr).to_vec();
    let shared = (0..bindings.len())
        .filter(|&i| p.code(bindings[i].expr) == last)
        .collect::<Vec<_>>();
    assert!(shared.len() > 1, "equal bindings share their bytes");
    for i in shared {
        p.bindings.to_mut()[i].expr = Code { offset, len: 2 };
    }
    assert!(start(&p).is_err());
}

#[test]
fn a_missing_direct_load_refuses_the_reveal_and_preserves_the_previous_scene() {
    use exact_core_plan::{boot_selected, ActionError, StyleColumn};
    use exact_plan::{SlotsId, Value};
    let plan = compile(
        r#"component App:
  state show = false
  state label = "new"
  action reveal:
    show = true
  view:
    column:
      if show:
        text label
      else:
        text "old"
"#,
    );
    let mut links = exact_core_link::dynamic(StyleColumn::Web);
    links.body.lower = |body| {
        if body == [Opcode::LoadSlot as u8, 1, 0, 0, 0, Opcode::Return as u8] {
            return Err("unlinked slot read".into());
        }
        lower(body)
    };
    let mut session = boot_selected(&plan, 1, Default::default(), "/", 0., links).unwrap();
    for _ in 0..2 {
        let failure = session.action(ActionsId(0), &[]).unwrap_err();
        assert!(
            matches!(failure, ActionError::Trap(ref trap)
            if trap.constraint() == Some("regions.arm-bindings")),
            "{failure:?}"
        );
        assert_eq!(session.slot(SlotsId(0)), Some(&Value::Bool(false)));
        assert_eq!(visible(&session), ["old"]);
    }
}

/// Boot allocations and retained bytes per row, and forest allocations for the extra rows.
fn boot_cost(distinct: bool) -> (f64, f64, usize) {
    let at = |rows| {
        let p = compile(&source(rows, distinct));
        COUNT.set((0, 0));
        let s = start(&p).unwrap();
        let (calls, held) = COUNT.get();
        drop(s);
        let before = COUNT.get().0;
        (exact_core_plan::REGIONS.lower)(&p, lower, None, None, None).unwrap();
        (calls, held, COUNT.get().0 - before)
    };
    let (small, small_held, small_forest) = at(ROWS / 2);
    let (large, large_held, large_forest) = at(ROWS);
    let rows = (ROWS / 2) as f64;
    (
        (large - small) as f64 / rows,
        (large_held - small_held) as f64 / rows,
        large_forest - small_forest,
    )
}

#[test]
fn flat_tables_bound_boot_cost_for_repeated_and_distinct_text() {
    let (equal, equal_held, repeated_forest) = boot_cost(false);
    let (distinct, distinct_held, distinct_forest) = boot_cost(true);
    println!(
        "per row: equal {equal:.2} allocations, {equal_held:.0} bytes held; \
         distinct {distinct:.2} allocations, {distinct_held:.0} bytes held"
    );
    assert!(equal < 12.0, "{equal} allocations per repeated row");
    assert!(equal_held < 180.0 && distinct_held < 180.0);
    // Closed labels require no temporary instruction pairs.
    println!("extra forest allocations: {repeated_forest} repeated, {distinct_forest} distinct");
    assert_eq!((distinct_forest, repeated_forest), (0, 0));
}

fn check_lowering(p: &Plan) {
    thread_local! {
        static CALLS: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    }
    fn counted(wire: &[u8]) -> Result<Vec<Step>, String> {
        CALLS.with_borrow_mut(|calls| calls.push(wire.to_vec()));
        lower(wire)
    }
    // The component fixture enters its definitions with the only conditional.
    // The document checks the row, the open arm and the closed arm separately.
    let mut expected = BTreeSet::new();
    for node in p.nodes.iter() {
        let group = node.arm.filter(|_| p.component_uses.is_empty());
        for id in node.bindings.iter() {
            expected.insert((group, p.code(p.binding(id).expr)));
        }
    }
    for (region, component) in p.regions.iter().zip(p.component_regions()) {
        if !component {
            expected.insert((None, p.code(region.subject)));
            if region.kind == exact_plan::RegionKind::Each {
                expected.insert((None, p.code(region.key)));
            }
        }
    }
    for arg in &p.args {
        expected.insert((None, p.code(arg.expr)));
    }
    for slot in &p.slots {
        if slot.owner.is_some() {
            expected.insert((None, p.code(slot.init)));
        }
    }
    let mut links = exact_core_link::dynamic(exact_core_plan::StyleColumn::Web);
    links.regions.as_mut().unwrap().lower = |plan, _, styles, columns, template| {
        (exact_core_plan::REGIONS.lower)(plan, counted, styles, columns, template)
    };
    let mut session =
        exact_core_plan::boot_selected(p, 1, Default::default(), "/", 0., links).unwrap();
    if !p.actions.is_empty() {
        session.action(ActionsId(0), &[]).unwrap();
    }
    let mut calls = CALLS.take();
    let mut bodies: Vec<_> = expected.into_iter().map(|(_, body)| body).collect();
    calls.sort_unstable();
    bodies.sort_unstable();
    assert_eq!(calls, bodies);
}

#[test]
fn repeated_rows_lower_each_distinct_body_once() {
    let mut p = compile(&source(ROWS, false));
    check_lowering(&p);
    // One repeated binding has a separate wire range with identical contents.
    let i = p.bindings.len() - 1;
    let code = p.bindings.iter().last().unwrap().expr;
    let bytes = p.code(code).to_vec();
    let offset = p.code.len() as u32;
    p.code.to_mut().extend(bytes);
    p.bindings.to_mut()[i].expr.offset = offset;
    check_lowering(&p);
    // Every distinct label needs its own check.
    check_lowering(&compile(&source(128, true)));
}

#[test]
fn arguments_and_initializers_share_bodies_with_bindings() {
    let p = contract::compile_at_tier(
        r#"component App:
  view:
    view:
      if true:
        text "one" testId="two"
        Label(value="two")
        Label(value="three")
        Label(value="three")
component Label(value: string):
  state local = "two"
  view:
    text value testId=local
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    assert_eq!(p.component_uses.len(), 3);
    assert!(p.slots.iter().any(|s| s.owner.is_some()));
    check_lowering(&p);
}

#[test]
fn opening_a_closed_arm_keeps_its_plan_paged() {
    let mut flat = compile(&source(8, false));
    flat.code.to_mut().resize(64 * 1024, Opcode::Return as u8);
    let p = Plan::decode_admitted::<{ exact_plan::table_id::ALL_MASK }>(&flat.encode()).unwrap();
    assert!(p.is_code_paged());
    let mut s = start(&p).unwrap();
    assert_eq!(visible(&s), ["a", "b", "c", "hidden"]);
    s.action(ActionsId(0), &[]).unwrap();
    assert_eq!(
        visible(&s),
        ["c", "a", "0", "1", "2", "3", "0", "1", "2", "3"]
    );
    assert!(!p.is_code_materialized());
}

#[test]
fn one_render_shares_the_stack_across_bindings_and_their_derives() {
    use exact_core_eval::{Scope, Trap};
    use exact_plan::{SlotsId, Value};
    use std::rc::Rc;

    struct Input {
        body: Rc<[Step]>,
        reads: usize,
    }
    impl Scope for Input {
        fn slot(&mut self, _: SlotsId, _: usize) -> Result<Value, Trap> {
            self.reads += 1;
            Ok(Value::str("row"))
        }
        fn executable(&self, id: u32) -> Option<Rc<[Step]>> {
            (id == 0).then(|| self.body.clone())
        }
        fn cut(&self, _: Option<u32>) -> Option<u16> {
            Some(0)
        }
    }

    let calls = |expr: &str, expected_reads| {
        let rows = format!("        text {expr}\n").repeat(32);
        let mut p = compile(&format!(
            "component App:\n  state label = \"row\"\n  derive title = label.toUpperCase()\n  view:\n    view:\n      if true:\n{rows}"
        ));
        // Execute the derive on every read so the measurement includes nested frames.
        p.derives[0].unsettled = true;
        let mut input = Input {
            body: lower(p.code(p.derives[0].body)).unwrap().into(),
            reads: 0,
        };
        let links = exact_core_plan::REGIONS;
        let forest = (links.lower)(&p, lower, None, None, None).unwrap();
        let render = |scope: &mut Input| {
            (links.render)(
                forest.as_ref(),
                &p,
                scope,
                &Default::default(),
                &Default::default(),
                &mut None,
            )
            .unwrap()
        };
        drop(render(&mut input));
        input.reads = 0;
        let before = COUNT.get().0;
        let (rows, _) = render(&mut input);
        let allocations = COUNT.get().0 - before;
        assert_eq!(input.reads, expected_reads);
        assert_eq!(rows.len(), 32);
        assert!(rows
            .iter()
            .all(|node| node.row.text == Some(Value::str("ROW"))));
        allocations
    };
    let literal = calls("\"ROW\"", 0);
    let dynamic = calls("title", 32);
    println!("32 text rows used {dynamic} allocations for bindings and {literal} for literals");
    assert!(
        dynamic <= literal + 1,
        "{dynamic} allocations for bindings, {literal} for literals"
    );
}
