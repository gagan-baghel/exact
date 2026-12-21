//! Ordinary and panel renders share the same forest walk. Only the panel
//! link supplies a gate that can defer children until selection (LLP 1190 C4).
use super::{
    address, address_tag, only_site, push_decimal, single_node, Enclosing, Forest, Hook, Link,
    Occurrence, Rendered, ScopePath, Sole, SoleSite,
};
use crate::{Item, Run};
use alloc::borrow::Cow;
use alloc::{string::String, vec::Vec};
use exact_core::keyed::instances::{Context, Instances, LocalWrites};
use exact_core::keyed::schedule::{Group, Site};
use exact_core::keyed::tree::Node;
use exact_core_eval::{ReadSite, Scope, Trap};
use exact_plan::{NodesId, Opcode, Plan, RegionKind, Value};

/// How a node stands at a gate.
#[derive(Clone, Copy, PartialEq)]
pub enum Stand {
    /// No node of the gate's.
    Free,
    /// The gate's node, its children rendered.
    Open,
    /// The gate's node, its children held back.
    Held,
}

/// Whether a node's children render where it stands.
pub trait Gate {
    /// Ordinary rows can reuse a stored expression across adjacent fields.
    /// Panel renders account for each field separately.
    fn reuse_fields(&self) -> bool {
        false
    }

    /// A panel gate can collect the nested sites separately from the row's own sites.
    fn nested<T>(
        &mut self,
        keep: &mut dyn Sole,
        site: SoleSite,
        render: impl FnOnce(&mut dyn Sole, SoleSite) -> Result<T, Trap>,
    ) -> Result<T, Trap>
    where
        Self: Sized,
    {
        render(keep, site)
    }

    /// How the node declared `id` stands at `path`.
    fn holds(
        &mut self,
        id: u32,
        path: &str,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        live: &mut Instances<Value>,
    ) -> Stand;
}

pub(super) struct Ungated;
impl Gate for Ungated {
    fn reuse_fields(&self) -> bool {
        true
    }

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

/// The prefix includes the position of the site and its length-delimited key.
struct Arm {
    region: u32,
    branch: usize,
    prefix: String,
    subject_pc: usize,
}

struct Walk<'a, G> {
    forest: &'a Forest,
    p: &'a Plan,
    previous: &'a Instances<Value>,
    writes: &'a LocalWrites<Value>,
    live: &'a mut Instances<Value>,
    gate: &'a mut G,
    inside_panel: bool,
    first_branch: Option<usize>,
    row_region: Option<u32>,
}

/// A whole render, as [`Forest::render`], through `gate`.
pub fn render<G: Gate>(
    forest: &Forest,
    p: &Plan,
    scope: &mut dyn Scope,
    previous: &Instances<Value>,
    writes: &LocalWrites<Value>,
    gate: &mut G,
    hook: &mut Hook<'_>,
) -> Result<(Vec<Node<Value>>, Instances<Value>), Trap> {
    let (mut live, mut rows, mut run) = (Instances::default(), Vec::new(), Run::new(hook));
    let mut walk = Walk {
        forest,
        p,
        previous,
        writes,
        live: &mut live,
        gate,
        inside_panel: false,
        first_branch: None,
        row_region: None,
    };
    walk.append(
        (forest.tree.root, Cow::Borrowed(""), None),
        scope,
        &Context::default(),
        &mut rows,
        &mut run,
        ScopePath::default(),
    )?;
    Ok((rows, live))
}

/// One occurrence of the keyed region `region`, as [`Forest::occurrence`] renders it,
/// through `gate`. A nested row renders with the panel or component it belongs to.
pub fn occurrence<G: Gate>(
    forest: &Forest,
    row: &Occurrence<'_>,
    scope: &mut dyn Scope,
    live: &mut Instances<Value>,
    gate: &mut G,
    hook: &mut Hook<'_>,
) -> Result<Rendered, Trap> {
    let Occurrence {
        plan: p,
        at: (region, path, context),
        previous,
        writes,
        keyed,
        index,
    } = *row;
    let row_region = hook
        .as_deref_mut()
        .and_then(|h| h.row_style(region))
        .map(|_| region);
    let mut walk = Walk {
        forest,
        p,
        previous,
        writes,
        live,
        gate,
        inside_panel: false,
        first_branch: None,
        row_region,
    };
    let earlier = scope.reads().map(core::mem::take);
    let mut frame = Item {
        context: context.clone(),
        ..Item::row(scope, Some(region), &keyed.item, index)
    };
    let (mut rows, mut run) = (Vec::new(), Run::new(hook));
    let result = (|| {
        if let Some(keep) = run.hook.as_deref_mut() {
            keep.charge_outer(p, keyed.bytes)?;
        }
        let subject_pc = forest.region_exec(p, region)?.subject.return_pc();
        let at = Arm {
            region,
            branch: 0,
            prefix: address(path, &keyed.identity),
            subject_pc,
        };
        walk.arm(
            at,
            &mut frame,
            context,
            &mut rows,
            &mut run,
            ScopePath::default(),
            None,
        )
    })();
    let reads = crate::finish_reads(scope, earlier);
    result.map_err(|e| e.at(ReadSite::Region(region)))?;
    Ok(Rendered {
        first_else: walk.first_branch == Some(1),
        nodes: rows,
        reads,
        bytes: run.budget.0 + keyed.bytes,
    })
}

fn choice_wrappers(forest: &Forest, p: &Plan, group: Group) -> Option<[u32; 2]> {
    let Group::Arm(arm) = group else {
        return None;
    };
    let outer = &p.regions[p.arms[arm as usize].region.0 as usize];
    if outer.kind != RegionKind::Each || !forest.arm_slots(arm).is_empty() {
        return None;
    }
    let Site::Branch(i) = only_site(&forest.tree, group)? else {
        return None;
    };
    let r = &p.regions[i as usize];
    if r.kind != RegionKind::When || r.arms.len != 2 {
        return None;
    }
    let [a, b] = [r.arms.start, r.arms.start + 1];
    Some([
        single_node(forest, Group::Arm(a))?,
        single_node(forest, Group::Arm(b))?,
    ])
}

fn single_when_wrapper(forest: &Forest, p: &Plan, region: u32) -> Option<(usize, u32)> {
    let r = &p.regions[region as usize];
    if r.kind != RegionKind::When {
        return None;
    }
    let a0 = r.arms.start;
    let empty = |b: u32| b >= r.arms.len || forest.tree.children(Group::Arm(a0 + b)).is_empty();
    (0..r.arms.len).find_map(|b| {
        (empty(1 - b) && forest.arm_slots(a0 + b).is_empty())
            .then(|| single_node(forest, Group::Arm(a0 + b)).map(|id| (b as usize, id)))
            .flatten()
    })
}

impl<G: Gate> Walk<'_, G> {
    fn without_row<T>(&mut self, clear: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.row_region;
        if clear {
            self.row_region = None;
        }
        let out = f(self);
        self.row_region = saved;
        out
    }

    /// One branch of a region at `path`, keyed `key`, in its frame: the arm's state and
    /// its nodes, appended to `rows`.
    #[allow(clippy::too_many_arguments)]
    fn arm(
        &mut self,
        at: Arm,
        frame: &mut Item<'_>,
        context: &Context<Value>,
        rows: &mut Vec<Node<Value>>,
        run: &mut Run<'_, '_>,
        slots: ScopePath<'_>,
        split_node: Option<u32>,
    ) -> Result<(), Trap> {
        let (forest, p) = (self.forest, self.p);
        frame.track_owned = run.hook.as_deref().is_some_and(Sole::tracks_owned);
        let Some(arm) = p.regions[at.region as usize].arms.iter().nth(at.branch) else {
            return Ok(());
        };
        forest.check_arm(p, arm.0)?;
        let prefix = at.prefix;
        run.charge(p, prefix.len(), at.subject_pc)?;
        // Checks replay in the row frame. Even a stateless branch shifts item depth.
        let nested = self.row_region != Some(at.region) || !forest.arm_slots(arm.0).is_empty();
        self.without_row(nested, |this| {
            frame.context = if forest.scoped(arm.0 as usize) {
                this.live.enter_in(
                    this.previous,
                    this.writes,
                    context,
                    prefix.clone(),
                    frame.value.cloned(),
                    frame.index,
                    Some(at.region),
                    || forest.initialize_arm(arm.0, p, frame),
                )?
            } else {
                context.clone()
            };
            let context = frame.context.clone();
            // The enclosing frames are recorded only for a render that keeps nested regions.
            let link = run.hook.is_some().then(|| Link {
                frame: Enclosing {
                    region: at.region,
                    value: frame.value.cloned(),
                    index: frame.index,
                    context: context.clone(),
                    lazy: None,
                },
                up: slots.chain,
            });
            let next_slots = ScopePath {
                chain: link.as_ref(),
                ..slots
            };
            frame.forward_siblings |= split_node.is_some();
            this.append(
                (Group::Arm(arm.0), Cow::Owned(prefix), split_node),
                frame,
                &context,
                rows,
                run,
                next_slots,
            )
        })
    }

    fn node(
        &self,
        declaration: u32,
        path: String,
        scope: &mut dyn Scope,
        run: &mut Run<'_, '_>,
    ) -> Result<Node<Value>, Trap> {
        let (forest, p) = (self.forest, self.p);
        let reuse = self.gate.reuse_fields();
        let mut last_expr: Option<(exact_plan::Code, Value)> = None;
        forest.evaluate_node(p, declaration, path, |entry, steps| {
            let (field, bid) = (entry.field, entry.binding);
            let expr = p.binding(bid).expr;
            let text = field.unsets_on_refusal();
            if !text && reuse {
                if let Some((_, value)) = last_expr.as_ref().filter(|(e, _)| *e == expr) {
                    if let Some(keep) = run.hook.as_deref_mut() {
                        keep.charge_outer(p, value.text_len())
                            .map_err(|e| e.at(ReadSite::Binding(bid)))?;
                    }
                    return Ok(Some(value.clone()));
                }
            }
            let (value, pc) = match steps {
                Some(steps) => (
                    run.evaluate(steps, p, scope, self.row_region),
                    steps.return_pc(),
                ),
                None => (super::eval_literal(p, expr), expr.len as usize - 1),
            };
            let value = match value {
                Ok(v) if !text => exact_core_eval::one_nan(v),
                Ok(v) if v.is_str() => v,
                Err(e) if text && e.refused() => {
                    return Ok(None);
                }
                result => {
                    let err = result.err().unwrap_or(Trap::TypeMismatch {
                        pc,
                        op: Opcode::Return,
                    });
                    return Err(err.at(ReadSite::Binding(bid)));
                }
            };
            run.charge(p, value.text_len(), pc)
                .map_err(|e| e.at(ReadSite::Binding(bid)))?;
            if !text && reuse {
                last_expr = Some((expr, value.clone()));
            }
            Ok(Some(value))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_node(
        &mut self,
        id: u32,
        path: String,
        scope: &mut dyn Scope,
        context: &Context<Value>,
        rows: &mut Vec<Node<Value>>,
        run: &mut Run<'_, '_>,
        slots: ScopePath<'_>,
    ) -> Result<(), Trap> {
        let (forest, p) = (self.forest, self.p);
        if !p.node(NodesId(id)).handlers.is_empty() {
            self.live.bind(path.clone(), id, context);
        }
        run.charge(p, path.len(), 0)?;
        let mut node = self.node(id, path, scope, run)?;
        let stand = self
            .gate
            .holds(id, &node.row.key, self.previous, self.writes, self.live);
        let needs_parent = slots.call.is_some() || stand != Stand::Free || self.inside_panel;
        let group = Group::Node(id);
        let sole = run
            .hook
            .as_deref_mut()
            .and_then(|keep| super::sole(&forest.tree, p, group).map(|region| (region, keep)));
        match sole {
            _ if stand == Stand::Held => {}
            Some((region, keep)) if keep.keeps(p, region, needs_parent) => {
                let site = slots.site(region, node.row.key.clone(), context);
                let (children, bytes) = self.gate.nested(keep, site, |keep, site| {
                    keep.render(forest, site, p, scope, self.writes, self.live)
                })?;
                run.budget
                    .charge_pc(bytes, 0)
                    .map_err(|e| e.at(ReadSite::Region(region)))?;
                node.children = children;
            }
            _ => {
                let inside = self.inside_panel;
                self.inside_panel |= stand == Stand::Open;
                let res = self.without_row(stand != Stand::Free, |this| {
                    this.append(
                        (group, Cow::Borrowed(&node.row.key), None),
                        scope,
                        context,
                        &mut node.children,
                        run,
                        slots,
                    )
                });
                self.inside_panel = inside;
                res?;
            }
        }
        rows.push(node);
        Ok(())
    }

    fn append(
        &mut self,
        (at, mut prefix, wrapper): (Group, Cow<'_, str>, Option<u32>),
        scope: &mut dyn Scope,
        context: &Context<Value>,
        rows: &mut Vec<Node<Value>>,
        run: &mut Run<'_, '_>,
        slots: ScopePath<'_>,
    ) -> Result<(), Trap> {
        let (forest, p) = (self.forest, self.p);
        if let Some(id) = wrapper {
            prefix.to_mut().push_str("/0");
            return self.emit_node(id, prefix.into_owned(), scope, context, rows, run, slots);
        }
        let children = forest.tree.children(at);
        let available = !children.is_empty() && scope.siblings().is_some();
        let choice = available.then(|| choice_wrappers(forest, p, at)).flatten();
        let split = available && choice.is_none();
        for (position, &packed) in children.iter().enumerate() {
            // Only the final sibling can extend the arm address in place.
            let mut path = match &mut prefix {
                Cow::Owned(s) if position + 1 == children.len() => core::mem::take(s),
                s => {
                    let mut path = String::with_capacity(s.len() + 4);
                    path.push_str(s);
                    path
                }
            };
            path.push('/');
            push_decimal(&mut path, position);
            if split && run.reuse(scope, position, &path, rows.len(), false) {
                continue;
            }
            match packed.unpack() {
                Site::Node(id) => self.emit_node(id, path, scope, context, rows, run, slots)?,
                Site::Branch(i) => forest
                    .region_exec(p, i)
                    .and_then(|region| {
                        let subject_pc = region.subject.return_pc();
                        let split_rows = split && region.key.is_some();
                        let split_when = (split && region.key.is_none())
                            .then(|| single_when_wrapper(forest, p, i))
                            .flatten();
                        let mut guard = split_rows.then(|| forest.empty_guard(i, p)).flatten();
                        let spec = &p.regions[i as usize];
                        let group = Group::Arm(spec.arms.start);
                        let forward_choice = split_rows
                            && spec.arms.len == 1
                            && choice_wrappers(forest, p, group).is_some();
                        let is_when = spec.kind == RegionKind::When;
                        let watch_row = is_when.then_some(self.row_region).flatten();
                        region.visit(
                            p,
                            scope,
                            (i, &path, watch_row),
                            run,
                            |branch, prefix, frame, run| {
                                let row = frame.index.filter(|_| split_rows);
                                if let Some(index) = row {
                                    let unchanged = guard
                                        .as_mut()
                                        .is_some_and(|g| g.still_empty(p, frame, index));
                                    if run.reuse(frame.outer, index, &prefix, rows.len(), unchanged)
                                    {
                                        return Ok(());
                                    }
                                    self.first_branch = None;
                                    frame.forward_siblings = forward_choice;
                                } else {
                                    self.first_branch.get_or_insert(branch);
                                }
                                if choice.is_some() || split_when.is_some_and(|(b, _)| b != branch)
                                {
                                    if let Some((parts, _)) = frame.outer.siblings() {
                                        parts.enter_choice(&prefix);
                                    }
                                }
                                let at = Arm {
                                    region: i,
                                    branch,
                                    prefix,
                                    subject_pc,
                                };
                                let split_node = choice.map(|ids| ids[branch]).or_else(|| {
                                    split_when.and_then(|(b, id)| (b == branch).then_some(id))
                                });
                                self.arm(at, frame, context, rows, run, slots, split_node)?;
                                if let Some(index) = row {
                                    run.finish(
                                        frame.outer,
                                        index,
                                        rows.len(),
                                        self.first_branch == Some(1),
                                    );
                                }
                                Ok(())
                            },
                        )
                    })
                    .map_err(|e| e.at(ReadSite::Region(i)))?,
                Site::Use(id) => self.without_row(true, |this| {
                    let caller = run.caller(context, scope);
                    let mut call = forest.enter_component(
                        p,
                        (id, &path, slots),
                        caller,
                        this.previous,
                        this.writes,
                        this.live,
                        run,
                    )?;
                    let child = call.frame.context.clone();
                    let next_slots = ScopePath::enter(&call.link);
                    let wrapper = (split && call.can_split)
                        .then(|| single_node(forest, call.body))
                        .flatten();
                    call.frame.forward_siblings = wrapper.is_some();
                    let result = this.append(
                        (call.body, Cow::Owned(call.path), wrapper),
                        &mut call.frame,
                        &child,
                        rows,
                        run,
                        next_slots,
                    );
                    if let super::super::Props::Lazy { mut cache, .. } = call.frame.props {
                        cache.clear();
                        run.props = cache;
                    }
                    result
                })?,
                Site::Slot(slot_idx) => {
                    let sl = &p.component_slots[slot_idx as usize];
                    if let Some((context, fill_arm, caller_path)) =
                        slots.fill(sl.def.0, run.hook.as_deref())
                    {
                        forest.check_arm(p, fill_arm)?;
                        let slot_path = address_tag(&path, b's', slot_idx);
                        let mut caller = run.caller(context, scope);
                        self.without_row(true, |this| {
                            this.append(
                                (Group::Arm(fill_arm), Cow::Owned(slot_path), None),
                                &mut caller,
                                context,
                                rows,
                                run,
                                caller_path,
                            )
                        })?;
                    }
                }
            }
            if split {
                run.finish(scope, position, rows.len(), false);
            }
        }
        Ok(())
    }
}
