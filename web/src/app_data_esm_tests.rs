use super::*;

#[test]
fn local_ts_calls_bind_per_root_and_keep_import_aliases() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::write(
        root.join("app.json"),
        r#"{"app":{"id":"example.meter","name":"Meter"},"packages":["local/one","local/two"]}"#,
    )
    .unwrap();
    for slug in ["one", "two"] {
        let dir = root.join("modules").join(slug);
        fs::create_dir_all(dir.join("web")).unwrap();
        fs::write(dir.join("web/index.mjs"), "export async function read(){}").unwrap();
        fs::write(
            dir.join("module.contract"),
            "module:\n  async read(label: string) -> string\n",
        )
        .unwrap();
    }
    let app = root.join("app.ts");
    let source = r#"import {read as first} from 'local/one'
import {other} from './local/one'
export async function lookup():Promise<
    string> {
    return other(await first({label:"begin"}))
}
//# sourceMappingURL=untrusted.map
"#;
    fs::write(
        root.join("untrusted.map"),
        r#"{"version":3,"sources":["wrong.ts"],"mappings":"AAAA"}"#,
    )
    .unwrap();
    fs::write(&app, source).unwrap();
    fs::create_dir(root.join("local")).unwrap();
    fs::write(
        root.join("local/one.ts"),
        "import {read as second} from 'local/two'\nexport function other(label:string){return second({label})}",
    ).unwrap();
    fs::write(
        root.join("app.contract"),
        r#"component App:
  resource result = lookup() as shape string else empty()
  view:
    text "Demo"
"#,
    )
    .unwrap();
    let plan = contract::compile_path(&root.join("app.contract")).unwrap();
    let (_, m) = prepare(
        &root,
        &app,
        source.as_bytes().to_vec(),
        &["lookup".into()],
        &plan,
        &mut |p| p.canonicalize(),
        None,
    )
    .unwrap();
    let text = std::str::from_utf8(&m.assets[&m.asset_path]).unwrap();
    let mut maps = PrivateMaps::default();
    let (_, mapped) = prepare(
        &root,
        &app,
        source.as_bytes().to_vec(),
        &["lookup".into()],
        &plan,
        &mut |p| p.canonicalize(),
        Some(&mut maps),
    )
    .unwrap();
    assert_eq!(m.assets, mapped.assets);
    assert_eq!(maps.len(), 1);
    let entry = &maps[&m.asset_path];
    assert_eq!(
        entry["sha256"],
        format!("{:x}", Sha256::digest(text.as_bytes()))
    );
    let map = &entry["map"];
    assert!(map.get("sourcesContent").is_none());
    assert!(!map.to_string().contains("wrong.ts"));
    let sources = map["sources"].as_array().unwrap();
    for path in ["local/one.ts", "node_modules/local/one.ts"] {
        assert!(sources.iter().any(|s| s == path), "{sources:?}");
    }
    let verify = r#"
import { SourceMap } from 'node:module';
import assert from 'node:assert/strict';
const js = process.argv[1], source = process.argv[2], sm = new SourceMap(JSON.parse(process.argv[3]));
const lines = js.slice(0, js.indexOf('"begin"')).split('\n');
const entry = sm.findEntry(lines.length-1, lines.at(-1).length);
assert.equal(entry.originalSource, "app.ts");
assert.equal(entry.originalLine, 4);
assert.equal(entry.originalColumn, source.split('\n')[4].indexOf('"begin"'));
"#;
    let verify = std::process::Command::new("bun")
        .args(["-e", verify, text, source, &map.to_string()])
        .output()
        .unwrap();
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stderr)
    );
    let mut bound = Plan::new(&plan);
    bound.facts.app_module = m.clone();
    let loader = runtime(&bound).replace(
        &format!("import({})", quote(&format!("/{}", m.asset_path))),
        "Promise.resolve({bind})",
    );
    let check = r#"
function session(prefix) {
    const $modReady=Promise.resolve({
        call(pkg,op,[{label}]) { return label + "/" + prefix + "/" + pkg + "/" + op; }
    });
    LOAD
    return $appLoad();
}
const [a,b]=await Promise.all([session("a"),session("b")]);
if(await a.lookup() !== "begin/a/local/one/read/a/local/two/read" ||
   await b.lookup() !== "begin/b/local/one/read/b/local/two/read") throw Error("incorrect provider");
let finish,started,observed;
const first=new Promise(resolve=>{finish=resolve});
const called=new Promise(resolve=>{started=resolve});
const calls=[];
const $modReady=Promise.resolve({call(pkg,op,args,signal){
  calls.push(pkg); observed=signal; started(); return first;
}});
const resources=[{seq:1,pending:true}]; let hidden=false;
LOAD
$appPending.push([0,1,"lookup",[],null]);
appEsmRelease();
await called;
resources[0].seq=2;
appEsmRelease();
finish("late");
await Bun.sleep(1);
if(!observed?.aborted||calls.length!==1)throw Error("retired resource called a provider again");
"#.replace("LOAD",&loader);
    let out = std::process::Command::new("bun")
        .args(["-e", &format!("{text}\n{check}")])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wrong = source.replace("\"begin\"", "123");
    fs::write(&app, &wrong).unwrap();
    let Err(why) = prepare(
        &root,
        &app,
        wrong.into_bytes(),
        &["lookup".into()],
        &plan,
        &mut |p| p.canonicalize(),
        None,
    ) else {
        panic!("expected the wrong argument type to fail")
    };
    assert!(why.contains("app.ts") && why.contains("number"), "{why}");
}

#[test]
fn the_turn_releases_its_jobs_beside_an_account_runtime() {
    let compiled = contract::compile(
        r#"component App:
  state label = "release();"
  resource hello = greet(label) as shape string else empty()
  action clear:
    label = ""
  task expiry when label == "release();":
    after(50, clear)
  view:
    text hello
"#,
    )
    .unwrap();
    let mut plan = Plan::new(&compiled);
    plan.facts.app_module.exports.insert("greet".into());
    let account = "function accountFenceTurn(){release();}";
    let mut runtime = crate::mutation::plan_transaction(&plan);
    runtime.patch("/*account.runtime*/", account).unwrap();
    let runtime =
        crate::resource::sources::wire(&plan, runtime, &Default::default(), false, false).unwrap();
    let runtime = crate::admission::clock::wire(&plan, runtime, false, false, false).unwrap();
    let runtime = wire(&plan, runtime, true).unwrap();
    assert!(runtime.contains(account));
    assert!(runtime.contains(r#""release();""#));
    assert_eq!(
        runtime
            .matches("release();$appPending=saved?.jobs??[];")
            .count(),
        1
    );
}
