use super::{CONDITIONS, export, parse_rules};
use crate::{
    config::{RULES, field, items, list},
    storage,
};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde_yaml::Value;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Immutable identity and exact on-disk representation at load time.
/// An exported file never becomes an authority to write to a database.
#[derive(Clone, PartialEq)]
struct Record {
    id: String,
    title: String,
    raw: String,
    count: Option<i64>,
    active: Option<i64>,
    locked: Option<i64>,
    url: Option<String>,
}
impl Record {
    fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            raw: r.get(2)?,
            count: r.get(3)?,
            active: r.get(4)?,
            locked: r.get(5)?,
            url: r.get(6)?,
        })
    }
    fn local(&self) -> bool {
        self.locked == Some(0)
            && self.url.as_deref().is_none_or(|s| s.trim().is_empty())
            && !self.id.is_empty()
            && self.id.len() <= 64
    }
}
const SELECT: &str = "SELECT id,remarks,ruleSet,ruleNum,IsActive,locked,url FROM RoutingItem";
#[derive(Clone)]
pub struct Plan {
    pub title: String,
    pub source: String,
    binding: Option<(PathBuf, Record)>,
}
pub(super) fn plans(db: &Path, conn: &Connection) -> Result<Vec<Plan>> {
    let path = db.canonicalize()?;
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare(&format!(
        "{SELECT} WHERE ruleSet IS NOT NULL ORDER BY IsActive DESC, sort"
    )) {
        let compatible = check_schema(conn).is_ok() && regular(db).is_ok();
        for result in stmt.query_map([], Record::read)? {
            let r = result?;
            if let Ok(v) = parse_rules(&r.raw) {
                out.push(Plan {
                    title: r.title.clone(),
                    source: export(&v)?,
                    binding: (compatible && r.local()).then(|| (path.clone(), r)),
                })
            }
        }
    } else {
        let mut stmt =
            conn.prepare("SELECT remarks,ruleSet FROM RoutingItem WHERE ruleSet IS NOT NULL")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                r.get::<_, String>(1)?,
            ))
        })? {
            let (name, json) = row?;
            if let Ok(v) = parse_rules(&json) {
                out.push(Plan::standalone(&name, export(&v)?))
            }
        }
    }
    if out.is_empty() {
        out.push(Plan::standalone("新建方案", "[]".into()))
    }
    Ok(out)
}
fn regular(db: &Path) -> Result<()> {
    ensure!(
        db.file_name()
            .is_some_and(|f| f.eq_ignore_ascii_case("guiNDB.db"))
            && db.is_file()
            && !db.is_symlink(),
        "数据库路径受保护，请导出 JSON"
    );
    ensure!(
        db.parent()
            .and_then(Path::file_name)
            .is_some_and(|f| f.eq_ignore_ascii_case("guiConfigs"))
            && db.with_file_name("guiNConfig.json").is_file(),
        "请选择有效的 guiConfigs 目录"
    );
    Ok(())
}
fn check_schema(c: &Connection) -> Result<()> {
    let ok:bool=c.query_row("SELECT
 (SELECT count(*) FROM pragma_table_info('RoutingItem') WHERE pk>0)=1 AND
 (SELECT count(*) FROM pragma_table_info('RoutingItem') WHERE
 (lower(name)='id' AND pk=1 AND upper(type) IN ('VARCHAR','TEXT')) OR
 (lower(name)='ruleset' AND upper(type) IN ('VARCHAR','TEXT')) OR
 (lower(name)='rulenum' AND upper(type)='INTEGER'))=3 AND
 EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND lower(name)='routingitem')
 AND NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type='trigger' AND lower(tbl_name)='routingitem')",[],|row|row.get(0))?;
    ensure!(ok, "数据库结构不兼容，请使用 JSON 导出");
    Ok(())
}
#[cfg(windows)]
fn offline() -> Result<()> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    // SAFETY: the snapshot is owned here. The API receives a valid, sized
    // PROCESSENTRY32W buffer. The handle is closed on every loop exit.
    let (running, finished) = unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        ensure!(
            h != INVALID_HANDLE_VALUE,
            "无法检查 v2rayN 进程，请导出 JSON"
        );
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(h, &mut e);
        let mut running = false;
        while ok != 0 {
            let n = e
                .szExeFile
                .iter()
                .position(|u| *u == 0)
                .unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("v2rayN.exe") {
                running = true;
                break;
            }
            ok = Process32NextW(h, &mut e);
        }
        let finished = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(h);
        (running, finished)
    };
    ensure!(
        !running,
        "请从托盘退出 v2rayN 后再保存，或选择「导出 JSON」"
    );
    ensure!(finished, "无法确认 v2rayN 已退出，请导出 JSON");
    Ok(())
}
#[cfg(not(windows))]
fn offline() -> Result<()> {
    bail!("仅 Windows 支持直接保存")
}

fn normalized(v: &Value) -> Result<Value> {
    let mut v = parse_rules(&export(v)?)?;
    let mut ids = HashSet::new();
    for (i, row) in items(&mut v, RULES).iter_mut().enumerate() {
        ensure!(
            CONDITIONS.iter().any(|k| !field(row, k).trim().is_empty()
                || list(row, k)
                    .iter()
                    .any(|x| x.as_str().is_some_and(|s| !s.trim().is_empty()))),
            "第 {} 条规则缺少匹配条件",
            i + 1
        );
        ensure!(
            row["Id"].is_null() || row["Id"].is_string(),
            "第 {} 条的 ID 格式错误",
            i + 1
        );
        ensure!(
            row["Type"].is_null() || row["Type"].is_string(),
            "第 {} 条 Type 格式不正确",
            i + 1
        );
        ensure!(
            row["RuleType"].is_null()
                || row["RuleType"]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .is_some(),
            "第 {} 条 RuleType 应为整数",
            i + 1
        );
        let id = field(row, "Id").to_owned();
        if id.is_empty() || !ids.insert(id) {
            loop {
                let id = ((uuid::Uuid::new_v4().as_u128() as u64) & (i64::MAX as u64)).to_string();
                if ids.insert(id.clone()) {
                    row["Id"] = id.into();
                    break;
                }
            }
        }
    }
    Ok(v)
}
fn history(db: &Path, r: &Record) -> PathBuf {
    let key =
        r.id.as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
    db.with_file_name(".xproxykit-backups")
        .join("routing")
        .join(key)
}
impl Plan {
    pub fn standalone(title: &str, source: String) -> Self {
        Self {
            title: title.to_owned(),
            source,
            binding: None,
        }
    }
    pub fn writable(&self) -> bool {
        self.binding.is_some()
    }
    pub fn backup(&self) -> Option<PathBuf> {
        let (db, r) = self.binding.as_ref()?;
        fs::read_dir(history(db, r))
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file() && !p.is_symlink() && p.extension().is_some_and(|x| x == "json")
            })
            .max()
    }
    pub fn save(&mut self, db: &Path, v: &Value) -> Result<Value> {
        let Some((origin, old)) = &mut self.binding else {
            bail!("当前方案只支持导出 JSON")
        };
        regular(db)?;
        ensure!(db.canonicalize()? == *origin, "配置目录已改变，请重新载入");
        let value = normalized(v)?;
        let source = export(&value)?;
        let raw = serde_json::to_string(&value[RULES])?;
        let count = list(&value, RULES).len() as i64;
        ensure!(source.len() <= 16 * 1024 * 1024, "规则过大，请拆分方案");
        offline()?;
        let mut conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .context("无法打开数据库，请确认已退出 v2rayN 且目录可写")?;
        conn.busy_timeout(Duration::from_millis(200))?;
        conn.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;",
        )?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .context("数据库正忙，请退出 v2rayN 后重试")?;
        check_schema(&tx)?;
        let query = format!("{SELECT} WHERE id=?1");
        let current = tx
            .query_row(&query, [&old.id], Record::read)
            .context("原方案已改变，请重新载入")?;
        ensure!(
            current == *old && current.local(),
            "方案内容、状态或来源已改变，请重新载入或导出 JSON"
        );
        ensure!(
            tx.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok",
            "数据库检查未通过，已取消保存"
        );
        if source != self.source {
            // Back up only the rule array. No server credentials or other plans are
            // needed to undo a two-column update. A failed backup aborts the transaction.
            let dir = history(db, old);
            fs::create_dir_all(&dir).context("无法创建规则备份目录")?;
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let backup = dir.join(format!("{stamp}.json"));
            storage::export_new(&backup, &old.raw).context("无法备份原方案，已取消保存")?;
            ensure!(
                storage::read(&backup)? == old.raw,
                "备份校验失败，已取消保存"
            );
            let n=tx.execute(
              "UPDATE RoutingItem SET ruleSet=?1,ruleNum=?2 WHERE id=?3 AND ruleSet=?4 AND locked=0",
              params![raw,count,old.id,old.raw],
            ).context("数据库拒绝更新，已取消保存")?;
            ensure!(n == 1, "写入目标不唯一，已取消保存");
            let mut expected = old.clone();
            expected.raw = raw;
            expected.count = Some(count);
            ensure!(
                tx.query_row(&query, [&old.id], Record::read)? == expected,
                "写入复核失败，已回滚"
            );
            offline()?;
            tx.commit().context("提交失败，请检查数据库占用后重试")?;
            *old = expected;
            self.source = source;
        }
        Ok(value)
    }
}
