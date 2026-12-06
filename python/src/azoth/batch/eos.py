"""Equations of state, over arrays.

Same arrangement as :mod:`azoth.batch.hydraulics` and :mod:`azoth.batch.thermal`:
plain numbers in the spec's canonical units in, SI base magnitudes out, and a loop
over the scalar reference rather than a second implementation of it.

Most quantities in this namespace are dimensionless by construction - the reduced
variables and constitutive coefficients an equation of state is written in - so their
batch and scalar paths carry exactly the same numbers. The CO2 density and `kij`
calculations are the exception: they take and return dimensional quantities, and the
extension converts them at the boundary like `hydraulics`.
"""

from __future__ import annotations

from array import array
from collections.abc import Sequence
from dataclasses import dataclass

from azoth.batch._core import run, sequence
from azoth.batch._result import BatchResult
from azoth.core.result import (
    BeggsBrillRegime,
    CorrosionSeverity,
    FeSMorphology,
    RootStructure,
)
from azoth.core.warnings import Warning

__all__ = [
    "BeggsBrillSegmentBatch",
    "BrineMassFractionBatch",
    "BrineSalinityCorrectionBatch",
    "BukacekWaterDewPointBatch",
    "BukacekWaterInGasBatch",
    "ChapmanEnskogDiffusivityBatch",
    "ChuehPrausnitzBipBatch",
    "ChungConductivityBatch",
    "ChungViscosityBatch",
    "Co2NitricAcidKijBatch",
    "Co2NitricAcidKijFromDensityBatch",
    "Co2SrkDensityBatch",
    "Co2SulfuricAcidKijBatch",
    "Co2WaterDiffusivityBatch",
    "CoolingWaterTransportBatch",
    "CostaldMolarVolumeBatch",
    "CpaWaterCaloricAlphaBatch",
    "DeWaardMilliamsCorrosionBatch",
    "ElectrolyteScaleCalculatorBatch",
    "FullerSchettlerGiddingsDiffusivityBatch",
    "GergWaterAlphaBatch",
    "HeatOfVaporizationBatch",
    "HumidAirDewPointBatch",
    "HumidAirEnthalpyBatch",
    "HumidAirHumidityRatioBatch",
    "HumidAirRelativeHumidityBatch",
    "HumidAirSaturatedHeatCapacityBatch",
    "HumidAirSaturationPressureBatch",
    "HydrideDesorptionGibbsEnergyBatch",
    "HydrideEquilibriumFugacityBatch",
    "HydrideEquilibriumTemperatureBatch",
    "HydrideGravimetricCapacityBatch",
    "HydrideVolumetricCapacityBatch",
    "HydrogenConductivityBatch",
    "IapwsSaturationPressureBatch",
    "IdealGasCpBatch",
    "KatzFiroozabadiBipBatch",
    "LiquidHeatCapacityBatch",
    "Matcop5PrumrAlphaBatch",
    "MatcopAlphaBatch",
    "MatcopPrAlphaBatch",
    "MatcopPrumrAlphaBatch",
    "MatcopPrumrNewAlphaBatch",
    "MollerupAlphaBatch",
    "NitricSulfuricAcidVaporPressureBatch",
    "ParachorSurfaceTensionBatch",
    "ParahydrogenConductivityFactorBatch",
    "ParahydrogenConversionHeatBatch",
    "ParahydrogenCpCorrectionBatch",
    "ParahydrogenEquilibriumFractionBatch",
    "ParahydrogenEquilibriumRotationalCpBatch",
    "ParahydrogenFrozenRotationalCpBatch",
    "ParahydrogenNormalConversionHeatBatch",
    "Pr78KappaBatch",
    "PrAlphaAbBatch",
    "PrDaneshAlphaBatch",
    "PrDelft1998AlphaBatch",
    "PrDepartureBatch",
    "PrGassem2001AlphaBatch",
    "PrKappaBatch",
    "PrLeeKeslerAlphaBatch",
    "PrMassDensityBatch",
    "PrMolarVolumeBatch",
    "PrPenelouxShiftBatch",
    "PrZFactorBatch",
    "RachfordRiceBinaryBatch",
    "RackettMolarVolumeBatch",
    "RkAlphaAbBatch",
    "RkDepartureBatch",
    "ScaleKineticsBatch",
    "SchwartzentruberAlphaBatch",
    "SeawaterPropertiesBatch",
    "SoreideWhitsonAlphaBatch",
    "SrkAlphaAbBatch",
    "SrkDepartureBatch",
    "SrkKappaBatch",
    "SrkPenelouxShiftBatch",
    "SrkZFactorBatch",
    "SulfurAllotropeDistributionBatch",
    "SulfurDewPointBatch",
    "SulfurS8HeatCapacityBatch",
    "SulfurVaporPressureBatch",
    "TbpFractionPropertiesBatch",
    "TwuKappaBatch",
    "TwucoonAlphaBatch",
    "TwucoonParamAlphaBatch",
    "TwucoonStatoilAlphaBatch",
    "TynCalusDiffusivityBatch",
    "UmrprAlphaBatch",
    "Vdw1fMixBinaryBatch",
    "WaterConductivityBatch",
    "WilkeChangDiffusivityBatch",
    "WilkeLeeDiffusivityBatch",
    "bukacek_water_dew_point",
    "bukacek_water_in_gas",
    "chapman_enskog_diffusivity",
    "chueh_prausnitz_bip",
    "chung_conductivity",
    "chung_viscosity",
    "co2_nitric_acid_kij",
    "co2_nitric_acid_kij_from_density",
    "co2_srk_density",
    "co2_sulfuric_acid_kij",
    "co2_water_diffusivity",
    "costald_molar_volume",
    "cpa_water_caloric_alpha",
    "de_waard_milliams_corrosion",
    "fuller_schettler_giddings_diffusivity",
    "gerg_water_alpha",
    "heat_of_vaporization",
    "humid_air_dew_point",
    "humid_air_enthalpy",
    "humid_air_humidity_ratio",
    "humid_air_relative_humidity",
    "humid_air_saturated_heat_capacity",
    "humid_air_saturation_pressure",
    "hydride_desorption_gibbs_energy",
    "hydride_equilibrium_fugacity",
    "hydride_equilibrium_temperature",
    "hydride_gravimetric_capacity",
    "hydride_volumetric_capacity",
    "hydrogen_conductivity",
    "iapws_saturation_pressure",
    "ideal_gas_cp",
    "katz_firoozabadi_bip",
    "liquid_heat_capacity",
    "matcop5_prumr_alpha",
    "matcop_alpha",
    "matcop_pr_alpha",
    "matcop_prumr_alpha",
    "matcop_prumr_new_alpha",
    "mollerup_alpha",
    "nitric_sulfuric_acid_vapor_pressure",
    "parachor_surface_tension",
    "parahydrogen_conductivity_factor",
    "parahydrogen_conversion_heat",
    "parahydrogen_cp_correction",
    "parahydrogen_equilibrium_fraction",
    "parahydrogen_equilibrium_rotational_cp",
    "parahydrogen_frozen_rotational_cp",
    "parahydrogen_normal_conversion_heat",
    "pr78_kappa",
    "pr_alpha_ab",
    "pr_danesh_alpha",
    "pr_delft1998_alpha",
    "pr_departure",
    "pr_gassem2001_alpha",
    "pr_kappa",
    "pr_lee_kesler_alpha",
    "pr_mass_density",
    "pr_molar_volume",
    "pr_peneloux_shift",
    "pr_z_factor",
    "rachford_rice_binary",
    "rackett_molar_volume",
    "rk_alpha_ab",
    "rk_departure",
    "schwartzentruber_alpha",
    "soreide_whitson_alpha",
    "srk_alpha_ab",
    "srk_departure",
    "srk_kappa",
    "srk_peneloux_shift",
    "srk_z_factor",
    "sulfur_allotrope_distribution",
    "sulfur_dew_point",
    "sulfur_s8_heat_capacity",
    "sulfur_vapor_pressure",
    "tbp_fraction_properties",
    "twu_kappa",
    "twucoon_alpha",
    "twucoon_param_alpha",
    "twucoon_statoil_alpha",
    "tyn_calus_diffusivity",
    "umrpr_alpha",
    "vdw1f_mix_binary",
    "water_conductivity",
    "wilke_chang_diffusivity",
    "wilke_lee_diffusivity",
]

_PR_KAPPA = "eos.pr_kappa"
_BEGGS_BRILL_SEGMENT = "eos.beggs_brill_segment"
_MATCOP5_PRUMR_ALPHA = "eos.matcop5_prumr_alpha"
_MATCOP_ALPHA = "eos.matcop_alpha"
_MATCOP_PR_ALPHA = "eos.matcop_pr_alpha"
_MATCOP_PRUMR_ALPHA = "eos.matcop_prumr_alpha"
_MATCOP_PRUMR_NEW_ALPHA = "eos.matcop_prumr_new_alpha"
_MOLLERUP_ALPHA = "eos.mollerup_alpha"
_PR_ALPHA_AB = "eos.pr_alpha_ab"
_PR_DANESH_ALPHA = "eos.pr_danesh_alpha"
_PR_DELFT1998_ALPHA = "eos.pr_delft1998_alpha"
_PR_GASSEM2001_ALPHA = "eos.pr_gassem2001_alpha"
_PR_LEE_KESLER_ALPHA = "eos.pr_lee_kesler_alpha"
_PR_Z_FACTOR = "eos.pr_z_factor"
_PR_DEPARTURE = "eos.pr_departure"
_VDW1F_MIX_BINARY = "eos.vdw1f_mix_binary"
_CHUNG_CONDUCTIVITY = "eos.chung_conductivity"
_WATER_CONDUCTIVITY = "eos.water_conductivity"
_HYDROGEN_CONDUCTIVITY = "eos.hydrogen_conductivity"
_WILKE_LEE_DIFFUSIVITY = "eos.wilke_lee_diffusivity"
_CO2_WATER_DIFFUSIVITY = "eos.co2_water_diffusivity"
_CO2_NITRIC_ACID_KIJ = "eos.co2_nitric_acid_kij"
_CO2_NITRIC_ACID_KIJ_FROM_DENSITY = "eos.co2_nitric_acid_kij_from_density"
_CO2_SRK_DENSITY = "eos.co2_srk_density"
_CO2_SULFURIC_ACID_KIJ = "eos.co2_sulfuric_acid_kij"
_PARACHOR_SURFACE_TENSION = "eos.parachor_surface_tension"
_PARAHYDROGEN_CONDUCTIVITY_FACTOR = "eos.parahydrogen_conductivity_factor"
_PARAHYDROGEN_CONVERSION_HEAT = "eos.parahydrogen_conversion_heat"
_PARAHYDROGEN_CP_CORRECTION = "eos.parahydrogen_cp_correction"
_PARAHYDROGEN_EQUILIBRIUM_FRACTION = "eos.parahydrogen_equilibrium_fraction"
_PARAHYDROGEN_EQUILIBRIUM_ROTATIONAL_CP = "eos.parahydrogen_equilibrium_rotational_cp"
_PARAHYDROGEN_FROZEN_ROTATIONAL_CP = "eos.parahydrogen_frozen_rotational_cp"
_PARAHYDROGEN_NORMAL_CONVERSION_HEAT = "eos.parahydrogen_normal_conversion_heat"
_FIROZABADI_RAMLEY_INTERFACE_TENSION = "eos.firozabadi_ramley_interface_tension"
_AMINE_MOLARITY = "eos.amine_molarity"
_AMINE_H2S_HEAT_OF_ABSORPTION = "eos.amine_h2s_heat_of_absorption"
_CHUNG_VISCOSITY = "eos.chung_viscosity"
_COSTALD_MOLAR_VOLUME = "eos.costald_molar_volume"
_RACHFORD_RICE_BINARY = "eos.rachford_rice_binary"
_RACKETT_MOLAR_VOLUME = "eos.rackett_molar_volume"
_PR_MOLAR_VOLUME = "eos.pr_molar_volume"
_IDEAL_GAS_CP = "eos.ideal_gas_cp"
_PR_MASS_DENSITY = "eos.pr_mass_density"
_PR_PENELOUX_SHIFT = "eos.pr_peneloux_shift"
_SEAWATER_PROPERTIES = "eos.seawater_properties"
_COOLING_WATER_TRANSPORT = "eos.cooling_water_transport"
_BRINE_SALINITY_CORRECTION = "eos.brine_salinity_correction"
_BRINE_MASS_FRACTION = "eos.brine_mass_fraction"
_CHUEH_PRAUSNITZ_BIP = "eos.chueh_prausnitz_bip"
_KATZ_FIROOZABADI_BIP = "eos.katz_firoozabadi_bip"
_SRK_PENELOUX_SHIFT = "eos.srk_peneloux_shift"
_HEAT_OF_VAPORIZATION = "eos.heat_of_vaporization"
_LIQUID_HEAT_CAPACITY = "eos.liquid_heat_capacity"
_SRK_KAPPA = "eos.srk_kappa"
_TBP_FRACTION_PROPERTIES = "eos.tbp_fraction_properties"
_SCHWARTZENTRUBER_ALPHA = "eos.schwartzentruber_alpha"
_SOREIDE_WHITSON_ALPHA = "eos.soreide_whitson_alpha"
_SRK_ALPHA_AB = "eos.srk_alpha_ab"
_SRK_Z_FACTOR = "eos.srk_z_factor"
_SRK_DEPARTURE = "eos.srk_departure"
_BUKACEK_WATER_DEW_POINT = "eos.bukacek_water_dew_point"
_BUKACEK_WATER_IN_GAS = "eos.bukacek_water_in_gas"
_CPA_WATER_CALORIC_ALPHA = "eos.cpa_water_caloric_alpha"
_GERG_WATER_ALPHA = "eos.gerg_water_alpha"
_RK_ALPHA_AB = "eos.rk_alpha_ab"
_RK_DEPARTURE = "eos.rk_departure"
_PR78_KAPPA = "eos.pr78_kappa"
_TWU_KAPPA = "eos.twu_kappa"
_TWUCOON_ALPHA = "eos.twucoon_alpha"
_TWUCOON_PARAM_ALPHA = "eos.twucoon_param_alpha"
_TWUCOON_STATOIL_ALPHA = "eos.twucoon_statoil_alpha"
_TYN_CALUS_DIFFUSIVITY = "eos.tyn_calus_diffusivity"
_NITRIC_SULFURIC_ACID_VAPOR_PRESSURE = "eos.nitric_sulfuric_acid_vapor_pressure"
_UMRPR_ALPHA = "eos.umrpr_alpha"
_WILKE_CHANG_DIFFUSIVITY = "eos.wilke_chang_diffusivity"
_CHAPMAN_ENSKOG_DIFFUSIVITY = "eos.chapman_enskog_diffusivity"
_FULLER_SCHETTLER_GIDDINGS_DIFFUSIVITY = "eos.fuller_schettler_giddings_diffusivity"
_IAPWS_SATURATION_PRESSURE = "eos.iapws_saturation_pressure"
_HUMID_AIR_SATURATION_PRESSURE = "eos.humid_air_saturation_pressure"
_HUMID_AIR_HUMIDITY_RATIO = "eos.humid_air_humidity_ratio"
_HUMID_AIR_RELATIVE_HUMIDITY = "eos.humid_air_relative_humidity"
_HUMID_AIR_DEW_POINT = "eos.humid_air_dew_point"
_HUMID_AIR_ENTHALPY = "eos.humid_air_enthalpy"
_HUMID_AIR_SATURATED_HEAT_CAPACITY = "eos.humid_air_saturated_heat_capacity"
_HYDRIDE_DESORPTION_GIBBS_ENERGY = "eos.hydride_desorption_gibbs_energy"
_HYDRIDE_EQUILIBRIUM_FUGACITY = "eos.hydride_equilibrium_fugacity"
_HYDRIDE_EQUILIBRIUM_TEMPERATURE = "eos.hydride_equilibrium_temperature"
_HYDRIDE_GRAVIMETRIC_CAPACITY = "eos.hydride_gravimetric_capacity"
_HYDRIDE_VOLUMETRIC_CAPACITY = "eos.hydride_volumetric_capacity"
_SULFUR_ALLOTROPE_DISTRIBUTION = "eos.sulfur_allotrope_distribution"
_SULFUR_VAPOR_PRESSURE = "eos.sulfur_vapor_pressure"
_SULFUR_DEW_POINT = "eos.sulfur_dew_point"
_SULFUR_S8_HEAT_CAPACITY = "eos.sulfur_s8_heat_capacity"


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrKappaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_kappa`."""

    #: The Peng-Robinson alpha-function coefficient per element. Dimensionless.
    kappa: array[float]


def _build(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrKappaBatch:
    return PrKappaBatch(warnings=warnings, units=units, kappa=columns["kappa"])  # type: ignore[arg-type]


def pr_kappa(*, omega: Sequence[float]) -> PrKappaBatch:
    """The Peng-Robinson alpha-function coefficient, over an array of acentric factors.

    ``omega`` is dimensionless, so these are the same numbers the scalar API takes
    and there is no unit to be wrong about.

    A negative ``kappa`` is not an error and does not raise: an element whose
    acentric factor is below about -0.2334 produces a negative coefficient and
    carries an ``OUT_OF_VALID_RANGE`` warning in its own warning tuple, exactly as
    the scalar call does. Batch does not change the warning policy - see
    :func:`azoth.eos.pr_kappa` for the calculation itself.
    """
    result: PrKappaBatch = run(
        _PR_KAPPA,
        {"omega": sequence(omega, "omega")},
        _build,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class BeggsBrillSegmentBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.beggs_brill_segment`."""

    #: The Beggs-and-Brill flow regime per element.
    regime: tuple[BeggsBrillRegime, ...]
    #: The liquid holdup after the inclination correction. Dimensionless.
    liquid_holdup: array[float]
    #: The gas superficial velocity per element.
    superficial_gas_velocity: array[float]
    #: The liquid superficial velocity per element.
    superficial_liquid_velocity: array[float]
    #: Their sum per element.
    superficial_mixture_velocity: array[float]
    #: The volume-weighted no-slip mixture density per element.
    no_slip_density: array[float]
    #: The volume-weighted no-slip mixture viscosity per element.
    no_slip_viscosity: array[float]
    #: The no-slip Reynolds number per element. Dimensionless.
    reynolds: array[float]
    #: The single-phase Darcy friction factor per element. Dimensionless.
    friction_factor: array[float]
    #: ``f exp(S)`` per element. Dimensionless.
    two_phase_friction_factor: array[float]
    #: The elevation term over the segment per element.
    hydrostatic_drop: array[float]
    #: The friction term over the segment per element.
    friction_drop: array[float]
    #: Their sum per element.
    total_drop: array[float]


def _beggs_regimes(labels: Sequence[str]) -> tuple[BeggsBrillRegime, ...]:
    """The regime column's labels, as the enum the scalar result carries."""
    return tuple(BeggsBrillRegime(label) for label in labels)


def _build_beggs_brill(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> BeggsBrillSegmentBatch:
    return BeggsBrillSegmentBatch(
        warnings=warnings,
        units=units,
        regime=_beggs_regimes(columns["regime"]),  # type: ignore[arg-type]
        liquid_holdup=columns["liquid_holdup"],  # type: ignore[arg-type]
        superficial_gas_velocity=columns["superficial_gas_velocity"],  # type: ignore[arg-type]
        superficial_liquid_velocity=columns["superficial_liquid_velocity"],  # type: ignore[arg-type]
        superficial_mixture_velocity=columns["superficial_mixture_velocity"],  # type: ignore[arg-type]
        no_slip_density=columns["no_slip_density"],  # type: ignore[arg-type]
        no_slip_viscosity=columns["no_slip_viscosity"],  # type: ignore[arg-type]
        reynolds=columns["reynolds"],  # type: ignore[arg-type]
        friction_factor=columns["friction_factor"],  # type: ignore[arg-type]
        two_phase_friction_factor=columns["two_phase_friction_factor"],  # type: ignore[arg-type]
        hydrostatic_drop=columns["hydrostatic_drop"],  # type: ignore[arg-type]
        friction_drop=columns["friction_drop"],  # type: ignore[arg-type]
        total_drop=columns["total_drop"],  # type: ignore[arg-type]
    )


def beggs_brill_segment(
    *,
    gas_flow: Sequence[float],
    liquid_flow: Sequence[float],
    gas_density: Sequence[float],
    liquid_density: Sequence[float],
    gas_viscosity: Sequence[float],
    liquid_viscosity: Sequence[float],
    temperature: Sequence[float],
    pressure: Sequence[float],
    diameter: Sequence[float],
    length: Sequence[float],
    elevation: Sequence[float],
    roughness: Sequence[float],
) -> BeggsBrillSegmentBatch:
    """One Beggs-and-Brill pipe segment, over arrays.

    Inputs in the spec's canonical units (m**3/s, kg/m**3, Pa*s, K, Pa, m). See
    :func:`azoth.eos.beggs_brill_segment` for the correlation itself.
    """
    result: BeggsBrillSegmentBatch = run(
        _BEGGS_BRILL_SEGMENT,
        {
            name: sequence(values, name)
            for name, values in {
                "gas_flow": gas_flow,
                "liquid_flow": liquid_flow,
                "gas_density": gas_density,
                "liquid_density": liquid_density,
                "gas_viscosity": gas_viscosity,
                "liquid_viscosity": liquid_viscosity,
                "temperature": temperature,
                "pressure": pressure,
                "diameter": diameter,
                "length": length,
                "elevation": elevation,
                "roughness": roughness,
            }.items()
        },
        _build_beggs_brill,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class DeWaardMilliamsCorrosionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.de_waard_milliams_corrosion`."""

    #: The uncorrected de Waard-Milliams rate per element.
    baseline_rate: array[float]
    #: The de Waard-Lotz pH factor per element. Dimensionless.
    ph_correction_factor: array[float]
    #: The protective-scale factor per element. Dimensionless.
    scale_correction_factor: array[float]
    #: The glycol factor per element. Dimensionless.
    glycol_correction_factor: array[float]
    #: The mass-transfer factor per element. Dimensionless.
    flow_correction_factor: array[float]
    #: One minus the clamped inhibitor efficiency per element. Dimensionless.
    inhibitor_factor: array[float]
    #: The corrected rate per element.
    corrected_rate: array[float]
    #: The elemental-sulfur contribution per element.
    sulfur_rate: array[float]
    #: The H2S/FeS contribution per element.
    fes_rate: array[float]
    #: The corrected rate less the sulfur contribution per element.
    co2_corrected_rate: array[float]
    #: The corrected rate plus the FeS contribution per element.
    total_corrosion_rate: array[float]
    #: The FeCO3 saturation index per element. Dimensionless.
    feco3_saturation_index: array[float]
    #: Whether the FeCO3 index exceeds one, as ``1.0`` or ``0.0``.
    feco3_scale_forming: array[float]
    #: NACE MR0175 sour service, as ``1.0`` or ``0.0``.
    is_sour_service: array[float]
    #: The NORSOK M-001 severity band per element.
    corrosion_severity: tuple[CorrosionSeverity, ...]
    #: The FeS morphology per element.
    fes_morphology: tuple[FeSMorphology, ...]
    #: The corrected rate times the design life per element.
    corrosion_allowance: array[float]


def _corrosion_severities(labels: Sequence[str]) -> tuple[CorrosionSeverity, ...]:
    """The severity column's labels, as the enum the scalar result carries."""
    return tuple(CorrosionSeverity(label) for label in labels)


def _corrosion_morphologies(labels: Sequence[str]) -> tuple[FeSMorphology, ...]:
    """The morphology column's labels, as the enum the scalar result carries."""
    return tuple(FeSMorphology(label) for label in labels)


def _build_de_waard(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> DeWaardMilliamsCorrosionBatch:
    return DeWaardMilliamsCorrosionBatch(
        warnings=warnings,
        units=units,
        baseline_rate=columns["baseline_rate"],  # type: ignore[arg-type]
        ph_correction_factor=columns["ph_correction_factor"],  # type: ignore[arg-type]
        scale_correction_factor=columns["scale_correction_factor"],  # type: ignore[arg-type]
        glycol_correction_factor=columns["glycol_correction_factor"],  # type: ignore[arg-type]
        flow_correction_factor=columns["flow_correction_factor"],  # type: ignore[arg-type]
        inhibitor_factor=columns["inhibitor_factor"],  # type: ignore[arg-type]
        corrected_rate=columns["corrected_rate"],  # type: ignore[arg-type]
        sulfur_rate=columns["sulfur_rate"],  # type: ignore[arg-type]
        fes_rate=columns["fes_rate"],  # type: ignore[arg-type]
        co2_corrected_rate=columns["co2_corrected_rate"],  # type: ignore[arg-type]
        total_corrosion_rate=columns["total_corrosion_rate"],  # type: ignore[arg-type]
        feco3_saturation_index=columns["feco3_saturation_index"],  # type: ignore[arg-type]
        feco3_scale_forming=columns["feco3_scale_forming"],  # type: ignore[arg-type]
        is_sour_service=columns["is_sour_service"],  # type: ignore[arg-type]
        corrosion_severity=_corrosion_severities(columns["corrosion_severity"]),  # type: ignore[arg-type]
        fes_morphology=_corrosion_morphologies(columns["fes_morphology"]),  # type: ignore[arg-type]
        corrosion_allowance=columns["corrosion_allowance"],  # type: ignore[arg-type]
    )


def de_waard_milliams_corrosion(
    *,
    temperature: Sequence[float],
    co2_partial_pressure: Sequence[float],
    ph: Sequence[float],
    h2s_partial_pressure: Sequence[float],
    flow_velocity: Sequence[float],
    inhibitor_efficiency: Sequence[float],
    glycol_fraction: Sequence[float],
    sulfur_deposition_rate: Sequence[float],
    design_life: Sequence[float],
) -> DeWaardMilliamsCorrosionBatch:
    """The de Waard-Milliams corrosion rate and its corrections, over arrays.

    Inputs in the spec's canonical units (K, Pa, m/s, kg/(m**2*s), s). See
    :func:`azoth.eos.de_waard_milliams_corrosion` for the calculation itself.
    """
    result: DeWaardMilliamsCorrosionBatch = run(
        "eos.de_waard_milliams_corrosion",
        {
            name: sequence(values, name)
            for name, values in {
                "temperature": temperature,
                "co2_partial_pressure": co2_partial_pressure,
                "ph": ph,
                "h2s_partial_pressure": h2s_partial_pressure,
                "flow_velocity": flow_velocity,
                "inhibitor_efficiency": inhibitor_efficiency,
                "glycol_fraction": glycol_fraction,
                "sulfur_deposition_rate": sulfur_deposition_rate,
                "design_life": design_life,
            }.items()
        },
        _build_de_waard,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ElectrolyteScaleCalculatorBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.electrolyte_scale_calculator`."""

    #: `0.5 sum(m_i z_i^2)` over the eleven ions, per element.
    ionic_strength: array[float]
    #: The temperature-adjusted Debye-Huckel A per element. Dimensionless.
    debye_hueckel_a: array[float]
    #: The Davies coefficient for a divalent ion per element. Dimensionless.
    divalent_activity_coefficient: array[float]
    #: The Davies coefficient for a monovalent ion per element. Dimensionless.
    monovalent_activity_coefficient: array[float]
    #: Calcite's activity-corrected saturation index per element. Dimensionless.
    si_caco3: array[float]
    #: Barite's activity-corrected saturation index per element. Dimensionless.
    si_baso4: array[float]
    #: Gypsum's activity-corrected saturation index per element. Dimensionless.
    si_caso4: array[float]
    #: Celestite's activity-corrected saturation index per element. Dimensionless.
    si_srso4: array[float]
    #: Brucite's activity-corrected saturation index per element. Dimensionless.
    si_brucite: array[float]
    #: `10^(pH - pKw)` per element. Dimensionless.
    hydroxide_activity: array[float]


def _build_electrolyte_scale(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ElectrolyteScaleCalculatorBatch:
    return ElectrolyteScaleCalculatorBatch(
        warnings=warnings,
        units=units,
        ionic_strength=columns["ionic_strength"],  # type: ignore[arg-type]
        debye_hueckel_a=columns["debye_hueckel_a"],  # type: ignore[arg-type]
        divalent_activity_coefficient=columns["divalent_activity_coefficient"],  # type: ignore[arg-type]
        monovalent_activity_coefficient=columns["monovalent_activity_coefficient"],  # type: ignore[arg-type]
        si_caco3=columns["si_caco3"],  # type: ignore[arg-type]
        si_baso4=columns["si_baso4"],  # type: ignore[arg-type]
        si_caso4=columns["si_caso4"],  # type: ignore[arg-type]
        si_srso4=columns["si_srso4"],  # type: ignore[arg-type]
        si_brucite=columns["si_brucite"],  # type: ignore[arg-type]
        hydroxide_activity=columns["hydroxide_activity"],  # type: ignore[arg-type]
    )


def electrolyte_scale_calculator(
    *,
    calcium: Sequence[float],
    barium: Sequence[float],
    strontium: Sequence[float],
    magnesium: Sequence[float],
    sodium: Sequence[float],
    potassium: Sequence[float],
    iron: Sequence[float],
    chloride: Sequence[float],
    sulphate: Sequence[float],
    bicarbonate: Sequence[float],
    carbonate: Sequence[float],
    temperature: Sequence[float],
    pressure: Sequence[float],
    ph: Sequence[float],
) -> ElectrolyteScaleCalculatorBatch:
    """The Davies ion activities and five mineral saturation indices, over arrays.

    Inputs in the spec's canonical units (kg/m**3, K, Pa). See
    :func:`azoth.eos.electrolyte_scale_calculator` for the calculation itself.
    """
    result: ElectrolyteScaleCalculatorBatch = run(
        "eos.electrolyte_scale_calculator",
        {
            name: sequence(values, name)
            for name, values in {
                "calcium": calcium,
                "barium": barium,
                "strontium": strontium,
                "magnesium": magnesium,
                "sodium": sodium,
                "potassium": potassium,
                "iron": iron,
                "chloride": chloride,
                "sulphate": sulphate,
                "bicarbonate": bicarbonate,
                "carbonate": carbonate,
                "temperature": temperature,
                "pressure": pressure,
                "ph": ph,
            }.items()
        },
        _build_electrolyte_scale,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ScaleKineticsBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.scale_kinetics`."""

    #: `S = 10^SI` per element. Dimensionless.
    supersaturation_ratio: array[float]
    #: The nucleation induction time per element.
    induction_time: array[float]
    #: The surface-reaction growth rate per element.
    surface_limited_growth: array[float]
    #: The mass-transport growth rate per element.
    transport_limited_growth: array[float]
    #: The rate-controlling growth rate per element.
    effective_growth_rate: array[float]
    #: The rate-controlling mechanism per element.
    limiting_regime: tuple[str, ...]


def _build_scale_kinetics(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ScaleKineticsBatch:
    return ScaleKineticsBatch(
        warnings=warnings,
        units=units,
        supersaturation_ratio=columns["supersaturation_ratio"],  # type: ignore[arg-type]
        induction_time=columns["induction_time"],  # type: ignore[arg-type]
        surface_limited_growth=columns["surface_limited_growth"],  # type: ignore[arg-type]
        transport_limited_growth=columns["transport_limited_growth"],  # type: ignore[arg-type]
        effective_growth_rate=columns["effective_growth_rate"],  # type: ignore[arg-type]
        limiting_regime=columns["limiting_regime"],  # type: ignore[arg-type]
    )


def scale_kinetics(
    *,
    saturation_index: Sequence[float],
    nucleation_constant: Sequence[float],
    nucleation_shape_factor: Sequence[float],
    surface_rate_constant: Sequence[float],
    surface_reaction_order: Sequence[float],
    mass_transfer_coefficient: Sequence[float],
    bulk_concentration: Sequence[float],
    equilibrium_concentration: Sequence[float],
) -> ScaleKineticsBatch:
    """Scale nucleation and growth kinetics, over arrays.

    Inputs in the spec's canonical units (s, m/s, mol/m**3). See
    :func:`azoth.eos.scale_kinetics` for the calculation itself.
    """
    result: ScaleKineticsBatch = run(
        "eos.scale_kinetics",
        {
            name: sequence(values, name)
            for name, values in {
                "saturation_index": saturation_index,
                "nucleation_constant": nucleation_constant,
                "nucleation_shape_factor": nucleation_shape_factor,
                "surface_rate_constant": surface_rate_constant,
                "surface_reaction_order": surface_reaction_order,
                "mass_transfer_coefficient": mass_transfer_coefficient,
                "bulk_concentration": bulk_concentration,
                "equilibrium_concentration": equilibrium_concentration,
            }.items()
        },
        _build_scale_kinetics,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class IapwsSaturationPressureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.iapws_saturation_pressure`."""

    #: The saturation pressure of water per element.
    p_sat: array[float]


def _build_saturation(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> IapwsSaturationPressureBatch:
    return IapwsSaturationPressureBatch(
        warnings=warnings,
        units=units,
        p_sat=columns["p_sat"],  # type: ignore[arg-type]
    )


def iapws_saturation_pressure(*, T: Sequence[float]) -> IapwsSaturationPressureBatch:
    """The saturation pressure of water, over an array of temperatures.

    An element outside the Region 4 curve's ``[273.15, 647.096)`` K **raises**, because the
    spec declares both ends ``error`` - there the question is a different one rather than a
    bad number. See :func:`azoth.eos.iapws_saturation_pressure` for the calculation itself.
    """
    result: IapwsSaturationPressureBatch = run(
        _IAPWS_SATURATION_PRESSURE,
        {"T": sequence(T, "T")},
        _build_saturation,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class NitricSulfuricAcidVaporPressureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.nitric_sulfuric_acid_vapor_pressure`."""

    #: The pure-component vapour pressure of water per element.
    p_water: array[float]
    #: The pure-component vapour pressure of nitric acid per element.
    p_nitric_acid: array[float]
    #: The pure-component vapour pressure of sulfuric acid per element.
    p_sulfuric_acid: array[float]


def _build_acid(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> NitricSulfuricAcidVaporPressureBatch:
    return NitricSulfuricAcidVaporPressureBatch(
        warnings=warnings,
        units=units,
        p_water=columns["p_water"],  # type: ignore[arg-type]
        p_nitric_acid=columns["p_nitric_acid"],  # type: ignore[arg-type]
        p_sulfuric_acid=columns["p_sulfuric_acid"],  # type: ignore[arg-type]
    )


def nitric_sulfuric_acid_vapor_pressure(
    *, T: Sequence[float]
) -> NitricSulfuricAcidVaporPressureBatch:
    """The acid-system pure-component vapour pressures, over an array of temperatures.

    Outside the stated 190-298 K an element carries ``OUT_OF_VALID_RANGE`` in its own
    warning tuple rather than raising, exactly as the scalar call does - the arithmetic
    is defined there. An element at or below the nitric-acid form's 43 K pole does raise,
    because there it is a pole rather than a pressure.

    See :func:`azoth.eos.nitric_sulfuric_acid_vapor_pressure` for the calculation itself.
    """
    result: NitricSulfuricAcidVaporPressureBatch = run(
        _NITRIC_SULFURIC_ACID_VAPOR_PRESSURE,
        {"T": sequence(T, "T")},
        _build_acid,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class MatcopAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.matcop_alpha`."""

    #: The Mathias-Copeman alpha function per element. Dimensionless.
    alpha: array[float]


def _build_matcop(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> MatcopAlphaBatch:
    return MatcopAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def matcop_alpha(
    *, mc1: Sequence[float], mc2: Sequence[float], mc3: Sequence[float], Tr: Sequence[float]
) -> MatcopAlphaBatch:
    """The Mathias-Copeman alpha function, over arrays."""
    result: MatcopAlphaBatch = run(
        _MATCOP_ALPHA,
        {
            "mc1": sequence(mc1, "mc1"),
            "mc2": sequence(mc2, "mc2"),
            "mc3": sequence(mc3, "mc3"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_matcop,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class MatcopPrAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.matcop_pr_alpha`."""

    #: The Mathias-Copeman alpha function per element. Dimensionless.
    alpha: array[float]


def _build_matcop_pr(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> MatcopPrAlphaBatch:
    return MatcopPrAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def matcop_pr_alpha(
    *,
    omega: Sequence[float],
    mc1: Sequence[float],
    mc2: Sequence[float],
    mc3: Sequence[float],
    Tr: Sequence[float],
) -> MatcopPrAlphaBatch:
    """The Mathias-Copeman alpha with a Peng-Robinson fallback, over arrays."""
    result: MatcopPrAlphaBatch = run(
        _MATCOP_PR_ALPHA,
        {
            "omega": sequence(omega, "omega"),
            "mc1": sequence(mc1, "mc1"),
            "mc2": sequence(mc2, "mc2"),
            "mc3": sequence(mc3, "mc3"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_matcop_pr,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class MatcopPrumrAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.matcop_prumr_alpha`."""

    #: The Mathias-Copeman alpha function per element. Dimensionless.
    alpha: array[float]


def _build_matcop_prumr(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> MatcopPrumrAlphaBatch:
    return MatcopPrumrAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def matcop_prumr_alpha(
    *,
    omega: Sequence[float],
    mc1: Sequence[float],
    mc2: Sequence[float],
    mc3: Sequence[float],
    Tr: Sequence[float],
) -> MatcopPrumrAlphaBatch:
    """The Mathias-Copeman alpha with the UMR-PR fallback, over arrays."""
    result: MatcopPrumrAlphaBatch = run(
        _MATCOP_PRUMR_ALPHA,
        {
            "omega": sequence(omega, "omega"),
            "mc1": sequence(mc1, "mc1"),
            "mc2": sequence(mc2, "mc2"),
            "mc3": sequence(mc3, "mc3"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_matcop_prumr,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class MatcopPrumrNewAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.matcop_prumr_new_alpha`."""

    #: The five-parameter Mathias-Copeman alpha function per element. Dimensionless.
    alpha: array[float]


def _build_matcop_prumr_new(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> MatcopPrumrNewAlphaBatch:
    return MatcopPrumrNewAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def matcop_prumr_new_alpha(
    *,
    omega: Sequence[float],
    mc1: Sequence[float],
    mc2: Sequence[float],
    mc3: Sequence[float],
    mc4: Sequence[float],
    mc5: Sequence[float],
    Tr: Sequence[float],
) -> MatcopPrumrNewAlphaBatch:
    """The five-parameter Mathias-Copeman alpha, UMR-PR new variant, over arrays."""
    result: MatcopPrumrNewAlphaBatch = run(
        _MATCOP_PRUMR_NEW_ALPHA,
        {
            "omega": sequence(omega, "omega"),
            "mc1": sequence(mc1, "mc1"),
            "mc2": sequence(mc2, "mc2"),
            "mc3": sequence(mc3, "mc3"),
            "mc4": sequence(mc4, "mc4"),
            "mc5": sequence(mc5, "mc5"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_matcop_prumr_new,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Matcop5PrumrAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.matcop5_prumr_alpha`."""

    #: The five-parameter Mathias-Copeman alpha function per element. Dimensionless.
    alpha: array[float]


def _build_matcop5_prumr(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Matcop5PrumrAlphaBatch:
    return Matcop5PrumrAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def matcop5_prumr_alpha(
    *,
    omega: Sequence[float],
    mc1: Sequence[float],
    mc2: Sequence[float],
    mc3: Sequence[float],
    mc4: Sequence[float],
    mc5: Sequence[float],
    Tr: Sequence[float],
) -> Matcop5PrumrAlphaBatch:
    """The five-parameter Mathias-Copeman alpha function, over arrays."""
    result: Matcop5PrumrAlphaBatch = run(
        _MATCOP5_PRUMR_ALPHA,
        {
            "omega": sequence(omega, "omega"),
            "mc1": sequence(mc1, "mc1"),
            "mc2": sequence(mc2, "mc2"),
            "mc3": sequence(mc3, "mc3"),
            "mc4": sequence(mc4, "mc4"),
            "mc5": sequence(mc5, "mc5"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_matcop5_prumr,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class MollerupAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.mollerup_alpha`."""

    #: The Mollerup alpha function per element. Dimensionless.
    alpha: array[float]


def _build_mollerup(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> MollerupAlphaBatch:
    return MollerupAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def mollerup_alpha(
    *, p1: Sequence[float], p2: Sequence[float], p3: Sequence[float], Tr: Sequence[float]
) -> MollerupAlphaBatch:
    """The Mollerup alpha function, over arrays."""
    result: MollerupAlphaBatch = run(
        _MOLLERUP_ALPHA,
        {
            "p1": sequence(p1, "p1"),
            "p2": sequence(p2, "p2"),
            "p3": sequence(p3, "p3"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_mollerup,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrDaneshAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_danesh_alpha`."""

    #: The Danesh alpha function per element. Dimensionless.
    alpha: array[float]


def _build_danesh(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrDaneshAlphaBatch:
    return PrDaneshAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def pr_danesh_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> PrDaneshAlphaBatch:
    """The Danesh alpha function, over arrays."""
    result: PrDaneshAlphaBatch = run(
        _PR_DANESH_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_danesh,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrDelft1998AlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_delft1998_alpha`."""

    #: The Peng-Robinson alpha, Delft (1998), per element. Dimensionless.
    alpha: array[float]


def _build_delft1998(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrDelft1998AlphaBatch:
    return PrDelft1998AlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def pr_delft1998_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> PrDelft1998AlphaBatch:
    """The Peng-Robinson alpha, Delft (1998), over arrays."""
    result: PrDelft1998AlphaBatch = run(
        _PR_DELFT1998_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_delft1998,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrGassem2001AlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_gassem2001_alpha`."""

    #: The Gassem (2001) alpha function per element. Dimensionless.
    alpha: array[float]


def _build_gassem(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrGassem2001AlphaBatch:
    return PrGassem2001AlphaBatch(
        warnings=warnings,
        units=units,
        alpha=columns["alpha"],  # type: ignore[arg-type]
    )


def pr_gassem2001_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> PrGassem2001AlphaBatch:
    """The Gassem (2001) alpha function, over arrays."""
    result: PrGassem2001AlphaBatch = run(
        _PR_GASSEM2001_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_gassem,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrLeeKeslerAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_lee_kesler_alpha`."""

    #: The Peng-Robinson alpha with a Soave-form m-factor, per element. Dimensionless.
    alpha: array[float]


def _build_lee_kesler(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrLeeKeslerAlphaBatch:
    return PrLeeKeslerAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def pr_lee_kesler_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> PrLeeKeslerAlphaBatch:
    """The Peng-Robinson alpha with a Soave-form m-factor, over arrays."""
    result: PrLeeKeslerAlphaBatch = run(
        _PR_LEE_KESLER_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_lee_kesler,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrAlphaAbBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_alpha_ab`."""

    #: The alpha function per element. Dimensionless.
    alpha: array[float]
    #: The cubic's ``A`` per element. Dimensionless.
    a_reduced: array[float]
    #: The cubic's ``B`` per element. Dimensionless.
    b_reduced: array[float]


def _build_alpha_ab(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrAlphaAbBatch:
    return PrAlphaAbBatch(
        warnings=warnings,
        units=units,
        alpha=columns["alpha"],  # type: ignore[arg-type]
        a_reduced=columns["a_reduced"],  # type: ignore[arg-type]
        b_reduced=columns["b_reduced"],  # type: ignore[arg-type]
    )


def pr_alpha_ab(
    *,
    kappa: Sequence[float],
    Tr: Sequence[float],
    Pr: Sequence[float],
) -> PrAlphaAbBatch:
    """The alpha function and reduced parameters, over arrays.

    All six quantities are dimensionless, so ``Tr`` and ``Pr`` here are the bare
    reduced values - not temperatures or pressures in any unit. See
    :func:`azoth.eos.pr_alpha_ab` for the calculation itself.
    """
    result: PrAlphaAbBatch = run(
        _PR_ALPHA_AB,
        {
            "kappa": sequence(kappa, "kappa"),
            "Tr": sequence(Tr, "Tr"),
            "Pr": sequence(Pr, "Pr"),
        },
        _build_alpha_ab,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrZFactorBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_z_factor`."""

    #: Smallest admissible root per element. Dimensionless.
    z_min: array[float]
    #: Largest admissible root per element. Dimensionless.
    z_max: array[float]
    #: How many admissible roots each element had. A label column: an enum has no
    #: numeric form, and an index into a table would make a caller look the mapping
    #: up to read a value - the same arrangement `reynolds_number`'s regime uses.
    root_structure: tuple[RootStructure | None, ...]
    #: Newton steps the polish took per element.
    iterations: array[float]
    #: Whether each element's polish met its tolerance, as ``1.0`` or ``0.0``.
    converged: array[float]
    #: Final change between iterates per element.
    residual: array[float]


def _build_z_factor(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrZFactorBatch:
    return PrZFactorBatch(
        warnings=warnings,
        units=units,
        z_min=columns["z_min"],  # type: ignore[arg-type]
        z_max=columns["z_max"],  # type: ignore[arg-type]
        root_structure=_structures(columns["root_structure"]),  # type: ignore[arg-type]
        iterations=columns["iterations"],  # type: ignore[arg-type]
        converged=columns["converged"],  # type: ignore[arg-type]
        residual=columns["residual"],  # type: ignore[arg-type]
    )


def _structures(
    labels: Sequence[str | None],
) -> tuple[RootStructure | None, ...]:
    """Rebuild the enum from the label column, `None` where the value was absent."""
    return tuple(None if label is None else RootStructure(label) for label in labels)


def pr_z_factor(*, a_reduced: Sequence[float], b_reduced: Sequence[float]) -> PrZFactorBatch:
    """The Peng-Robinson compressibility factor, over arrays.

    Both arguments are the cubic's dimensionless parameters, so there is no unit to
    be wrong about. The solver report travels with the answer, as it does in the
    scalar API, because the roots are what the polish produced and without
    ``converged`` a caller cannot tell a solution from a failure to converge.

    See :func:`azoth.eos.pr_z_factor` for the calculation itself.
    """
    result: PrZFactorBatch = run(
        _PR_Z_FACTOR,
        {
            "a_reduced": sequence(a_reduced, "a_reduced"),
            "b_reduced": sequence(b_reduced, "b_reduced"),
        },
        _build_z_factor,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrDepartureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_departure`."""

    #: Logarithm of the fugacity coefficient per element. Dimensionless.
    ln_phi: array[float]
    #: Departure enthalpy over ``R*T`` per element. Dimensionless.
    h_dep_rt: array[float]
    #: Departure entropy over ``R`` per element. Dimensionless.
    s_dep_r: array[float]
    #: Departure heat capacity over ``R`` per element. Dimensionless.
    cp_dep_r: array[float]


def _build_departure(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrDepartureBatch:
    return PrDepartureBatch(
        warnings=warnings,
        units=units,
        ln_phi=columns["ln_phi"],  # type: ignore[arg-type]
        h_dep_rt=columns["h_dep_rt"],  # type: ignore[arg-type]
        s_dep_r=columns["s_dep_r"],  # type: ignore[arg-type]
        cp_dep_r=columns["cp_dep_r"],  # type: ignore[arg-type]
    )


def pr_departure(
    *,
    a_reduced: Sequence[float],
    b_reduced: Sequence[float],
    z: Sequence[float],
    kappa: Sequence[float],
    Tr: Sequence[float],
) -> PrDepartureBatch:
    """The Peng-Robinson fugacity coefficient and departures, over arrays.

    All five arguments are dimensionless, and so are the three outputs - the
    multiplication by ``R`` and ``T`` happens in the model layer. See
    :func:`azoth.eos.pr_departure` for the calculation itself.
    """
    result: PrDepartureBatch = run(
        _PR_DEPARTURE,
        {
            "a_reduced": sequence(a_reduced, "a_reduced"),
            "b_reduced": sequence(b_reduced, "b_reduced"),
            "z": sequence(z, "z"),
            "kappa": sequence(kappa, "kappa"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_departure,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Vdw1fMixBinaryBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.vdw1f_mix_binary`."""

    #: The mixture's attraction parameter per element. Dimensionless.
    a_mix: array[float]
    #: The mixture's repulsion parameter per element. Dimensionless.
    b_mix: array[float]


def _build_vdw1f(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Vdw1fMixBinaryBatch:
    return Vdw1fMixBinaryBatch(
        warnings=warnings,
        units=units,
        a_mix=columns["a_mix"],  # type: ignore[arg-type]
        b_mix=columns["b_mix"],  # type: ignore[arg-type]
    )


def vdw1f_mix_binary(
    *,
    z1: Sequence[float],
    a1: Sequence[float],
    a2: Sequence[float],
    b1: Sequence[float],
    b2: Sequence[float],
    k12: Sequence[float],
) -> Vdw1fMixBinaryBatch:
    """Van der Waals one-fluid mixing, over arrays.

    Six dimensionless arrays in, two out. ``k12`` is the per-pair parameter this
    library ships no values for, so there is nothing to broadcast from. See
    :func:`azoth.eos.vdw1f_mix_binary` for the calculation itself.
    """
    result: Vdw1fMixBinaryBatch = run(
        _VDW1F_MIX_BINARY,
        {
            "z1": sequence(z1, "z1"),
            "a1": sequence(a1, "a1"),
            "a2": sequence(a2, "a2"),
            "b1": sequence(b1, "b1"),
            "b2": sequence(b2, "b2"),
            "k12": sequence(k12, "k12"),
        },
        _build_vdw1f,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class RachfordRiceBinaryBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.rachford_rice_binary`."""

    #: The vapour fraction per element. Dimensionless, and outside ``[0, 1]`` for
    #: elements whose feed is single phase - each of which carries its own warning.
    vapour_fraction: array[float]


def _build_rachford_rice(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> RachfordRiceBinaryBatch:
    return RachfordRiceBinaryBatch(
        warnings=warnings,
        units=units,
        vapour_fraction=columns["vapour_fraction"],  # type: ignore[arg-type]
    )


def rachford_rice_binary(
    *, z1: Sequence[float], K1: Sequence[float], K2: Sequence[float]
) -> RachfordRiceBinaryBatch:
    """The binary Rachford-Rice vapour fraction, over arrays.

    See :func:`azoth.eos.rachford_rice_binary` for the calculation itself, including
    what a ``beta`` outside ``[0, 1]`` means and why it is a warning.
    """
    result: RachfordRiceBinaryBatch = run(
        _RACHFORD_RICE_BINARY,
        {
            "z1": sequence(z1, "z1"),
            "K1": sequence(K1, "K1"),
            "K2": sequence(K2, "K2"),
        },
        _build_rachford_rice,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrMolarVolumeBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_molar_volume`."""

    #: Molar volume per element.
    v: array[float]


def _build_molar_volume(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrMolarVolumeBatch:
    return PrMolarVolumeBatch(warnings=warnings, units=units, v=columns["v"])  # type: ignore[arg-type]


def pr_molar_volume(
    *, z: Sequence[float], T: Sequence[float], P: Sequence[float]
) -> PrMolarVolumeBatch:
    """Molar volume, over arrays.

    Plain numbers in the spec's canonical units - ``T`` in K and ``P`` in Pa - and SI
    base magnitudes out, like every other batch call. See
    :func:`azoth.eos.pr_molar_volume` for the calculation itself.
    """
    result: PrMolarVolumeBatch = run(
        _PR_MOLAR_VOLUME,
        {
            "z": sequence(z, "z"),
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
        },
        _build_molar_volume,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrMassDensityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_mass_density`."""

    #: Mass density per element.
    rho: array[float]


def _build_mass_density(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrMassDensityBatch:
    return PrMassDensityBatch(warnings=warnings, units=units, rho=columns["rho"])  # type: ignore[arg-type]


def pr_mass_density(*, M: Sequence[float], v: Sequence[float]) -> PrMassDensityBatch:
    """Mass density, over arrays.

    ``M`` is in kg/mol in the spec's canonical unit, as the scalar API declares - a
    batch call cannot check it, which is the one thing the batch API gives up and
    and the batch API cannot check it. See :func:`azoth.eos.pr_mass_density`.
    """
    result: PrMassDensityBatch = run(
        _PR_MASS_DENSITY,
        {"M": sequence(M, "M"), "v": sequence(v, "v")},
        _build_mass_density,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ChuehPrausnitzBipBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.chueh_prausnitz_bip`."""

    #: The estimated binary interaction parameter per element. Dimensionless.
    kij: array[float]


def _build_chueh_prausnitz_bip(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ChuehPrausnitzBipBatch:
    return ChuehPrausnitzBipBatch(warnings=warnings, units=units, kij=columns["kij"])  # type: ignore[arg-type]


def chueh_prausnitz_bip(
    *,
    Vc1: Sequence[float],
    Vc2: Sequence[float],
    exponent: Sequence[float] | None = None,
) -> ChuehPrausnitzBipBatch:
    """The Chueh-Prausnitz binary interaction parameter, over arrays.

    ``exponent`` is optional; a sweep that does not carry the column is the source's
    two-argument form, ``3.0``.
    """
    inputs = {
        "Vc1": sequence(Vc1, "Vc1"),
        "Vc2": sequence(Vc2, "Vc2"),
    }
    if exponent is not None:
        inputs["exponent"] = sequence(exponent, "exponent")
    result: ChuehPrausnitzBipBatch = run(
        _CHUEH_PRAUSNITZ_BIP,
        inputs,
        _build_chueh_prausnitz_bip,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class KatzFiroozabadiBipBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.katz_firoozabadi_bip`."""

    #: The estimated methane-heavy interaction parameter per element. Dimensionless.
    kij: array[float]


def _build_katz_firoozabadi_bip(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> KatzFiroozabadiBipBatch:
    return KatzFiroozabadiBipBatch(warnings=warnings, units=units, kij=columns["kij"])  # type: ignore[arg-type]


def katz_firoozabadi_bip(
    *,
    molar_mass: Sequence[float],
    Vc_methane: Sequence[float],
    Vc_heavy: Sequence[float],
) -> KatzFiroozabadiBipBatch:
    """The Katz-Firoozabadi methane-heavy interaction parameter, over arrays."""
    inputs = {
        "molar_mass": sequence(molar_mass, "molar_mass"),
        "Vc_methane": sequence(Vc_methane, "Vc_methane"),
        "Vc_heavy": sequence(Vc_heavy, "Vc_heavy"),
    }
    result: KatzFiroozabadiBipBatch = run(
        _KATZ_FIROOZABADI_BIP,
        inputs,
        _build_katz_firoozabadi_bip,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class PrPenelouxShiftBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr_peneloux_shift`."""

    #: Volume-translation parameter per element, in m**3/mol.
    c: array[float]


def _build_pr_peneloux_shift(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> PrPenelouxShiftBatch:
    return PrPenelouxShiftBatch(warnings=warnings, units=units, c=columns["c"])  # type: ignore[arg-type]


def pr_peneloux_shift(
    *,
    omega: Sequence[float],
    Tc: Sequence[float],
    Pc: Sequence[float],
    z_ra: Sequence[float] | None = None,
) -> PrPenelouxShiftBatch:
    """The Peng-Robinson Peneloux volume-translation parameter, over arrays.

    ``z_ra`` is the Rackett compressibility, and it is **optional**: a sweep that does not
    carry the column sweeps the fallback correlation, which is NeqSim's own reading of a
    zero column rather than a missing value.
    """
    inputs = {
        "omega": sequence(omega, "omega"),
        "Tc": sequence(Tc, "Tc"),
        "Pc": sequence(Pc, "Pc"),
    }
    if z_ra is not None:
        inputs["z_ra"] = sequence(z_ra, "z_ra")
    result: PrPenelouxShiftBatch = run(
        _PR_PENELOUX_SHIFT,
        inputs,
        _build_pr_peneloux_shift,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SrkPenelouxShiftBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.srk_peneloux_shift`."""

    #: Volume-translation parameter per element, in m**3/mol.
    c: array[float]


def _build_srk_peneloux_shift(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SrkPenelouxShiftBatch:
    return SrkPenelouxShiftBatch(warnings=warnings, units=units, c=columns["c"])  # type: ignore[arg-type]


def srk_peneloux_shift(
    *, omega: Sequence[float], Tc: Sequence[float], Pc: Sequence[float]
) -> SrkPenelouxShiftBatch:
    """The Soave-Redlich-Kwong Peneloux volume-translation parameter, over arrays."""
    result: SrkPenelouxShiftBatch = run(
        _SRK_PENELOUX_SHIFT,
        {
            "omega": sequence(omega, "omega"),
            "Tc": sequence(Tc, "Tc"),
            "Pc": sequence(Pc, "Pc"),
        },
        _build_srk_peneloux_shift,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Co2WaterDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.co2_water_diffusivity`."""

    #: Binary diffusion coefficient per element, in m**2/s.
    d: array[float]


def _build_co2_water_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Co2WaterDiffusivityBatch:
    return Co2WaterDiffusivityBatch(warnings=warnings, units=units, d=columns["d"])  # type: ignore[arg-type]


def co2_water_diffusivity(*, T: Sequence[float]) -> Co2WaterDiffusivityBatch:
    """The CO2-in-water binary diffusivity, over arrays."""
    result: Co2WaterDiffusivityBatch = run(
        _CO2_WATER_DIFFUSIVITY,
        {"T": sequence(T, "T")},
        _build_co2_water_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Co2SrkDensityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.co2_srk_density`."""

    #: The stable-root density per element, in kg/m**3.
    density_kg_per_m3: array[float]
    #: The compressibility factor per element. Dimensionless.
    z_factor: array[float]
    #: The shifted molar volume per element, in m**3/mol.
    molar_volume: array[float]


def _build_co2_srk_density(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Co2SrkDensityBatch:
    return Co2SrkDensityBatch(
        warnings=warnings,
        units=units,
        density_kg_per_m3=columns["density_kg_per_m3"],  # type: ignore[arg-type]
        z_factor=columns["z_factor"],  # type: ignore[arg-type]
        molar_volume=columns["molar_volume"],  # type: ignore[arg-type]
    )


def co2_srk_density(*, T: Sequence[float], P: Sequence[float]) -> Co2SrkDensityBatch:
    """Pure CO2's stable SRK density, over arrays."""
    result: Co2SrkDensityBatch = run(
        _CO2_SRK_DENSITY,
        {"T": sequence(T, "T"), "P": sequence(P, "P")},
        _build_co2_srk_density,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Co2NitricAcidKijFromDensityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.co2_nitric_acid_kij_from_density`."""

    #: The fitted interaction parameter per element. Dimensionless.
    kij: array[float]
    #: The density after the fit's clamp per element, in kg/m**3.
    clamped_density: array[float]


def _build_co2_nitric_acid_kij_from_density(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Co2NitricAcidKijFromDensityBatch:
    return Co2NitricAcidKijFromDensityBatch(
        warnings=warnings,
        units=units,
        kij=columns["kij"],  # type: ignore[arg-type]
        clamped_density=columns["clamped_density"],  # type: ignore[arg-type]
    )


def co2_nitric_acid_kij_from_density(
    *, density_kg_per_m3: Sequence[float]
) -> Co2NitricAcidKijFromDensityBatch:
    """The fitted CO2-HNO3 parameter from a density, over arrays."""
    result: Co2NitricAcidKijFromDensityBatch = run(
        _CO2_NITRIC_ACID_KIJ_FROM_DENSITY,
        {"density_kg_per_m3": sequence(density_kg_per_m3, "density_kg_per_m3")},
        _build_co2_nitric_acid_kij_from_density,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Co2SulfuricAcidKijBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.co2_sulfuric_acid_kij`."""

    #: The fitted interaction parameter per element. Dimensionless.
    kij: array[float]


def _build_co2_sulfuric_acid_kij(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Co2SulfuricAcidKijBatch:
    return Co2SulfuricAcidKijBatch(
        warnings=warnings,
        units=units,
        kij=columns["kij"],  # type: ignore[arg-type]
    )


def co2_sulfuric_acid_kij(*, T: Sequence[float]) -> Co2SulfuricAcidKijBatch:
    """The fitted CO2-H2SO4 parameter, over arrays."""
    result: Co2SulfuricAcidKijBatch = run(
        _CO2_SULFURIC_ACID_KIJ,
        {"T": sequence(T, "T")},
        _build_co2_sulfuric_acid_kij,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Co2NitricAcidKijBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.co2_nitric_acid_kij`."""

    #: The fitted interaction parameter per element. Dimensionless.
    kij: array[float]
    #: The pure-CO2 density the fit read per element, in kg/m**3.
    density_kg_per_m3: array[float]


def _build_co2_nitric_acid_kij(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Co2NitricAcidKijBatch:
    return Co2NitricAcidKijBatch(
        warnings=warnings,
        units=units,
        kij=columns["kij"],  # type: ignore[arg-type]
        density_kg_per_m3=columns["density_kg_per_m3"],  # type: ignore[arg-type]
    )


def co2_nitric_acid_kij(*, T: Sequence[float], P: Sequence[float]) -> Co2NitricAcidKijBatch:
    """The fitted CO2-HNO3 parameter at a state, over arrays."""
    result: Co2NitricAcidKijBatch = run(
        _CO2_NITRIC_ACID_KIJ,
        {"T": sequence(T, "T"), "P": sequence(P, "P")},
        _build_co2_nitric_acid_kij,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParachorSurfaceTensionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parachor_surface_tension`."""

    #: Surface tension per element, in N/m.
    sigma: array[float]


def _build_parachor_surface_tension(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParachorSurfaceTensionBatch:
    return ParachorSurfaceTensionBatch(
        warnings=warnings,
        units=units,
        sigma=columns["sigma"],  # type: ignore[arg-type]
    )


def parachor_surface_tension(
    *,
    parachor: Sequence[float],
    rho_l: Sequence[float],
    rho_v: Sequence[float],
    M: Sequence[float],
) -> ParachorSurfaceTensionBatch:
    """The surface tension from the parachor correlation, over arrays."""
    result: ParachorSurfaceTensionBatch = run(
        _PARACHOR_SURFACE_TENSION,
        {
            "parachor": sequence(parachor, "parachor"),
            "rho_l": sequence(rho_l, "rho_l"),
            "rho_v": sequence(rho_v, "rho_v"),
            "M": sequence(M, "M"),
        },
        _build_parachor_surface_tension,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class FirozabadiRamleyInterfaceTensionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.firozabadi_ramley_interface_tension`."""

    #: Interfacial tension per element, in N/m.
    sigma: array[float]


def _build_firozabadi_ramley_interface_tension(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> FirozabadiRamleyInterfaceTensionBatch:
    return FirozabadiRamleyInterfaceTensionBatch(
        warnings=warnings,
        units=units,
        sigma=columns["sigma"],  # type: ignore[arg-type]
    )


def firozabadi_ramley_interface_tension(
    *,
    T: Sequence[float],
    pseudo_critical_temperature: Sequence[float],
    rho_1: Sequence[float],
    rho_2: Sequence[float],
) -> FirozabadiRamleyInterfaceTensionBatch:
    """The Firoozabadi-Ramey interface tension, over arrays."""
    result: FirozabadiRamleyInterfaceTensionBatch = run(
        _FIROZABADI_RAMLEY_INTERFACE_TENSION,
        {
            "T": sequence(T, "T"),
            "pseudo_critical_temperature": sequence(
                pseudo_critical_temperature, "pseudo_critical_temperature"
            ),
            "rho_1": sequence(rho_1, "rho_1"),
            "rho_2": sequence(rho_2, "rho_2"),
        },
        _build_firozabadi_ramley_interface_tension,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ChungConductivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.chung_conductivity`."""

    #: Gas thermal conductivity per element, in W/(m*K).
    k: array[float]


def _build_chung_conductivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ChungConductivityBatch:
    return ChungConductivityBatch(warnings=warnings, units=units, k=columns["k"])  # type: ignore[arg-type]


def chung_conductivity(
    *,
    Cv0: Sequence[float],
    M: Sequence[float],
    omega: Sequence[float],
    Tc: Sequence[float],
    Vc: Sequence[float],
    dipole: Sequence[float],
    kappa: Sequence[float],
    T: Sequence[float],
) -> ChungConductivityBatch:
    """The gas thermal conductivity, over arrays."""
    result: ChungConductivityBatch = run(
        _CHUNG_CONDUCTIVITY,
        {
            "Cv0": sequence(Cv0, "Cv0"),
            "M": sequence(M, "M"),
            "omega": sequence(omega, "omega"),
            "Tc": sequence(Tc, "Tc"),
            "Vc": sequence(Vc, "Vc"),
            "dipole": sequence(dipole, "dipole"),
            "kappa": sequence(kappa, "kappa"),
            "T": sequence(T, "T"),
        },
        _build_chung_conductivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ChungViscosityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.chung_viscosity`."""

    #: Gas dynamic viscosity per element, in Pa*s.
    mu: array[float]


def _build_chung_viscosity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ChungViscosityBatch:
    return ChungViscosityBatch(warnings=warnings, units=units, mu=columns["mu"])  # type: ignore[arg-type]


def chung_viscosity(
    *,
    omega: Sequence[float],
    Tc: Sequence[float],
    Vc: Sequence[float],
    M: Sequence[float],
    dipole: Sequence[float],
    kappa: Sequence[float],
    T: Sequence[float],
    V: Sequence[float],
) -> ChungViscosityBatch:
    """The gas dynamic viscosity, over arrays."""
    result: ChungViscosityBatch = run(
        _CHUNG_VISCOSITY,
        {
            "omega": sequence(omega, "omega"),
            "Tc": sequence(Tc, "Tc"),
            "Vc": sequence(Vc, "Vc"),
            "M": sequence(M, "M"),
            "dipole": sequence(dipole, "dipole"),
            "kappa": sequence(kappa, "kappa"),
            "T": sequence(T, "T"),
            "V": sequence(V, "V"),
        },
        _build_chung_viscosity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class CostaldMolarVolumeBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.costald_molar_volume`."""

    #: Saturated liquid molar volume per element, in m**3/mol.
    v: array[float]


def _build_costald_molar_volume(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> CostaldMolarVolumeBatch:
    return CostaldMolarVolumeBatch(warnings=warnings, units=units, v=columns["v"])  # type: ignore[arg-type]


def costald_molar_volume(
    *,
    omega: Sequence[float],
    Tc: Sequence[float],
    Vc: Sequence[float],
    M: Sequence[float],
    rho_normal: Sequence[float],
    T: Sequence[float],
) -> CostaldMolarVolumeBatch:
    """The saturated liquid molar volume, over arrays."""
    result: CostaldMolarVolumeBatch = run(
        _COSTALD_MOLAR_VOLUME,
        {
            "omega": sequence(omega, "omega"),
            "Tc": sequence(Tc, "Tc"),
            "Vc": sequence(Vc, "Vc"),
            "M": sequence(M, "M"),
            "rho_normal": sequence(rho_normal, "rho_normal"),
            "T": sequence(T, "T"),
        },
        _build_costald_molar_volume,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class RackettMolarVolumeBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.rackett_molar_volume`."""

    #: Saturated liquid molar volume per element, in m**3/mol.
    v: array[float]


def _build_rackett_molar_volume(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> RackettMolarVolumeBatch:
    return RackettMolarVolumeBatch(warnings=warnings, units=units, v=columns["v"])  # type: ignore[arg-type]


def rackett_molar_volume(
    *, omega: Sequence[float], Tc: Sequence[float], Pc: Sequence[float], T: Sequence[float]
) -> RackettMolarVolumeBatch:
    """The saturated liquid molar volume, over arrays."""
    result: RackettMolarVolumeBatch = run(
        _RACKETT_MOLAR_VOLUME,
        {
            "omega": sequence(omega, "omega"),
            "Tc": sequence(Tc, "Tc"),
            "Pc": sequence(Pc, "Pc"),
            "T": sequence(T, "T"),
        },
        _build_rackett_molar_volume,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HeatOfVaporizationBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.heat_of_vaporization`."""

    #: Heat of vaporisation per element, in J/mol.
    hov: array[float]


def _build_heat_of_vaporization(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HeatOfVaporizationBatch:
    return HeatOfVaporizationBatch(warnings=warnings, units=units, hov=columns["hov"])  # type: ignore[arg-type]


def heat_of_vaporization(
    *,
    c0: Sequence[float],
    c1: Sequence[float],
    c2: Sequence[float],
    c3: Sequence[float],
    Tc: Sequence[float],
    T: Sequence[float],
) -> HeatOfVaporizationBatch:
    """The pure-component heat of vaporisation, over arrays."""
    result: HeatOfVaporizationBatch = run(
        _HEAT_OF_VAPORIZATION,
        {
            "c0": sequence(c0, "c0"),
            "c1": sequence(c1, "c1"),
            "c2": sequence(c2, "c2"),
            "c3": sequence(c3, "c3"),
            "Tc": sequence(Tc, "Tc"),
            "T": sequence(T, "T"),
        },
        _build_heat_of_vaporization,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class LiquidHeatCapacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.liquid_heat_capacity`."""

    #: Liquid heat capacity per element, in J/(mol*K).
    cp: array[float]


def _build_liquid_heat_capacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> LiquidHeatCapacityBatch:
    return LiquidHeatCapacityBatch(warnings=warnings, units=units, cp=columns["cp"])  # type: ignore[arg-type]


def liquid_heat_capacity(
    *,
    c0: Sequence[float],
    c1: Sequence[float],
    c2: Sequence[float],
    c3: Sequence[float],
    c4: Sequence[float],
    T: Sequence[float],
) -> LiquidHeatCapacityBatch:
    """The pure-component liquid heat capacity, over arrays."""
    result: LiquidHeatCapacityBatch = run(
        _LIQUID_HEAT_CAPACITY,
        {
            "c0": sequence(c0, "c0"),
            "c1": sequence(c1, "c1"),
            "c2": sequence(c2, "c2"),
            "c3": sequence(c3, "c3"),
            "c4": sequence(c4, "c4"),
            "T": sequence(T, "T"),
        },
        _build_liquid_heat_capacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class IdealGasCpBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.ideal_gas_cp`."""

    #: Ideal-gas heat capacity per element, in J/(mol*K).
    cp: array[float]


def _build_ideal_gas_cp(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> IdealGasCpBatch:
    return IdealGasCpBatch(
        warnings=warnings,
        units=units,
        cp=columns["cp"],  # type: ignore[arg-type]
    )


def ideal_gas_cp(
    *,
    cp_a: Sequence[float],
    cp_b: Sequence[float],
    cp_c: Sequence[float],
    cp_d: Sequence[float],
    cp_e: Sequence[float],
    T: Sequence[float],
) -> IdealGasCpBatch:
    """Ideal-gas heat capacity, over arrays.

    The five coefficients are in J/(mol*K) and one per kelvin per degree; ``T`` is in
    kelvin. ``cp`` comes back in ``J/(mol*K)``, which the result records.

    See :func:`azoth.eos.ideal_gas_cp`.
    """
    result: IdealGasCpBatch = run(
        _IDEAL_GAS_CP,
        {
            "cp_a": sequence(cp_a, "cp_a"),
            "cp_b": sequence(cp_b, "cp_b"),
            "cp_c": sequence(cp_c, "cp_c"),
            "cp_d": sequence(cp_d, "cp_d"),
            "cp_e": sequence(cp_e, "cp_e"),
            "T": sequence(T, "T"),
        },
        _build_ideal_gas_cp,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SrkKappaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.srk_kappa`."""

    #: The Soave-Redlich-Kwong alpha-function coefficient per element. Dimensionless.
    kappa: array[float]


def _build_srk_kappa(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SrkKappaBatch:
    return SrkKappaBatch(warnings=warnings, units=units, kappa=columns["kappa"])  # type: ignore[arg-type]


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TbpFractionPropertiesBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.tbp_fraction_properties`."""

    #: Critical temperature per element, in K.
    tc: array[float]
    #: Critical pressure per element, in Pa.
    pc: array[float]
    #: Normal boiling point per element, in K.
    boiling_temperature: array[float]
    #: Pitzer's acentric factor per element. Dimensionless.
    acentric_factor: array[float]
    #: The ``m`` of the cubic's alpha function per element. Dimensionless.
    attraction_exponent: array[float]


def _build_tbp_fraction_properties(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TbpFractionPropertiesBatch:
    return TbpFractionPropertiesBatch(
        warnings=warnings,
        units=units,
        tc=columns["tc"],  # type: ignore[arg-type]
        pc=columns["pc"],  # type: ignore[arg-type]
        boiling_temperature=columns["boiling_temperature"],  # type: ignore[arg-type]
        acentric_factor=columns["acentric_factor"],  # type: ignore[arg-type]
        attraction_exponent=columns["attraction_exponent"],  # type: ignore[arg-type]
    )


def tbp_fraction_properties(
    *, molar_mass: Sequence[float], density: Sequence[float]
) -> TbpFractionPropertiesBatch:
    """A TBP pseudo-component's properties, over an array.

    See :func:`azoth.eos.tbp_fraction_properties` for the calculation itself.
    """
    result: TbpFractionPropertiesBatch = run(
        _TBP_FRACTION_PROPERTIES,
        {
            "molar_mass": sequence(molar_mass, "molar_mass"),
            "density": sequence(density, "density"),
        },
        _build_tbp_fraction_properties,
    )
    return result


def srk_kappa(*, omega: Sequence[float]) -> SrkKappaBatch:
    """The Soave-Redlich-Kwong alpha-function coefficient, over an array.

    See :func:`azoth.eos.srk_kappa` for the calculation itself.
    """
    result: SrkKappaBatch = run(
        _SRK_KAPPA,
        {"omega": sequence(omega, "omega")},
        _build_srk_kappa,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SchwartzentruberAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.schwartzentruber_alpha`."""

    #: The Schwartzentruber-Renon alpha function per element. Dimensionless.
    alpha: array[float]


def _build_schwartzentruber(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SchwartzentruberAlphaBatch:
    return SchwartzentruberAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def schwartzentruber_alpha(
    *,
    omega: Sequence[float],
    p1: Sequence[float],
    p2: Sequence[float],
    p3: Sequence[float],
    Tr: Sequence[float],
) -> SchwartzentruberAlphaBatch:
    """The Schwartzentruber-Renon alpha function, over arrays."""
    result: SchwartzentruberAlphaBatch = run(
        _SCHWARTZENTRUBER_ALPHA,
        {
            "omega": sequence(omega, "omega"),
            "p1": sequence(p1, "p1"),
            "p2": sequence(p2, "p2"),
            "p3": sequence(p3, "p3"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_schwartzentruber,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SoreideWhitsonAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.soreide_whitson_alpha`."""

    #: The Soreide-Whitson alpha function per element. Dimensionless.
    alpha: array[float]


def _build_soreide_whitson(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SoreideWhitsonAlphaBatch:
    return SoreideWhitsonAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def soreide_whitson_alpha(
    *, salinity: Sequence[float], Tr: Sequence[float]
) -> SoreideWhitsonAlphaBatch:
    """The Soreide-Whitson alpha function, over arrays."""
    result: SoreideWhitsonAlphaBatch = run(
        _SOREIDE_WHITSON_ALPHA,
        {"salinity": sequence(salinity, "salinity"), "Tr": sequence(Tr, "Tr")},
        _build_soreide_whitson,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SrkAlphaAbBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.srk_alpha_ab`."""

    #: The alpha function per element. Dimensionless.
    alpha: array[float]
    #: The cubic's ``A`` per element. Dimensionless.
    a_reduced: array[float]
    #: The cubic's ``B`` per element. Dimensionless.
    b_reduced: array[float]


def _build_srk_alpha_ab(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SrkAlphaAbBatch:
    return SrkAlphaAbBatch(
        warnings=warnings,
        units=units,
        alpha=columns["alpha"],  # type: ignore[arg-type]
        a_reduced=columns["a_reduced"],  # type: ignore[arg-type]
        b_reduced=columns["b_reduced"],  # type: ignore[arg-type]
    )


def srk_alpha_ab(
    *,
    kappa: Sequence[float],
    Tr: Sequence[float],
    Pr: Sequence[float],
) -> SrkAlphaAbBatch:
    """The Soave-Redlich-Kwong alpha function and reduced parameters, over arrays.

    See :func:`azoth.eos.srk_alpha_ab` for the calculation itself.
    """
    result: SrkAlphaAbBatch = run(
        _SRK_ALPHA_AB,
        {
            "kappa": sequence(kappa, "kappa"),
            "Tr": sequence(Tr, "Tr"),
            "Pr": sequence(Pr, "Pr"),
        },
        _build_srk_alpha_ab,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SrkZFactorBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.srk_z_factor`."""

    #: Smallest admissible root per element. Dimensionless.
    z_min: array[float]
    #: Largest admissible root per element. Dimensionless.
    z_max: array[float]
    #: How many admissible roots each element had.
    root_structure: tuple[RootStructure | None, ...]
    #: Newton steps the polish took per element.
    iterations: array[float]
    #: Whether each element's polish met its tolerance, as ``1.0`` or ``0.0``.
    converged: array[float]
    #: Final change between iterates per element.
    residual: array[float]


def _build_srk_z_factor(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SrkZFactorBatch:
    return SrkZFactorBatch(
        warnings=warnings,
        units=units,
        z_min=columns["z_min"],  # type: ignore[arg-type]
        z_max=columns["z_max"],  # type: ignore[arg-type]
        root_structure=_structures(columns["root_structure"]),  # type: ignore[arg-type]
        iterations=columns["iterations"],  # type: ignore[arg-type]
        converged=columns["converged"],  # type: ignore[arg-type]
        residual=columns["residual"],  # type: ignore[arg-type]
    )


def srk_z_factor(*, a_reduced: Sequence[float], b_reduced: Sequence[float]) -> SrkZFactorBatch:
    """The Soave-Redlich-Kwong compressibility factor, over arrays.

    See :func:`azoth.eos.srk_z_factor` for the calculation itself.
    """
    result: SrkZFactorBatch = run(
        _SRK_Z_FACTOR,
        {
            "a_reduced": sequence(a_reduced, "a_reduced"),
            "b_reduced": sequence(b_reduced, "b_reduced"),
        },
        _build_srk_z_factor,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SrkDepartureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.srk_departure`."""

    #: Logarithm of the fugacity coefficient per element. Dimensionless.
    ln_phi: array[float]
    #: Departure enthalpy over ``R*T`` per element. Dimensionless.
    h_dep_rt: array[float]
    #: Departure entropy over ``R`` per element. Dimensionless.
    s_dep_r: array[float]
    #: Departure heat capacity over ``R`` per element. Dimensionless.
    cp_dep_r: array[float]


def _build_srk_departure(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SrkDepartureBatch:
    return SrkDepartureBatch(
        warnings=warnings,
        units=units,
        ln_phi=columns["ln_phi"],  # type: ignore[arg-type]
        h_dep_rt=columns["h_dep_rt"],  # type: ignore[arg-type]
        s_dep_r=columns["s_dep_r"],  # type: ignore[arg-type]
        cp_dep_r=columns["cp_dep_r"],  # type: ignore[arg-type]
    )


def srk_departure(
    *,
    a_reduced: Sequence[float],
    b_reduced: Sequence[float],
    z: Sequence[float],
    kappa: Sequence[float],
    Tr: Sequence[float],
) -> SrkDepartureBatch:
    """The Soave-Redlich-Kwong fugacity coefficient and departures, over arrays.

    See :func:`azoth.eos.srk_departure` for the calculation itself.
    """
    result: SrkDepartureBatch = run(
        _SRK_DEPARTURE,
        {
            "a_reduced": sequence(a_reduced, "a_reduced"),
            "b_reduced": sequence(b_reduced, "b_reduced"),
            "z": sequence(z, "z"),
            "kappa": sequence(kappa, "kappa"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_srk_departure,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class RkAlphaAbBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.rk_alpha_ab`."""

    #: The alpha function per element. Dimensionless.
    alpha: array[float]
    #: The cubic's ``A`` per element. Dimensionless.
    a_reduced: array[float]
    #: The cubic's ``B`` per element. Dimensionless.
    b_reduced: array[float]


def _build_rk_alpha_ab(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> RkAlphaAbBatch:
    return RkAlphaAbBatch(
        warnings=warnings,
        units=units,
        alpha=columns["alpha"],  # type: ignore[arg-type]
        a_reduced=columns["a_reduced"],  # type: ignore[arg-type]
        b_reduced=columns["b_reduced"],  # type: ignore[arg-type]
    )


def rk_alpha_ab(*, Tr: Sequence[float], Pr: Sequence[float]) -> RkAlphaAbBatch:
    """The Redlich-Kwong alpha function and reduced parameters, over arrays.

    See :func:`azoth.eos.rk_alpha_ab` for the calculation itself.
    """
    result: RkAlphaAbBatch = run(
        _RK_ALPHA_AB,
        {
            "Tr": sequence(Tr, "Tr"),
            "Pr": sequence(Pr, "Pr"),
        },
        _build_rk_alpha_ab,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class RkDepartureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.rk_departure`."""

    #: Logarithm of the fugacity coefficient per element. Dimensionless.
    ln_phi: array[float]
    #: Departure enthalpy over ``R*T`` per element. Dimensionless.
    h_dep_rt: array[float]
    #: Departure entropy over ``R`` per element. Dimensionless.
    s_dep_r: array[float]
    #: Departure heat capacity over ``R`` per element. Dimensionless.
    cp_dep_r: array[float]


def _build_rk_departure(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> RkDepartureBatch:
    return RkDepartureBatch(
        warnings=warnings,
        units=units,
        ln_phi=columns["ln_phi"],  # type: ignore[arg-type]
        h_dep_rt=columns["h_dep_rt"],  # type: ignore[arg-type]
        s_dep_r=columns["s_dep_r"],  # type: ignore[arg-type]
        cp_dep_r=columns["cp_dep_r"],  # type: ignore[arg-type]
    )


def rk_departure(
    *,
    a_reduced: Sequence[float],
    b_reduced: Sequence[float],
    z: Sequence[float],
) -> RkDepartureBatch:
    """The Redlich-Kwong fugacity coefficient and departures, over arrays.

    See :func:`azoth.eos.rk_departure` for the calculation itself.
    """
    result: RkDepartureBatch = run(
        _RK_DEPARTURE,
        {
            "a_reduced": sequence(a_reduced, "a_reduced"),
            "b_reduced": sequence(b_reduced, "b_reduced"),
            "z": sequence(z, "z"),
        },
        _build_rk_departure,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class Pr78KappaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.pr78_kappa`."""

    #: The 1978 Peng-Robinson alpha-function coefficient per element. Dimensionless.
    kappa: array[float]


def _build_pr78_kappa(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> Pr78KappaBatch:
    return Pr78KappaBatch(warnings=warnings, units=units, kappa=columns["kappa"])  # type: ignore[arg-type]


def pr78_kappa(*, omega: Sequence[float]) -> Pr78KappaBatch:
    """The 1978 Peng-Robinson alpha-function coefficient, over an array.

    See :func:`azoth.eos.pr78_kappa` for the calculation itself.
    """
    result: Pr78KappaBatch = run(
        _PR78_KAPPA,
        {"omega": sequence(omega, "omega")},
        _build_pr78_kappa,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TwuKappaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.twu_kappa`."""

    #: Twu's alpha-function coefficient per element. Dimensionless.
    kappa: array[float]


def _build_twu_kappa(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TwuKappaBatch:
    return TwuKappaBatch(warnings=warnings, units=units, kappa=columns["kappa"])  # type: ignore[arg-type]


def twu_kappa(*, omega: Sequence[float]) -> TwuKappaBatch:
    """Twu's alpha-function coefficient, over an array.

    See :func:`azoth.eos.twu_kappa` for the calculation itself.
    """
    result: TwuKappaBatch = run(
        _TWU_KAPPA,
        {"omega": sequence(omega, "omega")},
        _build_twu_kappa,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TwucoonAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.twucoon_alpha`."""

    #: The Twu-Coon alpha function per element. Dimensionless.
    alpha: array[float]


def _build_twucoon(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TwucoonAlphaBatch:
    return TwucoonAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def twucoon_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> TwucoonAlphaBatch:
    """The Twu-Coon alpha function, over arrays."""
    result: TwucoonAlphaBatch = run(
        _TWUCOON_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_twucoon,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TwucoonParamAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.twucoon_param_alpha`."""

    #: The Twu-Coon parameter alpha function per element. Dimensionless.
    alpha: array[float]


def _build_twucoon_param(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TwucoonParamAlphaBatch:
    return TwucoonParamAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def twucoon_param_alpha(
    *, a: Sequence[float], b: Sequence[float], c: Sequence[float], Tr: Sequence[float]
) -> TwucoonParamAlphaBatch:
    """The Twu-Coon parameter alpha function, over arrays."""
    result: TwucoonParamAlphaBatch = run(
        _TWUCOON_PARAM_ALPHA,
        {
            "a": sequence(a, "a"),
            "b": sequence(b, "b"),
            "c": sequence(c, "c"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_twucoon_param,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TwucoonStatoilAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.twucoon_statoil_alpha`."""

    #: The Twu-Coon Statoil alpha function per element. Dimensionless.
    alpha: array[float]


def _build_twucoon_statoil(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TwucoonStatoilAlphaBatch:
    return TwucoonStatoilAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def twucoon_statoil_alpha(
    *, a: Sequence[float], b: Sequence[float], c: Sequence[float], Tr: Sequence[float]
) -> TwucoonStatoilAlphaBatch:
    """The Twu-Coon Statoil alpha function, over arrays."""
    result: TwucoonStatoilAlphaBatch = run(
        _TWUCOON_STATOIL_ALPHA,
        {
            "a": sequence(a, "a"),
            "b": sequence(b, "b"),
            "c": sequence(c, "c"),
            "Tr": sequence(Tr, "Tr"),
        },
        _build_twucoon_statoil,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class TynCalusDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.tyn_calus_diffusivity`."""

    #: Binary diffusion coefficient per element, in m**2/s.
    d: array[float]


def _build_tyn_calus_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> TynCalusDiffusivityBatch:
    return TynCalusDiffusivityBatch(warnings=warnings, units=units, d=columns["d"])  # type: ignore[arg-type]


def tyn_calus_diffusivity(
    *, VA: Sequence[float], VB: Sequence[float], T: Sequence[float], eta: Sequence[float]
) -> TynCalusDiffusivityBatch:
    """The liquid binary diffusivity, over arrays."""
    result: TynCalusDiffusivityBatch = run(
        _TYN_CALUS_DIFFUSIVITY,
        {
            "VA": sequence(VA, "VA"),
            "VB": sequence(VB, "VB"),
            "T": sequence(T, "T"),
            "eta": sequence(eta, "eta"),
        },
        _build_tyn_calus_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class UmrprAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.umrpr_alpha`."""

    #: The UMR-PR alpha function per element. Dimensionless.
    alpha: array[float]


def _build_umrpr(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> UmrprAlphaBatch:
    return UmrprAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def umrpr_alpha(*, omega: Sequence[float], Tr: Sequence[float]) -> UmrprAlphaBatch:
    """The UMR-PR alpha function, over arrays."""
    result: UmrprAlphaBatch = run(
        _UMRPR_ALPHA,
        {"omega": sequence(omega, "omega"), "Tr": sequence(Tr, "Tr")},
        _build_umrpr,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ChapmanEnskogDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.chapman_enskog_diffusivity`."""

    #: Binary diffusion coefficient per element, in m**2/s.
    d: array[float]


def _build_chapman_enskog_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ChapmanEnskogDiffusivityBatch:
    return ChapmanEnskogDiffusivityBatch(
        warnings=warnings,
        units=units,
        d=columns["d"],  # type: ignore[arg-type]
    )


def chapman_enskog_diffusivity(
    *,
    MA: Sequence[float],
    MB: Sequence[float],
    sigma: Sequence[float],
    eps: Sequence[float],
    T: Sequence[float],
    P: Sequence[float],
) -> ChapmanEnskogDiffusivityBatch:
    """The gas binary diffusivity, over arrays."""
    result: ChapmanEnskogDiffusivityBatch = run(
        _CHAPMAN_ENSKOG_DIFFUSIVITY,
        {
            "MA": sequence(MA, "MA"),
            "MB": sequence(MB, "MB"),
            "sigma": sequence(sigma, "sigma"),
            "eps": sequence(eps, "eps"),
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
        },
        _build_chapman_enskog_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class FullerSchettlerGiddingsDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.fuller_schettler_giddings_diffusivity`."""

    #: Binary diffusion coefficient per element, in m**2/s.
    d: array[float]


def _build_fuller_schettler_giddings_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> FullerSchettlerGiddingsDiffusivityBatch:
    return FullerSchettlerGiddingsDiffusivityBatch(
        warnings=warnings,
        units=units,
        d=columns["d"],  # type: ignore[arg-type]
    )


def fuller_schettler_giddings_diffusivity(
    *,
    MA: Sequence[float],
    MB: Sequence[float],
    VA: Sequence[float],
    VB: Sequence[float],
    T: Sequence[float],
    P: Sequence[float],
) -> FullerSchettlerGiddingsDiffusivityBatch:
    """The gas binary diffusivity, over arrays."""
    result: FullerSchettlerGiddingsDiffusivityBatch = run(
        _FULLER_SCHETTLER_GIDDINGS_DIFFUSIVITY,
        {
            "MA": sequence(MA, "MA"),
            "MB": sequence(MB, "MB"),
            "VA": sequence(VA, "VA"),
            "VB": sequence(VB, "VB"),
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
        },
        _build_fuller_schettler_giddings_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class WilkeChangDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.wilke_chang_diffusivity`."""

    #: Binary diffusion coefficient per element, in m**2/s.
    d: array[float]


def _build_wilke_chang_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> WilkeChangDiffusivityBatch:
    return WilkeChangDiffusivityBatch(warnings=warnings, units=units, d=columns["d"])  # type: ignore[arg-type]


def wilke_chang_diffusivity(
    *,
    phi: Sequence[float],
    M: Sequence[float],
    T: Sequence[float],
    eta: Sequence[float],
    VA: Sequence[float],
) -> WilkeChangDiffusivityBatch:
    """The liquid binary diffusivity, over arrays."""
    result: WilkeChangDiffusivityBatch = run(
        _WILKE_CHANG_DIFFUSIVITY,
        {
            "phi": sequence(phi, "phi"),
            "M": sequence(M, "M"),
            "T": sequence(T, "T"),
            "eta": sequence(eta, "eta"),
            "VA": sequence(VA, "VA"),
        },
        _build_wilke_chang_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class GergWaterAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.gerg_water_alpha`."""

    #: The temperature-dependent alpha function per element. Dimensionless.
    alpha: array[float]


def _build_gerg_water_alpha(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> GergWaterAlphaBatch:
    return GergWaterAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def gerg_water_alpha(
    *,
    temperature: Sequence[float],
    critical_temperature: Sequence[float],
) -> GergWaterAlphaBatch:
    """The GERG water alpha function, over arrays."""
    result: GergWaterAlphaBatch = run(
        _GERG_WATER_ALPHA,
        {
            "temperature": sequence(temperature, "temperature"),
            "critical_temperature": sequence(critical_temperature, "critical_temperature"),
        },
        _build_gerg_water_alpha,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class CpaWaterCaloricAlphaBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.cpa_water_caloric_alpha`."""

    #: The temperature-dependent alpha function per element. Dimensionless.
    alpha: array[float]


def _build_cpa_water_caloric_alpha(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> CpaWaterCaloricAlphaBatch:
    return CpaWaterCaloricAlphaBatch(warnings=warnings, units=units, alpha=columns["alpha"])  # type: ignore[arg-type]


def cpa_water_caloric_alpha(
    *,
    temperature: Sequence[float],
    critical_temperature: Sequence[float],
) -> CpaWaterCaloricAlphaBatch:
    """The caloric-fitted SRK-CPA water alpha function, over arrays."""
    result: CpaWaterCaloricAlphaBatch = run(
        _CPA_WATER_CALORIC_ALPHA,
        {
            "temperature": sequence(temperature, "temperature"),
            "critical_temperature": sequence(critical_temperature, "critical_temperature"),
        },
        _build_cpa_water_caloric_alpha,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class BukacekWaterInGasBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.bukacek_water_in_gas`."""

    #: The water mole fraction per element. Dimensionless.
    water_mole_fraction: array[float]


def _build_bukacek_water_in_gas(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> BukacekWaterInGasBatch:
    return BukacekWaterInGasBatch(
        warnings=warnings,
        units=units,
        water_mole_fraction=columns["water_mole_fraction"],  # type: ignore[arg-type]
    )


def bukacek_water_in_gas(
    *,
    temperature: Sequence[float],
    pressure: Sequence[float],
) -> BukacekWaterInGasBatch:
    """The Bukacek water content of a gas, over arrays."""
    result: BukacekWaterInGasBatch = run(
        _BUKACEK_WATER_IN_GAS,
        {
            "temperature": sequence(temperature, "temperature"),
            "pressure": sequence(pressure, "pressure"),
        },
        _build_bukacek_water_in_gas,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class BukacekWaterDewPointBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.bukacek_water_dew_point`."""

    #: The water dew-point temperature per element. K.
    temperature: array[float]


def _build_bukacek_water_dew_point(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> BukacekWaterDewPointBatch:
    return BukacekWaterDewPointBatch(
        warnings=warnings,
        units=units,
        temperature=columns["temperature"],  # type: ignore[arg-type]
    )


def bukacek_water_dew_point(
    *,
    water_mole_fraction: Sequence[float],
    pressure: Sequence[float],
) -> BukacekWaterDewPointBatch:
    """The Bukacek water dew-point temperature, over arrays."""
    result: BukacekWaterDewPointBatch = run(
        _BUKACEK_WATER_DEW_POINT,
        {
            "water_mole_fraction": sequence(water_mole_fraction, "water_mole_fraction"),
            "pressure": sequence(pressure, "pressure"),
        },
        _build_bukacek_water_dew_point,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SeawaterPropertiesBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.seawater_properties`."""

    #: The saline and total Gibbs energies, the enthalpy and the heat capacity, J/mol
    #: and J/(mol*K), and the oceanographic pressure-reference flag as 0/1.
    saline_gibbs: array[float]
    gibbs: array[float]
    enthalpy: array[float]
    heat_capacity: array[float]
    within_pressure_reference_range: array[float]


def _build_seawater_properties(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SeawaterPropertiesBatch:
    return SeawaterPropertiesBatch(
        warnings=warnings,
        units=units,
        saline_gibbs=columns["saline_gibbs"],  # type: ignore[arg-type]
        gibbs=columns["gibbs"],  # type: ignore[arg-type]
        enthalpy=columns["enthalpy"],  # type: ignore[arg-type]
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
        within_pressure_reference_range=columns["within_pressure_reference_range"],  # type: ignore[arg-type]
    )


def seawater_properties(
    *,
    T: Sequence[float],
    P: Sequence[float],
    salinity: Sequence[float],
) -> SeawaterPropertiesBatch:
    """The seawater Gibbs energy, enthalpy and heat capacity, over arrays."""
    result: SeawaterPropertiesBatch = run(
        _SEAWATER_PROPERTIES,
        {
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
            "salinity": sequence(salinity, "salinity"),
        },
        _build_seawater_properties,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class CoolingWaterTransportBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.cooling_water_transport`."""

    #: The viscosity (Pa*s), the thermal conductivity (W/(m*K)) and the IF97 pure-water
    #: density (kg/m**3), per element.
    viscosity: array[float]
    thermal_conductivity: array[float]
    reference_water_density: array[float]


def _build_cooling_water_transport(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> CoolingWaterTransportBatch:
    return CoolingWaterTransportBatch(
        warnings=warnings,
        units=units,
        viscosity=columns["viscosity"],  # type: ignore[arg-type]
        thermal_conductivity=columns["thermal_conductivity"],  # type: ignore[arg-type]
        reference_water_density=columns["reference_water_density"],  # type: ignore[arg-type]
    )


def cooling_water_transport(
    *,
    T: Sequence[float],
    P: Sequence[float],
    salinity: Sequence[float],
) -> CoolingWaterTransportBatch:
    """The cooling-water and seawater viscosity and thermal conductivity, over arrays."""
    result: CoolingWaterTransportBatch = run(
        _COOLING_WATER_TRANSPORT,
        {
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
            "salinity": sequence(salinity, "salinity"),
        },
        _build_cooling_water_transport,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class BrineSalinityCorrectionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.brine_salinity_correction`."""

    #: Brine-to-fresh density and viscosity ratios, dimensionless.
    density_ratio: array[float]
    viscosity_ratio: array[float]


def _build_brine_salinity_correction(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> BrineSalinityCorrectionBatch:
    return BrineSalinityCorrectionBatch(
        warnings=warnings,
        units=units,
        density_ratio=columns["density_ratio"],  # type: ignore[arg-type]
        viscosity_ratio=columns["viscosity_ratio"],  # type: ignore[arg-type]
    )


def brine_salinity_correction(
    *,
    T: Sequence[float],
    P: Sequence[float],
    salinity: Sequence[float],
) -> BrineSalinityCorrectionBatch:
    """The brine-to-fresh density and viscosity ratios, over arrays."""
    result: BrineSalinityCorrectionBatch = run(
        _BRINE_SALINITY_CORRECTION,
        {
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
            "salinity": sequence(salinity, "salinity"),
        },
        _build_brine_salinity_correction,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class BrineMassFractionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.brine_mass_fraction`."""

    #: NaCl mass fraction per element, dimensionless.
    mass_fraction: array[float]


def _build_brine_mass_fraction(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> BrineMassFractionBatch:
    return BrineMassFractionBatch(
        warnings=warnings,
        units=units,
        mass_fraction=columns["mass_fraction"],  # type: ignore[arg-type]
    )


def brine_mass_fraction(
    *,
    concentration: Sequence[float],
    T: Sequence[float],
    P: Sequence[float],
) -> BrineMassFractionBatch:
    """The NaCl mass fraction of a concentration, over arrays."""
    result: BrineMassFractionBatch = run(
        _BRINE_MASS_FRACTION,
        {
            "concentration": sequence(concentration, "concentration"),
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
        },
        _build_brine_mass_fraction,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class WaterConductivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.water_conductivity`."""

    #: Water or steam thermal conductivity per element, in W/(m*K).
    k: array[float]


def _build_water_conductivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> WaterConductivityBatch:
    return WaterConductivityBatch(warnings=warnings, units=units, k=columns["k"])  # type: ignore[arg-type]


def water_conductivity(
    *,
    T: Sequence[float],
    density: Sequence[float],
) -> WaterConductivityBatch:
    """The pure water or steam thermal conductivity, over arrays."""
    result: WaterConductivityBatch = run(
        _WATER_CONDUCTIVITY,
        {
            "T": sequence(T, "T"),
            "density": sequence(density, "density"),
        },
        _build_water_conductivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrogenConductivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydrogen_conductivity`."""

    #: Normal-hydrogen thermal conductivity per element, in W/(m*K).
    k: array[float]


def _build_hydrogen_conductivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrogenConductivityBatch:
    return HydrogenConductivityBatch(warnings=warnings, units=units, k=columns["k"])  # type: ignore[arg-type]


def hydrogen_conductivity(
    *,
    T: Sequence[float],
    density: Sequence[float],
) -> HydrogenConductivityBatch:
    """The normal-hydrogen thermal conductivity, over arrays."""
    result: HydrogenConductivityBatch = run(
        _HYDROGEN_CONDUCTIVITY,
        {
            "T": sequence(T, "T"),
            "density": sequence(density, "density"),
        },
        _build_hydrogen_conductivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class WilkeLeeDiffusivityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.wilke_lee_diffusivity`."""

    #: The pair's binary diffusion coefficient per element, in m2/s.
    d: array[float]


def _build_wilke_lee_diffusivity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> WilkeLeeDiffusivityBatch:
    return WilkeLeeDiffusivityBatch(warnings=warnings, units=units, d=columns["d"])  # type: ignore[arg-type]


def wilke_lee_diffusivity(
    *,
    lj_energy: Sequence[float],
    lj_diameter: Sequence[float],
    pair_molar_mass: Sequence[float],
    T: Sequence[float],
    P: Sequence[float],
) -> WilkeLeeDiffusivityBatch:
    """A gas pair's binary diffusion coefficient, from Wilke-Lee, over arrays."""
    result: WilkeLeeDiffusivityBatch = run(
        _WILKE_LEE_DIFFUSIVITY,
        {
            "lj_energy": sequence(lj_energy, "lj_energy"),
            "lj_diameter": sequence(lj_diameter, "lj_diameter"),
            "pair_molar_mass": sequence(pair_molar_mass, "pair_molar_mass"),
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
        },
        _build_wilke_lee_diffusivity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirSaturationPressureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_saturation_pressure`."""

    #: The saturation pressure of water per element, in Pa.
    p_sat: array[float]


def _build_humid_air_saturation_pressure(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirSaturationPressureBatch:
    return HumidAirSaturationPressureBatch(
        warnings=warnings,
        units=units,
        p_sat=columns["p_sat"],  # type: ignore[arg-type]
    )


def humid_air_saturation_pressure(*, T: Sequence[float]) -> HumidAirSaturationPressureBatch:
    """The water saturation pressure on the humid-air path, over an array of temperatures."""
    result: HumidAirSaturationPressureBatch = run(
        _HUMID_AIR_SATURATION_PRESSURE,
        {"T": sequence(T, "T")},
        _build_humid_air_saturation_pressure,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirHumidityRatioBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_humidity_ratio`."""

    #: The humidity ratio per element, kg of water per kg of dry air.
    humidity_ratio: array[float]


def _build_humid_air_humidity_ratio(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirHumidityRatioBatch:
    return HumidAirHumidityRatioBatch(
        warnings=warnings,
        units=units,
        humidity_ratio=columns["humidity_ratio"],  # type: ignore[arg-type]
    )


def humid_air_humidity_ratio(
    *,
    T: Sequence[float],
    P: Sequence[float],
    relative_humidity: Sequence[float],
) -> HumidAirHumidityRatioBatch:
    """The humidity ratio of moist air, over arrays."""
    result: HumidAirHumidityRatioBatch = run(
        _HUMID_AIR_HUMIDITY_RATIO,
        {
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
            "relative_humidity": sequence(relative_humidity, "relative_humidity"),
        },
        _build_humid_air_humidity_ratio,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirRelativeHumidityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_relative_humidity`."""

    #: The relative humidity as a fraction, per element.
    relative_humidity: array[float]


def _build_humid_air_relative_humidity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirRelativeHumidityBatch:
    return HumidAirRelativeHumidityBatch(
        warnings=warnings,
        units=units,
        relative_humidity=columns["relative_humidity"],  # type: ignore[arg-type]
    )


def humid_air_relative_humidity(
    *,
    T: Sequence[float],
    P: Sequence[float],
    humidity_ratio: Sequence[float],
) -> HumidAirRelativeHumidityBatch:
    """The relative humidity of moist air, over arrays."""
    result: HumidAirRelativeHumidityBatch = run(
        _HUMID_AIR_RELATIVE_HUMIDITY,
        {
            "T": sequence(T, "T"),
            "P": sequence(P, "P"),
            "humidity_ratio": sequence(humidity_ratio, "humidity_ratio"),
        },
        _build_humid_air_relative_humidity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirDewPointBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_dew_point`."""

    #: The water dew-point temperature per element, in K.
    dew_point: array[float]


def _build_humid_air_dew_point(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirDewPointBatch:
    return HumidAirDewPointBatch(
        warnings=warnings,
        units=units,
        dew_point=columns["dew_point"],  # type: ignore[arg-type]
    )


def humid_air_dew_point(
    *,
    humidity_ratio: Sequence[float],
    P: Sequence[float],
) -> HumidAirDewPointBatch:
    """The water dew point of moist air, over arrays."""
    result: HumidAirDewPointBatch = run(
        _HUMID_AIR_DEW_POINT,
        {
            "humidity_ratio": sequence(humidity_ratio, "humidity_ratio"),
            "P": sequence(P, "P"),
        },
        _build_humid_air_dew_point,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirEnthalpyBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_enthalpy`."""

    #: The specific enthalpy per element, on a dry-air basis, in J/kg.
    enthalpy: array[float]


def _build_humid_air_enthalpy(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirEnthalpyBatch:
    return HumidAirEnthalpyBatch(
        warnings=warnings,
        units=units,
        enthalpy=columns["enthalpy"],  # type: ignore[arg-type]
    )


def humid_air_enthalpy(
    *,
    T: Sequence[float],
    humidity_ratio: Sequence[float],
) -> HumidAirEnthalpyBatch:
    """The humid-air specific enthalpy, over arrays."""
    result: HumidAirEnthalpyBatch = run(
        _HUMID_AIR_ENTHALPY,
        {
            "T": sequence(T, "T"),
            "humidity_ratio": sequence(humidity_ratio, "humidity_ratio"),
        },
        _build_humid_air_enthalpy,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HumidAirSaturatedHeatCapacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.humid_air_saturated_heat_capacity`."""

    #: The saturated humid-air specific heat capacity per element, in J/(kg*K).
    heat_capacity: array[float]


def _build_humid_air_saturated_heat_capacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HumidAirSaturatedHeatCapacityBatch:
    return HumidAirSaturatedHeatCapacityBatch(
        warnings=warnings,
        units=units,
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
    )


def humid_air_saturated_heat_capacity(*, T: Sequence[float]) -> HumidAirSaturatedHeatCapacityBatch:
    """The saturated humid-air specific heat capacity, over an array of temperatures."""
    result: HumidAirSaturatedHeatCapacityBatch = run(
        _HUMID_AIR_SATURATED_HEAT_CAPACITY,
        {"T": sequence(T, "T")},
        _build_humid_air_saturated_heat_capacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SulfurAllotropeDistributionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.sulfur_allotrope_distribution`."""

    #: The S2-S8 equilibrium mole fractions and the mean atom count, per element.
    s2_fraction: array[float]
    s3_fraction: array[float]
    s4_fraction: array[float]
    s5_fraction: array[float]
    s6_fraction: array[float]
    s7_fraction: array[float]
    s8_fraction: array[float]
    mean_sulfur_atoms: array[float]


def _build_sulfur_allotrope_distribution(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SulfurAllotropeDistributionBatch:
    return SulfurAllotropeDistributionBatch(
        warnings=warnings,
        units=units,
        s2_fraction=columns["s2_fraction"],  # type: ignore[arg-type]
        s3_fraction=columns["s3_fraction"],  # type: ignore[arg-type]
        s4_fraction=columns["s4_fraction"],  # type: ignore[arg-type]
        s5_fraction=columns["s5_fraction"],  # type: ignore[arg-type]
        s6_fraction=columns["s6_fraction"],  # type: ignore[arg-type]
        s7_fraction=columns["s7_fraction"],  # type: ignore[arg-type]
        s8_fraction=columns["s8_fraction"],  # type: ignore[arg-type]
        mean_sulfur_atoms=columns["mean_sulfur_atoms"],  # type: ignore[arg-type]
    )


def sulfur_allotrope_distribution(
    *,
    T: Sequence[float],
    sulfur_partial_pressure: Sequence[float],
) -> SulfurAllotropeDistributionBatch:
    """The S2-S8 equilibrium distribution, over arrays."""
    result: SulfurAllotropeDistributionBatch = run(
        _SULFUR_ALLOTROPE_DISTRIBUTION,
        {
            "T": sequence(T, "T"),
            "sulfur_partial_pressure": sequence(sulfur_partial_pressure, "sulfur_partial_pressure"),
        },
        _build_sulfur_allotrope_distribution,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SulfurVaporPressureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.sulfur_vapor_pressure`."""

    #: The equilibrium sulfur vapour pressure per element, in Pa.
    vapour_pressure: array[float]


def _build_sulfur_vapor_pressure(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SulfurVaporPressureBatch:
    return SulfurVaporPressureBatch(
        warnings=warnings,
        units=units,
        vapour_pressure=columns["vapour_pressure"],  # type: ignore[arg-type]
    )


def sulfur_vapor_pressure(*, T: Sequence[float]) -> SulfurVaporPressureBatch:
    """The sulfur vapour pressure, over an array of temperatures."""
    result: SulfurVaporPressureBatch = run(
        _SULFUR_VAPOR_PRESSURE,
        {"T": sequence(T, "T")},
        _build_sulfur_vapor_pressure,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SulfurDewPointBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.sulfur_dew_point`."""

    #: The sulfur dew-point temperature per element, in K.
    dew_point: array[float]


def _build_sulfur_dew_point(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SulfurDewPointBatch:
    return SulfurDewPointBatch(
        warnings=warnings,
        units=units,
        dew_point=columns["dew_point"],  # type: ignore[arg-type]
    )


def sulfur_dew_point(*, sulfur_partial_pressure: Sequence[float]) -> SulfurDewPointBatch:
    """The sulfur dew point, over an array of partial pressures."""
    result: SulfurDewPointBatch = run(
        _SULFUR_DEW_POINT,
        {
            "sulfur_partial_pressure": sequence(sulfur_partial_pressure, "sulfur_partial_pressure"),
        },
        _build_sulfur_dew_point,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class SulfurS8HeatCapacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.sulfur_s8_heat_capacity`."""

    #: The S8 ideal-gas heat capacity per element, in J/(mol*K).
    heat_capacity: array[float]


def _build_sulfur_s8_heat_capacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> SulfurS8HeatCapacityBatch:
    return SulfurS8HeatCapacityBatch(
        warnings=warnings,
        units=units,
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
    )


def sulfur_s8_heat_capacity(*, T: Sequence[float]) -> SulfurS8HeatCapacityBatch:
    """The S8 ideal-gas heat capacity, over an array of temperatures."""
    result: SulfurS8HeatCapacityBatch = run(
        _SULFUR_S8_HEAT_CAPACITY,
        {"T": sequence(T, "T")},
        _build_sulfur_s8_heat_capacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrideGravimetricCapacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydride_gravimetric_capacity`."""

    #: The hydrogen mass fraction per element. Dimensionless.
    hydrogen_mass_fraction: array[float]


def _build_hydride_gravimetric_capacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrideGravimetricCapacityBatch:
    return HydrideGravimetricCapacityBatch(
        warnings=warnings,
        units=units,
        hydrogen_mass_fraction=columns["hydrogen_mass_fraction"],  # type: ignore[arg-type]
    )


def hydride_gravimetric_capacity(
    *,
    host_molar_mass: Sequence[float],
    hydrogen_atoms_per_formula: Sequence[float],
) -> HydrideGravimetricCapacityBatch:
    """The hydrogen mass fraction of a solid hydride, over arrays."""
    result: HydrideGravimetricCapacityBatch = run(
        _HYDRIDE_GRAVIMETRIC_CAPACITY,
        {
            "host_molar_mass": sequence(host_molar_mass, "host_molar_mass"),
            "hydrogen_atoms_per_formula": sequence(
                hydrogen_atoms_per_formula, "hydrogen_atoms_per_formula"
            ),
        },
        _build_hydride_gravimetric_capacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrideVolumetricCapacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydride_volumetric_capacity`."""

    #: The hydrogen mass density per element, in kg/m**3.
    hydrogen_density: array[float]


def _build_hydride_volumetric_capacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrideVolumetricCapacityBatch:
    return HydrideVolumetricCapacityBatch(
        warnings=warnings,
        units=units,
        hydrogen_density=columns["hydrogen_density"],  # type: ignore[arg-type]
    )


def hydride_volumetric_capacity(
    *,
    hydrogen_atoms_per_formula: Sequence[float],
    formula_units_per_cell: Sequence[float],
    cell_volume: Sequence[float],
) -> HydrideVolumetricCapacityBatch:
    """The ideal volumetric hydrogen capacity of a solid hydride, over arrays."""
    result: HydrideVolumetricCapacityBatch = run(
        _HYDRIDE_VOLUMETRIC_CAPACITY,
        {
            "hydrogen_atoms_per_formula": sequence(
                hydrogen_atoms_per_formula, "hydrogen_atoms_per_formula"
            ),
            "formula_units_per_cell": sequence(formula_units_per_cell, "formula_units_per_cell"),
            "cell_volume": sequence(cell_volume, "cell_volume"),
        },
        _build_hydride_volumetric_capacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrideDesorptionGibbsEnergyBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydride_desorption_gibbs_energy`."""

    #: The desorption Gibbs energy per element, in J/mol.
    gibbs_energy: array[float]


def _build_hydride_desorption_gibbs_energy(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrideDesorptionGibbsEnergyBatch:
    return HydrideDesorptionGibbsEnergyBatch(
        warnings=warnings,
        units=units,
        gibbs_energy=columns["gibbs_energy"],  # type: ignore[arg-type]
    )


def hydride_desorption_gibbs_energy(
    *,
    T: Sequence[float],
    hydrogen_fugacity: Sequence[float],
    desorption_enthalpy: Sequence[float],
    desorption_entropy: Sequence[float],
) -> HydrideDesorptionGibbsEnergyBatch:
    """The desorption Gibbs energy, over arrays."""
    result: HydrideDesorptionGibbsEnergyBatch = run(
        _HYDRIDE_DESORPTION_GIBBS_ENERGY,
        {
            "T": sequence(T, "T"),
            "hydrogen_fugacity": sequence(hydrogen_fugacity, "hydrogen_fugacity"),
            "desorption_enthalpy": sequence(desorption_enthalpy, "desorption_enthalpy"),
            "desorption_entropy": sequence(desorption_entropy, "desorption_entropy"),
        },
        _build_hydride_desorption_gibbs_energy,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrideEquilibriumFugacityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydride_equilibrium_fugacity`."""

    #: The equilibrium hydrogen fugacity per element, in bar.
    fugacity: array[float]


def _build_hydride_equilibrium_fugacity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrideEquilibriumFugacityBatch:
    return HydrideEquilibriumFugacityBatch(
        warnings=warnings,
        units=units,
        fugacity=columns["fugacity"],  # type: ignore[arg-type]
    )


def hydride_equilibrium_fugacity(
    *,
    T: Sequence[float],
    desorption_enthalpy: Sequence[float],
    desorption_entropy: Sequence[float],
) -> HydrideEquilibriumFugacityBatch:
    """The equilibrium hydrogen fugacity, over arrays."""
    result: HydrideEquilibriumFugacityBatch = run(
        _HYDRIDE_EQUILIBRIUM_FUGACITY,
        {
            "T": sequence(T, "T"),
            "desorption_enthalpy": sequence(desorption_enthalpy, "desorption_enthalpy"),
            "desorption_entropy": sequence(desorption_entropy, "desorption_entropy"),
        },
        _build_hydride_equilibrium_fugacity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class HydrideEquilibriumTemperatureBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.hydride_equilibrium_temperature`."""

    #: The equilibrium temperature per element, in K.
    t: array[float]


def _build_hydride_equilibrium_temperature(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> HydrideEquilibriumTemperatureBatch:
    return HydrideEquilibriumTemperatureBatch(
        warnings=warnings,
        units=units,
        t=columns["t"],  # type: ignore[arg-type]
    )


def hydride_equilibrium_temperature(
    *,
    hydrogen_fugacity: Sequence[float],
    desorption_enthalpy: Sequence[float],
    desorption_entropy: Sequence[float],
) -> HydrideEquilibriumTemperatureBatch:
    """The equilibrium temperature, over arrays."""
    result: HydrideEquilibriumTemperatureBatch = run(
        _HYDRIDE_EQUILIBRIUM_TEMPERATURE,
        {
            "hydrogen_fugacity": sequence(hydrogen_fugacity, "hydrogen_fugacity"),
            "desorption_enthalpy": sequence(desorption_enthalpy, "desorption_enthalpy"),
            "desorption_entropy": sequence(desorption_entropy, "desorption_entropy"),
        },
        _build_hydride_equilibrium_temperature,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenEquilibriumFractionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_equilibrium_fraction`."""

    #: The equilibrium para fraction per element. Dimensionless.
    para_fraction: array[float]


def _build_parahydrogen_equilibrium_fraction(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenEquilibriumFractionBatch:
    return ParahydrogenEquilibriumFractionBatch(
        warnings=warnings,
        units=units,
        para_fraction=columns["para_fraction"],  # type: ignore[arg-type]
    )


def parahydrogen_equilibrium_fraction(
    *, T: Sequence[float]
) -> ParahydrogenEquilibriumFractionBatch:
    """The equilibrium para-hydrogen fraction, over arrays."""
    result: ParahydrogenEquilibriumFractionBatch = run(
        _PARAHYDROGEN_EQUILIBRIUM_FRACTION,
        {"T": sequence(T, "T")},
        _build_parahydrogen_equilibrium_fraction,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenNormalConversionHeatBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_normal_conversion_heat`."""

    #: The conversion heat per element, in J/kg.
    heat: array[float]


def _build_parahydrogen_normal_conversion_heat(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenNormalConversionHeatBatch:
    return ParahydrogenNormalConversionHeatBatch(
        warnings=warnings,
        units=units,
        heat=columns["heat"],  # type: ignore[arg-type]
    )


def parahydrogen_normal_conversion_heat(
    *, T: Sequence[float]
) -> ParahydrogenNormalConversionHeatBatch:
    """The normal-to-equilibrium conversion heat, over arrays."""
    result: ParahydrogenNormalConversionHeatBatch = run(
        _PARAHYDROGEN_NORMAL_CONVERSION_HEAT,
        {"T": sequence(T, "T")},
        _build_parahydrogen_normal_conversion_heat,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenConversionHeatBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_conversion_heat`."""

    #: The conversion heat per element, in J/kg.
    heat: array[float]


def _build_parahydrogen_conversion_heat(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenConversionHeatBatch:
    return ParahydrogenConversionHeatBatch(
        warnings=warnings,
        units=units,
        heat=columns["heat"],  # type: ignore[arg-type]
    )


def parahydrogen_conversion_heat(
    *,
    initial_para_fraction: Sequence[float],
    final_para_fraction: Sequence[float],
    T: Sequence[float],
) -> ParahydrogenConversionHeatBatch:
    """The heat between two para fractions, over arrays."""
    result: ParahydrogenConversionHeatBatch = run(
        _PARAHYDROGEN_CONVERSION_HEAT,
        {
            "initial_para_fraction": sequence(initial_para_fraction, "initial_para_fraction"),
            "final_para_fraction": sequence(final_para_fraction, "final_para_fraction"),
            "T": sequence(T, "T"),
        },
        _build_parahydrogen_conversion_heat,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenEquilibriumRotationalCpBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_equilibrium_rotational_cp`."""

    #: The equilibrium rotational heat capacity per element, in J/(kg*K).
    heat_capacity: array[float]


def _build_parahydrogen_equilibrium_rotational_cp(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenEquilibriumRotationalCpBatch:
    return ParahydrogenEquilibriumRotationalCpBatch(
        warnings=warnings,
        units=units,
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
    )


def parahydrogen_equilibrium_rotational_cp(
    *, T: Sequence[float]
) -> ParahydrogenEquilibriumRotationalCpBatch:
    """The equilibrium rotational heat capacity, over arrays."""
    result: ParahydrogenEquilibriumRotationalCpBatch = run(
        _PARAHYDROGEN_EQUILIBRIUM_ROTATIONAL_CP,
        {"T": sequence(T, "T")},
        _build_parahydrogen_equilibrium_rotational_cp,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenFrozenRotationalCpBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_frozen_rotational_cp`."""

    #: The frozen normal rotational heat capacity per element, in J/(kg*K).
    heat_capacity: array[float]


def _build_parahydrogen_frozen_rotational_cp(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenFrozenRotationalCpBatch:
    return ParahydrogenFrozenRotationalCpBatch(
        warnings=warnings,
        units=units,
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
    )


def parahydrogen_frozen_rotational_cp(*, T: Sequence[float]) -> ParahydrogenFrozenRotationalCpBatch:
    """The frozen normal rotational heat capacity, over arrays."""
    result: ParahydrogenFrozenRotationalCpBatch = run(
        _PARAHYDROGEN_FROZEN_ROTATIONAL_CP,
        {"T": sequence(T, "T")},
        _build_parahydrogen_frozen_rotational_cp,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenCpCorrectionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_cp_correction`."""

    #: The equilibrium-minus-frozen heat capacity per element, in J/(kg*K).
    heat_capacity: array[float]


def _build_parahydrogen_cp_correction(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenCpCorrectionBatch:
    return ParahydrogenCpCorrectionBatch(
        warnings=warnings,
        units=units,
        heat_capacity=columns["heat_capacity"],  # type: ignore[arg-type]
    )


def parahydrogen_cp_correction(*, T: Sequence[float]) -> ParahydrogenCpCorrectionBatch:
    """The para/ortho heat-capacity correction, over arrays."""
    result: ParahydrogenCpCorrectionBatch = run(
        _PARAHYDROGEN_CP_CORRECTION,
        {"T": sequence(T, "T")},
        _build_parahydrogen_cp_correction,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class ParahydrogenConductivityFactorBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.parahydrogen_conductivity_factor`."""

    #: The conductivity multiplier per element. Dimensionless.
    factor: array[float]


def _build_parahydrogen_conductivity_factor(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> ParahydrogenConductivityFactorBatch:
    return ParahydrogenConductivityFactorBatch(
        warnings=warnings,
        units=units,
        factor=columns["factor"],  # type: ignore[arg-type]
    )


def parahydrogen_conductivity_factor(
    *, T: Sequence[float], para_fraction: Sequence[float] | None = None
) -> ParahydrogenConductivityFactorBatch:
    """The bounded conductivity correction, over arrays.

    ``para_fraction`` is optional; a sweep that does not carry the column uses the
    equilibrium fraction at each ``T``.
    """
    inputs: dict[str, object] = {"T": sequence(T, "T")}
    if para_fraction is not None:
        inputs["para_fraction"] = sequence(para_fraction, "para_fraction")
    result: ParahydrogenConductivityFactorBatch = run(
        _PARAHYDROGEN_CONDUCTIVITY_FACTOR,
        inputs,
        _build_parahydrogen_conductivity_factor,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class AmineMolarityBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.amine_molarity`."""

    #: The amine molarity per element, in mol/m**3.
    molarity: array[float]


def _build_amine_molarity(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> AmineMolarityBatch:
    return AmineMolarityBatch(
        warnings=warnings,
        units=units,
        molarity=columns["molarity"],  # type: ignore[arg-type]
    )


def amine_molarity(
    *, amine_mass_fraction: Sequence[float], amine_molar_mass: Sequence[float]
) -> AmineMolarityBatch:
    """The amine molarity of an aqueous solution, over arrays."""
    result: AmineMolarityBatch = run(
        _AMINE_MOLARITY,
        {
            "amine_mass_fraction": sequence(amine_mass_fraction, "amine_mass_fraction"),
            "amine_molar_mass": sequence(amine_molar_mass, "amine_molar_mass"),
        },
        _build_amine_molarity,
    )
    return result


@dataclass(frozen=True, slots=True, eq=False, repr=False)
class AmineH2sHeatOfAbsorptionBatch(BatchResult):
    """Result of a batch :func:`azoth.eos.amine_h2s_heat_of_absorption`."""

    #: The H2S heat of absorption per element, in J/mol.
    heat: array[float]


def _build_amine_h2s_heat_of_absorption(
    columns: dict[str, object],
    units: dict[str, str],
    warnings: tuple[tuple[Warning, ...], ...],
) -> AmineH2sHeatOfAbsorptionBatch:
    return AmineH2sHeatOfAbsorptionBatch(
        warnings=warnings,
        units=units,
        heat=columns["heat"],  # type: ignore[arg-type]
    )


def amine_h2s_heat_of_absorption(*, T: Sequence[float]) -> AmineH2sHeatOfAbsorptionBatch:
    """The H2S heat of absorption, over arrays."""
    result: AmineH2sHeatOfAbsorptionBatch = run(
        _AMINE_H2S_HEAT_OF_ABSORPTION,
        {"T": sequence(T, "T")},
        _build_amine_h2s_heat_of_absorption,
    )
    return result
