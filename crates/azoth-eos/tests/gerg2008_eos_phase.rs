//! Spec-driven tests for the `eos.gerg2008_eos_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{gerg2008_eos_phase, gerg2008_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.gerg2008_eos_phase";

fn names(case: &azoth_core::spec::TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = gerg2008_eos_phase(
            &names(case),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            case.vector("z").expect("z"),
            common::input_str(case, "gerg_model"),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("molar_volume", result.molar_volume.value),
            ("u", result.u.value),
            ("h", result.h.value),
            ("s", result.s.value),
            ("cv", result.cv.value),
            ("cp", result.cp.value),
            ("g", result.g.value),
            ("w", result.w.value),
            ("kappa", result.kappa),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual,
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        if let Some(expected) = case.expected_vector("ln_phi") {
            for (i, (&got, &want)) in result.ln_phi.iter().zip(expected).enumerate() {
                common::assert_close(
                    got,
                    want,
                    case.tolerance,
                    &format!("{context} (ln_phi[{i}])"),
                );
            }
        }
        common::assert_consistent(&result, context);
    }
}

/// **The vapour root is the equation model's root.** The surface selects the same gas
/// root as `eos.gerg2008_phase`, so every caloric output is bit-for-bit that model's.
#[test]
fn the_vapour_root_is_the_equation_models_root() {
    let states: [(&[&str], &[f64], f64, f64); 4] = [
        (&["methane"], &[1.0], 298.15, 1.0e6),
        (&["methane", "hydrogen"], &[0.85, 0.15], 298.15, 1.0e6),
        (&["methane", "ethane"], &[0.8, 0.2], 298.15, 1.0e6),
        (
            &["methane", "CO2", "ethane"],
            &[0.7, 0.2, 0.1],
            293.15,
            5.0e6,
        ),
    ];
    for (names, z, t, p) in states {
        let components: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
        let equation =
            gerg2008_phase(&components, kelvins(t), pascals(p), z).expect("the equation");
        let surface =
            gerg2008_eos_phase(&components, kelvins(t), pascals(p), z, "standard", "vapour")
                .expect("the surface");
        assert_eq!(equation.z_factor, surface.z_factor, "{names:?} at {t} K");
        assert_eq!(equation.u.value, surface.u.value, "{names:?} at {t} K");
        assert_eq!(equation.h.value, surface.h.value, "{names:?} at {t} K");
        assert_eq!(equation.s.value, surface.s.value, "{names:?} at {t} K");
        assert_eq!(equation.cv.value, surface.cv.value, "{names:?} at {t} K");
        assert_eq!(equation.cp.value, surface.cp.value, "{names:?} at {t} K");
        assert_eq!(equation.g.value, surface.g.value, "{names:?} at {t} K");
    }
}

/// **The liquid root is the dense one.** At 230 K and 18 bar the 50/50 methane/ethane
/// mixture has both roots; the liquid request is the high-density branch the solver's
/// hidden-root recovery finds, and its molar volume is an order of magnitude smaller.
#[test]
fn the_liquid_root_is_the_dense_one() {
    let components = vec!["methane".to_string(), "ethane".to_string()];
    let z = [0.5, 0.5];
    let vapour = gerg2008_eos_phase(
        &components,
        kelvins(230.0),
        pascals(1.8e6),
        &z,
        "standard",
        "vapour",
    )
    .expect("the vapour root");
    let liquid = gerg2008_eos_phase(
        &components,
        kelvins(230.0),
        pascals(1.8e6),
        &z,
        "standard",
        "liquid",
    )
    .expect("the liquid root");
    assert!(liquid.molar_volume.value * 5.0 < vapour.molar_volume.value);
    assert!(liquid.z_factor < vapour.z_factor);
}

/// The parameter sets are inputs: the hydrogen extension moves a methane/hydrogen state,
/// and ammonia is accepted only by the ammonia set.
#[test]
fn the_parameter_sets_are_selectable() {
    let components = vec!["methane".to_string(), "hydrogen".to_string()];
    let z = [0.85, 0.15];
    let standard = gerg2008_eos_phase(
        &components,
        kelvins(298.15),
        pascals(1.0e6),
        &z,
        "standard",
        "vapour",
    )
    .expect("the standard set");
    let hydrogen = gerg2008_eos_phase(
        &components,
        kelvins(298.15),
        pascals(1.0e6),
        &z,
        "hydrogen_enhanced",
        "vapour",
    )
    .expect("the hydrogen set");
    assert_ne!(standard.z_factor, hydrogen.z_factor);

    let ammonia = vec!["ammonia".to_string()];
    assert!(
        gerg2008_eos_phase(
            &ammonia,
            kelvins(300.0),
            pascals(5.0e5),
            &[1.0],
            "standard",
            "vapour"
        )
        .is_err()
    );
    let extended = gerg2008_eos_phase(
        &ammonia,
        kelvins(300.0),
        pascals(5.0e5),
        &[1.0],
        "ammonia_extended",
        "liquid",
    )
    .expect("the ammonia set");
    assert!(extended.z_factor > 0.0);
}

/// Unknown names, out-of-set components, a short composition, a non-unit sum, a
/// non-positive state and an unknown enum value are refused.
#[test]
fn the_refusals() {
    use azoth_core::AzothError;

    let methane = vec!["methane".to_string()];
    let ammonia = vec!["ammonia".to_string()];
    for error in [
        gerg2008_eos_phase(
            &["unobtainium".to_string()],
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
            "standard",
            "vapour",
        )
        .expect_err("not a GERG component"),
        gerg2008_eos_phase(
            &ammonia,
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
            "standard",
            "vapour",
        )
        .expect_err("ammonia is not in the standard set"),
        gerg2008_eos_phase(
            &ammonia,
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
            "hydrogen_enhanced",
            "vapour",
        )
        .expect_err("ammonia is not in the hydrogen set"),
        gerg2008_eos_phase(
            &methane,
            kelvins(300.0),
            pascals(1.0e6),
            &[0.9, 0.1],
            "standard",
            "vapour",
        )
        .expect_err("two fractions for one component"),
        gerg2008_eos_phase(
            &methane,
            kelvins(300.0),
            pascals(1.0e6),
            &[0.9],
            "standard",
            "vapour",
        )
        .expect_err("the composition does not sum to one"),
        gerg2008_eos_phase(
            &methane,
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
            "unobtainium",
            "vapour",
        )
        .expect_err("not a parameter set"),
        gerg2008_eos_phase(
            &methane,
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
            "standard",
            "supercritical",
        )
        .expect_err("not a density root"),
    ] {
        assert!(
            matches!(error, AzothError::InvalidInput { .. }),
            "{error:?}"
        );
    }

    let error = gerg2008_eos_phase(
        &methane,
        kelvins(0.0),
        pascals(1.0e6),
        &[1.0],
        "standard",
        "vapour",
    )
    .expect_err("zero kelvin");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
