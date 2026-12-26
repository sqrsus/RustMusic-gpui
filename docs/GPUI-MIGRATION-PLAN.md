# RGmusic GPUI 迁移方案

> 基准：`main` 分支 `4df48b2`。本文记录从 Tauri 2 + React 18 全面迁移到 GPUI 的现状盘点、目标架构、模块映射、分阶段计划、风险与验证方式。
>
> 已确认决策：**Windows 优先**；**主题还原近似即可**；**不保留临时 Tauri 适配壳**；**不考虑旧用户偏好迁移**。

---

## 1. 结论摘要

- 现状是 **Tauri 2 + React 18 / TypeScript / Zustand + Rust 后端**的双语技术栈，可视为“Rust 业务内核 + WebView 渲染壳”。
- **Rust 后端约三分之二不依赖 Tauri**：105 个 `.rs` 中 67 个（约 946 KB）未直接引用 `tauri`；38 个（约 573 KB）直接耦合 `tauri`，集中在 `main.rs`、`commands/*`（注册约 199 个命令）以及需要向前端 emit 事件的模块。音频、DSP、数据库、曲库、各在线音源、听歌识曲、流媒体缓存等核心资产基本可保留。
- **前端基本要推倒重写**：145 个 TS/TSX（约 1.53 MB）、208 KB 手写 CSS、4 套主题/皮肤体系、23 个 Zustand store 文件（约 239 KB）都要迁移为 Rust + GPUI；这是工作量主体。
- Windows 优先后，Linux Wayland 置顶/穿透、Linux 托盘等风险从关键路径移除；主题允许近似后，无需复刻 `backdrop-filter` 等复杂 CSS 效果。
- 建议路线：**P0 Windows Spike → 工作区与 Core 去 Tauri 化 → GPUI 壳与设计系统 → 本地曲库纵切 → 播放器/歌词/桌面歌词 → 在线音源/下载/识曲/设置 → 主题近似与视觉收口 → Windows 发布与清理 →（后续）Linux/macOS 补齐**。
- 因不保留临时 Tauri 壳，没有新旧版本并行差分测试可依赖，25 个 Node 测试的 Rust 移植与状态机不变量是主要质量防线。

---

## 2. 当前代码库盘点

### 2.1 构建与入口

- 前端：Vite 6 + React 18 + TypeScript + Tailwind 4 + Zustand + lucide-react + marked/DOMPurify（仅更新说明渲染用）；`index.html` 与 `desktop-lyrics.html` 两个入口（主窗 + 独立桌面歌词窗）。
- 后端：`src-tauri/Cargo.toml` 单一 crate `rgmusic`，Tauri 2 + `tauri-plugin-dialog`，平台依赖有 `windows`、`wasapi`、`souvlaki`/`zbus`、`keyring` 等；`main.rs` 负责窗口生命周期、托盘、命令注册、后台线程启动。
- 测试：`tests/*.test.mjs` 4 个文件 25 个 Node 测试（播放/会话/内存/主题动效）；Rust 侧 34 个文件、167 个 `#[test]`。
- 发布：`.github/workflows/ci.yml` 三平台（含 Linux arm64）构建+单测；`release.yml` 走 Tauri bundle（AppImage/deb/dmg）；Windows 用 Inno Setup + Ed25519 签名。

### 2.2 Rust 后端模块划分

| 层 | 模块 | Tauri 耦合 |
|---|---|---|
| 入口/装配 | `main.rs`、`AppState` | 强：Builder、窗口事件、tray、命令注册、RunEvent |
| 命令层 | `commands/*`（20 个文件，约 240 KB，约 200 个标注/199 个注册） | 强：`#[tauri::command]`、`State`、`AppHandle`、dialog/emit |
| 播放核心 | `engine/*`（播放、输出热切换、WASAPI 独占、流式缓存）、`fx.rs`、`eq/*` | 仅事件出口依赖：内部大量 `app.emit(...)` |
| 持久化 | `db/*`（SQLite WAL：tracks/playlists/online/settings） | 无 |
| 本地曲库 | `library/*`（rayon 扫描、lofty、封面缓存、目录监听） | 仅 `scanner.rs` emit 进度/变更 |
| 在线源 | `netease/*`、`qq/*`、`kugou/*`、`bilibili/*`、`navidrome.rs`、`provider_auth.rs` | 仅 QQ 保活 emit 过期事件 |
| 识别/歌词/工具 | `recognize/*`、`lyrics.rs`、`qrc.rs`、`symdec.rs`、`streaming.rs`、`cover.rs`、`net.rs`、`credentials.rs`、`quality_audit.rs`、`models.rs`、`i18n.rs`、`fs_util.rs` | 基本无 |
| 平台集成 | `taskbar_lyric/*`（Win32 Direct2D/DirectWrite）、`wasapi_out.rs`、`smtc.rs`、`media_control.rs`、`global_hotkey.rs`、`single_instance.rs`、`updater.rs`、`desktop_lyrics.rs`、`tray.rs`、`window_geom.rs`、`monitor.rs`、`webview_suspend.rs` | 混合：底层多为原生 Win32/OS API，但控制面走 `AppHandle`/窗口 API/emit；`webview_suspend` 纯 Tauri/WebView2 专用 |

前后端契约：约 27–29 个事件主题（`player://*`、`scan://progress`、`library://changed`、`fx://spectrum`、`download://progress`、`recognize://tick`、`update://*`、`dlyrics://*`、`app://language-changed` 等）+ 约 175 个 `api.*` 方法，数据模型在 `src/types.ts` 与 `src-tauri/src/models.rs` 双份维护。

### 2.3 前端模块划分

- 壳与组件 `src/components`（51 文件约 506 KB）：Titlebar、Sidebar、PlayerBar、MiniPlayer、NowPlaying（标准/拟物/祥羊三套）、QueuePanel、各 Modal/Popover/Toast、TrackList（虚拟滚动+拖拽+右键菜单）、VUMeter、Tonearm、AudioFxLayer、LiquidGlassFilters、Sheep 原画动效等。
- 视图 `src/views`（39 文件约 506 KB）：本地资料库、在线曲库（三源多类型搜索/推荐/扫码/导入）、音源页（B 站/空间/收藏/Navidrome/下载管理）、听歌识曲、歌单详情、歌手专辑、设置（6 个分区）。
- 状态 `src/store`（23 文件约 239 KB）：`contract.ts` 统一契约，按 `player/`、`ui/`、`online/`、`librarySlice`、`playlistSlice`、`settingsSlice`、`playSession`、`updateDialog` 等切片；其中混合了业务状态机（队列/随机洗牌/插队/失败连跳/会话恢复/请求竞态）与纯 UI 状态。
- 主题/皮肤：`src/themes` 5 个 CSS（约 204 KB，standard/skeuo/liquid/sheep + motion）、`src/skins`（65 KB 预设 + 15 款内置皮肤/自定义图片）、`theme.ts`（主题/强调色/桌面歌词颜色）。
- 基础设施：`api.ts` IPC 封装（约 175 个 `invoke` 调用）、`i18n.ts` 内联中英双语、`shortcuts.ts` 可重映射应用快捷键、`fx.ts` 30Hz 频谱消费、`utils/*`（歌词进度、取色、封面缓存、目录树）、`dev/mockTauri.ts` 预览假数据。
- 其他资产：两张背景/jpg + 主题 webp + 内联 SVG 皮肤字符串；约 2.3 MB。

### 2.4 必须替换的 Tauri/WebView 耦合点

1. **命令/事件**：`invoke`、`listen/emit`、`AppHandle`、`tauri::async_runtime::spawn_blocking`。
2. **窗口控制**：Titlebar/MiniPlayer/`ui/index.ts`/`desktop_lyrics.rs`/`window_geom.rs` 里的窗口尺寸位置、置顶、全屏、拖拽、无边框、鼠标穿透、跳过任务栏、DWM 圆角、多屏 DPI 恢复。
3. **系统能力**：托盘 `tauri::tray` 与菜单、`tauri-plugin-dialog`、文件拖放 `onDragDropEvent`、`convertFileSrc`/asset 协议/CSP、`open_url`、单实例唤醒。
4. **WebView2 专用机制**：`webview_suspend.rs`（TrySuspend、预热、唤醒事件队列 `pending_wake_events`/`drain_wake_events`、`main_paint_ready`、Linux DMABUF/合成环境变量、XWayland 强制）——GPUI 下整体删除，仅保留“低内存”目标，用纹理/图像缓存预算替代。
5. **HTML/CSS 本身**：依赖 CSS 变量、backdrop-filter、滤镜、混合模式、keyframes、SVG 背景与 Web 字体排版的主题效果无直接等价物；本项目决定仅近似还原。
6. **仅存在 WebView localStorage 的用户数据**：约 30+ 个 `rgmusic.*` 键（主题/强调色/界面风格、皮肤及参数、快捷键、歌词显示/字号/偏移、迷你模式、歌词置顶、UP 主关注、列表排序/固定目录、播放会话与进度、Navidrome 表单缓存等）。按决策不做旧用户迁移。

---

## 3. 完全移除 Tauri 与 React 后的改动评估

| 类别 | 内容 | 处理方式 | 相对量级 |
|---|---|---|---|
| **基本原样保留** | `db/*`、`eq/*`、`net.rs`、`lyrics.rs`、`cover.rs`、`credentials.rs`、`provider_auth.rs`、`fs_util.rs`、`models.rs`、`i18n.rs`、`quality_audit.rs`、`netease/*`、`qq/*`、`kugou/*`、`bilibili/*`、`navidrome.rs`、`recognize/*`、`streaming.rs`、`symdec.rs`、`qrc.rs`、`library/{metadata,covers,mod}`、`wasapi_out.rs`、`taskbar_lyric/*`、`single_instance.rs`（回调目标改 Core）、`updater.rs`（核心校验逻辑） | 迁入 workspace crates；数据库 schema、setting key、凭据 key、签名格式、库格式均保持不变 | 约 67 个文件 / 946 KB 的绝大部分 |
| **适配改造** | `engine/*`、`fx.rs`、`library/scanner.rs`、`commands/download*`、`commands/quality.rs` 等把 `AppHandle.emit` 改为 typed EventBus/共享快照；`monitor.rs`、`smtc.rs`、`media_control.rs`、`provider_auth.rs`、`updater.rs` 插座改为 Core 句柄；`global_hotkey.rs`、`tray.rs`、`desktop_lyrics.rs` 控制逻辑迁移 | 业务逻辑保留，换掉 `AppHandle`/`State`/事件出口；`commands/*`（约 240 KB）按域合并成 Core 的强类型方法，不再需要 JSON IPC 命令壳 | 中，约 20–30 个文件 |
| **重写** | 整个 `src/` React/TS/Zustand/CSS/主题/皮肤/图标/桌面歌词前端；`main.rs` 启动装配；`window_geom.rs` 窗口控制；`desktop_lyrics.rs` 窗口生命周期；`tray.rs`；`webview_suspend.rs` 删除；状态机从 store 迁入 Rust Core | GPUI 视图/组件/实体 + 设计系统 + typed core services；不逐行翻译 JSX/CSS | 最大头：约 145 文件 / 1.53 MB + 208 KB CSS + 状态逻辑 |
| **删除** | Tauri 配置/权限/capability/build.rs/CLI、`@tauri-apps/*`、React/ReactDOM/Zustand/Tailwind/Vite/Node 工具链、`dev/mockTauri.ts`、CSP/asset protocol、WebView 挂起机制 | 切换完成后 `cargo tree` 不应再出现 tauri；构建/CI/打包全改 Cargo | — |
| **隐藏工作** | 4 个 Node 测试移植 Rust；更新发布链路（产物命名/安装器/CI）；离线预览假数据改为 `--demo` fixture；文档/架构图更新 | 纳入阶段计划，不可遗漏 | 约占总工作 10–15% |

**注意**：桌面歌词与任务栏歌词是两个不同东西。`taskbar_lyric/*` 是原生 Win32 绘制，不依赖 WebView，可原样保留，只需换事件接线；`desktop-lyrics` 的窗口前端要重写为 GPUI 透明窗口。

---

## 4. 目标架构

### 4.1 Cargo workspace 结构

```text
RGmusic-gpui/
├── Cargo.toml                  # workspace
├── crates/
│   ├── rgmusic-core/         # 库：无 UI/无 GPUI/无 Tauri
│   │   ├── models/ db/ engine/ eq/ fx/
│   │   ├── library/ providers(netease, qq, kugou, bilibili, navidrome)/
│   │   ├── recognize/ lyrics/ cover/ streaming/ net/ credentials/ updater(core)/
│   │   ├── app_core/           # PlayerController, LibraryService, SearchService,
│   │   │                       #   DownloadManager, UpdateService, SessionStore, EventBus
│   │   └── events.rs           # typed CoreEvent / 高频快照
│   ├── rgmusic-platform/     # OS 集成适配器（依赖 core，不依赖 gpui）
│   │   ├── tray/ hotkey/ media_session(smtc/mpris)/
│   │   ├── taskbar_lyric/ wasapi_out/ single_instance/ opener/
│   │   └── win/chrome.rs       # 接收 raw-window-handle HWND，DWM 圆角/边框
│   └── rgmusic-app/          # GPUI 二进制（依赖 core + platform）
│       ├── main.rs/ app.rs/ actions.rs/ window/
│       ├── ui/                 # 基础控件：Button/Input/Select/Modal/Popover/Toast/
│       │                       #   VirtualList/DragList/Menu/ContextMenu/Slider/...
│       ├── views/              # library/online/sources/recognize/playlist/settings/
│       ├── components/         # Titlebar/Sidebar/PlayerBar/MiniPlayer/NowPlaying/...
│       ├── desktop_lyrics/     # 独立透明窗口视图
│       ├── theme/ skins/       # tokens、4 套主题、皮肤注册表、图像/SVG 缓存
│       ├── i18n/ shortcuts/ demo_data/
│       └── assets/
├── assets/                     # 图标、皮肤、主题图
├── installer/                  # 保留 Inno Setup 思路，改打包新二进制
└── tests/                      # 跨 crate 集成测试
```

依赖规则：`app → core + platform`，`platform → core`（必要时仅依赖 models），`core` 不依赖 GPUI/平台 UI。这样 core 可以用普通 `cargo test` 快速测试，GPUI 重构不阻塞后端解耦。

### 4.2 状态与事件模型

- **业务状态放 Core，窗口状态留在 UI**：
  - Core 权威状态：曲库、歌单、播放队列与模式、当前曲目/进度、音量/速度/EQ/睡眠定时、设置、在线搜索任务与结果缓存、下载任务、更新状态、桌面歌词推送状态、播放会话。
  - UI 局部状态：当前视图/导航栈、模态框/弹层、输入框文本、hover/拖拽、滚动位置、动画相位、窗口布局。
  - 现有 `store/*` 按此边界拆分：`contract.ts` 的字段分别进入 Core state 与各窗口的 `UiState`；`player/*`、`playSession.ts`、`ui/playStateSync.ts`、`sessionRestore.ts`、`online/searchActions.ts` 等带时序/竞态/队列不变量的状态机应迁进 Core，并用现有 Node 测试作为迁移植入条件。
- **事件**：定义 `enum CoreEvent`（`PlayStateChanged / PositionTick / TrackEnded / ScanProgress / LibraryChanged / DownloadProgress / UpdateAvailable / DeviceChanged / RecognizedTick / LyricStateChanged ...`）。普通事件走 `async_channel`/broadcast 给 GPUI 前台任务；高频数据（播放进度、36 段 FFT、歌词时间轴）用 `watch`/`Arc<Atomic*>` 快照，窗口按动画帧轮询，不再 JSON 序列化刷事件。
- **并发**：去掉 Tauri tokio runtime 后，保留现有“同步阻塞网络 + 专用线程”（ureq/rayon/rodio）拓扑，通过通道回投结果；GPUI 前台只做轻量状态更新和绘制，阻塞任务统一放后台线程池。
- **跨窗口**：主窗口与桌面歌词窗共用同一 `Arc<AppCore>`/事件订阅，不再有窗口定向 `emit_to`、`drain_wake_events`；两窗各自持有独立 UI Entity，避免全窗口因进度 tick 重绘。

### 4.3 GPUI 侧关键选型（已核对 crates.io，2026-12 当前状态）

- `gpui 0.3.x`：Apache-2.0（与项目 Apache-2.0 兼容），crates.io 已发布；默认 feature 包含 `font-kit,wayland,x11,windows-manifest`；原生支持 accesskit、raw-window-handle、async-channel、image 0.25（与现有 `image` 版本可对齐）。必须锁定小版本与 `Cargo.lock`，预判 pre-1.0 API 变动并保留最小 fork 补丁能力。
- 可选加速：`gpui-component 1.1.0`（Apache-2.0，longbridge/gpui-kit，60+ 桌面控件）可作为 Input/IME、Table、Popover 等基础控件参考或按需引入；其视觉风格与现有设计不同，核心定制视觉仍以自建控件+主题 tokens 为主。
- 平台补充：`rfd`（文件对话框，Linux 可用 portal 后端避免 GTK 事件循环耦合）、`tray-icon` + `muda`（Win/macOS 托盘与菜单）、`raw-window-handle`（交给现有 Win32 DWM/WASAPI 钩子）、`resvg/usvg`（内联 SVG 皮肤与图标栅格化）、`pulldown-cmark`（更新日志，替代 marked+DOMPurify，无 HTML 注入面）。
- 图标：从 lucide 静态 SVG 生成嵌入资产集，用 GPUI `svg()` 渲染，避免逐个手画。
- 图像：封面、皮肤图、内联 SVG 统一走自建 `TextureCache`（LRU + 像素预算 + 后台解码），替代 asset 协议与 WebView 缓存；图片直接从文件系统路径加载。

### 4.4 目标 UI 形态

- 主窗口：无边框自定义标题栏 + 侧栏 + 内容区 + 底部播放条 + 覆盖层（弹窗/右键菜单/Toast/快速搜索），网格布局由 `ui` 基础容器统一管理；虚拟列表实现固定行高曲库表 + 置顶行 + 滚动定位。
- 迷你模式：继续主窗口缩放到迷你尺寸（约 360×118）并置顶，复用现有几何持久化与 DWM/全屏处理逻辑，不另开窗口，减少状态分裂。
- 桌面歌词：独立 GPUI 透明无边框窗口；关闭装饰、置顶、跳过任务栏、失焦不隐；锁定后鼠标穿透（Win32 `WS_EX_TRANSPARENT`/`WS_EX_LAYERED` 之类的平台扩展，GPUI 无此选项时通过 raw window handle 补原生钩子）；悬停显示控制条；逐字染色优先“两层文本裁剪”（测量行宽 + 裁剪 sung 层）验证，不行再上自绘文本 shaping。
- 主题系统：Rust `ThemeTokens`（颜色/圆角/阴影/间距/字体/动画时长）+ `SkinRegistry`（内置 15 款 + 自定义图片）；4 套主题作为 token 集与专属自定义绘制，不再依赖 CSS 层叠与全局变量；按“风格保留、特效近似”实现。
- 动效/AudioFx：`fx.ts` 的平滑、涟漪、光晕逻辑迁到 Rust app 动画实体；FFT 直接读 `FxShared`，以动画帧节流（约 30fps）重绘，比当前 DOM 变换更直接、更低开销。

---

## 5. 模块对应关系

| 现有 | 目标 | 说明 |
|---|---|---|
| `src/App.tsx`、`main.tsx`、`index.html` | `app::MainWindow` + bootstrap | 主题/皮肤初始化、事件订阅、快捷键分发、文件拖放、首屏布局 |
| `src/api.ts` + `commands/*` | `core::AppCore` 按域 API | 199 个命令收敛为 `player/library/playlist/online/download/settings/window/lyrics/update` 等强类型方法；删除 JSON IPC |
| `src/types.ts` + `models.rs` | `core::models` | 单一类型来源，仅对 DB/网络/外部配置保留 serde |
| `store/contract.ts` 与各 slice | `core::app_core` + app 各窗口 UI model | 业务状态机进 Core；视图/导航/弹层/输入进 UI Entity |
| `store/player/*`、`playSession.ts`、`ui/playStateSync.ts`、`ui/sessionRestore.ts` | `core::player::PlayerController`、`SessionStore` | 队列/洗牌/插队/历史/循环/失败连跳/冷恢复/请求号去重全部落到 Rust，附移植测试 |
| `store/online/*`、`store/onlineCache.ts` | `core::online::SearchOrchestrator` + UI search entity | 保留分源隔离、页/typed search 取消与竞态规则；下载任务并入 DownloadManager |
| `store/librarySlice.ts`、`playlistSlice.ts`、`settingsSlice.ts` | `core` 既有 db 模块 + 薄服务层 | 现有 DB 函数几乎直接复用，补齐原本在 store 里的业务规则 |
| `store/ui/bootstrap.ts` | `app::bootstrap` + `core::startup` | 删除 wake event/paint ready；初始化并行加载与跨窗同步改事件订阅 |
| `components/Titlebar.tsx`、`MiniPlayer.tsx` | `window` + `components` | 无边框拖拽/缩放/最小化/最大化/全屏/几何恢复；迷你模式作为窗口状态 |
| `components/Sidebar*`、`LibraryFolderRail`、`views/Library*`、`PlaylistDetail`、`TrackList*` | `views/library*`、`views/playlist*`、`ui/VirtualList`、`ui/ContextMenu` | 虚拟滚动、拖拽排序、固定目录、批量操作、标签编辑 |
| `components/PlayerBar*`、`QueuePanel`、`NowPlaying*`、`sheep/*`、`Tonearm`、`VUMeter` | `components/player/*`、`components/now_playing/*`、`theme/art` | 标准播放页先做，拟物/祥羊主题的专属绘制在 P6 近似收口 |
| `components/MiniPlayer*`、`desktop-lyrics/*`、`desktop_lyrics.rs` | `components/mini_player`、`app/desktop_lyrics` | 歌词时间轴/逐字染色/悬停控制/锁定穿透/置顶偏好；去掉 Tauri WebviewWindowBuilder |
| `views/OnlineLibraryView*`、`views/online/*`、`views/SourcesView*`、`views/sources/*`、`RecognizeView` | `views/online/*`、`views/sources/*`、`views/recognize` | 复用后端源客户端；重写加载/分页/取消/二维码/下载面板状态显示 |
| `views/settings/*`、`components/UpdateDialog`、`Toast`、`Modal`、`Select`、`Slider` 等 | `views/settings/*`、`ui/*` | 表单控件、文件选择（rfd）、快捷键录制、更新日志用 Markdown 转 GPUI 文本 |
| `hooks/*` | `app::ui` 辅助实体/函数 | `useVirtualWindow`→列表布局计算；`useDragList`→拖拽状态机；`useNowPlayingController`→播放页动画/显隐；`useLocatePill`→定位提示 |
| `themes/*.css`、`theme.ts`、`skins/*`、`utils/color.ts`、`utils/coverCache.ts` | `app::theme`、`app::skins`、`app::assets` | Token/皮肤注册表/纹理缓存/取色缓存；CSS 特效用 GPUI 绘制近似替代 |
| `utils/lyrics.ts`、`format.ts`、`libraryFolders.ts`、`menu.ts` | `core` 或 `app` 工具模块 | 歌词当前行/进度部分与后端 `lyrics.rs` 合并校验；其余纯函数移植 |
| `i18n.ts` / `i18n.rs`、`shortcuts.ts` | `app::i18n`、`app::actions` / `shortcuts` | 保持内联中英双语；GPUI Actions 分发器支持用户重映射与录制 |
| `engine/*`、`fx.rs`、`scanner.rs`、`monitor.rs` 等 | `core`，事件出口改 `EventBus` | 行为不变；`AppHandle` 全部移除 |
| `tray.rs`、`global_hotkey.rs`、`media_control.rs`、`smtc.rs`、`updater.rs`、`window_geom.rs`、`taskbar_lyric` | `platform` + `app` 薄封装 | 原生实现保留，事件回调直连 Core；`taskbar_lyric` 原样保留，`window_geom` 改为 GPUI window/raw HWND 版 |
| `webview_suspend.rs`、`dev/mockTauri.ts`、`src-tauri/tauri*.json`、`capabilities/`、`build.rs`、`vite.config.ts`、`package*.json` | 删除 | 改用 `--demo` fixture 数据预览界面，替代 mockTauri |

---

## 6. 分阶段迁移步骤与顺序

原则：**先契约和 Core，再壳和视图；每条纵切都带退出验证；旧 `src/`、`src-tauri/` 从 P1 起冻结为只读参考，不参与构建、不发布。**

| 阶段 | 内容 | 退出门槛 |
|---|---|---|
| **P0 Windows Spike** | 只验证 Windows：GPUI 0.3 无边框窗口拖拽、缩放、贴边、最大化、全屏、多屏与 100–200% DPI；微软拼音 IME 输入与中文排版；透明、置顶、跳过任务栏、锁定穿透的桌面歌词窗口；`tray-icon` + `muda` 托盘与动态菜单；用 raw HWND 复用现有 DWM 圆角、任务栏歌词与 WASAPI；`rfd` 文件对话框、外部文件拖放、本地/远程封面与 SVG、FFT 30fps 自绘；采集启动时间与内存基线。 | 确认 Windows 上每项都有可行实现或明确降级方案；锁定 `gpui` 版本；产出一页 Windows 能力清单。Linux/macOS 不纳入门槛。 |
| **P1 工作区与 Core 去 Tauri 化** | 建 Cargo workspace：`core`、`platform`、`app`。把 67 个无 Tauri 依赖模块直接迁入 `core`；将 199 个命令按域合并为强类型服务方法；集中 `AppHandle.emit` 改为 `CoreEvent` 与 `EventBus`（高频进度、FFT 用共享快照）；把 Zustand 中的队列、洗牌、插队、失败连跳、会话恢复、搜索竞态、更新状态机迁入 Rust。旧 React/Tauri 不参与构建。 | `cargo test --workspace` 通过；25 个 Node 测试全部转成 Rust 测试并通过；`core` 无 `gpui`、`tauri` 依赖；旧 `commands/*` 的能力清单 100% 有 Core 方法归属。 |
| **P2 GPUI 壳与基础控件（Windows）** | 主窗口、无边框标题栏、窗口几何与 DWM 圆角、侧栏/内容/播放条骨架；standard 主题 tokens；基础控件（按钮、输入框、下拉、弹窗、Popover、Toast、右键菜单、虚拟列表骨架）；快捷键分发、中英双语；托盘、全局热键、SMTC 媒体控制、单实例、打开链接；首版 `--demo` 数据。 | Windows 可启动完成基础交互；中文输入与 IME 实测；窗口、托盘、媒体键、全局热键可用；启动与内存不劣于旧版基线。 |
| **P3 本地曲库纵切** | Library 视图全套（侧栏、目录栏、虚拟曲库表/网格、排序、固定目录、批量操作、右键菜单、拖拽）、歌单详情与增删改、导入导出 m3u、标签编辑器、本地歌词、设置中的通用/播放/音频/存储页面。 | 万级曲库滚动流畅；拖拽、右键、弹窗、文件选择与拖放通过；首批 GPUI 预览版可发布（可选）。 |
| **P4 播放器、歌词与桌面歌词（Windows）** | PlayerBar、进度与拖动、音量/睡眠、QueuePanel、迷你模式、VUMeter、音频 Fx 动效；NowPlaying standard；逐字与双语歌词同步；桌面歌词窗口（透明、置顶、锁定穿透、悬停控制、位置记忆）；任务栏歌词对接；更新弹窗。 | 播放控制、seek、循环/随机/插队、EQ、睡眠定时、失败连跳、冷恢复全部回归通过；桌面歌词锁定穿透、多屏、悬停和歌词对齐实测通过。 |
| **P5 在线音源、下载、识曲与设置** | 三源在线曲库（搜索、联想、typed search、榜单、推荐、FM、歌单、扫码登录、导入）、B 站、Navidrome、下载管理、听歌识曲、全部设置分区与自定义图片皮肤选择。 | 按原 175 个 `api.*` 方法建立映射清单，每项有 UI 入口或明确废弃理由；异常、空态、取消、分页、并发场景通过；在线流程 mock + 实机验证。 |
| **P6 主题近似、皮肤与视觉收口** | 在 standard 之外按“风格保留”实现 skeuo、liquid、sheep（配色、层级、标志性元素、原有原画与图标、核心动画）；15 款内置皮肤与音频律动；强调色与外观设置。 | 三套主题在关键页面达到“可辨识、和谐、不破损”，不要求特效逐像素一致；纹理缓存内存峰值达标；主题切换不卡顿。 |
| **P7 Windows 发布与清理** | 删除旧 `src/`、`src-tauri/`、Node/npm/Tauri 配置与工具链；更新 CI 为 Cargo；用 Cargo 产物接入 Inno Setup、保留 Ed25519 验签与更新源产物命名；安装/卸载/自动更新重启实机验证；更新 README 与架构图。 | 仓库无 Tauri/React/npm 引用；`cargo tree -i tauri` 为空；Windows 全新安装、卸载、更新、验签通过；Windows 版正式发布，无需兼顾旧 Tauri 版本升级。 |
| **P8 Linux / macOS 补齐（后续独立阶段）** | 在 Windows 稳定后，再按平台逐个验证窗口、桌面歌词、托盘（Linux 视方案用 `ksni` 或降级）、打包与 CI。 | 各平台单独验收，不与 Windows 发布日期绑定。 |

**顺序理由**：P1 让后端与 UI 解耦，避免后续每个视图改动都碰 Tauri；P2 先做基础控件是因为后面所有视图都依赖它；P3 是风险可控但覆盖面广的纵切，验证列表/拖拽/弹窗/表单整套 GPUI 交互；P4 处理状态最复杂的播放与特殊窗口；P5 视图最多但模式重复，可在基础控件稳定后快速批量推进；P6 视觉近似收口放最后，依赖全部视图。P1 与 P2 在 Core 接口冻结后可并行；P5 在 P3/P4 模式稳定后可并行分人。

---

## 7. 关键风险点与应对

1. **Windows 上 GPUI 的窗口行为**：无边框缩放、Windows Snap、最大化/全屏切换、多屏不同 DPI 下的恢复、透明置顶穿透窗口。这是 P0 的核心放行项；若某能力 GPUI 不直接支持，优先通过 `raw-window-handle` + Win32 钩子补足。
2. **无 Tauri 适配壳后的状态机移植正确性**：不能再跑新旧两套做差分，必须依赖现有 25 个 Node 测试逐条迁成 Rust 测试，并补齐搜索竞态、下载互斥、会话恢复、失败连跳等边界用例；旧 TS 源码只作为只读行为参考。
3. **重写范围本身**：约 1.5 MB TS/TSX 与 200 KB CSS 的界面改为 Rust/GPUI，这是主要成本；控制方式是先建立基础控件与设计 tokens，再按视图批量推进，避免每个视图重复造轮子。主题允许近似后，视觉风险显著下降。
4. **性能与内存**：去掉 WebView2 TrySuspend 后，用纹理缓存预算、LRU、后台解码、窗口隐藏释放代替；高频数据不经过事件风暴，播放进度和 FFT 用共享快照。P0 建立基线，各阶段持续对比。
5. **Windows 托盘与自动更新打包**：`tray-icon`/`muda` 的菜单元数据、动态文案刷新，以及 Cargo 产物接入现有 Inno Setup + Ed25519 验签链路，需要在 P0/P7 分别验证。

---

## 8. 验证方式

- **自动化**：`cargo test --workspace --locked` 作为唯一测试入口；Rust 现有 167 个单测保留/适配（涉及 `webview_suspend`、`window_geom` 等被替换模块的用例重写或删除），25 个 Node 用例迁移为 Rust 测试；`AppCore` 服务用假事件总线和临时 SQLite 测并发/取消/恢复；GPUI 用 `test-support` 测焦点、快捷键、输入、列表计算，`--demo` fixture 加人工截图做视觉验收。
- **Windows 真机矩阵**：Windows 10/11、100%/125%/150%/200% DPI、单屏/多屏、微软拼音输入法、托盘、媒体键、全局热键、SMTC、WASAPI 独占、任务栏歌词、桌面歌词置顶/锁定穿透/悬停/位置记忆、安装/卸载/自动更新。
- **删除的验证项**：本地存储迁移、旧数据覆盖升级、Tauri 与 GPUI 差分运行、Linux/macOS 多平台放行（延后到 P8）。
- **最终检查**：仓库不再含 Tauri/React/npm 依赖与配置；Windows CI 构建与测试全绿；安装包产物与更新验签实机通过。

---

## 9. P0 环境记录（进行中）

- Windows 侧 PATH 中未发现 `cargo`/`rustc` 与 MSVC 工具链；WSL 内有 Rust 1.100.1，已安装 `x86_64-pc-windows-gnu` 与 `x86_64-pc-windows-msvc` target，以及 mingw-w64 交叉工具链。计划以 WSL 交叉编译 Windows GNU 可执行文件并在 Windows 桌面运行验证。
- 已下载核对 `gpui 0.3.0` crate 源码：`WindowOptions` 支持 `titlebar.appears_transparent`（Windows 无边框自定义标题栏）、`WindowBackgroundAppearance::{Transparent, Blurred, MicaBackdrop, ...}`、`Window::start_window_move`、`Window::start_window_resize`、`Window::set_client_corner_radii`、`Window::is_maximized`、`Window::toggle_fullscreen`；`set_input_region` 仅用于 Linux Wayland，Windows 鼠标穿透需 raw HWND + Win32 扩展。
- Spike 工程路径：`spike/gpui-p0/`（未改动现有产品代码）。


---

## 10. P1 完成记录（工作区与 Core 去 Tauri 化）

- 新建 Cargo workspace：`crates/rgmusic-core`（无 UI 业务核心）、`crates/rgmusic-platform`（Host 适配边界）、`crates/rgmusic-app`（P2 GPUI 壳占位二进制）；`src-tauri` 与 `spike` 从 workspace 排除，旧 React/Tauri 不再参与构建。
- `rgmusic-core` 已迁入：models/db/engine/eq/fx/library（含 scanner）/netease/qq/kugou/bilibili/navidrome/recognize/lyrics/qrc/symdec/streaming/cover/net/credentials/quality_audit/provider_auth/updater 及 wasapi 输出兼容层。`cargo tree -p rgmusic-core` 不含 tauri / gpui。
- 事件出口统一为 typed `CoreEvent` + `EventBus`（含 `player://*`、`scan://progress`、`library://changed`、`download://progress`、`fx://spectrum`、`update://*`、`dlyrics://*` 等），高频进度与 FFT 同时保留 latest snapshot 供帧轮询；`engine`/`fx`/`scanner` 不再引用 AppHandle。
- 199 个旧 `commands::*` 全部在 `core::api` 有对应强类型函数（inventory 校验 199/199，无缺失）；窗口/托盘/任务栏/热键/安装器通过 `AppCore::host: Arc<dyn Host>` 抽象，P1 提供 `NoopHost` / `DesktopHost` 桩，原生 Win32 实现随 P2 壳迁入 platform。
- Zustand 状态机迁入 Rust：`PlayerController`（队列/洗牌/插队/历史/失败连跳/睡眠/批量删除同步）、`SessionStore`（1500 上限、进度增量写、冷恢复替补）、`UpdateDialog`（取消/关闭后旧下载不交接）、`SourceSearchState`（请求代次与竞态）、歌词/虚拟列表/封面缓存/舞台时钟工具。
- 验证：`cargo test --workspace` 通过（113 passed / 0 failed / 33 ignored，含迁移自 Node 的 25+ 组用例）；`cargo check --workspace --target x86_64-pc-windows-gnu` 通过。


---

## 11. P2 完成记录（GPUI 壳与基础控件 · Windows）

- `rgmusic-app` 从占位二进制升级为 GPUI 0.3 桌面壳：无边框自绘标题栏（拖动/最小化/最大化/关闭）、DWM 圆角与深色边框、窗口尺寸/位置持久化（`%APPDATA%/RGmusic/window.json`，最大化不覆盖普通尺寸）。
- 标准主题 tokens 落地为 `theme.rs`（light/dark 两套：背景、面板、文本、强调色、圆角、标题栏/播放条/侧栏尺寸），标题栏、设置页均可实时切换。
- 主界面骨架：侧栏（曲库/在线/音源/识曲/下载/我喜欢/最近/歌单/设置）+ 内容区 + 播放条；`uniform_list` 虚拟列表承载 24 首 `--demo` 数据，含搜索过滤、排序下拉、行内喜欢/更多菜单、右键菜单、队列 Popover、导入 Modal、Toast。
- 基础控件：按钮（Primary/Secondary/Ghost）、图标按钮、Chip、卡片、分隔线、下拉菜单、右键菜单、Toast、Modal、队列 Popover；文本输入基于 GPUI `EntityInputHandler` 适配（含 IME 组合、剪贴板、选区、光标），支持中文过滤。
- 快捷键：Space 播放/暂停、Ctrl+←/→ 切歌、Ctrl+↑/↓ 音量、Ctrl+B 侧栏、Ctrl+F 搜索、Ctrl+T 主题、Ctrl+L 语言、Ctrl+, 设置、Esc 关闭浮层、Ctrl+Q 退出；中英双语字典与系统语言探测。
- Windows 平台能力：
  - 托盘图标 + 菜单（显示/播放暂停/上一首/下一首/退出），tray-icon + muda，事件经 async-channel 回灌 UI 轮询；
  - 系统级热键（global-hotkey），默认与设置页热键配置共用；
  - SMTC 媒体会话（souvlaki），窗口 HWND 延迟注入，启动后上报曲目/播放态/进度，媒体键回灌播放状态；
  - 单实例（命名互斥体）、外部链接打开（explorer）；
  - 平台服务初始化日志写入 `%TEMP%/rgmusic-gpui.log`，崩溃 panic 同时落盘。
- 跨编译着色器：Windows GNU 目标下 `gpui_renderer_d3d11` 需要 `fxc.exe`；已将 16 个预编译 `.cso` 放入 `crates/rgmusic-app/shaders/`，并通过 `.cargo/config.toml` 的 `GPUI_SHADERS_DIR` 自动引用，WSL 直接 `cargo build --target x86_64-pc-windows-gnu` 即可产出可运行 exe。
- 验证（Windows 实机/RDP）：
  - `cargo test --workspace`：113 passed / 0 failed / 33 ignored；`cargo build --workspace` 通过；
  - `cargo build -p rgmusic-app --target x86_64-pc-windows-gnu` 通过，启动窗口正常；
  - 实测：播放/暂停与进度递增、切歌、搜索中文过滤、深浅色切换、设置页、右键菜单、队列/Modal/Toast、最大化/关闭、窗口位置持久化；
  - 托盘创建成功、SMTC 会话 attach 成功、Ctrl+Alt+P 全局热键实测切换播放状态；
  - 中文输入：剪贴板中文写入与过滤已实测；系统当前处于英文输入模式，IME 组合候选窗未在自动脚本中完成选择，留待 P3 人工走查。
- 说明：托盘菜单/媒体键的人工点击尚未自动化；桌面歌词、任务栏歌词、WASAPI 独占、迷你模式按计划在 P4 接入。


---

## 12. P3 完成记录（本地曲库与播放闭环）

- 新增 `core_service.rs`：在 GPUI 进程内初始化 `AppCore`（SQLite + `Engine` + `EventBus` + `Host`），恢复 volume/speed/EQ/output_device/cache_limit 等设置；订阅核心事件；把引擎 `SmtcMsg` 桥接到平台 SMTC（含封面 file URL）。
- 曲库接入：
  - `--scan <dir>` 启动即导入；界面“导入”按钮通过 Windows 文件夹选择器（`rfd`）后台选目录并触发增量扫描；
  - 扫描进度条（`scan://progress`）、`library://changed` 自动刷新列表；
  - 本地曲目封面、码率/采样率、喜欢/最近播放字段完整映射；
  - 侧栏歌单来自 SQLite（含本地曲目 id 过滤），支持“我喜欢/最近播放”视图；
  - 搜索、排序、多选批量喜欢/取消喜欢、右键“下一首播放”“加入队列”“编辑标签”；
  - 标签编辑弹窗：标题/歌手/专辑写回内嵌标签（调用 core `update_track_tags`），完成后刷新行数据。
- 播放闭环：
  - 真实本地播放（`play_track`/`play_requested`），播放/暂停/继续、切歌、停止；
  - 进度 ±10s、媒体键/SMTC Seek、音量实时调节与静音、倍速 1.0/1.25/1.5/2.0、开播淡入；
  - 队列语义：播放全部、单曲点击、下一首/上一首、随机、单曲循环/列表循环、右键下一首插播；
  - 自然播完由核心 `player://track-ended` 事件驱动下一首；
  - 冷启动会话：`%APPDATA%/RGmusic/play_session.json` 保存曲目、进度、音量、倍速、随机/循环；启动恢复曲目与进度，首次播放从保存位置继续（已实测从 2s 续播）。
- 性能/验证：
  - `cargo test --workspace` 113 passed / 33 ignored；`cargo build --workspace` 与 Windows GNU 构建通过；
  - 5 首真实 WAV（44.1kHz/16bit）扫描入库，播放/暂停/进度推进/切歌/喜欢/最近播放实测；
  - 全局热键 `Ctrl+Alt+P` 实测起播、暂停；SMTC 会话 attach；
  - 10,000 首曲库冷启动窗口约 425ms、常驻约 110MB，`uniform_list` 虚拟滚动正常；
  - 标签编辑弹窗、右键菜单、批量模式 UI 已接入并通过构建（批量喜欢已在单次 DB 锁内批量写入）。
- 说明/后续：
  - 在线歌词同步、歌词视图、封面在线补全按计划在 P4 接入；
  - 队列面板目前展示前 8 首与当前项，完整拖拽排序/删除队列项在 P4 完善；
  - 删除曲目（含文件）与批量删除未在 P3 暴露，避免误操作；P4 加确认弹窗后接入。


---

## 13. P4 完成记录（播放器、队列、歌词与桌面歌词）

- 播放器条：
  - 进度条支持点击/拖动 seek（透明命中层 + canvas 捕获条区域），音量条支持点击/拖动实时调节；保留 ±10s 按钮与媒体键 Seek。
  - 睡眠定时菜单（15/30/60 分钟/取消），到时暂停；倍速 1.0/1.25/1.5/2.0；静音切换；开播淡入。
  - 频谱条读取 `fx://spectrum`（36 段降采样为 12 根），核心侧启动时已启用 FxShared。
  - 迷你模式：播放条 ◱ 切换 460×148 紧凑窗口，再次点击恢复原尺寸与位置（`window.json` 几何仍参与恢复）。
- 队列：
  - 新增 `queue: Vec<i64>` 与 `queue_pos`，播放全部/单曲点击会同步当前视图为队列；下一首/上一首/随机/循环均基于队列。
  - 队列面板改为真实队列列表（最多显示 60 项），支持点击播放、↑/↓ 移动、✕ 移除；右键“下一首播放”会插入到当前项之后，“加入队列”追加。
  - 循环模式改为关闭/列表循环/单曲循环三态，按钮 `↻`/`↻¹` 循环切换；自然播完由 `repeat_one` 单独处理。
  - 失败连跳：`player://error` 连续 3 次内自动下一首，超过 3 次停止并提示。
- 歌词：
  - `CoreService::load_lyrics_async` 调用 core `get_lyrics`（手动匹配/本地 .lrc/内嵌标签/在线回退），通过 `CoreSignal::Lyrics` 回 UI。
  - 新增“正在播放”视图（侧栏与播放器封面均可进入）：大封面、标题/歌手/专辑/码率、喜欢、桌面歌词、刷新歌词；歌词按 200ms 进度滚动窗口展示，当前行高亮，逐字歌词按 `Word.start_ms` 着色，`trans` 翻译作为双语小字。
  - 歌词来源与加载中/失败/空态均有提示。
- 桌面歌词：
  - 新增 `desktop_lyrics.rs`：独立透明置顶窗口（无边框、工具窗口、不可抢焦点），显示当前行、翻译、下一行；位置/尺寸保存到 `%APPDATA%/RGmusic/lyrics_window.json`，首次默认底部居中。
  - 窗口内提供 A-/A+/锁定/关闭控件；锁定后 Win32 `WS_EX_TRANSPARENT` 穿透；后台样式 watchdog 持续校正 exstyle，避免 winit 透明窗口重新加上穿透位。
  - `Ctrl+Alt+L`：隐藏/显示；若已锁定则先解锁；设置页提供“显示/隐藏桌面歌词”和“锁定穿透/取消锁定”。
  - “任务栏歌词”当前以托盘 tooltip 形式跟随当前歌词/曲名（Windows 任务栏文字叠层需额外注入，P4 采用可用的系统托盘提示实现）。
- 其他：
  - EQ：设置页提供平坦/流行/摇滚/人声/低音预设与关闭 EQ，调用 `EqShared` 并写回 `eq_gains`/`eq_enabled`。
  - 删除：右键“删除曲目（含文件）”与多选“删除”打开确认弹窗，确认后异步删除并 `CoreSignal::LibraryReloaded` 刷新；正在播放的曲目会先停止。
  - 更新：设置页“检查更新”异步调用 `check_update`，发现新版本弹出对话框展示版本/时间/说明，并可打开下载页（应用内下载/安装仍沿用 core updater，P7 接入打包链路）。
- 验证：
  - `cargo test --workspace`：113 passed / 0 failed / 33 ignored；Windows GNU 目标构建通过。
  - 真实 2237 首曲库下：播放、NowPlaying 歌词同步（当前行高亮）、桌面歌词透明置顶、位置记忆、设置页锁定后 exstyle 出现 `WS_EX_TRANSPARENT`、热键解锁均实测；睡眠菜单、EQ 预设、迷你/恢复、删除确认弹窗、更新检查入口通过截图与构建验证。
  - 10k 曲库虚拟列表与启动性能沿用 P3 结论，未回退。
- 已知限制/后续：
  - 桌面歌词窗口内部的 A-/A+/锁定/关闭控件在部分 Windows 透明分层窗口下可能点击不稳定，推荐使用设置页与 `Ctrl+Alt+L`；P6/P7 可改为独立非透明控制条或 Win32 原生按钮。
  - 队列暂为按钮移动而非拖拽排序；完整拖拽在 P5/P6 视情况补。
  - 任务栏歌词目前是托盘提示，不是任务栏文字叠层；如必须实现，需要额外 Win32 注入/绘制。
  - 应用内更新下载/安装、睡眠定时持久化、歌词手动匹配 UI 归入 P5/P7。


---

## 14. P5 完成记录（在线音源、下载、识曲与设置）

- 在线曲库：
  - 新增 `online.rs` 统一 `OnlineTrack` / `OnlineCard` 模型，兼容网易云、QQ、酷狗、B 站、Navidrome 的不同字段（id/name/singer/album/durationMs/vip/mediaMid/hash 等）。
  - 在线页支持来源切换（网易云/QQ/酷狗/B 站）、关键词搜索、榜单、网易云每日推荐；榜单卡片点击加载曲目；结果行支持播放、喜欢、下载、VIP 标识、来源与时长。
  - 网易云扫码登录：请求 unikey、二维码 PNG 解码到临时文件、2 秒轮询 `waiting/scanned/success/expired`；登录成功刷新设置。
  - 在线播放按来源构造 `NeteasePlayReq` / `QqPlayReq` / `KgPlayReq` / `BiliPlayReq` / `NdPlayReq`，由 core 解析直链并送入引擎；播放器/NowPlaying 支持在线曲目标题、歌手、专辑、时长、喜欢与歌词。
  - 在线歌词按来源调用 `netease_lyric` / `qq_lyric` / `kugou_lyric` / `bilibili_lyric` / `navidrome_lyric`，接入 P4 的同步歌词视图。
- 下载：
  - 在线结果行“↓”调用 `download_online`，`download://progress` 驱动进度条；完成后刷新 `downloaded_online_list`。
  - 下载页展示已下载在线曲目，支持直接在线播放。
- 听歌识曲：
  - 调用 core `recognize_start(loopback)`，`recognize://tick` 更新阶段/电平；结果聚合网易云/QQ/酷狗候选，支持直接播放。
- 音源与账号：
  - Navidrome 服务器/用户名/密码保存并连接，支持关键词搜索（跳转在线曲库）；
  - B 站视频/收藏夹/UP 主链接导入；
  - 网易云登录状态由核心凭据管理；QQ/酷狗/B 站扫码登录 UI 暂未展开。
- 设置：
  - 新增音源音质（网易云/QQ/酷狗循环切换）、WASAPI 独占（下一首生效）、关闭行为（托盘/退出）、启动检查更新、缓存统计/清理、全局快捷键说明；原有外观/语言/EQ/桌面歌词/更新检查保留。
  - 设置页改为可滚动，避免分区增多后溢出。
- API 映射：
  - 生成 `docs/P5-API-MAPPING.md`，从 `rgmusic-core/src/api` 自动列出 **202** 个公开函数，逐项标记 `UI 已接入` 或 `核心已映射`；P5 UI 已覆盖搜索/播放/榜单/推荐/扫码/歌词/喜欢/下载/识曲/设置/缓存/Navidrome/B 站导入等主链路。
- 验证：
  - `cargo test --workspace`：113 passed / 0 failed / 33 ignored；Windows GNU 构建通过；应用启动无 panic。
  - 实网验证：`cargo test -p rgmusic-core test_search_and_lyric -- --ignored` 通过（酷狗搜索+歌词真实网络）。
  - 在线 UI 的构建、启动、视图路由已通过；当前自动化桌面会话锁定，在线页面/扫码/下载的截图走查留待解锁后补做。
- 已知限制/后续：
  - QQ/酷狗/B 站扫码登录、typed search、搜索联想、FM、用户歌单、歌单导入、随机推荐等已映射接口尚未全部做 UI；P5 末尾/P6 可继续补。
  - Navidrome 目前为搜索入口，专辑/全部歌曲/封面与连接状态诊断待补。
  - 下载页暂未提供“打开下载目录/取消下载/批量下载歌单”按钮。
  - 自定义图片皮肤选择属于 P6 视觉主题阶段，本阶段仅保留入口占位与现有主题切换。


---

## 15. P6 完成记录（主题近似、皮肤与视觉收口）

- 主题风格：
  - `theme.rs` 落地 4 套 `ThemeStyle`（standard / skeuo / liquid / sheep）与明暗两套调色板，圆角 `r_sm/r_md/r_lg` 随风格变化；`appearance.json` 持久化明暗、风格、皮肤、自定义图片、透明度、音频律动开关，启动即恢复。
  - `ui/mod.rs` 的按钮、图标按钮、Chip、卡片按风格区分表面：拟物为上下高光/暗边斜面与阴影，液态为半透明渐变玻璃与光晕，羊羊为大圆角暖色卡片。
  - 标志性元素与核心动画：拟物提供黄铜旋钮徽标、唱片盘与 VU 律动条；液态提供渐变徽标、呼吸光晕与频谱联动；羊羊复用原画徽章、祥羊主视觉、山峦/锦缎/波浪 SVG 与封面占位原画。标题栏、侧栏、内容区、播放条与“正在播放”页均按风格差异化且保持可读。
- 15 款内置皮肤：
  - 将旧 `src/skins/presets.ts` 的 13 套矢量场景与 `src/assets/skins/*.jpg` 的 2 套位图墙纸统一光栅化为 1280×800 WebP，嵌入 `crates/rgmusic-app/assets/skins/`（总计约 0.3 MB），设置页缩略图与主窗背景直接显示原画而非纯渐变；同时保留双色渐变作为底色。
  - 音频律动由 `fx://spectrum` 快照驱动：黑胶皮肤复刻 36 段琥珀频谱条，霓虹/极光/萤火及自定义图片皮肤使用强调色频谱，其余皮肤与三套主题采用低频氛围律动；设置页提供“音频律动”开关与皮肤透明度（40%/60%/70%/85%/100%）。
- 自定义图片皮肤：
  - 设置页“选择图片”通过 `rfd` 选择本地图片，调用 core `api::skin::prepare_skin_image` 校验并持久化到 `%APPDATA%/RGmusic/skins/`，经 `CoreSignal::SkinImagePrepared` 回灌 UI；可随时“清除图片”或切换回内置皮肤。
  - 新增 `texture_cache.rs`：48 MB 预算的 LRU 纹理缓存，皮肤原画与自定义壁纸按 bytes 估算解码开销并按需淘汰；配套 4 个单元测试覆盖 LRU、替换、清空与超预算条目。
- 一致性收口：
  - P6 新增的外观设置文案全部接入 `i18n.rs` 中英双语，皮肤/风格名称与简介按语言切换；标题栏主题按钮与设置页统一调用 `Theme::save()`；强调色“跟随主题”改为 `Theme::reset_accent()`，避免残留自定义色。
- 验证：
  - `cargo test --workspace`：121 passed / 0 failed / 33 ignored（新增 `theme.rs` 4 项、`texture_cache.rs` 4 项）；`cargo check --workspace` 与 `cargo check -p rgmusic-app --target x86_64-pc-windows-gnu` 均通过。
  - 皮肤与羊羊原画资产已逐项抽样目视检查（星夜、黑胶、暖冬壁炉、羊羊主视觉），内容与旧版一致且无空白/裁切异常。
- 遗留事项：
  - 主题切换与皮肤设置的 Windows 真机截图走查（含 DPI、透明分层与窗口重绘）需在当前自动化桌面会话解锁后补做；纹理缓存峰值需结合实机长时切换采集内存数据。
  - 皮肤透明度目前仅作用于内置皮肤背景图，自定义图片皮肤按 100% 显示；动画为频谱驱动的近似效果，未逐像素复刻旧 CSS 关键帧/SVG 滤镜。
  - 队列拖拽排序、任务栏歌词文字叠层、应用内更新下载/安装、P5 映射清单中低频 `核心已映射` 接口继续归入 P7/后续迭代。


---

## 16. P7 完成记录（Windows 发布与旧栈清理）

- Cargo 发布基础：
  - `crates/rgmusic-app/Cargo.toml` 声明 `[[bin]] name = "rgmusic"`，统一产物为 `target/release/rgmusic.exe`；新增 `build.rs`，Windows 原生构建且检测到 `windres` 时通过 `winres` 嵌入 `assets/icon.ico` 与 PE 版本资源，Linux 交叉编译自动跳过。
  - 图标与嵌入资源迁移：`src-tauri/icons/icon.ico` → `crates/rgmusic-app/assets/icon.ico`，`src-tauri/icons/32x32.png` → `crates/rgmusic-platform/assets/tray_icon.png`（`tray.rs` 路径同步更新）；`asset_signer.rs` → `crates/rgmusic-core/examples/asset_signer.rs`，保留离线 Ed25519 `.sig` 签名链路。
  - 更新源 `GITHUB_REPO` 切换为 `sqrsus/RustMusic-gpui`，与当前仓库 Release 一致，`RGMUSIC_UPDATE_REPO` 覆盖机制保持可用；产物命名仍为 `RGmusic_<版本>_x64-setup.exe` 及同名 `.sig`。
- 安装器与流水线：
  - `installer/build.ps1` 改为 `cargo build -p rgmusic-app --release --locked`，从 workspace `Cargo.toml` 解析版本号并传 `/DMyAppVersion` 给 ISCC，签名改用 `cargo run -p rgmusic-core --example asset_signer`。
  - `installer/RGmusic.iss` 指向新产物与图标路径，保留“覆盖前结束运行实例”与用户级安装策略，移除 WebView2 运行时检测；直接调用 ISCC 时回退读取 PE 文件版本。
  - `.github/workflows/ci.yml` 改为三平台纯 Cargo 检查与单测（无 Node/npm/Tauri）；`release.yml` 改为 Windows x64 Cargo + Inno Setup 云端构建并上传草稿 Release，签名私钥继续离线保管，Linux/macOS 打包留待 P8。
- 旧栈清理：
  - 删除 `src/`、`src-tauri/`、`tests/`、`public/`、`scripts/`、`index.html`、`desktop-lyrics.html`、`preview.html`、`package.json`、`package-lock.json`、`tsconfig.json`、`vite.config.ts`；原件完整保留在 git 历史（如 `574c8e6`）。
  - 清理 `.gitignore` 与 `Cargo.toml` exclude 的旧栈规则，更新源码注释中的 Tauri/React/WebView2 旧表述；活跃代码与文档中不再引用旧技术栈。
- 文档与架构图：
  - 重写 `README.md`、`README.en.md`、`DOWNLOAD.md`、`DOWNLOAD.en.md`，技术栈、目录结构、构建命令与平台矩阵切换为 Rust + GPUI / Windows x64；重绘 `docs/images/architecture-zh.png` 与 `architecture-en.png`。
- 多语言决策：
  - 按用户确认，**多语言功能后期废弃**。P7 不再扩展或维护双语资源，保留现有 `i18n` 模块与英文文档以避免打断当前版本，后续版本统一移除。
- 验证（WSL Debian）：
  - `cargo test --workspace --locked`：121 passed / 0 failed / 33 ignored；`cargo build -p rgmusic-app --target x86_64-pc-windows-gnu --locked` 通过并生成 `rgmusic.exe`；`cargo check -p rgmusic-core --examples --locked` 通过；`cargo tree -i tauri` 为空。
- 遗留事项：
  - 本机常见路径未检出 Inno Setup 6（ISCC.exe），Windows 全新安装 / 卸载 / 自动更新重启的实机验证未完成；需在装有 Inno Setup 6 与交互桌面的 Windows 机器上运行 `installer/build.ps1` 并补签 `.sig` 走查。
  - P6 遗留的 Windows 真机主题/皮肤截图走查与纹理内存峰值采集仍待补做。
  - 队列拖拽排序、任务栏歌词文字叠层、应用内更新下载/安装、P5 映射清单中低频 `核心已映射` 接口继续留待后续迭代。
  - 历史 `installer/release-notes-*.md` 与 `docs/P5-API-MAPPING.md` 保留旧栈字样作为历史记录不作改写；`Cargo.lock` 中的 `tauri-winrt-notification` 是 `notify-rust` 的 Windows 通知传递依赖，非 Tauri 框架。


---

## 17. P7 遗留功能补齐（统一中文、队列拖拽、应用内更新、任务栏歌词）

- 多语言废弃（按用户确认）：
  - 删除 `crates/rgmusic-app/src/i18n.rs` 与 `crates/rgmusic-core/src/i18n.rs`；移除 `ToggleLanguage` 动作与 `Ctrl+L` 绑定、标题栏语言按钮、设置页语言切换和 `api::settings::set_language` / `sync_system_lang`、`get_app_info` 的 `systemLang` 字段。
  - 480 处 `i18n::pick`、25 处 `is_en()` 分支与 59 处 `tr()` 调用全部收敛为中文文案；`SettingsPayload.language` 固定 `"zh"` 保留字段兼容。活跃代码与文档中不再有双语切换入口。
- 队列拖拽排序：
  - 队列行通过 GPUI `on_drag` 提供曲目预览拖影（`QueueDragGhost`），`on_drop` 触发重排；新增纯函数 `reorder_queue` 统一维护 `queue_pos`，配套 4 项单元测试覆盖当前曲目移动、跨当前位置移动与越界索引。
- 应用内更新下载与安装：
  - `CoreService` 新增 `download_update_async` / `cancel_update_download` / `install_update_async`，`CoreSignal` 新增 `UpdateDownloaded` / `UpdateDownloadFailed`，主窗口消费 `CoreEvent::UpdateProgress` 渲染下载进度条；更新弹窗按「下载更新 → 取消下载 → 安装并重启」状态机驱动，并保留 `can_install=false` 时的「打开下载页」回退。
  - `DesktopHost::install_update` 不再委托 `NoopHost`，改为调用 core `updater::install_and_restart`（Windows 分离 PowerShell 助手 / Linux AppImage 原子替换），沿用 Ed25519 离线验签与 SHA-256 校验。
- 任务栏歌词文字叠层：
  - 从 git 历史 `574c8e6` 迁回 `src-tauri/src/taskbar_lyric/` 的 1326 行原生实现至 `crates/rgmusic-platform/src/taskbar_lyric/`（DirectWrite/Direct2D 32bpp 图层窗口嵌入任务栏，200ms 锚点重定位，支持主副屏选择）；`windows` 目标补齐 Direct2D/DirectWrite/Dxgi/Gdi/Com/Registry/Accessibility features 与 `windows-numerics`。
  - `DesktopHost` 在 Windows 下真实委托 `taskbar_lyric::*`，并将 `DisplayInfo` 映射为 core host 结构；应用启动 `spawn()` 渲染线程，歌词载荷变化时整包推送行表、播放位置推进时按行去重推送当前行。
  - 设置页新增「任务栏歌词」分区：开关、5 种文字颜色（默认/白/暖黄/青蓝/樱粉）、显示器选择（全部 + 枚举设备）；偏好持久化至 `taskbar_lyric.json`。
- 验证（WSL Debian）：
  - `cargo test --workspace --locked`：122 passed / 0 failed / 33 ignored（新增队列重排 4 项，移除 i18n 单测 3 项）；`cargo check --workspace --locked` 与 `cargo check -p rgmusic-app --target x86_64-pc-windows-gnu --locked` 均通过；`cargo build -p rgmusic-app --target x86_64-pc-windows-gnu --locked` 生成 `rgmusic.exe`；`cargo check -p rgmusic-core --examples --locked` 通过。
  - 全仓活跃源码中 `i18n` / `ToggleLanguage` / `is_en()` 引用清零；Tauri/React/npm 引用维持清零。
- 遗留事项：
  - 任务栏歌词、队列拖拽与更新弹窗的 Windows 真机交互走查（任务栏锚点/DPI、拖放手感和安装助手重启链路）需在有交互桌面的 Windows 机器上补做；自动更新依赖已签名的 GitHub Release 与离线 `.sig` 配对。
  - P6/P7 原有遗留（Windows 截图走查、纹理内存峰值、Inno Setup 实机安装/卸载/更新）不变；后续独立阶段为 P8 Linux / macOS 补齐。


---

## 18. RGmusic v0.6.0 基线重置

- 项目更名与版本统一：
  - 产品名称由 RustMusic 统一调整为 **RGmusic**，workspace `Cargo.toml` 版本由 `1.0.0` 重置为 `0.6.0`，README 徽章与发布说明同步更新。
  - crate 目录与包名调整为 `rgmusic-core` / `rgmusic-platform` / `rgmusic-app`，可执行文件统一为 `rgmusic.exe`；安装器脚本更名为 `installer/RGmusic.iss`，安装包输出为 `RGmusic_<版本>_x64-setup.exe`。
  - 应用数据目录（`%APPDATA%/RGmusic`）、窗口/托盘/SMTC 名称、单实例标识、任务栏歌词窗口类与通知名称统一为 RGmusic；环境变量同步为 `RGMUSIC_UPDATE_REPO`、`RGMUSIC_APPDATA` 等。
  - `installer/release-notes-*.md` 历史发布说明已清理，仅保留面向 v0.6.0 基线的 `release-notes-v0.6.0.md`。
- 仓库基线重置：
  - 原有多阶段提交历史归档至本地 `archive/pre-rgmusic-20261226` 分支与 `.workbuddy/backup/pre-rgmusic-20261226.bundle`（不入库）；远端 `main` 以当前版本作为单次基线提交强制重建。
  - 更新源与文档中的仓库地址仍为 `sqrsus/RustMusic-gpui`（本次未修改 GitHub 仓库名）；提交作者/提交者调整为仓库所有人 `sqrsus`。
- 验证（WSL Debian）：
  - `cargo test --workspace --locked`：122 passed / 0 failed / 33 ignored（`rgmusic-app` 12 项、`rgmusic-core` 110 项）；`cargo check --workspace` 通过。
  - `cargo build -p rgmusic-app --target x86_64-pc-windows-gnu --locked` 通过并生成 `target/x86_64-pc-windows-gnu/debug/rgmusic.exe`；`cargo check -p rgmusic-core --examples --locked` 通过；`installer/build.ps1` PowerShell 语法解析 0 错误。
  - `Cargo.lock` 三个 workspace 包均为 `rgmusic-*` / `0.6.0`；活跃代码与文档中旧项目名仅保留 GitHub 仓库地址 `sqrsus/RustMusic-gpui` 及历史说明。
  - 架构图与功能全景图（中英文）已重绘为 RGmusic v0.6.0，移除旧品牌与 Tauri/React 表述。
