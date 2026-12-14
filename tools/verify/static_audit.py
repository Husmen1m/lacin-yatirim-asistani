"""
Static compliance scanner for the Rust workspace.
Verifies ZERO violations in production Rust code (`crates/*/src/**/*.rs`, excluding `#[cfg(test)]`):
  - no `unsafe` blocks/fns/impls (only `#![forbid(unsafe_code)]` allowed)
  - no `.unwrap(` or `.expect(`
  - no `f64` or `f32`
  - no forbidden I/O dependencies (`tokio`, `reqwest`, `sqlx`) in pure core crates
    (`domain`, `rules`, `ledger`, `engine`, `simulator`)
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(r"c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası")
CRATES_DIR = ROOT / "crates"

CORE_CRATES = {"domain", "rules", "ledger", "engine", "simulator"}
FORBIDDEN_DEPS = ["tokio", "reqwest", "sqlx"]
PATTERNS = [
    ("unsafe_usage", re.compile(r"\bunsafe\b")),
    ("unwrap_call", re.compile(r"\.unwrap\s*\(")),
    ("expect_call", re.compile(r"\.expect\s*\(")),
    ("float_type", re.compile(r"\bf(?:32|64)\b")),
]


def strip_cfg_test(src: str) -> str:
    idx = src.find("#[cfg(test)]")
    return src if idx == -1 else src[:idx]


def main() -> int:
    violations: list[str] = []

    for toml in sorted(CRATES_DIR.glob("*/Cargo.toml")):
        crate_name = toml.parent.name
        if crate_name not in CORE_CRATES:
            continue
        txt = toml.read_text(encoding="utf-8")
        for dep in FORBIDDEN_DEPS:
            if re.search(rf"\b{dep}\b", txt):
                violations.append(f"{toml.relative_to(ROOT)}: forbidden I/O dependency `{dep}` in core crate")

    for rs in sorted(CRATES_DIR.glob("*/src/**/*.rs")):
        prod = strip_cfg_test(rs.read_text(encoding="utf-8"))
        for lineno, line in enumerate(prod.splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("//") or stripped == "#![forbid(unsafe_code)]":
                continue
            for label, pat in PATTERNS:
                if pat.search(line):
                    violations.append(f"{rs.relative_to(ROOT)}:{lineno}: [{label}] {stripped}")

    if violations:
        print(f"STATIC AUDIT FAILED ({len(violations)} violations):")
        for v in violations:
            print("  -", v)
        return 1
    print("STATIC AUDIT PASSED: 0 unsafe, 0 unwrap, 0 expect, 0 f32/f64, 0 forbidden I/O deps in core crates!")
    return 0


if __name__ == "__main__":
    sys.exit(main())
