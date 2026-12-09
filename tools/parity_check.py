#!/usr/bin/env python3
"""Validate the sunrise-multiverse parity ledger and print a coverage dashboard.

The ledger is the single source of truth for what "Multiverse-Core parity" means
for this crate: one ``[[row]]`` per /mv subcommand or domain area. This script
checks the schema, the paperwork rules, and that every test named by a ``done``
row actually exists as a Rust function in ``src/`` or ``tests/``.

    python3 tools/parity_check.py            # dashboard + validation
    python3 tools/parity_check.py --quiet    # exit status only

Exit status is non-zero for a malformed row, a duplicate id, an unknown kind or
status, a ``done`` row without a test, or a named test that does not exist.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "PARITY_LEDGER.toml"

REQUIRED = ("id", "kind", "family", "upstream", "status", "weight", "semantics", "tests", "notes")
KINDS = ("command", "domain")
STATUSES = {"done": 1.0, "partial": 0.5, "todo": 0.0, "out-of-scope": 0.0}
FAMILIES = {
    "lifecycle",
    "movement",
    "inspect",
    "settings",
    "config",
    "model",
    "registry",
    "engine",
    "inventory",
    "parse",
    "admin",
}


def rust_test_names() -> set[str]:
    names: set[str] = set()
    pattern = re.compile(r"#\[test\]\s*(?:#\[[^\]]+\]\s*)*fn\s+([A-Za-z0-9_]+)\s*\(", re.MULTILINE)
    for path in list((ROOT / "src").rglob("*.rs")) + list((ROOT / "tests").rglob("*.rs")):
        names.update(pattern.findall(path.read_text(encoding="utf-8")))
    return names


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    args = parser.parse_args()

    errors: list[str] = []
    warnings: list[str] = []

    try:
        data = tomllib.loads(LEDGER.read_text(encoding="utf-8"))
    except FileNotFoundError:
        print(f"missing ledger: {LEDGER}", file=sys.stderr)
        return 2
    except tomllib.TOMLDecodeError as exc:
        print(f"malformed TOML: {exc}", file=sys.stderr)
        return 2

    rows = data.get("row", [])
    if not isinstance(rows, list) or not rows:
        print("ledger has no [[row]] tables", file=sys.stderr)
        return 2

    tests_defined = rust_test_names()
    seen: set[str] = set()
    by_kind: Counter[str] = Counter()
    by_status: Counter[str] = Counter()
    by_family: defaultdict[str, int] = defaultdict(int)
    weight_all = 0
    weight_done = 0.0
    referenced: set[str] = set()

    for index, row in enumerate(rows, start=1):
        where = f"row #{index}"
        if not isinstance(row, dict):
            errors.append(f"{where}: not a table")
            continue
        missing = [key for key in REQUIRED if key not in row]
        if missing:
            errors.append(f"{where} ({row.get('id', '?')}): missing {', '.join(missing)}")
            continue
        row_id = row["id"]
        where = str(row_id)
        if not isinstance(row_id, str) or not row_id:
            errors.append(f"{where}: id must be a non-empty string")
        elif row_id in seen:
            errors.append(f"{where}: duplicate id")
        seen.add(row_id)

        if row["kind"] not in KINDS:
            errors.append(f"{where}: kind {row['kind']!r} is not one of {KINDS}")
            continue
        if row["family"] not in FAMILIES:
            errors.append(f"{where}: family {row['family']!r} is not one of {sorted(FAMILIES)}")
        if row["status"] not in STATUSES:
            errors.append(f"{where}: status {row['status']!r} is not one of {tuple(STATUSES)}")
            continue
        weight = row["weight"]
        if not isinstance(weight, int) or isinstance(weight, bool) or not 1 <= weight <= 5:
            errors.append(f"{where}: weight must be an integer 1..=5")
            weight = 0
        if not isinstance(row["semantics"], list) or not row["semantics"]:
            errors.append(f"{where}: semantics must be a non-empty list")
        if not isinstance(row["tests"], list):
            errors.append(f"{where}: tests must be a list")
            row["tests"] = []
        if not isinstance(row["notes"], str) or not row["notes"].strip():
            errors.append(f"{where}: notes must be a non-empty string")

        if row["kind"] == "command":
            for key in ("usage", "permission", "aliases"):
                if key not in row:
                    errors.append(f"{where}: command row is missing {key}")
            if not isinstance(row.get("aliases", []), list):
                errors.append(f"{where}: aliases must be a list")

        if row["status"] == "done" and not row["tests"]:
            errors.append(f"{where}: done row must name at least one test")
        if row["status"] == "out-of-scope" and row["tests"]:
            warnings.append(f"{where}: out-of-scope row names tests")
        if row["status"] != "done" and row["status"] != "out-of-scope" and row["tests"]:
            warnings.append(f"{where}: non-done row names tests")

        for test in row["tests"]:
            referenced.add(test)
            if test not in tests_defined:
                errors.append(f"{where}: test {test!r} does not exist in src/ or tests/")

        by_kind[row["kind"]] += 1
        by_status[row["status"]] += 1
        by_family[row["family"]] += 1
        weight_all += weight
        weight_done += STATUSES[row["status"]] * weight

    unreferenced = sorted(tests_defined - referenced)
    if unreferenced:
        warnings.append(
            f"{len(unreferenced)} test function(s) are not named by any row: "
            + ", ".join(unreferenced)
        )

    if not args.quiet:
        print(f"rows: {len(rows)}  kinds: {dict(by_kind)}")
        print(f"status: {dict(by_status)}")
        print("families: " + ", ".join(f"{name}={count}" for name, count in sorted(by_family.items())))
        score = weight_done / weight_all if weight_all else 0.0
        print(f"weighted parity score: {score:.3f} ({weight_done:.1f}/{weight_all})")
        print(f"tests referenced: {len(referenced)} / defined: {len(tests_defined)}")
        for warning in warnings:
            print(f"warning: {warning}")
        for error in errors:
            print(f"error: {error}", file=sys.stderr)

    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
