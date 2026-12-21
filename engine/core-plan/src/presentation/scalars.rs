//! Check the value reaching an open edge or stacking binding, including
//! assignments made after launch. Closed alternatives use the baked parser.
use crate::{code::external_slot, parse_scalar_open, BindingKey, Declaration};
use exact_plan::{
    bytecode::instructions_of, BindingsId, BindingsRow, Code, Opcode, Plan, SlotsId, Stdlib, StrId,
    TypeKind, Value,
};
use exact_schema::StyleId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
enum Form<'a> {
    Constant(f64),
    Natural,
    Integer,
    Number,
    IndexText(i32),
    Digits,
    IntegerText,
    NumberText,
    Literal(&'a str),
    IntegerList,
    NumberList,
    Accepted,
    Unknown,
}

use Form::*;

impl Form<'_> {
    fn numeric(self) -> bool {
        matches!(self, Constant(_) | Natural | Integer | Number)
    }

    fn integer(self) -> bool {
        matches!(self, Natural | Integer) || matches!(self, Constant(n) if n == f64::from(n as i32))
    }

    fn natural(self) -> bool {
        self == Natural || matches!(self, Constant(n) if n >= 0. && self.integer())
    }

    fn arithmetic(self, op: Opcode, rhs: Self) -> Self {
        use Opcode::{Add, Div, Mul, Rem, Sub};
        if let (Constant(a), Constant(b)) = (self, rhs) {
            return Constant(match op {
                Add => a + b,
                Sub => a - b,
                Mul => a * b,
                Div => a / b,
                Rem => a % b,
                _ => return Unknown,
            });
        }
        if op == Div && rhs == Constant(1.) {
            return self;
        }
        if op == Div || !self.integer() || !rhs.integer() {
            Number
        } else if self.natural() && rhs.natural() && op != Sub {
            Natural
        } else {
            Integer
        }
    }
}

struct Check<'p> {
    plan: &'p Plan,
    initial: bool,
    id: BindingsId,
    binding: &'p BindingsRow,
    slots: BTreeMap<SlotsId, Form<'p>>,
    derives: BTreeMap<u32, Form<'p>>,
}

/// The product reads these bindings through the scalar parser on every change.
pub fn accepts_open_scalar(plan: &Plan, id: BindingsId) -> bool {
    let binding = plan.binding(id);
    // Check the initial operands before joining the types of later writes.
    // Joining integer states alone can hide overflow in the first evaluation.
    [true, false].into_iter().all(|initial| {
        let mut check = Check {
            plan,
            initial,
            binding: &binding,
            id,
            slots: BTreeMap::new(),
            derives: BTreeMap::new(),
        };
        let form = check.result(binding.expr, None, 0);
        check.accepts(form)
    })
}

impl<'p> Check<'p> {
    fn accepts(&self, form: Form<'p>) -> bool {
        match form {
            Constant(n) => parse_scalar_open(self.plan, self.binding, &Value::Number(n)).is_some(),
            Natural | Integer | Accepted => true,
            Number => !self.binding.is_style(StyleId::ZIndex),
            IndexText(_) | Digits | IntegerText => self.binding.is_style(StyleId::ZIndex),
            Literal(s) => match parse_scalar_open(self.plan, self.binding, &Value::str(s)) {
                Some(Declaration::Set(value)) => value.edge_scalar().is_some(),
                Some(Declaration::Paint(_)) => true,
                _ => false,
            },
            _ => false,
        }
    }

    fn join(&self, a: Form<'p>, b: Form<'p>) -> Form<'p> {
        if a == b {
            a
        } else if a.natural() && b.natural() {
            Natural
        } else if a.integer() && b.integer() {
            Integer
        } else if a.numeric() && b.numeric() {
            Number
        } else if self.accepts(a) && self.accepts(b) {
            Accepted
        } else {
            Unknown
        }
    }

    fn slot(&mut self, id: SlotsId, depth: usize) -> Form<'p> {
        if let Some(&form) = self.slots.get(&id) {
            return form;
        }
        let p = self.plan;
        let slot = p.slot(id);
        if external_slot(p, id) {
            return if p.type_(slot.ty).kind == TypeKind::Number {
                Number
            } else {
                Unknown
            };
        }
        self.slots.insert(id, Unknown);
        let mut form = self.result(slot.init, None, depth);
        if self.initial {
            self.slots.insert(id, form);
            return form;
        }
        // A self-update can run repeatedly. For n = n / 2 the first
        // result can be integral even when a later one is fractional.
        let input = match form {
            v if v.natural() => Natural,
            v if v.integer() => Integer,
            Constant(_) => Number,
            v => v,
        };
        self.slots.insert(id, input);
        for action in p
            .actions
            .iter()
            .filter(|a| a.writes.iter().any(|w| p.write(w).slot == id))
        {
            let stored = self.result(action.body, Some(id), depth);
            form = self.join(form, stored);
        }
        if form == Unknown && p.type_(slot.ty).kind == TypeKind::Number {
            form = Number;
        }
        self.slots.insert(id, form);
        form
    }

    fn item(&mut self, level: u64, depth: usize) -> Option<Form<'p>> {
        let p = self.plan;
        let mut items = None;
        let id = self.id;
        for node in p
            .nodes
            .iter()
            .filter(|n| n.bindings.iter().any(|b| b == id))
        {
            let row =
                crate::display_scope::guard_source::<true>(p, node.arm, level, Opcode::LoadItem)?;
            let form = match self.result(row.subject, None, depth) {
                IntegerList => Integer,
                NumberList => Number,
                _ => return None,
            };
            items = Some(items.map_or(form, |a| self.join(a, form)));
        }
        items
    }

    fn concat(&self, left: Form<'p>, right: Form<'p>) -> Form<'p> {
        let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
        let width = !self.binding.is_style(StyleId::ZIndex);
        match (left, right) {
            (Literal(""), form) | (form, Literal("")) => form,
            (Literal(s), IndexText(n)) => format!("{s}{n}").parse().map_or(Unknown, IndexText),
            (IndexText(n), Literal(s)) => format!("{n}{s}").parse().map_or(Unknown, IndexText),
            (Literal(s), Digits) if digits(s) => Digits,
            (Literal(s), Digits) if s.strip_prefix(['-', '+']).is_some_and(digits) => IntegerText,
            (Literal(s), Digits) if s.strip_suffix('.').is_some_and(digits) => NumberText,
            (Digits | IntegerText | NumberText, Literal(s)) if width => {
                let Some(tail) = s.strip_suffix("px") else {
                    return Unknown;
                };
                if tail.is_empty()
                    || (left != NumberText
                        && (digits(tail) || tail.strip_prefix('.').is_some_and(digits)))
                {
                    Accepted
                } else {
                    Unknown
                }
            }
            (Digits | IntegerText, Literal(s)) if digits(s) => IntegerText,
            _ => Unknown,
        }
    }

    fn result(&mut self, code: Code, store: Option<SlotsId>, depth: usize) -> Form<'p> {
        if depth >= 32 {
            return Unknown;
        }
        self.scan(code, store, depth + 1).unwrap_or(Unknown)
    }

    fn scan(&mut self, code: Code, store: Option<SlotsId>, depth: usize) -> Option<Form<'p>> {
        use Opcode as Op;
        let p = self.plan;
        let mut stack = Vec::new();
        let mut locals = Vec::new();
        let mut joins = BTreeMap::new();
        let mut stored = None;
        for step in instructions_of(p.code_at(code)) {
            let step = step.ok()?;
            // A conditional leaves one result on each path. The jump past
            // the second arm saves the first result until they meet.
            if let Some(other) = joins.remove(&step.pc) {
                let form = self.join(other, stack.pop()?);
                stack.push(form);
            }
            let arg = step.args[0] as u32;
            let form = match step.op {
                Op::Return => break,
                Op::JumpIfFalse => {
                    stack.pop()?;
                    continue;
                }
                Op::Jump => {
                    let top = stack.pop()?;
                    joins
                        .entry(arg as usize)
                        .and_modify(|a| *a = self.join(*a, top))
                        .or_insert(top);
                    continue;
                }
                Op::StoreSlot => {
                    let top = stack.pop()?;
                    if store == Some(SlotsId(arg)) {
                        stored = Some(stored.map_or(top, |a| self.join(a, top)));
                    }
                    continue;
                }
                Op::BindLocal => {
                    locals.push(stack.pop()?);
                    continue;
                }
                Op::LoadLocal => *locals.get(arg as usize)?,
                Op::DropLocal => {
                    locals.pop()?;
                    continue;
                }
                Op::LoadSlot => self.slot(SlotsId(arg), depth),
                Op::LoadDerive => {
                    if let Some(&form) = self.derives.get(&arg) {
                        form
                    } else {
                        let body = p.derives.get(arg as usize)?.body;
                        let form = self.result(body, None, depth);
                        self.derives.insert(arg, form);
                        form
                    }
                }
                Op::LoadIndex => Natural,
                Op::LoadItem => self.item(step.args[0], depth).unwrap_or(Unknown),
                Op::List => {
                    let start = stack.len().checked_sub(arg as usize)?;
                    let values = &stack[start..];
                    let form = if values.iter().all(|v| v.integer()) {
                        IntegerList
                    } else if values.iter().all(|v| v.numeric()) {
                        NumberList
                    } else {
                        Unknown
                    };
                    stack.truncate(start);
                    form
                }
                Op::Number => Constant(step.number),
                Op::Str => Literal(p.str(StrId(arg))),
                Op::Neg => match stack.pop()? {
                    Constant(n) => Constant(-n),
                    Natural | Integer => Integer,
                    _ => Number,
                },
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem => {
                    let right = stack.pop()?;
                    stack.pop()?.arithmetic(step.op, right)
                }
                Op::Call => {
                    let call = Stdlib::from_wire(arg as u8)?;
                    let start = stack.len().checked_sub(call.arity())?;
                    let args = &stack[start..];
                    let form = match call {
                        Stdlib::ToString => match args[0] {
                            v if v.numeric() && !self.accepts(v) => Unknown,
                            Constant(n) if self.binding.is_style(StyleId::ZIndex) => {
                                IndexText(n as i32)
                            }
                            v if v.natural() => Digits,
                            v if v.integer() => IntegerText,
                            v if v.numeric() => NumberText,
                            form => form,
                        },
                        Stdlib::Floor => match args[0] {
                            Constant(n) => Constant(n.floor()),
                            _ => Integer,
                        },
                        Stdlib::Length => Natural,
                        Stdlib::Min | Stdlib::Max if args.iter().all(|v| v.integer()) => Integer,
                        Stdlib::Min | Stdlib::Max => Number,
                        _ => Unknown,
                    };
                    stack.truncate(start);
                    form
                }
                Op::Concat => {
                    let right = stack.pop()?;
                    self.concat(stack.pop()?, right)
                }
                Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                    stack.pop()?;
                    stack.pop()?;
                    Unknown
                }
                Op::Not | Op::Field => {
                    stack.pop()?;
                    Unknown
                }
                Op::Bool | Op::LoadBound | Op::LoadResource | Op::LoadParam => Unknown,
                _ => return None,
            };
            stack.push(form);
        }
        if store.is_some() {
            stored
        } else {
            stack.pop()
        }
    }
}
