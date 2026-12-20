# XProxyKit

一个 Windows 上的 Clash 和 v2rayN 可视化配置工具

想让游戏走直连, 开发工具走指定节点, 又不想每次都翻配置文件找规则. 用 XProxyKit 把程序或文件夹拖进来, 选好出口就行

![分流规则和默认出口](docs/screenshots/rules.png)

## 能做什么

- 按程序, 文件夹, 域名或 IP 分流, 给规则加备注, 调整顺序或临时停用
- 为单条规则指定节点, 其他流量走默认出口
- 把 v2rayN 节点或分享链接转成 Mihomo 配置, 编辑节点和代理组
- 查看本地地理数据库, 保存前预览配置, 覆盖本地 YAML 时自动备份

## 怎么用

支持 Clash Verge Rev, Clash Party, Clash Nyanpasu 和 v2rayN. 在左侧选择客户端, 便携版可以手动指定目录. 想先试试的话, 在首页载入示例即可

XProxyKit 只编辑配置, 不接管网络流量. Clash 保存后需要在客户端重新载入, v2rayN 直接保存本地路由方案前需要先退出客户端. 受保护的配置可以另存或导出

[查看使用说明](docs/usage.md) | [联系作者](https://mrx.la)

## 编辑规则

比如让 Code.exe 走 Seattle, 其他没匹配到规则的流量仍然走自动选择

![编辑程序规则和备注](docs/screenshots/edit.png)

## 节点与组

点击"设为默认"就能指定默认出口, 已经单独设置的分流规则会保留

![深色模式下的节点与代理组](docs/screenshots/nodes.png)

## 本地构建

使用 Rust, GPUI 和 gpui-component 开发. 在 Windows 上安装 Rust MSVC 工具链和 Visual Studio C++ 构建工具后, 在 PowerShell 中运行

```powershell
./build-windows.ps1 -Verify
```

构建完成后在 `dist` 目录里可以找到程序和压缩包
