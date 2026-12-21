//! Pay-for-use native-module web package bundling and runtime wiring (`LLP 1241` D3, P9, P12).
//! Emits zero bytes and zero files when a plan reaches no native modules, views, or events.
pub(crate) mod local;
use crate::control_emission::{optional, pick};
use crate::diagnostic::input_error;
use crate::{plan::Plan, projection::props, resource::quote, ResolveInput};
use exact_kernel_style::{NodeType, PropId};
use exact_pkg_clipboard::PACKAGE_ID as CLIPBOARD;
use exact_plan::{EventKind, NodesRow, Opcode, ResourcesRow, StrId};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// A publisher can outlive the checkout that built it. Keep each package's
// entry first, followed by the slices it can publish on their own.
type Adapter = (&'static str, &'static [u8]);
macro_rules! package {
    ($name:literal $(, $slice:literal)*) => {
        ($name, &[
            ($name, include_bytes!(concat!("../../modules/packages/", $name, "/web/", $name, ".mjs"))),
            $(($slice, include_bytes!(concat!("../../modules/packages/", $name, "/web/", $slice, ".mjs"))),)*
        ])
    };
}
const BETA: &[(&str, &[Adapter])] = &[
    package!("auth-session"),
    package!("background"),
    package!("clipboard"),
    package!("device"),
    package!("keyboard"),
    package!("local-auth"),
    package!("local-server"),
    package!("media", "audio", "camera"),
    package!("notifications"),
    package!("oauth"),
    package!("photos"),
    package!("sign-in", "apple", "google"),
    package!("webview"),
];

#[derive(Clone, Default)]
pub(crate) struct Modules {
    /// Extension short name -> asset path within the publication.
    pub(crate) loaders: BTreeMap<String, String>,
    /// Extension short name -> admitted settings for the web adapter.
    pub(crate) configs: BTreeMap<String, Value>,
    /// Normalized newline-joined grant lines from `app.json` `"grants"`.
    pub(crate) grants: String,
    /// Plan module row for each imported operation, keyed by its local source name.
    ops: BTreeMap<String, usize>,
    /// The standard clipboard adapter selected by a reachable, granted host command.
    clipboard: Option<String>,
    needs_activation: bool,
    pub(crate) file_picker: bool,
    pub(crate) account_sources: bool,
    file_drop: bool,
    /// Native view tag -> `(extension, view_name)` for both package views and app-owned `modules/web/`.
    pub(crate) views: BTreeMap<String, (String, String)>,
}

impl Modules {
    pub(crate) fn enabled(&self) -> bool {
        !self.loaders.is_empty()
    }

    /// Held clicks in a shared document cannot supply transient activation.
    pub(crate) fn can_share_data(&self) -> bool {
        !self.needs_activation && self.loaders.keys().all(|id| id.starts_with("local/"))
    }

    pub(crate) fn has_views(&self) -> bool {
        !self.views.is_empty()
    }

    pub(crate) fn init(
        manifest: &Value,
        plan: &mut Plan,
        map: &contract::SourceMap,
        app: &Path,
        census: &mut crate::census::Census,
        assets: &mut BTreeMap<String, Vec<u8>>,
        resolve: &mut ResolveInput,
    ) -> Result<(), Box<exact_diag::Diagnostic>> {
        let copy_text = grant_lines(manifest)
            .any(|line| line.split_whitespace().next() == Some("clipboard.write"))
            && crate::commands::reaches_command(plan, "copyText")
            && plan.module_named("copyText").is_none();
        if crate::admission::auth::declared(plan) {
            check_account_providers(plan, map, app, manifest, copy_text)?;
        }
        if plan.modules.is_empty()
            && plan.views.is_empty()
            && plan.module_events.is_empty()
            && !plan
                .nodes
                .iter()
                .any(|n| n.node_type == NodeType::NativeView as u8)
            && !copy_text
            && app_web_entry(app).is_none()
            && !app_sources(manifest)
            && !plan.handlers.iter().any(|h| h.event == EventKind::Drop)
        {
            return Ok(());
        }
        let modules = Self::read(
            manifest,
            plan,
            map,
            app,
            assets,
            copy_text,
            resolve,
            census.app_bundle.as_mut(),
        )
        .map_err(input_error(
            "Check the module declaration in app.json and its implementation in app.ts, modules/web or modules/packages",
        ))?;
        plan.facts.modules = modules.clone();
        census.modules = modules;
        Ok(())
    }

    fn read(
        manifest: &Value,
        plan: &Plan,
        map: &contract::SourceMap,
        app: &Path,
        assets: &mut BTreeMap<String, Vec<u8>>,
        copy_text: bool,
        resolve: &mut ResolveInput,
        app_bundle: Option<&mut exact_js_ts_build::AppBundleCache>,
    ) -> Result<Self, String> {
        let reached = contract::reached_module_slices(plan);
        let mut loaders = BTreeMap::new();
        let mut local_grants = BTreeSet::new();
        let mut configs = BTreeMap::new();
        let mut ops = BTreeMap::new();
        let mut views: BTreeMap<String, (String, String)> = BTreeMap::new();
        let mut needs_auth_callback = false;
        let mut needs_activation = false;

        for (index, row) in plan.modules.iter().enumerate() {
            let source = plan.str(plan.sources[row.source.0 as usize].name);
            ops.insert(source.into(), index);
        }
        for row in &plan.views {
            let tag = plan.str(row.tag);
            let ext = plan.str(row.extension);
            views.insert(tag.into(), (ext.into(), tag.into()));
        }

        let mut packages = plan.package_extensions();
        let clipboard = copy_text.then(|| {
            let ext = packages
                .iter()
                .find_map(|(&ext, &pkg)| (pkg == CLIPBOARD).then_some(ext))
                .unwrap_or(CLIPBOARD);
            packages.insert(ext, CLIPBOARD);
            ext.to_owned()
        });
        for (ext, pkg) in packages {
            let slug = pkg
                .split_once('/')
                .filter(|(scope, _)| *scope == "@exact")
                .map_or(ext, |(_, name)| name);
            if pkg.starts_with("local/") {
                let (path, activation) =
                    local::bundle(app, pkg, &mut views, assets, &mut local_grants)?;
                needs_activation |= activation;
                loaders.insert(ext.to_owned(), path);
            } else if let Some(&(_, files)) = BETA.iter().find(|(name, _)| *name == slug) {
                let mut slices = reached.iter().filter(|(name, _)| name == pkg);
                let single = match (slices.next(), slices.next()) {
                    (Some((_, slice)), None) => files[1..].iter().find(|(name, _)| name == slice),
                    _ => None,
                };
                let files = single.map_or(files, std::slice::from_ref);
                let path = |name: &str| format!("exact-pkg/{slug}/{name}.mjs");
                for &(name, bytes) in files {
                    assets.insert(path(name), bytes.to_vec());
                }
                loaders.insert(ext.to_owned(), path(files[0].0));
                if matches!(slug, "auth-session" | "oauth") {
                    needs_auth_callback = true;
                }
            } else if let Some(entry_path) = resolve_interface_provider(plan, map, app, ext, pkg)? {
                let bytes = std::fs::read(&entry_path).map_err(|e| {
                    format!("Package {pkg} web provider {}: {e}", entry_path.display())
                })?;
                let emitted = format!("exact-pkg/{ext}.mjs");
                assets.insert(emitted.clone(), bytes);
                loaders.insert(ext.to_owned(), emitted);
            } else {
                return Err(format!(
                    "Package {pkg} ({ext}) has no web implementation available"
                ));
            }
            if let Some(cfg) = map.web_module_config(plan, pkg)? {
                configs.insert(ext.to_owned(), cfg);
            }
        }

        let trusted = app_sources(manifest);
        let file_drop = plan
            .view_handlers()
            .any(|h| h.event == EventKind::Drop && plan.action(h.action).params.len > h.args.len);
        let file_picker = file_drop
            || trusted
                && plan.view_nodes().any(|(site, node)| {
                    node.node_type == NodeType::Control as u8
                        && props::literal(plan, site, PropId::Type).as_deref() == Some("file")
                });

        let account = crate::admission::auth::declared(plan);
        let mut account_sources = false;
        let mut account_named = false;
        let needs_app = if account {
            trusted && (file_picker || !crate::app_data::source_names(plan).is_empty())
        } else {
            manifest.get("modules").is_some()
        };
        if let Some(entry_rel) = app_web_entry(app) {
            let app_tags: BTreeSet<_> = plan
                .nodes
                .iter()
                .filter_map(|node| native_view_tag(plan, &node))
                .filter(|tag| !views.contains_key(*tag))
                .collect();
            if !app_tags.is_empty() || needs_app {
                bundle_app_web_dir(app, assets)?;
                if account {
                    let files = assets.iter().filter_map(|(path, bytes)| {
                        Some((path.strip_prefix("exact-app-modules/")?, bytes.as_slice()))
                    });
                    let entry = exact_js_ts_build::account_esm(entry_rel, files, None)
                        .map_err(|e| e.to_string())?;
                    assets.insert(format!("exact-app-modules/{entry_rel}"), entry);
                    account_sources = true;
                }
                loaders.insert("app".to_owned(), format!("exact-app-modules/{entry_rel}"));
                for tag in app_tags {
                    views.insert(tag.to_owned(), ("app".to_owned(), tag.to_owned()));
                }
            }
        } else if trusted && app.join("app.ts").is_file() {
            let (text, names) = crate::app_data::types::signatures(plan, map)?;
            if file_picker || !names.is_empty() {
                account_sources = account;
                account_named = account;
                let files = exact_js_ts_build::bundle_app_sources(
                    app,
                    &plan.app_id,
                    &map.app_settings()?,
                    map.api_bases(),
                    &text,
                    &names,
                    file_picker,
                    crate::commands::reaches_command(plan, "saveFile"),
                    account,
                    app_bundle,
                    |path| {
                        let _ = resolve(path);
                    },
                )
                .map_err(|e| format!("app.ts [{}]: {e}", e.code()))?;
                for (name, bytes) in files {
                    assets.insert(format!("exact-app-modules/{name}"), bytes);
                }
                loaders.insert("app".into(), "exact-app-modules/index.mjs".into());
            }
        }

        if file_drop && !(trusted && loaders.contains_key("app")) {
            return Err(
                "a drop action taking DragEvent needs an app-sources web module with pickFiles"
                    .into(),
            );
        }
        if loaders.is_empty() {
            return Ok(Self::default());
        }

        let local = loaders.keys().any(|id| id.starts_with("local/"));
        let files = assets.contains_key("exact-pkg/media/audio.mjs");
        let mut runtime =
            crate::routes::select_template(include_str!("modules.js"), "local", local);
        runtime = crate::routes::select_template(&runtime, "files", files);
        runtime = crate::routes::select_template(&runtime, "named", account_named);
        runtime = crate::routes::select_template(&runtime, "login", account_sources);
        if local {
            runtime.insert_str(0, &format!("{}\n", crate::sanitize::href_runtime_js(&[])));
        }
        assets.insert("exact-modules.mjs".into(), runtime.into_bytes());
        if needs_auth_callback {
            assets.insert(
                ".exact/auth/callback".into(),
                include_bytes!("../../modules/web/auth-callback.html").to_vec(),
            );
            assets.insert(
                ".exact/auth/callback.js".into(),
                include_bytes!("../../modules/web/auth-callback.js").to_vec(),
            );
        }

        // Legacy and standard providers consume the application's grant list.
        // A publication with only typed local providers needs their subset.
        let app_grants = loaders.keys().any(|id| !id.starts_with("local/"));
        let grants = grant_lines(manifest)
            .filter(|line| {
                app_grants
                    || line
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| local_grants.contains(name))
            })
            .collect::<Vec<_>>()
            .join("\n");

        Ok(Self {
            account_sources,
            file_picker: file_picker && loaders.contains_key("app"),
            file_drop,
            loaders,
            configs,
            grants,
            ops,
            clipboard,
            needs_activation,
            views,
        })
    }

    pub(crate) fn admits_view(&self, plan: &Plan, node: &NodesRow) -> bool {
        self.enabled()
            && node.node_type == NodeType::NativeView as u8
            && native_view_tag(plan, node).is_some_and(|tag| self.views.contains_key(tag))
    }

    pub(crate) fn view_tag<'a>(&self, plan: &'a Plan, node: &NodesRow) -> Option<&'a str> {
        self.admits_view(plan, node)
            .then(|| native_view_tag(plan, node))
            .flatten()
    }

    pub(crate) fn has_operation(&self, source: &str) -> bool {
        self.ops.contains_key(source)
    }

    /// Only typed reads and sends use the ESM carrier. Bare commands stay on
    /// the command path and do not pull data or mutation code into the page.
    pub(crate) fn data_operations(&self, plan: &Plan) -> BTreeSet<String> {
        if self.ops.is_empty() {
            return BTreeSet::new();
        }
        let bytes = plan.code_bytes();
        let sends = exact_plan::bytecode::instructions(&bytes)
            .filter_map(Result::ok)
            .filter(|i| i.op == Opcode::Send)
            .map(|i| StrId(i.args[1] as u32));
        plan.resources
            .iter()
            .map(|r| r.source)
            .chain(sends)
            .map(|id| plan.str(id))
            .filter(|name| self.has_operation(name) && !self.is_local(plan, name))
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn is_local(&self, plan: &Plan, name: &str) -> bool {
        self.ops
            .get(name)
            .is_some_and(|&i| plan.str(plan.modules[i].package).starts_with("local/"))
    }

    pub(crate) fn has_command(&self, name: &str) -> bool {
        self.has_operation(name) || (name == "copyText" && self.clipboard.is_some())
    }

    pub(crate) fn command(
        &self,
        plan: &Plan,
        name: &str,
        args: &[String],
    ) -> Result<Option<String>, String> {
        match (name, &self.clipboard, args) {
            ("copyText", Some(ext), [text]) => Ok(Some(format!(
                "{},\"writeText\",[{{text:{text}}}]",
                quote(ext)
            ))),
            ("copyText", Some(_), _) => Err("copyText needs one text argument".into()),
            _ => self.call(plan, name, args),
        }
    }

    pub(crate) fn call(
        &self,
        plan: &Plan,
        name: &str,
        args: &[String],
    ) -> Result<Option<String>, String> {
        let Some(&index) = self.ops.get(name) else {
            return Ok(None);
        };
        let row = &plan.modules[index];
        let values = crate::app_data::esm::source_arguments(plan, name, args)?;
        let command = serde_json::from_str::<Value>(plan.str(row.substitute))
            .ok()
            .and_then(|doc| doc.get("viewCommand").cloned())
            .map(|v| format!(",{}", crate::sanitize::escape_inline_script(&v.to_string())))
            .unwrap_or_default();
        Ok(Some(format!(
            "{},{},[{values}]{command}",
            quote(plan.str(row.extension)),
            quote(plan.str(row.declared)),
        )))
    }
}

// These mounts, loaders and callbacks outlive the source instance at a fence.
// Check every selected provider, including event-only packages and implicit grants.
fn check_account_providers(
    plan: &Plan,
    map: &contract::SourceMap,
    app: &Path,
    manifest: &Value,
    copy_text: bool,
) -> Result<(), Box<exact_diag::Diagnostic>> {
    use crate::diagnostic::{refusal, STATIC};
    for (site, node) in plan.nodes.iter().enumerate() {
        let view =
            native_view_tag(plan, &node).or_else(|| plan.facts.worlds.surface_name(plan, &node));
        if let Some(tag) = view {
            let mut error = refusal(
                STATIC,
                format!("The view `{tag}` is not supported beside account operations"),
                "Use built-in Contract elements on the account page",
            );
            error.range = crate::provenance::range(map, site, app).ok();
            return Err(error.into());
        }
    }
    let unsupported = |what: String, key: &str, fix: &str| {
        let mut error = refusal(
            STATIC,
            format!("{what} is not supported beside account operations"),
            fix,
        );
        error.range = map.admitted_manifest().and_then(|(_, bytes)| {
            let text = std::str::from_utf8(bytes).ok()?;
            let start = text.find(key)?;
            Some(exact_diag::Range::in_text(
                "app.json",
                text,
                start,
                start + key.len(),
            ))
        });
        Box::new(error)
    };
    let package = plan.package_extensions().into_values().next();
    if let Some(name) = package.or(copy_text.then_some(CLIPBOARD)) {
        return Err(unsupported(
            format!("The package `{name}`"),
            package.unwrap_or("clipboard.write"),
            "Remove this provider and its calls from the account page",
        ));
    }
    if app_sources(manifest) {
        let explicit = app_web_entry(app).is_some();
        for name in crate::app_data::source_names(plan) {
            if name == "then" {
                return Err(unsupported(
                    "The trusted source `then`".into(),
                    "app-sources",
                    "Rename the source so resolving the module promise cannot call it",
                ));
            }
            if explicit && matches!(name.as_str(), "destroy" | "dispose") {
                return Err(unsupported(
                    format!("The modules/web source `{name}`"),
                    "app-sources",
                    "Rename the source so it cannot run as a cleanup hook when the login ends",
                ));
            }
        }
    }
    Ok(())
}

fn grant_lines(manifest: &Value) -> impl Iterator<Item = &str> {
    manifest
        .get("grants")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn resolve_interface_provider(
    plan: &exact_plan::Plan,
    map: &contract::SourceMap,
    app: &Path,
    ext: &str,
    pkg: &str,
) -> Result<Option<PathBuf>, String> {
    let Ok(admitted) = contract::Manifest::read(app) else {
        return Ok(None);
    };
    let bindings = contract::web_package_bindings(plan, map, &admitted);
    let provider = &bindings[ext]["provider"];
    let (Some(file), Some(js)) = (
        provider["file"].as_str(),
        provider["declaration"]["sources"]["javascript"][0].as_str(),
    ) else {
        return Ok(None);
    };
    let resolved = Path::new(file)
        .parent()
        .ok_or_else(|| format!("Package {pkg} provider path invalid"))?
        .join(js);
    Ok(Some(resolved))
}

pub(crate) fn resource(plan: &Plan, row: &ResourcesRow) -> bool {
    plan.facts.modules.is_local(plan, plan.str(row.source))
}

pub(crate) fn handler(
    plan: &Plan,
    h: &exact_plan::HandlersRow,
    event: crate::events::Lowered,
    handler: String,
) -> Result<String, String> {
    use crate::events::Carried;
    if plan.action(h.action).params.len > h.args.len {
        match event.carried {
            Carried::Files => return Ok(format!("fileChange({handler})")),
            Carried::Drag => return Ok(format!("fileChange({handler},readDrop)")),
            _ => {}
        }
    }
    local::handler(plan, h, handler)
}

pub(crate) fn runtime(plan: &Plan, census: &crate::census::Census) -> String {
    if !plan.facts.modules.enabled() {
        return String::new();
    }
    let m = &plan.facts.modules;
    let routed = !plan.routes.is_empty() && census.embed.is_none() && census.fragment.is_none();
    let base = if routed { "/" } else { "./" };
    let import = |file: &str| quote(&format!("{base}{file}"));
    let bound = crate::resource::comma(m.loaders.iter().map(|(ext, path)| {
        if let Some(asset) = path.strip_prefix("exact-pkg/local/") {
            use base64::Engine;
            let hex = asset.rsplit('/').next().unwrap().trim_end_matches(".mjs");
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>();
            let sri = base64::engine::general_purpose::STANDARD.encode(bytes);
            format!("{}:()=>pinned({},'sha256-{sri}')", quote(ext), import(path))
        } else {
            format!("{}:()=>import({})", quote(ext), import(path))
        }
    }));
    let configs = crate::sanitize::escape_inline_script(
        &serde_json::to_string(&m.configs).unwrap_or_else(|_| "{}".into()),
    );
    let views = crate::sanitize::escape_inline_script(
        &serde_json::to_string(&m.views).unwrap_or_else(|_| "{}".into()),
    );
    let grants = quote(&m.grants);
    let host_url = import("exact-modules.mjs");
    let picker = optional(m.file_picker, || {
        crate::routes::select_template(include_str!("file-picker.js"), "drop", m.file_drop)
    });
    let picker = crate::routes::select_template(&picker, "login", m.account_sources);
    let login = pick(m.account_sources, ",login:accountSource");
    let command = if m.account_sources {
        "function moduleCommand([ext,op,args]){const gen=accountGen;if(accountHold)return;\
        $modReady.then(h=>gen===accountGen&&h?.command(ext,op,args),()=>{});}"
    } else {
        "function moduleCommand([ext,op,args]){$modReady.then(h=>h?.command(ext,op,args),()=>{});}"
    };
    let view_helpers = pick(m.has_views(), "function $modDispatch(node,name,payload){const h=node._modEvents?.[name];if(h){const args=h.moduleArgs?$modHost.decode(payload,h.moduleArgs):null;if(h.moduleArgs&&!args)return;h({args,target:node,key:payload,data:payload,value:payload,payload,type:name==='hover'?(payload?'pointerenter':'pointerleave'):name,stopPropagation(){}});}}\
        function $modMountView(node,spec){if(!spec)return;const [tag,props]=spec;node._modSpec=spec;const emit=(n,p)=>$modDispatch(node,n,p);if($modHost){$modHost.mountView(node,tag,props,emit);}else{$modReady.then(h=>{if(!hidden&&node.isConnected&&node._modSpec)h.mountView(node,node._modSpec[0],node._modSpec[1],emit);},()=>{});}}\
        function $modUnmountView(node){if(node._modSpec)delete node._modSpec;$modHost?.unmountView(node);if(node.children)for(const c of node.children)$modUnmountView(c);}");
    format!(
        "let $modHost=null;const $modReady=import({host_url}).then(m=>{{const pinned=m.pinned;$modHost=m.modules({{}},{{{bound}}},{views},{{}},{{configs:{configs},grants:{grants}{login}}});$modHost(r);return $modHost;}});\
        {command}\
        function moduleSend(idx,ext,op,args,command){{send(idx,[ext,op,command],args);}}\
        function moduleRequest(ext,op,args){{return {{module:[ext,op],args}};}}\
        function moduleSample(entry,v){{const row=resources[entry.resource];if(hidden||entry.status!=='Pending'||row?.active!==entry)throw Error('module-cancelled');\
        const value=row.decode(v);if(turn(()=>{{row.value=value;row.pending=false;row.failed=false;row.failure=null;}})!=='Accepted')throw Error('module sample refused');}}\
        function moduleStart(entry){{const {{module:[ext,op,command],args}}=entry.request,{{capability}}=entry;const signal=(entry.controller??=new AbortController()).signal;\
        $modReady.then(h=>h.call(ext,op,args,signal,command,v=>moduleSample(entry,v))).then(v=>{{if(!signal.aborted)complete(capability,{{status:200,body:JSON.stringify(v??null)}});}}).catch(e=>{{if(!signal.aborted)complete(capability,{{kind:'Refused',message:String(e?.message??e)}});}});}}\
        {view_helpers}{picker}\
        addEventListener('pagehide',e=>{{if(!e.persisted)$modHost?.destroy();}});"
    )
}

pub(crate) fn native_view_tag<'a>(plan: &'a exact_plan::Plan, node: &NodesRow) -> Option<&'a str> {
    use exact_plan::BindingKind;
    (node.node_type == NodeType::NativeView as u8).then_some(())?;
    crate::plan::bindings(plan, node)
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::NativeViewModuleName as u16)
        .find_map(|b| crate::plan::literal_string(plan, b.expr))
}

fn app_web_entry(app: &Path) -> Option<&'static str> {
    let dir = app.join("modules/web");
    ["index.mjs", "index.js"]
        .into_iter()
        .find(|name| dir.join(name).is_file())
}

pub(crate) fn app_sources(manifest: &Value) -> bool {
    manifest["modules"]
        .as_array()
        .is_some_and(|tags| tags.iter().any(|tag| tag == "app-sources"))
}

fn bundle_app_web_dir(app: &Path, assets: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let root = app
        .join("modules/web")
        .canonicalize()
        .map_err(|e| format!("Cannot open modules/web: {e}"))?;
    let app_canon = app
        .canonicalize()
        .map_err(|e| format!("Cannot canonicalize app directory: {e}"))?;
    if !root.starts_with(&app_canon) {
        return Err("modules/web escapes the app directory".into());
    }
    fn walk(base: &Path, dir: &Path, assets: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        let mut entries = std::fs::read_dir(dir)
            .map_err(|e| format!("Cannot read {}: {e}", dir.display()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Cannot read directory entry: {e}"))?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let canon = path
                .canonicalize()
                .map_err(|e| format!("Cannot resolve {}: {e}", path.display()))?;
            if !canon.starts_with(base) {
                return Err(format!(
                    "modules/web asset {} escapes modules/web",
                    path.display()
                ));
            }
            if canon.is_dir() {
                walk(base, &canon, assets)?;
            } else if canon.is_file() {
                let rel = canon
                    .strip_prefix(base)
                    .map_err(|_| "modules/web relative path error".to_owned())?
                    .to_string_lossy()
                    .replace('\\', "/");
                let bytes = std::fs::read(&canon)
                    .map_err(|e| format!("Cannot read modules/web/{rel}: {e}"))?;
                assets.insert(format!("exact-app-modules/{rel}"), bytes);
            }
        }
        Ok(())
    }
    walk(&root, &root, assets)
}

/// Emit the `,nativeView:[tag,propsObj]` live row field for an admitted `NodeType::NativeView`.
pub(crate) fn view_row_field(
    plan: &Plan,
    node: &NodesRow,
    scope: &crate::expr::Scope,
) -> Result<String, String> {
    let Some(tag) = plan.facts.modules.view_tag(plan, node) else {
        return Ok(String::new());
    };
    let props_binding = node.bindings.iter().find_map(|id| {
        let b = plan.binding(id);
        (b.kind == exact_plan::BindingKind::Prop
            && b.id == exact_kernel_style::PropId::NativeViewProps as u16)
            .then_some(b)
    });
    let props_js = match props_binding {
        Some(b) => crate::expr::dataset::collect_native_props(plan, b.expr, scope)?,
        None => "{}".into(),
    };
    Ok(format!(",nativeView:[{},{}]", quote(tag), props_js))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_emits_zero_module_assets_or_script() {
        let temp = tempfile::tempdir().unwrap();
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello");
        let out = temp.path().join("hello");
        let html = crate::tests::publish(&app, &out);
        assert!(!out.join("exact-modules.mjs").exists());
        assert!(!out.join("exact-pkg").exists());
        assert!(!html.contains("$modHost"));
        assert!(!html.contains("exact-modules.mjs"));
    }

    #[test]
    fn beta_package_keyboard_and_clipboard_bundle_pay_for_use() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path().join("app");
        std::fs::create_dir(&app).unwrap();
        let (kb_pkg, clip_pkg) = (
            format!("{}/keyboard", "@exact"),
            format!("{}/clipboard", "@exact"),
        );
        std::fs::write(
            app.join("app.json"),
            format!(
                r#"{{"app":{{"id":"dev.exact.modtest","name":"ModTest"}},"packages":["{kb_pkg}","{clip_pkg}"],"grants":["clipboard.write"]}}"#
            ),
        )
        .unwrap();
        std::fs::write(
            app.join("app.contract"),
            format!(
                r#"use dismiss from "{kb_pkg}"
use writeText from "{clip_pkg}"

component App
  state copied = false
  action copy
    writeText(text="hello")
    dismiss()
    copied = true
  view
    column
      button press=copy testId="copy"
        text (copied ? "Copied" : "Copy")
"#
            ),
        )
        .unwrap();
        let out = temp.path().join("out");
        let html = crate::tests::publish(&app, &out);
        assert!(out.join("exact-modules.mjs").is_file());
        assert!(out.join("exact-pkg/keyboard/keyboard.mjs").is_file());
        assert!(out.join("exact-pkg/clipboard/clipboard.mjs").is_file());
        // Pay-for-use: unused packages and auth callback are not emitted.
        assert!(!out.join("exact-pkg/oauth").exists());
        assert!(!out.join(".exact/auth/callback").exists());
        assert!(html.contains("./exact-modules.mjs"), "{html}");
        assert!(html.contains("./exact-pkg/keyboard/keyboard.mjs"), "{html}");
        assert!(
            html.contains("./exact-pkg/clipboard/clipboard.mjs"),
            "{html}"
        );
    }

    #[test]
    fn app_owned_native_view_bundles_modules_web_and_refuses_missing_module() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path().join("app");
        std::fs::create_dir_all(app.join("modules/web")).unwrap();
        std::fs::write(
            app.join("app.json"),
            r#"{"name":"MapApp","app":{"id":"dev.exact.mapapp","name":"MapApp"},"modules":["map-view"]}"#,
        )
        .unwrap();
        std::fs::write(
            app.join("modules/web/index.js"),
            "export const abi = 1;\nexport const roster = { 'map-view': {} };\nexport function create(tag, el, props, emit) { el.textContent = props; return { el }; }\nexport function setProps(h, props) { h.el.textContent = props; }\nexport function destroy(h) { h.el.textContent = ''; }\n",
        )
        .unwrap();
        std::fs::write(
            app.join("modules/web/helper.js"),
            "export const version = 1;\n",
        )
        .unwrap();
        std::fs::write(
            app.join("app.contract"),
            r#"component App
  state zoom = 12
  state last = ""
  action onMsg(msg: string)
    last = msg
  action zoomIn
    zoom = zoom + 1
  view
    column
      map-view city="sf" level=zoom message=onMsg width=300 height=200 testId="map"
      button press=zoomIn testId="zoom"
        text "Zoom"
      text last testId="last"
"#,
        )
        .unwrap();
        let out = temp.path().join("site");
        let html = crate::tests::publish(&app, &out);
        assert!(out.join("exact-modules.mjs").is_file());
        let host = std::fs::read_to_string(out.join("exact-modules.mjs")).unwrap();
        for helper in [
            "function pinned",
            "function latestValues",
            "function localCall",
            "function convert",
        ] {
            assert!(!host.contains(helper), "legacy view loaded {helper}");
        }
        assert!(host.len() < 13_000, "legacy host: {} bytes", host.len());
        assert!(out.join("exact-app-modules/index.js").is_file());
        assert!(out.join("exact-app-modules/helper.js").is_file());
        assert!(html.contains("<map-view"), "{html}");
        assert!(html.contains("$modMountView("), "{html}");
        assert!(html.contains("$modUnmountView("), "{html}");
        assert!(html.contains("./exact-app-modules/index.js"), "{html}");

        // W1 negative control: removing modules/web/index.js causes build refusal for NativeView.
        std::fs::remove_file(app.join("modules/web/index.js")).unwrap();
        let missing = crate::build(&crate::tests::options(
            &app,
            &temp.path().join("site-missing"),
        ));
        assert_ne!(
            missing.exit_code, 0,
            "NativeView without modules/web/index.js must refuse"
        );
    }
}

#[cfg(test)]
mod local_tests;
