// `SimpleTEGAbsorber` on classic SRK at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleTEGAbsorberClassicProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleTEGAbsorberClassicProbe \
//       > captures/simple_teg_absorber_classic_probe.tsv
//
// A standalone classic-SRK contactor basis: 1 MSm3/day wet gas, 100 kg/hr lean TEG.

import java.lang.reflect.Field;
import java.util.Locale;
import neqsim.process.equipment.absorber.SimpleTEGAbsorber;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

public class SimpleTEGAbsorberClassicProbe {
  private interface Call {
    double evaluate() throws Exception;
  }

  private static void number(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
          String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value == null ? "" : value.replace('\n', ' '));
  }

  private static void bool(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static Object field(Object target, String name) {
    for (Class<?> type = target.getClass(); type != null; type = type.getSuperclass()) {
      try {
        Field declared = type.getDeclaredField(name);
        declared.setAccessible(true);
        return declared.get(target);
      } catch (NoSuchFieldException error) {
        // continue
      } catch (Throwable error) {
        throw new RuntimeException(error);
      }
    }
    throw new IllegalArgumentException("no field " + name + " on " + target.getClass());
  }

  private static double numberField(Object target, String name) {
    return ((Number) field(target, name)).doubleValue();
  }

  private static void dumpPhase(String prefix, SystemInterface system, int p) {
    PhaseInterface phase = system.getPhase(p);
    String base = prefix + ".phase." + p;
    text(base + ".type", phase.getPhaseTypeName());
    number(base + ".beta", phase::getBeta);
    number(base + ".moles", phase::getNumberOfMolesInPhase);
    number(base + ".temperature", phase::getTemperature);
    number(base + ".pressure", phase::getPressure);
    number(base + ".enthalpy_J", phase::getEnthalpy);
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface component = phase.getComponent(i);
      String cp = base + ".component." + i;
      text(cp + ".name", component.getName());
      number(cp + ".x", component::getx);
      number(cp + ".moles_in_phase", component::getNumberOfMolesInPhase);
      number(cp + ".moles_total", component::getNumberOfmoles);
      number(cp + ".fugacity_coefficient", component::getFugacityCoefficient);
    }
  }

  private static void dumpSystem(String prefix, SystemInterface system) {
    number(prefix + ".phase_count", system::getNumberOfPhases);
    number(prefix + ".total_moles", system::getTotalNumberOfMoles);
    number(prefix + ".temperature", system::getTemperature);
    number(prefix + ".pressure", system::getPressure);
    number(prefix + ".enthalpy_J", system::getEnthalpy);
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      dumpPhase(prefix, system, p);
    }
  }

  private static void dumpStream(String prefix, StreamInterface stream) {
    if (stream == null) {
      text(prefix + ".present", "false");
      return;
    }
    text(prefix + ".present", "true");
    text(prefix + ".name", stream.getName());
    number(prefix + ".kg_per_hr", () -> stream.getFlowRate("kg/hr"));
    number(prefix + ".mole_per_sec", () -> stream.getFlowRate("mole/sec"));
    dumpSystem(prefix + ".system", stream.getThermoSystem());
  }

  public static void main(String[] args) {
    SystemInterface gas = new SystemSrkEos(303.15, 70.0);
    gas.addComponent("methane", 0.899);
    gas.addComponent("ethane", 0.05);
    gas.addComponent("propane", 0.02);
    gas.addComponent("CO2", 0.02);
    gas.addComponent("nitrogen", 0.01);
    gas.addComponent("water", 0.001);
    gas.setMixingRule("classic");
    gas.setMultiPhaseCheck(false);

    Stream gasFeed = new Stream("gas feed", gas);
    gasFeed.setFlowRate(1.0, "MSm3/day");
    gasFeed.setTemperature(30.0, "C");
    gasFeed.setPressure(70.0, "bara");

    SystemInterface teg = new SystemSrkEos(308.15, 70.0);
    teg.addComponent("TEG", 0.995);
    teg.addComponent("water", 0.005);
    teg.setMixingRule("classic");
    teg.setMultiPhaseCheck(false);

    Stream leanTeg = new Stream("lean TEG", teg);
    leanTeg.setFlowRate(100.0, "kg/hr");

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("classic TEG contactor");
    absorber.addGasInStream(gasFeed);
    absorber.addSolventInStream(leanTeg);
    absorber.setNumberOfStages(6);
    absorber.setStageEfficiency(0.25);
    absorber.setInternalDiameter(2.0);

    ProcessSystem process = new ProcessSystem();
    process.add(gasFeed);
    process.add(leanTeg);
    process.add(absorber);
    process.run();

    System.out.printf(Locale.ROOT, "# classic_srk_default%n");
    dumpStream("gas_in", gasFeed);
    dumpStream("solvent_in", leanTeg);
    dumpStream("gas_out", absorber.getGasOutStream());
    dumpStream("solvent_out", absorber.getSolventOutStream());
    dumpStream("mixed_stream", absorber.getOutStream());

    number("number_of_stages", absorber::getNumberOfStages);
    number("stage_efficiency", absorber::getStageEfficiency);
    number("number_of_theoretical_stages", absorber::getNumberOfTheoreticalStages);
    number("ntu", absorber::getNTU);
    number("kwater", absorber::getKwater);
    number("absorption_factor", absorber::getAbsorptionFactor);
    number("absorption_efficiency", () -> numberField(absorber, "absorptionEfficiency"));
    number("equilibrium_liquid_teg_weight_fraction",
        absorber::getEquilibriumLiquidTEGWeightFraction);
    bool("equilibrium_liquid_glycol_rich", absorber.isEquilibriumLiquidGlycolRich());
    bool("has_hydrocarbon_liquid", absorber.hasHydrocarbonLiquid());
    number("hydrocarbon_liquid_mole_fraction", absorber::getHydrocarbonLiquidMoleFraction);
    number("private.gas_phase_index", () -> numberField(absorber, "gasPhaseIndex"));
    number("private.solvent_phase_index", () -> numberField(absorber, "solventPhaseIndex"));
  }
}
