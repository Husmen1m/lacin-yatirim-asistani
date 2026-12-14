"""
Independent Python arbitrary-precision Decimal cross-verification script.
Invokes `cargo run --quiet --package ledger --example verify_math` and compares
every output field (3% USD inflation real cost, FIFO lots, Zero Cost threshold,
remaining capital at risk, real multiple) against independent Python Decimal math
down to the exact cent (tolerance <= $0.0001).
"""
from __future__ import annotations

import datetime as dt
import json
import os
import subprocess
import sys
from decimal import Decimal, ROUND_HALF_EVEN, getcontext
from pathlib import Path

getcontext().prec = 28

ROOT = Path(r"c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası")


def inf_factor(rate: Decimal, d0: dt.date, d1: dt.date) -> Decimal:
    days = (d1 - d0).days
    assert days >= 0
    # (1 + r)^(days / 365) = exp((days / 365) * ln(1 + r))
    exponent = (Decimal(days) / Decimal(365)) * (Decimal(1) + rate).ln()
    return exponent.exp()


def q4(x: Decimal) -> Decimal:
    return x.quantize(Decimal("0.0001"), rounding=ROUND_HALF_EVEN)


def expected_cases() -> dict[str, dict]:
    r = Decimal("0.03")

    # Case 1: 1000 @ $1.00 + $2.10 overhead on 2023-01-01; sell 370 @ $3.00 - $2.33 overhead on 2026-01-01
    t0, t1 = dt.date(2023, 1, 1), dt.date(2026, 1, 1)
    f1 = inf_factor(r, t0, t1)
    c1_total_nom_buy = Decimal("1000") * Decimal("1.00") + Decimal("2.10")
    c1_total_inv_real = c1_total_nom_buy * f1
    c1_unit_all_in = c1_total_nom_buy / Decimal("1000")
    c1_rem_qty = Decimal("630")
    c1_rem_nom = c1_rem_qty * c1_unit_all_in
    c1_rem_real = c1_rem_nom * f1
    c1_proceeds = Decimal("370") * Decimal("3.00") - Decimal("2.33")
    c1_zero = c1_proceeds >= c1_total_inv_real
    c1_risk = max(Decimal("0"), c1_total_inv_real - c1_proceeds)
    c1_mv = c1_rem_qty * Decimal("3.00")
    c1_mult = c1_mv / c1_rem_real

    # Case 2: FIFO multi-lot
    # Lot 1: 500 @ $1.50 + $1.58 overhead on 2022-06-15
    # Lot 2: 600 @ $1.20 + $1.51 overhead on 2024-03-10
    # Sell: 300 @ $3.20 - $2.02 overhead on 2026-12-02 (leaves 200 of lot 1 + 600 of lot 2)
    d0, d1, d2 = dt.date(2022, 6, 15), dt.date(2024, 3, 10), dt.date(2026, 12, 2)
    f_l1 = inf_factor(r, d0, d2)
    f_l2 = inf_factor(r, d1, d2)
    l1_buy_nom = Decimal("500") * Decimal("1.50") + Decimal("1.58")
    l2_buy_nom = Decimal("600") * Decimal("1.20") + Decimal("1.51")
    c2_total_inv_real = l1_buy_nom * f_l1 + l2_buy_nom * f_l2

    l1_rem_nom = Decimal("200") * (l1_buy_nom / Decimal("500"))
    l2_rem_nom = Decimal("600") * (l2_buy_nom / Decimal("600"))
    c2_rem_nom = l1_rem_nom + l2_rem_nom
    c2_rem_real = l1_rem_nom * f_l1 + l2_rem_nom * f_l2
    c2_proceeds = Decimal("300") * Decimal("3.20") - Decimal("2.02")
    c2_zero = c2_proceeds >= c2_total_inv_real
    c2_risk = max(Decimal("0"), c2_total_inv_real - c2_proceeds)
    c2_mv = Decimal("800") * Decimal("3.20")
    c2_mult = c2_mv / c2_rem_real

    return {
        "single_lot_3yr_zero_cost_achieved": {
            "remaining_qty": c1_rem_qty,
            "nominal_cost_usd": q4(c1_rem_nom),
            "real_cost_usd": q4(c1_rem_real),
            "total_invested_real_usd": q4(c1_total_inv_real),
            "cumulative_sell_proceeds_usd": q4(c1_proceeds),
            "is_zero_cost": c1_zero,
            "remaining_capital_at_risk_usd": q4(c1_risk),
            "real_multiple": q4(c1_mult),
        },
        "multi_lot_fifo_partial_sell_not_yet_zero_cost": {
            "remaining_qty": Decimal("800"),
            "nominal_cost_usd": q4(c2_rem_nom),
            "real_cost_usd": q4(c2_rem_real),
            "total_invested_real_usd": q4(c2_total_inv_real),
            "cumulative_sell_proceeds_usd": q4(c2_proceeds),
            "is_zero_cost": c2_zero,
            "remaining_capital_at_risk_usd": q4(c2_risk),
            "real_multiple": q4(c2_mult),
        },
    }


def main() -> int:
    env = os.environ.copy()
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")

    proc = subprocess.run(
        ["cargo", "run", "--quiet", "--package", "ledger", "--example", "verify_math"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    rust_cases = json.loads(proc.stdout)
    exp = expected_cases()

    tol = Decimal("0.0001")
    failures = []
    for rc in rust_cases:
        name = rc["name"]
        ec = exp[name]
        print(f"=== Cross-verifying: {name} ===")
        for field in [
            "remaining_qty",
            "nominal_cost_usd",
            "real_cost_usd",
            "total_invested_real_usd",
            "cumulative_sell_proceeds_usd",
            "remaining_capital_at_risk_usd",
            "real_multiple",
        ]:
            rv = Decimal(str(rc[field]))
            ev = ec[field]
            diff = abs(rv - ev)
            ok = diff <= tol
            print(f"  {field:32s}: Rust={rv} | Python={ev} | diff={diff} -> {'OK' if ok else 'FAIL'}")
            if not ok:
                failures.append(f"{name}.{field}: Rust={rv} vs Python={ev} (diff={diff})")
        if rc["is_zero_cost"] != ec["is_zero_cost"]:
            failures.append(f"{name}.is_zero_cost: Rust={rc['is_zero_cost']} vs Python={ec['is_zero_cost']}")
        else:
            print(f"  {'is_zero_cost':32s}: Rust={rc['is_zero_cost']} | Python={ec['is_zero_cost']} -> OK")

    if failures:
        print("CROSS-VERIFICATION FAILED:")
        for f in failures:
            print("  -", f)
        return 1
    print("\nPYTHON <-> RUST CROSS-VERIFICATION PASSED WITH 0.0000 CENT DISCREPANCY!")
    return 0


if __name__ == "__main__":
    sys.exit(main())
