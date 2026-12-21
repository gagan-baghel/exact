//! Style locations share the plan-bound development table (LLP 1172.020 E10).
use super::{Origin, SourceMap};
use contract_syntax::Span;
use exact_kernel_style::StyleId;

impl SourceMap {
    /// Select the value after the attribute name, through the last token
    /// recorded by the parser even when the expression spans lines.
    pub fn attribute_value_range(&self, span: Span, display: &str) -> Option<exact_diag::Range> {
        let (_, text, _) = self.source_at(span)?;
        let (_, name_end) = crate::edits::span_byte_range(text, span)?;
        let (_, end) = crate::edits::span_byte_range(text, self.end(span))?;
        let value = text
            .get(name_end..end)?
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        Some(exact_diag::Range::in_text(
            display,
            text,
            end - value.len(),
            end,
        ))
    }

    /// The authored attribute and its range, before shorthand expansion.
    pub(crate) fn binding_location(
        &self,
        node: usize,
        binding: &exact_plan::BindingsRow,
    ) -> Option<(&str, exact_diag::Range)> {
        let (file, span) = self.binding_source(node, binding.kind, binding.id)?;
        let (_, text, _) = self.source_at(span)?;
        let (start, end) = crate::edits::span_byte_range(text, span)?;
        let file = file.strip_prefix(self.compiled_app_root()).ok()?.to_str()?;
        let range = exact_diag::Range::in_text(file, text, start, end);
        Some((text.get(start..end)?, range))
    }

    /// The spelling and source count for a style with its own longhand.
    /// The parser records one extent per declaration before components and
    /// classes expand, including declarations in imported editor buffers.
    pub fn style_declaration_count(&self, row: StyleId) -> Option<(&'static str, usize)> {
        use contract_lower::{style_names::STYLE_NAMES, tags::AttrTarget};
        let &(name, _, _) = STYLE_NAMES
            .iter()
            .find(|(_, _, target)| matches!(target, AttrTarget::Styles([id]) if *id == row))?;
        if !self.compiled_sources().any(|(_, text)| text.contains(name)) {
            return Some((name, 0));
        }
        let mut lines = Default::default();
        let count = self
            .sites
            .extents
            .keys()
            .filter_map(|&span| {
                let (_, text, _) = self.source_at(span)?;
                let [start, end] = self.source_range(span, span, &mut lines).ok()?;
                text.get(start as usize..end as usize)
            })
            .filter(|&token| token == name)
            .count();
        Some((name, count))
    }

    /// Style rows recorded for this node, including dial reads omitted from the plan.
    pub fn style_rows(&self, node: usize) -> impl Iterator<Item = StyleId> + '_ {
        self.sites.nodes.get(node).into_iter().flat_map(|site| {
            let omitted = site.omitted.iter().map(|r| r.0);
            site.rows.iter().map(|r| r.0).chain(omitted)
        })
    }

    /// Kinds 3/4/5 are authored/shared/default bindings. Kind 6 holds token links.
    pub(super) fn style_sites(&self, bytes: &[u8]) -> Result<Vec<(u8, u64, Span, Span)>, String> {
        let mut rows = vec![];
        for (node, site) in self.sites.nodes.iter().enumerate() {
            for (row, origin) in &site.rows {
                let id = ((node as u64) << 32) | *row as u64;
                let written = origin.written();
                let span = written.map_or(site.span, |w| w.span);
                let end = self.sites.extents.get(&span).copied().unwrap_or(span);
                let kind = match origin {
                    Origin::Own(Some(_)) => 3,
                    Origin::Class(_, Some(_)) => 4,
                    _ => 5,
                };
                rows.push((kind, id, span, end));
                if kind == 4 {
                    rows.push((7, id, site.span, site.end));
                }
            }
        }
        let plan = exact_plan::Plan::decode(bytes).map_err(|e| e.to_string())?;
        for (source, text) in self.sources.texts.iter().enumerate() {
            if !self
                .sources
                .home(source)
                .is_some_and(|p| p.ends_with(".forma"))
            {
                continue;
            }
            let design = exact_forma::parse(text).map_err(|e| format!("{e:?}"))?;
            for (index, token) in plan.theme.iter().enumerate() {
                let name = plan.str(token.name);
                let mut links = vec![];
                token_links(&design, name, &mut vec![], &mut links);
                for (link, (line, col)) in links.into_iter().enumerate() {
                    let end = text
                        .lines()
                        .nth(line.saturating_sub(1) as usize)
                        .ok_or("a token's source line is absent")?
                        .len() as u32
                        + 1;
                    let span = Span::at(line, col, end, source as u32);
                    rows.push((6, ((index as u64) << 32) | link as u64, span, span));
                }
            }
        }
        Ok(rows)
    }
}

fn token_links(
    design: &exact_forma::Design,
    name: &str,
    seen: &mut Vec<String>,
    out: &mut Vec<(u32, u32)>,
) {
    if seen.iter().any(|s| s == name) {
        return;
    }
    seen.push(name.into());
    let found = design
        .tokens
        .iter()
        .chain(&design.params)
        .find(|t| t.name.value == name)
        .map(|t| (&t.name, &t.value))
        .or_else(|| {
            design
                .dials
                .iter()
                .find(|d| d.name.value == name)
                .map(|d| (&d.name, &d.value))
        });
    let Some((at, value)) = found else {
        return;
    };
    out.push((at.line, at.col));
    for word in value
        .value
        .split(|c: char| !c.is_alphanumeric() && !"._-".contains(c))
    {
        token_links(design, word, seen, out);
    }
}
