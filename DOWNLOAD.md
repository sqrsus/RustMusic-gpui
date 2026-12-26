**语言 / Language**: [简体中文](DOWNLOAD.md) | [English](DOWNLOAD.en.md)

# RGmusic 下载文件选择指南

前往 [Releases 页面](https://github.com/sqrsus/RustMusic-gpui/releases/latest)，在底部的 **Assets** 中下载对应平台的安装包。

## 快速对照表

| 操作系统 | 适用设备 / 架构 | 应下载的文件 | 说明 |
| --- | --- | --- | --- |
| **Windows** | Windows 10 / 11（64 位 x64） | `RGmusic_<版本>_x64-setup.exe` | Inno Setup 安装向导，双击按提示安装即可；**无需 WebView2 运行时** |

> Linux 与 macOS 安装包尚未发布（平台补齐见 `docs/GPUI-MIGRATION-PLAN.md` 的 P8 阶段），当前仅提供 CI 编译与单测验证。

## 这些文件不用手动下载

- **`*.sig` 文件**（如 `RGmusic_<版本>_x64-setup.exe.sig`）  
  应用内自动更新器校验安装包完整性与发布者身份的 Ed25519 数字签名。手动安装时**不需要**下载 `.sig` 文件。
- **`Source code (zip)` / `Source code (tar.gz)`**  
  GitHub 自动生成的源代码压缩包，仅供开发者阅读或自行编译。

## 首次打开与更新说明

- **Windows**：安装包暂未购买商业代码签名证书；如首次运行遇到 SmartScreen「Windows 已保护你的电脑」提示，点击 **更多信息 → 仍要运行** 即可。
- 安装后支持在应用内检查更新，经 SHA-256 与 Ed25519 `.sig` 双重验签后静默升级。
