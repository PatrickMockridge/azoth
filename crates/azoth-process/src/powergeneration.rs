//! The power-generation lookup tables, vendored from NeqSim's `powergeneration/`.
//!
//! `GasTurbineCatalog` reads `gas_turbine_catalog.csv` by model name and rated power;
//! `CO2TaxSchedule` reads `co2_tax_norway.csv` by calendar year. Both tables are
//! compiled under `data/powergeneration/` and embedded here.

use std::sync::LazyLock;

/// Where the compiled gas-turbine catalog lives.
pub const GAS_TURBINE_PATH: &str = "data/powergeneration/gas_turbine_catalog.csv";

/// Where the compiled CO2 tax schedule lives.
pub const CO2_TAX_PATH: &str = "data/powergeneration/co2_tax_norway.csv";

const GAS_TURBINE_CSV: &str = include_str!("../../../data/powergeneration/gas_turbine_catalog.csv");
const CO2_TAX_CSV: &str = include_str!("../../../data/powergeneration/co2_tax_norway.csv");

/// One gas-turbine catalog row, in the source's units.
#[derive(Debug, Clone, PartialEq)]
pub struct GasTurbineRow {
    pub model: String,
    pub turbine_type: String,
    pub rated_power_mw: f64,
    pub heat_rate_kj_per_kwh: f64,
    pub exhaust_flow_kg_s: f64,
    pub exhaust_t_c: f64,
    pub nox_ppm_dle: f64,
    pub mass_tonnes: f64,
    pub description: String,
}

/// One CO2 tax schedule row, in NOK per tonne.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2TaxRow {
    pub year: i32,
    pub total_nok_per_tonne: f64,
}

static GAS_TURBINES: LazyLock<Vec<GasTurbineRow>> = LazyLock::new(parse_gas_turbines);
static CO2_TAXES: LazyLock<Vec<Co2TaxRow>> = LazyLock::new(parse_co2_taxes);

fn parse_gas_turbines() -> Vec<GasTurbineRow> {
    let mut reader = csv::Reader::from_reader(GAS_TURBINE_CSV.as_bytes());
    reader
        .records()
        .flatten()
        .map(|record| GasTurbineRow {
            model: field(&record, 0),
            turbine_type: field(&record, 1),
            rated_power_mw: number(&record, 2),
            heat_rate_kj_per_kwh: number(&record, 3),
            exhaust_flow_kg_s: number(&record, 4),
            exhaust_t_c: number(&record, 5),
            nox_ppm_dle: number(&record, 6),
            mass_tonnes: number(&record, 7),
            description: field(&record, 8),
        })
        .collect()
}

fn parse_co2_taxes() -> Vec<Co2TaxRow> {
    let mut reader = csv::Reader::from_reader(CO2_TAX_CSV.as_bytes());
    reader
        .records()
        .flatten()
        .map(|record| Co2TaxRow {
            year: field(&record, 0).parse().unwrap_or(0),
            total_nok_per_tonne: number(&record, 1),
        })
        .collect()
}

fn field(record: &csv::StringRecord, index: usize) -> String {
    record.get(index).unwrap_or("").trim().to_string()
}

fn number(record: &csv::StringRecord, index: usize) -> f64 {
    field(record, index).parse().unwrap_or(0.0)
}

/// The catalog rows.
#[must_use]
pub fn gas_turbine_rows() -> &'static [GasTurbineRow] {
    &GAS_TURBINES
}

/// The CO2 tax rows.
#[must_use]
pub fn co2_tax_rows() -> &'static [Co2TaxRow] {
    &CO2_TAXES
}

/// The embedded catalog, for the extension's `data_files()`.
#[must_use]
pub fn embedded_gas_turbine_csv() -> &'static str {
    GAS_TURBINE_CSV
}

/// The embedded catalog's path.
#[must_use]
pub fn embedded_gas_turbine_path() -> &'static str {
    GAS_TURBINE_PATH
}

/// The embedded tax schedule, for the extension's `data_files()`.
#[must_use]
pub fn embedded_co2_tax_csv() -> &'static str {
    CO2_TAX_CSV
}

/// The embedded tax schedule's path.
#[must_use]
pub fn embedded_co2_tax_path() -> &'static str {
    CO2_TAX_PATH
}

#[cfg(test)]
mod tests {
    use super::{co2_tax_rows, gas_turbine_rows};

    #[test]
    fn the_tables_have_every_row() {
        let turbines = gas_turbine_rows();
        assert_eq!(turbines.len(), 17);
        assert_eq!(turbines[0].model, "LM2500");
        assert_eq!(turbines[0].rated_power_mw, 22.4);
        assert_eq!(turbines[0].exhaust_t_c, 545.0);
        assert_eq!(turbines[16].model, "LM9000");

        let taxes = co2_tax_rows();
        assert_eq!(taxes.len(), 13);
        assert_eq!(taxes[0].year, 2020);
        assert_eq!(taxes[0].total_nok_per_tonne, 714.0);
        assert_eq!(taxes[12].year, 2040);
        assert_eq!(taxes[12].total_nok_per_tonne, 3850.0);
    }
}
