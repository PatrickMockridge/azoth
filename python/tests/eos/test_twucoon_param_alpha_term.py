"""The Twu-Coon parameter alpha term's analytic derivatives against finite differences.

The two models' cases exercise ``alpha`` through the reduced attraction, but the phase
state's ``Z`` and ``ln phi`` use only ``A`` and ``B`` - so a green cross-implementation
run says nothing about ``psi`` or ``psi_t``. This file is the Python mirror's guard, the
sibling of the Rust ``twucoon_param_term`` test.
"""

from __future__ import annotations

import math

from azoth.eos.alpha_term import TwuCoonParam
from azoth.eos.reference.twucoon_param_alpha import twucoon_param_alpha

TRIPLES = [
    ("methane", (0.122841598, 0.914470789, 2.741978611)),
    ("mercury", (0.09245, 0.9784, 2.244)),
    ("water", (0.168272437, 0.908482584, 5.240427372)),
    ("n-heptane", (0.423359, 0.83515, 1.98292)),
]

TRS = [0.3, 0.5, 0.8, 1.0, 1.5, 3.0]


def _close(got: float, want: float, context: str) -> None:
    scale = max(1.0, abs(want))
    assert abs(got - want) <= 1.0e-8 * scale, f"{context}: got {got!r}, want {want!r}"


def test_the_derivatives_match_centered_differences() -> None:
    h = 1.0e-6
    for name, (a, b, c) in TRIPLES:
        term = TwuCoonParam(a, b, c)
        for tr in TRS:
            up = tr * math.exp(h)
            down = tr * math.exp(-h)
            psi_numeric = (math.log(term.alpha(up)) - math.log(term.alpha(down))) / (2.0 * h)
            _close(term.psi(tr), psi_numeric, f"{name} psi at Tr = {tr}")

            psi_t_numeric = (term.psi(up) - term.psi(down)) / (2.0 * h)
            _close(term.psi_t(tr), psi_t_numeric, f"{name} psi_t at Tr = {tr}")


def test_the_term_agrees_with_the_registered_calculation() -> None:
    for name, (a, b, c) in TRIPLES:
        term = TwuCoonParam(a, b, c)
        for tr in TRS:
            scalar = twucoon_param_alpha(a, b, c, tr)
            _close(term.alpha(tr), scalar.alpha, f"{name} alpha at Tr = {tr}")


def test_a_zero_triple_is_alpha_one() -> None:
    term = TwuCoonParam(0.0, 0.0, 0.0)
    for tr in TRS:
        _close(term.alpha(tr), 1.0, f"alpha at Tr = {tr}")
        _close(term.psi(tr), 0.0, f"psi at Tr = {tr}")
        _close(term.psi_t(tr), 0.0, f"psi_t at Tr = {tr}")
