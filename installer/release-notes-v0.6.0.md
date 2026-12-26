# RGmusic v0.6.0

RGmusic **v0.6.0** 为项目更名后的首个基线版本：产品名由 RustMusic 统一调整为 **RGmusic**，版本号重置为 **0.6.0**，以全新单提交基线重建仓库历史。

## 核心能力

- **纯 Rust 播放引擎**：`symphonia` 全格式解码（MP3 / FLAC / WAV / OGG / M4A / AAC / ALAC / B 站 DASH fMP4）、10 段均衡器、响度均衡、WSOLA 变速不变调与 Windows WASAPI 独占输出。
- **全源曲库与识曲**：本地媒体库、网易云 / QQ 音乐 / 酷狗、B 站、Navidrome（Subsonic）、直链与歌单批量下载，网易云 AFP + Shazam 双引擎听歌识曲。
- **逐字歌词与桌面体验**：LRC / YRC / QRC / KRC 逐字歌词、翻译、桌面歌词与 Windows Direct2D 任务栏歌词文字叠层，队列拖拽排序与快捷键。
- **主题与皮肤**：标准 / 拟物 / 液态玻璃 / 丁未祥羊四套界面风格、深浅双模式、15 款内置皮肤原画、自定义图片皮肤与音频律动。
- **系统集成与安全**：Windows SMTC、全局热键、系统托盘、单实例保护；OS 凭据管理器存储凭据；GitHub Release 自动更新支持 SHA-256 + Ed25519（`.sig`）双重验签与应用内下载安装。

## 命名与版本调整

- 项目名称、窗口标题、托盘与通知、安装器、应用数据目录及环境变量统一使用 **RGmusic** 命名。
- 可执行文件为 `rgmusic.exe`，安装包为 `RGmusic_<版本>_x64-setup.exe`，签名文件为 `RGmusic_<版本>_x64-setup.exe.sig`。
- Cargo workspace 与各 crate 版本统一为 `0.6.0`。
