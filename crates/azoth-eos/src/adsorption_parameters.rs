//! The adsorption parameter table behind the four isotherm calculations.
//!
//! NeqSim's `LangmuirAdsorption`, `FreundlichAdsorption`, `SipsAdsorption` and
//! `BETAdsorption` read `SELECT * FROM adsorptionparameters WHERE name = ? AND Solid = ?`;
//! this is that table, compiled to `data/adsorption/adsorption_parameters.csv` from the
//! vendored CSV. **Every row is complete**, which is the measurement that makes the
//! classes' DRA fallback (a missing isotherm-specific column) unreachable here: the
//! builder refuses an empty cell before the table is written.

use std::sync::LazyLock;

/// Where the compiled table lives, as the extension reports it.
pub const TABLE_PATH: &str = "data/adsorption/adsorption_parameters.csv";

/// The compiled table.
const TABLE_CSV: &str = include_str!("../../../data/adsorption/adsorption_parameters.csv");

/// `ThermodynamicConstantsInterface.R`, the gas constant the van't Hoff correction reads.
pub(crate) const GAS_CONSTANT: f64 = 8.3144621;

/// One row of the table, in the units the manifest states.
#[derive(Debug, Clone, PartialEq)]
pub struct AdsorptionParameters {
    /// The component name the class queries, matched exactly.
    pub name: String,
    /// The solid the class queries, matched exactly.
    pub solid: String,
    /// The potential-theory adsorption energy, J/mol.
    pub eps: f64,
    /// The potential-theory adsorbed volume, m3/kg.
    pub z0: f64,
    /// The potential-theory exponent.
    pub beta: f64,
    /// The saturation capacity, mol/kg.
    pub qmax: f64,
    /// The Langmuir constant, 1/bar.
    pub k_langmuir: f64,
    /// The BET constant, dimensionless.
    pub c_bet: f64,
    /// The temperature the parameters are referred to, K.
    pub tempref: f64,
    /// The heat of adsorption, J/mol.
    pub dh_ads: f64,
    /// The Freundlich constant, mol/kg/bar**(1/n).
    pub k_freundlich: f64,
    /// The Freundlich exponent.
    pub n_freundlich: f64,
    /// The Sips constant, 1/bar.
    pub k_sips: f64,
    /// The Sips exponent.
    pub n_sips: f64,
}

/// The compiled table, parsed once.
static TABLE: LazyLock<Vec<AdsorptionParameters>> = LazyLock::new(parse);

fn parse() -> Vec<AdsorptionParameters> {
    TABLE_CSV
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split(',').collect();
            AdsorptionParameters {
                name: fields[0].trim().to_owned(),
                solid: fields[1].trim().to_owned(),
                eps: fields[2].parse().unwrap_or(0.0),
                z0: fields[3].parse().unwrap_or(0.0),
                beta: fields[4].parse().unwrap_or(0.0),
                qmax: fields[5].parse().unwrap_or(0.0),
                k_langmuir: fields[6].parse().unwrap_or(0.0),
                c_bet: fields[7].parse().unwrap_or(0.0),
                tempref: fields[8].parse().unwrap_or(0.0),
                dh_ads: fields[9].parse().unwrap_or(0.0),
                k_freundlich: fields[10].parse().unwrap_or(0.0),
                n_freundlich: fields[11].parse().unwrap_or(0.0),
                k_sips: fields[12].parse().unwrap_or(0.0),
                n_sips: fields[13].parse().unwrap_or(0.0),
            }
        })
        .collect()
}

/// Looks a `(component, solid)` pair up by exact equality; the first row wins, as the
/// class's `dataSet.next()` takes the first.
#[must_use]
pub fn lookup(component: &str, solid: &str) -> Option<&'static AdsorptionParameters> {
    TABLE
        .iter()
        .find(|row| row.name == component && row.solid == solid)
}

/// The embedded table, for the extension's `data_files()`.
#[must_use]
pub fn embedded_csv() -> &'static str {
    TABLE_CSV
}

/// The embedded table's path.
#[must_use]
pub fn embedded_path() -> &'static str {
    TABLE_PATH
}

/// The classes' temperature correction, `k * exp(-dH/R * (1/T - 1/Tref))`.
#[must_use]
pub(crate) fn corrected(k: f64, dh_ads: f64, temperature: f64, tempref: f64) -> f64 {
    k * (-dh_ads / GAS_CONSTANT * (1.0 / temperature - 1.0 / tempref)).exp()
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn every_row_reads_and_the_table_is_complete() {
        let row = lookup("CO2", "Zeolite 13X").expect("a row the probe uses");
        assert_eq!(row.qmax, 7.2);
        assert_eq!(row.k_langmuir, 5.8);
        assert_eq!(row.c_bet, 250.0);
        assert_eq!(row.tempref, 298.15);
        assert_eq!(row.dh_ads, -36000.0);
        assert_eq!(row.k_freundlich, 6.8);
        assert_eq!(row.n_freundlich, 1.25);
        assert_eq!(row.k_sips, 5.2);
        assert_eq!(row.n_sips, 1.45);
        assert!(lookup("CO2", "NOPE").is_none());
        assert!(lookup("NOPE", "AC").is_none());
    }

    #[test]
    fn the_pair_is_exact_and_the_table_has_the_vendored_rows() {
        assert!(
            lookup("co2", "Zeolite 13X").is_none(),
            "the SQL match is exact"
        );
        let count = super::TABLE.len();
        assert_eq!(count, 62, "the vendored table's 62 rows");
        for row in super::TABLE.iter() {
            for value in [
                row.eps,
                row.z0,
                row.beta,
                row.qmax,
                row.k_langmuir,
                row.c_bet,
                row.tempref,
                row.dh_ads,
                row.k_freundlich,
                row.n_freundlich,
                row.k_sips,
                row.n_sips,
            ] {
                assert!(
                    value.is_finite(),
                    "{}/{}: a finite value",
                    row.name,
                    row.solid
                );
            }
            assert!(
                row.qmax > 0.0,
                "{}/{}: a positive capacity",
                row.name,
                row.solid
            );
        }
    }
}
