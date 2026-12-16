// Intermediate states of `SimpleTEGAbsorber.run` at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegAbsorberTraceProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegAbsorberTraceProbe \
//       > captures/teg_absorber_trace_probe.tsv
//
// The public `run` does not expose the mixed state between TP flash, PH flash, phase
// classification, Kremser water transfer and reinitialization. This probe executes the
// same sequence on the class's protected mixed stream and prints every intermediate state.

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.process.equipment.absorber.SimpleTEGAbsorber;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.equipment.util.StreamSaturatorUtil;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class TegAbsorberTraceProbe {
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

  private static void setField(Object target, String name, Object value) {
    for (Class<?> type = target.getClass(); type != null; type = type.getSuperclass()) {
      try {
        Field declared = type.getDeclaredField(name);
        declared.setAccessible(true);
        declared.set(target, value);
        return;
      } catch (NoSuchFieldException error) {
        // continue
      } catch (Throwable error) {
        throw new RuntimeException(error);
      }
    }
    throw new IllegalArgumentException("no field " + name + " on " + target.getClass());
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
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      dumpPhase(prefix, system, p);
    }
  }

  private static double tegWeightFraction(PhaseInterface phase) {
    if (!phase.hasComponent("TEG")) {
      return Double.NaN;
    }
    try {
      return phase.getWtFrac("TEG");
    } catch (Throwable error) {
      return Double.NaN;
    }
  }

  private static double activePhaseMoles(SystemInterface system, String name) {
    double total = 0.0;
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      ComponentInterface component = system.getPhase(p).getComponent(name);
      if (component != null) {
        total += component.getNumberOfMolesInPhase();
      }
    }
    return total;
  }

  private static boolean inventoryConsistent(SystemInterface system, SystemInterface reference) {
    PhaseInterface base = reference.getPhase(0);
    for (int i = 0; i < base.getNumberOfComponents(); i++) {
      ComponentInterface component = base.getComponent(i);
      double expected = component.getNumberOfmoles();
      double actual = activePhaseMoles(system, component.getName());
      if (!Double.isFinite(actual)
          || Math.abs(expected - actual) > 1.0e-10 * Math.max(1.0, Math.abs(expected))) {
        return false;
      }
    }
    return true;
  }

  private static void dumpExtracted(String prefix, SimpleTEGAbsorber absorber, SystemInterface mixed,
      int logicalPhase) {
    try {
      Method method = SimpleTEGAbsorber.class.getDeclaredMethod("extractLogicalPhase",
          SystemInterface.class, int.class);
      method.setAccessible(true);
      SystemInterface source = mixed.clone();
      SystemInterface extracted = (SystemInterface) method.invoke(null, source, logicalPhase);
      dumpSystem(prefix + ".extract_" + logicalPhase, extracted);
      number(prefix + ".extract_" + logicalPhase + ".parent_phase_enthalpy", () -> {
        return mixed.getPhase(logicalPhase).getEnthalpy();
      });
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.extract_%d\tREFUSED\t%s: %s%n", prefix, logicalPhase,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  private static void trace(String id, SimpleTEGAbsorber absorber, boolean targetWater) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      StreamInterface mixed = absorber.getOutStream();
      mixed.setThermoSystem(absorber.getGasInStream().getThermoSystem().clone());
      SystemInterface mixedSystem = mixed.getThermoSystem();
      mixedSystem.setMultiPhaseCheck(absorber.isHydrocarbonLiquidCheck());
      if (!absorber.isHydrocarbonLiquidCheck()) {
        mixedSystem.setMaxNumberOfPhases(Math.max(2,
            absorber.getGasInStream().getThermoSystem().getMaxNumberOfPhases()));
      }
      mixedSystem.setNumberOfPhases(2);
      mixedSystem.init(0);
      absorber.mixStream();
      dumpSystem(id + ".after_mix", mixed.getThermoSystem());

      SystemInterface feedInventory = mixed.getThermoSystem().clone();
      double enthalpy = absorber.calcMixStreamEnthalpy();
      number(id + ".mixed_enthalpy_J", () -> enthalpy);
      double guessTemperature = absorber.guessTemperature();
      number(id + ".guess_temperature_K", () -> guessTemperature);
      mixed.getThermoSystem().setTemperature(guessTemperature);
      ThermodynamicOperations operations = new ThermodynamicOperations(mixed.getThermoSystem());
      operations.TPflash();
      dumpSystem(id + ".after_tpflash", mixed.getThermoSystem());
      bool(id + ".tpflash_inventory_consistent",
          inventoryConsistent(mixed.getThermoSystem(), feedInventory));
      number(id + ".tpflash_phase_count", () -> mixed.getThermoSystem().getNumberOfPhases());
      if (mixed.getThermoSystem().getNumberOfPhases() > 1) {
        number(id + ".tpflash_liquid_teg_weight_fraction", () -> {
          return tegWeightFraction(mixed.getThermoSystem().getPhase(1));
        });
      }

      SystemInterface threePhaseStart = mixed.getThermoSystem().clone();
      if (mixed.getThermoSystem().getNumberOfPhases() <= 2) {
        mixed.getThermoSystem().setMultiPhaseCheck(false);
        mixed.getThermoSystem().setMaxNumberOfPhases(Math.max(2,
            absorber.getGasInStream().getThermoSystem().getMaxNumberOfPhases()));
        operations = new ThermodynamicOperations(mixed.getThermoSystem());
        operations.PHflash(enthalpy, 0);
        dumpSystem(id + ".after_two_phase_phflash", mixed.getThermoSystem());
        bool(id + ".two_phase_phflash_inventory_consistent",
            inventoryConsistent(mixed.getThermoSystem(), feedInventory));
        double liquidTeg = mixed.getThermoSystem().getNumberOfPhases() > 1
            ? tegWeightFraction(mixed.getThermoSystem().getPhase(1)) : Double.NaN;
        number(id + ".two_phase_phflash_liquid_teg_weight_fraction", () -> liquidTeg);
        if (!inventoryConsistent(mixed.getThermoSystem(), feedInventory)
            || liquidTeg < SimpleTEGAbsorber.GLYCOL_RICH_TEG_WEIGHT_FRACTION) {
          text(id + ".fallback", "three_phase");
          mixed.setThermoSystem(threePhaseStart);
          mixed.getThermoSystem().setMultiPhaseCheck(true);
          operations = new ThermodynamicOperations(mixed.getThermoSystem());
          operations.TPflash();
          operations.PHflash(enthalpy, 0);
          dumpSystem(id + ".after_three_phase_fallback", mixed.getThermoSystem());
        } else {
          text(id + ".fallback", "none");
        }
      } else {
        operations = new ThermodynamicOperations(mixed.getThermoSystem());
        operations.PHflash(enthalpy, 0);
        dumpSystem(id + ".after_multi_phase_phflash", mixed.getThermoSystem());
      }
      bool(id + ".phflash_inventory_consistent",
          inventoryConsistent(mixed.getThermoSystem(), feedInventory));

      Method classify = SimpleTEGAbsorber.class.getDeclaredMethod("classifyPhases",
          SystemInterface.class);
      classify.setAccessible(true);
      @SuppressWarnings("unchecked")
      java.util.List<Integer> hydrocarbonPhases =
          (java.util.List<Integer>) classify.invoke(absorber, mixed.getThermoSystem());
      int gasPhaseIndex = (int) numberField(absorber, "gasPhaseIndex");
      int solventPhaseIndex = (int) numberField(absorber, "solventPhaseIndex");
      number(id + ".classified.gas_phase_index", () -> gasPhaseIndex);
      number(id + ".classified.solvent_phase_index", () -> solventPhaseIndex);
      number(id + ".classified.hydrocarbon_phase_count", () -> hydrocarbonPhases.size());
      for (Integer p : hydrocarbonPhases) {
        number(id + ".classified.hydrocarbon_phase_" + p, () -> p);
      }
      number(id + ".classified.equilibrium_liquid_teg_weight_fraction", () -> {
        return numberField(absorber, "equilibriumLiquidTEGWeightFraction");
      });
      number(id + ".classified.hydrocarbon_liquid_mole_fraction", () -> {
        return numberField(absorber, "hydrocarbonLiquidMoleFraction");
      });
      dumpExtracted(id + ".classified", absorber, mixed.getThermoSystem(), gasPhaseIndex);
      dumpExtracted(id + ".classified", absorber, mixed.getThermoSystem(), solventPhaseIndex);

      double xWaterLiquid = mixed.getThermoSystem().getPhase(solventPhaseIndex)
          .getComponent("water").getx();
      double kwater = xWaterLiquid > 1.0e-10
          ? mixed.getThermoSystem().getPhase(gasPhaseIndex).getComponent("water").getx()
              / xWaterLiquid
          : 1.0e-5;
      double equilibriumLiquidTegWeightFraction =
          tegWeightFraction(mixed.getThermoSystem().getPhase(solventPhaseIndex));
      setField(absorber, "kwater", kwater);
      setField(absorber, "equilibriumLiquidTEGWeightFraction",
          equilibriumLiquidTegWeightFraction);
      number(id + ".kwater_computed", () -> kwater);
      number(id + ".theoretical_stages_before_run_arithmetic",
          absorber::getNumberOfTheoreticalStages);
      absorber.calcNumberOfTheoreticalStages();
      double absorptionEfficiency = absorber.calcEa();
      number(id + ".theoretical_stages", absorber::getNumberOfTheoreticalStages);
      number(id + ".absorption_factor", absorber::getAbsorptionFactor);
      number(id + ".absorption_efficiency", () -> absorptionEfficiency);
      double y0 = absorber.calcY0();
      number(id + ".y0", () -> y0);
      double yInlet = absorber.getGasInStream().getThermoSystem().getPhase(0)
          .getComponent("water").getx();
      number(id + ".y_inlet", () -> yInlet);
      double y1;
      if (targetWater || Boolean.TRUE.equals(field(absorber, "isSetWaterInDryGas"))) {
        y1 = numberField(absorber, "waterInDryGas");
        absorber.setNumberOfTheoreticalStages(2.0);
      } else {
        y1 = yInlet - absorptionEfficiency * (yInlet - y0);
      }
      number(id + ".theoretical_stages_after_target", absorber::getNumberOfTheoreticalStages);
      number(id + ".y1", () -> y1);
      double yMean = mixed.getThermoSystem().getPhase(gasPhaseIndex)
          .getComponent("water").getx();
      number(id + ".y_mean", () -> yMean);
      double molesWaterToMove = (yMean - y1) * mixed.getThermoSystem()
          .getPhase(gasPhaseIndex).getNumberOfMolesInPhase();
      number(id + ".moles_water_to_move", () -> molesWaterToMove);

      StreamInterface newMixed = mixed.clone();
      newMixed.getThermoSystem().addComponent("water", -molesWaterToMove, gasPhaseIndex);
      newMixed.getThermoSystem().addComponent("water", molesWaterToMove, solventPhaseIndex);
      dumpSystem(id + ".after_water_transfer", newMixed.getThermoSystem());
      newMixed.getThermoSystem().initBeta();
      dumpSystem(id + ".after_water_transfer_init_beta", newMixed.getThermoSystem());
      newMixed.getThermoSystem().init_x_y();
      dumpSystem(id + ".after_water_transfer_init_x_y", newMixed.getThermoSystem());
      newMixed.getThermoSystem().init(2);
      dumpSystem(id + ".after_water_transfer_init_2", newMixed.getThermoSystem());
      number(id + ".ntu", () -> absorber.calcNTU(y0, y1, yInlet, yMean));
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.trace\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    System.out.println();
  }

  private static SimpleTEGAbsorber buildDefault(boolean targetWater) {
    SystemSrkCPAstatoil gasFluid = new SystemSrkCPAstatoil(303.15, 70.0);
    gasFluid.addComponent("methane", 0.90);
    gasFluid.addComponent("ethane", 0.05);
    gasFluid.addComponent("propane", 0.02);
    gasFluid.addComponent("CO2", 0.02);
    gasFluid.addComponent("nitrogen", 0.01);
    gasFluid.setMixingRule(10);
    gasFluid.setMultiPhaseCheck(false);

    Stream gasFeed = new Stream("gas basis", gasFluid);
    gasFeed.setFlowRate(1.0, "MSm3/day");
    gasFeed.setTemperature(30.0, "C");
    gasFeed.setPressure(70.0, "bara");
    StreamSaturatorUtil saturator = new StreamSaturatorUtil("water saturator", gasFeed);

    SystemSrkCPAstatoil tegFluid = new SystemSrkCPAstatoil(308.15, 70.0);
    tegFluid.addComponent("TEG", 0.995);
    tegFluid.addComponent("water", 0.005);
    tegFluid.setMixingRule(10);
    tegFluid.setMultiPhaseCheck(false);

    Stream leanTeg = new Stream("lean TEG", tegFluid);
    leanTeg.setFlowRate(100.0, "kg/hr");

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("TEG contactor");
    absorber.addGasInStream(saturator.getOutletStream());
    absorber.addSolventInStream(leanTeg);
    absorber.setNumberOfStages(6);
    absorber.setStageEfficiency(0.25);
    absorber.setInternalDiameter(2.0);
    if (targetWater) {
      absorber.setWaterInDryGas(30.0e-6);
    }

    ProcessSystem process = new ProcessSystem();
    process.add(gasFeed);
    process.add(saturator);
    process.add(leanTeg);
    process.run();
    return absorber;
  }

  public static void main(String[] args) {
    trace("default_slates", buildDefault(false), false);
    trace("target_water_30ppm", buildDefault(true), true);
  }
}
