//! Native TypeScript type-checking, bundling, and origin-aware admission (LLP 1207 D3).
#![forbid(unsafe_code)]

mod admit;
pub mod calls;
mod check;
mod collected;
mod define;
mod local;
mod maps;
pub use maps::{MapWriter, SourceMap};
mod native;
pub use native::{native_product, native_product_with_map};
mod snapshot;
mod web;
pub use admit::{admit_bundle_with_origins, BundleSource, ExportClause};
pub use collected::check_collected;
pub use define::{define_args, PublicEnv};
pub use exact_js_admit::{app_grant_export, check_app_grants, GrantedCapabilities};
pub use local::bundle_local_esm;
pub use snapshot::watch_hoisted_inputs;
pub use web::{account_esm, bundle_app_sources, AppBundleCache};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output as ProcessOutput};
use std::{env, fmt, fs};

pub const TOOLS_DIR_ENV: &str = "EXACT_TS_TOOLS_DIR";
pub const TOOLS_CACHE_SUBDIR: &str = "esbuild-0.28.2-tsc-7.0.2";
pub const TARGET_ECMASCRIPT_EDITION: &str = "es2020";
pub const BUNDLE_FILENAME: &str = "app.bundle.mjs";
const MAP: &str = "app.bundle.mjs.map";
pub const MANIFEST_FILENAME: &str = "app.bundle.json";
pub const BYTECODE_FILENAME: &str = "app.ibc";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    bundler: PathBuf,
    checker: PathBuf,
}

impl Tools {
    /// The same pinned bundler used to compile the application.
    pub fn bundler(&self) -> &Path {
        &self.bundler
    }

    pub fn resolve() -> Result<Self, BuildError> {
        let var = |k| env::var(k).ok().filter(|v| !v.is_empty());
        if let Some(dir) = var(TOOLS_DIR_ENV) {
            return Self::resolve_in(Path::new(&dir));
        }
        let rel = Path::new("exact/ts-tools").join(TOOLS_CACHE_SUBDIR);
        let dir = var("XDG_CACHE_HOME")
            .map(|d| PathBuf::from(d).join(&rel))
            .filter(|p| p.is_dir())
            .or_else(|| {
                var("HOME")
                    .or_else(|| var("USERPROFILE"))
                    .map(|h| PathBuf::from(h).join(".cache").join(&rel))
            })
            .ok_or_else(|| missing_tools("no cache directory"))?;
        Self::resolve_in(&dir)
    }

    /// The native checker the build runs and digests.
    pub fn checker(&self) -> &Path {
        &self.checker
    }

    pub fn resolve_in(dir: &Path) -> Result<Self, BuildError> {
        let executable = |name: &Path| -> Option<PathBuf> {
            let path = dir.join(name).with_extension(env::consts::EXE_EXTENSION);
            path.canonicalize().ok().filter(|path| path.is_file())
        };
        let missing =
            |name: &str| missing_tools(&format!("missing {name} under {}", dir.display()));
        // An installed `typescript` package links `bin/tsc` to a Node launcher
        // for its platform package's binary. Run and digest that binary itself:
        // the check admits only the standard library files beside the checker.
        let platform = platform_checker();
        Ok(Self {
            bundler: executable(Path::new("bin/esbuild")).ok_or_else(|| missing("bin/esbuild"))?,
            checker: executable(Path::new("lib/tsc"))
                .or_else(|| executable(&platform))
                .or_else(|| executable(Path::new("bin/tsc")))
                .ok_or_else(|| missing(&format!("lib/tsc, {} or bin/tsc", platform.display())))?,
        })
    }
}

/// The checker in TypeScript's package for this host, named by Node's
/// `process.platform` and `process.arch`.
fn platform_checker() -> PathBuf {
    let os = match env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        os => os,
    };
    let arch = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        "loongarch64" => "loong64",
        "powerpc64" => "ppc64",
        arch => arch,
    };
    Path::new("node_modules/@typescript")
        .join(format!("typescript-{os}-{arch}"))
        .join("lib/tsc")
}

fn missing_tools(reason: &str) -> BuildError {
    BuildError::new(
        "contract-ts-tools-missing",
        format!("{reason}; set `{TOOLS_DIR_ENV}` to the TypeScript tools directory"),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildMode {
    Release,
    Development { skip_typecheck: bool },
}

#[derive(Clone, Debug)]
pub struct BuildRequest<'a> {
    pub app_dir: &'a Path,
    pub entry_file: &'a str,
    pub contract_dts: &'a str,
    pub expected_sources: &'a [String],
    pub dep_root: Option<&'a Path>,
    pub grants: GrantedCapabilities,
    pub mode: BuildMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDigest {
    pub name: String,
    pub version: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDigests {
    pub bundler: ToolDigest,
    pub checker: Option<ToolDigest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleRecord {
    pub path: String,
    pub origin: String,
    pub bytes_in_output: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleManifest {
    pub format_version: u32,
    pub ecmascript_edition: String,
    pub exports: Vec<String>,
    pub export_range: Option<std::ops::Range<usize>>,
    pub modules: Vec<ModuleRecord>,
    pub uses_intl: bool,
    /// Defined key names only: NODE_ENV, then sorted declared public keys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defined_env: Vec<String>,
    pub bundle_sha256: String,
    pub tools: ToolDigests,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdmitCounts {
    pub sourcemap_lines: usize,
    pub admit_segments: usize,
    pub admit_bytes: usize,
    pub prelude_bytes: usize,
    pub intl_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltBundle {
    grants: GrantedCapabilities,
    // A retained import can have no grants. Its carrier will refuse to load it.
    fetch: Option<Vec<String>>,
    pub bundle_mjs: BundleSource,
    pub manifest: BundleManifest,
    pub manifest_json: String,
    pub counts: AdmitCounts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Location {
    pub file: PathBuf,
    pub line: u32,
    pub col: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuildError {
    pub code: &'static str,
    pub message: String,
    pub location: Option<Location>,
}

impl BuildError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            location: None,
        }
    }
    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl From<std::io::Error> for BuildError {
    fn from(e: std::io::Error) -> Self {
        Self::new("contract-ts-io", e.to_string())
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for BuildError {}

/// Check and admit an app from one snapshot. Development mode can explicitly
/// skip the check through the build request.
///
/// ```compile_fail
/// use exact_js_ts_build::bundle_and_admit;
/// ```
pub fn build(tools: &Tools, req: &BuildRequest<'_>) -> Result<BuiltBundle, BuildError> {
    build_with_output(tools, req, &|command| command.output())
}

pub type ToolOutput<'a> = dyn Fn(&mut Command) -> std::io::Result<ProcessOutput> + 'a;

/// Build with the caller's command runner, including the compiler version probes.
pub fn build_with_output(
    tools: &Tools,
    req: &BuildRequest<'_>,
    output: &ToolOutput<'_>,
) -> Result<BuiltBundle, BuildError> {
    build_with_public_env(tools, req, &PublicEnv::default(), output)
}

/// Build with explicit public configuration literals (LLP 1209.001 D1).
pub fn build_public_env(
    tools: &Tools,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
) -> Result<BuiltBundle, BuildError> {
    build_with_public_env(tools, req, public_env, &|command| command.output())
}

/// Build public configuration with the caller's runner, including version probes.
pub fn build_with_public_env(
    tools: &Tools,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
    output: &ToolOutput<'_>,
) -> Result<BuiltBundle, BuildError> {
    build_snapshot(tools, req, public_env, output, None)
}

/// Build the app module used by native products and hostless tests with dependencies.
pub fn app_bytecode(
    app: &Path,
    contract_dts: &str,
    expected_sources: &[String],
    mode: BuildMode,
) -> Result<Vec<u8>, String> {
    app_bytecode_with_env(
        app,
        contract_dts,
        expected_sources,
        mode,
        &PublicEnv::default(),
        false,
    )
}

fn app_bytecode_with_env(
    app: &Path,
    contract_dts: &str,
    expected_sources: &[String],
    mode: BuildMode,
    env: &PublicEnv,
    actor: bool,
) -> Result<Vec<u8>, String> {
    let app = app.canonicalize().map_err(|e| e.to_string())?;
    let request = BuildRequest {
        app_dir: &app,
        entry_file: "app.ts",
        contract_dts,
        expected_sources,
        dep_root: None,
        grants: Default::default(),
        mode,
    };
    native_product(&request, env, actor)
        .map(|(_, _, bytes)| bytes)
        .map_err(|e| format!("app.ts [{}]: {e}", e.code()))
}

/// Opt in to one application-level installation per package, searching the
/// app and then its ancestors. Other build paths retain their explicit root.
pub fn build_with_hoisted_packages(req: &BuildRequest<'_>) -> Result<BuiltBundle, BuildError> {
    build_app(req, &PublicEnv::default())
}

/// Resolve hoisted packages unless the caller selected a dependency root.
pub fn build_app(req: &BuildRequest<'_>, env: &PublicEnv) -> Result<BuiltBundle, BuildError> {
    build_snapshot(
        &Tools::resolve()?,
        req,
        env,
        &|command| command.output(),
        req.dep_root.is_none().then(snapshot::PackageRoots::default),
    )
}

fn build_snapshot(
    tools: &Tools,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
    output: &ToolOutput<'_>,
    mut roots: Option<snapshot::PackageRoots>,
) -> Result<BuiltBundle, BuildError> {
    let snapshot = match &mut roots {
        Some(roots) => snapshot::copy_hoisted(req, roots)?,
        None => snapshot::copy(req)?,
    };
    build_staged(tools, req, public_env, output, roots.as_ref(), &snapshot)
}

fn build_staged(
    tools: &Tools,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
    output: &ToolOutput<'_>,
    roots: Option<&snapshot::PackageRoots>,
    snapshot: &snapshot::Snapshot,
) -> Result<BuiltBundle, BuildError> {
    let stage = snapshot.path().canonicalize()?;
    let entry = snapshot::input(&stage, req.entry_file)?;
    let original = fs::read_to_string(&entry)?;
    let (mut source, grants) = exact_js_admit::entry_source(&entry, &original, req.grants)
        .map_err(|message| BuildError::new("contract-ts-grants", message))?;
    if local::enabled(&stage) {
        source.push_str(local::REEXPORT);
    }
    fs::write(&entry, &source)?;
    let skip = req.mode
        == (BuildMode::Development {
            skip_typecheck: true,
        });
    let mut types = public_env.declarations(&snapshot.work.env_reads, req.contract_dts)?;
    if snapshot.work.http && !skip {
        fs::write(
            stage.join("exact-http.d.ts"),
            include_str!("exact-http.d.ts"),
        )?;
        types
            .to_mut()
            .insert_str(0, "/// <reference path=\"./exact-http.d.ts\" />\n");
    }
    fs::write(stage.join("app.contract.d.ts"), types.as_bytes())?;
    let checker = (!skip)
        .then(|| {
            check::types(
                &tools.checker,
                &stage,
                req,
                &source,
                output,
                roots,
                &snapshot.work,
            )
        })
        .transpose()?;
    let mut built = bundle(tools, &snapshot, req, public_env, grants, checker, output)?;
    if let Some(lines) = &mut built.fetch {
        *lines = exact_js_admit::check_app_grants(&original)
            .map_err(|e| BuildError::new("contract-ts-grants", e.message))?
            .map_or_else(Vec::new, |export| export.fetch);
    }
    Ok(built)
}

pub fn build_with_default_tools(req: &BuildRequest<'_>) -> Result<BuiltBundle, BuildError> {
    build(&Tools::resolve()?, req)
}

/// Compile an admitted [`BuiltBundle`] into verified `ibex3` `.ibc` bytecode (`LLP 1208` S1).
pub fn compile_to_ibc(built: &BuiltBundle) -> Result<Vec<u8>, BuildError> {
    if let Some(err) = &built.bundle_mjs.native_error {
        return Err(err.clone());
    }
    let compiled = if let Some(export) = built.bundle_mjs.export() {
        let mut input = exact_js_ibex_compile::BundleInput::admit(
            &built.bundle_mjs,
            export.range.clone(),
            &export.bindings,
        )
        .map_err(|e| BuildError::new("contract-ts-bytecode", e.to_string()))?;
        if built.fetch.is_some() {
            input = input.with_http();
        }
        exact_js_ibex_compile::compile_bundle(
            BUNDLE_FILENAME,
            &input,
            built.manifest.export_range.clone(),
        )
    } else {
        exact_js_ibex_compile::compile_module(BUNDLE_FILENAME, &built.bundle_mjs)
    };
    compiled
        .map(|module| {
            module
                .with_grants(exact_js_prelude::stateless_grants(built.grants))
                .with_fetch_grants(built.fetch.as_deref().unwrap_or_default())
                .bytes
        })
        .map_err(|e| BuildError::new("contract-ts-bytecode", e.to_string()))
}

#[derive(Deserialize)]
struct Metafile {
    inputs: BTreeMap<String, serde::de::IgnoredAny>,
    outputs: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Output {
    imports: Vec<Import>,
    exports: Vec<String>,
    inputs: BTreeMap<String, Contribution>,
}

impl Output {
    fn read_source(&self, stage: &Path, limit: usize) -> Result<String, BuildError> {
        let file = fs::File::open(stage.join(BUNDLE_FILENAME))?;
        let bytes = file.metadata()?.len();
        // esbuild indents each export by two spaces. Only read an oversized
        // file if removing that indentation could bring it within the limit.
        if bytes > (limit + 2 * self.exports.len()) as u64 {
            return Err(self.too_large(bytes, limit));
        }
        let raw = std::io::read_to_string(file)?;
        if raw.len() > limit && admit::formatted_len(&raw)? > limit {
            return Err(self.too_large(raw.len() as u64, limit));
        }
        Ok(raw)
    }

    fn too_large(&self, bytes: u64, limit: usize) -> BuildError {
        let mut inputs: Vec<_> = self
            .inputs
            .iter()
            .filter(|(_, input)| input.bytes_in_output > 0)
            .collect();
        inputs.sort_by_key(|(_, input)| std::cmp::Reverse(input.bytes_in_output));
        let largest = inputs
            .into_iter()
            .take(3)
            .map(|(path, input)| format!("{path} ({} bytes)", input.bytes_in_output))
            .collect::<Vec<_>>();
        let mut message = format!(
            "Native {BUNDLE_FILENAME} is {bytes} bytes and exceeds the Ibex max_source_bytes limit of {limit} bytes. \
             Remove unused imports or choose a smaller package entry point."
        );
        if !largest.is_empty() {
            message.push_str(" Check the largest contributions from ");
            message.push_str(&largest.join(", "));
            message.push('.');
        }
        BuildError::new("contract-ts-bytecode", message)
    }
}

#[derive(Deserialize)]
struct Import {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contribution {
    bytes_in_output: u64,
}

fn checked_metafile(stage: &Path) -> Result<Metafile, BuildError> {
    let meta: Metafile = serde_json::from_slice(&fs::read(stage.join("meta.json"))?)
        .map_err(|e| bundle_error(format!("invalid metafile: {e}")))?;
    for path in meta.inputs.keys() {
        snapshot::input(stage, path)?;
    }
    Ok(meta)
}

/// The virtual capability whose import stays in the bundle for ibex to bind.
pub const HTTP_CAPABILITY: &str = "exact:http";

fn run_bundler(
    tools: &Tools,
    stage: &Path,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
    output: &ToolOutput<'_>,
) -> Result<(Metafile, Output), BuildError> {
    let out = output(
        Command::new(&tools.bundler)
            .arg(format!("./{}", req.entry_file))
            .args([
                "--bundle",
                "--minify-syntax",
                // Ibex supports public fields. Lowering them creates a helper with
                // a dynamic key that admission must refuse.
                "--supported:class-field=true",
                "--format=esm",
                "--platform=neutral",
                "--main-fields=module,main",
                "--sourcemap=external",
                "--sources-content=false",
                "--metafile=meta.json",
                "--tsconfig-raw={}",
                // The one virtual capability app code may import; ibex binds it
                // under the app's net.fetch grants (LLP 1209.001 D1).
                "--external:exact:http",
            ])
            .args(define_args(req.mode, public_env))
            .arg(format!("--target={TARGET_ECMASCRIPT_EDITION}"))
            .arg(format!("--outfile={BUNDLE_FILENAME}"))
            .env_remove("NODE_PATH")
            .current_dir(stage),
    )?;
    if !out.status.success() {
        return Err(bundle_error(String::from_utf8_lossy(&out.stderr).trim()));
    }
    let mut meta = checked_metafile(stage)?;
    let output_names: Vec<_> = meta.outputs.keys().map(String::as_str).collect();
    if output_names != [BUNDLE_FILENAME, MAP] {
        return Err(bundle_error(format!(
            "expected only {BUNDLE_FILENAME} and its source map, got {output_names:?}"
        )));
    }
    let out: Output = serde_json::from_value(meta.outputs.remove(BUNDLE_FILENAME).unwrap())
        .map_err(|e| bundle_error(format!("invalid bundle metadata: {e}")))?;
    if out
        .imports
        .iter()
        .any(|import| import.path != HTTP_CAPABILITY)
    {
        let paths: Vec<_> = out
            .imports
            .iter()
            .map(|import| import.path.as_str())
            .collect();
        return Err(bundle_error(format!(
            "forbidden external/dynamic imports: {paths:?}"
        )));
    }
    Ok((meta, out))
}

fn bundle(
    tools: &Tools,
    snapshot: &snapshot::Snapshot,
    req: &BuildRequest<'_>,
    public_env: &PublicEnv,
    grants: GrantedCapabilities,
    checker: Option<ToolDigest>,
    output: &ToolOutput<'_>,
) -> Result<BuiltBundle, BuildError> {
    let stage = snapshot.path();
    let (mut meta, mut out) = run_bundler(tools, stage, req, public_env, output)?;
    let mut local = local::enabled(stage);
    // The checker visits imports inside type-only dependencies too. Only
    // keep the native pump if a binding made it into the executable graph.
    if local && !out.inputs.keys().any(|p| local::binding(p)) {
        let entry = snapshot::input(stage, req.entry_file)?;
        let source = fs::read_to_string(&entry)?;
        let app = source
            .strip_suffix(local::REEXPORT)
            .ok_or_else(|| bundle_error("missing staged native re-export"))?;
        fs::write(entry, app)?;
        (meta, out) = run_bundler(tools, stage, req, public_env, output)?;
        local = false;
    }
    let mut expected: BTreeSet<_> = req.expected_sources.iter().collect();
    let pump = "__exactLocalPump".to_owned();
    if local {
        expected.insert(&pump);
    }
    let actual: BTreeSet<_> = out.exports.iter().collect();
    for (diff, label) in [
        (expected.difference(&actual), "missing required"),
        (actual.difference(&expected), "exports undeclared"),
    ] {
        let names: Vec<_> = diff.map(|name| name.as_str()).collect();
        if !names.is_empty() {
            let hint = if label == "exports undeclared" {
                " (remove `export` from internal helpers not declared as a Contract `resource`, or declare matching `resource` calls in app.contract)"
            } else {
                " (export a matching function from app.ts for each declared Contract resource)"
            };
            return Err(BuildError::new(
                "contract-ts-exports",
                format!("app.ts {label} export(s): {}{hint}", names.join(", ")),
            ));
        }
    }
    let limit = exact_js_ibex_compile::max_bundle_source_bytes();
    let raw = out.read_source(stage, limit)?;
    let map = fs::read_to_string(stage.join(MAP))?;
    let inputs: Vec<_> = meta.inputs.keys().map(String::as_str).collect();
    let (bundle_mjs, uses_intl, counts) =
        admit::admit_and_format(&raw, &map, &inputs, grants, &snapshot.work.mounts)?;
    // Lazy traps can grow the source after the initial check.
    if bundle_mjs.len() > limit {
        return Err(out.too_large(bundle_mjs.len() as u64, limit));
    }
    let exports: Vec<_> = bundle_mjs
        .export()
        .into_iter()
        .flat_map(|clause| clause.bindings.iter().map(|(name, _)| name.clone()))
        .collect();
    if exports.iter().collect::<BTreeSet<_>>() != actual {
        return Err(bundle_error(
            "export clause disagrees with bundler metadata",
        ));
    }
    let modules = out
        .inputs
        .iter()
        .map(|(path, contribution)| ModuleRecord {
            path: path.clone(),
            origin: node_module_pkg(path)
                .map_or_else(|| "app".into(), |pkg| format!("node_modules/{pkg}")),
            bytes_in_output: contribution.bytes_in_output,
        })
        .collect();
    let manifest = BundleManifest {
        format_version: 1,
        ecmascript_edition: TARGET_ECMASCRIPT_EDITION.into(),
        exports,
        export_range: bundle_mjs.export().map(|clause| clause.range.clone()),
        modules,
        uses_intl,
        defined_env: std::iter::once("NODE_ENV")
            .chain(public_env.keys())
            .map(String::from)
            .collect(),
        bundle_sha256: sha256_hex(bundle_mjs.as_bytes()),
        tools: ToolDigests {
            bundler: tool_digest("esbuild", &tools.bundler, output)?,
            checker,
        },
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| bundle_error(e.to_string()))?;
    Ok(BuiltBundle {
        grants,
        fetch: (!out.imports.is_empty()).then(Vec::new),
        bundle_mjs,
        manifest,
        manifest_json: format!("{json}\n"),
        counts,
    })
}

fn bundle_error(message: impl Into<String>) -> BuildError {
    BuildError::new("contract-ts-bundle", message)
}

fn node_module_pkg(path: &str) -> Option<&str> {
    let rest = path
        .rsplit_once("/node_modules/")
        .map(|(_, rest)| rest)
        .or_else(|| path.strip_prefix("node_modules/"))?;
    let mut parts = rest.split('/');
    let first = parts.next()?;
    if first.starts_with('@') {
        return Some(&rest[..first.len() + 1 + parts.next()?.len()]);
    }
    Some(first)
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn tool_digest(
    name: &str,
    binary: &Path,
    output: &ToolOutput<'_>,
) -> Result<ToolDigest, BuildError> {
    let out = output(Command::new(binary).arg("--version"))?;
    let raw = String::from_utf8_lossy(&out.stdout);
    let version = raw.trim().trim_start_matches("Version ");
    if !out.status.success() || version.is_empty() {
        return Err(missing_tools(&format!(
            "cannot identify `{name}` at {}",
            binary.display()
        )));
    }
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(binary)?, &mut hash)?;
    Ok(ToolDigest {
        name: name.into(),
        version: version.into(),
        sha256: format!("{:x}", hash.finalize()),
    })
}

#[cfg(test)]
mod tests;
