//! Pure iOS target admission check shared with `exact check ios` (`LLP 1258.003` D4.2/D4.3).

use crate::build::native_views::local;
use crate::{build, selection};
use exact_apple_stamp::classify::{touch_action_refusal, TOUCH_ACTION_HINT};
pub use exact_apple_stamp::popovers::last_prop;
use exact_apple_stamp::popovers::{self, all_closed_words, node_scope, single_constant_word};
use exact_core_link as link;
use exact_diag::Range;
use exact_plan::{NodesId, NodesRow, Plan};
use exact_scene::{Host, Kind, Role};
use exact_schema::{ControlKind, NodeType, PropId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One structured iOS target admission refusal with actionable guidance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IosAdmissionRefusal {
    pub key: Option<String>,
    /// A manifest value has an app-relative source range instead of plan nodes.
    pub range: Option<Range>,
    pub message: String,
    pub guidance: Option<String>,
    pub nodes: Vec<exact_plan::NodesId>,
    /// Specific operand of a single-node refusal, when the compiler knows it.
    pub binding: Option<exact_plan::BindingsId>,
}

impl IosAdmissionRefusal {
    /// Preserve a compiler-selected operand while mapping the other refusals to their nodes.
    pub fn sites(&self) -> BTreeSet<exact_core_plan::AdmissionSite> {
        use exact_core_plan::AdmissionSite::{Node, NodeBinding};
        self.nodes
            .iter()
            .map(|&node| match self.binding {
                Some(id) => NodeBinding(node, id),
                None => Node(node),
            })
            .collect()
    }
}

const ROTATION_HINT: &str = "Use one `rotate` declaration with a literal angle or a Boolean choice between literal angles. On macOS and on iOS gesture nodes, rotate around the z axis. If the guard reads a component prop, rotate a wrapper in the caller. Give the dataset literal keys and vary only their values. Move nonzero rotations off the transformDragFor handle and its ancestors.";

const TRANSITION_HINT: &str = "Use a literal transition list or `none`. On iOS, you can choose among literal lists with the same properties and delay per property. Vary only duration and supported easing, such as `linear` or `ease-out`.";

const SCALE_ORIGIN_HINT: &str = "Remove `transform-origin` from this node. For a scale pivot on iOS or macOS, put `scale` and a literal `transform-origin` on a wrapper. Keep rotation, translation, gestures and layout transitions on the child.";

pub const CONTROL_SIZE_HINT: &str = "Choose mini, small, regular or large on a native button.";

/// Maps well-known refused admission keys to concrete author guidance (`LLP 1258.003` D4.3).
pub fn format_refusal_guidance(raw: &str) -> (Option<String>, Option<String>) {
    for (key, hint) in [
        ("value.style.transition", TRANSITION_HINT),
        ("value.style.rotate_axis", ROTATION_HINT),
        ("value.style.rotate", ROTATION_HINT),
        ("value.style.transform_origin", SCALE_ORIGIN_HINT),
        ("value.style.control_size", CONTROL_SIZE_HINT),
        ("value.style.field_sizing", "use literal `field-sizing=\"content\"` on a textarea with `value` and an `input` handler that updates it, or use fixed sizing"),
        ("value.style.resize", "use literal `resize=\"none\"` on a textarea or omit `resize` to leave sizing to layout"),
        ("style.backdrop_filter", "use `backgroundMaterial=\"thin\"` (or `\"regular\"` / `\"thick\"` / `\"ultra-thin\"`) for a system material or its translucent fallback"),
        ("list.window-insets", "put padding and gap on the row wrapper inside the virtualized `<list>` rather than `padding`/`gap` directly on `<list>`"),
        ("handlers.event.intersect", "For paging, put `reachend=` on a `list virtualized=true` with one direct keyed `for`. The action receives no visibility record. To read offsets, put `scroll=` on the scroller."),
        ("handlers.event.transformgeometry", r#"If you only need the release, remove `transformDragFor` and `transformgeometry`. Put `gesture="photo-transform()"` and `transformrelease=` on the moving element."#),
        ("handlers.scrolldragstart-target", "attach `scrolldragstart=` to a `scroll` or `list`"),
        ("handlers.refresh-target", "attach `refresh=` only on `<scroll>` or `<list>` nodes"),
        ("value.prop.navigationDetent", "use ascending space-separated sheet heights such as `medium large`, `45% large`, `300 large` or `fit-content large` in every branch"),
        ("value.prop.navigationGrabber", "choose `visible`, `hidden` or `auto` in every branch"),
        ("prop.navigationDetent", "set `navigationDetent` on a dialog sheet or declare `detents` on the modal route"),
        ("prop.navigationGrabber", "set `navigationGrabber` on a dialog sheet or the keyed root of a sheet route"),
        ("prop.refreshing-target", "attach `refreshing=` only on `<scroll>` or `<list>` nodes"),
    ] {
        if raw.contains(key) {
            return (Some(key.into()), Some(hint.into()));
        }
    }
    (None, None)
}

/// The iOS archive omits the scene colour table, even when the build host has one.
#[cfg(test)]
pub(crate) use link::emit_uikit as ios_links;

fn paint_sites(
    plan: &Plan,
    gaps: &[exact_core_plan::AdmissionSite],
) -> Vec<(NodesId, exact_plan::BindingsId)> {
    use exact_core_plan::AdmissionSite::{Binding, NodeBinding};
    let gaps: BTreeSet<_> = gaps.iter().copied().collect();
    plan.nodes
        .iter()
        .enumerate()
        .flat_map(|(i, node)| node.bindings.iter().map(move |id| (NodesId(i as u32), id)))
        .filter(|&(node, id)| gaps.contains(&Binding(id)) || gaps.contains(&NodeBinding(node, id)))
        .collect()
}

pub(crate) fn paint_failure(
    plan: &Plan,
    map: &contract::SourceMap,
    gaps: &[exact_core_plan::AdmissionSite],
    reason: &str,
) -> Option<crate::Failure> {
    if gaps.is_empty() {
        return None;
    }
    let sources: BTreeMap<_, _> = map.compiled_sources().collect();
    let findings: Vec<_> = paint_sites(plan, gaps)
        .into_iter()
        .filter_map(|(node, id)| {
            let binding = plan.binding(id);
            let (file, span) = map.binding_source(node.0 as usize, binding.kind, binding.id)?;
            let text = sources.get(file)?;
            let (start, end) = contract::edits::span_byte_range(text, span)?;
            let mut finding = crate::failure::check_failed(reason, &["exact", "check", "ios"])
                .range(Range::in_text(file.to_string_lossy(), text, start, end));
            finding.actual = Some("style-binding.computed".into());
            finding.expected = Some(link::uikit_paint_repair(&binding).into());
            Some(finding)
        })
        .collect();
    (!findings.is_empty()).then_some(crate::Failure::Admission(findings))
}

fn minute_picker_supported(plan: &Plan, node: &NodesRow) -> bool {
    let bound = |id, fallback| match last_prop(plan, node, id) {
        None => Some(fallback),
        Some(b) => exact_core_plan::clock_minutes(&single_constant_word(plan, &b)?),
    };
    last_prop(plan, node, PropId::Step).is_none()
        && matches!((bound(PropId::Min, 0), bound(PropId::Max, 1439)), (Some(min), Some(max)) if min <= max)
        && [PropId::Value, PropId::Start].into_iter().all(|id| {
            last_prop(plan, node, id)
                .and_then(|b| single_constant_word(plan, &b))
                .is_none_or(|v| exact_core_plan::clock_minutes(&v).is_some())
        })
}

/// A site under a fixed, unselected arm cannot request a native presentation.
/// Keep the full plan for the engine, including original diagnostic sites.
pub fn inactive_site(plan: &Plan, node: NodesId) -> bool {
    node_scope(plan, node).is_some_and(|(_, arms)| {
        arms.into_iter()
            .any(|arm| exact_static_web::rust_snapshot::excludes_arm(plan, arm))
    })
}

pub(crate) fn product_menus(plan: &Plan) -> crate::Result<bool> {
    let admission = popovers::inspect(plan, inactive_site);
    if let Some(message) = admission.message() {
        return Err(crate::Failure::finding(message, &["exact", "check", "ios"]));
    }
    Ok(!admission.menus.is_empty())
}

pub(crate) const CANVAS_SVG: &str =
    "this Canvas 2D catalogue has no Svg companion; separate those compositions";

pub(crate) fn canvas_conflict(name: &str) -> String {
    format!("plans combining Canvas and {name} are not yet supported on Apple")
}

pub(crate) fn canvas_refusals(plan: &Plan, has_canvas: bool) -> Vec<String> {
    if !has_canvas {
        return Vec::new();
    }
    exact_apple_stamp::vectors::needed(plan)
        .then(|| CANVAS_SVG.to_owned())
        .into_iter()
        .chain(canvas_hosts(plan, false))
        .collect()
}

pub(crate) fn canvas_hosts(plan: &Plan, resident: bool) -> impl Iterator<Item = String> {
    [
        (link::plan_uses_material(plan), "native glass/materials"),
        (link::plan_uses_video(plan), "<video>"),
        (
            resident && link::plan_uses_native_tab_bar(plan),
            "native UITabBarController",
        ),
        (resident && link::plan_uses_refresh(plan), "pull-to-refresh"),
    ]
    .into_iter()
    .filter_map(|(used, name)| used.then(|| canvas_conflict(name)))
}

/// A linked window can start at an in-app path. Keep redirects, parameter
/// validation and URL spelling with the router that opens the window.
pub(crate) fn fresh_entry(
    plan: &Plan,
    manifest: &serde_json::Value,
) -> Result<Option<String>, String> {
    let Some(raw) = manifest["start_url"].as_str() else {
        return Ok(None);
    };
    if plan.router.is_none() || matches!(raw, "" | "/") {
        return Ok(None);
    }
    reject_if!(!raw.starts_with('/')
        || raw.starts_with("//")
        || raw.contains('\\')
        || raw.chars().any(char::is_control) =>
        "/start_url must be a same-origin path beginning with one slash".into());
    exact_core_route::canonical_url(plan, Some(raw))
        .map(Some)
        .map_err(|error| format!("/start_url {error}"))
}

pub(crate) fn audio(
    plan: &Plan,
    manifest: &serde_json::Value,
    standalone: bool,
) -> Result<bool, &'static str> {
    let Some((_, unlinked)) = exact_apple_stamp::classify::unlinked_audio(plan) else {
        return Ok(false);
    };
    reject_if!(!standalone => unlinked);
    if manifest["host"]["ios"]["backgroundModes"]
        .as_array()
        .is_some_and(|modes| modes.iter().any(|mode| mode == "audio"))
    {
        return Err(
            "Remove audio from host.ios.backgroundModes. UIKit audio plays only in the foreground.",
        );
    }
    if plan.nodes.iter().any(|n| {
        exact_core_plan::native_tables::is_audio(plan, &n)
            && !exact_core_plan::native_tables::foreground_audio(plan, &n)
    }) {
        return Err("Use foreground audio without controls or handlers. Bind src, paused, autoplay, loop, muted, volume or playbackRate.");
    }
    Ok(true)
}

/// Checks whether `plan` is admitted for native iOS without spawning Cargo or Swift.
pub fn admit_ios_plan(
    plan: &Plan,
    app_dir: &Path,
    is_origin: bool,
) -> Result<(), Vec<IosAdmissionRefusal>> {
    check_ios_plan(plan, app_dir, is_origin, true).map(drop)
}

/// Apply the same whole-plan checks to a scroll view for builds and target checks.
pub fn select_scroll_views(plan: &mut Plan, map: &contract::SourceMap) {
    map.select_native_scroll_views(plan, "ios", |p, linked| {
        check_ios_plan(p, map.compiled_app_root(), false, linked)
    });
}

/// Run UIKit presentation checks even when shared engine admission already refused the plan.
/// Return the keys in `apple.permissions` that no selected provider writes to `Info.plist`.
pub fn check_ios_plan(
    plan: &Plan,
    app_dir: &Path,
    is_origin: bool,
    check_links: bool,
) -> Result<Vec<String>, Vec<IosAdmissionRefusal>> {
    let app_error = |key, message, guidance| IosAdmissionRefusal {
        range: None,
        nodes: Vec::new(),
        binding: None,
        key,
        message,
        guidance,
    };
    let manifest = contract::Manifest::read(app_dir).map_err(|message| {
        vec![app_error(
            None,
            message,
            Some("repair app.json before checking iOS".into()),
        )]
    })?;
    let mut refusals = Vec::new();
    if let Err(message) = fresh_entry(plan, &manifest.json) {
        refusals.push(app_error(
            Some("start_url".into()),
            message,
            Some("use a path declared in the app's routes".into()),
        ));
    }
    if let Err(message) = build::haptics::Patterns::for_plan(app_dir, &manifest.json, plan) {
        refusals.push(app_error(
            Some("apple.haptics".into()),
            message,
            Some("check the cue and bundle-relative resource paths in app.json".into()),
        ));
    }
    let tier2 = !is_origin && selection::needs_tier2_text(plan);
    if let Err(finding) = build::check_worlds(app_dir, &manifest.json) {
        let mut error = app_error(finding.actual, finding.message, finding.expected);
        error.range = finding.range;
        refusals.push(error);
    }
    let has_world = manifest
        .json
        .get("worlds")
        .and_then(|v| v.as_object())
        .is_some_and(|worlds| !worlds.is_empty());
    let canvas = !has_world && selection::app_drawers_requested(plan, app_dir, false);
    let standalone = !is_origin && !canvas && !has_world;
    if let Err(message) = manifest.admit_data_actor(standalone, true) {
        refusals.push(app_error(Some("dataActor".into()), message, None));
    }
    if let Err(message) = build::clipboard::select(plan, &manifest.json, standalone) {
        refusals.push(app_error(Some("command.copyText".into()), message, None));
    }
    if let Some((key, message)) =
        build::delivery::check_ios(plan, || build::delivery::configured(app_dir))
    {
        refusals.push(app_error(Some(key.into()), message, None));
    }
    let mut check = |refusal: Option<(&str, &str)>| {
        if let Some((key, message)) = refusal {
            refusals.push(app_error(Some(key.into()), message.into(), None));
        }
    };
    check(build::sharing::command_refusal(plan, canvas, is_origin));
    if canvas || is_origin {
        check(exact_apple_stamp::classify::unlinked_list_placement(plan));
    }
    if !standalone {
        check(exact_apple_stamp::classify::unlinked_wakelock(plan));
        check(exact_apple_stamp::classify::unlinked_orientationlock(plan));
    }
    if let Err(message) = audio(plan, &manifest.json, standalone) {
        refusals.push(app_error(
            Some("node.Audio".into()),
            message.into(),
            Some(message.into()),
        ));
    }
    if let Some((node, message)) = build::button_metrics::target_error(plan, &manifest) {
        let binding = plan
            .node(node)
            .bindings
            .iter()
            .find(|&id| exact_core_plan::button_size_binding(&plan.binding(id)));
        refusals.push(IosAdmissionRefusal {
            range: None,
            nodes: vec![node],
            binding,
            key: Some("style.control_size".into()),
            message: message.into(),
            guidance: Some(message.into()),
        });
    }
    let scene = inspect_scene(plan, canvas, has_world);
    refusals.extend(scene.refusals);
    if selection::has_node(plan, NodeType::Svg) {
        let (_, vector_refusals) = exact_vector::lower::lower_plan(plan, None);
        refusals.extend(
            vector_refusals
                .into_iter()
                .map(|issue| IosAdmissionRefusal {
                    range: None,
                    key: Some("host.ios.vector".into()),
                    message: format!("UIKit cannot draw {}", issue.what),
                    guidance: Some(issue.fix),
                    nodes: vec![NodesId(issue.site)],
                    binding: issue.binding,
                }),
        );
    }
    for (site, name) in selection::style_refusals_for_product(plan, tier2, canvas) {
        let action = touch_action_refusal(plan, site, name);
        let touch_binding = action.as_ref().map(|&(id, _)| id);
        refusals.push(IosAdmissionRefusal {
            range: None,
            nodes: touch_binding.map(|_| NodesId(site)).into_iter().collect(),
            binding: touch_binding,
            key: Some(format!("host.ios.node.{site}.style.{name}")),
            message: match action {
                Some((_, message)) => message,
                None => format!("UIKit cannot present {name} on plan node {site}"),
            },
            guidance: Some(if touch_binding.is_some() {
                TOUCH_ACTION_HINT.into()
            } else if name.ends_with("DragFor") {
                format!("Give {name} one literal ancestor id and bind its release action on the handle. A photo also needs transformgeometry and a clipping parent.")
            } else if canvas && matches!(name, "rotate" | "rotate_axis" | "layout_transition") {
                let attr = if name == "layout_transition" { "-exact-layout-transition" } else { "rotate" };
                format!("Remove {attr} from this node or use a product without a Canvas drawer.")
            } else if matches!(name, "rotate" | "rotate_axis") {
                ROTATION_HINT.into()
            } else if name == "transition" {
                TRANSITION_HINT.into()
            } else if name == "transform_origin" {
                SCALE_ORIGIN_HINT.into()
            } else {
                format!("remove {name} from this node")
            }),
        });
    }
    let mut omitted = manifest.json["apple"]["permissions"]
        .as_object()
        .map(|entries| entries.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let mut has_hatches = false;
    let mut requests = local::legacy_requests(plan, exact_module_schema::Target::Ios);
    if is_origin {
        requests.uses.clear();
    }
    if !requests.hatches.is_empty()
        || !requests.uses.is_empty()
        || (!is_origin
            && (link::plan_uses_native_views(plan)
                || local::has_calls(plan)
                || local::has_views(plan)))
    {
        match local::check_with_requests(plan, app_dir, exact_module_schema::Target::Ios, requests)
        {
            Ok(packages) => {
                omitted.retain(|key| !packages.purposes.contains_key(key));
                has_hatches = packages.has_hatches();
                if has_hatches && !standalone {
                    refusals.push(app_error(
                        Some("host.ios.hatches.standalone".into()),
                        "UIKit element hatches require a standalone UIKit app".into(),
                        Some(
                            "remove `modules/apple/*.swift` hatches or build a standalone UIKit app"
                                .into(),
                        ),
                    ));
                }
            }
            Err(errors) => refusals.extend(errors.into_iter().map(IosAdmissionRefusal::from)),
        }
    } else if let Err(message) =
        exact_module_schema::local::check_ios_location(&manifest.json, false)
    {
        refusals.push(app_error(None, message, None));
    }
    if is_origin || !check_links {
        return refusals.is_empty().then_some(omitted).ok_or(refusals);
    }
    let vectors = selection::native(plan, "Svg");
    let images = selection::native(plan, "Image") || vectors;
    let scene_admission = selection::native(plan, "Head")
        || selection::landmarks(plan)
        || selection::colour_scopes(plan)
        || link::plan_uses_set_scheme(plan);
    let native_hints = selection::native_hints(plan)
        || scene.native_hints
        || plan
            .bindings
            .iter()
            .any(|b| exact_core_plan::presentation::resolves_policy(&b))
        || scene_admission
        || selection::alerts(plan)
        || link::dialog_commands_required(plan)
        || selection::appearance_effects(plan)
        || selection::navigation_chrome(plan)
        || selection::hrefs(plan)
        || link::plan_uses_material(plan)
        || link::plan_uses_box_shadow(plan)
        || selection::uses_box_transforms(plan)
        || link::plan_uses_scroll_edge(plan)
        || link::plan_uses_press_feedback(plan)
        || link::plan_uses_animations(plan)
        || exact_core_plan::native_tables::uses_audio(plan)
        || link::plan_uses_video(plan)
        || link::plan_uses_native_views(plan)
        || has_hatches
        || link::plan_uses_refresh(plan)
        || selection::viewport(plan);

    let mut paint_gaps = Vec::new();
    if let Err(err) = link::emit_apple_with_sites(
        plan,
        images,
        tier2,
        exact_core_plan::AdmissionHost::UIKit,
        native_hints.then_some(scene_admission),
        false,
        &mut paint_gaps,
    ) {
        if !paint_gaps.is_empty() {
            let before = refusals.len();
            for (node, id) in paint_sites(plan, &paint_gaps) {
                refusals.push(IosAdmissionRefusal {
                    range: None,
                    key: Some("style-binding.computed".into()),
                    message: err.clone(),
                    guidance: Some(link::uikit_paint_repair(&plan.binding(id)).into()),
                    nodes: vec![node],
                    binding: Some(id),
                });
            }
            if refusals.len() > before {
                return Err(refusals);
            }
        }
        let raw = err.to_string();
        let (key, guidance) = format_refusal_guidance(&raw);
        let message = match &guidance {
            Some(hint) => format!("exact-core-link did not admit plan whole: {raw}; fix: {hint}"),
            None => format!("exact-core-link did not admit plan whole: {raw}"),
        };
        refusals.push(app_error(key, message, guidance));
    }

    refusals.is_empty().then_some(omitted).ok_or(refusals)
}

struct SceneAdmission {
    refusals: Vec<IosAdmissionRefusal>,
    native_hints: bool,
    bar_menus: bool,
}

fn inspect_scene(plan: &Plan, canvas: bool, has_world: bool) -> SceneAdmission {
    use exact_plan::EventKind::{Pan, Pancancel, Panrelease};

    let mut refusals = Vec::new();
    // Keep the more specific guidance for controls refused by the scene catalogue.
    let mut catalogued = BTreeSet::new();
    for r in selection::kind_refusals(plan, canvas || has_world) {
        catalogued.extend(r.nodes.iter().copied());
        refusals.push(IosAdmissionRefusal {
            range: None,
            message: r.message(),
            key: Some(r.key),
            guidance: Some(r.guidance),
            nodes: r.nodes,
            binding: None,
        });
    }
    let select_control = selection::select_control(plan, canvas, false);
    let slider = selection::slider(plan, canvas, false);
    let switch_control = selection::switch_control(plan, canvas, false);
    let file_picker = selection::file_picker(plan, canvas, false);
    let date_picker = selection::date_picker(plan, canvas, false);
    let bridge = exact_apple_stamp::gesture::needs_gesture_bridge(plan);
    let popovers = popovers::inspect(plan, inactive_site);
    if popovers.invalid_command || !popovers.refused.is_empty() {
        refusals.push(IosAdmissionRefusal {
            range: None,
            key: Some("host.ios.unpresented-popover".into()),
            message: popovers::MESSAGE.into(),
            guidance: Some(popovers::GUIDANCE.into()),
            nodes: popovers.refused,
            binding: None,
        });
    }
    for (idx, node) in plan.nodes.iter().enumerate() {
        let node_id = NodesId(idx as u32);
        let role_binding = last_prop(plan, &node, PropId::AccessibilityRole);
        let mut refuse = |key: String, message: String, guidance: &str| {
            if inactive_site(plan, node_id) {
                return;
            }
            if let Some(r) = refusals
                .iter_mut()
                .find(|r| r.key.as_ref() == Some(&key) && r.guidance.as_deref() == Some(guidance))
            {
                if r.nodes.last() != Some(&node_id) {
                    r.nodes.push(node_id);
                }
            } else {
                refusals.push(IosAdmissionRefusal {
                    range: None,
                    key: Some(key),
                    message,
                    guidance: Some(guidance.into()),
                    nodes: vec![node_id],
                    binding: None,
                });
            }
        };
        if !bridge && !node.handlers.is_empty() {
            let events = || node.handlers.iter().map(|id| plan.handler(id).event);
            let layout_pan = events().any(|event| event == Pan);
            for event in events().filter(|&event| build::is_gesture_commit(event)) {
                if layout_pan && matches!(event, Pan | Pancancel | Panrelease) {
                    continue;
                }
                refuse(
                    format!("handlers.event.{}", event.name()),
                    format!("UIKit needs a gesture to deliver `{}`", event.name()),
                    "Add a matching gesture to the element or remove the handler.",
                );
            }
        }
        let control = node.node_type == NodeType::Control as u8;
        let mut native_role = None;
        if control {
            if catalogued.contains(&node_id) {
                continue;
            }
            let has_value_or_start = last_prop(plan, &node, PropId::Value).is_some()
                || last_prop(plan, &node, PropId::Start).is_some();
            let is_switch = role_binding
                .as_ref()
                .is_some_and(|b| all_closed_words(plan, b, |r| r == "switch"));
            let role_hint = is_switch.then_some("switch");
            let mut has_time = false;
            let mut bad_type: Option<String> = None;
            let ty = last_prop(plan, &node, PropId::Type);
            let type_ok = ty.is_some_and(|tb| {
                all_closed_words(plan, &tb, |ty| {
                    let presented = ControlKind::from_parts(
                        NodeType::Control,
                        Some(ty),
                        role_hint,
                        has_value_or_start,
                    )
                    .and_then(|c| exact_scene::kind_of_schema(NodeType::Control, Some(c)))
                    .is_some_and(|k| {
                        // These controls and their implicit roles live in the native catalogue.
                        has_time |= k == Kind::Time;
                        let linked = match k {
                            Kind::Select => select_control,
                            Kind::Range => slider,
                            Kind::Switch => switch_control,
                            Kind::File => file_picker,
                            Kind::Date | Kind::Time => date_picker,
                            _ => return k.presented(Host::Uikit),
                        };
                        native_role = Some(k.role());
                        linked
                    });
                    if !presented {
                        bad_type.get_or_insert_with(|| ty.to_owned());
                    }
                    presented
                })
            });
            if type_ok && has_time && !minute_picker_supported(plan, &node) {
                refuse(
                    "host.ios.time-precision".into(),
                    "UIKit time inputs use minute precision and same-day bounds".into(),
                    "use HH:mm, omit step, and specify constant min and max in chronological order",
                );
                continue;
            }
            if !type_ok {
                let kind_name = is_switch
                    .then_some("Switch")
                    .or(bad_type.as_deref())
                    .unwrap_or("checkbox");
                let host = if canvas { "UIKit with Canvas" } else { "UIKit" };
                refuse(
                    format!("host.ios.unpresented-control.{kind_name}"),
                    format!("{host} cannot present a native `{kind_name}` control."),
                    "use a styled pressable toggle/control or target `macos` / `web`",
                );
                continue;
            }
        }
        if let Some(ref rb) = role_binding {
            let presented = |role| match role {
                Role::Combobox | Role::Slider => native_role == Some(role),
                Role::Menu | Role::Menuitem | Role::Menuitemradio | Role::Menuitemcheckbox => {
                    role.presented(Host::Uikit) && popovers.menus.contains(&node_id)
                }
                _ => role.presented(Host::Uikit),
            };
            let closed =
                exact_core_plan::closed_string_words(plan, rb, |raw| match Role::authored(raw) {
                    Ok(Some(role)) if !presented(role) => {
                        let name = role.name();
                        let key = format!("host.ios.unpresented-role.{name}");
                        if !rb.written && role == Role::Paragraph {
                            refuse(
                                key,
                                "UIKit cannot present the `paragraph` role implied by `p`.".into(),
                                "Replace `p` with `text` and keep its contents.",
                            );
                        } else {
                            refuse(
                                key,
                                format!("UIKit cannot present `role=\"{name}\"`."),
                                &format!(
                                    "remove `role=\"{name}\"` or use a role supported by UIKit"
                                ),
                            );
                        }
                    }
                    Ok(_) => {}
                    Err(err) => refuse(
                        "host.ios.invalid-role".into(),
                        format!("iOS (UIKit) refuses invalid `role=\"{raw}\"`: {err}"),
                        "use a valid UIKit-presented role from `scene/tables/scene.json`",
                    ),
                });
            if !closed {
                refuse(
                    "host.ios.unproven-role".into(),
                    "UIKit needs to know every possible `role` value at build time.".into(),
                    "use a literal or closed conditional of UIKit-presented roles from `scene/tables/scene.json`",
                );
            }
        }
    }
    SceneAdmission {
        refusals,
        native_hints: bridge
            || select_control
            || slider
            || switch_control
            || file_picker
            || date_picker,
        bar_menus: !popovers.menus.is_empty(),
    }
}

impl From<local::ViewRefusal> for IosAdmissionRefusal {
    fn from(error: local::ViewRefusal) -> Self {
        use local::RefusalCause;
        let (key, guidance) = match error.cause {
            RefusalCause::MissingProvider => (
                "host.ios.native-views.missing-module".into(),
                Some("Add the Swift provider for this view under `modules/apple/`.".into()),
            ),
            RefusalCause::MissingPurpose(permission) => {
                let key = format!("apple.permissions.{permission}");
                let hint = format!(
                    "In app.json, set `{key}` to a nonempty string explaining why the app needs access."
                );
                (key, Some(hint))
            }
            RefusalCause::Configuration => ("host.ios.native-views.configuration".into(), None),
        };
        Self {
            range: None,
            nodes: error.node.into_iter().collect(),
            binding: None,
            key: Some(key),
            message: error.message,
            guidance,
        }
    }
}

pub(crate) fn ios_packages(
    plan: &Plan,
    app_dir: &Path,
) -> Result<local::Packages, Vec<IosAdmissionRefusal>> {
    local::check(plan, app_dir, exact_module_schema::Target::Ios)
        .map_err(|errors| errors.into_iter().map(IosAdmissionRefusal::from).collect())
}

pub(crate) fn check_product(
    (plan, map): &(Plan, contract::SourceMap),
    app_dir: &Path,
    canvas: bool,
    has_world: bool,
    other: Vec<String>,
    fix: &[&str],
) -> crate::Result<(bool, local::Packages)> {
    if let Some((full, sites)) = map.unpruned() {
        if let Err(refusals) = admit_ios_plan(full, app_dir, false) {
            return Err(product_failure(sites, refusals, Vec::new(), fix));
        }
    }
    let mut scene = inspect_scene(plan, canvas, has_world);
    match ios_packages(plan, app_dir) {
        Ok(packages) if scene.refusals.is_empty() && other.is_empty() => {
            return Ok((scene.bar_menus, packages));
        }
        Ok(_) => {}
        Err(errors) => scene.refusals.extend(errors),
    }
    Err(product_failure(map, scene.refusals, other, fix))
}

fn product_failure(
    map: &contract::SourceMap,
    refusals: Vec<IosAdmissionRefusal>,
    other: Vec<String>,
    fix: &[&str],
) -> crate::Failure {
    let sources: BTreeMap<_, _> = map.compiled_sources().collect();
    let range = |(file, span): (&Path, _)| {
        let text = sources.get(file)?;
        let (start, end) = contract::edits::span_byte_range(text, span)?;
        Some(Range::in_text(file.to_string_lossy(), text, start, end))
    };
    let failed = |message| crate::failure::check_failed(message, fix);
    let mut findings = Vec::new();
    for refusal in refusals {
        let mut finding = failed(refusal.message);
        finding.actual = refusal.key;
        finding.expected = refusal.guidance;
        let sites: BTreeSet<_> = refusal
            .nodes
            .iter()
            .filter_map(|node| map.node(node.0 as usize))
            .map(|(file, (span, _))| (file, span))
            .collect();
        for range in sites.into_iter().filter_map(range) {
            finding = if finding.range.is_none() {
                finding.range(range)
            } else {
                finding.related(range, "Another use.")
            };
        }
        findings.push(finding);
    }
    if !other.is_empty() {
        findings.push(failed(format!("UIKit cannot present {}", other.join(". "))));
    }
    crate::Failure::Admission(findings)
}

#[cfg(test)]
#[path = "admit_tests.rs"]
mod tests;
