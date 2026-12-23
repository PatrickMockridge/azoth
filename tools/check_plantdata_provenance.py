#!/usr/bin/env python3
"""Guard the plant-data numeric paths against unprovenanced parallel implementations.

The plant-data package is an application layer, not a NeqSim port. Its numeric
methods (mass-balance reconciliation and boiler audit) are explicitly declared
application extensions; properties they need come from registered azoth
calculations. This check refuses a return to the parallel paths found in the
#198-#200 review:

* a private reference/kernel import inside ``azoth.plant_data``;
* a property constant or approximation kept beside the registered IF97 path;
* a result or bridge envelope that drops the extension provenance;
* a provenance record naming a calculation id with no spec.

    python tools/check_plantdata_provenance.py
"""

from __future__ import annotations

import ast
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PACKAGE = ROOT / "python" / "src" / "azoth" / "plant_data"

PROHIBITED = (
    "azoth.eos.reference",
    "azoth._core",
)
REGISTERED_SPECS = {
    "eos.water_phase": ROOT / "specs" / "models" / "eos" / "water_phase.toml",
    "eos.iapws_saturation_pressure": ROOT
    / "specs"
    / "calcs"
    / "eos"
    / "iapws_saturation_pressure.toml",
}
REQUIRED_RECORDS = {
    "MASS_BALANCE": ("mass_balance",),
    "BOILER_AUDIT": ("boiler_audit",),
}


def _files() -> list[pathlib.Path]:
    return sorted(PACKAGE.rglob("*.py"))


def _imports(path: pathlib.Path) -> list[str]:
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    names: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.extend(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module:
            names.append(node.module)
    return names


def _check_imports(problems: list[str]) -> None:
    for path in _files():
        for name in _imports(path):
            if any(name == blocked or name.startswith(blocked + ".") for blocked in PROHIBITED):
                problems.append(f"{path.relative_to(ROOT)} imports private kernel {name!r}")


def _check_registered_specs(problems: list[str]) -> None:
    for calc_id, path in REGISTERED_SPECS.items():
        if not path.is_file():
            problems.append(
                f"registered calculation {calc_id!r} has no spec at {path.relative_to(ROOT)}"
            )
            continue
        text = path.read_text(encoding="utf-8")
        if f'id = "{calc_id}"' not in text:
            problems.append(f"{path.relative_to(ROOT)} does not declare id {calc_id!r}")


def _check_provenance_module(problems: list[str]) -> None:
    path = PACKAGE / "provenance.py"
    if not path.is_file():
        problems.append("plant_data/provenance.py is missing")
        return
    text = path.read_text(encoding="utf-8")
    for needle in (
        '"kind": "application-extension"',
        '"extension_status": "explicit application extension',
        '"port_status": "not a NeqSim port; not a registered azoth calculation"',
        '"registered_calculations"',
        '"eos.water_phase"',
        '"eos.iapws_saturation_pressure"',
    ):
        if needle not in text:
            problems.append(f"plant_data/provenance.py lacks {needle}")
    for name in REQUIRED_RECORDS:
        if name not in text:
            problems.append(f"plant_data/provenance.py lacks record {name}")


def _check_carried(problems: list[str]) -> None:
    required = {
        "balance/result.py": ('"provenance"', 'provenance_record("mass_balance")'),
        "boiler/cli.py": ('provenance_record("boiler_audit")',),
        "bridge.py": (
            '"provenance": summary.get("provenance")',
            '"provenance": record.get("provenance")',
        ),
    }
    for rel, needles in required.items():
        path = PACKAGE / rel
        if not path.is_file():
            problems.append(f"plant_data/{rel} is missing")
            continue
        text = path.read_text(encoding="utf-8")
        for needle in needles:
            if needle not in text:
                problems.append(f"plant_data/{rel} does not carry provenance ({needle})")


def _check_no_parallel_property_helpers(problems: list[str]) -> None:
    forbidden = {
        "boiler/steam.py": ("PSI_TO_PA", "BTU_PER_LB_PER_KJ_KG", "MOLAR_MASS ="),
        "boiler/analysis.py": ("_prop_via_grid",),
    }
    for rel, needles in forbidden.items():
        path = PACKAGE / rel
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for needle in needles:
            if needle in text:
                problems.append(f"plant_data/{rel} retained parallel helper {needle!r}")


def main() -> int:
    problems: list[str] = []
    _check_imports(problems)
    _check_registered_specs(problems)
    _check_provenance_module(problems)
    _check_carried(problems)
    _check_no_parallel_property_helpers(problems)
    if problems:
        print("check_plantdata_provenance:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print("check_plantdata_provenance: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
