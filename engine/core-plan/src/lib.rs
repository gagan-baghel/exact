//! Static admission and hostless boot of a validated format-7 plan.
//! A use is one row, one instruction per referring row, or one active feature.
//! Pools count strings or bytes. A positive mapping can have a separate value
//! or ownership restriction, so a partially supported binding is never lost.
#![cfg_attr(exact_core_no_std, no_std)]
extern crate alloc;
// The tests compile the shared style parser with its usual crate path.
#[cfg(test)]
extern crate self as exact_core_plan;
#[doc(hidden)]
pub mod vocab;
use alloc::{format, string::String, vec, vec::Vec};
mod catalog;
/// Identifiers belong to the package. The plan reader must also build without std.
#[path = "../../../modules/packages/clipboard/src/identity.rs"]
pub mod clipboard_identity;
pub mod native_tables;
#[cfg(not(exact_core_no_std))]
pub mod presentation;
pub mod remote;
#[cfg(not(exact_core_no_std))]
pub mod stream;
pub use catalog::AdmissionHost;
/// Whether the selected scene catalogue publishes image nodes.
pub use catalog::IMAGE_NODES;
pub mod baked;
pub use code::{
    admit_clipboard, clipboard_command, clipboard_module, clipboard_writer_required,
    deferred_evaluation_order, derive_evaluation_order, native_action_entries,
    resource_evaluation_order, wheel_consumption, ClipboardSite,
};
mod code;
#[cfg(any(exact_host_appkit, exact_key_routes))]
pub use code::bubbling_keys;
pub use code::{
    active_press_cue, binding_closed_values, binding_closed_values_with, binding_literal_value,
    closed_string_words, closed_values, closed_words, display_toggles, fixed_template,
    has_press_action, literal_numbers, optional_displays,
};
mod computed;
pub mod paint;
mod paint_field;
pub use computed::{
    bind_border, bind_guarded_border, bind_guarded_style, bind_painted_style, bind_scalar_style,
    bind_selected_style, bind_style, display_forms, flex_columns, forms, guard_calls,
    guarded_forms, literal_value, math_px, may_return_unit, needs_guard_calls, open_line_height,
    open_style_supported, parse_scalar_open, parse_scalar_open_with, solvers, themed_line_height,
    BoundStyle, Declaration, GridLink, LineHeights, StyleLink, StyleUnit, SCALAR_STYLES,
};
pub use exact_core::style_ir::{Direction, StyleValue};
pub use exact_core_data::{
    Capability as WorkCapability, Due, Events as WorkEvents, Failure as WorkFailure,
    Issued as IssuedCall, IssuedHttp, Target as WorkTarget, TicketState,
};
pub use exact_core_eval::{untyped, ReadSite, Trap};
mod field;
pub mod icons;
pub use field::style_refusal;
pub mod live_time;
mod panels;
pub use panels::{native_bar, tabs};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextMethod {
    Select,
    SelectionRange,
    RangeText,
}

pub fn text_method(name: &str) -> Option<TextMethod> {
    match name {
        "selectText" => Some(TextMethod::Select),
        "setSelectionRange" => Some(TextMethod::SelectionRange),
        "setRangeText" => Some(TextMethod::RangeText),
        _ => None,
    }
}

/// Commands whose host is an AppKit window. Bare focus is shared with other hosts.
pub fn appkit_command(name: &str) -> bool {
    matches!(
        name,
        "hideWindow" | "setWindowOpacity" | "exitFullscreen" | PAGE_ZOOM_COMMAND
    )
}

#[cfg(not(exact_core_no_std))]
mod queries;

/// The hybrid builder selects the same bridge for the emitter and the Android library.
pub const ANDROID_URL_BRIDGE: bool = cfg!(exact_android_open_url);
#[cfg(not(exact_core_no_std))]
pub use queries::{
    any_command, app_source_names, app_sources, back_guards_required, delivery_check_key,
    dialog_commands_required, haptic_commands_required, has_app_sources, list_seek_required,
    needs_dialogs, never_wakes, open_url_required, root_font_command_required,
    surface_resource_reads, uses_range_frame,
};
mod mounts;
mod regions;
mod sites;
mod state;
pub use exact_core::layout_seam::read_border;
pub use exact_core::style_ir::named::NAMED_STYLES;
pub use mounts::{ancestor_nodes, ComponentCache, Mounts};
pub use sites::{
    bound_overflow, bound_overflows, button_box, clock_minutes, enclosing_row, file_inputs,
    mount_parents, needs_clips, needs_date_picker, needs_switch, node_bindings, range_input,
    range_inputs, BindingKey, Site,
};
pub use sites::{
    button, button_metrics_eligible_nodes, button_size, button_size_binding, button_sizes,
    button_symbol, implicit_control_size, measured_button_style, needs_button_face,
    needs_button_metrics,
};
pub mod visibility;
pub use exact_scroll_placement::{
    Ack as PlacementAck, Payload as PlacementPayload, Request as PlacementRequest,
};
#[cfg(not(exact_core_no_std))]
pub use state::hooks::{geometry_record, ActionHook, CanonicalPlanOptions, RootSettings};
#[cfg(exact_host_appkit)]
pub use state::HistoryStep;
pub use state::{
    boot_linked, boot_product, boot_selected, direct, geometry_bar, geometry_chrome,
    geometry_hierarchy, geometry_keyboard, geometry_keyboard_guide, geometry_keyboard_tracking,
    geometry_view, is_carryable_root_slot, mouse_record, needs_session, plain_text_root,
    types_compatible, ActionError, Admitted, CarryReport, NativeBand, OwnerBlock, Session,
    TabGuardVerdict, TerminalCarry, WindowFeedback, MAX_CLOCK,
};
pub use state::{PLACEMENT_PIXEL, PLACES};
pub use vocab::Column as StyleColumn;

/// The iOS column needs literal colours even when the build host can carry roles.
pub const fn supports_colour_roles(column: Option<StyleColumn>) -> bool {
    cfg!(not(any(target_os = "ios", exact_no_scene_colours)))
        && !matches!(column, Some(StyleColumn::Ios))
}

/// Contract `InputEvent` in field order with UTF-16 offsets.
pub fn input_record(
    value: &Value,
    checked: bool,
    [start, end]: [usize; 2],
    direction: &str,
    kind: &str,
    data: Option<&str>,
) -> Value {
    Value::record(vec![
        value.clone(),
        Value::Bool(checked),
        Value::Number(start as f64),
        Value::Number(end as f64),
        Value::str(direction),
        Value::str(kind),
        data.map_or(Value::NONE, |s| Value::some(Value::str(s))),
        Value::Bool(false),
        Value::Bool(false),
    ])
}

/// Validate a geometry declaration and project it before a native view is mounted.
pub fn unmounted_geometry(
    plan: &exact_plan::Plan,
    row: &exact_plan::ResourcesRow,
) -> Option<exact_plan::Value> {
    use state::geometry;
    if !matches!(plan.str(row.source), "exactGeometry" | "exactNativeChain") {
        return None;
    }
    geometry::checked(plan, row, Some(geometry::project))
}

/// Maximum number of due items a single clock advance may fire.
pub const TIMER_FIRE_LIMIT: usize = 4096;

/// A mounted list's logical row count and end tolerance, shared by direct and worker
/// presentation. Its placement reaches a host as scene requests (LLP 1172.002.001).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListRows {
    pub count: usize,
    /// Exclusive distance from the native end within which a reader follows it. Zero for
    /// a list that does not follow its end.
    pub end_slack: f64,
}

mod columns;
mod links;
pub use columns::{carried_kind, needs_columns, ColumnLink, COLUMNS};
pub use exact_core_data::host_facts;
pub use exact_core_data::kept;
pub use exact_core_data::terminal_surface;
pub use exact_core_data::viewport as viewport_data;
pub use links::{
    bound_clips, keyed_regions_with, needs_layout, regions_with, BodyLink, ClipUnit, IntoPlan,
    KeptLinks, LaunchRoute, PlanInput, PlanRef, Product, RegionOccurrence, RegionOccurrences,
    RegionRender, RegionShape, Repeated, RouteLinks, RouterCheck, RunLink, SourceLinks, ThemeLink,
    BORDERS, BOUND_STYLE, CALL_SENDS, CARRIED, CENTERED_CAPTION, CLIPBOARD_WRITER, CLIPS,
    COMPONENTS, CONTROLS, DECODE_COMPONENTS, DISPLAY_TOGGLE, DYNAMIC_SOURCES, GUARD_CALLS,
    HIDDEN_TEXT, HOST_COMMANDS, HTTP_SENDS, IMAGES, IMAGE_ERRORS, KEYED_REGIONS, LAUNCH_ROOTED,
    LISTS, LITERAL_COLOURS, MOUNTED_STYLE, NATIVE_BAR, OPTIONAL_DISPLAY, ORIENTATIONLOCK,
    PAGINATED, PAINT_ORDER, POSITION_CHOICES, PROPERTY_WORDS, READS, REGIONS, ROOT_FONT, ROUTES,
    SCHEDULED, SCHEDULED_HTTP_SENDS, SCROLL_ACTIONS, SOURCES, STATEFUL, STYLED, STYLE_MASK, TABS,
    TEXT_ROOT, THEME, TIMERS, UNREAD_ROWS, VIEWPORT_MINIMA, WAKELOCK, WINDOWS,
};
pub(crate) use links::{forest, held};
pub use regions::{DescriptionMargins, RegionLinks, RegionTree};
pub use theme::{
    family as theme_family, fixed_literal as theme_fixed_literal,
    fixed_scalar as theme_fixed_scalar, FULL_THEME,
};
mod theme;
use columns::rule_of;

/// Keep admission and execution together when a host replaces an evaluator.
/// Dynamic readers admit by opcode and call in the census instead.
#[derive(Clone, Copy)]
pub struct Bodies {
    pub admits: Option<fn(&[u8]) -> bool>,
    pub lower: BodyLink,
}

/// The immutable plan's decoder and its matching admission check. Keep the
/// validation entry private so only a PlanView can supply a validated plan.
#[derive(Clone, Copy)]
pub struct Decoder {
    validate: exact_plan::input::Validator,
    tables: exact_plan::input::Tables,
    paged: bool,
}

impl Decoder {
    pub const fn new(properties: u32, paged: bool) -> Self {
        Self::select(properties, paged, false, false)
    }

    pub const fn with_failures(properties: u32, paged: bool) -> Self {
        Self::select(properties, paged, true, false)
    }

    pub const fn with_timer_delays(properties: u32, paged: bool, failures: bool) -> Self {
        Self::select(properties, paged, failures, true)
    }

    const fn select(properties: u32, paged: bool, failures: bool, timer_delays: bool) -> Self {
        let tables = exact_plan::input::Tables {
            components: properties & DECODE_COMPONENTS != 0,
            paginated: properties & PAGINATED != 0,
            failures,
            timer_delays: timer_delays && !cfg!(exact_literal_timers),
            refusals: false,
        };
        Self {
            validate: tables.validator(),
            tables,
            paged,
        }
    }

    pub const fn with_refusals(mut self) -> Self {
        self.tables.refusals = true;
        self.validate = self.tables.validator();
        self
    }
}

#[derive(Clone, Copy)]
pub struct Links {
    pub decoder: Decoder,
    pub product: Option<&'static Product>,
    /// Present when the plan declares a native clipboard operation, including an unused action.
    pub clipboard: Option<fn(&Plan, ClipboardSite<'_>, bool, &mut Option<bool>) -> bool>,
    /// The host may name a metric column distinct from its typography column.
    pub style_column: Option<StyleColumn>,
    /// The UIKit grouped cell’s text inset in layout units, sampled at session creation.
    pub uikit_row_inset: Option<i32>,
    /// The plan sets a property whose words select layout, publication or secure input, has a
    /// list, a region at a delivered list's places ([`delivers`]) or a row of the admission
    /// table with no unit, makes a call in a guard, toggles display, matches an option, computes position, sets a
    /// native bar, or declares a tab. The bits are [`PROPERTY_WORDS`], [`LISTS`], [`WINDOWS`],
    /// [`DELIVERED`], [`UNREAD_ROWS`], [`GUARD_CALLS`], [`DISPLAY_TOGGLE`], [`OPTIONAL_DISPLAY`],
    /// [`POSITION_CHOICES`], [`NATIVE_BAR`], [`TABS`] and [`HIDDEN_TEXT`].
    pub property_mask: u32,
    pub body: Bodies,
    /// The opcode names admission accepts: the evaluator's own table where admission is
    /// dynamic. A product passes every name and links no table: its bodies are selected
    /// from its own plan's instructions, and an instruction of another plan is in a body
    /// its links do not hold, which is refused whole.
    pub opcodes: fn(&str) -> bool,
    /// The session's layout driver over the solvers of LLP 1186: present exactly when the
    /// plan has a node or a region, and built from the solvers the plan's boxes use.
    pub layout: Option<exact_core::layout_seam::LayoutDriverFactory>,
    /// Present exactly when the plan needs a session.
    pub run: Option<RunLink>,
    pub styles: Option<&'static StyleUnit>,
    /// Present exactly when the plan has a router.
    pub routes: Option<RouteLinks>,
    /// Present exactly when the plan has a keyed region.
    pub regions: Option<RegionLinks>,
    /// Present exactly when the plan has a scroll view or an overflow declaration.
    pub clips: Option<&'static ClipUnit>,
    /// Present for a resource, declared fetch, or action that sends.
    pub data: Option<&'static SourceLinks>,
    pub fetches: Option<exact_core_data::FetchLink>,
    /// Present exactly when the plan has a theme.
    pub theme: Option<ThemeLink>,
    /// Present exactly when a node carries a property as a column.
    pub columns: Option<&'static ColumnLink>,
    pub native: Option<&'static native_tables::NativeTables>,
}

fn word_binding(b: &exact_plan::BindingsRow, native: bool) -> bool {
    use crate::{sites::BindingKey, vocab::PropId::*};
    button_size_binding(b)
        || b.is_style(vocab::StyleId::PressHaptic)
        || b.is_prop(Type)
        || b.is_prop(SemanticTag)
        || b.is_prop(AccessibilityRole)
        || (native && b.is_prop(NavigationBar))
        || (!native && (b.is_prop(NavigationDetent) || b.is_prop(NavigationGrabber)))
}

pub fn needs_property_words(p: &Plan) -> bool {
    needs_property_words_for(p, cfg!(exact_native))
}

/// Native archives validate sheet words through their dialog table.
pub fn needs_property_words_for(p: &Plan, native: bool) -> bool {
    p.bindings.iter().any(|b| word_binding(&b, native))
}

fn binds_property(plan: &Plan, prop: crate::vocab::PropId) -> bool {
    plan.bindings
        .iter()
        .any(|b| b.kind == BindingKind::Prop && b.id == prop as u16)
}

/// Screen requests select independent reducers and host readers (LLP 1172.008.001).
pub fn wakelock_required(plan: &Plan) -> bool {
    binds_property(plan, crate::vocab::PropId::Wakelock)
}

pub fn orientationlock_required(plan: &Plan) -> bool {
    binds_property(plan, crate::vocab::PropId::Orientationlock)
}

pub fn sets_root_font(used: &Counts) -> bool {
    used.contains_key(support::ROOT_FONT_KEY)
}

#[inline]
fn url_opener(host: AdmissionHost, apple: bool, preview: bool) -> bool {
    preview || apple || (support::URL_ROWS && host == AdmissionHost::AndroidCanvas)
}

impl Links {
    /// Dynamic hosts and products accepting replacement plans can receive larger pools.
    pub const fn paged_code(&self) -> bool {
        assert!(
            !self.decoder.paged || exact_plan::code_pool::PAGING_AVAILABLE,
            "regenerate the product archive with its current links"
        );
        self.decoder.paged
    }

    const fn with_provider(mut self, bit: u32, linked: bool) -> Self {
        if linked {
            self.property_mask |= bit;
        } else {
            self.property_mask &= !bit;
        }
        self
    }

    pub const fn with_clipboard_writer(self, linked: bool) -> Self {
        self.with_provider(CLIPBOARD_WRITER, linked)
    }

    pub const fn with_orientationlock(self, linked: bool) -> Self {
        self.with_provider(ORIENTATIONLOCK, linked)
    }

    pub const fn with_wakelock(self, linked: bool) -> Self {
        self.with_provider(WAKELOCK, linked)
    }

    /// The Format-7 admitted-table mask for this product (`LLP 1248` D4).
    /// Admits `BASE_MASK` on plain products and adds `COMPONENT_MASK | FRAMES_MASK`
    /// whenever `DECODE_COMPONENTS` is set on `property_mask` (typed routes OR
    /// compiled components), independently of `COMPONENTS` execution linking.
    pub const fn admitted_tables_mask(&self) -> u128 {
        exact_plan::input::Tables {
            components: self.property_mask & DECODE_COMPONENTS != 0,
            paginated: self.property_mask & PAGINATED != 0,
            failures: matches!(self.data, Some(d) if d.failures),
            timer_delays: self.property_mask & TIMERS != 0 && self.decoder.tables.timer_delays,
            ..self.decoder.tables
        }
        .mask()
    }

    pub const fn selection(&self) -> u32 {
        (match self.styles {
            None => 0,
            Some(s) => {
                (if s.bind.is_some()
                    && (self.product.is_none() || self.property_mask & POSITION_CHOICES != 0)
                {
                    BOUND_STYLE
                } else if s.bind.is_some() || matches!(s.paint, Some(p) if p.bind.is_some()) {
                    STYLE_MASK
                } else {
                    STYLED
                }) | (if s.baked.is_some()
                    || s.paint.is_some()
                    || matches!(self.native, Some(n) if n.sheet_headers.is_some())
                {
                    MOUNTED_STYLE
                } else {
                    0
                }) | (if s.borders.is_some() { BORDERS } else { 0 })
            }
        }) | (if self.run.is_some() { STATEFUL } else { 0 })
            | (if self.columns.is_some() { CARRIED } else { 0 })
            | (self.property_mask & links::PROPERTY_SELECTION)
            | (if matches!(self.data, Some(d) if d.schedule) {
                SCHEDULED
            } else {
                0
            })
    }

    #[inline]
    fn selected_columns<const SELECT: u32>(&self) -> Option<&'static ColumnLink> {
        if SELECT & CARRIED != 0 {
            self.columns
        } else {
            None
        }
    }
    pub const fn in_column(self, column: StyleColumn) -> Self {
        Self {
            style_column: Some(column),
            ..self
        }
    }

    pub const fn inspection_tables<const SELECT: u32>(&self) -> u128 {
        let tables = if self.product.is_some() {
            self.admitted_tables_mask()
        } else {
            exact_plan::table_id::ALL_MASK
        };
        let tables = if matches!(self.data, Some(d) if d.failures) {
            tables
        } else {
            tables & !exact_plan::table_id::FAILURE_MASK
        };
        if self.admits_pages::<SELECT>() {
            tables
        } else {
            tables & !exact_plan::table_id::PAGINATED_MASK
        }
    }

    const fn admits_pages<const SELECT: u32>(&self) -> bool {
        SELECT & self.property_mask & PAGINATED != 0
            && matches!(self.data, Some(link) if link.paginated)
    }

    /// Use the same presenter for scene publication and admission.
    pub fn uikit_scene(self) -> bool {
        native_tables::uikit_scene(self.admission_host(), self.style_column)
    }

    fn admission_host(self) -> AdmissionHost {
        // The test runner can select UIKit without a presenter. Linux can select GTK.
        #[cfg(any(not(exact_core_product), not(exact_native), target_os = "linux"))]
        if let Some(host) = self.native.and_then(|t| t.host) {
            return host;
        }
        AdmissionHost::CURRENT
    }

    fn lookup<const SELECT: u32>(self) -> impl Fn(&str) -> Option<Lower> {
        self.target_lookup::<SELECT>(self.admission_host())
    }

    fn preview(&self, host: AdmissionHost) -> bool {
        cfg!(not(exact_core_product))
            && host == AdmissionHost::Portable
            && self.native.is_some_and(|tables| tables.preview)
    }

    fn target_lookup<const SELECT: u32>(
        self,
        host: AdmissionHost,
    ) -> impl Fn(&str) -> Option<Lower> {
        let host = host.presenter();
        let preview = self.preview(host);
        let appkit = host == AdmissionHost::AppKit;
        let uikit = native_tables::uikit_scene(host, self.style_column);
        let apple = appkit || uikit;
        let canvas_styles = apple || preview || host == AdmissionHost::AndroidCanvas;
        let clipboard_writer = self.property_mask & CLIPBOARD_WRITER != 0
            && (host.supports_clipboard()
                || host == AdmissionHost::Portable && self.clipboard.is_some());
        let routes = appkit || (uikit && cfg!(any(not(exact_native), exact_key_routes)));
        let image_errors = apple
            || host == AdmissionHost::Gtk
            || (host == AdmissionHost::AndroidCanvas
                && (IMAGE_NODES || SELECT & self.property_mask & IMAGES != 0))
            || (host == AdmissionHost::Portable && self.property_mask & IMAGE_ERRORS != 0);
        move |key| {
            // UIKIT_TEST drives resize events and walks controls without a text selection
            // interaction. A native presenter still has to implement each capability.
            #[cfg(any(not(exact_native), not(exact_core_product)))]
            if host == AdmissionHost::UIKit
                && matches!(key, "handlers.event.resize" | "value.style.user_select")
                && self.native.and_then(|t| t.host) == Some(AdmissionHost::UIKit)
            {
                return Some(Lower::Metadata);
            }
            #[cfg(any(not(exact_core_product), exact_delivery_check))]
            if host == AdmissionHost::UIKit && key == DELIVERY_CHECK_KEY {
                return Some(Lower::Metadata);
            }
            #[cfg(feature = "gtk-live")]
            if host == AdmissionHost::Gtk
                && self.native.is_some_and(|tables| tables.live_delivery)
                && key == DELIVERY_CHECK_KEY
            {
                return Some(Lower::Metadata);
            }
            let selected = SELECT & self.property_mask;
            let metadata = |enabled: bool| enabled.then_some(Lower::Metadata);
            #[cfg(feature = "desktop-audio")]
            if host == AdmissionHost::Portable
                && self.native.is_some_and(|tables| match key {
                    "handlers.event.ended" | "handlers.event.error" => tables.desktop_audio,
                    "command.fastSeek" => tables.media_seek,
                    "handlers.event.timeupdate" | "handlers.event.durationchange" => {
                        tables.media_time
                    }
                    _ => false,
                })
            {
                return Some(Lower::Metadata);
            }
            #[cfg(feature = "before-unload")]
            if host == AdmissionHost::Portable
                && key == "handlers.event.beforeunload"
                && self.native.is_some_and(|tables| tables.before_unload)
            {
                return Some(Lower::Metadata);
            }
            #[cfg(feature = "range-text")]
            if host == AdmissionHost::Portable
                && key == "command.setRangeText"
                && self.native.is_some_and(|tables| tables.range_text)
            {
                return Some(Lower::Metadata);
            }
            #[cfg(feature = "text-export")]
            if host == AdmissionHost::Portable
                && self.native.is_some_and(|tables| tables.text_export)
                && key == "command.saveFile.text"
            {
                return Some(Lower::Metadata);
            }
            let terminal = self.style_column == Some(StyleColumn::Terminal);
            if appkit && !cfg!(exact_core_no_std) && support::APPKIT_SELECTION.contains(&key) {
                return metadata(!key.starts_with("command.") || selected & HOST_COMMANDS != 0);
            }
            support::lookup_for(key, uikit, host)
                .filter(|rule| {
                    (canvas_styles || !matches!(key, "style.rotate" | "style.rotate_axis" | "style.background_image" | "style.layout_transition"))
                        && (host == AdmissionHost::UIKit || !matches!(rule, Lower::Paint(id) if *id == crate::vocab::StyleId::Filter as u16))
                        && (host != AdmissionHost::Portable || uikit || !matches!(rule, Lower::Style(p) if p.scroll_spacing()))
                        && (appkit || host == AdmissionHost::Gtk || !matches!(rule, Lower::Paint(id) if *id == crate::vocab::StyleId::CaretColor as u16))
                })
                .or_else(|| metadata(clipboard_writer && key == "command.copyText"))
                .or_else(|| metadata(apple && matches!(key, "handlers.event.pan" | "handlers.event.pancancel")))
                .or_else(|| metadata(host == AdmissionHost::Gtk && key.strip_prefix("command.").and_then(text_method).is_some()))
                .or_else(|| (SELECT & CARRIED != 0).then(|| support::screen(host, key, self.property_mask)).flatten())
                .or_else(|| metadata(uikit && matches!(key, "handlers.event.scrolldragstart" | "handlers.event.selectionchange")))
                .or_else(|| metadata(image_errors && key == "handlers.event.error"))
                .or_else(|| (routes && key == "command.stopPropagation").then_some(Lower::Metadata))
                .or_else(|| {
                    (appkit && (matches!(key,
                        "handlers.event.pointerdown" | "handlers.event.pointermove" | "handlers.event.pointerup"
                        | "timers.wait.2")
                        || (support::WHEEL_ROWS && support::APPKIT_WHEEL_EVENTS.contains(&key))))
                        .then_some(Lower::Metadata)
                })
                .or_else(|| metadata(selected & HOST_COMMANDS != 0 && match key {
                    "command.share" => matches!(host, AdmissionHost::UIKit | AdmissionHost::AppKit),
                    "command.scrollIntoView" => apple || host == AdmissionHost::AndroidCanvas,
                    "command.scrollBy" | "command.selectText" | "command.setRangeText" | "command.setSelectionRange" => apple,
                    "command.openURL" => url_opener(host, apple, preview),
                    _ => appkit && key.strip_prefix("command.").is_some_and(appkit_command),
                }))
                .or_else(|| metadata(selected & ROOT_FONT != 0 && key == support::ROOT_FONT_KEY))
                .or_else(|| metadata(self.decoder.tables.timer_delays && selected & TIMERS != 0 && key == "table.timer_delays"))
                .or_else(|| metadata(key == "table.refusals" && self.decoder.tables.refusals))
                .or_else(|| metadata(key == "table.mutation_failures" && self.data.is_some_and(|d| d.failures)))
                .or_else(|| metadata(self.admits_pages::<SELECT>() && catalog::PAGE_TABLES.contains(&key)))
                .or_else(|| terminal.then(|| terminal::lookup(key)).flatten())
                .or_else(|| (selected & LISTS != 0).then(|| lists::lookup(key)).flatten())
                .or_else(|| theme::lookup_extra::<SELECT>(self, key))
                .or_else(|| metadata(selected & HIDDEN_TEXT != 0 && key == support::VISIBILITY_KEY))
                // A row with no unit is in the table of the links that select it.
                .or_else(|| metadata(support::unread_key::<SELECT>(self.property_mask, key)))
        }
    }

    pub fn admit(self, p: &Plan) -> Result<Admission, String> {
        self.admit_with_sites(p, |_, _| {})
    }

    /// The build tool runs outside the target archive. Use the same host
    /// admission as the AppKit session compiled with exact_host_appkit.
    pub fn admit_appkit(self, p: &Plan) -> Result<Admission, String> {
        self.admit_on(AdmissionHost::AppKit, p, |_, _| {})
    }

    /// Inspect a plan using the target presenter's rules, including when cross-compiling.
    pub fn admit_on(
        self,
        host: AdmissionHost,
        p: &Plan,
        site: impl FnMut(AdmissionSite, &str),
    ) -> Result<Admission, String> {
        inspect_selected::<true, { u32::MAX }>(
            p.into(),
            self.target_lookup::<{ u32::MAX }>(host),
            host,
            &mut code::Scan::default(),
            self,
            site,
        )
    }

    /// Inspect the dynamic product and identify bindings behind value and scope refusals.
    pub fn admit_with_binding_sites(
        self,
        p: &Plan,
        mut site: impl FnMut(exact_plan::BindingsId, &str),
    ) -> Result<Admission, String> {
        self.admit_with_sites(p, |row, key| {
            if let AdmissionSite::Binding(id) | AdmissionSite::NodeBinding(_, id) = row {
                site(id, key);
            }
        })
    }

    /// Report individual plan rows while checking the session's selected links.
    pub fn admit_with_sites(
        self,
        p: &Plan,
        site: impl FnMut(AdmissionSite, &str),
    ) -> Result<Admission, String> {
        self.admit_on(self.admission_host(), p, site)
    }

    /// Admission as a product with this source selection inspects it.
    pub fn admit_selected<const DATA: bool>(self, p: &Plan) -> Result<Admission, String> {
        self.admit_linked::<DATA, { u32::MAX }>(p)
    }

    pub fn admit_linked<const DATA: bool, const SELECT: u32>(
        self,
        p: &Plan,
    ) -> Result<Admission, String> {
        self.inspect_input::<DATA, SELECT>(p.into())
    }

    fn inspect_input<const DATA: bool, const SELECT: u32>(
        self,
        input: exact_plan::input::PlanView<'_>,
    ) -> Result<Admission, String> {
        inspect_selected::<DATA, SELECT>(
            input,
            self.lookup::<SELECT>(),
            self.admission_host(),
            &mut code::Scan::default(),
            self,
            |_, _| {},
        )
    }

    /// Check that a standalone bytecode unit (such as a collection write-site argument)
    /// uses only opcodes and stdlib entries admitted by these links.
    pub fn check_code(self, p: &Plan, code: exact_plan::Code) -> Result<(), String> {
        let mut admission = Admission::default();
        let lookup = self.lookup::<{ u32::MAX }>();
        code::Scan::default().walk(&p.code_at(code), |i| {
            let name = alloc::format!("{:?}", i.op);
            if !(self.opcodes)(&name) {
                *admission
                    .missing
                    .entry(alloc::format!("opcode.{name}"))
                    .or_default() += 1;
            }
            if i.op == Opcode::Call {
                let f = Stdlib::from_wire(i.args[0] as u8).unwrap();
                let key = alloc::format!("stdlib.{}", f.name());
                if lookup(&key).is_none() {
                    *admission.missing.entry(key).or_default() += 1;
                }
            }
        });
        admission.require_supported()
    }
}
pub mod lists;
mod rows;
mod support;
pub use support::{DELIVERY_CHECK, DELIVERY_CHECK_KEY, PAGE_ZOOM_COMMAND};
mod tags;
mod terminal;
mod translate;
use rows::Sources;
pub use tags::needs_conditional_descriptions;
pub use translate::mount_order;

use exact_core::layout_seam::Constraints;
use exact_plan::{BindingKind, Opcode, Plan, SlotsId, Stdlib, Value};
use support::Lower;

pub use exact_core::vm::{Admission, Counts};

pub use style_selection::{
    binds_focus_or_link, grid_column_count, grid_guard_in_scope, grid_style_links,
    grid_template_id, grid_templates, measures_typography, needs_offset_bases, needs_paint_order,
    position_choices, selectable_group, selectable_text, selection_binding, style_operand,
    suppress_focus_ring, unread_rows, unread_style, unsupported_blocks, uses_focus_ring_override,
    uses_selectable_paragraph, uses_selection_group, uses_text_selection, OffsetLink, StyleOptOuts,
    OFFSET_BASES, POSITIONED_VIEWPORT_GEOMETRY,
};
pub use translate::{linked_declaration, linked_literal, names_text_style};
mod style_selection;
use style_selection::{binding_name, ordinal};
pub(crate) use terminal::style as terminal_style;

mod display_scope;
pub use display_scope::{display_in_scope, inputs_in_scope, style_in_scope, DisplayScope};
mod inspection;
pub use native_tables::{is_refresh_owner, node_binds_refreshing};
mod admission_support;
pub(crate) use admission_support::boot_refused;
pub use admission_support::AdmissionSite;
use admission_support::{inspect, inspect_selected};
pub use admission_support::{
    needs_data, needs_failure_records, require_supported, translate, uses_data,
};

mod tabs;
mod tier2;
pub use tier2::*;
#[cfg(test)]
mod tests;
pub use columns::TAB_COLUMNS;
pub use state::{
    delivered_interval, delivered_regions, delivered_rows, delivered_tabs, delivering, delivers,
    DeliveredRegion, DELIVERED,
};
pub use tabs::{tab_panels, tab_regions_with, tab_regions_without_windows, TAB_REGIONS};
#[cfg(test)]
use tests::{admit, boot, DYNAMIC};
