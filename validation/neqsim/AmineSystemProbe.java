import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.util.amines.AmineSystem;

// `AmineSystem`, every carried state variable and getter, plus the flash path as evidence.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AmineSystemProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar AmineSystemProbe > captures/amine_system_probe.tsv
//
// The private state is read by reflection after every setter, so the setter order and the
// heat calculator's own defaults are visible. `createSystem` is dumped as the component
// slate it adds, with the amounts and the total. The last two scenarios are evidence: one
// calls the setters in the wrong order, one records what the electrolyte-CPA flash path
// answers. A call that throws is `REFUSED` with its class and message, never dropped.

public class AmineSystemProbe {
  private interface Call {
    double evaluate() throws Exception;
  }

  private interface Attempt {
    double evaluate() throws Exception;
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (Throwable error) {
      refuse(key, error);
    }
  }

  private static void printText(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void printBool(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void refuse(String key, Throwable error) {
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
        String.valueOf(error.getMessage()).replace('\n', ' '));
  }

  private static void attempt(String key, Attempt attempt) {
    long start = System.nanoTime();
    try {
      double value = attempt.evaluate();
      System.out.printf(Locale.ROOT, "%s\t%.17g\t%d%n", key, value,
          (System.nanoTime() - start) / 1_000_000L);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s\t%d%n", key,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '),
          (System.nanoTime() - start) / 1_000_000L);
    }
  }

  private static Object field(Object target, String name) throws ReflectiveOperationException {
    Field declared = target.getClass().getDeclaredField(name);
    declared.setAccessible(true);
    return declared.get(target);
  }

  private static double privateDouble(Object target, String method)
      throws ReflectiveOperationException {
    Method declared = target.getClass().getDeclaredMethod(method);
    declared.setAccessible(true);
    return (double) declared.invoke(target);
  }

  private static String privateText(Object target, String method)
      throws ReflectiveOperationException {
    Method declared = target.getClass().getDeclaredMethod(method);
    declared.setAccessible(true);
    return String.valueOf(declared.invoke(target));
  }

  private static void dumpState(String id, String stage, AmineSystem system) {
    String prefix = id + "." + stage + ".";
    try {
      print(prefix + "amine_mass_fraction", () -> (double) field(system, "amineMassFraction"));
      print(prefix + "amine_mol_fraction", () -> (double) field(system, "amineMolFraction"));
      print(prefix + "water_mol_fraction", () -> (double) field(system, "waterMolFraction"));
      print(prefix + "co2_mol_fraction", () -> (double) field(system, "co2MolFraction"));
      print(prefix + "h2s_mol_fraction", () -> (double) field(system, "h2sMolFraction"));
      print(prefix + "piperazine_mol_fraction",
          () -> (double) field(system, "piperazineMolFraction"));
      print(prefix + "co2_loading", () -> (double) field(system, "co2Loading"));
      printBool(prefix + "has_h2s", (boolean) field(system, "hasH2S"));
      printBool(prefix + "initialized", (boolean) field(system, "initialized"));
      Object heat = field(system, "heatCalc");
      printText(prefix + "heat_amine_type", String.valueOf(field(heat, "amineType")));
      print(prefix + "heat_mass_fraction", () -> (double) field(heat, "amineConcentration"));
      print(prefix + "heat_co2_loading", () -> (double) field(heat, "co2Loading"));
      print(prefix + "heat_temperature", () -> (double) field(heat, "temperature"));
      print(prefix + "amine_molar_mass", () -> privateDouble(system, "getAmineMolarMass"));
      printText(prefix + "ke_amine_type", privateText(system, "mapToKentEisenbergType"));
    } catch (ReflectiveOperationException error) {
      refuse(prefix + "state", error);
    }
  }

  private static void dumpSystem(String id, AmineSystem system) {
    String prefix = id + ".system.";
    try {
      SystemInterface fluid = system.createSystem();
      int count = fluid.getNumberOfComponents();
      print(prefix + "component_count", () -> count);
      for (int i = 0; i < count; i++) {
        final int index = i;
        printText(prefix + "component." + index + ".name", fluid.getComponent(i).getName());
        print(prefix + "component." + index + ".moles",
            () -> fluid.getComponent(index).getNumberOfmoles());
      }
      print(prefix + "total_moles", fluid::getTotalNumberOfMoles);
      print(prefix + "temperature", fluid::getTemperature);
      print(prefix + "pressure", fluid::getPressure);
      printText(prefix + "mixing_rule", String.valueOf(fluid.getMixingRuleName()));
      printText(prefix + "to_string", system.toString().replace('\n', '|'));
    } catch (Throwable error) {
      refuse(prefix + "slate", error);
    }
  }

  private static void dumpGetters(String id, AmineSystem system) {
    printText(id + ".getter.amine_type", system.getAmineType().name());
    print(id + ".getter.co2_partial_pressure", system::getCO2PartialPressure);
    print(id + ".getter.heat_of_absorption_co2", system::getHeatOfAbsorptionCO2);
    print(id + ".getter.heat_of_absorption_h2s", system::getHeatOfAbsorptionH2S);
    print(id + ".getter.total_heat_released", system::getTotalHeatReleased);
  }

  private static AmineSystem build(String id, AmineSystem.AmineType type, double temperature,
      double pressure, Double concentration, Double co2, Double h2s, Double piperazine,
      boolean oneArg) {
    AmineSystem system = oneArg ? new AmineSystem(type)
        : new AmineSystem(type, temperature, pressure);
    dumpState(id, "ctor", system);
    if (concentration != null) {
      system.setAmineConcentration(concentration);
      dumpState(id, "concentration", system);
    }
    if (co2 != null) {
      system.setCO2Loading(co2);
      dumpState(id, "co2_loading", system);
    }
    if (h2s != null) {
      system.setH2SLoading(h2s);
      dumpState(id, "h2s_loading", system);
    }
    if (piperazine != null) {
      system.setPiperazineConcentration(piperazine);
      dumpState(id, "piperazine", system);
    }
    return system;
  }

  private static void scenario(String id, AmineSystem.AmineType type, Double concentration,
      Double co2, Double h2s, Double piperazine) {
    AmineSystem system = build(id, type, 313.15, 1.01325, concentration, co2, h2s, piperazine,
        false);
    dumpSystem(id, system);
    dumpGetters(id, system);
  }

  public static void main(String[] args) {
    // The class's own default constructor: 40 C, 1.01325 bara, nothing set.
    AmineSystem defaults = build("default_mea", AmineSystem.AmineType.MEA, 0.0, 0.0, null, null,
        null, null, true);
    dumpSystem("default_mea", defaults);
    dumpGetters("default_mea", defaults);

    scenario("mea_30wt_l0.4", AmineSystem.AmineType.MEA, 0.30, 0.4, null, null);
    scenario("dea_40wt_l0.35", AmineSystem.AmineType.DEA, 0.40, 0.35, null, null);
    scenario("mdea_50wt_l0.4", AmineSystem.AmineType.MDEA, 0.50, 0.4, null, null);
    scenario("amdea_45wt_pz5wt_l0.3", AmineSystem.AmineType.AMDEA, 0.45, 0.3, null, 0.05);
    scenario("amdea_45wt_nopz_l0.3", AmineSystem.AmineType.AMDEA, 0.45, 0.3, null, null);
    scenario("mea_30wt_h2s0.1", AmineSystem.AmineType.MEA, 0.30, null, 0.1, null);
    scenario("mea_30wt_h2s0.1_noconc", AmineSystem.AmineType.MEA, null, null, 0.1, null);
    scenario("noconc_l0.4", AmineSystem.AmineType.MDEA, null, 0.4, null, null);
    scenario("zeroconc_l0.4", AmineSystem.AmineType.MDEA, 0.0, 0.4, null, null);
    scenario("mea_30wt_pz5wt", AmineSystem.AmineType.MEA, 0.30, 0.0, null, 0.05);
    scenario("dea_40wt_noconc", AmineSystem.AmineType.DEA, null, null, null, null);
    scenario("amdea_45wt_noconc", AmineSystem.AmineType.AMDEA, null, null, null, null);
    scenario("dea_40wt_l0", AmineSystem.AmineType.DEA, 0.40, 0.0, null, null);
    scenario("mdea_50wt_l0_h2s0.1", AmineSystem.AmineType.MDEA, 0.50, 0.0, 0.1, null);
    scenario("dea_40wt_h2s0.1_noconc", AmineSystem.AmineType.DEA, null, null, 0.1, null);
    scenario("mdea_50wt_h2s0.1_noconc", AmineSystem.AmineType.MDEA, null, null, 0.1, null);

    // Zero loading on its own, and a non-default temperature and pressure.
    scenario("mea_30wt_l0", AmineSystem.AmineType.MEA, 0.30, 0.0, null, null);
    AmineSystem hot = build("mea_30wt_l0_T353_P2", AmineSystem.AmineType.MEA, 353.15, 2.0, 0.30,
        0.0, null, null, false);
    dumpSystem("mea_30wt_l0_T353_P2", hot);
    dumpGetters("mea_30wt_l0_T353_P2", hot);

    // Evidence: the setters in the wrong order. `setCO2Loading` before the concentration
    // stores a zero CO2 mole fraction while the loading itself survives for the getters.
    AmineSystem wrongOrder = new AmineSystem(AmineSystem.AmineType.MDEA, 313.15, 1.01325);
    wrongOrder.setCO2Loading(0.4);
    dumpState("order_loading_first", "loading_first", wrongOrder);
    wrongOrder.setAmineConcentration(0.5);
    dumpState("order_loading_first", "concentration_second", wrongOrder);
    dumpSystem("order_loading_first", wrongOrder);
    dumpGetters("order_loading_first", wrongOrder);

    // Evidence: the electrolyte-CPA flash path, recorded and not compared.
    AmineSystem flash = build("flash_mdea_50wt_l0.4", AmineSystem.AmineType.MDEA, 313.15, 1.01325,
        0.50, 0.4, null, null, false);
    attempt("flash_mdea_50wt_l0.4.flash.run_tpflash_phases", () -> {
      flash.runTPflash();
      return flash.getSystem().getNumberOfPhases();
    });
    attempt("flash_mdea_50wt_l0.4.flash.bubble_point_pressure", flash::calcBubblePointPressure);
    attempt("flash_mdea_50wt_l0.4.flash.ph", flash::getpH);
    attempt("flash_mdea_50wt_l0.4.flash.rigorous_co2_partial_pressure",
        flash::getCO2PartialPressureRigorous);
    dumpState("flash_mdea_50wt_l0.4", "after_flash", flash);
  }
}
