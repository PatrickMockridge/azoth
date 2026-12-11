import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemUMRPRUMCEos;
import neqsim.thermo.util.mercury.MercuryPhaseEquilibrium;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

// `MercuryPhaseEquilibrium`: the mercury distribution between the fluid phases and a
// separate liquid or solid mercury phase, on the same fluids as the NeqSim test, plus the
// concentration and flow conversions.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar MercuryPhaseEquilibriumProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar MercuryPhaseEquilibriumProbe \
//         > captures/mercury_phase_equilibrium_probe.tsv
//
// The expected values in MercuryPhaseEquilibriumTest are libhg references with a 2 %
// tolerance; this probe records NeqSim's own answer, which is the port's oracle.

public final class MercuryPhaseEquilibriumProbe {
  private MercuryPhaseEquilibriumProbe() {}

  private static final String[] CONDENSATE_NAMES = {"nitrogen", "CO2", "methane", "ethane",
      "propane", "i-butane", "n-butane", "i-pentane", "n-pentane", "n-hexane", "n-heptane",
      "n-octane", "n-nonane", "nC10", "nC13", "nC17", "nC20"};
  private static final double[] CONDENSATE_MOLES = {0.005, 0.02, 0.55, 0.07, 0.04, 0.01,
      0.02, 0.01, 0.01, 0.015, 0.02, 0.02, 0.01, 0.015, 0.01, 0.008, 0.007};
  private static final String[] GAS_NAMES = {"nitrogen", "CO2", "methane", "ethane", "propane",
      "i-butane", "n-butane", "i-pentane", "n-pentane", "n-hexane", "benzene", "c-hexane",
      "toluene", "n-heptane"};
  private static final double[] GAS_MOLES = {0.01, 0.02, 0.85, 0.07, 0.03, 0.005, 0.008,
      0.002, 0.002, 0.001, 0.0005, 0.0005, 0.0005, 0.0005};
  private static final double[] CONCENTRATION_UNITS = {42.29255785, 44.61503};

  private interface Call {
    double evaluate();
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (RuntimeException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  private static void printText(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void printFlag(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static SystemInterface createFluid(
      double temperatureC,
      double pressure,
      String[] names,
      double[] moles,
      String[] extraNames,
      double[] extraMoles,
      double mercuryFraction) {
    SystemInterface fluid = new SystemUMRPRUMCEos(273.15 + temperatureC, pressure);
    double total = 0.0;
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], moles[i]);
      total += moles[i];
    }
    for (int i = 0; i < extraNames.length; i++) {
      fluid.addComponent(extraNames[i], extraMoles[i]);
      total += extraMoles[i];
    }
    fluid.addComponent("mercury", total * mercuryFraction / (1.0 - mercuryFraction));
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    return fluid;
  }

  private static SystemInterface createLightGas(double mercuryMoles) {
    SystemInterface fluid = new SystemUMRPRUMCEos(293.15, 50.0);
    fluid.addComponent("methane", 0.9);
    fluid.addComponent("propane", 0.1);
    fluid.addComponent("mercury", mercuryMoles);
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    return fluid;
  }

  private static SystemInterface createSrk(double mercuryMoles) {
    SystemInterface fluid = new SystemSrkEos(293.15, 50.0);
    fluid.addComponent("methane", 0.9);
    fluid.addComponent("propane", 0.1);
    fluid.addComponent("mercury", mercuryMoles);
    fluid.setMixingRule("classic");
    return fluid;
  }

  private static void report(String key, SystemInterface fluid) {
    double inputTotal = fluid.getTotalNumberOfMoles();
    double inputMercury = fluid.getPhase(0).getComponent("mercury").getNumberOfmoles();
    print(key + ".input.total_moles", () -> inputTotal);
    print(key + ".input.mercury_moles", () -> inputMercury);
    print(key + ".input.temperature", fluid::getTemperature);
    print(key + ".input.pressure", fluid::getPressure);
    MercuryPhaseEquilibrium equilibrium;
    try {
      equilibrium = new MercuryPhaseEquilibrium(fluid);
      equilibrium.run();
    } catch (RuntimeException error) {
      printText(key + ".run", "REFUSED\t" + error.getMessage());
      return;
    }
    printText(key + ".run", "OK");
    print(key + ".free_state", () -> {
      String state = equilibrium.getFreeMercuryState();
      return "none".equals(state) ? 0.0 : ("liquid".equals(state) ? 1.0 : 2.0);
    });
    printText(key + ".free_state_text", equilibrium.getFreeMercuryState());
    printFlag(key + ".has_free", equilibrium.hasFreeMercury());
    print(key + ".free_moles", equilibrium::getFreeMercuryMoles);
    print(key + ".dissolved_moles", equilibrium::getDissolvedMercuryMoles);
    print(key + ".free_fraction", equilibrium::getFreeMercuryFraction);
    print(key + ".saturation_ratio", equilibrium::getSaturationRatio);
    print(key + ".pure_mercury_fugacity", equilibrium::getPureMercuryFugacity);
    print(key + ".output.total_moles", fluid::getTotalNumberOfMoles);
    print(key + ".output.mercury_moles",
        () -> fluid.getPhase(0).getComponent("mercury").getNumberOfmoles());
    SystemInterface result = equilibrium.getFluid();
    print(key + ".phase_count", result::getNumberOfPhases);
    for (int p = 0; p < result.getNumberOfPhases(); p++) {
      final int phase = p;
      PhaseInterface phaseObject = result.getPhase(p);
      String prefix = key + ".phase." + p;
      printText(prefix + ".type", phaseObject.getType().name().toLowerCase(Locale.ROOT));
      print(prefix + ".fraction", () -> equilibrium.getPhaseFraction(phase));
      print(prefix + ".molar_mass", phaseObject::getMolarMass);
      print(prefix + ".x_mercury", () -> equilibrium.getMercuryMoleFraction(phase));
      print(prefix + ".mercury_moles",
          () -> phaseObject.getComponent("mercury").getNumberOfMolesInPhase());
      print(prefix + ".ug_sm3", () -> equilibrium.getMercuryConcentration(phase, "ug/Sm3"));
      print(prefix + ".ug_nm3", () -> equilibrium.getMercuryConcentration(phase, "ug/Nm3"));
      print(prefix + ".ug_kg", () -> equilibrium.getMercuryConcentration(phase, "ug/kg"));
      print(prefix + ".ppb", () -> equilibrium.getMercuryConcentration(phase, "ppb"));
    }
  }

  private static void scenarios() {
    report("dry",
        createFluid(-30.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
            new String[0], new double[0], 2.0e-9));
    report("wet",
        createFluid(5.0, 70.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
            new String[] {"water"}, new double[] {0.15}, 2.0e-9));
    report("sour",
        createFluid(30.0, 60.0, GAS_NAMES, GAS_MOLES,
            new String[] {"H2S", "water"}, new double[] {0.01, 0.02}, 5.0e-9));
    report("liquid_mercury",
        createFluid(20.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
            new String[] {"water"}, new double[] {0.15}, 0.01));
    report("liquid_from_gas",
        createFluid(-20.0, 70.0, GAS_NAMES, GAS_MOLES,
            new String[0], new double[0], 1.0e-7));
    report("undersaturated",
        createFluid(30.0, 60.0, GAS_NAMES, GAS_MOLES,
            new String[] {"water"}, new double[] {0.02}, 5.0e-9));
    report("solid",
        createFluid(-50.0, 30.0,
            new String[] {"nitrogen", "CO2", "methane", "ethane", "propane", "n-butane"},
            new double[] {0.01, 0.02, 0.87, 0.07, 0.02, 0.01},
            new String[0], new double[0], 1.0e-7));
    report("melting_below",
        createFluid(MercuryPhaseEquilibrium.MELTING_TEMPERATURE - 273.15 - 0.01, 1.01325,
            new String[] {"methane"}, new double[] {1.0},
            new String[0], new double[0], 1.0e-6));
    report("melting_above",
        createFluid(MercuryPhaseEquilibrium.MELTING_TEMPERATURE - 273.15 + 0.01, 1.01325,
            new String[] {"methane"}, new double[] {1.0},
            new String[0], new double[0], 1.0e-6));
    report("srk", createSrk(1.0e-6));
  }

  private static void nearSaturation() {
    MercuryPhaseEquilibrium saturated = new MercuryPhaseEquilibrium(createLightGas(1.0e-6));
    saturated.run();
    double capacity = saturated.getDissolvedMercuryMoles();
    print("capacity.dissolved_moles", () -> capacity);
    report("below", createLightGas(0.999 * capacity));
    report("above", createLightGas(1.001 * capacity));
  }

  private static void conversions() {
    double[] moleFractions = {0.0, 1.0e-12, 1.0e-9, 1.0e-6, 0.5};
    for (double x : moleFractions) {
      String key = "convert.x." + String.format(Locale.ROOT, "%.1e", x);
      print(key + ".ug_sm3",
          () -> MercuryPhaseEquilibrium.convertMercuryConcentration(x, 0.20059, 0.02, "ug/Sm3"));
      print(key + ".ug_nm3",
          () -> MercuryPhaseEquilibrium.convertMercuryConcentration(x, 0.20059, 0.02, "ug/Nm3"));
      print(key + ".ug_kg",
          () -> MercuryPhaseEquilibrium.convertMercuryConcentration(x, 0.20059, 0.02, "ug/kg"));
      print(key + ".ppb",
          () -> MercuryPhaseEquilibrium.convertMercuryConcentration(x, 0.20059, 0.02, "ppb"));
    }
    double[] flows = {1.0e-9, 1.0e-6, 1.0};
    for (double flow : flows) {
      String key = "convert.flow." + String.format(Locale.ROOT, "%.1e", flow);
      String[] units = {"mole/sec", "mole/hr", "kg/sec", "kg/min", "kg/hr", "kg/day",
          "kg/yr", "g/sec", "g/hr", "g/day", "g/yr"};
      for (String unit : units) {
        print(key + "." + unit.replace('/', '_'),
            () -> MercuryPhaseEquilibrium.convertMercuryFlow(flow, 0.20059, unit));
      }
    }
    print("convert.invalid.unit",
        () -> MercuryPhaseEquilibrium.convertMercuryConcentration(1.0e-9, 0.20059, 0.02, "mg/l"));
    print("convert.invalid.flow",
        () -> MercuryPhaseEquilibrium.convertMercuryFlow(1.0e-9, 0.20059, "tonne/hr"));
  }

  private static void refusals() {
    SystemInterface noMercury = new SystemSrkEos(293.15, 50.0);
    noMercury.addComponent("methane", 1.0);
    noMercury.setMixingRule("classic");
    try {
      new MercuryPhaseEquilibrium(noMercury);
      printText("refuse.no_mercury", "ACCEPTED");
    } catch (RuntimeException error) {
      printText("refuse.no_mercury", "REFUSED\t" + error.getMessage());
    }
    SystemInterface onlyMercury = new SystemSrkEos(293.15, 50.0);
    onlyMercury.addComponent("mercury", 1.0);
    onlyMercury.setMixingRule("classic");
    try {
      new MercuryPhaseEquilibrium(onlyMercury);
      printText("refuse.only_mercury", "ACCEPTED");
    } catch (RuntimeException error) {
      printText("refuse.only_mercury", "REFUSED\t" + error.getMessage());
    }
  }

  public static void main(String[] args) {
    printText("probe", "MercuryPhaseEquilibriumProbe");
    printText("commit", "588eeac33876026318887e4ef4a5697e0cfe9a80");
    scenarios();
    nearSaturation();
    conversions();
    refusals();
    printText("constants.sm3", Double.toString(CONCENTRATION_UNITS[0]));
    printText("constants.nm3", Double.toString(CONCENTRATION_UNITS[1]));
  }
}
