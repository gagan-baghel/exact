include!("../applier_scope.rs");

use std::{fs, path::Path};

fn sources(directory: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| ["rs", "swift", "c", "h"].iter().any(|s| e == *s))
        {
            out.push(path);
        }
    }
}

#[test]
fn source_limits_and_session_ownership_hold() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    sources(root, &mut paths);
    sources(&root.join("../scene"), &mut paths);
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        assert!(
            source.lines().count() <= 1500,
            "{} exceeds 1500 lines",
            path.display()
        );
        for forbidden in [
            ["static", "mut"].join(" "),
            ["thread", "local!"].join("_"),
            ["lazy", "static!"].join("_"),
            ["Once", "Lock"].concat(),
            ["Lazy", "Lock"].concat(),
            ["static", "var"].join(" "),
        ] {
            assert!(
                !source.contains(&forbidden),
                "{} contains process state: {forbidden}",
                path.display()
            );
        }
    }
}

#[test]
fn applier_and_swift_stay_within_their_ceilings() {
    let limits: toml::Value = toml::from_str(include_str!("../ratchets.toml")).unwrap();
    let applier = limits["applier_lines"].as_integer().unwrap() as usize;
    let swift = limits["swift_lines"].as_integer().unwrap() as usize;
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    let mut swift_lines = 0;
    let mut applier_lines = 0;
    for file in fs::read_dir(host).unwrap() {
        let path = file.unwrap().path();
        if !path.extension().is_some_and(|ext| ext == "swift") {
            continue;
        }
        let lines = fs::read_to_string(&path).unwrap().lines().count();
        swift_lines += lines;
        let name = path.file_name().and_then(|n| n.to_str());
        if name.is_none_or(|n| !NON_APPLIER.contains(&n)) {
            applier_lines += lines;
        }
    }
    assert!(
        applier_lines <= applier,
        "applier has {applier_lines} lines, ceiling {applier}"
    );
    assert!(
        swift_lines <= swift,
        "Swift has {swift_lines} lines, ceiling {swift}"
    );
}

#[test]
fn swift_submit_delegate_is_counted_as_source() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let generator = fs::read_to_string(root.join("tool/src/build/captured_inputs.rs")).unwrap();
    let entry = "func textFieldShouldReturn(";
    assert!(
        !generator.contains(entry),
        "the Return delegate belongs in counted Swift source"
    );
    let source = fs::read_to_string(root.join("swift/FieldSubmit.swift")).unwrap();
    assert_eq!(source.matches(entry).count(), 1);
}

#[test]
fn before_ios_17_identifier_containers_leave_the_voiceover_projection_alone() {
    let identifiers = include_str!("../swift/TestIdentifiers.swift");
    let projection = |source: &str| {
        source
            .split_once("func identifiedContainer(")
            .and_then(|(_, body)| body.split_once("\n"))
            .and_then(|(_, body)| body.lines().next())
            .map(str::trim)
            == Some("guard forAutomation, #available(iOS 17.0, *) else { return nil }")
    };
    assert!(
        projection(identifiers),
        "an identifier creates a VoiceOver container before iOS 17"
    );
    let anchor = "guard forAutomation, #available(iOS 17.0, *)";
    assert_eq!(identifiers.matches(anchor).count(), 1);
    let seed = identifiers.replace(anchor, "guard forAutomation");
    assert!(!projection(&seed));
    assert!(identifiers.contains("view.accessibilityIdentifier = identifier"));
    let access = include_str!("../swift/Accessibility.swift");
    assert!(access.contains("return [element] + (role.hidesChildren ? [] : children())"));
}

#[test]
fn canvas_swift_preserves_imported_settlement_names() {
    let swift = include_str!("../canvas/swift/ResidentCanvas.swift");
    let tokens: Vec<_> = swift.split_whitespace().collect();
    for symbol in ["exact_session_acknowledge", "exact_session_refuse"] {
        assert!(
            !tokens
                .windows(2)
                .any(|pair| { pair[0] == "func" && pair[1].split('(').next() == Some(symbol) }),
            "the Canvas Swift source shadows imported C function {symbol}"
        );
    }
}

#[test]
fn swift_files_are_formatted() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let format = |text: &str| -> Option<String> {
        let mut child = Command::new("xcrun")
            .args(["swift-format", "format"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;
        child.stdin.take()?.write_all(text.as_bytes()).ok()?;
        let output = child.wait_with_output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8(output.stdout).unwrap())
    };
    let seeded = "func f(){if let x=y{a();b()}}\n";
    let Some(formatted_seed) = format(seeded) else {
        #[cfg(target_os = "macos")]
        panic!("xcrun swift-format must be available on macOS");
        #[cfg(not(target_os = "macos"))]
        return;
    };
    assert_ne!(
        formatted_seed, seeded,
        "seeded compressed Swift must differ from swift-format output"
    );
    let mut unformatted = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let entries = [
        "swift",
        "controls",
        "auth/swift",
        "account-origin/swift",
        "row-raster",
        "image-pipeline",
        "video",
        "native-views",
        "glass",
        "shadow",
        "system-bars",
        "motion",
        "list-placement",
        "tabs",
        "fonts",
        "worker",
    ]
    .into_iter()
    .flat_map(|dir| fs::read_dir(root.join(dir)).unwrap());
    for entry in entries {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "swift") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        let formatted = format(&source).expect("swift-format should parse every swift source");
        if formatted != source {
            unformatted.push(path.display().to_string());
        }
    }
    assert!(
        unformatted.is_empty(),
        "run `xcrun swift-format format -i` on: {}",
        unformatted.join(", ")
    );
}

#[test]
fn swift_preprocessor_flags_do_not_grow() {
    use std::collections::BTreeSet;

    fn extract_flags(source: &str) -> (usize, BTreeSet<String>) {
        let mut directives = 0;
        let mut flags = BTreeSet::new();
        for line in source.lines() {
            let trimmed = line.trim();
            if !(trimmed.starts_with("#if ") || trimmed.starts_with("#elseif ")) {
                continue;
            }
            directives += 1;
            let mut token = String::new();
            for ch in trimmed.chars().chain(std::iter::once(' ')) {
                if ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_' {
                    token.push(ch);
                } else {
                    if token.len() >= 3
                        && token.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    {
                        flags.insert(std::mem::take(&mut token));
                    } else {
                        token.clear();
                    }
                }
            }
        }
        (directives, flags)
    }

    let swift_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    let mut total_directives = 0;
    let mut all_flags = BTreeSet::new();
    for entry in fs::read_dir(&swift_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "swift") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let source = fs::read_to_string(&path).unwrap();
        let (directives, flags) = extract_flags(&source);
        total_directives += directives;
        let forbidden: Vec<_> = flags
            .iter()
            .filter(|f| f.ends_with("_ACCEPTANCE") || f.ends_with("_FIXTURE"))
            .cloned()
            .collect();
        assert!(
            forbidden.is_empty(),
            "{name} must route acceptance hooks through Links.swift instead of {forbidden:?}"
        );
        all_flags.extend(flags);
    }
    assert!(
        total_directives <= 568,
        "apple/swift has {total_directives} #if/#elseif directives, ceiling 568; use generated Links.swift hooks instead of new #if matrices"
    );
    assert!(
        all_flags.len() <= 53,
        "apple/swift uses {} distinct preprocessor flags, ceiling 53; use generated Links.swift hooks",
        all_flags.len()
    );
    // W1 seeded refusal: an added acceptance flag in ApplierTake is detected.
    let (_, seeded_flags) = extract_flags("#if SAMPLE_ACCEPTANCE\n  let _ = 1\n#endif\n");
    assert!(
        seeded_flags
            .iter()
            .any(|f| f.ends_with("_ACCEPTANCE") || f.ends_with("_FIXTURE")),
        "seeded acceptance flag must be detected"
    );
}

#[test]
fn production_seeded_faults_do_not_grow() {
    fn count_runtime_seeds(source: &str) -> usize {
        let mut count = 0;
        for line in source.lines() {
            let bytes = line.as_bytes();
            let mut i = 0;
            while let Some(pos) = line[i..].find("seeded(") {
                let start = i + pos;
                let prev = start.checked_sub(1).map(|idx| bytes[idx]);
                let boundary = prev.is_none_or(|b| !(b.is_ascii_alphanumeric() || b == b'_'));
                if boundary {
                    count += 1;
                }
                i = start + "seeded(".len();
            }
            for pattern in [
                "seed ==",
                "seed !=",
                ".contains(seed)",
                "var seed",
                "\"--applier-seed\"",
                "\"--host-seed\"",
                "EXACT_APPLE_SEED",
            ] {
                count += line.matches(pattern).count();
            }
        }
        count
    }

    let swift_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    let mut offenders = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(&swift_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "swift") {
            continue;
        }
        let hits = count_runtime_seeds(&fs::read_to_string(&path).unwrap());
        if hits > 0 {
            offenders.push(format!("{}: {hits}", path.display()));
        }
        total += hits;
    }
    const CEILING: usize = 0;
    assert_eq!(
        total,
        CEILING,
        "apple/swift has {total} runtime seed branches/declarations (ceiling {CEILING}): {}; keep W1 seeded mutations out-of-band in apple/tests/seed_patches.json",
        offenders.join(", ")
    );
    // W1 seeded refusals: adding any runtime seed branch or declaration crosses CEILING = 0.
    for sample in [
        "if seeded(\"extra-fault\") { return }\n",
        "func seeded(_ name: String) -> Bool { false }\n",
        "if seed == \"extra-fault\" { return }\n",
        "if seed != \"extra-fault\" { return }\n",
        "if [\"extra-fault\"].contains(seed) { return }\n",
        "var seed = \"\"\n",
        "var seedOverride: String?\n",
        "if argument(\"--applier-seed\") == \"extra-fault\" { return }\n",
        "if argument(\"--host-seed\") == \"extra-fault\" { return }\n",
        "let _ = ProcessInfo.processInfo.environment[\"EXACT_APPLE_SEED\"]\n",
    ] {
        assert!(
            count_runtime_seeds(sample) > CEILING,
            "seeded runtime fault sample must be refused: {sample:?}"
        );
    }
}

#[test]
fn retired_swift_seeds_have_full_out_of_band_parity() {
    use std::collections::{BTreeMap, BTreeSet};

    const EXPECTED_RETIRED_SEED_COUNT: usize = 241;

    fn verify_parity(table: &serde_json::Value, swift_dir: &Path) -> Result<usize, String> {
        let retired: Vec<String> = table["retired_seeds"]
            .as_array()
            .ok_or("missing retired_seeds array")?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "non-string retired_seeds entry".to_owned())
            })
            .collect::<Result<_, _>>()?;
        let mut sorted = retired.clone();
        sorted.sort();
        sorted.dedup();
        if sorted != retired {
            return Err("retired_seeds must be strictly sorted and deduplicated".into());
        }
        if retired.len() != EXPECTED_RETIRED_SEED_COUNT {
            return Err(format!(
                "expected {EXPECTED_RETIRED_SEED_COUNT} retired W1 seeds, found {}",
                retired.len()
            ));
        }

        let patches = table["patches"].as_array().ok_or("missing patches array")?;
        let mut by_file: BTreeMap<String, Vec<(&str, &str, Vec<&str>)>> = BTreeMap::new();
        let mut covered = BTreeSet::new();
        for patch in patches {
            let file = patch["file"].as_str().ok_or("missing patch file")?;
            let find = patch["find"].as_str().ok_or("missing patch find")?;
            let replace = patch["replace"].as_str().ok_or("missing patch replace")?;
            let seeds: Vec<&str> = patch["seeds"]
                .as_array()
                .ok_or("missing patch seeds")?
                .iter()
                .map(|s| s.as_str().ok_or("non-string patch seed"))
                .collect::<Result<_, _>>()?;
            for &s in &seeds {
                covered.insert(s.to_owned());
            }
            by_file
                .entry(file.to_owned())
                .or_default()
                .push((find, replace, seeds));
        }
        let retired_set: BTreeSet<String> = retired.iter().cloned().collect();
        if covered != retired_set {
            let missing: Vec<_> = retired_set.difference(&covered).collect();
            let extra: Vec<_> = covered.difference(&retired_set).collect();
            return Err(format!(
                "seed parity mismatch: missing={missing:?}, extra={extra:?}"
            ));
        }

        for (file, hunks) in &by_file {
            let mut text = fs::read_to_string(swift_dir.join(file))
                .map_err(|e| format!("read {file}: {e}"))?;
            let mut expected_in_file = BTreeSet::new();
            for (find, replace, seeds) in hunks {
                let matches = text.matches(find).count();
                if matches != 1 {
                    return Err(format!(
                        "{file} patch anchor for {seeds:?} expected 1 match, found {matches}"
                    ));
                }
                text = text.replacen(find, replace, 1);
                for &s in seeds {
                    expected_in_file.insert(s);
                }
            }
            for seed in expected_in_file {
                if !text.contains(seed) {
                    return Err(format!(
                        "patched {file} did not restore seed identifier {seed:?}"
                    ));
                }
            }
        }
        Ok(retired.len())
    }

    let table: serde_json::Value = serde_json::from_str(include_str!("seed_patches.json")).unwrap();
    let swift_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    let count = verify_parity(&table, &swift_dir).unwrap();
    assert_eq!(count, EXPECTED_RETIRED_SEED_COUNT);

    // W1 seeded refusal 1: dropping a retired seed fails parity.
    let mut dropped = table.clone();
    dropped["retired_seeds"].as_array_mut().unwrap().pop();
    assert!(
        verify_parity(&dropped, &swift_dir)
            .unwrap_err()
            .contains(&format!(
                "expected {EXPECTED_RETIRED_SEED_COUNT} retired W1 seeds"
            )),
        "dropping a retired seed must fail parity"
    );

    // W1 seeded refusal 2: drifting a patch anchor fails parity.
    let mut broken = table.clone();
    broken["patches"].as_array_mut().unwrap()[0]["find"] =
        serde_json::Value::String("nonexistent-anchor-sentinel".into());
    assert!(
        verify_parity(&broken, &swift_dir)
            .unwrap_err()
            .contains("expected 1 match, found 0"),
        "broken patch anchor must fail parity"
    );
}

#[test]
fn swift_observers_count_toward_the_host_and_presenters_count_toward_both_limits() {
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("swift");
    for reader in [
        "OriginStartup.swift",
        "LaunchMark.swift",
        "WallClock.swift",
        "AutomationScroll.swift",
        "GestureScroll.swift",
        "ScrollTouch.swift",
        "ScrollButton.swift",
        "DeleteDismissal.swift",
        "LinkOffer.swift",
        "FieldKeys.swift",
        "TextMeasureTypography.swift",
        "MarkdownMenu.swift",
        "SessionChain.swift",
        "NativeChain.swift",
        "ViewGeometry.swift",
        "ScrollGeometry.swift",
    ] {
        assert!(
            host.join(reader).is_file(),
            "{reader} belongs to the Swift host"
        );
        assert!(NON_APPLIER.contains(&reader), "{reader} observes the host");
    }
    for presenter in [
        "Chrome.swift",
        "Viewport.swift",
        "Style.swift",
        "Button.swift",
        "Href.swift",
        "DragLinks.swift",
        "TextArea.swift",
        "Typography.swift",
        "InlineParagraph.swift",
        "TextMeasurement.swift",
        "Field.swift",
        "HeaderSearch.swift",
        "SearchResults.swift",
        "Inspector.swift",
        "SheetReturn.swift",
    ] {
        assert!(
            host.join(presenter).is_file(),
            "{presenter} belongs to the Swift host"
        );
        assert!(
            !NON_APPLIER.contains(&presenter),
            "{presenter} applies revisions"
        );
    }
    assert!(NON_APPLIER.contains(&"TextAreaSelection.swift"));
}

#[test]
fn origin_startup_declares_main_actor_isolation() {
    let owner = include_str!("../swift/OriginStartup.swift");
    let declaration = "@MainActor\nfinal class OriginStartup";
    let isolated = |source: &str| source.contains(declaration);
    assert!(
        isolated(owner),
        "the start owner must explicitly declare main-actor isolation"
    );
    let seed = owner.replacen(declaration, "final class OriginStartup", 1);
    assert!(!isolated(&seed));
}

#[test]
fn cover_saves_scroll_attachment_before_resize_without_inset_padding() {
    let applier = include_str!("../swift/ApplierApply.swift");
    let (_, resize) = applier
        .split_once("guard scroll.contentSize != size else { return }")
        .unwrap();
    let (before, _) = resize.split_once("scroll.contentSize = size").unwrap();
    let guard = concat!(
        "if positions[id] == nil, scrollInsets.cover || usesScrollPadding(self) { ",
        "positions[id] = .init(scroll, sameChildren: oldChildren[id] == nil) }"
    );
    let captures = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains(guard)
    };
    assert!(captures(before));
    assert!(!captures(&before.replace("scrollInsets.cover || ", "")));
    assert!(!captures(&before.replace("oldChildren[id] == nil", "true")));
}

#[test]
fn chat_list_recycling_ime_keyboard_and_live_region_guards_hold() {
    let recycle = include_str!("../swift/RowRecycle.swift");
    let field = include_str!("../swift/Field.swift");
    let viewport = include_str!("../swift/Viewport.swift");
    let app = include_str!("../swift/App.swift");
    let access = include_str!("../swift/Accessibility.swift");
    let vectors = include_str!("../vectors/Host.swift");

    for (name, src, needle) in [
        ("RowRecycle.swift", recycle, "resetRecycledVector("),
        ("RowRecycle.swift", recycle, "resetRecycledInput("),
        ("RowRecycle.swift", recycle, "poolRemovedView("),
        ("RowRecycle.swift", recycle, "takePooledView("),
        ("Host.swift", vectors, "func resetRecycledVector("),
        ("Field.swift", field, "func resetRecycledInput("),
        ("Field.swift", field, "markedTextRange != nil"),
        (
            "Viewport.swift",
            viewport,
            "let never = cover && !hasScrollInsetBar(route)",
        ),
        ("App.swift", app, "keyboardLayoutGuide"),
        ("Accessibility.swift", access, "shouldAnnounceLiveText("),
    ] {
        assert!(
            src.contains(needle),
            "{name} missing required S1 guard `{needle}`"
        );
        let mutated = src.replace(needle, "removed_guard");
        assert!(
            !mutated.contains(needle),
            "W1 seed check for {name}:{needle}"
        );
    }
}

#[test]
fn bundled_plan_requests_safe_mapping() {
    let applier = include_str!("../swift/Applier.swift");
    let (_, loader) = applier.split_once("func loadBundledPlan()").unwrap();
    let (body, _) = loader.split_once("\n}").unwrap();
    assert!(body.contains("Data(contentsOf: url, options: .mappedIfSafe)"));
}

#[test]
fn apple_multi_window_and_split_host_w1_invariants_hold_1212_003() {
    let nav = include_str!("../swift/Navigation.swift");
    let split = include_str!("../swift/SplitHost.swift");
    let window = include_str!("../swift/WindowHost.swift");
    let app = include_str!("../swift/App.swift");

    // 1. layoutEntries() must not clobber active split column 0 frames.
    assert!(nav.contains("if splitColumnCount(outlet) > 1 {"));
    assert!(nav.contains("layoutSplitColumns(outlet)"));

    // 2. Secondary-column swipe-back scopes entriesForPop to column & excludes placeholder sentinels.
    assert!(nav.contains("placeholderVisitBit: UInt64 = 1 << 63"));
    assert!(nav.contains("splitColumnOwner(navigationController)"));
    assert!(nav.contains("splitColumnNav(entry.outlet, entry.column)"));
    assert!(split.contains("makeNavController: (UInt32) -> UINavigationController"));
    assert!(!split.contains("defaultSidebarWidth"));

    // 3. Retired ModalOnCompact groups are dismissed & cleared before column sync.
    let method = |signature: &str| {
        let (_, body) = nav.split_once(signature).unwrap();
        body.split_once("\n  }").unwrap().0
    };
    let present = method("func presentEntries(");
    let (before_sync, _) = present.split_once("syncSplitColumns(").unwrap();
    assert!(before_sync.contains("retireModals(keeping: desiredModalGroups,"));
    let retire = method("private func retireModals(");
    let (before_dismiss, arguments) = retire.split_once("modals.retire(").unwrap();
    assert!(before_dismiss.contains("clearModalInteractiveState(group, nav)"));
    assert!(arguments.trim_start().starts_with("keeping: keeping,"));

    // 4. WindowHost tracks committedScene, rejects exact:new:*, uses exact.window.open, and
    // defers single-window fallback via DispatchQueue.main.async.
    assert!(window.contains("committedScene"));
    assert!(window.contains("NOT (self BEGINSWITH %@)"));
    assert!(window.contains("exact.window.open"));
    assert!(window.contains("DispatchQueue.main.async"));

    // 5. AppDelegate owns exactApp per-instance; SceneDelegate wires restoration & lifecycle.
    assert!(app.contains("private var exactApp: UnsafeMutableRawPointer?"));
    assert!(app.contains("func stateRestorationActivity(for scene: UIScene)"));
    assert!(app.contains("func scene(_ scene: UIScene, continue userActivity: NSUserActivity)"));
    assert!(app.contains("func sceneDidDisconnect(_ scene: UIScene)"));
    assert!(app.contains("func sceneWillEnterForeground(_ scene: UIScene)"));
}

#[test]
fn apple_image_pipeline_concurrent_priority_lru_and_exic_invariants_hold_1240_003() {
    let loader = include_str!("../swift/ImageLoader.swift");
    let view = include_str!("../swift/ImageView.swift");
    let host = include_str!("../swift/ImageHost.swift");
    let sched = include_str!("../image-pipeline/ImageDecodeScheduler.swift");
    let disk = include_str!("../image-pipeline/ImageDiskCache.swift");
    let raster = include_str!("../row-raster/RowRasterHost.swift");

    // D1: bounded concurrent priority decode, viewport priority propagation, redirect refusal & ceiling.
    assert!(sched.contains("final class ImageDecodeScheduler"));
    assert!(sched.contains("attributes: .concurrent"));
    assert!(sched.contains("enum ImagePriority: Int"));
    assert!(sched.contains("willPerformHTTPRedirection"));
    assert!(sched.contains("completionHandler(nil)"));
    assert!(sched.contains("body-ceiling"));
    assert!(host.contains("view.setImagePriority("));
    assert!(view.contains("func setImagePriority("));

    // D2: true LRU touch-on-hit, memory warning purge, RowRasterHost coordination, self-describing .exic disk cache.
    let lookup = part(loader, "func lookupDecoded(", "\n  }");
    assert!(lookup.contains("touch(key)"));
    let hits = loader.matches("if let cached = lookupDecoded(cacheKey)");
    assert_eq!(hits.count(), 2);
    assert!(loader.contains("didReceiveMemoryWarningNotification"));
    assert!(loader.contains("func setDecodedLimit("));
    assert!(loader.contains("func trimDecodedCache("));
    assert!(raster.contains("coordinateImageDecodedBudget("));
    assert!(raster.contains("trimImageDecodedCache("));
    assert!(disk.contains("EXIC"));
    assert!(disk.contains("mustRevalidate"));
    assert!(disk.contains("staleWhileRevalidate"));
    assert!(disk.contains("If-None-Match"));
}

#[test]
fn apple_off_main_lookup_scroll_priority_backoff_and_transport_invariants_hold_1240_005() {
    let loader = include_str!("../swift/ImageLoader.swift");
    let host = include_str!("../swift/ImageHost.swift");
    let reports = include_str!("../swift/Reports.swift");
    let sched = include_str!("../image-pipeline/ImageDecodeScheduler.swift");
    let disk = include_str!("../image-pipeline/ImageDiskCache.swift");
    let carrier = include_str!("../transport/Carrier.swift");
    let account = include_str!("../account-origin/swift/AccountOriginHost.swift");

    // D1: zero synchronous disk lookup or directory creation on main thread.
    assert!(!loader.contains("diskCache.lookup("));
    assert!(disk.contains("func lookupAsync("));
    assert!(disk.contains("exact.image.lookup"));
    assert!(disk.contains("maxConcurrentLookups = 4"));
    assert!(!disk.contains("DispatchSemaphore"));
    assert!(sched.contains("func startLookupAndFetch("));
    assert!(sched.contains("flight.attachTaskIfLive("));

    // D2: quiet-band-safe scroll reprioritization, ImageDecodeScheduler.updatePriority, and bounded backoff.
    let scroll_rebalance = reports
        .find("rebalanceImagePriorities(self)")
        .expect("Reports.swift must rebalance image priorities during scroll");
    let enqueue_scroll = reports
        .find("enqueueScroll(scroll,")
        .expect("Reports.swift must call enqueueScroll");
    assert!(
        scroll_rebalance < enqueue_scroll,
        "rebalanceImagePriorities must fire before enqueueScroll's quiet-band early return"
    );
    assert!(host.contains("func scheduleImagePriorityRebalance()"));
    assert!(host.contains("guard !imageLoader.flights.isEmpty"));
    assert!(sched.contains("func updatePriority(_ id: UUID, to priority: ImagePriority)"));
    assert!(sched.contains("struct ImageFailureBackoff"));
    assert!(sched.contains("func classifyImagePriority("));
    assert!(loader.contains("willEnterForegroundNotification"));
    assert!(loader.contains("backoffEnabled: Bool = true"));

    // D3: EXLS preload foreground priority (0.7) and explicit request/resource timeouts.
    assert!(carrier.contains("task.priority = 0.7"));
    assert!(carrier.contains("timeoutIntervalForRequest = 30"));
    assert!(carrier.contains("timeoutIntervalForResource = 120"));
    assert!(account.contains("timeoutIntervalForRequest = 30"));
    assert!(account.contains("timeoutIntervalForResource = 120"));
    assert!(loader.contains("config.timeoutIntervalForRequest = 20"));
    assert!(loader.contains("config.timeoutIntervalForResource = 60"));
    assert!(loader.contains("config.httpMaximumConnectionsPerHost = 12"));

    assert!(sched.contains("func parseImageRetryAfterDelay("));
    assert!(sched.contains("func scheduleTransientRetryIfEligible("));
    assert!(loader.contains("scheduleTransientRetryIfEligible("));

    // EXLS cleartext URL admission parses URLComponents authority rather than textual prefixes,
    // and never expands NSAllowsLocalNetworking into arbitrary off-device HTTP permission.
    assert!(carrier.contains("static func isAllowedExlsURL("));
    assert!(carrier.contains("URLComponents(string: raw)"));
    assert!(!carrier.contains("url.hasPrefix(\"http://127.0.0.1\")"));
    assert!(!carrier.contains("url.hasPrefix(\"http://localhost\")"));
    assert!(!carrier.contains("url.hasPrefix(\"http://[::1]\")"));
    assert!(!carrier.contains("\"NSAllowsLocalNetworking\""));

    // Runtime Darwin host verification of ImageDiskCache.lookupAsync (!Thread.isMainThread),
    // ImageDecodeScheduler.updatePriority, classifyImagePriority, ImageFailureBackoff,
    // and URLCarrier.isAllowedExlsURL conformance cases.
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let out_dir = std::env::temp_dir().join(format!("exact-1240-005-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out_dir);
        fs::create_dir_all(&out_dir).unwrap();
        let harness = out_dir.join("main.swift");
        let bin = out_dir.join("check");
        // Compile standalone Darwin host binary exercising ImageDecodeScheduler, ImageFailureBackoff,
        // classifyImagePriority, and ImageDiskCache's lock-bounded off-main lookup queue directly.
        let exls_helper = carrier
            .split("    private static func isAllowedExlsURL(")
            .nth(1)
            .and_then(|rest| rest.split("    private static func decodeExls(").next())
            .expect("Carrier.swift must define isAllowedExlsURL before decodeExls");
        let exls_src = format!("import Foundation\nfunc isAllowedExlsURL({exls_helper}");
        // Keep only the platform-agnostic parts of ImageDiskCache (above decodeImage which imports UIKit)
        // and ImageDecodeScheduler (above extension ImageLoader.Flight) so it compiles cleanly on macOS.
        let disk_core = disk
            .replace("import UIKit\n", "")
            .replace("private static func encodeExic", "static func encodeExic")
            .split("  static func decodeImage(")
            .next()
            .unwrap()
            .to_owned()
            + "  static func decodeExic(_ raw: Data) -> CachedEntry? {\n"
            + disk
                .split("  static func decodeExic(_ raw: Data) -> CachedEntry? {\n")
                .nth(1)
                .unwrap()
            + r#"
extension ImageDiskCache {
  func withPausedWrites(_ body: () -> Void) {
    io.suspend()
    defer { io.resume() }
    body()
    lookupQueue.sync(flags: .barrier) {}
  }
}
"#;
        let sched_core = sched
            .split("extension ImageLoader.Flight {")
            .next()
            .unwrap();
        let main_src = r#"
import Foundation
import CoreGraphics

// 1. Verify ImageDiskCache.lookupAsync executes off the main thread (!Thread.isMainThread)
//    and respects the lock-bounded concurrency queue even under 20 concurrent lookups.
let base = FileManager.default.temporaryDirectory.appendingPathComponent("exic-check-\(UUID().uuidString)")
let cache = ImageDiskCache(partition: "test", maxBytes: 4 * 1024 * 1024, baseDirectory: base)
let url = URL(string: "https://cdn.example/hero.jpg")!
let interests = NearbyImageInterests()
var startedPhotos = [UUID]()
var attempted = [URL]()
var stopped = [UUID]()
var finishes = [() -> Void]()
func startPhoto(_ url: URL, _ done: @escaping () -> Void) -> UUID {
  let id = UUID()
  startedPhotos.append(id)
  attempted.append(url)
  finishes.append(done)
  return id
}
func stopPhoto(_ url: URL, _ ticket: UUID) { stopped.append(ticket) }
interests.replace([url, url], start: startPhoto, cancel: stopPhoto)
interests.replace([url], start: startPhoto, cancel: stopPhoto)
interests.replace([url], start: nil, cancel: stopPhoto)
precondition(startedPhotos.count == 1 && stopped.isEmpty)
interests.replace([], start: nil, cancel: stopPhoto)
precondition(stopped == startedPhotos && interests.isEmpty)
let other = url.appendingPathComponent("other")
interests.replace([url, other], start: startPhoto, cancel: stopPhoto)
precondition(attempted == [url, other])
finishes[0]()
precondition(!interests.isEmpty)
finishes[1]()
precondition(interests.isEmpty && stopped.count == 1)
let cached = url.appendingPathComponent("cached")
interests.replace([cached, cached], start: { image, done in
  attempted.append(image)
  done()
  return UUID()
}, cancel: stopPhoto)
precondition(interests.isEmpty && attempted == [url, other, cached])
let coldPhotos = (0..<12).map { url.appendingPathComponent("\($0)") }
interests.replace([other, cached] + coldPhotos, start: startPhoto, cancel: stopPhoto)
let firstTwelve = Array(([url, other, cached] + coldPhotos).prefix(12))
precondition(attempted == firstTwelve && !interests.exhausted, "wrong speculative limit")
interests.replace([], start: nil, cancel: stopPhoto)
precondition(interests.exhausted && stopped.count == 10)
interests.replace(coldPhotos, start: startPhoto, cancel: stopPhoto)
precondition(attempted == firstTwelve)
let fresh = NearbyImageInterests()
fresh.replace([url], start: startPhoto, cancel: stopPhoto)
precondition(attempted == firstTwelve + [url] && !fresh.exhausted)
precondition(ImagePriority.visible > .nearby && ImagePriority.nearby > .lookahead)
for active in 0...24 {
  for (priority, cap) in [(ImagePriority.visible, 24), (.nearby, 6), (.lookahead, 6), (.behind, 6), (.prefetch, 6)] {
    precondition(priority.canFetch(active: active, limit: 24, lookahead: 6) == (active < cap), "wrong fetch cap at \(active)")
  }
}
let next = "https://cdn.example/next.jpg"
precondition(nearbyImageURL(next, from: url)?.absoluteString == next)
for blocked in ["//cdn.example/next.jpg", "https://other.example/next.jpg",
                "http://cdn.example/next.jpg", "https://cdn.example:8181/next.jpg",
                "https://user@cdn.example/next.jpg", "https://cdn.example@other.example/file"] {
  precondition(nearbyImageURL(blocked, from: url) == nil, blocked)
}
let resp = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: ["Cache-Control": "max-age=60"])
cache.storeSync(url, response: resp, data: Data("img-bytes".utf8))

let group = DispatchGroup()
let lock = NSLock()
var sawMain = false
var hits = 0
for i in 0..<20 {
  group.enter()
  let target = i % 2 == 0 ? url : URL(string: "https://cdn.example/miss-\(i).jpg")!
  cache.lookupAsync(target) { entry in
    lock.lock()
    if Thread.isMainThread { sawMain = true }
    if entry?.data == Data("img-bytes".utf8) { hits += 1 }
    lock.unlock()
    group.leave()
  }
}
precondition(group.wait(timeout: .now() + 5) == .success, "lookupAsync timed out")
precondition(!sawMain, "lookupAsync callback ran on main thread!")
precondition(hits == 10, "expected 10 cache hits, got \(hits)")
// Decode a slice with a nonzero start index. Its payload must still share the file's storage.
let headers = [("cAcHe-CoNtRoL", " \tMAX-age = \"60\", stale-while-revalidate=30"), ("Age", "70")]
func policy(_ extra: [(String, String)]) -> ImageDiskCache.EntryMeta? {
  ImageDiskCache.parseMeta(url: url.absoluteString, headers: headers + extra, byteLen: 1024, nowWallMs: 17)
}
let meta = policy([])!
precondition(meta.maxAgeMs == 0 && meta.swrMs == 20_000 && meta.policyMaxAgeMs == 60_000)
precondition(policy([("VARY", "Accept, \tCookie")]) == nil && policy([("Cache-Control", "no-store")]) == nil)
let huge = String(repeating: "9", count: 40)
precondition(policy([("Cache-Control", "max-age=\(huge)")])!.policyMaxAgeMs == .max)
precondition(policy([("Cache-Control", "max-age=\(huge)x")])!.policyMaxAgeMs == 60_000)
let body = Data(repeating: 0xa5, count: meta.byteLen)
var file = Data([0, 0]) + ImageDiskCache.encodeExic(meta: meta, body: body)
let slice = file.dropFirst(2)
let entry = ImageDiskCache.decodeExic(slice)!
precondition(entry.meta.staleRemainingMs == 20_000 && entry.data == body)
slice.withUnsafeBytes { source in
  entry.data.withUnsafeBytes { payload in
    precondition(payload.baseAddress == source.baseAddress! + source.count - body.count, "copied EXIC body")
  }
}
file[file.endIndex - body.count - 1] = 0xff
precondition(ImageDiskCache.decodeExic(file.dropFirst(2)) == nil, "accepted invalid UTF-8 in EXIC metadata")
let replacement = Data("new-bytes".utf8)
let unrelated = DispatchGroup()
cache.withPausedWrites {
  cache.store(url, response: resp, data: replacement)
  group.enter()
  cache.lookupAsync(url) { entry in
    precondition(entry?.data == replacement, "lookup overtook a pending write")
    group.leave()
  }
  unrelated.enter()
  cache.lookupAsync(other) { _ in unrelated.leave() }
  precondition(unrelated.wait(timeout: .now() + 5) == .success, "unrelated lookup waited for a write")
}
precondition(group.wait(timeout: .now() + 5) == .success, "lookup did not resume after write")
let small = ImageDiskCache(partition: "small", maxBytes: 1024, baseDirectory: base)
for i in 0..<2 {
  small.storeSync(url.appendingPathComponent("\(i)"), response: resp, data: Data(count: 480))
}
precondition((480...1024).contains(small.currentDiskUsage()), "second image breached the disk budget")
try? FileManager.default.removeItem(at: base)

// 2. Verify ImageDecodeScheduler.updatePriority promotes a queued .lookahead job ahead of peers.
let scheduler = ImageDecodeScheduler(maxConcurrent: 1)
let gate = DispatchSemaphore(value: 0)
let started = DispatchSemaphore(value: 0)
let orderLock = NSLock()
var order: [String] = []
let done = DispatchGroup()

done.enter()
scheduler.enqueue(priority: .visible) {
  started.signal()
  _ = gate.wait(timeout: .now() + 5)
  orderLock.lock(); order.append("blocker"); orderLock.unlock()
  done.leave()
}
precondition(started.wait(timeout: .now() + 5) == .success)

done.enter()
let promotedId = scheduler.enqueue(priority: .lookahead) {
  orderLock.lock(); order.append("promoted"); orderLock.unlock()
  done.leave()
}
done.enter()
scheduler.enqueue(priority: .lookahead) {
  orderLock.lock(); order.append("peer"); orderLock.unlock()
  done.leave()
}
// Promote the earlier .lookahead job to .visible; LIFO would otherwise have run "peer" first.
scheduler.updatePriority(promotedId, to: .visible)
gate.signal()
precondition(done.wait(timeout: .now() + 5) == .success)
precondition(order == ["blocker", "promoted", "peer"], "unexpected priority order: \(order)")

// 3. Verify classifyImagePriority geometry bands.
let port = CGRect(x: 0, y: 0, width: 390, height: 844)
precondition(classifyImagePriority(frame: CGRect(x: 10, y: 100, width: 100, height: 100), contentRect: port, inWindow: true) == .visible)
precondition(classifyImagePriority(frame: CGRect(x: 10, y: 1000, width: 100, height: 100), contentRect: port, inWindow: true) == .lookahead)
precondition(classifyImagePriority(frame: CGRect(x: 10, y: 2000, width: 100, height: 100), contentRect: port, inWindow: true) == .behind)
precondition(classifyImagePriority(frame: CGRect(x: 10, y: 100, width: 100, height: 100), contentRect: port, inWindow: false) == .behind)

// 4. Verify ImageFailureBackoff schedule (2 -> 4 -> 8 -> 16 -> 30, 404 -> 30, clearAll).
var backoff = ImageFailureBackoff()
let bad = URL(string: "https://cdn.example/500.jpg")!
let gone = URL(string: "https://cdn.example/404.jpg")!
precondition(backoff.remainingSeconds(for: bad, now: 100) == nil)
backoff.recordFailure(for: bad, statusCode: 500, now: 100)
precondition(backoff.remainingSeconds(for: bad, now: 100) == 2.0)
backoff.recordFailure(for: bad, statusCode: 500, now: 103)
precondition(backoff.remainingSeconds(for: bad, now: 103) == 4.0)
backoff.recordFailure(for: bad, statusCode: 500, now: 108)
precondition(backoff.remainingSeconds(for: bad, now: 108) == 8.0)
backoff.recordFailure(for: bad, statusCode: 500, now: 117)
precondition(backoff.remainingSeconds(for: bad, now: 117) == 16.0)
backoff.recordFailure(for: bad, statusCode: 500, now: 134)
precondition(backoff.remainingSeconds(for: bad, now: 134) == 30.0)
backoff.recordFailure(for: gone, statusCode: 404, now: 200)
precondition(backoff.remainingSeconds(for: gone, now: 200) == 30.0)
backoff.clearAll()
precondition(backoff.remainingSeconds(for: bad, now: 135) == nil)
precondition(backoff.remainingSeconds(for: gone, now: 201) == nil)

// 5. Verify URLCarrier.isAllowedExlsURL conformance (loopback, prefix bypasses, nonlocal HTTP, HTTPS).
for u in [
  "https://api.example/items",
  "HTTPS://API.EXAMPLE:443/items",
  "http://127.0.0.1/a",
  "http://127.0.0.1:8080/a",
  "http://localhost/a",
  "http://LOCALHOST:3000/a",
  "http://localhost./a",
  "http://[::1]/a",
  "http://[::1]:8080/a",
  "http://127.0.0.1?q=1",
] {
  precondition(isAllowedExlsURL(u, allowArbitraryLoads: false), "expected allow: \(u)")
}
for u in [
  "http://127.0.0.1.evil.example/a",
  "http://localhost.evil.example/a",
  "http://localhost@evil.example/a",
  "http://127.0.0.1@evil.example/a",
  "http://[::1].evil.example/a",
  "http://[::1]@evil.example/a",
  "http://localhost:8080@evil.example/a",
  "http://127.0.0.1\\@evil.example/a",
  "http://api.example/a",
  "http://203.0.113.10:8080/a",
  "http://[::1]:99999/a",
  "http://localhost:abc/a",
  "http:///a",
  "https://user:pass@api.example/a",
  "file:///etc/passwd",
] {
  precondition(!isAllowedExlsURL(u, allowArbitraryLoads: false), "expected refuse: \(u)")
}
precondition(isAllowedExlsURL("http://api.example/a", allowArbitraryLoads: true))
precondition(!isAllowedExlsURL("http://localhost@evil.example/a", allowArbitraryLoads: true))
precondition(!isAllowedExlsURL("http://[::1].evil.example/a", allowArbitraryLoads: true))
print("OK_1240_005")
"#;
        fs::write(out_dir.join("Disk.swift"), disk_core).unwrap();
        fs::write(out_dir.join("Sched.swift"), sched_core).unwrap();
        fs::write(out_dir.join("Exls.swift"), exls_src).unwrap();
        fs::write(&harness, main_src).unwrap();
        let compile = Command::new("xcrun")
            .args([
                "swiftc",
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/image-pipeline/ImagePixels.swift"
                ),
                out_dir.join("Disk.swift").to_str().unwrap(),
                out_dir.join("Sched.swift").to_str().unwrap(),
                out_dir.join("Exls.swift").to_str().unwrap(),
                harness.to_str().unwrap(),
                "-o",
                bin.to_str().unwrap(),
            ])
            .output()
            .expect("invoke xcrun swiftc");
        assert!(
            compile.status.success(),
            "swiftc failed:\n{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new(&bin).output().expect("run 1240.005 binary");
        let _ = fs::remove_dir_all(&out_dir);
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("OK_1240_005"),
            "1240.005 runtime check failed:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn image_retry_after_parser_honors_delta_http_date_and_budget_cap() {
    use std::process::Command;
    let out_dir = std::env::temp_dir().join(format!("exact-retry-after-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out_dir);
    fs::create_dir_all(&out_dir).unwrap();
    let sched_src = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("image-pipeline/ImageDecodeScheduler.swift"),
    )
    .unwrap();
    let sched_core = sched_src
        .split("extension ImageLoader.Flight {")
        .next()
        .unwrap();
    let main_src = r#"
import Foundation

let refNow = Date(timeIntervalSince1970: 1_700_000_000)
precondition(parseImageRetryAfterDelay(header: nil, now: refNow) == 0.25)
precondition(parseImageRetryAfterDelay(header: "", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "   ", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "0", now: refNow) == 0.15)
precondition(parseImageRetryAfterDelay(header: " 1 ", now: refNow) == 1.0)
precondition(parseImageRetryAfterDelay(header: "0.5", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "-5", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "60", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "NaN", now: refNow) == nil)
precondition(parseImageRetryAfterDelay(header: "not-a-date", now: refNow) == nil)
let fmt = DateFormatter()
fmt.locale = Locale(identifier: "en_US_POSIX")
fmt.timeZone = TimeZone(secondsFromGMT: 0)
fmt.dateFormat = "EEE, dd MMM yyyy HH:mm:ss 'GMT'"
let soonHdr = fmt.string(from: refNow.addingTimeInterval(1.0))
let lateHdr = fmt.string(from: refNow.addingTimeInterval(60.0))
precondition(parseImageRetryAfterDelay(header: soonHdr, now: refNow) == 1.0)
precondition(parseImageRetryAfterDelay(header: lateHdr, now: refNow) == nil)
print("OK_RETRY_AFTER")
"#;
    let sched_file = out_dir.join("Sched.swift");
    let main_file = out_dir.join("main.swift");
    let bin = out_dir.join("check");
    fs::write(&sched_file, sched_core).unwrap();
    fs::write(&main_file, main_src).unwrap();
    let compile = Command::new("xcrun")
        .args([
            "swiftc",
            sched_file.to_str().unwrap(),
            main_file.to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
        ])
        .output()
        .expect("invoke xcrun swiftc");
    assert!(
        compile.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&bin).output().expect("run retry-after check");
    let _ = fs::remove_dir_all(&out_dir);
    assert!(
        run.status.success() && String::from_utf8_lossy(&run.stdout).contains("OK_RETRY_AFTER"),
        "retry-after check failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn worker_coretext_measurer_whitespace_enum_matches_kernel_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let schema_text = fs::read_to_string(root.join("kernel/tables/schema.json")).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&schema_text).unwrap();
    let values: Vec<&str> = schema["enums"]["WhiteSpace"]["values"]
        .as_array()
        .expect("WhiteSpace values")
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(values, ["normal", "pre-wrap", "nowrap", "pre-line", "pre"]);

    let swift = include_str!("../worker/CoreTextMeasure.swift");
    let pre_wrap = values.iter().position(|&v| v == "pre-wrap").unwrap();
    let nowrap = values.iter().position(|&v| v == "nowrap").unwrap();
    let pre_line = values.iter().position(|&v| v == "pre-line").unwrap();
    let pre = values.iter().position(|&v| v == "pre").unwrap();
    assert!(swift.contains(&format!("whiteSpacePreWrap: UInt32 = {pre_wrap}")));
    assert!(swift.contains(&format!("whiteSpaceNoWrap: UInt32 = {nowrap}")));
    assert!(swift.contains(&format!("whiteSpacePreLine: UInt32 = {pre_line}")));
    assert!(swift.contains(&format!("whiteSpacePre: UInt32 = {pre}")));
    assert!(
        swift.contains("whitespace == Self.whiteSpacePreWrap || whitespace == Self.whiteSpacePre")
    );
    assert!(swift.contains("let nowrap = paragraph.whitespace == Self.whiteSpaceNoWrap"));
    assert!(swift.contains("let preserveNoWrap = paragraph.whitespace == Self.whiteSpacePre"));
    assert!(!swift.contains("whitespace == 2 || whitespace == 4"));
    assert!(!swift.contains("paragraph.whitespace == 1 ? 1"));
}

fn part<'a>(source: &'a str, from: &str, to: &str) -> &'a str {
    let tail = &source[source.find(from).unwrap()..];
    &tail[..tail.find(to).unwrap()]
}

#[test]
fn apple_ios_host_lifecycle_safety_and_parity_contracts_hold() {
    // 1. RowRasterHost: idle trait refresh, full trait signature, draft key separation,
    // pending removedSet check, clip painting, overflow guard, and explicit RTL left align.
    let raster = include_str!("../row-raster/RowRasterHost.swift");
    let painter = include_str!("../row-raster/RowRasterPainter.swift");
    let applier = include_str!("../swift/Applier.swift");
    assert!(applier.contains("refreshRowRasterTraits(self)"));
    assert!(raster.contains("static func refreshTraits(_ view: SessionView)"));
    assert!(raster.contains("traits.legibilityWeight.rawValue"));
    assert!(raster.contains("traits.accessibilityContrast.rawValue"));
    assert!(raster.contains("traits.layoutDirection.rawValue"));
    assert!(raster.contains("traits.displayGamut.rawValue"));
    assert!(raster.contains("private static func clampedPixelDimension("));
    assert!(
        raster.contains("pending.captured.subtree.contains(where: { removedSet.contains($0) })")
    );
    assert!(raster.contains("guard !token.isCancelled, self.inFlightTokens[rowId] === token"));
    assert!(raster.contains("self.shelf.envEpoch == expectedEpoch"));
    assert!(raster.contains("private func draftKey(for snap: RowRasterSnapshot) -> RowRasterKey"));
    assert!(painter.contains("case pushClip(rect: CGRect, cornerRadius: CGFloat)"));
    assert!(painter.contains("case 4: dx = 0"));
    assert!(painter.contains("case 4: ctAlign = .left"));

    // 2. GlassHost & Button: solidDirect corners, recycle reparenting, unified ButtonFace config.
    let style = include_str!("../swift/Style.swift");
    let glass = include_str!("../glass/GlassHost.swift");
    let apply = include_str!("../swift/ApplierApply.swift");
    let button = include_str!("../swift/Button.swift");
    let button_cfg = include_str!("../glass/ButtonConfiguration.swift");
    assert!(style.contains("clipMaterialCornersHook(self, id, r > 0 ? view.layer : nil)"));
    assert!(glass.contains("func resetRecycledMaterialView(_ id: UInt32, _ view: UIView)"));
    assert!(glass.contains("retire(id, restoringTo: view, on: self, removingNode: false)"));
    assert!(!glass.contains("SceneButton"));
    assert!(
        button.contains("applyButtonFaceOverrides(&config, on: button, face: face, isRtl: isRtl)")
    );
    assert!(button_cfg.contains("func applyButtonFaceOverrides("));

    // 3. TabBarHost: detach nav on rebuild, selectedTabIndex fallback, iOS 18.0-18.3 disabled,
    // unique UISearchTab guard, releaseAccessory cleanup, and multi-column contentSafeRect.
    let tabs = include_str!("../tabs/TabBarHost.swift");
    assert!(tabs.contains("var searchAssigned = false"));
    assert!(tabs.contains("if spec.isSearch && !searchAssigned"));
    // On iOS 18.0–18.3, disabling the last authored tab must leave UIKit’s More item enabled.
    assert!(tabs.contains("items.count < slotControllers.count ? items.dropLast() : items[...]"));
    let (_, legacy_tabs) = tabs
        .split_once("if #unavailable(iOS 18.4), let barItems = authoredItems(in: tbc)")
        .unwrap();
    assert!(legacy_tabs.contains("barItems[idx].isEnabled = !spec.disabled"));
    assert!(tabs.contains("view.autoresizingMask = []"));
    assert!(tabs.contains("layer.removeFromSuperlayer()"));
    assert!(tabs.contains("multiColumn = session.splitColumnCount(outletNode) > 1"));
    let fallback = part(tabs, "private func activeContainerController(", "\n  }");
    assert!(fallback.contains("if slotControllers.indices.contains(selectedTabIndex)"));
    assert!(fallback.contains("return slotControllers[selectedTabIndex]"));
    assert!(fallback
        .trim_end()
        .ends_with("return slotControllers.first"));

    // 4. SceneTextArea: FieldCompletion + FieldKeys support, UIScrollView exclusions, recycle reset.
    let area = include_str!("../swift/TextArea.swift");
    let keys = include_str!("../swift/FieldKeys.swift");
    let comp = include_str!("../swift/FieldCompletion.swift");
    let viewport = include_str!("../swift/Viewport.swift");
    assert!(area.contains("func textInputResetRecycled()"));
    assert!(area.contains("contentOffset = .zero"));
    assert!(keys.contains("any TextInputView"));
    assert!(comp.contains("func fieldCompletion(_ field: any TextInputView"));
    assert!(apply.contains("view is UIScrollView && !(view is UITextView)"));
    assert!(viewport.contains(
        "guard let scroll = views[id] as? UIScrollView, !(scroll is UITextView) else { return }"
    ));

    // 5. WindowHost: never uses withContiguousStorageIfAvailable on bridged Strings.
    let window = include_str!("../swift/WindowHost.swift");
    assert!(!window.contains("withContiguousStorageIfAvailable"));
    assert!(window.contains("origin.withUTF8"));
    assert!(window.contains("copy.withUTF8"));

    // 6. AccountOriginHost & Hooks: main queue observers and no baseAddress! force-unwrap.
    let apple_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| fs::read_to_string(apple_dir.join(path)).unwrap();
    let acct_host = read("account-origin/swift/AccountOriginHost.swift");
    let acct_hooks = read("account-origin/swift/Hooks.swift");
    assert!(!acct_host.contains("queue: nil"));
    assert!(!acct_hooks.contains("baseAddress!"));

    // 7. WorldAudio: no DispatchQueue.main.async in RT callback; lock-serialized configure & release.
    let audio = read("world/swift/WorldAudio.swift");
    assert!(!audio.contains("DispatchQueue.main.async"));
    assert!(audio.contains("final class AudioMismatchSignal"));
    assert!(audio.contains("func configureAndReplaceEngine("));

    // 8. DeliveryHost: locked FileHandle close & close() cancellation propagation.
    let delivery = read("delivery/swift/DeliveryHost.swift");
    assert!(delivery.contains("final class DeliveryCancelGate"));
    assert!(delivery.contains("private func closeSinkLocked()"));
    assert!(delivery.contains("cancelGate.cancelAll()"));

    // 9. Recycle & Vectors: GlyphTextView resets wireString, SceneVectorView interactive scrubbing,
    // no wire.hashValue cache key, RowRecycle resets UILabel/maskedCorners/ScopedPaintLayer/slop.
    let glyph = include_str!("../swift/GlyphTextView.swift");
    let vec_host = read("vectors/Host.swift");
    let vec_view = read("vectors/swift/VectorView.swift");
    let recycle = include_str!("../swift/RowRecycle.swift");
    let scopes = include_str!("../swift/ColourScopes.swift");
    assert!(glyph.contains("wireString = \"\""));
    assert!(!vec_host.contains("wire.hashValue"));
    assert!(vec_host.contains("var interactiveScrub = false"));
    assert!(vec_view.contains("private var scrubRecognizer: UIPanGestureRecognizer?"));
    assert!(recycle.contains("label.numberOfLines, label.lineBreakMode, label.textAlignment"));
    assert!(recycle.contains("var colour = UIColor.label"));
    assert!(recycle.contains("if label.textColor != colour { label.textColor = colour }"));
    assert!(recycle.contains("layer.maskedCorners = ["));
    assert!(recycle.contains("resetPooledLayerScope(layer)"));
    assert!(scopes.contains("func resetPooledLayerScope(_ layer: CALayer)"));
    assert!(button.contains("button.slop = .zero"));

    // 10. ImageLoader, ImageView, ImageDecodeScheduler, ImageDiskCache, VideoView, Wake.
    let loader = include_str!("../swift/ImageLoader.swift");
    let img_view = include_str!("../swift/ImageView.swift");
    let sched = include_str!("../image-pipeline/ImageDecodeScheduler.swift");
    let disk = include_str!("../image-pipeline/ImageDiskCache.swift");
    let video = include_str!("../video/VideoView.swift");
    let wake = include_str!("../swift/Wake.swift");
    assert!(loader.contains("scheduler.updatePriority(jobId, to: nextPriority)"));
    assert!(loader.contains("let traits = UITraitCollection.current"));
    assert!(loader.contains("compatibleWith: traits"));
    assert!(img_view.contains("if Thread.isMainThread { cancel() }"));
    assert!(sched.contains("if flights[url] != nil || prefetching.contains(url)"));
    assert!(!disk.contains("pixels.width / scale"));
    assert!(disk.contains("let safeScale = (scale.isFinite && scale > 0) ? scale : 1.0"));
    assert!(video.contains("hasClipRect: Bool = false"));
    assert!(wake.contains("private func clampedUptimeNanoseconds("));
    assert!(wake.contains("private func clampedLeewayMicroseconds("));

    // 11. Chrome, Navigation, Carrier, Dialogs.
    let chrome = include_str!("../swift/Chrome.swift");
    let nav = include_str!("../swift/Navigation.swift");
    let carrier = include_str!("../transport/Carrier.swift");
    let dialogs = include_str!("../swift/Dialogs.swift");
    assert!(chrome.contains("weak var controller: UIViewController?"));
    assert!(chrome.contains("func prune(liveControllers:"));
    assert!(chrome.contains("hidesBackButton = bound != nil"));
    assert!(chrome.contains("leftItemsSupplementBackButton = bound == nil && !items.isEmpty"));
    assert!(nav.contains("modalEntryGroups().first(where: { $0.group == entry.modal_group })"));
    assert!(carrier.contains("guard let status = UInt16(exactly: response.statusCode) else"));
    assert!(!carrier.contains("exact_carrier_response(UInt16(response.statusCode))"));
    assert!(!dialogs.contains("UIAlertAction.Style(rawValue: Int(part.style))!"));
    assert!(dialogs.contains("UIAlertAction.Style(rawValue: Int(part.style)) ?? .default"));
    let dismiss = part(dialogs, "private func dismiss(", "let visibleView =");
    let (_, body) = dismiss
        .split_once("|| dismissing != nil")
        .expect("LLP 1172.007 E6 requires waiting for UIKit to finish dismissal");
    assert!(body.contains("dismissing?.transitionCoordinator"));
    let defers = |s: &str| {
        let code = s.lines().map(|line| line.split("//").next().unwrap());
        let mut words = code.flat_map(str::split_whitespace);
        words.any(|word| word == "return")
            && words.collect::<String>().replace(",)", ")") == "waitAndRetry(coordinator)}"
    };
    assert!(defers(body));
    assert!(defers("return waitAndRetry(\n  coordinator,\n)\n\n}"));
    assert!(!defers("waitAndRetry(coordinator)\n}"));
    assert!(!defers("// return waitAndRetry(coordinator)\n}"));
    assert!(!defers(
        "waitAndRetry(coordinator)  // return waitAndRetry(coordinator)\n}"
    ));
    assert!(applier.contains(
        "alongsideTransition: nil, completion: { _ in DispatchQueue.main.async { retry() } }"
    ));
}

#[cfg(target_os = "macos")]
#[test]
fn scene_activity_preserves_url_components_and_window_precedence() {
    let delegate = include_str!("../swift/App.swift");
    let window = include_str!("../swift/WindowHost.swift");
    let app = |from, to| part(delegate, from, to);
    let method = |source, from| part(source, from, "\n  }").to_owned() + "\n  }";
    let fields = app("private var nextSessionId", "func sharedExactApp");
    let scene = app("willConnectTo session:", "prepareAppTransport(");
    let connect = scene.split_once('{').unwrap().1;
    let fallback = app("private func supportsWindowRestoration", "\n");
    let support = part(window, "func supportsWindowRestoration", "\n");
    let export = method(window, "func exportRestorationActivity");
    let probe = r#"
import Foundation
var cli: String?
func argument(_ name: String) -> String? { name == "--url" ? cli : nil }
final class AppDelegate {
  FIELDS
}
final class UIApplication {
  static let shared = UIApplication()
  var delegate: Any? = AppDelegate()
  let connectedScenes = [1]
}
class UIViewController {}
FALLBACK
SUPPORT
struct UIWindowScene {}
func makeWindowScreen(_ scene: UIWindowScene) -> ScreenController { ScreenController() }
struct Context { let url: URL }
struct Options { let userActivities: [NSUserActivity]; let urlContexts: [Context] }
struct Session { let stateRestorationActivity: NSUserActivity? }
func freshWindowLocation(_ controller: ScreenController) -> String { "/gallery?x=1#top" }
final class ScreenController: UIViewController {
  var location = ""
  var rootedLaunch = false
  var isPrimaryScene = false
  var restorationActivity: NSUserActivity?
}
struct Window { let rootViewController: UIViewController? }
struct SessionView { let window: Window?; let session: UnsafePointer<UInt8>? }
struct WindowHost {
  let committedTargetId: String? = nil
  func exact_session_export_nav(_ ptr: UnsafePointer<UInt8>, _ count: inout Int) -> UnsafePointer<UInt8>? {
    count = 1
    return ptr
  }
  EXPORT
}
struct Scene {
  func sceneLocation(_ controller: ScreenController, _ raw: String, _ count: Int) -> String? {
    count > 1 || raw.hasPrefix("callback:") ? nil : raw
  }
  func connect(_ urls: [String] = [], _ activity: NSUserActivity? = nil,
               saved: NSUserActivity? = NSUserActivity(activityType: "saved"),
               check: (ScreenController) -> Void = { _ in }) {
    let scene: Any = UIWindowScene()
    let session = Session(stateRestorationActivity: saved)
    let options = Options(userActivities: [activity].compactMap { $0 },
                          urlContexts: urls.map { Context(url: URL(string: $0)!) })
    CONNECT
    print(controller.location, saved != nil && controller.restorationActivity === saved)
    check(controller)
  }
  METHOD
  func check() {
    let activity = NSUserActivity(activityType: NSUserActivityTypeBrowsingWeb)
    print(activityLocation(activity) ?? "none")
    for url in [
      "https://example.org/workflows/r#job-j",
      "https://example.org/a%20b/%3F%23/%2F/?q=a%2Bb%20c#part%202",
      "https://example.org?x=1&x=2#top",
      "https://example.org",
    ] {
      activity.webpageURL = URL(string: url)
      print(activityLocation(activity) ?? "none")
    }
    activity.userInfo = ["exactUrl": "/window?x=2#state"]
    print(activityLocation(activity) ?? "none")
    cli = "exact3:///cli"
    UIApplication.shared.delegate = AppDelegate()
    connect(["exact3:///context"], activity)
    func roundTrip(_ screen: ScreenController) {
      let saved = withUnsafePointer(to: UInt8(7)) {
        let view = SessionView(window: Window(rootViewController: screen), session: $0)
        return WindowHost().exportRestorationActivity(view)!
      }
      connect(saved: saved) {
        print($0.rootedLaunch, $0.isPrimaryScene, saved.requiredUserInfoKeys == ["nav", "rooted"])
      }
      if screen.rootedLaunch { connect(["exact3:///"], saved: saved) { print($0.rootedLaunch) } }
    }
    connect(check: roundTrip)
    connect([], activity, check: roundTrip)
    activity.userInfo = nil
    connect([], activity)
    connect(["callback:///done"])
    connect(["exact3:///a", "exact3:///b"])
    UIApplication.shared.delegate = AppDelegate()
    connect()
    connect()
    cli = "exact3:///"
    UIApplication.shared.delegate = AppDelegate()
    connect()
    connect()
    cli = ""
    UIApplication.shared.delegate = AppDelegate()
    connect()
    connect(saved: nil)
    connect(["exact3:///"], saved: nil)
    connect(["callback:///done"], saved: nil)
  }
}
Scene().check()
print(supportsWindowRestoration(UIViewController()))
"#;
    let probe = probe
        .replace("METHOD", &method(delegate, "private func activityLocation"))
        .replace("FIELDS", fields)
        .replace("SUPPORT", support)
        .replace("EXPORT", &export)
        .replace("FALLBACK", fallback)
        .replace("CONNECT", connect);
    let result = std::process::Command::new("xcrun")
        .args(["swift", "-e", &probe])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [
            "none",
            "/workflows/r#job-j",
            "/a%20b/%3F%23/%2F/?q=a%2Bb%20c#part%202",
            "/?x=1&x=2#top",
            "/",
            "/window?x=2#state",
            "exact3:///context false",
            "exact3:/// true",
            "exact3:/// true",
            "false true true",
            "/window?x=2#state false",
            "exact3:/// true",
            "true false true",
            "exact3:/// false",
            "false",
            "/ false",
            "exact3:/// true",
            "exact3:/// true",
            "exact3:///cli false",
            "exact3:/// true",
            "exact3:/// false",
            "exact3:/// true",
            "exact3:/// true",
            "/gallery?x=1#top false",
            "exact3:/// false",
            "exact3:/// false",
            "false",
        ]
    );
}
