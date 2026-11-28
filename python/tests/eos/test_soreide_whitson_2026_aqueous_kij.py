"""The full upstream matrix and the derivative check for `eos.soreide_whitson_2026_aqueous_kij`.

The spec's cases pin one condition per gas. The upstream test
`SoreideWhitson2026ParameterSetTest` also carries the authors' coupled-refit 4x8
matrix and relates the analytic first and second temperature derivatives to centered
finite differences; both are asserted here against every backend the tree has built.

Tolerance is the upstream test's own: `2e-15` on the matrix, `2e-10` and `2e-8` on the
two finite differences.
"""

from __future__ import annotations

from typing import Any

import pytest

import azoth
from azoth._dispatch import Backend, available, use_backend
from azoth.eos import soreide_whitson_2026_aqueous_kij

Q = azoth.ureg.Quantity

GASES = ("co2", "h2s", "methane", "nitrogen", "hydrogen", "ethane", "propane", "n_butane")

#: `(T in K, salinity in mol/kg)` for the four conditions, in the upstream test's order.
CONDITIONS = ((353.15, 0.0), (423.15, 0.0), (353.15, 2.0), (473.15, 4.0))

#: The authors' coupled-refit values, `[condition][gas]`.
EXPECTED = (
    (
        -0.051_521_596_308_249_15,
        0.017_471_369_354_653_155,
        -0.145_358_273_837_796_54,
        -0.457_370_912_038_235,
        -0.671_400_949_825_315_2,
        -0.061_696_555_426_724_864,
        -0.104_124_544_128_740_1,
        -0.142_559_716_794_213_42,
    ),
    (
        0.011_030_118_305_995_984,
        0.058_887_196_074_568_24,
        0.008_299_541_224_991_313,
        -0.226_701_836_763_726_35,
        -0.344_985_924_395_914_47,
        0.051_006_997_387_999_915,
        -0.005_485_157_983_523_06,
        -0.045_964_774_759_741_645,
    ),
    (
        -0.024_795_025_825_220_092,
        0.028_191_730_413_884_494,
        -0.093_667_251_651_279_32,
        -0.370_465_503_346_602_33,
        -0.580_921_526_609_524_7,
        -0.024_077_896_649_860_79,
        -0.073_853_858_712_913_2,
        -0.116_923_226_850_698_57,
    ),
    (
        0.135_271_300_280_860_48,
        0.145_295_229_519_184_58,
        0.308_181_102_948_733_35,
        0.309_901_367_657_975_6,
        0.215_912_388_918_973_9,
        0.258_352_475_638_696_34,
        0.165_752_165_063_549_7,
        0.109_034_873_888_605_06,
    ),
)


def _salt(salinity: float) -> Any:
    return Q(salinity, "mol/kg")


def _kij(gas: str, temperature: float, salinity: float) -> Any:
    result = soreide_whitson_2026_aqueous_kij(gas, Q(temperature, "K"), _salt(salinity))
    return result.kij


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_upstream_four_by_eight_matrix(backend: Backend) -> None:
    """All thirty-two values the upstream test calls the authors' reference values."""
    with use_backend(backend):
        for condition, row in zip(CONDITIONS, EXPECTED, strict=True):
            for gas, expected in zip(GASES, row, strict=True):
                value = _kij(gas, *condition)
                assert abs(value - expected) < 2e-15, (condition, gas, value, expected)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_analytic_derivatives_match_finite_differences(backend: Backend) -> None:
    """The derivative check at the upstream test's condition and two step sizes."""
    temperature = 335.0
    salinity = 1.75
    first_step = 1e-3
    second_step = 2e-2

    with use_backend(backend):
        for gas in GASES:
            middle = soreide_whitson_2026_aqueous_kij(gas, Q(temperature, "K"), _salt(salinity))
            below_first = _kij(gas, temperature - first_step, salinity)
            above_first = _kij(gas, temperature + first_step, salinity)
            finite_first = (above_first - below_first) / (2.0 * first_step)
            assert abs(float(middle.dkij_dt.to("1/K").magnitude) - finite_first) < 2e-10, (
                gas,
                "dkij_dt",
            )

            below_second = _kij(gas, temperature - second_step, salinity)
            above_second = _kij(gas, temperature + second_step, salinity)
            finite_second = (above_second - 2.0 * middle.kij + below_second) / (
                second_step * second_step
            )
            assert abs(float(middle.d2kij_dt2.to("1/K**2").magnitude) - finite_second) < 2e-8, (
                gas,
                "d2kij_dt2",
            )
