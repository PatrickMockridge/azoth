//! `eos.co2_srk_density` - the pure-CO2 SRK density at a temperature and pressure.
//!
//! Spec: `specs/calcs/eos/co2_srk_density.toml`. The implementation is the shared
//! `SystemVanLaarActivitySRK` helper set in [`crate::van_laar_co2`].

pub use crate::van_laar_co2::co2_srk_density;
