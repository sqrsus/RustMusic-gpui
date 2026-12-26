//! 为 Windows 原生构建嵌入应用图标与 PE 版本资源（供 Inno Setup 读取版本号）。
//!
//! 从 Linux 交叉编译到 Windows 时，构建脚本运行在 Linux 宿主上，本段被跳过；
//! 此时安装包版本号由 installer/build.ps1 从 Cargo.toml 显式传入。

fn main() {
    #[cfg(windows)]
    {
        let windres_available = std::env::var_os("WINDRES").is_some()
            || std::process::Command::new("windres")
                .arg("--version")
                .output()
                .is_ok();
        if !windres_available {
            println!("cargo:warning=windres 不可用，跳过 Windows 图标与版本资源嵌入");
            return;
        }

        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "RGmusic");
        res.set("FileDescription", "RGmusic GPUI Desktop Player");
        res.set("CompanyName", "RGmusic");
        res.set("LegalCopyright", "Licensed under Apache-2.0");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Windows 资源嵌入失败: {err}");
        }
    }
}
