import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemUMRPRUEos;
import neqsim.thermo.system.SystemUMRPRUMCEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

// `SystemUMRPRUMCEos`: the UMR-PRU-MC fluid the mercury classes are built on. The probe
// flashes the MercuryPhaseEquilibrium test fluids on the MC set, on the plain UMR-PRU set
// and on SRK, and prints every phase state the kernels are held to.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar UmrPruMcProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar UmrPruMcProbe \
//         > captures/umr_pru_mc_probe.tsv
//
// Keys are dot-qualified, values one per line. A state the class throws on is `REFUSED`
// with its message. Every measurement builds its own fluid: `setMultiPhaseCheck(true)` is
// a system flag and reusing a flashed fluid changes the next answer.

public final class UmrPruMcProbe {
  private UmrPruMcProbe() {}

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

  private static SystemInterface fluid(
      String model,
      double temperatureC,
      double pressure,
      String[] names,
      double[] moles,
      String[] extraNames,
      double[] extraMoles,
      double mercuryFraction) {
    SystemInterface fluid;
    if ("umr_pru_mc".equals(model)) {
      fluid = new SystemUMRPRUMCEos(273.15 + temperatureC, pressure);
    } else if ("umr_pru".equals(model)) {
      fluid = new SystemUMRPRUEos(273.15 + temperatureC, pressure);
    } else {
      fluid = new SystemSrkEos(273.15 + temperatureC, pressure);
    }
    double total = 0.0;
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], moles[i]);
      total += moles[i];
    }
    for (int i = 0; i < extraNames.length; i++) {
      fluid.addComponent(extraNames[i], extraMoles[i]);
      total += extraMoles[i];
    }
    if (mercuryFraction > 0.0) {
      fluid.addComponent("mercury", total * mercuryFraction / (1.0 - mercuryFraction));
    }
    if ("umr_pru_mc".equals(model) || "umr_pru".equals(model)) {
      fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    } else {
      fluid.setMixingRule("classic");
    }
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  private static void report(String key, SystemInterface fluid) {
    print(key + ".temperature", fluid::getTemperature);
    print(key + ".pressure", fluid::getPressure);
    print(key + ".components", fluid.getPhase(0)::getNumberOfComponents);
    print(key + ".total_moles", fluid::getTotalNumberOfMoles);
    print(key + ".total_mercury_moles",
        () -> fluid.getPhase(0).getComponent("mercury").getNumberOfmoles());
    try {
      new ThermodynamicOperations(fluid).TPflash();
      fluid.init(1);
    } catch (RuntimeException error) {
      printText(key + ".flash", "REFUSED\t" + error.getMessage());
      return;
    }
    printText(key + ".flash", "OK");
    print(key + ".phase_count", fluid::getNumberOfPhases);
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      final int phase = p;
      PhaseInterface phaseObject = fluid.getPhase(p);
      String prefix = key + ".phase." + p;
      printText(prefix + ".type", phaseObject.getType().name().toLowerCase(Locale.ROOT));
      print(prefix + ".beta", () -> fluid.getBeta(phase));
      print(prefix + ".z", phaseObject::getZ);
      print(prefix + ".density", () -> phaseObject.getDensity("kg/m3"));
      print(prefix + ".molar_mass", phaseObject::getMolarMass);
      print(prefix + ".molar_volume", phaseObject::getMolarVolume);
      for (int i = 0; i < phaseObject.getNumberOfComponents(); i++) {
        final int component = i;
        String name = phaseObject.getComponent(i).getComponentName();
        print(prefix + ".x." + name, () -> phaseObject.getComponent(component).getx());
        print(prefix + ".phi." + name, () -> phaseObject.getComponent(component).getFugacityCoefficient());
      }
    }
  }

  /** The dry condensate, on the MC set, the plain UMR-PRU set and SRK. */
  private static void modelComparison() {
    String[] extras = new String[0];
    double[] extraMoles = new double[0];
    report("dry.umr_pru_mc",
        fluid("umr_pru_mc", -30.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES, extras, extraMoles, 2.0e-9));
    report("dry.umr_pru",
        fluid("umr_pru", -30.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES, extras, extraMoles, 2.0e-9));
    report("dry.srk",
        fluid("srk", -30.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES, extras, extraMoles, 2.0e-9));
    report("dry.umr_pru_mc.no_mercury",
        fluid("umr_pru_mc", -30.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES, extras, extraMoles, 0.0));
  }

  /** The MercuryPhaseEquilibrium test scenarios, on the MC set. */
  private static void scenarios() {
    report("wet.umr_pru_mc",
        fluid("umr_pru_mc", 5.0, 70.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
            new String[] {"water"}, new double[] {0.15}, 2.0e-9));
    report("sour.umr_pru_mc",
        fluid("umr_pru_mc", 30.0, 60.0, GAS_NAMES, GAS_MOLES,
            new String[] {"H2S", "water"}, new double[] {0.01, 0.02}, 5.0e-9));
    report("liquid_mercury.umr_pru_mc",
        fluid("umr_pru_mc", 20.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
            new String[] {"water"}, new double[] {0.15}, 0.01));
    report("liquid_from_gas.umr_pru_mc",
        fluid("umr_pru_mc", -20.0, 70.0, GAS_NAMES, GAS_MOLES,
            new String[0], new double[0], 1.0e-7));
    report("solid.umr_pru_mc",
        fluid("umr_pru_mc", -50.0, 30.0,
            new String[] {"nitrogen", "CO2", "methane", "ethane", "propane", "n-butane"},
            new double[] {0.01, 0.02, 0.87, 0.07, 0.02, 0.01}, new String[0], new double[0], 1.0e-7));
    report("light_gas.umr_pru_mc",
        fluid("umr_pru_mc", 20.0, 50.0,
            new String[] {"methane", "propane"}, new double[] {0.9, 0.1},
            new String[0], new double[0], 1.0e-6));
    report("melting_below.umr_pru_mc",
        fluid("umr_pru_mc", 234.321 - 273.15 - 0.01, 1.01325,
            new String[] {"methane"}, new double[] {1.0}, new String[0], new double[0], 1.0e-6));
    report("melting_above.umr_pru_mc",
        fluid("umr_pru_mc", 234.321 - 273.15 + 0.01, 1.01325,
            new String[] {"methane"}, new double[] {1.0}, new String[0], new double[0], 1.0e-6));
  }

  /** The trace-mercury reference flash the equilibrium algorithm starts from. */
  private static void traceReference() {
    SystemInterface fluid = fluid("umr_pru_mc", 20.0, 21.0, CONDENSATE_NAMES, CONDENSATE_MOLES,
        new String[] {"water"}, new double[] {0.15}, 0.01);
    double otherMoles = fluid.getTotalNumberOfMoles()
        - fluid.getPhase(0).getComponent("mercury").getNumberOfmoles();
    double trace = Math.min(fluid.getPhase(0).getComponent("mercury").getNumberOfmoles(),
        1.0e-10 * otherMoles);
    fluid.addComponent("mercury",
        trace - fluid.getPhase(0).getComponent("mercury").getNumberOfmoles());
    print("trace.reference_moles", () -> trace);
    report("trace.umr_pru_mc", fluid);
  }

  /** The pure mercury reference phase: the phase class the fluid uses, classic mixing. */
  private static void pureMercury() {
    for (String model : new String[] {"umr_pru_mc", "srk"}) {
      SystemInterface fluid;
      if ("umr_pru_mc".equals(model)) {
        fluid = new SystemUMRPRUMCEos(293.15, 50.0);
      } else {
        fluid = new SystemSrkEos(293.15, 50.0);
      }
      fluid.addComponent("mercury", 1.0);
      if ("umr_pru_mc".equals(model)) {
        fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
      } else {
        fluid.setMixingRule("classic");
      }
      report("pure." + model, fluid);
    }
  }

  public static void main(String[] args) {
    printText("probe", "UmrPruMcProbe");
    printText("commit", "588eeac33876026318887e4ef4a5697e0cfe9a80");
    modelComparison();
    scenarios();
    traceReference();
    pureMercury();
  }
}
