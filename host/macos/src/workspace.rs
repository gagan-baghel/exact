//! Manifest opt-ins for the native document workspace (LLP 1115.002).
use crate::MacosAppConfig;
use exact_apple_tool::reject_if;
use exact_plan::Plan;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub panes: Vec<String>,
    pub dividers: Vec<String>,
    pub rows: String,
    pub unsaved_indicator: Option<String>,
    pub document_field: String,
    pub document_title: String,
}

impl WorkspaceConfig {
    fn identifiers(&self) -> impl Iterator<Item = &String> {
        self.panes
            .iter()
            .chain(&self.dividers)
            .chain([&self.rows, &self.document_field, &self.document_title])
            .chain(&self.unsaved_indicator)
    }

    pub(crate) fn validate(&self) -> Result<BTreeSet<&str>, String> {
        reject_if!(self.panes.len() < 2 || self.dividers.len() + 1 != self.panes.len() =>
            "host.macos.workspace needs two or more panes with one divider between adjacent panes");
        let mut names = BTreeSet::new();
        for id in self.identifiers() {
            reject_if!(id.trim().is_empty() || id.contains(char::is_control) || !names.insert(id.as_str()) =>
                "host.macos.workspace must reference distinct, nonempty testId values");
        }
        Ok(names)
    }
}

impl MacosAppConfig {
    pub fn validate_workspace(&self, plan: &Plan) -> Result<(), String> {
        self.workspace_columns(plan).map(drop)
    }

    pub(crate) fn workspace_columns(&self, plan: &Plan) -> Result<Vec<String>, String> {
        use exact_core_plan::{native_tables::workspace_columns, node_bindings, BindingKey};
        use exact_schema::{NodeType, PropId};
        use NodeType::{Control, TextInput, View};
        let Some(w) = &self.workspace else {
            return Ok(Vec::new());
        };
        let mut missing = w.validate()?;
        let mut columns = Vec::new();
        for (index, node) in plan.nodes.iter().enumerate() {
            let property = |prop| {
                node_bindings(plan, &node)
                    .find(|b| b.is_prop(prop))
                    .and_then(|b| b.direct_text(plan))
            };
            let Some(id) = property(PropId::TestId) else {
                continue;
            };
            if !missing.remove(id) {
                reject_if!(w.identifiers().any(|name| name == id) =>
                    "host.macos.workspace testId {id:?} occurs more than once");
                continue;
            }
            let kind = NodeType::from_wire(node.node_type);
            let ty = property(PropId::Type);
            let (valid, description) = if w.rows == id {
                columns = workspace_columns(plan, exact_plan::NodesId(index as u32))
                    .map_err(|e| format!("host.macos.workspace.rows {id:?}: {e}"))?;
                continue;
            } else if w.panes.iter().any(|s| s == id) {
                (kind == Some(View), "pane")
            } else if w.dividers.iter().any(|s| s == id) {
                (kind == Some(Control) && ty == Some("range"), "range input")
            } else if w.unsaved_indicator.as_deref() == Some(id) {
                continue;
            } else {
                (
                    kind == Some(TextInput) && ty != Some("password"),
                    "text field",
                )
            };
            reject_if!(!valid =>
                "host.macos.workspace testId {id:?} requires a {description}, found {kind:?} {ty:?}");
        }
        if let Some(id) = missing.first() {
            return Err(format!(
                "host.macos.workspace references missing literal testId {id:?}"
            ));
        }
        Ok(columns)
    }
}
