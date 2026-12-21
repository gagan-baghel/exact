use std::process::Command;

#[test]
fn private_maps_follow_grouped_modules_without_changing_publication() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let app = root.join("sample");
    std::fs::create_dir(&app).unwrap();
    let write = |path: &str, text: &str| std::fs::write(app.join(path), text).unwrap();
    write(
        "app.json",
        r#"{"app":{"id":"dev.example.maps","name":"Maps"}}"#,
    );
    write(
        "app.ts",
        "import {score} from './café%20'\nexport function rate(s: string) {return score(s)}",
    );
    write(
        "café%20.ts",
        "export function score(s: string): number {return s.length}",
    );
    let contract = "component App:\n  state draft = \"sample\"\n  resource points = rate(draft) as shape number else empty()\n  view:\n    text `${points}`\n";
    write("app.contract", contract);
    let compare = || {
        let output = tempfile::tempdir_in(root).unwrap();
        let root = output.path();
        let run = |dir: &str, maps: bool| {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_exact"));
            cmd.args(["--static-web", "build"])
                .arg(&app)
                .arg("--out")
                .arg(root.join(dir))
                .arg("--json");
            if maps {
                cmd.arg("--map");
            }
            let output = cmd.output().unwrap();
            let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(output.status.success(), "{}", report["findings"]);
            report
        };
        let plain = run("plain", false);
        let mapped = run("mapped", true);
        assert!(plain["result"].get("app_source_maps").is_none());
        assert_eq!(
            plain["receipt"]["input"]["inputs_sha256"],
            mapped["receipt"]["input"]["inputs_sha256"]
        );
        assert_eq!(plain["result"]["files"], mapped["result"]["files"]);
        let maps = mapped["result"]["app_source_maps"].as_object().unwrap();
        for file in mapped["result"]["files"].as_array().unwrap() {
            let name = file["file"].as_str().unwrap();
            let published = std::fs::read(root.join("mapped").join(name)).unwrap();
            assert_eq!(
                published,
                std::fs::read(root.join("plain").join(name)).unwrap(),
                "{name}"
            );
            if let Some(record) = maps.get(name) {
                use sha2::{Digest, Sha256};
                assert!(!std::str::from_utf8(&published)
                    .unwrap()
                    .contains("sourceMappingURL"));
                assert!(!root.join("mapped").join(format!("{name}.map")).exists());
                assert_eq!(
                    record["sha256"],
                    format!("{:x}", Sha256::digest(&published))
                );
                assert_eq!(record["map"]["version"], 3);
                assert!(record["map"].get("sourcesContent").is_none());
            }
        }
        for asset in maps.keys() {
            assert!(root.join("mapped").join(asset).is_file(), "{asset}");
        }
        maps.clone()
    };
    let maps = compare();
    assert_eq!(maps.len(), 2);
    for (asset, record) in maps {
        assert!(asset.starts_with("assets/app.") && asset.ends_with(".mjs"));
        let source = if asset.ends_with("/m0.mjs") {
            "app.ts"
        } else {
            "café%20.ts"
        };
        assert_eq!(record["map"]["sources"], serde_json::json!([source]));
    }

    if exact_js_ts_build::Tools::resolve().is_err() {
        eprintln!("skipping the account bundle case without the TypeScript tools");
        return;
    }
    write(
        "app.json",
        include_str!("../../web/tests/auth-cookie/app.json"),
    );
    write("app.contract", &contract.replace("component App:", "type Account = { state: string, subject: string, error: string, }\ncomponent App:\n  resource session = exactAccount() as shape Account"));
    let bundled = compare();
    assert_eq!(bundled.len(), 1);
    let sources = bundled.values().next().unwrap()["map"]["sources"]
        .as_array()
        .unwrap();
    for name in ["app.ts", "café%20.ts"] {
        assert!(sources.iter().any(|source| source == name));
    }
}

#[test]
fn a_private_map_refusal_keeps_the_requested_map_in_the_suggested_command() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("site");
    let output = Command::new(env!("CARGO_BIN_EXE_exact"))
        .args(["--static-web", "build", "app", "--map", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!out.exists());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("outside the published directory"));
    assert!(text.contains("exact --static-web build APP --out DIRECTORY --map --json"));
    assert!(text.contains("web/REFERENCE.md#private-typescript-source-maps"));
}

#[test]
fn a_build_without_bun_reports_its_brotli_counts() {
    let temp = tempfile::tempdir().unwrap();
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello");
    let output = Command::new(env!("CARGO_BIN_EXE_exact"))
        .arg("--static-web")
        .env("PATH", temp.path())
        .arg("build")
        .arg(app)
        .arg("--out")
        .arg(temp.path().join("site"))
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(result["findings"].as_array().unwrap().is_empty());
    let files = result["result"]["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for file in files {
        assert!(file["brotli"].as_u64().unwrap() > 0);
        assert!(temp
            .path()
            .join("site")
            .join(file["file"].as_str().unwrap())
            .is_file());
    }
}

#[test]
fn binary_returns_one_envelope_with_the_matching_exit_code() {
    let temp = tempfile::tempdir().unwrap();
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello");
    let out = temp.path().join("site");
    for expected in [0, 3] {
        let output = Command::new(env!("CARGO_BIN_EXE_exact"))
            .arg("--static-web")
            .args([
                "build",
                app.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--json",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected));
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["envelope"], 1);
        assert_eq!(result["exit_code"], expected);
        assert_eq!(result["receipt"]["argv"][0], "build");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_exact"))
        .arg("--static-web")
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["verdict"], "usage");
    assert_eq!(result["findings"][0]["id"], "web.usage");
}

#[test]
fn seeded_static_web_agent_manifest_flag_is_opt_in() {
    let temp = tempfile::tempdir().unwrap();
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello");
    let default_out = temp.path().join("default-site");
    let manifest_out = temp.path().join("manifest-site");
    let prev_out = temp.path().join("manifest-dev-site");

    // 1. Default build omits .well-known/exact-agent.json.
    let def = Command::new(env!("CARGO_BIN_EXE_exact"))
        .arg("--static-web")
        .args([
            "build",
            app.to_str().unwrap(),
            "--out",
            default_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(def.status.code(), Some(0));
    assert!(!default_out.join(".well-known/exact-agent.json").exists());

    // 2. Opt-in --agent-manifest emits .well-known/exact-agent.json with 0 B delta on route files.
    let with_manifest = Command::new(env!("CARGO_BIN_EXE_exact"))
        .arg("--static-web")
        .args([
            "build",
            app.to_str().unwrap(),
            "--out",
            manifest_out.to_str().unwrap(),
            "--agent-manifest",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(with_manifest.status.code(), Some(0));
    let sidecar_path = manifest_out.join(".well-known/exact-agent.json");
    assert!(sidecar_path.is_file());
    let sidecar: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&sidecar_path).unwrap()).unwrap();
    assert_eq!(sidecar["schema_version"], 1);
    assert!(sidecar["manifest_digest"].as_str().unwrap().len() == 64);

    // Every default file matches byte-for-byte (0 B route HTML/CSS/JS growth).
    let def_json: serde_json::Value = serde_json::from_slice(&def.stdout).unwrap();
    for entry in def_json["result"]["files"].as_array().unwrap() {
        let rel = entry["file"].as_str().unwrap();
        assert_eq!(
            std::fs::read(default_out.join(rel)).unwrap(),
            std::fs::read(manifest_out.join(rel)).unwrap(),
            "default file `{rel}` changed when --agent-manifest was enabled"
        );
    }

    // 3. Compatible with --dev and --previous.
    let dev_prev = Command::new(env!("CARGO_BIN_EXE_exact"))
        .arg("--static-web")
        .args([
            "build",
            app.to_str().unwrap(),
            "--out",
            prev_out.to_str().unwrap(),
            "--dev",
            "--previous",
            manifest_out.to_str().unwrap(),
            "--agent-manifest",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(dev_prev.status.code(), Some(0));
    assert!(prev_out.join(".well-known/exact-agent.json").is_file());

    // 4. Repeated --agent-manifest and --fragment + --agent-manifest fail closed (exit 2).
    for bad_args in [
        vec![
            "build",
            app.to_str().unwrap(),
            "--out",
            temp.path().join("bad1").to_str().unwrap(),
            "--agent-manifest",
            "--agent-manifest",
            "--json",
        ],
        vec![
            "build",
            app.to_str().unwrap(),
            "--out",
            temp.path().join("bad2").to_str().unwrap(),
            "--fragment",
            "mount",
            "--agent-manifest",
            "--json",
        ],
    ] {
        let bad = Command::new(env!("CARGO_BIN_EXE_exact"))
            .arg("--static-web")
            .args(&bad_args)
            .output()
            .unwrap();
        assert_eq!(bad.status.code(), Some(2));
        let parsed: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
        assert_eq!(parsed["verdict"], "usage");
    }
}

#[test]
fn exact_build_web_writes_site_and_artifacts_and_refuses_missing_app() {
    let temp = tempfile::tempdir().unwrap();
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello");

    // `exact build web --out DIR` actually builds the static site and reports real artifacts.
    let out = temp.path().join("site");
    let built = Command::new(env!("CARGO_BIN_EXE_exact"))
        .current_dir(&app)
        .args(["build", "web", "--out", out.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(
        built.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&built.stdout).unwrap();
    assert_eq!(parsed["verdict"], "pass");
    assert!(
        !parsed["artifacts"].as_array().unwrap().is_empty(),
        "exact build web must report written artifacts: {parsed}"
    );
    assert!(
        out.join("index.html").is_file(),
        "index.html must be written"
    );

    // `exact build web --plan` checks host readiness without writing files.
    let plan_out = temp.path().join("plan-out");
    let planned = Command::new(env!("CARGO_BIN_EXE_exact"))
        .current_dir(&app)
        .args(["build", "web", "--plan", "--out"])
        .arg(&plan_out)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(planned.status.code(), Some(0));
    assert!(!plan_out.exists(), "--plan must not write output files");

    // `exact build web` in a directory without an app must fail loudly rather than passing silently.
    let empty = temp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let refused = Command::new(env!("CARGO_BIN_EXE_exact"))
        .current_dir(&empty)
        .args(["build", "web", "--out"])
        .arg(temp.path().join("empty-out"))
        .arg("--json")
        .output()
        .unwrap();
    assert_ne!(refused.status.code(), Some(0), "missing app must refuse");
}
