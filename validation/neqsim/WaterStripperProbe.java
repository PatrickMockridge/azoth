// NeqSim `WaterStripperColumn` at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar WaterStripperProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar WaterStripperProbe \
//       > captures/water_stripper_probe.tsv
//
// The stripper is the reverse Kremser shortcut of `SimpleAbsorber`. This probe records its
// upstream stream setup, the phase state it flashes, the reverse water transfer and both
// outlets, plus single-phase branch attempts and the dew-point setters.

import java.lang.reflect.Field;
import java.util.Locale;
import neqsim.process.equipment.absorber.WaterStripperColumn;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;

public class WaterStripperProbe {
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
    number(base + ".entropy_J_per_K", phase::getEntropy);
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
    bool(prefix + ".multiphase_check", system.doMultiPhaseCheck());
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

  private static void dumpStripper(String prefix, WaterStripperColumn stripper) {
    number(prefix + ".number_of_stages", stripper::getNumberOfStages);
    number(prefix + ".stage_efficiency", stripper::getStageEfficiency);
    number(prefix + ".number_of_theoretical_stages", stripper::getNumberOfTheoreticalStages);
    number(prefix + ".ntu", stripper::getNTU);
    number(prefix + ".private.kwater", () -> numberField(stripper, "kwater"));
    number(prefix + ".water_dew_point_temperature", stripper::getWaterDewPointTemperature);
    number(prefix + ".private.water_dew_point_temperature",
        () -> numberField(stripper, "waterDewPointTemperature"));
    number(prefix + ".private.dew_pressure", () -> numberField(stripper, "dewPressure"));
    dumpStream(prefix + ".gas_in", (StreamInterface) field(stripper, "gasInStream"));
    dumpStream(prefix + ".solvent_in", stripper.getSolventInStream());
    dumpStream(prefix + ".gas_out", stripper.getGasOutStream());
    dumpStream(prefix + ".solvent_out", stripper.getSolventOutStream());
    dumpStream(prefix + ".liquid_out", stripper.getLiquidOutStream());
    dumpStream(prefix + ".mixed_stream", stripper.getOutStream());
  }

  private static void runCase(String id, WaterStripperColumn stripper) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      stripper.run();
      dumpStripper(id, stripper);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.run\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    System.out.println();
  }

  private static WaterStripperColumn buildExample() {
    SystemInterface feedGas = new SystemSrkCPAstatoil(273.15 + 42.0, 10.0);
    feedGas.addComponent("nitrogen", 1.03);
    feedGas.addComponent("CO2", 1.42);
    feedGas.addComponent("methane", 83.88);
    feedGas.addComponent("ethane", 8.07);
    feedGas.addComponent("propane", 3.54);
    feedGas.addComponent("i-butane", 0.54);
    feedGas.addComponent("n-butane", 0.84);
    feedGas.addComponent("i-pentane", 0.21);
    feedGas.addComponent("n-pentane", 0.19);
    feedGas.addComponent("n-hexane", 0.28);
    feedGas.addComponent("water", 0.0);
    feedGas.addComponent("TEG", 0.0);
    feedGas.setMixingRule(10);
    feedGas.setMultiPhaseCheck(true);

    Stream dryFeedGas = new Stream("input stream", feedGas);
    dryFeedGas.setFlowRate(10.0, "kg/hr");
    dryFeedGas.setTemperature(200.5, "C");
    dryFeedGas.setPressure(1.21, "bara");

    SystemInterface feedTEG = feedGas.clone();
    feedTEG.setMolarComposition(new double[] {0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.09, 0.91});
    Stream tegFeed = new Stream("feed TEG", feedTEG);
    tegFeed.setFlowRate(6.1 * 1100.0, "kg/hr");
    tegFeed.setTemperature(206.3, "C");
    tegFeed.setPressure(1.21, "bara");

    WaterStripperColumn stripper = new WaterStripperColumn("SimpleTEGstripper");
    stripper.addGasInStream(dryFeedGas);
    stripper.addSolventInStream(tegFeed);
    stripper.setNumberOfStages(3);
    stripper.setStageEfficiency(0.5);

    ProcessSystem process = new ProcessSystem();
    process.add(dryFeedGas);
    process.add(tegFeed);
    process.add(stripper);
    process.run();
    return stripper;
  }

  private static WaterStripperColumn buildSinglePhase(boolean gasPhase) {
    SystemInterface fluid = new SystemSrkCPAstatoil(gasPhase ? 500.0 : 300.0, gasPhase ? 10.0 : 1.0);
    if (gasPhase) {
      fluid.addComponent("methane", 0.99);
      fluid.addComponent("water", 0.01);
    } else {
      fluid.addComponent("water", 0.5);
      fluid.addComponent("TEG", 0.5);
    }
    fluid.setMixingRule(10);
    Stream solvent = new Stream("solvent", fluid);
    solvent.setFlowRate(1.0, "kg/hr");
    solvent.setTemperature(gasPhase ? 500.0 : 300.0, "K");
    solvent.setPressure(gasPhase ? 10.0 : 1.0, "bara");
    Stream gas = new Stream("gas", fluid.clone());
    gas.setFlowRate(1.0, "kg/hr");
    gas.setTemperature(gasPhase ? 500.0 : 300.0, "K");
    gas.setPressure(gasPhase ? 10.0 : 1.0, "bara");

    WaterStripperColumn stripper = new WaterStripperColumn(gasPhase ? "gas one phase" : "aqueous one phase");
    stripper.addGasInStream(gas);
    stripper.addSolventInStream(solvent);
    stripper.setNumberOfStages(2);
    stripper.setStageEfficiency(0.5);
    return stripper;
  }

  public static void main(String[] args) {
    runCase("teg_stripper_example", buildExample());
    runCase("single_gas_phase", buildSinglePhase(true));
    runCase("single_aqueous_phase", buildSinglePhase(false));
  }
}
