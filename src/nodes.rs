use crate::config::*;
use anyhow::{Context, Result, bail, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use percent_encoding::percent_decode_str;
use serde_yaml::{Mapping, Value};
use std::collections::{HashMap, HashSet};
use url::Url;
type Options = HashMap<String, String>;
fn decode(s: &str) -> Result<String> {
    let s = s.trim_end_matches('=');
    let bytes = STANDARD_NO_PAD
        .decode(s)
        .or_else(|_| URL_SAFE_NO_PAD.decode(s))
        .map_err(|_| anyhow::anyhow!("Base64 编码无效"))?;
    String::from_utf8(bytes).context("内容不是 UTF-8")
}
fn unescape(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}
fn option<'a>(q: &'a Options, k: &str) -> &'a str {
    q.get(k).map(String::as_str).unwrap_or("")
}
fn set(v: &mut Value, key: &str, val: &str) {
    if !val.is_empty() {
        v[key] = Value::from(val)
    }
}
fn base(kind: &str, server: &str, port: u16, label: &str) -> Result<Value> {
    ensure!(!server.is_empty() && port > 0, "地址或端口缺失");
    let mut v = Value::Mapping(Mapping::new());
    let title = if label.trim().is_empty() {
        format!("{server}:{port}")
    } else {
        label.trim().into()
    };
    v["name"] = Value::from(title.replace([',', '\n', '\r'], " "));
    v["type"] = Value::from(kind);
    v["server"] = Value::from(server.trim_matches(['[', ']']));
    v["port"] = Value::from(port);
    v["udp"] = Value::from(true);
    Ok(v)
}
fn transport(v: &mut Value, q: &Options, net: &str, security: &str) -> Result<()> {
    let get = |key: &str| option(q, key);
    let kind = field(v, "type").to_owned();
    let sni = if get("sni").is_empty() {
        get("host")
    } else {
        get("sni")
    };
    ensure!(
        matches!(security, "" | "none" | "tls" | "reality"),
        "不支持此安全层"
    );
    if matches!(security, "tls" | "reality") || kind == "trojan" || kind == "hysteria2" {
        if matches!(kind.as_str(), "vmess" | "vless") {
            v["tls"] = true.into();
        }
        set(
            v,
            if matches!(kind.as_str(), "trojan" | "hysteria2") {
                "sni"
            } else {
                "servername"
            },
            sni,
        );
        set(v, "client-fingerprint", get("fp"));
        if !get("alpn").is_empty() {
            v["alpn"] = Value::Sequence(
                get("alpn")
                    .split(',')
                    .map(|s| Value::from(s.trim()))
                    .collect(),
            );
        }
        if matches!(get("allowInsecure"), "1" | "true") || matches!(get("insecure"), "1" | "true") {
            v["skip-cert-verify"] = true.into();
        }
    }
    if security == "reality" {
        ensure!(
            kind == "vless" && !get("pbk").is_empty() && !sni.is_empty(),
            "Reality 需要 VLESS、pbk 和 sni"
        );
        v["reality-opts"]["public-key"] = get("pbk").into();
        v["reality-opts"]["short-id"] = get("sid").into();
        if get("fp").is_empty() {
            v["client-fingerprint"] = "chrome".into()
        }
    }
    match net {
        "" | "tcp" if get("headerType") == "http" && matches!(kind.as_str(), "vless" | "vmess") => {
            v["network"] = "http".into();
            let values =
                |s: &str| Value::Sequence(s.split(',').map(str::trim).map(Value::from).collect());
            v["http-opts"]["method"] = "GET".into();
            v["http-opts"]["path"] = values(if get("path").is_empty() {
                "/"
            } else {
                get("path")
            });
            if !get("host").is_empty() {
                v["http-opts"]["headers"]["Host"] = values(get("host"))
            }
        }
        "" | "tcp" => {
            ensure!(
                matches!(get("headerType"), "" | "none"),
                "暂不支持 TCP 伪装头"
            );
        }
        "ws" | "httpupgrade" => {
            v["network"] = "ws".into();
            set(&mut v["ws-opts"], "path", get("path"));
            if !get("host").is_empty() {
                v["ws-opts"]["headers"]["Host"] = get("host").into()
            }
            if net == "httpupgrade" {
                v["ws-opts"]["v2ray-http-upgrade"] = true.into()
            }
        }
        "grpc" => {
            ensure!(get("mode") != "multi", "暂不支持 gRPC multi");
            v["network"] = "grpc".into();
            let service = if get("serviceName").is_empty() {
                get("path")
            } else {
                get("serviceName")
            };
            v["grpc-opts"]["grpc-service-name"] = service.trim_start_matches('/').into()
        }
        _ => bail!("暂不支持此传输类型，支持 TCP、WS、HTTPUpgrade 和 gRPC"),
    }
    Ok(())
}
fn vmess(data: &str) -> Result<Value> {
    let json: serde_json::Value =
        serde_json::from_str(&decode(data)?).context("VMess JSON 格式无效")?;
    let q: Options = json
        .as_object()
        .context("缺少 VMess 字段")?
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                v.as_str()
                    .map(String::from)
                    .unwrap_or_else(|| v.to_string()),
            )
        })
        .collect();
    let get = |k: &str| option(&q, k);
    let mut n = base(
        "vmess",
        get("add"),
        get("port").parse().context("端口无效")?,
        get("ps"),
    )?;
    n["uuid"] = uuid::Uuid::parse_str(get("id"))
        .context("UUID 无效")?
        .to_string()
        .into();
    n["alterId"] = if get("aid").is_empty() {
        0
    } else {
        get("aid").parse::<u32>().context("alterId 无效")?
    }
    .into();
    n["cipher"] = if get("scy").is_empty() {
        "auto"
    } else {
        get("scy")
    }
    .into();
    ensure!(
        matches!(get("type"), "" | "none" | "gun"),
        "不支持此 VMess 伪装类型"
    );
    transport(&mut n, &q, get("net"), get("tls"))?;
    Ok(n)
}
pub fn convert(input: &str) -> Result<Value> {
    let (kind, data) = input
        .trim()
        .split_once("://")
        .context("请粘贴节点分享链接")?;
    if kind == "vmess" {
        return vmess(data);
    }
    let kind = if kind == "hy2" { "hysteria2" } else { kind };
    ensure!(
        matches!(kind, "vless" | "ss" | "trojan" | "hysteria2"),
        "不支持该协议，请用节点链接或 Base64 文本"
    );
    let link = if kind == "ss" && !data.split(['#', '?']).next().unwrap_or("").contains('@') {
        let (encoded, label) = data.split_once('#').unwrap_or((data, ""));
        let raw = decode(encoded.trim_end_matches('/'))?;
        let (auth, endpoint) = raw.rsplit_once('@').context("SS 格式无效")?;
        format!("ss://{}@{endpoint}#{label}", URL_SAFE_NO_PAD.encode(auth))
    } else {
        input.to_owned()
    };
    let u = Url::parse(&link).context("节点 URL 无效")?;
    let mut v = base(
        kind,
        u.host_str().context("缺少服务器")?,
        u.port().context("缺少端口")?,
        &unescape(u.fragment().unwrap_or("")),
    )?;
    let q: Options = u.query_pairs().into_owned().collect();
    let get = |k: &str| option(&q, k);
    let mut auth = unescape(u.username());
    if let Some(p) = u.password() {
        auth.push(':');
        auth.push_str(&unescape(p))
    }
    ensure!(!auth.is_empty(), "缺少认证信息");
    match kind {
        "vless" => {
            ensure!(
                matches!(get("encryption"), "" | "none"),
                "暂不支持此 VLESS 加密参数"
            );
            v["uuid"] = uuid::Uuid::parse_str(&auth)
                .context("UUID 无效")?
                .to_string()
                .into();
            set(&mut v, "flow", get("flow"));
            set(&mut v, "packet-encoding", get("packetEncoding"));
        }
        "ss" => {
            ensure!(get("plugin").is_empty(), "暂不支持含插件的 SS 链接");
            if !auth.contains(':') {
                auth = decode(&auth)?
            }
            let (cipher, pwd) = auth.split_once(':').context("SS 认证信息无效")?;
            ensure!(!cipher.is_empty() && !pwd.is_empty(), "缺少加密方式或密码");
            v["cipher"] = cipher.into();
            v["password"] = pwd.into();
            return Ok(v);
        }
        "hysteria2" => {
            v["password"] = auth.into();
            set(&mut v, "obfs", get("obfs"));
            set(&mut v, "obfs-password", get("obfs-password"));
            set(&mut v, "ports", get("mport"));
        }
        _ => v["password"] = auth.into(),
    }
    transport(&mut v, &q, get("type"), get("security"))?;
    Ok(v)
}
pub fn import(v: &mut Value, text: &str) -> Result<usize> {
    let text = text.trim().trim_start_matches('\u{feff}');
    let raw = if text.contains("://") {
        text.into()
    } else {
        decode(&text.split_whitespace().collect::<String>())?
    };
    let mut names: HashSet<String> = targets(v)
        .into_iter()
        .chain(BUILTINS.into_iter().map(String::from))
        .collect();
    let mut suffix = HashMap::new();
    let mut pending = vec![];
    let mut count = 0;
    for (i, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let mut node =
            convert(line.trim()).map_err(|e| anyhow::anyhow!("第 {} 行 · {e}", i + 1))?;
        let base = name(&node).to_owned();
        let mut label = base.clone();
        ensure!(!base.trim().is_empty(), "节点名称无效");
        let n = suffix.entry(base.clone()).or_insert(2usize);
        while !names.insert(label.clone()) {
            label = format!("{base} ({n})");
            *n += 1;
        }
        node["name"] = label.into();
        pending.push(node);
        count += 1;
    }
    ensure!(count > 0, "请粘贴至少一条链接");
    items(v, NODES).extend(pending);
    Ok(count)
}

pub fn import_with_default(v: &mut Value, text: &str, use_first: bool) -> Result<usize> {
    let start = list(v, NODES).len();
    let count = import(v, text)?;
    if use_first {
        let r = Rule {
            kind: "MATCH".into(),
            target: name(&v[NODES][start]).into(),
            ..Default::default()
        };
        put_rule(v, r, fallback(v))?;
    }
    Ok(count)
}
/// Convert supported v2rayN 7 profile records using the same transport
/// validation as share links. Skip unsupported protocols and security modes.
pub fn from_profile(p: &Value) -> Result<Value> {
    let text = |k: &str| field(p, k);
    let extra = |k: &str| serde_json::from_str::<serde_json::Value>(text(k)).unwrap_or_default();
    let proto = extra("ProtoExtra");
    let transport_extra = extra("TransportExtra");
    let val = |k: &str| {
        proto[k]
            .as_str()
            .or_else(|| transport_extra[k].as_str())
            .unwrap_or("")
    };
    let kind = match p["configType"].as_i64() {
        Some(3) => "ss",
        Some(5) => "vless",
        Some(6) => "trojan",
        Some(7) => "hysteria2",
        Some(8) => "tuic",
        Some(1) => "vmess",
        _ => bail!("不支持的节点类型"),
    };
    let mut v = base(
        kind,
        text("address"),
        u16::try_from(p["port"].as_i64().unwrap_or(0))?,
        text("remarks"),
    )?;
    let pass = text("Password");
    ensure!(
        !pass.is_empty()
            && text("Finalmask").is_empty()
            && text("EchConfigList").is_empty()
            && text("CertSha").is_empty()
            && text("Cert").is_empty()
            && text("Mldsa65Verify").is_empty(),
        "缺少认证或有额外安全设置"
    );
    match kind {
        "vless" | "vmess" => {
            ensure!(
                matches!(val("VlessEncryption"), "" | "none"),
                "加密参数暂不支持"
            );
            v["uuid"] = uuid::Uuid::parse_str(pass)?.to_string().into();
            if kind == "vless" {
                set(&mut v, "flow", val("Flow"))
            } else {
                v["alterId"] = proto["AlterId"].as_i64().unwrap_or(0).into();
                v["cipher"] = proto["VmessSecurity"].as_str().unwrap_or("auto").into()
            }
        }
        "ss" => {
            ensure!(!val("SsMethod").is_empty(), "缺少加密方式");
            v["cipher"] = val("SsMethod").into();
            v["password"] = pass.into();
        }
        "tuic" => {
            v["uuid"] = uuid::Uuid::parse_str(text("Username"))?.to_string().into();
            v["password"] = pass.into();
            set(&mut v, "sni", text("sni"));
            v["alpn"] = Value::Sequence(vec!["h3".into()]);
            match val("RawHeaderType") {
                "bbr" | "cubic" | "new_reno" => {
                    v["congestion-controller"] = val("RawHeaderType").into()
                }
                "" | "none" => {}
                _ => bail!("未知 TUIC 拥塞控制"),
            }
        }
        _ => v["password"] = pass.into(),
    }
    let mut opts = Options::new();
    for (key, value) in [
        ("sni", text("sni")),
        ("fp", text("fingerprint")),
        ("sid", text("shortId")),
        ("pbk", text("publicKey")),
        ("alpn", text("alpn")),
        ("allowInsecure", text("allowInsecure")),
        (
            "headerType",
            if kind == "tuic" {
                ""
            } else {
                val("RawHeaderType")
            },
        ),
        ("host", val("Host")),
        ("path", val("Path")),
        ("mode", val("GrpcMode")),
        ("serviceName", val("GrpcServiceName")),
    ] {
        opts.insert(key.into(), value.to_string());
    }
    if text("allowInsecure").eq_ignore_ascii_case("true") {
        opts.insert("allowInsecure".into(), "1".into());
    }
    transport(
        &mut v,
        &opts,
        match text("network") {
            "raw" => "tcp",
            n => n,
        },
        text("streamSecurity"),
    )?;
    Ok(v)
}
pub fn migrate(v: &mut Value, nodes: &[Value]) -> Result<usize> {
    ensure!(!nodes.is_empty(), "没有可转换的节点");
    let mut names: HashSet<_> = targets(v)
        .into_iter()
        .chain(BUILTINS.map(String::from))
        .collect();
    for node in nodes {
        let mut n = node.clone();
        let mut label = name(node).to_owned();
        let mut i = 2;
        while !names.insert(label.clone()) {
            label = format!("{} ({i})", name(node));
            i += 1;
        }
        n["name"] = label.into();
        items(v, NODES).push(n);
    }
    Ok(nodes.len())
}
