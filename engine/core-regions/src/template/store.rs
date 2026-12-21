//! Lazy, deduplicated lowering storage for [`super::Forest`].
use crate::mounted::{body_hash, FastMap};
use alloc::rc::Rc;
use alloc::{string::String, vec::Vec};
use exact_core::keyed::tree::{FieldEntry, FieldRun};
use exact_core_eval::{op, ResourcePart, Scope, Step, Trap};
use exact_plan::{BindingsId, Code, NodesId, Opcode, Plan, RegionKind, SlotsId, Value};

use super::components::ComponentScope;
use super::{Group, Lower, Site};

pub(super) const LITERAL_BODY: u32 = u32::MAX;

#[inline]
pub(super) fn mark_bit(bits: &mut Vec<u64>, len: usize, idx: usize) -> bool {
    if bits.is_empty() {
        bits.resize(len.div_ceil(64), 0u64);
    }
    let word = &mut bits[idx >> 6];
    let bit = 1u64 << (idx & 63);
    let fresh = (*word & bit) == 0;
    *word |= bit;
    fresh
}

/// Admission and lowering must reach the same nodes, including unmounted fills.
pub(super) fn check_bindings<E: From<&'static str>>(
    p: &Plan,
    tree: &super::Topology,
    scopes: &[ComponentScope],
    check_node: impl Fn(&exact_plan::NodesRow) -> Result<(), E>,
    mut check_field: impl FnMut(&exact_plan::BindingsRow) -> Result<(), E>,
) -> Result<(), E> {
    let (fact_count, fact_slot) = p.bindings.fact_slots();
    let use_facts = fact_count < p.bindings.len();
    let mut checked_facts: Vec<u64> = Vec::new();
    tree.visit_nodes_with_uses(
        |i| {
            let a = p.regions[i as usize].arms;
            a.start..a.start + a.len
        },
        |use_idx| {
            let u = &p.component_uses[use_idx as usize];
            (
                Some(p.component_def(u.def).arm.0),
                scopes[use_idx as usize].slot_arm.map(|a| a.0),
            )
        },
        || E::from("regions.depth"),
        |id| {
            let node = p.node(NodesId(id));
            check_node(&node)?;
            for b in node.bindings.iter() {
                if !use_facts || mark_bit(&mut checked_facts, fact_count, fact_slot(b)) {
                    check_field(&p.binding(b))?;
                }
            }
            Ok(())
        },
    )
}

impl super::Forest {
    pub(super) fn check_arm(&self, p: &Plan, arm: u32) -> Result<(), Trap> {
        if !self.checked(arm) {
            self.validate_bodies(p, Group::Arm(arm)).map_err(|_| {
                Trap::Constraint(
                    "regions.arm-bindings. Rebuild the plan and its evaluator together.",
                )
                .at(exact_core_eval::ReadSite::Region(
                    p.arms[arm as usize].region.0,
                ))
            })?;
        }
        Ok(())
    }

    /// The selector and key belong to the enclosing group. Stop at each choice
    /// and slot outlet until the renderer knows which arm or fill to enter.
    pub(super) fn validate_bodies(&self, p: &Plan, group: Group) -> Result<(), String> {
        let mut seen = exact_plan::code_pool::CodeInterner::new(p);
        let lower = self.bodies.borrow().lower;
        self.check_group(p, group, 0, &mut |code| {
            seen.get_or_try_insert(code, |bytes| {
                let steps = lower(bytes)?;
                if matches!(literal(bytes), Some((Opcode::Str, _))) && steps.len() != 2 {
                    return Err("regions.arm-bindings".into());
                }
                Ok(())
            })
        })
    }

    fn check_group(
        &self,
        p: &Plan,
        group: Group,
        depth: usize,
        check: &mut dyn FnMut(Code) -> Result<(), String>,
    ) -> Result<(), String> {
        if depth > 128 {
            return Err("regions.depth".into());
        }
        if let Group::Arm(id) = group {
            if self.checked(id) {
                return Ok(());
            }
            for &(_, slot) in self.arm_slots(id) {
                check(p.slot(slot).init)?;
            }
        }
        for child in self.tree.children(group) {
            match child.unpack() {
                Site::Node(id) => {
                    for id in p.node(NodesId(id)).bindings.iter() {
                        let binding = p.binding(id);
                        if !self.unread.is_some_and(|skip| skip(&binding)) {
                            check(binding.expr)?;
                        }
                    }
                    self.check_group(p, Group::Node(id), depth + 1, check)?;
                }
                Site::Branch(id) => {
                    let r = &p.regions[id as usize];
                    check(r.subject)?;
                    if r.kind == RegionKind::Each {
                        check(r.key)?;
                    }
                }
                Site::Use(id) => {
                    let call = &p.component_uses[id as usize];
                    for arg in call.args.iter() {
                        check(p.arg(arg).expr)?;
                    }
                    let def = p.component_def(call.def);
                    self.check_group(p, Group::Arm(def.arm.0), depth + 1, check)?;
                }
                Site::Slot(_) => {}
            }
        }
        if let Group::Arm(id) = group {
            self.arms.mark(id as usize, super::ArmFlags::CHECKED);
        }
        Ok(())
    }
}

/// Inspect the literal without allocating a value or a step vector.
#[inline]
pub(super) fn literal(bytes: &[u8]) -> Option<(Opcode, u64)> {
    const RET: u8 = Opcode::Return as u8;
    match *bytes {
        [op, a, b, c, d, RET] if op == Opcode::Str as u8 => {
            Some((Opcode::Str, u32::from_le_bytes([a, b, c, d]).into()))
        }
        [op, a, b, c, d, e, f, g, h, RET] if op == Opcode::Number as u8 => {
            Some((Opcode::Number, u64::from_le_bytes([a, b, c, d, e, f, g, h])))
        }
        [op, v, RET] if op == Opcode::Bool as u8 => Some((Opcode::Bool, v.into())),
        [op, RET] if op == Opcode::Unit as u8 => Some((Opcode::Unit, 0)),
        [op, RET] if op == Opcode::None as u8 => Some((Opcode::None, 0)),
        _ => None,
    }
}

#[inline]
pub(crate) fn eval_literal(p: &Plan, code: Code) -> Result<Value, Trap> {
    let bad = Trap::Malformed { pc: 0 };
    match literal(&p.code_at(code)) {
        Some((Opcode::Str, id)) => Ok(Value::str(p.strings.get(id as usize).ok_or(bad)?)),
        Some((Opcode::Number, bits)) => Ok(Value::Number(f64::from_bits(bits))),
        Some((Opcode::Bool, v)) => Ok(Value::Bool(v != 0)),
        Some((Opcode::Unit, _)) => Ok(Value::Unit),
        Some((Opcode::None, _)) => Ok(Value::Option(None)),
        _ => Err(bad),
    }
}

/// A single-load expression evaluated directly without allocating an evaluator stack.
#[derive(Clone, Copy)]
pub(crate) enum DirectOp {
    Item(u16),
    Index(u16),
    Bound(u16),
    Slot(u32),
    Derive(u32),
    Prop(u32),
    Resource(u32, ResourcePart),
}

impl DirectOp {
    fn len(self) -> usize {
        match self {
            Self::Item(_) | Self::Index(_) | Self::Bound(_) => 3,
            _ => 5,
        }
    }

    fn run(self, p: &Plan, scope: &mut dyn Scope, depth: usize) -> Result<Value, Trap> {
        match self {
            Self::Item(d) => scope.item(d, 0),
            Self::Index(d) => scope.index(d, 0),
            Self::Bound(d) => scope.bound(d, 0),
            Self::Slot(id) => {
                let slot = SlotsId(id);
                if depth != 0
                    && p.slot(slot)
                        .owner
                        .is_some_and(|a| scope.cut(Some(p.arm(a).region.0)).is_none())
                {
                    return Err(Trap::BadScope { pc: 0, depth: 0 });
                }
                scope.slot(slot, 0)
            }
            Self::Derive(id) => scope.derive(id, 0),
            Self::Prop(id) => op::direct_derive(p, scope, id, depth),
            Self::Resource(id, part) => scope.resource(id, part, 0),
        }
    }
}

fn direct_op(p: &Plan, bytes: &[u8]) -> Option<ExecBody> {
    use DirectOp::*;
    let (&wire, args) = bytes.strip_suffix(&[Opcode::Return as u8])?.split_first()?;
    let opcode = Opcode::from_wire(wire)?;
    let (args, field) = match args {
        [load @ .., op, a, b] if *op == Opcode::Field as u8 && matches!(load.len(), 2 | 4) => {
            (load, Some(u16::from_le_bytes([*a, *b])))
        }
        _ => (args, None),
    };
    let load = match (opcode, args) {
        (Opcode::LoadItem, [a, b]) => Item(u16::from_le_bytes([*a, *b])),
        (Opcode::LoadIndex, [a, b]) => Index(u16::from_le_bytes([*a, *b])),
        (Opcode::LoadBound, [a, b]) => Bound(u16::from_le_bytes([*a, *b])),
        (_, [a, b, c, d]) => {
            let id = u32::from_le_bytes([*a, *b, *c, *d]);
            match opcode {
                Opcode::LoadSlot if (id as usize) < p.slots.len() => Slot(id),
                Opcode::LoadDerive if !p.derives.get(id as usize)?.unsettled => Derive(id),
                Opcode::LoadDerive if p.component_prop(id).is_some() => Prop(id),
                _ if id as usize >= p.resources.len() => return None,
                Opcode::LoadResource => Resource(id, ResourcePart::Value),
                Opcode::PendingResource => Resource(id, ResourcePart::Pending),
                Opcode::FailedResource => Resource(id, ResourcePart::Failed),
                Opcode::CurrentResource => Resource(id, ResourcePart::Current),
                Opcode::HasMoreResource => Resource(id, ResourcePart::HasMore),
                Opcode::CappedResource => Resource(id, ResourcePart::Capped),
                Opcode::PendingMoreResource => Resource(id, ResourcePart::PendingMore),
                Opcode::FailedMoreResource => Resource(id, ResourcePart::FailedMore),
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(ExecBody::Direct(load, field))
}

/// An executable bytecode unit: a direct literal, a single-load fast path, or shared steps.
#[derive(Clone)]
pub(crate) enum ExecBody {
    Literal(Code),
    Direct(DirectOp, Option<u16>),
    Steps(Rc<[Step]>),
}

impl ExecBody {
    #[inline]
    pub(crate) fn return_pc(&self) -> usize {
        match self {
            Self::Literal(code) => code.len as usize - 1,
            Self::Direct(load, field) => load.len() + usize::from(field.is_some()) * 3,
            Self::Steps(s) => s.last().map_or(0, |st| st.pc),
        }
    }

    #[inline]
    pub(crate) fn run(&self, p: &Plan, scope: &mut dyn Scope) -> Result<Value, Trap> {
        self.run_at_depth(p, scope, 0)
    }

    pub(crate) fn run_at_depth(
        &self,
        p: &Plan,
        scope: &mut dyn Scope,
        depth: usize,
    ) -> Result<Value, Trap> {
        match self {
            Self::Literal(code) => eval_literal(p, *code),
            Self::Direct(load, None) => load.run(p, scope, depth),
            Self::Direct(load, Some(i)) => {
                op::record_field(&load.run(p, scope, depth)?, *i, load.len())
            }
            Self::Steps(s) => exact_core_eval::run_at_depth(s, p, scope, depth),
        }
    }

    #[inline]
    pub(crate) fn run_with(
        &self,
        scratch: &mut exact_core_eval::Scratch,
        p: &Plan,
        scope: &mut dyn Scope,
    ) -> Result<Value, Trap> {
        match self {
            Self::Steps(s) => scratch.run(s, p, scope),
            other => other.run(p, scope),
        }
    }
}

pub(super) struct StepArena {
    lower: Lower,
    bodies: Vec<(Code, ExecBody)>,
    by_span: FastMap<(u32, u32), u32>,
    by_hash: FastMap<u64, u32>,
}

impl StepArena {
    pub(super) fn new(lower: Lower) -> Self {
        Self {
            lower,
            bodies: Vec::new(),
            by_span: FastMap::new(),
            by_hash: FastMap::new(),
        }
    }

    pub(super) fn intern(&mut self, p: &Plan, code: Code) -> Result<u32, Trap> {
        let bytes = p.code_at(code);
        if literal(&bytes).is_some() {
            return Ok(LITERAL_BODY);
        }
        let key = (code.offset, code.len);
        if let Some(&id) = self.by_span.get(&key) {
            return Ok(id);
        }
        let hash = body_hash(&bytes);
        if let Some(&id) = self.by_hash.get(&hash) {
            if p.code_at(self.bodies[id as usize].0) == bytes {
                self.by_span.insert(key, id);
                return Ok(id);
            }
        }
        let entry = match direct_op(p, &bytes) {
            Some(body) => body,
            None => ExecBody::Steps(Rc::from(
                (self.lower)(&bytes).map_err(|_| Trap::Malformed { pc: 0 })?,
            )),
        };
        let id = self.bodies.len() as u32;
        self.bodies.push((code, entry));
        self.by_span.insert(key, id);
        self.by_hash.entry(hash).or_insert(id);
        Ok(id)
    }

    pub(super) fn entry(&self, id: u32) -> Option<&ExecBody> {
        self.bodies.get(id as usize).map(|(_, b)| b)
    }

    fn exec(&self, id: u32, code: Code) -> ExecBody {
        self.entry(id).cloned().unwrap_or(ExecBody::Literal(code))
    }

    pub(super) fn program(&mut self, p: &Plan, code: Code) -> Result<ExecBody, Trap> {
        let id = self.intern(p, code)?;
        Ok(self.exec(id, code))
    }
}

impl super::Forest {
    pub(super) fn arm_slots(&self, arm: u32) -> &[(u32, SlotsId)] {
        let start = self.initializers.partition_point(|&(a, _)| a < arm);
        let end = self.initializers.partition_point(|&(a, _)| a <= arm);
        &self.initializers[start..end]
    }

    pub(super) fn initial_slot(
        &self,
        slot: SlotsId,
        p: &Plan,
        scope: &mut dyn Scope,
    ) -> Result<Value, Trap> {
        let body = self.bodies.borrow_mut().program(p, p.slot(slot).init)?;
        let value = body.run(p, scope)?;
        let ty = p.slot(slot).ty;
        if !value.conforms(p, ty) {
            return Err(Trap::SlotValue {
                slot: slot.0 as usize,
                typed: value.typed(p, ty),
            });
        }
        Ok(value)
    }

    pub(super) fn ensure_node(&self, p: &Plan, id: u32) -> Result<FieldRun, Trap> {
        self.nodes.borrow_mut().resolve(
            id,
            |fields| (self.resolver)(p, id, fields).map_err(|_| Trap::Malformed { pc: 0 }),
            |b| self.bodies.borrow_mut().intern(p, p.binding(b).expr),
        )
    }

    pub(super) fn evaluate_node(
        &self,
        p: &Plan,
        id: u32,
        key: String,
        mut evaluate: impl FnMut(
            FieldEntry<BindingsId>,
            Option<&ExecBody>,
        ) -> Result<Option<Value>, Trap>,
    ) -> Result<exact_core::keyed::tree::Node<Value>, Trap> {
        let entry = self.ensure_node(p, id)?;
        let bodies = self.bodies.borrow();
        self.nodes
            .borrow()
            .evaluate(entry, id, key, |fe| evaluate(fe, bodies.entry(fe.body)))
    }

    pub(super) fn region_exec(&self, p: &Plan, region: u32) -> Result<crate::Region, Trap> {
        let r = &p.regions[region as usize];
        let mut regions = self.regions.borrow_mut();
        let entry = regions.get_or_try_insert(region, || {
            let mut bodies = self.bodies.borrow_mut();
            let subject = bodies.intern(p, r.subject)?;
            let key = (r.kind == RegionKind::Each)
                .then(|| bodies.intern(p, r.key))
                .transpose()?;
            Ok::<_, Trap>(crate::Region {
                subject,
                key,
                computed: !matches!(
                    bodies.entry(subject),
                    Some(ExecBody::Direct(
                        DirectOp::Slot(_) | DirectOp::Derive(_),
                        None
                    ))
                ),
            })
        })?;
        let bodies = self.bodies.borrow();
        Ok(crate::Region {
            subject: bodies.exec(entry.subject, r.subject),
            key: entry.key.map(|id| bodies.exec(id, r.key)),
            computed: entry.computed,
        })
    }
}

#[cfg(test)]
mod tests;
