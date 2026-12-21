//! Unsupported or failing build inputs fail before publishing output.

use super::diagnostics::{diagnostics, App};
use std::fs;
const BUNDLE: &str = "app.bundle.mjs";
const MANIFEST: &str = "app.bundle.json";
const TS_MAP: &str = "app.bundle.mjs.map";
const PLAIN: &[&str] = &["app.contract", "--json", "-o", "out.plan"];
const BUILD: &[&str] = &["app.contract", "--json", "-o", "out.plan", "--map"];
const MAP: &str = "out.plan.map.json";

#[test]
fn typescript_requires_tools_and_names_the_entry_that_refuses_the_module() {
    let app = App::new("typescript-unsupported");
    app.write(
        "app.contract",
        include_str!("../fixtures/typescript-unsupported/app.contract"),
    );
    app.write(
        "app.ts",
        include_str!("../fixtures/typescript-unsupported/app.ts"),
    );
    app.write("app.contract.d.ts", "original");
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_contract"))
            .arg("build")
            .args(BUILD)
            .env("EXACT_TS_TOOLS_DIR", app.0.join("missing"))
            .current_dir(&app.0)
            .output()
            .unwrap()
    };
    let errors = diagnostics(&run(), 1);
    assert_eq!(errors[0]["id"], "contract-ts-tools-missing");
    let msg = errors[0]["message"].as_str().unwrap();
    assert!(msg.contains("EXACT_TS_TOOLS_DIR") && msg.contains("bin/exact-ts-build"));
    assert!(!msg.contains("toolchain install"));
    for kind in ["watch", "widget"] {
        let output = app.run(&["app.contract", "--json", "--entry", kind, "-o", "out.plan"]);
        let errors = diagnostics(&output, 1);
        assert_eq!(errors[0]["id"], "contract-typescript-unsupported");
        let message = errors[0]["message"].as_str().unwrap();
        assert!(message.contains(&format!("{kind} entry")), "{message}");
        assert!(!app.0.join("out.plan").exists());
    }
    assert_eq!(
        fs::read(app.0.join("app.contract.d.ts")).unwrap(),
        b"original"
    );

    fs::remove_file(app.0.join("app.ts")).unwrap();
    assert!(diagnostics(&run(), 0).is_empty());
    assert!(app.0.join("out.plan").is_file());
    for name in [BUNDLE, MANIFEST] {
        assert!(!app.0.join(name).exists());
    }
}

#[test]
fn typescript_declared_grant_and_publication_are_checked_through_the_cli() {
    use sha2::{Digest, Sha256};

    if std::env::var_os("EXACT_TS_TOOLS_DIR").is_none() {
        eprintln!("SKIP: set EXACT_TS_TOOLS_DIR to the native TypeScript tool pack");
        return;
    }
    let app = App::new("typescript-publication");
    app.write(
        "app.contract",
        include_str!("../../../../apps/web-fixture/data/app.contract"),
    );
    let source =
        "export function countLetters(text: string): number { return Date.now() + text.length; }\n";
    app.write("app.ts", source);
    let refused = diagnostics(&app.run(BUILD), 1);
    assert_eq!(refused[0]["id"], "contract-ts-admission");
    assert!(refused[0]["message"].as_str().unwrap().contains("Date.now"));
    assert!(!app.0.join("out.plan").exists());

    app.write(
        "app.ts",
        &format!("export const grants = 'clock';\n{source}"),
    );
    assert!(diagnostics(&app.run(BUILD), 0).is_empty());
    let read = |file| fs::read(app.0.join(file)).unwrap();
    let files = ["out.plan", BUNDLE, MANIFEST, "app.ibc", TS_MAP];
    let before = files.map(read);
    let map: serde_json::Value = serde_json::from_slice(&before[4]).unwrap();
    assert_eq!(map["version"], 3);
    assert_eq!(map["sources"], serde_json::json!(["app.ts"]));
    assert!(map.get("sourcesContent").is_none());
    assert!(!map["mappings"].as_str().unwrap().is_empty());
    let manifest: serde_json::Value = serde_json::from_slice(&before[2]).unwrap();
    for (field, bytes) in [
        ("bundle_sha256", &before[1]),
        ("bytecode_sha256", &before[3]),
        ("source_map_sha256", &before[4]),
    ] {
        assert_eq!(manifest[field], format!("{:x}", Sha256::digest(bytes)));
    }

    app.write(
        "app.ts",
        "export function countLetters(text: number) { return text; }\n",
    );
    let refused = diagnostics(&app.run(BUILD), 1);
    assert_eq!(refused[0]["id"], "contract-ts-typecheck");
    assert_eq!(refused[0]["file"], "./app.ts");
    assert_eq!(refused[0]["line"], 1);
    assert_eq!(refused[0]["col"], 17);
    assert_eq!(files.map(read), before);

    app.write(
        "app.ts",
        "export function countLetters(text: string) { return text.length + 2; }\n",
    );
    let map = app.0.join(MAP);
    fs::rename(&map, app.0.join("previous-map.json")).unwrap();
    fs::create_dir(&map).unwrap();
    let refused = diagnostics(&app.run(BUILD), 1);
    assert_eq!(refused[0]["id"], "contract-output-write");
    assert_eq!(refused[0]["file"], MAP);
    assert_eq!(files.map(read), before);
    assert!(map.is_dir());

    fs::remove_dir(&map).unwrap();
    assert!(diagnostics(&app.run(BUILD), 0).is_empty());
    assert_ne!(read(BUNDLE), before[1]);
    assert!(map.is_file());
    let product = ["out.plan", BUNDLE, "app.ibc"];
    let mapped = product.map(read);
    assert!(diagnostics(&app.run(PLAIN), 0).is_empty());
    assert_eq!(product.map(read), mapped);
    assert!(!app.0.join(TS_MAP).exists());
    let plain: serde_json::Value = serde_json::from_slice(&read(MANIFEST)).unwrap();
    assert!(plain.get("source_map_sha256").is_none());
}

#[test]
fn a_missing_standard_module_has_a_named_refusal_and_a_fix() {
    let app = App::new("standard-unavailable");
    app.write(
        "app.contract",
        "use Missing from \"@exact/nonexistent\"\ncomponent App\n  view\n    text \"hello\"\n",
    );
    // A declared dependency must not suggest installing an absent standard module.
    for declared in [false, true] {
        if declared {
            app.write(
                "package.json",
                r#"{"dependencies":{"@exact/nonexistent":"workspace:*"}}"#,
            );
        }
        let errors = diagnostics(&app.run(&["app.contract", "--json", "-o", "out.plan"]), 1);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0]["id"], "contract-use-standard-unavailable");
        let message = errors[0]["message"].as_str().unwrap();
        assert!(
            message.contains("standard module `@exact/nonexistent` is not available in this tree"),
            "{message}"
        );
        assert!(message.contains("remove its import and uses"), "{message}");
        assert!(!app.0.join("out.plan").exists());
    }
}

#[cfg(unix)]
fn install_driver(app: &App) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let tools = app.0.join("tools");
    let driver = tools.join("bin/exact-ts-build");
    fs::create_dir_all(driver.parent().unwrap()).unwrap();
    // Mock driver emits [bundle_mjs, manifest_json, hex("IBC0\x02\x00ok")].
    fs::write(
        &driver,
        "#!/bin/sh\ncat >/dev/null\nprintf '{\"Ok\":[\"export { countLetters };\\\\n\",\"{}\",\"4942433002006f6b\"]}'\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&driver).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&driver, perms).unwrap();
    tools
}

#[cfg(unix)]
#[test]
fn stateless_fetch_grant_warns_on_check_and_build() {
    let app = App::new("stateless-fetch");
    let tools = install_driver(&app);
    app.write(
        "app.contract",
        include_str!("../../../../apps/web-fixture/data/app.contract"),
    );
    app.write(
        "app.ts",
        r#"// net.fetch in a comment is not a grant.
export const grants = "clock\nnet.fetch https://api.example.test";
export function countLetters(text: string) { return text.length; }
"#,
    );
    for verb in ["check", "build"] {
        let run = |json: bool| {
            let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_contract"));
            cmd.args([verb, "app.contract"]).current_dir(&app.0);
            if verb == "build" {
                cmd.args(["--target", "ios", "-o", "out.plan"])
                    .env("EXACT_TS_TOOLS_DIR", &tools);
            }
            if json {
                cmd.arg("--json");
            }
            let output = cmd.output().unwrap();
            assert!(output.status.success(), "{output:?}");
            output
        };
        let output = run(true);
        assert!(output.stderr.is_empty());
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let warnings = report
            .get("diagnostics")
            .unwrap_or(&report)
            .as_array()
            .unwrap();
        assert_eq!(warnings.len(), 1, "{verb}: {report}");
        let w = &warnings[0];
        assert_eq!(w["id"], "grant-stateless-fetch");
        assert_eq!(w["severity"], "warning");
        assert!(w["file"].as_str().unwrap().ends_with("app.ts"));
        assert_eq!(w["line"], 2);
        let message = w["message"].as_str().unwrap();
        for phrase in ["net.fetch", "no effect", "stateless", "declare", "source"] {
            assert!(message.contains(phrase), "{message}");
        }
        let human = String::from_utf8(run(false).stderr).unwrap();
        assert_eq!(human.matches(message).count(), 1, "{human}");
    }
    assert!(app.0.join("app.ibc").is_file());
}

#[cfg(unix)]
#[test]
fn typescript_driver_publishes_and_rolls_back_app_ibc_atomically() {
    let app = App::new("typescript-ibc-publication");
    app.write(
        "app.contract",
        include_str!("../../../../apps/web-fixture/data/app.contract"),
    );
    app.write(
        "app.ts",
        "export function countLetters(text: string): number { return text.length; }\n",
    );
    let tools = install_driver(&app);
    let driver = tools.join("bin/exact-ts-build");

    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_contract"))
            .arg("build")
            .args(args)
            .env("EXACT_TS_TOOLS_DIR", &tools)
            .current_dir(&app.0)
            .output()
            .unwrap()
    };

    // older drivers can build without a map but must not silently omit one.
    assert!(diagnostics(&run(PLAIN), 0).is_empty());
    let missing = diagnostics(&run(BUILD), 1);
    assert_eq!(missing[0]["id"], "contract-ts-driver");
    assert!(missing[0]["message"]
        .as_str()
        .unwrap()
        .contains("source map"));
    assert_eq!(fs::read(app.0.join("app.ibc")).unwrap(), b"IBC0\x02\x00ok");

    use sha2::{Digest, Sha256};
    let bundle = "export { countLetters };\n";
    let map = r#"{"version":3,"sources":["app.ts"],"names":[],"mappings":"AAAA"}"#;
    let respond = |payload: &str, expected_map: &str| {
        let manifest = serde_json::json!({
            "bundle_sha256": format!("{:x}", Sha256::digest(bundle)),
            "bytecode_sha256": format!("{:x}", Sha256::digest(b"IBC0\x02\x00no")),
            "source_map_sha256": format!("{:x}", Sha256::digest(expected_map)),
        });
        let result = serde_json::json!({"Ok": [
            bundle, manifest.to_string(), "4942433002006e6f", payload
        ]});
        fs::write(
            &driver,
            format!("#!/bin/sh\ncat >/dev/null\nprintf '%s' '{result}'\n"),
        )
        .unwrap();
    };
    let embedded = map.replace(
        "\"sources\":",
        "\"sourcesContent\":[\"private\"],\"sources\":",
    );
    app.write(TS_MAP, "previous");
    for (payload, expected) in [
        ("not-a-map", "not-a-map"),
        (map, "different"),
        (&embedded, &embedded),
    ] {
        respond(payload, expected);
        let bad = diagnostics(&run(BUILD), 1);
        assert_eq!(bad[0]["id"], "contract-ts-driver");
        assert_eq!(fs::read(app.0.join(TS_MAP)).unwrap(), b"previous");
        assert_eq!(fs::read(app.0.join("app.ibc")).unwrap(), b"IBC0\x02\x00ok");
    }
    fs::remove_file(app.0.join(TS_MAP)).unwrap();
    respond(map, map);
    for name in [MAP, TS_MAP] {
        let map = app.0.join(name);
        fs::create_dir(&map).unwrap();
        let refused = diagnostics(&run(BUILD), 1);
        assert_eq!(refused[0]["id"], "contract-output-write");
        assert_eq!(fs::read(app.0.join("app.ibc")).unwrap(), b"IBC0\x02\x00ok");
        fs::remove_dir(&map).unwrap();
    }

    // Seed: a stale cached ts-tools driver emitting IBC v1 is refused before publication.
    fs::write(
        &driver,
        "#!/bin/sh\ncat >/dev/null\nprintf '{\"Ok\":[\"export { countLetters };\\\\n\",\"{}\",\"4942433001006f6b\"]}'\n",
    )
    .unwrap();
    let stale = diagnostics(&run(BUILD), 1);
    assert_eq!(stale[0]["id"], "contract-ts-driver");
    let msg = stale[0]["message"].as_str().unwrap_or("");
    assert!(
        msg.contains("IBC v1")
            && msg.contains("IBC v2")
            && msg.contains("EXACT_TS_TOOLS_DIR")
            && msg.contains("bin/exact-ts-build"),
        "{msg}"
    );
    assert_eq!(fs::read(app.0.join("app.ibc")).unwrap(), b"IBC0\x02\x00ok");
}
