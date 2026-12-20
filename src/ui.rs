use super::*;
use gpui::WindowControlArea as Area;
const PAGE_SIZE: usize = 60;
fn row() -> Div {
    div().flex().flex_row().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn grow() -> Div {
    div().flex_1().min_w_0()
}
fn icon(id: &str, n: f32) -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        format!("{id}.svg").into(),
    )))
    .size(px(n))
    .flex_shrink_0()
}
fn label(t: impl Into<SharedString>, n: f32, c: u32) -> Div {
    div().text_size(px(n)).text_color(rgb(c)).child(t.into())
}
fn bold(t: impl Into<SharedString>, n: f32, c: u32) -> Div {
    label(t, n, c).font_weight(FontWeight::SEMIBOLD)
}
fn action(id: impl Into<ElementId>, a: A, cx: &Cx) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .on_click(cx.listener(move |s, _, w, cx| s.dispatch(a.clone(), w, cx)))
}
#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    card: u32,
    ink: u32,
    sub: u32,
    line: u32,
    tint: u32,
    blue: u32,
    hover: u32,
    green: u32,
    red: u32,
}
impl Kit {
    fn colors(&self) -> Palette {
        if self.dark {
            Palette {
                bg: 0x141720,
                card: 0x1d222e,
                ink: 0xeff2ff,
                sub: 0x9daac4,
                line: 0x303848,
                tint: 0x263454,
                blue: 0x91afff,
                hover: 0x292f40,
                green: 0x55d6b2,
                red: 0xff929c,
            }
        } else {
            Palette {
                bg: 0xf5f7fc,
                card: 0xffffff,
                ink: 0x1d2942,
                sub: 0x677590,
                line: 0xe2e7f1,
                tint: 0xeaf0ff,
                blue: 0x385fdb,
                hover: 0xf2f5fc,
                green: 0x119776,
                red: 0xc53b51,
            }
        }
    }
    fn btn(&self, title: &'static str, img: &str, a: A, primary: bool, cx: &Cx) -> Stateful<Div> {
        let c = self.colors();
        action(title, a, cx)
            .gap(px(7.))
            .flex_shrink_0()
            .h(px(36.))
            .px(px(14.))
            .rounded(px(9.))
            .justify_center()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .when(!img.is_empty(), |d| d.child(icon(img, 17.)))
            .when(primary, |d| {
                d.bg(rgb(0x4669ed))
                    .text_color(rgb(0xffffff))
                    .hover(|d| d.bg(rgb(0x3254d9)))
            })
            .when(!primary, |d| {
                d.bg(rgb(c.card))
                    .border_1()
                    .border_color(rgb(c.line))
                    .text_color(rgb(c.ink))
                    .hover(|d| d.bg(rgb(c.hover)))
            })
            .child(title)
    }
    fn tool(&self, id: &'static str, i: usize, a: A, cx: &Cx) -> Stateful<Div> {
        let c = self.colors();
        action((id, i), a, cx)
            .size(px(30.))
            .justify_center()
            .rounded(px(7.))
            .hover(|d| d.bg(rgb(c.tint)))
            .child(icon(id, 16.))
    }
    fn card(&self) -> Div {
        let c = self.colors();
        col()
            .bg(rgb(c.card))
            .border_1()
            .border_color(rgb(c.line))
            .rounded(px(15.))
            .overflow_hidden()
            .flex_shrink_0()
    }
    fn info(&self, title: impl Into<SharedString>, detail: impl Into<SharedString>) -> Div {
        let c = self.colors();
        col()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(bold(title, 14., c.ink).truncate())
            .child(label(detail, 12., c.sub).truncate())
    }
    fn slab(&self) -> Div {
        let c = self.colors();
        row()
            .gap(px(12.))
            .px(px(19.))
            .min_h(px(68.))
            .border_b_1()
            .border_color(rgb(c.line))
            .flex_shrink_0()
    }
    fn chip(&self, text: impl Into<SharedString>) -> Div {
        let c = self.colors();
        label(text, 12., c.blue)
            .px(px(9.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(rgb(c.tint))
            .truncate()
    }
    fn window_bar(&self, w: &Window, cx: &Cx) -> Div {
        let c = self.colors();
        let mut bar = row()
            .bg(rgb(c.card))
            .h(px(51.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(c.line))
            .child(
                row()
                    .id("drag")
                    .pl(px(18.))
                    .gap(px(10.))
                    .flex_1()
                    .h_full()
                    .window_control_area(Area::Drag)
                    .child(icon("kit", 30.))
                    .child(bold("XProxyKit", 17., c.ink))
                    .child(label(VERSION, 11., c.sub)),
            )
            .child(self.tool(if self.dark { "sun" } else { "moon" }, 0, A::Theme, cx))
            .child(div().mx(px(10.)).w(px(1.)).h(px(16.)).bg(rgb(c.line)));
        for (i, (area, t)) in [
            (Area::Min, "─"),
            (Area::Max, if w.is_maximized() { "❐" } else { "□" }),
            (Area::Close, "×"),
        ]
        .into_iter()
        .enumerate()
        {
            bar = bar.child(
                row()
                    .id(("window", i))
                    .justify_center()
                    .w(px(45.))
                    .h_full()
                    .text_size(px(17.))
                    .text_color(rgb(c.sub))
                    .window_control_area(area)
                    .hover(move |d| {
                        if i == 2 {
                            d.bg(rgb(0xe84c5e)).text_color(rgb(0xffffff))
                        } else {
                            d.bg(rgb(c.hover))
                        }
                    })
                    .child(t),
            )
        }
        bar
    }
    fn nav(&self, compact: bool, cx: &Cx) -> Div {
        let c = self.colors();
        let mut side = col()
            .w(px(205.))
            .flex_shrink_0()
            .h_full()
            .px(px(12.))
            .pt(px(if compact { 10. } else { 20. }))
            .gap(px(if compact { 3. } else { 6. }))
            .border_r_1()
            .border_color(rgb(c.line))
            .bg(rgb(c.bg))
            .child(
                row()
                    .px(px(11.))
                    .justify_between()
                    .child(bold("客户端", 13., c.sub))
                    .child(
                        action("addclient", A::Go(Files), cx)
                            .justify_center()
                            .size(px(24.))
                            .rounded(px(6.))
                            .hover(|d| d.bg(rgb(c.tint)))
                            .child(bold("＋", 19., c.blue)),
                    ),
            );
        for client in ALL {
            let active = client == self.client;
            let found = self.has(client).is_some() || active;
            let hint = if !found {
                "选择客户端目录"
            } else if active {
                if client == Client::V2 {
                    if self.readonly {
                        "路由 · 仅导出"
                    } else if self.catalog.xray {
                        "Xray · 本地方案"
                    } else {
                        "路由 · 本地方案"
                    }
                } else if self.readonly {
                    "Mihomo · 受保护"
                } else {
                    "Mihomo · 本地"
                }
            } else if client == Client::V2 {
                "路由方案"
            } else {
                "Mihomo · 已定位"
            };
            side = side.child(
                action(("client", client as usize), A::Switch(client), cx)
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(10.))
                    .h(px(if compact { 54. } else { 62. }))
                    .bg(rgb(if active { c.tint } else { c.bg }))
                    .hover(|d| d.bg(rgb(c.tint)))
                    .child(icon(client.icon(), 32.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                bold(client.title(), 13., if active { c.blue } else { c.ink })
                                    .truncate(),
                            )
                            .child(label(hint, 11., c.sub).truncate()),
                    ),
            );
        }
        side = side.child(div().mx(px(10.)).my(px(10.)).h(px(1.)).bg(rgb(c.line)));
        for (id, title, a) in [
            ("nodes", "节点迁移", A::Go(Nodes)),
            ("folder", "定位配置", A::Go(Files)),
            ("file", "打开文件", A::Pick(Pick::Open)),
        ] {
            side = side.child(
                action(title, a, cx)
                    .gap(px(12.))
                    .h(px(if compact { 35. } else { 41. }))
                    .px(px(14.))
                    .rounded(px(9.))
                    .when(self.page == Files && id == "folder", |d| d.bg(rgb(c.tint)))
                    .hover(|d| d.bg(rgb(c.tint)))
                    .child(icon(id, 20.))
                    .child(label(title, 14., c.ink)),
            );
        }
        side.when(self.page != Home, |d| {
            d.child(
                action("clear-workspace", A::Clear, cx)
                    .gap(px(12.))
                    .h(px(if compact { 35. } else { 41. }))
                    .px(px(14.))
                    .rounded(px(9.))
                    .hover(|d| d.bg(rgb(c.tint)))
                    .child(icon("unload", 20.))
                    .child(label("清空工作区", 14., c.ink)),
            )
        })
        .child(grow())
        .child(
            row()
                .id("contact-author")
                .cursor_pointer()
                .on_click(|_, _, cx| cx.open_url("https://mrx.la"))
                .px(px(14.))
                .h(px(if compact { 34. } else { 40. }))
                .gap(px(12.))
                .rounded(px(9.))
                .hover(|d| d.bg(rgb(c.tint)))
                .child(icon("contact", 20.))
                .child(label("联系作者", 14., c.ink))
                .child(grow())
                .child(label("↗", 14., c.sub)),
        )
        .child(
            row()
                .mx(px(10.))
                .mb(px(20.))
                .gap(px(8.))
                .child(div().size(px(7.)).rounded_full().bg(rgb(c.green)))
                .child(label("本地编辑 · 不接管流量", 12., c.sub)),
        )
    }
    fn welcome(&self, cx: &Cx) -> Div {
        let c = self.colors();
        col()
            .flex_1()
            .min_h_0()
            .justify_center()
            .items_center()
            .gap(px(14.))
            .pb(px(44.))
            .child(icon("kit", 76.))
            .child(bold("打开一份配置", 25., c.ink))
            .child(label(
                "从左侧选择客户端，或将 YAML、路由 JSON 拖入窗口",
                14.,
                c.sub,
            ))
            .child(
                row()
                    .mt(px(12.))
                    .gap(px(12.))
                    .child(self.btn("打开配置文件", "", A::Pick(Pick::Open), true, cx))
                    .child(self.btn("新建配置", "file", A::New, false, cx))
                    .child(self.btn("载入示例", "rules", A::Demo, false, cx)),
            )
            .child(label(
                "Ctrl + O 打开文件     ·     Ctrl + N 新建配置",
                12.,
                c.sub,
            ))
    }
    fn heading(&self, cx: &Cx) -> Div {
        let c = self.colors();
        let dirty = self.dirty(cx);
        let detail = if self.native() {
            format!(
                "{}  ·  {}",
                self.catalog.plans[self.plan].title,
                if self.catalog.xray {
                    "Xray"
                } else {
                    "原生路由 JSON"
                }
            )
        } else {
            format!(
                "{}  ·  Mihomo",
                self.path
                    .as_deref()
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("未命名配置")
            )
        };
        let mut tabs = row().gap(px(28.)).border_b_1().border_color(rgb(c.line));
        for (page, label_) in [
            (Rules, "分流规则"),
            (
                Nodes,
                if self.native() {
                    "节点迁移"
                } else {
                    "节点与组"
                },
            ),
            (Geo, "地理数据库"),
            (Preview, "配置预览"),
            (
                Files,
                if self.native() {
                    "路由方案"
                } else {
                    "配置管理"
                },
            ),
        ] {
            let active =
                self.page == page || page == Rules && matches!(self.page, Apps | Domains | Ips);
            tabs = tabs.child(
                action(("tab", page as usize), A::Go(page), cx)
                    .h(px(42.))
                    .border_b_2()
                    .border_color(rgb(if active { c.blue } else { c.card }))
                    .child(bold(label_, 14., if active { c.blue } else { c.sub })),
            );
        }
        col()
            .gap(px(10.))
            .flex_shrink_0()
            .child(
                row()
                    .gap(px(9.))
                    .child(bold(self.client.title(), 23., c.ink))
                    .child(label(detail, 13., c.sub).truncate().flex_1())
                    .when(dirty, |d| d.child(self.chip("未保存")))
                    .child(self.tool("undo", 0, A::Undo(false), cx))
                    .child(self.tool("redo", 0, A::Undo(true), cx))
                    .when(
                        matches!(self.client, Client::Nyan | Client::Party | Client::Verge),
                        |d| d.child(self.btn("导出覆写", "", A::Show(Form::Overlay), false, cx)),
                    )
                    .when(self.native() && !self.readonly, |d| {
                        d.child(self.btn("导出 JSON", "", A::Save(true), false, cx))
                    })
                    .child(self.btn(
                        if self.native() {
                            if self.readonly {
                                "导出 JSON"
                            } else {
                                "保存方案"
                            }
                        } else if self.readonly {
                            "另存副本"
                        } else {
                            "保存配置"
                        },
                        "save",
                        A::Save(false),
                        true,
                        cx,
                    )),
            )
            .child(tabs)
    }
    fn target_btn(&self, i: Option<usize>, t: &str, cx: &Cx) -> Stateful<Div> {
        let c = self.colors();
        action(
            ("out", i.unwrap_or(usize::MAX)),
            A::Show(Form::Target(i)),
            cx,
        )
        .gap(px(7.))
        .px(px(11.))
        .h(px(32.))
        .w(px(139.))
        .rounded(px(8.))
        .bg(rgb(c.bg))
        .hover(|d| d.bg(rgb(c.tint)))
        .child(div().size(px(7.)).rounded_full().bg(rgb(match t {
            "DIRECT" | "direct" => c.green,
            "REJECT" | "block" => c.red,
            _ => c.blue,
        })))
        .child(label(friendly(t), 13., c.ink).flex_1().truncate())
        .child(icon("down", 13.))
    }
    fn pager(&self, d: Div, len: usize, cx: &Cx) -> Div {
        if len <= PAGE_SIZE {
            return d;
        }
        let n = self.offset.min((len - 1) / PAGE_SIZE);
        let total = len.div_ceil(PAGE_SIZE);
        d.child(
            row()
                .p(px(12.))
                .justify_center()
                .gap(px(15.))
                .child(self.btn("上一页", "", A::PageNum(n.saturating_sub(1)), false, cx))
                .child(self.chip(format!("{} / {total}", n + 1)))
                .child(self.btn("下一页", "", A::PageNum((n + 1).min(total - 1)), false, cx)),
        )
    }
    fn routes(&self, cx: &Cx) -> (Div, Div) {
        let c = self.colors();
        let native = self.native();
        let v = self.v();
        let mut bars = row().gap(px(5.));
        let mut ids = vec![];
        let mut totals = [0usize; 4];
        let default_rule = fallback(v);
        for (i, x) in list(v, RULES).iter().enumerate() {
            let r = at(v, i);
            if r.as_ref().is_some_and(|r| r.kind == "MATCH") {
                continue;
            }
            let (kind, val, target) = if native {
                let (k, s) = v2::describe(x);
                (k.to_owned(), s, field(x, "OutboundTag").to_owned())
            } else if let Some(r) = r {
                if let Some(p) = r.directory() {
                    ("DIRECTORY".into(), p, r.target)
                } else {
                    (r.kind, r.value, r.target)
                }
            } else {
                ("高级规则".into(), line(x).into(), String::new())
            };
            let (filter, graphic) = match kind.as_str() {
                "DIRECTORY" => (Apps, "client-dir"),
                "Process" | "PROCESS-NAME" | "PROCESS-PATH" | "PROCESS-PATH-REGEX"
                | "PROCESS-NAME-REGEX" => (Apps, "client-exe"),
                "IP-CIDR" | "IP-CIDR6" | "GEOIP" | "Ip" => (Ips, "client-ip"),
                "Domain" | "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE" => {
                    (Domains, "client-web")
                }
                _ => (Rules, "client-spark"),
            };
            totals[0] += 1;
            if filter != Rules {
                totals[match filter {
                    Apps => 1,
                    Domains => 2,
                    _ => 3,
                }] += 1
            }
            if self.page == Rules || self.page == filter {
                ids.push((i, kind, val, target, graphic, filter == Apps))
            }
        }
        for (i, (page, name)) in [
            (Rules, "全部"),
            (Apps, "程序"),
            (Domains, "域名"),
            (Ips, "IP"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.page == page;
            bars = bars.child(
                action(("filter", i), A::Go(page), cx)
                    .rounded(px(8.))
                    .px(px(13.))
                    .h(px(33.))
                    .when(active, |d| d.bg(rgb(c.tint)))
                    .hover(|d| d.bg(rgb(c.hover)))
                    .child(bold(
                        format!("{name}  {}", totals[i]),
                        13.,
                        if active { c.blue } else { c.sub },
                    )),
            );
        }
        bars = bars
            .child(grow())
            .when(!native, |d| {
                d.child(label("默认出口", 13., c.sub))
                    .child(self.target_btn(
                        default_rule,
                        &default_target(v).unwrap_or_else(|| "选择节点".into()),
                        cx,
                    ))
            })
            .child(self.btn(
                "＋  添加规则",
                "",
                A::Show(Form::Rule(None, self.page == Apps)),
                true,
                cx,
            ));
        let header = |s: &str| label(s.to_owned(), 12., c.sub);
        let mut card = self.card().rounded(px(11.)).child(
            row()
                .px(px(14.))
                .gap(px(9.))
                .h(px(36.))
                .bg(rgb(c.bg))
                .child(header("#").w(px(27.)))
                .child(header("匹配对象").flex_grow().flex_basis(px(90.)))
                .child(header("备注").flex_1())
                .child(header("网络出口").w(px(139.)))
                .child(header("启用").w(px(39.)))
                .child(header("顺序").w(px(90.))),
        );
        let len = ids.len();
        if len == 0 {
            card = card.child(row().h(px(80.)).justify_center().child(label(
                "暂无匹配项，点击「添加规则」开始",
                13.,
                c.sub,
            )))
        }
        for (i, kind, val, t, graphic, app) in ids
            .into_iter()
            .skip(self.offset.min(len.saturating_sub(1) / PAGE_SIZE) * PAGE_SIZE)
            .take(PAGE_SIZE)
        {
            let x = &v[RULES][i];
            let on = enabled(x);
            let n = note(x);
            let edit = if native {
                A::Show(Form::Native(i))
            } else if t.is_empty() {
                A::Go(Preview)
            } else {
                A::Show(Form::Rule(Some(i), app))
            };
            card = card.child(
                row()
                    .px(px(14.))
                    .gap(px(9.))
                    .h(px(61.))
                    .border_t_1()
                    .border_color(rgb(c.line))
                    .hover(|d| d.bg(rgb(c.hover)))
                    .child(label((i + 1).to_string(), 12., c.sub).w(px(27.)))
                    .child(
                        action(("editrule", i), edit, cx)
                            .flex_grow()
                            .flex_basis(px(90.))
                            .min_w_0()
                            .gap(px(11.))
                            .child(icon(graphic, 30.))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(3.))
                                    .child(
                                        bold(val, 14., if on { c.ink } else { c.sub }).truncate(),
                                    )
                                    .child(
                                        label(kind_name(&kind).to_owned(), 11., c.sub).truncate(),
                                    ),
                            ),
                    )
                    .child(
                        action(("memo", i), A::Show(Form::Note(i)), cx)
                            .flex_1()
                            .min_w_0()
                            .gap(px(5.))
                            .child(
                                label(
                                    if n.is_empty() { "添加备注" } else { n }.to_owned(),
                                    13.,
                                    c.sub,
                                )
                                .truncate(),
                            )
                            .child(icon("edit", 13.)),
                    )
                    .when(!t.is_empty(), |d| d.child(self.target_btn(Some(i), &t, cx)))
                    .when(t.is_empty(), |d| {
                        d.child(header("在预览中编辑").w(px(139.)))
                    })
                    .child(
                        action(("enable", i), A::Enable(i), cx)
                            .w(px(39.))
                            .h(px(22.))
                            .rounded_full()
                            .p(px(3.))
                            .bg(rgb(if on { 0x4974f5 } else { 0x9ca9bd }))
                            .when(on, |d| d.justify_end())
                            .child(div().size(px(16.)).rounded_full().bg(rgb(0xffffff))),
                    )
                    .child(
                        row()
                            .w(px(90.))
                            .when(i > 0, |d| d.child(self.tool("up", i, A::Move(i, -1), cx)))
                            .when(i == 0, |d| d.child(div().w(px(30.))))
                            .when(
                                i + 1 < list(v, RULES).len() && Some(i + 1) != default_rule,
                                |d| d.child(self.tool("down", i, A::Move(i, 1), cx)),
                            )
                            .child(grow())
                            .child(self.tool("trash", i, A::Delete(RULES, i), cx)),
                    ),
            );
        }
        let mut bottom = row()
            .h(px(51.))
            .gap(px(10.))
            .px(px(16.))
            .border_t_1()
            .border_color(rgb(c.line));
        bottom = bottom.child(grow()).child(label(
            if native {
                if self.readonly {
                    "受保护方案或独立 JSON · 仅导出"
                } else {
                    "保存前自动备份 · 仅更新当前方案"
                }
            } else {
                "按顺序匹配，首条命中生效"
            },
            12.,
            c.sub,
        ));
        (
            bars.flex_shrink_0(),
            self.pager(card, len, cx).child(bottom),
        )
    }
    fn drop_zone(&self, cx: &Cx) -> Div {
        let c = self.colors();
        let can_dir = !self.native() || self.catalog.xray;
        row()
            .flex_shrink_0()
            .h(px(58.))
            .rounded(px(11.))
            .gap(px(12.))
            .justify_center()
            .bg(rgb(c.bg))
            .border_1()
            .border_color(rgb(c.line))
            .child(icon("drop", 29.))
            .child(label(
                if can_dir {
                    "拖入程序或文件夹，或点击选择"
                } else {
                    "拖入程序 · 目录规则需确认使用 Xray"
                },
                13.,
                c.sub,
            ))
            .child(self.btn("程序", "apps", A::Pick(Pick::Apps), false, cx))
            .when(can_dir, |d| {
                d.child(self.btn("文件夹", "folder", A::Pick(Pick::Folder), false, cx))
            })
    }
    fn nodes(&self, cx: &Cx) -> Div {
        if self.native() {
            let c = self.colors();
            let n = self.catalog.nodes.len();
            if self.catalog.total == 0 {
                return self.card().child(
                    self.slab()
                        .child(self.info("从 v2rayN 迁移", "选择便携版目录，读取节点和路由方案"))
                        .child(self.btn(
                            "选择目录",
                            "folder",
                            A::Pick(Pick::Locate(Client::V2)),
                            false,
                            cx,
                        )),
                );
            }
            let mut card = self.card().child(
                self.slab()
                    .child(self.info(
                        format!("v2rayN → Mihomo  ·  可转换 {n} / {}", self.catalog.total),
                        "生成独立 YAML，重名节点自动编号，原数据库保持不变",
                    ))
                    .child(self.btn("生成 Clash 配置", "", A::Transfer, true, cx)),
            );
            for node in self
                .catalog
                .nodes
                .iter()
                .skip(self.offset * PAGE_SIZE)
                .take(PAGE_SIZE)
            {
                card = card.child(
                    row()
                        .px(px(18.))
                        .h(px(40.))
                        .gap(px(9.))
                        .child(icon("nodes", 18.))
                        .child(label(name(node).to_owned(), 14., c.ink).truncate().flex_1())
                        .child(self.chip(field(node, "type").to_owned())),
                )
            }
            return self.pager(card, n, cx);
        }
        let c = self.colors();
        let mut d = col().gap(px(16.)).child(
            row()
                .gap(px(9.))
                .flex_wrap()
                .child(self.btn("转换分享链接", "add", A::Show(Form::Import), true, cx))
                .child(self.btn(
                    "从 v2rayN 迁移",
                    "client-v2",
                    A::Pick(Pick::Migration),
                    false,
                    cx,
                ))
                .child(self.btn("导入文本", "file", A::Pick(Pick::Links), false, cx))
                .child(self.btn("新建代理组", "group", A::Show(Form::Group(None)), false, cx))
                .child(grow())
                .child(self.btn("复制节点 YAML", "", A::Copy(true), false, cx)),
        );
        let default = default_target(self.v());
        let len = list(self.v(), NODES).len();
        for (key, title) in [(NODES, "代理节点"), (GROUPS, "代理组")] {
            let entries = list(self.v(), key);
            let mut card = self.card().child(
                row()
                    .px(px(19.))
                    .h(px(54.))
                    .gap(px(9.))
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .child(bold(title, 16., c.ink))
                    .child(self.chip(entries.len().to_string())),
            );
            if entries.is_empty() {
                card = card.child(
                    col()
                        .items_center()
                        .justify_center()
                        .h(px(132.))
                        .gap(px(10.))
                        .child(icon(if key == NODES { "nodes" } else { "group" }, 30.))
                        .child(label(
                            if key == NODES {
                                "粘贴 v2rayN 分享链接，在本机批量转换为 Clash 节点"
                            } else {
                                "可将多个节点加入手动选择或自动测速组"
                            },
                            13.,
                            c.sub,
                        )),
                )
            }
            let start = if key == NODES {
                self.offset.min(len.saturating_sub(1) / PAGE_SIZE) * PAGE_SIZE
            } else {
                0
            };
            for (i, item) in entries
                .iter()
                .enumerate()
                .skip(start)
                .take(if key == NODES { PAGE_SIZE } else { usize::MAX })
            {
                let is_node = key == NODES;
                let kind = field(item, "type");
                let details = if is_node {
                    format!(
                        "{}:{}  ·  {}{}",
                        field(item, "server"),
                        item["port"].as_u64().unwrap_or(0),
                        if field(item, "network").is_empty() {
                            "TCP".into()
                        } else {
                            field(item, "network").to_uppercase()
                        },
                        if item["reality-opts"].is_mapping() {
                            "  ·  Reality"
                        } else if item["tls"].as_bool() == Some(true) {
                            "  ·  TLS"
                        } else {
                            ""
                        }
                    )
                } else {
                    list(item, NODES)
                        .iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join("  /  ")
                };
                let editable = is_node
                    || matches!(kind, "select" | "url-test")
                        && item["use"].is_null()
                        && item["include-all"].is_null();
                let id = if is_node { i } else { i + len };
                card = card.child(
                    self.slab()
                        .child(icon(if is_node { "nodes" } else { "group" }, 23.))
                        .child(self.info(name(item).to_owned(), details))
                        .child(self.chip(kind.to_uppercase()))
                        .when(item["skip-cert-verify"].as_bool() == Some(true), |d| {
                            d.child(label("跳过证书校验", 12., c.red))
                        })
                        .when(default.as_deref() == Some(name(item)), |d| {
                            d.child(self.chip("默认出口"))
                        })
                        .when(default.as_deref() != Some(name(item)), |d| {
                            d.child(
                                action(
                                    ("make-default", id),
                                    A::DefaultOutlet(name(item).to_owned()),
                                    cx,
                                )
                                .px(px(10.))
                                .h(px(30.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(rgb(c.line))
                                .hover(|d| d.bg(rgb(c.tint)))
                                .child(label(
                                    "设为默认",
                                    13.,
                                    c.blue,
                                )),
                            )
                        })
                        .when(editable, |d| {
                            d.child(self.tool(
                                "edit",
                                id,
                                A::Show(if is_node {
                                    Form::Node(i)
                                } else {
                                    Form::Group(Some(i))
                                }),
                                cx,
                            ))
                        })
                        .child(self.tool("trash", id, A::Delete(key, i), cx)),
                );
            }
            if key == NODES {
                card = self.pager(card, len, cx)
            }
            d = d.child(card)
        }
        d.child(label(
            "「设为默认」只修改末尾的 MATCH 规则。要指定某个应用使用的节点，请在分流规则中选择网络出口。",
            13.,
            c.sub,
        ))
    }
    fn toggle(
        &self,
        key: &'static str,
        title: &'static str,
        detail: &'static str,
        on: bool,
        a: A,
        cx: &Cx,
    ) -> Div {
        self.slab().child(self.info(title, detail)).child(
            action(key, a, cx)
                .w(px(42.))
                .h(px(24.))
                .p(px(3.))
                .rounded_full()
                .bg(rgb(if on { 0x4974f5 } else { 0x9ca9bd }))
                .when(on, |d| d.justify_end())
                .child(div().size(px(18.)).rounded_full().bg(rgb(0xffffff))),
        )
    }
    fn geo_page(&self, cx: &Cx) -> Div {
        let v = self.v();
        let c = self.colors();
        let cn = ["GEOSITE,CN,DIRECT", "GEOIP,CN,DIRECT"]
            .iter()
            .all(|r| list(v, RULES).iter().any(|x| line(x) == *r));
        let mut db = self.card().child(
            self.slab()
                .child(icon("folder", 24.))
                .child(self.info("数据库目录", self.geo.display().to_string()))
                .child(self.btn("选择目录", "", A::Pick(Pick::GeoFolder), false, cx)),
        );
        for (k, s) in &self.databases {
            db = db.child(
                row()
                    .h(px(36.))
                    .px(px(20.))
                    .gap(px(12.))
                    .child(icon("geo", 18.))
                    .child(label(k.clone(), 13., c.ink))
                    .child(grow())
                    .child(label(s.clone(), 13., c.sub)),
            )
        }
        if self.native() {
            return col().gap(px(12.)).child(db).child(label(
                "v2rayN 的资源更新由客户端管理。此处只查看文件状态。",
                13.,
                c.sub,
            ));
        }
        col()
            .gap(px(11.))
            .child(
                self.card()
                    .child(self.toggle(
                        "auto",
                        "自动更新数据库",
                        "由客户端加载此配置后执行",
                        v["geo-auto-update"].as_bool() == Some(true),
                        A::Toggle("geo-auto-update"),
                        cx,
                    ))
                    .child(
                        self.slab()
                            .child(self.info(
                                "更新间隔与来源",
                                format!(
                                    "每 {} 小时 · {}",
                                    v["geo-update-interval"].as_u64().unwrap_or(24),
                                    if v["geox-url"].is_mapping() {
                                        "已配置更新源"
                                    } else {
                                        "使用内核默认更新源"
                                    }
                                ),
                            ))
                            .child(self.btn("编辑来源", "", A::Show(Form::GeoEdit), false, cx)),
                    )
                    .child(self.toggle(
                        "mode",
                        "使用 GeoIP DAT 格式",
                        "关闭时使用 MMDB 数据库",
                        v["geodata-mode"].as_bool() == Some(true),
                        A::Toggle("geodata-mode"),
                        cx,
                    ))
                    .child(self.toggle(
                        "cn",
                        "中国大陆域名与 IP 直连",
                        "在默认出口前加入 GEOSITE,CN 与 GEOIP,CN 两条直连规则",
                        cn,
                        A::China,
                        cx,
                    )),
            )
            .child(db)
            .child(label(
                "此目录用于查看数据库和校验配置，实际运行路径由 Clash 客户端管理。",
                12.,
                c.sub,
            ))
    }
    fn files(&self, cx: &Cx) -> Div {
        let c = self.colors();
        let v = self.v();
        let mut locate = self.card();
        for client in ALL {
            locate = locate.child(
                self.slab()
                    .child(icon(client.icon(), 28.))
                    .child(
                        self.info(
                            client.title(),
                            self.has(client)
                                .map(|p| p.display().to_string())
                                .unwrap_or("选择便携版所在目录或客户端数据目录".into()),
                        ),
                    )
                    .child(
                        action(("path", client as usize), A::Pick(Pick::Locate(client)), cx)
                            .child(self.chip("选择目录")),
                    ),
            )
        }
        if self.native() {
            let mut plans = self.card().child(
                self.slab()
                    .child(self.info("路由方案", "本地方案支持直接保存 · 订阅或锁定方案仅可导出"))
                    .when(self.catalog.plans[self.plan].backup().is_some(), |d| {
                        d.child(self.btn("载入上次备份", "undo", A::Restore, false, cx))
                    })
                    .child(self.btn("新建 YAML", "file", A::New, false, cx)),
            );
            for (i, plan) in self.catalog.plans.iter().enumerate() {
                plans = plans.child(
                    action(("plan", i), A::Plan(i), cx)
                        .h(px(45.))
                        .px(px(17.))
                        .gap(px(10.))
                        .hover(|d| d.bg(rgb(c.hover)))
                        .child(label(plan.title.clone(), 14., c.ink).truncate())
                        .when(!plan.writable(), |d| d.child(label("仅导出", 12., c.sub)))
                        .when(i == self.plan, |d| d.child(self.chip("编辑中"))),
                )
            }
            return col().gap(px(16.)).child(plans).child(locate);
        }
        let backup = self.path.as_deref().and_then(latest);
        col()
            .gap(px(15.))
            .child(
                row()
                    .gap(px(9.))
                    .child(self.btn("新建配置", "add", A::New, true, cx))
                    .child(self.btn("打开文件", "file", A::Pick(Pick::Open), false, cx))
                    .child(self.btn(
                        "选择配置目录",
                        "folder",
                        A::Pick(Pick::Directory),
                        false,
                        cx,
                    ))
                    .child(self.btn("载入示例", "", A::Demo, false, cx)),
            )
            .child(locate)
            .child(
                self.card()
                    .child(
                        self.slab()
                            .child(icon("file", 24.))
                            .child(
                                self.info(
                                    "当前配置",
                                    self.path
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or("尚未保存到磁盘".into()),
                                ),
                            )
                            .when(self.path.is_some(), |d| {
                                d.child(self.btn("定位", "", A::Reveal, false, cx))
                            })
                            .child(self.btn("另存为", "", A::Save(true), false, cx)),
                    )
                    .child(
                        self.slab()
                            .child(
                                self.info(
                                    "最近备份",
                                    backup
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or("覆盖已有文件前，在同目录保留原始副本".into()),
                                ),
                            )
                            .when(backup.is_some(), |d| {
                                d.child(self.btn("载入备份", "", A::Restore, false, cx))
                            }),
                    ),
            )
            .child(
                self.card()
                    .child(
                        self.slab()
                            .child(self.info(
                                "工作模式与混合端口",
                                format!(
                                        "{}  ·  {}",
                                        if field(v, "mode").is_empty() {
                                            "rule"
                                        } else {
                                            field(v, "mode")
                                        },
                                        v["mixed-port"]
                                            .as_u64()
                                            .map(|p| p.to_string())
                                            .unwrap_or("未配置混合端口".into())
                                    ),
                            ))
                            .child(self.btn("编辑设置", "", A::Show(Form::Basic), false, cx)),
                    )
                    .child(self.toggle(
                        "process",
                        "识别进程",
                        "开启后支持程序与目录规则",
                        field(v, "find-process-mode") != "off",
                        A::Toggle("find-process-mode"),
                        cx,
                    ))
                    .child(self.toggle(
                        "lan",
                        "允许局域网访问",
                        "允许同一网络中的设备连接代理端口",
                        v["allow-lan"].as_bool() == Some(true),
                        A::Toggle("allow-lan"),
                        cx,
                    ))
                    .child(self.toggle(
                        "ipv6",
                        "IPv6",
                        "允许处理 IPv6 连接",
                        v["ipv6"].as_bool().unwrap_or(false),
                        A::Toggle("ipv6"),
                        cx,
                    )),
            )
            .child(label(
                "保存时改过的区块可能重新排版或丢失注释。订阅更新可能覆盖修改，建议另存本地副本。",
                12.,
                c.sub,
            ))
    }
    fn preview_page(&self, cx: &Cx) -> Div {
        let c = self.colors();
        col().flex_1().min_h_0().gap(px(12.)).child(row().gap(px(9.))
        .child(self.btn("应用编辑","",A::PreviewApply,true,cx))
        .child(self.btn("还原编辑","",A::Revert,false,cx)).child(self.btn("基础校验","",A::Check,false,cx))
        .when(!self.native(),|d|d.child(self.btn(if self.running{"校验中…"}else{"选择内核校验"},"",A::Pick(Pick::Core),false,cx)))
        .child(grow()).child(self.btn(if self.native(){"复制 JSON"}else{"复制 YAML"},"",A::Copy(false),false,cx)).child(self.btn("另存为","",A::Save(true),false,cx)))
        .child(div().flex_1().min_h_0().font_family("Consolas").child(Input::new(&self.preview).w_full().h_full()))
        .child(label(if self.native(){"本地方案支持退出 v2rayN 后直接保存。另存为只导出 JSON，不更新数据库。"}else{"校验只选择可信的 Mihomo 程序。内核可能下载缺失资源，临时目录无法解析部分相对路径。"},12.,c.sub))
    }

    fn choices(&self, values: Vec<String>, mode: u8, cx: &Cx) -> Div {
        let c = self.colors();
        let searchable = mode != 1 && values.len() > 10;
        let filter = if searchable {
            self.search.read(cx).value().trim().to_lowercase()
        } else {
            String::new()
        };
        let mut d = row()
            .id(("choices", mode as usize))
            .gap(px(7.))
            .flex_wrap()
            .max_h(px(if mode == 1 { 152. } else { 116. }))
            .overflow_y_scroll();
        let groups: std::collections::HashSet<_> =
            list(self.v(), GROUPS).iter().map(name).collect();
        let mut seen = 0;
        for (i, s) in values
            .into_iter()
            .filter(|s| filter.is_empty() || s.to_lowercase().contains(&filter))
            .enumerate()
        {
            seen += 1;
            if seen > 150 {
                d = d.child(label("仅显示前 150 项，请搜索更多", 12., c.sub));
                break;
            }
            let (chosen, a) = match mode {
                1 => (self.kind == s, A::Kind(s.clone())),
                2 => (self.members.contains(&s), A::Member(s.clone())),
                _ => (self.target == s, A::Choose(s.clone())),
            };
            d = d.child(
                action(("choice", mode as usize * 100000 + i), a, cx)
                    .when(
                        mode == 0 && !self.native() && !BUILTINS.contains(&s.as_str()),
                        |d| {
                            d.gap(px(6.)).child(icon(
                                if groups.contains(s.as_str()) {
                                    "group"
                                } else {
                                    "nodes"
                                },
                                15.,
                            ))
                        },
                    )
                    .px(px(11.))
                    .h(px(32.))
                    .max_w(px(460.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(if chosen { c.blue } else { c.line }))
                    .bg(rgb(if chosen { c.tint } else { c.card }))
                    .hover(|d| d.bg(rgb(c.tint)))
                    .child(
                        label(
                            if mode == 1 {
                                kind_name(&s).to_owned()
                            } else {
                                friendly(&s)
                            },
                            13.,
                            if chosen { c.blue } else { c.ink },
                        )
                        .truncate(),
                    ),
            )
        }
        col()
            .gap(px(7.))
            .when(searchable, |d| d.child(Input::new(&self.search).w_full()))
            .child(d)
            .when(seen == 0, |d| d.child(label("没有匹配的出口", 13., c.sub)))
    }
    fn modal(&self, f: &Form, w: &Window, cx: &Cx) -> Div {
        let c = self.colors();
        let (title, apply) = match f {
            Form::Profiles(..) => ("选择要编辑的配置", ""),
            Form::Overlay => ("导出规则覆写", "选择导出位置"),
            Form::Note(_) => ("规则备注", "保存备注"),
            Form::Native(_) => ("编辑 v2rayN 规则", "应用规则"),
            Form::Rule(index, _) => (
                if index.is_some() {
                    "编辑规则"
                } else {
                    "添加规则"
                },
                "应用规则",
            ),
            Form::Drop(_) => ("为程序选择出口", "添加规则"),
            Form::Target(i) if !self.native() && *i == fallback(self.v()) => ("选择默认出口", ""),
            Form::Target(_) => ("选择网络出口", ""),
            Form::Import => ("转换分享链接", "转换并添加"),
            Form::Node(_) => ("编辑节点", "应用"),
            Form::Group(_) => ("设置代理组", "应用"),
            Form::GeoEdit => ("更新间隔与来源", "应用"),
            Form::Basic => ("工作模式与端口", "应用"),
            Form::Discard(a) if matches!(**a, A::Clear) => ("清空工作区？", "放弃修改并清空"),
            Form::Discard(_) => ("放弃未保存的修改？", "放弃并继续"),
            Form::Overwrite(_) => ("覆盖已有文件？", "备份并覆盖"),
        };
        let mut body = col().gap(px(12.));
        let hint = |t: &str| label(t.to_owned(), 13., c.sub);
        let field_row = |k: &str, i: usize| {
            row()
                .gap(px(10.))
                .child(hint(k).w(px(80.)))
                .child(grow().child(Input::new(&self.fields[i]).w_full().when(
                    matches!(f, Form::Native(_)) && matches!(i,0..=2|5..=6),
                    |e| e.h(px(66.)),
                )))
        };
        let kinds =
            |opts: &[&str]| self.choices(opts.iter().map(|s| s.to_string()).collect(), 1, cx);
        let out = || self.choices(self.outlets(), 0, cx);
        match f {
            Form::Profiles(client, path, remember, profiles) => {
                body = body.child(hint("仅打开所选配置，不切换客户端正在使用的配置。"));
                for (i, p) in profiles.iter().enumerate() {
                    body = body.child(
                        action(
                            ("profile", i),
                            A::Profile(*client, path.clone(), *remember, p.clone()),
                            cx,
                        )
                        .gap(px(10.))
                        .px(px(14.))
                        .h(px(62.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(c.line))
                        .hover(|d| d.bg(rgb(c.tint)))
                        .child(icon("file", 22.))
                        .child(
                            self.info(
                                p.title.clone(),
                                p.path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                            ),
                        )
                        .when(p.current, |d| d.child(self.chip("客户端当前")))
                        .child(hint(if p.readonly {
                            "仅另存"
                        } else {
                            "本地"
                        })),
                    )
                }
            }
            Form::Overlay => {
                body = body
                    .child(bold("将替换目标配置的整份规则列表", 16., c.ink))
                    .child(hint(
                        "仅包含 rules 和规则备注。订阅刷新后，新的上游规则不会自动合并。",
                    ))
                    .child(hint(
                        "节点、代理组和规则集仍来自目标配置。若它们有变化，请另存完整配置。",
                    ))
                    .child(hint(
                        "请在客户端中创建本地 YAML 覆写并关联目标配置。不会写入客户端目录。",
                    ))
            }
            Form::Note(_) => body = body.child(field_row("备注", 0)),
            Form::Native(_) => {
                let pair = |a: &str, i: usize, b: &str, j: usize| {
                    row()
                        .gap(px(18.))
                        .child(grow().child(field_row(a, i)))
                        .child(grow().child(field_row(b, j)))
                };
                body = body
                    .child(
                        row()
                            .gap(px(18.))
                            .child(grow().child(field_row("备注", 7)))
                            .child(div().w(px(168.)).child(field_row("匹配顺序", 8))),
                    )
                    .child(hint("网络出口 · 仅列出名称唯一的节点"))
                    .child(out())
                    .child(hint("匹配条件 · 域名、IP 和程序可每行填写一项"))
                    .child(pair("域名", 0, "IP", 1))
                    .child(field_row("程序", 2))
                    .child(pair("端口", 3, "网络", 4))
                    .child(pair("协议", 5, "入站标签", 6));
            }
            Form::Rule(_, _app) => {
                body = body
                    .child(hint("匹配方式"))
                    .child(kinds(
                        &PROGRAM_CHOICES
                            .into_iter()
                            .chain(TYPES)
                            .filter(|k| {
                                !self.native()
                                    || (!k.ends_with("REGEX")
                                        && *k != "RULE-SET"
                                        && (*k != "DIRECTORY" || self.catalog.xray))
                            })
                            .collect::<Vec<_>>(),
                    ))
                    .child(field_row("匹配内容", 0))
                    .child(hint(match self.kind.as_str() {
                        "DOMAIN-SUFFIX" => "例如 example.org，包含该域名和所有子域名",
                        "DOMAIN" => "仅匹配完整域名，例如 www.example.org",
                        "DOMAIN-KEYWORD" => "例如 example，匹配包含该关键词的域名",
                        "IP-CIDR" => "例如 192.168.1.0/24，单个地址请加 /32",
                        "IP-CIDR6" => "例如 2001:db8::/32，单个地址请加 /128",
                        "GEOSITE" | "GEOIP" => "例如 CN，需本地数据库支持",
                        "RULE-SET" => "请填写已有 rule-providers 名称",
                        "PROCESS-NAME" => "填写进程名，包含 .exe 后缀",
                        "DIRECTORY" => r"填写文件夹路径，例如 D:\Games，自动包含子目录",
                        "PROCESS-PATH" => r"填写完整路径，例如 D:\Games\Game.exe",
                        _ => "填写正则表达式",
                    }))
                    .child(field_row("备注", 1))
                    .child(field_row("匹配顺序", 2))
                    .child(hint("填写序号，1 表示最先匹配。"))
                    .child(hint(if self.native() {
                        "网络出口"
                    } else {
                        "网络出口 · 可直接选择节点或代理组"
                    }))
                    .child(out())
            }
            Form::Drop(paths) => {
                body = body.child(hint(&format!(
                    "已选择 {} 项 · 目录自动包含子目录",
                    paths.len()
                )));
                if paths.iter().any(|p| p.is_file()) {
                    body = body.child(kinds(&["PROCESS-PATH", "PROCESS-NAME"]));
                }
                for path in paths.iter().take(4) {
                    body = body.child(
                        row()
                            .gap(px(8.))
                            .child(icon(if path.is_dir() { "folder" } else { "apps" }, 20.))
                            .child(label(path.display().to_string(), 13., c.ink).truncate()),
                    )
                }
                body = body
                    .child(field_row("备注", 0))
                    .child(hint("网络出口"))
                    .child(out())
            }
            Form::Target(i) => {
                body = body
                    .child(hint(if self.native() {
                        "点击出口立即应用。仅列出名称唯一的节点。"
                    } else if *i == fallback(self.v()) {
                        "未命中其他规则时使用此出口。选择后请保存并在客户端重载。"
                    } else {
                        "选择一个节点或代理组。仅修改这条规则的出口。"
                    }))
                    .child(out())
            }
            Form::Import => {
                body = body
                    .child(hint(
                        "支持 VLESS、VMess、Trojan、SS、Hysteria2，仅在本机解析。",
                    ))
                    .child(Input::new(&self.fields[0]).w_full().h(px(176.)))
                    .child(kinds(&["keep", "first"]))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(self.btn("从剪贴板粘贴", "", A::Paste, false, cx))
                            .child(hint("同名节点自动编号，转换后可在配置预览中查看。")),
                    )
            }
            Form::Node(_) => {
                body = body
                    .child(field_row("名称", 0))
                    .child(field_row("服务器", 1))
                    .child(field_row("端口", 2))
                    .child(hint(
                        "修改名称时同步更新常规规则与代理组，其他参数在配置预览中编辑。",
                    ))
            }
            Form::Group(_) => {
                body = body
                    .child(field_row("组名称", 0))
                    .child(kinds(&["select", "url-test"]))
                    .child(hint("按选择顺序添加成员，自动测速组会使用延迟较低的节点。"))
                    .child(
                        self.choices(
                            ["DIRECT", "REJECT"]
                                .into_iter()
                                .chain(list(self.v(), NODES).iter().map(name))
                                .map(String::from)
                                .collect(),
                            2,
                            cx,
                        ),
                    )
            }
            Form::GeoEdit => {
                for (i, k) in ["间隔（时）", "GeoIP", "GeoSite", "MMDB", "ASN"]
                    .iter()
                    .enumerate()
                {
                    body = body.child(field_row(k, i))
                }
                body = body.child(hint("仅使用可信的数据库地址，建议 HTTPS。"))
            }
            Form::Basic => {
                body = body
                    .child(kinds(&["rule", "global", "direct"]))
                    .child(hint("要让程序和域名分流生效，请选择规则模式。"))
                    .child(field_row("混合端口", 0))
            }
            Form::Discard(a) if matches!(**a, A::Clear) => {
                body = body.child(hint(
                    "清空将放弃当前未保存的修改和撤销记录。磁盘文件与客户端目录保持不变。",
                ))
            }
            Form::Discard(_) => {
                body = body.child(hint("继续将丢失尚未保存的内容。取消后可以先保存当前配置。"))
            }
            Form::Overwrite(p) => body = body.child(hint(&p.display().to_string())),
        }
        if matches!(f, Form::Rule(..) | Form::Drop(_) | Form::Native(_)) {
            body = body.child(self.toggle(
                "formon",
                "启用规则",
                "关闭后仍会保留规则和备注",
                self.on,
                A::FormEnable,
                cx,
            ))
        }
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x0c183a66))
            .flex()
            .items_center()
            .justify_center()
            .child(
                self.card()
                    .shadow_xl()
                    .w(px(match f {
                        Form::Note(_) | Form::Discard(_) | Form::Overwrite(_) => 460.,
                        Form::Node(_) | Form::Basic => 510.,
                        Form::Rule(..) => 624.,
                        Form::Native(_) => 744.,
                        _ => 570.,
                    }))
                    .p(px(23.))
                    .gap(px(19.))
                    .child(
                        row()
                            .justify_between()
                            .child(bold(title, 19., c.ink))
                            .child(self.tool("close", 0, A::Cancel, cx)),
                    )
                    .child(
                        div()
                            .id("formscroll")
                            .max_h((w.viewport_size().height - px(216.)).max(px(200.)))
                            .px(px(2.))
                            .overflow_y_scroll()
                            .child(body),
                    )
                    .when(!self.error.is_empty(), |d| {
                        d.child(label(self.error.clone(), 13., c.red).truncate())
                    })
                    .child(
                        row()
                            .justify_end()
                            .gap(px(10.))
                            .child(self.btn("取消", "", A::Cancel, false, cx))
                            .when(!apply.is_empty(), |d| {
                                d.child(self.btn(apply, "", A::Apply, true, cx))
                            }),
                    ),
            )
    }
}
fn kind_name(t: &str) -> &str {
    match t {
        "Domain" => "域名",
        "Process" => "程序",
        "Ip" => "IP 地址",
        "Network" => "网络",
        "Protocol" => "协议",
        "InboundTag" => "入站标签",
        "Port" => "端口",
        "PROCESS-NAME" => "进程名称",
        "PROCESS-PATH" => "完整路径",
        "DIRECTORY" => "目录及子目录",
        "PROCESS-PATH-REGEX" => "路径正则",
        "PROCESS-NAME-REGEX" => "进程名正则",
        "DOMAIN-SUFFIX" => "域名及子域名",
        "DOMAIN" => "精确域名",
        "DOMAIN-KEYWORD" => "域名关键词",
        "IP-CIDR" => "IPv4 网段",
        "IP-CIDR6" => "IPv6 网段",
        "GEOIP" => "GeoIP",
        "GEOSITE" => "GeoSite",
        "RULE-SET" => "规则集",
        "select" => "手动选择",
        "url-test" => "自动测速",
        "keep" => "保持默认出口",
        "first" => "首个新节点作为默认出口",
        "rule" => "规则模式",
        "global" => "全局代理",
        "direct" => "全部直连",
        _ => t,
    }
}
fn friendly(t: &str) -> String {
    match t {
        "direct" => "直连 direct".into(),
        "proxy" => "代理 proxy".into(),
        "block" => "拦截 block".into(),
        "DIRECT" => "直连 DIRECT".into(),
        "REJECT" => "拒绝 REJECT".into(),
        _ => t.into(),
    }
}
impl Render for Kit {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let c = self.colors();
        let is_err = !self.error.is_empty();
        let mut body = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(27.))
            .pt(px(18.))
            .bg(rgb(c.card))
            .gap(px(16.))
            .when(self.page != Home, |d| d.child(self.heading(cx)))
            .when(matches!(self.page, Apps | Domains | Ips | Rules), |d| {
                d.child(self.drop_zone(cx))
            });
        if self.page == Home {
            body = body.child(self.welcome(cx))
        } else if self.page == Preview {
            body = body.child(self.preview_page(cx))
        } else {
            let content = match self.page {
                Home => unreachable!(),
                Apps | Domains | Ips | Rules => {
                    let (toolbar, table) = self.routes(cx);
                    body = body.child(toolbar);
                    table
                }
                Nodes => self.nodes(cx),
                Geo => self.geo_page(cx),
                Files => self.files(cx),
                Preview => unreachable!(),
            };
            body = body.child(
                div()
                    .id(("body", self.page as usize * 100000 + self.offset))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(px(18.))
                    .child(content),
            )
        }
        let foot = row()
            .gap(px(9.))
            .h(px(43.))
            .flex_shrink_0()
            .px(px(21.))
            .border_t_1()
            .border_color(rgb(c.line))
            .bg(rgb(c.card))
            .child(
                div()
                    .size(px(7.))
                    .rounded_full()
                    .bg(rgb(if is_err { c.red } else { c.green })),
            )
            .child(
                label(
                    if is_err {
                        self.error.clone()
                    } else {
                        self.status.clone()
                    },
                    13.,
                    if is_err { c.red } else { c.sub },
                )
                .flex_1()
                .truncate(),
            )
            .child(label(
                format!(
                    "{} 个节点    ·    {} 条规则",
                    if self.native() {
                        self.catalog.total
                    } else {
                        list(self.v(), NODES).len()
                    },
                    list(self.v(), RULES)
                        .len()
                        .saturating_sub(usize::from(fallback(self.v()).is_some()))
                ),
                12.,
                c.sub,
            ))
            .when(!matches!(self.page, Preview | Home), |d| {
                d.child(self.btn(
                    if self.native() {
                        "预览 JSON"
                    } else {
                        "预览 YAML"
                    },
                    "preview",
                    A::Go(Preview),
                    false,
                    cx,
                ))
            });
        col()
            .relative()
            .size_full()
            .font_family("Microsoft YaHei UI")
            .text_size(px(14.))
            .text_color(rgb(c.ink))
            .bg(rgb(c.bg))
            .child(self.window_bar(w, cx))
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .child(self.nav(w.viewport_size().height < px(730.), cx))
                    .child(body),
            )
            .child(foot)
            .on_drop(
                cx.listener(|s, p: &ExternalPaths, w, cx| s.receive(p.paths().to_vec(), w, cx)),
            )
            .when_some(self.form.as_ref(), |d, f| d.child(self.modal(f, w, cx)))
    }
}
