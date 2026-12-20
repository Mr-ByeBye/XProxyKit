#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{Context as _, Result, ensure};
use gpui::{Context, prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputState},
};
use serde_yaml::Value;
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};
use xproxykit::{NEW, VERSION, config::*, nodes, storage::*};
mod ui;
use xproxykit::{
    annotations::{annotate, enabled, line, note},
    clients::{ALL, Client, Profile},
    v2,
};
#[derive(rust_embed::RustEmbed)]
#[folder = "assets/"]
struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(|a| a.data))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|s| s.starts_with(path))
            .map(|s| s.to_string().into())
            .collect())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Home,
    Apps,
    Domains,
    Ips,
    Rules,
    Nodes,
    Geo,
    Preview,
    Files,
}
use Page::*;
#[derive(Clone, Copy, Debug)]
enum Pick {
    Open,
    Directory,
    Locate(Client),
    Migration,
    Apps,
    Folder,
    GeoFolder,
    Core,
    Links,
}
#[derive(Clone, Debug)]
enum Form {
    Profiles(Client, PathBuf, bool, Vec<Profile>),
    Rule(Option<usize>, bool),
    Native(usize),
    Note(usize),
    Overlay,
    Drop(Vec<PathBuf>),
    Target(Option<usize>),
    Import,
    Node(usize),
    Group(Option<usize>),
    GeoEdit,
    Basic,
    Discard(Box<Action>),
    Overwrite(PathBuf),
}
#[derive(Clone, Debug)]
enum Action {
    Clear,
    DefaultOutlet(String),
    Profile(Client, PathBuf, bool, Profile),
    Go(Page),
    Theme,
    Pick(Pick),
    Picked(Pick, Vec<PathBuf>),
    Save(bool),
    Overlay,
    OverlaySaved(PathBuf),
    Write(PathBuf),
    New,
    Switch(Client),
    Load(Client, PathBuf, bool),
    Plan(usize),
    Enable(usize),
    FormEnable,
    Migrate(PathBuf),
    Transfer,
    Open(PathBuf),
    Show(Form),
    Cancel,
    Apply,
    Choose(String),
    Kind(String),
    Member(String),
    Delete(&'static str, usize),
    Move(usize, i32),
    Toggle(&'static str),
    China,
    Undo(bool),
    PreviewApply,
    Copy(bool),
    Check,
    Restore,
    Close,
    PageNum(usize),
    Reveal,
    Paste,
    Demo,
    Revert,
}
use self::Action as A;
use xproxykit::config::list;
type Cx<'a> = Context<'a, Kit>;
type Edit = Entity<InputState>;
#[derive(Clone)]
struct Snapshot {
    v: Value,
    source: String,
}
struct Kit<I = Edit> {
    client: Client,
    locations: [Option<PathBuf>; 4],
    catalog: v2::Catalog,
    plan: usize,
    on: bool,
    doc: Snapshot,
    original: String,
    exported: Option<String>,
    path: Option<PathBuf>,
    readonly: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    page: Page,
    dark: bool,
    status: String,
    error: String,
    form: Option<Form>,
    fields: Vec<I>,
    target: String,
    kind: String,
    members: Vec<String>,
    search: I,
    preview: I,
    preview_source: String,
    offset: usize,
    geo: PathBuf,
    databases: Vec<(String, String)>,
    running: bool,
}
fn input(w: &mut Window, cx: &mut Cx, value: &str, hint: &str, rows: usize) -> Edit {
    cx.new(|cx| {
        let state = InputState::new(w, cx)
            .placeholder(hint.to_owned())
            .default_value(value.to_owned());
        if rows > 1 {
            state.multi_line(true).rows(rows)
        } else {
            state
        }
    })
}
impl<I> Kit<I> {
    fn unloaded(dark: bool, locations: [Option<PathBuf>; 4], search: I, preview: I) -> Self {
        let geo = PathBuf::new();
        Kit {
            client: Client::File,
            locations,
            catalog: Default::default(),
            plan: 0,
            on: true,
            doc: Snapshot {
                v: Value::Null,
                source: String::new(),
            },
            original: String::new(),
            exported: None,
            path: None,
            readonly: false,
            undo: vec![],
            redo: vec![],
            page: Home,
            dark,
            status: "未读取配置 · 仅在本机编辑".into(),
            error: String::new(),
            form: None,
            fields: vec![],
            target: "DIRECT".into(),
            kind: String::new(),
            members: vec![],
            search,
            preview,
            preview_source: String::new(),
            offset: 0,
            databases: vec![],
            geo,
            running: false,
        }
    }
    fn clear_workspace(&mut self, search: I, preview: I) {
        *self = Self::unloaded(self.dark, self.locations.clone(), search, preview);
        self.status = "已清空工作区 · 文件和已定位的客户端目录均保留".into();
    }
}
impl Kit {
    fn new(w: &mut Window, cx: &mut Cx, dark: bool) -> Self {
        Self::unloaded(
            dark,
            ALL.map(Client::known),
            input(w, cx, "", "", 1),
            input(w, cx, "", "", 12),
        )
    }
    fn v(&self) -> &Value {
        &self.doc.v
    }
    fn draft(&self, cx: &App) -> bool {
        self.page == Preview && self.preview.read(cx).value().as_ref() != self.preview_source
    }
    fn dirty(&self, cx: &App) -> bool {
        self.draft(cx)
            || (self.doc.source != self.original
                && self.exported.as_ref() != Some(&self.doc.source))
    }
    fn refresh_preview(&mut self, w: &mut Window, cx: &mut Cx) {
        self.preview_source = self.doc.source.clone();
        self.preview = input(w, cx, &self.preview_source, "", 25);
    }
    fn commit(&mut self, doc: Snapshot, status: &str, w: &mut Window, cx: &mut Cx) {
        if doc.source != self.doc.source {
            self.undo.push(std::mem::replace(&mut self.doc, doc));
            while self.undo.len() > 40
                || self.undo.iter().map(|x| x.source.len()).sum::<usize>() > 32 * 1024 * 1024
            {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.status = status.into();
        if self.page == Preview {
            self.refresh_preview(w, cx)
        }
    }
    fn edit(
        &mut self,
        w: &mut Window,
        cx: &mut Cx,
        f: impl FnOnce(&mut Value) -> Result<()>,
    ) -> Result<()> {
        let mut v = self.doc.v.clone();
        f(&mut v)?;
        if self.native() {
            let source = v2::export(&v)?;
            self.commit(
                Snapshot { v, source },
                if self.readonly {
                    "方案已修改 · 可导出 JSON"
                } else {
                    "方案已修改 · Ctrl+S 直接保存至 v2rayN"
                },
                w,
                cx,
            );
            return Ok(());
        }
        let (source, preserved) = render(&self.doc.source, &v)?;
        ensure!(parse(&source)? == v, "序列化校验失败，已取消修改");
        self.commit(
            Snapshot { v, source },
            if preserved {
                "修改已应用 · 尚未写入磁盘"
            } else {
                "复杂 YAML 已重新排版，请在保存前预览"
            },
            w,
            cx,
        );
        Ok(())
    }
    fn native(&self) -> bool {
        self.client == Client::V2
    }
    fn outlets(&self) -> Vec<String> {
        if self.native() {
            v2::TAGS
                .map(String::from)
                .into_iter()
                .chain(self.catalog.outlets.iter().cloned())
                .collect()
        } else {
            targets(self.v())
        }
    }
    fn has(&self, c: Client) -> Option<PathBuf> {
        self.locations.get(c as usize).cloned().flatten()
    }
    fn load_client(
        &mut self,
        c: Client,
        path: PathBuf,
        remember: bool,
        selected: Option<Profile>,
    ) -> Result<()> {
        let path = c.resolve(&path)?;
        let dir = c.root(&path).context("未找到目录")?;
        let (p, ro) = if let Some(selected) = selected {
            let p = c
                .profiles(&dir)?
                .into_iter()
                .find(|p| p.path == selected.path && p.title == selected.title)
                .context("配置列表已变化，请重新选择")?;
            (p.path, p.readonly)
        } else {
            c.locate(&path)?
        };
        if c == Client::V2 {
            let catalog = v2::load(&p)
                .context("无法读取 v2rayN 路由快照，请选择 7.x 的 guiConfigs 或便携目录")?;
            self.catalog = catalog;
            self.select_plan(0)?;
            self.path = Some(p);
            self.geo = dir.parent().unwrap_or(&dir).join("bin");
        } else {
            self.open(Some(p), false)?;
            self.readonly |= ro;
            self.geo = dir;
        }
        self.client = c;
        if remember {
            c.remember(&path)?;
            self.locations[c as usize] = Some(path)
        }
        Ok(())
    }
    fn select_plan(&mut self, i: usize) -> Result<()> {
        let source = self
            .catalog
            .plans
            .get(i)
            .context("找不到路由方案")?
            .source
            .clone();
        let v = v2::parse_rules(&source)?;
        self.plan = i;
        self.exported = None;
        self.original = source.clone();
        self.doc = Snapshot { v, source };
        self.page = Rules;
        self.offset = 0;
        self.undo.clear();
        self.redo.clear();
        self.readonly = !self.catalog.plans[i].writable();
        self.status = if self.readonly {
            "独立文件或受保护方案 · 可导出 JSON"
        } else {
            "本地方案 · 退出 v2rayN 后可直接保存，保存前自动备份规则"
        }
        .into();
        Ok(())
    }
    fn open(&mut self, path: Option<PathBuf>, demo: bool) -> Result<()> {
        let source = if let Some(p) = &path {
            read(p)?
        } else if demo {
            include_str!("../examples/demo.yaml").into()
        } else {
            NEW.into()
        };
        let v = parse(&source)?;
        self.client = Client::File;
        self.catalog = Default::default();
        self.geo = path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .unwrap_or_else(verge);
        self.readonly = path.as_deref().is_some_and(protected);
        self.exported = None;
        self.original = if demo { String::new() } else { source.clone() };
        self.doc = Snapshot { v, source };
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.page = Rules;
        self.offset = 0;
        self.status = if demo {
            "示例配置 · 虚构节点，仅供试用"
        } else if self.readonly {
            "受保护的配置 · 修改后请另存"
        } else {
            "配置已就绪 · 本地编辑"
        }
        .into();
        Ok(())
    }
    fn show(&mut self, form: Form, w: &mut Window, cx: &mut Cx) {
        self.fields.clear();
        self.members.clear();
        let native = self.native();
        self.on = true;
        self.target = if native { "direct" } else { "DIRECT" }.into();
        let mut add = |s: &str, h: &str, n| self.fields.push(input(w, cx, s, h, n));
        let v = &self.doc.v;
        match &form {
            Form::Note(i) => add(note(&v[RULES][*i]), "例如 仅工作时使用", 1),
            Form::Native(i) => {
                let row = &v[RULES][*i];
                self.on = enabled(row);
                self.target = field(row, "OutboundTag").to_owned();
                for (i, k) in v2::CONDITIONS.iter().enumerate() {
                    add(
                        &v2::condition(row, k),
                        match *k {
                            "Domain" => "domain:example.com",
                            "Ip" => "geoip:cn 或 192.168.0.0/16",
                            "Process" => "Game.exe 或 D:/Games/Game.exe",
                            "Network" => "tcp 或 udp",
                            "Port" => "443 或 1000-2000",
                            _ => "可选，每行一项",
                        },
                        if !(3..5).contains(&i) { 3 } else { 1 },
                    )
                }
                add(note(row), "选填，写入 Remarks", 1);
                add(&(i + 1).to_string(), "1 表示最先匹配", 1);
            }
            Form::Rule(index, app) => {
                let r = index.and_then(|i| at(v, i)).unwrap_or_else(|| Rule {
                    kind: if *app {
                        "PROCESS-NAME"
                    } else {
                        "DOMAIN-SUFFIX"
                    }
                    .into(),
                    target: self.target.clone(),
                    ..Default::default()
                });
                let value = if let Some(path) = r.directory() {
                    self.kind = "DIRECTORY".into();
                    path
                } else {
                    self.kind = r.kind;
                    r.value
                };
                if index.is_none() && self.page == Ips {
                    self.kind = "IP-CIDR".into();
                }
                self.target = r.target;
                add(&value, "请输入匹配内容", 1);
                let row = index.map(|i| &v[RULES][i]).unwrap_or(&Value::Null);
                self.on = enabled(row);
                add(note(row), "选填，例如 公司内网、游戏更新", 1);
                add(&(index.unwrap_or(0) + 1).to_string(), "1 表示最先匹配", 1);
            }
            Form::Drop(_) => {
                self.kind = "PROCESS-PATH".into();
                add("", "选填，应用于所有选中项", 1)
            }
            Form::Target(Some(i)) if native => {
                self.target = field(&v[RULES][*i], "OutboundTag").to_owned()
            }
            Form::Target(i) => {
                self.target = i
                    .and_then(|i| at(v, i))
                    .map(|r| r.target)
                    .unwrap_or("DIRECT".into())
            }
            Form::Import => {
                self.kind = "keep".into();
                add("", "每行一条分享链接，或粘贴 Base64 订阅内容", 7)
            }
            Form::Node(i) => {
                let n = &v[NODES][*i];
                add(name(n), "节点名称", 1);
                add(field(n, "server"), "地址", 1);
                add(
                    &n["port"]
                        .as_u64()
                        .map(|p| p.to_string())
                        .unwrap_or_default(),
                    "端口",
                    1,
                );
            }
            Form::Group(index) => {
                let g = index.map(|i| &v[GROUPS][i]).unwrap_or(&Value::Null);
                add(name(g), "例如 自动选择", 1);
                self.members = list(g, NODES)
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect();
                self.kind = if index.is_some() {
                    field(g, "type")
                } else {
                    "select"
                }
                .into();
            }
            Form::GeoEdit => {
                add(
                    &v["geo-update-interval"].as_u64().unwrap_or(24).to_string(),
                    "更新间隔（小时）",
                    1,
                );
                for k in ["geoip", "geosite", "mmdb", "asn"] {
                    add(field(&v["geox-url"], k), "留空使用内核默认地址", 1)
                }
            }
            Form::Basic => {
                self.kind = if v["mode"].is_string() {
                    field(v, "mode").to_lowercase()
                } else {
                    "rule".into()
                };
                add(
                    &v["mixed-port"]
                        .as_u64()
                        .map(|p| p.to_string())
                        .unwrap_or_default(),
                    "留空不启用混合端口",
                    1,
                );
            }
            _ => {}
        }
        self.search = input(w, cx, "", "搜索节点或代理组", 1);
        cx.subscribe(
            &self.search,
            |_, _, ev: &gpui_component::input::InputEvent, cx| {
                if matches!(ev, gpui_component::input::InputEvent::Change) {
                    cx.notify();
                }
            },
        )
        .detach();
        if let Some(first) = self.fields.get(if matches!(form, Form::Native(_)) {
            7
        } else {
            0
        }) {
            first.update(cx, |s, cx| s.focus(w, cx));
        }
        self.form = Some(form);
    }
    fn apply(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let args = self
            .fields
            .iter()
            .map(|f| f.read(cx).value().trim().to_string())
            .collect::<Vec<_>>();
        let kind = self.kind.clone();
        let target = self.target.clone();
        let members = self.members.clone();
        let form = self.form.clone().context("没有活动表单")?;
        let native = self.native();
        let xray = self.catalog.xray;
        let on = self.on;
        match form {
            Form::Profiles(..) => return Ok(()),
            Form::Overlay => {
                self.form = None;
                return self.perform(A::Overlay, true, w, cx);
            }
            Form::Note(i) => self.edit(w, cx, |v| {
                let row = &mut v[RULES][i];
                annotate(row, &args[0], enabled(row));
                Ok(())
            })?,
            Form::Native(i) => self.edit(w, cx, |v| {
                let row = &mut v[RULES][i];
                v2::set_conditions(row, &args[..7], xray)?;
                row["OutboundTag"] = target.into();
                annotate(row, &args[7], on);
                place_rule(v, i, &args[8])
            })?,
            Form::Discard(next) => {
                self.form = None;
                return self.perform(*next, true, w, cx);
            }
            Form::Overwrite(p) => {
                self.form = None;
                return self.perform(A::Write(p), true, w, cx);
            }

            Form::Import => {
                let mut count = 0;
                self.edit(w, cx, |v| {
                    count = nodes::import_with_default(v, &args[0], kind == "first")?;
                    Ok(())
                })?;
                self.status = if kind == "first" {
                    format!("已转换 {count} 个节点 · 第一个新节点已设为默认出口")
                } else {
                    format!("已转换 {count} 个节点 · 默认出口保持不变")
                };
                self.page = Nodes;
                self.offset = 0;
            }
            Form::Drop(paths) => self.edit(w, cx, |v| {
                for path in paths.iter().rev() {
                    let r = if kind == "PROCESS-NAME" && path.is_file() {
                        Rule {
                            kind: kind.clone(),
                            value: path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .context("无法读取文件名")?
                                .into(),
                            target: target.clone(),
                            flags: String::new(),
                        }
                    } else {
                        Rule::path(path, &target, path.is_dir())?
                    };
                    if native {
                        v2::add(v, r, xray)?
                    } else {
                        put_rule(v, r, None)?
                    }
                    annotate(&mut v[RULES][0], &args[0], on);
                }
                Ok(())
            })?,
            Form::Rule(index, _) => self.edit(w, cx, |v| {
                let rule = if kind == "DIRECTORY" || kind == "PROCESS-PATH" {
                    let path = Path::new(args[0].trim_matches('"'));
                    ensure!(path.is_absolute(), "请输入完整的 Windows 路径");
                    Rule::path(path, &target, kind == "DIRECTORY")?
                } else {
                    let flags = index
                        .and_then(|i| at(v, i))
                        .filter(|r| r.kind == kind)
                        .map(|r| r.flags)
                        .unwrap_or_default();
                    Rule {
                        kind,
                        value: args[0].clone(),
                        target,
                        flags,
                    }
                };
                if native {
                    v2::add(v, rule, xray)?
                } else {
                    put_rule(v, rule, index)?
                }
                annotate(&mut v[RULES][index.unwrap_or(0)], &args[1], on);
                place_rule(v, index.unwrap_or(0), &args[2])
            })?,
            Form::Target(Some(i)) if native => self.edit(w, cx, |v| {
                v[RULES][i]["OutboundTag"] = target.into();
                Ok(())
            })?,
            Form::Target(index) => self.edit(w, cx, |v| {
                let mut r = index.and_then(|i| at(v, i)).unwrap_or_else(|| Rule {
                    kind: "MATCH".into(),
                    ..Default::default()
                });
                r.target = target;
                put_rule(v, r, index)
            })?,
            Form::Node(i) => self.edit(w, cx, |v| {
                check_name(v, &args[0], name(&v[NODES][i]))?;
                ensure!(!args[1].is_empty(), "服务器地址不能为空");
                let port = args[2]
                    .parse::<u16>()
                    .ok()
                    .filter(|p| *p > 0)
                    .context("端口范围为 1–65535")?;
                change_name(v, NODES, i, &args[0])?;
                v[NODES][i]["server"] = args[1].clone().into();
                v[NODES][i]["port"] = port.into();
                Ok(())
            })?,
            Form::Group(index) => self.edit(w, cx, |v| {
                ensure!(!members.is_empty(), "至少选择一个成员");
                check_name(
                    v,
                    &args[0],
                    index.map(|i| name(&v[GROUPS][i])).unwrap_or(""),
                )?;
                let g = if let Some(i) = index {
                    change_name(v, GROUPS, i, &args[0])?;
                    &mut v[GROUPS][i]
                } else {
                    let groups = items(v, GROUPS);
                    groups.push(Value::Null);
                    groups.last_mut().unwrap()
                };
                g["name"] = args[0].clone().into();
                g["type"] = kind.clone().into();
                g[NODES] = Value::Sequence(members.into_iter().map(Value::from).collect());
                if kind == "url-test" && g["url"].is_null() {
                    g["url"] = "https://www.gstatic.com/generate_204".into();
                    g["interval"] = 300.into()
                }
                Ok(())
            })?,
            Form::GeoEdit => self.edit(w, cx, |v| {
                v["geo-update-interval"] = args[0]
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .context("间隔应为正整数")?
                    .into();
                ensure!(
                    v["geox-url"].is_null() || v["geox-url"].is_mapping(),
                    "geox-url 格式错误"
                );
                for (key, url) in ["geoip", "geosite", "mmdb", "asn"]
                    .iter()
                    .zip(args.iter().skip(1))
                {
                    if url.is_empty() {
                        if let Some(m) = v["geox-url"].as_mapping_mut() {
                            m.remove(*key);
                        }
                        continue;
                    }
                    ensure!(
                        url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "https" | "http")),
                        "请填写 HTTP 或 HTTPS 地址"
                    );
                    v["geox-url"][*key] = url.clone().into()
                }
                Ok(())
            })?,
            Form::Basic => self.edit(w, cx, |v| {
                v["mode"] = kind.into();
                if args[0].is_empty() {
                    v.as_mapping_mut().unwrap().remove("mixed-port");
                } else {
                    v["mixed-port"] = args[0]
                        .parse::<u16>()
                        .ok()
                        .filter(|n| *n > 0)
                        .context("端口范围为 1–65535")?
                        .into()
                }
                Ok(())
            })?,
        }
        self.form = None;
        self.fields.clear();
        self.offset = 0;
        Ok(())
    }
    fn receive(&mut self, paths: Vec<PathBuf>, w: &mut Window, cx: &mut Cx) {
        if paths.is_empty() || self.form.is_some() {
            return;
        }
        let ext = paths[0]
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if paths.len() == 1
            && paths[0].is_dir()
            && let Some(c) = xproxykit::clients::identify(&paths[0])
        {
            self.dispatch(A::Load(c, paths[0].clone(), false), w, cx)
        } else if paths.len() == 1
            && paths[0].is_file()
            && matches!(ext.as_str(), "yaml" | "yml" | "json")
        {
            self.dispatch(A::Open(paths[0].clone()), w, cx);
        } else if self.draft(cx) {
            self.error = "请先应用或还原预览修改，再拖入文件".into();
            cx.notify();
        } else if paths.len() == 1 && paths[0].is_file() && ext == "txt" {
            self.dispatch(A::Picked(Pick::Links, paths), w, cx)
        } else {
            self.dispatch(A::Picked(Pick::Apps, paths), w, cx)
        }
    }
    fn perform_migration(
        &mut self,
        catalog: v2::Catalog,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Result<()> {
        ensure!(!self.native(), "请切换至目标 Clash 配置");
        let n = catalog.nodes.len();
        self.edit(w, cx, |v| nodes::migrate(v, &catalog.nodes).map(|_| ()))?;
        self.page = Nodes;
        self.offset = 0;
        self.status = format!(
            "已迁移 {n} 个节点 · 跳过 {} 个不支持的节点 · 尚未保存",
            catalog.total - n
        );
        Ok(())
    }
    fn dispatch(&mut self, a: Action, w: &mut Window, cx: &mut Cx) {
        self.error.clear();
        if let Err(e) = self.perform(a, false, w, cx) {
            self.error = e.to_string();
        }
        cx.notify()
    }
    fn perform(&mut self, a: Action, confirmed: bool, w: &mut Window, cx: &mut Cx) -> Result<()> {
        if a.needs_discard_check(confirmed) && self.dirty(cx) {
            self.show(Form::Discard(Box::new(a)), w, cx);
            return Ok(());
        }
        if self.draft(cx)
            && matches!(
                a,
                A::Go(_)
                    | A::Save(_)
                    | A::Check
                    | A::Pick(Pick::Core)
                    | A::Undo(_)
                    | A::Show(Form::Overlay)
                    | A::Show(Form::Import)
                    | A::Migrate(_)
            )
        {
            self.perform(A::PreviewApply, false, w, cx)?;
        }
        match a {
            A::Close => w.remove_window(),
            A::Clear => {
                self.clear_workspace(input(w, cx, "", "", 1), input(w, cx, "", "", 12));
            }
            A::DefaultOutlet(t) => {
                ensure!(!self.native() && self.page != Home, "请先打开 Clash 配置");
                self.edit(w, cx, |v| set_default(v, &t))?;
                self.status =
                    format!("默认出口已设为 {t} · 仅影响未命中规则的流量，请保存后在客户端重载")
            }
            A::Go(Files) if self.page == Home => {
                return self.perform(A::Pick(Pick::Directory), false, w, cx);
            }
            A::Go(Nodes) if self.page == Home => {
                self.open(None, false)?;
                self.page = Nodes;
            }
            A::Save(_) if self.page == Home => {
                self.status = "请先打开或新建配置".into();
            }
            A::Go(p) => {
                self.page = p;
                self.offset = 0;
                if p == Preview {
                    self.refresh_preview(w, cx)
                }
                if p == Geo {
                    self.databases = geo_status(&self.geo)
                }
            }
            A::Theme => {
                self.dark = !self.dark;
                Theme::change(
                    if self.dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    },
                    Some(w),
                    cx,
                );
                fs::create_dir_all(home())?;
                fs::write(
                    home().join("theme"),
                    if self.dark { "dark" } else { "light" },
                )?;
            }
            A::New => self.open(None, false)?,
            A::Demo => self.open(None, true)?,
            A::Open(p)
                if p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json")) =>
            {
                let source = v2::export(&v2::parse_rules(&read(&p)?)?)?;
                self.catalog = v2::Catalog {
                    plans: vec![v2::Plan::standalone("导入的规则", source)],
                    ..Default::default()
                };
                self.select_plan(0)?;
                self.client = Client::V2;
                self.path = Some(p);
                self.geo = PathBuf::new()
            }
            A::Open(p) => self.open(Some(p), false)?,
            A::Switch(c) => {
                if let Some(p) = self.has(c) {
                    return self.perform(A::Load(c, p, false), false, w, cx);
                }
                return self.perform(A::Pick(Pick::Locate(c)), false, w, cx);
            }
            A::Load(Client::V2, p, remember) => self.load_client(Client::V2, p, remember, None)?,
            A::Load(c, p, remember) => {
                let path = c.resolve(&p)?;
                let dir = c.root(&path).context("未找到配置目录")?;
                let mut choices = c.profiles(&dir)?;
                if choices.len() == 1 && choices[0].current {
                    return self.perform(
                        A::Profile(c, path, remember, choices.remove(0)),
                        false,
                        w,
                        cx,
                    );
                }
                self.show(Form::Profiles(c, path, remember, choices), w, cx)
            }
            A::Profile(c, path, remember, profile) => {
                self.form = None;
                self.load_client(c, path, remember, Some(profile))?;
            }
            A::Plan(i) => self.select_plan(i)?,
            A::FormEnable => self.on = !self.on,
            A::Enable(i) => self.edit(w, cx, |v| {
                let x = &mut v[RULES][i];
                let n = note(x).to_owned();
                annotate(x, &n, !enabled(x));
                Ok(())
            })?,
            A::Transfer => {
                ensure!(!self.catalog.nodes.is_empty(), "没有可转换的节点");
                let catalog = std::mem::take(&mut self.catalog);
                self.open(None, false)?;
                self.perform_migration(catalog, w, cx)?;
            }
            A::Migrate(p) => {
                let db = Client::V2.locate(&p)?.0;
                self.perform_migration(v2::load(&db)?, w, cx)?;
            }
            A::Pick(p) => {
                let dirs = matches!(
                    p,
                    Pick::Directory
                        | Pick::Folder
                        | Pick::GeoFolder
                        | Pick::Locate(_)
                        | Pick::Migration
                );
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    directories: dirs,
                    files: !dirs,
                    multiple: matches!(p, Pick::Apps | Pick::Folder),
                    prompt: Some(
                        match p {
                            Pick::Core => "选择可信的 mihomo.exe 进行校验",
                            Pick::Locate(c) => c.title(),
                            Pick::Migration => "选择 v2rayN 目录，将支持的节点添加至当前配置",
                            Pick::Links => "导入分享链接文本",
                            _ => "选择",
                        }
                        .into(),
                    ),
                });
                cx.spawn_in(w, async move |this, cx| {
                    let r = prompt.await;
                    let _ = this.update_in(cx, |s, w, cx| match r {
                        Ok(Ok(Some(paths))) if !paths.is_empty() => {
                            s.dispatch(A::Picked(p, paths), w, cx)
                        }
                        Ok(Ok(_)) => {}
                        _ => {
                            s.error = "无法打开选择窗口".into();
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            A::Picked(p, paths) => {
                let path = paths[0].clone();
                match p {
                    Pick::Locate(c) => return self.perform(A::Load(c, path, true), false, w, cx),
                    Pick::Migration => return self.perform(A::Migrate(path), false, w, cx),
                    Pick::Directory => {
                        if let Some(c) = xproxykit::clients::identify(&path) {
                            return self.perform(A::Load(c, path, true), false, w, cx);
                        }
                        return self.perform(A::Open(discover(&path)?.0), false, w, cx);
                    }
                    Pick::Open
                        if path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe")) =>
                    {
                        let c = xproxykit::clients::by_exe(&path)
                            .context("未识别客户端，请选择配置目录")?;
                        return self.perform(A::Load(c, path, true), false, w, cx);
                    }
                    Pick::Open => return self.perform(A::Open(path), false, w, cx),
                    Pick::Apps | Pick::Folder => {
                        if self.page == Home {
                            self.open(None, false)?;
                        }
                        ensure!(
                            !self.native()
                                || self.catalog.xray
                                || paths.iter().all(|p| !p.is_dir()),
                            "目录规则需要 Xray，请改为选择单个程序"
                        );
                        self.page = Rules;
                        self.offset = 0;
                        self.show(Form::Drop(paths), w, cx)
                    }
                    Pick::GeoFolder => {
                        self.geo = path;
                        self.databases = geo_status(&self.geo);
                    }
                    Pick::Core => {
                        ensure!(!self.running, "正在校验");
                        ensure!(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase()
                                .contains("mihomo")
                                && path
                                    .extension()
                                    .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
                            "请选择可信的 Mihomo 可执行文件"
                        );
                        let source = self.doc.source.clone();
                        let dir = self.geo.clone();
                        let task = cx
                            .background_executor()
                            .spawn(async move { test_core(&path, &source, &dir) });
                        self.running = true;
                        self.status = "正在独立校验当前快照…".into();
                        cx.spawn(async move |this, cx| {
                            let result = task.await;
                            let _ = this.update(cx, |s, cx| {
                                if !s.running {
                                    return;
                                }
                                s.running = false;
                                s.status = "校验已结束".into();
                                match result {
                                    Ok(()) => {
                                        s.status = "所提交的配置快照已通过 Mihomo -t 校验".into()
                                    }
                                    Err(e) => s.error = e.to_string(),
                                }
                                cx.notify()
                            });
                        })
                        .detach();
                    }
                    Pick::Links => {
                        ensure!(!self.native(), "请在 Clash 配置中转换分享链接");
                        let text = read(&path)?;
                        if self.page == Home {
                            self.open(None, false)?;
                        }
                        self.show(Form::Import, w, cx);
                        self.fields[0].update(cx, |s, cx| s.set_value(text, w, cx))
                    }
                }
            }
            A::Overlay => {
                overlay(self.v(), &self.original)?;
                let dir = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join("Desktop");
                let prompt = cx.prompt_for_new_path(&dir, Some("XProxyKit-overlay.yaml"));
                cx.spawn_in(w, async move |this, cx| {
                    let r = prompt.await;
                    let _ = this.update_in(cx, |s, w, cx| match r {
                        Ok(Ok(Some(mut p))) => {
                            if p.extension().is_none() {
                                p.set_extension("yaml");
                            }
                            s.dispatch(A::OverlaySaved(p), w, cx)
                        }
                        Ok(Ok(None)) => {}
                        _ => {
                            s.error = "无法打开保存窗口".into();
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            A::OverlaySaved(p) => {
                save_overlay(&p, &overlay(self.v(), &self.original)?)?;
                self.exported = Some(self.doc.source.clone());
                self.status = format!(
                    "规则覆写已导出至 {} · 请在客户端中关联，源文件未修改",
                    p.display()
                );
            }
            A::Save(as_new) => {
                let native = self.native();
                if native {
                    v2::export(self.v())?;
                    if !as_new && !self.readonly {
                        if self.original == self.doc.source {
                            self.status = "方案没有未保存的修改".into();
                            return Ok(());
                        }
                        let db = self.path.as_deref().context("请先选择 v2rayN 目录")?;
                        let plan = &mut self.catalog.plans[self.plan];
                        let v = plan.save(db, &self.doc.v)?;
                        self.original = plan.source.clone();
                        self.exported = None;
                        self.doc = Snapshot {
                            v,
                            source: self.original.clone(),
                        };
                        if self.page == Preview {
                            self.refresh_preview(w, cx)
                        }
                        self.status = "已保存到 v2rayN · 原规则已备份，重新启动客户端后生效".into();
                        return Ok(());
                    }
                } else {
                    validate(self.v())?;
                }
                if !as_new
                    && !self.readonly
                    && let Some(p) = &self.path
                {
                    return self.perform(A::Write(p.clone()), false, w, cx);
                }
                let dir = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join("Desktop");
                let prompt = cx.prompt_for_new_path(
                    &dir,
                    Some(if native {
                        "XProxyKit-rules.json"
                    } else {
                        "XProxyKit.yaml"
                    }),
                );
                cx.spawn_in(w, async move |this, cx| {
                    let r = prompt.await;
                    let _ = this.update_in(cx, |s, w, cx| match r {
                        Ok(Ok(Some(mut p))) => {
                            if p.extension().is_none() {
                                p.set_extension(if native { "json" } else { "yaml" });
                            }
                            s.dispatch(A::Write(p), w, cx)
                        }
                        Ok(Ok(None)) => {}
                        _ => {
                            s.error = "无法打开保存窗口".into();
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            A::Write(p) if self.native() => {
                v2::save_json(&p, &self.doc.source)?;
                if self.readonly {
                    self.original = self.doc.source.clone();
                    self.catalog.plans[self.plan].source = self.doc.source.clone();
                }
                self.status = format!("已导出 {} · 数据库未修改", p.display());
            }
            A::Write(p) => {
                let same = self.path.as_ref() == Some(&p);
                if !same && p.exists() && !confirmed {
                    self.show(Form::Overwrite(p), w, cx);
                    return Ok(());
                }
                save(&p, &self.doc.source, same.then_some(self.original.as_str()))?;
                if !same {
                    self.client = Client::File;
                }
                self.path = Some(p);
                self.exported = None;
                self.original = self.doc.source.clone();
                self.readonly = false;
                self.status = "已保存 · 请在 Clash 客户端中重新载入配置".into();
            }
            A::Reveal => cx.reveal_path(self.path.as_deref().context("请先保存配置")?),
            A::Restore if self.native() => {
                let file = self.catalog.plans[self.plan]
                    .backup()
                    .context("未找到该方案的备份")?;
                let v = v2::parse_rules(&read(&file)?)?;
                let source = v2::export(&v)?;
                self.page = Rules;
                self.offset = 0;
                self.commit(
                    Snapshot { v, source },
                    "已载入上次保存前的规则 · 点「保存方案」才会写入",
                    w,
                    cx,
                );
            }
            A::Restore => {
                let file = self
                    .path
                    .as_deref()
                    .and_then(latest)
                    .context("未找到这个文件的备份")?;
                let source = read(&file)?;
                let v = parse(&source)?;
                self.commit(
                    Snapshot { v, source },
                    "已载入最近的备份 · 确认后再保存",
                    w,
                    cx,
                );
            }
            A::Show(f) => self.show(f, w, cx),
            A::Cancel => {
                self.form = None;
                self.fields.clear()
            }
            A::Apply => self.apply(w, cx)?,
            A::Choose(t) => {
                self.target = t;
                if matches!(self.form, Some(Form::Target(_))) {
                    self.apply(w, cx)?
                }
            }
            A::Member(t) => {
                if self.members.contains(&t) {
                    self.members.retain(|s| s != &t)
                } else {
                    self.members.push(t)
                }
            }
            A::Kind(k) => self.kind = k,
            A::Move(i, delta) => self.edit(w, cx, |v| {
                let j = i.saturating_add_signed(delta as isize);
                let lines = items(v, RULES);
                if j < lines.len() {
                    lines.swap(i, j)
                }
                Ok(())
            })?,
            A::Delete(key, i) => self.edit(w, cx, |v| {
                if key == RULES {
                    items(v, key).remove(i);
                } else {
                    change_name(v, key, i, "")?
                }
                Ok(())
            })?,
            A::Toggle(key) => self.edit(w, cx, |v| {
                if key == "find-process-mode" {
                    v[key] = if field(v, key) == "off" {
                        "strict"
                    } else {
                        "off"
                    }
                    .into()
                } else {
                    v[key] = (!v[key].as_bool().unwrap_or(false)).into()
                }
                Ok(())
            })?,
            A::China => self.edit(w, cx, |v| {
                let cn = ["GEOSITE,CN,DIRECT", "GEOIP,CN,DIRECT"];
                let index = fallback(v).unwrap_or(list(v, RULES).len());
                let rules = items(v, RULES);
                if cn.iter().all(|s| rules.iter().any(|x| line(x) == *s)) {
                    rules.retain(|x| !cn.contains(&line(x)));
                } else {
                    for s in cn.into_iter().rev() {
                        if !rules.iter().any(|x| line(x) == s) {
                            rules.insert(index, s.into());
                        }
                    }
                }
                Ok(())
            })?,
            A::Undo(redo) => {
                let (from, to) = if redo {
                    (&mut self.redo, &mut self.undo)
                } else {
                    (&mut self.undo, &mut self.redo)
                };
                if let Some(doc) = from.pop() {
                    to.push(std::mem::replace(&mut self.doc, doc));
                    self.status = if redo { "已重做" } else { "已撤销" }.into();
                    self.offset = 0;
                    if self.page == Preview {
                        self.refresh_preview(w, cx)
                    }
                }
            }
            A::Revert => {
                self.refresh_preview(w, cx);
                self.status = "已还原至最近应用的版本".into()
            }
            A::PreviewApply => {
                if self.draft(cx) {
                    let source = self.preview.read(cx).value().to_string();
                    let v = if self.native() {
                        v2::parse_rules(&source)?
                    } else {
                        parse(&source)?
                    };
                    self.commit(Snapshot { v, source }, "配置修改已应用", w, cx);
                }
            }
            A::Check if self.native() => {
                v2::export(self.v())?;
                self.status = "JSON 结构校验通过 · 导入前请核对目标节点".into();
            }
            A::Check => {
                validate(self.v())?;
                self.status = "基础校验通过 · YAML、出口引用与 MATCH 顺序正常".into()
            }
            A::Copy(only_nodes) => {
                let text = if only_nodes {
                    let mut out = Value::Null;
                    out[NODES] = Value::Sequence(list(self.v(), NODES).to_vec());
                    serde_yaml::to_string(&out)?
                } else {
                    self.preview.read(cx).value().to_string()
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.status = "已复制配置 · 请勿公开分享".into()
            }
            A::Paste => {
                let text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .context("剪贴板没有文本")?;
                self.fields[0].update(cx, |s, cx| s.set_value(text, w, cx));
            }
            A::PageNum(n) => self.offset = n,
        }
        Ok(())
    }
}
fn main() {
    Application::new().with_assets(Assets).run(|cx| {
        gpui_component::init(cx);
        let dark = fs::read_to_string(home().join("theme")).is_ok_and(|s| s == "dark");
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        let bounds = Bounds::centered(None, size(px(1180.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(930.), px(650.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(format!("XProxyKit {VERSION}").into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |w, cx| {
                let view = cx.new(|cx| Kit::new(w, cx, dark));
                let incoming = std::env::args_os()
                    .skip(1)
                    .map(PathBuf::from)
                    .filter(|p| p.exists())
                    .collect::<Vec<_>>();
                view.update(cx, |s, cx| s.receive(incoming, w, cx));
                let commands = view.downgrade();
                cx.observe_keystrokes(move |e, w, cx| {
                    let k = &e.keystroke;
                    let _ = commands.update(cx, |s, cx| {
                        let action = match k.key.as_str() {
                            "escape" if s.form.is_some() => A::Cancel,
                            _ if s.form.is_some() || !k.modifiers.control => return,
                            "s" => A::Save(k.modifiers.shift),
                            "o" => A::Pick(Pick::Open),
                            "w" if s.page != Home => A::Clear,
                            "n" => A::New,
                            "z" if s.page != Preview => A::Undo(k.modifiers.shift),
                            "y" if s.page != Preview => A::Undo(true),
                            _ => return,
                        };
                        s.dispatch(action, w, cx)
                    });
                })
                .detach();
                let weak = view.downgrade();
                w.on_window_should_close(cx, move |w, cx| {
                    weak.update(cx, |s, cx| {
                        if s.form.is_some() {
                            return false;
                        }
                        if s.dirty(cx) {
                            s.show(Form::Discard(Box::new(A::Close)), w, cx);
                            cx.notify();
                            false
                        } else {
                            true
                        }
                    })
                    .unwrap_or(true)
                });
                cx.new(|cx| Root::new(view, w, cx))
            },
        )
        .unwrap();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}

impl Action {
    fn needs_discard_check(&self, confirmed: bool) -> bool {
        !confirmed
            && matches!(
                self,
                A::New
                    | A::Clear
                    | A::Open(_)
                    | A::Close
                    | A::Demo
                    | A::Load(Client::V2, ..)
                    | A::Profile(..)
                    | A::Plan(_)
                    | A::Transfer
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{A, Client, Home, Kit, NEW, Preview, fs, parse};
    #[test]
    fn unload_preserves_locations_and_file_only() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("profile.yaml");
        fs::write(&path, NEW).unwrap();
        let locations = [Some(tmp.path().to_owned()), None, None, None];
        let mut k = Kit::unloaded(true, locations.clone(), "", "");
        assert_eq!(k.page, Home);
        k.client = Client::Verge;
        k.page = Preview;
        k.path = Some(path.clone());
        k.doc.v = parse(NEW).unwrap();
        k.doc.source = "changed".into();
        k.undo.push(k.doc.clone());
        k.search = "Tokyo";
        k.preview = "draft";
        assert!(A::Clear.needs_discard_check(false));
        assert!(!A::Clear.needs_discard_check(true));
        k.clear_workspace("", "");
        assert_eq!(k.page, Home);
        assert!(k.dark);
        assert_eq!(k.locations, locations);
        assert!(
            k.path.is_none()
                && k.doc.v.is_null()
                && k.doc.source.is_empty()
                && k.undo.is_empty()
                && k.redo.is_empty()
                && k.search.is_empty()
                && k.preview.is_empty()
        );
        assert_eq!(fs::read_to_string(path).unwrap(), NEW);
    }
}
