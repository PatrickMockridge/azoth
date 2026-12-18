//! `process.mercury_removal_bed` against
//! `validation/neqsim/captures/mercury_removal_bed.tsv`.
//!
//! The kernel's arithmetic is here end to end: the translated density, the least-dense
//! phase, the NTU removal, the Ergun drop, the lifetime's two mercury bases, the mechanical
//! design and its four-row bill of materials.

use std::collections::BTreeMap;

use azoth_core::units::{
    Length, MolarEnergy, Pressure, Time, hours, joules_per_mole, kelvins, meters, pascals, seconds,
};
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
    .expect("the captured reference state resolves")
}

#[test]
fn the_reference_bed_matches_the_capture() {
    let result = bed(None, None, None, None, None, None);
    close(result.outlet_n, 756.121829009741, 1e-12, "outlet_n");
    close(result.outlet_p.value, 5_978_987.93413403, 1e-12, "outlet_p");
    close(result.outlet_t.value, 303.15, 1e-12, "outlet_t");
    close(
        result.efficiency.expect("steady path"),
        0.9973160368969963,
        1e-12,
        "efficiency",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9973160368969963,
        1e-12,
        "removal_efficiency",
    );
    close(
        result.ntu.expect("steady path"),
        5.920460806985192,
        1e-12,
        "ntu",
    );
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
        result.residence_time.expect("steady path").value,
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
    close(
        result.efficiency.expect("steady path"),
        0.005902969414959269,
        1e-12,
        "efficiency",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.005902969414959158,
        1e-12,
        "removal_efficiency",
    );
    close(
        result.ntu.expect("steady path"),
        0.005920460806985192,
        1e-12,
        "ntu",
    );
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
    close(
        result.efficiency.expect("steady path"),
        0.0,
        0.0,
        "efficiency",
    );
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
    close(
        result.efficiency.expect("steady path"),
        0.9973160368969963,
        1e-12,
        "efficiency",
    );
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
    close(
        result.efficiency.expect("steady path"),
        0.5834955072268374,
        1e-12,
        "efficiency",
    );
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
        model.efficiency.expect("steady path"),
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

/// The trailing fourteen optional inputs, so each test states only what it changes.
#[derive(Clone, Copy, Default)]
struct Extras<'a> {
    bed_diameter: Option<Length>,
    time_step: Option<Time>,
    number_of_cells: Option<f64>,
    preload_fraction: Option<f64>,
    cell_loading: Option<&'a [f64]>,
    cell_mercury_concentration: Option<&'a [f64]>,
    elapsed_time_hours: Option<Time>,
    breakthrough_occurred: Option<bool>,
    breakthrough_time_hours: Option<Time>,
    contaminant: Option<&'a str>,
    contaminant_saturation_mole_fraction: Option<f64>,
    pore_radius: Option<Length>,
    pore_type: Option<&'a str>,
    dubinin_energy: Option<MolarEnergy>,
    dubinin_affinity: Option<f64>,
}

fn call(
    names: &[String],
    z: &[f64],
    n: f64,
    p: f64,
    t: f64,
    extras: &Extras<'_>,
) -> azoth_core::Result<MercuryRemovalBedResult> {
    mercury_removal_bed(
        names,
        "srk",
        n,
        z,
        pascals(p),
        kelvins(t),
        extras.bed_diameter,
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
        extras.time_step,
        extras.number_of_cells,
        extras.preload_fraction,
        extras.cell_loading,
        extras.cell_mercury_concentration,
        extras.elapsed_time_hours,
        extras.breakthrough_occurred,
        extras.breakthrough_time_hours,
        extras.contaminant,
        extras.contaminant_saturation_mole_fraction,
        extras.pore_radius,
        extras.pore_type,
        extras.dubinin_energy,
        extras.dubinin_affinity,
    )
}

const FLUID_B_NAMES: [&str; 8] = [
    "methane", "ethane", "propane", "n-butane", "nitrogen", "CO2", "methanol", "mercury",
];
const FLUID_B_200_N: f64 = 1419.997946049477;
const FLUID_B_200_Z: [f64; 8] = [
    0.831554301005849,
    0.09250787456177538,
    0.04371251215556419,
    0.013723695676746896,
    0.006099420300776399,
    0.012198840601552798,
    2.0335468096207237e-4,
    1.016773404810362e-9,
];
const FLUID_B_CONDENSING_N: f64 = 1415.772824719442;
const FLUID_B_CONDENSING_Z: [f64; 8] = [
    0.8276645126008515,
    0.09207514748982579,
    0.043508036725961624,
    0.013659499902336792,
    0.0060708888454830195,
    0.012141777690966039,
    0.00488013572788024,
    1.0166949433083833e-9,
];
const FLUID_B_APPLY_N: f64 = 1418.8012695986401;
const FLUID_B_APPLY_Z: [f64; 8] = [
    0.830454952119451,
    0.09238557535803182,
    0.04365472242192713,
    0.013705552388279448,
    0.006091356617013088,
    0.012182713234026176,
    0.0015251268445200523,
    1.0167512296800349e-9,
];

fn fluid_a(extras: &Extras<'_>) -> MercuryRemovalBedResult {
    call(&NAMES.map(String::from), &Z, N, 6_000_000.0, 303.15, extras)
        .expect("the captured reference state resolves")
}

fn fluid_b(names: &[String], z: &[f64], n: f64, extras: &Extras<'_>) -> MercuryRemovalBedResult {
    let mut extras = *extras;
    // The contaminant capture's bed is 2.0 m in diameter (the class test's `runBed`).
    extras.bed_diameter = Some(meters(2.0));
    call(names, z, n, 11_500_000.0, 288.15, &extras).expect("the contaminant state resolves")
}

#[test]
fn a_fresh_five_cell_step_matches_the_capture() {
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        ..Extras::default()
    };
    let result = fluid_a(&extras);
    close(result.outlet_n, 756.1218290076914, 1e-12, "outlet_n");
    close(result.outlet_p.value, 5_978_987.93413403, 1e-12, "outlet_p");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9999995390039423,
        1e-12,
        "removal_efficiency",
    );
    assert!(result.efficiency.is_none());
    assert!(result.ntu.is_none());
    assert!(result.residence_time.is_none());
    close(
        result.pressure_drop.value,
        21_012.06586597024,
        1e-12,
        "pressure_drop",
    );
    close(
        result.average_loading,
        1.9665753377911357e-9,
        1e-12,
        "average_loading",
    );
    close(
        result.bed_utilisation,
        1.9665753377911356e-8,
        1e-12,
        "bed_utilisation",
    );
    assert_eq!(result.cell_loading.len(), 5);
    assert_eq!(result.cell_mercury_concentration.len(), 5);
    close(
        result.cell_loading[0],
        9.315697426109706e-9,
        1e-12,
        "cell_loading[0]",
    );
    close(
        result.cell_mercury_concentration[0],
        2.9360031311773696e-8,
        1e-12,
        "cell_concentration[0]",
    );
    close(result.elapsed_time_hours.value, 60.0, 1e-12, "elapsed");
    assert!(!result.breakthrough_occurred);
    assert!(result.breakthrough_time_hours.is_none());
}

#[test]
fn a_carried_second_step_matches_the_capture() {
    let loading = [
        9.315697426109706e-9,
        4.90001306139554e-10,
        2.575441124534275e-11,
        1.3525709866793186e-12,
        7.097447439659524e-14,
    ];
    let concentration = [
        2.9360031311773696e-8,
        1.5867038184322162e-9,
        8.575020976635717e-11,
        4.634197236071905e-12,
        2.5044584820813846e-13,
    ];
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        cell_loading: Some(&loading),
        cell_mercury_concentration: Some(&concentration),
        elapsed_time_hours: Some(seconds(60.0)),
        breakthrough_occurred: Some(false),
        ..Extras::default()
    };
    let result = fluid_a(&extras);
    close(
        result.average_loading,
        3.936912654857158e-9,
        1e-12,
        "average_loading",
    );
    close(
        result.cell_loading[0],
        1.8634972732366403e-8,
        1e-12,
        "cell_loading[0]",
    );
    close(
        result.cell_mercury_concentration[0],
        2.9360069572753503e-8,
        1e-12,
        "cell_concentration[0]",
    );
    close(result.elapsed_time_hours.value, 120.0, 1e-12, "elapsed");
    close(result.outlet_n, 756.1218290076914, 1e-12, "outlet_n");
}

#[test]
fn a_preloaded_bed_removes_less() {
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        preload_fraction: Some(0.5),
        ..Extras::default()
    };
    let result = fluid_a(&extras);
    close(
        result.average_loading,
        0.05000000187217779,
        1e-12,
        "average_loading",
    );
    close(
        result.bed_utilisation,
        0.5000000187217779,
        1e-12,
        "bed_utilisation",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9760365743555416,
        1e-12,
        "removal_efficiency",
    );
    close(result.outlet_n, 756.1218290259934, 1e-12, "outlet_n");
    assert!(result.breakthrough_occurred);
    close(
        result.breakthrough_time_hours.expect("breakthrough").value,
        0.0,
        0.0,
        "breakthrough_time",
    );
}

#[test]
fn breakthrough_is_timed_before_the_step() {
    let loading = [0.1; 5];
    let concentration = [
        2.334597388557853e-8,
        1.002268033483972e-9,
        4.302665305044939e-11,
        1.847100257270043e-12,
        7.929455012332487e-14,
    ];
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        cell_loading: Some(&loading),
        cell_mercury_concentration: Some(&concentration),
        elapsed_time_hours: Some(hours(10.0)),
        breakthrough_occurred: Some(false),
        ..Extras::default()
    };
    let result = fluid_a(&extras);
    assert!(result.breakthrough_occurred);
    close(
        result.breakthrough_time_hours.expect("breakthrough").value,
        10.0 * 3600.0,
        1e-12,
        "breakthrough_time",
    );
    close(
        result.elapsed_time_hours.value,
        (10.0 + 60.0 / 3600.0) * 3600.0,
        1e-12,
        "elapsed",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.0,
        0.0,
        "removal_efficiency",
    );
    close(result.outlet_n, N, 1e-15, "outlet_n");
    close(
        result.cell_mercury_concentration[0],
        543.2711279484977e-9,
        1e-12,
        "cell_concentration[0]",
    );
}

#[test]
fn a_fluid_without_mercury_passes_through_the_transient() {
    let names: Vec<String> = NAMES[..4].iter().map(|name| (*name).to_string()).collect();
    let z = [
        0.8585858585858586,
        0.07070707070707072,
        0.030303030303030304,
        0.0404040404040404,
    ];
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        ..Extras::default()
    };
    let result = call(&names, &z, 756.1218373485694, 6_000_000.0, 303.15, &extras)
        .expect("a mercury-free feed is valid");
    assert!(result.removal_efficiency.is_none());
    assert!(result.bed_lifetime.is_none());
    close(result.pressure_drop.value, 0.0, 0.0, "pressure_drop");
    close(result.outlet_p.value, 6_000_000.0, 1e-15, "outlet_p");
    close(result.elapsed_time_hours.value, 60.0, 1e-12, "elapsed");
    assert_eq!(result.cell_loading, vec![0.0; 5]);
    assert_eq!(result.cell_mercury_concentration, vec![0.0; 5]);
}

#[test]
fn the_default_grid_is_fifty_cells() {
    let extras = Extras {
        time_step: Some(seconds(60.0)),
        ..Extras::default()
    };
    let result = fluid_a(&extras);
    assert_eq!(result.cell_loading.len(), 50);
    close(
        result.average_loading,
        1.916_550_879_673_405e-9,
        1e-12,
        "average_loading",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9978550845055001,
        1e-12,
        "removal_efficiency",
    );
    close(result.outlet_n, 756.1218290093293, 1e-12, "outlet_n");
}

#[test]
fn a_mesoporous_screen_uses_the_kelvin_branch() {
    let extras = Extras {
        contaminant: Some("methanol"),
        contaminant_saturation_mole_fraction: Some(0.005180121759312923),
        pore_radius: Some(meters(6.0e-9)),
        pore_type: Some("cylindrical"),
        dubinin_energy: Some(joules_per_mole(8000.0)),
        dubinin_affinity: Some(1.0),
        ..Extras::default()
    };
    let result = fluid_b(
        &FLUID_B_NAMES.map(String::from),
        &FLUID_B_200_Z,
        FLUID_B_200_N,
        &extras,
    );
    close(result.outlet_n, 1419.9979446059856, 1e-9, "outlet_n");
    close(
        result.outlet_p.value,
        11_490_031.808462337,
        1e-9,
        "outlet_p",
    );
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9997749508747763,
        1e-9,
        "removal_efficiency",
    );
    close(
        result.pressure_drop.value,
        9968.19153766276,
        1e-9,
        "pressure_drop",
    );
    assert_eq!(result.contaminant_component.as_deref(), Some("methanol"));
    close(
        result.contaminant_mole_fraction.expect("screen ran"),
        2.0335468116879148e-4,
        1e-9,
        "contaminant_mole_fraction",
    );
    close(
        result.contaminant_relative_saturation.expect("screen ran"),
        0.03925673770181107,
        1e-9,
        "relative_saturation",
    );
    close(
        result.contaminant_kelvin_onset.expect("screen ran"),
        0.8882757719332964,
        1e-9,
        "kelvin_onset",
    );
    close(
        result
            .contaminant_max_allowable_mole_fraction
            .expect("screen ran"),
        0.004601376654462152,
        1e-9,
        "max_allowable",
    );
    close(
        result
            .contaminant_pore_filling_fraction
            .expect("screen ran"),
        0.0,
        0.0,
        "filling",
    );
    assert_eq!(result.contaminant_mechanism.as_deref(), Some("kelvin"));
    assert_eq!(result.contaminant_condensation_expected, Some(false));
    close(
        result.contaminant_max_allowable_ppm.expect("screen ran"),
        4601.376654462152,
        1e-9,
        "ppm",
    );
    close(
        result.contaminant_applied_degradation.expect("screen ran"),
        1.0,
        1e-9,
        "applied_degradation",
    );
}

#[test]
fn a_one_nanometre_pore_uses_dubinin_filling() {
    let extras = Extras {
        contaminant: Some("methanol"),
        contaminant_saturation_mole_fraction: Some(0.005180121759312923),
        pore_radius: Some(meters(1.0e-9)),
        pore_type: Some("cylindrical"),
        dubinin_energy: Some(joules_per_mole(8000.0)),
        dubinin_affinity: Some(1.0),
        ..Extras::default()
    };
    let result = fluid_b(
        &FLUID_B_NAMES.map(String::from),
        &FLUID_B_200_Z,
        FLUID_B_200_N,
        &extras,
    );
    assert_eq!(
        result.contaminant_mechanism.as_deref(),
        Some("micropore-filling")
    );
    close(
        result
            .contaminant_pore_filling_fraction
            .expect("screen ran"),
        0.3905832319704638,
        1e-9,
        "filling",
    );
    close(
        result
            .contaminant_max_allowable_mole_fraction
            .expect("screen ran"),
        1.6008257017482502e-5,
        1e-9,
        "max_allowable",
    );
    assert_eq!(result.contaminant_condensation_expected, Some(true));
    close(
        result.contaminant_applied_degradation.expect("screen ran"),
        0.6094167680295362,
        1e-9,
        "applied_degradation",
    );
}

#[test]
fn a_condensing_feed_fills_the_pore() {
    let extras = Extras {
        contaminant: Some("methanol"),
        contaminant_saturation_mole_fraction: Some(0.005180121759312923),
        pore_radius: Some(meters(6.0e-9)),
        pore_type: Some("cylindrical"),
        dubinin_energy: Some(joules_per_mole(8000.0)),
        dubinin_affinity: Some(1.0),
        ..Extras::default()
    };
    let result = fluid_b(
        &FLUID_B_NAMES.map(String::from),
        &FLUID_B_CONDENSING_Z,
        FLUID_B_CONDENSING_N,
        &extras,
    );
    close(
        result.contaminant_mole_fraction.expect("screen ran"),
        0.004880135732840849,
        1e-9,
        "mole_fraction",
    );
    close(
        result.contaminant_relative_saturation.expect("screen ran"),
        0.9420890009133949,
        1e-9,
        "relative_saturation",
    );
    close(
        result
            .contaminant_pore_filling_fraction
            .expect("screen ran"),
        1.0,
        0.0,
        "filling",
    );
    assert_eq!(result.contaminant_condensation_expected, Some(true));
    close(
        result.contaminant_applied_degradation.expect("screen ran"),
        0.0,
        0.0,
        "applied_degradation",
    );
}

#[test]
fn the_applied_degradation_is_one_minus_the_filling() {
    let extras = Extras {
        contaminant: Some("methanol"),
        contaminant_saturation_mole_fraction: Some(0.005180121759312923),
        pore_radius: Some(meters(1.0e-9)),
        pore_type: Some("cylindrical"),
        dubinin_energy: Some(joules_per_mole(8000.0)),
        dubinin_affinity: Some(1.0),
        ..Extras::default()
    };
    let result = fluid_b(
        &FLUID_B_NAMES.map(String::from),
        &FLUID_B_APPLY_Z,
        FLUID_B_APPLY_N,
        &extras,
    );
    close(
        result
            .contaminant_pore_filling_fraction
            .expect("screen ran"),
        0.8745099411887327,
        1e-9,
        "filling",
    );
    close(
        result.contaminant_applied_degradation.expect("screen ran"),
        0.1254900588112673,
        1e-9,
        "applied_degradation",
    );
    close(
        result.contaminant_mole_fraction.expect("screen ran"),
        0.0015251268460703884,
        1e-9,
        "mole_fraction",
    );
    close(result.outlet_n, 1418.801268156387, 1e-9, "outlet_n");
    close(
        result.removal_efficiency.expect("mercury present"),
        0.9997816901401444,
        1e-9,
        "removal_efficiency",
    );
}

#[test]
fn the_transient_and_screen_refusals() {
    let cells_only = Extras {
        number_of_cells: Some(5.0),
        ..Extras::default()
    };
    let error = call(
        &NAMES.map(String::from),
        &Z,
        N,
        6_000_000.0,
        303.15,
        &cells_only,
    )
    .expect_err("a transient input without a step is refused");
    assert!(error.to_string().contains("time_step"));

    let pore_only = Extras {
        pore_radius: Some(meters(6.0e-9)),
        ..Extras::default()
    };
    let error = call(
        &NAMES.map(String::from),
        &Z,
        N,
        6_000_000.0,
        303.15,
        &pore_only,
    )
    .expect_err("a pore input without a contaminant is refused");
    assert!(error.to_string().contains("contaminant"));

    let no_saturation = Extras {
        contaminant: Some("methanol"),
        ..Extras::default()
    };
    let error = call(
        &NAMES.map(String::from),
        &Z,
        N,
        6_000_000.0,
        303.15,
        &no_saturation,
    )
    .expect_err("a screen without a saturation fraction is refused");
    assert!(error.to_string().contains("saturation"));

    let short = [0.0; 4];
    let mismatch = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(5.0),
        cell_loading: Some(&short),
        cell_mercury_concentration: Some(&short),
        ..Extras::default()
    };
    let error = call(
        &NAMES.map(String::from),
        &Z,
        N,
        6_000_000.0,
        303.15,
        &mismatch,
    )
    .expect_err("a carried vector of the wrong length is refused");
    assert!(error.to_string().contains("number_of_cells"));

    let huge = Extras {
        time_step: Some(seconds(1.0e9)),
        number_of_cells: Some(2.0),
        ..Extras::default()
    };
    let error = call(&NAMES.map(String::from), &Z, N, 6_000_000.0, 303.15, &huge)
        .expect_err("the sub-step ceiling is refused");
    assert!(error.to_string().contains("safety ceiling"));

    let one_cell = Extras {
        time_step: Some(seconds(60.0)),
        number_of_cells: Some(1.0),
        ..Extras::default()
    };
    let result = fluid_a(&one_cell);
    assert_eq!(result.cell_loading.len(), 2);
}
