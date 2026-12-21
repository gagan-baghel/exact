use exact_static_web as web;
use std::path::PathBuf;

fn build(args: &[String], json: bool) -> Result<exact_op::Envelope, String> {
    let options = parse(args)?;
    let revision = exact_cli::build_why::revision()?;
    let recording = web::build_record::Recording {
        toolchain: &revision,
        previous: options.previous.as_deref(),
        app_source_maps: options.app_source_maps,
    };
    let recording = Some(&recording);
    Ok(if let Some(embed) = &options.embed {
        web::build_recorded_embed(&options.build, embed, recording)
    } else if options.agent_manifest {
        web::build_recorded_with_agent_manifest(&options.build, recording)
    } else {
        let publish = if options.test_hooks {
            web::build_recorded_with_test_hooks
        } else {
            web::build_recorded_with_measure
        };
        let measure = if json {
            web::Measure::ExactBrotli
        } else {
            web::Measure::RawOnly
        };
        publish(&options.build, recording, measure)
    })
}

pub fn main() {
    let given: Result<Vec<String>, _> = std::env::args_os()
        .skip(2)
        .map(|s| s.into_string())
        .collect();
    let args = given.as_deref().unwrap_or_default();
    let json = args.iter().any(|s| s == "--json");
    let mut envelope = match &given {
        Ok(args) => build(args, json).unwrap_or_else(|message| {
            let maps = !json && args.iter().any(|arg| arg == "--map");
            web::build_usage(message, maps)
        }),
        Err(_) => web::usage("Arguments must be UTF-8"),
    };
    if !args.iter().any(|s| s == "--closure") {
        if let Some(obj) = envelope.result.as_object_mut() {
            obj.remove("closure");
        }
    }
    envelope.receipt.argv = given.unwrap_or_default();
    let output = if json {
        serde_json::to_string(&envelope).expect("An operation envelope serializes")
    } else {
        let mut text = format!("{}: {}", envelope.verdict.word(), envelope.text);
        for finding in &envelope.findings {
            text.push_str(&format!("\n{}", exact_diag::render(finding)));
        }
        text
    };
    use std::io::Write;
    if let Err(error) = writeln!(std::io::stdout().lock(), "{output}") {
        eprintln!("Cannot write the build result: {error}");
        std::process::exit(3);
    }
    std::process::exit(envelope.exit_code);
}

pub(super) struct Options {
    build: exact_static_web::Build,
    previous: Option<PathBuf>,
    app_source_maps: bool,
    agent_manifest: bool,
    test_hooks: bool,
    embed: Option<exact_static_web::EmbedBuild>,
}

pub(super) fn parse(args: &[String]) -> Result<Options, String> {
    if args.first().map(String::as_str) != Some("build") {
        return Err("Expected build APP --out DIRECTORY".into());
    }
    let app = args
        .get(1)
        .filter(|s| !s.starts_with('-'))
        .ok_or("Expected an app directory")?;
    let mut flags = std::collections::BTreeSet::new();
    let mut values = std::collections::BTreeMap::new();
    let mut args = args[2..].iter().map(String::as_str);
    while let Some(flag) = args.next() {
        match flag {
            "--dev" | "--json" | "--closure" | "--map" | "--agent-manifest" | "--test-hooks"
            | "--embed"
                if flags.insert(flag) => {}
            "--out" | "--fragment" | "--previous" | "--history" | "--element" => {
                let value = args
                    .next()
                    .filter(|s| !s.starts_with('-'))
                    .ok_or_else(|| format!("{flag} needs a value"))?;
                if values.insert(flag, value).is_some() {
                    return Err(format!("{flag} is repeated"));
                }
            }
            _ => return Err(format!("Unexpected argument {flag}")),
        }
    }
    let development = flags.contains("--dev");
    let test_hooks = flags.contains("--test-hooks");
    let agent_manifest = flags.contains("--agent-manifest");
    let embed_flag = flags.contains("--embed");
    let fragment = values.get("--fragment").copied().map(str::to_owned);
    let element = values.get("--element").copied().map(str::to_owned);
    let app_source_maps = flags.contains("--map");
    if app_source_maps && !flags.contains("--json") {
        return Err("--map needs --json to return private TypeScript maps".into());
    }
    if test_hooks && !development {
        return Err("--test-hooks needs --dev".into());
    }
    if test_hooks && (agent_manifest || embed_flag || fragment.is_some()) {
        return Err(
            "--test-hooks cannot be combined with --agent-manifest, --embed or --fragment".into(),
        );
    }
    if agent_manifest && fragment.is_some() {
        return Err("--agent-manifest cannot be combined with --fragment".into());
    }
    if embed_flag && fragment.is_some() {
        return Err("--embed cannot be combined with --fragment".into());
    }
    if embed_flag && agent_manifest {
        return Err("--embed cannot be combined with --agent-manifest".into());
    }
    if element.is_some() && !embed_flag {
        return Err("--element requires --embed".into());
    }
    use web::route_embed::HistoryMode;
    let history_mode = match values.get("--history").copied() {
        None | Some("memory") if embed_flag => HistoryMode::Memory,
        None | Some("document") => HistoryMode::Document,
        Some("hash") if embed_flag => HistoryMode::Hash,
        Some(mode @ ("memory" | "hash")) => {
            return Err(format!("--history {mode} requires --embed"));
        }
        Some(other) => {
            return Err(format!(
                "Unknown --history mode {other:?}; expected document, memory, or hash"
            ));
        }
    };
    let embed = embed_flag.then_some(exact_static_web::EmbedBuild {
        history: history_mode,
        custom_element: element,
    });
    Ok(Options {
        build: exact_static_web::Build {
            app: PathBuf::from(app),
            out: PathBuf::from(values.get("--out").ok_or("Expected --out DIRECTORY")?),
            development,
            fragment,
        },
        previous: values.get("--previous").map(PathBuf::from),
        app_source_maps,
        agent_manifest,
        test_hooks,
        embed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|v| (*v).to_owned()).collect()
    }

    #[test]
    fn private_maps_require_a_json_build_result() {
        assert!(flags(&["--map"]).is_err());
        assert!(flags(&["--json", "--map"]).unwrap().app_source_maps);
        assert!(flags(&["--json", "--map", "--map"]).is_err());
    }

    #[test]
    fn text_build_skips_compressed_sizes() {
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("site");
        let app = concat!(env!("CARGO_MANIFEST_DIR"), "/../apps/hello");
        let result = build(&s(&["build", app, "--out", out.to_str().unwrap()]), false).unwrap();
        assert_eq!(result.exit_code, 0);
        let file = result.result["files"][0].as_object().unwrap();
        assert!(!file.contains_key("brotli"));
    }

    #[test]
    fn test_hooks_keep_the_build_record_and_json_measurements() {
        let temp = tempfile::tempdir().unwrap();
        let publish = |name: &str, previous: Option<&str>| {
            let out = temp.path().join(name);
            let mut args = s(&[
                "build",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../apps/hello"),
                "--out",
                out.to_str().unwrap(),
                "--dev",
                "--test-hooks",
                "--json",
            ]);
            if let Some(previous) = previous {
                args.extend(s(&[
                    "--previous",
                    temp.path().join(previous).to_str().unwrap(),
                ]));
            }
            build(&args, true).unwrap()
        };
        let refused = publish("refused", Some("missing"));
        assert_ne!(refused.exit_code, 0);
        assert!(!temp.path().join("refused").exists());
        let first = publish("first", None);
        assert_eq!(first.exit_code, 0);
        assert!(first.result["files"][0]["brotli"].is_number());
        assert_eq!(publish("second", Some("first")).exit_code, 0);
    }

    fn flags(extra: &[&str]) -> Result<Options, String> {
        parse(&s(&[&["build", "app", "--out", "dist"], extra].concat()))
    }

    #[test]
    fn embed_history_and_element_cli_flags_validate_cleanly_1212_002() {
        use web::route_embed::HistoryMode;
        let embed = |args: &[&str]| flags(args).unwrap().embed.unwrap();
        let mem = embed(&["--embed"]);
        assert_eq!(mem.history, HistoryMode::Memory);
        assert_eq!(mem.custom_element, None);
        let hash = embed(&["--embed", "--history", "hash", "--element", "x-notes"]);
        assert_eq!(hash.history, HistoryMode::Hash);
        assert_eq!(hash.custom_element.as_deref(), Some("x-notes"));
        assert!(flags(&["--history", "memory"]).is_err());
        assert!(flags(&["--embed", "--fragment", "root"]).is_err());
        assert!(flags(&["--embed", "--agent-manifest"]).is_err());
        assert!(flags(&["--json", "--closure"]).is_ok());
        assert!(flags(&["--element", "x-notes"]).is_err());
    }

    #[test]
    fn test_hooks_require_a_standalone_development_build() {
        assert!(flags(&["--dev", "--test-hooks"]).is_ok_and(|o| o.test_hooks));
        assert!(flags(&["--test-hooks"]).is_err());
        assert!(flags(&["--dev", "--test-hooks", "--fragment", "left"]).is_err());
        for flag in ["--agent-manifest", "--embed", "--test-hooks"] {
            assert!(flags(&["--dev", "--test-hooks", flag]).is_err());
        }
    }
}
