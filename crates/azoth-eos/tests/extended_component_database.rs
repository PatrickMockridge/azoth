//! The extended component database against `ExtendedComponentDatabaseProbe`'s capture.

use std::sync::Mutex;

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::databank;
use azoth_eos::pure_component_heat_of_vaporization::pure_component_heat_of_vaporization;

static MODE_LOCK: Mutex<()> = Mutex::new(());

struct ModeGuard;

impl Drop for ModeGuard {
    fn drop(&mut self) {
        databank::use_extended_component_database(false).expect("restoring the standard table");
    }
}

fn with_extended() -> ModeGuard {
    databank::use_extended_component_database(true).expect("loading the extended table");
    ModeGuard
}

#[test]
fn the_extended_table_reproduces_the_capture_and_restores_standard() {
    let _lock = MODE_LOCK.lock().expect("mode lock");

    // Standard mode refuses an extended-only name.
    assert!(databank::use_extended_component_database(false).is_ok());
    assert!(databank::entry("glucose", None).is_err());
    let standard_nc16 = databank::entry("nC16", None).expect("standard nC16");
    assert!((standard_nc16.tc - 723.0).abs() < 1e-9);

    let _guard = with_extended();

    // Extended-only component: the capture's extended.glucose values.
    let glucose = databank::entry("glucose", None).expect("extended glucose");
    assert!((glucose.tc - 755.0).abs() < 1e-9);
    assert!((glucose.pc - 4_820_000.0).abs() < 1e-3);
    assert!((glucose.omega - 2.387).abs() < 1e-12);
    assert!((glucose.molar_mass.expect("molar mass") - 0.180_155_88).abs() < 1e-12);
    assert_eq!(
        glucose.association.as_ref().map(|a| a.scheme),
        Some(azoth_eos::association::SiteScheme::FourC)
    );
    let hov = pure_component_heat_of_vaporization(&["glucose".to_string()], kelvins(300.0))
        .expect("glucose hov");
    assert!((hov.hov.value - 45_292.498_671_246_2).abs() < 1e-8);

    // Standard neutral nC16 is the standard row after the sync.
    let nc16 = databank::entry("nC16", None).expect("extended nC16");
    assert!((nc16.tc - 723.0).abs() < 1e-9);
    assert!((nc16.pc - 1_400_000.0).abs() < 1e-3);
    assert!((nc16.omega - 0.7174).abs() < 1e-12);
    let hov = pure_component_heat_of_vaporization(&["nC16".to_string()], kelvins(300.0))
        .expect("nC16 hov");
    assert!((hov.hov.value - 44_924.145_329_454_8).abs() < 1e-8);

    // A standard ion keeps the extended table's identity and ionic charge.
    let chloride = databank::entry("Cl-", None).expect("extended Cl-");
    assert!((chloride.tc - 717.3).abs() < 1e-9);
    assert!((chloride.ionic_charge + 1.0).abs() < 1e-12);
    assert!(pure_component_heat_of_vaporization(&["Cl-".to_string()], kelvins(300.0)).is_err());

    // A standard-only component is inserted by the sync.
    let bisulfate = databank::entry("hso4-", None).expect("inserted hso4-");
    assert!((bisulfate.molar_mass.expect("molar mass") - 0.097078).abs() < 1e-12);
    let hov = pure_component_heat_of_vaporization(&["hso4-".to_string()], kelvins(300.0))
        .expect("hso4- hov");
    assert!((hov.hov.value - 44_853.771_670_742_8).abs() < 1e-8);

    // The corrected standard names and the duplicate first-row lookup.
    let h2s = databank::entry("H2S", None).expect("extended H2S");
    assert!((h2s.tc - 373.53).abs() < 1e-9);
    let mdea = databank::entry("mdea", None).expect("extended mdea");
    assert!((mdea.tc - 677.0).abs() < 1e-9);

    // The extended model reads its component's coefficients.
    assert!(matches!(
        pure_component_heat_of_vaporization(&["methane".to_string()], kelvins(300.0)),
        Err(AzothError::OutOfRange { .. })
    ));
    drop(_guard);

    // Switching back restores the standard table and refuses glucose again.
    assert!(databank::entry("glucose", None).is_err());
    assert!((databank::entry("nC16", None).expect("standard nC16").tc - 723.0).abs() < 1e-9);
}
