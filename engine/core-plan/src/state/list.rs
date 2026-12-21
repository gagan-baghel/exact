//! Only a mounted window renders its keyed row templates. A logical key keeps its
//! measured extent when its wrapper leaves the scene.
use super::*;
use crate::lists::index::{IndexError, SizeIndex};
use crate::lists::Options;
use alloc::rc::Rc;
use core::{
    any::Any,
    cell::{Cell, RefCell},
    ops::{Bound, Range},
};
use exact_core::keyed::tree::{self, Node, Placed};
use exact_core::Directory;
use exact_core_regions::template::{
    address, window_inputs, within, Keyed, RowStyle, SoleSite, WindowRead,
};
use exact_plan::{strings::MAX_STRING, NodesId};

mod feedback;
pub(crate) use feedback::WindowReader;
pub(in crate::state) mod forest;
pub(crate) use forest::Windows;
mod generations;
mod invalidation;
pub use feedback::WindowFeedback;
use invalidation::EnclosingChange;
mod nodes;
mod placement;
pub use placement::{PIXEL as PLACEMENT_PIXEL, PLACES};
mod render;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Child {
    Row(usize),
    Space(usize, f64),
}
#[derive(Clone)]
struct Mounted {
    child: Child,
    slot: Option<SlotId>,
    facts: Rc<RowFacts>,
}
struct RowFacts {
    reads: BTreeSet<usize>,
    style: Option<(usize, Rc<RowStyle>)>,
    bytes: usize,
    panels: Option<Rc<crate::tabs::Facts>>,
}
#[derive(Clone)]
pub(crate) struct List {
    site: Rc<SoleSite>,
    options: Options,
    #[cfg(not(exact_core_product))]
    keep_initial_page: bool,
    items: Rc<Vec<Keyed>>,
    /// Prepended rows in reverse logical order (`prefix.last()` is logical index 0).
    prefix: Rc<Vec<Keyed>>,
    /// Appended rows in forward logical order.
    suffix: Rc<Vec<Keyed>>,
    /// The rows whose keys a turn ran while the order stood, by index: a staged list
    /// reads them over `items`, and installing folds them in, so a turn that changes one
    /// row's item copies no other row.
    fresh: Vec<(usize, Keyed)>,
    #[cfg(all(test, debug_assertions))]
    compare_unchanged: bool,
    /// Staged end pushes and pops, folded into `prefix` and `suffix` on commit.
    staged_prefix: Vec<Keyed>,
    staged_suffix: Vec<Keyed>,
    staged_pop_front: usize,
    staged_pop_back: usize,
    /// Whether any kept row carries a numbered duplicate identity (`d<n>:...`).
    duplicates: bool,
    index: Rc<RefCell<SizeIndex>>,
    subject: Rc<BTreeSet<usize>>,
    subject_props: Rc<BTreeSet<u32>>,
    subject_enclosing: bool,
    row_enclosing: Cell<bool>,
    body_reads: Rc<BTreeSet<usize>>,
    measured_reads: MeasuredReads,
    bytes: usize,
    zeroes: Rc<RefCell<Zeroes>>,
    mounted: Rc<Vec<Mounted>>,
    /// The port's height and width and the session's body at the last report: what the
    /// measured heights were measured under.
    port: Option<(f64, f64, exact_core::style_ir::BodyFont)>,
    offset: f64,
    /// Last accepted position in host coordinates, including leading padding.
    /// Preparing a new anchor or padding must not move this reading.
    observed_offset: f64,
    /// Cumulative displacement of the reading row across keyed edits and measurements. The
    /// presenter may skip intermediate edits or place the same frame twice.
    anchor_shift: f64,
    placement: placement::Placement,
    start_armed: bool,
    edge_armed: bool,
    /// A mounted row was rendered again since its height was last measured: the extent
    /// the list holds may be stale until a report measures it.
    remeasure: bool,
    mounts: Rc<generations::Mounts>,
    /// Pending native reorder drop for scroll-anchor preservation (`LLP 1215.004`).
    pending_reorder_drop: Option<(String, Option<String>)>,
    /// An opening edge can cover consecutive clip movements before any velocity is known.
    opening_reserve: Option<u8>,
    /// Discontinuous jumps use a smaller buffer until movement resumes (LLP 1250.001 D4).
    jump_buffer: Option<feedback::JumpBuffer>,
    /// Directional scroll lead multiplier (`[above_mult, below_mult]` in viewport units)
    /// driven by recent scroll delta so steady high-speed flings (48k–96k pt/s) stay ahead
    /// of the leading edge without enlarging trailing overscan (`LLP 1250.001`).
    lead_mult: [f64; 2],
    /// A clipped buffer or a jump may keep adjacent mounted rows.
    retain_rows: bool,
    #[cfg(test)]
    whole_invalidations: u64,
}
/// Measurements keep their body's readers after scrolling offscreen. Each row
/// contributes only while its measurement is valid, in the current key order.
#[derive(Clone, Default)]
struct MeasuredReads {
    rows: Directory<Rc<BTreeSet<usize>>>,
    cells: Directory<usize>,
    /// Since the list was installed: the cells whose count left or reached zero, or that
    /// every cell may have, after an invalidation.
    toggled: Vec<usize>,
    reset: bool,
}

impl MeasuredReads {
    fn settle(&mut self) {
        self.toggled = Vec::new();
        self.reset = false;
    }

    fn record(&mut self, row: usize, reads: &BTreeSet<usize>) {
        if self.rows.get(row as u64).is_some_and(|old| **old == *reads) {
            return;
        }
        self.forget(row);
        if reads.is_empty() {
            return;
        }
        // A report visits the window in order. Neighbors often read the same cells.
        let shared = match self.rows.get(row.saturating_sub(1) as u64) {
            Some(old) if **old == *reads => old.clone(),
            _ => Rc::new(reads.clone()),
        };
        self.rows.put(row as u64, shared);
        for &cell in reads {
            let count = self.cells.get(cell as u64).copied().unwrap_or(0);
            self.cells.put(cell as u64, count + 1);
            if count == 0 {
                self.toggled.push(cell);
            }
        }
    }

    fn forget(&mut self, row: usize) {
        let Some(reads) = self.rows.get(row as u64).cloned() else {
            return;
        };
        self.rows.remove(row as u64);
        for &cell in reads.iter() {
            let count = self.cells.get_mut(cell as u64).expect("measured reader");
            *count -= 1;
            if *count == 0 {
                self.cells.remove(cell as u64);
                self.toggled.push(cell);
            }
        }
    }
}

/// The keys of rows measured at zero height. A list and the copy a turn stages share
/// them, as they share the size index, and each change is made in place: while a turn
/// is armed it is journaled, and a refused turn undoes it, so a report's work is the
/// window's and not the set's.
#[derive(Default)]
struct Zeroes {
    keys: BTreeSet<String>,
    /// Each change of an armed turn: the key, and whether it was held before.
    undo: Option<Vec<(String, bool)>>,
}

impl Zeroes {
    fn arm(&mut self) {
        self.undo.get_or_insert_with(Vec::new);
    }
    fn disarm(&mut self) {
        self.undo = None;
    }
    fn rollback(&mut self) {
        for (key, held) in self.undo.take().into_iter().flatten().rev() {
            if held {
                self.keys.insert(key);
            } else {
                self.keys.remove(&key);
            }
        }
    }
    fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }
    fn insert(&mut self, key: &str) {
        if self.keys.insert(key.to_owned()) {
            if let Some(undo) = &mut self.undo {
                undo.push((key.to_owned(), false));
            }
        }
    }
    fn remove(&mut self, key: &str) {
        if let Some(key) = self.keys.take(key) {
            if let Some(undo) = &mut self.undo {
                undo.push((key, true));
            }
        }
    }
    /// Every key, each removed.
    fn take(&mut self) -> Vec<String> {
        let keys: Vec<_> = core::mem::take(&mut self.keys).into_iter().collect();
        if let Some(undo) = &mut self.undo {
            undo.extend(keys.iter().map(|k| (k.clone(), true)));
        }
        keys
    }
}

/// The outer core turn can still refuse after the list has staged its patch.
struct IndexTurn(Rc<RefCell<SizeIndex>>, Rc<RefCell<Zeroes>>);

impl IndexTurn {
    fn arm(list: &List) -> Self {
        list.index.borrow_mut().arm();
        list.zeroes.borrow_mut().arm();
        Self(list.index.clone(), list.zeroes.clone())
    }
}
impl Drop for IndexTurn {
    fn drop(&mut self) {
        self.0.borrow_mut().rollback();
        self.1.borrow_mut().rollback();
    }
}

struct Patch {
    index_turn: Option<IndexTurn>,
    #[cfg(test)]
    rendered: usize,
    list: List,
    /// The window's instances after the turn, staged before the commit, so installing them
    /// is a move. A window's instances are its mounted rows'.
    live: Instances<Value>,
}
struct RenderedChild {
    node: Node<Value>,
    facts: RowFacts,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum MountKey<'a> {
    Row(&'a str),
    Space(usize),
}

pub(crate) struct Realized {
    // A match names a mount in the window that stays installed until commit.
    children: Vec<(Child, Option<usize>, Option<RenderedChild>)>,
    live: Instances<Value>,
    bytes: usize,
    #[cfg(debug_assertions)]
    item_comparisons: u64,
}

impl Realized {
    pub(crate) fn panel_facts<'a>(&'a self, old: &'a List) -> Vec<&'a crate::tabs::Facts> {
        self.children
            .iter()
            .filter_map(|(_, prior, fresh)| match fresh {
                Some(row) => row.facts.panels.as_deref(),
                None => old.mounted[(*prior)?].facts.panels.as_deref(),
            })
            .collect()
    }

    pub(crate) fn count_superseded(&self, work: &exact_core::table_work::TableWork) {
        #[cfg(debug_assertions)]
        work.count(|count| count.window_item_comparisons += self.item_comparisons);
        work.count(|count| {
            count.rows_rendered += self
                .children
                .iter()
                .filter(|(child, _, fresh)| matches!(child, Child::Row(_)) && fresh.is_some())
                .count() as u64;
        });
    }
}

impl List {
    pub(crate) fn panel_facts(&self) -> Vec<&crate::tabs::Facts> {
        self.mounted
            .iter()
            .filter_map(|m| m.facts.panels.as_deref())
            .collect()
    }

    pub(crate) fn node_path(&self) -> &str {
        &self.site.node
    }
}

struct PreparedList {
    next: List,
    index_turn: Option<IndexTurn>,
    work: (u64, u64),
    enclosing_changed: bool,
}

impl PreparedList {
    fn place(
        self,
        realized: Realized,
        old: &List,
        program: &rows::Program<'_>,
        turn: &mut Turn<'_>,
        parent: SlotId,
        previous: &Instances<Value>,
    ) -> Result<Patch, rows::Failure> {
        turn.table_work().count(|count| {
            count.keys_compared += self.work.0;
            count.rows_visited += self.work.1;
        });
        let mut patch = self
            .next
            .place(old, program, turn, parent, previous, realized)?;
        patch.index_turn = self.index_turn;
        Ok(patch)
    }
}

fn corrupt(_: IndexError) -> Trap {
    Trap::Malformed { pc: 0 }
}
fn list(value: &dyn Any) -> &List {
    value.downcast_ref().expect("list window")
}
fn list_mut(value: &mut dyn Any) -> &mut List {
    value.downcast_mut().expect("list window")
}
fn below(parent: &str, path: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|tail| tail.starts_with('/'))
}

pub(super) fn select(
    p: &Plan,
    parent: NodesId,
    mut link: crate::RegionLinks,
) -> crate::RegionLinks {
    if crate::lists::enabled(p, parent) {
        if let Some(k) = link.kept.as_mut() {
            k.fns = &FNS;
        }
    }
    link
}
const FNS: rows::Fns = rows::Fns {
    whole: |program, p, region, scope, previous, writes, live| {
        let site = SoleSite::root(region);
        let (nodes, list) = List::new(
            Rc::new(site),
            program,
            p,
            scope,
            previous,
            writes,
            live,
            MAX_STRING,
        )?;
        Ok((nodes, Box::new(list)))
    },
    placed: |stored, turn, parent| list_mut(stored).prime(turn, parent),
    turn: |stored, program, p, turn, parent, scope, changed, previous, writes| {
        let patch =
            list(stored).stage(program, p, turn, parent, scope, changed, previous, writes)?;
        Ok(Some(Box::new(patch)))
    },
    install: |stored, patch, live| {
        (*patch.downcast::<Patch>().expect("window patch")).install(list_mut(stored), live);
    },
    staged: |patch| patch.downcast_ref::<Patch>().map(|p| &p.live),
    reads_any: |stored, cells| list(stored).reads_any(cells),
    #[cfg(test)]
    rendered: |patch| {
        patch
            .downcast_ref::<Patch>()
            .expect("window patch")
            .rendered
    },
    #[cfg(debug_assertions)]
    describe: |stored, out| {
        use core::fmt::Write;
        let l = list(stored);
        writeln!(
            out,
            "window {} of {} at {}: {:?}",
            l.mounted.len(),
            l.len(),
            l.offset,
            l.mounted.iter().map(|m| m.child).collect::<Vec<_>>()
        )
        .unwrap();
    },
};
impl Patch {
    fn install(self, target: &mut List, live: &mut Instances<Value>) {
        if let Some(armed) = self.index_turn {
            armed.0.borrow_mut().disarm();
            armed.1.borrow_mut().disarm();
        }
        *live = self.live;
        *target = self.list;
        target.fold();
        target.measured_reads.settle();
    }
}

/// The membership as a turn's keys read it, with the count of rows read, which a
/// development build keeps.
struct Standing<'r>(&'r List, &'r SizeIndex, core::cell::Cell<u64>);
impl Standing<'_> {
    fn visit(&self) {
        #[cfg(debug_assertions)]
        self.2.set(self.2.get() + 1);
    }
}
impl exact_core_regions::template::Kept for Standing<'_> {
    /// Reads the row `stands` read at the same index, so it counts no visit.
    fn identity(&self, index: usize, key: &Value) -> Option<String> {
        let row = self.0.get_row(index)?;
        exact_core_eval::equivalent(&row.key, key).then(|| row.identity.clone())
    }
    fn stands(&self, index: usize, item: &Value) -> Option<usize> {
        let row = self.0.get_row(index)?;
        self.visit();
        (row.own && rows::identical(&row.item, item)).then_some(row.bytes)
    }
    fn at(&self, index: usize) -> &str {
        self.visit();
        &self.0.row(index).identity
    }
    fn unique_len(&self, _: bool) -> Option<usize> {
        (!self.0.duplicates).then_some(self.0.len())
    }
    fn identity_index(&self, id: &str) -> Option<usize> {
        self.1.position(id)
    }
}

impl List {
    fn prime(&mut self, turn: &Turn<'_>, parent: SlotId) {
        self.placed(turn, parent);
        let mut walk = generations::Walk::default();
        let mounts = Rc::make_mut(&mut self.mounts);
        for m in self.mounted.iter() {
            for id in walk.subtree(turn, m.slot.unwrap()) {
                mounts.live.insert(id, 1);
            }
        }
    }

    fn new(
        site: Rc<SoleSite>,
        program: &rows::Program<'_>,
        p: &Plan,
        scope: &mut dyn Scope,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        live: &mut Instances<Value>,
        limit: usize,
    ) -> Result<(Vec<Node<Value>>, Self), Trap> {
        let options = Options::read(
            p,
            p.regions[site.region as usize]
                .parent
                .ok_or(Trap::Malformed { pc: 0 })?,
            crate::AdmissionHost::CURRENT,
            crate::lists::Follow::Mount(program.bodies),
        )
        .map_err(|_| Trap::Malformed { pc: 0 })?;
        let index = SizeIndex::new(options.estimate).map_err(corrupt)?;
        let placement = placement::Placement::new(&options);
        let mut list = List {
            site,
            options,
            #[cfg(not(exact_core_product))]
            keep_initial_page: false,
            items: Default::default(),
            prefix: Default::default(),
            suffix: Default::default(),
            fresh: Vec::new(),
            staged_prefix: Vec::new(),
            staged_suffix: Vec::new(),
            staged_pop_front: 0,
            staged_pop_back: 0,
            duplicates: false,
            #[cfg(all(test, debug_assertions))]
            compare_unchanged: false,
            index: Rc::new(RefCell::new(index)),
            subject: Default::default(),
            subject_props: Default::default(),
            subject_enclosing: false,
            row_enclosing: Cell::new(false),
            body_reads: Default::default(),
            measured_reads: Default::default(),
            bytes: 0,
            zeroes: Default::default(),
            mounted: Default::default(),
            port: None,
            offset: 0.,
            observed_offset: 0.,
            anchor_shift: 0.,
            placement,
            start_armed: true,
            edge_armed: true,
            remeasure: false,
            mounts: Default::default(),
            pending_reorder_drop: None,
            opening_reserve: None,
            jump_buffer: None,
            lead_mult: [1.0, 1.0],
            retain_rows: false,
            #[cfg(test)]
            whole_invalidations: 0,
        };
        list.read_follow(p, scope)?;
        list.replace(program, p, scope, false)?;
        list.fold();
        let window = list.children()?;
        let mut nodes = Vec::with_capacity(window.len());
        let mut mounted = Vec::with_capacity(window.len());
        for child in window {
            let left = limit.saturating_sub(list.bytes);
            let r = list.render(child, program, p, scope, previous, writes, live, left)?;
            Rc::make_mut(&mut list.body_reads).extend(r.facts.reads());
            list.bytes = list.charge_row(list.bytes, r.facts.bytes, limit)?;
            nodes.push(r.node);
            mounted.push(Mounted {
                child,
                slot: None,
                facts: Rc::new(r.facts),
            });
        }
        list.mounted = Rc::new(mounted);
        Ok((nodes, list))
    }

    fn reads_any(&self, cells: &BTreeSet<usize>) -> bool {
        !self.subject.is_disjoint(cells)
            || self
                .options
                .follow_reader
                .as_ref()
                .is_some_and(|r| !r.reads.is_disjoint(cells))
            || self.body_reads_any(cells)
    }

    fn body_reads_any(&self, changed: &BTreeSet<usize>) -> bool {
        !self.body_reads.is_disjoint(changed)
            || changed
                .iter()
                .any(|&c| self.measured_reads.cells.get(c as u64).is_some())
    }

    /// The owner, a mounted row or a measurement reads this cell.
    fn subscribes(&self, cell: usize) -> bool {
        self.subject.contains(&cell)
            || self
                .options
                .follow_reader
                .as_ref()
                .is_some_and(|r| r.reads.contains(&cell))
            || self.body_reads.contains(&cell)
            || self.measured_reads.cells.get(cell as u64).is_some()
    }

    fn body_cells(&self) -> impl Iterator<Item = usize> + '_ {
        self.body_reads
            .iter()
            .copied()
            .chain(self.measured_reads.cells.iter().map(|(c, _)| c as usize))
    }

    fn prepare(
        &self,
        site: Option<Rc<SoleSite>>,
        program: &rows::Program<'_>,
        p: &Plan,
        scope: &mut dyn Scope,
        changed: &BTreeSet<usize>,
        writes: &LocalWrites<Value>,
    ) -> Result<PreparedList, Trap> {
        let mut next = self.clone();
        let change = site
            .as_deref()
            .map_or(EnclosingChange::Same, |s| self.enclosing_change(p, s));
        let enclosing_changed = change.refreshes_rows();
        if let Some(site) = site {
            next.site = site;
        }
        if next.options.follow_reader.as_ref().is_some_and(|r| {
            change != EnclosingChange::Same
                || !r.reads.is_disjoint(changed)
                || !writes.is_empty() && next.enclosing_reads(r.reads.iter().copied(), writes)
        }) {
            next.read_follow(p, scope)?;
        }
        let refresh_all = enclosing_changed
            || !writes.is_empty() && next.enclosing_reads(self.body_cells(), writes);
        let body_changed = refresh_all || self.body_reads_any(changed);
        let subject_changed = change == EnclosingChange::Membership
            || !self.subject.is_disjoint(changed)
            || !writes.is_empty() && next.enclosing_reads(self.subject.iter().copied(), writes);
        // Mounted indices name the previous rows until the slot exchange.
        if subject_changed || body_changed {
            next.retain_rows = false;
        }
        let index_turn = (subject_changed || body_changed).then(|| IndexTurn::arm(self));
        let work = if subject_changed {
            if let Some(feedback::JumpBuffer::ShiftAtEdges { retain }) = &mut next.jump_buffer {
                *retain = false;
            }
            next.replace(program, p, scope, body_changed)?
        } else {
            if body_changed {
                let mut index = self.index.borrow_mut();
                if refresh_all {
                    next.invalidate(&mut index)
                } else {
                    next.invalidate_for_changes(self, &mut index, changed)
                }
                .map_err(corrupt)?;
            }
            (0, 0)
        };
        Ok(PreparedList {
            next,
            index_turn,
            work,
            enclosing_changed,
        })
    }

    fn stage(
        &self,
        program: &rows::Program<'_>,
        p: &Plan,
        turn: &mut Turn<'_>,
        parent: SlotId,
        scope: &mut dyn Scope,
        changed: &BTreeSet<usize>,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
    ) -> Result<Patch, rows::Failure> {
        within(&self.site.frames, scope, |scope| {
            let p_list = self.prepare(None, program, p, scope, changed, writes)?;
            let (win, ec) = (p_list.next.children()?, p_list.enclosing_changed);
            let realized = p_list.next.realize(
                win, self, program, p, scope, changed, previous, writes, ec, MAX_STRING,
            )?;
            p_list.place(realized, self, program, turn, parent, previous)
        })
    }

    fn apply_anchor(&mut self, (offset, shift): (f64, f64)) {
        self.offset = offset;
        self.anchor_shift += shift;
        if const { PLACES } {
            self.placement.displace(shift);
        }
    }

    fn len(&self) -> usize {
        self.staged_prefix.len()
            + (self.prefix.len() - self.staged_pop_front)
            + self.items.len()
            + (self.suffix.len() - self.staged_pop_back)
            + self.staged_suffix.len()
    }
    fn get_row(&self, index: usize) -> Option<&Keyed> {
        if let Ok(at) = self.fresh.binary_search_by_key(&index, |(i, _)| *i) {
            return Some(&self.fresh[at].1);
        }
        let sp = self.staged_prefix.len();
        if index < sp {
            return Some(&self.staged_prefix[sp - 1 - index]);
        }
        let (mut at, p) = (index - sp, self.prefix.len() - self.staged_pop_front);
        if at < p {
            return Some(&self.prefix[p - 1 - at]);
        }
        at -= p;
        if at < self.items.len() {
            return Some(&self.items[at]);
        }
        at -= self.items.len();
        let s = self.suffix.len() - self.staged_pop_back;
        (at < s)
            .then(|| &self.suffix[at])
            .or_else(|| self.staged_suffix.get(at - s))
    }
    /// The row at `index` as this list holds it: the one a turn's key ran, or the kept one.
    fn row(&self, index: usize) -> &Keyed {
        self.get_row(index).expect("list row in bounds")
    }
    /// Take the rows whose keys ran or were pushed/popped into the membership, in place
    /// once this list alone holds it.
    fn fold(&mut self) {
        fn fold_end(end: &mut Rc<Vec<Keyed>>, removed: &mut usize, added: &mut Vec<Keyed>) {
            if *removed > 0 || !added.is_empty() {
                let rows = Rc::make_mut(end);
                rows.truncate(rows.len() - core::mem::take(removed));
                rows.append(added);
                *added = Vec::new();
            }
        }
        fold_end(
            &mut self.prefix,
            &mut self.staged_pop_front,
            &mut self.staged_prefix,
        );
        fold_end(
            &mut self.suffix,
            &mut self.staged_pop_back,
            &mut self.staged_suffix,
        );
        let (p, mid) = (self.prefix.len(), self.items.len());
        for (index, row) in core::mem::take(&mut self.fresh) {
            if index < p {
                Rc::make_mut(&mut self.prefix)[p - 1 - index] = row;
            } else if index < p + mid {
                Rc::make_mut(&mut self.items)[index - p] = row;
            } else {
                Rc::make_mut(&mut self.suffix)[index - p - mid] = row;
            }
        }
    }
    /// Read the subject again and take its rows. Returns the keys the turn compared and the
    /// kept rows it read: while the order stands or only ends are added/removed, work and
    /// allocation stay proportional to the changed rows; a general reorder rebuilds the index.
    fn replace(
        &mut self,
        program: &rows::Program<'_>,
        p: &Plan,
        scope: &mut dyn Scope,
        body_changed: bool,
    ) -> Result<(u64, u64), Trap> {
        let earlier = scope.reads().map(core::mem::take);
        let geometry = self.index.clone();
        let (found, mut visits) = {
            let index = geometry.borrow();
            let kept = Standing(self, &index, Default::default());
            let props = RefCell::new(BTreeSet::new());
            let enclosing = Cell::new(false);
            let found = window_inputs(
                &self.site.context,
                scope,
                &|read| match read {
                    WindowRead::Prop(id) => {
                        props.borrow_mut().insert(id);
                    }
                    WindowRead::Enclosing => enclosing.set(true),
                },
                |scope| program.occurrences(p, self.site.region, scope, &kept),
            )?;
            let visits = kept.2.get();
            let props = props.into_inner();
            if *self.subject_props != props {
                self.subject_props = Rc::new(props);
            }
            self.subject_enclosing = enclosing.get();
            (found, visits)
        };
        if let Some(reads) = scope.reads() {
            if *self.subject != *reads {
                self.subject = Rc::new(reads.clone());
            }
            if let Some(earlier) = earlier {
                reads.extend(earlier)
            }
        }
        let mut index = geometry.borrow_mut();
        let mut anchor = self
            .port
            .map(|(port, ..)| index.capture_anchor(self.offset, port, self.options.follow_end))
            .transpose()
            .map_err(corrupt)?;
        let old_len = self.len();
        // A single surviving run can grow or shrink at one end without a rebuild.
        if let Some(&[(old_start, new_start, count)]) = found.runs.as_deref() {
            let added = found.len.saturating_sub(old_len);
            let removed = old_len.saturating_sub(found.len);
            let grows = added > 0
                && count == old_len
                && old_start == 0
                && (new_start == 0 || new_start == added);
            let trims = removed > 0
                && count == found.len
                && new_start == 0
                && ((old_start == 0 && removed <= self.suffix.len() - self.staged_pop_back)
                    || (old_start == removed
                        && removed <= self.prefix.len() - self.staged_pop_front));
            if grows || trims {
                if let Some(anchor) = &mut anchor {
                    index.retarget_anchor(anchor, |old| {
                        (count > 0).then(|| old.clamp(old_start, old_start + count - 1))
                    });
                }
                let front = old_start != 0 || new_start != 0;
                let ran = if grows { found.keyed.len() as u64 } else { 0 };
                if trims {
                    for row in found.len..old_len {
                        index.pop(front);
                        if !front {
                            self.measured_reads.forget(row);
                        }
                    }
                    let (buf, popped) = if front {
                        (&mut self.prefix, &mut self.staged_pop_front)
                    } else {
                        (&mut self.suffix, &mut self.staged_pop_back)
                    };
                    *popped += removed;
                    let rem = buf.len() - *popped;
                    if compact_after_trim(buf.capacity(), rem) {
                        *buf = Rc::new(buf[..rem].to_vec());
                        *popped = 0;
                    }
                    index.compact_after_trim().map_err(corrupt)?;
                } else if front {
                    for (_, row) in found.keyed.into_iter().rev() {
                        index
                            .push_front(Rc::from(row.identity.as_str()))
                            .map_err(corrupt)?;
                        self.staged_prefix.push(row);
                    }
                    self.start_armed = true;
                } else {
                    for (_, row) in found.keyed {
                        index
                            .push_back(Rc::from(row.identity.as_str()))
                            .map_err(corrupt)?;
                        self.staged_suffix.push(row);
                    }
                    self.edge_armed = true;
                }
                // Front edits shift every surviving position and its measured reads.
                if body_changed
                    || front && (program.positions || !self.measured_reads.rows.is_empty())
                {
                    self.invalidate(&mut index).map_err(corrupt)?;
                }
                if let (Some(anchor), Some((port, ..))) = (anchor, self.port) {
                    let resolve = |i: usize| (count > 0).then(|| new_start + (i - old_start));
                    self.apply_anchor(
                        index
                            .restore_anchor(&anchor, port, resolve)
                            .map_err(corrupt)?,
                    );
                }
                return Ok((ran, visits));
            }
        }
        // The keys and their order stand: the index holds them already, and only a row
        // whose key ran can hold another item.
        let stands = found.len == old_len
            && found.runs.is_none()
            && (found.keyed.iter()).all(|(i, row)| row.identity == self.row(*i).identity);
        if stands {
            if found.len == 0 {
                self.start_armed = true;
                self.edge_armed = true;
            }
            if body_changed {
                self.invalidate(&mut index).map_err(corrupt)?;
            } else {
                for (i, row) in &found.keyed {
                    if !exact_core_eval::equivalent(&self.row(*i).item, &row.item) {
                        self.measured_reads.forget(*i);
                        self.invalidate_row(&mut index, &row.identity)
                            .map_err(corrupt)?;
                    }
                }
            }
            if let (Some(anchor), Some((port, ..))) = (anchor, self.port) {
                self.apply_anchor(index.restore_anchor(&anchor, port, Some).map_err(corrupt)?);
            }
            let ran = found.keyed.len() as u64;
            self.fresh = found.keyed;
            return Ok((ran, visits));
        }
        // Fill gaps between fresh keys from the surviving runs. Without a
        // reorder every retained item stands at its original index.
        let (mut items, mut keyed, mut runs) = (
            Vec::with_capacity(found.len),
            found.keyed.into_iter().peekable(),
            found.runs.map(Vec::into_iter),
        );
        while items.len() < found.len {
            let at = items.len();
            if let Some((_, row)) = keyed.next_if(|(i, _)| *i == at) {
                items.push(row);
                continue;
            }
            let kept = match &mut runs {
                Some(runs) => {
                    let (old, new, len) = runs.next().expect("missing retained run");
                    assert_eq!(new, at);
                    old..old + len
                }
                None => at..keyed.peek().map_or(found.len, |(i, _)| *i),
            };
            visits += kept.len() as u64;
            items.extend(kept.map(|i| self.row(i).clone()));
        }
        let survived = index
            .replace_key_strs(items.iter().map(|r| r.identity.as_str()), anchor.as_mut())
            .map_err(corrupt)?;
        let position = |i| index.position(&self.row(i).identity);
        let new_between = |range: Range<usize>| {
            !(0..old_len)
                .filter_map(position)
                .any(|i| range.contains(&i))
        };
        // A new page precedes the first row or follows a header that stays first.
        let start_paged = survived > 0
            && position(0).is_some_and(|first| match first {
                0 if old_len == 1 => items.len() > 1,
                0 => position(1).is_some_and(|s| s > 1 && new_between(1..s)),
                _ => new_between(0..first),
            });
        let old_last = old_len.checked_sub(1).and_then(position);
        self.start_armed |= items.is_empty() || start_paged;
        self.edge_armed |= items.is_empty()
            || old_last.is_some_and(|i| i + 1 < items.len() || items.len() > old_len);
        let prefix_same =
            survived == old_len && (0..old_len).all(|i| self.row(i).identity == items[i].identity);
        if body_changed || (!prefix_same && !self.measured_reads.rows.is_empty()) {
            self.invalidate(&mut index).map_err(corrupt)?;
        } else if survived == 0 {
            self.zeroes.borrow_mut().take();
        } else {
            for i in 0..old_len {
                let old = self.row(i);
                let new_idx = if prefix_same {
                    Some(i)
                } else {
                    index.position(&old.identity)
                };
                if let Some(new_idx) = new_idx {
                    if !exact_core_eval::equivalent(&old.item, &items[new_idx].item) {
                        self.invalidate_row(&mut index, &old.identity)
                            .map_err(corrupt)?;
                        if prefix_same {
                            self.measured_reads.forget(i);
                        }
                    }
                }
            }
        }
        if let (Some(anchor), Some((port, ..))) = (anchor, self.port) {
            let moved = self.pending_reorder_drop.take().is_some_and(|(source, _)| {
                (0..old_len).position(|i| self.row(i).identity == source)
                    != items.iter().position(|r| r.identity == source)
            });
            if moved {
                self.offset = self.offset.clamp(-index.leading(), index.max_offset(port));
            } else {
                let restored = index
                    .restore_anchor(&anchor, port, |old| index.position(&self.row(old).identity))
                    .map_err(corrupt)?;
                self.apply_anchor(restored);
            }
        }
        let keys = items.len() as u64;
        self.duplicates = items.iter().any(|r| r.identity.starts_with('d'));
        self.items = Rc::new(items);
        (self.prefix, self.suffix) = Default::default();
        (self.staged_prefix, self.staged_suffix) = (Vec::new(), Vec::new());
        (self.staged_pop_front, self.staged_pop_back) = (0, 0);
        Ok((keys, visits))
    }
    fn revive(&self, index: &mut SizeIndex, key: &str) -> Result<(), IndexError> {
        if let Some(i) = index.position(key) {
            let token = index
                .measurement_token_at(i)
                .expect("position has an epoch");
            index.set_measured_height_at(i, token, self.options.estimate)?;
        }
        Ok(())
    }
    fn invalidate(&mut self, index: &mut SizeIndex) -> Result<(), IndexError> {
        self.measured_reads = MeasuredReads {
            reset: true,
            ..MeasuredReads::default()
        };
        #[cfg(test)]
        {
            self.whole_invalidations += 1;
        }
        let keys = self.zeroes.borrow_mut().take();
        for key in &keys {
            self.revive(index, key)?;
        }
        index.invalidate_all()
    }
    fn children(&self) -> Result<Vec<Child>, Trap> {
        self.window_children().map(|(children, _)| children)
    }
    fn window_children(&self) -> Result<(Vec<Child>, [Range<usize>; 2]), Trap> {
        let index = self.index.borrow();
        if index.total_height() * 64. > f64::from(i32::MAX) {
            return Err(
                Trap::Constraint(crate::lists::EXTENT).at(ReadSite::Region(self.site.region))
            );
        }
        // Keep a complete initial page addressable across authored layout reads.
        let port = self.port;
        #[cfg(not(exact_core_product))]
        let port = port.filter(|_| !self.keep_initial_page || index.len() > self.options.initial);
        let initial = 0..self.options.initial.min(index.len());
        let mut host = 0..0;
        let (ranges, overscan) = match port {
            None => (vec![initial.clone()], initial),
            Some((port, ..)) => {
                let mut window = self.row_window(&index, port).map_err(corrupt)?;
                if let Some(at) = self.deferred_offset() {
                    let band = index.host_band(at, port).map_err(corrupt)?;
                    host = index.cover(&mut window, band);
                }
                (window.segments, window.overscan)
            }
        };
        let rows = ranges.iter().map(Range::len).sum::<usize>();
        let (mut children, mut cursor, mut space) =
            (Vec::with_capacity(rows + ranges.len() + 1), 0, 0);
        for Range { start, end } in ranges.into_iter().chain([index.len()..index.len()]) {
            if start > cursor {
                let gap = index.prefix(start).unwrap() - index.prefix(cursor).unwrap();
                if gap > 0. {
                    children.push(Child::Space(space, gap));
                    space += 1;
                }
            }
            children.extend((start..end).map(Child::Row));
            cursor = end;
        }
        Ok((children, [overscan, host]))
    }
    fn placed(&mut self, turn: &Turn<'_>, parent: SlotId) {
        let slots = turn.collection(parent).expect("list collection").iter();
        for (m, slot) in Rc::make_mut(&mut self.mounted).iter_mut().zip(slots) {
            m.slot = Some(slot);
        }
    }
    fn mount_key(&self, child: Child) -> MountKey<'_> {
        match child {
            Child::Space(i, _) => MountKey::Space(i),
            Child::Row(i) => MountKey::Row(&self.row(i).identity),
        }
    }
    fn key(&self, child: Child) -> String {
        match self.mount_key(child) {
            MountKey::Space(i) => format!("gap/{i}"),
            MountKey::Row(key) => format!("row/{key}"),
        }
    }
    fn charge_row(&self, total: usize, row: usize, limit: usize) -> Result<usize, Trap> {
        let bytes = total.saturating_add(row);
        if bytes > limit {
            return Err(Trap::ValueTooLarge { pc: 0 }.at(ReadSite::Region(self.site.region)));
        }
        Ok(bytes)
    }

    fn prior_mounts<'a>(&'a self, old: &'a List) -> impl FnMut(Child) -> Option<usize> + 'a {
        // Rows and spacers each arrive in increasing order. A change in
        // gap size preserves its ordinal even when the adjacent rows change.
        // End-only additions or trims shift surviving row indices by a constant.
        let shifted = Rc::ptr_eq(&self.items, &old.items)
            && Rc::ptr_eq(&self.prefix, &old.prefix)
            && Rc::ptr_eq(&self.suffix, &old.suffix)
            && old.staged_prefix.is_empty()
            && old.staged_suffix.is_empty()
            && old.staged_pop_front + old.staged_pop_back == 0
            && (self.staged_prefix.is_empty() && self.staged_suffix.is_empty()
                || self.staged_pop_front + self.staged_pop_back == 0);
        let (new_start, new_end, old_start) = (
            self.staged_prefix.len(),
            self.len() - self.staged_suffix.len(),
            self.staged_pop_front,
        );
        let mut entries: Vec<_> = if !shifted && !old.mounted.is_empty() {
            old.mounted
                .iter()
                .enumerate()
                .map(|(i, m)| (old.mount_key(m.child), i))
                .collect()
        } else {
            Vec::new()
        };
        entries.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        let mounts = |want_row| {
            old.mounted
                .iter()
                .enumerate()
                .filter_map(move |(at, m)| match m.child {
                    Child::Row(i) if want_row => Some((i, at)),
                    Child::Space(i, _) if !want_row => Some((i, at)),
                    _ => None,
                })
                .peekable()
        };
        let (mut rows, mut spaces) = (mounts(true), mounts(false));
        move |child| {
            if !shifted {
                let key = self.mount_key(child);
                return entries
                    .binary_search_by(|(k, _)| k.cmp(&key))
                    .ok()
                    .map(|at| entries[at].1);
            }
            let (cursor, index) = match child {
                Child::Row(i) if i < new_start || i >= new_end => return None,
                Child::Row(i) => (&mut rows, i - new_start + old_start),
                Child::Space(i, _) => (&mut spaces, i),
            };
            while let Some((i, at)) = cursor.next_if(|(i, _)| *i <= index) {
                if i == index {
                    return Some(at);
                }
            }
            None
        }
    }

    fn realize(
        &self,
        window: Vec<Child>,
        old: &List,
        program: &rows::Program<'_>,
        p: &Plan,
        scope: &mut dyn Scope,
        changed: &BTreeSet<usize>,
        previous: &Instances<Value>,
        writes: &LocalWrites<Value>,
        enclosing_changed: bool,
        limit: usize,
    ) -> Result<Realized, Trap> {
        let mut prior_mount = self.prior_mounts(old);
        let mut live = Instances::default();
        let mut bytes = 0;
        let replaced_order = !Rc::ptr_eq(&self.items, &old.items);
        #[cfg(debug_assertions)]
        let mut item_comparisons = 0;
        let mut children = Vec::with_capacity(window.len());
        let mut scratch = exact_core_eval::Scratch::default();
        for child in window {
            let prior = prior_mount(child);
            let held = prior.map(|at| &old.mounted[at]);
            let update = match (held.map(|m| m.child), child) {
                (Some(Child::Row(a)), Child::Row(b)) => {
                    let incoming = if replaced_order {
                        Some(self.row(b))
                    } else if !self.fresh.is_empty() {
                        self.fresh
                            .binary_search_by_key(&b, |(i, _)| *i)
                            .ok()
                            .map(|at| &self.fresh[at].1)
                    } else {
                        None
                    };
                    #[cfg(all(test, debug_assertions))]
                    let incoming = incoming.or_else(|| {
                        (self.compare_unchanged && !self.fresh.is_empty()).then(|| self.row(b))
                    });
                    a != b && program.positions
                        || incoming.is_some_and(|row| {
                            #[cfg(debug_assertions)]
                            {
                                item_comparisons += 1;
                            }
                            !exact_core_eval::equivalent(&row.item, &old.row(a).item)
                        })
                        || enclosing_changed
                        || self.row_written(b, writes)
                        || (!changed.is_empty()
                            && held.is_some_and(|m| {
                                m.facts.changed(self, b, p, scope, &mut scratch, changed)
                            }))
                }
                (a, b) => a != Some(b),
            };
            let rendered = if update {
                let left = limit.saturating_sub(bytes);
                Some(self.render(child, program, p, scope, previous, writes, &mut live, left)?)
            } else {
                None
            };
            let row = rendered
                .as_ref()
                .map_or_else(|| held.unwrap().facts.bytes, |r| r.facts.bytes);
            bytes = self.charge_row(bytes, row, limit)?;
            children.push((child, prior, rendered));
        }
        Ok(Realized {
            children,
            bytes,
            live,
            #[cfg(debug_assertions)]
            item_comparisons,
        })
    }

    fn place(
        mut self,
        old: &List,
        program: &rows::Program<'_>,
        turn: &mut Turn<'_>,
        parent: SlotId,
        previous: &Instances<Value>,
        realized: Realized,
    ) -> Result<Patch, rows::Failure> {
        #[cfg(test)]
        let mut rendered = 0;
        let Realized {
            children,
            bytes,
            mut live,
            #[cfg(debug_assertions)]
            item_comparisons,
        } = realized;
        #[cfg(debug_assertions)]
        turn.table_work()
            .count(|count| count.window_item_comparisons += item_comparisons);
        self.bytes = bytes;
        let (mut survivors, mut rendered_rows, mut in_order, mut last_prior) = (0, 0, true, None);
        for (_, prior, fresh) in &children {
            if let Some(at) = *prior {
                in_order &= last_prior.is_none_or(|prev| prev < at);
                last_prior = Some(at);
                survivors += 1;
            }
            rendered_rows += usize::from(fresh.is_some());
        }
        let retained = (!in_order).then(|| {
            let mut flags = vec![false; old.mounted.len()];
            children
                .iter()
                .filter_map(|(_, p, _)| *p)
                .for_each(|at| flags[at] = true);
            flags
        });
        let (track_removed, departed) = (previous.len() > 0, old.mounted.len() - survivors);
        let mut order = Vec::with_capacity(if in_order { 0 } else { survivors });
        let mut removed = Vec::with_capacity(if track_removed { departed } else { 0 });
        let mut dropped = Vec::with_capacity(departed * 8);
        let mut edits = Vec::with_capacity(departed + rendered_rows);
        let (mut walk, mut updated, mut updated_nodes) =
            (generations::Walk::default(), Vec::new(), Vec::new());
        let mut kept = children.iter().filter_map(|(_, p, _)| *p).peekable();
        for (at, m) in old.mounted.iter().enumerate() {
            let id = m.slot.unwrap();
            if in_order && kept.next_if_eq(&at).is_some() {
                continue;
            }
            if retained.as_ref().is_some_and(|flags| flags[at]) {
                order.push(id);
                continue;
            }
            edits.push(Placed::Delete(id));
            dropped.extend(walk.subtree(turn, id));
            if track_removed {
                if let Child::Row(i) = m.child {
                    removed.push(address(&self.site.path, &old.row(i).identity));
                }
            }
        }
        let mut mounted = Vec::with_capacity(children.len());
        let (mut saw_same_as_old, mut next_reads, mut rank) = (false, None::<BTreeSet<usize>>, 0);
        for (i, (child, prior, fresh)) in children.into_iter().enumerate() {
            let held = prior.map(|at| &old.mounted[at]);
            let slot = held.and_then(|m| m.slot);
            if let Some(id) = slot.filter(|_| !in_order) {
                if order[rank] != id {
                    let offset = order[rank..].iter().position(|v| *v == id).unwrap();
                    order[rank..=rank + offset].rotate_right(1);
                    edits.push(Placed::Move { id, to: i as u32 });
                }
                rank += 1;
            }
            let facts = if let Some(RenderedChild { node, facts }) = fresh {
                if let (Some(id), Child::Row(i)) = (slot, child) {
                    if track_removed {
                        removed.push(address(&self.site.path, &self.row(i).identity));
                    }
                    let start = updated_nodes.len();
                    updated_nodes.extend(walk.subtree(turn, id));
                    updated.push((id, start..updated_nodes.len()));
                    self.remeasure = true;
                }
                #[cfg(test)]
                {
                    rendered += rows::subtree_size(core::slice::from_ref(&node));
                }
                edits.push(match slot {
                    Some(id) => Placed::Update { id, node },
                    None => Placed::Insert { at: i as u32, node },
                });
                turn.table_work()
                    .count(|c| c.rows_rendered += u64::from(matches!(child, Child::Row(_))));
                Rc::new(facts)
            } else {
                if let (Some(Child::Row(a)), Child::Row(b)) = (held.map(|m| m.child), child) {
                    if a != b || self.len() != old.len() {
                        tree::publish_fields(
                            turn,
                            slot.unwrap(),
                            nodes::fields(&self, child),
                            previous,
                            &mut live,
                            crate::held,
                            program.publish,
                        )?;
                    }
                }
                Rc::clone(&held.unwrap().facts)
            };
            let reads = facts.reads();
            if !reads.is_empty() {
                if next_reads.is_none() && *reads == *self.body_reads {
                    saw_same_as_old = true;
                } else {
                    next_reads
                        .get_or_insert_with(|| {
                            saw_same_as_old
                                .then(|| (*self.body_reads).clone())
                                .unwrap_or_default()
                        })
                        .extend(reads);
                }
            }
            mounted.push(Mounted { child, slot, facts });
        }
        match next_reads {
            None if saw_same_as_old || self.body_reads.is_empty() => {}
            None => self.body_reads = Default::default(),
            Some(reads) if reads == *self.body_reads => {}
            Some(reads) => self.body_reads = Rc::new(reads),
        }
        let inserted = tree::place_prepared(
            turn,
            parent,
            edits,
            previous,
            &mut live,
            Value::text,
            crate::held,
            program.publish,
            None::<fn(&str, SlotId) -> bool>,
            Some(crate::baked::scalar),
        )?;
        if !inserted.is_empty() || !dropped.is_empty() || !updated.is_empty() {
            let mounts = Rc::make_mut(&mut self.mounts);
            let mut after = Vec::new();
            for (root, range) in updated {
                after.clear();
                for id in walk.subtree(turn, root) {
                    after.push(id);
                    mounts.keep_or_take(id);
                }
                let before = &updated_nodes[range];
                if before != after.as_slice() {
                    after.sort_unstable();
                    dropped.extend(
                        before
                            .iter()
                            .copied()
                            .filter(|id| after.binary_search(id).is_err()),
                    );
                }
            }
            mounts.exchange(&mut mounted, inserted, &dropped, &mut walk, turn);
        }
        self.mounted = Rc::new(mounted);
        Ok(Patch {
            index_turn: None,
            #[cfg(test)]
            rendered,
            list: self,
            live: previous.staged(&removed, &dropped, live),
        })
    }

    fn row_written(&self, index: usize, writes: &LocalWrites<Value>) -> bool {
        if writes.is_empty() {
            return false;
        }
        let path = address(&self.site.path, &self.row(index).identity);
        writes
            .range::<str, _>((Bound::Included(path.as_str()), Bound::Unbounded))
            .next()
            .is_some_and(|(key, _)| key == &path || below(&path, key))
    }
}

impl<const DATA: bool, const SELECT: u32> Session<DATA, SELECT> {
    pub(in crate::state) fn windows(&self) -> Option<&Windows> {
        if const { SELECT & crate::WINDOWS == 0 } {
            return None;
        }
        self.state.as_ref()?.region.as_ref()?.windows()
    }

    pub fn shown_target(
        &self,
        numbers: &exact_core::scene_names::NodeNumbers,
        node: u32,
        generation: u32,
    ) -> Option<SlotId> {
        let reader = self.reader();
        if const { SELECT & crate::WINDOWS != 0 } {
            let id = numbers.resolve(&reader, node)?;
            if let Some(stamp) = self.style_reader().list_generation(id) {
                return (stamp == generation).then_some(id);
            }
        }
        numbers.target(&reader, node, generation)
    }
}

#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod revealed_tests;
#[cfg(test)]
mod work_tests;
