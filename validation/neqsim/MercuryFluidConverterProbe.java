import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.mercury.MercuryFluidConverter;
import neqsim.thermo.util.mercury.MercuryPhaseEquilibrium;
import neqsim.thermo.util.readwrite.EclipseFluidReadWrite;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

// `MercuryFluidConverter`: a characterized E300 fluid converted to UMR-PRU-MC, the
// pseudo-component properties preserved, and the mercury-content units round-tripped
// through the phase equilibrium.
//
// The E300 fixture is the NeqSim test's, extracted from the pin:
//     git -C /home/patrick/Neqsim show \
//       588eeac:src/test/java/neqsim/thermo/util/readwrite/fluid1.e300 > /tmp/fluid1.e300
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar MercuryFluidConverterProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar MercuryFluidConverterProbe /tmp/fluid1.e300 \
//         > captures/mercury_fluid_converter_probe.tsv

public final class MercuryFluidConverterProbe {
  private MercuryFluidConverterProbe() {}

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

  private static void components(String key, SystemInterface fluid) {
    print(key + ".count", fluid.getPhase(0)::getNumberOfComponents);
    print(key + ".total_moles", fluid::getTotalNumberOfMoles);
    print(key + ".temperature", fluid::getTemperature);
    print(key + ".pressure", fluid::getPressure);
    for (int index = 0; index < fluid.getPhase(0).getNumberOfComponents(); index++) {
      final int i = index;
      ComponentInterface component = fluid.getPhase(0).getComponent(index);
      String prefix = key + ".component." + index;
      printText(prefix + ".name", component.getComponentName());
      print(prefix + ".moles", component::getNumberOfmoles);
      print(prefix + ".z", component::getz);
      print(prefix + ".mw", component::getMolarMass);
      print(prefix + ".tc", component::getTC);
      print(prefix + ".pc", component::getPC);
      print(prefix + ".omega", component::getAcentricFactor);
      print(prefix + ".tb", component::getNormalBoilingPoint);
      print(prefix + ".critical_volume", component::getCriticalVolume);
      print(prefix + ".density", component::getNormalLiquidDensity);
      print(prefix + ".parachor", component::getParachorParameter);
      print(prefix + ".rackett_z", component::getRacketZ);
      print(prefix + ".volume_correction", component::getVolumeCorrectionConst);
      printFlag(prefix + ".tbp", component.isIsTBPfraction());
      printFlag(prefix + ".plus", component.isIsPlusFraction());
      print(prefix + ".identifier", () -> i);
    }
  }

  private static double gasFraction(SystemInterface fluid, double temperature, double pressure) {
    SystemInterface copy = fluid.clone();
    copy.setTemperature(temperature);
    copy.setPressure(pressure);
    copy.setMultiPhaseCheck(true);
    new ThermodynamicOperations(copy).TPflash();
    if (!copy.hasPhaseType("gas")) {
      return Double.NaN;
    }
    return copy.getBeta(copy.getPhaseNumberOfPhase("gas"));
  }

  private static void e300(String path) {
    SystemInterface source = EclipseFluidReadWrite.read(path);
    components("source", source);
    SystemInterface converted = MercuryFluidConverter.toUmrPruMc(source, 100.0, "ug/Sm3");
    components("converted", converted);
    print("source.gas_fraction.333_15_60", () -> gasFraction(source, 333.15, 60.0));
    print("converted.gas_fraction.333_15_60", () -> gasFraction(converted, 333.15, 60.0));
    print("source.gas_fraction.288_15_1_01325", () -> gasFraction(source, 288.15, 1.01325));
    print(
        "converted.gas_fraction.288_15_1_01325",
        () -> gasFraction(converted, 288.15, 1.01325));
    ComponentInterface mercury = converted.getPhase(0).getComponent("mercury");
    print("converted.mercury_z", mercury::getz);
    print("converted.mercury_moles", mercury::getNumberOfmoles);
    print(
        "converted.mercury_ug_sm3",
        () -> mercury.getz() * mercury.getMolarMass() * 1.0e9 * 42.29255785);
  }

  private static SystemInterface gas() {
    SystemInterface gas = new SystemSrkEos(293.15, 50.0);
    gas.addComponent("methane", 0.9);
    gas.addComponent("ethane", 0.1);
    gas.setMixingRule("classic");
    return gas;
  }

  private static void roundTrips() {
    String[][] cases = {
      {"50.0", "ug/Sm3"}, {"50.0", "ug/Nm3"}, {"20.0", "ug/kg"}, {"3.0", "ppb"},
      {"2.0e-8", "mole fraction"},
    };
    for (String[] item : cases) {
      double content = Double.parseDouble(item[0]);
      String unit = item[1];
      String key = "roundtrip." + unit.replace('/', '_') + "." + item[0];
      SystemInterface converted = MercuryFluidConverter.toUmrPruMc(gas(), content, unit);
      print(key + ".mercury_z", converted.getPhase(0).getComponent("mercury")::getz);
      MercuryPhaseEquilibrium equilibrium = new MercuryPhaseEquilibrium(converted);
      equilibrium.run();
      print(key + ".phase_count", () -> equilibrium.getFluid().getNumberOfPhases());
      print(key + ".mercury_concentration", () -> equilibrium.getMercuryConcentration(0, unit));
      print(key + ".mercury_moles", () -> equilibrium.getFluid().getPhase(0).getComponent("mercury").getNumberOfmoles());
    }
  }

  private static SystemInterface wetGas() {
    SystemInterface gas = new SystemSrkEos(293.15, 50.0);
    gas.addComponent("methane", 0.9);
    gas.addComponent("water", 0.1);
    gas.addComponent("mercury", 1.0e-7);
    gas.setMixingRule("classic");
    return gas;
  }

  private static void keepReplaceRemove() {
    SystemInterface kept = MercuryFluidConverter.toUmrPruMc(wetGas());
    components("kept", kept);
    SystemInterface replaced = MercuryFluidConverter.toUmrPruMc(wetGas(), 5.0e-9, "mole fraction");
    print("replaced.count", replaced.getPhase(0)::getNumberOfComponents);
    print("replaced.mercury_z", replaced.getPhase(0).getComponent("mercury")::getz);
    SystemInterface removed = MercuryFluidConverter.toUmrPruMc(wetGas(), 0.0, "ug/Sm3");
    print("removed.count", removed.getPhase(0)::getNumberOfComponents);
    printFlag("removed.has_mercury", removed.getPhase(0).hasComponent("mercury"));
    new ThermodynamicOperations(kept).TPflash();
    printFlag("kept.has_aqueous", kept.hasPhaseType("aqueous"));
  }

  private static void refusals() {
    String[][] cases = {
      {"-1.0", "ppb"}, {"1.0", "mg/l"}, {"1.5", "mole fraction"}, {"2.0e9", "ug/kg"},
    };
    for (String[] item : cases) {
      double content = Double.parseDouble(item[0]);
      String unit = item[1];
      try {
        MercuryFluidConverter.toUmrPruMc(gas(), content, unit);
        printText("refuse." + unit.replace('/', '_') + "." + item[0], "ACCEPTED");
      } catch (RuntimeException error) {
        printText("refuse." + unit.replace('/', '_') + "." + item[0], "REFUSED\t" + error.getMessage());
      }
    }
    try {
      MercuryFluidConverter.toUmrPruMc(null);
      printText("refuse.null", "ACCEPTED");
    } catch (RuntimeException error) {
      printText("refuse.null", "REFUSED\t" + error.getMessage());
    }
  }

  public static void main(String[] args) {
    printText("probe", "MercuryFluidConverterProbe");
    printText("commit", "588eeac33876026318887e4ef4a5697e0cfe9a80");
    if (args.length > 0) {
      e300(args[0]);
    }
    roundTrips();
    keepReplaceRemove();
    refusals();
  }
}
