//! `eos.bns_characterization` against its capture (`bns_system_probe.tsv`).

use azoth_eos::bns_characterization;

#[test]
fn helium_case() {
    let result =
        bns_characterization(0.65, 0.02, 0.01, 0.01, 0.0, 0.005, "gas_condensate").unwrap();
    assert_eq!(result.component_count, 6);
    assert!((result.hydrocarbon_sg - 0.6256454140137749).abs() < 1e-12);
    assert!((result.x[4] - 0.955).abs() < 1e-15);
    assert!((result.x[5] - 0.005).abs() < 1e-15);
    assert!((result.tc[4].value - 202.8213557176094).abs() < 1e-9);
    assert!((result.pc[4].value - 4598319.750325122).abs() < 1e-3);
    assert!((result.molar_mass[4].value - 0.01812494764397906).abs() < 1e-15);
    // The hydrocarbon's acentric factor is the constructor's, not the table's.
    assert!((result.acentric_factor[4] - -0.03899).abs() < 1e-15);
    assert!((result.volume_shift[4] - -0.19076).abs() < 1e-15);
    // The helium row is PhaseBNS.addComponent's fixed set.
    assert!((result.tc[5].value - 3.5277777777777777).abs() < 1e-12);
    assert!((result.acentric_factor[5] - -0.17984).abs() < 1e-15);
    assert!((result.cp_a[5] - 20.78615525).abs() < 1e-12);
    assert!((result.cp_a[4] - 44.03385045909606).abs() < 1e-9);
    assert!((result.cp_e[4] - 9.606228140972626e-11).abs() < 1e-20);
}

#[test]
fn no_helium_is_five_slots() {
    let result = bns_characterization(0.65, 0.02, 0.01, 0.01, 0.0, 0.0, "gas_condensate").unwrap();
    assert_eq!(result.component_count, 5);
    assert!((result.x[4] - 0.96).abs() < 1e-15);
    assert!((result.hydrocarbon_sg - 0.6231065182372569).abs() < 1e-12);
    assert!((result.tc[4].value - 202.39668867020146).abs() < 1e-9);
}

#[test]
fn a_bad_composition_is_refused() {
    assert!(bns_characterization(0.65, -0.01, 0.0, 0.0, 0.0, 0.0, "gas_condensate").is_err());
    assert!(bns_characterization(0.65, 0.5, 0.3, 0.3, 0.0, 0.0, "gas_condensate").is_err());
    assert!(bns_characterization(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "gas_condensate").is_err());
    assert!(bns_characterization(0.65, 0.0, 0.0, 0.0, 0.0, 0.0, "wet").is_err());
}
