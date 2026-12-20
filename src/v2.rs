//! Route plans are edited in memory. Only explicit Save may update a bound local plan.
mod store;
use crate::{config::*, nodes, storage::read};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags};
use serde_yaml::Value;
use std::{collections::HashMap, fs, path::Path};
pub use store::Plan;
pub const CONDITIONS: [&str; 7] = [
    "Domain",
    "Ip",
    "Process",
    "Port",
    "Network",
    "Protocol",
    "InboundTag",
];
pub const TAGS: [&str; 3] = ["direct", "proxy", "block"];
#[derive(Default)]
pub struct Catalog {
    pub plans: Vec<Plan>,
    pub nodes: Vec<Value>,
    pub total: usize,
    pub outlets: Vec<String>,
    pub xray: bool,
}
fn snapshot(db: &Path) -> Result<(tempfile::TempDir, Connection)> {
    let tmp = tempfile::tempdir()?;
    let source = db.parent().context("请选择 guiConfigs")?;
    let files = ["guiNDB.db", "guiNDB.db-wal"];
    ensure!(
        !source.join("guiNDB.db-journal").exists(),
        "数据库正在写入，请稍后重试"
    );
    for f in files {
        let p = source.join(f);
        if p.try_exists()? {
            ensure!(p.metadata()?.len() <= 256 * 1024 * 1024, "数据库过大");
            fs::copy(p, tmp.path().join(f))?;
        }
    }
    for f in files {
        let a = source.join(f);
        let b = tmp.path().join(f);
        ensure!(
            a.try_exists()? == b.try_exists()? && (!a.exists() || fs::read(a)? == fs::read(b)?),
            "读取时数据有变化，请重新载入"
        )
    }
    let conn =
        Connection::open_with_flags(tmp.path().join(files[0]), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    ensure!(
        conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok",
        "快照不完整，请重新载入"
    );
    Ok((tmp, conn))
}
pub fn load(db: &Path) -> Result<Catalog> {
    let (_tmp, conn) = snapshot(db)?;
    let prefs = read(&db.with_file_name("guiNConfig.json"))?;
    let prefs: serde_json::Value = serde_json::from_str(prefs.trim_start_matches('\u{feff}'))?;
    let mut c = Catalog {
        plans: store::plans(db, &conn)?,
        ..Default::default()
    };
    let mut q = conn.prepare("SELECT * FROM ProfileItem")?;
    let names = q.column_names().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut rows = q.query([])?;
    let mut counts = HashMap::new();
    while let Some(r) = rows.next()? {
        let mut p = Value::Null;
        for (i, k) in names.iter().enumerate() {
            use rusqlite::types::ValueRef;
            p[k.as_str()] = match r.get_ref(i)? {
                ValueRef::Text(b) => String::from_utf8_lossy(b).to_string().into(),
                ValueRef::Integer(n) => n.into(),
                _ => continue,
            }
        }
        if Some(field(&p, "indexId")) == prefs["IndexId"].as_str() {
            let typ = p["configType"].as_i64();
            let default = prefs["CoreTypeItem"]
                .as_array()
                .and_then(|a| a.iter().find(|x| x["ConfigType"].as_i64() == typ))
                .and_then(|x| x["CoreType"].as_i64());
            c.xray = p["coreType"].as_i64().filter(|n| *n != 0).or(default) == Some(2)
        }
        c.total += 1;
        *counts
            .entry(field(&p, "remarks").to_owned())
            .or_insert(0usize) += 1;
        if let Ok(node) = nodes::from_profile(&p) {
            c.nodes.push(node)
        }
    }
    c.outlets = counts
        .into_iter()
        .filter(|(n, k)| *k == 1 && !n.trim().is_empty() && !TAGS.contains(&n.as_str()))
        .map(|(n, _)| n)
        .collect();
    c.outlets.sort();
    Ok(c)
}
pub fn parse_rules(s: &str) -> Result<Value> {
    let a: serde_json::Value =
        serde_json::from_str(s.trim_start_matches('\u{feff}')).context("JSON 格式无效")?;
    let mut v = Value::Null;
    v[RULES] = serde_yaml::to_value(a)?;
    export(&v)?;
    Ok(v)
}
pub fn export(v: &Value) -> Result<String> {
    let rows = v[RULES]
        .as_sequence()
        .context("请选择 v2rayN 的规则数组 JSON")?;
    for (i, r) in rows.iter().enumerate() {
        ensure!(
            r.is_mapping() && !field(r, "OutboundTag").is_empty(),
            "第 {} 条缺少出口",
            i + 1
        );
        for k in CONDITIONS {
            let x = &r[k];
            ensure!(
                x.is_null()
                    || if matches!(k, "Port" | "Network") {
                        x.is_string()
                    } else {
                        x.as_sequence()
                            .is_some_and(|a| a.iter().all(Value::is_string))
                    },
                "第 {} 条的 {k} 格式错误",
                i + 1
            )
        }
        ensure!(
            (r["Remarks"].is_null() || r["Remarks"].is_string())
                && (r["Enabled"].is_null() || r["Enabled"].is_bool()),
            "第 {} 条备注或启用状态无效",
            i + 1
        );
    }
    Ok(serde_json::to_string_pretty(rows)?)
}
pub fn condition(x: &Value, k: &str) -> String {
    if let Some(s) = x[k].as_str() {
        return s.into();
    }
    list(x, k)
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn describe(x: &Value) -> (&'static str, String) {
    let mut parts = vec![];
    let mut key = "其他";
    for k in CONDITIONS {
        let a = condition(x, k);
        if a.is_empty() {
            continue;
        }
        if parts.is_empty() {
            key = k
        }
        let n = a.lines().count();
        let first = a.lines().next().unwrap_or("");
        parts.push(if n > 1 {
            format!("{first} 等 {n} 项")
        } else {
            first.to_owned()
        });
    }
    (key, parts.join(" · "))
}
pub fn set_conditions(row: &mut Value, values: &[String], xray: bool) -> Result<()> {
    let mut any = false;
    for (key, value) in CONDITIONS.into_iter().zip(values) {
        any |= !value.is_empty();
        if condition(row, key) == *value {
            continue;
        }
        if key == "Process" && !xray {
            ensure!(
                !value.lines().any(|s| s.trim_end().ends_with(['\\', '/'])),
                "仅已确认的 Xray 方案支持目录规则"
            )
        }
        if value.is_empty() {
            row.as_mapping_mut().unwrap().remove(key);
        } else if matches!(key, "Port" | "Network") {
            row[key] = value.clone().into()
        } else {
            row[key] = Value::Sequence(
                value
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(Value::from)
                    .collect(),
            )
        }
    }
    ensure!(any, "请至少填写一个匹配条件");
    Ok(())
}
pub fn add(v: &mut Value, r: Rule, xray: bool) -> Result<()> {
    r.check()?;
    let value = &r.value;
    let (k, s) = match r.kind.as_str() {
        "DOMAIN-SUFFIX" => ("Domain", format!("domain:{value}")),
        "DOMAIN" => ("Domain", format!("full:{value}")),
        "DOMAIN-KEYWORD" => ("Domain", value.clone()),
        "GEOSITE" => ("Domain", format!("geosite:{value}")),
        "GEOIP" => ("Ip", format!("geoip:{value}")),
        "IP-CIDR" | "IP-CIDR6" => ("Ip", value.clone()),
        "PROCESS-NAME" => ("Process", value.clone()),
        "PROCESS-PATH" => (
            "Process",
            if xray {
                value.replace('\\', "/")
            } else {
                value.clone()
            },
        ),
        "PROCESS-PATH-REGEX" if xray => (
            "Process",
            format!(
                "{}/",
                r.directory()
                    .context("仅支持目录路径")?
                    .replace('\\', "/")
                    .trim_end_matches('/')
            ),
        ),
        _ => bail!("当前 v2rayN 内核不支持此匹配方式，请改用完整路径或进程名"),
    };
    let mut x = Value::Null;
    x["OutboundTag"] = r.target.into();
    x["Enabled"] = true.into();
    x[k] = Value::Sequence(vec![s.into()]);
    items(v, RULES).insert(0, x);
    Ok(())
}
pub fn save_json(path: &Path, s: &str) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("json")),
        "请导出为 .json 文件"
    );
    ensure!(
        !path.exists()
            && !path.is_symlink()
            && !path.ancestors().any(|p| p
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("guiConfigs")
                    || s.eq_ignore_ascii_case("binConfigs"))),
        "请在客户端配置目录外选择新文件名，原文件不会覆盖"
    );
    parse_rules(s)?;
    crate::storage::export_new(path, s)
}
