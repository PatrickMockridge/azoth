//! `eos.amine_alkaline_reserve` - NeqSim's `AmineBufferedPH.calculateAlkalineReserve`.
//!
//! Spec: `specs/models/eos/amine_alkaline_reserve.toml`. A procedure model: the
//! class's fixed 60-step bisection locates the zero-margin laboratory pH, and the
//! reserve is read from the two Henderson-Hasselbalch free-base fractions.

use azoth_core::units::{
    MassDensity, MolarConcentration, MolarMass, ThermodynamicTemperature,
    kilograms_per_cubic_meter, moles_per_cubic_meter,
};
use azoth_core::{Result, Warning, WarningCode, apply_checks};

use crate::amine_buffered_ph::{
    buffered_state, free_base_fraction, parse_amine, push_ideal_solution_warning,
};
use crate::model_gen;
use crate::results::AmineAlkalineReserveResult;

/// The class's note when the fluid is already below neutrality at operating temperature.
const NEGATIVE_MARGIN_NOTE: &str = "The fluid is already below neutrality at the operating \
    temperature, so the usable reserve is exhausted and the remaining capacity is reported as \
    negative or zero";

/// The class's always-present acid-load caveat.
const ACID_LOAD_CAVEAT: &str = "The measured acid load is taken as the dominant titrant and \
    the amine as the only buffer; dissolved CO2 and the corrosion reaction also protonate the \
    amine, which would make the true amine inventory larger and the remaining capacity in mg/L \
    larger, so the spent fraction is the more robust of the two numbers";

/// The class's reserve-specific ideal-solution note.
const RESERVE_IDEAL_NOTE: &str = "Ideal solution: activity coefficients are not included, and \
    the acids are treated as fully dissociated monoprotic acids";

/// The class's fixed bracket [0, 14] and 60 bisection steps.
const BISECTION_LOWER_PH: f64 = 0.0;
const BISECTION_UPPER_PH: f64 = 14.0;
const BISECTION_STEPS: usize = 60;

/// One amine-buffered fluid's zero-margin pH, spent fraction and remaining acid capacity.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for an unknown amine.
/// * [`AzothError::OutOfRange`] from the declared input ranges.
pub fn amine_alkaline_reserve(
    measured_ph: f64,
    measurement_temperature: ThermodynamicTemperature,
    operating_temperature: ThermodynamicTemperature,
    amine: Option<&str>,
    glycol_mass_fraction: Option<f64>,
    acid_load: Option<MassDensity>,
    acid_molar_mass: Option<MolarMass>,
) -> Result<AmineAlkalineReserveResult> {
    let amine = parse_amine(amine)?;
    let spec = &model_gen::AMINE_ALKALINE_RESERVE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "measured_ph" => Some(measured_ph),
            "measurement_temperature" => Some(measurement_temperature.value),
            "operating_temperature" => Some(operating_temperature.value),
            "glycol_mass_fraction" => glycol_mass_fraction,
            "acid_load" => acid_load.map(|value| value.value),
            "acid_molar_mass" => acid_molar_mass.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let state = buffered_state(
        amine,
        measured_ph,
        measurement_temperature.value,
        operating_temperature.value,
    );

    // `findMeasuredPHAtZeroMargin`: exactly 60 iterations, no early stop. The
    // measurement pH is only used through `operating_ph = ph + shift`.
    let margin_at = |ph: f64| {
        let operating_ph = ph + state.ph_shift;
        operating_ph - state.neutral_ph_at_operating
    };
    let mut low = BISECTION_LOWER_PH;
    let mut high = BISECTION_UPPER_PH;
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (low + high);
        if margin_at(mid) < 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let measured_ph_at_zero_margin = 0.5 * (low + high);

    let pka_at_measurement = state.pka_at_measurement;
    let free_base_fraction_as_found = free_base_fraction(measured_ph, pka_at_measurement);
    let free_base_fraction_at_zero_margin =
        free_base_fraction(measured_ph_at_zero_margin, pka_at_measurement);

    let reserve_spent_fraction = if 1.0 - free_base_fraction_at_zero_margin > 0.0 {
        Some((1.0 - free_base_fraction_as_found) / (1.0 - free_base_fraction_at_zero_margin))
    } else {
        None
    };
    let reserve_remaining_fraction = reserve_spent_fraction.map(|spent| 1.0 - spent);

    let mut remaining_acid_capacity: Option<MassDensity> = None;
    let mut remaining_acid_capacity_molar: Option<MolarConcentration> = None;
    let mut derived_amine_inventory: Option<MolarConcentration> = None;
    if let Some(load) = acid_load {
        if 1.0 - free_base_fraction_as_found > 0.0 {
            let ratio = (free_base_fraction_as_found - free_base_fraction_at_zero_margin)
                / (1.0 - free_base_fraction_as_found);
            remaining_acid_capacity = Some(kilograms_per_cubic_meter(ratio * load.value));
            if let Some(molar_mass) = acid_molar_mass {
                let acid_mol_per_m3 = load.value / molar_mass.value;
                let inventory = acid_mol_per_m3 / (1.0 - free_base_fraction_as_found);
                derived_amine_inventory = Some(moles_per_cubic_meter(inventory));
                remaining_acid_capacity_molar = Some(moles_per_cubic_meter(
                    (free_base_fraction_as_found - free_base_fraction_at_zero_margin) * inventory,
                ));
            }
        }
    }

    if state.margin_at_operating < 0.0 {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            NEGATIVE_MARGIN_NOTE,
        ));
    }
    warnings.push(Warning::new(WarningCode::OutOfValidRange, ACID_LOAD_CAVEAT));
    warnings.push(Warning::new(
        WarningCode::OutOfValidRange,
        RESERVE_IDEAL_NOTE,
    ));
    push_ideal_solution_warning(&mut warnings);

    Ok(AmineAlkalineReserveResult {
        pka_at_measurement,
        measured_ph_at_zero_margin,
        free_base_fraction_as_found,
        free_base_fraction_at_zero_margin,
        reserve_spent_fraction,
        reserve_remaining_fraction,
        remaining_acid_capacity,
        remaining_acid_capacity_molar,
        derived_amine_inventory,
        warnings,
    })
}
