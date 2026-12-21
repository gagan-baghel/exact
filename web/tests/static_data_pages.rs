//! End-to-end and W1 seeded-failure tests for LLP 1234 (static `data`) + LLP 1235
//! (data-driven static route prerendering, closed-domain parity, settled Markdown,
//! mixed-site 0-JS delivery, and `--previous` URL continuity).

use exact_static_web::{build, build_record::Recording, build_recorded, Build};
use std::fs;
use std::path::Path;

fn write(dir: &Path, rel: &str, body: &str) {
    let p = dir.join(rel);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&p, body).unwrap();
}

#[test]
fn seeded_static_blog_data_pages_markdown_exact_path_zero_js() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let out = tmp.path().join("out");

    write(
        &app,
        "app.json",
        r#"{
  "name": "Field Notes",
  "lang": "en",
  "web_host": "exact-path",
  "app": { "id": "dev.exact.fieldnotes", "name": "Field Notes" }
}"#,
    );
    write(
        &app,
        "articles.json",
        r###"[
  {
    "slug": "layout-solvers",
    "title": "Layout Solvers",
    "summary": "Deterministic layout across targets",
    "body": "## Solvers\n\nDeterministic **flex** and `grid` layout."
  },
  {
    "slug": "state-machines",
    "title": "State Machines",
    "summary": "Closed typed states",
    "body": "## States\n\nEvery transition is *explicit*."
  }
]"###,
    );
    write(
        &app,
        "app.contract",
        r#"type Article = {
  slug: string,
  title: string,
  summary: string,
  body: string,
}

data articles: Article[] from "./articles.json"

routes nav:
  home "/" render=build HomePage
  article "/articles/:slug" render=build pages=articles.map(a => a.slug) ArticlePage
  notfound render=build NotFoundPage

component App:
  view:
    column:
      outlet

component HomePage:
  view:
    main:
      head(title="Field Notes", description="Static blog")
      h1("Field Notes")
      for a in articles key=a.slug:
        link(href=path("article", a.slug)):
          text(a.title)

component ArticlePage(slug: string):
  derive article = articles.find(a => a.slug == slug)
  view:
    match article:
      some(a):
        article:
          head(title=a.title, description=a.summary)
          h1(a.title)
          text(a.body, markup="markdown")
          link(href=path("home")):
            text("Back home")
      none:
        h1("Not found")

component NotFoundPage:
  view:
    main:
      head(title="Missing")
      h1("Page missing")
"#,
    );

    let env = build(&Build {
        app: app.clone(),
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "build failed: {:?}", env.findings);
    assert_eq!(
        env.result["enumerated_urls"],
        serde_json::json!(["/articles/layout-solvers", "/articles/state-machines"])
    );

    // Exact-path files exist with 0 <script> tags on every page.
    for rel in [
        "index.html",
        "articles/layout-solvers/index.html",
        "articles/state-machines/index.html",
        "404.html",
    ] {
        let html =
            fs::read_to_string(out.join(rel)).unwrap_or_else(|e| panic!("missing {rel}: {e}"));
        assert!(
            !html.contains("<script"),
            "{rel} must ship 0 B JS (no <script> tag):\n{html}"
        );
    }

    let home = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(home.contains("href=\"/articles/layout-solvers\""));
    assert!(home.contains("href=\"/articles/state-machines\""));

    let solver = fs::read_to_string(out.join("articles/layout-solvers/index.html")).unwrap();
    assert!(solver.contains("<title>Layout Solvers</title>"));
    assert!(solver.contains("Deterministic layout across targets"));
    assert!(solver.contains("Solvers"));
    assert!(solver.contains("font-weight:700"));
    assert!(solver.contains("ui-monospace,monospace"));
    assert!(!solver.contains("**flex**"), "Markdown must be rendered");

    let machines = fs::read_to_string(out.join("articles/state-machines/index.html")).unwrap();
    assert!(machines.contains("<title>State Machines</title>"));
    assert!(machines.contains("font-style:italic"));

    // Editing `articles.json` changes `inputs_sha256` (cache invalidation seed).
    let hash1 = env.receipt.input["inputs_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    write(
        &app,
        "articles.json",
        r###"[
  {
    "slug": "layout-solvers",
    "title": "Layout Solvers (Updated)",
    "summary": "Deterministic layout across targets",
    "body": "## Solvers\n\nUpdated body."
  },
  {
    "slug": "state-machines",
    "title": "State Machines",
    "summary": "Closed typed states",
    "body": "## States\n\nEvery transition is *explicit*."
  }
]"###,
    );
    let out2 = tmp.path().join("out2");
    let env2 = build(&Build {
        app: app.clone(),
        out: out2,
        development: false,
        fragment: None,
    });
    assert_eq!(env2.exit_code, 0, "{:?}", env2.findings);
    let hash2 = env2.receipt.input["inputs_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(hash1, hash2, "editing data JSON must change inputs_sha256");
}

#[test]
fn in_tree_static_blog_fixture_publishes_zero_js_exact_path_articles() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/web-fixture/static-blog");
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("site");
    let env = build(&Build {
        app: fixture,
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "fixture build failed: {:?}", env.findings);
    assert_eq!(
        env.result["enumerated_urls"],
        serde_json::json!(["/articles/layout-solvers", "/articles/state-machines"])
    );
    for rel in [
        "index.html",
        "articles/layout-solvers/index.html",
        "articles/state-machines/index.html",
        "404.html",
    ] {
        let html = fs::read_to_string(out.join(rel)).unwrap();
        assert!(!html.contains("<script"), "{rel} must ship 0 B JS");
    }
    let solver = fs::read_to_string(out.join("articles/layout-solvers/index.html")).unwrap();
    assert!(solver.contains("<title>Layout Solvers</title>"));
    assert!(!solver.contains("Static Blog Fixture"));
    assert!(solver.contains("font-weight:700"));
}

#[test]
fn seeded_previous_build_url_continuity_refuses_dropped_slug_until_redirect_added() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let v1_out = tmp.path().join("v1");
    let v2_out = tmp.path().join("v2");
    let v3_out = tmp.path().join("v3");

    write(
        &app,
        "app.json",
        r#"{"name":"Docs","app":{"id":"dev.exact.docs","name":"Docs"}}"#,
    );
    write(&app, "slugs.json", r#"["intro", "guide"]"#);
    let base_contract = r#"data slugs: string[] from "./slugs.json"
routes nav:
  home "/" render=build
  doc "/docs/:slug" render=build pages=slugs
  notfound render=build
component App:
  view:
    column:
      text(top(nav).url)
"#;
    write(&app, "app.contract", base_contract);

    // 1. Build v1 with receipt recording (`enumerated_urls` stored in sidecar).
    let rec1 = Recording {
        toolchain: "test-toolchain-1",
        previous: None,
        app_source_maps: false,
    };
    let res1 = build_recorded(
        &Build {
            app: app.clone(),
            out: v1_out.clone(),
            development: false,
            fragment: None,
        },
        Some(&rec1),
    );
    assert_eq!(res1.exit_code, 0, "v1 failed: {:?}", res1.findings);

    // 2. Remove `"intro"` from `slugs.json` without a redirect -> `--previous v1` MUST refuse!
    write(&app, "slugs.json", r#"["guide"]"#);
    let rec2 = Recording {
        toolchain: "test-toolchain-1",
        previous: Some(&v1_out),
        app_source_maps: false,
    };
    let res2 = build_recorded(
        &Build {
            app: app.clone(),
            out: v2_out.clone(),
            development: false,
            fragment: None,
        },
        Some(&rec2),
    );
    assert_ne!(res2.exit_code, 0, "dropping URL without redirect must fail");
    assert!(
        res2.findings.iter().any(|f| f.id == "web.url-continuity"),
        "expected web.url-continuity finding, got: {:?}",
        res2.findings
    );
    assert!(!v2_out.exists(), "refused build must not publish out dir");

    // 3. Add `redirect "/docs/intro" -> home` -> `--previous v1` MUST pass!
    write(
        &app,
        "app.contract",
        r#"data slugs: string[] from "./slugs.json"
routes nav:
  home "/" render=build
  doc "/docs/:slug" render=build pages=slugs
  redirect "/docs/intro" -> home
  notfound render=build
component App:
  view:
    column:
      text(top(nav).url)
"#,
    );
    let res3 = build_recorded(
        &Build {
            app: app.clone(),
            out: v3_out.clone(),
            development: false,
            fragment: None,
        },
        Some(&rec2),
    );
    assert_eq!(
        res3.exit_code, 0,
        "redirected dropped URL should pass: {:?}",
        res3.findings
    );
    assert!(v3_out.join("docs/guide/index.html").exists());
}

#[test]
fn seeded_mixed_static_pages_and_interactive_counter_keeps_articles_zero_js() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let out = tmp.path().join("out");

    write(
        &app,
        "app.json",
        r#"{"name":"Mixed","app":{"id":"dev.exact.mixed","name":"Mixed"}}"#,
    );
    write(
        &app,
        "articles.json",
        r#"[
  {"slug": "intro", "title": "Intro", "body": "Hello **world**"},
  {"slug": "guide", "title": "Guide", "body": "Read *more*"}
]"#,
    );
    write(
        &app,
        "app.contract",
        r#"type Article = {
  slug: string,
  title: string,
  body: string,
}
data articles: Article[] from "./articles.json"

routes nav:
  home "/" render=build
  article "/articles/:slug" render=build pages=articles.map(a => a.slug)
  counter "/counter" render=build
  notfound render=build

component App:
  state count = 0
  state draft = ""
  action edit(value: string):
    draft = value
  action inc:
    count = count + 1
  derive currentArticle = articles.find(a => a.slug == top(nav).params.slug)
  view:
    column:
      if top(nav).name == "home":
        h1("Home")
        link(href=path("article", "intro")):
          text("Read intro")
        link(href=path("counter")):
          text("Counter")
      elif top(nav).name == "article":
        match currentArticle:
          some(a):
            article:
              head(title=a.title)
              h1(a.title)
              text(a.body, markup="markdown")
          none:
            h1("Missing")
      elif top(nav).name == "counter":
        h1("Counter")
        text(`${count}`)
        button("Add", press=inc)
        textarea id="draft" aria-label="Draft" value=draft markup="markdown" input=edit
      else:
        h1("Not found")
"#,
    );

    let env = build(&Build {
        app,
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "mixed build failed: {:?}", env.findings);

    // Home and enumerated articles ship 0 B JS!
    for rel in [
        "index.html",
        "articles/intro/index.html",
        "articles/guide/index.html",
    ] {
        let html = fs::read_to_string(out.join(rel)).unwrap();
        assert!(
            !html.contains("<script"),
            "static page {rel} in mixed app must have 0 <script> tags:\n{html}"
        );
    }

    let counter = fs::read_to_string(out.join("counter/index.html")).unwrap();
    assert!(counter.contains("<script"), "counter must stay interactive");
    assert!(
        counter.contains("data-exact-editor"),
        "missing Markdown editor"
    );

    // `routes.json` omits wildcard `/articles/:slug` and includes concrete exact URLs!
    let routes_json: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(out.join("routes.json")).unwrap()).unwrap();
    assert!(
        !routes_json
            .iter()
            .any(|r| r.get("pattern").and_then(|v| v.as_str()) == Some("/articles/:slug")),
        "routes.json must omit wildcard pattern for static pages route: {routes_json:?}"
    );
    assert!(
        routes_json
            .iter()
            .any(|r| r["url"] == "/articles/intro" && r["document"] == "articles/intro/index.html"),
        "routes.json must include concrete static page row: {routes_json:?}"
    );
}

#[test]
fn seeded_route_codec_closed_domain_matches_rust_including_empty_pages() {
    let source = r#"routes nav:
  home "/" render=build
  article "/articles/:slug" render=build pages=["intro", "guide"]
  empty "/empty/:slug" render=build pages=[]
  notfound render=build
component App:
  state count = 0
  action inc:
    count = count + 1
  view:
    column:
      text(top(nav).url)
      button("inc", press=inc)
"#;
    let compiled = contract::compile(source).expect("compile");
    let codec_js = {
        // Verify via a real build (both default split and unsplit ColdEntries::Full) that emits
        // the client route codec JS on a live app.
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("app");
        let out = tmp.path().join("out");
        write(
            &app,
            "app.json",
            r#"{"name":"Codec","app":{"id":"dev.exact.codec","name":"Codec"}}"#,
        );
        write(&app, "app.contract", source);
        let env = build(&Build {
            app: app.clone(),
            out: out.clone(),
            development: false,
            fragment: None,
        });
        assert_eq!(env.exit_code, 0, "{:?}", env.findings);
        // Empty `pages=[]` emits zero `/empty/...` files; `/articles/intro` and `/articles/guide` exist.
        assert!(out.join("articles/intro/index.html").exists());
        assert!(out.join("articles/guide/index.html").exists());
        assert!(!out.join("empty").exists());
        // Extract the self-contained inline codec script via ColdEntries::Full so Bun evaluates
        // the exact emitted `routeRows`/`routeURL` block directly, while also asserting the
        // default split build carries the same closed-pages guard.
        if let Some(cont) = env.result["regions"]["continuation"].as_str() {
            let cont_js = fs::read_to_string(out.join(cont.trim_start_matches('/'))).unwrap();
            assert!(
                cont_js.contains("r.pages.includes(segments[i])"),
                "split runtime must enforce closed static pages"
            );
        }
        let full_out = tmp.path().join("full");
        let full_env = exact_static_web::build_with_cold_entries(
            &Build {
                app,
                out: full_out.clone(),
                development: false,
                fragment: None,
            },
            exact_static_web::ColdEntries::Full,
        );
        assert_eq!(full_env.exit_code, 0, "{:?}", full_env.findings);
        let html = fs::read_to_string(full_out.join("index.html")).unwrap();
        let start = html.rfind("<script>").expect("live route script") + "<script>".len();
        let end = html[start..].find("</script>").unwrap() + start;
        html[start..end].to_string()
    };

    // Extract the `routeURL` definitions from the emitted inline script and evaluate in bun.
    assert!(
        codec_js.contains(r#""pages":["intro","guide"]"#)
            && codec_js.contains(r#""pages":[]"#)
            && codec_js.contains("r.pages.includes(segments[i])"),
        "emitted JS codec must enforce closed static pages: {codec_js}"
    );
    let _ = compiled;

    let marker = "function routeURL(";
    let idx = codec_js.find("const {routeRows").expect("routeRows const");
    let fn_end = codec_js[idx..]
        .find("let nav;")
        .or_else(|| codec_js[idx..].find("function routeMove("))
        .unwrap_or(codec_js.len() - idx)
        + idx;
    assert!(codec_js[idx..fn_end].contains(marker));
    let snippet = &codec_js[idx..fn_end];
    let script = format!(
        r#"{snippet}
const cases = ["/articles/intro", "/articles/guide", "/articles/missing", "/empty/anything", "/"];
const out = cases.map(u => {{
  const d = routeURL(u, true);
  return [u, d.row.name];
}});
console.log(JSON.stringify(out));
"#
    );
    let run = std::process::Command::new("bun")
        .args(["-e", &script])
        .output()
        .expect("run bun closed-domain codec check");
    assert!(
        run.status.success(),
        "bun failed: {}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let rows: Vec<(String, String)> = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(
        rows,
        vec![
            ("/articles/intro".into(), "article".into()),
            ("/articles/guide".into(), "article".into()),
            ("/articles/missing".into(), "notfound".into()),
            ("/empty/anything".into(), "notfound".into()),
            ("/".into(), "home".into()),
        ]
    );
}

#[test]
fn static_publication_serves_interactive_pages_prerendered_routes() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let out = tmp.path().join("dist");

    write(
        &app,
        "app.json",
        r#"{"name":"Recipes","lang":"en","app":{"id":"dev.exact.recipes","name":"Recipes"}}"#,
    );
    write(
        &app,
        "recipes.json",
        r#"[{"slug":"miso-ramen","title":"Miso Ramen"},{"slug":"overnight-oats","title":"Overnight Oats"}]"#,
    );
    write(
        &app,
        "app.contract",
        r#"type Recipe = { slug: string, title: string }
data recipes: Recipe[] from "./recipes.json"
routes nav:
  home "/" render=build
  recipe "/recipes/:slug" render=build pages=recipes.map(r => r.slug)
  notfound render=build
  redirect "/old/:slug" -> recipe status=301

component App:
  state scale = 1
  action double:
    scale = scale * 2
  derive active = recipes.find(r => r.slug == top(nav).params.slug)
  view:
    column:
      if top(nav).name == "home":
        h1("Recipes")
        for r in recipes key=r.slug:
          link(href=path("recipe", r.slug)):
            text(r.title)
      elif top(nav).name == "recipe":
        match active:
          some(r):
            h1(r.title)
            text(`${scale}x`)
            button("Double", press=double)
          none:
            h1("Missing")
      else:
        h1("Not found")
"#,
    );

    let env = build(&Build {
        app,
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "{:?}", env.findings);
    let envelope_path = tmp.path().join("dist.json");
    fs::write(&envelope_path, serde_json::to_string(&env).unwrap()).unwrap();

    let serve_mod = Path::new(env!("CARGO_MANIFEST_DIR")).join("serve/static-publication.mjs");
    let check = format!(
        r#"import {{ staticPublication }} from {mod_path};
const resolveRoute = staticPublication({dist});
const old = await resolveRoute('/old/miso-ramen?q=1');
if (old.status !== 301 || old.redirect !== '/recipes/miso-ramen?q=1') throw Error('expected recipe redirect, got ' + old.status + ' ' + old.redirect);
const hit = await resolveRoute('/recipes/miso-ramen');
if (!hit || hit.status !== 200 || hit.found?.route !== '/recipes/miso-ramen/index.html') throw Error('expected 200 for /recipes/miso-ramen: ' + JSON.stringify(hit));
if (!hit.found.hash?.equals(Bun.SHA256.hash(hit.found.body))) throw Error('missing verified response digest');
const miss = await resolveRoute('/recipes/nonexistent');
if (!miss || miss.status !== 404) throw Error('expected 404 for unknown slug: ' + JSON.stringify(miss));
"#,
        mod_path = serde_json::to_string(serve_mod.to_str().unwrap()).unwrap(),
        dist = serde_json::to_string(out.to_str().unwrap()).unwrap(),
    );
    let run = std::process::Command::new("bun")
        .args(["-e", &check])
        .output()
        .expect("run bun staticPublication check");
    assert!(
        run.status.success(),
        "staticPublication failed on interactive pages= publication:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn bare_hr_emits_layout_default_rule_and_tabpanel_covering_css_is_scoped() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let out = tmp.path().join("dist");
    write(
        &app,
        "app.json",
        r#"{"name":"HrTest","lang":"en","app":{"id":"dev.exact.hr","name":"HrTest"}}"#,
    );
    write(
        &app,
        "app.contract",
        r#"routes nav:
  home "/" render=build

component App:
  view:
    column:
      text("Above")
      hr
      text("Below")
"#,
    );
    let env = build(&Build {
        app,
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "{:?}", env.findings);
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(
        html.contains("data-exact-layout=\"r\"")
            && html.contains(":where([data-exact-layout=r]){width:100%}"),
        "bare <hr> must emit LayoutDefaults rule r: {html}"
    );
    assert!(
        !html.contains("[role=tabpanel]:has"),
        "non-tabpanel page must pay 0 B for tabpanel covering CSS"
    );

    // Tabpanel app gets the pointer-events:none covering CSS rule.
    let tab_app = tmp.path().join("tabs");
    let tab_out = tmp.path().join("tabs-dist");
    write(
        &tab_app,
        "app.json",
        r#"{"name":"Tabs","lang":"en","app":{"id":"dev.exact.tabs","name":"Tabs"}}"#,
    );
    write(
        &tab_app,
        "app.contract",
        r#"routes nav:
  tab first "/"
  tab second "/second"

component App:
  action pick(t: string):
    nav = select(nav, t)
  view:
    column position="relative" height=300:
      row role="tablist":
        button role="tab" aria-controls="panel-first" aria-selected=(nav.tab == "first") press=pick("first"):
          text("First")
        button role="tab" aria-controls="panel-second" aria-selected=(nav.tab == "second") press=pick("second"):
          text("Second")
      for tab in nav.tabs key=tab.name:
        column role="tabpanel" id=`panel-${tab.name}` position="absolute" inset=0:
          for entry in tab.stack key=entry.id:
            column navigationKey=`${entry.id}`:
              text(entry.name)
"#,
    );
    let tab_env = build(&Build {
        app: tab_app,
        out: tab_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(tab_env.exit_code, 0, "{:?}", tab_env.findings);
    let tab_html = fs::read_to_string(tab_out.join("index.html")).unwrap();
    assert!(
        tab_html.contains(
            r#"[role=tabpanel]:has(>[data-route-pane=""][inert]):not(:has(>[data-route-pane]:not([data-route-pane=""][inert]))){pointer-events:none!important}"#
        ),
        "tabpanel page must emit the pointer rule for a fully covered tab panel: {tab_html}"
    );
}

#[test]
fn wave4_web_fixes_static_nav_push_routes_modal_dynamic_assets_and_persist() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. Interactive `pages=` route with `nav = push(nav, url)` keeps sibling static route arms.
    let nav_app = tmp.path().join("nav-app");
    let nav_out = tmp.path().join("nav-dist");
    write(
        &nav_app,
        "app.json",
        r#"{"name":"NavMix","lang":"en","app":{"id":"dev.exact.navmix","name":"NavMix"}}"#,
    );
    write(
        &nav_app,
        "items.json",
        r#"[{"slug":"a","title":"Item A"},{"slug":"b","title":"Item B"}]"#,
    );
    write(
        &nav_app,
        "app.contract",
        r#"type Item = { slug: string, title: string }
data items: Item[] from "./items.json"
routes nav:
  home "/" render=build
  about "/about" render=build
  item "/items/:slug" render=build pages=items.map(x => x.slug)
  notfound render=build

component App:
  state count = 1
  action follow(url: string):
    nav = push(nav, url)
  action inc:
    count = count + 1
  view:
    column:
      link(href=path("about"), press=follow(path("about"))):
        text("About")
      if top(nav).name == "about":
        text("About Body", testId="about-body")
      elif top(nav).name == "item":
        text(`${count}`)
        button("Inc", press=inc)
      else:
        text("Home Body")
"#,
    );
    let env = build(&Build {
        app: nav_app,
        out: nav_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "nav mix failed: {:?}", env.findings);
    let mut item_bundle = fs::read_to_string(nav_out.join("items/a/index.html")).unwrap();
    if let Ok(entries) = fs::read_dir(nav_out.join("regions")) {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "js") {
                item_bundle.push_str(&fs::read_to_string(e.path()).unwrap());
            }
        }
    }
    assert!(
        item_bundle.contains("about-body"),
        "interactive pages= route with push(nav, url) must retain sibling route arms so navigation never renders blank"
    );

    // 2. Non-tab single-root push/pop stack + navigationPresentation="modal".
    let modal_app = tmp.path().join("modal-app");
    let modal_out = tmp.path().join("modal-dist");
    write(
        &modal_app,
        "app.json",
        r#"{"name":"ModalApp","lang":"en","app":{"id":"dev.exact.modalapp","name":"ModalApp"}}"#,
    );
    write(
        &modal_app,
        "app.contract",
        r#"routes nav:
  home "/":
    composer "/new"

component App:
  action openModal:
    nav = push(nav, path("composer"))
  action closeModal:
    nav = back(nav)
  view:
    column position="relative" height=300:
      for entry in stack(nav) key=entry.id:
        column navigationKey=`${entry.id}` navigationPresentation=(entry.name == "composer" ? "modal" : "") position="absolute" inset=0:
          if entry.name == "home":
            button("Open", press=openModal)
          else:
            text("Composer Sheet")
            button("Close", press=closeModal)
"#,
    );
    let env = build(&Build {
        app: modal_app,
        out: modal_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        env.exit_code, 0,
        "modal/push build failed: {:?}",
        env.findings
    );
    let modal_html = fs::read_to_string(modal_out.join("index.html")).unwrap();
    assert!(
        modal_html.contains("data-route-modal")
            && modal_html.contains("Escape")
            && modal_html.contains("aria-modal"),
        "modal route must project data-route-modal, aria-modal, and Escape dismissal: {modal_html}"
    );

    // 3. Dynamic data-driven local assets (`image p.file`) are collected and rewritten via $image().
    let img_app = tmp.path().join("img-app");
    let img_out = tmp.path().join("img-dist");
    write(
        &img_app,
        "app.json",
        r#"{"name":"Gallery","lang":"en","app":{"id":"dev.exact.gallery","name":"Gallery"}}"#,
    );
    let png_1x1: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    fs::create_dir_all(img_app.join("assets")).unwrap();
    fs::write(img_app.join("assets/sunrise.png"), png_1x1).unwrap();
    write(
        &img_app,
        "app.contract",
        r#"type Photo = { id: string, file: string }
routes nav:
  home "/" render=build
component App:
  state photos: Photo[] = [Photo(id="s", file="assets/sunrise.png")]
  state active = "s"
  derive visible = photos.slice(0, 8).filter(p => p.id == active)
  action flip:
    active = "s"
  view:
    column:
      for p in visible key=p.id:
        image p.file aria-label=p.id width=40 height=40
      button("Refresh", press=flip)
"#,
    );
    let env = build(&Build {
        app: img_app,
        out: img_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        env.exit_code, 0,
        "dynamic asset build failed: {:?}",
        env.findings
    );
    let assets_dir: Vec<_> = fs::read_dir(img_out.join("assets"))
        .expect("assets directory published")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        assets_dir
            .iter()
            .any(|name| name.starts_with("sunrise.") && name.ends_with(".png")),
        "dynamic image p.file must publish hashed sunrise asset: {assets_dir:?}"
    );
    let img_html = fs::read_to_string(img_out.join("index.html")).unwrap();
    assert!(
        img_html.contains("assets/sunrise.png"),
        "$image runtime must rewrite local assets/sunrise.png to hashed asset URL"
    );

    let (setup, lookup) = img_html.split_once("function $image(").unwrap();
    assert!(setup.contains("const $imageAssets="));
    assert!(lookup.starts_with("s)") && lookup.contains("$imageAssets[k]"));

    // 4. Root `state ... persist` hydrates and saves fail-closed via localStorage (verified in Bun).
    let persist_app = tmp.path().join("persist-app");
    let persist_out = tmp.path().join("persist-dist");
    write(
        &persist_app,
        "app.json",
        r#"{"name":"Prefs","lang":"en","app":{"id":"dev.exact.prefs","name":"Prefs"}}"#,
    );
    write(
        &persist_app,
        "app.contract",
        r#"component App:
  state darkMode = false persist
  state tags: string[] = [] persist
  action toggle:
    let next = !darkMode
    darkMode = next
    tags = next ? ["night"] : []
  view:
    column:
      text (darkMode ? "Dark" : "Light")
      button("Toggle", press=toggle)
"#,
    );
    let env = build(&Build {
        app: persist_app,
        out: persist_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "persist build failed: {:?}", env.findings);
    let persist_html = fs::read_to_string(persist_out.join("index.html")).unwrap();
    assert!(
        persist_html.contains("exact:persist:v1:")
            && persist_html.contains("persistHydrate(")
            && persist_html.contains("persistSave()"),
        "persisted state app must emit localStorage hydrate/save runtime: {persist_html}"
    );
    // Extract inline persist runtime helpers and verify fail-closed hydration in Bun.
    let start = persist_html.find("const PERSIST_PRE=").unwrap();
    let end = persist_html[start..].find("let s0=").unwrap() + start;
    let helper_js = &persist_html[start..end];
    let bun_check = format!(
        r#"const store = new Map();
globalThis.localStorage = {{
  getItem: k => store.has(k) ? store.get(k) : null,
  setItem: (k, v) => store.set(k, String(v)),
}};
let s0 = false, s1 = [];
const read = () => [s0, s1];
{helper_js}
if (persistHydrate(0, false) !== false) throw Error('default false');
persistHydrate(1, []);
persistSave();
if (store.size) throw Error('untouched defaults written');
s0 = true; s1 = ['night']; persistSave();
if (persistHydrate(0, false) !== true) throw Error('hydrated true');
if (JSON.stringify(persistHydrate(1, [])) !== '["night"]') throw Error('hydrated list');
store.set(PERSIST_PRE + 'tags', '["peer"]');
s1 = ['night'];
s0 = false;
const write = localStorage.setItem;
localStorage.setItem = () => {{ throw Error('quota'); }};
persistSave();
localStorage.setItem = write;
persistSave();
if (store.get(PERSIST_PRE + 'darkMode') !== 'false') throw Error('failed write not retried');
if (store.get(PERSIST_PRE + 'tags') !== '["peer"]') throw Error('unchanged list overwrote peer');
// Corrupt / wrong-type values must fail closed to defaults:
store.set(PERSIST_PRE + 'darkMode', '"not-a-bool"');
store.set(PERSIST_PRE + 'tags', '[123]');
if (persistHydrate(0, false) !== false) throw Error('type mismatch bool must fall back');
if (JSON.stringify(persistHydrate(1, [])) !== '[]') throw Error('type mismatch list must fall back');
store.set(PERSIST_PRE + 'darkMode', '{{bad-json');
if (persistHydrate(0, false) !== false) throw Error('corrupt json must fall back');
"#
    );
    let run = std::process::Command::new("bun")
        .args(["-e", &bun_check])
        .output()
        .expect("run bun persist check");
    assert!(
        run.status.success(),
        "bun persist check failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn general_app_ts_module_emits_browser_esm_and_refuses_impure_globals() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("ts-scorer");
    let out = tmp.path().join("dist");

    write(
        &app,
        "app.json",
        r#"{"name":"Scorer","app":{"id":"dev.exact.scorer","name":"Scorer"}}"#,
    );
    write(
        &app,
        "app.ts",
        r#"export interface ScoreResult {
  score: number;
  label: string;
}

export function scorePassword(pw: string): ScoreResult {
  const n = pw.length;
  return n >= 8
    ? { score: 4, label: "Strong" }
    : { score: 1, label: "Weak" };
}
"#,
    );
    write(
        &app,
        "app.contract",
        r#"routes nav:
  home "/" render=build

type ScoreResult = {
  score: number,
  label: string,
}

component App:
  state draft = "CorrectHorse99!"
  resource result = scorePassword(draft) as shape ScoreResult else empty()
  action setWeak:
    draft = "abc"
  view:
    main:
      text result.label testId="score-label"
      text `${result.score}` testId="score-num"
      button("Weak", press=setWeak, testId="btn-weak")
"#,
    );

    let env = build(&Build {
        app: app.clone(),
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        env.exit_code, 0,
        "general app.ts build failed: {:?}",
        env.findings
    );

    let assets_dir = out.join("assets");
    let mjs_path = fs::read_dir(&assets_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("mjs"))
        .expect("expected emitted assets/app.<hash>.mjs");
    let mjs_text = fs::read_to_string(&mjs_path).unwrap();
    assert!(
        !mjs_text.contains("interface ScoreResult") && !mjs_text.contains(": string"),
        "TypeScript syntax must be stripped from emitted ESM:\n{mjs_text}"
    );
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(
        html.contains("appEsmSync()") && html.contains("/assets/app."),
        "index.html must wire ESM loader and appEsmSync(): {html}"
    );

    // Verify the emitted ESM module executes cleanly in Bun.
    let bun_check = format!(
        r#"import {{ pathToFileURL }} from "url";
const mod = await import(pathToFileURL({:?}).href);
const a = mod.scorePassword("CorrectHorse99!");
const b = mod.scorePassword("abc");
if (a.score !== 4 || a.label !== "Strong") throw Error("unexpected strong: " + JSON.stringify(a));
if (b.score !== 1 || b.label !== "Weak") throw Error("unexpected weak: " + JSON.stringify(b));
"#,
        mjs_path.display().to_string()
    );
    let run = std::process::Command::new("bun")
        .args(["-e", &bun_check])
        .output()
        .expect("run bun esm check");
    assert!(
        run.status.success(),
        "bun esm check failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    // Impure app.ts (e.g., Date.now(), Math.random(), missing export) must be refused fail-closed.
    for (bad_name, bad_ts) in [
        (
            "date",
            "export function scorePassword(pw: string) { return { score: Date.now(), label: pw }; }",
        ),
        (
            "random",
            "export function scorePassword(pw: string) { return { score: Math.random(), label: pw }; }",
        ),
        (
            "missing",
            "export function otherFn(pw: string) { return { score: 1, label: pw }; }",
        ),
    ] {
        let bad_app = tmp.path().join(format!("bad-{bad_name}"));
        let bad_out = tmp.path().join(format!("bad-out-{bad_name}"));
        write(
            &bad_app,
            "app.json",
            r#"{"name":"Bad","app":{"id":"dev.exact.bad","name":"Bad"}}"#,
        );
        write(&bad_app, "app.ts", bad_ts);
        write(
            &bad_app,
            "app.contract",
            &fs::read_to_string(app.join("app.contract")).unwrap(),
        );
        let refused = build(&Build {
            app: bad_app,
            out: bad_out.clone(),
            development: false,
            fragment: None,
        });
        assert_ne!(
            refused.exit_code, 0,
            "impure/invalid app.ts `{bad_name}` must be refused"
        );
        assert!(!bad_out.exists(), "refused build must not write output");
    }

    // P9: apps/hello emits zero app.ts ESM runtime or asset files.
    let hello_out = tmp.path().join("hello-out");
    let hello = build(&Build {
        app: Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/hello"),
        out: hello_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(hello.exit_code, 0, "{:?}", hello.findings);
    let hello_html = fs::read_to_string(hello_out.join("index.html")).unwrap();
    assert!(!hello_html.contains("appEsmSync") && !hello_html.contains("$appMod"));
    assert!(!hello_out.join("assets").exists());
}

#[test]
fn bare_list_resource_with_mutation_and_split_virtualized_list_paint_on_load() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. Bare T[] resource + mutation refreshes <list_resource> must build (no "mutation routes" refusal).
    let list_app = tmp.path().join("list-mut");
    let list_out = tmp.path().join("list-mut-out");
    write(
        &list_app,
        "app.json",
        r#"{"name":"Tasks","app":{"id":"dev.exact.tasks","name":"Tasks"}}"#,
    );
    write(
        &list_app,
        "app.contract",
        r#"type Task = { id: string, title: string }
source listTasks() -> Task[]:
  url "https://api.example.com/tasks"
source createTask(title: string) -> Task:
  method "POST"
  url "https://api.example.com/tasks"
  body "json"
routes nav:
  home "/" render=build
  about "/about" render=build
component App:
  state draft = ""
  resource tasks = listTasks() as shape Task[] else empty()
  mutation added as shape Task refreshes tasks
  action setDraft(v: string):
    draft = v
  action submit:
    if draft != "":
      send added = createTask(draft)
      draft = ""
  view:
    main:
      if top(nav).name == "home":
        column:
          input value=draft input=setDraft aria-label="Draft"
          button press=submit:
            text "Add"
          for t in tasks key=t.id:
            text t.title
      else:
        text "About"
"#,
    );
    let env = build(&Build {
        app: list_app,
        out: list_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        env.exit_code, 0,
        "bare T[] resource + mutation must build: {:?}",
        env.findings
    );
    assert!(list_out.join("index.html").is_file());

    // 2. Virtualized list inside a multi-route regions-split build must not be deferred by coldPatch/tx_lazy
    // so initial rows mount on first paint without requiring a user click.
    let vlist_app = tmp.path().join("vlist-split");
    let vlist_out = tmp.path().join("vlist-split-out");
    write(
        &vlist_app,
        "app.json",
        r#"{"name":"Catalog","app":{"id":"dev.exact.catalog","name":"Catalog"}}"#,
    );
    let items_json: Vec<String> = (1..=40)
        .map(|i| format!(r#"{{"id":"b{i}","title":"Book {i}"}}"#))
        .collect();
    write(
        &vlist_app,
        "books.json",
        &format!("[{}]", items_json.join(",")),
    );
    write(
        &vlist_app,
        "app.contract",
        r#"type Book = { id: string, title: string }
data books: Book[] from "./books.json"
routes nav:
  home "/" render=build
  detail "/book/:id" render=build pages=books.map(b => b.id)
component App:
  state query = ""
  derive shown = query == "" ? books : books.filter(b => b.title.includes(query))
  action setQuery(v: string):
    query = v
  action openBook(id: string):
    nav = push(nav, path("detail", id))
  view:
    main:
      if top(nav).name == "home":
        column:
          input value=query input=setQuery aria-label="Search"
          list virtualized=true height=420 estimated-item-height=56 testId="books-list":
            for b in shown key=b.id:
              button press=openBook(b.id) testId=`book-${b.id}`:
                text b.title
      else:
        text "Detail"
"#,
    );
    let venv = build(&Build {
        app: vlist_app,
        out: vlist_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        venv.exit_code, 0,
        "virtualized list split build failed: {:?}",
        venv.findings
    );
    let html = fs::read_to_string(vlist_out.join("index.html")).unwrap();
    assert!(
        !html.contains("coldPatch=true"),
        "unbaked virtualized list must not use coldPatch=true (leaves empty placeholder on load)"
    );
    assert!(
        !html.contains("function _boot("),
        "unbaked virtualized list must not defer initial mount behind tx_lazy wake-up door"
    );
}

#[test]
fn dynamic_asset_collection_ignores_unrelated_text_and_remote_url_templates() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. Unrelated UI text starting with `assets/` and a remote template URL containing
    //    `/assets/product/` must NOT be treated as missing local asset files.
    let app = tmp.path().join("remote-template");
    let out = tmp.path().join("dist");
    write(
        &app,
        "app.json",
        r#"{"name":"Remote","lang":"en","app":{"id":"dev.exact.remote","name":"Remote"}}"#,
    );
    write(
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
    let env = build(&Build {
        app,
        out: out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        env.exit_code, 0,
        "remote image template and unrelated assets/ text must build cleanly: {:?}",
        env.findings
    );
    assert!(out.join("index.html").is_file());

    // 2. W1 negative control: a missing local asset actually reachable from a dynamic image
    //    binding is still refused fail-closed.
    let bad = tmp.path().join("missing-dynamic");
    let bad_out = tmp.path().join("bad-dist");
    write(
        &bad,
        "app.json",
        r#"{"name":"Missing","lang":"en","app":{"id":"dev.exact.missing","name":"Missing"}}"#,
    );
    write(
        &bad,
        "app.contract",
        r#"type Photo = { id: string, file: string }
routes nav:
  home "/" render=build
component App:
  state photos: Photo[] = [Photo(id="m", file="assets/does-not-exist.png")]
  view:
    column:
      for p in photos key=p.id:
        image p.file alt=p.id width=40 height=40
"#,
    );
    let refused = build(&Build {
        app: bad,
        out: bad_out.clone(),
        development: false,
        fragment: None,
    });
    assert_ne!(
        refused.exit_code, 0,
        "missing local asset referenced by dynamic image must still be refused"
    );
    assert!(!bad_out.exists(), "refused build must not publish output");
}

#[test]
fn static_web_surfaces_width_padding_warning_and_admits_readonly_search_param_resource() {
    let tmp = tempfile::tempdir().unwrap();

    // Layout warning: width="100%" + padding without box-sizing="border-box" emits layout_warnings note.
    let warn_app = tmp.path().join("warn-app");
    let warn_out = tmp.path().join("warn-dist");
    write(
        &warn_app,
        "app.json",
        r#"{"name":"Warn","lang":"en","app":{"id":"dev.exact.warn","name":"Warn"}}"#,
    );
    write(
        &warn_app,
        "app.contract",
        r#"routes nav:
  home "/" render=build
component App:
  view:
    column width="100%" padding=16:
      text "Hello"
"#,
    );
    let env = build(&Build {
        app: warn_app,
        out: warn_out,
        development: false,
        fragment: None,
    });
    assert_eq!(env.exit_code, 0, "{:?}", env.findings);
    assert!(
        env.findings.is_empty(),
        "warnings must not break findings.is_empty(): {:?}",
        env.findings
    );
    assert!(
        env.text.contains("lower-width-padding"),
        "build text must surface lower-width-padding warning: {}",
        env.text
    );
    assert!(
        env.result["layout_warnings"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "build result must include layout_warnings: {}",
        env.result
    );

    // Read-only query resource: read-only single-route searchParam(top(nav), ...) feeding a resource compiles without dummy action.
    let ro_app = tmp.path().join("ro-search-param");
    let ro_out = tmp.path().join("ro-dist");
    write(
        &ro_app,
        "app.json",
        r#"{"name":"RoParam","lang":"en","app":{"id":"dev.exact.roparam","name":"RoParam"}}"#,
    );
    write(
        &ro_app,
        "app.contract",
        r#"routes nav:
  home "/" render=build
  notfound render=build

type Payload = {
  seasonId: string,
}

source fetchStatus(nonce: string) -> Payload:
  url "http://127.0.0.1:4747/api/v1/pocket/status"
  header "X-AppBench-Run-Nonce" "{nonce}"

component App:
  derive runNonce = searchParam(top(nav), "runNonce")
  derive effective = runNonce == "" ? "default" : runNonce
  resource status = fetchStatus(effective) as shape Payload else empty()
  view:
    column:
      text status.seasonId
"#,
    );
    let ro_env = build(&Build {
        app: ro_app,
        out: ro_out.clone(),
        development: false,
        fragment: None,
    });
    assert_eq!(
        ro_env.exit_code, 0,
        "read-only searchParam + resource app must compile without a dummy action: {:?}",
        ro_env.findings
    );
    assert!(ro_out.join("index.html").is_file());
}

#[path = "support/app_imports.rs"]
mod app_imports;
