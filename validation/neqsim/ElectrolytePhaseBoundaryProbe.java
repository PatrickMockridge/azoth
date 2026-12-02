import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemElectrolyteCPAstatoil;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPitzer;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.saturationops.ElectrolytePhaseBoundaryResult;

/**
 * Probes ElectrolytePhaseBoundaryFlash and ElectrolytePhaseBoundaryResult at
 * neqsim-0e34f48.jar: both dispatcher specifications, the retained state, determinism,
 * the upstream acceptance gates, the refused brackets and the two routes the port does
 * not carry (the electrolyte-CPA fluid and the reactive Pitzer fluid).
 *
 * <pre>
 * javac -proc:none -cp neqsim-0e34f48.jar ElectrolytePhaseBoundaryProbe.java
 * java -cp .:neqsim-0e34f48.jar ElectrolytePhaseBoundaryProbe &gt; captures/electrolyte_phase_boundary_probe.tsv
 * </pre>
 */
public final class ElectrolytePhaseBoundaryProbe {
  private static final double LOWER_PRESSURE_BARA = 200.0;
  private static final double UPPER_PRESSURE_BARA = 400.0;
  private static final double PRESSURE_TOLERANCE_BARA = 0.25;
  private static final double LOWER_TEMPERATURE_K = 313.15;
  private static final double CPA_UPPER_TEMPERATURE_K = 1000.0;
  private static final double TEMPERATURE_TOLERANCE_K = 0.5;
  private static final int MAXIMUM_ITERATIONS = 20;

  private ElectrolytePhaseBoundaryProbe() {}

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    pitzerPressureBoundary();
    pitzerPressureDeterminism();
    pitzerTemperatureCandidates();
    electrolyteCpaTemperatureBoundary();
    reactivePitzerPressureBoundary();
    refusalPaths();
  }

  private static void section(String name) {
    System.out.printf("%n=== %s%n", name);
  }

  private static void kv(String key, double value) {
    System.out.printf(Locale.ROOT, "%-52s %.17g%n", key, value);
  }

  private static void txt(String key, Object value) {
    System.out.printf("%-52s %s%n", key, String.valueOf(value));
  }

  private static void error(String label, Throwable thrown) {
    txt(label + ".error_class", thrown.getClass().getName());
    txt(label + ".error_message", thrown.getMessage());
  }

  private static SystemPitzer createPitzerSystem(double pressureBara) {
    SystemPitzer system = new SystemPitzer(LOWER_TEMPERATURE_K, pressureBara);
    system.addComponent("methane", 5.0);
    system.addComponent("n-heptane", 2.0);
    system.addComponent("water", 55.508);
    system.addComponent("Na+", 1.0);
    system.addComponent("Cl-", 1.0);
    system.setMixingRule("classic");
    system.setMultiPhaseCheck(true);
    return system;
  }

  private static SystemPitzer createPitzerSystem() {
    return createPitzerSystem(50.0);
  }

  private static SystemInterface createElectrolyteCpaSystem() {
    SystemInterface system = new SystemElectrolyteCPAstatoil(LOWER_TEMPERATURE_K, 50.0);
    addGasOilBrine(system);
    system.setMixingRule(10);
    system.setMultiPhaseCheck(true);
    return system;
  }

  private static SystemPitzer createReactivePitzerSystem() {
    SystemPitzer system = new SystemPitzer(LOWER_TEMPERATURE_K, 50.0);
    system.addComponent("methane", 5.0);
    system.addComponent("n-heptane", 2.0);
    system.addComponent("water", 55.508);
    system.addComponent("CO2", 0.1);
    system.chemicalReactionInit();
    system.createDatabase(true);
    system.setMixingRule("classic");
    system.setMultiPhaseCheck(true);
    return system;
  }

  private static void addGasOilBrine(SystemInterface system) {
    system.addComponent("methane", 5.0);
    system.addComponent("n-heptane", 2.0);
    system.addComponent("water", 55.508);
    system.addComponent("Na+", 1.0);
    system.addComponent("Cl-", 1.0);
  }

  private static void printFeed(String label, SystemInterface system) {
    section(label + " feed");
    txt("number_of_components", system.getNumberOfComponents());
    for (int i = 0; i < system.getNumberOfComponents(); i++) {
      txt("component." + i + ".name", system.getComponent(i).getName());
      kv("component." + i + ".moles", system.getComponent(i).getNumberOfMolesInPhase());
      kv("component." + i + ".z", system.getComponent(i).getz());
    }
    kv("feed.temperature_K", system.getTemperature());
    kv("feed.pressure_bara", system.getPressure());
    kv("feed.total_moles", system.getTotalNumberOfMoles());
  }

  private static void printState(String label, SystemInterface system) {
    section(label + " retained state");
    kv("system.temperature_K", system.getTemperature());
    kv("system.pressure_bara", system.getPressure());
    kv("system.total_moles", system.getTotalNumberOfMoles());
    txt("system.number_of_phases", system.getNumberOfPhases());
    for (int phase = 0; phase < system.getNumberOfPhases(); phase++) {
      PhaseInterface phaseObject = system.getPhase(phase);
      txt("phase." + phase + ".type", phaseObject.getType());
      kv("phase." + phase + ".beta", system.getBeta(phase));
      kv("phase." + phase + ".molar_volume_m3_mol", phaseObject.getMolarVolume());
      kv("phase." + phase + ".density_kg_m3", phaseObject.getDensity());
      for (int i = 0; i < system.getNumberOfComponents(); i++) {
        String prefix = "phase." + phase + ".component." + i;
        txt(prefix + ".name", phaseObject.getComponent(i).getName());
        kv(prefix + ".x", phaseObject.getComponent(i).getx());
        kv(prefix + ".z", phaseObject.getComponent(i).getz());
        kv(prefix + ".molality", phaseObject.getComponent(i).getMolality(phaseObject));
      }
    }
    if (system.getNumberOfPhases() > 0) {
      section(label + " phase 0 z against the system z");
      for (int i = 0; i < system.getNumberOfComponents(); i++) {
        kv("phase0.z." + i, system.getPhase(0).getComponent(i).getz());
        kv("system.z." + i, system.getComponent(i).getz());
      }
    }
  }

  private static void printResult(String label, ElectrolytePhaseBoundaryResult result) {
    section(label + " result");
    txt("specification", result.getSpecification());
    txt("target_phase", result.getTargetPhase());
    kv("lower_bound", result.getLowerBound());
    kv("upper_bound", result.getUpperBound());
    kv("boundary_value", result.getBoundaryValue());
    kv("bracket_width", result.getBracketWidth());
    txt("target_present_at_lower_bound", result.isTargetPresentAtLowerBound());
    kv("target_present_value", result.getTargetPresentValue());
    kv("target_phase_fraction", result.getTargetPhaseFraction());
    txt("iterations", result.getIterations());
    txt("flash_evaluations", result.getFlashEvaluations());
    txt("evaluations_above_iterations_plus_2",
        result.getFlashEvaluations() - result.getIterations() - 2);
    txt("lower_topology", result.getLowerTopology());
    txt("upper_topology", result.getUpperTopology());
    kv("maximum_material_balance_residual", result.getMaximumMaterialBalanceResidual());
    kv("maximum_phase_normalization_residual", result.getMaximumPhaseNormalizationResidual());
    kv("aqueous_charge_molality", result.getAqueousChargeMolality());
    kv("maximum_ion_mole_fraction_outside_aqueous",
        result.getMaximumIonMoleFractionOutsideAqueous());
    kv("maximum_log_fugacity_residual", result.getMaximumLogFugacityResidual());
    kv("maximum_absolute_element_balance_residual",
        result.getMaximumAbsoluteElementBalanceResidual());
    kv("maximum_absolute_reaction_log_residual",
        result.getMaximumAbsoluteReactionLogResidual());
  }

  private static ElectrolytePhaseBoundaryResult solvePressure(SystemInterface system) {
    return new ThermodynamicOperations(system)
        .electrolytePhaseBoundaryPressureFlash(PhaseType.GAS, LOWER_PRESSURE_BARA,
            UPPER_PRESSURE_BARA, PRESSURE_TOLERANCE_BARA, MAXIMUM_ITERATIONS);
  }

  private static void pitzerPressureBoundary() {
    SystemPitzer system = createPitzerSystem();
    printFeed("pitzer_pressure", system);
    try {
      ElectrolytePhaseBoundaryResult result = solvePressure(system);
      printResult("pitzer_pressure", result);
      printState("pitzer_pressure", system);
    } catch (Throwable thrown) {
      error("pitzer_pressure", thrown);
      printState("pitzer_pressure", system);
    }
  }

  private static void pitzerPressureDeterminism() {
    section("pitzer_pressure_determinism");
    try {
      SystemPitzer first = createPitzerSystem();
      ElectrolytePhaseBoundaryResult firstResult = solvePressure(first);
      SystemPitzer second = createPitzerSystem();
      ElectrolytePhaseBoundaryResult secondResult = solvePressure(second);
      SystemPitzer cloned = createPitzerSystem().clone();
      ElectrolytePhaseBoundaryResult clonedResult = solvePressure(cloned);
      kv("first.lower_bound", firstResult.getLowerBound());
      kv("second.lower_bound", secondResult.getLowerBound());
      kv("clone.lower_bound", clonedResult.getLowerBound());
      kv("first.upper_bound", firstResult.getUpperBound());
      kv("second.upper_bound", secondResult.getUpperBound());
      kv("clone.upper_bound", clonedResult.getUpperBound());
      kv("first.boundary_value", firstResult.getBoundaryValue());
      kv("second.boundary_value", secondResult.getBoundaryValue());
      kv("clone.boundary_value", clonedResult.getBoundaryValue());
      txt("first.iterations", firstResult.getIterations());
      txt("second.iterations", secondResult.getIterations());
      txt("clone.iterations", clonedResult.getIterations());
      txt("first.flash_evaluations", firstResult.getFlashEvaluations());
      txt("second.flash_evaluations", secondResult.getFlashEvaluations());
      txt("clone.flash_evaluations", clonedResult.getFlashEvaluations());
      txt("lower_bound_equal", firstResult.getLowerBound() == secondResult.getLowerBound());
      txt("boundary_value_equal", firstResult.getBoundaryValue() == secondResult.getBoundaryValue());
      txt("topology_equal", firstResult.getLowerTopology().equals(secondResult.getLowerTopology()));
    } catch (Throwable thrown) {
      error("pitzer_pressure_determinism", thrown);
    }
  }

  private static void pitzerTemperatureCandidate(String label, SystemPitzer system,
      PhaseType targetPhase, double lowerTemperatureK, double upperTemperatureK) {
    section(label);
    printFeed(label, system);
    try {
      ElectrolytePhaseBoundaryResult result = new ThermodynamicOperations(system)
          .electrolytePhaseBoundaryTemperatureFlash(targetPhase, lowerTemperatureK,
              upperTemperatureK, TEMPERATURE_TOLERANCE_K, MAXIMUM_ITERATIONS);
      printResult(label, result);
      printState(label, system);
    } catch (Throwable thrown) {
      error(label, thrown);
      printState(label, system);
    }
  }

  private static void pitzerTemperatureCandidates() {
    pitzerTemperatureCandidate("pitzer_temperature_oil_50bara",
        createPitzerSystem(50.0), PhaseType.OIL, LOWER_TEMPERATURE_K, 600.0);
    pitzerTemperatureCandidate("pitzer_temperature_gas_450bara",
        createPitzerSystem(450.0), PhaseType.GAS, LOWER_TEMPERATURE_K, 600.0);
    pitzerTemperatureCandidate("pitzer_temperature_gas_500bara",
        createPitzerSystem(500.0), PhaseType.GAS, LOWER_TEMPERATURE_K, 600.0);
    pitzerTemperatureCandidate("pitzer_temperature_aqueous_50bara",
        createPitzerSystem(50.0), PhaseType.AQUEOUS, LOWER_TEMPERATURE_K, 600.0);
  }

  private static void electrolyteCpaTemperatureBoundary() {
    String label = "electrolyte_cpa_temperature_aqueous";
    SystemInterface system = createElectrolyteCpaSystem();
    printFeed(label, system);
    try {
      ElectrolytePhaseBoundaryResult result = new ThermodynamicOperations(system)
          .electrolytePhaseBoundaryTemperatureFlash(PhaseType.AQUEOUS, LOWER_TEMPERATURE_K,
              CPA_UPPER_TEMPERATURE_K, TEMPERATURE_TOLERANCE_K, MAXIMUM_ITERATIONS);
      printResult(label, result);
      printState(label, system);
    } catch (Throwable thrown) {
      error(label, thrown);
      printState(label, system);
    }
  }

  private static void reactivePitzerPressureBoundary() {
    String label = "reactive_pitzer_pressure";
    SystemPitzer system = createReactivePitzerSystem();
    printFeed(label, system);
    try {
      ElectrolytePhaseBoundaryResult result = new ThermodynamicOperations(system)
          .electrolytePhaseBoundaryPressureFlash(PhaseType.GAS, LOWER_PRESSURE_BARA,
              UPPER_PRESSURE_BARA, 0.5, MAXIMUM_ITERATIONS);
      printResult(label, result);
      printState(label, system);
    } catch (Throwable thrown) {
      error(label, thrown);
      printState(label, system);
    }
  }

  private static void refusalPaths() {
    String unbracketed = "pitzer_unbracketed_aqueous";
    SystemPitzer unbracketedSystem = createPitzerSystem();
    printFeed(unbracketed, unbracketedSystem);
    double unbracketedTemperature = unbracketedSystem.getTemperature();
    try {
      new ThermodynamicOperations(unbracketedSystem)
          .electrolytePhaseBoundaryTemperatureFlash(PhaseType.AQUEOUS, LOWER_TEMPERATURE_K,
              LOWER_TEMPERATURE_K + 10.0, TEMPERATURE_TOLERANCE_K, MAXIMUM_ITERATIONS);
    } catch (Throwable thrown) {
      error(unbracketed, thrown);
    }
    kv(unbracketed + ".feed_temperature_after", unbracketedSystem.getTemperature());
    txt(unbracketed + ".feed_temperature_unchanged",
        unbracketedSystem.getTemperature() == unbracketedTemperature);

    String reversed = "pitzer_reversed_bounds";
    SystemPitzer reversedSystem = createPitzerSystem();
    printFeed(reversed, reversedSystem);
    double reversedTemperature = reversedSystem.getTemperature();
    try {
      new ThermodynamicOperations(reversedSystem)
          .electrolytePhaseBoundaryPressureFlash(PhaseType.GAS, UPPER_PRESSURE_BARA,
              LOWER_PRESSURE_BARA, PRESSURE_TOLERANCE_BARA, MAXIMUM_ITERATIONS);
    } catch (Throwable thrown) {
      error(reversed, thrown);
    }
    kv(reversed + ".feed_temperature_after", reversedSystem.getTemperature());
    txt(reversed + ".feed_temperature_unchanged",
        reversedSystem.getTemperature() == reversedTemperature);
  }
}
