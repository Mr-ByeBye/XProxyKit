use std::{fs, path::Path};
use xproxykit::{NEW, annotations::*, clients::Client, config::*, nodes, storage::*, v2};
const DEMO: &str = include_str!("../examples/demo.yaml");

#[test]
fn annotated_reorder_disable_reopen() {
    let mut v = parse(DEMO).unwrap();
    assert_eq!(note(&v[RULES][0]), "游戏更新走直连");
    annotate(&mut v[RULES][0], "临时 # \"备注\" 🚀", false);
    let mut r = at(&v, 0).unwrap();
    r.target = "Tokyo".into();
    put_rule(&mut v, r, Some(0)).unwrap();
    items(&mut v, RULES).swap(0, 2);
    change_name(&mut v, NODES, 0, "Japan").unwrap();
    let s = render(DEMO, &v).unwrap().0;
    assert_eq!(parse(&s).unwrap(), v);
    let raw: serde_yaml::Value = serde_yaml::from_str(&s).unwrap();
    assert_eq!(list(&raw, RULES).len(), 5);
    assert!(!split(&s).contains("Game.exe"));
    annotate(&mut v[RULES][2], "", true);
    items(&mut v, RULES).remove(0);
    let out = render(&s, &v).unwrap().0;
    assert!(split(&out).contains("Game.exe,Japan"));
    assert_eq!(parse(&out).unwrap(), v);
    assert!(!out.contains("开发工具"));
}
#[test]
fn v2_schema_preserved() {
    let mut v=v2::parse_rules(r#"[{"Domain":["domain:x.test","full:a.test"],"Port":"80","OutboundTag":"proxy","Enabled":false,"Future":123}]"#).unwrap();
    annotate(&mut v[RULES][0], "说明", true);
    let r = Rule::path(Path::new(r"D:\Games"), "direct", true).unwrap();
    assert!(v2::add(&mut v, r.clone(), false).is_err());
    v2::add(&mut v, r, true).unwrap();
    let json = v2::export(&v).unwrap();
    assert_eq!(v, v2::parse_rules(&json).unwrap());
    assert_eq!(v[RULES][0]["Process"][0], "D:/Games/");
    assert_eq!(v[RULES][1]["Future"], 123);
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("rules.json");
    v2::save_json(&file, &json).unwrap();
    assert!(v2::save_json(&file, &json).is_err());
    assert!(v2::save_json(&tmp.path().join("guiConfigs/config.json"), &json).is_err());
    assert!(v2::parse_rules(r#"[{"OutboundTag":"direct","Ip":"oops"}]"#).is_err());
}
fn fixture(d: &Path, c: Client, index: &str, ro: bool) {
    let (sub, idx) = if c == Client::Party {
        ("data", "profile.yaml")
    } else {
        (".config/clash-nyanpasu", "profiles.yaml")
    };
    let dir = d.join(sub);
    fs::create_dir_all(dir.join("profiles")).unwrap();
    fs::write(dir.join(idx), index).unwrap();
    let f = dir.join("profiles/a.yaml");
    fs::write(&f, DEMO).unwrap();
    fs::write(dir.join("config.yaml"), "mode: global").unwrap();
    assert_eq!(c.locate(d).unwrap(), (f.clone(), ro));
    assert_eq!(discover(d).unwrap(), (f.clone(), ro));
    assert!(protected(&dir.join("config.yaml")));
    assert_eq!(protected(&f), ro);
    let mut edited = parse(DEMO).unwrap();
    annotate(&mut edited[RULES][2], "仅工作时启用", false);
    let out = render(DEMO, &edited).unwrap().0;
    assert_eq!(save(&f, &out, Some(DEMO)).is_err(), ro);
    if !ro {
        assert_eq!(parse(&read(&f).unwrap()).unwrap(), edited);
        assert_eq!(read(&latest(&f).unwrap()).unwrap(), DEMO)
    }
}
const PARTY: &str = "current: a\nitems: [{id: a, type: local}]\n";
const NYAN: &str = "current: xyz\nitems:\n- uid: xyz\n  config: {type: file, source: {type: local, binding: {type: managed, file: a.yaml}}}\n";
#[test]
fn portable_schema_and_guard() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fixture(d, Client::Party, PARTY, false);
    fixture(d, Client::Party, &PARTY.replace("local", "remote"), true);
    fixture(
        d,
        Client::Party,
        &PARTY.replace("local", "local, pluginId: p"),
        true,
    );
    let n = d.join("nyan");
    fixture(&n, Client::Nyan, NYAN, false);
    fixture(&n, Client::Nyan, &NYAN.replace("managed", "external"), true);
    fixture(
        &n,
        Client::Nyan,
        "current: xyz\nitems: [{uid: xyz, config: {type: file, source: {type: remote, file: a.yaml}}}]",
        true,
    );
}
#[test]
#[ignore = "isolated portable copies only"]
fn portable_builds() {
    let base = Path::new(".local/clients").canonicalize().unwrap();
    for (dir, c, core, db, idx, marker) in [
        (
            "party",
            Client::Party,
            "resources/sidecar/mihomo.exe",
            "resources/files",
            PARTY,
            "PORTABLE",
        ),
        (
            "nyanpasu",
            Client::Nyan,
            "mihomo.exe",
            "resources",
            NYAN,
            ".config/PORTABLE",
        ),
    ] {
        let root = base.join(dir);
        assert!(root.join(marker).is_file());
        let tmp = tempfile::tempdir().unwrap();
        fixture(tmp.path(), c, idx, false);
        let (p, _) = c.locate(tmp.path()).unwrap();
        test_core(&root.join(core), &read(&p).unwrap(), &root.join(db)).unwrap();
    }
}
#[test]
#[ignore = "requires isolated v2rayN copy"]
fn copied_db() {
    let dir = Path::new(".local/clients/v2copy");
    let (db, ro) = Client::V2.locate(dir).unwrap();
    assert!(ro);
    let before = fs::read(&db).unwrap();
    let catalog = v2::load(&db).unwrap();
    println!(
        "plans={} nodes={} convertible={} xray={}",
        catalog.plans.len(),
        catalog.total,
        catalog.nodes.len(),
        catalog.xray
    );
    let conn =
        rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let total: i64 = conn
        .query_row("select count(*) from RoutingItem", [], |r| r.get(0))
        .unwrap();
    assert_eq!(catalog.plans.len(), total as usize);
    for plan in &catalog.plans {
        let s = &plan.source;
        let mut v = v2::parse_rules(s).unwrap();
        v2::add(
            &mut v,
            Rule::path(Path::new(r"C:\Local\Example.exe"), "direct", false).unwrap(),
            catalog.xray,
        )
        .unwrap();
        annotate(&mut v[RULES][0], "测试", false);
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("routes.json");
        v2::save_json(&p, &v2::export(&v).unwrap()).unwrap();
        assert!(v2::parse_rules(&read(&p).unwrap()).unwrap() == v)
    }
    let mut v = parse(NEW).unwrap();
    nodes::migrate(&mut v, &catalog.nodes).unwrap();
    validate(&v).unwrap();
    let out = render(NEW, &v).unwrap().0;
    assert!(parse(&out).unwrap() == v);
    test_core(
        &Path::new(".local/clients/nyanpasu/mihomo.exe")
            .canonicalize()
            .unwrap(),
        &out,
        Path::new(".local/clients/nyanpasu/resources"),
    )
    .unwrap();
    assert!(fs::read(db).unwrap() == before)
}

#[test]
#[ignore = "requires isolated v2rayN core copies"]
fn copied_cores() {
    use serde_json::json;
    use std::process::Command;
    let root = Path::new(".local/clients/v2copy/bin")
        .canonicalize()
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    for xray in [true, false] {
        let mut v = v2::parse_rules("[]").unwrap();
        v2::add(
            &mut v,
            Rule::path(Path::new(r"D:\Games\测试\App.exe"), "direct", false).unwrap(),
            xray,
        )
        .unwrap();
        if xray {
            v2::add(
                &mut v,
                Rule::path(Path::new(r"D:\Games\测试"), "direct", true).unwrap(),
                true,
            )
            .unwrap()
        }
        let rules: serde_json::Value = serde_json::from_str(&v2::export(&v).unwrap()).unwrap();
        let process = rules
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["Process"][0].clone())
            .collect::<Vec<_>>();
        let tag = &rules[0]["OutboundTag"];
        let (exe, args, config) = if xray {
            (
                "Xray/xray.exe",
                vec!["run", "-test", "-c"],
                json!({"outbounds":[{"protocol":"freedom","tag":"direct"}],"routing":{"rules":[{"type":"field","process":process,"outboundTag":tag}]}}),
            )
        } else {
            (
                "sing_box/sing-box.exe",
                vec!["check", "-c"],
                json!({"outbounds":[{"type":"direct","tag":"direct"}],"route":{"rules":[{"process_path":process,"action":"route","outbound":tag}]}}),
            )
        };
        let file = tmp.path().join("test.json");
        fs::write(&file, config.to_string()).unwrap();
        assert!(
            Command::new(root.join(exe))
                .current_dir(tmp.path())
                .args(args)
                .arg(file)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}

#[test]
fn rule_position_and_overlay() {
    let mut v = parse(DEMO).unwrap();
    place_rule(&mut v, 0, "3").unwrap();
    assert_eq!(note(&v[RULES][2]), "游戏更新走直连");
    assert!(place_rule(&mut v, 0, "6").is_err());
    let s = overlay(&v, DEMO).unwrap();
    assert!(!s.contains("password"));
    let doc = parse(&s).unwrap();
    assert_eq!(doc[RULES], v[RULES]);
    assert!(doc[NODES].is_null());
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("overlay.yaml");
    save_overlay(&file, &s).unwrap();
    assert!(save_overlay(&file, &s).is_err());
    v["mode"] = "global".into();
    assert!(overlay(&v, DEMO).is_err());
}

#[test]
fn select_node_independent_of_specific_rules() {
    let mut v = parse(DEMO).unwrap();
    let original = v.clone();
    let last = fallback(&v).unwrap();
    assert_eq!(default_target(&v).as_deref(), Some("自动选择"));
    set_default(&mut v, "Seattle").unwrap();
    assert_eq!(default_target(&v).as_deref(), Some("Seattle"));
    assert_eq!(&list(&v, RULES)[..last], &list(&original, RULES)[..last]);
    assert_eq!(v[GROUPS], original[GROUPS]);
    assert_eq!(v[NODES], original[NODES]);
    let saved = render(DEMO, &v).unwrap().0;
    assert_eq!(parse(&saved).unwrap(), v);
    let mut rule = at(&v, 0).unwrap();
    rule.target = "Tokyo".into();
    put_rule(&mut v, rule, Some(0)).unwrap();
    assert_eq!(default_target(&v).as_deref(), Some("Seattle"));
    assert_eq!(at(&v, 0).unwrap().target, "Tokyo");
    assert!(set_default(&mut v, "missing").is_err());
    items(&mut v, RULES).pop();
    set_default(&mut v, "Tokyo").unwrap();
    assert_eq!(default_target(&v).as_deref(), Some("Tokyo"));
}
#[test]
fn choose_profile_without_changing_active() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("profiles")).unwrap();
    let index = root.join("profiles.yaml");
    let data = "current: b\nitems:\n- {uid: x, type: merge, file: extras.yaml}\n- {uid: a, name: Office, type: local, file: a.yaml}\n- {uid: b, name: Game, type: local, file: b.yaml}\n- {uid: remote, type: remote, file: remote.yaml}\n- {uid: y, type: local, file: ../outside.yaml}\n";
    fs::write(&index, data).unwrap();
    for file in ["a.yaml", "b.yaml", "extras.yaml", "remote.yaml"] {
        fs::write(root.join("profiles").join(file), DEMO).unwrap()
    }
    let opts = Client::Verge.profiles(root).unwrap();
    assert_eq!(opts.len(), 3);
    assert_eq!(opts[0].title, "Game");
    assert!(opts[0].current);
    assert!(!opts[1].current);
    assert!(opts[2].readonly);
    assert!(protected(&opts[2].path));
    assert!(protected(&root.join("profiles/extras.yaml")));
    let mut selected = parse(DEMO).unwrap();
    set_default(&mut selected, "Seattle").unwrap();
    let saved = render(DEMO, &selected).unwrap().0;
    save(&opts[1].path, &saved, Some(DEMO)).unwrap();
    let reopened = parse(&read(&opts[1].path).unwrap()).unwrap();
    assert_eq!(default_target(&reopened).as_deref(), Some("Seattle"));
    assert_eq!(reopened, selected);
    assert_eq!(read(&index).unwrap(), data);
    assert_eq!(read(&opts[0].path).unwrap(), DEMO);
    assert_eq!(discover(root).unwrap().0, opts[0].path);
}
