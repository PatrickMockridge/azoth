use azoth_core::units::{kelvins, pascals};
use azoth_eos::mixture::RootSide;
use azoth_eos::saft_vr_mie_association::{MieAssociation, MieAssociationComponent, MieSiteScheme};
use azoth_eos::saft_vr_mie_phase::{parameters_of, phase_state_of_with_association};

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1.0e-300)
}

#[test]
fn water_roots_match_capture() {
    let (components, association) = parameters_of(&["water"]).unwrap();
    for (side, z, v, ln_phi, h_res, s_res) in [
        (
            RootSide::Vapour,
            0.933628096512747,
            0.00388130771197519,
            -0.0660857082278883,
            -1379.70807471770,
            -2.20994903302261,
        ),
        (
            RootSide::Liquid,
            0.00522825477885694,
            2.17350631039750e-05,
            0.790975392456938,
            -35219.6015556795,
            -77.0157380330683,
        ),
    ] {
        let state = phase_state_of_with_association(
            &components,
            &association,
            kelvins(500.0),
            pascals(1.0e6),
            &[1.0],
            side,
        )
        .unwrap();
        println!(
            "{side:?}: z={} v={} lnphi={} h={} s={}",
            state.z_factor, state.v.value, state.ln_phi[0], state.h_res.value, state.s_res.value
        );
        assert!(relative(state.z_factor, z) < 2.0e-5);
        assert!(relative(state.v.value, v) < 2.0e-5);
        assert!(relative(state.ln_phi[0], ln_phi) < 2.0e-5);
        assert!(relative(state.h_res.value, h_res) < 2.0e-4);
        assert!(relative(state.s_res.value, s_res) < 2.0e-4);
    }
}

#[test]
fn water_site_fractions_and_energy_match_capture() {
    let (components, association) = parameters_of(&["water"]).unwrap();
    for (v, fraction, helmholtz) in [
        (0.00388130771197519, 0.968494804787398, -0.0650382509103347),
        (2.17350631039750e-05, 0.272333279334127, -3.74758124296332),
    ] {
        let state = association.solve(&components, &[1.0], 500.0, v).unwrap();
        assert!(state.use_association);
        for x in &state.site_fractions {
            assert!(relative(*x, fraction) < 1.0e-10);
        }
        assert!(relative(state.helmholtz_rt, helmholtz) < 1.0e-10);
    }
}

#[test]
fn methane_water_mixture_matches_capture() {
    let (components, association) = parameters_of(&["methane", "water"]).unwrap();
    let state = phase_state_of_with_association(
        &components,
        &association,
        kelvins(500.0),
        pascals(5.0e6),
        &[0.9, 0.1],
        RootSide::Vapour,
    )
    .unwrap();
    assert!(relative(state.z_factor, 0.996644822204026) < 2.0e-5);
    assert!(relative(state.v.value, 0.000828656560137661) < 2.0e-5);
    assert!(relative(state.ln_phi[0], 0.00392724608935577) < 2.0e-5);
    assert!(relative(state.ln_phi[1], -0.0792458496764142) < 2.0e-5);
    assert!(relative(state.h_res.value, -335.123497438054) < 2.0e-4);
    assert!(relative(state.s_res.value, -0.633637339980602) < 2.0e-4);
}

#[test]
fn co2_with_sites_but_no_active_parameters_stays_non_associating() {
    let (components, association) = parameters_of(&["CO2"]).unwrap();
    assert!(!association.is_active());
    let state = phase_state_of_with_association(
        &components,
        &association,
        kelvins(300.0),
        pascals(1.0e6),
        &[1.0],
        RootSide::Vapour,
    )
    .unwrap();
    assert!(relative(state.z_factor, 0.951000573963094) < 2.0e-5);
    assert!(relative(state.v.value, 0.00237211746878832) < 2.0e-5);
    assert!(relative(state.ln_phi[0], -0.0476338056901234) < 2.0e-5);
}

#[test]
fn the_energy_falls_back_to_pcsaft_but_the_zero_bond_volume_has_no_strength() {
    let component = MieAssociationComponent::from_databank(
        2,
        MieSiteScheme::TwoB,
        3.0e-10,
        20_000.0,
        0.03,
        0.0,
        0.0,
    );
    assert!(component.active);
    assert_eq!(component.energy, 20_000.0);
    assert_eq!(component.volume, 0.0);

    let association = MieAssociation::new(vec![component]);
    assert!(association.is_active());
    let mie = azoth_eos::saft_vr_mie::MieComponent {
        m: 1.0,
        lambda_r: 12.0,
        lambda_a: 6.0,
        sigma: 3.0e-10,
        epsik: 200.0,
    };
    let state = association.solve(&[mie], &[1.0], 300.0, 1.0e-3).unwrap();
    assert!(state.site_fractions.iter().all(|x| *x == 1.0));
    assert_eq!(state.helmholtz_rt, 0.0);
}
