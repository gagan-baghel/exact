use super::*;

#[test]
fn panel_sites_resolve_whole_keys_in_the_patched_order_without_allocating() {
    let mut rows = Rows {
        path: "/1".into(),
        ..Rows::default()
    };
    let key = "é:/";
    rows.at.insert(key.into(), 0);
    let site = format!("{}/2", rows.address(key));
    let mut patch = Patch::default();
    let calls = crate::state::work_tests::allocations(|| {
        assert_eq!(rows.panel_owner(&patch, &site), Some(key));
    });
    assert_eq!(calls, 0);
    for invalid in ["/1:04:é://2", "/1:+4:é://2", "/1:1:é://2", "/1:4:é:/"] {
        assert_eq!(rows.panel_owner(&patch, invalid), None, "{invalid}");
    }
    patch.order = Some(vec!["new".into()]);
    assert_eq!(rows.panel_owner(&patch, &site), None);
    assert_eq!(rows.panel_owner(&patch, "/1:3:new/2"), Some("new"));
}

impl Rows {
    /// The nested regions the occurrences keep, with a placed parent, at every depth.
    pub fn nested_placed(&self) -> usize {
        let placed = |k: &Kept| {
            k.nested
                .iter()
                .map(|n| usize::from(n.parent.is_some()) + n.rows.nested_placed())
                .sum::<usize>()
        };
        self.kept.iter().map(placed).sum()
    }
    /// The region's charge, and the limit it is checked against.
    pub fn charge_and_limit(&mut self) -> (usize, &mut usize) {
        (self.bytes, &mut self.limit)
    }
    /// Seed: check each replacement against the limit as it is rendered.
    pub fn seed_eager(&mut self) {
        self.eager = true;
    }
    /// Seed: stage the readers and the order again inside install, after the commit.
    pub fn seed_stage_late(&mut self) {
        self.stage_late = true;
    }
    /// Seed: stage instances by copying every index node.
    pub fn seed_copy_live(&mut self) {
        self.copy_live = true;
    }
    /// Seed: every occurrence reads `cell`.
    pub fn seed_reader(&mut self, cell: usize) {
        for kept in &self.kept {
            self.readers.add(cell, &kept.identity);
        }
    }
}

pub(super) fn installed_rows(s: &crate::Session) -> (&Rows, &Instances<Value>) {
    let region = s.state.as_ref().unwrap().region.as_ref().unwrap();
    let kept = region.rows.as_ref().unwrap().1.as_ref();
    (kept.downcast_ref::<Rows>().unwrap(), &region.live)
}

#[test]
fn burst_trim_releases_row_capacity_and_keeps_subscriptions() {
    let plan = contract::compile(
        r#"component App:
  state items: number[] = [0, 1, 2, 3]
  state selected = 0
  action replace(next: number[]):
    items = next
  action select:
    selected = 2
  view:
    column:
      for i in items key=i:
        text (selected == i ? "yes" : "no")
"#,
    )
    .unwrap();
    let mut s = crate::boot(&plan, 1, Default::default()).unwrap();
    for len in [320, 4] {
        let items = Value::list((0..len).map(|i| Value::Number(i as f64)).collect());
        s.action(ActionsId(0), &[items]).unwrap();
        let rows = installed_rows(&s).0;
        assert_eq!(rows.kept.len(), len);
        for (index, row) in rows.kept.iter().enumerate() {
            assert_eq!(rows.position(&row.identity), index);
            assert_eq!(row.item.as_number(), Some(index as f64));
        }
        assert!(
            rows.kept.capacity() <= 2 * len,
            "capacity {}",
            rows.kept.capacity()
        );
        assert_eq!(rows.readers.count(1), len);
    }
    let rows = installed_rows(&s).0;
    let reads = |i: usize| -> &BTreeSet<usize> { &rows.kept[i].reads };
    assert!(core::ptr::eq(reads(0), reads(1)));
    let slot = rows.kept[2].slots[0];
    s.action(ActionsId(1), &[]).unwrap();
    assert_eq!(s.reader().get(slot).unwrap().text, "yes");
}

#[test]
fn mounting_keyed_rows_leaves_unrelated_action_pages_cold() {
    let mut p = contract::compile(
        r#"component App:
  state items = ["a", "b"]
  action swap:
    items = ["b", "a"]
  view:
    column:
      for item in items key=item:
        text item
"#,
    )
    .unwrap();
    let body = p.code(p.actions[0].body).to_vec();
    p.code.to_mut().resize(64 * 1024, 0);
    p.actions[0].body.offset = p.code_len() as u32;
    p.code.to_mut().extend(body);
    p.code.to_mut().resize(80 * 1024, 0);
    let mut admitted = Admitted::<true, { u32::MAX }>::new(&p, crate::tests::DYNAMIC).unwrap();
    // Reopen the same bytes with a cold page cache to isolate mount from admission.
    let cold = Plan::decode_admitted::<{ exact_plan::table_id::ALL_MASK }>(&p.encode()).unwrap();
    assert!(cold.is_code_paged());
    admitted.plan = crate::PlanRef::new(cold);
    let session = admitted.boot(1, Default::default(), "/", 0.).unwrap();
    assert_eq!(installed_rows(&session).0.kept.len(), 2);
    assert_eq!(admitted.plan().code_cache_pages(), 1);
}
