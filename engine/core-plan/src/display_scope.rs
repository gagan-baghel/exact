//! Inputs available to style choices at mount and during row replay.
use alloc::{collections::BTreeSet, vec, vec::Vec};
use exact_core::demand::bindings::DependencyOrder;
use exact_core_regions::template::component_scopes;
use exact_plan::{ArmsId, BindingsRow, Opcode, Plan, RegionKind, SlotsId, TypeKind, TypesId};

#[derive(Default)]
pub(super) struct FillCallers {
    index: Vec<u32>,
    lists: Vec<(ArmsId, Vec<Option<ArmsId>>)>,
    bodies: Vec<bool>,
    regions: Vec<bool>,
}

impl FillCallers {
    fn caller(&self, id: ArmsId) -> Option<(bool, Option<ArmsId>, &[Option<ArmsId>])> {
        let slot = *self.index.get(id.0 as usize)?;
        if slot == u32::MAX {
            return None;
        }
        let (&first, others) = self.lists[slot as usize].1.split_first()?;
        Some((self.bodies[id.0 as usize], first, others))
    }

    fn add(&mut self, p: &Plan, fill: ArmsId, caller: Option<ArmsId>) {
        if self.lists.is_empty() {
            self.bodies = p.component_bodies();
            self.index.resize(p.arms.len(), u32::MAX);
        }
        let at = &mut self.index[fill.0 as usize];
        if *at == u32::MAX {
            *at = self.lists.len() as u32;
            self.lists.push((fill, vec![caller]));
        } else {
            self.lists[*at as usize].1.push(caller);
        }
    }
}

// A shared fill can re-enter itself even when its guard reads only root state.
// Resolve the caller paths once, including branches nested under each fill.
fn blocked_by_fill_cycle(p: &Plan, fills: &FillCallers) -> Vec<bool> {
    if fills.lists.is_empty() {
        return Vec::new();
    }
    let mut paths = DependencyOrder::new(p.arms.len());
    for (i, arm) in p.arms.iter().enumerate() {
        if let Some(parent) = p.region(arm.region).arm {
            paths.reads(i, parent.0 as usize);
        }
    }
    for (fill, callers) in &fills.lists {
        callers
            .iter()
            .flatten()
            .for_each(|c| paths.reads(fill.0 as usize, c.0 as usize));
    }
    let mut blocked = vec![true; p.arms.len()];
    paths
        .resolvable()
        .into_iter()
        .for_each(|i| blocked[i] = false);
    blocked
}

// A fill enters its caller without adding a frame, as in core-regions' CallerScope.
// Sibling calls share no nesting budget. Coalesce paths with the same frame
// depth and remaining budget, and bound cycles along each path.
fn guard_frames<const SHARED: bool>(
    p: &Plan,
    fills: Option<&FillCallers>,
    mut arm: Option<ArmsId>,
    target: impl Fn(ArmsId, usize) -> bool,
    mut accepts: impl FnMut(ArmsId, bool) -> bool,
) -> bool {
    let mut pending = Vec::new();
    let mut queued = BTreeSet::new();
    let mut depth = 0;
    let mut steps = 0;
    let mut across_fill = false;
    while steps <= exact_plan::MAX_SITE_DEPTH {
        let Some(id) = arm else { return false };
        steps += 1;
        if let Some((body, first, others)) = fills.and_then(|f| f.caller(id)) {
            if body || !SHARED && !others.is_empty() {
                return false;
            }
            for &other in others {
                if other != first && queued.insert((other, depth, steps)) {
                    pending.push((other, depth, steps));
                }
            }
            arm = first;
            across_fill = true;
            continue;
        }
        if !target(id, depth) {
            arm = p.region(p.arm(id).region).arm;
            depth += 1;
            continue;
        }
        if !accepts(id, across_fill) {
            return false;
        }
        let Some(next) = pending.pop() else {
            return true;
        };
        (arm, depth, steps) = next;
    }
    false
}

pub(super) fn guard_in_scope(p: &Plan, arm: Option<ArmsId>, owner: ArmsId) -> bool {
    if p.component_uses.is_empty() {
        return guard_frames::<false>(p, None, arm, |id, _| id == owner, |_, _| true);
    }
    let mut fills = FillCallers::default();
    for (caller, scope) in p.component_uses.iter().zip(component_scopes(p)) {
        if p.component_def(caller.def).arm == owner && !scope.captured {
            return false;
        }
        if let Some(fill) = scope.slot_arm {
            fills.add(p, fill, caller.arm);
        }
    }
    guard_frames::<false>(p, Some(&fills), arm, |id, _| id == owner, |_, _| true)
}

/// Root slots finish late initialization after the first derive pass and before mount.
pub(super) fn guard_slot<const COMPONENTS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    id: SlotsId,
    mounted: bool,
) -> Option<TypesId> {
    let slot = p.slot(id);
    ((!slot.late || mounted && slot.owner.is_none())
        && p.route_hold_slot() != Some(id)
        && slot
            .owner
            .is_none_or(|owner| crate::grid_guard_in_scope::<COMPONENTS>(p, arm, owner)))
    .then_some(slot.ty)
}

pub(super) fn input_type<const COMPONENTS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    op: Opcode,
    id: u32,
    rotation: bool,
    mounted: bool,
) -> Option<TypesId> {
    match op {
        Opcode::LoadSlot => guard_slot::<COMPONENTS>(p, arm, SlotsId(id), mounted),
        Opcode::LoadDerive => {
            let row = p.derives.get(id as usize)?;
            if row.unsettled {
                // The scope check covers the caller or the row's subject.
                if mounted && row.owner.is_some() {
                    return Some(row.ty);
                }
                // Inlining can leave a Boolean argument in the caller's row.
                // Check visibility at every read, even for a body already checked.
                return (rotation
                    && p.type_(row.ty).kind == TypeKind::Bool
                    && crate::grid_guard_in_scope::<COMPONENTS>(p, arm, row.owner?))
                .then_some(row.ty);
            }
            row.owner.is_none().then_some(row.ty)
        }
        _ => None,
    }
}

fn payload_region<'p, const COMPONENTS: bool>(
    p: &'p Plan,
    id: ArmsId,
    op: Opcode,
    fills: Option<&FillCallers>,
) -> Option<&'p exact_plan::RegionsRow> {
    let region = p.arm(id).region;
    let row = p.region(region);
    if COMPONENTS
        && row.arm.is_none()
        && row.parent.is_none()
        && fills.map_or_else(
            || p.is_component_region(region),
            |f| f.regions.get(region.0 as usize) == Some(&true),
        )
    {
        return None;
    }
    let carries = if op == Opcode::LoadBound {
        row.kind == RegionKind::Match && row.arms.start == id.0
    } else {
        row.kind == RegionKind::Each
    };
    carries.then_some(row)
}

/// A scalar comparison needs one subject whose item or payload has a known type.
pub(super) fn guard_source<const COMPONENTS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    depth: u64,
    op: Opcode,
) -> Option<&exact_plan::RegionsRow> {
    // Fill arms are roots. Most scalar reads resolve before reaching one.
    let mut current = arm;
    for level in 0..=depth.min(exact_plan::MAX_SITE_DEPTH as u64) {
        let id = current?;
        let region = p.region(p.arm(id).region);
        if COMPONENTS && region.arm.is_none() && region.parent.is_none() {
            break;
        }
        if level == depth {
            return payload_region::<false>(p, id, op, None);
        }
        current = region.arm;
    }
    if !COMPONENTS {
        return None;
    }
    let mut fills = FillCallers::default();
    for (caller, fill) in exact_core_regions::template::component_fills(p) {
        fills.add(p, fill, caller.arm);
    }
    let mut source = None;
    let found = guard_frames::<false>(
        p,
        (!fills.lists.is_empty()).then_some(&fills),
        arm,
        |_, level| level as u64 == depth,
        |id, _| {
            source = payload_region::<true>(p, id, op, None);
            source.is_some()
        },
    );
    found.then_some(source).flatten()
}

pub(super) fn guard_payload<const COMPONENTS: bool>(
    p: &Plan,
    fills: Option<&FillCallers>,
    arm: Option<ArmsId>,
    depth: usize,
    op: Opcode,
) -> bool {
    guard_frames::<true>(
        p,
        fills,
        arm,
        |_, level| level == depth,
        |id, _| payload_region::<COMPONENTS>(p, id, op, fills).is_some(),
    )
}

/// Bit 0 = late slot read, bit 1 = caller-only (no captured frame), bit 2 = unavailable.
type Readiness = u8;

const LATE: u8 = 1;
const CALLER_ONLY: u8 = 2;
const UNAVAILABLE: u8 = 4;

/// Per-admission answers for derives and local initializers shared by style guards.
pub struct DisplayScope<'p> {
    pub(super) plan: &'p Plan,
    pub(super) order: &'p [usize],
    pub(super) inputs: Option<Inputs>,
}

#[derive(Default)]
pub(super) struct Inputs {
    ready: Vec<Readiness>,
    calls: Vec<BodyCalls>,
    arguments: Vec<Argument>,
    blocked_arms: Vec<bool>,
    fills: FillCallers,
}

impl Inputs {
    fn calls(&self, owner: ArmsId) -> BodyCalls {
        self.calls
            .get(owner.0 as usize)
            .copied()
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Default)]
struct BodyCalls {
    count: usize,
    unframed: bool,
}

#[derive(Clone, Copy)]
struct Argument {
    prop: u32,
    arm: Option<ArmsId>,
    expr: exact_plan::Code,
}

fn prop_args(inputs: &[Argument], derive: usize) -> &[Argument] {
    let tail = &inputs[inputs.partition_point(|arg| arg.prop < derive as u32)..];
    &tail[..tail.partition_point(|arg| arg.prop == derive as u32)]
}

// The ordinary derive order sees prop placeholders. Here the caller's
// arguments and local initializers can also supply a display input.
fn caller_inputs(p: &Plan, inputs: &mut Inputs) -> Vec<usize> {
    inputs.fills.regions = p.component_regions();
    inputs.calls.resize(p.arms.len(), BodyCalls::default());
    for (caller, scope) in p.component_uses.iter().zip(component_scopes(p)) {
        if let Some(fill) = scope.slot_arm {
            inputs.fills.add(p, fill, caller.arm);
        }
        let def = p.component_def(caller.def);
        let body = &mut inputs.calls[def.arm.0 as usize];
        body.count += 1;
        body.unframed |= !scope.captured;
        for (prop, arg) in def.props.iter().zip(caller.args.iter()) {
            inputs.arguments.push(Argument {
                prop: prop.0,
                arm: caller.arm,
                expr: p.arg(arg).expr,
            });
        }
    }
    inputs.blocked_arms = blocked_by_fill_cycle(p, &inputs.fills);
    inputs.arguments.sort_by_key(|arg| arg.prop);
    let mut order = input_order(p, &inputs.arguments);
    // A shared body can use a prop only when every caller supplies it.
    order.retain(|&i| {
        i >= p.derives.len()
            || p.derives[i].owner.is_none_or(|owner| {
                let args = prop_args(&inputs.arguments, i);
                (!args.is_empty() && args.len() == inputs.calls(owner).count)
                    || p.component_prop(i as u32).is_none()
            })
    });
    order
}

fn input_order(p: &Plan, inputs: &[Argument]) -> Vec<usize> {
    let slot_base = p.derives.len();
    let mut order = DependencyOrder::new(slot_base + p.slots.len());
    let rank = |order: &mut DependencyOrder, i, expr| {
        crate::code::Scan::default().walk(&p.code_at(expr), |step| {
            let source = step.args[0] as usize;
            match step.op {
                Opcode::LoadDerive => order.reads(i, source),
                Opcode::LoadSlot => order.reads(i, slot_base + source),
                _ => {}
            }
        });
    };
    let mut rest = inputs;
    for (i, row) in p.derives.iter().enumerate() {
        let n = rest.iter().take_while(|a| a.prop as usize == i).count();
        let (args, tail) = rest.split_at(n);
        rest = tail;
        if args.is_empty() {
            rank(&mut order, i, row.body);
        } else {
            args.iter().for_each(|a| rank(&mut order, i, a.expr));
        }
    }
    // The renderer initializes each frame's slots in declaration order.
    let mut last = vec![None; p.arms.len()];
    for (i, slot) in p.slots.iter().enumerate() {
        if let Some(arm) = slot.owner {
            let id = slot_base + i;
            rank(&mut order, id, slot.init);
            if let Some(prev) = last[arm.0 as usize].replace(id) {
                order.reads(id, prev);
            }
        }
    }
    order.resolvable()
}

/// Only products with a filter that calls a text function need its type check.
pub fn style_in_scope<const COMPONENTS: bool, const DISPLAY: bool>(
    scope: &mut DisplayScope<'_>,
    node: &exact_plan::NodesRow,
    binding: &BindingsRow,
) -> bool {
    use crate::{vocab::StyleId, BindingKey};
    if binding.is_style(StyleId::Filter) {
        inputs_in_scope::<COMPONENTS>(scope, node, binding)
            && crate::code::filter_choice::<COMPONENTS>(scope, node.arm, binding)
    } else {
        DISPLAY && display_in_scope::<COMPONENTS>(scope, node, binding)
    }
}

/// A display-only product has no filter condition reader.
pub fn display_in_scope<const COMPONENTS: bool>(
    scope: &mut DisplayScope<'_>,
    node: &exact_plan::NodesRow,
    binding: &BindingsRow,
) -> bool {
    binding.id == crate::vocab::StyleId::Display as u16
        && inputs_in_scope::<COMPONENTS>(scope, node, binding)
}

/// A binding reads in its node's frame. A derive reads in its own frame, even
/// when the node that uses it is deeper in the tree.
pub fn inputs_in_scope<const COMPONENTS: bool>(
    scope: &mut DisplayScope<'_>,
    node: &exact_plan::NodesRow,
    binding: &BindingsRow,
) -> bool {
    if !COMPONENTS && !scope.plan.component_defs.is_empty() {
        return false;
    }
    if scope.inputs.is_none() {
        scope.inputs = Some(scope.input_readiness::<COMPONENTS>());
    }
    scope.available::<COMPONENTS>(node.arm, binding.expr)
}

impl DisplayScope<'_> {
    pub(super) fn available<const COMPONENTS: bool>(
        &self,
        arm: Option<ArmsId>,
        expr: exact_plan::Code,
    ) -> bool {
        let inputs = self.inputs.as_ref().unwrap();
        !(COMPONENTS && arm.is_some_and(|a| inputs.blocked_arms.get(a.0 as usize) == Some(&true)))
            && self.reads::<COMPONENTS>(arm, expr, inputs) & UNAVAILABLE == 0
    }

    // A component prop has a placeholder body. Its type must hold in every
    // caller's frame, including callers that are not mounted at launch.
    pub(super) fn text_argument(
        &self,
        id: u32,
        mut accepts: impl FnMut(Option<ArmsId>, exact_plan::Code) -> bool,
    ) -> Option<TypesId> {
        let ty = self.plan.derives.get(id as usize)?.ty;
        let row = self.plan.type_(ty);
        let args = prop_args(&self.inputs.as_ref()?.arguments, id as usize);
        (row.kind == TypeKind::String
            && row.fields.is_empty()
            && !args.is_empty()
            && args.iter().all(|arg| accepts(arg.arm, arg.expr)))
        .then_some(ty)
    }

    fn reads<const COMPONENTS: bool>(
        &self,
        arm: Option<ArmsId>,
        expr: exact_plan::Code,
        inputs: &Inputs,
    ) -> Readiness {
        let p = self.plan;
        let mut ready = 0u8;
        let code = p.code_at(expr);
        let mut check_flow = false;
        crate::code::Scan::default().walk(&code, |step| {
            if ready & UNAVAILABLE != 0 {
                return;
            }
            let index = step.args[0] as usize;
            let owner = match step.op {
                Opcode::LoadSlot => {
                    let slot = &p.slots[index];
                    if slot.owner.is_some()
                        && inputs.ready[p.derives.len() + index] & UNAVAILABLE != 0
                    {
                        ready |= UNAVAILABLE;
                    }
                    ready |= u8::from(slot.late) * LATE;
                    slot.owner
                }
                Opcode::LoadDerive => {
                    ready |= inputs.ready[index];
                    p.derives[index].owner
                }
                Opcode::LoadItem | Opcode::LoadIndex | Opcode::LoadBound => {
                    if !guard_payload::<COMPONENTS>(
                        p,
                        COMPONENTS.then_some(&inputs.fills),
                        arm,
                        index,
                        step.op,
                    ) {
                        ready |= UNAVAILABLE;
                    }
                    return;
                }
                Opcode::LoadLocal
                | Opcode::BindLocal
                | Opcode::DropLocal
                | Opcode::Map
                | Opcode::Filter => {
                    check_flow = true;
                    return;
                }
                Opcode::Jump | Opcode::JumpIfNone | Opcode::JumpIfFalse => {
                    check_flow |= index == code.len();
                    return;
                }
                Opcode::LoadParam => {
                    ready |= UNAVAILABLE;
                    return;
                }
                _ => return,
            };
            if ready & UNAVAILABLE != 0 {
                return;
            }
            if let Some(owner) = owner {
                let visible = if COMPONENTS {
                    let derive = (step.op == Opcode::LoadDerive).then(|| inputs.ready[index]);
                    (derive.is_some() || !inputs.calls(owner).unframed)
                        && guard_frames::<true>(
                            p,
                            Some(&inputs.fills),
                            arm,
                            |id, _| id == owner,
                            |_, across_fill| {
                                !across_fill || !derive.is_some_and(|d| d & CALLER_ONLY != 0)
                            },
                        )
                } else {
                    p.frame_cut(arm, Some(owner)).is_some()
                };
                if !visible {
                    ready |= UNAVAILABLE;
                }
            }
        });
        if ready & UNAVAILABLE == 0 && check_flow && !crate::code::valid_guard_flow(&code) {
            ready |= UNAVAILABLE;
        }
        ready
    }

    fn input_readiness<const COMPONENTS: bool>(&self) -> Inputs {
        let p = self.plan;
        let mut inputs = Inputs::default();
        let ordered = if COMPONENTS && !p.component_defs.is_empty() {
            Some(caller_inputs(p, &mut inputs))
        } else if p.slots.iter().any(|s| s.owner.is_some()) {
            Some(input_order(p, &[]))
        } else {
            None
        };
        let slots = if ordered.is_some() { p.slots.len() } else { 0 };
        inputs.ready = vec![UNAVAILABLE; p.derives.len() + slots];
        let mut blocked = vec![false; if slots == 0 { 0 } else { p.arms.len() }];
        for &i in ordered.as_deref().unwrap_or(self.order) {
            let Some(row) = p.derives.get(i) else {
                if ordered.is_some() {
                    let slot = &p.slots[i - p.derives.len()];
                    if let Some(arm) = slot.owner {
                        let failed = &mut blocked[arm.0 as usize];
                        if *failed
                            || self.reads::<COMPONENTS>(slot.owner, slot.init, &inputs)
                                & UNAVAILABLE
                                != 0
                        {
                            *failed = true;
                            continue;
                        }
                    }
                    // A captured value no longer needs the initializer's frame.
                    inputs.ready[i] = 0;
                }
                continue;
            };
            if let Some(mut input) = prop_args(&inputs.arguments, i)
                .iter()
                .map(|arg| self.reads::<COMPONENTS>(arg.arm, arg.expr, &inputs))
                .reduce(|a, b| a | b)
            {
                // A fill reads the argument's value without entering its caller's frame.
                if input & CALLER_ONLY != 0 {
                    input = (input | LATE) & !CALLER_ONLY;
                }
                inputs.ready[i] = input;
                continue;
            }
            let mut input = self.reads::<COMPONENTS>(row.owner, row.body, &inputs);
            // Mount installs a direct alias without reading its late slot.
            if row.unsettled
                || input == 0
                || crate::direct(&p.code_at(row.body), Opcode::LoadSlot).is_some()
            {
                if COMPONENTS && row.owner.is_some_and(|id| inputs.calls(id).unframed) {
                    input |= CALLER_ONLY;
                }
                inputs.ready[i] = input;
            }
        }
        inputs
    }
}
