use crate::display_scope::{guard_source, input_type, DisplayScope};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};
use exact_plan::{
    bytecode::instructions, ArmsId, BindingsRow, Opcode as Op, Plan, Stdlib, TypeKind as Kind,
    TypesId,
};

#[derive(Default)]
struct Checked<'a> {
    seen: BTreeSet<(bool, u32, usize)>,
    scope: Option<&'a DisplayScope<'a>>,
}

pub(crate) fn boolean_choice<const COMPONENTS: bool>(
    p: &Plan,
    arm: Option<ArmsId>,
    b: &BindingsRow,
) -> bool {
    result::<COMPONENTS, 0, false>(p, arm, b, None, &mut Checked::default(), 0, false)
        == Some(Kind::Bool)
}

pub(crate) fn filter_choice<const COMPONENTS: bool>(
    scope: &DisplayScope<'_>,
    arm: Option<ArmsId>,
    b: &BindingsRow,
) -> bool {
    let check = result::<COMPONENTS, { crate::GUARD_CALLS }, true>;
    let mut checked = Checked {
        scope: Some(scope),
        ..Default::default()
    };
    check(scope.plan, arm, b, None, &mut checked, 0, true) == Some(Kind::String)
}

#[cfg(not(exact_core_no_std))]
pub(crate) fn scalar_choice<const SELECT: u32>(
    p: &Plan,
    arm: Option<ArmsId>,
    b: &BindingsRow,
    calls: bool,
) -> bool {
    matches!(
        result::<true, SELECT, false>(p, arm, b, None, &mut Checked::default(), 0, calls),
        Some(Kind::Number | Kind::String)
    )
}

// The domain walk bounds the returned values. Check the stack on every path
// to a decision, including predicates and alternatives inside derives.
fn result<const COMPONENTS: bool, const SELECT: u32, const FILTER: bool>(
    plan: &Plan,
    arm: Option<ArmsId>,
    b: &BindingsRow,
    expected: Option<TypesId>,
    checked: &mut Checked<'_>,
    depth: usize,
    calls: bool,
) -> Option<Kind> {
    if depth == super::MAX_CHOICE_DEPTH {
        return None;
    }
    let rotation = crate::paint::rotates(b);
    // Local initializers and unsettled derives run in the mounted frame.
    // Root derives run before late root slots are ready.
    let mounted = FILTER && (expected.is_none() || arm.is_some());
    let scope = checked.scope;
    let check_body = result::<COMPONENTS, SELECT, FILTER>;
    let mut checked_input = |reader, op, id| {
        let ty = input_type::<COMPONENTS>(plan, reader, op, id, rotation, mounted)?;
        let slot = op == Op::LoadSlot;
        if slot && (!mounted || plan.slots[id as usize].owner.is_none()) {
            return Some(ty);
        }
        if checked.seen.insert((slot, id, depth)) {
            let (owner, expr) = if slot {
                let local = &plan.slots[id as usize];
                (local.owner, local.init)
            } else if let Some(expr) = super::domain::alternative_body(plan, id) {
                (plan.derives[id as usize].owner, expr)
            } else {
                if !COMPONENTS || !mounted {
                    return None;
                }
                return scope?.text_argument(id, |arm, expr| {
                    let arg = BindingsRow { expr, ..*b };
                    check_body(plan, arm, &arg, None, checked, depth + 1, calls)
                        == Some(Kind::String)
                });
            };
            let inner = BindingsRow { expr, ..*b };
            let row = plan.type_(ty);
            let kind = check_body(plan, owner, &inner, Some(ty), checked, depth + 1, calls)?;
            if kind != row.kind {
                return None;
            }
            if row.kind == Kind::String && !row.fields.is_empty() {
                super::binding_closed_values_with::<SELECT>(plan, &inner, true, |v| {
                    v.conforms(plan, ty).then_some(())
                })?;
            }
        }
        Some(ty)
    };
    let mut stack = Vec::new();
    let mut joins: BTreeMap<usize, (Vec<Kind>, u64)> = BTreeMap::new();
    // Short-circuit guards save their left Boolean until the deciding arm
    // uses or drops it. Both paths must return to the same local scope.
    let mut locals = 0u64;
    let mut falls_through = true;
    let mut ops = exact_plan::bytecode::instructions_of(plan.code_at(b.expr));
    while let Some(step) = ops.next() {
        let step = step.ok()?;
        let incoming = joins.remove(&step.pc);
        if !falls_through {
            (stack, locals) = incoming?;
            falls_through = true;
        } else if incoming.is_some_and(|(other, depth)| other != stack || depth != locals) {
            return None;
        }
        let arg = step.args[0];
        // A jump into Field could supply a different record on the stack.
        let mut field_kind = |row: &exact_plan::TypesRow| {
            let field = ops.next()?.ok()?;
            if field.op != Op::Field
                || joins.contains_key(&field.pc)
                || field.args[0] >= u64::from(row.fields.len)
            {
                return None;
            }
            let id = exact_plan::FieldsId(row.fields.start + field.args[0] as u32);
            Some(plan.type_(plan.field(id).ty).kind)
        };
        let kind = match step.op {
            Op::Bool => Kind::Bool,
            Op::Str => Kind::String,
            Op::Number if f64::from_bits(arg).is_finite() => Kind::Number,
            Op::LoadSlot | Op::LoadDerive => {
                let ty = checked_input(arm, step.op, arg as u32)?;
                let row = plan.type_(ty);
                if matches!(row.kind, Kind::List | Kind::Option) && Some(ty) != expected {
                    return None;
                }
                row.kind
            }
            Op::LoadResource if SELECT & super::VIEWPORT_GUARD != 0 && rotation => {
                let resource = plan.resources.get(arg as usize)?;
                let row = plan.type_(resource.ty);
                if plan.str(resource.source) != "exactViewport" || row.kind != Kind::Record {
                    return None;
                }
                field_kind(row)?
            }
            Op::LoadItem | Op::LoadBound | Op::LoadIndex => {
                let source = guard_source::<COMPONENTS>(plan, arm, arg, step.op)?;
                if FILTER && !scope?.available::<COMPONENTS>(source.arm, source.subject) {
                    return None;
                }
                let project = |item| {
                    let row = plan.type_(item);
                    if step.op == Op::LoadItem && row.kind == Kind::Record {
                        field_kind(row)
                    } else {
                        Some(row.kind)
                    }
                };
                frame_input(plan, source, step.op, &mut checked_input, project)?
            }
            Op::BindLocal if stack.pop()? == Kind::Bool => {
                locals += 1;
                continue;
            }
            Op::LoadLocal if arg < locals => Kind::Bool,
            Op::DropLocal => {
                locals = locals.checked_sub(1)?;
                continue;
            }
            Op::List | Op::Some | Op::None => {
                let ty = expected?;
                let row = plan.type_(ty);
                let count = match (step.op, row.kind) {
                    (Op::List, Kind::List) => arg,
                    (Op::Some, Kind::Option) => 1,
                    (Op::None, Kind::Option) => 0,
                    _ => return None,
                };
                let item = plan.type_(row.elem?);
                if stack.len() as u64 != count
                    || plan.list_length_violation(ty, stack.len()).is_some()
                    || !matches!(item.kind, Kind::Bool | Kind::Number | Kind::String)
                    || !item.fields.is_empty()
                    || stack.iter().any(|k| *k != item.kind)
                {
                    return None;
                }
                stack.clear();
                row.kind
            }
            Op::Call
                if SELECT & crate::GUARD_CALLS != 0 && calls && stack.pop()? == Kind::String =>
            {
                match super::guard_call(b, step.op, arg)? {
                    Stdlib::Trim => Kind::String,
                    Stdlib::IsEmpty => Kind::Bool,
                    _ => return None,
                }
            }
            Op::Neg if stack.last() == Some(&Kind::Number) => continue,
            Op::Not if stack.last() == Some(&Kind::Bool) => continue,
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let right = stack.pop()?;
                if stack.pop()? != right
                    || (right == Kind::Bool && !matches!(step.op, Op::Eq | Op::Ne))
                {
                    return None;
                }
                Kind::Bool
            }
            Op::JumpIfFalse | Op::Jump => {
                // A short-circuit expression on the right of a comparison
                // leaves its left operand on the stack across both jumps.
                falls_through = step.op == Op::JumpIfFalse;
                if falls_through && stack.pop()? != Kind::Bool {
                    return None;
                }
                if stack.len() > super::MAX_CHOICE_DEPTH
                    || joins
                        .insert(arg as usize, (stack.clone(), locals))
                        .is_some_and(|(other, depth)| other != stack || depth != locals)
                {
                    return None;
                }
                continue;
            }
            Op::Return => {
                return match stack.as_slice() {
                    [kind] if locals == 0 && joins.is_empty() && ops.next().is_none() => {
                        Some(*kind)
                    }
                    _ => None,
                };
            }
            _ => return None,
        };
        // A list or option can only be the subject's result, never an operand.
        match kind {
            Kind::Bool | Kind::Number | Kind::String => {}
            Kind::List | Kind::Option if stack.is_empty() && expected.is_some() => {}
            _ => return None,
        }
        stack.push(kind);
    }
    None
}

// Selection only needs to know what a successfully settled subject can publish.
// Admission also checks the subject body before trusting its declared type.
#[cfg(not(exact_core_no_std))]
pub(crate) fn frame_kind(p: &Plan, arm: Option<ArmsId>, op: Op, depth: u64) -> Option<Kind> {
    frame_input(
        p,
        guard_source::<true>(p, arm, depth, op)?,
        op,
        |owner, op, id| input_type::<true>(p, owner, op, id, false, false),
        |item| Some(p.type_(item).kind),
    )
}

fn frame_input(
    p: &Plan,
    source: &exact_plan::RegionsRow,
    op: Op,
    input: impl FnOnce(Option<ArmsId>, Op, u32) -> Option<TypesId>,
    project: impl FnOnce(TypesId) -> Option<Kind>,
) -> Option<Kind> {
    if op == Op::LoadIndex {
        return Some(Kind::Number);
    }
    let body = p.code_at(source.subject);
    for load in [Op::LoadSlot, Op::LoadDerive] {
        if let Some(id) = crate::direct(&body, load) {
            let row = p.type_(input(source.arm, load, id)?);
            return match (op, row.kind) {
                (Op::LoadItem, Kind::List) | (Op::LoadBound, Kind::Option) => project(row.elem?),
                _ => None,
            };
        }
    }
    let mut kind = None;
    let mut count = 0;
    let mut ops = instructions(&body);
    loop {
        let i = ops.next()?.ok()?;
        let next = match i.op {
            Op::Bool => Kind::Bool,
            Op::Str => Kind::String,
            Op::Number if f64::from_bits(i.args[0]).is_finite() => Kind::Number,
            Op::Neg if kind == Some(Kind::Number) => continue,
            Op::List if op == Op::LoadItem && count == i.args[0] => break,
            Op::Some if op == Op::LoadBound && count == 1 => break,
            _ => return None,
        };
        if kind.replace(next).is_some_and(|k| k != next) {
            return None;
        }
        count += 1;
    }
    (ops.next()?.ok()?.op == Op::Return && ops.next().is_none()).then_some(kind?)
}
