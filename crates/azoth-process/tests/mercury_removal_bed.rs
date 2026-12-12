//! `process.mercury_removal_bed` against
//! `validation/neqsim/captures/mercury_removal_bed.tsv`.
//!
//! The kernel's arithmetic is here end to end: the translated density, the least-dense
//! phase, the NTU removal, the Ergun drop, the lifetime's two mercury bases, the mechanical
//! design and its four-row bill of materials.

use std::collections::BTreeMap;

use azoth_core::units::{Pressure, kelvins, pascals};
use azoth_process::executor::{Parameters, dispatch};
use azoth_process::palette_gen::PALETTE;
use azoth_process::{MercuryRemovalBedResult, Stream, load_palette_text, mercury_removal_bed};

const NAMES: [&str; 5] = ["methane", "ethane", "propane", "nitrogen", "mercury"];
const Z: [f64; 5] = [
    0.8585858577186002,
    0.07070707063564943,
    0.030303030272421184,
    0.04040404036322825,
    1.0101010090807062e-9,
];
const N: f64 = 756.1218297714505;

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let error = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        error <= tolerance,
        "{what}: {actual} against {expected}, relative error {error:.3e} > {tolerance:.3e}"
    );
}

#[allow(clippy::too_many_arguments)] // one per override the tests need
fn bed(
    degradation: Option<f64>,
    bypass: Option<f64>,
    utilisation: Option<f64>,
    calculate: Option<bool>,
    mechanical: Option<bool>,
    max_pressure: Option<Pressure>,
) -> MercuryRemovalBedResult {
    mercury_removal_bed(
        &NAMES.map(String::from),
        "srk",
        N,
        &Z,
        pascals(6_000_000.0),
        kelvins(303.15),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        degradation,
        bypass,
        utilisation,
        calculate,
        mechanical,
        None,
        max_pressure,
        None,
        None,
    )
    .expect("the captured reference state resolves")
}

#[test]
fn the_reference_bed_matches_the_capture() {
    let result = bed(None, None, None, None, None, None);
    close(result.outlet_n, 756.121829009741, 1e-12, "outlet_n");
    close(result.outlet_p.value, 5_978_987.93413403, 1e-12, "outlet_p");
    close(result.outlet_t.value, 303.15, 1e-12, "outlet_t");
    close(result.efficiency, 0.9973160368969963, 1e-12, "efficiency");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9973160368969963,
        1e-12,
        "removal_efficiency",
    );
    close(result.ntu, 5.920460806985192, 1e-12, "ntu");
    close(
        result.removed_moles,
        7.617095211285443e-7,
        1e-12,
        "removed_moles",
    );
    close(
        result.pressure_drop.value,
        21_012.06586597024,
        1e-12,
        "pressure_drop",
    );
    close(
        result.gas_density.value,
        49.251364692212086,
        1e-12,
        "gas_density",
    );
    close(
        result.gas_density_mol,
        2681.2823032667816,
        1e-12,
        "gas_density_mol",
    );
    close(
        result.viscosity.value,
        1.2925932631643724e-5,
        1e-12,
        "viscosity",
    );
    close(
        result.superficial_velocity.value,
        0.15957940275725038,
        1e-12,
        "velocity",
    );
    close(
        result.residence_time.value,
        10.026356612161873,
        1e-12,
        "residence",
    );
    close(
        result.rate_constant,
        0.5904897497665035,
        1e-12,
        "rate_constant",
    );
    close(
        result.bed_volume.value,
        7.0685834705770345,
        1e-12,
        "bed_volume",
    );
    close(
        result.sorbent_mass.value,
        4665.265090580843,
        1e-12,
        "sorbent_mass",
    );
    close(
        result.inlet_mercury_moles,
        7.637594232400921e-7,
        1e-12,
        "inlet_mercury",
    );
    close(
        result.bed_lifetime.expect("the lifetime exists").value,
        422_939.229680222 * 3600.0,
        1e-12,
        "bed_lifetime",
    );
    close(result.average_loading, 0.0, 0.0, "average_loading");
    close(result.bed_utilisation, 0.0, 0.0, "bed_utilisation");
    assert!(!result.breakthrough_occurred);
    assert!(result.bill_of_materials.is_empty());
}

#[test]
fn the_density_is_the_translated_one() {
    let result = bed(None, None, None, None, None, None);
    // The captured phase-0 molar mass, and the translation the class's physical-properties
    // density applies: `kg/m3 = mol/m3 * M`.
    close(
        result.gas_density_mol,
        2681.2823032667816,
        1e-12,
        "gas_density_mol",
    );
    close(
        result.gas_density.value,
        49.251364692212086,
        1e-12,
        "gas_density",
    );
    let molar_mass = result.gas_density.value / result.gas_density_mol;
    close(molar_mass, 0.018368586042657994, 1e-10, "molar_mass");
    // `P/(ZRT)` at the captured state is 2674.35; the translated density is 2681.28.
    let untranslated = 6_000_000.0 / (0.8901043180538641 * 8.3144621 * 303.15);
    assert!(
        result.gas_density_mol > untranslated * 1.002,
        "the Peneloux translation must move the density above the cubic's"
    );
}

#[test]
fn a_degraded_bed_removes_less() {
    let result = bed(Some(0.001), None, None, None, None, None);
    close(result.efficiency, 0.005902969414959269, 1e-12, "efficiency");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.005902969414959158,
        1e-12,
        "removal_efficiency",
    );
    close(result.ntu, 0.005920460806985192, 1e-12, "ntu");
    close(
        result.removed_moles,
        4.508448515773196e-9,
        1e-12,
        "removed_moles",
    );
    close(result.outlet_n, 756.121829766942, 1e-12, "outlet_n");
    close(
        result.bed_lifetime.expect("the lifetime exists").value,
        422.939229680222 * 3600.0,
        1e-12,
        "bed_lifetime",
    );
}

#[test]
fn the_setter_clamps_are_the_classes() {
    let result = bed(Some(-0.2), Some(2.0), Some(0.0), None, None, None);
    close(result.efficiency, 0.0, 0.0, "efficiency");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.0,
        0.0,
        "removal_efficiency",
    );
    close(result.removed_moles, 0.0, 0.0, "removed_moles");
    close(result.outlet_n, N, 1e-15, "outlet_n");
    close(
        result.bed_lifetime.expect("the lifetime exists").value,
        0.0,
        0.0,
        "bed_lifetime",
    );
}

#[test]
fn a_fluid_without_mercury_has_no_efficiency_or_lifetime() {
    let names: Vec<String> = NAMES[..4].iter().map(|name| (*name).to_string()).collect();
    let z = [
        0.8585858585858586,
        0.0707070707070707,
        0.030303030303030304,
        0.04040404040404041,
    ];
    let result = mercury_removal_bed(
        &names,
        "srk",
        756.1218373485694,
        &z,
        pascals(6_000_000.0),
        kelvins(303.15),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("a mercury-free gas is a valid feed");
    assert!(result.removal_efficiency.is_none());
    assert!(result.bed_lifetime.is_none());
    close(result.removed_moles, 0.0, 0.0, "removed_moles");
    close(result.outlet_n, 756.1218373485694, 1e-15, "outlet_n");
    close(
        result.pressure_drop.value,
        21_012.066084519854,
        1e-10,
        "pressure_drop",
    );
}

#[test]
fn the_drop_can_be_switched_off() {
    let result = bed(None, None, None, Some(false), None, None);
    close(result.pressure_drop.value, 0.0, 0.0, "pressure_drop");
    close(result.outlet_p.value, 6_000_000.0, 1e-15, "outlet_p");
    close(result.efficiency, 0.9973160368969963, 1e-12, "efficiency");
}

#[test]
fn a_two_phase_inlet_reads_the_least_dense_phase() {
    let names = [
        "methane", "ethane", "propane", "nitrogen", "n-hexane", "mercury",
    ]
    .map(String::from);
    let z = [
        0.5999999994,
        0.06999999993,
        0.049999999950000006,
        0.019999999980000002,
        0.25999999974000004,
        9.999999990000001e-10,
    ];
    let result = mercury_removal_bed(
        &names,
        "srk",
        376.37388345072145,
        &z,
        pascals(3_000_000.0),
        kelvins(250.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the two-phase state resolves");
    close(
        result.gas_density.value,
        28.633256284344696,
        1e-10,
        "gas_density",
    );
    close(
        result.gas_density_mol,
        1626.6317753546737,
        1e-10,
        "gas_density_mol",
    );
    close(
        result.viscosity.value,
        1.04171162473991e-5,
        1e-10,
        "viscosity",
    );
    close(result.efficiency, 0.5834955072268374, 1e-12, "efficiency");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.5834955072268373,
        1e-12,
        "removal_efficiency",
    );
    close(
        result.removed_moles,
        2.1961246981140084e-7,
        1e-12,
        "removed_moles",
    );
    close(
        result.inlet_mercury_moles,
        3.763738830743476e-7,
        1e-12,
        "inlet_mercury",
    );
    close(
        result.pressure_drop.value,
        8_341.41787200119,
        1e-12,
        "pressure_drop",
    );
    close(
        result.bed_lifetime.expect("the lifetime exists").value,
        11_322_208.365962181 * 3600.0,
        1e-10,
        "bed_lifetime",
    );
}

#[test]
fn the_design_at_60_bara_matches_the_capture() {
    let result = bed(
        None,
        None,
        None,
        None,
        Some(true),
        Some(pascals(6_000_000.0)),
    );
    close(
        result.design_pressure.expect("design ran").value,
        6_600_000.0,
        1e-12,
        "design_pressure",
    );
    close(
        result.wall_thickness.expect("design ran").value,
        0.04345345213536409,
        1e-12,
        "wall_thickness",
    );
    close(
        result.outer_diameter.expect("design ran").value,
        1.5869069042707282,
        1e-12,
        "outer_diameter",
    );
    close(
        result.tantan_length.expect("design ran").value,
        5.5,
        1e-12,
        "tantan_length",
    );
    close(
        result.vessel_shell_weight.expect("design ran").value,
        11_471.71136373612,
        1e-12,
        "vessel_shell_weight",
    );
    close(
        result.internals_weight.expect("design ran").value,
        383.2632545290422,
        1e-12,
        "internals_weight",
    );
    close(
        result.sorbent_charge_weight.expect("design ran").value,
        4665.265090580843,
        1e-12,
        "sorbent_charge_weight",
    );
    close(
        result.nozzle_weight.expect("design ran").value,
        573.585568186806,
        1e-12,
        "nozzle_weight",
    );
    close(
        result.piping_weight.expect("design ran").value,
        4588.684545494448,
        1e-12,
        "piping_weight",
    );
    close(
        result.structural_weight.expect("design ran").value,
        1147.171136373612,
        1e-12,
        "structural_weight",
    );
    close(
        result.electrical_weight.expect("design ran").value,
        917.7369090988896,
        1e-12,
        "electrical_weight",
    );
    close(
        result.dry_weight.expect("design ran").value,
        12_428.560186451967,
        1e-12,
        "dry_weight",
    );
    close(
        result.total_skid_weight.expect("design ran").value,
        19_082.152777418916,
        1e-12,
        "total_skid_weight",
    );
    close(
        result.module_width.expect("design ran").value,
        3.0,
        1e-12,
        "module_width",
    );
    close(
        result.module_length.expect("design ran").value,
        3.75,
        1e-12,
        "module_length",
    );
    close(
        result.module_height.expect("design ran").value,
        6.5,
        1e-12,
        "module_height",
    );

    let bom = &result.bill_of_materials;
    assert_eq!(bom.len(), 4, "the class's four rows");
    assert_eq!(bom[0].item, "Pressure Vessel Shell");
    assert_eq!(bom[0].material, "SA-516-70");
    close(
        bom[0].weight_kg.value,
        11_471.71136373612,
        1e-12,
        "bom shell",
    );
    assert_eq!(bom[1].item, "Sorbent Charge (PuraSpec)");
    assert_eq!(bom[1].material, "PuraSpec");
    close(
        bom[1].weight_kg.value,
        4665.265090580843,
        1e-12,
        "bom sorbent",
    );
    assert_eq!(bom[2].item, "Support Grids and Distribution Plates");
    assert_eq!(bom[2].material, "SS316L");
    close(
        bom[2].weight_kg.value,
        383.2632545290422,
        1e-12,
        "bom internals",
    );
    assert_eq!(bom[3].item, "Inlet/Outlet Nozzles");
    assert_eq!(bom[3].material, "SA-516-70");
    close(
        bom[3].weight_kg.value,
        573.585568186806,
        1e-12,
        "bom nozzles",
    );
}

#[test]
fn design_outputs_are_absent_without_the_flag() {
    let result = bed(None, None, None, None, None, None);
    assert!(result.design_pressure.is_none());
    assert!(result.wall_thickness.is_none());
    assert!(result.total_skid_weight.is_none());
    assert!(result.bill_of_materials.is_empty());
}

#[test]
fn a_design_input_without_the_flag_is_refused() {
    let error = mercury_removal_bed(
        &NAMES.map(String::from),
        "srk",
        N,
        &Z,
        pascals(6_000_000.0),
        kelvins(303.15),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some("PuraSpec"),
        None,
        None,
        None,
    )
    .expect_err("a design input without the flag is refused");
    assert!(error.to_string().contains("mechanical_design"));
}

#[test]
fn a_non_positive_geometry_is_refused() {
    let error = mercury_removal_bed(
        &NAMES.map(String::from),
        "srk",
        N,
        &Z,
        pascals(6_000_000.0),
        kelvins(303.15),
        Some(azoth_core::units::meters(0.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("a zero diameter is refused");
    assert!(matches!(error, azoth_core::AzothError::OutOfRange { .. }));
}

#[test]
fn the_unit_op_and_the_model_are_one_arithmetic() {
    let specs = load_palette_text(PALETTE).expect("the palette parses");
    let spec = specs
        .iter()
        .find(|entry| entry.id == "unit_ops.mercury_removal_bed")
        .expect("the bed is a palette entry");
    let mut values = BTreeMap::new();
    values.insert("eos".to_string(), toml::Value::String("srk".to_string()));
    let parameters = Parameters::new(spec, &values);
    let feed = Stream::from_pt(
        NAMES.map(String::from).to_vec(),
        Z.to_vec(),
        N,
        pascals(6_000_000.0),
        kelvins(303.15),
    )
    .expect("the inlet stream resolves");
    let outcome =
        dispatch("unit_ops.mercury_removal_bed", &[feed], &parameters).expect("the unit op runs");
    let model = bed(None, None, None, None, None, None);
    let outlet = &outcome.streams[0];
    close(outlet.n, model.outlet_n, 1e-15, "outlet_n");
    close(outlet.p.value, model.outlet_p.value, 1e-15, "outlet_p");
    close(outlet.t.value, model.outlet_t.value, 1e-15, "outlet_t");
    for (actual, expected) in outlet.z.iter().zip(&model.outlet_z) {
        close(*actual, *expected, 1e-14, "outlet_z");
    }
    let result = outcome
        .result
        .as_ref()
        .expect("the unit op publishes its result");
    close(
        result["efficiency"].as_f64().expect("a number"),
        model.efficiency,
        1e-15,
        "efficiency",
    );
    close(
        result["pressure_drop"]["magnitude_si"]
            .as_f64()
            .expect("a number"),
        model.pressure_drop.value,
        1e-15,
        "pressure_drop",
    );
}
