use base64::{Engine, engine::general_purpose::STANDARD};
use serde_yaml::Value;
use std::{fs, path::Path};
use xproxykit::{NEW, config::*, nodes::*, storage::*};
const DEMO: &str = include_str!("../examples/demo.yaml");
const VLESS: &str = "vless://00000000-0000-4000-8000-000000000001@example.org:443?type=tcp&security=reality&pbk=YkprqRm8irYRPcYZ6HJ7bj8M68aRGvP_tewITlXLMCg&fp=chrome&sni=example.org&sid=12345678&flow=xtls-rprx-vision#%E7%A4%BA%E4%BE%8B";
fn batch() -> String {
    let vm=STANDARD.encode(r#"{"ps":"vm","add":"example.com","port":"443","id":"00000000-0000-4000-8000-000000000002","aid":"0","net":"ws","host":"a.example.org","path":"/demo","tls":"tls"}"#);
    let ss = STANDARD.encode("aes-256-gcm:example");
    format!(
        "{VLESS}\nvmess://{vm}\ntrojan://abc%23def@example.org:443?type=grpc&serviceName=svc&sni=example.org#tr\nss://{ss}@example.org:1080#ss\nhy2://example@example.org:443?sni=example.org#hy"
    )
}
#[test]
fn full_conversion() {
    let mut v = parse(NEW).unwrap();
    assert_eq!(import(&mut v, &STANDARD.encode(batch())).unwrap(), 5);
    let n = list(&v, NODES);
    assert_eq!(name(&n[0]), "示例");
    assert_eq!(n[0]["reality-opts"]["short-id"], "12345678");
    assert_eq!(n[0]["flow"], "xtls-rprx-vision");
    assert_eq!(n[1]["ws-opts"]["headers"]["Host"], "a.example.org");
    assert_eq!(n[2]["grpc-opts"]["grpc-service-name"], "svc");
    assert_eq!(n[2]["password"], "abc#def");
    assert_eq!(n[3]["cipher"], "aes-256-gcm");
    assert_eq!(n[4]["type"], "hysteria2");
    validate(&v).unwrap();
    assert_eq!(parse(&render(NEW, &v).unwrap().0).unwrap(), v);
}
#[test]
fn old_ss_and_ipv6() {
    let s = STANDARD.encode("aes-128-gcm:p:a@ss@[::1]:443");
    let v = convert(&format!("ss://{s}#test")).unwrap();
    assert_eq!(v["password"], "p:a@ss");
    assert_eq!(v["server"], "::1");
}
#[test]
fn batch_is_atomic() {
    let mut v = parse(NEW).unwrap();
    assert!(import(&mut v, &format!("{VLESS}\nss://bad")).is_err());
    assert!(list(&v, NODES).is_empty());
    assert!(convert(&VLESS.replace("tcp", "xhttp")).is_err());
    import(&mut v, &format!("{VLESS}\n{VLESS}")).unwrap();
    assert_eq!(name(&v[NODES][1]), "示例 (2)");
}
#[test]
fn programs_and_special_directories() {
    let dir = Path::new(r"D:\游戏\Test (x86)[1]+.$\");
    let file = Path::new(r"D:\游戏\Test (x86)[1]+.$\game.exe");
    let r = Rule::path(dir, "DIRECT", true).unwrap();
    let re = regex::Regex::new(&r.value).unwrap();
    assert!(re.is_match(file.to_str().unwrap()));
    assert!(re.is_match(r"d:\游戏\test (x86)[1]+.$\bin\launcher.exe"));
    assert!(!re.is_match(r"D:\游戏\Test (x86)[1]+.$2\game.exe"));
    assert_eq!(
        Rule::path(file, "DIRECT", false).unwrap().kind,
        "PROCESS-PATH"
    );
    assert!(Rule::path(Path::new("file,1"), "DIRECT", false).is_err());
    assert_eq!(Rule::read(&r.line()).unwrap(), r);
}
#[test]
fn sections_comments_and_crlf() {
    let s = format!("# 标题\ncustom: {{ keep: true }} # 原样\n{NEW}dns:\n  enable: true # 保留\n")
        .replace('\n', "\r\n");
    let mut v = parse(&s).unwrap();
    assert_eq!(render(&s, &v).unwrap().0, s);
    let r = Rule::read("DOMAIN-SUFFIX,example.com,REJECT").unwrap();
    put_rule(&mut v, r.clone(), None).unwrap();
    assert!(put_rule(&mut v, r, None).is_err());
    v["geo-auto-update"] = true.into();
    let (out, ok) = render(&s, &v).unwrap();
    assert!(ok);
    assert!(out.contains("dns:\r\n  enable: true # 保留\r\n"));
    assert!(out.contains("custom: { keep: true } # 原样\r\n"));
    assert_eq!(parse(&out).unwrap(), v);
}
#[test]
fn rename_updates_references() {
    let mut v = parse(DEMO).unwrap();
    assert!(change_name(&mut v, NODES, 0, "").is_err());
    change_name(&mut v, NODES, 0, "new").unwrap();
    assert_eq!(v[GROUPS][0][NODES][0], "new");
    assert_eq!(at(&v, 3).unwrap().target, "new");
    change_name(&mut v, GROUPS, 0, "Auto").unwrap();
    assert_eq!(at(&v, 5).unwrap().target, "Auto");
    assert!(change_name(&mut v, NODES, 1, "Auto").is_err());
    validate(&v).unwrap();
}
#[test]
fn broken_yaml_and_order() {
    for s in [
        "",
        "rules: [",
        "rules: abc",
        "proxies: [1]",
        "abc: 3",
        "rules: [9]",
    ] {
        assert!(parse(s).is_err(), "{s}")
    }
    let mut v = parse(NEW).unwrap();
    items(&mut v, RULES).swap(0, 4);
    assert!(validate(&v).is_err());
    assert!(Rule::read("IP-CIDR,notip,DIRECT").unwrap().check().is_err());
    assert!(validate(&parse("rules:\n- MATCH,missing").unwrap()).is_err());
}
#[test]
fn backup_and_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("配置.yaml");
    save(&path, NEW, None).unwrap();
    save(&path, DEMO, Some(NEW)).unwrap();
    let backup = latest(&path).unwrap();
    assert_eq!(read(&backup).unwrap(), NEW);
    fs::write(&path, "external").unwrap();
    assert!(save(&path, NEW, Some(DEMO)).is_err());
    assert_eq!(read(&path).unwrap(), "external");
    assert!(save(&path, "not yaml", None).is_err());
    assert_eq!(read(&path).unwrap(), "external");
}
#[test]
fn locate_verge() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("profiles")).unwrap();
    let file = dir.join("profiles/test.yaml");
    fs::write(&file, NEW).unwrap();
    for k in ["remote", "local"] {
        fs::write(
            dir.join("profiles.yaml"),
            format!("current: one\nitems:\n- uid: one\n  type: {k}\n  file: test.yaml\n"),
        )
        .unwrap();
        assert_eq!(discover(dir).unwrap(), (file.clone(), k == "remote"));
        assert_eq!(protected(&file), k == "remote");
    }
    assert!(protected(&dir.join("clash-verge.yaml")));
    fs::write(
        dir.join("profiles.yaml"),
        "current: one\nitems:\n- uid: one\n  file: ../test.yaml",
    )
    .unwrap();
    assert!(discover(dir).is_err())
}
#[test]
#[ignore = "only on a local Verge installation, read-only"]
fn local_profile() {
    let (p, _) = discover(&verge()).unwrap();
    let s = read(&p).unwrap();
    let v = parse(&s).unwrap();
    assert!(render(&s, &v).unwrap().0 == s);
    let mut copy = v.clone();
    put_rule(
        &mut copy,
        Rule::path(Path::new(r"D:\demo\local.test"), "DIRECT", true).unwrap(),
        None,
    )
    .unwrap();
    let result = render(&s, &copy).unwrap();
    assert!(parse(&result.0).unwrap() == copy);
    validate(&copy).expect("local config validation");
}
#[test]
#[ignore = "requires a trusted local Mihomo executable and Geo databases"]
fn local_core() {
    let exe = std::env::var_os("KIT_TEST_CORE").unwrap();
    for s in [NEW, DEMO] {
        test_core(Path::new(&exe), s, &verge()).unwrap()
    }
    let mut v = parse(NEW).unwrap();
    import(&mut v, &batch()).unwrap();
    put_rule(
        &mut v,
        Rule::path(Path::new(r"D:\游戏\Test (x86)[1]+.$"), "示例", true).unwrap(),
        None,
    )
    .unwrap();
    put_rule(
        &mut v,
        Rule::path(Path::new(r"D:\游戏\launcher.exe"), "DIRECT", false).unwrap(),
        None,
    )
    .unwrap();
    let i = fallback(&v).unwrap();
    v[RULES][i] = Value::from("MATCH,vm");
    put_rule(
        &mut v,
        Rule::read("DOMAIN-SUFFIX,example.org,tr").unwrap(),
        None,
    )
    .unwrap();
    put_rule(&mut v, Rule::read("GEOSITE,CN,DIRECT").unwrap(), None).unwrap();
    put_rule(&mut v, Rule::read("GEOIP,CN,DIRECT").unwrap(), None).unwrap();
    let source = render(NEW, &v).unwrap().0;
    test_core(Path::new(&exe), &source, &verge()).unwrap();
}
#[test]
fn visual_folder_round_trip() {
    for path in [
        r"D:\Games",
        r"C:\",
        r"D:\项目\APP v1.0 (64位)+测试",
        r"\\nas\游戏\Share",
    ] {
        let rule = Rule::path(Path::new(path), "DIRECT", true).unwrap();
        assert_eq!(rule.directory().as_deref(), Some(path));
        let again = Rule::read(&rule.line()).unwrap();
        assert_eq!(again.directory().as_deref(), Some(path));
    }
    let custom = Rule::read(r"PROCESS-PATH-REGEX,(?i)^D:\\(games|apps)\\.*,DIRECT").unwrap();
    assert!(custom.directory().is_none());
}
#[test]
fn choose_import_default() {
    let mut v = parse(NEW).unwrap();
    import_with_default(&mut v, VLESS, false).unwrap();
    assert_eq!(at(&v, fallback(&v).unwrap()).unwrap().target, "DIRECT");
    import_with_default(&mut v, VLESS, true).unwrap();
    assert_eq!(at(&v, fallback(&v).unwrap()).unwrap().target, "示例 (2)");
    let mut v = parse("mode: rule").unwrap();
    import_with_default(&mut v, VLESS, true).unwrap();
    assert_eq!(at(&v, 0).unwrap().target, "示例");
}
#[test]
fn duplicate_import_large() {
    let mut v = parse(NEW).unwrap();
    let text = format!("{VLESS}\n").repeat(1000);
    assert_eq!(import(&mut v, &text).unwrap(), 1000);
    assert_eq!(name(&v[NODES][999]), "示例 (1000)");
    validate(&v).unwrap();
}
#[test]
fn rule_set_requires_provider() {
    let mut v = parse(NEW).unwrap();
    let r = Rule::read("RULE-SET,demo,DIRECT").unwrap();
    assert!(put_rule(&mut v, r.clone(), None).is_err());
    v["rule-providers"]["demo"]["type"] = "file".into();
    put_rule(&mut v, r, None).unwrap();
}
