use super::{emit_for_with_sites, Admission, AdmissionHost, StyleColumn, DYNAMIC_LITERAL_COLOURS};
use exact_plan::{BindingsId, EventKind::Scrolldragstart, Plan};
use std::{collections::BTreeSet, fmt::Write};

/// Emit product-scoped links for a target native archive whose `exact_native` /
/// `exact_scene_admission` cfgs are known at build time (independent of the host tool's cfgs).
pub fn emit_native(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
) -> Result<String, String> {
    emit_native_with_colours(p, with_images, tier2, native, scene_admission, false)
}

/// Like [`emit_native`], optionally forcing literal-colour admission (`literal_colours = true`)
/// for target archives compiled with `--cfg exact_no_scene_colours` (`LLP 1252` D2.2).
pub fn emit_native_with_colours(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    native: bool,
    scene_admission: bool,
    literal_colours: bool,
) -> Result<String, String> {
    let native_cfg = native.then_some(NativeTarget {
        scene_admission: Some(scene_admission),
        host: AdmissionHost::Portable,
    });
    emit_for(
        p,
        false,
        with_images,
        tier2,
        native_cfg,
        literal_colours,
        false,
    )
    .map(|(src, _)| src)
}

#[derive(Clone, Copy)]
pub(super) struct NativeTarget {
    pub scene_admission: Option<bool>,
    pub host: AdmissionHost,
}

// Both Apple archives use literal colours. Development builds select the
// same presenters as release builds and supply their own expression bodies.
macro_rules! apple_emitter {
    ($name:ident, $host:ident, $development:literal) => {
        pub fn $name(
            p: &Plan,
            with_images: bool,
            tier2: bool,
            native: bool,
            scene_admission: bool,
        ) -> Result<String, String> {
            let target = Some(NativeTarget {
                scene_admission: native.then_some(scene_admission),
                host: AdmissionHost::$host,
            });
            emit_for(p, false, with_images, tier2, target, true, $development).map(|(src, _)| src)
        }
    };
}

apple_emitter!(emit_uikit, UIKit, false);
apple_emitter!(emit_uikit_development, UIKit, true);
apple_emitter!(emit_appkit, AppKit, false);
apple_emitter!(emit_appkit_development, AppKit, true);

/// Return the generated links and their property mask for archive selection.
pub fn emit_apple_with_sites(
    p: &Plan,
    with_images: bool,
    tier2: bool,
    host: AdmissionHost,
    scene_admission: Option<bool>,
    development: bool,
    paint_gaps: &mut Vec<BindingsId>,
) -> Result<(String, u32), String> {
    paint_gaps.clear();
    emit_for_with_sites(
        p,
        false,
        with_images,
        tier2,
        Some(NativeTarget {
            scene_admission,
            host,
        }),
        true,
        development,
        paint_gaps,
    )
    .map(|(src, _, mask)| (src, mask))
}

/// Android supplies its native selection via the tool's own build configuration.
pub fn emit_module_development(p: &Plan, images: bool, tier2: bool) -> Result<String, String> {
    super::emit_current(p, images, tier2, true)
}

/// Select the reader for replacement plans before compiling the product.
pub fn enable_plan_updates(links: &mut String) {
    use exact_plan::code_links::header;
    if links.starts_with(header(false)) {
        links.replace_range(..header(false).len(), header(true));
    } else {
        assert!(links.starts_with(header(true)), "regenerate the core links");
    }
}

pub(super) fn body_links(p: &Plan, session: bool, development: bool) -> Result<String, String> {
    let mut out = String::from(exact_plan::code_links::header(
        development || p.needs_code_paging(),
    ));
    let mut bodies = BTreeSet::new();
    if session {
        p.each_code(&mut |row| {
            if row.len > 0 {
                bodies.insert(p.code_at(row));
            }
        });
    }
    // Local packages can relocate every string operand without changing a host feature.
    // Validate the same code as a release, then resolve it from the current plan on boot.
    if session && development {
        for bytes in bodies {
            exact_core_eval::lower(&bytes)?;
        }
        out.push_str("exact_core_plan::Links {\n    body: exact_core_plan::Bodies { admits: None, lower: exact_core_eval::lower },\n    opcodes: exact_core_eval::supports,\n");
        return Ok(out);
    }
    if bodies.len() > 4_096 || bodies.iter().map(|b| b.len()).sum::<usize>() > 262_144 {
        capped_bodies(&mut out, bodies)?;
    } else {
        static_bodies(&mut out, bodies)?;
        out.push_str("    fn admits_body(wire: &[u8]) -> bool { linked(wire).is_some() }\n");
        out.push_str(BODY_LINK);
        out.push_str("        if let Some(steps) = linked(wire) { return Ok(steps.to_vec()); }\n");
    }
    out.push_str("        Err(\"unlinked Contract body; regenerate the evaluator links\".into())\n    } },\n    opcodes: |_| true,\n");
    Ok(out)
}

const BODY_LINK: &str = "exact_core_plan::Links {\n    body: exact_core_plan::Bodies { admits: Some(admits_body), lower: |wire| {\n";

fn static_bodies(
    out: &mut String,
    bodies: BTreeSet<exact_plan::CodeSlice<'_>>,
) -> Result<(), String> {
    // Thousands of overlapping patterns exhaust rustc's pattern checker.
    let indexed = bodies.len() > 256;
    out.push_str("    fn linked(wire: &[u8]) -> Option<&'static [exact_core_eval::Step]> {\n");
    out.push_str(if indexed {
        "        static BODIES: &[(&[u8], &[exact_core_eval::Step])] = &[\n"
    } else {
        "        match wire {\n"
    });
    for bytes in bodies {
        if indexed {
            write!(out, "            (b\"{}\", ", bytes.escape_ascii()).unwrap();
        } else if bytes.len() > 256 {
            // Slice patterns recurse once per byte. Compare long bodies in a guard.
            write!(
                out,
                "        _ if wire == b\"{}\" => Some(",
                bytes.escape_ascii()
            )
            .unwrap();
        } else {
            write!(out, "        {bytes:?} => Some(").unwrap();
        }
        exact_core_eval::write_linked_body(&bytes, out)?;
        out.push_str("),\n");
    }
    out.push_str(if indexed {
        r#"        ];
        BODIES.binary_search_by(|(bytes, _)| (*bytes).cmp(wire)).ok().map(|i| BODIES[i].1)
    }
"#
    } else {
        "        _ => None,\n        }\n    }\n"
    });
    Ok(())
}

/// Large products keep one reference per handler instead of one per instruction.
/// Check membership before decoding so even a valid foreign operand is refused.
fn capped_bodies(
    out: &mut String,
    bodies: BTreeSet<exact_plan::CodeSlice<'_>>,
) -> Result<(), String> {
    let mut handlers = BTreeSet::new();
    for bytes in &bodies {
        exact_core_eval::resolve_symbols(bytes, |op, call, name| {
            handlers.insert((op as u8, call.map(|f| f as u8), name));
        })?;
    }
    let exact_core::vm::bodies::Index {
        directory,
        data,
        hashed,
    } = exact_core::vm::bodies::encode(&bodies)?;
    writeln!(out, "    fn admits_body(wire: &[u8]) -> bool {{\n        exact_core::vm::bodies::contains::<{hashed}>(&{directory:?}, b\"{}\", wire)\n    }}", data.escape_ascii()).unwrap();
    out.push_str(BODY_LINK);
    out.push_str(
        r#"        if admits_body(wire) {
            return exact_core_eval::lower_linked(wire, |op, call| match (op as u8, call.map(|f| f as u8)) {
"#,
    );
    for (op, call, name) in handlers {
        writeln!(
            out,
            "                ({op}, {call:?}) => Some(exact_core_eval::{name}),"
        )
        .unwrap();
    }
    out.push_str("                _ => None,\n            });\n        }\n");
    Ok(())
}

pub(super) fn clipboard_admission_link(plan: &Plan) -> &'static str {
    if plan
        .modules
        .iter()
        .any(|row| exact_core_plan::clipboard_module(plan, row))
    {
        "Some(exact_core_plan::admit_clipboard::<true>)"
    } else if plan.strings.iter().any(|name| name == "copyText")
        && plan.module_named("copyText").is_none()
        && exact_core_plan::any_command(plan, |name, argc| name == "copyText" && argc == 1)
    {
        "Some(exact_core_plan::admit_clipboard::<false>)"
    } else {
        "None"
    }
}

/// Whether the compiled app needs the built-in clipboard writer and grants its use.
pub fn clipboard_writer(
    plan: &exact_plan::Plan,
    manifest: &serde_json::Value,
) -> Result<bool, String> {
    if !exact_core_plan::clipboard_writer_required(plan) {
        return Ok(false);
    }
    if exact_core_plan::any_command(plan, |name, argc| {
        argc != 1 && exact_core_plan::clipboard_command(plan, name)
    }) {
        return Err("copyText takes one text argument".into());
    }
    let granted = manifest
        .get("grants")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .any(|v| v.as_str() == Some("clipboard.write"));
    if !granted {
        return Err("copyText(text) requires the clipboard.write grant in app.json".into());
    }
    Ok(true)
}

/// Read the app's grant only when its plan uses the clipboard writer.
pub fn app_clipboard_writer(plan: &Plan, manifest: &std::path::Path) -> Result<bool, String> {
    if !exact_core_plan::clipboard_writer_required(plan) {
        return Ok(false);
    }
    clipboard_writer(plan, &app_manifest(manifest)?)
}

pub(super) fn app_manifest(path: &std::path::Path) -> Result<serde_json::Value, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::Value::Null),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Inspect and require support under iOS literal-colour admission (`StyleColumn::Ios`,
/// `allow_roles = false`, `role_paint = false`) so macOS build hosts reject plans that an
/// iOS archive would refuse at runtime (`P13`).
pub fn admit_ios(plan: &Plan, with_images: bool) -> Result<Admission, String> {
    let mut links = DYNAMIC_LITERAL_COLOURS;
    if with_images {
        links.property_mask |= exact_core_plan::IMAGES;
    }
    admit_uikit(plan, links)
}

/// The account archive opens its engine with the account door's sources (LLP 1172.026.006 §8).
pub fn admit_ios_account(plan: &Plan) -> Result<Admission, String> {
    let mut links = DYNAMIC_LITERAL_COLOURS;
    links.data = Some(&super::development::ACCOUNT_SOURCES);
    if super::plan_uses_images(plan) {
        links.property_mask |= exact_core_plan::IMAGES;
    }
    admit_uikit(plan, links)
}

fn admit_uikit(plan: &Plan, links: super::Links) -> Result<Admission, String> {
    let mut links = links.in_column(StyleColumn::Ios);
    links.property_mask |= provider_mask(AdmissionHost::UIKit, plan);
    let admission = links.admit_on(AdmissionHost::UIKit, plan, |_, _| {})?;
    exact_core_plan::require_supported::<{ u32::MAX }>(&admission)?;
    Ok(admission)
}

pub(super) fn emit_for(
    p: &Plan,
    terminal: bool,
    images: bool,
    tier2: bool,
    target: Option<NativeTarget>,
    literal_colours: bool,
    development: bool,
) -> Result<(String, bool), String> {
    emit_for_with_sites(
        p,
        terminal,
        images,
        tier2,
        target,
        literal_colours,
        development,
        &mut Vec::new(),
    )
    .map(|(src, data, _)| (src, data))
}

pub(super) fn supports_open_paint(
    host: AdmissionHost,
    id: exact_kernel_style::StyleId,
    field: Option<exact_core_plan::paint::PaintField>,
) -> bool {
    use exact_core_plan::paint::PaintField as F;
    field.is_some_and(F::supports_open_scalar)
        || host == AdmissionHost::AppKit
            && (id == exact_kernel_style::StyleId::PlaceholderColor
                || matches!(
                    field,
                    Some(F::Fill | F::Stroke | F::CaretColor | F::ColorScheme)
                ))
}

pub const UIKIT_PAINT_REPAIR: &str = r#"Choose supported literal values in every branch. For example, use color-scheme=(scheme == "dark" ? "dark" : "light")."#;

pub(super) fn paint_refusal(p: &Plan, gaps: &[BindingsId]) -> String {
    let fields: std::collections::BTreeSet<_> = gaps
        .iter()
        .filter_map(|&id| {
            exact_kernel_style::StyleId::from_bit(p.binding(id).id.into())
                .map(|style| style.name().replace('_', "-"))
        })
        .collect();
    format!(
        "The specialized iOS product has no paint reader for {}. {UIKIT_PAINT_REPAIR}",
        fields.into_iter().collect::<Vec<_>>().join(", ")
    )
}

pub struct AndroidPresenterRefusal {
    pub key: String,
    pub message: String,
    pub repair: String,
    pub sites: BTreeSet<exact_core_plan::AdmissionSite>,
}

/// Check the commands at compile time and again with the linked Android presenters.
pub fn check_android_commands(
    plan: &Plan,
    fields: bool,
    reveals: bool,
) -> Result<(), &'static str> {
    let mut check = Ok(());
    exact_core_plan::any_command(plan, |name, arity| {
        check = match (name, arity) {
            ("focus", 1) | ("blur", 0 | 1) if fields => Ok(()),
            ("focus" | "blur", _) => {
                Err("Use focus(id), blur() or blur(id) with --cfg exact_field_commands")
            }
            ("scrollIntoView", 4 | 7) if reveals => Ok(()),
            ("scrollIntoView", _) => {
                Err("Use element or keyed scrollIntoView with --cfg exact_list_reveals")
            }
            _ => Ok(()),
        };
        check.is_err()
    });
    check
}

const REFRESH_REPAIR: &str =
    "Remove `refresh` and `refreshing`. Use a button to run the refresh action.";

/// Android check and the APK linker must reject the same missing presenters.
pub fn android_presenter_refusals(p: &Plan) -> impl Iterator<Item = AndroidPresenterRefusal> {
    use exact_core_plan::{
        binding_closed_values, guarded_forms, presentation::transition_text, AdmissionSite,
        BindingKey,
    };
    use exact_kernel_style::StyleId;
    use exact_motion::{Property, Transitions};
    use std::collections::BTreeMap;

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Gap {
        Transition(Property),
        OpenTransition,
        OpenAnimation,
        Gradient,
        BorderWidth,
        ZIndex,
        BorderPattern,
        Range,
        PullToRefresh,
    }

    let mut gaps = BTreeMap::<Gap, BTreeSet<_>>::new();
    let mut record = |gap, site| gaps.entry(gap).or_default().insert(site);
    for node in exact_core_plan::range_inputs(p) {
        record(Gap::Range, AdmissionSite::Node(node));
    }
    for site in super::refresh_sites(p) {
        record(Gap::PullToRefresh, site);
    }
    // The canvas receives final translations, rotations and opacity, and the width and colour of each edge.
    for (index, b) in p.bindings.iter().enumerate() {
        let Some(id) = b.style_id() else { continue };
        let binding = BindingsId(index as u32);
        let site = AdmissionSite::Binding(binding);
        if id == StyleId::Transition {
            let known = binding_closed_values(p, &b, |value| {
                let rows = Transitions::parse(transition_text(&value)?).ok()?;
                for property in [Property::Translate, Property::Opacity, Property::Rotate] {
                    if rows.matching(property).is_some_and(|row| row.starts()) {
                        record(Gap::Transition(property), site);
                    }
                }
                Some(())
            });
            if known.is_none() {
                record(Gap::OpenTransition, site);
            }
        } else if matches!(
            id,
            StyleId::Animation
                | StyleId::ExitAnimation
                | StyleId::BackgroundImage
                | StyleId::ZIndex
        ) || super::style_operand(id)
            .is_some_and(|prop| prop.border_width_side().is_some())
        {
            if super::literal_value(p, &b).is_some()
                || guarded_forms::<{ super::STYLE_CHOICES }>(p, &b, super::parse_style).is_some()
            {
                continue;
            }
            let gap = match id {
                StyleId::Animation | StyleId::ExitAnimation => Gap::OpenAnimation,
                StyleId::BackgroundImage => Gap::Gradient,
                _ if exact_core_plan::presentation::accepts_open_scalar(p, binding) => continue,
                StyleId::ZIndex => Gap::ZIndex,
                _ => Gap::BorderWidth,
            };
            record(gap, site);
        } else if super::predicates::border_pattern(p, &b) {
            record(Gap::BorderPattern, site);
        }
    }
    gaps.into_iter().map(|(gap, sites)| {
        let (key, message, repair) = match gap {
            Gap::Transition(property) => {
                let name = property.name();
                (
                    format!("host.android.transition.{name}"),
                    format!("Android cannot animate `{name}` with `transition`."),
                    format!("Omit `transition` for an immediate `{name}` change. For a scale animation, keep only the `scale` entry."),
                )
            }
            Gap::OpenTransition => (
                "host.android.transition".into(),
                "Android cannot check every property in this transition.".into(),
                "Use a literal scale transition or omit `transition`.".into(),
            ),
            Gap::OpenAnimation => (
                "host.android.animation".into(),
                "Android cannot determine every value of this animation at build time.".into(),
                "Use a complete literal animation string in each branch, including the delay, or omit the property.".into(),
            ),
            Gap::Gradient => (
                "host.android.paint.background-image".into(),
                "Android needs every gradient at build time.".into(),
                "Use a complete literal `linear-gradient(...)` or `none` in each branch of `background-image`.".into(),
            ),
            Gap::BorderWidth => (
                "host.android.paint.border-width".into(),
                "Android cannot verify this border width is a length.".into(),
                "Use a nonnegative number or include the unit in the string, for example `0.5px`.".into(),
            ),
            Gap::ZIndex => (
                "host.android.paint.z-index".into(),
                "Android cannot verify this stacking level.".into(),
                "Use a signed 32-bit integer or `auto` for `z-index`.".into(),
            ),
            Gap::BorderPattern => (
                "host.android.border-pattern".into(),
                "Android draws dashed and dotted borders as solid lines.".into(),
                "Use `solid` for the border style or `none` to hide the border.".into(),
            ),
            Gap::Range => (
                "input.range".into(),
                "Android cannot display or adjust `input type=\"range\"`.".into(),
                "Use buttons to set the value or change it by one step.".into(),
            ),
            Gap::PullToRefresh => (
                "host.android.pull-to-refresh".into(),
                "Android has no pull-to-refresh control for a `scroll` or `list`.".into(),
                REFRESH_REPAIR.into(),
            ),
        };
        AndroidPresenterRefusal { key, message, repair, sites }
    })
}

/// Check that the selected native target can present every admitted style and control.
pub(super) fn require_presenters(p: &Plan, target: Option<NativeTarget>) -> Result<(), String> {
    use exact_core_plan::presentation::rotates;

    let scene = target.and_then(|t| t.scene_admission).is_some();
    let host = target.map(|t| t.host.presenter());
    // The Apple metric column alone does not select a scene presenter.
    let apple_scene = scene && matches!(host, Some(AdmissionHost::UIKit | AdmissionHost::AppKit));
    let reason = if !scene && p.handlers.iter().any(|h| h.event == Scrolldragstart) {
        "scrolldragstart requires the native UIKit scroll delegate"
    } else if !scene && exact_core_plan::uses_text_selection(p) {
        "selectable paragraphs require a native Apple text presenter"
    } else if host == Some(AdmissionHost::AndroidCanvas) {
        if let Some(issue) = android_presenter_refusals(p).next() {
            return Err(format!("{} {}", issue.message, issue.repair));
        }
        return check_android_commands(p, true, true).map_err(String::from);
    } else if !apple_scene && super::plan_uses_gradient(p) {
        "linear backgrounds require a native LinearGradient presenter"
    } else if !apple_scene && p.bindings.iter().any(|b| rotates(&b)) {
        "Select the native UIKit transform presenter, use a z rotation on AppKit or an Android canvas leaf, or remove `rotate`."
    } else if scene || host == Some(AdmissionHost::UIKit) {
        return Ok(());
    } else if super::plan_uses_refresh(p) {
        return Err(format!(
            "pull-to-refresh requires a native Table::Refresh presenter. {REFRESH_REPAIR}"
        ));
    } else if super::plan_uses_press_feedback(p) {
        "press feedback (`-exact-press-opacity` / `:active` press styles) requires a native target with `Table::PressFeedback`; fix: target iOS or remove press-feedback styles"
    } else if super::plan_uses_animations(p) {
        "CSS keyframe animations (`animation` / `-exact-exit-animation`) require a native target with `Table::KeyframeAnim`; fix: target iOS or remove animation declarations"
    } else {
        return Ok(());
    };
    Err(reason.into())
}

/// Admission and the generated product must agree on which host readers are present.
pub(super) fn provider_mask(host: AdmissionHost, plan: &Plan) -> u32 {
    use exact_core_plan as core;
    use AdmissionHost::{AndroidCanvas, AppKit, UIKit};
    let mut mask = 0;
    if !matches!(host, UIKit | AppKit | AndroidCanvas) {
        return 0;
    }
    if core::clipboard_writer_required(plan) {
        mask |= core::CLIPBOARD_WRITER;
    }
    if core::wakelock_required(plan) {
        mask |= core::WAKELOCK;
    }
    if host == UIKit && core::orientationlock_required(plan) {
        mask |= core::ORIENTATIONLOCK;
    }
    mask
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
