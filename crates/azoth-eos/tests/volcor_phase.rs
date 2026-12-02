//! The two translated-volume phase models against their capture
//! (`validation/neqsim/captures/volcor_phase_probe.tsv`), and the identity beside the
//! untranslated base state.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{pr_volcor_phase, srk_phase, srk_volcor_phase};

fn components() -> Vec<String> {
    vec!["methane".into(), "ethane".into(), "n-butane".into()]
}

#[test]
fn srk_volcor_ternary_gas() {
    let result = srk_volcor_phase(
        &components(),
        kelvins(298.15),
        pascals(3.0e6),
        &[0.7, 0.2, 0.1],
        "vapour",
    )
    .unwrap();
    assert!((result.z_factor - 0.8752778786438163).abs() < 1e-7);
    assert!((result.molar_volume.value - 0.0007232587049667205).abs() < 1e-10);
    assert!((result.translation.value - 1.8252630705402195e-06).abs() < 1e-12);
    assert!((result.ln_phi[0] - -0.03472470915601689).abs() < 1e-7);
    assert!((result.h_res.value - -1059.487674614483).abs() < 1e-5);
}

#[test]
fn pr_volcor_ternary_gas_has_a_negative_translation() {
    let result = pr_volcor_phase(
        &components(),
        kelvins(298.15),
        pascals(3.0e6),
        &[0.7, 0.2, 0.1],
        "vapour",
    )
    .unwrap();
    assert!(result.translation.value < 0.0);
    assert!((result.z_factor - 0.8658868774520534).abs() < 1e-7);
    assert!((result.molar_volume.value - 0.0007154987426438759).abs() < 1e-10);
}

#[test]
fn the_translated_volume_is_the_base_volume_less_the_translation() {
    let t = kelvins(298.15);
    let p = pascals(3.0e6);
    let x = [0.7, 0.2, 0.1];
    let base = srk_phase(&components(), t, p, &x, "vapour").unwrap();
    let translated = srk_volcor_phase(&components(), t, p, &x, "vapour").unwrap();
    let difference = base.molar_volume.value - translated.molar_volume.value;
    assert!((difference - translated.translation.value).abs() < 1e-12);
    // s_res and cp_res do not move with the translation; h_res moves by -P c.
    assert!((base.s_res.value - translated.s_res.value).abs() < 1e-9);
    assert!((base.cp_res.value - translated.cp_res.value).abs() < 1e-9);
    let shift = 3.0e6 * translated.translation.value;
    assert!((base.h_res.value - translated.h_res.value - shift).abs() < 1e-6);
}
