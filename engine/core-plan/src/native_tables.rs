//! Optional native scene readers selected from property and style declarations.
use crate::sites::{node_bindings, BindingKey};
use exact_plan::{BindingKind, BindingsRow, EventKind, NodesId, NodesRow, Opcode, Plan, StrId};
use exact_schema::{NodeType, PropId};

/// Ordinals of the lift background on a native DragOffer (LLP 1263.003).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum LiftBackground {
    #[default]
    Auto,
    Transparent,
    Background,
    Grouped,
    SecondaryGrouped,
    TertiaryGrouped,
}

impl LiftBackground {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "auto" => Self::Auto,
            "transparent" => Self::Transparent,
            "-exact-background" => Self::Background,
            "-exact-grouped-background" => Self::Grouped,
            "-exact-secondary-grouped-background" => Self::SecondaryGrouped,
            "-exact-tertiary-grouped-background" => Self::TertiaryGrouped,
            _ => return None,
        })
    }
}

/// Asset paths must resolve inside the app bundle on every host.
pub fn bundled_tab_icon(src: &str) -> bool {
    src.starts_with("assets/")
        && src.ends_with(".png")
        && !src.split('/').any(|part| matches!(part, "" | "." | ".."))
}

/// Native fields accept a password or a keyboard from the scene table.
/// Live type changes use the field hint reader's fallback (LLP 1246.000).
pub fn unsupported_field_type<'a>(p: &'a Plan, b: &BindingsRow) -> Option<&'a str> {
    if !b.is_prop(crate::vocab::PropId::Type) {
        return None;
    }
    let word = p.str(StrId(crate::direct(&p.code_at(b.expr), Opcode::Str)?));
    (!word.eq_ignore_ascii_case("password")
        && !crate::catalog::KEYBOARDS
            .iter()
            .any(|k| k.eq_ignore_ascii_case(word)))
    .then_some(word)
}

/// The builder and mounted link resolve the same Settings command (LLP 1253.001).
pub fn appkit_settings_shortcut(keys: &str) -> bool {
    keys.split_whitespace().any(|token| {
        let Some((modifier, key)) = token.split_once('+') else {
            return false;
        };
        (key == "," || key.eq_ignore_ascii_case("comma"))
            && ["meta", "cmd", "command"]
                .iter()
                .any(|m| modifier.eq_ignore_ascii_case(m))
    })
}

/// The host labels unnamed windows separately from authored names.
pub fn appkit_window_name(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with('_')
        && !target
            .strip_prefix("window-")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn literal_string(plan: &Plan, expr: exact_plan::Code) -> Option<&str> {
    let (body, _) = plan.read_code_at(expr);
    crate::direct(&body, Opcode::Str).map(|id| plan.str(StrId(id)))
}

// Only internal links send Navigate to Core. A computed href or target can
// start opening windows after launch, so only rule out known literals here.
pub fn plan_uses_window_links(plan: &Plan) -> bool {
    plan.nodes.iter().any(|node| {
        let mut internal = false;
        let mut target = None;
        let mut settings = false;
        for binding in node_bindings(plan, &node) {
            if binding.kind != BindingKind::Prop {
                continue;
            }
            if binding.id == PropId::Href as u16 {
                internal = literal_string(plan, binding.expr)
                    .is_none_or(|url| url.starts_with('/') && !url.starts_with("//"));
            } else if binding.id == PropId::Target as u16 {
                target = Some(literal_string(plan, binding.expr).is_none_or(|value| {
                    value.eq_ignore_ascii_case("_blank")
                        || value.starts_with("_exact_")
                        || appkit_window_name(value)
                }));
            } else if binding.id == PropId::AccessibilityKeyShortcuts as u16 {
                settings = literal_string(plan, binding.expr).is_none_or(appkit_settings_shortcut);
            }
        }
        internal && target.unwrap_or(settings)
    })
}

pub fn plan_uses_menu_placement(plan: &Plan, token: &str) -> bool {
    plan.bindings.iter().any(|binding| {
        if !binding.is_prop(PropId::MenuPlacement) {
            return false;
        }
        let Some(value) = literal_string(plan, binding.expr) else {
            return true;
        };
        // A custom title can itself contain a placement token.
        let (before, after) = match value.split_once("menu(") {
            Some((head, title)) => (head, title.split_once(')').map_or("", |(_, tail)| tail)),
            None => (value, ""),
        };
        before
            .split_whitespace()
            .chain(after.split_whitespace())
            .any(|id| id == token)
    })
}

#[derive(Default)]
pub struct KeyListeners {
    pub any: bool,
    pub editor: bool,
    pub multiple: bool,
}

/// Preserve declaration identity for admission and host feature selection.
pub fn listeners(plan: &Plan, event: EventKind) -> impl Iterator<Item = (NodesId, NodesRow)> + '_ {
    (0..)
        .zip(plan.nodes.iter())
        .filter_map(move |(index, node)| {
            node.handlers
                .iter()
                .any(|h| plan.handler(h).event == event)
                .then_some((NodesId(index), node))
        })
}

pub fn key_listeners(plan: &Plan) -> KeyListeners {
    let mut keys = KeyListeners::default();
    for (_, node) in listeners(plan, EventKind::Key) {
        keys.editor |= node.node_type == NodeType::TextInput as u8;
        // Even one listener under a repeated template can have several instances.
        keys.multiple = keys.any
            || core::iter::successors(Some(node), |n| n.parent.map(|id| plan.node(id)))
                .any(|n| n.arm.is_some());
        keys.any = true;
        if keys.editor && keys.multiple {
            break;
        }
    }
    keys
}

/// An SVG rectangle can resize without changing any layout box.
pub fn rectangle_dimension(plan: &Plan, binding: &BindingsRow) -> bool {
    cfg!(any(not(exact_core_product), exact_vectors))
        && matches!(
            exact_schema::StyleId::from_bit(binding.id.into()),
            Some(exact_schema::StyleId::Width | exact_schema::StyleId::Height)
        )
        && plan.nodes.iter().any(|node| {
            node.node_type == NodeType::SvgRect as u8
                && node.bindings.iter().any(|id| {
                    let row = plan.binding(id);
                    row.kind == BindingKind::Style
                        && row.id == binding.id
                        && row.expr == binding.expr
                })
        })
}

pub fn bound_vector_metrics(plan: &Plan) -> bool {
    use crate::paint_field::{field, PaintField};
    plan.bindings.iter().any(|b| {
        b.kind == BindingKind::Style
            && exact_schema::StyleId::from_bit(b.id.into()).is_some_and(|id| {
                matches!(field::<true>(id.name()), Some(PaintField::VectorMetric(_)))
            })
            && crate::literal_value(plan, &b).is_none()
    })
}

pub fn node_has(plan: &Plan, kind: NodeType, prop: PropId) -> bool {
    plan.nodes.iter().any(|n| {
        n.node_type == kind as u8
            && node_bindings(plan, &n).any(|b| {
                b.kind == BindingKind::Prop
                    && PropId::from_wire(b.id) == Some(prop)
                    && (prop != PropId::Markup || literal_string(plan, b.expr) != Some("none"))
                    && (prop != PropId::Multiple
                        || plan.read_code_at(b.expr).0.as_ref()
                            != [Opcode::Bool as u8, 0, Opcode::Return as u8])
            })
    })
}

/// Single source of truth for UIKit popover presentation semantics (`P11`), shared
/// between `engine/core-engine` (`Dialogs::entry`/`publish`) and `apple/tool` (`admit_ios_plan`).
#[inline]
pub fn is_alertdialog_role(role: &str) -> bool {
    role == "alertdialog"
}

#[inline]
pub fn is_popover_command(cmd: &str) -> bool {
    cmd.to_ascii_lowercase().ends_with("-popover")
}

#[inline]
pub fn is_popover_hide_action(action: &str) -> bool {
    action.eq_ignore_ascii_case("hide")
}

pub fn uikit_panel_role(role: &str) -> bool {
    matches!(role, "dialog" | "group" | "generic")
}

pub fn uikit_panel_mode(mode: &str) -> bool {
    matches!(mode, "auto" | "manual")
}

pub struct PanelCommand<'a> {
    pub target: &'a str,
    pub source: Option<&'a str>,
    pub opens: bool,
}

/// UIKit checks literal arguments against the same panels as button invocations.
/// A jump into an argument list means the last arm alone cannot prove its value.
pub fn panel_commands(plan: &Plan) -> Option<alloc::vec::Vec<PanelCommand<'_>>> {
    let mut commands = alloc::vec::Vec::new();
    let candidate = |name: &str| matches!(name, "showPopover" | "hidePopover");
    if !plan.strings.iter().any(candidate) {
        return Some(commands);
    }
    for row in plan.actions.iter() {
        let mut joins = alloc::collections::BTreeSet::new();
        let mut args = [None; 2];
        for ins in exact_plan::bytecode::instructions_of(plan.code_at(row.body)) {
            let ins = ins.ok()?;
            if joins.remove(&ins.pc) {
                args = [None; 2];
            }
            let word = || plan.str(StrId(ins.args[0] as u32));
            match ins.op {
                Opcode::Str | Opcode::None => {
                    args = [args[1], (ins.op == Opcode::Str).then(word)];
                    continue;
                }
                Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfNone => {
                    joins.insert(ins.args[0] as usize);
                }
                Opcode::Command if candidate(word()) => {
                    let opens = word() == "showPopover";
                    let (target, source) = match (opens, ins.args[1]) {
                        (true, 2) => (args[0]?, args[1]),
                        (false, 1) => (args[1]?, None),
                        _ => return None,
                    };
                    commands.push(PanelCommand {
                        target,
                        source,
                        opens,
                    });
                }
                _ => {}
            }
            args = [None; 2];
        }
    }
    Some(commands)
}

#[inline]
pub fn uikit_refuses_popover_root(has_popover: bool, is_alertdialog: bool) -> bool {
    has_popover && !is_alertdialog
}

#[inline]
pub fn uikit_admits_popover_close(
    has_commandfor: bool,
    action_is_hide: bool,
    target_is_alertdialog_popover: bool,
) -> bool {
    !has_commandfor && action_is_hide && target_is_alertdialog_popover
}

#[cfg(exact_native)]
const FIELD: u8 = 1;
#[cfg(exact_native)]
const VIEWPORT: u8 = 2;
#[cfg(all(exact_native, exact_scene_admission))]
const TITLE: u8 = 4;
const EFFECT: u8 = 8;
#[cfg(exact_native)]
const DIALOG: u8 = 16;
#[cfg(exact_native)]
const DIALOG_PART: u8 = 32;
const SNAP: u8 = 64;
#[cfg(not(exact_core_no_std))]
const PRESENTATION: u8 = 128;

/// Before the first scene, only a literal on the unconditional root can request cover.
pub fn opening_viewport_cover(plan: &Plan) -> bool {
    let Some(root) = plan.nodes.iter().find(|node| {
        node.parent.is_none() && node.arm.is_none() && node.surface.is_none() && node.order == 0
    }) else {
        return false;
    };
    node_bindings(plan, &root).any(|b| {
        b.is_prop(crate::vocab::PropId::ViewportFit)
            && crate::literal_value(plan, &b).is_some_and(|v| v.as_str() == Some("cover"))
    })
}

/// A hostless native scene run can explicitly request the iOS column.
pub(crate) fn uikit_scene(host: crate::AdmissionHost, column: Option<crate::StyleColumn>) -> bool {
    host == crate::AdmissionHost::UIKit
        || (cfg!(exact_native)
            && host == crate::AdmissionHost::Portable
            && column == Some(crate::StyleColumn::Ios))
}

pub(crate) fn handlers(plan: &Plan, selection: bool) -> u8 {
    #[cfg(not(exact_core_no_std))]
    if crate::presentation::hears_pan(plan) || (selection && crate::uses_selection_group(plan)) {
        return PRESENTATION;
    }
    let _ = (plan, selection);
    0
}

pub fn needs_sheet_headers(plan: &Plan) -> bool {
    !crate::tags::sheet_headers(plan).is_empty()
}

pub fn uses_scroll_snap(plan: &Plan) -> bool {
    selection_for_native(plan, false) & SNAP != 0
}

pub fn selection(plan: &Plan) -> u8 {
    if cfg!(exact_native) {
        selection_for_native(plan, cfg!(exact_scene_admission))
    } else {
        0
    }
}

/// Computes the `NativeTables` bitmask required when compiling `plan` for a target archive
/// with `exact_native` (and optionally `exact_scene_admission` when `scene_admission == true`),
/// independent of whether the build tool itself was compiled with `--cfg exact_native`.
pub fn selection_for_native(plan: &Plan, scene_admission: bool) -> u8 {
    plan.bindings.iter().fold(handlers(plan, true), |mask, b| {
        mask | binding_for(&b, |id| {
            crate::support::native_reader_for(id, scene_admission)
        })
    })
}

#[cfg(exact_native)]
pub(crate) fn binding(b: &exact_plan::BindingsRow) -> u8 {
    binding_for(b, crate::support::native_reader)
}

fn binding_for(b: &exact_plan::BindingsRow, reader: impl FnOnce(u16) -> u8) -> u8 {
    #[cfg(not(exact_core_no_std))]
    if crate::presentation::resolves_policy(b) || crate::presentation::grouped_row(b) {
        return PRESENTATION;
    }
    use exact_schema::StyleId;
    match b.kind {
        BindingKind::Prop => reader(b.id),
        BindingKind::Style
            if b.id == StyleId::Opacity as u16 || b.id == StyleId::PointerEvents as u16 =>
        {
            EFFECT
        }
        BindingKind::Style
            if b.id == StyleId::ScrollSnapType as u16
                || b.id == StyleId::ScrollSnapAlign as u16
                || b.id == StyleId::ScrollSnapStop as u16 =>
        {
            SNAP
        }
        _ => 0,
    }
}

// Derive link selection and admission from the same reader list. A selected
// bit cannot admit a decoded plan if the host removed its reader.
macro_rules! native_readers {
    ($( $(#[$attr:meta])* $field:ident: $ty:ty = $bit:ident => $reader:path; )*) => {
        #[derive(Clone, Copy)]
        pub struct NativeTables {
            #[cfg(feature = "desktop-audio")]
            pub(crate) desktop_audio: bool,
            #[cfg(feature = "desktop-audio")]
            pub(crate) desktop_video: bool,
            #[cfg(feature = "desktop-audio")]
            pub(crate) media_time: bool,
            #[cfg(feature = "desktop-audio")]
            pub(crate) media_seek: bool,
            #[cfg(feature = "desktop-audio")]
            pub(crate) media_volume: bool,
            #[cfg(feature = "text-export")]
            pub(crate) text_export: bool,
            #[cfg(feature = "range-text")]
            pub(crate) range_text: bool,
            #[cfg(feature = "before-unload")]
            pub(crate) before_unload: bool,
            #[cfg(feature = "gtk-live")]
            pub(crate) live_delivery: bool,
            mask: u8,
            pub(crate) sheet_headers: Option<crate::tags::PrepareHeaders>,
            pub(crate) style_snapshot: bool,
            pub(crate) preview: bool,
            pub selectable_paragraphs: bool,
            /// Transitions can link the presentation reader without the UIKit interaction.
            pub selection_groups: bool,
            #[cfg(any(not(exact_core_product), not(exact_native), target_os = "linux"))]
            pub(crate) host: Option<crate::AdmissionHost>,
            #[cfg(exact_native)]
            check: Option<fn(&Plan, bool, &mut crate::Admission)>,
            $(
                #[cfg(exact_native)]
                $(#[$attr])*
                pub $field: Option<$ty>,
            )*
        }

        impl NativeTables {
            pub const fn select<const MASK: u8>() -> Self {
                Self {
                    #[cfg(feature = "desktop-audio")]
                    desktop_audio: false,
                    #[cfg(feature = "desktop-audio")]
                    desktop_video: false,
                    #[cfg(feature = "desktop-audio")]
                    media_time: false,
                    #[cfg(feature = "desktop-audio")]
                    media_seek: false,
                    #[cfg(feature = "desktop-audio")]
                    media_volume: false,
                    #[cfg(feature = "text-export")]
                    text_export: false,
                    #[cfg(feature = "range-text")]
                    range_text: false,
                    #[cfg(feature = "before-unload")]
                    before_unload: false,
                    #[cfg(feature = "gtk-live")]
                    live_delivery: false,
                    mask: MASK,
                    sheet_headers: None,
                    style_snapshot: false,
                    preview: false,
                    selectable_paragraphs: false,
                    selection_groups: false,
                    #[cfg(any(not(exact_core_product), not(exact_native), target_os = "linux"))]
                    host: None,
                    #[cfg(exact_native)]
                    check: if MASK & (FIELD | VIEWPORT | DIALOG | DIALOG_PART) != 0 {
                        Some(rows::check::<MASK, false>)
                    } else {
                        None
                    },
                    $(
                        #[cfg(exact_native)]
                        $(#[$attr])*
                        $field: if MASK & $bit != 0 { Some($reader) } else { None },
                    )*
                }
            }

            pub const fn mask(self) -> u8 {
                #[cfg(not(exact_native))]
                return self.mask;
                #[cfg(exact_native)]
                {
                    let mut installed = 0;
                    $(
                        $(#[$attr])*
                        if self.$field.is_some() {
                            installed |= $bit;
                        }
                    )*
                    self.mask & installed
                }
            }
        }
    };
}

native_readers! {
    field: rows::Field = FIELD => rows::field;
    viewport: rows::Viewport = VIEWPORT => rows::viewport;
    #[cfg(exact_scene_admission)]
    title: rows::Reader = TITLE => rows::title;
    effect: rows::Effect = EFFECT => rows::effect;
    dialog: rows::Dialog = DIALOG => rows::dialog;
    dialog_part: rows::Part = DIALOG_PART => rows::part;
    snap: rows::Snap = SNAP => rows::snap;
    presentation: fn(&Plan, Option<crate::StyleLink>) -> crate::presentation::Policies
        = PRESENTATION => crate::presentation::resolve_with;
}

impl NativeTables {
    pub const DYNAMIC: Self = Self::select::<{ u8::MAX }>()
        .with_selection(true, true)
        .with_sheet_headers();

    /// The hostless style reader observes authored values through DevStyleSnapshot.
    pub const STYLE_SNAPSHOT: Self = Self {
        style_snapshot: true,
        ..Self::DYNAMIC
    };

    /// A portable development session records commands without a presenter.
    pub const PREVIEW: Self = Self {
        preview: true,
        ..Self::DYNAMIC
    };

    pub const fn with_sheet_headers(mut self) -> Self {
        self.sheet_headers = Some(crate::tags::prepare_headers);
        self
    }

    pub const fn with_selection(mut self, paragraphs: bool, groups: bool) -> Self {
        self.selectable_paragraphs = paragraphs;
        self.selection_groups = groups;
        self
    }

    /// A portable listener for the audio element's source and pause state.
    #[cfg(feature = "desktop-audio")]
    pub const DESKTOP_AUDIO: Self = Self {
        desktop_audio: true,
        ..Self::select::<0>()
    };

    /// A desktop media presenter that also paints decoded video frames.
    #[cfg(feature = "desktop-audio")]
    pub const DESKTOP_VIDEO: Self = Self {
        desktop_video: true,
        ..Self::DESKTOP_AUDIO
    };

    /// The presenter supplies position and duration for the active load.
    #[cfg(feature = "desktop-audio")]
    pub const fn with_media_time(mut self, enabled: bool) -> Self {
        self.media_time = enabled && self.desktop_audio;
        self.media_seek &= self.media_time;
        self
    }

    /// The timed presenter accepts fastSeek on the current media element.
    #[cfg(feature = "desktop-audio")]
    pub const fn with_media_seek(mut self, enabled: bool) -> Self {
        self.media_seek = enabled && self.media_time;
        self
    }

    /// The presenter applies volume and muted to its own decoder.
    #[cfg(feature = "desktop-audio")]
    pub const fn with_media_volume(mut self, enabled: bool) -> Self {
        self.media_volume = enabled && self.desktop_audio;
        self
    }

    /// A picker for one text snapshot. This never admits a file source.
    #[cfg(feature = "text-export")]
    pub const fn with_text_export(mut self) -> Self {
        self.text_export = true;
        self
    }

    #[cfg(feature = "range-text")]
    pub const fn with_range_text(mut self) -> Self {
        self.range_text = true;
        self
    }

    #[cfg(feature = "before-unload")]
    pub const fn with_before_unload(mut self) -> Self {
        self.before_unload = true;
        self
    }

    /// The desktop resolves scroll spacing on the same computed boxes as native hosts.
    pub const GTK: Self = Self {
        #[cfg(any(not(exact_core_product), not(exact_native), target_os = "linux"))]
        host: Some(crate::AdmissionHost::Gtk),
        ..Self::select::<{ u8::MAX }>()
    };

    /// Only a GTK presenter with a signed update store can check for a replacement.
    #[cfg(feature = "gtk-live")]
    pub const GTK_LIVE: Self = Self {
        live_delivery: true,
        ..Self::GTK
    };

    /// The test runner can admit a native scene without installing a presenter.
    #[cfg(any(not(exact_native), not(exact_core_product)))]
    pub const UIKIT_TEST: Self = Self {
        host: Some(crate::AdmissionHost::UIKit),
        #[cfg(exact_native)]
        check: Some(rows::check::<{ u8::MAX }, true>),
        ..Self::DYNAMIC
    };

    #[cfg(exact_native)]
    pub(crate) fn admit(self, plan: &Plan, sheet_host: bool, admission: &mut crate::Admission) {
        if let Some(check) = self.check {
            check(plan, sheet_host, admission);
        }
    }
}

#[cfg(not(exact_core_no_std))]
/// Shared dialog and route encoding for the host's sheet grabber.
pub fn grabber(value: &str) -> Option<u32> {
    match value {
        "auto" => Some(0),
        "visible" => Some(1),
        "hidden" => Some(2),
        _ => None,
    }
}

pub(crate) fn sheet_dialog(plan: &Plan, node: &exact_plan::NodesRow) -> bool {
    use crate::vocab::PropId;
    crate::sites::dialog_block(plan, node)
        && !node_bindings(plan, node).any(|b| {
            if b.kind != BindingKind::Prop {
                return false;
            }
            match PropId::from_wire(b.id) {
                Some(PropId::Popover) => true,
                Some(PropId::AccessibilityRole) => {
                    crate::code::binding_closed_values(plan, &b, |v| {
                        (!is_alertdialog_role(v.as_str()?)).then_some(())
                    })
                    .is_none()
                }
                _ => false,
            }
        })
}

/// A build without native tables still checks the sheet bindings for the target host.
#[cfg(not(any(exact_native, exact_core_no_std)))]
pub(crate) fn check_sheet_bindings(
    plan: &Plan,
    sheet_host: bool,
    admission: &mut crate::Admission,
) {
    if !admission.used.contains_key("prop.navigationDetent")
        && !admission.used.contains_key("prop.navigationGrabber")
    {
        return;
    }
    for node in plan.nodes.iter() {
        for binding in node_bindings(plan, &node) {
            if binding.kind == BindingKind::Prop {
                check_sheet(plan, &node, &binding, sheet_host, admission);
            }
        }
    }
}

#[cfg(not(exact_core_no_std))]
fn check_sheet(
    plan: &Plan,
    node: &exact_plan::NodesRow,
    binding: &exact_plan::BindingsRow,
    sheet_host: bool,
    admission: &mut crate::Admission,
) {
    use exact_schema::PropId;
    let valid: fn(&str) -> bool = match PropId::from_wire(binding.id) {
        Some(PropId::NavigationDetent) => |s| exact_schema::detents::validate(s).is_ok(),
        Some(PropId::NavigationGrabber) => |s| grabber(s).is_some(),
        _ => return,
    };
    use exact_plan::RoutePresentation::{ModalOnCompact, Sheet};
    let dialog = sheet_host && sheet_dialog(plan, node);
    let routed = binding.id == PropId::NavigationGrabber as u16
        && !crate::sites::dialog_block(plan, node)
        && node_bindings(plan, node).any(|b| b.is_prop(PropId::NavigationKey))
        && plan
            .routes
            .iter()
            .any(|r| matches!(r.presentation, Sheet | ModalOnCompact));
    if !dialog && !routed {
        let key = crate::binding_name(binding);
        *admission.missing.entry(key).or_default() += 1;
    } else if crate::code::binding_closed_values(plan, binding, |v| {
        valid(v.as_str()?).then_some(())
    })
    .is_none()
    {
        admission.count(format!("value.{}", crate::binding_name(binding)), 1, false);
    }
}

/// Command IDs resolve across mounted views by lowest node number. Inline runs
/// cannot be command targets and are outside the core's admitted tree.
#[cfg(exact_native)]
#[doc(hidden)]
#[derive(Default)]
pub struct CommandTargets(std::collections::BTreeMap<String, u32>);

#[cfg(exact_native)]
impl CommandTargets {
    pub fn record(&mut self, id: String, node: u32) {
        self.0
            .entry(id)
            .and_modify(|first| *first = (*first).min(node))
            .or_insert(node);
    }

    pub fn resolve(&self, id: &str) -> Option<u32> {
        self.0.get(id).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(exact_native)]
mod rows {
    use crate::sites::{node_bindings, BindingKey};
    use exact_core::scene_delta::{columns::Value, Properties};
    use exact_core_eval::native_props::string_property;
    use exact_scene::{
        field_capitalization as capitalization, field_keyboard as keyboard,
        field_returnkey as return_key, FieldHints, Side, Sides,
    };
    use exact_schema::{NodeType, PropId};

    pub(super) fn check<const MASK: u8, const AUTHORED: bool>(
        plan: &super::Plan,
        sheet_host: bool,
        admission: &mut crate::Admission,
    ) {
        let mut targets = None;
        for node in plan.nodes.iter() {
            for binding in node_bindings(plan, &node).filter(|b| b.kind == super::BindingKind::Prop)
            {
                let validate: fn(&str) -> bool = match PropId::from_wire(binding.id) {
                    Some(PropId::Command) if MASK & super::DIALOG_PART != 0 => {
                        let ok = crate::code::word_domain::<true>(plan, &binding, |s| {
                            (AUTHORED || cfg!(exact_host_appkit) || !super::is_popover_command(s))
                                && exact_scene::native_command(s).is_ok()
                        });
                        if !ok {
                            *admission
                                .missing
                                .entry(crate::binding_name(&binding))
                                .or_default() += 1;
                        }
                        continue;
                    }
                    Some(PropId::Commandfor) if MASK & super::DIALOG_PART != 0 => {
                        let resolved = targets.get_or_insert_with(|| DeclaredTargets::new(plan));
                        let mut valid = true;
                        let closed = crate::code::closed_words(plan, &binding, |target| {
                            valid &= !target.is_empty() && resolved.has_target(plan, target);
                        });
                        let ok = if closed {
                            valid
                        } else {
                            !resolved.dynamic.is_empty() || !resolved.literal.is_empty()
                        };
                        if !ok {
                            *admission
                                .missing
                                .entry(crate::binding_name(&binding))
                                .or_default() += 1;
                        }
                        continue;
                    }
                    Some(PropId::ViewportFit) if MASK & super::VIEWPORT != 0 => {
                        |s| viewport_cover(s).is_ok()
                    }
                    Some(PropId::NavigationDetent | PropId::NavigationGrabber)
                        if MASK & super::DIALOG != 0 =>
                    {
                        super::check_sheet(plan, &node, &binding, sheet_host, admission);
                        continue;
                    }
                    Some(PropId::Closedby) if MASK & super::DIALOG != 0 => {
                        |s| closedby_value(s).is_ok()
                    }
                    Some(PropId::AlertPart) if MASK & super::DIALOG_PART != 0 => {
                        |s| part_value(s).is_ok()
                    }
                    _ if MASK & super::FIELD == 0
                        || node.node_type != NodeType::TextInput as u8 =>
                    {
                        continue;
                    }
                    Some(PropId::InputMode) => |s| keyboard(&s.to_ascii_lowercase()).is_ok(),
                    Some(PropId::EnterKeyHint) => |s| return_key(&s.to_ascii_lowercase()).is_ok(),
                    Some(PropId::Autocapitalize)
                        if crate::sites::literal_prop(plan, &node, PropId::Type).is_some_and(
                            |id| ignores_capitalization(&plan.str(id).to_ascii_lowercase()),
                        ) =>
                    {
                        // Special fields ignore the spelling, but numbers are not keywords.
                        |_| true
                    }
                    Some(PropId::Autocapitalize) => {
                        |s| capitalization(&s.to_ascii_lowercase()).is_ok()
                    }
                    Some(PropId::Autocomplete) => |s| autocomplete(s).is_ok(),
                    _ => continue,
                };
                if !crate::code::word_domain::<true>(plan, &binding, validate) {
                    admission.count(format!("value.{}", crate::binding_name(&binding)), 1, false);
                }
            }
        }
    }

    #[derive(Default)]
    struct DeclaredTargets {
        literal: super::CommandTargets,
        dynamic: Vec<exact_plan::BindingsRow>,
    }

    impl DeclaredTargets {
        fn new(plan: &super::Plan) -> Self {
            let mut targets = Self::default();
            for (index, node) in plan.nodes.iter().enumerate() {
                let binding = node_bindings(plan, &node)
                    .filter(|b| b.is_prop(PropId::Id))
                    .last();
                let Some(binding) = binding else { continue };
                if let Some(id) = crate::direct(&plan.code_at(binding.expr), super::Opcode::Str) {
                    targets
                        .literal
                        .record(plan.str(exact_plan::StrId(id)).to_owned(), index as u32);
                } else {
                    targets.dynamic.push(binding);
                }
            }
            targets
        }

        fn has_target(&self, plan: &super::Plan, target: &str) -> bool {
            if self.literal.resolve(target).is_some() {
                return true;
            }
            self.dynamic.iter().any(|binding| {
                let mut found = false;
                let closed = crate::code::closed_words(plan, binding, |w| found |= w == target);
                found || !closed
            })
        }
    }

    pub type Viewport = fn(&Properties, u32, bool, &mut Sides) -> Result<(), String>;
    #[cfg(exact_scene_admission)]
    pub type Reader = fn(&Properties, u32, &mut Sides) -> Result<(), String>;
    pub type Field = fn(&Properties, &str, &mut FieldHints) -> Result<(), String>;
    pub type Effect = fn(u32, Option<f32>, Option<bool>, bool, &mut Sides);

    pub type Dialog = fn(&Properties) -> Result<(u32, String, u32), String>;
    pub type Part = fn(&Properties) -> Result<(Option<u32>, bool), String>;
    pub type Snap = fn(
        &exact_core::CoreSession,
        exact_core::SlotId,
        u32,
        u8,
        [f32; 4],
        Option<(u32, u8, [f32; 2])>,
        &mut Sides,
    );

    pub(super) fn dialog(props: &Properties) -> Result<(u32, String, u32), String> {
        let closes = closedby_value(
            word(props, PropId::Closedby)?
                .as_deref()
                .unwrap_or("closerequest"),
        )?;
        let detents = word(props, PropId::NavigationDetent)?
            .filter(|s| !s.trim_matches(' ').is_empty())
            .unwrap_or_default();
        let grabber = word(props, PropId::NavigationGrabber)?;
        let grabber = super::grabber(grabber.as_deref().unwrap_or("auto"))
            .ok_or("navigationGrabber needs visible, hidden or auto")?;
        Ok((closes, detents, grabber))
    }

    fn closedby_value(value: &str) -> Result<u32, String> {
        match value {
            "none" => Ok(0),
            "closerequest" => Ok(1),
            "any" => Ok(2),
            other => Err(format!(
                "closedby `{other}` has no UIKit meaning; use none, closerequest or any"
            )),
        }
    }

    pub(super) fn part(props: &Properties) -> Result<(Option<u32>, bool), String> {
        let part = word(props, PropId::AlertPart)?
            .as_deref()
            .map(part_value)
            .transpose()?;
        Ok((part, props.flag(PropId::Destructive as u16) == Some(true)))
    }

    fn part_value(value: &str) -> Result<u32, String> {
        match value {
            "title" => Ok(1),
            "message" => Ok(2),
            "actions" => Ok(3),
            other => Err(format!(
                "alertPart `{other}` is unknown; use the compiler's alert parts"
            )),
        }
    }

    fn word(props: &Properties, key: PropId) -> Result<Option<String>, String> {
        match props.carried().and_then(|set| set.get(key as u16).cloned()) {
            Some(Value::Str(word)) => word.try_string().map(Some).map_err(|e| format!("{e:?}")),
            _ => Ok(None),
        }
    }

    fn ignores_capitalization(ty: &str) -> bool {
        matches!(ty, "email" | "url" | "password")
    }

    pub(super) fn field(props: &Properties, ty: &str, row: &mut FieldHints) -> Result<(), String> {
        let read = |id| word(props, id);
        row.markdown = if read(PropId::Markup)?.as_deref() == Some("markdown") {
            let data = read(PropId::Dataset)?.unwrap_or_default();
            let paragraphs = string_property(&data, "markdown-paragraphs");
            1 + u32::from(paragraphs.as_deref() == Some("true"))
        } else {
            0
        };
        row.multiple =
            u32::from(ty == "email" && props.flag(PropId::Multiple as u16) == Some(true));
        let hint = |id, current, parse: fn(&str) -> Result<u32, String>| {
            read(id)?.map_or(Ok(current), |s| parse(&s.to_ascii_lowercase()))
        };
        if !ignores_capitalization(ty) {
            row.capitalization = hint(PropId::Autocapitalize, row.capitalization, capitalization)?;
        }
        row.keyboard = hint(PropId::InputMode, row.keyboard, keyboard)?;
        row.returnkey = hint(PropId::EnterKeyHint, row.returnkey, return_key)?;
        if let Some(value) = read(PropId::Autocomplete)? {
            let (content, off) = autocomplete(&value)?;
            row.content = content.unwrap_or(row.content);
            row.spelling_off = off.into();
            row.correction_off |= u32::from(off);
        }
        row.correction_off |= u32::from(read(PropId::Autocorrect)?.as_deref() == Some("off"));
        row.spelling_off |= u32::from(read(PropId::Spellcheck)?.as_deref() == Some("false"));
        let off = |prop: PropId| u32::from(props.flag(prop as u16) == Some(false));
        row.substitutions_off = off(PropId::SmartQuotes)
            | off(PropId::SmartDashes) << 1
            | off(PropId::TextReplacement) << 2;
        Ok(())
    }

    fn autocomplete(value: &str) -> Result<(Option<u32>, bool), String> {
        let lower = value.to_ascii_lowercase();
        let mut tokens: Vec<_> = lower.split_ascii_whitespace().collect();
        let off = tokens == ["off"];
        if tokens.last() == Some(&"webauthn") {
            tokens.pop();
        }
        let content = tokens.pop().unwrap_or("on");
        if (matches!(content, "tel" | "email" | "impp") || content.starts_with("tel-"))
            && tokens
                .last()
                .is_some_and(|t| matches!(*t, "home" | "work" | "mobile" | "fax" | "pager"))
        {
            tokens.pop();
        }
        if tokens
            .last()
            .is_some_and(|t| matches!(*t, "shipping" | "billing"))
        {
            tokens.pop();
        }
        if tokens
            .last()
            .is_some_and(|t| t.starts_with("section-") && t.len() > 8)
        {
            tokens.pop();
        }
        if !tokens.is_empty() {
            return Err(format!(
                "autocomplete `{value}` has invalid HTML autofill tokens; use one field token after its section and address/contact qualifiers"
            ));
        }
        let content = (content != "on")
            .then(|| exact_scene::field_content(content))
            .transpose()?;
        Ok((content, off))
    }

    pub(super) fn viewport(
        props: &Properties,
        node: u32,
        root: bool,
        sides: &mut Sides,
    ) -> Result<(), String> {
        if let Some(value) = word(props, PropId::ViewportFit)? {
            let cover = viewport_cover(&value)?;
            if root {
                let row = exact_scene::ViewportFit::new(node, cover);
                exact_scene::ViewportFit::of_mut(sides).insert(row.key(), (row, String::new()));
            }
        }
        if let Some(set) = props.carried() {
            // Skip inset declarations for the common case without native inset overrides.
            let last = set.rows().last().map_or(0, |(key, _)| *key);
            if last >= PropId::ScrollInsetAdjustment as u16 {
                use exact_schema::safe_area::{
                    inset_value, InsetValue, MARGIN_PROPERTIES, SCROLL_PROPERTIES,
                };
                let read = |key: PropId| {
                    let Value::Str(text) = set.get(key as u16)? else {
                        return None;
                    };
                    text.with_str(|value| inset_value(key, value))
                };
                let choice = |value| match value {
                    Some(InsetValue::Policy(n)) => n,
                    _ => 0,
                };
                let edges = |value| match value {
                    Some(InsetValue::Edges(edges)) => edges,
                    _ => [0.; 4],
                };
                if let Some(value) = read(PropId::RespectsSystemMinimumLayoutMargins) {
                    let row = exact_scene::ControllerMargins::new(node, choice(Some(value)));
                    exact_scene::ControllerMargins::of_mut(sides)
                        .insert(row.key(), (row, String::new()));
                }
                if last >= PropId::LayoutMargins as u16 {
                    let values = MARGIN_PROPERTIES.map(read);
                    // Keep a declared unset on the view tier. UIKit's getters
                    // already include the safe area after attachment.
                    if values.iter().any(Option::is_some) {
                        let [physical, directional, preserve, safe] = values;
                        let (mode, margins) = match (physical, directional) {
                            (Some(InsetValue::Edges(v)), _) => (1, v),
                            (_, Some(InsetValue::Edges(v))) => (2, v),
                            _ => (0, [0.; 4]),
                        };
                        let [top, first, bottom, second] = margins;
                        let row = exact_scene::ViewMargins::new(
                            node,
                            mode,
                            choice(preserve),
                            choice(safe),
                            top,
                            first,
                            bottom,
                            second,
                        );
                        exact_scene::ViewMargins::of_mut(sides)
                            .insert(row.key(), (row, String::new()));
                    }
                }
                let values =
                    SCROLL_PROPERTIES.map(|key| read(key).filter(|v| *v != InsetValue::Unset));
                if values.iter().any(Option::is_some) {
                    let [mode, indicators, content, vertical, horizontal] = values;
                    let [ct, cr, cb, cl] = edges(content);
                    let [vt, vr, vb, vl] = edges(vertical);
                    let [ht, hr, hb, hl] = edges(horizontal);
                    let row = exact_scene::ScrollPolicy::new(
                        node,
                        choice(mode),
                        choice(indicators),
                        ct,
                        cr,
                        cb,
                        cl,
                        vt,
                        vr,
                        vb,
                        vl,
                        ht,
                        hr,
                        hb,
                        hl,
                    );
                    exact_scene::ScrollPolicy::of_mut(sides)
                        .insert(row.key(), (row, String::new()));
                }
            }
            let code = |key: PropId, choices: &[&str]| {
                let Some(Value::Str(text)) = set.get(key as u16) else {
                    return 0;
                };
                text.with_str(|s| {
                    choices
                        .iter()
                        .position(|&v| s == v)
                        .map_or(0, |i| i as u32 + 1)
                })
            };
            let style = code(
                PropId::StatusBarStyle,
                &["auto", "light-content", "dark-content"],
            );
            let visibility = match set.get(PropId::SystemBarsHidden as u16) {
                Some(Value::Bool(false)) => 1,
                Some(Value::Bool(true)) => 2,
                _ => 0,
            };
            if style != 0 || visibility != 0 {
                let fade = code(PropId::StatusBarAnimation, &["fade"]);
                let row = exact_scene::SystemBars::new(node, style, visibility, fade);
                exact_scene::SystemBars::of_mut(sides).insert(row.key(), (row, String::new()));
            }
        }
        Ok(())
    }

    fn viewport_cover(value: &str) -> Result<u32, String> {
        match value {
            "cover" => Ok(1),
            "auto" | "contain" => Ok(0),
            _ => Err(format!(
                "viewport-fit `{value}` is unknown; use auto, contain or cover"
            )),
        }
    }

    #[cfg(exact_scene_admission)]
    pub(super) fn title(props: &Properties, node: u32, sides: &mut Sides) -> Result<(), String> {
        if let Some(title) = word(props, PropId::HeadTitle)? {
            let row = exact_scene::DocumentTitle::new(node);
            exact_scene::DocumentTitle::of_mut(sides).insert(row.key(), (row, title));
        }
        Ok(())
    }

    pub(super) fn effect(
        node: u32,
        opacity: Option<f32>,
        interactive: Option<bool>,
        styled: bool,
        sides: &mut Sides,
    ) {
        if opacity.is_some() || interactive.is_some() || styled {
            let row = exact_scene::Effect::new(
                node,
                opacity.unwrap_or(1.),
                interactive.unwrap_or(true).into(),
                styled.into(),
            );
            exact_scene::Effect::of_mut(sides).insert(row.key(), (row, String::new()));
        }
    }

    pub(super) fn snap(
        core: &exact_core::CoreSession,
        slot: exact_core::SlotId,
        node: u32,
        snap: u8,
        frame: [f32; 4],
        port: Option<(u32, u8, [f32; 2])>,
        sides: &mut Sides,
    ) {
        let (x, y, mandatory) = exact_core::style_ir::literal::scroll_snap_type_axes(snap);
        if x || y {
            let [top, right, bottom, left] =
                super::scroll_edges(core, slot, false).map(|v| v as f32 / 64.);
            let row = exact_scene::SnapPort::new(
                node,
                u32::from(x) | u32::from(y) << 1,
                u32::from(mandatory),
                top,
                right,
                bottom,
                left,
            );
            exact_scene::SnapPort::of_mut(sides).insert(row.key(), (row, String::new()));
        }
        let align = snap >> 4;
        if align == 0 {
            return;
        }
        let Some((owner, owner_type, [dx, dy])) = port else {
            return;
        };
        let (px, py, _) = exact_core::style_ir::literal::scroll_snap_type_axes(owner_type);
        let axis = |enabled: bool, vertical: bool| {
            if enabled {
                u32::from(exact_core::style_ir::literal::scroll_snap_align_along(
                    align, vertical,
                ))
            } else {
                0
            }
        };
        let (x_align, y_align) = (axis(px, false), axis(py, true));
        if x_align != 0 || y_align != 0 {
            let [top, right, bottom, left] =
                super::scroll_edges(core, slot, true).map(|v| v as f32 / 64.);
            let row = exact_scene::SnapArea::new(
                node,
                owner,
                u32::from(snap & exact_core::style_ir::literal::SNAP_STOP_ALWAYS != 0),
                x_align,
                y_align,
                dx - left,
                dy - top,
                (frame[2] + left + right).max(0.),
                (frame[3] + top + bottom).max(0.),
            );
            exact_scene::SnapArea::of_mut(sides).insert(row.key(), (row, String::new()));
        }
    }
}

/// Resolve scroll spacing for both reveal and snap, in 1/64 points.
/// Percentages use the settled scrollport, before native insets.
pub fn scroll_edges(
    core: &exact_core::CoreSession,
    slot: exact_core::SlotId,
    margin: bool,
) -> [i32; 4] {
    use exact_core::style_ir::StylePropId as P;
    let Some(style) = core.computed_style(slot) else {
        return [0; 4];
    };
    if margin {
        return style.scroll_margins();
    }
    let mut edges = [0; 4];
    let mut port = None;
    for (i, prop) in P::SCROLL_PADDING.into_iter().enumerate() {
        let Some(value) = style.extension(prop) else {
            continue;
        };
        let Some(port) = port.get_or_insert_with(|| core.scroll_port(slot)) else {
            continue;
        };
        let basis = if i % 2 == 0 { port.height } else { port.width };
        let units = crate::vocab::f64_round(f64::from(basis * 64.)) as i32;
        if let Ok(Some(length)) = value.length(units) {
            edges[i] = length.max(0);
        }
    }
    edges
}

/// A fixed multiline editor is the only owner of the UIKit selection callback.
/// Dynamic tags can become a different control while retaining the handler.
pub(super) fn is_textarea(plan: &Plan, node: &exact_plan::NodesRow) -> bool {
    node.node_type == crate::vocab::NodeType::TextInput as u8
        && crate::sites::literal_text(plan, node, crate::vocab::PropId::SemanticTag)
            == Some("textarea")
}

/// Whether `node_type` is a `<scroll>` or `<list>` node eligible for pull-to-refresh.
pub fn is_refresh_owner(node_type: u8) -> bool {
    node_type == crate::vocab::NodeType::ScrollView as u8
        || node_type == crate::vocab::NodeType::List as u8
}

/// Whether `node` binds a non-`None` `refreshing=` prop.
pub fn node_binds_refreshing(p: &Plan, node: &exact_plan::NodesRow) -> bool {
    node.bindings.iter().any(|id| binding_is_refreshing(p, id))
}

pub fn binding_is_refreshing(p: &Plan, id: exact_plan::BindingsId) -> bool {
    let b = p.binding(id);
    b.is_prop(crate::vocab::PropId::Refreshing)
        && p.code_at(b.expr)
            != [
                exact_plan::Opcode::None as u8,
                exact_plan::Opcode::Return as u8,
            ]
}

/// Contract lowers audio to a video leaf with a fixed semantic tag (LLP 1042).
pub fn is_audio(plan: &Plan, node: &exact_plan::NodesRow) -> bool {
    node.node_type == crate::vocab::NodeType::Video as u8
        && crate::sites::literal_text(plan, node, crate::vocab::PropId::SemanticTag)
            == Some("audio")
}

pub fn uses_audio(plan: &Plan) -> bool {
    plan.nodes.iter().any(|node| is_audio(plan, &node))
}

#[cfg(feature = "desktop-audio")]
pub(crate) fn desktop_media(plan: &Plan, n: &exact_plan::NodesRow, tables: &NativeTables) -> bool {
    use crate::vocab::PropId::*;
    use exact_plan::EventKind::*;
    (tables.desktop_video || is_audio(plan, n))
        && node_bindings(plan, &n).all(|b| {
            b.kind != BindingKind::Prop
                || match crate::vocab::PropId::from_wire(b.id) {
                    Some(SemanticTag | Src | Paused | Id | TestId) => true,
                    Some(Volume | Muted) => tables.media_volume,
                    _ => false,
                }
        })
        && n.handlers.iter().all(|id| match plan.handler(id).event {
            Ended | Error => true,
            Timeupdate | Durationchange => tables.media_time,
            _ => false,
        })
}

pub fn requests_playback_controls(plan: &Plan, binding: &BindingsRow) -> bool {
    binding.is_prop(crate::vocab::PropId::Controls)
        && crate::literal_value(plan, binding) != Some(exact_plan::Value::Bool(false))
}

/// Only a per-app UIKit archive can carry the foreground player.
pub fn foreground_audio(plan: &Plan, node: &exact_plan::NodesRow) -> bool {
    use crate::vocab::PropId::*;
    cfg!(any(exact_audio, not(target_os = "ios")))
        && node.handlers.is_empty()
        && node_bindings(plan, node).all(|b| {
            b.kind != BindingKind::Prop
                || match crate::vocab::PropId::from_wire(b.id) {
                    Some(
                        SemanticTag | Src | Paused | Autoplay | Loop | Muted | Volume
                        | PlaybackRate | Id | TestId | AccessibilityLabel,
                    ) => true,
                    Some(Controls) => !requests_playback_controls(plan, &b),
                    _ => false,
                }
        })
}

/// A rectangular workspace page (LLP 1115.002). A scroll keeps the button-list
/// projection. A table has a fixed header and one keyed row template.
#[cfg(not(exact_core_product))]
pub fn workspace_columns(
    p: &Plan,
    table: NodesId,
) -> Result<alloc::vec::Vec<alloc::string::String>, &'static str> {
    use crate::sites::{enclosing_row, literal_text};
    use alloc::vec::Vec;
    let root = p.node(table);
    if root.node_type == NodeType::ScrollView as u8 {
        return Ok(Vec::new());
    }
    let tag = |id| literal_text(p, &p.node(id), PropId::SemanticTag);
    let mut children = alloc::vec![Vec::new(); p.nodes.len()];
    for (index, node) in p.nodes.iter().enumerate() {
        if let Some(parent) = enclosing_row(p, &node) {
            children[parent.0 as usize].push(NodesId(index as u32));
        }
    }
    for siblings in &mut children {
        siblings.sort_by_key(|&id| p.node(id).order);
    }
    let children = |parent: NodesId| children[parent.0 as usize].as_slice();
    let Some(scroll) = root
        .parent
        .filter(|&id| p.node(id).node_type == NodeType::ScrollView as u8)
    else {
        return Err("name a scroll or a table directly inside a scroll");
    };
    if tag(table) != Some("table") || children(scroll) != [table] {
        return Err("give the workspace table its own scroll");
    }
    let &[head, body] = children(table) else {
        return Err("supply one thead and one tbody");
    };
    let (&[header], &[row]) = (children(head), children(body)) else {
        return Err("supply one header row and one keyed body row template");
    };
    if tag(head) != Some("thead")
        || tag(body) != Some("tbody")
        || tag(header) != Some("tr")
        || tag(row) != Some("tr")
        || [table, head, body, header, row]
            .iter()
            .any(|&id| crate::has_press_action(p, &p.node(id)))
        || [head, body, header]
            .iter()
            .any(|&id| p.node(id).arm != root.arm)
        || !p.node(row).arm.is_some_and(|a| {
            let region = p.region(p.arm(a).region);
            region.kind == exact_plan::RegionKind::Each
                && region.parent == Some(body)
                && region.key.len != 0
        })
    {
        return Err("use a fixed thead and a keyed for directly inside tbody");
    }
    let headers = children(header);
    let cells = children(row);
    if headers.is_empty() || cells.len() != headers.len() {
        return Err("give each header one matching body cell");
    }
    let buttons = |cell| {
        let mut count = 0;
        let mut pending = children(cell).to_vec();
        while let Some(child) = pending.pop() {
            let node = p.node(child);
            if crate::has_press_action(p, &node) {
                if node.parent != Some(cell) || !crate::sites::press_handler(p, &node) {
                    return Err("put each button directly inside its cell");
                }
                count += 1;
            }
            pending.extend_from_slice(children(child));
        }
        Ok(count)
    };
    let mut ids = Vec::new();
    let mut actions = 0;
    for (&th, &td) in headers.iter().zip(cells) {
        for (id, parent, kind) in [(th, header, "th"), (td, row, "td")] {
            let cell = p.node(id);
            if cell.parent != Some(parent)
                || tag(id) != Some(kind)
                || crate::has_press_action(p, &cell)
                || node_bindings(p, &cell)
                    .any(|b| b.is_prop(PropId::ColSpan) || b.is_prop(PropId::RowSpan))
            {
                return Err("use fixed th and td cells without spans");
            }
        }
        let name = literal_text(p, &p.node(th), PropId::Id)
            .filter(|s| !s.trim().is_empty() && !s.contains(char::is_control) && !ids.contains(s))
            .ok_or("give each th a distinct, nonempty literal id")?;
        ids.push(name);
        if buttons(th)? > 1 {
            return Err("give a sortable th a single button");
        }
        actions += buttons(td)?;
    }
    if actions != 1 {
        return Err("put one selection button in a body cell");
    }
    Ok(ids.into_iter().map(alloc::string::String::from).collect())
}
