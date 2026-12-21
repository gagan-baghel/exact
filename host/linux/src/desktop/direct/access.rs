//! Publish the visible controls only while an assistive client needs the tree.
use super::*;
use accesskit::{
    Action as Request, ActionData, ActionRequest, Node, NodeId, Role, TextPosition, TextSelection,
    TreeId, TreeInfo, TreeUpdate,
};
use accesskit_unix::Adapter;
use std::time::{Duration, Instant};

#[derive(Default)]
struct ScrollUpdates {
    next: Option<Instant>,
    pending: bool,
}

impl ScrollUpdates {
    fn deadline(&self) -> Option<Instant> {
        self.next.filter(|_| self.pending)
    }

    fn publish(&mut self, passive: bool, now: Instant) -> bool {
        self.pending = passive && self.next.is_some_and(|at| now < at);
        if self.pending {
            return false;
        }
        self.next = passive.then(|| now + Duration::from_millis(32));
        true
    }
}

fn named(role: Role, name: &str) -> Node {
    let mut node = Node::new(role);
    if role == Role::Label {
        node.set_value(name);
    } else {
        node.set_label(name);
        node.add_action(Request::Focus);
    }
    if role == Role::Button {
        node.add_action(Request::Click);
    }
    node
}

const ROOT: NodeId = NodeId(1);
#[derive(Clone)]
struct Notify(Sender<Option<ActionRequest>>, Waker);
impl accesskit::ActivationHandler for Notify {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self.0.send(None);
        self.1.wake_by_ref();
        None
    }
}
impl accesskit::ActionHandler for Notify {
    fn do_action(&mut self, r: ActionRequest) {
        let _ = self.0.send(Some(r));
        self.1.wake_by_ref();
    }
}
impl accesskit::DeactivationHandler for Notify {
    fn deactivate_accessibility(&mut self) {}
}

// A field keeps its accessible identity across edits. A selection refers
// to the particular text and editor that were exposed to the reader.
struct Field {
    run: NodeId,
    session: Option<u64>,
    value: String,
}

fn selected_bytes(value: &str, run: NodeId, selection: TextSelection) -> Option<(usize, usize)> {
    let offset = |position: TextPosition| {
        if position.node != run {
            return None;
        }
        value
            .char_indices()
            .map(|(i, _)| i)
            .chain([value.len()])
            .nth(position.character_index)
    };
    Some((offset(selection.anchor)?, offset(selection.focus)?))
}

impl Field {
    fn expose(&self, node: &mut Node, editor: Option<&Editor>) -> Node {
        let mut text = Node::new(Role::TextRun);
        text.set_value(self.value.clone());
        text.set_character_lengths(
            self.value
                .chars()
                .map(|ch| ch.len_utf8() as u8)
                .collect::<Vec<_>>(),
        );
        text.set_word_starts(interaction::word_starts(
            &self.value,
            text.character_lengths().len(),
        ));
        node.push_child(self.run);
        if !node.is_disabled() {
            node.add_action(Request::SetTextSelection);
        }
        if let Some(editor) = editor {
            let position = |i| TextPosition {
                node: self.run,
                character_index: self.value[..i].chars().count(),
            };
            node.set_text_selection(TextSelection {
                anchor: position(editor.anchor),
                focus: position(editor.cursor),
            });
        }
        text
    }
}

pub(super) struct Bridge {
    adapter: Adapter,
    updates: ScrollUpdates,
    requests: mpsc::Receiver<Option<ActionRequest>>,
    seen: HashMap<Hit, NodeId>,
    fields: HashMap<Target, Field>,
    next: u64,
    name: String,
}
impl Bridge {
    pub fn new(name: &str, waker: Waker, active: bool) -> Self {
        let (send, requests) = mpsc::channel();
        let n = Notify(send, waker);
        let mut adapter = Adapter::new(n.clone(), n.clone(), n);
        adapter.update_window_focus_state(active);
        Self {
            adapter,
            updates: ScrollUpdates::default(),
            requests,
            seen: HashMap::new(),
            fields: HashMap::new(),
            next: ROOT.0 + 1,
            name: name.to_string(),
        }
    }
    pub fn window_focus(&mut self, active: bool) {
        self.adapter.update_window_focus_state(active);
    }
    pub fn changed(&mut self, owner: Target, focus: Option<Hit>, next: Option<Hit>) {
        let retained = focus.and_then(|hit| self.seen.get(&hit).copied());
        self.seen
            .retain(|h, _| !matches!(h,Hit::Row(t,_) if *t==owner));
        if let (Some(id), Some(to)) = (retained, next) {
            self.seen.insert(to, id);
        }
    }
    pub fn publish(&mut self, model: &Model, passive: bool) {
        if !self
            .updates
            .publish(passive && !self.seen.is_empty(), Instant::now())
        {
            return;
        }
        let mut active = false;
        self.adapter.update_if_active(|| {
            active = true;
            let mut root = Node::new(Role::Window);
            root.set_label(self.name.clone());
            let (w, h) = model.viewport;
            root.set_bounds(accesskit::Rect::new(0., 0., w.into(), h.into()));
            let mut nodes = Vec::new();
            let mut current = HashMap::new();
            let mut editors = HashMap::new();
            let mut focus = ROOT;
            let mut add = |hit: Hit, mut node: Node, r: Rect| {
                let id = *self.seen.entry(hit).or_insert_with(|| {
                    let id = NodeId(self.next);
                    self.next += 1;
                    id
                });
                node.set_bounds(accesskit::Rect::new(
                    r.x.into(),
                    r.y.into(),
                    (r.x + r.w).into(),
                    (r.y + r.h).into(),
                ));
                if Some(hit) == model.focused {
                    focus = id;
                }
                if let (Hit::Control(target), Role::TextInput) = (hit, node.role()) {
                    let editor = model.editor.as_ref().filter(|e| e.target == target);
                    let value = node.value().unwrap_or_default();
                    let session = editor.map(|e| e.session);
                    let field = self
                        .fields
                        .remove(&target)
                        .filter(|f| f.session == session && f.value == value)
                        .unwrap_or_else(|| {
                            let run = NodeId(self.next);
                            self.next += 1;
                            Field {
                                run,
                                value: value.to_owned(),
                                session,
                            }
                        });
                    let mut text = field.expose(&mut node, editor);
                    if editor.is_none_or(|e| e.mark.is_none()) {
                        model.locate_text(target, &field.value, &mut text);
                    }
                    nodes.push((field.run, text));
                    editors.insert(target, field);
                }
                root.push_child(id);
                current.insert(hit, id);
                nodes.push((id, node));
            };
            for p in &model.placed {
                if p.clip.w <= 0 || p.clip.h <= 0 {
                    continue;
                }
                let c = &model.frame.controls[p.index];
                if let Some(data) = c.port.as_ref().and_then(|p| p.program.as_ref()) {
                    let h = data.height;
                    let top = model.top(c.target);
                    for i in data.visible(top, p.rect.h) {
                        let mut node = named(Role::Button, data.rows[i].name());
                        node.set_position_in_set(i + 1);
                        node.set_size_of_set(data.rows.len());
                        let r = Rect::new(p.rect.x, p.rect.y + i as i32 * h - top, p.rect.w, h);
                        add(Hit::Row(c.target, i), node, r.intersect(p.clip));
                    }
                    continue;
                }
                let name = if c.name.is_empty() { &c.title } else { &c.name };
                let mut node = match c.kind {
                    Kind::Field => {
                        let mut field = named(Role::TextInput, name);
                        field.set_value(model.field_value(c));
                        field
                    }
                    Kind::Button | Kind::Pressable => named(Role::Button, name),
                    Kind::Text => named(Role::Label, name),
                    _ => continue,
                };
                if !c.enabled {
                    node.set_disabled();
                }
                add(Hit::Control(c.target), node, p.clip);
            }
            self.seen = current;
            self.fields = editors;
            nodes.insert(0, (ROOT, root));
            TreeUpdate {
                nodes,
                tree: Some(TreeInfo::new(ROOT)),
                tree_id: TreeId::ROOT,
                focus,
            }
        });
        if !active {
            self.seen.clear();
            self.fields.clear();
        }
    }
}
impl Model {
    pub fn access_deadline(&self) -> Option<Instant> {
        self.bridge.as_ref()?.updates.deadline()
    }
    pub fn accessibility(&mut self) {
        if self
            .access_deadline()
            .is_some_and(|at| Instant::now() >= at)
        {
            self.publish_access(true);
        }
        while let Some(request) = self
            .bridge
            .as_ref()
            .and_then(|b| b.requests.try_recv().ok())
        {
            // Reconcile row identities before resolving a request from a previous
            // viewport. A button that has scrolled out cannot accept the action.
            if self.dirty || self.access_deadline().is_some() {
                self.publish_access(false);
            }
            let Some(r) = request else {
                self.passive_scroll = false;
                if self.frame.size != (0, 0) {
                    self.dirty = true;
                }
                continue;
            };
            if r.target_tree != TreeId::ROOT {
                continue;
            }
            let Some(hit) = self.bridge.as_ref().and_then(|b| {
                b.seen
                    .iter()
                    .find(|(_, id)| **id == r.target_node)
                    .map(|(h, _)| *h)
            }) else {
                continue;
            };
            if let Hit::Control(t) = hit {
                if !self.frame.controls.iter().any(|c| {
                    c.target == t
                        && c.enabled
                        && !c.hidden
                        && matches!(c.kind, Kind::Field | Kind::Pressable | Kind::Button)
                }) {
                    continue;
                }
            }
            match r.action {
                Request::SetTextSelection => {
                    let (Hit::Control(t), Some(ActionData::SetTextSelection(selection))) =
                        (hit, r.data)
                    else {
                        continue;
                    };
                    let Some(field) = self.bridge.as_ref().and_then(|b| b.fields.get(&t)) else {
                        continue;
                    };
                    let Some((anchor, cursor)) = selected_bytes(&field.value, field.run, selection)
                    else {
                        continue;
                    };
                    self.keyboard_focus = true;
                    self.focus(Some(hit));
                    if let Some(e) = self.editor.as_mut().filter(|e| e.target == t) {
                        e.cancel_mark();
                        e.anchor = anchor;
                        e.cursor = cursor;
                        self.dirty = true;
                    }
                }
                Request::Focus => {
                    self.keyboard_focus = true;
                    self.focus(Some(hit));
                }
                Request::Click => {
                    self.focus(Some(hit));
                    if self.editor.is_none() {
                        self.activate(hit);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
