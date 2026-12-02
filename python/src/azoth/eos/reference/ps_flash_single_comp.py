"""``eos.ps_flash_single_comp`` - the pressure-entropy state of a pure component.

Spec: ``specs/models/eos/ps_flash_single_comp.toml``. NeqSim's ``PSflashSingleComp``: at a
pressure below the critical one a pure component's entropy between the saturated liquid's
and vapour's is a lever-rule split at the saturation temperature; outside that span, and
above the critical pressure, the general PS inversion answers.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Phase, PsFlashSingleCompResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._flash_property import solve_temperature
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference._pure_saturation_temperature import pure_saturation_temperature
from azoth.eos.reference.molar_enthalpy_entropy import IdealGasModel, molar_enthalpy_entropy

MODEL_ID = "eos.ps_flash_single_comp"


def ps_flash_single_comp(
    mixture: Mixture, ideal_gas: IdealGasModel, P: Q, S: Q
) -> PsFlashSingleCompResult:
    """The temperature and split of a pure component at a pressure and molar entropy.

    ``S`` is a *difference* from the datum ``ideal_gas`` carries, not an absolute quantity.

    Raises:
        InvalidInputError: if ``mixture`` is not a single component, or ``S`` is not finite.
        OutOfRangeError: if ``P`` is not positive, or the general inversion cannot be
            evaluated.
        SolverNotConvergedError: if either the saturation temperature or the general
            inversion reaches its cap.

    See :func:`azoth.eos.ps_flash_single_comp`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    if len(mixture) != 1:
        raise InvalidInputError(
            "components",
            f"a pure component's PS state needs one component and this mixture has "
            f"{len(mixture)}. A mixture's pressure-entropy state is `eos.ps_flash`",
        )
    p_si = input_to_si(spec, "P", P)
    s_si = input_to_si(spec, "S", S)
    apply_checks(checks.on_input, {"P": p_si, "S": s_si}.get, warnings)
    if not math.isfinite(s_si):
        raise InvalidInputError(
            "S",
            "the specified entropy must be finite; the class's own `validateInput` refuses "
            "a non-finite target",
        )

    component = mixture.components[0]
    pc = float(component.Pc.to_base_units().magnitude)
    algorithm = spec["algorithm"]
    if p_si < pc:
        saturation = pure_saturation_temperature(mixture, p_si, algorithm)
        reduced = reduced_parameters(mixture, saturation, p_si)
        kij = mixture.effective_kij(reduced.t_kelvin)
        x = [1.0]
        liquid = phase_state(reduced, kij, x, liquid=True)
        vapour = phase_state(reduced, kij, x, liquid=False)
        s_liq = float(
            molar_enthalpy_entropy(
                mixture, ideal_gas, from_si(saturation, "K"), from_si(p_si, "Pa"), x, liquid.z
            )
            .s.to("J/(mol*K)")
            .magnitude
        )
        s_gas = float(
            molar_enthalpy_entropy(
                mixture, ideal_gas, from_si(saturation, "K"), from_si(p_si, "Pa"), x, vapour.z
            )
            .s.to("J/(mol*K)")
            .magnitude
        )
        span = s_gas - s_liq
        if span > 0.0 and s_liq <= s_si <= s_gas:
            return PsFlashSingleCompResult(
                temperature=from_si(saturation, "K"),
                vapour_fraction=(s_si - s_liq) / span,
                phase=Phase.TWO_PHASE,
                iterations=0,
                residual=0.0,
                warnings=tuple(warnings),
            )

    solved = solve_temperature(mixture, ideal_gas, p_si, s_si, [1.0], "s", algorithm)
    flash = solved["state"]["flash"]
    warnings.extend(solved["warnings"])
    return PsFlashSingleCompResult(
        temperature=from_si(solved["T"], "K"),
        vapour_fraction=flash.vapour_fraction,
        phase=flash.phase,
        iterations=solved["iterations"],
        residual=solved["residual"],
        warnings=tuple(warnings),
    )


__all__ = ["ps_flash_single_comp"]
