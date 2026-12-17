//! `process.co2_tax_schedule` - the Norwegian CO2 tax plus EU ETS cost by year.
//!
//! Spec: `specs/models/process/co2_tax_schedule.toml`. Ports
//! `CO2TaxSchedule.getTotalNOKPerTonne(int)` over the bundled
//! `co2_tax_norway.csv` table from the pinned NeqSim jar.

use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::executor::json::warnings as wire_warnings;
use crate::model_gen;
use crate::powergeneration::{Co2TaxRow, co2_tax_rows};

/// Result of `process.co2_tax_schedule`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Co2TaxScheduleResult {
    /// The year's total cost, NOK per tonne, carried as the class's magnitude.
    pub total_nok_per_tonne: f64,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

/// The total cost at a year: exact, linearly interpolated between rows, held constant
/// outside the table, and zero for an empty schedule.
fn total_for_year(rows: &[Co2TaxRow], year: i32) -> f64 {
    let Some(first) = rows.first() else {
        return 0.0;
    };
    let last = rows.last().unwrap_or(first);
    if year <= first.year {
        return first.total_nok_per_tonne;
    }
    if year >= last.year {
        return last.total_nok_per_tonne;
    }
    for pair in rows.windows(2) {
        let lo = &pair[0];
        let hi = &pair[1];
        if year == lo.year {
            return lo.total_nok_per_tonne;
        }
        if year > lo.year && year < hi.year {
            let fraction = f64::from(year - lo.year) / f64::from(hi.year - lo.year);
            return lo.total_nok_per_tonne
                + fraction * (hi.total_nok_per_tonne - lo.total_nok_per_tonne);
        }
    }
    last.total_nok_per_tonne
}

/// The total CO2 cost for a calendar year, in NOK per tonne.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a non-finite, non-integral, or out-of-range year.
pub fn co2_tax_schedule(year: f64) -> Result<Co2TaxScheduleResult> {
    let spec = &model_gen::CO2_TAX_SCHEDULE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "year" => Some(year),
            _ => None,
        },
        &mut warnings,
    )?;

    if !year.is_finite()
        || year.fract() != 0.0
        || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&year)
    {
        return Err(AzothError::invalid_input(
            "year",
            format!("Calendar year must be a finite integer: {year}"),
        ));
    }
    let year = year as i32;
    Ok(Co2TaxScheduleResult {
        total_nok_per_tonne: total_for_year(co2_tax_rows(), year),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::{Co2TaxRow, total_for_year};

    #[test]
    fn the_empty_schedule_returns_zero() {
        assert_eq!(total_for_year(&[], 2030), 0.0);
    }

    #[test]
    fn interpolation_and_holding_match_the_class() {
        let rows = vec![
            Co2TaxRow {
                year: 2000,
                total_nok_per_tonne: 1.0,
            },
            Co2TaxRow {
                year: 2002,
                total_nok_per_tonne: 3.0,
            },
        ];
        assert_eq!(total_for_year(&rows, 1999), 1.0);
        assert_eq!(total_for_year(&rows, 2000), 1.0);
        assert_eq!(total_for_year(&rows, 2001), 2.0);
        assert_eq!(total_for_year(&rows, 2002), 3.0);
        assert_eq!(total_for_year(&rows, 2003), 3.0);
    }
}
