//! `process.pipe_specification` against `validation/neqsim/captures/pipe_specification_probe.tsv`.

use azoth_core::units::meters;
use azoth_process::models::pipe_specification::pipe_specification;
use azoth_process::pipe_specifications::{embedded_csv, rows};

fn close(actual: f64, expected: f64, what: &str) {
    let error = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        error <= 1.0e-12,
        "{what}: {actual} against {expected}, relative error {error:.3e}"
    );
}

fn state(nominal_in: f64, schedule: &str) -> (f64, f64) {
    let result = pipe_specification(meters(nominal_in * 0.0254), schedule)
        .expect("the captured state is valid");
    (result.inside_diameter.value, result.wall_thickness.value)
}

#[test]
fn the_captured_sizes_and_schedules_answer_their_inside_diameters() {
    for (nominal_in, schedule, inside, thickness) in [
        (0.5, "LD201", 0.01384, 0.00373),
        (2.0, "LD201", 0.04282, 0.00874),
        (6.0, "ED202", 0.15408, 0.00711),
        (8.0, "LD201", 0.1551, 0.032),
        (10.0, "FD201", 0.242_920_000_000_000_02, 0.01509),
        (12.0, "FD772", 0.28894, 0.01748),
        (16.0, "BC21A", 0.381, 0.0127),
        (20.0, "BD20A", 0.48894, 0.009_529_999_999_999_999),
    ] {
        let (actual_inside, actual_thickness) = state(nominal_in, schedule);
        close(
            actual_inside,
            inside,
            &format!("{nominal_in} in {schedule} inside"),
        );
        close(
            actual_thickness,
            thickness,
            &format!("{nominal_in} in {schedule} thickness"),
        );
    }
}

#[test]
fn schedule_names_are_trimmed_and_case_insensitive() {
    let expected = state(8.0, "LD201");
    for schedule in ["ld201", "  LD201  ", "Ld201"] {
        let actual = state(8.0, schedule);
        close(actual.0, expected.0, schedule);
        close(actual.1, expected.1, schedule);
    }
}

#[test]
fn the_refusals_are_the_class_validations() {
    for nominal_in in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            pipe_specification(meters(nominal_in * 0.0254), "LD201").is_err(),
            "nominal {nominal_in}"
        );
    }
    for schedule in ["", "   ", "XYZ", "ID", "Size", "OD", "TS31A"] {
        assert!(
            pipe_specification(meters(0.2032), schedule).is_err(),
            "schedule {schedule:?}"
        );
    }
    // Blank schedule cells and sizes with no schedule row.
    assert!(pipe_specification(meters(5.0 * 0.0254), "LD201").is_err());
    assert!(pipe_specification(meters(26.0 * 0.0254), "LD201").is_err());
    assert!(pipe_specification(meters(16.0 * 0.0254), "FD772").is_err());
    // A near-miss size is not rounded to the table's 6.0 in row.
    assert!(pipe_specification(meters(6.000_000_1 * 0.0254), "LD201").is_err());
}

#[test]
fn the_table_is_complete_and_matches_the_embedded_file() {
    let rows = rows();
    assert_eq!(rows.len(), 23);
    let mut sizes: Vec<f64> = rows.iter().map(|row| row.size_in).collect();
    sizes.sort_by(f64::total_cmp);
    assert!(sizes.windows(2).all(|pair| pair[1] - pair[0] > 1.0e-6));
    let size_5 = rows
        .iter()
        .find(|row| row.size_in == 5.0)
        .expect("size 5.0");
    assert!(size_5.schedules.iter().all(Option::is_none));
    assert_eq!(
        embedded_csv(),
        include_str!("../../../data/pipes/pipe_specifications.csv")
    );
}
