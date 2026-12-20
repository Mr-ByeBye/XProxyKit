use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;
use xproxykit::{
    annotations::annotate,
    config::{RULES, Rule, list},
    v2,
};
const OLD: &str = r#"[{"Id":"123","Enabled":true,"Remarks":"示例","Process":["Code.exe","git.exe"],"FutureField":{"keep":true},"OutboundTag":"proxy"}]"#;
fn sample() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("guiConfigs");
    fs::create_dir(&dir).unwrap();
    let db = dir.join("guiNDB.db");
    fs::write(dir.join("guiNConfig.json"), "{}").unwrap();
    let c = Connection::open(&db).unwrap();
    c.execute_batch("CREATE TABLE RoutingItem(id varchar primary key not null, remarks varchar, ruleSet varchar,ruleNum integer CHECK(ruleNum<3),locked integer,url varchar,sort integer,IsActive integer,extra text);
 CREATE TABLE ProfileItem(indexId text,configType integer,remarks text);
 INSERT INTO ProfileItem VALUES('example',3,'Test');").unwrap();
    for (id, lock, url) in [
        ("one", 0, ""),
        ("two", 1, ""),
        ("three", 0, "https://example.org"),
    ] {
        c.execute(
            "INSERT INTO RoutingItem VALUES(?1,'同名',?2,1,?3,?4,1,?5,'保留')",
            rusqlite::params![id, OLD, lock, url, id == "one"],
        )
        .unwrap();
    }
    (tmp, db)
}
fn raw(db: &Path) -> String {
    Connection::open(db)
        .unwrap()
        .query_row("SELECT ruleSet FROM RoutingItem WHERE id='one'", [], |r| {
            r.get(0)
        })
        .unwrap()
}
fn add(v: &mut serde_yaml::Value, name: &str) {
    let r = Rule {
        kind: "PROCESS-NAME".into(),
        value: name.into(),
        target: "direct".into(),
        ..Default::default()
    };
    v2::add(v, r, true).unwrap();
    annotate(&mut v[RULES][0], "工作使用", false);
}
#[test]
fn write_reload_and_revert() {
    let (_dir, db) = sample();
    let mut catalog = v2::load(&db).unwrap();
    assert_eq!(catalog.plans.len(), 3);
    assert!(catalog.plans[0].writable());
    assert!(!catalog.plans[1].writable());
    assert!(!catalog.plans[2].writable());
    let mut draft = v2::parse_rules(OLD).unwrap();
    add(&mut draft, "App.exe");
    assert!(catalog.plans[1].save(&db, &draft).is_err());
    let saved = catalog.plans[0].save(&db, &draft).unwrap();
    assert!(!saved[RULES][0]["Id"].as_str().unwrap().is_empty());
    assert_eq!(saved[RULES][1]["FutureField"]["keep"], true);
    let mut reopened = v2::load(&db).unwrap();
    assert_eq!(v2::parse_rules(&reopened.plans[0].source).unwrap(), saved);
    let conn = Connection::open(&db).unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM RoutingItem WHERE id!='one' AND ruleSet=?1 AND ruleNum=1",
            [OLD],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    assert_eq!(
        conn.query_row(
            "SELECT ruleNum FROM RoutingItem WHERE id='one' AND IsActive=1 AND extra='保留'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    let backup = fs::read_to_string(reopened.plans[0].backup().unwrap()).unwrap();
    assert_eq!(backup, OLD);
    reopened.plans[0]
        .save(&db, &v2::parse_rules(&backup).unwrap())
        .unwrap();
    assert_eq!(
        v2::parse_rules(&raw(&db)).unwrap(),
        v2::parse_rules(OLD).unwrap()
    );
}
#[test]
fn reject_changed_locked_or_unbound() {
    let (_dir, db) = sample();
    let mut plan = v2::load(&db).unwrap().plans.remove(0);
    let mut draft = v2::parse_rules(OLD).unwrap();
    add(&mut draft, "App.exe");
    let (_other, other) = sample();
    assert!(plan.save(&other, &draft).is_err());
    let mut standalone = v2::Plan::standalone("demo", OLD.into());
    assert!(standalone.save(&db, &draft).is_err());
    let c = Connection::open(&db).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(plan.save(&db, &draft).is_err());
    c.execute_batch("ROLLBACK; UPDATE RoutingItem SET locked=1 WHERE id='one'")
        .unwrap();
    assert!(plan.save(&db, &draft).is_err());
    c.execute_batch("UPDATE RoutingItem SET locked=0,ruleSet='[]' WHERE id='one'")
        .unwrap();
    assert!(plan.save(&db, &draft).is_err());
    assert_eq!(raw(&db), "[]");
    assert!(plan.backup().is_none());
}
#[test]
fn rollback_and_backup_failure() {
    let (_dir, db) = sample();
    let mut plan = v2::load(&db).unwrap().plans.remove(0);
    let mut draft = v2::parse_rules(OLD).unwrap();
    add(&mut draft, "App.exe");
    add(&mut draft, "Other.exe");
    assert!(plan.save(&db, &draft).is_err()); // SQLite CHECK fails after backup
    assert_eq!(raw(&db), OLD);
    let (_dir2, db2) = sample();
    let mut plan = v2::load(&db2).unwrap().plans.remove(0);
    fs::write(db2.with_file_name(".xproxykit-backups"), "block").unwrap();
    let mut draft = v2::parse_rules(OLD).unwrap();
    add(&mut draft, "App.exe");
    assert!(plan.save(&db2, &draft).is_err());
    assert_eq!(raw(&db2), OLD);
}
#[test]
fn wal_and_schema_change() {
    let (_dir, db) = sample();
    let c = Connection::open(&db).unwrap();
    c.execute_batch("PRAGMA journal_mode=WAL;UPDATE RoutingItem SET remarks='WAL' WHERE id='one'")
        .unwrap();
    let mut plan = v2::load(&db).unwrap().plans.remove(0);
    assert_eq!(plan.title, "WAL");
    let mut draft = v2::parse_rules(OLD).unwrap();
    add(&mut draft, "App.exe");
    plan.save(&db, &draft).unwrap();
    c.execute_batch("CREATE TRIGGER block_change AFTER UPDATE ON RoutingItem BEGIN SELECT 1;END;")
        .unwrap();
    assert!(plan.save(&db, &v2::parse_rules(OLD).unwrap()).is_err());
    assert!(!v2::load(&db).unwrap().plans[0].writable());
}
#[test]
#[ignore = "requires a disposable v2rayN copy under .local"]
fn portable_direct() {
    // Never use configured preferences or a live client path here.
    let base = Path::new(".local/clients/v2copy");
    let tmp = tempfile::tempdir_in(base).unwrap();
    let root = tmp.path().join("guiConfigs");
    fs::create_dir(&root).unwrap();
    for name in ["guiNDB.db", "guiNConfig.json"] {
        fs::copy(base.join("guiConfigs").join(name), root.join(name)).unwrap();
    }
    let db = root.join("guiNDB.db");
    let initial = v2::load(&db).unwrap();
    let mut plans = initial.plans.clone();
    let mut tested = 0;
    for (i, plan) in plans.iter_mut().enumerate() {
        if !plan.writable() {
            continue;
        }
        let mut v = v2::parse_rules(&plan.source).unwrap();
        let n = list(&v, RULES).len();
        add(&mut v, "XProxyKit-Test.exe");
        let result = plan.save(&db, &v).unwrap();
        let mut after = v2::load(&db).unwrap();
        assert!(v2::parse_rules(&after.plans[i].source).unwrap() == result);
        assert_eq!(list(&result, RULES).len(), n + 1);
        for (j, p) in after.plans.iter().enumerate() {
            if i != j {
                assert!(initial.plans[j].source == p.source)
            }
        }
        let backup = fs::read_to_string(after.plans[i].backup().unwrap()).unwrap();
        after.plans[i]
            .save(&db, &v2::parse_rules(&backup).unwrap())
            .unwrap();
        assert!(v2::load(&db).unwrap().plans[i].source == initial.plans[i].source);
        tested += 1;
    }
    assert_eq!(tested, plans.len());
    assert!(tested > 0);
    let conn = Connection::open(&db).unwrap();
    assert_eq!(
        conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    conn.execute(
        "ATTACH DATABASE ?1 AS before",
        [base.join("guiConfigs/guiNDB.db").to_str().unwrap()],
    )
    .unwrap();
    for table in ["ProfileItem", "SubItem", "DNSItem"] {
        let n:i64=conn.query_row(&format!("SELECT count(*) FROM (SELECT * FROM main.{table} EXCEPT SELECT * FROM before.{table})"),[],|r|r.get(0)).unwrap();
        assert_eq!(n, 0);
    }
    println!("portable plans written, reopened and restored: {tested}");
}
