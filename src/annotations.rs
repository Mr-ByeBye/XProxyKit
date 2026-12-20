//! The disk format is plain Mihomo YAML with comment records. Disabled
//! rules stay in the comments and never reach the engine.
use crate::config::{RULES, field, items, list};
use anyhow::{Context, Result, ensure};
use serde_yaml::Value;
const PREFIX: &str = "# XProxyKit/1 ";
pub fn line(x: &Value) -> &str {
    x.as_str().unwrap_or_else(|| field(x, "line"))
}
pub fn note(x: &Value) -> &str {
    field(x, "Remarks")
}
pub fn enabled(x: &Value) -> bool {
    x["Enabled"].as_bool().unwrap_or(true)
}
pub fn set_line(x: &mut Value, s: String) {
    if x.is_mapping() {
        x["line"] = s.into()
    } else {
        *x = s.into()
    }
}
pub fn annotate(x: &mut Value, text: &str, on: bool) {
    if x.is_string() && text.is_empty() && on {
        return;
    }
    if x.is_string() {
        let s = std::mem::take(x);
        x["line"] = s
    }
    x["Remarks"] = text.into();
    x["Enabled"] = on.into();
    if x.get("OutboundTag").is_none() && x.get("line").is_some() && text.is_empty() && on {
        *x = std::mem::take(&mut x["line"])
    }
}
pub fn split(s: &str) -> &str {
    let mut tail = s;
    while tail.starts_with(PREFIX) {
        tail = tail.split_once('\n').map(|(_, r)| r).unwrap_or("")
    }
    tail
}
pub fn restore(s: &str, v: &mut Value) -> Result<()> {
    let mut previous = None;
    for row in s.lines().map_while(|l| l.strip_prefix(PREFIX)) {
        let (i, raw, text, on): (usize, String, String, bool) =
            serde_json::from_str(row).context("规则备注格式有误")?;
        let rules = items(v, RULES);
        ensure!(
            previous.is_none_or(|p| p < i) && i <= rules.len(),
            "备注位置已变化，请检查文件头的 XProxyKit 注释"
        );
        if !on {
            rules.insert(i, raw.into())
        } else {
            ensure!(
                rules.get(i).and_then(Value::as_str) == Some(&raw),
                "第 {} 条规则与备注不一致，请同步修改文件头对应注释",
                i + 1
            );
        }
        annotate(&mut rules[i], &text, on);
        previous = Some(i);
    }
    Ok(())
}
pub fn project(v: &Value, newline: &str) -> Result<(String, Value)> {
    let mut y = v.clone();
    let mut header = String::new();
    let mut rows = vec![];
    for (i, x) in list(v, RULES).iter().enumerate() {
        if x.is_mapping() {
            ensure!(x.get("line").is_some(), "路由方案需导出 JSON");
            header += PREFIX;
            header += &serde_json::to_string(&(i, line(x), note(x), enabled(x)))?;
            header += newline;
        }
        if enabled(x) {
            rows.push(line(x).into())
        }
    }
    if v[RULES].is_sequence() {
        y[RULES] = Value::Sequence(rows)
    }
    Ok((header, y))
}
