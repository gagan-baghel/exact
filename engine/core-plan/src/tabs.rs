//! The navigation tabs' panel link (LLP 1190 C4). The current engine makes a panel's contents
//! in the turn whose tree first selects it and keeps them once made, shown or not
//! (`exact_runner::instance::tabs`). The panel link does the same in the region's render: an
//! unmade panel's children do not render, and while a panel waits, the selection makes the
//! panels each navigation root now selects. A made panel is a frame of the region's
//! instances at its node's site; a panel the selection makes is asked for as a write at that
//! site. The selection reads the tabs' carried `aria-selected` and `aria-controls`, so the
//! link goes with the carried columns' ([`crate::TAB_COLUMNS`]); without it admission
//! refuses a panel by `navigation.tab-panel`, and with it a panel whose contents the
//! expansion gave no arm, by `navigation.tab-panel-role` ([`unwrapped_panels`]).
//!
//! Kept rows keep, for each occurrence, what the selection reads of it, and so for each
//! occurrence of a keyed region kept inside one, which stands in its occurrence's facts as
//! the site it fills. A kept turn runs the selection only while a panel waits, and only when
//! the turn changes what it reads: a cell it read, an occurrence's facts, or which
//! occurrences there are. A panel it makes is made by rendering again the innermost kept
//! occurrence that holds it; one no kept occurrence holds is made by a whole render.
//!
//! Every entry here is inline, generic or a constant, and reaches the kept rows through their
//! entries ([`rows::FNS`]) and the region's forest through its public entries, so a product
//! without the link holds none of its code and compiles the rest as without it.
use crate::sites::{node_bindings, BindingKey};
use crate::state::rows::{self, Failure, Patch, Program, Rows};
use crate::vocab::PropId;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::{borrow::ToOwned, boxed::Box, string::String, vec, vec::Vec};
use core::any::Any;
use core::cell::RefCell;
use exact_core::keyed::instances::{Instances, LocalWrites};
use exact_core::keyed::tree::Node;
use exact_core::scene_delta::{Field, StringProperty};
use exact_core::{SlotId, Turn};
use exact_core_eval::{Scope, Step, Trap};
use exact_core_regions::template::gated::{self, Gate, Stand};
use exact_core_regions::template::{address, Forest, Hook, Occurrence, Rendered, Sole, SoleSite};
use exact_plan::{BindingKind, NodesId, Opcode, Plan, StrId, Value};

/// The region link with the tab panels: the plan's program wrapped with its panels, its
/// render and its kept rows. A plan with no panel keeps its program, and renders and keeps
/// rows as [`crate::KEYED_REGIONS`] does.
pub const TAB_REGIONS: crate::RegionLinks = crate::RegionLinks {
    lower: lower::<{ crate::links::REGION_ROWS }, true>,
    render,
    kept: Some(crate::KeptLinks {
        fns: &FNS,
        rows: |program| match program.downcast_ref::<Tabbed>() {
            Some(tabbed) if tabbed.root => None,
            _ => forest(program).ok()?.rows_region(),
        },
        occurrences: |program, p, region, scope, kept| {
            forest(program)?.occurrences(region, p, scope, kept)
        },
        occurrence,
    }),
    ..crate::REGIONS
};

/// [`TAB_REGIONS`] with the same selection as [`crate::regions_with`].
pub const fn tab_regions_with<const ROWS: u32>() -> crate::RegionLinks {
    let regions = crate::REGIONS.with_rows::<ROWS>();
    crate::RegionLinks {
        shape: regions.shape,
        lower: lower::<ROWS, true>,
        ..TAB_REGIONS
    }
}

/// Tab regions for a product without virtual windows.
pub const fn tab_regions_without_windows<const ROWS: u32>() -> crate::RegionLinks {
    crate::RegionLinks {
        lower: lower::<ROWS, false>,
        ..tab_regions_with::<ROWS>()
    }
}

/// The kept rows' entries: those of [`rows::FNS`] for a program with no panel.
const FNS: rows::Fns = rows::Fns {
    whole,
    placed: |kept, turn, parent| match kept.downcast_mut::<TabRows>() {
        Some(t) => (rows::FNS.placed)(t.rows.as_mut(), turn, parent),
        None => (rows::FNS.placed)(kept, turn, parent),
    },
    turn,
    install: |kept, patch, live| match kept.downcast_mut::<TabRows>() {
        Some(t) => t.install(patch, live),
        None => (rows::FNS.install)(kept, patch, live),
    },
    staged: |patch| match patch.downcast_ref::<TabPatch>() {
        Some(t) => (rows::FNS.staged)(t.rows.as_ref()),
        None => (rows::FNS.staged)(patch),
    },
    reads_any: |kept, changed| match kept.downcast_ref::<TabRows>() {
        Some(t) => {
            (rows::FNS.reads_any)(t.rows.as_ref(), changed)
                || (t.waits() && changed.iter().any(|c| t.cells.contains(c)))
        }
        None => (rows::FNS.reads_any)(kept, changed),
    },
    #[cfg(test)]
    rendered: |patch| match patch.downcast_ref::<TabPatch>() {
        Some(t) => (rows::FNS.rendered)(t.rows.as_ref()),
        None => (rows::FNS.rendered)(patch),
    },
    #[cfg(debug_assertions)]
    describe: |kept, out| match kept.downcast_ref::<TabRows>() {
        Some(t) => {
            (rows::FNS.describe)(t.rows.as_ref(), out);
            let waiting: Vec<&String> = t.facts.values().flat_map(|f| &f.waiting).collect();
            let passes = t.passes;
            out.push_str(&alloc::format!(
                "panels waiting {waiting:?} whole in {passes} passes\n"
            ));
        }
        None => (rows::FNS.describe)(kept, out),
    },
};

/// The site of the regions' parent when it is itself a panel: its contents are the region.
const ROOT: &str = "";

/// The forest a region's program renders, with the panels or without.
#[inline]
pub(crate) fn forest(program: &dyn Any) -> Result<&Forest, Trap> {
    let forest = match program.downcast_ref::<Tabbed>() {
        Some(tabbed) => tabbed.forest.downcast_ref(),
        None => program.downcast_ref(),
    };
    forest.ok_or(Trap::Malformed { pc: 0 })
}

/// The plan's tab panels, by declaration, in order: each node whose role is the literal
/// `tabpanel` and whose nearest ancestor with a navigation key is a navigation root, which
/// binds the back action too.
#[inline]
pub(crate) fn panel_sites(p: &Plan) -> Vec<u32> {
    let bound =
        |n: NodesId, prop: PropId| node_bindings(p, &p.node(n)).filter(move |b| b.is_prop(prop));
    let enclosing = |n| crate::sites::enclosing(p, n);
    let panel = |n: NodesId| {
        let role = bound(n, PropId::AccessibilityRole).last();
        let role = role.and_then(|b| {
            let code = p.code_at(b.expr);
            crate::direct(&code, Opcode::Str).or_else(|| {
                let id = crate::direct(&code, Opcode::LoadDerive)?;
                let derive = p.derives.get(id as usize)?;
                crate::direct(&p.code_at(derive.body), Opcode::Str)
            })
        });
        if role.map(|id| p.str(StrId(id))) != Some("tabpanel") {
            return false;
        }
        let mut at = enclosing(n);
        while let Some(a) = at {
            if bound(a, PropId::NavigationKey).next().is_some() {
                return bound(a, PropId::NavigationBack).next().is_some();
            }
            at = enclosing(a);
        }
        false
    };
    (0..p.nodes.len() as u32)
        .filter(|&n| panel(NodesId(n)))
        .collect()
}

/// How many tab panels the plan has, for emission.
#[inline]
pub fn tab_panels(p: &Plan) -> usize {
    panel_sites(p).len()
}

/// How many of the plan's panels hold contents the expansion gave no arm of their own. Where
/// a panel's role is written as the literal `tabpanel` the expansion makes its contents one
/// arm, a conditional on the constant `true`, unless the panel is a virtualized list. A role
/// that only lowers to that literal, as a template of constants does, gets none: the current
/// engine then takes a sole conditional child for that arm and makes its first branch
/// whatever its condition says, and contents declared outside the regions are mounted at
/// boot. Admission refuses such a plan by `navigation.tab-panel-role`
/// ([`crate::TAB_COLUMNS`]).
#[inline]
pub(crate) fn unwrapped_panels(p: &Plan) -> usize {
    let unwrapped = |n: u32| {
        let at = Some(NodesId(n));
        let listed = node_bindings(p, &p.node(NodesId(n)))
            .filter(|b| b.is_prop(PropId::Virtualized))
            .any(|b| crate::literal_value(p, &b) != Some(Value::Bool(false)));
        let nodes = p.nodes.iter().filter(|c| c.parent == at).count();
        let mut regions = p.regions.iter().filter(|r| r.parent == at);
        let arm = match (nodes, regions.next(), regions.next()) {
            (0, None, _) => true,
            (0, Some(r), None) => {
                let subject = crate::code::Scan::default().literal(&p.code_at(r.subject));
                r.kind == exact_plan::RegionKind::When
                    && matches!(subject, Ok(crate::code::Value::Bool(true)))
            }
            _ => false,
        };
        !listed && !arm
    };
    (panel_sites(p).into_iter())
        .filter(|&n| unwrapped(n))
        .count()
}

/// The properties the selection reads, as the current engine's selection reads them.
const READ: [PropId; 6] = [
    PropId::AccessibilityRole,
    PropId::Id,
    PropId::NavigationKey,
    PropId::NavigationBack,
    PropId::AccessibilityControls,
    PropId::AccessibilitySelected,
];
const ROLE: usize = 0;
const ID: usize = 1;
const KEY: usize = 2;
const BACK: usize = 3;
const CONTROLS: usize = 4;

/// A node no region renders: its parent, its place among its parent's children and the
/// bodies of the properties the selection reads.
struct Mounted {
    node: NodesId,
    parent: Option<NodesId>,
    order: u32,
    reads: Vec<(usize, Vec<Step>)>,
    /// Its children among the nodes outside the regions, by their place.
    kids: Vec<usize>,
}

/// The region's program with the plan's panels.
struct Tabbed {
    forest: Box<dyn Any>,
    /// The panels' declarations, sorted.
    panels: Vec<u32>,
    windows: Vec<u32>,
    window_link: Option<WindowLink>,
    /// The nodes outside every region, in node order.
    mounted: Vec<Mounted>,
    /// The node the regions render into, and the place of the first among its children.
    parent: NodesId,
    first: u32,
    /// The regions' parent is a panel, whose contents are the whole region.
    root: bool,
    /// Facts an active panel selection asks its keyed render to collect.
    seen: RefCell<Option<Vec<(String, String, Facts)>>>,
}

/// What the selection reads of one occurrence's rows: the nodes with a property it reads,
/// in document order, the declarations of its rows at the region's parent, and the sites of
/// its panels left waiting. A row it does not read, as a text or a list's row, changes none
/// of it.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct Facts {
    nodes: Vec<Fact>,
    tops: Vec<u32>,
    waiting: Vec<String>,
}

/// One node of an occurrence's rows the selection reads.
#[derive(Clone, PartialEq)]
struct Fact {
    /// Its nearest ancestor among the occurrence's facts, by place; none at the region's
    /// parent. `direct` when that ancestor is its parent.
    up: Option<u32>,
    direct: bool,
    strings: [Option<String>; 5],
    selected: bool,
    /// The site of a panel.
    site: Option<String>,
    /// The site whose occurrences supply this node's children.
    contents: Option<String>,
    /// The contents come from the window registry.
    window: bool,
}

impl Fact {
    fn keyed(&self) -> Option<&str> {
        self.contents.as_deref().filter(|_| !self.window)
    }
}

/// The facts the selection reads, as the occurrences stand: the rows' own in order, those
/// of each region kept inside one, by its site, and every occurrence's address, each of the
/// rows' own followed by those kept inside it.
#[derive(Default)]
struct Blocks<'a> {
    top: Vec<&'a Facts>,
    below: BTreeMap<&'a str, Vec<&'a Facts>>,
    order: Vec<String>,
    windows: Option<WindowFacts<'a>>,
}

impl<'a> Blocks<'a> {
    #[inline]
    fn waiting(&self) -> impl Iterator<Item = &'a String> + '_ {
        let all = self.top.iter().chain(self.below.values().flatten());
        all.flat_map(|f| f.waiting.iter())
    }
}

#[inline]
fn lower<const ROWS: u32, const WINDOWS: bool>(
    p: &Plan,
    body: crate::BodyLink,
    styles: Option<&'static crate::StyleUnit>,
    columns: Option<&'static crate::ColumnLink>,
    template: Option<crate::regions::RegionTemplate>,
) -> Result<Box<dyn Any>, String> {
    let program = crate::regions::lower::<ROWS>(p, body, styles, columns, template)?;
    let panels = panel_sites(p);
    let Some(span) = exact_core_regions::template::interval(p) else {
        return Ok(program);
    };
    let root = panels.binary_search(&span.parent.0).is_ok();
    let inside = |&n: &u32| crate::regions::in_forest(p, Some(span), p.node(NodesId(n)));
    if !root && !panels.iter().any(inside) {
        return Ok(program);
    }
    let mut mounted = Vec::new();
    for (i, n) in p.nodes.iter().enumerate() {
        if n.arm.is_some() {
            continue;
        }
        let mut reads = Vec::new();
        for b in node_bindings(p, &n) {
            let read = READ.iter().position(|prop| *prop as u16 == b.id);
            if let (BindingKind::Prop, Some(read)) = (b.kind, read) {
                reads.push((read, body(&p.code_at(b.expr))?));
            }
        }
        mounted.push(Mounted {
            node: NodesId(i as u32),
            parent: n.parent,
            order: n.order,
            reads,
            kids: Vec::new(),
        });
    }
    let at: BTreeMap<NodesId, usize> = (mounted.iter().enumerate())
        .map(|(i, m)| (m.node, i))
        .collect();
    for c in 0..mounted.len() {
        if let Some(&parent) = mounted[c].parent.and_then(|n| at.get(&n)) {
            mounted[parent].kids.push(c);
        }
    }
    for i in 0..mounted.len() {
        let mut kids = core::mem::take(&mut mounted[i].kids);
        kids.sort_unstable_by_key(|&c| mounted[c].order);
        mounted[i].kids = kids;
    }
    let windows: Vec<u32> = if WINDOWS {
        (0..p.nodes.len() as u32)
            .filter(|&n| crate::lists::enabled(p, NodesId(n)))
            .collect()
    } else {
        Vec::new()
    };
    let window_link = (WINDOWS
        && !windows.is_empty()
        && (root
            || windows.binary_search(&span.parent.0).is_ok()
            || forest(program.as_ref())
                .map_err(|_| "regions.container")?
                .any_binding_under(p, &windows, |id| informs_tabs(p, id))))
    .then_some(WindowLink(window_selection));
    Ok(Box::new(Tabbed {
        forest: program,
        panels,
        windows,
        window_link,
        mounted,
        parent: span.parent,
        first: span.first,
        root,
        seen: RefCell::default(),
    }))
}

// An id affects selection only on a panel. A dynamic role can become a panel on any turn.
fn informs_tabs(p: &Plan, id: exact_plan::BindingsId) -> bool {
    let b = p.binding(id);
    if b.kind != BindingKind::Prop {
        return false;
    }
    match READ.iter().position(|r| *r as u16 == b.id) {
        Some(ROLE) => crate::direct(&p.code_at(b.expr), Opcode::Str)
            .is_none_or(|s| matches!(p.str(StrId(s)), "tab" | "tablist" | "tabpanel")),
        Some(ID) | None => false,
        Some(_) => true,
    }
}

/// Holds an unmade panel's children back; a panel made or asked for at its site is made.
struct Waiting<'a> {
    tabbed: &'a Tabbed,
    /// The sites of the panels left waiting, in document order.
    sites: Vec<String>,
    /// A kept occurrence holds the sites of nested rows and collects window panels last.
    nested: Option<(&'a mut Vec<String>, &'a mut Vec<String>)>,
}

impl Gate for Waiting<'_> {
    #[inline]
    fn nested<T>(
        &mut self,
        keep: &mut dyn Sole,
        site: SoleSite,
        render: impl FnOnce(&mut dyn Sole, SoleSite) -> Result<T, Trap>,
    ) -> Result<T, Trap> {
        let Some((holes, waiting)) = &mut self.nested else {
            return render(keep, site);
        };
        if !keep.keeps_window(site.region) {
            holes.push(site.path.clone());
            return render(keep, site);
        }
        let start = self.tabbed.seen.borrow().as_ref().map(Vec::len);
        let rendered = render(keep, site)?;
        if let Some(start) = start {
            let mut seen = self.tabbed.seen.borrow_mut();
            waiting.extend(
                seen.as_mut()
                    .unwrap()
                    .drain(start..)
                    .flat_map(|(_, _, facts)| facts.waiting),
            );
        }
        Ok(rendered)
    }

    #[inline]
    fn holds(
        &mut self,
        id: u32,
        path: &str,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        live: &mut Instances<Value>,
    ) -> Stand {
        if self.tabbed.panels.binary_search(&id).is_err() {
            return Stand::Free;
        }
        if previous.made(path) || writes.contains_key(path) {
            live.make(path.to_owned());
            return Stand::Open;
        }
        self.sites.push(path.to_owned());
        Stand::Held
    }
}

/// `writes` with each of `sites` asked for.
#[inline]
fn asking(writes: &LocalWrites<Value>, sites: &BTreeSet<String>) -> LocalWrites<Value> {
    let mut asked = writes.clone();
    for site in sites {
        asked.insert(site.clone(), Default::default());
    }
    asked
}

/// A whole render of a region that keeps no rows: rendered again, with the panels the
/// selection asks for made, while it asks for one it has not.
#[inline]
fn render(
    program: &dyn Any,
    p: &Plan,
    scope: &mut dyn Scope,
    previous: &Instances<Value>,
    writes: &LocalWrites<Value>,
    hook: &mut Hook<'_>,
) -> Result<(Vec<Node<Value>>, Instances<Value>), Trap> {
    let Some(tabbed) = program.downcast_ref::<Tabbed>() else {
        return forest(program)?.render(p, scope, previous, writes, hook);
    };
    let forest = forest(program)?;
    let (mut asked, mut seen) = (BTreeSet::new(), BTreeSet::new());
    loop {
        if let Some(hook) = hook.as_deref_mut() {
            hook.begin();
        }
        let now = asking(writes, &asked);
        let mut gate = Waiting {
            tabbed,
            sites: Vec::new(),
            nested: None,
        };
        let (rows, live) = if tabbed.root && !(previous.made(ROOT) || now.contains_key(ROOT)) {
            gate.sites.push(ROOT.to_owned());
            (Vec::new(), Instances::default())
        } else {
            let (rows, mut live) = if hook.is_some() {
                let (result, rendered) = collecting(tabbed, || {
                    if let Some((region, keep)) = forest.rows_region().and_then(|region| {
                        hook.as_deref_mut()
                            .filter(|keep| keep.keeps_window(region))
                            .map(|keep| (region, keep))
                    }) {
                        let site = SoleSite::root(region);
                        let mut live = Instances::default();
                        let (rows, _) = keep.render(forest, site, p, scope, &now, &mut live)?;
                        return Ok((rows, live));
                    }
                    gated::render(forest, p, scope, previous, &now, &mut gate, hook)
                });
                gate.sites
                    .extend(rendered.into_iter().flat_map(|(_, _, facts)| facts.waiting));
                result?
            } else {
                gated::render(forest, p, scope, previous, &now, &mut gate, hook)?
            };
            if tabbed.root {
                live.make(ROOT.to_owned());
            }
            (rows, live)
        };
        let keep = hook.as_deref().is_some_and(Sole::collects_panel_facts);
        if gate.sites.is_empty() && !keep {
            return Ok((rows, live));
        }
        // Panel selection reads across sites. A newly waiting panel
        // needs a complete pass, including any previously skipped rows.
        if scope
            .siblings()
            .is_some_and(|(parts, _)| parts.require_complete())
        {
            continue;
        }
        seen.extend(gate.sites.iter().cloned());
        let facts = facts_of(&rows, tabbed, gate.sites, &[]);
        // Each pass makes a panel no earlier pass made, so the passes are at most the
        // panels found waiting and one; a pass that would make none is not rendered.
        let before = asked.len();
        if !facts.waiting.is_empty() && hook.as_deref().is_none_or(Sole::selects_panels) {
            let blocks = Blocks {
                top: vec![&facts],
                windows: hook.as_deref().map(|hook| WindowFacts::Hook(hook)),
                ..Blocks::default()
            };
            let (tree, _) = tabbed.tree(p, scope, &blocks, &BTreeSet::new())?;
            asked.extend(tree.to_open());
        }
        if asked.len() == before || asked.len() > seen.len() {
            if let Some(hook) = hook.as_deref_mut().filter(|_| keep) {
                hook.panel_facts(Box::new(facts));
            }
            return Ok((rows, live));
        }
    }
}

/// One occurrence through the gate, its facts recorded for the selection.
#[inline]
fn occurrence(
    program: &dyn Any,
    input: &Occurrence<'_>,
    scope: &mut dyn Scope,
    live: &mut Instances<Value>,
    hook: &mut Hook<'_>,
) -> Result<Rendered, Trap> {
    let forest = forest(program)?;
    let Some(tabbed) = program.downcast_ref::<Tabbed>() else {
        return forest.occurrence(input, scope, live, hook);
    };
    let mut holes = Vec::new();
    let mut waiting = Vec::new();
    let mut gate = Waiting {
        tabbed,
        sites: Vec::new(),
        nested: Some((&mut holes, &mut waiting)),
    };
    let r = gated::occurrence(forest, input, scope, live, &mut gate, hook)?;
    let row = hook.as_deref().is_some_and(Sole::collects_panel_facts);
    if row || tabbed.seen.borrow().is_some() {
        let mut sites = gate.sites;
        sites.extend(waiting);
        let facts = facts_of(&r.nodes, tabbed, sites, &holes);
        let mut seen = tabbed.seen.borrow_mut();
        let entry = |facts| (input.at.1.to_owned(), input.keyed.identity.clone(), facts);
        match (seen.as_mut(), hook.as_deref_mut().filter(|_| row)) {
            (Some(seen), Some(hook)) => {
                seen.push(entry(facts.clone()));
                hook.panel_facts(Box::new(facts));
            }
            (Some(seen), None) => seen.push(entry(facts)),
            (None, Some(hook)) => hook.panel_facts(Box::new(facts)),
            (None, None) => {}
        }
    }
    Ok(r)
}

/// Kept rows with the facts the selection reads of each kept occurrence, by its address,
/// the addresses as the selection reads them in order, and the cells the selection read when
/// it last ran.
struct TabRows {
    rows: Box<dyn Any>,
    facts: BTreeMap<String, Facts>,
    order: Vec<String>,
    cells: BTreeSet<usize>,
    /// The whole renders the last whole render of the rows took.
    #[allow(dead_code)]
    passes: usize,
}

/// A turn's kept-rows patch, the facts of the occurrences it rendered, the occurrences as
/// it leaves them and, where the selection ran, the cells it read.
struct TabPatch {
    rows: Box<dyn Any>,
    facts: BTreeMap<String, Facts>,
    retired_facts: Vec<String>,
    replacement_facts: Option<BTreeMap<String, Facts>>,
    order: Vec<String>,
    cells: Option<BTreeSet<usize>>,
}

/// Facts belong to the render that gathered them, including when it refuses.
#[inline]
fn collecting<T>(tabbed: &Tabbed, render: impl FnOnce() -> T) -> (T, Vec<(String, String, Facts)>) {
    tabbed.seen.replace(Some(Vec::new()));
    let result = render();
    let seen = tabbed.seen.take().expect("active selection");
    (result, seen)
}

mod windows;
pub(crate) use windows::{kept_window, WindowLink, WindowSelection};
use windows::{window_selection, WindowFacts};

impl Facts {
    pub(crate) fn informs_selection(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Whether a panel among these waits for the selection to open it.
    pub(crate) fn waits(&self) -> bool {
        !self.waiting.is_empty()
    }
}

pub(crate) fn collecting_rows(program: &dyn Any) -> bool {
    program
        .downcast_ref::<Tabbed>()
        .is_some_and(|tabbed| tabbed.seen.borrow().is_some())
}

pub(crate) fn window_link(program: &dyn Any) -> Option<WindowLink> {
    program.downcast_ref::<Tabbed>()?.window_link
}

fn addressed(seen: Vec<(String, String, Facts)>) -> impl Iterator<Item = (String, Facts)> {
    seen.into_iter()
        .map(|(path, id, facts)| (address(&path, &id), facts))
}

/// The kept rows under a tab panels' kept state, or the kept rows themselves.
#[cfg(test)]
pub(crate) fn kept_rows(kept: &mut dyn Any) -> &mut Rows {
    if kept.is::<TabRows>() {
        let tab = kept.downcast_mut::<TabRows>().expect("tab rows");
        return rows::kept(tab.rows.as_mut());
    }
    rows::kept(kept)
}

impl TabRows {
    #[inline]
    fn waits(&self) -> bool {
        self.facts.values().any(|f| !f.waiting.is_empty())
    }

    /// The facts as the occurrences stand after `patch`, `fresh` those it rendered.
    #[inline]
    fn blocks<'a>(
        &'a self,
        fresh: &'a BTreeMap<String, Facts>,
        patch: Option<&'a dyn Any>,
    ) -> Blocks<'a> {
        let Some(rows) = self.rows.downcast_ref::<Rows>() else {
            return Blocks::default();
        };
        let patch = patch.and_then(|p| p.downcast_ref::<Patch>());
        let mut blocks = Blocks::default();
        let mut pending = Vec::new();
        for root in rows.identities(patch) {
            pending.push((rows, patch, root, None));
            while let Some((rows, patch, id, parent)) = pending.pop() {
                let address = rows.address(id);
                let Some(facts) = fresh.get(&address).or_else(|| self.facts.get(&address)) else {
                    continue;
                };
                blocks.order.push(address);
                match parent {
                    None => blocks.top.push(facts),
                    Some(hole) => blocks.below.entry(hole).or_default().push(facts),
                }
                // Visit sites and their occurrences in document order, at every depth.
                for hole in facts.nodes.iter().rev().filter_map(Fact::keyed) {
                    if let Some((inner, edit)) = rows.kept_under(patch, id, hole) {
                        for child in inner.identities(edit).into_iter().rev() {
                            pending.push((inner, edit, child, Some(hole)));
                        }
                    }
                }
            }
        }
        blocks
    }

    #[inline]
    fn install(&mut self, patch: Box<dyn Any>, live: &mut Instances<Value>) {
        let patch = *patch.downcast::<TabPatch>().expect("a tab panels' patch");
        (rows::FNS.install)(self.rows.as_mut(), patch.rows, live);
        if let Some(facts) = patch.replacement_facts {
            self.facts = facts;
        } else {
            for address in patch.retired_facts {
                self.facts.remove(&address);
            }
            for (address, facts) in patch.facts {
                *self.facts.get_mut(&address).expect("retained tab facts") = facts;
            }
        }
        self.order = patch.order;
        if let Some(cells) = patch.cells {
            self.cells = cells;
        }
    }
}

/// Kept rows' whole render: the rows' nodes and what is kept of them.
type KeptWhole = Result<(Vec<Node<Value>>, Box<dyn Any>), Trap>;

/// A whole render of kept rows: every occurrence, rendered again with the panels the
/// selection asks for made, while it asks for one it has not.
#[inline]
fn whole(
    program: &Program<'_>,
    p: &Plan,
    region: u32,
    scope: &mut dyn Scope,
    previous: &Instances<Value>,
    writes: &LocalWrites<Value>,
    live: &mut Instances<Value>,
) -> KeptWhole {
    let Some(tabbed) = crate::lists::cells::authored(program.program).downcast_ref::<Tabbed>()
    else {
        return (rows::FNS.whole)(program, p, region, scope, previous, writes, live);
    };
    let (mut seen, mut asked, mut passes) = (BTreeSet::new(), BTreeSet::new(), 0);
    loop {
        if let Some(hook) = program.hook {
            hook.borrow().begin();
        }
        passes += 1;
        let mut made = Instances::default();
        let now = asking(writes, &asked);
        let (result, rendered) = collecting(tabbed, || {
            (rows::FNS.whole)(program, p, region, scope, previous, &now, &mut made)
        });
        let (nodes, rows) = result?;
        let mut kept = TabRows {
            rows,
            facts: addressed(rendered).collect(),
            order: Vec::new(),
            cells: BTreeSet::new(),
            passes,
        };
        // Mount and later turns use the same occurrence order and the same nested sites.
        let fresh = BTreeMap::new();
        let mut blocks = kept.blocks(&fresh, None);
        let hook = program.hook.map(|hook| hook.borrow());
        blocks.windows = hook.as_deref().map(|hook| WindowFacts::Hook(hook));
        seen.extend(blocks.waiting().cloned());
        let mut cells = BTreeSet::new();
        let before = asked.len();
        let selects = hook.as_deref().is_none_or(|h| h.selects_panels());
        if selects && blocks.waiting().next().is_some() {
            let (tree, read) = tabbed.tree(p, scope, &blocks, &BTreeSet::new())?;
            cells = read;
            asked.extend(tree.to_open());
        }
        // As in [`render`]: a pass is rendered only to make a panel no pass made.
        if asked.len() == before || asked.len() > seen.len() {
            *live = made;
            kept.order = blocks.order;
            kept.cells = cells;
            return Ok((nodes, Box::new(kept)));
        }
    }
}

/// A kept turn: the rows' own turn, then, while a panel waits and the turn changed what the
/// selection reads, the selection, each panel it makes made by rendering its occurrence
/// again; a panel no kept occurrence holds is made by a whole render.
#[inline]
#[allow(clippy::too_many_arguments)]
fn turn(
    kept: &dyn Any,
    program: &Program<'_>,
    p: &Plan,
    turn: &mut Turn<'_>,
    parent: SlotId,
    scope: &mut dyn Scope,
    changed: &BTreeSet<usize>,
    previous: &Instances<Value>,
    writes: &LocalWrites<Value>,
) -> Result<Option<Box<dyn Any>>, Failure> {
    let (Some(tab), Some(tabbed)) = (
        kept.downcast_ref::<TabRows>(),
        crate::lists::cells::authored(program.program).downcast_ref::<Tabbed>(),
    ) else {
        return (rows::FNS.turn)(
            kept, program, p, turn, parent, scope, changed, previous, writes,
        );
    };
    let rows = tab.rows.downcast_ref::<Rows>().expect("tab rows");
    let (result, seen) = collecting(tabbed, || {
        rows.turn(program, p, turn, parent, scope, changed, previous, writes)
    });
    let Some(mut patch) = result? else {
        return Ok(None);
    };
    let mut fresh: BTreeMap<String, Facts> = addressed(seen).collect();
    let now = tab.blocks(&fresh, Some(&patch));
    let waits = now.waiting().next().is_some();
    let order = now.order;
    let moved = order != tab.order;
    let rendered = (fresh.iter()).any(|(at, f)| tab.facts.get(at) != Some(f));
    let read = changed.iter().any(|c| tab.cells.contains(c));
    let mut cells = None;
    // With windows, the facts kept here hold a window's rows as its last whole render saw
    // them: the windows' own pass selects over the rows as they stand.
    let windowed = tabbed.window_link.is_some() && program.hook.is_some();
    if waits && (moved || rendered || read) && !windowed {
        // The selection runs the bindings it reads outside the regions.
        let runs = (tabbed.mounted.iter())
            .map(|m| m.reads.len() as u64)
            .sum::<u64>();
        let (mut asked, mut writes) = (BTreeSet::new(), writes.clone());
        loop {
            let blocks = tab.blocks(&fresh, Some(&patch));
            let (tree, read) = tabbed.tree(p, scope, &blocks, &BTreeSet::new())?;
            turn.table_work().count(|c| c.bindings_run += runs);
            cells = Some(read);
            let open: Vec<String> = (tree.to_open().into_iter())
                .filter(|s| !asked.contains(s))
                .collect();
            if open.is_empty() {
                break;
            }
            for site in &open {
                writes.insert(site.clone(), Default::default());
            }
            let (made, seen) = collecting(tabbed, || {
                rows.remake_at(
                    &mut patch, program, p, turn, parent, scope, previous, &writes, &open,
                )
            });
            if !made? {
                return Ok(None);
            }
            asked.extend(open);
            fresh.extend(addressed(seen));
        }
    }
    rows.prepare_install(&mut patch, previous);
    let kept: BTreeSet<_> = order.iter().collect();
    fresh.retain(|address, _| kept.contains(address));
    let retired_facts: Vec<_> = tab
        .facts
        .keys()
        .filter(|address| !kept.contains(address))
        .cloned()
        .collect();
    let replacement_facts = if fresh.keys().any(|address| !tab.facts.contains_key(address)) {
        let mut next = tab.facts.clone();
        for address in &retired_facts {
            next.remove(address);
        }
        next.append(&mut fresh);
        Some(next)
    } else {
        None
    };
    let patch = TabPatch {
        rows: Box::new(patch),
        facts: fresh,
        retired_facts,
        replacement_facts,
        order,
        cells,
    };
    Ok(Some(Box::new(patch)))
}

/// What the selection reads of `nodes`, the panels among them left waiting at `waiting`;
/// a node a keyed region at one of `holes` fills stands for that region's occurrences.
#[inline]
fn facts_of(
    nodes: &[Node<Value>],
    tabbed: &Tabbed,
    waiting: Vec<String>,
    holes: &[String],
) -> Facts {
    let mut out = Vec::new();
    let mut stack: Vec<(&Node<Value>, Option<u32>, bool)> =
        nodes.iter().rev().map(|n| (n, None, true)).collect();
    while let Some((n, up, direct)) = stack.pop() {
        let mut entry = Entry::default();
        for (field, value) in &n.fields {
            let read = match field {
                Field::Role => Some(ROLE),
                Field::String(StringProperty::Id) => Some(ID),
                Field::String(StringProperty::NavigationKey) => Some(KEY),
                Field::String(StringProperty::NavigationBack) => Some(BACK),
                Field::Column(prop, _) => READ.iter().position(|r| *r as u16 == *prop),
                _ => None,
            };
            if let Some(read) = read {
                entry.read(read, value.as_ref());
            }
        }
        let panel = tabbed.panels.binary_search(&n.declaration).is_ok();
        let filled = |hole: &&String| hole.strip_suffix("/0") == Some(n.row.key.as_str());
        let hole = holes.iter().find(filled).cloned();
        let read = panel || entry.selected || entry.strings.iter().any(Option::is_some);
        let kept = hole.is_some();
        // A contextual host can keep a declared virtual list as eager keyed rows.
        let window = !kept && tabbed.windows.binary_search(&n.declaration).is_ok();
        let below = if read || kept || window {
            out.push(Fact {
                up,
                direct,
                strings: entry.strings,
                selected: entry.selected,
                site: panel.then(|| n.row.key.clone()),
                contents: window.then(|| n.row.key.clone()).or(hole),
                window,
            });
            (Some(out.len() as u32 - 1), true)
        } else {
            (up, false)
        };
        if !kept {
            stack.extend(n.children.iter().rev().map(|c| (c, below.0, below.1)));
        }
    }
    Facts {
        nodes: out,
        tops: nodes.iter().map(|n| n.declaration).collect(),
        waiting,
    }
}

/// A node as the selection reads it.
#[derive(Default)]
struct Entry {
    /// A panel set back to waiting, whose contents the selection does not read.
    reset: bool,
    strings: [Option<String>; 5],
    selected: bool,
    /// The nodes it reads below it, whose nearest such ancestor it is; `direct` where it is
    /// a node's parent.
    kids: Vec<usize>,
    parent: Option<usize>,
    direct: bool,
    /// The site of a waiting panel.
    waiting: Option<String>,
}

impl Entry {
    #[inline]
    fn str(&self, i: usize) -> Option<&str> {
        self.strings[i].as_deref()
    }
    #[inline]
    fn read(&mut self, i: usize, value: Option<&Value>) {
        if i == READ.len() - 1 {
            self.selected = matches!(value, Some(Value::Bool(true)));
        } else {
            self.strings[i] = value.and_then(Value::as_str).map(str::to_owned);
        }
    }
}

/// The tree the selection reads: the nodes outside the regions, with the region's rows
/// where its interval stands among its parent's children.
struct Tree(Vec<Entry>);

impl Tabbed {
    /// The selection's tree over the occurrences' facts `blocks`, in order, with the panels
    /// at `reset` waiting as they were before their contents were made, and the cells the
    /// nodes outside the regions read for it.
    #[inline]
    fn tree(
        &self,
        p: &Plan,
        scope: &mut dyn Scope,
        blocks: &Blocks<'_>,
        reset: &BTreeSet<String>,
    ) -> Result<(Tree, BTreeSet<usize>), Trap> {
        let tops = blocks.top.iter().flat_map(|b| b.tops.iter().copied());
        let rendered: BTreeSet<u32> = tops.collect();
        let waiting: BTreeSet<&str> = (blocks.waiting().map(String::as_str))
            .chain(reset.iter().map(String::as_str))
            .collect();
        rows::reading(scope, |scope| {
            let mut tree = Tree(Vec::new());
            let reads = (blocks, &rendered, &waiting, reset);
            for m in (0..self.mounted.len()).filter(|&i| self.mounted[i].parent.is_none()) {
                self.add_mounted(p, (m, None), reads, scope, &mut tree)?;
            }
            Ok(tree)
        })
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn add_mounted(
        &self,
        p: &Plan,
        (m, parent): (usize, Option<usize>),
        reads: Reads<'_>,
        scope: &mut dyn Scope,
        tree: &mut Tree,
    ) -> Result<(), Trap> {
        let (blocks, rendered, waiting, reset) = reads;
        let node = &self.mounted[m];
        let at = tree.0.len();
        tree.0.push(Entry {
            parent,
            direct: true,
            ..Entry::default()
        });
        if let Some(p) = parent {
            tree.0[p].kids.push(at);
        }
        for (read, body) in &node.reads {
            let value = exact_core_eval::run(body, p, scope)?;
            tree.0[at].read(*read, Some(&value));
        }
        let here = node.node == self.parent;
        if here && self.root && waiting.contains(ROOT) {
            tree.0[at].waiting = Some(ROOT.to_owned());
        }
        let children = (node.kids.iter())
            .filter(|&&c| !rendered.contains(&self.mounted[c].node.0))
            .map(|&c| (self.mounted[c].order, c));
        let mut placed = !here;
        for (order, c) in children {
            if !placed && order > self.first {
                placed = true;
                tree.add_rows(blocks, at, waiting, reset);
            }
            self.add_mounted(p, (c, Some(at)), reads, scope, tree)?;
        }
        if !placed {
            tree.add_rows(blocks, at, waiting, reset);
        }
        Ok(())
    }
}

/// What the selection's tree is built from: the occurrences' facts, the declarations of
/// their rows at the region's parent, the sites of the waiting panels, and the panels set
/// back to waiting.
type Reads<'a> = (
    &'a Blocks<'a>,
    &'a BTreeSet<u32>,
    &'a BTreeSet<&'a str>,
    &'a BTreeSet<String>,
);

impl Tree {
    /// The rows' own occurrences under `parent`, each region kept inside one under the
    /// node it fills.
    #[inline]
    fn add_rows(
        &mut self,
        blocks: &Blocks<'_>,
        parent: usize,
        waiting: &BTreeSet<&str>,
        reset: &BTreeSet<String>,
    ) {
        for block in &blocks.top {
            let mut holes = Vec::new();
            self.add_block(block, parent, (waiting, reset), &mut holes, blocks.windows);
            let mut cursor = 0;
            while let Some(&(at, hole)) = holes.get(cursor) {
                cursor += 1;
                for inner in blocks.below.get(hole).into_iter().flatten() {
                    self.add_block(inner, at, (waiting, reset), &mut holes, blocks.windows);
                }
            }
        }
    }

    /// One occurrence's facts under `parent`; each node a kept region fills is added to
    /// `holes` with its entry.
    #[inline]
    fn add_block<'a>(
        &mut self,
        block: &'a Facts,
        parent: usize,
        (waiting, reset): (&BTreeSet<&str>, &BTreeSet<String>),
        holes: &mut Vec<(usize, &'a str)>,
        windows: Option<WindowFacts<'a>>,
    ) {
        // Each fact's entry; none inside a panel set back to waiting.
        let mut entries: Vec<Option<usize>> = Vec::with_capacity(block.nodes.len());
        for fact in &block.nodes {
            let up = match fact.up {
                None => Some(parent),
                Some(i) => entries[i as usize].filter(|&e| !self.0[e].reset),
            };
            let Some(up) = up else {
                entries.push(None);
                continue;
            };
            let at = self.0.len();
            entries.push(Some(at));
            self.0.push(Entry {
                reset: fact.site.as_ref().is_some_and(|s| reset.contains(s)),
                strings: fact.strings.clone(),
                selected: fact.selected,
                kids: Vec::new(),
                parent: Some(up),
                direct: fact.direct,
                waiting: (fact.site.as_deref())
                    .filter(|s| waiting.contains(s) || block.waiting.iter().any(|local| local == s))
                    .map(str::to_owned),
            });
            self.0[up].kids.push(at);
            holes.extend(fact.keyed().map(|hole| (at, hole)));
            let port = fact.contents.as_deref().filter(|_| fact.window);
            if let Some(rows) = windows.and_then(|windows| windows.at(port?)) {
                entries.pop();
                entries.push(None);
                for row in rows {
                    // A row wrapper separates the port from its authored row.
                    let wrapper = self.0.len();
                    self.0.push(Entry {
                        parent: Some(at),
                        direct: true,
                        ..Entry::default()
                    });
                    self.0[at].kids.push(wrapper);
                    self.add_block(row, wrapper, (waiting, reset), holes, windows);
                }
            }
        }
    }

    /// The navigation root a panel may be the tab of: its nearest ancestor with a key,
    /// when that has a back action.
    #[inline]
    fn root_of(&self, panel: usize) -> Option<usize> {
        let mut at = self.0[panel].parent;
        while let Some(a) = at {
            if self.0[a].str(KEY).is_some() {
                return self.0[a].str(BACK).is_some().then_some(a);
            }
            at = self.0[a].parent;
        }
        None
    }

    /// A root's panels in tab order: those the tabs of its first tablist that names any
    /// name with `aria-controls`. A route's own tablist is the route's.
    #[inline]
    fn tab_panels(&self, root: usize) -> Vec<usize> {
        let (mut lists, mut panels) = (Vec::new(), Vec::new());
        let mut stack: Vec<usize> = self.0[root].kids.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            let n = &self.0[id];
            match n.str(ROLE) {
                Some("tabpanel") => panels.push((id, n.str(ID))),
                Some("tablist") => lists.push(id),
                _ => {}
            }
            if n.str(KEY).is_none() {
                stack.extend(n.kids.iter().rev());
            }
        }
        (lists.iter())
            .map(|&list| {
                (self.0[list].kids.iter())
                    .filter(|&&tab| self.0[tab].direct && self.0[tab].str(ROLE) == Some("tab"))
                    .filter_map(|&tab| self.0[tab].str(CONTROLS))
                    .filter_map(|name| {
                        let found = panels.iter().find(|(_, id)| *id == Some(name));
                        found.map(|(p, _)| *p)
                    })
                    .collect::<Vec<_>>()
            })
            .find(|named| !named.is_empty())
            .unwrap_or_default()
    }

    /// The sites of the waiting panels to make now: at most one for each navigation root,
    /// and every waiting panel no root's tablist names. A root whose made panels hold no
    /// route with its key makes its waiting panel whose tab is selected, else its first
    /// waiting one in tab order.
    #[inline]
    fn to_open(&self) -> Vec<String> {
        let e = &self.0;
        let named: Vec<&str> = (e.iter())
            .filter(|n| n.selected)
            .filter_map(|n| n.str(CONTROLS))
            .collect();
        let (mut open, mut roots) = (Vec::new(), Vec::new());
        for w in (0..e.len()).filter(|&i| e[i].waiting.is_some()) {
            let root = self.root_of(w);
            let panels = root.map(|r| self.tab_panels(r)).unwrap_or_default();
            let Some(root) = root.filter(|_| panels.contains(&w)) else {
                open.push(w);
                continue;
            };
            if roots.contains(&root) {
                continue;
            }
            roots.push(root);
            let key = e[root].str(KEY);
            let route = |&r: &usize| e[r].direct && e[r].str(KEY) == key;
            let held = (panels.iter()).any(|&p| e[p].kids.iter().any(route));
            if held {
                continue;
            }
            let waits = || panels.iter().copied().filter(|&p| e[p].waiting.is_some());
            let chosen = waits()
                .find(|&p| e[p].str(ID).is_some_and(|id| named.contains(&id)))
                .or_else(|| waits().next());
            open.extend(chosen);
        }
        (open.into_iter())
            .filter_map(|i| e[i].waiting.clone())
            .collect()
    }
}

/// The boot passes are read from the rows' description, which development builds keep.
#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
