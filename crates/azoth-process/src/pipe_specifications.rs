//! The nominal pipe schedule table, vendored from NeqSim's `PIPEDATA.csv`.
//!
//! `PipeBeggsAndBrills.setPipeSpecification` queries the H2 `pipedata` table by nominal
//! size and schedule column; this is that table compiled to
//! `data/pipes/pipe_specifications.csv` and embedded. `TS31A` is empty on every source row
//! and `ID` is the row number, so both are absent here; a blank cell in a populated
//! schedule is kept as `None` and refused by the model.

use std::sync::LazyLock;

/// Where the compiled table lives, as the extension reports it.
pub const TABLE_PATH: &str = "data/pipes/pipe_specifications.csv";

/// The compiled table.
const TABLE_CSV: &str = include_str!("../../../data/pipes/pipe_specifications.csv");

/// The schedule column names, in the compiled table's order.
pub const SCHEDULE_COLUMNS: [&str; 13] = [
    "ed202", "ld201", "es301", "bd20a", "bt75a", "dd20a", "fd201", "fd20x", "fd772", "gc20a",
    "gd20x", "gd22a", "bc21a",
];

/// One nominal size row: the outer diameter and one wall thickness per schedule.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeSpecificationRow {
    /// The nominal size, inches.
    pub size_in: f64,
    /// The outer diameter, millimetres.
    pub od_mm: f64,
    /// Wall thickness in millimetres per [`SCHEDULE_COLUMNS`]; `None` where the source cell
    /// is blank.
    pub schedules: [Option<f64>; 13],
}

/// The compiled table, parsed once.
static TABLE: LazyLock<Vec<PipeSpecificationRow>> = LazyLock::new(parse);

fn parse() -> Vec<PipeSpecificationRow> {
    TABLE_CSV
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split(',').collect();
            assert_eq!(
                fields.len(),
                2 + SCHEDULE_COLUMNS.len(),
                "compiled pipe specification row has the wrong field count: {line}"
            );
            let mut schedules = [None; SCHEDULE_COLUMNS.len()];
            for (index, cell) in fields[2..].iter().enumerate() {
                let cell = cell.trim();
                schedules[index] = if cell.is_empty() {
                    None
                } else {
                    Some(cell.parse().unwrap_or(0.0))
                };
            }
            PipeSpecificationRow {
                size_in: fields[0].trim().parse().unwrap_or(0.0),
                od_mm: fields[1].trim().parse().unwrap_or(0.0),
                schedules,
            }
        })
        .collect()
}

/// The compiled rows.
#[must_use]
pub fn rows() -> &'static [PipeSpecificationRow] {
    &TABLE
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

/// The index of a schedule column, matched ASCII case-insensitively after trimming, as
/// NeqSim scans the result-set labels.
#[must_use]
pub fn schedule_index(schedule: &str) -> Option<usize> {
    let trimmed = schedule.trim();
    SCHEDULE_COLUMNS
        .iter()
        .position(|column| column.eq_ignore_ascii_case(trimmed))
}

/// The canonical column label for a matched schedule index.
#[must_use]
pub fn schedule_name(index: usize) -> &'static str {
    SCHEDULE_COLUMNS[index]
}

#[cfg(test)]
mod tests {
    use super::{rows, schedule_index, schedule_name};

    #[test]
    fn the_table_has_every_row_and_preserves_blanks() {
        let rows = rows();
        assert_eq!(rows.len(), 23);
        assert_eq!(rows[0].size_in, 0.5);
        assert_eq!(rows[0].od_mm, 21.3);
        assert_eq!(rows[0].schedules[0], Some(2.77));
        assert_eq!(rows[0].schedules[1], Some(3.73));
        assert_eq!(rows[0].schedules[8], None);
        let size_5 = rows
            .iter()
            .find(|row| row.size_in == 5.0)
            .expect("size 5.0");
        assert!(size_5.schedules.iter().all(Option::is_none));
        let size_12 = rows
            .iter()
            .find(|row| row.size_in == 12.0)
            .expect("size 12.0");
        assert_eq!(size_12.schedules[8], Some(17.48));
    }

    #[test]
    fn schedule_names_match_ascii_case_insensitively() {
        assert_eq!(schedule_index(" LD201 "), Some(1));
        assert_eq!(schedule_index("ld201"), Some(1));
        assert_eq!(schedule_index("ID"), None);
        assert_eq!(schedule_index("TS31A"), None);
        assert_eq!(schedule_name(1), "ld201");
    }
}
