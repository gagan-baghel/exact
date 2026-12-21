use std::path::{Path, PathBuf};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        root().join("apps/hello/app.json"),
        dir.path().join("app.json"),
    )
    .unwrap();
    std::fs::write(dir.path().join("app.contract"),"component Asset\n  view\n    image \"assets/picture.svg\" alt=\"Picture\" width=16 height=16\n").unwrap();
    std::fs::create_dir(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/picture.svg"),b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\"><rect width=\"16\" height=\"16\" fill=\"red\"/></svg>").unwrap();
    dir
}
fn build(app: &Path, out: &Path) -> exact_op::Envelope {
    exact_static_web::build(&exact_static_web::Build {
        app: app.into(),
        out: out.into(),
        development: false,
        fragment: None,
    })
}
fn published_asset(out: &Path, stem: &str, ext: &str) -> PathBuf {
    let dir = out.join("assets");
    let prefix = format!("{stem}.");
    let suffix = format!(".{ext}");
    let mut matches: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with(&prefix)
                    && n.ends_with(&suffix)
                    && n.len() == prefix.len() + 12 + suffix.len()
            })
        })
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "expected 1 content-hashed {stem}.<12hex>.{ext} in {}",
        dir.display()
    );
    matches.pop().unwrap()
}
fn identical(app: &Path, out: &Path) -> bool {
    std::fs::read(app.join("assets/picture.svg")).unwrap()
        == std::fs::read(published_asset(out, "picture", "svg")).unwrap()
}
#[test]
fn local_assets_keep_their_bytes_and_build_identity() {
    let dir = fixture();
    let out = dir.path().join("first");
    use exact_static_web::build_record::{why, Recording};
    let record = Recording {
        toolchain: "test",
        previous: None,
        app_source_maps: false,
    };
    let first = exact_static_web::build_recorded(
        &exact_static_web::Build {
            app: dir.path().into(),
            out: out.clone(),
            development: false,
            fragment: None,
        },
        Some(&record),
    );
    assert_eq!(first.exit_code, 0, "{:?}", first.findings);
    why(&out, Some(dir.path()), record.toolchain).unwrap();
    let first_asset = published_asset(&out, "picture", "svg");
    assert!(identical(dir.path(), &out));
    std::fs::write(&first_asset, b"wrong published bytes").unwrap();
    assert!(
        !identical(dir.path(), &out),
        "a changed asset must fail the same closure check"
    );
    std::fs::rename(&out, dir.path().join("original")).unwrap();
    std::fs::create_dir(&out).unwrap();
    assert!(why(&out, Some(dir.path()), record.toolchain).is_err());
    let changed = std::fs::read_to_string(dir.path().join("assets/picture.svg"))
        .unwrap()
        .replace("red", "blue");
    std::fs::write(dir.path().join("assets/picture.svg"), changed).unwrap();
    let out = dir.path().join("second");
    let second = build(dir.path(), &out);
    assert_eq!(second.exit_code, 0);
    let second_asset = published_asset(&out, "picture", "svg");
    assert_ne!(
        first_asset.file_name(),
        second_asset.file_name(),
        "changing asset bytes must rotate its content-hashed filename"
    );
    assert!(identical(dir.path(), &out));
    assert_ne!(
        first.receipt.input["inputs_sha256"],
        second.receipt.input["inputs_sha256"]
    );
    std::fs::remove_file(dir.path().join("assets/picture.svg")).unwrap();
    let out = dir.path().join("missing");
    let missing = build(dir.path(), &out);
    assert_ne!(missing.exit_code, 0);
    assert!(
        missing.findings[0]
            .message
            .contains(Path::new("assets").join("picture.svg").to_str().unwrap()),
        "{:?}",
        missing.findings
    );
    assert!(!out.exists());
}
#[test]
#[cfg(unix)]
fn seeded_asset_symlink_cannot_publish_bytes_outside_the_app() {
    let dir = fixture();
    let other = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        other.path(),
        std::fs::read(dir.path().join("assets/picture.svg")).unwrap(),
    )
    .unwrap();
    std::fs::remove_file(dir.path().join("assets/picture.svg")).unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("assets/picture.svg")).unwrap();
    let out = dir.path().join("site");
    let refused = build(dir.path(), &out);
    assert_ne!(refused.exit_code, 0);
    assert!(
        refused.findings[0].message.contains("escapes the app"),
        "{:?}",
        refused.findings
    );
    assert!(!out.exists());
}

#[test]
fn local_asset_urls_reach_the_published_file_from_nested_routes() {
    let dir = fixture();
    std::fs::write(dir.path().join("app.contract"), "routes nav\n  home \"/\" render=build\n  item \"/items/:id\" render=request\n  notfound render=build\ncomponent Asset\n  state count = 0\n  action add\n    count = count + 1\n  action follow(url: string)\n    nav = go(nav, url)\n  view\n    column navigationKey=`${top(nav).id}` navigate=follow\n      image \"assets/picture.svg\" alt=\"Picture\" width=16 height=16\n      text `${count}`\n      button press=add\n        text \"Add\"\n").unwrap();
    let out = dir.path().join("site");
    let built = build(dir.path(), &out);
    assert_eq!(built.exit_code, 0, "{:?}", built.findings);
    let published = published_asset(&out, "picture", "svg");
    let expected_url = format!(
        "/assets/{}",
        published.file_name().unwrap().to_str().unwrap()
    );
    let html = std::fs::read_to_string(out.join("index.html")).unwrap();
    let reaches_file = |html: &str| {
        let src = html
            .split("src=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        url::Url::parse("https://example.test/items/one")
            .unwrap()
            .join(src)
            .unwrap()
            .path()
            == expected_url
    };
    assert!(
        reaches_file(&html),
        "nested route must request the published asset {expected_url}"
    );
    let template = if let Some(regions) = built.result.get("regions") {
        let path = regions["templates"]["home"]
            .as_str()
            .expect("home template address");
        std::fs::read_to_string(out.join(path.trim_start_matches('/'))).unwrap()
    } else {
        html.clone()
    };
    assert!(
        template.contains(&format!("src:\"{expected_url}\"")),
        "live templates use the same publication address {expected_url}"
    );
    let seed = html.replace(&expected_url, expected_url.trim_start_matches('/'));
    assert!(
        !reaches_file(&seed),
        "a relative-asset seed must fail the same URL check"
    );
}

fn write_file(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, body).unwrap();
}

#[test]
fn dynamic_asset_flow_preserves_local_fallbacks_suffixes_fields_and_components() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. Unrelated UI text starting with `assets/` and a remote template URL containing
    //    `/assets/product/` must NOT be treated as missing local asset files.
    let app = tmp.path().join("remote-template");
    let out = tmp.path().join("dist");
    write_file(
        &app,
        "app.json",
        r#"{"name":"Remote","lang":"en","app":{"id":"dev.exact.remote","name":"Remote"}}"#,
    );
    write_file(
        &app,
        "app.contract",
        r#"routes nav:
  home "/" render=build

component App:
  state base = "http://127.0.0.1:4747"
  state itemId = "prod_0001"
  view:
    column:
      text "assets/example.png"
      text "/assets/product/"
      image `${base}/assets/product/${itemId}/main.bmp?size=256` alt="Product" width=160 height=160
"#,
    );
    let env = build(&app, &out);
    assert_eq!(
        env.exit_code, 0,
        "remote image template and unrelated assets/ text must build cleanly: {:?}",
        env.findings
    );
    assert!(out.join("index.html").is_file());

    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="red"/></svg>"#;

    // 2. W1 negative control: build succeeds with the local asset present, then removing it is
    //    refused specifically with `Cannot open local asset assets/loop-photo.svg`.
    let bad = tmp.path().join("missing-dynamic");
    let bad_ok_out = tmp.path().join("bad-ok-dist");
    let bad_out = tmp.path().join("bad-dist");
    write_file(
        &bad,
        "app.json",
        r#"{"name":"Missing","lang":"en","app":{"id":"dev.exact.missing","name":"Missing"}}"#,
    );
    write_file(&bad, "assets/loop-photo.svg", svg);
    write_file(
        &bad,
        "app.contract",
        r#"type Photo = { id: string, file: string }
routes nav:
  home "/" render=build
component App:
  state photos: Photo[] = [Photo(id="assets/not-a-file.svg", file="assets/loop-photo.svg")]
  action noop:
    photos = photos
  view:
    column:
      button press=noop:
        text "Refresh"
      for p in photos key=p.id:
        image p.file alt=p.id width=40 height=40
"#,
    );
    let bad_ok = build(&bad, &bad_ok_out);
    assert_eq!(
        bad_ok.exit_code, 0,
        "loop fixture must build cleanly when its referenced file exists: {:?}",
        bad_ok.findings
    );
    let _ = published_asset(&bad_ok_out, "loop-photo", "svg");
    std::fs::remove_file(bad.join("assets/loop-photo.svg")).unwrap();
    let refused = build(&bad, &bad_out);
    assert_ne!(
        refused.exit_code, 0,
        "missing local asset referenced by dynamic image must still be refused"
    );
    assert!(
        refused.findings.iter().any(|f| f
            .message
            .contains("Cannot open local asset assets/loop-photo.svg")),
        "expected missing-file refusal for assets/loop-photo.svg, got: {:?}",
        refused.findings
    );
    assert!(!bad_out.exists(), "refused build must not publish output");

    // 3. Preserves local fallback assets alongside Concat templates, `?v=1` query suffixes,
    //    `toString()`, `map` callback jumps (`f ? a : b`), distinct `for` loops with interned
    //    bytecode, nested `enclosing_arm`, compiled-once component props, `slot_arm` fills,
    //    record-field precision (`Photo(id="assets/note", file="assets/first.svg")`), HTTP
    //    resource request arguments, and ignores unrelated `StoreSlot` writes in actions.
    let rich = tmp.path().join("rich-dynamic-assets");
    let rich_out = tmp.path().join("rich-dist");
    write_file(
        &rich,
        "app.json",
        r#"{"name":"Rich","lang":"en","app":{"id":"dev.exact.rich","name":"Rich"}}"#,
    );
    for asset in [
        "assets/fallback.svg",
        "assets/first.svg",
        "assets/second.svg",
        "assets/card.svg",
        "assets/card2.svg",
        "assets/picked.svg",
        "assets/slot_item.svg",
        "assets/curried.svg",
        "assets/suffixed.svg",
        "assets/dyn_suffix.svg",
        "assets/lit_query.svg",
        "assets/stricon.svg",
        "assets/lowered.svg",
        "assets/forwarded.svg",
        "assets/map_a.svg",
        "assets/map_b.svg",
    ] {
        write_file(&rich, asset, svg);
    }
    write_file(
        &rich,
        "app.contract",
        r#"type Photo = { id: string, file: string, note: string }
type RemotePhoto = { file: string }
source fetchPhoto(key: string) -> RemotePhoto[]:
  url "https://sources.example/photos/{key}"
routes nav:
  home "/" render=build

component App:
  state useRemote = false
  state base = "http://127.0.0.1:4747"
  state ver = 2
  state selected = "assets/fallback.svg"
  state caption = "assets/not-a-real-file.svg"
  state suffixed = "assets/suffixed.svg"
  state dynSuffix = "assets/dyn_suffix.svg"
  state strIcon = "assets/stricon.svg"
  state mixedCase = "assets/LOWERED.SVG"
  state flags = [true, false]
  state firstPhotos: Photo[] = [Photo(id="assets/unused-id.svg", file="assets/first.svg", note=`Item ${base}`)]
  state secondPhotos: Photo[] = [Photo(id="b", file="assets/second.svg", note="assets/unused-note.svg")]
  state slotPhotos: Photo[] = [Photo(id="s", file="assets/slot_item.svg", note="ok")]
  derive mappedPics = flags.map(f => f ? "assets/map_a.svg" : "assets/map_b.svg")
  resource remotePhotos = fetchPhoto("assets/not-a-local-category.svg") as shape RemotePhoto[] else empty()
  action choose(nextImg: string, nextCaption: string):
    selected = nextImg
    caption = nextCaption
  action setImage(nextImg: string):
    selected = nextImg
  action setCaption(nextCaption: string):
    caption = nextCaption
  view:
    column:
      text caption
      button press=choose("assets/picked.svg", "assets/unrelated-caption.svg"):
        text "Pick"
      image (useRemote ? `${base}/assets/remote/pic.png` : "assets/fallback.svg") alt="Hero" width=32 height=32
      image selected alt="Selected" width=32 height=32
      image `${suffixed}?v=1` alt="Suffixed" width=32 height=32
      image `${dynSuffix}?v=${ver}` alt="DynSuffixed" width=32 height=32
      image `assets/lit_query.svg?v=${ver}` alt="LitQuery" width=32 height=32
      image strIcon.toString() alt="ToString" width=32 height=32
      image mixedCase.toLowerCase() alt="LowerCase" width=32 height=32
      AvatarCard(src="assets/card.svg", onPick=choose("assets/curried.svg", "assets/unrelated-curried.svg"))
      AvatarCard(src="assets/card2.svg", onPick=choose("assets/curried.svg", "assets/unrelated-curried.svg"))
      ForwardCard(val="assets/forwarded.svg", onSend=setImage)
      ForwardCard(val="assets/not-an-image-prop.svg", onSend=setCaption)
      for p in firstPhotos key=p.id:
        row:
          image p.file alt=p.id width=24 height=24
      for p in secondPhotos key=p.id:
        row:
          image p.file alt=p.id width=24 height=24
      for p in slotPhotos key=p.id:
        FrameBox():
          row:
            image p.file alt=p.id width=24 height=24
      for pic, i in mappedPics key=i:
        image pic alt="Mapped" width=24 height=24
      for rp, i in remotePhotos key=i:
        image rp.file alt="Remote" width=24 height=24

component AvatarCard(src: string, onPick: action):
  view:
    row:
      image src alt="Avatar" width=24 height=24
      button press=onPick:
        text "Use"

component ForwardCard(val: string, onSend: action(string)):
  view:
    button press=onSend(val):
      text val

component FrameBox:
  slot
  view:
    column:
      children
"#,
    );
    let rich_env = build(&rich, &rich_out);
    assert_eq!(
        rich_env.exit_code, 0,
        "rich dynamic asset build must succeed without failing on unrelated literals or HTTP args: {:?}",
        rich_env.findings
    );
    for stem in [
        "fallback",
        "first",
        "second",
        "card",
        "card2",
        "picked",
        "slot_item",
        "curried",
        "suffixed",
        "dyn_suffix",
        "lit_query",
        "stricon",
        "lowered",
        "forwarded",
        "map_a",
        "map_b",
    ] {
        let _ = published_asset(&rich_out, stem, "svg");
    }

    // 4. Negative controls: each fixture first builds cleanly when its files exist, then removing
    //    the target asset produces the exact `Cannot open local asset ...` diagnostic.
    let bad_second = tmp.path().join("missing-second-loop");
    let bad_second_ok_out = tmp.path().join("bad-second-ok-dist");
    let bad_second_out = tmp.path().join("bad-second-dist");
    write_file(
        &bad_second,
        "app.json",
        r#"{"name":"Second","lang":"en","app":{"id":"dev.exact.second","name":"Second"}}"#,
    );
    write_file(&bad_second, "assets/first.svg", svg);
    write_file(&bad_second, "assets/second-loop.svg", svg);
    write_file(
        &bad_second,
        "app.contract",
        r#"type Photo = { id: string, file: string }
routes nav:
  home "/" render=build
component App:
  state a: Photo[] = [Photo(id="a", file="assets/first.svg")]
  state b: Photo[] = [Photo(id="b", file="assets/second-loop.svg")]
  action noop:
    a = a
  view:
    column:
      button press=noop:
        text "Refresh"
      for p in a key=p.id:
        row:
          image p.file alt=p.id width=24 height=24
      for p in b key=p.id:
        row:
          image p.file alt=p.id width=24 height=24
"#,
    );
    let second_ok = build(&bad_second, &bad_second_ok_out);
    assert_eq!(
        second_ok.exit_code, 0,
        "second-loop fixture must build cleanly when both files exist: {:?}",
        second_ok.findings
    );
    std::fs::remove_file(bad_second.join("assets/second-loop.svg")).unwrap();
    let refused_second = build(&bad_second, &bad_second_out);
    assert_ne!(
        refused_second.exit_code, 0,
        "missing asset in second loop with interned bytecode must be refused"
    );
    assert!(
        refused_second.findings.iter().any(|f| f
            .message
            .contains("Cannot open local asset assets/second-loop.svg")),
        "expected missing-file refusal for assets/second-loop.svg, got: {:?}",
        refused_second.findings
    );
    assert!(!bad_second_out.exists());

    let bad_fallback = tmp.path().join("missing-ternary-fallback");
    let bad_fallback_ok_out = tmp.path().join("bad-fallback-ok-dist");
    let bad_fallback_out = tmp.path().join("bad-fallback-dist");
    write_file(
        &bad_fallback,
        "app.json",
        r#"{"name":"Fallback","lang":"en","app":{"id":"dev.exact.fallback","name":"Fallback"}}"#,
    );
    write_file(&bad_fallback, "assets/ternary-fallback.svg", svg);
    write_file(
        &bad_fallback,
        "app.contract",
        r#"routes nav:
  home "/" render=build
component App:
  state useRemote = true
  state base = "http://127.0.0.1:4747"
  state fallback = "assets/ternary-fallback.svg"
  action toggle:
    useRemote = !useRemote
  view:
    column:
      button press=toggle:
        text "Toggle"
      image (useRemote ? `${base}/assets/remote/pic.png` : fallback) alt="Hero" width=32 height=32
"#,
    );
    let fallback_ok = build(&bad_fallback, &bad_fallback_ok_out);
    assert_eq!(
        fallback_ok.exit_code, 0,
        "ternary-fallback fixture must build cleanly when file exists: {:?}",
        fallback_ok.findings
    );
    let _ = published_asset(&bad_fallback_ok_out, "ternary-fallback", "svg");
    std::fs::remove_file(bad_fallback.join("assets/ternary-fallback.svg")).unwrap();
    let refused_fallback = build(&bad_fallback, &bad_fallback_out);
    assert_ne!(
        refused_fallback.exit_code, 0,
        "missing local fallback alongside Concat template must be refused"
    );
    assert!(
        refused_fallback.findings.iter().any(|f| f
            .message
            .contains("Cannot open local asset assets/ternary-fallback.svg")),
        "expected missing-file refusal for assets/ternary-fallback.svg, got: {:?}",
        refused_fallback.findings
    );
    assert!(!bad_fallback_out.exists());
}

#[test]
fn local_font_uses_the_published_asset_and_authored_weight_range() {
    use sha2::{Digest, Sha256};
    let app = fixture();
    let out = app.path().join("site");
    std::fs::write(
        app.path().join("assets/Book.ttf"),
        include_bytes!("fixtures/InterVariable.ttf").as_slice(),
    )
    .unwrap();
    std::fs::write(
        app.path().join("app.contract"),
        r#"font "Book"
  100 900 = "assets/Book.ttf"
component App
  view
    text "Chapter one" font-family="Book"
"#,
    )
    .unwrap();
    let result = build(app.path(), &out);
    assert_eq!(result.exit_code, 0, "{:?}", result.findings);
    let font = published_asset(&out, "Book", "woff2");
    let html = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert!(html.contains(&format!(
        "@font-face{{font-family:\"Book\";src:url(\"/assets/{}\") format(\"woff2\");font-weight:100 900;",
        font.file_name().unwrap().to_str().unwrap()
    )));
    let woff2 = std::fs::read(&font).unwrap();
    let hash = format!("{:x}", Sha256::digest(&woff2));
    assert_eq!(font, out.join(format!("assets/Book.{}.woff2", &hash[..12])));
    let published = result
        .artifacts
        .iter()
        .find(|a| Path::new(&a.path) == font)
        .unwrap();
    assert_eq!(published.revision, hash);
    assert_eq!(&woff2[..4], b"wOF2");
    assert!(woff2.len() < include_bytes!("fixtures/InterVariable.ttf").len() / 2);
}

#[test]
fn seeded_malformed_font_fails_before_publication() {
    let app = fixture();
    let out = app.path().join("site");
    std::fs::write(
        app.path().join("app.contract"),
        r#"font "Book" = "assets/Book.ttf"
component App:
  view:
    text "Chapter one" font-family="Book"
"#,
    )
    .unwrap();
    for bytes in [b"junk" as &[u8], &[0; 12], b"OTTO\0\0\0\0\0\0\0\0"] {
        std::fs::write(app.path().join("assets/Book.ttf"), bytes).unwrap();
        let refused = build(app.path(), &out);
        assert_ne!(refused.exit_code, 0, "{bytes:?}");
        assert!(refused.findings[0].message.contains("assets/Book.ttf"));
        assert!(!out.exists());
    }
}
