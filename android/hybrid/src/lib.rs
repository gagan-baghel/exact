//! Android hybrid host session over the shared Exact engine and scene (LLP 1207 D5, Q2).
//!
//! Draws layout boxes, borders, text, images, and lists through HWUI `RenderNode`s while
//! delegating text input, accessibility, scroll physics, and networking to native Android
//! platform primitives. Every mutable state hangs off [`Session`] (P12).

#[cfg(exact_native)]
use exact_engine_api::InsetViewport;
use exact_engine_api::{
    Engine, Event, FailureKind, KeptAnswers, Reply, SafeAreaInsets, ScrollMotion, Verdict, Viewport,
};
use exact_loader::Loader;
#[cfg(exact_native)]
use exact_scene::{FieldHints, Gesture, NativeEvent};
use exact_scene::{Snapshot, Target};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod core_engine;
#[cfg(any(not(exact_core_product), exact_clock))]
pub mod deadlines;
mod delta;
#[cfg(all(exact_native, exact_dialogs))]
pub mod dialogs;
#[cfg(exact_dynamic_colours)]
pub mod dynamic_colours;
pub mod entries_delta;
pub mod fields;
pub mod flight;
pub mod gestures;
#[cfg(all(exact_native, exact_gradients))]
mod gradients;
pub mod http;
#[cfg(any(target_os = "android", exact_android_open_url))]
mod jni;
mod jni_measure;
#[cfg(any(test, exact_layout_motion))]
mod layout_motion;
#[cfg(exact_local_calls)]
mod local_calls;
#[cfg(exact_native)]
mod material;
mod measure;
#[cfg(all(exact_native, exact_native_views))]
pub mod native_views;
#[cfg(all(exact_native, exact_android_placement))]
mod placement;
#[cfg(any(test, all(target_os = "android", feature = "turn-diagnostics")))]
mod refusals;
#[cfg(exact_canvas_images)]
pub mod symbols;
#[cfg(all(feature = "tier2-text", exact_tier2_text))]
pub mod tier2_text;
#[cfg(any(all(exact_native, exact_transforms), all(exact_native, exact_hrefs)))]
pub mod transforms;
#[cfg(exact_vectors)]
pub mod vectors;
#[cfg(all(exact_native, exact_video))]
pub mod video;
#[cfg(any(exact_wall_clock, not(exact_core_product)))]
pub mod wall_clock;
pub mod window;

pub use delta::wire_role;
pub(crate) use measure::CachedMeasure;
pub use measure::{AndroidMeasure, FixedMeasure};

#[cfg(not(exact_core_product))]
pub use core_engine::check_colour_boot_admission;
#[cfg(any(not(exact_core_product), exact_clock))]
pub use deadlines::{ScheduledDeadline, WakeOutcome};
pub use flight::FlightState;
pub(crate) use http::QueueTransport;
pub use http::{
    decode_http_headers, encode_http_headers, encode_http_requests, failure_kind_from_wire,
    launch_requests, launch_urls, preload_stands_in, PendingHttp,
};
#[cfg(any(exact_wall_clock, not(exact_core_product)))]
pub use wall_clock::WallClockSample;

/// Maximum accepted HTTP API response body size (1 MiB, aligned with Apple per `LLP 1172.000` E16 / `LLP 1240.001` D4).
pub const BODY_CEILING: usize = 1_048_576;

/// Maximum scene depth traversed when tracking ancestors on the Android wire encoder,
/// matching the Contract parser's 256-level nesting bound (`contract/syntax/src/parser.rs`).
pub(crate) const MAX_SCENE_DEPTH: usize = 256;

/// Lower 20 bits of `exact_scene::Node::flags` forwarded onto the Android wire (`0..=19`).
/// Higher scene-node flags (`imageLazy`, `autofocus`, future bits) are masked off before ORing
/// Android-synthesized accessibility and overlay bits (`20..=31`) so they cannot collide.
pub const NODE_WIRE_FLAGS_MASK: u32 = (1 << 20) - 1;

const _: () = assert!(
    exact_scene::flag::FIELDMULTILINE == 1 << 19
        && exact_scene::flag::IMAGELAZY == NODE_WIRE_FLAGS_MASK + 1
);

/// Wire flag bit (`1 << 17`, repurposing `AUTHOREDINERT`, which travels in `inert: u8`)
/// forwarding `exact_scene::flag::FIELDBARE` onto Android `SceneNode.flags`.
pub const FLAG_FIELD_BARE: u32 = 1 << 17;

/// Wire flag bits (`20..=24`, `27..=31`) projecting `exact_scene::Authored::state` onto Android
/// `SceneNode.flags` (`LLP 1209.005` D1/D3).
pub const FLAG_AX_SELECTED: u32 = 1 << 20;
/// Checked state (`aria-checked="true"`).
pub const FLAG_AX_CHECKED: u32 = 1 << 21;
/// Pressed state (`aria-pressed="true"`).
pub const FLAG_AX_PRESSED: u32 = 1 << 22;
/// Expanded state (`aria-expanded="true"`).
pub const FLAG_AX_EXPANDED: u32 = 1 << 23;
/// Hidden from assistive technology (`aria-hidden="true"`).
pub const FLAG_AX_HIDDEN: u32 = 1 << 24;

/// The canvas skips this subtree. Descendants can outlive the cover without another
/// geometry update, so only its root carries this flag.
pub const FLAG_COVERED: u32 = 1 << 25;

/// Wire flag bit (`1 << 26`) marking a native `<dialog>` / `role="alertdialog"` root node so the
/// main page canvas skips painting/hitting/exposing it inline at `(0, 0)` while `ExactDialogHost`
/// presents open dialogs modally.
pub const FLAG_DIALOG_ROOT: u32 = 1 << 26;

/// Polite live region (`aria-live="polite"`).
pub const FLAG_AX_LIVE_POLITE: u32 = 1 << 27;
/// Assertive live region (`aria-live="assertive"`).
pub const FLAG_AX_LIVE_ASSERTIVE: u32 = 1 << 28;
/// Both live bits set encodes explicit `aria-live="off"`, overriding implicit role liveness
/// (`role="status"`, `role="alert"`, `role="log"`).
pub const FLAG_AX_LIVE_OFF: u32 = FLAG_AX_LIVE_POLITE | FLAG_AX_LIVE_ASSERTIVE;
/// Invalid form-control state (`aria-invalid="true"`).
pub const FLAG_AX_INVALID: u32 = 1 << 29;
/// Determinate range value present. When set in `MASK_GEOM`, an entry `(node_id, millionths)`
/// where `millionths <= AX_VALUE_MAX` is carried in the optional trailing `AXVL` block.
pub const FLAG_AX_VALUED: u32 = 1 << 30;
/// Explicit `aria-expanded="false"`, distinct from omitted `aria-expanded` (`EXPANDED_STATE_UNDEFINED`).
pub const FLAG_AX_COLLAPSED: u32 = 1 << 31;

/// Little-endian magic tag `"AXVL"` identifying the optional accessibility range-value tail
/// emitted right after `ENTR` whenever one or more delta nodes carry [`FLAG_AX_VALUED`] (`P9`).
pub const AX_VALUE_TAIL_MAGIC: u32 = 0x4C56_5841;
/// Maximum normalized accessibility range value in millionths (`1.0 == 1_000_000`).
pub const AX_VALUE_MAX: u32 = 1_000_000;

#[cfg(any(test, all(target_os = "android", feature = "clipboard-writer")))]
mod clipboard;

type ActiveEngine = core_engine::CoreEngine;

/// One owner-thread Android session holding the engine, loader, and retained scene snapshot.
pub struct Session {
    #[cfg(any(test, all(target_os = "android", feature = "turn-diagnostics")))]
    refusals: refusals::Refusals,
    pub(crate) engine: core_engine::CoreEngine,
    #[cfg(exact_native)]
    shown_identity: exact_engine_api::ShownIdentity,
    loader: Loader<<ActiveEngine as Engine>::Capability>,
    transport: QueueTransport,
    #[cfg(all(target_os = "android", feature = "clipboard-writer"))]
    clipboard: clipboard::Writes,
    #[cfg(exact_android_open_url)]
    open_urls: (u64, Vec<String>),
    pub(crate) snapshot: Snapshot,
    pub(crate) roots: Vec<u32>,
    pub(crate) cover_roots: BTreeSet<u32>,
    pub(crate) prev_quiet: BTreeMap<u32, (f32, f32, bool)>,
    pub(crate) sent_nodes: HashMap<u32, u32>,
    pub(crate) sent_children: HashMap<u32, Vec<u32>>,
    pub(crate) sent_inert: BTreeSet<u32>,
    pub(crate) sent_entry_nodes: BTreeSet<u32>,
    #[cfg(all(exact_native, exact_scene_admission))]
    pub(crate) sent_scopes: HashMap<u32, material::ScopeKey>,
    #[cfg(exact_dynamic_colours)]
    pub(crate) dynamic_colours: dynamic_colours::DynamicColourState,
    pub(crate) gesture_nodes: BTreeSet<u32>,
    pub(crate) prev_gesture_styles: HashMap<u32, (u8, [u32; 6])>,
    dynamic_test_ids: bool,
    pub(crate) test_ids: HashMap<u32, String>,
    pub(crate) delta_buf: Vec<u8>,
    dark: bool,
    pub(crate) pending_theme_refresh: bool,
    pub(crate) flight: FlightState,
    pub(crate) next_flight_seq: u64,
    pub(crate) need_whole_delta: bool,
    take_failed: bool,
    #[cfg(any(exact_back_fence, not(target_os = "android")))]
    pub(crate) snapshot_back_top: Option<u64>,
    #[cfg(any(exact_back_fence, not(target_os = "android")))]
    pub(crate) snapshot_back_popped: Vec<u64>,
    #[cfg(any(exact_back_fence, not(target_os = "android")))]
    pub(crate) snapshot_col_rects: Vec<exact_route::ColumnRect>,
    #[cfg(all(not(exact_native), any(exact_back_fence, not(target_os = "android"))))]
    pub(crate) snapshot_selected_orders: Option<core::ops::Range<u32>>,
    #[cfg(all(exact_native, any(exact_back_fence, not(target_os = "android"))))]
    pub(crate) snapshot_back_guarded: bool,
    #[cfg(any(not(exact_core_product), exact_clock))]
    pub(crate) deadline: deadlines::DeadlineState,
    #[cfg(any(exact_wall_clock, not(exact_core_product)))]
    pub(crate) wall_clock: exact_core_plan::host_facts::HostFacts,
    pub(crate) error: String,
    #[cfg(all(feature = "tier2-text", exact_tier2_text))]
    pub(crate) tier2_delta: tier2_text::Tier2DeltaState,
    #[cfg(all(exact_native, exact_video))]
    pub(crate) live_videos: BTreeSet<u32>,
    #[cfg(exact_vectors)]
    pub(crate) live_vectors: BTreeSet<u32>,
    #[cfg(feature = "ibex-carrier")]
    pub(crate) ibex: Option<exact_core_engine::ibex_carrier::IbexAppCarrier>,
    #[cfg(exact_local_calls)]
    local_calls: local_calls::LocalCalls,
    #[cfg(all(exact_native, exact_transforms))]
    pub(crate) live_transforms: BTreeSet<u32>,
    #[cfg(all(exact_native, exact_gradients))]
    pub(crate) gradient_schemes: BTreeMap<u32, bool>,
    #[cfg(all(exact_native, exact_hrefs))]
    pub(crate) snapshot_auth_epoch: u64,
    #[cfg(all(exact_native, exact_dialogs))]
    pub(crate) dialogs: dialogs::DialogHostState,
    #[cfg(any(exact_list_reveals, exact_field_commands))]
    host_commands: Vec<exact_core_engine::HostCommand>,
    #[cfg(all(exact_native, exact_native_views))]
    pub(crate) live_native_views: BTreeSet<u32>,
    #[cfg(all(exact_native, exact_native_views))]
    pub(crate) live_native_view_flags: BTreeMap<u32, (bool, bool)>,
    #[cfg(test)]
    seed_drop_quiet_interval: bool,
    #[cfg(test)]
    seed_ignore_dark: bool,
    #[cfg(test)]
    seed_ignore_colour_scope: bool,
    #[cfg(test)]
    seed_force_full_delta: bool,
    pub(crate) seed_eager_ack: bool,
    pub(crate) seed_skip_encoder_reset_on_refuse: bool,
}

/// Optional inputs owned or borrowed by one attempt to open a session.
#[derive(Default)]
pub struct BootInputs<'a> {
    #[cfg(exact_material_type)]
    pub material: Option<exact_core::style_ir::BodyFont>,
    pub kept: Option<&'a [u8]>,
    pub ibc: Option<Vec<u8>>,
    #[cfg(any(exact_wall_clock, not(exact_core_product)))]
    pub wall_clock: Option<WallClockSample>,
}

impl Session {
    #[inline]
    fn engine(&self) -> &ActiveEngine {
        &self.engine
    }

    #[inline]
    pub(crate) fn engine_mut(&mut self) -> &mut ActiveEngine {
        &mut self.engine
    }

    fn post_one(&mut self, event: Event, now_ms: u64) -> bool {
        if self.engine.post(event) != Verdict::Queued {
            return false;
        }
        let verdict = self.engine.run();
        self.pump_loader(now_ms);
        matches!(
            verdict,
            Verdict::Accepted | Verdict::Idle | Verdict::Dropped
        )
    }

    /// Run queued engine work until `Idle`, returning the last non-idle verdict (`LLP 1246.000` D3).
    pub(crate) fn drain_engine(&mut self) -> Verdict {
        let mut last = Verdict::Idle;
        loop {
            let v = self.engine.run();
            if v == Verdict::Idle {
                return last;
            }
            last = v;
        }
    }

    /// Boot a compiled plan with the initial viewport, safe-area insets, and text measurer.
    pub fn boot<M: AndroidMeasure>(
        plan: &[u8],
        session_id: u64,
        viewport: Viewport,
        insets: SafeAreaInsets,
        measure: M,
    ) -> Result<Self, String> {
        Self::boot_with_kept(plan, session_id, viewport, insets, measure, None)
    }

    /// Boot a compiled plan with an optional persisted `EXKP` kept-answers image (`LLP 1240.002` D4).
    pub fn boot_with_kept<M: AndroidMeasure>(
        plan: &[u8],
        session_id: u64,
        viewport: Viewport,
        insets: SafeAreaInsets,
        measure: M,
        kept: Option<&[u8]>,
    ) -> Result<Self, String> {
        Self::boot_with_kept_and_ibc(plan, session_id, viewport, insets, measure, kept, None)
    }

    /// Boot a compiled plan with optional persisted `EXKP` kept-answers and optional precompiled
    /// `app.ibc` `ibex3` bytecode (`LLP 1208`).
    pub fn boot_with_kept_and_ibc<M: AndroidMeasure>(
        plan: &[u8],
        session_id: u64,
        viewport: Viewport,
        insets: SafeAreaInsets,
        measure: M,
        kept: Option<&[u8]>,
        ibc: Option<Vec<u8>>,
    ) -> Result<Self, String> {
        Self::boot_with_inputs(
            plan,
            session_id,
            viewport,
            insets,
            measure,
            BootInputs {
                kept,
                ibc,
                ..Default::default()
            },
        )
    }

    /// Consume the launch inputs even if decoding the plan fails.
    pub fn boot_with_inputs<M: AndroidMeasure>(
        plan: &[u8],
        session_id: u64,
        viewport: Viewport,
        insets: SafeAreaInsets,
        measure: M,
        inputs: BootInputs<'_>,
    ) -> Result<Self, String> {
        let (engine, _) = core_engine::boot_with_plan(
            plan,
            session_id,
            Box::new(CachedMeasure::new(measure)),
            viewport,
        )?;
        Self::finish_boot(engine, viewport, insets, inputs)
    }

    pub(crate) fn finish_boot(
        mut engine: core_engine::CoreEngine,
        viewport: Viewport,
        insets: SafeAreaInsets,
        inputs: BootInputs<'_>,
    ) -> Result<Self, String> {
        let BootInputs { kept, ibc, .. } = inputs;
        #[cfg(any(exact_wall_clock, not(exact_core_product)))]
        let wall_clock = wall_clock::launch_facts(&mut engine, inputs.wall_clock);
        #[cfg(exact_material_type)]
        engine.stage_window_font(inputs.material);
        #[cfg(feature = "ibex-carrier")]
        let carrier = core_engine::open_ibc_carrier(&engine, ibc)?;
        #[cfg(not(feature = "ibex-carrier"))]
        core_engine::refuse_unlinked_ibc(&engine, ibc)?;
        #[cfg(exact_native)]
        if insets != SafeAreaInsets::default() {
            let _ = engine.resize_with_insets(viewport, insets);
        }
        #[cfg(not(exact_native))]
        let _ = (viewport, insets);
        match kept.filter(|b| !b.is_empty()) {
            Some(bytes) => engine
                .open_kept("/", bytes)
                .map_err(|error| format!("open_kept /: {error:?}"))?,
            None => engine
                .open("/")
                .map_err(|error| format!("open /: {error:?}"))?,
        };
        let mut out = Self::from_engine(
            engine,
            #[cfg(any(exact_wall_clock, not(exact_core_product)))]
            wall_clock,
        );
        #[cfg(feature = "ibex-carrier")]
        {
            out.ibex = carrier;
        }
        out.pump_loader(0);
        Ok(out)
    }

    pub(crate) fn from_engine(
        #[allow(unused_mut)] mut engine: core_engine::CoreEngine,
        #[cfg(any(exact_wall_clock, not(exact_core_product)))]
        wall_clock: exact_core_plan::host_facts::HostFacts,
    ) -> Self {
        #[cfg(exact_native)]
        let shown_identity = exact_engine_api::ShownInputs::shown_identity(&mut engine);
        #[cfg(all(exact_native, exact_dialogs))]
        let dialog_commands_enabled = engine.select_dialog_commands().unwrap_or(false);
        #[cfg(all(exact_native, exact_hrefs))]
        let snapshot_auth_epoch = engine.seen_auth_epoch();
        #[cfg(any(not(exact_core_product), exact_clock))]
        let deadline = {
            let mut d = deadlines::DeadlineState::default();
            let clock = std::rc::Rc::clone(&d.clock);
            if exact_engine_api::Deadlines::live_clock(
                &mut engine,
                Box::new(move || clock.now_ms()),
            ) == Verdict::Accepted
            {
                d.live_installed = true;
            }
            d
        };
        let plan = engine.plan();
        let dynamic_test_ids = plan.bindings.iter().any(|b| {
            b.kind == exact_plan::BindingKind::Prop
                && b.id == exact_core_plan::vocab::PropId::TestId as u16
                && exact_core_plan::direct(&plan.code_at(b.expr), exact_plan::Opcode::Str).is_none()
        });
        Self {
            #[cfg(any(test, all(target_os = "android", feature = "turn-diagnostics")))]
            refusals: Default::default(),
            engine,
            #[cfg(exact_native)]
            shown_identity,
            loader: Loader::new(BODY_CEILING),
            transport: QueueTransport::new(),
            #[cfg(all(target_os = "android", feature = "clipboard-writer"))]
            clipboard: Default::default(),
            #[cfg(exact_android_open_url)]
            open_urls: Default::default(),
            snapshot: Snapshot::default(),
            roots: Vec::new(),
            cover_roots: BTreeSet::new(),
            prev_quiet: BTreeMap::new(),
            sent_nodes: HashMap::with_capacity(512),
            sent_children: HashMap::with_capacity(256),
            sent_inert: BTreeSet::new(),
            sent_entry_nodes: BTreeSet::new(),
            #[cfg(all(exact_native, exact_scene_admission))]
            sent_scopes: HashMap::new(),
            #[cfg(exact_dynamic_colours)]
            dynamic_colours: dynamic_colours::DynamicColourState::default(),
            gesture_nodes: BTreeSet::new(),
            prev_gesture_styles: HashMap::new(),
            dynamic_test_ids,
            test_ids: HashMap::new(),
            delta_buf: Vec::with_capacity(16 * 1024),
            dark: false,
            pending_theme_refresh: false,
            flight: FlightState::Idle,
            next_flight_seq: 0,
            need_whole_delta: false,
            take_failed: false,
            #[cfg(any(exact_back_fence, not(target_os = "android")))]
            snapshot_back_top: None,
            #[cfg(any(exact_back_fence, not(target_os = "android")))]
            snapshot_back_popped: Vec::new(),
            #[cfg(any(exact_back_fence, not(target_os = "android")))]
            snapshot_col_rects: Vec::new(),
            #[cfg(all(not(exact_native), any(exact_back_fence, not(target_os = "android"))))]
            snapshot_selected_orders: None,
            #[cfg(all(exact_native, any(exact_back_fence, not(target_os = "android"))))]
            snapshot_back_guarded: false,
            #[cfg(any(not(exact_core_product), exact_clock))]
            deadline,
            #[cfg(any(exact_wall_clock, not(exact_core_product)))]
            wall_clock,
            error: String::new(),
            #[cfg(all(feature = "tier2-text", exact_tier2_text))]
            tier2_delta: tier2_text::Tier2DeltaState::default(),
            #[cfg(all(exact_native, exact_video))]
            live_videos: BTreeSet::new(),
            #[cfg(exact_vectors)]
            live_vectors: BTreeSet::new(),
            #[cfg(feature = "ibex-carrier")]
            ibex: None,
            #[cfg(exact_local_calls)]
            local_calls: Default::default(),
            #[cfg(all(exact_native, exact_transforms))]
            live_transforms: BTreeSet::new(),
            #[cfg(all(exact_native, exact_gradients))]
            gradient_schemes: BTreeMap::new(),
            #[cfg(all(exact_native, exact_hrefs))]
            snapshot_auth_epoch,
            #[cfg(any(exact_list_reveals, exact_field_commands))]
            host_commands: Vec::new(),
            #[cfg(all(exact_native, exact_dialogs))]
            dialogs: dialogs::DialogHostState {
                dialog_commands_enabled,
                ..Default::default()
            },
            #[cfg(all(exact_native, exact_native_views))]
            live_native_views: BTreeSet::new(),
            #[cfg(all(exact_native, exact_native_views))]
            live_native_view_flags: BTreeMap::new(),
            #[cfg(test)]
            seed_drop_quiet_interval: false,
            #[cfg(test)]
            seed_ignore_dark: false,
            #[cfg(test)]
            seed_ignore_colour_scope: false,
            #[cfg(test)]
            seed_force_full_delta: false,
            seed_eager_ack: false,
            seed_skip_encoder_reset_on_refuse: false,
        }
    }

    pub fn last_error(&self) -> &str {
        &self.error
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn roots(&self) -> &[u32] {
        &self.roots
    }

    /// Update the active colour scheme (`true` = dark, `false` = light).
    /// Returns `true` when the colour scheme changed.
    pub fn set_dark(&mut self, dark: bool) -> bool {
        #[cfg(test)]
        if self.seed_ignore_dark {
            return false;
        }
        if self.dark == dark {
            return false;
        }
        self.dark = dark;
        if !self.roots.is_empty() {
            self.pending_theme_refresh = true;
        }
        true
    }

    pub(crate) fn pump_loader(&mut self, now_ms: u64) {
        #[cfg(all(exact_native, exact_dialogs))]
        {
            self.dialogs.last_now_ms = self.dialogs.last_now_ms.max(now_ms);
        }
        #[cfg(exact_local_calls)]
        self.pump_with_local_calls(now_ms);
        #[cfg(all(feature = "ibex-carrier", not(exact_local_calls)))]
        core_engine::pump_loader_with_ibex(
            &mut self.engine,
            &mut self.loader,
            &mut self.transport,
            &mut self.ibex,
            now_ms,
        );
        #[cfg(not(any(feature = "ibex-carrier", exact_local_calls)))]
        let _ = self
            .loader
            .pump(&mut self.engine, &mut self.transport, now_ms);
        #[cfg(any(test, all(target_os = "android", feature = "turn-diagnostics")))]
        self.refusals.report(&self.engine);
        self.engine.forget_turns(self.engine.next_turn_index());
    }

    /// Take newly issued HTTP requests queued by the loader since the previous call.
    pub fn take_http_requests(&mut self) -> Vec<PendingHttp> {
        std::mem::take(&mut self.transport.started)
    }

    /// Take IDs of already-dispatched HTTP requests cancelled by the loader (`LLP 1240.001` D4).
    pub fn take_aborted_http(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.transport.aborted)
    }

    /// Take the updated `EXKP` kept-answers image when a committed turn changed a `keep` resource
    /// (`LLP 1240.002` D4); returns `None` on unrelated turns.
    pub fn take_kept(&mut self) -> Option<Vec<u8>> {
        self.engine.take_kept()
    }

    /// Deliver an HTTP response for a previously issued request.
    pub fn complete_http(
        &mut self,
        id: u64,
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        now_ms: u64,
    ) -> bool {
        let Some(exchange) = self.transport.exchanges.remove(&id) else {
            return false;
        };
        let verdict = self.loader.complete(
            &exchange,
            Reply::Response {
                status,
                headers,
                body,
            },
            now_ms,
        );
        self.pump_loader(now_ms);
        matches!(verdict, Verdict::Queued | Verdict::Accepted)
    }

    /// Deliver an HTTP transport failure for a previously issued request.
    pub fn fail_http(&mut self, id: u64, now_ms: u64) -> bool {
        self.fail_http_with(id, FailureKind::Network, "network error".into(), now_ms)
    }

    /// Deliver a typed HTTP transport failure (`Network`, `Refused`, or `Timeout`) with detail
    /// (`LLP 1240.001` D4).
    pub fn fail_http_with(
        &mut self,
        id: u64,
        kind: FailureKind,
        message: String,
        now_ms: u64,
    ) -> bool {
        let Some(exchange) = self.transport.exchanges.remove(&id) else {
            return false;
        };
        let verdict = self
            .loader
            .complete(&exchange, Reply::Failed { kind, message }, now_ms);
        self.pump_loader(now_ms);
        matches!(verdict, Verdict::Queued | Verdict::Accepted)
    }

    /// Post and run a press interaction against a displayed node.
    /// Routes declarative `<dialog>` invokers (`commandfor` / `command`) and dialog action buttons
    /// (`Table::DialogPart` `part == 4`) through native dialog semantics matching `Dialogs.swift`.
    pub fn press(&mut self, revision: u64, node: u32, generation: u32, now_ms: u64) -> bool {
        if !self
            .snapshot
            .accepts_target(&Target::new(revision, node, generation))
        {
            return false;
        }
        #[cfg(all(exact_native, exact_dialogs))]
        if let Some(handled) = self.try_press_dialog(revision, node, generation, now_ms) {
            return handled;
        }
        let event = Event::Press { node };
        #[cfg(exact_native)]
        {
            self.run_displayed(revision, generation, event.into(), now_ms, true)
        }
        #[cfg(not(exact_native))]
        {
            self.post_one(event, now_ms)
        }
    }

    #[cfg(exact_native)]
    fn run_displayed(
        &mut self,
        revision: u64,
        generation: u32,
        input: exact_engine_api::ShownInput,
        now_ms: u64,
        _activates: bool,
    ) -> bool {
        if exact_engine_api::ShownInputs::post_shown(
            &mut self.engine,
            self.shown_identity,
            revision,
            generation,
            input,
        ) != Verdict::Queued
        {
            return false;
        }
        let v = self.drain_engine();
        #[cfg(exact_local_calls)]
        if _activates {
            self.pump_after_activation(v, now_ms);
        } else {
            self.pump_loader(now_ms);
        }
        #[cfg(not(exact_local_calls))]
        self.pump_loader(now_ms);
        matches!(v, Verdict::Accepted | Verdict::Idle)
    }

    /// Post and run a text edit against a displayed input node.
    pub fn text(
        &mut self,
        revision: u64,
        node: u32,
        generation: u32,
        value: String,
        now_ms: u64,
    ) -> bool {
        #[cfg(exact_native)]
        let secure = self
            .snapshot
            .row::<FieldHints>(node)
            .is_some_and(|(h, _)| h.secure != 0);
        #[cfg(not(exact_native))]
        let secure = false;
        self.text_with_capture(revision, node, generation, value, secure, now_ms)
    }

    /// Post and run a text edit with UI-captured password privacy (`LLP 1246.000` D3).
    pub fn text_with_capture(
        &mut self,
        revision: u64,
        node: u32,
        generation: u32,
        value: String,
        secure_at_capture: bool,
        now_ms: u64,
    ) -> bool {
        if !self
            .snapshot
            .accepts_target(&Target::new(revision, node, generation))
        {
            return false;
        }
        #[cfg(exact_native)]
        {
            let input = exact_engine_api::ShownInput::text(node, value, secure_at_capture);
            self.run_displayed(revision, generation, input, now_ms, false)
        }
        #[cfg(not(exact_native))]
        {
            let _ = secure_at_capture;
            if self.engine_mut().post(Event::Text { node, text: value }) != Verdict::Queued {
                return false;
            }
            let v = self.drain_engine();
            self.pump_loader(now_ms);
            matches!(v, Verdict::Accepted | Verdict::Idle | Verdict::Dropped)
        }
    }

    /// Post and run a field submit (`Event::Submit`) against a displayed submittable field
    /// (`LLP 1172.015` E9, `LLP 1246.000` D3).
    pub fn submit(&mut self, revision: u64, node: u32, generation: u32, now_ms: u64) -> bool {
        #[cfg(exact_native)]
        {
            let target = Target::new(revision, node, generation);
            if !self.snapshot.accepts_target(&target) || !self.snapshot.field_accepts_submit(node) {
                return false;
            }
            let identity = self.shown_identity;
            if exact_engine_api::ShownInputs::post_shown(
                &mut self.engine,
                identity,
                revision,
                generation,
                exact_engine_api::ShownInput::from(Event::Submit { target }),
            ) != Verdict::Queued
            {
                return false;
            }
            let v = self.drain_engine();
            #[cfg(exact_local_calls)]
            self.pump_after_activation(v, now_ms);
            #[cfg(not(exact_local_calls))]
            self.pump_loader(now_ms);
            v == Verdict::Accepted
        }
        #[cfg(not(exact_native))]
        {
            let _ = (revision, node, generation, now_ms);
            false
        }
    }

    /// Whether a text edit for `(revision, node, generation)` is still waiting in the engine
    /// queue (`LLP 1172.015` E9, `LLP 1246.000` D3).
    pub fn field_edit_queued(&self, revision: u64, node: u32, generation: u32) -> bool {
        self.engine
            .field_edit_queued(Target::new(revision, node, generation))
    }

    /// Post and run a captured-shown native event (including gesture commits, `LLP 1215.003` D3).
    pub fn native_event(
        &mut self,
        revision: u64,
        node: u32,
        generation: u32,
        wire_kind: u32,
        value: String,
        now_ms: u64,
    ) -> bool {
        #[cfg(exact_native)]
        {
            let target = Target::new(revision, node, generation);
            let Some(kind) = NativeEvent::of(wire_kind) else {
                return false;
            };
            // A source can change in place without renewing the node generation.
            // Other captured inputs may legitimately refer to an older revision.
            #[cfg(exact_canvas_images)]
            if matches!(kind, NativeEvent::ImageError | NativeEvent::Load)
                && (revision != self.snapshot.header.revision || self.has_pending_revision())
                && self
                    .snapshot
                    .item(node)
                    .is_some_and(|item| item.node.kind == exact_scene::Kind::Image as u32)
            {
                return false;
            }
            let ev = Event::Native {
                target,
                kind,
                request: 0,
                value,
            };
            self.run_displayed(revision, generation, ev.into(), now_ms, false)
        }
        #[cfg(not(exact_native))]
        {
            let _ = (revision, node, generation, wire_kind, value, now_ms);
            false
        }
    }

    /// Post and run a scroll offset update for a scroll or list container.
    pub fn scroll(&mut self, node: u32, offset: f64, now_ms: u64) -> bool {
        let event = Event::Scroll {
            node,
            motion: ScrollMotion::Offset(offset),
            position: None,
        };
        self.post_one(event, now_ms)
    }

    /// Post and run a back navigation event, refusing while a native dialog is open or opening.
    /// Returns `true` iff the Back turn itself was accepted (ignoring any unrelated due-timer
    /// refusal in the same turn).
    pub fn back(&mut self, now_ms: u64) -> bool {
        if !self.no_open_dialogs() || self.engine_mut().post_back_fenced(None) != Verdict::Queued {
            return false;
        }
        let v = self.drain_engine();
        #[cfg(any(exact_back_fence, exact_dialogs))]
        let accepted = {
            let _ = v;
            self.engine().last_dispatch_verdict() == Verdict::Accepted
        };
        #[cfg(not(any(exact_back_fence, exact_dialogs)))]
        let accepted = v == Verdict::Accepted;
        self.pump_loader(now_ms);
        accepted
    }

    /// Outgoing visit for the current stack pop or opted-in tab switch.
    pub fn back_top_visit(&self) -> Option<u64> {
        self.engine().back_top_visit()
    }

    /// True when no native dialog is open or pending presentation on this session.
    pub(crate) fn no_open_dialogs(&self) -> bool {
        #[cfg(all(exact_native, exact_dialogs))]
        return self.dialogs.open.is_empty()
            && !self.dialogs.has_pending_open()
            && !self.engine.has_pending_dialog_show();
        #[cfg(not(all(exact_native, exact_dialogs)))]
        true
    }

    /// Post and run a back navigation event fenced at engine dispatch time to `expected_visit`
    /// (after auth-fence sync and due work), refusing when a native dialog is open or opening.
    /// Returns `true` iff the Back turn itself was accepted.
    pub fn back_if_visit(&mut self, expected_visit: u64, now_ms: u64) -> bool {
        if !self.no_open_dialogs()
            || self.engine().back_top_visit() != Some(expected_visit)
            || self.engine_mut().post_back_fenced(Some(expected_visit)) != Verdict::Queued
        {
            return false;
        }
        let v = self.drain_engine();
        #[cfg(any(exact_back_fence, exact_dialogs))]
        let accepted = {
            let _ = v;
            self.engine().last_dispatch_verdict() == Verdict::Accepted
        };
        #[cfg(not(any(exact_back_fence, exact_dialogs)))]
        let accepted = v == Verdict::Accepted;
        self.pump_loader(now_ms);
        accepted
    }

    /// Update viewport dimensions and safe-area insets.
    pub fn resize(&mut self, viewport: Viewport, insets: SafeAreaInsets, now_ms: u64) -> bool {
        #[cfg(exact_native)]
        let v = self.engine_mut().resize_with_insets(viewport, insets);
        #[cfg(not(exact_native))]
        let v = {
            let _ = insets;
            self.engine_mut().resize(viewport)
        };
        self.pump_loader(now_ms);
        v == Verdict::Accepted
    }

    /// Whether the plan declares `viewport-fit="cover"`: its content then spans the whole
    /// window and pads itself with `env(safe-area-inset-*)`; otherwise the host lays it out
    /// inside the safe area, as every host does.
    pub fn viewport_cover(&self) -> bool {
        #[cfg(exact_native)]
        {
            self.engine().viewport_cover()
        }
        #[cfg(not(exact_native))]
        {
            true
        }
    }

    /// Query the quiet scroll interval `[lo, hi]` where scroll reports need not wake the engine.
    pub fn quiet_interval(&self, node: u32) -> Option<(f32, f32)> {
        #[cfg(test)]
        if self.seed_drop_quiet_interval {
            return None;
        }
        self.engine()
            .scroll_quiet_interval(node)
            .map(|(lo, hi)| (lo as f32, hi as f32))
    }

    /// Publish a newer bounded JSON snapshot for a named embedded surface
    /// (e.g. `exactSurface("world")` in `apps/plant-life`, LLP 1221.000 D4.3).
    pub fn set_surface_record(&mut self, name: &str, json: &str) -> bool {
        matches!(
            self.engine.set_surface_record(name, Some(json)),
            Verdict::Accepted
        )
    }

    /// Pop the next queued Contract `postMessage(text, target)` command in FIFO order.
    pub fn take_surface_message(&mut self) -> Option<(String, String)> {
        self.engine
            .pop_surface_message()
            .map(|msg| (msg.target, msg.text))
    }
}

#[cfg(test)]
mod dynamic_colours_tests;
#[cfg(test)]
mod tests;
