"""``eos.ph_flash_single_comp`` - the pressure-enthalpy state of a pure component.

Spec: ``specs/models/eos/ph_flash_single_comp.toml``. NeqSim's ``PHflashSingleComp``: at a
pressure below the critical one a pure component's enthalpy between the saturated liquid's
and vapour's is a lever-rule split at the saturation temperature; outside that span, and
above the critical pressure, the general PH inversion answers.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Phase, PhFlashSingleCompResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference._pure_saturation_temperature import pure_saturation_temperature
from azoth.eos.reference.molar_enthalpy_entropy import IdealGasModel, molar_enthalpy_entropy
from azoth.eos.reference.ph_flash import solve_temperature

MODEL_ID = "eos.ph_flash_single_comp"


def ph_flash_single_comp(
    mixture: Mixture, ideal_gas: IdealGasModel, P: Q, H: Q
) -> PhFlashSingleCompResult:
    """The temperature and split of a pure component at a pressure and molar enthalpy.

    ``H`` is a *difference* from the datum ``ideal_gas`` carries, not an absolute quantity.

    Raises:
        InvalidInputError: if ``mixture`` is not a single component.
        OutOfRangeError: if ``P`` is not positive, or the general inversion cannot be
            evaluated.
        SolverNotConvergedError: if either the saturation temperature or the general
            inversion reaches its cap.

    See :func:`azoth.eos.ph_flash_single_comp`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    if len(mixture) != 1:
        raise InvalidInputError(
            "components",
            f"a pure component's PH state needs one component and this mixture has "
            f"{len(mixture)}. A mixture's pressure-enthalpy state is `eos.ph_flash`",
        )
    p_si = input_to_si(spec, "P", P)
    h_si = input_to_si(spec, "H", H)
    apply_checks(checks.on_input, {"P": p_si, "H": h_si}.get, warnings)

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
        h_liq = float(
            molar_enthalpy_entropy(
                mixture, ideal_gas, from_si(saturation, "K"), from_si(p_si, "Pa"), x, liquid.z
            )
            .h.to("J/mol")
            .magnitude
        )
        h_gas = float(
            molar_enthalpy_entropy(
                mixture, ideal_gas, from_si(saturation, "K"), from_si(p_si, "Pa"), x, vapour.z
            )
            .h.to("J/mol")
            .magnitude
        )
        span = h_gas - h_liq
        if span > 0.0 and h_liq <= h_si <= h_gas:
            return PhFlashSingleCompResult(
                temperature=from_si(saturation, "K"),
                vapour_fraction=(h_si - h_liq) / span,
                phase=Phase.TWO_PHASE,
                iterations=0,
                residual=0.0,
                warnings=tuple(warnings),
            )

    solved = solve_temperature(mixture, ideal_gas, p_si, h_si, [1.0], algorithm)
    flash = solved["state"]["flash"]
    warnings.extend(solved["warnings"])
    return PhFlashSingleCompResult(
        temperature=from_si(solved["T"], "K"),
        vapour_fraction=flash.vapour_fraction,
        phase=flash.phase,
        iterations=solved["iterations"],
        residual=solved["residual"],
        warnings=tuple(warnings),
    )


__all__ = ["ph_flash_single_comp"]
