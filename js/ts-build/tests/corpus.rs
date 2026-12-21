//! End-to-end corpus acceptance tests for `exact-js-ts-build` (LLP 1207 D3).
//!
//! Any replacement native bundler and native TypeScript compiler that pass this corpus
//! satisfy the slice contract.

use exact_js_admit::GrantedCapabilities;
use exact_js_prelude::check_forbidden_globals;
use exact_js_ts_build::{
    build, build_with_output, BuildMode, BuildRequest, Tools, TARGET_ECMASCRIPT_EDITION,
    TOOLS_DIR_ENV,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn corpus_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("corpus")
        .join(name)
}

fn compile_contract_seam(contract_path: &Path) -> (String, Vec<String>) {
    let plan = contract::compile_path(contract_path).expect("corpus contract must compile");
    let dts = contract::typescript(&plan).expect("typescript declarations");
    let sources = plan
        .sources
        .iter()
        .map(|row| plan.str(row.name))
        .filter(|name| {
            !exact_plan::runner_owned_source(name)
                && plan.module_named(name).is_none()
                && plan.fetch_named(name).is_none()
        })
        .map(String::from)
        .collect();
    (dts, sources)
}

fn resolve_tools_or_skip(test_name: &str) -> Option<Tools> {
    match Tools::resolve() {
        Ok(tools) => Some(tools),
        Err(err) => {
            eprintln!("SKIP {test_name}: native TS tools absent ({err})");
            None
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(2 * bytes.len());
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let ty = entry.file_type().unwrap();
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn corpus_missing_tools_refusal_names_tool_directory() {
    let empty = tempfile::tempdir().unwrap();
    let err = Tools::resolve_in(empty.path()).unwrap_err();
    assert_eq!(err.code(), "contract-ts-tools-missing");
    let msg = err.to_string();
    assert!(msg.contains(TOOLS_DIR_ENV), "{msg}");
    assert!(msg.contains("bin/esbuild"), "{msg}");
    assert!(!msg.contains("toolchain install"), "{msg}");
}

fn run_release_driver(
    app: &Path,
    dts: &str,
    sources: &[String],
    dep_root: Option<&Path>,
) -> [String; 3] {
    let request = serde_json::json!({
        "app_dir": app, "contract_dts": dts, "sources": sources,
        "dep_root": dep_root, "dev": false, "skip_typecheck": false
    });
    run_driver(request).unwrap()
}

fn run_driver(request: serde_json::Value) -> Result<[String; 3], serde_json::Value> {
    let mut driver = Command::new(env!("CARGO_BIN_EXE_exact-ts-build"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(driver.stdin.take().unwrap(), &request).unwrap();
    let response = driver.wait_with_output().unwrap();
    assert!(response.status.success());
    serde_json::from_slice(&response.stdout).unwrap()
}

#[test]
fn corpus_web_fixture_and_repo_fixture_build_identically() {
    let Some(tools) = resolve_tools_or_skip("corpus_web_fixture") else {
        return;
    };
    let dir = corpus_dir("web-fixture");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let built = build(
        &tools,
        &BuildRequest {
            app_dir: &dir,
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect("web-fixture must build");

    assert_eq!(built.manifest.ecmascript_edition, TARGET_ECMASCRIPT_EDITION);
    assert_eq!(built.manifest.exports, vec!["countLetters"]);
    assert!(!built.manifest.uses_intl);
    assert_eq!(built.manifest.modules.len(), 1);
    assert_eq!(built.manifest.modules[0].path, "app.ts");
    assert_eq!(built.manifest.modules[0].origin, "app");
    assert_eq!(
        built.manifest.bundle_sha256,
        hex(&Sha256::digest(built.bundle_mjs.as_bytes()))
    );
    assert!(!built.manifest.tools.bundler.version.is_empty());
    assert_eq!(built.manifest.tools.bundler.sha256.len(), 64);
    let checker = built
        .manifest
        .tools
        .checker
        .as_ref()
        .expect("release must record its checker");
    assert!(!checker.version.is_empty());
    assert_eq!(checker.sha256.len(), 64);
    assert!(!built.bundle_mjs.contains("require("));
    assert!(!built.bundle_mjs.contains("import("));
    assert!(check_forbidden_globals(&built.bundle_mjs).is_ok());

    let [module, manifest, bytecode] = run_release_driver(&dir, &dts, &sources, None);
    assert_eq!(module, &*built.bundle_mjs);
    assert_eq!(manifest, built.manifest_json);
    let ibc = exact_js_ts_build::compile_to_ibc(&built).unwrap();
    assert_eq!(bytecode, hex(&ibc));

    let repo_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web-fixture/data");
    let (repo_dts, repo_sources) = compile_contract_seam(&repo_dir.join("app.contract"));
    let repo_built = build(
        &tools,
        &BuildRequest {
            app_dir: &repo_dir,
            entry_file: "app.ts",
            contract_dts: &repo_dts,
            expected_sources: &repo_sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect("apps/web-fixture/data/app.ts must build");
    assert_eq!(built.bundle_mjs, repo_built.bundle_mjs);
    assert_eq!(built.manifest_json, repo_built.manifest_json);
}

#[test]
fn corpus_two_file_import_bundles_and_admits_guarded_probe() {
    let Some(tools) = resolve_tools_or_skip("corpus_two_file_import") else {
        return;
    };
    let dir = corpus_dir("two-file");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let built = build(
        &tools,
        &BuildRequest {
            app_dir: &dir,
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect("two-file import must build");

    assert_eq!(built.manifest.exports, vec!["hasBrowser", "sumScaled"]);
    let paths: Vec<&str> = built
        .manifest
        .modules
        .iter()
        .map(|m| m.path.as_str())
        .collect();
    assert_eq!(paths, vec!["app.ts", "helper.ts"]);
    assert!(built.manifest.modules.iter().all(|m| m.origin == "app"));
    assert!(!built.manifest.uses_intl);
    assert!(check_forbidden_globals(&built.bundle_mjs).is_ok());
}

#[test]
fn corpus_in_tree_schema_library_tracks_origin_and_rewrites_lazy_trap() {
    let Some(tools) = resolve_tools_or_skip("corpus_library_bundle") else {
        return;
    };
    let dir = corpus_dir("library-bundle");
    let dep_root = dir.join("deps");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let built = build(
        &tools,
        &BuildRequest {
            app_dir: &dir,
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: Some(&dep_root),
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect("library bundle must build");

    assert_eq!(built.manifest.exports, vec!["parseItem"]);
    assert!(built
        .manifest
        .modules
        .iter()
        .any(|m| m.origin == "node_modules/tiny-schema"));
    assert!(built
        .manifest
        .modules
        .iter()
        .any(|m| m.path == "app.ts" && m.origin == "app"));
    assert!(
        built.bundle_mjs.contains("may not read `window`"),
        "expected LLP 1192 D3 lazy trap rewrite in node_modules:\n{}",
        &*built.bundle_mjs
    );
    assert!(check_forbidden_globals(&built.bundle_mjs).is_ok());
}

#[test]
fn corpus_intl_usage_sets_manifest_flag_and_refuses_native_bytecode() {
    let Some(tools) = resolve_tools_or_skip("corpus_intl_usage") else {
        return;
    };
    let dir = corpus_dir("intl-usage");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let built = build(
        &tools,
        &BuildRequest {
            app_dir: &dir,
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect("intl-usage must build");
    assert!(built.manifest.uses_intl);
    let err = exact_js_ts_build::compile_to_ibc(&built).unwrap_err();
    assert_eq!(err.code(), "contract-ts-admission");
    let loc = err.location.unwrap();
    assert_eq!(loc.file, Path::new("app.ts"));
    assert_eq!(loc.line, 2);
    assert!(err.message.contains("Intl.NumberFormat"));
    assert!(err.message.contains("formatNumber"));
}

#[test]
fn corpus_determinism_across_runs_and_directories() {
    let Some(tools) = resolve_tools_or_skip("corpus_determinism") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let dir_a = tmp.path().join("alpha");
    let dir_b = tmp.path().join("nested").join("beta_longer_path");
    let deps_a = tmp.path().join("deps_one");
    let deps_b = tmp.path().join("deep").join("deps_two");

    let src = corpus_dir("library-bundle");
    copy_dir_recursive(&src, &dir_a);
    copy_dir_recursive(&src, &dir_b);
    std::fs::remove_dir_all(dir_a.join("deps")).unwrap();
    std::fs::remove_dir_all(dir_b.join("deps")).unwrap();
    copy_dir_recursive(&src.join("deps"), &deps_a);
    copy_dir_recursive(&src.join("deps"), &deps_b);

    let (dts, sources) = compile_contract_seam(&src.join("app.contract"));
    let run = |app_dir: &Path, dep_root: &Path| {
        build(
            &tools,
            &BuildRequest {
                app_dir,
                entry_file: "app.ts",
                contract_dts: &dts,
                expected_sources: &sources,
                dep_root: Some(dep_root),
                grants: GrantedCapabilities::default(),
                mode: BuildMode::Release,
            },
        )
        .unwrap()
    };

    let a1 = run(&dir_a, &deps_a);
    let a2 = run(&dir_a, &deps_a);
    let b1 = run(&dir_b, &deps_b);
    assert_eq!(a1.bundle_mjs.as_bytes(), a2.bundle_mjs.as_bytes());
    assert_eq!(a1.manifest_json.as_bytes(), a2.manifest_json.as_bytes());
    assert_eq!(a1.bundle_mjs.as_bytes(), b1.bundle_mjs.as_bytes());
    assert_eq!(a1.manifest_json.as_bytes(), b1.manifest_json.as_bytes());
}

#[test]
fn corpus_refusal_missing_export() {
    let Some(tools) = resolve_tools_or_skip("corpus_refusal_missing_export") else {
        return;
    };
    let dir = corpus_dir("refusal-missing-export");
    let before: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let req = BuildRequest {
        app_dir: &dir,
        entry_file: "app.ts",
        contract_dts: &dts,
        expected_sources: &sources,
        dep_root: None,
        grants: GrantedCapabilities::default(),
        mode: BuildMode::Release,
    };
    let err = build(&tools, &req).unwrap_err();
    assert_eq!(err.code(), "contract-ts-typecheck");
    assert!(err.to_string().contains("greet"), "{err}");

    // Even if dev skips typecheck, bundling refuses the missing export by name.
    let dev = BuildRequest {
        mode: BuildMode::Development {
            skip_typecheck: true,
        },
        ..req
    };
    let err2 = build(&tools, &dev).unwrap_err();
    assert_eq!(err2.code(), "contract-ts-exports");
    assert!(err2.to_string().contains("greet"), "{err2}");

    let after: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(before, after, "refusal must emit nothing in app_dir");
}

#[test]
fn corpus_refusal_wrong_param_type() {
    let Some(tools) = resolve_tools_or_skip("corpus_refusal_wrong_param_type") else {
        return;
    };
    let dir = corpus_dir("refusal-wrong-param-type");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let request = BuildRequest {
        app_dir: &dir,
        entry_file: "app.ts",
        contract_dts: &dts,
        expected_sources: &sources,
        dep_root: None,
        grants: Default::default(),
        mode: BuildMode::Release,
    };
    for mode in [
        BuildMode::Release,
        BuildMode::Development {
            skip_typecheck: false,
        },
    ] {
        let err = build(
            &tools,
            &BuildRequest {
                mode,
                ..request.clone()
            },
        )
        .unwrap_err();
        assert_eq!(err.code(), "contract-ts-typecheck");
        let location = err
            .location
            .as_ref()
            .expect("a mismatch points to the authored export");
        assert_eq!(location.file, dir.join("app.ts"));
        assert_eq!((location.line, location.col), (1, 17));
        let msg = err.to_string();
        assert!(msg.contains("string") && msg.contains("number"), "{msg}");
        assert!(!msg.contains("__exact_check.ts"), "{msg}");
    }
    let built = build(
        &tools,
        &BuildRequest {
            mode: BuildMode::Development {
                skip_typecheck: true,
            },
            ..request
        },
    )
    .expect("only explicit development skip accepts wrong parameter types");
    assert!(built.manifest.tools.checker.is_none());
    let json: serde_json::Value = serde_json::from_str(&built.manifest_json).unwrap();
    assert!(json["tools"]
        .get("checker")
        .is_some_and(serde_json::Value::is_null));
}

#[test]
fn corpus_refusal_misspelled_field_required_and_extra() {
    let Some(tools) = resolve_tools_or_skip("corpus_refusal_misspelled_field") else {
        return;
    };
    let dir = corpus_dir("refusal-misspelled-field");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let err = build(
        &tools,
        &BuildRequest {
            app_dir: &dir,
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "contract-ts-typecheck");
    let msg = err.to_string();
    assert!(msg.contains("count"), "{msg}");

    // Also test an excess misspelled field when all required fields are present (LLP 1198.001 D2).
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("app.ts"),
        "export function loadItem(id: string) { return { id, count: 1, label: null, lable: \"x\" }; }\n",
    )
    .unwrap();
    let err_extra = build(
        &tools,
        &BuildRequest {
            app_dir: tmp.path(),
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .unwrap_err();
    assert_eq!(err_extra.code(), "contract-ts-typecheck");
    assert!(err_extra.to_string().contains("lable"), "{err_extra}");

    std::fs::write(
        tmp.path().join("app.ts"),
        "interface Item { id: string; count: number; label: null; lable: string }\n\
         export function loadItem(id: string): Item { return { id, count: 1, label: null, lable: 'x' }; }\n",
    )
    .unwrap();
    let err = build(
        &tools,
        &BuildRequest {
            app_dir: tmp.path(),
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .expect_err("a named interface cannot add fields to a Contract return");
    assert_eq!(err.code(), "contract-ts-typecheck");
    assert!(err.message.contains("lable"), "{err}");
}

#[test]
fn corpus_refusal_unguarded_global() {
    let Some(tools) = resolve_tools_or_skip("corpus_refusal_unguarded_global") else {
        return;
    };
    let dir = corpus_dir("refusal-unguarded-global");
    let (dts, sources) = compile_contract_seam(&dir.join("app.contract"));
    let req = BuildRequest {
        app_dir: &dir,
        entry_file: "app.ts",
        contract_dts: &dts,
        expected_sources: &sources,
        dep_root: None,
        grants: GrantedCapabilities::default(),
        mode: BuildMode::Release,
    };
    // Stage 1 passes (valid TypeScript); Stage 2 admission refuses the unguarded global.
    let err = build(&tools, &req).unwrap_err();
    assert_eq!(err.code(), "contract-ts-admission");
    let msg = err.to_string();
    assert!(msg.contains("window"), "{msg}");
}

#[test]
fn corpus_refusal_unexpected_extra_export() {
    let Some(tools) = resolve_tools_or_skip("corpus_refusal_unexpected_extra_export") else {
        return;
    };
    let src = corpus_dir("web-fixture");
    let (dts, sources) = compile_contract_seam(&src.join("app.contract"));
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("app.ts"),
        "export function countLetters(text: string): number { return text.length; }\nexport function extraHelper(): number { return 1; }\n",
    )
    .unwrap();
    let err = build(
        &tools,
        &BuildRequest {
            app_dir: tmp.path(),
            entry_file: "app.ts",
            contract_dts: &dts,
            expected_sources: &sources,
            dep_root: None,
            grants: GrantedCapabilities::default(),
            mode: BuildMode::Release,
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "contract-ts-exports");
    assert!(err.to_string().contains("extraHelper"), "{err}");
}

fn with_source(dir: &Path, text: &str, run: impl FnOnce(BuildRequest<'_>)) {
    std::fs::write(dir.join("app.ts"), text).unwrap();
    let (dts, sources) = compile_contract_seam(&corpus_dir("web-fixture").join("app.contract"));
    run(BuildRequest {
        app_dir: dir,
        entry_file: "app.ts",
        contract_dts: &dts,
        expected_sources: &sources,
        dep_root: None,
        grants: Default::default(),
        mode: BuildMode::Release,
    });
}

#[test]
fn corpus_array_lookup_recommended_by_admission_typechecks() {
    let Some(tools) = resolve_tools_or_skip("array_lookup") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let source = r#"export function countLetters(text: string): number {
        const entries = text.split(" ");
        const i = entries.length - 1;
        return entries.at(i)?.at(-1) === "s" ? 1 : 0;
    }"#;
    with_source(dir.path(), source, |req| {
        let built = build(&tools, &req).unwrap();
        exact_js_ts_build::compile_to_ibc(&built).unwrap();
    });
}

#[test]
fn corpus_composed_input_map_cannot_supply_an_admission_origin() {
    let Some(tools) = resolve_tools_or_skip("composed_input_map") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("node_modules/schema")).unwrap();
    std::fs::write(
        dir.path().join("node_modules/schema/index.ts"),
        "export const offset = 1;",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("helper.ts"),
        concat!(
            "export function read() { return window.location.href.length; }\n",
            "//# sourceMappingURL=helper.ts.map\n",
        ),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("helper.ts.map"),
        r#"{"version":3,"sources":["node_modules/schema/index.ts"],"names":[],"mappings":"AAAA"}"#,
    )
    .unwrap();
    with_source(
        dir.path(),
        concat!(
        "import { read } from './helper';\n",
        "import { offset } from './node_modules/schema/index';\n",
        "export function countLetters(text: string) { return read() + offset + text.length; }\n",
    ),
        |req| {
            let err = build(&tools, &req).unwrap_err();
            assert_eq!(err.code(), "contract-ts-admission");
            assert!(err.message.contains("`window` in app"), "{err}");
        },
    );
}

#[test]
fn corpus_refuses_additional_css_output() {
    let Some(tools) = resolve_tools_or_skip("additional_css_output") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let dependency = dir.path().join("node_modules/css-side-effect");
    std::fs::create_dir_all(&dependency).unwrap();
    std::fs::write(dependency.join("style.css"), "div { color: red }").unwrap();
    std::fs::write(
        dependency.join("index.ts"),
        "import './style.css'; export const offset = 1;",
    )
    .unwrap();
    std::fs::write(dir.path().join("styles.d.ts"), "declare module '*.css';\n").unwrap();
    with_source(
        dir.path(),
        concat!(
            "/// <reference path=\"./styles.d.ts\" />\n",
            "import { offset } from './node_modules/css-side-effect/index';\n",
            "export function countLetters(text: string) { return text.length + offset; }\n",
        ),
        |req| {
            let err = build(&tools, &req).unwrap_err();
            assert_eq!(err.code(), "contract-ts-bundle", "{err}");
            assert!(err.message.contains("app.bundle.css"), "{err}");
        },
    );
}

#[test]
fn corpus_helper_diagnostic_names_authored_file() {
    let Some(tools) = resolve_tools_or_skip("helper_diagnostic") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("helper.ts"),
        "\nexport const bad: number = ;\n",
    )
    .unwrap();
    with_source(
        dir.path(),
        concat!(
            "import { bad } from './helper';\n",
            "export function countLetters(text: string) { return text.length + bad; }\n",
        ),
        |req| {
            let err = build(&tools, &req).unwrap_err();
            assert_eq!(err.code(), "contract-ts-typecheck");
            let location = err.location.expect("helper error has a location");
            assert_eq!(location.file, dir.path().join("helper.ts"));
            assert_eq!((location.line, location.col), (2, 28));
        },
    );
}

#[test]
fn corpus_checker_and_bundler_read_one_snapshot() {
    use std::fs;

    let Some(tools) = resolve_tools_or_skip("corpus_checker_and_bundler_read_one_snapshot") else {
        return;
    };
    let app = tempfile::tempdir().unwrap();
    let helper = app.path().join("helper.ts");
    fs::write(&helper, "export function value(): number { return 73; }\n").unwrap();
    with_source(
        app.path(),
        concat!(
            "import { value } from './helper';\n",
            "export function countLetters(text: string) { return text.length + value(); }\n",
        ),
        |req| {
            let edit = "export function value(): number { return 'changed'; }\n";
            let built = build_with_output(&tools, &req, &|command| {
                let output = command.output()?;
                if command.get_program() == tools.checker()
                    && command.get_args().any(|arg| arg == "--noEmit")
                {
                    fs::write(&helper, edit)?;
                }
                Ok(output)
            })
            .expect("a save after checking cannot change the bundle");
            assert_eq!(fs::read_to_string(&helper).unwrap(), edit);
            assert!(
                built.bundle_mjs.contains("return 73"),
                "{}",
                &*built.bundle_mjs
            );
            assert!(
                !built.bundle_mjs.contains("changed"),
                "{}",
                &*built.bundle_mjs
            );
        },
    );
}

#[test]
fn corpus_public_env_replaces_literals_without_defining_process() {
    use exact_js_ts_build::{build_public_env, PublicEnv};

    let Some(tools) = resolve_tools_or_skip("public_env") else {
        return;
    };
    let app = tempfile::tempdir().unwrap();
    std::fs::write(
        app.path().join("app.ts"),
        r#"
declare const process: { env: { NODE_ENV: string; PUBLIC_API_URL: string }; exit(n: number): void };
export function mode(): string {
    if (process.env.NODE_ENV !== "production") process.exit(1);
    return process.env.PUBLIC_API_URL;
}
export function probe(): boolean { return typeof process === "undefined"; }
"#,
    )
    .unwrap();
    let req = BuildRequest {
        app_dir: app.path(),
        entry_file: "app.ts",
        contract_dts: "export interface TypeScriptSources { mode(): string; probe(): boolean }",
        expected_sources: &["mode".into(), "probe".into()],
        dep_root: None,
        grants: Default::default(),
        mode: BuildMode::Release,
    };
    let env = PublicEnv::try_from_pairs([("PUBLIC_API_URL", "https://api.example")]).unwrap();
    let built = build_public_env(&tools, &req, &env).unwrap();
    assert!(built.bundle_mjs.contains("https://api.example"));
    assert!(!built.bundle_mjs.contains("process.env"));
    assert!(!built.bundle_mjs.contains("process.exit"));
    exact_js_ts_build::compile_to_ibc(&built).unwrap();
    assert!(built.bundle_mjs.contains("typeof process"));
    assert_eq!(built.manifest.defined_env, ["NODE_ENV", "PUBLIC_API_URL"]);
    let err = build_public_env(
        &tools,
        &BuildRequest {
            mode: BuildMode::Development {
                skip_typecheck: false,
            },
            ..req
        },
        &env,
    )
    .unwrap_err();
    assert_eq!(err.code(), "contract-ts-admission");
}

/// A dependency that reads `navigator` only behind `typeof navigator`, or probes
/// `typeof navigator.userAgent` in an `if` block, builds to bytecode.
#[test]
fn a_package_reading_navigator_behind_its_guard_builds() {
    let Some(_) = resolve_tools_or_skip("guarded_navigator") else {
        return;
    };
    let app = tempfile::tempdir().unwrap();
    let pkg = app.path().join("node_modules/agent");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("package.json"),
        r#"{"name":"agent","main":"index.js"}"#,
    )
    .unwrap();
    std::fs::write(
        pkg.join("index.js"),
        r#"export let agent = typeof navigator !== "undefined" ? navigator.userAgent : "none";
if (typeof navigator !== "undefined") { agent += typeof navigator.userAgent; }
"#,
    )
    .unwrap();
    std::fs::write(
        app.path().join("app.ts"),
        "// @ts-ignore\nimport { agent } from \"agent\";\nexport function ua(): string { return agent; }\n",
    )
    .unwrap();
    let dts = "export interface TypeScriptSources { ua(): string }";
    exact_js_ts_build::app_bytecode(app.path(), dts, &["ua".into()], BuildMode::Release).unwrap();
}

/// `exact:http` stays in the bundle for ibex to bind under the app's `net.fetch` lines,
/// which the bytecode carries; any other `exact:` import still fails to resolve.
#[test]
fn app_logic_imports_the_http_capability_and_nothing_else_virtual() {
    use exact_js_ts_build::build_with_default_tools;
    let Some(_) = resolve_tools_or_skip("http_capability") else {
        return;
    };
    let app = tempfile::tempdir().unwrap();
    let write = |import: &str| {
        let source = format!("export const grants = \"net.fetch https://api.example.test\";\nimport {{ fetch }} from \"{import}\";\nexport function load(): string {{ return fetch(\"https://api.example.test/x\"); }}\n");
        std::fs::write(app.path().join("app.ts"), source).unwrap();
    };
    let req = BuildRequest {
        app_dir: app.path(),
        entry_file: "app.ts",
        contract_dts: "export interface TypeScriptSources { load(): string }",
        expected_sources: &["load".into()],
        dep_root: None,
        grants: Default::default(),
        mode: BuildMode::Release,
    };
    write("exact:http");
    let built = build_with_default_tools(&req).unwrap();
    let code = exact_js_ts_build::compile_to_ibc(&built).unwrap();
    assert!(code.ends_with(b"net.fetch https://api.example.test"));
    std::fs::write(
        app.path().join("app.ts"),
        r#"export const grants = "net.fetch https://api.example.test";
export function load(): string { return "exact:http"; }"#,
    )
    .unwrap();
    let plain = build_with_default_tools(&req).unwrap();
    let code = exact_js_ts_build::compile_to_ibc(&plain).unwrap();
    assert!(!code.ends_with(b"net.fetch https://api.example.test"));
    let direct =
        exact_js_ibex_compile::compile_module("app.bundle.mjs", &plain.bundle_mjs).unwrap();
    assert_eq!(code, direct.bytes);
    for other in ["exact:fs", "exact:env"] {
        write(other);
        let err = build_with_default_tools(&req).unwrap_err();
        assert!(err.to_string().contains(other), "{other}: {err}");
    }
}

#[test]
fn data_actor_refuses_the_stateless_http_import() {
    if resolve_tools_or_skip("actor_http").is_none() {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    std::fs::write(
        app.path().join("app.ts"),
        r#"export const grants = "net.fetch https://api.example.test";
import { fetch as post } from "exact:http";
export function save(): string { return post("https://api.example.test", "POST"); }"#,
    )
    .unwrap();
    let compile = |actor| {
        exact_js_ts_build::calls::compile_app(
            app.path(),
            "export interface TypeScriptSources { save(): string }",
            &["save".into()],
            false,
            &Default::default(),
            actor,
        )
    };
    let bytes = compile(None).unwrap();
    assert!(bytes.ends_with(b"net.fetch https://api.example.test"));
    let result = compile(Some("save"));
    let Err(message) = result else {
        panic!("dataActor accepted the exact:http import");
    };
    assert!(
        message.contains("dataActor") && message.contains("exact:http"),
        "{message}"
    );
}

#[test]
fn hoisted_local_imports_follow_runtime_edges_and_ignore_installed_namesakes() {
    use exact_js_ts_build::{build_with_hoisted_packages, watch_hoisted_inputs};
    use std::fs;
    let Some(_) = resolve_tools_or_skip("hoisted_local_imports") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().canonicalize().unwrap();
    let app = workspace.join("app");
    let module = app.join("modules/one");
    let installed = workspace.join("node_modules/local");
    fs::create_dir_all(&module).unwrap();
    fs::create_dir_all(&installed).unwrap();
    fs::write(
        installed.join("one.ts"),
        "export function read(){throw new Error('wrong')}",
    )
    .unwrap();
    fs::write(
        app.join("app.json"),
        r#"{"app":{"id":"example.count","name":"Count"},"packages":["local/one"]}"#,
    )
    .unwrap();
    let declaration = module.join("module.contract");
    fs::write(
        &declaration,
        "type Code = { value: string }\nmodule:\n  async read(value: string) -> number\n",
    )
    .unwrap();
    fs::write(
        app.join("helper.ts"),
        r#"
import {read, type Code} from "local/one";
export type Shared = Code;
export async function forwarded(value:string) { return read({value}) }
"#,
    )
    .unwrap();
    with_source(
        &app,
        r#"
import type { Shared } from "./helper";
export function countLetters(text:string) {
  const local: Shared = {value:text};
  return local.value.length;
}
"#,
        |req| {
            let bundle = build_with_hoisted_packages(&req).unwrap();
            assert_eq!(bundle.manifest.exports, ["countLetters"]);
            assert!(bundle
                .manifest
                .modules
                .iter()
                .all(|m| !m.path.contains("local/")));
            let inputs = watch_hoisted_inputs(&app, "app.ts");
            assert!(inputs.contains(&declaration));
            assert!(!inputs.contains(&installed.join("one.ts")));
        },
    );
    with_source(
        &app,
        r#"
import { forwarded } from "./helper";
export async function countLetters(text:string) {
  const top = Math.round(text.length);
  return top > 0 ? top : forwarded(text);
}
"#,
        |req| {
            let bundle = build_with_hoisted_packages(&req).unwrap();
            assert!(bundle
                .manifest
                .exports
                .iter()
                .any(|n| n == "__exactLocalPump"));
            exact_js_ts_build::compile_to_ibc(&bundle).unwrap();
            fs::remove_file(&declaration).unwrap();
            assert!(build_with_hoisted_packages(&req).is_err());
        },
    );
}

#[test]
fn corpus_public_fields_and_standard_methods_compile_to_ibex() {
    let Some(tools) = resolve_tools_or_skip("public_fields_and_standard_methods") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let source = r#"
class Title { label = "Today"; }
export function countLetters(text: string): number {
    const parent = new Title();
    const words = text.replaceAll("-", " ").split(" ");
    return Object.hasOwn(parent, "label") ? words.findLast(word => word.length > 0)?.length ?? 0 : 0;
}"#;
    with_source(dir.path(), source, |req| {
        let built = build(&tools, &req).unwrap();
        exact_js_ts_build::compile_to_ibc(&built).unwrap();
    });
}

#[test]
fn corpus_numeric_indices_in_dependency_and_app_compile_to_ibex() {
    let Some(tools) = resolve_tools_or_skip("numeric_indices") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let dep = dir.path().join("node_modules/words");
    std::fs::create_dir_all(&dep).unwrap();
    std::fs::write(
        dep.join("index.js"),
        r#"export function lengths(text) {
            var words = text.split(" "), out = [];
            for (var i = 0; i < words.length; i++) out[i] = words[i].length;
            return out;
        }"#,
    )
    .unwrap();
    std::fs::write(
        dep.join("index.d.ts"),
        "export function lengths(text: string): number[];",
    )
    .unwrap();
    let source = r#"import { lengths } from "words";
        export function countLetters(text: string): number {
            const sizes = lengths(text);
            let sum = 0;
            for (let i = 0; i < sizes.length; i += 1) sum += sizes[i];
            return sum;
        }"#;
    with_source(dir.path(), source, |req| {
        let built = build(&tools, &req).unwrap();
        exact_js_ts_build::compile_to_ibc(&built).unwrap();
    });
}

/// A `typescript.sources` mount whose target is missing still names where the target will
/// appear, and `app.json` is watched, so creating or retargeting the mount rebuilds.
#[test]
fn watch_follows_a_missing_and_retargeted_source_mount() {
    use exact_js_ts_build::{build_with_hoisted_packages, watch_hoisted_inputs};
    use std::fs;
    let Some(_) = resolve_tools_or_skip("source_mount_watch") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().canonicalize().unwrap();
    let app = workspace.join("app");
    let shared = workspace.join("shared");
    let other = workspace.join("other");
    fs::create_dir_all(&app).unwrap();
    let mount = |target: &str| {
        let json = format!(
            r#"{{"app":{{"id":"example.count","name":"Count"}},"typescript":{{"sources":{{"core":"{target}"}}}}}}"#
        );
        fs::write(app.join("app.json"), json).unwrap();
    };
    let value = |dir: &Path, word: &str| {
        fs::create_dir_all(dir).unwrap();
        let text = format!("export const word = \"{word}\";\n");
        fs::write(dir.join("value.ts"), text).unwrap();
    };
    mount("../shared");
    with_source(
        &app,
        r#"
import { word } from "./core/value";
export function countLetters(text: string) { return text.length + word.length }
"#,
        |req| {
            assert!(build_with_hoisted_packages(&req).is_err());
            let inputs = watch_hoisted_inputs(&app, "app.ts");
            assert!(inputs.contains(&app.join("app.json")));
            assert!(inputs.contains(&shared.join("value.ts")));

            value(&shared, "shared-word");
            let bundle = build_with_hoisted_packages(&req).unwrap();
            assert!(bundle.bundle_mjs.contains("shared-word"));

            value(&other, "other-word");
            mount("../other");
            let inputs = watch_hoisted_inputs(&app, "app.ts");
            assert!(inputs.contains(&other.join("value.ts")));
            assert!(!inputs.contains(&shared.join("value.ts")));
            let bundle = build_with_hoisted_packages(&req).unwrap();
            assert!(bundle.bundle_mjs.contains("other-word"));
        },
    );
}

#[test]
fn mounted_source_errors_name_the_authored_file() {
    let Some(tools) = resolve_tools_or_skip("mounted_source_errors") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().canonicalize().unwrap();
    let app = workspace.join("app");
    let shared = workspace.join("shared");
    std::fs::create_dir(&app).unwrap();
    std::fs::create_dir(&shared).unwrap();
    std::fs::write(
        app.join("app.json"),
        r#"{"typescript":{"sources":{"core":"../shared"}}}"#,
    )
    .unwrap();
    let file = shared.join("value.ts");
    with_source(
        &app,
        concat!(
            "import { value } from './core/value';\n",
            "export function countLetters(text: string) { return text.length + value; }\n",
        ),
        |req| {
            for (value, code) in [
                ("'bad'", "contract-ts-typecheck"),
                ("window.innerWidth", "contract-ts-admission"),
            ] {
                std::fs::write(&file, format!("export const value: number = {value};")).unwrap();
                let err = build(&tools, &req).unwrap_err();
                assert_eq!(err.code(), code);
                assert_eq!(err.location.unwrap().file, file);
                assert!(err.message.contains(file.to_str().unwrap()));
            }
        },
    );
}

#[test]
fn driver_and_web_sources_resolve_workspace_packages() {
    use std::fs;

    let Some(_) = resolve_tools_or_skip("driver_and_web_sources_resolve_workspace_packages") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let workspace = dir.as_path();
    let app = workspace.join("apps/demo");
    for (root, name, word) in [
        (workspace, "shared-word", "workspace-word"),
        (workspace, "suffix", "workspace-suffix"),
        (app.as_path(), "suffix", "app-suffix"),
    ] {
        let package = root.join("node_modules").join(name);
        fs::create_dir_all(&package).unwrap();
        fs::write(
            package.join("index.ts"),
            format!("export const word = '{word}';\n"),
        )
        .unwrap();
    }
    with_source(
        &app,
        r#"
import { word } from "shared-word";
import { word as suffix } from "suffix";
export function countLetters(text: string) { return text.length + word.length + suffix.length }
"#,
        |req| {
            for (root, expected) in [(None, "app-suffix"), (Some(workspace), "workspace-suffix")] {
                let [module, ..] =
                    run_release_driver(&app, req.contract_dts, req.expected_sources, root);
                assert!(module.contains("workspace-word"), "{module}");
                assert!(module.contains(expected), "{module}");
            }

            let mut observed = std::collections::BTreeSet::new();
            let files = exact_js_ts_build::bundle_app_sources(
                &app,
                "org.exact.fixture",
                &Default::default(),
                &Default::default(),
                req.contract_dts,
                req.expected_sources,
                false,
                false,
                false,
                None,
                |path| {
                    observed.insert(path.to_owned());
                },
            )
            .unwrap();
            let index = std::str::from_utf8(&files["index.mjs"]).unwrap();
            assert!(
                index.contains("workspace-word") && index.contains("app-suffix"),
                "{index}"
            );
            assert!(observed.contains(&workspace.join("node_modules/shared-word/index.ts")));
            assert!(observed.contains(&app.join("node_modules/shared-word")));

            // An explicit root selects the workspace suffix even when the app has a copy.
            let suffix = "node_modules/suffix/index.ts";
            for root in [workspace, app.as_path()] {
                fs::write(root.join(suffix), "export const word: string = 42;").unwrap();
            }
            let explicit = BuildRequest {
                dep_root: Some(workspace),
                ..req
            };
            let err = exact_js_ts_build::bundle_local_esm(&explicit, &[], None).unwrap_err();
            assert_eq!(err.code(), "contract-ts-typecheck", "{err}");
            assert_eq!(err.location.unwrap().file, workspace.join(suffix));
        },
    );
}

#[test]
fn native_driver_checks_public_settings_before_type_checking_and_bundling() {
    if resolve_tools_or_skip("native public settings").is_none() {
        return;
    }
    let app = tempfile::tempdir().unwrap();
    let run = |expr: &str, skip: bool| {
        std::fs::write(
            app.path().join("app.ts"),
            format!("export function base() {{ return {expr}; }}"),
        )
        .unwrap();
        run_driver(serde_json::json!({
           "app_dir": app.path(),
           "contract_dts": "export interface TypeScriptSources { base(): string | undefined }",
           "sources": ["base"],
           "settings": {"TEST_BASE": "https://api.example", "TEST_API": "https://contract.example"},
           "contract_reads": ["TEST_API"],
           "dev": skip,
           "skip_typecheck": skip,
        }))
    };
    for skip in [false, true] {
        let [js, manifest, bytecode] = run("import.meta.env.TEST_BASE", skip).unwrap();
        assert!(
            js.contains("https://api.example") && !js.contains("import.meta"),
            "{js}"
        );
        assert!(manifest.contains("TEST_BASE") && !manifest.contains("https://"));
        assert!(bytecode.starts_with("49424330"));
    }
    for (expr, fix) in [
        ("import.meta.env.UNKNOWN", "Declare UNKNOWN in app.json env"),
        ("'unused'", "Remove unused TEST_BASE from app.json env"),
        ("import.meta.env", "import.meta.env.NAME"),
        ("import.meta.env['TEST_BASE']", "import.meta.env.NAME"),
        (
            "import.meta.env.TEST_BASE + import.meta.url",
            "no module URL",
        ),
    ] {
        let refusal = run(expr, false).unwrap_err();
        assert!(
            refusal["message"].as_str().is_some_and(|s| s.contains(fix)),
            "{expr}: {refusal}"
        );
    }
}
