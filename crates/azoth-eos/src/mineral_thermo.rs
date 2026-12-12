//! The standard-state species table and the mineral-buffer reaction catalogue.
//!
//! Data: `StandardStateSpecies`'s fifteen factories and the `all()` catalogs of
//! `MineralH2SBuffers` and `MineralMercuryBuffers` at pin `588eeac`, plus
//! `MineralH2SBuffers.sideriteMagnetite`, which that catalogue excludes. The functions
//! reproduce the class arithmetic; the calculators that float a fluid are not here.
//!
//! Specs: `specs/calcs/eos/standard_state_species.toml`,
//! `specs/calcs/eos/mineral_h2s_buffer.toml`,
//! `specs/calcs/eos/mineral_mercury_buffer.toml`.

use std::collections::BTreeMap;

/// The reference temperature, K.
pub const REFERENCE_TEMPERATURE: f64 = 298.15;
/// The standard pressure, bara.
pub const STANDARD_PRESSURE: f64 = 1.0;
/// The molar mass of water used for the IF97 pressure integral, kg/mol.
pub const WATER_MOLAR_MASS: f64 = 0.018_015_268;
/// The half-width of the `isWithinDataRange` slack, K.
pub const DATA_RANGE_SLACK: f64 = 0.5;
/// The gas constant, J/(mol K).
pub const GAS_CONSTANT: f64 = 8.314_462_1;
/// The element-balance tolerance of the catalogue tests.
pub(crate) const ELEMENT_TOLERANCE: f64 = 1.0e-9;

/// The reference phase of a species.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeciesPhase {
    /// Pure crystalline solid.
    Solid,
    /// Pure liquid.
    Liquid,
    /// Ideal gas at the standard pressure.
    IdealGas,
}

impl SpeciesPhase {
    /// The spec spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Liquid => "liquid",
            Self::IdealGas => "ideal_gas",
        }
    }
}

/// The model used for the pressure integral of the molar volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeciesPressureModel {
    /// No pressure term (ideal-gas standard state).
    IdealGas,
    /// Constant molar volume (incompressible).
    ConstantVolume,
    /// Liquid water from the IF97 Region 1 Gibbs function.
    IapwsIf97LiquidWater,
}

impl SpeciesPressureModel {
    /// The spec spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IdealGas => "ideal_gas",
            Self::ConstantVolume => "constant_volume",
            Self::IapwsIf97LiquidWater => "iapws_if97_liquid_water",
        }
    }
}

/// One NIST-JANAF Shomate segment.
#[derive(Debug, Clone, Copy)]
pub struct Segment {
    /// `A` through `H`.
    pub coefficients: [f64; 8],
    /// Lower temperature limit, K.
    pub min_temperature: f64,
    /// Upper temperature limit, K.
    pub max_temperature: f64,
}

/// The Robie-Hemingway heat-capacity polynomial.
#[derive(Debug, Clone, Copy)]
pub struct RobieHemingway {
    /// `A1` through `A5`.
    pub coefficients: [f64; 5],
    /// Lower temperature limit, K.
    pub min_temperature: f64,
    /// Upper temperature limit, K.
    pub max_temperature: f64,
}

/// The heat-capacity representation.
#[derive(Debug, Clone, Copy)]
pub enum CpData {
    /// NIST-JANAF Shomate segments.
    Shomate(&'static [Segment]),
    /// The Robie and Hemingway (1995) polynomial.
    RobieHemingway(RobieHemingway),
}

/// One species of the standard-state table.
#[derive(Debug, Clone, Copy)]
pub struct Species {
    /// The class's `getName()` value.
    pub name: &'static str,
    /// Reference phase.
    pub phase: SpeciesPhase,
    /// Element composition, symbol to atoms per formula unit.
    pub elements: &'static [(&'static str, f64)],
    /// Enthalpy of formation at 298.15 K, J/mol.
    pub formation_enthalpy_298: f64,
    /// `S(298.15)`, or `None` where the factory passes `NaN` and the constructor
    /// computes it from the Shomate entropy polynomial.
    pub entropy_298: Option<f64>,
    /// Heat capacity.
    pub cp: CpData,
    /// Pressure-integral model.
    pub pressure_model: SpeciesPressureModel,
    /// Molar volume for the constant-volume model, m3/mol.
    pub molar_volume: f64,
    /// Enthalpy-of-formation uncertainty, J/mol; `None` if unquantified.
    pub formation_enthalpy_uncertainty: Option<f64>,
    /// Entropy uncertainty, J/(mol K); `None` if unquantified.
    pub entropy_uncertainty: Option<f64>,
    /// Literature source.
    pub source: &'static str,
}

/// One component of a catalogue reaction.
#[derive(Debug, Clone, Copy)]
pub struct ReactionComponent {
    /// Species name.
    pub species: &'static str,
    /// Stoichiometric coefficient, negative for reactants.
    pub coefficient: f64,
}

/// One catalogued reaction.
#[derive(Debug, Clone, Copy)]
pub struct Reaction {
    /// The catalogue key.
    pub key: &'static str,
    /// The class's reaction string.
    pub name: &'static str,
    /// Species and coefficients in the class's insertion order.
    pub components: &'static [ReactionComponent],
}

static TROILITE_SEGMENTS: [Segment; 3] = [
    Segment {
        coefficients: [
            9240.570, -55016.80, 121502.0, -93187.10, -99.35930, -1634.010, 22510.20, -101.6710,
        ],
        min_temperature: 298.0,
        max_temperature: 411.0,
    },
    Segment {
        coefficients: [
            72.36830, -0.060653, 0.120490, -0.079265, -0.000018, -122.1360, 149.9740, -101.6710,
        ],
        min_temperature: 411.0,
        max_temperature: 598.0,
    },
    Segment {
        coefficients: [
            95.82780, -85.56150, 48.72030, -0.000101, 0.000071, -123.9460, 205.1350, -101.6710,
        ],
        min_temperature: 598.0,
        max_temperature: 1463.0,
    },
];

static WATER_SEGMENTS: [Segment; 1] = [Segment {
    coefficients: [
        -203.6060, 1523.290, -3196.413, 2474.455, 3.855326, -256.5478, -488.7163, -285.8304,
    ],
    min_temperature: 298.0,
    max_temperature: 500.0,
}];

static CO2_SEGMENTS: [Segment; 1] = [Segment {
    coefficients: [
        24.99735, 55.18696, -33.69137, 7.948387, -0.136638, -403.6075, 228.2431, -393.5224,
    ],
    min_temperature: 298.0,
    max_temperature: 1200.0,
}];

static H2S_SEGMENTS: [Segment; 1] = [Segment {
    coefficients: [
        26.88412, 18.67809, 3.434203, -3.378702, 0.135882, -28.91211, 233.3747, -20.50202,
    ],
    min_temperature: 298.0,
    max_temperature: 1400.0,
}];

static METHANE_SEGMENTS: [Segment; 1] = [Segment {
    coefficients: [
        -0.703029, 108.4773, -42.52157, 5.862788, 0.678565, -76.84376, 158.7163, -74.87310,
    ],
    min_temperature: 298.0,
    max_temperature: 1300.0,
}];

static HYDROGEN_SEGMENTS: [Segment; 1] = [Segment {
    coefficients: [
        33.066178, -11.363417, 11.432816, -2.772874, -0.158558, -9.980797, 172.707974, 0.0,
    ],
    min_temperature: 298.0,
    max_temperature: 1000.0,
}];

/// The fifteen species, in the class's factory order.
pub static SPECIES: [Species; 15] = [
    Species {
        name: "troilite",
        phase: SpeciesPhase::Solid,
        elements: &[("Fe", 1.0), ("S", 1.0)],
        formation_enthalpy_298: -101_671.0,
        entropy_298: None,
        cp: CpData::Shomate(&TROILITE_SEGMENTS),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 18.20e-6,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), troilite phase; V from Robie and Hemingway (1995)",
    },
    Species {
        name: "siderite",
        phase: SpeciesPhase::Solid,
        elements: &[("Fe", 1.0), ("C", 1.0), ("O", 3.0)],
        formation_enthalpy_298: -755_900.0,
        entropy_298: Some(95.47),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [257.4, -0.04620, 1.523e6, -3.082e3, 0.0],
            min_temperature: 298.0,
            max_temperature: 600.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 29.38e-6,
        formation_enthalpy_uncertainty: Some(5.5e3),
        entropy_uncertainty: Some(0.2),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, siderite",
    },
    Species {
        name: "water",
        phase: SpeciesPhase::Liquid,
        elements: &[("H", 2.0), ("O", 1.0)],
        formation_enthalpy_298: -285_830.4,
        entropy_298: None,
        cp: CpData::Shomate(&WATER_SEGMENTS),
        pressure_model: SpeciesPressureModel::IapwsIf97LiquidWater,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), liquid; pressure from IAPWS-IF97",
    },
    Species {
        name: "CO2",
        phase: SpeciesPhase::IdealGas,
        elements: &[("C", 1.0), ("O", 2.0)],
        formation_enthalpy_298: -393_522.4,
        entropy_298: None,
        cp: CpData::Shomate(&CO2_SEGMENTS),
        pressure_model: SpeciesPressureModel::IdealGas,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), ideal gas",
    },
    Species {
        name: "H2S",
        phase: SpeciesPhase::IdealGas,
        elements: &[("H", 2.0), ("S", 1.0)],
        formation_enthalpy_298: -20_502.02,
        entropy_298: None,
        cp: CpData::Shomate(&H2S_SEGMENTS),
        pressure_model: SpeciesPressureModel::IdealGas,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), ideal gas",
    },
    Species {
        name: "pyrite",
        phase: SpeciesPhase::Solid,
        elements: &[("Fe", 1.0), ("S", 2.0)],
        formation_enthalpy_298: -171_500.0,
        entropy_298: Some(52.9),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [-20.32, 0.0503, -3.200e6, 1787.0, 0.0],
            min_temperature: 298.15,
            max_temperature: 1015.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 23.94e-6,
        formation_enthalpy_uncertainty: Some(1.7e3),
        entropy_uncertainty: Some(0.1),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, pyrite",
    },
    Species {
        name: "magnetite",
        phase: SpeciesPhase::Solid,
        elements: &[("Fe", 3.0), ("O", 4.0)],
        formation_enthalpy_298: -1_115_700.0,
        entropy_298: Some(146.1),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [2659.11, -2.5215, 2.0734e7, -36455.0, 0.0013677],
            min_temperature: 298.15,
            max_temperature: 800.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 44.52e-6,
        formation_enthalpy_uncertainty: Some(2.1e3),
        entropy_uncertainty: Some(0.4),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, magnetite",
    },
    Species {
        name: "calcite",
        phase: SpeciesPhase::Solid,
        elements: &[("Ca", 1.0), ("C", 1.0), ("O", 3.0)],
        formation_enthalpy_298: -1_207_400.0,
        entropy_298: Some(91.7),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [99.72, 0.02692, -2.158e6, 0.0, 0.0],
            min_temperature: 298.15,
            max_temperature: 1200.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 36.93e-6,
        formation_enthalpy_uncertainty: Some(1.3e3),
        entropy_uncertainty: Some(0.2),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, calcite",
    },
    Species {
        name: "anhydrite",
        phase: SpeciesPhase::Solid,
        elements: &[("Ca", 1.0), ("S", 1.0), ("O", 4.0)],
        formation_enthalpy_298: -1_434_400.0,
        entropy_298: Some(107.4),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [372.8, -0.1574, 1.695e6, -4330.8, 7.99e-5],
            min_temperature: 298.15,
            max_temperature: 1000.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 46.01e-6,
        formation_enthalpy_uncertainty: Some(4.2e3),
        entropy_uncertainty: Some(0.2),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, anhydrite",
    },
    Species {
        name: "methane",
        phase: SpeciesPhase::IdealGas,
        elements: &[("C", 1.0), ("H", 4.0)],
        formation_enthalpy_298: -74_873.1,
        entropy_298: None,
        cp: CpData::Shomate(&METHANE_SEGMENTS),
        pressure_model: SpeciesPressureModel::IdealGas,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), ideal gas",
    },
    Species {
        name: "hydrogen",
        phase: SpeciesPhase::IdealGas,
        elements: &[("H", 2.0)],
        formation_enthalpy_298: 0.0,
        entropy_298: None,
        cp: CpData::Shomate(&HYDROGEN_SEGMENTS),
        pressure_model: SpeciesPressureModel::IdealGas,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: None,
        entropy_uncertainty: None,
        source: "NIST-JANAF, Chase (1998), ideal gas",
    },
    Species {
        name: "mercury",
        phase: SpeciesPhase::IdealGas,
        elements: &[("Hg", 1.0)],
        formation_enthalpy_298: 61_380.0,
        entropy_298: Some(174.971),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [20.786, 0.0, 0.0, 0.0, 0.0],
            min_temperature: 298.15,
            max_temperature: 1000.0,
        }),
        pressure_model: SpeciesPressureModel::IdealGas,
        molar_volume: 0.0,
        formation_enthalpy_uncertainty: Some(40.0),
        entropy_uncertainty: Some(0.005),
        source: "CODATA key values, Cox, Wagman and Medvedev (1989), monatomic ideal gas",
    },
    Species {
        name: "liquid mercury",
        phase: SpeciesPhase::Liquid,
        elements: &[("Hg", 1.0)],
        formation_enthalpy_298: 0.0,
        entropy_298: Some(75.90),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [30.3841, -0.0114665, 0.0, 0.0, 1.01527e-5],
            min_temperature: 298.15,
            max_temperature: 630.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 14.82e-6,
        formation_enthalpy_uncertainty: Some(0.0),
        entropy_uncertainty: Some(0.12),
        source: "CODATA (1989) entropy; NIST-JANAF, Chase (1998), liquid heat capacity",
    },
    Species {
        name: "cinnabar",
        phase: SpeciesPhase::Solid,
        elements: &[("Hg", 1.0), ("S", 1.0)],
        formation_enthalpy_298: -54_300.0,
        entropy_298: Some(82.5),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [43.76, 0.01556, 0.0, 0.0, 0.0],
            min_temperature: 298.15,
            max_temperature: 618.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 28.42e-6,
        formation_enthalpy_uncertainty: Some(2.1e3),
        entropy_uncertainty: Some(2.1),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, cinnabar; Cp from Mills (1974)",
    },
    Species {
        name: "metacinnabar",
        phase: SpeciesPhase::Solid,
        elements: &[("Hg", 1.0), ("S", 1.0)],
        formation_enthalpy_298: -46_700.0,
        entropy_298: Some(96.2),
        cp: CpData::RobieHemingway(RobieHemingway {
            coefficients: [43.76, 0.01556, 0.0, 0.0, 0.0],
            min_temperature: 298.15,
            max_temperature: 618.0,
        }),
        pressure_model: SpeciesPressureModel::ConstantVolume,
        molar_volume: 30.17e-6,
        formation_enthalpy_uncertainty: Some(1.5e3),
        entropy_uncertainty: Some(4.2),
        source: "Robie and Hemingway (1995), USGS Bulletin 2131, metacinnabar; Cp taken as cinnabar",
    },
];

static PYRITE_PYRRHOTITE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "pyrite",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -2.0,
    },
    ReactionComponent {
        species: "troilite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 1.0,
    },
];

static PYRITE_SIDERITE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "pyrite",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: -3.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -6.0,
    },
    ReactionComponent {
        species: "siderite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 8.0,
    },
];

static PYRITE_MAGNETITE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "pyrite",
        coefficient: -6.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -10.0,
    },
    ReactionComponent {
        species: "magnetite",
        coefficient: 2.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 12.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 1.0,
    },
];

static PYRRHOTITE_MAGNETITE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "troilite",
        coefficient: -12.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -14.0,
    },
    ReactionComponent {
        species: "magnetite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 12.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: 1.0,
    },
];

static PYRRHOTITE_SIDERITE_COMPONENTS: [ReactionComponent; 5] = [
    ReactionComponent {
        species: "troilite",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "siderite",
        coefficient: 1.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 1.0,
    },
];

static SIDERITE_MAGNETITE_COMPONENTS: [ReactionComponent; 5] = [
    ReactionComponent {
        species: "siderite",
        coefficient: -12.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -2.0,
    },
    ReactionComponent {
        species: "magnetite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 11.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: 1.0,
    },
];

static ANHYDRITE_TSR_COMPONENTS: [ReactionComponent; 5] = [
    ReactionComponent {
        species: "anhydrite",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "calcite",
        coefficient: 1.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: 1.0,
    },
];

static LIQUID_MERCURY_COMPONENTS: [ReactionComponent; 2] = [
    ReactionComponent {
        species: "liquid mercury",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 1.0,
    },
];

static CINNABAR_HYDROGEN_COMPONENTS: [ReactionComponent; 4] = [
    ReactionComponent {
        species: "cinnabar",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "hydrogen",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 1.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 1.0,
    },
];

static METACINNABAR_HYDROGEN_COMPONENTS: [ReactionComponent; 4] = [
    ReactionComponent {
        species: "metacinnabar",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "hydrogen",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 1.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 1.0,
    },
];

static CINNABAR_METHANE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "cinnabar",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -2.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 1.0,
    },
];

static METACINNABAR_METHANE_COMPONENTS: [ReactionComponent; 6] = [
    ReactionComponent {
        species: "metacinnabar",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: -2.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "H2S",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 1.0,
    },
];

static CINNABAR_PYRITE_SIDERITE_COMPONENTS: [ReactionComponent; 7] = [
    ReactionComponent {
        species: "cinnabar",
        coefficient: -8.0,
    },
    ReactionComponent {
        species: "siderite",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 8.0,
    },
    ReactionComponent {
        species: "pyrite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 5.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: 2.0,
    },
];

static METACINNABAR_PYRITE_SIDERITE_COMPONENTS: [ReactionComponent; 7] = [
    ReactionComponent {
        species: "metacinnabar",
        coefficient: -8.0,
    },
    ReactionComponent {
        species: "siderite",
        coefficient: -4.0,
    },
    ReactionComponent {
        species: "methane",
        coefficient: -1.0,
    },
    ReactionComponent {
        species: "mercury",
        coefficient: 8.0,
    },
    ReactionComponent {
        species: "pyrite",
        coefficient: 4.0,
    },
    ReactionComponent {
        species: "CO2",
        coefficient: 5.0,
    },
    ReactionComponent {
        species: "water",
        coefficient: 2.0,
    },
];

/// The six `MineralH2SBuffers.all()` reactions, then the standalone
/// `sideriteMagnetite()` factory the catalogue excludes because it carries no H2S.
pub static H2S_REACTIONS: [Reaction; 7] = [
    Reaction {
        key: "pyrite-pyrrhotite",
        name: "4 FeS2 + CH4 + 2 H2O(l) = 4 FeS + 4 H2S + CO2",
        components: &PYRITE_PYRRHOTITE_COMPONENTS,
    },
    Reaction {
        key: "pyrite-siderite",
        name: "4 FeS2 + CH4 + 3 CO2 + 6 H2O(l) = 4 FeCO3 + 8 H2S",
        components: &PYRITE_SIDERITE_COMPONENTS,
    },
    Reaction {
        key: "pyrite-magnetite",
        name: "6 FeS2 + CH4 + 10 H2O(l) = 2 Fe3O4 + 12 H2S + CO2",
        components: &PYRITE_MAGNETITE_COMPONENTS,
    },
    Reaction {
        key: "pyrrhotite-magnetite",
        name: "12 FeS + CO2 + 14 H2O(l) = 4 Fe3O4 + 12 H2S + CH4",
        components: &PYRRHOTITE_MAGNETITE_COMPONENTS,
    },
    Reaction {
        key: "pyrrhotite-siderite",
        name: "FeS(troilite) + H2O(l) + CO2(g) = FeCO3(s) + H2S(g)",
        components: &PYRRHOTITE_SIDERITE_COMPONENTS,
    },
    Reaction {
        key: "anhydrite-TSR",
        name: "CaSO4 + CH4 = CaCO3 + H2S + H2O(l)",
        components: &ANHYDRITE_TSR_COMPONENTS,
    },
    Reaction {
        key: "siderite-magnetite",
        name: "12 FeCO3 + 2 H2O(l) = 4 Fe3O4 + 11 CO2 + CH4",
        components: &SIDERITE_MAGNETITE_COMPONENTS,
    },
];

/// The seven `MineralMercuryBuffers.all()` reactions.
pub static HG_REACTIONS: [Reaction; 7] = [
    Reaction {
        key: "liquid-mercury",
        name: "Hg(l) = Hg(g)",
        components: &LIQUID_MERCURY_COMPONENTS,
    },
    Reaction {
        key: "cinnabar-hydrogen",
        name: "HgS(cinnabar) + H2 = Hg + H2S",
        components: &CINNABAR_HYDROGEN_COMPONENTS,
    },
    Reaction {
        key: "cinnabar-methane",
        name: "4 HgS(cinnabar) + CH4 + 2 H2O(l) = 4 Hg + 4 H2S + CO2",
        components: &CINNABAR_METHANE_COMPONENTS,
    },
    Reaction {
        key: "cinnabar-pyrite-siderite",
        name: "8 HgS(cinnabar) + 4 FeCO3 + CH4 = 8 Hg + 4 FeS2 + 5 CO2 + 2 H2O(l)",
        components: &CINNABAR_PYRITE_SIDERITE_COMPONENTS,
    },
    Reaction {
        key: "metacinnabar-hydrogen",
        name: "HgS(metacinnabar) + H2 = Hg + H2S",
        components: &METACINNABAR_HYDROGEN_COMPONENTS,
    },
    Reaction {
        key: "metacinnabar-methane",
        name: "4 HgS(metacinnabar) + CH4 + 2 H2O(l) = 4 Hg + 4 H2S + CO2",
        components: &METACINNABAR_METHANE_COMPONENTS,
    },
    Reaction {
        key: "metacinnabar-pyrite-siderite",
        name: "8 HgS(metacinnabar) + 4 FeCO3 + CH4 = 8 Hg + 4 FeS2 + 5 CO2 + 2 H2O(l)",
        components: &METACINNABAR_PYRITE_SIDERITE_COMPONENTS,
    },
];

/// The species named `name`, if the table carries it.
#[must_use]
pub fn species(name: &str) -> Option<&'static Species> {
    SPECIES.iter().find(|candidate| candidate.name == name)
}

/// The reaction named `key` in the given catalogue.
#[must_use]
pub fn reaction<'a>(catalogue: &'a [Reaction], key: &str) -> Option<&'a Reaction> {
    catalogue.iter().find(|candidate| candidate.key == key)
}

/// The component named `name` in a reaction.
#[must_use]
pub fn component<'a>(reaction: &'a Reaction, name: &str) -> Option<&'a ReactionComponent> {
    reaction
        .components
        .iter()
        .find(|candidate| candidate.species == name)
}

/// The species behind a reaction component.
fn component_species(component: &ReactionComponent) -> &'static Species {
    species(component.species).expect("the catalogue names a table species")
}

/// The first segment whose upper limit covers `temperature`.
fn segment_index(segments: &[Segment], temperature: f64) -> usize {
    segments
        .iter()
        .position(|segment| temperature <= segment.max_temperature)
        .unwrap_or(segments.len() - 1)
}

/// The lowest temperature covered by the heat-capacity data, K.
#[must_use]
pub fn minimum_temperature(species: &Species) -> f64 {
    match &species.cp {
        CpData::Shomate(segments) => segments[0].min_temperature,
        CpData::RobieHemingway(polynomial) => polynomial.min_temperature,
    }
}

/// The highest temperature covered by the heat-capacity data, K.
#[must_use]
pub fn maximum_temperature(species: &Species) -> f64 {
    match &species.cp {
        CpData::Shomate(segments) => segments[segments.len() - 1].max_temperature,
        CpData::RobieHemingway(polynomial) => polynomial.max_temperature,
    }
}

/// The class's clamp: `[max(minT, 298.15), maxT]`.
fn clamp_temperature(species: &Species, temperature: f64) -> f64 {
    let lower = minimum_temperature(species).max(REFERENCE_TEMPERATURE);
    temperature.max(lower).min(maximum_temperature(species))
}

/// The heat capacity at the clamped temperature, J/(mol K).
fn raw_heat_capacity(species: &Species, temperature: f64) -> f64 {
    match &species.cp {
        CpData::RobieHemingway(polynomial) => {
            let a = polynomial.coefficients;
            a[0] + a[1] * temperature
                + a[2] / (temperature * temperature)
                + a[3] / temperature.sqrt()
                + a[4] * temperature * temperature
        }
        CpData::Shomate(segments) => {
            let c = segments[segment_index(segments, temperature)].coefficients;
            let t = temperature / 1000.0;
            c[0] + c[1] * t + c[2] * t * t + c[3] * t * t * t + c[4] / (t * t)
        }
    }
}

/// The tabulated Shomate enthalpy `H(T) - H(298.15)`, J/mol.
fn shomate_enthalpy_change(segments: &[Segment], temperature: f64) -> f64 {
    let c = segments[segment_index(segments, temperature)].coefficients;
    let t = temperature / 1000.0;
    1000.0
        * (c[0] * t + c[1] * t * t / 2.0 + c[2] * t * t * t / 3.0 + c[3] * t * t * t * t / 4.0
            - c[4] / t
            + c[5]
            - c[7])
}

/// The Shomate entropy, J/(mol K).
fn shomate_entropy(segments: &[Segment], temperature: f64) -> f64 {
    let c = segments[segment_index(segments, temperature)].coefficients;
    let t = temperature / 1000.0;
    c[0] * t.ln() + c[1] * t + c[2] * t * t / 2.0 + c[3] * t * t * t / 3.0 - c[4] / (2.0 * t * t)
        + c[6]
}

/// `H(T) - H(298.15)` inside the data range, J/mol.
fn raw_enthalpy_change(species: &Species, temperature: f64) -> f64 {
    match &species.cp {
        CpData::RobieHemingway(polynomial) => {
            let a = polynomial.coefficients;
            let t0 = REFERENCE_TEMPERATURE;
            a[0] * (temperature - t0) + a[1] / 2.0 * (temperature * temperature - t0 * t0)
                - a[2] * (1.0 / temperature - 1.0 / t0)
                + 2.0 * a[3] * (temperature.sqrt() - t0.sqrt())
                + a[4] / 3.0 * (temperature * temperature * temperature - t0 * t0 * t0)
        }
        CpData::Shomate(segments) => {
            shomate_enthalpy_change(segments, temperature)
                - shomate_enthalpy_change(segments, REFERENCE_TEMPERATURE)
        }
    }
}

/// The entropy inside the data range, J/(mol K).
fn raw_entropy(species: &Species, temperature: f64) -> f64 {
    match &species.cp {
        CpData::RobieHemingway(polynomial) => {
            let a = polynomial.coefficients;
            let t0 = REFERENCE_TEMPERATURE;
            let Some(stored) = species.entropy_298 else {
                return f64::NAN;
            };
            stored + a[0] * (temperature / t0).ln() + a[1] * (temperature - t0)
                - a[2] / 2.0 * (1.0 / (temperature * temperature) - 1.0 / (t0 * t0))
                - 2.0 * a[3] * (1.0 / temperature.sqrt() - 1.0 / t0.sqrt())
                + a[4] / 2.0 * (temperature * temperature - t0 * t0)
        }
        CpData::Shomate(segments) => shomate_entropy(segments, temperature),
    }
}

/// `S(298.15)` as the constructor stores it, J/(mol K).
#[must_use]
pub fn entropy_298(species: &Species) -> f64 {
    match &species.cp {
        CpData::Shomate(segments) => shomate_entropy(segments, REFERENCE_TEMPERATURE),
        CpData::RobieHemingway(_) => species.entropy_298.unwrap_or(f64::NAN),
    }
}

/// The heat capacity, J/(mol K).
#[must_use]
pub fn heat_capacity(species: &Species, temperature: f64) -> f64 {
    raw_heat_capacity(species, clamp_temperature(species, temperature))
}

/// `H(T) - H(298.15)`, J/mol.
#[must_use]
pub fn enthalpy_change(species: &Species, temperature: f64) -> f64 {
    let clamped = clamp_temperature(species, temperature);
    raw_enthalpy_change(species, clamped)
        + raw_heat_capacity(species, clamped) * (temperature - clamped)
}

/// The entropy, J/(mol K).
#[must_use]
pub fn entropy(species: &Species, temperature: f64) -> f64 {
    let clamped = clamp_temperature(species, temperature);
    raw_entropy(species, clamped)
        + raw_heat_capacity(species, clamped) * (temperature / clamped).ln()
}

/// The apparent standard Gibbs energy, J/mol.
#[must_use]
pub fn apparent_gibbs_energy(species: &Species, temperature: f64) -> f64 {
    species.formation_enthalpy_298 + enthalpy_change(species, temperature)
        - temperature * entropy(species, temperature)
}

/// The pressure integral of the molar volume from 1 bara, J/mol.
#[must_use]
pub fn pressure_integral(species: &Species, temperature: f64, pressure_bara: f64) -> f64 {
    match species.pressure_model {
        SpeciesPressureModel::ConstantVolume => {
            species.molar_volume * (pressure_bara - STANDARD_PRESSURE) * 1.0e5
        }
        SpeciesPressureModel::IapwsIf97LiquidWater => {
            let at_pressure =
                crate::iapws_if97::liquid_gibbs_derivative(pressure_bara / 10.0, temperature, 0, 0);
            let at_reference = crate::iapws_if97::liquid_gibbs_derivative(
                STANDARD_PRESSURE / 10.0,
                temperature,
                0,
                0,
            );
            WATER_MOLAR_MASS * (at_pressure - at_reference)
        }
        SpeciesPressureModel::IdealGas => 0.0,
    }
}

/// Whether `temperature` is inside the tabulated range, with the class's half-kelvin slack.
#[must_use]
pub fn is_within_data_range(species: &Species, temperature: f64) -> bool {
    temperature >= minimum_temperature(species) - DATA_RANGE_SLACK
        && temperature <= maximum_temperature(species) + DATA_RANGE_SLACK
}

/// Whether the IAPWS liquid-water reference at 1 bar is metastable at `temperature`.
#[must_use]
pub fn uses_metastable_liquid_reference(species: &Species, temperature: f64) -> bool {
    species.pressure_model == SpeciesPressureModel::IapwsIf97LiquidWater
        && temperature > crate::iapws_if97::saturation_temperature(STANDARD_PRESSURE / 10.0)
}

/// The standard Gibbs energy of reaction at 1 bar, J/mol.
#[must_use]
pub fn standard_gibbs_energy_of_reaction(reaction: &Reaction, temperature: f64) -> f64 {
    reaction
        .components
        .iter()
        .map(|component| {
            component.coefficient * apparent_gibbs_energy(component_species(component), temperature)
        })
        .sum()
}

/// The standard enthalpy of reaction at 1 bar, J/mol.
#[must_use]
pub fn standard_enthalpy_of_reaction(reaction: &Reaction, temperature: f64) -> f64 {
    reaction
        .components
        .iter()
        .map(|component| {
            let s = component_species(component);
            component.coefficient * (s.formation_enthalpy_298 + enthalpy_change(s, temperature))
        })
        .sum()
}

/// The standard entropy of reaction at 1 bar, J/(mol K).
#[must_use]
pub fn standard_entropy_of_reaction(reaction: &Reaction, temperature: f64) -> f64 {
    reaction
        .components
        .iter()
        .map(|component| component.coefficient * entropy(component_species(component), temperature))
        .sum()
}

/// `ln K` at 1 bar.
#[must_use]
pub fn ln_k(reaction: &Reaction, temperature: f64) -> f64 {
    -standard_gibbs_energy_of_reaction(reaction, temperature) / (GAS_CONSTANT * temperature)
}

/// `log10 K` at 1 bar.
#[must_use]
pub fn log10_k(reaction: &Reaction, temperature: f64) -> f64 {
    ln_k(reaction, temperature) / 10.0_f64.ln()
}

/// The standard uncertainty of `log10 K`, skipping the unquantified rows.
#[must_use]
pub fn log10_k_uncertainty(reaction: &Reaction, temperature: f64) -> f64 {
    let mut variance = 0.0;
    for component in reaction.components {
        let s = component_species(component);
        if let Some(uncertainty) = s.formation_enthalpy_uncertainty {
            variance += (component.coefficient * uncertainty).powi(2);
        }
        if let Some(uncertainty) = s.entropy_uncertainty {
            variance += (component.coefficient * temperature * uncertainty).powi(2);
        }
    }
    variance.sqrt() / (GAS_CONSTANT * temperature * 10.0_f64.ln())
}

/// The condensed-phase pressure correction to `ln K`, dimensionless.
#[must_use]
pub fn condensed_pressure_correction(
    reaction: &Reaction,
    temperature: f64,
    pressure_bara: f64,
) -> f64 {
    let sum: f64 = reaction
        .components
        .iter()
        .map(|component| {
            component.coefficient
                * pressure_integral(component_species(component), temperature, pressure_bara)
        })
        .sum();
    -sum / (GAS_CONSTANT * temperature)
}

/// The activity of a component, defaulting to 1 as the class does.
fn activity(name: &str, activities: &[(&str, f64)]) -> f64 {
    activities
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map_or(1.0, |(_, value)| *value)
}

/// The `ln` of the equilibrium gas fugacity quotient, dimensionless.
#[must_use]
pub fn ln_equilibrium_gas_fugacity_quotient(
    reaction: &Reaction,
    activities: &[(&str, f64)],
    temperature: f64,
    pressure_bara: f64,
) -> f64 {
    let mut value = ln_k(reaction, temperature)
        + condensed_pressure_correction(reaction, temperature, pressure_bara);
    for component in reaction.components {
        let s = component_species(component);
        if s.phase != SpeciesPhase::IdealGas {
            value -= component.coefficient * activity(s.name, activities).ln();
        }
    }
    value
}

/// The `ln` of the target gas's equilibrium fugacity, divided by 1 bar.
#[must_use]
pub fn ln_equilibrium_gas_fugacity(
    reaction: &Reaction,
    target: &str,
    other_fugacities: &[(&str, f64)],
    activities: &[(&str, f64)],
    temperature: f64,
    pressure_bara: f64,
) -> Option<f64> {
    let target_component = component(reaction, target)?;
    let mut value =
        ln_equilibrium_gas_fugacity_quotient(reaction, activities, temperature, pressure_bara);
    for component in reaction.components {
        let s = component_species(component);
        if s.phase != SpeciesPhase::IdealGas || s.name == target {
            continue;
        }
        let (_, fugacity) = other_fugacities.iter().find(|(name, _)| *name == s.name)?;
        if !fugacity.is_finite() || *fugacity <= 0.0 {
            return None;
        }
        value -= component.coefficient * fugacity.ln();
    }
    Some(value / target_component.coefficient)
}

/// The standard enthalpy per mole of the target gas, J/mol.
#[must_use]
pub fn enthalpy_per_mole(reaction: &Reaction, target: &str, temperature: f64) -> Option<f64> {
    let coefficient = component(reaction, target)?.coefficient;
    Some(standard_enthalpy_of_reaction(reaction, temperature) / coefficient)
}

/// The sum of the gas coefficients.
#[must_use]
pub fn gas_mole_change(reaction: &Reaction) -> f64 {
    reaction
        .components
        .iter()
        .filter(|component| component_species(component).phase == SpeciesPhase::IdealGas)
        .map(|component| component.coefficient)
        .sum()
}

/// The species of the reaction whose uncertainty is unquantified.
#[must_use]
pub fn species_without_uncertainty(reaction: &Reaction) -> Vec<&'static str> {
    reaction
        .components
        .iter()
        .filter(|component| {
            let s = component_species(component);
            s.formation_enthalpy_uncertainty.is_none() || s.entropy_uncertainty.is_none()
        })
        .map(|component| component_species(component).name)
        .collect()
}

/// Whether every species is inside its heat-capacity data range.
#[must_use]
pub fn reaction_within_data_range(reaction: &Reaction, temperature: f64) -> bool {
    reaction
        .components
        .iter()
        .all(|component| is_within_data_range(component_species(component), temperature))
}

/// Whether any species uses the metastable 1-bar liquid water reference.
#[must_use]
pub fn reaction_uses_metastable_liquid(reaction: &Reaction, temperature: f64) -> bool {
    reaction.components.iter().any(|component| {
        uses_metastable_liquid_reference(component_species(component), temperature)
    })
}

/// Whether every element balances in the reaction.
#[must_use]
pub fn element_balance(reaction: &Reaction) -> bool {
    let mut totals: BTreeMap<&'static str, f64> = BTreeMap::new();
    for component in reaction.components {
        for (element, count) in component_species(component).elements {
            *totals.entry(element).or_insert(0.0) += component.coefficient * count;
        }
    }
    totals.values().all(|total| total.abs() < ELEMENT_TOLERANCE)
}

/// The mercury vapour pressure from the liquid-mercury reaction, bara.
#[must_use]
pub fn mercury_vapour_pressure(temperature: f64) -> f64 {
    let liquid = reaction(&HG_REACTIONS, "liquid-mercury")
        .expect("the mercury catalogue carries the liquid-mercury reaction");
    ln_k(liquid, temperature).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalogue_reaction_balances_its_elements() {
        for reaction in H2S_REACTIONS.iter().chain(HG_REACTIONS.iter()) {
            assert!(
                element_balance(reaction),
                "{} does not balance",
                reaction.key
            );
        }
    }

    #[test]
    fn every_species_has_consistent_segments() {
        for s in &SPECIES {
            match &s.cp {
                CpData::Shomate(segments) => {
                    assert!(!segments.is_empty(), "{} has no segment", s.name);
                    for segment in *segments {
                        assert!(
                            segment.max_temperature > segment.min_temperature,
                            "{} has a non-positive segment",
                            s.name
                        );
                    }
                }
                CpData::RobieHemingway(polynomial) => {
                    assert!(
                        polynomial.max_temperature > polynomial.min_temperature,
                        "{} has a non-positive range",
                        s.name
                    );
                }
            }
            assert!(!s.source.is_empty(), "{} has no citation", s.name);
        }
    }

    #[test]
    fn a_handful_of_pinned_rows_hold() {
        assert!((species("troilite").unwrap().formation_enthalpy_298 + 101_671.0).abs() < 1e-9);
        assert!((species("siderite").unwrap().formation_enthalpy_298 + 755_900.0).abs() < 1e-9);
        assert!((species("pyrite").unwrap().formation_enthalpy_298 + 171_500.0).abs() < 1e-9);
        assert!((species("mercury").unwrap().formation_enthalpy_298 - 61_380.0).abs() < 1e-9);
        assert!((entropy_298(species("troilite").unwrap()) - 60.35430145841747).abs() < 1e-9);
    }

    #[test]
    fn the_catalogues_carry_their_keys() {
        assert_eq!(H2S_REACTIONS.len(), 7);
        assert_eq!(HG_REACTIONS.len(), 7);
        assert!(reaction(&H2S_REACTIONS, "anhydrite-TSR").is_some());
        assert!(reaction(&HG_REACTIONS, "metacinnabar-pyrite-siderite").is_some());
        assert!(reaction(&H2S_REACTIONS, "siderite-magnetite").is_some());
    }
}
