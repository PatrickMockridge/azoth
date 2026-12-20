use azoth_core::units::{kelvins, pascals};
use azoth_eos::pcsafta_phase::pcsafta_phase;

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(1.0e-300);
    assert!(
        relative <= tolerance,
        "{what}: {actual} against {expected}, relative {relative:.3e}"
    );
}

#[test]
fn water_liquid_matches_the_capture() {
    let result = pcsafta_phase(
        &names(&["water"]),
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    close(result.z_factor, 0.000720683252064495, 1.0e-7, "Z");
    close(result.v.value, 1.79762807561850e-5, 1.0e-7, "v");
    close(result.ln_phi[0], -10.2536727589697, 1.0e-6, "ln phi");
    close(result.h_res.value, -23570.9846034078, 1.0e-6, "h_res");
    close(result.s_res.value, 6.68382486223036, 1.0e-6, "s_res");
}

#[test]
fn water_methanol_liquid_matches_the_capture() {
    let result = pcsafta_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    close(result.z_factor, 0.000875812172224076, 1.0e-7, "Z");
    close(result.v.value, 2.59235893211257e-5, 1.0e-7, "v");
    close(result.ln_phi[0], -5.65057267212779, 1.0e-6, "ln phi water");
    close(
        result.ln_phi[1],
        1.45324754396917,
        1.0e-6,
        "ln phi methanol",
    );
}

#[test]
fn water_methanol_vapour_matches_the_capture() {
    let result = pcsafta_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "vapour",
    )
    .unwrap();
    close(result.z_factor, 0.913351888844938, 1.0e-7, "Z");
    close(result.v.value, 0.0270347456030022, 1.0e-7, "v");
    close(
        result.ln_phi[0],
        -0.0904266179063309,
        1.0e-6,
        "ln phi water",
    );
    close(
        result.ln_phi[1],
        -0.0830562978022461,
        1.0e-6,
        "ln phi methanol",
    );
    close(result.h_res.value, -277.319404224369, 1.0e-6, "h_res");
    close(result.s_res.value, -0.0516505019331439, 1.0e-6, "s_res");
}

#[test]
fn water_meg_liquid_matches_the_capture() {
    let result = pcsafta_phase(
        &names(&["water", "MEG"]),
        kelvins(300.0),
        pascals(2.0e6),
        &[0.5, 0.5],
        "liquid",
    )
    .unwrap();
    close(result.z_factor, 0.0236693109727260, 1.0e-7, "Z");
    close(result.v.value, 2.95196383523767e-5, 1.0e-7, "v");
    close(result.ln_phi[0], -12.8942859909667, 1.0e-6, "ln phi water");
    close(result.ln_phi[1], -16.0548130361945, 1.0e-6, "ln phi MEG");
}

#[test]
fn methane_nbutane_control_matches_the_parent() {
    let result = pcsafta_phase(
        &names(&["methane", "n-butane"]),
        kelvins(350.0),
        pascals(3.0e6),
        &[0.6, 0.4],
        "vapour",
    )
    .unwrap();
    close(result.z_factor, 0.83927058127975, 1.0e-8, "Z");
    close(result.v.value, 0.000814109734631136, 1.0e-8, "v");
    close(
        result.ln_phi[0],
        0.0229798951082738,
        1.0e-8,
        "ln phi methane",
    );
    close(
        result.ln_phi[1],
        -0.421092485337383,
        1.0e-8,
        "ln phi n-butane",
    );
}
