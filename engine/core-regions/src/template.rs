//! Document-ordered nodes and regions in the lexical frame that owns them.
use super::Budget;
use alloc::rc::Rc;
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use core::cell::{Cell, RefCell};
use exact_core::keyed::{
    instances::{Context, Instances, LocalWrites},
    schedule::{Group, Place, Site, Topology},
    tree::{Declarations, Node, Paged, Sparse},
};
use exact_core::{layout_seam::LayoutKind, scene_delta::Field};
use exact_core_eval::{ReadSite, Scope, Step, Trap};
use exact_plan::{BindingsId, NodesId, Opcode, Plan, RegionKind, SlotsId, Value};

mod components;
mod leaves;
mod store;
pub use components::{component_fills, component_scopes, Call, ComponentScope};
pub use leaves::{LeafBinding, LeafBindingPlan};
pub(crate) use store::{eval_literal, ExecBody};

type Body = Vec<Step>;
type NodeResolver =
    Box<dyn Fn(&Plan, u32, &mut Vec<(Field, BindingsId)>) -> Result<LayoutKind, &'static str>>;
pub struct Template {
    tree: Topology,
    scopes: Vec<ComponentScope>,
    unread: Option<fn(&exact_plan::BindingsRow) -> bool>,
    resolver: NodeResolver,
}
pub type Render = fn(
    &Forest,
    &Plan,
    &mut dyn Scope,
    &Instances<Value>,
    &LocalWrites<Value>,
) -> Result<(Vec<Node<Value>>, Instances<Value>), Trap>;

pub struct Forest {
    tree: Topology,
    root_rows_region: Option<u32>,
    resolver: NodeResolver,
    bodies: RefCell<store::StepArena>,
    nodes: RefCell<Declarations<BindingsId>>,
    regions: RefCell<Sparse<crate::Region<u32>>>,
    scopes: Vec<u32>,
    calls: RefCell<Sparse<Rc<Call>>>,
    initializers: Vec<(u32, SlotsId)>,
    arms: ArmFlags,
    unread: Option<fn(&exact_plan::BindingsRow) -> bool>,
}

// Two bits per arm. A small forest keeps both sets in the first word.
struct ArmFlags {
    first: Cell<u64>,
    rest: Box<[Cell<u64>]>,
}

impl ArmFlags {
    const SCOPED: u64 = 1;
    const CHECKED: u64 = 2;

    fn word(&self, arm: usize) -> &Cell<u64> {
        match arm / 32 {
            0 => &self.first,
            i => &self.rest[i - 1],
        }
    }

    fn has(&self, arm: usize, flag: u64) -> bool {
        self.word(arm).get() & (flag << (2 * (arm % 32))) != 0
    }

    fn mark(&self, arm: usize, flag: u64) -> bool {
        let word = self.word(arm);
        let mask = flag << (2 * (arm % 32));
        word.replace(word.get() | mask) & mask == 0
    }
}

type Lower = fn(&[u8]) -> Result<Body, String>;
/// An occurrence of a keyed region: its identity among the region's keys, its item, the
/// bytes its key charges to the render's budget, and whether its key read nothing but its
/// item and index.
#[derive(Clone)]
pub struct Keyed {
    pub identity: String,
    pub key: Value,
    pub item: Value,
    pub bytes: usize,
    pub own: bool,
}

/// The inputs shared by each link that renders one keyed row.
pub struct Occurrence<'a> {
    pub plan: &'a Plan,
    pub at: (u32, &'a str, &'a Context<Value>),
    pub previous: &'a Instances<Value>,
    pub writes: &'a LocalWrites<Value>,
    pub keyed: &'a Keyed,
    pub index: usize,
}

/// What an earlier render kept of a keyed region's occurrences, by index.
pub trait Kept {
    /// The identity kept at `index`, when it was given the same `key`.
    fn identity(&self, index: usize, key: &Value) -> Option<String>;
    /// The bytes of the key kept at `index`, when `item` is the item kept there, one
    /// allocation, under a key that read nothing but its item and index: that key and its
    /// identity stand without running it.
    fn stands(&self, index: usize, item: &Value) -> Option<usize>;
    /// The identity kept at `index`, which an earlier answer named.
    fn at(&self, index: usize) -> &str;
    /// Distinct kept rows suitable for structural matching. An append
    /// preserves every position, including for bodies that read the index.
    fn unique_len(&self, _appending: bool) -> Option<usize> {
        None
    }
    /// The old index of `identity` among the kept occurrences, if present.
    fn identity_index(&self, _: &str) -> Option<usize> {
        None
    }
}
/// No earlier render: every key runs.
pub struct Fresh;
impl Kept for Fresh {
    fn identity(&self, _: usize, _: &Value) -> Option<String> {
        None
    }
    fn stands(&self, _: usize, _: &Value) -> Option<usize> {
        None
    }
    fn at(&self, _: usize) -> &str {
        unreachable!("a fresh render names no kept identity")
    }
}

/// A keyed region's occurrences: `len` items, and each whose key ran, by index; every
/// other index holds the occurrence kept there, whose key and identity stand. When `runs`
/// is `Some`, each `(old_start, new_start, count)` names a contiguous run of surviving
/// occurrences whose keys depend only on their items.
pub struct Occurrences {
    pub len: usize,
    pub keyed: Vec<(usize, Keyed)>,
    pub runs: Option<Vec<(usize, usize, usize)>>,
}
/// A fill restores the caller's bindings and the enclosing items a list
/// window will replay when it scrolls (LLP 1243.002 D2).
struct SlotLink<'a> {
    def: u32,
    use_id: exact_plan::ComponentUsesId,
    slot_arm: Option<u32>,
    context: &'a Context<Value>,
    caller: ScopePath<'a>,
}

struct ComponentCall<'a> {
    body: Group,
    path: String,
    frame: super::ComponentFrame<'a>,
    link: ComponentLink<'a>,
    can_split: bool,
}

struct ComponentLink<'a> {
    frame: Link<'a>,
    call: Option<SlotLink<'a>>,
}

#[derive(Clone, Copy, Default)]
struct ScopePath<'a> {
    chain: Option<&'a Link<'a>>,
    call: Option<&'a SlotLink<'a>>,
}

impl<'a> ScopePath<'a> {
    fn enter(link: &'a ComponentLink<'a>) -> Self {
        Self {
            chain: Some(&link.frame),
            call: link.call.as_ref(),
        }
    }

    fn fill(self, def: u32, hook: Option<&dyn Sole>) -> Option<(&'a Context<Value>, u32, Self)> {
        let link = core::iter::successors(self.call, |link| link.caller.call)
            .find(|link| link.def == def)?;
        let arm = link.slot_arm?;
        if let Some(hook) = hook {
            hook.entered_fill();
        }
        Some((link.context, arm, link.caller))
    }

    fn site(self, region: u32, node: String, context: &Context<Value>) -> SoleSite {
        let mut frames = Vec::new();
        for link in core::iter::successors(self.chain, |link| link.up) {
            frames.push(link.frame.clone());
        }
        frames.reverse();
        SoleSite {
            region,
            path: format!("{node}/0"),
            node,
            frames,
            context: context.clone(),
            call: self.call.map(|link| link.use_id),
        }
    }
}

/// Restores a caller's [`Context`] while delegating global/root reads to `base` when rendering
/// a `slot` fill inside a framed component body (`LLP 1243.002` D1/D2).
pub(crate) struct CallerScope<'a> {
    pub(crate) context: &'a Context<Value>,
    pub(crate) base: &'a mut dyn Scope,
    pub(crate) track_owned: bool,
}

impl Scope for CallerScope<'_> {
    fn component_prop(
        &mut self,
        plan: &Plan,
        derive: u32,
        pc: usize,
        depth: usize,
    ) -> Result<Option<Value>, Trap> {
        if let Some(v) = self.context.component_prop(derive) {
            return Ok(Some(v.clone()));
        }
        self.base.component_prop(plan, derive, pc, depth)
    }
    fn slot(&mut self, id: SlotsId, pc: usize) -> Result<Value, Trap> {
        super::read_slot(self.context, self.base, self.track_owned, id, pc)
    }
    crate::forward_reads!(base);
    fn cut(&self, region: Option<u32>) -> Option<u16> {
        self.context.cut(region)
    }
    fn bound(&self, depth: u16, pc: usize) -> Result<Value, Trap> {
        self.context
            .bound(depth)
            .cloned()
            .ok_or(Trap::BadScope { pc, depth })
    }
    fn item(&self, depth: u16, pc: usize) -> Result<Value, Trap> {
        self.context
            .item(depth)
            .map(|(v, _)| v.clone())
            .ok_or(Trap::BadScope { pc, depth })
    }
    fn index(&self, depth: u16, pc: usize) -> Result<Value, Trap> {
        self.context
            .item(depth)
            .map(|(_, i)| Value::Number(i as f64))
            .ok_or(Trap::BadScope { pc, depth })
    }
}

/// The frame of an enclosing arm: its region, item, index and lexical context.
#[derive(Clone)]
pub struct Enclosing {
    pub region: u32,
    pub value: Option<Value>,
    pub index: Option<usize>,
    pub context: Context<Value>,
    /// A lazy argument runs only when a re-entered row reads the prop.
    pub lazy: Option<Rc<Call>>,
}
/// The enclosing frames as a render descends, innermost first.
pub struct Link<'a> {
    frame: Enclosing,
    up: Option<&'a Link<'a>>,
}
/// A keyed region that is a node's only content, met inside an occurrence: its region,
/// the path of its site, its enclosing frames from the outermost, and its context.
#[derive(Clone)]
pub struct SoleSite {
    pub region: u32,
    pub node: String,
    pub path: String,
    pub frames: Vec<Enclosing>,
    pub context: Context<Value>,
    pub call: Option<exact_plan::ComponentUsesId>,
}

impl SoleSite {
    pub fn root(region: u32) -> Self {
        Self {
            region,
            path: "/0".into(),
            node: String::new(),
            frames: Vec::new(),
            context: Context::default(),
            call: None,
        }
    }

    pub fn literal_argument(&self, p: &Plan, derive: u32) -> bool {
        let Some(id) = self.call else { return false };
        let caller = p.component_use(id);
        derive
            .checked_sub(p.component_def(caller.def).props.start)
            .and_then(|i| caller.args.iter().nth(i as usize))
            .is_some_and(|arg| store::literal(&p.code_at(p.arg(arg).expr)).is_some())
    }
}
/// Renders a keyed region that is a node's only content, so that its caller can keep it:
/// the node's children and the bytes they charge.
pub trait Sole {
    /// A window has its own renderer. Ordinary rows stay with a parent
    /// that supplies a panel gate or a component scope.
    fn keeps(&self, plan: &Plan, region: u32, needs_parent: bool) -> bool;
    fn tracks_owned(&self) -> bool;
    /// A window can check bindings that read cells in the row frame before rendering its children.
    fn row_style(&mut self, _region: u32) -> Option<&mut Option<RowStyle>> {
        None
    }
    /// A window row can read an enclosing item directly through the fill's caller.
    fn entered_fill(&self);
    fn keeps_window(&self, region: u32) -> bool;
    fn begin(&mut self);

    /// Charge the enclosing traversal before it evaluates the next site.
    fn charge_outer(&mut self, p: &Plan, bytes: usize) -> Result<(), Trap>;
    fn release_outer(&mut self, bytes: usize);
    fn outer_bytes(&self) -> usize {
        0
    }
    fn retain(&mut self, _path: &str, _outer: usize) -> bool {
        false
    }
    fn panel_facts(&mut self, facts: Box<dyn core::any::Any>);
    fn collects_panel_facts(&self) -> bool;
    /// The panel facts of the rows of the window at the node `node`, as this render leaves
    /// them; none where the hook keeps no windows.
    fn window_facts(&self, _node: &str) -> Option<Vec<&dyn core::any::Any>> {
        None
    }
    fn selects_panels(&self) -> bool;
    fn render(
        &mut self,
        forest: &Forest,
        site: SoleSite,
        p: &Plan,
        scope: &mut dyn Scope,
        writes: &LocalWrites<Value>,
        live: &mut Instances<Value>,
    ) -> Result<(Vec<Node<Value>>, usize), Trap>;
}
pub type Hook<'h> = Option<&'h mut dyn Sole>;

/// Run `f` in the scope `frames` enclose, outermost first, over `scope`.
pub fn within<T>(
    frames: &[Enclosing],
    scope: &mut dyn Scope,
    f: impl FnOnce(&mut dyn Scope) -> T,
) -> T {
    match frames.split_first() {
        None => f(scope),
        Some((e, rest)) => {
            if let Some(call) = &e.lazy {
                let mut frame =
                    call.frame(e.region, &e.context, scope, false, None, &mut Vec::new());
                return within(rest, &mut frame, f);
            }
            let mut item = super::Item {
                index: e.index,
                context: e.context.clone(),
                ..super::Item::branch(scope, Some(e.region), e.value.as_ref())
            };
            within(rest, &mut item, f)
        }
    }
}

/// Inputs supplied by a window's caller outside the ordinary cell subscriptions.
pub enum WindowRead {
    Prop(u32),
    Enclosing,
}

/// Observe reads that cross the window boundary without adding a lexical frame.
pub fn window_inputs<T>(
    context: &Context<Value>,
    scope: &mut dyn Scope,
    record: &dyn Fn(WindowRead),
    f: impl FnOnce(&mut dyn Scope) -> T,
) -> T {
    f(&mut super::Item::inputs(context, scope, Some(record)))
}

/// The frame address of the occurrence keyed `key` of the region at `path`: the path, the
/// key's length and the key, with a colon after each of the first two.
pub fn address(path: &str, key: &str) -> String {
    let mut out = String::with_capacity(path.len() + key.len() + 8);
    out.push_str(path);
    out.push(':');
    push_decimal(&mut out, key.len());
    out.push(':');
    out.push_str(key);
    out
}

/// Frame address for a single ASCII tag followed by a decimal index (e.g. `u12` or `s0`).
pub(super) fn address_tag(path: &str, tag: u8, id: u32) -> String {
    let mut buf = [0u8; 21];
    let at = decimal_digits(&mut buf, u64::from(id)) - 1;
    buf[at] = tag;
    address(path, core::str::from_utf8(&buf[at..]).unwrap())
}

/// Enclosing identities in order. An identity may contain path delimiters.
pub fn occurrences(mut address: &str) -> impl Iterator<Item = &str> {
    core::iter::from_fn(move || {
        while let Some(position) = address.strip_prefix('/') {
            let digits = position.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                return None;
            }
            address = &position[digits..];
        }
        let (length, rest) = address.strip_prefix(':')?.split_once(':')?;
        let len = length.parse::<usize>().ok()?;
        let identity = rest.get(..len)?;
        address = &rest[len..];
        Some(identity)
    })
}

fn decimal_digits(buf: &mut [u8; 21], mut n: u64) -> usize {
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return at;
        }
    }
}

/// `n` in decimal, appended to `out`.
fn push_decimal(out: &mut String, n: usize) {
    push_u64(out, n as u64);
}

pub(super) fn push_u64(out: &mut String, n: u64) {
    let mut buf = [0u8; 21];
    let at = decimal_digits(&mut buf, n);
    out.push_str(core::str::from_utf8(&buf[at..]).unwrap());
}

/// Reactive bindings and conditions of a window row, before theme resolution.
#[derive(Default)]
pub struct RowStyle {
    pub(super) checks: Vec<(ExecBody, Value)>,
    pub reads: alloc::collections::BTreeSet<usize>,
}

impl RowStyle {
    /// A different branch may return the same value but read different cells.
    pub fn unchanged(
        &self,
        p: &Plan,
        scope: &mut dyn Scope,
        scratch: &mut exact_core_eval::Scratch,
        site: &SoleSite,
        item: &Value,
        index: usize,
    ) -> bool {
        let Some(reads) = scope.reads() else {
            return false;
        };
        let earlier = core::mem::take(reads);
        let mut frame = super::Item {
            context: site.context.clone(),
            track_owned: true,
            ..super::Item::row(scope, Some(site.region), item, index)
        };
        let matched = self.checks.iter().all(|(steps, expected)| {
            steps
                .run_with(scratch, p, &mut frame)
                .is_ok_and(|v| exact_core_eval::equivalent(expected, &v))
        });
        let reads = scope.reads().unwrap();
        let same = matched && *reads == self.reads;
        *reads = earlier;
        same
    }
}

/// One occurrence rendered on its own.
pub struct Rendered {
    /// Only meaningful for a wrapper with a single conditional child.
    pub first_else: bool,
    pub nodes: Vec<Node<Value>>,
    pub reads: alloc::collections::BTreeSet<usize>,
    pub bytes: usize,
}
/// The single keyed collection occupies this interval among its parent's children.
/// Synthetic `component_defs` carrier regions are excluded, while static `component_uses`
/// (`u.arm.is_none()`) enter the common interval so component-only and mixed plans mount
/// through the same keyed forest (`LLP 1243.002` D2).
pub fn interval(p: &Plan) -> Option<exact_core::keyed::schedule::Interval<NodesId>> {
    outer_interval(p, &p.component_regions())
}

fn outer_interval(
    p: &Plan,
    skip: &[bool],
) -> Option<exact_core::keyed::schedule::Interval<NodesId>> {
    let regions = p
        .regions
        .iter()
        .enumerate()
        .filter(|(i, r)| r.arm.is_none() && !skip[*i])
        .map(|(_, r)| (r.parent, r.order));
    let uses = p
        .component_uses
        .iter()
        .filter(|u| u.arm.is_none())
        .map(|u| (u.parent, u.order));
    exact_core::keyed::schedule::Interval::common(regions.chain(uses), |id| {
        let n = p.node(id);
        (n.parent, n.order)
    })
}

/// The layout parent of a declaration. An arm root contributes children
/// directly to the enclosing region's parent. For a node inside a compiled-once
/// component def carrier arm, returns the parent of the first use site (or `None`).
pub fn layout_parent(p: &Plan, n: &exact_plan::NodesRow) -> Option<NodesId> {
    p.layout_parent(n)
}

fn build_topology(
    p: &Plan,
    scopes: &[ComponentScope],
    root_kind: impl FnOnce(&exact_plan::NodesRow) -> Option<LayoutKind>,
) -> Result<Topology, &'static str> {
    if scopes.len() != p.component_uses.len() {
        return Err("components.unlinked");
    }
    let skip_regions = p.component_regions();
    let span = outer_interval(p, &skip_regions)
        .ok_or("regions.container")?
        .map(|id| id.0);
    let root = p.node(NodesId(span.parent));
    if root.arm.is_some()
        || root_kind(&root).is_none_or(|k| k.is_leaf() || k == LayoutKind::Metadata)
    {
        return Err("regions.container");
    }
    let place = |arm: Option<exact_plan::ArmsId>, parent: Option<NodesId>, order: u32| Place {
        arm: arm.map(|id| id.0),
        parent: parent.map(|id| id.0),
        order,
    };
    let tree = Topology::from_places(
        span,
        p.arms.len(),
        (0..p.nodes.len()).map(|i| {
            let n = p.node(NodesId(i as u32));
            place(n.arm, n.parent, n.order)
        }),
        |id| p.node(NodesId(id)).arm.map(|a| a.0),
        p.regions.iter().map(|r| place(r.arm, r.parent, r.order)),
        p.component_uses
            .iter()
            .map(|u| place(u.arm, u.parent, u.order)),
        p.component_slots
            .iter()
            .map(|s| place(s.arm, s.parent, s.order)),
        &skip_regions,
        |site| match site {
            Site::Branch(i) => p.regions[i as usize].order,
            Site::Use(i) => p.component_uses[i as usize].order,
            Site::Slot(i) => p.component_slots[i as usize].order,
            Site::Node(i) => p.node(NodesId(i)).order,
        },
    )?;
    if p.regions.iter().enumerate().any(|(i, r)| {
        !skip_regions[i]
            && !matches!(
                (r.kind, r.arms.len),
                (RegionKind::When, 1 | 2) | (RegionKind::Match, 2) | (RegionKind::Each, 1)
            )
    }) {
        return Err("regions.arm-shape");
    }
    Ok(tree)
}

impl Template {
    /// Validate every reachable arm node and binding during plan admission without
    /// allocating retained declarations.
    pub fn check(
        p: &Plan,
        scopes: Vec<ComponentScope>,
        kind: impl Fn(&exact_plan::NodesRow) -> Option<LayoutKind>,
        field: impl Fn(&exact_plan::BindingsRow) -> Result<Option<Field>, &'static str>,
    ) -> Result<(), &'static str> {
        let tree = build_topology(p, &scopes, &kind)?;
        store::check_bindings(
            p,
            &tree,
            &scopes,
            |node| kind(node).map(drop).ok_or("regions.arm-shape"),
            |binding| field(binding).map(drop),
        )
    }

    /// Resolve node declarations and expressions on first mount.
    pub fn declared(
        p: &Plan,
        scopes: Vec<ComponentScope>,
        unread: Option<fn(&exact_plan::BindingsRow) -> bool>,
        kind: impl Fn(&Plan, &exact_plan::NodesRow) -> Option<LayoutKind> + 'static,
        field: impl Fn(&Plan, &exact_plan::BindingsRow) -> Result<Option<Field>, &'static str> + 'static,
    ) -> Result<Self, &'static str> {
        let tree = build_topology(p, &scopes, |root| kind(p, root))?;
        let field_cache = RefCell::new(Paged::new(None));
        let resolver: NodeResolver = Box::new(move |p, id, fields| {
            let n = p.node(NodesId(id));
            let k = kind(p, &n).ok_or("regions.arm-shape")?;
            let (fact_count, fact_slot) = p.bindings.fact_slots();
            let mut cache = field_cache.borrow_mut();
            for b in n.bindings.iter() {
                let read = || field(p, &p.binding(b));
                let resolved = if fact_count < p.bindings.len() {
                    cache.get_or_try_insert(fact_slot(b) as u32, read)?
                } else {
                    read()?
                };
                if let Some(f) = resolved {
                    f.push_binding(fields, (f, b));
                }
            }
            Ok(k)
        });
        Ok(Self {
            tree,
            scopes,
            unread,
            resolver,
        })
    }

    pub fn lower_forest(self, p: &Plan, lower: Lower) -> Result<Forest, String> {
        let root_rows_region = sole(&self.tree, p, self.tree.root);
        let mut initializers: Vec<(u32, SlotsId)> = p
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((s.owner?.0, SlotsId(i as u32))))
            .collect();
        // Slots of different owners can be interleaved. Each arm reads in slot order.
        initializers.sort_unstable_by_key(|&(arm, slot)| (arm, slot));
        let arms = arm_flags(p, &self.scopes, &initializers);
        let forest = Forest {
            tree: self.tree,
            root_rows_region,
            resolver: self.resolver,
            bodies: RefCell::new(store::StepArena::new(lower)),
            nodes: RefCell::default(),
            regions: RefCell::default(),
            scopes: self.scopes.into_iter().map(ComponentScope::pack).collect(),
            calls: RefCell::default(),
            initializers,
            arms,
            unread: self.unread,
        };
        forest.validate_bodies(p, forest.tree.root)?;
        Ok(forest)
    }
}

// Arms that own local slots, enclose a handler, pass a slot fill, or curry an action prop
// need a retained frame in `Context`; stateless read-only arms skip frame allocation.
fn arm_flags(p: &Plan, scopes: &[ComponentScope], initializers: &[(u32, SlotsId)]) -> ArmFlags {
    let arms = ArmFlags {
        first: Cell::new(0),
        rest: vec![Cell::new(0); p.arms.len().saturating_sub(1) / 32].into_boxed_slice(),
    };
    let roots = p
        .nodes
        .iter()
        .filter(|n| !n.handlers.is_empty())
        .filter_map(|n| n.arm)
        .chain(
            p.component_uses
                .iter()
                .zip(scopes)
                .filter(|(_, s)| s.slot_arm.is_some())
                .filter_map(|(c, _)| c.arm),
        )
        .chain(
            p.component_use_frames
                .iter()
                .filter(|f| f.action_args.len > 0)
                .filter_map(|f| p.component_use(f.use_id).arm),
        );
    for start in roots {
        for arm in core::iter::successors(Some(start), |&a| p.region(p.arm(a).region).arm) {
            if !arms.mark(arm.0 as usize, ArmFlags::SCOPED) {
                break;
            }
        }
    }
    // Mark local owners last so an owner cannot stop a handler's ancestor walk.
    for &(arm, _) in initializers {
        arms.mark(arm as usize, ArmFlags::SCOPED);
    }
    arms
}

fn only_site(tree: &Topology, group: Group) -> Option<Site> {
    match tree.children(group) {
        [only] => Some(only.unpack()),
        _ => None,
    }
}

fn single_node(forest: &Forest, group: Group) -> Option<u32> {
    match only_site(&forest.tree, group)? {
        Site::Node(id) => Some(id),
        _ => None,
    }
}

/// The keyed region that is a group's only child.
fn sole(tree: &Topology, p: &Plan, group: Group) -> Option<u32> {
    match only_site(tree, group)? {
        Site::Branch(i) if p.regions[i as usize].kind == RegionKind::Each => Some(i),
        _ => None,
    }
}

impl Forest {
    pub(super) fn scoped(&self, arm: usize) -> bool {
        self.arms.has(arm, ArmFlags::SCOPED)
    }

    fn checked(&self, id: u32) -> bool {
        self.arms.has(id as usize, ArmFlags::CHECKED)
    }

    pub fn render(
        &self,
        p: &Plan,
        scope: &mut dyn Scope,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        hook: &mut Hook<'_>,
    ) -> Result<(Vec<Node<Value>>, Instances<Value>), Trap> {
        gated::render(self, p, scope, previous, writes, &mut gated::Ungated, hook)
    }

    // Each slot can read the values initialized before it in this arm.
    fn initialize_arm(
        &self,
        arm: u32,
        p: &Plan,
        frame: &mut super::Item<'_>,
    ) -> Result<alloc::collections::BTreeMap<u32, Value>, Trap> {
        for &(_, slot) in self.arm_slots(arm) {
            let value = self.initial_slot(slot, p, frame)?;
            frame.initializing.insert(slot.0, value);
        }
        Ok(core::mem::take(&mut frame.initializing))
    }

    /// The root's keyed region when the root holds exactly that region: its rows can then
    /// be rendered and kept one occurrence at a time.
    pub fn rows_region(&self) -> Option<u32> {
        self.root_rows_region
    }
    /// The occurrences of the root's keyed region `region` in the current state: each
    /// item with its identity and the bytes its key charges, in order. The cells the
    /// subject reads are the scope's reads. `kept` names the identity an earlier render
    /// gave a key at an index, which spares typing and counting the keys while they recur,
    /// and the items whose keys stand.
    pub fn occurrences(
        &self,
        region: u32,
        p: &Plan,
        scope: &mut dyn Scope,
        kept: &dyn Kept,
    ) -> Result<Occurrences, Trap> {
        self.region_exec(p, region)
            .and_then(|reg| reg.occurrences_with_runs(p, scope, region, kept))
            .map_err(|e| e.at(ReadSite::Region(region)))
    }

    /// Key the suffix of a page turn that preserves every earlier item.
    /// A collision still needs the ordinary occurrence numbering pass.
    #[allow(clippy::too_many_arguments)]
    pub fn appended(
        &self,
        region: u32,
        p: &Plan,
        scope: &mut dyn Scope,
        kept: &dyn Kept,
        len: usize,
        bytes: usize,
        suffix: &[Value],
    ) -> Result<Option<Occurrences>, Trap> {
        let program = self
            .region_exec(p, region)
            .map_err(|e| e.at(ReadSite::Region(region)))?;
        let Some(key) = &program.key else {
            return Ok(None);
        };
        if !delivered::own(&p.code_at(p.regions[region as usize].key)) {
            return Ok(None);
        }
        let mut budget = Budget(bytes);
        program
            .end_keys(suffix, key, p, scope, region, kept, len, &mut budget)
            .map(|keyed| {
                keyed.map(|keyed| Occurrences {
                    len: len + suffix.len(),
                    keyed,
                    runs: (!suffix.is_empty()).then(|| vec![(0, 0, len)]),
                })
            })
            .map_err(|e| e.at(ReadSite::Region(region)))
    }

    /// Render a row at its enclosing site and record its frames and handlers in `live`.
    /// A nested region can render through `hook` when it can replay its enclosing scope.
    pub fn occurrence(
        &self,
        row: &Occurrence<'_>,
        scope: &mut dyn Scope,
        live: &mut Instances<Value>,
        hook: &mut Hook<'_>,
    ) -> Result<Rendered, Trap> {
        gated::occurrence(self, row, scope, live, &mut gated::Ungated, hook)
    }
}

/// Forest traversal with an optional panel gate.
#[path = "gated.rs"]
pub mod gated;

pub mod delivered;

#[cfg(test)]
mod tests;
