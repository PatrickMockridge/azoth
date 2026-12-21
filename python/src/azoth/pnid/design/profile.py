"""The drawing standard profile: line numbering, codes, sheet and design policy.

A profile is a TOML file in ``databank/pidgen/profiles/``. It holds everything that
varies between companies and stays fixed within a project:

- the line number format, the service codes, the piping classes and the insulation codes
- which hazards count as hazardous
- the policy settings that tune the practice rules
"""

from __future__ import annotations

import re
import tomllib
from fractions import Fraction
from pathlib import Path

from azoth._data import find as _find_data

PROFILE_DIR = "databank/pidgen/profiles"


def format_size(inches: float) -> str:
    """0.75 -> '3/4', 1.5 -> '1-1/2', 3 -> '3'. Sizes are nominal pipe sizes."""
    whole = int(inches)
    frac = Fraction(inches - whole).limit_denominator(8)
    if frac == 0:
        return str(whole)
    if whole == 0:
        return f"{frac.numerator}/{frac.denominator}"
    return f"{whole}-{frac.numerator}/{frac.denominator}"


def parse_size(text: str) -> float:
    m = re.fullmatch(r"(\d+)(?:-(\d+)/(\d+))?|(\d+)/(\d+)", text.strip())
    if not m:
        raise ValueError(f"not a pipe size: {text!r}")
    if m.group(4):
        return int(m.group(4)) / int(m.group(5))
    whole = int(m.group(1))
    return whole + (int(m.group(2)) / int(m.group(3)) if m.group(2) else 0)


class Profile:
    def __init__(self, data: dict):
        self.data = data
        self.name: str = data["name"]
        self.services: dict = data["services"]
        self.specs: dict = data["specs"]
        self.insulation: dict = data.get("insulation", {})
        self.hazardous: set[str] = set(data.get("hazardous", []))
        self.policy: dict = data.get("policy", {})
        ln = data["line_number"]
        self._fmt: str = ln["format"]
        self._ins_fmt: str = ln.get("insulation_suffix", "")
        self._re = self._build_regex()

    @classmethod
    def load(cls, name_or_path: str = "isa-ansi-d") -> Profile:
        p = Path(name_or_path)
        if not p.suffix:
            try:
                p = _find_data(f"{PROFILE_DIR}/{name_or_path}.toml")
            except FileNotFoundError as error:
                raise FileNotFoundError(
                    f"profile {name_or_path!r} is not in {PROFILE_DIR}"
                ) from error
        with p.open(encoding="utf-8") as handle:
            return cls(tomllib.loads(handle.read()))

    # ---------------------------------------------------------- line numbers

    def line_number(self, line) -> str:
        s = self._fmt.format(
            size=format_size(line.size), service=line.service, seq=line.seq, spec=line.spec
        )
        if line.insulation:
            s += self._ins_fmt.format(insulation=line.insulation)
        return s

    def _build_regex(self):
        groups = {
            "size": r"(?P<size>\d+(?:-\d+/\d+)?|\d+/\d+)",
            "service": r"(?P<service>[A-Z]+)",
            "seq": r"(?P<seq>[0-9]+[A-Z]?)",
            "spec": r"(?P<spec>[A-Z0-9]+)",
            "insulation": r"(?P<insulation>[A-Z]+)",
        }

        def compile_part(fmt: str) -> str:
            out, pos = [], 0
            for m in re.finditer(r"\{(\w+)\}", fmt):
                out.append(re.escape(fmt[pos : m.start()]))
                out.append(groups[m.group(1)])
                pos = m.end()
            out.append(re.escape(fmt[pos:]))
            return "".join(out)

        ins = f"(?:{compile_part(self._ins_fmt)})?" if self._ins_fmt else ""
        return re.compile(f"^{compile_part(self._fmt)}{ins}$")

    def parse_line_number(self, text: str) -> dict | None:
        m = self._re.match(text.strip())
        if not m:
            return None
        d = m.groupdict()
        d["size"] = parse_size(d["size"])
        return d

    # ---------------------------------------------------------- policy helpers

    def spec_class(self, spec: str | None) -> int | None:
        s = self.specs.get(spec or "")
        return s.get("class") if s else None

    def is_hazardous(self, fluid) -> bool:
        return bool(fluid) and bool(self.hazardous & set(fluid.hazards))
