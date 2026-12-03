//! `characterization.wax_characterise` - the wax-forming split of a component slate.
//!
//! Spec: `specs/models/characterization/wax_characterise.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! # The class mutates a fluid; this returns the slate
//!
//! `WaxCharacterise.PedersenWaxModel.addTBPWax` adds `wax<name>` pseudo-components to a
//! `SystemInterface`, moves their moles out of the TBP and plus parents, and writes the
//! fusion data into every phase. The id takes the fluid's component rows and answers with
//! the post-state, which is what makes the re-split a function rather than a piece of
//! class state: feeding the answer back in is the class's own pair branch.
//!
//! # The three branches, in the class's order
//!
//! 1. a named wax former whose fusion data are the databank's placeholders is correlated;
//! 2. a `wax<name>` row re-splits the pair on its total moles;
//! 3. a TBP or plus row with no child gets one appended.
//!
//! **The two fusion multipliers enter at different places** - a new child's heat of fusion
//! reads the unmultiplied triple-point correlation the TBP constructor wrote, a named
//! former's reads the multiplied one - and the pair branch reads the child's input
//! temperature before overwriting it. That is the class's arithmetic, not a simplification
//! of it.

use azoth_core::units::{
    MassDensity, MolarEnergy, MolarMass, Pressure, ThermodynamicTemperature, joules_per_mole,
    kelvins, pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::WaxCharacteriseResult;

/// The class's `PedersenWaxModel` split parameters, `A`, `B` and `C`.
const SPLIT_A: f64 = 1.074;
const SPLIT_B: f64 = 6.584e-6;
const SPLIT_C: f64 = 0.1915;

/// `0.1426 / 0.238845`: the cal-per-mol fusion fit over the calorie, as the class states it.
const FUSION_PER_CALORIE: f64 = 0.1426 / 0.238845;

/// The databank's placeholder fusion data, tested by exact equality.
const PLACEHOLDER_TRIPLE_POINT: f64 = 273.0;
const PLACEHOLDER_HEAT_OF_FUSION: f64 = 6000.0;

/// `calcParaffinDensity`: the n-paraffin density at a molar mass, in g/cm3.
const PARAFFIN_INTERCEPT: f64 = 0.3915;
const PARAFFIN_SLOPE: f64 = 0.0675;

/// `calcPCwax`'s exponent.
const WAX_PRESSURE_EXPONENT: f64 = 3.46;

/// One component row of the slate.
///
/// The nine fields the split reads or writes. Every other property `addTBPfraction` gives a
/// new row - critical volume, acentric factor, parachor and the rest - belongs to
/// `characterization.tbp_fraction_component`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxFraction {
    /// The row's name; a split child is `wax` and its parent's.
    pub name: String,
    /// Its mole amount.
    pub moles: f64,
    /// Its molar mass, which the split reads in g/mol.
    pub molar_mass: MolarMass,
    /// Its normal liquid density, which the split reads in g/cm3.
    pub density: MassDensity,
    /// Its critical pressure, which a new child scales.
    pub critical_pressure: Pressure,
    /// Whether the row is a TBP or plus fraction.
    pub pseudo_component: bool,
    /// Whether the substance forms wax.
    pub wax_former: bool,
    /// Its triple-point temperature, where the table states one.
    pub triple_point_temperature: Option<ThermodynamicTemperature>,
    /// Its heat of fusion, where the table states one.
    pub heat_of_fusion: Option<MolarEnergy>,
}

/// One component row of the input slate.
///
/// The same nine fields the answer carries. The record the bridge reads and the row class the
/// result answers with cannot share a name, so the input has its own type; the kernel converts
/// one into the other as it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxFractionRow {
    /// The row's name.
    pub name: String,
    /// Its mole amount.
    pub moles: f64,
    /// Its molar mass.
    pub molar_mass: MolarMass,
    /// Its normal liquid density.
    pub density: MassDensity,
    /// Its critical pressure.
    pub critical_pressure: Pressure,
    /// Whether the row is a TBP or plus fraction.
    pub pseudo_component: bool,
    /// Whether the substance forms wax.
    pub wax_former: bool,
    /// Its triple-point temperature, where the table states one.
    pub triple_point_temperature: Option<ThermodynamicTemperature>,
    /// Its heat of fusion, where the table states one.
    pub heat_of_fusion: Option<MolarEnergy>,
}

impl WaxFractionRow {
    /// The answer's row, with the input's values unchanged.
    fn to_answer(&self) -> WaxFraction {
        WaxFraction {
            name: self.name.clone(),
            moles: self.moles,
            molar_mass: self.molar_mass,
            density: self.density,
            critical_pressure: self.critical_pressure,
            pseudo_component: self.pseudo_component,
            wax_former: self.wax_former,
            triple_point_temperature: self.triple_point_temperature,
            heat_of_fusion: self.heat_of_fusion,
        }
    }
}

/// The molar mass in g/mol, which every correlation in the class reads.
fn grams_per_mole(molar_mass: MolarMass) -> f64 {
    molar_mass.value * 1000.0
}

/// `calcParaffinDensity`: `0.3915 + 0.0675 ln M`, in g/cm3.
fn paraffin_density(molar_mass_grams: f64) -> Result<f64> {
    let density = PARAFFIN_INTERCEPT + PARAFFIN_SLOPE * molar_mass_grams.ln();
    if !density.is_finite() || density <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("a molar mass of {molar_mass_grams} g/mol has no positive n-paraffin density"),
        ));
    }
    Ok(density)
}

/// `calcWaxFormerFraction`: the share of a fraction that forms wax, in `[0, 1]`.
fn wax_former_fraction(
    molar_mass_grams: f64,
    density_grams_per_cm3: f64,
    split: [f64; 3],
) -> Result<f64> {
    let [a, b, c] = split;
    let paraffin = paraffin_density(molar_mass_grams)?;
    if density_grams_per_cm3 <= paraffin {
        return Ok(1.0);
    }
    let non_wax =
        (a + b * molar_mass_grams) * ((density_grams_per_cm3 - paraffin) / paraffin).powf(c);
    if !non_wax.is_finite() {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the Pedersen split is not finite for a molar mass of {molar_mass_grams} g/mol \
                 and a density of {density_grams_per_cm3} g/cm3"
            ),
        ));
    }
    Ok((1.0 - non_wax).clamp(0.0, 1.0))
}

/// `calcTriplePointTemperature`, before the model multiplier.
fn pedersen_triple_point(molar_mass_grams: f64) -> Result<f64> {
    if !molar_mass_grams.is_finite() || molar_mass_grams <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "a wax former needs a positive molar mass for its fusion temperature",
        ));
    }
    Ok(374.5 + 0.02617 * molar_mass_grams - 20172.0 / molar_mass_grams)
}

/// Read one row's molar mass and density as the class's correlations state them.
fn row_fraction(row: &WaxFraction, split: [f64; 3]) -> Result<f64> {
    let molar_mass_grams = grams_per_mole(row.molar_mass);
    let density_grams_per_cm3 = row.density.value / 1000.0;
    if !molar_mass_grams.is_finite() || molar_mass_grams <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("{} carries no positive molar mass", row.name),
        ));
    }
    if !density_grams_per_cm3.is_finite() || density_grams_per_cm3 <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("{} carries no positive normal liquid density", row.name),
        ));
    }
    wax_former_fraction(molar_mass_grams, density_grams_per_cm3, split)
}

/// The wax-forming split of a component slate.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if a name repeats, an amount is not finite or is
///   negative, a row the split reads carries no positive molar mass or density, or a
///   correlation is not finite.
pub fn wax_characterise(
    components: &[WaxFractionRow],
    split_a: Option<f64>,
    split_b: Option<f64>,
    split_c: Option<f64>,
    heat_of_fusion_multiplier: Option<f64>,
    triple_point_multiplier: Option<f64>,
) -> Result<WaxCharacteriseResult> {
    let spec = &model_gen::WAX_CHARACTERISE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(spec.input_checks(), |_| None, &mut warnings)?;

    let split = [
        split_a.unwrap_or(SPLIT_A),
        split_b.unwrap_or(SPLIT_B),
        split_c.unwrap_or(SPLIT_C),
    ];
    let heat_multiplier = heat_of_fusion_multiplier.unwrap_or(1.0);
    let triple_point_multiplier = triple_point_multiplier.unwrap_or(1.0);
    if !split.iter().all(|value| value.is_finite())
        || !heat_multiplier.is_finite()
        || !triple_point_multiplier.is_finite()
    {
        return Err(AzothError::invalid_input(
            "split_a",
            "the split parameters and the fusion multipliers must be finite",
        ));
    }

    for (index, row) in components.iter().enumerate() {
        if !row.moles.is_finite() || row.moles < 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "{} is row {index} and its amount is not a non-negative number",
                    row.name
                ),
            ));
        }
        if components[..index].iter().any(|seen| seen.name == row.name) {
            return Err(AzothError::invalid_input(
                "components",
                format!("{} appears more than once", row.name),
            ));
        }
    }

    let mut out: Vec<WaxFraction> = components.iter().map(WaxFractionRow::to_answer).collect();
    let count = out.len();

    // 1. The named placeholders, before any split, as `addNamedWaxFormerProperties` runs.
    for row in out.iter_mut() {
        if !row.wax_former || row.pseudo_component || row.name.starts_with("wax") {
            continue;
        }
        let placeholder = row.triple_point_temperature.map(|value| value.value)
            == Some(PLACEHOLDER_TRIPLE_POINT)
            && row.heat_of_fusion.map(|value| value.value) == Some(PLACEHOLDER_HEAT_OF_FUSION);
        if !placeholder {
            continue;
        }
        let molar_mass_grams = grams_per_mole(row.molar_mass);
        let triple_point = triple_point_multiplier * pedersen_triple_point(molar_mass_grams)?;
        row.triple_point_temperature = Some(kelvins(triple_point));
        row.heat_of_fusion = Some(joules_per_mole(
            heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * triple_point,
        ));
    }

    // 2. An existing pair re-splits on its total moles, its pressure unchanged.
    for index in 0..count {
        let name = out[index].name.clone();
        let Some(parent_name) = name.strip_prefix("wax") else {
            continue;
        };
        let Some(parent) = out[..count].iter().position(|row| row.name == parent_name) else {
            continue;
        };
        let fraction = row_fraction(&out[index], split)?;
        let total = out[parent].moles + out[index].moles;
        let wax_moles = total * fraction;
        let change = wax_moles - out[index].moles;
        out[parent].moles -= change;
        out[index].moles += change;
        let molar_mass_grams = grams_per_mole(out[index].molar_mass);
        let input_triple_point = out[index]
            .triple_point_temperature
            .map_or(0.0, |value| value.value);
        out[index].heat_of_fusion = Some(joules_per_mole(
            heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * input_triple_point,
        ));
        out[index].triple_point_temperature = Some(kelvins(
            triple_point_multiplier * pedersen_triple_point(molar_mass_grams)?,
        ));
        out[index].wax_former = true;
    }

    // 3. A parent with no child gets one appended in parent order.
    let names: Vec<String> = out[..count].iter().map(|row| row.name.clone()).collect();
    let mut additions = Vec::new();
    for row in out[..count].iter_mut() {
        if !row.pseudo_component || row.name.starts_with("wax") {
            continue;
        }
        if names.iter().any(|name| name == &format!("wax{}", row.name)) {
            continue;
        }
        let fraction = row_fraction(row, split)?;
        let molar_mass_grams = grams_per_mole(row.molar_mass);
        let density_grams_per_cm3 = row.density.value / 1000.0;
        let paraffin = paraffin_density(molar_mass_grams)?;
        let wax_moles = row.moles * fraction;
        let triple_point = pedersen_triple_point(molar_mass_grams)?;
        additions.push(WaxFraction {
            name: format!("wax{}", row.name),
            moles: wax_moles,
            molar_mass: row.molar_mass,
            density: row.density,
            critical_pressure: pascals(
                row.critical_pressure.value
                    * (paraffin / density_grams_per_cm3).powf(WAX_PRESSURE_EXPONENT),
            ),
            pseudo_component: true,
            wax_former: true,
            // **The unmultiplied correlation**, which is the value `addTBPfraction` wrote
            // before the class overwrote the triple point with the multiplied one.
            triple_point_temperature: Some(kelvins(triple_point_multiplier * triple_point)),
            heat_of_fusion: Some(joules_per_mole(
                heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * triple_point,
            )),
        });
        row.moles -= wax_moles;
    }
    out.extend(additions);

    Ok(WaxCharacteriseResult {
        components: out,
        warnings,
    })
}
