//! Shared stream-record and component helpers for the simple amine models.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::stream::Stream;

/// A validated inlet stream record, before it is flashed.
#[derive(Debug, Clone)]
pub(crate) struct StreamState {
    pub(crate) components: Vec<String>,
    pub(crate) z: Vec<f64>,
    pub(crate) n: f64,
    pub(crate) p: Pressure,
    pub(crate) t: ThermodynamicTemperature,
}

/// Refuse a non-finite numeric input.
pub(crate) fn require_finite(name: impl Into<String>, value: f64) -> Result<()> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(AzothError::invalid_input(
            name,
            "a non-finite value is not a number this calculation publishes",
        ))
    }
}

/// The class's `Math.min(high, Math.max(low, value))` on finite values.
pub(crate) fn clamp(value: f64, low: f64, high: f64) -> f64 {
    value.max(low).min(high)
}

/// Find a component by canonical name, case-insensitively.
pub(crate) fn find_component(components: &[String], name: &str) -> Option<usize> {
    components
        .iter()
        .position(|component| component.eq_ignore_ascii_case(name))
}

/// Whether a component name is one of the class's counted amine species.
pub(crate) fn is_amine_component(name: &str) -> bool {
    const NAMES: [&str; 5] = ["mdea", "dea", "mea", "amdea", "piperazine"];
    NAMES
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

/// Validate a stream group: absent when all four record fields are absent, otherwise all
/// five inputs (components, n, z, p, t) must be present with matching component and
/// composition lengths.
pub(crate) fn collect_stream(
    components: &[String],
    n: Option<f64>,
    z: Option<&[f64]>,
    p: Option<Pressure>,
    t: Option<ThermodynamicTemperature>,
    prefix: &str,
) -> Result<Option<StreamState>> {
    if n.is_none() && z.is_none() && p.is_none() && t.is_none() {
        return Ok(None);
    }
    if components.is_empty() {
        return Err(AzothError::invalid_input(
            format!("{prefix}_components"),
            "a present stream needs its component list",
        ));
    }
    let n = n.ok_or_else(|| {
        AzothError::invalid_input(
            format!("{prefix}_n"),
            "a present stream needs its molar flow",
        )
    })?;
    let z = z.ok_or_else(|| {
        AzothError::invalid_input(
            format!("{prefix}_z"),
            "a present stream needs its composition vector",
        )
    })?;
    let p = p.ok_or_else(|| {
        AzothError::invalid_input(format!("{prefix}_p"), "a present stream needs its pressure")
    })?;
    let t = t.ok_or_else(|| {
        AzothError::invalid_input(
            format!("{prefix}_t"),
            "a present stream needs its temperature",
        )
    })?;
    require_finite(format!("{prefix}_n"), n)?;
    require_finite(format!("{prefix}_p"), p.value)?;
    require_finite(format!("{prefix}_t"), t.value)?;
    if z.len() != components.len() {
        return Err(AzothError::invalid_input(
            format!("{prefix}_z"),
            format!(
                "the composition has {} entries against {} components",
                z.len(),
                components.len()
            ),
        ));
    }
    for (index, value) in z.iter().enumerate() {
        require_finite(format!("{prefix}_z[{index}]"), *value)?;
        if *value < 0.0 {
            return Err(AzothError::invalid_input(
                format!("{prefix}_z[{index}]"),
                "a mole fraction is not negative",
            ));
        }
    }
    let total: f64 = z.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return Err(AzothError::invalid_input(
            format!("{prefix}_z"),
            "the composition sums to no positive finite amount",
        ));
    }
    Ok(Some(StreamState {
        components: components.to_vec(),
        z: z.to_vec(),
        n,
        p,
        t,
    }))
}

/// The stream's component molar flows, on its `n` mol/s basis.
pub(crate) fn component_flows(state: &StreamState) -> Vec<f64> {
    state.z.iter().map(|zi| state.n * zi).collect()
}

/// Normalise component molar flows into `(total, z)`, absent when the total is non-positive.
pub(crate) fn normalise(flows: &[f64]) -> Option<(f64, Vec<f64>)> {
    let total: f64 = flows.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return None;
    }
    Some((total, flows.iter().map(|flow| flow / total).collect()))
}

/// Flash an outlet record at a known temperature and pressure; a zero total is absent.
pub(crate) fn flash_outlet(
    components: &[String],
    z: &[f64],
    n: f64,
    p: Pressure,
    t: ThermodynamicTemperature,
) -> Result<Option<Stream>> {
    if n <= 0.0 || !n.is_finite() {
        return Ok(None);
    }
    Ok(Some(Stream::from_pt(
        components.to_vec(),
        z.to_vec(),
        n,
        p,
        t,
    )?))
}

/// Molar flow times the mixture molar mass, kg/s, without a flash.
pub(crate) fn mass_flow(components: &[String], z: &[f64], n: f64) -> Result<f64> {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _ideal_gas) =
        azoth_eos::databank::mixture_of(&names, azoth_eos::Cubic::Pr, None)?;
    let mut molar_mass = 0.0;
    for (component, zi) in mixture.components().iter().zip(z) {
        let mass = component.molar_mass.ok_or_else(|| {
            AzothError::property_unavailable(
                components.join(" / "),
                "molar_mass",
                "a component of this stream carries no molar mass",
            )
        })?;
        molar_mass += zi * mass;
    }
    Ok(n * molar_mass)
}
