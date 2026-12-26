#!/usr/bin/env python3
"""Regenerate docs/P5-API-MAPPING.md from the core API and GPUI sources.

Status rules:
- `UI 已接入`: `crates/rgmusic-app/src` calls (or wraps) a symbol with the same
  name as the public core API function.
- `核心已映射`: the core API exists, but the GPUI app does not use it yet.

Run from the repository root: `python3 scripts/gen_p5_api_mapping.py`.
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
API_DIR = ROOT / "crates" / "rgmusic-core" / "src" / "api"
APP_DIR = ROOT / "crates" / "rgmusic-app" / "src"
OUT = ROOT / "docs" / "P5-API-MAPPING.md"

# Internal helpers that are not part of the P5 command surface.
SKIP = {"blocking", "resolve_play", "record_online_play"}


def strip_rust_noise(text: str) -> str:
    """Remove Rust comments and string/char literals while keeping newlines."""
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if ch == "/" and nxt == "/":
            i += 2
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and nxt == "*":
            depth = 1
            i += 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    if text[i] == "\n":
                        out.append("\n")
                    i += 1
            continue
        # Raw strings: r"...", r#"..."#, br#"..."#, etc.
        if ch in ("r", "b", "c"):
            j = i
            if ch in ("b", "c") and nxt == "r":
                j += 1
            if j < n and text[j] == "r":
                k = j + 1
                while k < n and text[k] == "#":
                    k += 1
                if k < n and text[k] == "\"":
                    hashes = k - (j + 1)
                    closing = "\"" + "#" * hashes
                    i = k + 1
                    while i < n and not text.startswith(closing, i):
                        if text[i] == "\n":
                            out.append("\n")
                        i += 1
                    i += len(closing)
                    out.append(" ")
                    continue
        if ch == "\"":
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == "\"":
                    i += 1
                    break
                if text[i] == "\n":
                    out.append("\n")
                i += 1
            out.append(" ")
            continue
        if ch == "'":
            # Char literal (e.g. 'a', '\\n', '\''); otherwise a lifetime.
            if i + 2 < n and text[i + 1] == "\\":
                endq = text.find("'", i + 3)
                if endq != -1 and endq - i <= 10:
                    i = endq + 1
                    out.append(" ")
                    continue
            elif i + 2 < n and text[i + 2] == "'":
                i += 3
                out.append(" ")
                continue
        out.append(ch)
        i += 1
    return "".join(out)


def collect_api() -> list[tuple[str, str]]:
    rows: list[tuple[str, str]] = []
    seen: set[str] = set()
    for path in sorted(API_DIR.rglob("*.rs")):
        rel = path.relative_to(API_DIR).as_posix()
        if rel == "mod.rs":
            continue
        text = path.read_text(encoding="utf-8")
        for match in re.finditer(
            r"^\s*pub\s+(?:async\s+)?fn\s+([A-Za-z0-9_]+)\b", text, flags=re.M
        ):
            name = match.group(1)
            if name in SKIP or name in seen:
                continue
            seen.add(name)
            rows.append((rel, name))
    return rows


def main() -> None:
    app_text = "\n".join(
        strip_rust_noise(path.read_text(encoding="utf-8"))
        for path in sorted(APP_DIR.rglob("*.rs"))
    )
    rows = collect_api()
    used = 0
    lines = [
        "# P5 core API 映射清单",
        "",
        "由 `scripts/gen_p5_api_mapping.py` 扫描 `crates/rgmusic-core/src/api` 自动生成，"
        "不要手工编辑。",
        "",
        "- `UI 已接入`：`crates/rgmusic-app/src` 中存在同名函数的调用或 CoreService 包装入口"
        "（包括直接调用平台 host 的同功能入口）。",
        "- `核心已映射`：核心层已实现并测试，但当前 GPUI 界面尚未调用/暴露该能力。",
        "",
        "| 模块 | 方法 | 状态 |",
        "| --- | --- | --- |",
    ]
    for rel, name in rows:
        pattern = re.compile(r"(?<![A-Za-z0-9_])" + re.escape(name) + r"\s*\(")
        is_used = bool(pattern.search(app_text))
        if is_used:
            used += 1
        status = "UI 已接入" if is_used else "核心已映射"
        lines.append(f"| {rel} | `{name}` | {status} |")
    lines.extend([
        "",
        f"合计 {len(rows)} 个公开 API：UI 已接入 {used} 个，核心已映射 {len(rows) - used} 个。",
        "",
    ])
    OUT.write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {OUT}: {len(rows)} APIs, {used} UI-wired")


if __name__ == "__main__":
    main()
