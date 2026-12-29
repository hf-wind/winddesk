# WindDesk

<p align="center">
  <img width="84" height="84" src="apps/desktop/src-tauri/icons/icon.png" alt="WindDesk icon" />
</p>

**隐私优先的 Windows 实时桌面状态共享解决方案。**

正在听什么，是否愿意分享，由你决定。WindDesk 通过 Windows 原生媒体会话获取播放状态，将经过授权的信息发送到兼容的 Live Desk 服务。它不是远程控制软件，也不记录你的活动历史。

由 [hf-wind](https://github.com/hf-wind) 开发，MIT 开源。

![Windows](https://img.shields.io/badge/Windows-x64-0078D4) ![Rust](https://img.shields.io/badge/Rust-native-000000) ![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB) ![MIT](https://img.shields.io/badge/License-MIT-green)

简体中文 · [English](README.en.md)

## 下载

首版候选：**v0.1.0（预发布）**。发行包提供 Windows x64 便携程序，同时提供 NSIS 当前用户安装包（尚未完成实机安装验收）。发布后可在仓库的 [Releases](https://github.com/hf-wind/winddesk/releases) 获取。

未签名的早期发行包可能出现 Windows SmartScreen 提示。请核对发布者、下载来源及 SHA-256 校验值；不建议关闭系统安全保护。

## 界面预览

![WindDesk interface with synthetic media metadata in dark mode](docs/assets/winddesk-dark.png)

*上图为使用合成媒体元数据的界面演示，不含个人真实播放记录。*

## 核心功能

- 🎵 **本机媒体状态**：读取歌曲、歌手、专辑和可用播放进度；缺失字段保留未知状态。
- 👁️ **先预览，再共享**：读取授权、设备配对、公开共享分别控制。
- 🔒 **安全连接**：一次性配对码、Windows DPAPI 当前用户加密凭据、HTTPS（本机测试可用 HTTP）。
- 🔄 **持续同步**：原生媒体事件、心跳、断线重连、持久序号、精确重试与租约兜底。
- 🌙 **桌面体验**：系统托盘、单实例、锁屏/休眠停止共享、可选开机启动、中英文及深浅主题。
- 🧩 **可扩展架构**：数据来源、隐私处理、上报目标独立模块；首版集成 Mix Space Companion v2。

不录音、不抓取屏幕、不采集窗口标题、文件路径或活动历史。新安装和每次启动均默认不公开共享。配对本身不会启动公开分享。

## 快速开始

1. 在 Mix Space 后台的「集成 → Companion」生成一次性配对码。
2. 打开 WindDesk 的集成页面，填写 API 基础地址（如 `https://api.example.com/api/v3`）、设备名称和配对码。
3. 启用本机媒体读取，检查预览内容。
4. 自行开启公开共享。站点的 Live Desk 功能需由站长启用。
5. 需要停止时，使用托盘菜单暂停共享或退出。解除连接清理本地凭据；远端设备权限可在服务端后台撤销。

## 兼容性与边界

首个适配器实现 Companion v2 协议，可与相应 Mix Space Core 及支持该协议的主题互通。本项目不是任何第三方主题的官方客户端，也无需额外服务端。具体音乐播放器提供的媒体字段取决于 Windows SMTC 支持；不会伪造进度、专辑或封面。

当前版本面向 Windows x64。已在 Windows 10 22H2 实机和本地站点联调；Windows 11、ARM64、长期资源测试与第三方插件 SDK 属于后续验证/规划。封面托管、前台应用上报与其他目标平台尚未实现，不在此版本承诺范围内。

## 从源码构建

安装 Rust stable MSVC（含 rustfmt/Clippy）、Visual Studio C++ Build Tools 与 Windows SDK、Node.js、pnpm 以及 WebView2。详见 [开发环境](docs/development/environment.md)。

```powershell
pnpm --dir apps/desktop/ui install --frozen-lockfile
pnpm --dir apps/desktop/ui build
cargo build --release --locked -p winddesk-desktop --features custom-protocol
```

或在 PowerShell 中执行 `.\scripts\verify.ps1` 完成全量检查。只有自定义 Rust 工具链目录时才需要设置 `WINDDESK_TOOL_ROOT`。

## 架构与维护

```text
Windows media source → consent & sanitization
                     → serialized state engine
                     → destination adapter → Live Desk
```

[架构](docs/architecture/overview.md) · [协议](docs/architecture/yohaku-v2.md) · [安全凭据](docs/architecture/credential-store.md) · [设计规范](docs/design/ui.md) · [验收记录](docs/testing/review-build.md) · [贡献指南](CONTRIBUTING.md) · [更新记录](CHANGELOG.md)

## 致谢

感谢 [Mix Space](https://github.com/mx-space/core)、[Yohaku Companion](https://github.com/Innei/YohakuCompanion) 提供的开放互操作协议，以及 [Tauri](https://tauri.app/) 与 [windows-rs](https://github.com/microsoft/windows-rs)。WindDesk 是独立实现，与这些项目不存在官方隶属关系。

[MIT License](LICENSE) · © 2026 hf-wind and contributors.

便携发行包（附许可证、第三方声明和 SHA-256 校验值）：

```powershell
.\scripts\build-release.ps1 -PortableOnly
```
使用不带参数的脚本可额外构建 NSIS 安装包。
