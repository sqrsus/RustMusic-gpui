# RGmusic 🎵

一款用 **Rust + GPUI** 打造的原生桌面音乐播放器：无 WebView、无 Node 工具链，播放引擎、业务核心与界面全部由 Rust 实现，当前发布 **Windows x64** 版本。

![Release](https://img.shields.io/badge/release-v0.6.0-f0a24a) ![Rust](https://img.shields.io/badge/Rust-1.87%2B-DEA584?logo=rust&logoColor=white) ![GPUI](https://img.shields.io/badge/GPUI-0.3-9CA2F3) ![Platform](https://img.shields.io/badge/platform-Windows-0078D6) ![License](https://img.shields.io/badge/license-Apache--2.0-blue)

![RGmusic v0.6.0 四套界面风格展示](docs/images/themes-showcase-zh.webp)

### 🐏 丁未祥羊 · 双模式动态主题

浅色 **「丁未 · 朱梅迎春」** 与深色 **「丁未 · 青玉踏月」** 定制主题，融合东方山水原画与细金纹路；播放页配备星仪玉盘、踏云祥羊与振翅飞鹤，随引擎 FFT 音频能量实时律动，并支持独立动效开关。

![丁未祥羊 · 浅色与深色双模式展示](docs/images/sheep-dual-zh.webp)

## ✨ 功能特性

![RGmusic 核心功能全景图](docs/images/features-overview-zh.png)

| 模块 | 核心亮点 |
| --- | --- |
| **纯 Rust 播放引擎** | `symphonia` 无 FFmpeg 全格式解码（MP3 / FLAC / WAV / OGG / M4A / AAC / ALAC / B 站 DASH fMP4）、全格式 `O(1)` 瞬时定位、本地预载无缝切歌、10 段 EQ + 防削波 + WSOLA 变速不变调、**B 站实时响度均衡**、设备热切换与 **Windows WASAPI 独占直通** |
| **全源曲库与识曲** | 本地媒体库（`rayon` 并行增量扫描、目录监听、标签编辑）；网易云 / QQ 音乐 / 酷狗（搜索、榜单、分源音质与播放；网易云支持每日推荐与扫码登录）；B 站搜视频、链接/收藏夹/UP 主导入与 DASH 播放；Navidrome（连接、搜索、播放与歌词）；受支持在线源单曲下载；**网易云 AFP + Shazam 双引擎听歌识曲** |
| **逐字歌词与桌面歌词** | LRC（UTF-8/GBK）/ 内嵌标签 / `yrc` / `QRC` / `KRC` 逐字卡拉 OK、三源官方双语翻译、本地曲库自动匹配；支持 **播放页、悬浮桌面歌词、Windows Direct2D 任务栏歌词** |
| **主题外观** | **四套界面风格**（标准 / 复古拟物 / 液态玻璃 / 丁未祥羊）× 深浅双模式、强调色自定义、**15 款内置皮肤原画**（含实时 36 段 FFT 律动黑胶）+ 自定义图片皮肤、皮肤透明度与音频律动开关 |
| **系统集成与安全** | Windows SMTC / 原生 `RegisterHotKey` 全局热键（启动时注册默认绑定，暂不支持改键）/ 系统托盘 / 单实例保护；OS 凭据管理器无明文存储；**SHA-256 + Ed25519（`.sig`）验签自动更新** |

<details>
<summary><b>展开快捷键与实现细节</b></summary>

### 快捷键
- **应用内**：`Space` 播放/暂停、`Ctrl + ←/→` 上/下一首、`Ctrl + ↑/↓` 音量、`Ctrl + F` 聚焦搜索、`Ctrl + T` 切换主题、`Ctrl + ,` 打开设置、`Esc` 关闭浮层、`Ctrl + Q` 退出。
- **Windows 系统级全局热键**：基于原生 Win32 `RegisterHotKey`，启动时注册默认绑定（`Ctrl+Alt+P` 播放/暂停、`Ctrl+Alt+←/→` 切歌、`Ctrl+Alt+↑/↓` 音量、`Ctrl+Alt+L` 桌面歌词、`Ctrl+Alt+H` 喜欢），主窗口隐藏到托盘时仍可在任意应用前景下操控；改键设置当前仅保留核心 API，尚未在界面暴露。

### 在线音源与本地库
- **网易云 / QQ 音乐 / 酷狗（当前界面）**：在线关键词搜索、QQ / 酷狗 / 网易云榜单与播放、分源音质（标准 128k / HQ 320k / SQ 无损 FLAC / Hi-Res 24bit，按账号既有权益获取）；网易云额外提供每日推荐与 App 扫码登录。QQ / 酷狗扫码登录、搜索联想/typed search、歌手/专辑/歌单详情、私人 FM、用户歌单与歌单导入目前仅在核心 API 层实现，界面尚未接入。
- **B 站与 Navidrome（当前界面）**：B 站支持关键词搜视频、视频链接 / BV 号 / `b23.tv` 短链、收藏夹与 UP 主链接导入、视频播放与字幕歌词；B 站扫码登录与空间细分列表暂未接入界面。Navidrome 支持服务器连接/凭据保存、搜索、播放与歌词；专辑墙、全曲库、下载与连接诊断暂未接入界面。
- **听歌识曲**：当前界面从 Windows WASAPI Loopback 系统内录采集，网易云原生音频指纹主引擎（`hyai_1.2.0`）+ Shazam 兜底；麦克风输入源仅核心 API 支持。
- **本地媒体库**：SQLite WAL 持久化、按 `mtime`/`size` 增量更新、目录变更实时监听、内嵌标签编辑与写回、哈希去重封面缓存。
- **下载与设置（当前界面）**：网易云 / QQ / 酷狗单曲可下载并在“下载管理”查看列表（暂未提供打开下载目录、取消下载、歌单批量下载；B 站 / Navidrome 不支持应用内下载）；设置页可切换主题/皮肤、音质、WASAPI 独占、关闭行为、自动更新、任务栏歌词与缓存清理，缓存目录/上限、系统语言与全局热键改键暂未接入界面。

> 核心 API 与当前 GPUI 界面的逐项接入状态见 [docs/P5-API-MAPPING.md](docs/P5-API-MAPPING.md)（由 `python3 scripts/gen_p5_api_mapping.py` 生成）。

### 更新安全
内置跨平台代理探测；Windows 安装包支持应用内 SHA-256 + Ed25519 `.sig` 双重验签静默升级。默认更新源为 `sqrsus/RustMusic-gpui`，可通过环境变量 `RGMUSIC_UPDATE_REPO`（`owner/name`）覆盖。

</details>

## 🏗️ 架构

![RGmusic GPUI 系统架构](docs/images/architecture-zh.png)

**技术选型**：纯 Rust Cargo Workspace（`rgmusic-core` 业务核心 + `rgmusic-platform` 平台适配 + `rgmusic-app` GPUI 界面），GPUI 直接调用 DirectX 11 渲染，无 WebView2 / Chromium / Node 运行时依赖。

<details>
<summary><b>展开项目目录结构</b></summary>

```text
├── Cargo.toml / Cargo.lock       # Workspace 清单与锁文件
├── crates/
│   ├── rgmusic-core/           # UI 无关业务核心
│   │   ├── src/api/              #   面向界面的稳定 API 层
│   │   ├── src/engine/           #   播放核心、输出设备热切换、WASAPI 独占、流式缓存
│   │   ├── src/eq/               #   10 段 EQ、防削波、响度均衡、WSOLA 变速不变调
│   │   ├── src/db/               #   SQLite WAL（tracks / playlists / online / settings）
│   │   ├── src/library/          #   本地曲库扫描、标签/封面提取
│   │   ├── src/netease/ qq/ kugou/ bilibili/ navidrome.rs
│   │   ├── src/recognize/        #   听歌识曲（AFP + Shazam）
│   │   ├── src/updater.rs        #   GitHub Release 自动更新与 Ed25519 验签
│   │   └── examples/asset_signer.rs  # 离线 .sig 签名工具
│   ├── rgmusic-platform/       # 托盘、热键、SMTC、单实例、任务栏歌词
│   └── rgmusic-app/            # GPUI 桌面壳与界面
│       ├── assets/               #   内置皮肤原画、祥羊原画与安装图标
│       ├── shaders/              #   GPUI 预编译着色器（.cso）
│       └── src/                  #   主窗口、主题/皮肤、纹理缓存、CoreService、设置等
├── docs/                         # 迁移计划、API 映射与展示图
├── installer/                    # Windows Inno Setup 脚本、一键打包与发布说明
└── .github/workflows/            # CI（三平台 Cargo 检查与单测）与 Release（Windows 草稿构建）
```

</details>

## 📦 下载安装

前往 [Releases](https://github.com/sqrsus/RustMusic-gpui/releases/latest) 下载 Windows x64 安装包（选择指南见 [DOWNLOAD.md](DOWNLOAD.md)）：

| 平台 | 架构 / 说明 | 安装包文件名 | 自动更新 |
| --- | --- | --- | --- |
| **Windows** | 10 / 11 x64（Inno Setup 安装器） | `RGmusic_<版本>_x64-setup.exe` | ✅ 应用内验签静默升级 |

> Linux 与 macOS 的平台补齐与打包计划见 `docs/GPUI-MIGRATION-PLAN.md` 的 P8 阶段，当前仓库仅保证 CI 编译与单测通过。

## 🚀 开发与构建

环境要求：Rust **1.87+**（最新 stable）；Windows 原生构建嵌入图标/版本资源另需 MinGW `windres`（缺失时自动跳过资源嵌入，不影响编译）。

```bash
cargo test --workspace --locked                       # 全量单元测试（与 CI 一致）
cargo run -p rgmusic-app -- --demo                  # 离线假数据预览模式
cargo build -p rgmusic-app --release --locked       # 发布构建（输出 target/release/rgmusic.exe）
```

Windows 安装包与离线签名（需安装 [Inno Setup 6](https://jrsoftware.org/isinfo.php)）：

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

产物与 `.sig` 签名输出至 `installer/output/`，加 `-SkipBuild` 可跳过重新编译。推送 `v<版本>` tag 触发 `release.yml` 构建 Windows 安装包并上传草稿 Release；维护者在本机补签 `.sig` 并核对后转正发布。

> 标记为 `#[ignore]` 的 Rust 用例需要联网或本机应用数据，默认不运行。

## ⚖️ 音源与版权

网易云 / QQ 音乐 / 酷狗等集成仅以用户自己的账号访问平台、按账号既有权益播放，**不包含任何绕过会员 / 版权限制的功能**；自定义在线音源由用户自行添加**有权使用**的直链。请支持正版。

## 📌 Roadmap

- [ ] 补齐核心 API 的界面入口（QQ/酷狗/B 站登录、歌单/FM、Navidrome 专辑墙、全局热键改键、下载管理增强等）
- [ ] Linux / macOS 窗口、桌面歌词与打包（P8）
- [x] 四套主题风格与 15 款内置皮肤原画（P6）
- [x] GPUI 全量迁移与 Windows Cargo/Inno Setup 发布链路（P7）

## 📄 许可证

本项目基于 [Apache-2.0](LICENSE) 许可证发布。

其中 `crates/rgmusic-core/src/qrc.rs`（QQ QRC 歌词解密）来自开源项目 [navidrome-lyrics-plugin](https://github.com/J0R6IT0/navidrome-lyrics-plugin)（MIT），按 Apache-2.0 修改后并入，文件头部保留原始版权声明。
