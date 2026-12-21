//! A direct, stateless style leaf keeps the fields whose only inputs
//! are its unchanged item and position in the collection (LLP 1190 C9.2).
use super::*;
use alloc::collections::BTreeSet;

pub struct Styles<'a> {
    region: u32,
    fields: Vec<(Field, BindingsId, Option<ExecBody>)>,
    dynamic: Vec<usize>,
    scratch: exact_core_eval::Scratch,
    _forest: core::marker::PhantomData<&'a Forest>,
}

impl Forest {
    /// True if only the item and its ordinal can affect a field.
    pub fn invariant(body: &[u8]) -> bool {
        use Opcode::*;
        let mut r = exact_plan::bytes::Reader::new(body);
        while let Ok((op, arg)) = exact_core_eval::instruction(&mut r) {
            match op {
                Number | Str | Bool | None | Unit | Field | Add | Sub | Mul | Div | Neg | Rem => (),
                LoadItem | LoadIndex if arg[0] == 0 => (),
                Return => return r.is_empty(),
                _ => return false,
            }
        }
        false
    }

    fn stateless_row(&self, region: u32, p: &Plan) -> Option<u32> {
        let arm = p.regions.get(region as usize)?.arms.iter().next()?.0;
        // A fast path can replay only a row that passed ordinary entry.
        self.checked(arm).then_some(())?;
        let id = single_node(self, Group::Arm(arm))?;
        (!self.scoped(arm as usize)).then_some(id)
    }

    /// A stationary wrapper can stay empty when its only conditional still
    /// selects the empty else arm. The wrapper's fields must be independent
    /// of the changing cells.
    pub fn empty_guard(&self, region: u32, p: &Plan) -> Option<EmptyGuard> {
        let id = self.stateless_row(region, p)?;
        let Site::Branch(branch) = only_site(&self.tree, Group::Node(id))? else {
            return None;
        };
        let guard = &p.regions[branch as usize];
        if guard.kind != RegionKind::When
            || guard
                .arms
                .iter()
                .nth(1)
                .is_some_and(|a| !self.tree.children(Group::Arm(a.0)).is_empty())
            || p.node(NodesId(id))
                .bindings
                .iter()
                .any(|id| !Self::invariant(&p.code_at(p.binding(id).expr)))
        {
            return None;
        }
        // Only pure reads may be probed before the ordinary render.
        let subject = p.code_at(guard.subject);
        let mut code = exact_plan::bytes::Reader::new(&subject);
        while !code.is_empty() {
            use Opcode::*;
            match exact_core_eval::instruction(&mut code).ok()?.0 {
                LoadItem | LoadIndex | LoadSlot | Number | Bool | Add | Sub | Mul | Div | Rem
                | Neg | Eq | Ne | Lt | Le | Gt | Ge | Not | Jump | JumpIfFalse | BindLocal
                | LoadLocal | DropLocal | Return => (),
                _ => return Option::None,
            }
        }
        let subject = self.region_exec(p, branch).ok()?.subject;
        if matches!(subject, ExecBody::Literal(_)) {
            return None;
        }
        Some(EmptyGuard {
            region,
            subject,
            scratch: Default::default(),
            reads: BTreeSet::new(),
        })
    }

    pub fn retained_styles(&self, region: u32, p: &Plan) -> Option<Styles<'_>> {
        let id = self.stateless_row(region, p)?;
        if !self.tree.children(Group::Node(id)).is_empty()
            || !p.node(NodesId(id)).handlers.is_empty()
            || !p.theme.is_empty()
        {
            return None;
        }
        let entry = self.ensure_node(p, id).ok()?;
        let nodes = self.nodes.borrow();
        let raw_fields = nodes.fields(entry);
        let mut fields = Vec::with_capacity(raw_fields.len());
        let mut dynamic = Vec::new();
        let mut layout = false;
        for (i, &fe) in raw_fields.iter().enumerate() {
            if !matches!(fe.field, Field::Style(..) | Field::HostStyle(_)) {
                return None;
            }
            let steps = if !Self::invariant(&p.code_at(p.binding(fe.binding).expr)) {
                layout |= matches!(fe.field, Field::Style(..));
                dynamic.push(i);
                Some(self.bodies.borrow().entry(fe.body)?.clone())
            } else {
                None
            };
            fields.push((fe.field, fe.binding, steps));
        }
        layout.then_some(Styles {
            region,
            fields,
            dynamic,
            scratch: exact_core_eval::Scratch::default(),
            _forest: core::marker::PhantomData,
        })
    }
}

pub struct EmptyGuard {
    region: u32,
    subject: ExecBody,
    scratch: exact_core_eval::Scratch,
    reads: BTreeSet<usize>,
}

impl EmptyGuard {
    pub(super) fn still_empty(
        &mut self,
        p: &Plan,
        frame: &mut super::super::Item<'_>,
        index: usize,
    ) -> bool {
        let Some((parts, _)) = frame.outer.siblings() else {
            return false;
        };
        let Some(prior) = parts.guard_reads(index) else {
            return false;
        };
        self.unchanged(
            p,
            frame.outer,
            frame.value.expect("keyed item"),
            index,
            &prior,
        )
    }

    /// A short circuit can change the subscriptions even when the guard
    /// stays false. Leave the caller's reads intact for a normal replay.
    pub fn unchanged(
        &mut self,
        p: &Plan,
        scope: &mut dyn Scope,
        item: &Value,
        index: usize,
        prior: &BTreeSet<usize>,
    ) -> bool {
        let Some(outer) = scope.reads() else {
            return false;
        };
        core::mem::swap(outer, &mut self.reads);
        let mut frame = super::super::Item::row(scope, Some(self.region), item, index);
        let value = self.subject.run_with(&mut self.scratch, p, &mut frame);
        core::mem::swap(scope.reads().unwrap(), &mut self.reads);
        let keep = matches!(value, Ok(Value::Bool(false))) && self.reads == *prior;
        self.reads.clear();
        keep
    }
}

impl Styles<'_> {
    /// Prepare once when a presenter requests projected positions.
    pub fn row_numbers(&self, p: &Plan) -> Vec<(BindingsId, exact_core_eval::RowNumber)> {
        self.dynamic
            .iter()
            .filter_map(|&i| {
                let (_, id, ref body) = self.fields[i];
                let ExecBody::Steps(body) = body.as_ref()? else {
                    return None;
                };
                let number = exact_core_eval::row_number(&p.code_at(p.binding(id).expr), body)?;
                Some((id, number))
            })
            .collect()
    }

    /// Projection setup preserves field order and skips unsupported bindings.
    pub fn prepared(&self, numbers: &[(BindingsId, exact_core_eval::RowNumber)]) -> bool {
        let bindings = self.dynamic.iter().map(|&i| self.fields[i].1);
        !numbers.is_empty() && bindings.eq(numbers.iter().map(|n| n.0))
    }

    /// A complete projection has one prepared expression per binding, in order.
    pub fn refresh_numbers<'a>(
        &self,
        p: &Plan,
        scope: &mut dyn Scope,
        items: impl Iterator<Item = &'a Value>,
        numbers: &[(BindingsId, exact_core_eval::RowNumber)],
        values: &mut Vec<f64>,
    ) -> Result<bool, Trap> {
        let mut frame = super::super::Item::row(scope, Some(self.region), &Value::Unit, 0);
        for (index, item) in items.enumerate() {
            frame.index = Some(index);
            frame.value = Some(item);
            for (bid, number) in numbers {
                let value =
                    number(p, &mut frame, item).map_err(|e| e.at(ReadSite::Binding(*bid)))?;
                let Value::Number(n) = value else {
                    return Ok(false);
                };
                values.push(f64::from_bits(exact_core_eval::held_bits(n)));
            }
        }
        Ok(true)
    }

    /// Numeric changes preserve the receipt for the row's rendered bytes.
    /// A different representation needs the ordinary render and budget check.
    /// Only a projection with every binding prepared can omit the prior fields.
    pub fn refresh(
        &mut self,
        p: &Plan,
        scope: &mut dyn Scope,
        item: &Value,
        index: usize,
        fields: Option<&[(Field, Option<Value>)]>,
        values: &mut Vec<f64>,
        numbers: &[(BindingsId, exact_core_eval::RowNumber)],
    ) -> Result<bool, Trap> {
        if fields.is_some_and(|f| f.len() != self.fields.len()) {
            return Ok(false);
        }
        let mut frame = super::super::Item::row(scope, Some(self.region), item, index);
        for &i in &self.dynamic {
            let (field, bid, ref body) = self.fields[i];
            if fields.is_some_and(|f| f[i].0 != field || !matches!(f[i].1, Some(Value::Number(_))))
            {
                return Ok(false);
            }
            let value = match numbers.iter().find(|(id, _)| *id == bid) {
                Some((_, number)) => number(p, &mut frame, item),
                None => body
                    .as_ref()
                    .unwrap()
                    .run_with(&mut self.scratch, p, &mut frame),
            }
            .map_err(|e| e.at(ReadSite::Binding(bid)))?;
            let Value::Number(number) = exact_core_eval::one_nan(value) else {
                return Ok(false);
            };
            values.push(number);
        }
        Ok(true)
    }

    /// The order of the numbers appended by each successful refresh.
    pub fn bindings(&self) -> impl ExactSizeIterator<Item = (usize, Field)> + '_ {
        self.dynamic.iter().map(|&i| (i, self.fields[i].0))
    }
}

/// One dynamic host-style binding inside a [`LeafBindingPlan`].
#[derive(Clone, Copy)]
pub struct LeafBinding {
    /// Position of this binding in the row's stored `Instances::fields` slice.
    pub field_index: usize,
    pub field: Field,
    /// True when [`Forest::append`] reuses the immediately preceding binding's
    /// value without re-evaluating or charging `budget` again.
    pub reuses_previous: bool,
}

/// Pre-validated dynamic host-style bindings for a leaf declaration inside a keyed region.
pub struct LeafBindingPlan {
    branch_regions: Vec<u32>,
    pub stored_len: usize,
    pub primary_count: usize,
    pub bindings: Vec<LeafBinding>,
    primary_bodies: Vec<(BindingsId, ExecBody)>,
}

impl Forest {
    /// Pre-validated leaf binding plan for a single declaration inside a keyed region.
    pub fn prepare_leaf_plan(
        &self,
        region: u32,
        declaration: u32,
        p: &Plan,
    ) -> Option<LeafBindingPlan> {
        if !p.theme.is_empty()
            || !p.node(NodesId(declaration)).handlers.is_empty()
            || !self.tree.children(Group::Node(declaration)).is_empty()
        {
            return None;
        }
        let arm = p.regions.get(region as usize)?.arms.iter().next()?.0;
        if !self.checked(arm) || self.scoped(arm as usize) {
            return None;
        }
        let mut group = Group::Arm(arm);
        let mut branch_regions = Vec::new();
        loop {
            let [site] = self.tree.children(group) else {
                return None;
            };
            match site.unpack() {
                Site::Node(id) if id == declaration => break,
                Site::Branch(branch_region) => {
                    let r = &p.regions[branch_region as usize];
                    if r.kind != RegionKind::When || code_reads_external(&p.code_at(r.subject)) {
                        return None;
                    }
                    let next = r
                        .arms
                        .iter()
                        .find(|a| self.arm_contains_node(p, Group::Arm(a.0), declaration))?
                        .0;
                    if !self.checked(next) || self.scoped(next as usize) {
                        return None;
                    }
                    branch_regions.push(branch_region);
                    group = Group::Arm(next);
                }
                _ => return None,
            }
        }
        let entry = self.ensure_node(p, declaration).ok()?;
        let nodes = self.nodes.borrow();
        let raw_fields = nodes.fields(entry);
        let (mut bindings, mut primary_bodies, mut stored_len, mut primary_count, mut last_expr) =
            (Vec::new(), Vec::new(), 0usize, 0usize, None);
        for &fe in raw_fields {
            let expr = p.binding(fe.binding).expr;
            let is_stored = !fe.field.unsets_on_refusal();
            let reuses_previous = is_stored && last_expr == Some(expr);
            if is_stored && !reuses_previous {
                last_expr = Some(expr);
            }
            let field_index = stored_len;
            stored_len += usize::from(is_stored);
            if fe.body == store::LITERAL_BODY {
                continue;
            }
            if !matches!(fe.field, Field::HostStyle(_)) {
                return None;
            }
            if !reuses_previous {
                primary_count += 1;
                primary_bodies.push((fe.binding, self.bodies.borrow().entry(fe.body)?.clone()));
            }
            bindings.push(LeafBinding {
                field_index,
                field: fe.field,
                reuses_previous,
            });
        }
        Some(LeafBindingPlan {
            branch_regions,
            stored_len,
            primary_count,
            bindings,
            primary_bodies,
        })
    }

    /// Evaluate a pre-validated [`LeafBindingPlan`] for one occurrence, appending one
    /// value per distinct dynamic expression to `out` and charging each evaluated
    /// expression against `base_budget`. Returns `Ok(None)` when the precharged budget
    /// exceeds `MAX_STRING` so the caller can fall back to ordinary declaration-order
    /// rendering for exact failing-binding attribution.
    #[allow(clippy::too_many_arguments)]
    pub fn run_leaf_plan(
        &self,
        region: u32,
        plan: &LeafBindingPlan,
        context: &Context<Value>,
        p: &Plan,
        scope: &mut dyn Scope,
        scratch: &mut exact_core_eval::Scratch,
        item: &Value,
        index: usize,
        base_budget: usize,
        out: &mut Vec<Value>,
    ) -> Result<Option<usize>, Trap> {
        fn eval_nested_when(
            branches: &[u32],
            primary_bodies: &[(BindingsId, ExecBody)],
            p: &Plan,
            scope: &mut dyn Scope,
            scratch: &mut exact_core_eval::Scratch,
            budget: &mut Budget,
            out: &mut Vec<Value>,
        ) -> Result<bool, Trap> {
            if let Some((&branch_region, rest)) = branches.split_first() {
                let mut inner = super::super::Item::branch(scope, Some(branch_region), None);
                return eval_nested_when(rest, primary_bodies, p, &mut inner, scratch, budget, out);
            }
            for (bid, body) in primary_bodies {
                let v = body
                    .run_with(scratch, p, scope)
                    .map_err(|e| e.at(ReadSite::Binding(*bid)))?;
                if budget.charge_pc(v.text_len(), body.return_pc()).is_err() {
                    return Ok(false);
                }
                out.push(exact_core_eval::one_nan(v));
            }
            Ok(true)
        }
        let mut budget = Budget(base_budget);
        let mut frame = super::super::Item {
            context: context.clone(),
            ..super::super::Item::row(scope, Some(region), item, index)
        };
        let fits = eval_nested_when(
            &plan.branch_regions,
            &plan.primary_bodies,
            p,
            &mut frame,
            scratch,
            &mut budget,
            out,
        )
        .map_err(|e| e.at(ReadSite::Region(region)))?;
        Ok(fits.then_some(budget.0))
    }

    fn arm_contains_node(&self, p: &Plan, group: Group, target: u32) -> bool {
        for &packed in self.tree.children(group) {
            match packed.unpack() {
                Site::Node(id) if id == target => return true,
                Site::Branch(branch_region) => {
                    if let Some(r) = p.regions.get(branch_region as usize) {
                        for a in r.arms.iter() {
                            if self.arm_contains_node(p, Group::Arm(a.0), target) {
                                return true;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }
}

fn code_reads_external(code: &[u8]) -> bool {
    let mut r = exact_plan::bytes::Reader::new(code);
    while let Ok((op, _)) = exact_core_eval::instruction(&mut r) {
        if matches!(
            op,
            Opcode::LoadSlot
                | Opcode::LoadDerive
                | Opcode::LoadResource
                | Opcode::PendingResource
                | Opcode::FailedResource
                | Opcode::FailureResource
                | Opcode::CurrentResource
                | Opcode::HasMoreResource
                | Opcode::CappedResource
                | Opcode::PendingMoreResource
                | Opcode::FailedMoreResource
                | Opcode::FailureMoreResource
                | Opcode::PendingMutation
                | Opcode::FailedMutation
                | Opcode::FailureMutation
                | Opcode::Call
        ) {
            return true;
        }
        if op == Opcode::Return {
            break;
        }
    }
    false
}
