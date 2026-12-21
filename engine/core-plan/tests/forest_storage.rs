//! Retained allocations belong to the forest, independently of its number of arms.
use exact_core::keyed::instances::{Instances, LocalWrites};
use exact_core_eval::{lower, Scope, Step, Trap};
use exact_core_plan::{
    vocab::{NodeType, PropId, StyleId},
    TAB_REGIONS,
};
use exact_core_regions::template::{
    gated::{self, Gate, Stand},
    Forest,
};
use exact_plan::{
    asm::Asm, builder::PlanBuilder, BindingKind, BindingsRow, Opcode, Plan, RegionKind, SlotsId,
    TypeKind, Value,
};
use std::rc::Rc;

#[path = "storage/allocations.rs"]
mod allocations;

struct Toggle(bool, usize);
impl Scope for Toggle {
    fn slot(&mut self, id: SlotsId, _: usize) -> Result<Value, Trap> {
        assert_eq!(id.0, 0);
        self.1 += 1;
        Ok(Value::Bool(self.0))
    }
    fn executable(&self, _: u32) -> Option<Rc<[Step]>> {
        None
    }
    fn cut(&self, _: Option<u32>) -> Option<u16> {
        None
    }
}
struct Open;
impl Gate for Open {
    fn holds(
        &mut self,
        _: u32,
        _: &str,
        _: &Instances<Value>,
        _: &LocalWrites<Value>,
        _: &mut Instances<Value>,
    ) -> Stand {
        Stand::Free
    }
}

fn load(b: &mut PlanBuilder, slot: SlotsId) -> exact_plan::Code {
    let mut asm = Asm::new();
    asm.load_slot(slot);
    b.code(asm)
}
fn plan() -> Plan {
    let mut b = PlanBuilder::new(1, 1);
    let root = b.node(NodeType::View as u8, None, None, 0, &[], &[], None);
    let flag = b.primitive(TypeKind::Bool);
    let text = b.primitive(TypeKind::String);
    let off = b.constant(&Value::Bool(false));
    let toggle = b.slot("toggle", flag, off);
    let subject = load(&mut b, toggle);
    let mut sources = Vec::new();
    for i in 0..512 {
        let (_, arms) = b.region(RegionKind::When, Some(root), None, i, subject, off, 2);
        for arm in arms {
            let init = b.constant(&Value::str(&format!("label {}", arm.0)));
            let first = b.slot("first", text, init);
            b.set_slot_owner(first, arm);
            sources.push((arm, first));
        }
    }
    // A later slot can read an earlier one on the same arm even when other arms intervene.
    for (arm, first) in sources.into_iter().rev() {
        let init = load(&mut b, first);
        let second = b.slot("second", text, init);
        b.set_slot_owner(second, arm);
        let expr = load(&mut b, second);
        let label = BindingsRow {
            kind: BindingKind::Prop,
            id: PropId::Text as u16,
            expr,
            written: true,
        };
        let test_id = BindingsRow {
            id: PropId::TestId as u16,
            expr: b.constant(&Value::str(&format!("row-{}", arm.0))),
            ..label
        };
        b.node(
            NodeType::Text as u8,
            None,
            Some(arm),
            0,
            &[label, test_id],
            &[],
            None,
        );
    }
    b.finish().unwrap()
}
#[test]
fn arm_programs_share_storage_and_preserve_initializer_order() {
    let p = plan();
    let (n, size) = allocations::live();
    let program = (TAB_REGIONS.lower)(&p, lower, None, None, None).unwrap();
    let (now, bytes) = allocations::live();
    let forest = program.downcast_ref::<Forest>().unwrap();
    let mut live = Default::default();
    let writes = LocalWrites::default();
    for on in [false, true, false] {
        let (rows, next) = if on {
            gated::render(
                forest,
                &p,
                &mut Toggle(on, 0),
                &live,
                &writes,
                &mut Open,
                &mut None,
            )
        } else {
            forest.render(&p, &mut Toggle(on, 0), &live, &writes, &mut None)
        }
        .unwrap();
        assert_eq!(rows.len(), 512);
        for (i, row) in rows.iter().enumerate() {
            let arm = i * 2 + usize::from(!on);
            assert_eq!(
                row.row.text.as_ref().unwrap().text(),
                format!("label {arm}")
            );
            assert_eq!(
                row.row.test_id.as_ref().unwrap().text(),
                format!("row-{arm}")
            );
        }
        live = next;
    }
    let (blocks, held) = (now - n, bytes - size);
    println!("forest holds {blocks} blocks and {held} bytes");
    assert!(
        blocks <= 8 && held < 180_000,
        "{blocks} blocks, {held} bytes"
    );
}

#[test]
fn invalid_initializer_is_refused_on_first_entry() {
    let mut p = plan();
    let offset = p.slots[1].init.offset;
    p.code.to_mut()[offset as usize] = 0xff;
    let program = (TAB_REGIONS.lower)(&p, lower, None, None, None).unwrap();
    let forest = program.downcast_ref::<Forest>().unwrap();
    let mut live = Instances::default();
    for show in [false, true] {
        let result = forest.render(
            &p,
            &mut Toggle(show, 0),
            &live,
            &Default::default(),
            &mut None,
        );
        if show {
            assert_eq!(
                result.err().unwrap().constraint(),
                Some("regions.arm-bindings")
            );
        } else {
            live = result.unwrap().1;
        }
    }
}

#[test]
fn malformed_hidden_fields_and_arguments_refuse_entry_before_the_first_read() {
    let p = components();
    let (n, _) = allocations::live();
    let program = (TAB_REGIONS.lower)(&p, lower, None, None, None).unwrap();
    let blocks = allocations::live().0 - n;
    drop(program);
    assert!(blocks <= 10, "five calls retained {blocks} allocations");
    let hidden = p
        .regions
        .iter()
        .find(|r| r.parent.is_some())
        .unwrap()
        .arms
        .start;
    let node = p
        .nodes
        .iter()
        .find(|n| n.arm == Some(exact_plan::ArmsId(hidden)))
        .unwrap();
    let field = p.binding(node.bindings.iter().next().unwrap()).expr;
    let arg = p
        .component_uses
        .iter()
        .filter(|u| u.arm == node.arm)
        .nth(1)
        .unwrap()
        .args
        .iter()
        .next()
        .unwrap();
    assert_ne!(p.code(field), p.code(p.arg(arg).expr));
    for code in [field, p.arg(arg).expr] {
        let mut broken = p.clone();
        broken.code.to_mut()[code.offset as usize] = 0xff;
        let program = (TAB_REGIONS.lower)(&broken, lower, None, None, None).unwrap();
        let forest = program.downcast_ref::<Forest>().unwrap();
        let mut live = Instances::default();
        for show in [false, true, true, false] {
            let mut scope = Toggle(show, 0);
            let result = forest.render(&broken, &mut scope, &live, &Default::default(), &mut None);
            if show {
                let error = result.err().expect("malformed arm mounted");
                assert_eq!(error.constraint(), Some("regions.arm-bindings"));
            } else {
                let (rows, next) = result.unwrap();
                assert_eq!(rows[0].row.text.as_ref().unwrap().text(), "closed");
                live = next;
            }
            // Only the selector may read visible. The first text reads it again if it runs.
            assert_eq!(scope.1, 1);
        }
    }
}

fn components() -> Plan {
    let p = contract::compile_at_tier(
        r#"component App:
  state visible = false
  view:
    view:
      if visible:
        text (visible ? "shared" : "unused")
        Wrapper(value=(visible ? "shared" : "unused"))
        Wrapper(value=(visible ? "other" : "unused"))
        Wrapper(value=(visible ? "shared" : "unused"))
      else:
        text "closed"
component Wrapper(value: string):
  view:
    view:
      Label(value=value)
      Label(value=value)
component Label(value: string):
  view:
    text value
"#,
        contract::ComponentTier::Frames,
    )
    .unwrap();
    assert_eq!(p.component_defs.len(), 2);
    assert_eq!(p.component_uses.len(), 5);
    Plan::decode(&p.encode()).unwrap()
}

#[test]
fn only_mounted_bodies_materialize_once_across_calls_and_remounts() {
    let mut p = components();
    check_remounts(&p);
    p.code.to_mut().resize(64 * 1024, 0);
    let paged = Plan::decode_admitted::<{ exact_plan::table_id::ALL_MASK }>(&p.encode()).unwrap();
    assert!(paged.is_code_paged());
    check_remounts(&paged);
    assert!(!paged.is_code_materialized());
}

fn check_remounts(p: &Plan) {
    thread_local! {
        static CALLS: std::cell::RefCell<Vec<Vec<u8>>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn counted(bytes: &[u8]) -> Result<Vec<Step>, String> {
        CALLS.with_borrow_mut(|calls| calls.push(bytes.to_vec()));
        lower(bytes)
    }
    let program = (TAB_REGIONS.lower)(p, counted, None, None, None).unwrap();
    let forest = program.downcast_ref::<Forest>().unwrap();
    let selector = p.regions.iter().find(|r| r.parent.is_some()).unwrap();
    assert_eq!(CALLS.take(), [p.code_at(selector.subject).to_vec()]);
    let mut live = Default::default();
    let shown = &[
        "shared", "shared", "shared", "other", "other", "shared", "shared",
    ][..];
    let hidden = &["closed"][..];
    // Only the two distinct conditional strings need steps. The visibility
    // slot and both forwarded props load directly, including on remount.
    for (open, expected, count) in [
        (false, hidden, 1),
        (true, shown, 6),
        (false, hidden, 0),
        (true, shown, 0),
    ] {
        let (rows, next) = forest
            .render(
                p,
                &mut Toggle(open, 0),
                &live,
                &Default::default(),
                &mut None,
            )
            .unwrap();
        assert_eq!(
            rows.iter()
                .flat_map(|row| core::iter::once(row).chain(&row.children))
                .filter_map(|row| row.row.text.as_ref().map(|text| text.text()))
                .collect::<Vec<_>>(),
            expected
        );
        let calls = CALLS.take();
        assert_eq!(calls.len(), count, "{calls:?}");
        if open && !calls.is_empty() {
            let (checks, steps) = calls.split_at(4);
            assert_ne!(steps[0], steps[1]);
            for body in steps {
                assert!(body.len() > 6 && checks.contains(body));
            }
        }
        live = next;
    }
}

fn build_multi_tab_plan(tabs: usize, sections_per_tab: usize) -> Plan {
    let mut b = PlanBuilder::new(exact_schema::SCHEMA_DIGEST, 1);
    let num_ty = b.primitive(TypeKind::Number);
    let zero = b.constant(&Value::Number(0.0));
    let off = b.constant(&Value::Bool(false));

    let active = b.slot("active_tab", num_ty, zero);
    let counter = b.slot("counter", num_ty, zero);

    let mut switch_asm = Asm::new();
    switch_asm.load_param(0);
    switch_asm.store_slot(active);
    let switch_code = b.code(switch_asm);
    b.action("switch", &[("tab", num_ty)], &[active], switch_code);

    let mut inc_asm = Asm::new();
    inc_asm.load_slot(counter);
    inc_asm.number(1.0);
    inc_asm.simple(Opcode::Add);
    inc_asm.store_slot(counter);
    let inc_code = b.code(inc_asm);
    b.action("inc", &[], &[counter], inc_code);

    let style = |id: StyleId, expr| BindingsRow {
        kind: BindingKind::Style,
        id: id as u16,
        expr,
        written: true,
    };
    let prop = |id: PropId, expr| BindingsRow {
        kind: BindingKind::Prop,
        id: id as u16,
        expr,
        written: true,
    };
    let s_flex = b.constant(&Value::str("flex"));
    let s_col = b.constant(&Value::str("column"));
    let n_8 = b.constant(&Value::Number(8.0));
    let n_12 = b.constant(&Value::Number(12.0));
    let n_16 = b.constant(&Value::Number(16.0));
    let n_24 = b.constant(&Value::Number(24.0));
    let n_100 = b.constant(&Value::Number(100.0));

    let root = b.node(NodeType::View as u8, None, None, 0, &[], &[], None);

    for tab in 0..tabs {
        let mut cond_asm = Asm::new();
        cond_asm.load_slot(active);
        cond_asm.number(tab as f64);
        cond_asm.simple(Opcode::Eq);
        let tab_cond = b.code(cond_asm);

        let (_, tab_arms) = b.region(
            RegionKind::When,
            Some(root),
            None,
            tab as u32,
            tab_cond,
            off,
            2,
        );
        let tab_arm = tab_arms[0];

        // Reading the counter at entry distinguishes a fresh mount from a retained slot.
        let mut init = Asm::new();
        init.load_slot(counter);
        init.number((tab * 10 + 5) as f64);
        init.simple(Opcode::Add);
        let init_code = b.code(init);
        let local_slot = b.slot(&format!("tab_{tab}_local"), num_ty, init_code);
        b.set_slot_owner(local_slot, tab_arm);

        let container = b.node(
            NodeType::View as u8,
            None,
            Some(tab_arm),
            0,
            &[
                style(StyleId::Display, s_flex),
                style(StyleId::FlexDirection, s_col),
                style(StyleId::PaddingTop, n_8),
                style(StyleId::PaddingBottom, n_8),
                style(StyleId::PaddingLeft, n_12),
                style(StyleId::PaddingRight, n_12),
                style(StyleId::Width, n_100),
            ],
            &[],
            None,
        );

        let mut summary_asm = Asm::new();
        summary_asm.load_slot(counter);
        summary_asm.load_slot(local_slot);
        summary_asm.simple(Opcode::Add);
        summary_asm.call(exact_plan::Stdlib::ToString);
        let summary_code = b.code(summary_asm);
        let tid = b.constant(&Value::str(&format!("tab-{tab}-val")));

        b.node(
            NodeType::Text as u8,
            Some(container),
            Some(tab_arm),
            0,
            &[
                prop(PropId::TestId, tid),
                prop(PropId::Text, summary_code),
                style(StyleId::FontSize, n_16),
                style(StyleId::MinHeight, n_24),
            ],
            &[],
            None,
        );

        for sec in 0..sections_per_tab {
            let (_, sec_arms) = b.region(
                RegionKind::When,
                Some(container),
                Some(tab_arm),
                (sec + 1) as u32,
                tab_cond,
                off,
                2,
            );
            let sec_arm = sec_arms[0];
            let label = b.constant(&Value::str(&format!("tab-{tab}-sec-{sec}")));
            let sec_box = b.node(
                NodeType::View as u8,
                None,
                Some(sec_arm),
                0,
                &[
                    style(StyleId::Display, s_flex),
                    style(StyleId::PaddingTop, n_8),
                    style(StyleId::PaddingBottom, n_8),
                    style(StyleId::PaddingLeft, n_12),
                    style(StyleId::PaddingRight, n_12),
                ],
                &[],
                None,
            );
            b.node(
                NodeType::Text as u8,
                Some(sec_box),
                Some(sec_arm),
                0,
                &[prop(PropId::Text, label), style(StyleId::FontSize, n_16)],
                &[],
                None,
            );
        }
    }

    b.finish().expect("valid multi-tab plan")
}

#[test]
fn cold_tabs_keep_a_compact_forest_and_initialize_local_slots_on_entry() {
    use exact_core::layout_seam::Constraints;
    use exact_core_plan::{Admitted, StyleColumn};
    use exact_plan::{input::PlanInput, table_id, ActionsId};

    let plan = build_multi_tab_plan(12, 160);
    let bytes = plan.encode();
    let input = PlanInput::decode::<{ table_id::ALL_MASK }>(&bytes).unwrap();
    let links = exact_core_link::dynamic(StyleColumn::Web);
    let admitted = Admitted::<true, { u32::MAX }>::new(input, links).unwrap();

    let rlink = links.regions.unwrap();
    let (blocks, bytes) = allocations::live();
    let lowered = (rlink.lower)(
        admitted.plan(),
        links.body.lower,
        links.styles,
        links.columns,
        None,
    )
    .unwrap();
    let (n, size) = allocations::live();
    let (blocks, held) = (n - blocks, size - bytes);
    drop(lowered);
    println!("12 tabs retain {held} bytes in {blocks} allocations");
    assert!(
        held < 120_000 && blocks < 20,
        "{held} bytes in {blocks} allocations"
    );

    let mut session = admitted
        .boot(1, Constraints::new(800 * 64, 600 * 64), "/", 0.0)
        .unwrap();
    let text = |session: &exact_core_plan::Session, tab: u32| {
        let target = session.target(&format!("tab-{tab}-val")).unwrap();
        session
            .reader()
            .get(target)
            .unwrap()
            .text
            .try_string()
            .unwrap()
    };
    assert_eq!(text(&session, 0), "5");
    assert!(session.target("tab-7-val").is_none());
    session.action(ActionsId(1), &[]).unwrap();
    assert_eq!(text(&session, 0), "6");
    session.action(ActionsId(0), &[Value::Number(7.0)]).unwrap();
    assert!(session.target("tab-0-val").is_none());
    assert_eq!(text(&session, 7), "77");
    session.action(ActionsId(1), &[]).unwrap();
    assert_eq!(text(&session, 7), "78");
    session.action(ActionsId(0), &[Value::Number(0.0)]).unwrap();
    assert_eq!(text(&session, 0), "9");
}
