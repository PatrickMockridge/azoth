//! The eleven `System*` selector phase models against their probe capture
//! (`validation/neqsim/captures/cubic_selector_probe.tsv`).

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{
    pr_danesh_phase, pr_delft1998_phase, pr_gassem_phase, pr_lee_kesler_phase, pr_matcop_phase,
    pr78_phase, rk_phase, srk_matcop_phase, srk_phase, srk_schwartzentruber_phase,
    srk_twucoon_phase,
};

fn components() -> Vec<String> {
    vec!["methane".into(), "ethane".into(), "n-butane".into()]
}

fn state() -> (
    azoth_core::units::ThermodynamicTemperature,
    azoth_core::units::Pressure,
    [f64; 3],
) {
    (kelvins(300.0), pascals(5.0e6), [0.7, 0.2, 0.1])
}

macro_rules! check_gas {
    ($name:ident, $call:path, $z:expr, $phi:expr) => {
        #[test]
        fn $name() {
            let (t, p, x) = state();
            let result = $call(&components(), t, p, &x, "vapour").unwrap();
            assert!((result.z_factor - $z).abs() < 1e-9, "z {}", result.z_factor);
            for (got, want) in result.ln_phi.iter().zip($phi.iter()) {
                assert!((got - want).abs() < 1e-9, "ln_phi {got} {want}");
            }
        }
    };
}

check_gas!(
    srk_ternary_gas,
    srk_phase,
    0.7974355802510834,
    [
        -0.048287300224046474,
        -0.37297257234285464,
        -0.8985522263703926
    ]
);
check_gas!(
    pr78_ternary_gas,
    pr78_phase,
    0.7703458912003237,
    [
        -0.07261779183500751,
        -0.4099317518526777,
        -0.9590229623315271
    ]
);
check_gas!(
    pr_delft1998_ternary_gas,
    pr_delft1998_phase,
    0.7895332717090658,
    [
        -0.05681984165765758,
        -0.4011714753128896,
        -0.924684834410811
    ]
);
check_gas!(
    pr_gassem_ternary_gas,
    pr_gassem_phase,
    0.7719658171056648,
    [
        -0.07148857341705049,
        -0.40919294284979274,
        -0.9548764868433016
    ]
);
check_gas!(
    pr_danesh_ternary_gas,
    pr_danesh_phase,
    0.7803844117651169,
    [-0.06439787470041429, -0.4054408004290291, -0.94115272291846]
);
check_gas!(
    pr_matcop_ternary_gas,
    pr_matcop_phase,
    0.7704060616694813,
    [
        -0.07264082527273655,
        -0.40986302400950725,
        -0.9584972992723751
    ]
);
check_gas!(
    pr_lee_kesler_ternary_gas,
    pr_lee_kesler_phase,
    0.7703458912003237,
    [
        -0.07261779183500751,
        -0.4099317518526777,
        -0.9590229623315271
    ]
);
check_gas!(
    srk_matcop_ternary_gas,
    srk_matcop_phase,
    0.8353644103119157,
    [
        -0.01749660202663471,
        -0.3544977612783488,
        -0.8267952924748295
    ]
);
check_gas!(
    srk_schwartzentruber_ternary_gas,
    srk_schwartzentruber_phase,
    0.7979560042083408,
    [
        -0.04782904135482088,
        -0.37292803213286757,
        -0.8975257861940427
    ]
);
check_gas!(
    srk_twucoon_ternary_gas,
    srk_twucoon_phase,
    0.8137337165305932,
    [-0.03510720205065197, -0.365615851605018, -0.868447782265858]
);
check_gas!(
    rk_ternary_gas,
    rk_phase,
    0.7943009265747747,
    [
        -0.057711666735782395,
        -0.37338170586454705,
        -0.857727878269628
    ]
);

#[test]
fn pr_matcop_water_override() {
    // The class's water triple replaces the table's `MCPR1..3`.
    let result = pr_matcop_phase(
        &["water".to_string()],
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    assert!((result.z_factor - 0.000853087854308099).abs() < 1e-12);
    assert!((result.ln_phi[0] - -3.3423484607461322).abs() < 1e-9);
}

#[test]
fn delft_methane_branch() {
    let result = pr_delft1998_phase(
        &["methane".to_string()],
        kelvins(180.0),
        pascals(2.0e6),
        &[1.0],
        "vapour",
    )
    .unwrap();
    assert!((result.z_factor - 0.8126028793479945).abs() < 1e-9);
    assert!((result.ln_phi[0] - -0.1780264853515833).abs() < 1e-9);
}

#[test]
fn a_root_that_is_not_a_composition_is_refused() {
    let (t, p, _) = state();
    assert!(srk_phase(&components(), t, p, &[0.7, 0.2], "vapour").is_err());
    assert!(srk_phase(&components(), t, p, &[0.7, 0.2, 0.2], "vapour").is_err());
    assert!(rk_phase(&components(), t, p, &[0.7, 0.2, 0.1], "gas").is_err());
}
