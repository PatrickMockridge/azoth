"""The practice documents and the checks must agree, rule for rule."""

import re

from _pidgen_fixtures import PRACTICES

from azoth.pnid.design.rules import RULES, checks  # noqa: F401  (registers the rules)

_HEAD = re.compile(r"^### ([A-Z]{2,4}-\d{2}) ", re.M)


def _doc_rules():
    rules = {}
    for f in sorted(f for f in PRACTICES.glob("*.md") if f.name != "README.md"):
        text = f.read_text(encoding="utf-8")
        heads = list(_HEAD.finditer(text))
        for h, nxt in zip(heads, [*heads[1:], None], strict=False):
            body = text[h.end() : nxt.start() if nxt else len(text)]
            m = re.search(r"\*\*Check:\*\*\s*`?(auto|review)", body)
            assert m, f"{h.group(1)} in {f.name} has no Check line"
            assert h.group(1) not in rules, f"{h.group(1)} defined twice"
            rules[h.group(1)] = m.group(1)
    return rules


def test_every_auto_rule_has_a_check_and_every_check_a_rule():
    doc = _doc_rules()
    auto = {r for r, kind in doc.items() if kind == "auto"}
    coded = set(RULES) - {"MODEL"}
    assert auto - coded == set(), "auto rules with no check"
    assert coded - auto == set(), "checks for rules that are not documented as auto"


def test_every_rule_has_why_and_rule_lines():
    for f in sorted(f for f in PRACTICES.glob("*.md") if f.name != "README.md"):
        text = f.read_text(encoding="utf-8")
        heads = list(_HEAD.finditer(text))
        for h, nxt in zip(heads, [*heads[1:], None], strict=False):
            body = text[h.end() : nxt.start() if nxt else len(text)]
            assert "**Rule:**" in body and "**Why:**" in body, h.group(1)
