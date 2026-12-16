// NeqSim `SimpleTEGAbsorber` at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleTEGAbsorberProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleTEGAbsorberProbe \
//       > captures/simple_teg_absorber_probe.tsv
//
// The probe records the upstream tests' feeds, the run diagnostics, both outlets, the
// mixed stream, the hydrocarbon-liquid reporting and the component balance. Every case
// constructs its own fluid on SystemSrkCPAstatoil with mixing rule 10.

import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import neqsim.process.equipment.absorber.SimpleTEGAbsorber;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.equipment.util.StreamSaturatorUtil;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;

public class SimpleTEGAbsorberProbe {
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
        // continue up the hierarchy
      } catch (Throwable error) {
        throw new RuntimeException(error);
      }
    }
    throw new IllegalArgumentException("no field " + name + " on " + target.getClass());
  }

  private static double numberField(Object target, String name) {
    Object value = field(target, name);
    return ((Number) value).doubleValue();
  }

  private static void dumpPhase(String prefix, SystemInterface system, int p) {
    PhaseInterface phase = system.getPhase(p);
    String base = prefix + ".phase." + p;
    text(base + ".class", phase.getClass().getName());
    text(base + ".type", phase.getPhaseTypeName());
    number(base + ".beta", phase::getBeta);
    number(base + ".moles", phase::getNumberOfMolesInPhase);
    number(base + ".temperature", phase::getTemperature);
    number(base + ".pressure", phase::getPressure);
    number(base + ".enthalpy_J", phase::getEnthalpy);
    number(base + ".entropy_J_per_K", phase::getEntropy);
    number(base + ".density", phase::getDensity);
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
    text(prefix + ".class", system.getClass().getName());
    if (system.getNumberOfComponents() > 0) {
      number(prefix + ".component_count", system::getNumberOfComponents);
    }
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

  private static Map<String, Double> componentMoles(SystemInterface system) {
    Map<String, Double> out = new TreeMap<>();
    if (system == null || system.getNumberOfPhases() == 0) {
      return out;
    }
    PhaseInterface phase = system.getPhase(0);
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface component = phase.getComponent(i);
      out.put(component.getName(), component.getNumberOfmoles());
    }
    return out;
  }

  private static Map<String, Double> activePhaseMoles(SystemInterface system) {
    Map<String, Double> out = new TreeMap<>();
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        out.merge(component.getName(), component.getNumberOfMolesInPhase(), Double::sum);
      }
    }
    return out;
  }

  private static void dumpBalance(String prefix, StreamInterface gasIn, StreamInterface solventIn,
      StreamInterface gasOut, StreamInterface solventOut) {
    Map<String, Double> in = new TreeMap<>();
    in.putAll(componentMoles(gasIn.getThermoSystem()));
    for (Map.Entry<String, Double> entry : componentMoles(solventIn.getThermoSystem()).entrySet()) {
      in.merge(entry.getKey(), entry.getValue(), Double::sum);
    }
    Map<String, Double> out = new TreeMap<>();
    out.putAll(activePhaseMoles(gasOut.getThermoSystem()));
    for (Map.Entry<String, Double> entry : activePhaseMoles(solventOut.getThermoSystem()).entrySet()) {
      out.merge(entry.getKey(), entry.getValue(), Double::sum);
    }
    for (String name : in.keySet()) {
      double expected = in.getOrDefault(name, 0.0);
      double actual = out.getOrDefault(name, 0.0);
      number(prefix + ".balance." + name + ".in", () -> expected);
      number(prefix + ".balance." + name + ".out", () -> actual);
      number(prefix + ".balance." + name + ".diff", () -> actual - expected);
    }
  }

  private static void dumpAbsorber(String prefix, SimpleTEGAbsorber absorber) {
    number(prefix + ".number_of_stages", absorber::getNumberOfStages);
    number(prefix + ".stage_efficiency", absorber::getStageEfficiency);
    number(prefix + ".number_of_theoretical_stages", absorber::getNumberOfTheoreticalStages);
    number(prefix + ".ntu", absorber::getNTU);
    number(prefix + ".fs_factor", absorber::getFsFactor);
    number(prefix + ".max_allowable_fs_factor", absorber::getMaxAllowableFsFactor);
    bool(prefix + ".fs_factor_within_design_limit", absorber.isFsFactorWithinDesignLimit());
    number(prefix + ".fs_factor_utilization", absorber::getFsFactorUtilization);
    number(prefix + ".minimum_diameter_for_fs_limit", absorber::getMinimumDiameterForFsLimit);
    number(prefix + ".gas_load_factor", absorber::getGasLoadFactor);
    number(prefix + ".lean_teg_equilibrium_water_dew_point",
        absorber::getLeanTEGEquilibriumWaterDewPoint);
    number(prefix + ".kwater", absorber::getKwater);
    number(prefix + ".absorption_factor", absorber::getAbsorptionFactor);
    number(prefix + ".equilibrium_liquid_teg_weight_fraction",
        absorber::getEquilibriumLiquidTEGWeightFraction);
    bool(prefix + ".equilibrium_liquid_glycol_rich",
        absorber.isEquilibriumLiquidGlycolRich());
    bool(prefix + ".has_hydrocarbon_liquid", absorber.hasHydrocarbonLiquid());
    number(prefix + ".hydrocarbon_liquid_mole_fraction",
        absorber::getHydrocarbonLiquidMoleFraction);
    bool(prefix + ".hydrocarbon_liquid_check", absorber.isHydrocarbonLiquidCheck());
    text(prefix + ".hydrocarbon_liquid_routing",
        absorber.getHydrocarbonLiquidRouting() == null
            ? "null" : absorber.getHydrocarbonLiquidRouting().name());
    number(prefix + ".private.kwater", () -> numberField(absorber, "kwater"));
    number(prefix + ".private.absorption_factor",
        () -> numberField(absorber, "absorptionFactor"));
    number(prefix + ".private.equilibrium_liquid_teg_weight_fraction",
        () -> numberField(absorber, "equilibriumLiquidTEGWeightFraction"));
    number(prefix + ".private.gas_phase_index",
        () -> numberField(absorber, "gasPhaseIndex"));
    number(prefix + ".private.solvent_phase_index",
        () -> numberField(absorber, "solventPhaseIndex"));
    number(prefix + ".private.hydrocarbon_liquid_mole_fraction",
        () -> numberField(absorber, "hydrocarbonLiquidMoleFraction"));
    number(prefix + ".private.water_in_dry_gas",
        () -> numberField(absorber, "waterInDryGas"));
    bool(prefix + ".private.is_set_water_in_dry_gas",
        Boolean.TRUE.equals(field(absorber, "isSetWaterInDryGas")));
    number(prefix + ".private.absorption_efficiency",
        () -> numberField(absorber, "absorptionEfficiency"));
    dumpStream(prefix + ".gas_in", absorber.getGasInStream());
    dumpStream(prefix + ".solvent_in", absorber.getSolventInStream());
    dumpStream(prefix + ".gas_out", absorber.getGasOutStream());
    dumpStream(prefix + ".solvent_out", absorber.getSolventOutStream());
    StreamInterface hydrocarbonLiquid =
        (StreamInterface) field(absorber, "hydrocarbonLiquidOutStream");
    dumpStream(prefix + ".hydrocarbon_liquid_out", hydrocarbonLiquid);
    dumpStream(prefix + ".mixed_stream", absorber.getOutStream());
    dumpStream(prefix + ".outlet_stream_0", absorber.getOutletStream(0));
    dumpStream(prefix + ".outlet_stream_1", absorber.getOutletStream(1));
    dumpBalance(prefix, absorber.getGasInStream(), absorber.getSolventInStream(),
        absorber.getGasOutStream(), absorber.getSolventOutStream());
  }

  private static void runCase(String id, SimpleTEGAbsorber absorber) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      absorber.run();
      dumpAbsorber(id, absorber);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.run\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    System.out.println();
  }

  private static SimpleTEGAbsorber buildDefaultCase(boolean targetWater) {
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
    process.add(absorber);
    process.run();
    return absorber;
  }

  private static SimpleTEGAbsorber buildLowPressureCase() {
    SystemSrkCPAstatoil gasFluid = new SystemSrkCPAstatoil(301.15, 29.0);
    gasFluid.addComponent("nitrogen", 1.42);
    gasFluid.addComponent("CO2", 0.5339);
    gasFluid.addComponent("methane", 95.2412);
    gasFluid.addComponent("ethane", 2.2029);
    gasFluid.addComponent("propane", 0.3231);
    gasFluid.addComponent("i-butane", 0.1341);
    gasFluid.addComponent("n-butane", 0.0827);
    gasFluid.addComponent("i-pentane", 0.0679);
    gasFluid.addComponent("n-pentane", 0.0350);
    gasFluid.addComponent("n-hexane", 0.0176);
    gasFluid.addComponent("water", 0.1088);
    gasFluid.addComponent("TEG", 0.0);
    gasFluid.setMixingRule(10);

    Stream wetGas = new Stream("low-pressure wet gas", gasFluid);
    wetGas.setFlowRate(215700.0, "kg/hr");
    wetGas.setTemperature(28.0, "C");
    wetGas.setPressure(29.0, "bara");

    SystemSrkCPAstatoil tegFluid = gasFluid.clone();
    tegFluid.setMolarComposition(new double[] {0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.03, 0.97});
    Stream leanTeg = new Stream("low-pressure lean TEG", tegFluid);
    leanTeg.setFlowRate(6700.0, "kg/hr");
    leanTeg.setTemperature(36.4, "C");
    leanTeg.setPressure(29.0, "bara");

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("low-pressure TEG contactor");
    absorber.addGasInStream(wetGas);
    absorber.addSolventInStream(leanTeg);
    absorber.setNumberOfStages(3);
    absorber.setStageEfficiency(0.8);
    absorber.setInternalDiameter(2.0);

    ProcessSystem process = new ProcessSystem();
    process.add(wetGas);
    process.add(leanTeg);
    process.add(absorber);
    process.run();
    return absorber;
  }

  private static SimpleTEGAbsorber buildLowWaterCase() {
    SystemSrkCPAstatoil gasFluid = new SystemSrkCPAstatoil(303.15, 70.0);
    gasFluid.addComponent("methane", 0.999);
    gasFluid.addComponent("water", 1.0e-6);
    gasFluid.setMixingRule(10);

    Stream dryGasFeed = new Stream("dry gas", gasFluid);
    dryGasFeed.setFlowRate(1.0, "MSm3/day");
    dryGasFeed.setTemperature(30.0, "C");
    dryGasFeed.setPressure(70.0, "bara");

    SystemSrkCPAstatoil tegFluid = new SystemSrkCPAstatoil(308.15, 70.0);
    tegFluid.addComponent("TEG", 0.9999);
    tegFluid.addComponent("water", 0.0001);
    tegFluid.setMixingRule(10);

    Stream leanTeg = new Stream("lean TEG", tegFluid);
    leanTeg.setFlowRate(100.0, "kg/hr");

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("TEG contactor dry");
    absorber.addGasInStream(dryGasFeed);
    absorber.addSolventInStream(leanTeg);

    ProcessSystem process = new ProcessSystem();
    process.add(dryGasFeed);
    process.add(leanTeg);
    process.add(absorber);
    process.run();
    return absorber;
  }

  private static SimpleTEGAbsorber buildHydrocarbonCase(double c6plusFactor, double leanTemperatureC,
      double tegWeightFraction, SimpleTEGAbsorber.HydrocarbonLiquidRouting routing,
      boolean stabilityCheck) {
    SystemInterface gas = new SystemSrkCPAstatoil(273.15 + 23.5, 59.82);
    String[] names = {"nitrogen", "CO2", "methane", "ethane", "propane", "i-butane", "n-butane",
        "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane"};
    double[] moles = {0.8, 1.5, 82.0, 8.0, 4.0, 0.6, 1.0, 0.3, 0.3, 0.6 * (c6plusFactor / 3.0),
        0.3 * (c6plusFactor / 3.0), 0.15 * (c6plusFactor / 3.0)};
    for (int i = 0; i < names.length; i++) {
      gas.addComponent(names[i], moles[i]);
    }
    gas.addComponent("water", 0.0);
    gas.addComponent("TEG", 0.0);
    gas.setMixingRule(10);
    gas.setMultiPhaseCheck(false);

    Stream dry = new Stream("dry gas", gas);
    dry.setFlowRate(647.9 * 24.0 / 1000.0, "MSm3/day");
    dry.setTemperature(23.5, "C");
    dry.setPressure(59.82, "bara");
    dry.run();
    StreamSaturatorUtil saturator = new StreamSaturatorUtil("saturator", dry);
    saturator.run();
    Stream wet = new Stream("wet gas", saturator.getOutletStream());
    wet.run();

    SystemInterface lean = gas.clone();
    double[] z = new double[lean.getNumberOfComponents()];
    double nTeg = tegWeightFraction / 150.17;
    double nWater = (1.0 - tegWeightFraction) / 18.015;
    z[z.length - 1] = nTeg / (nTeg + nWater);
    z[z.length - 2] = nWater / (nTeg + nWater);
    lean.setMolarComposition(z);
    Stream leanTeg = new Stream("lean TEG", lean);
    leanTeg.setFlowRate(12.09 * 1120.0, "kg/hr");
    leanTeg.setTemperature(leanTemperatureC, "C");
    leanTeg.setPressure(59.82, "bara");
    leanTeg.run();

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("contactor");
    absorber.addGasInStream(wet);
    absorber.addSolventInStream(leanTeg);
    absorber.setNumberOfStages(4);
    absorber.setStageEfficiency(0.70);
    absorber.setInternalDiameter(3.1);
    absorber.setHydrocarbonLiquidRouting(routing);
    absorber.setHydrocarbonLiquidCheck(stabilityCheck);
    return absorber;
  }

  private static SimpleTEGAbsorber buildPhaseDiagnosticsCase(double gasMSm3PerDay) {
    SystemSrkCPAstatoil gas = new SystemSrkCPAstatoil(273.15 + 24.0, 59.3);
    gas.addComponent("nitrogen", 0.008);
    gas.addComponent("CO2", 0.016);
    gas.addComponent("methane", 0.844);
    gas.addComponent("ethane", 0.078);
    gas.addComponent("propane", 0.030);
    gas.addComponent("i-butane", 0.004);
    gas.addComponent("n-butane", 0.008);
    gas.addComponent("i-pentane", 0.002);
    gas.addComponent("n-pentane", 0.003);
    gas.addComponent("n-hexane", 0.0025);
    gas.addComponent("n-octane", 0.0034);
    gas.addComponent("m-Xylene", 0.0019);
    gas.addComponent("water", 0.0);
    gas.addComponent("TEG", 0.0);
    gas.setMixingRule(10);
    gas.setMultiPhaseCheck(false);

    Stream dry = new Stream("dry gas", gas);
    dry.setFlowRate(gasMSm3PerDay, "MSm3/day");
    dry.setTemperature(24.0, "C");
    dry.setPressure(59.3, "bara");
    dry.run();
    StreamSaturatorUtil saturator = new StreamSaturatorUtil("saturator", dry);
    saturator.run();
    Stream wet = new Stream("wet gas", saturator.getOutletStream());
    wet.run();

    SystemInterface lean = gas.clone();
    double[] z = new double[lean.getNumberOfComponents()];
    double nTeg = 0.999 / 150.17;
    double nWater = 0.001 / 18.015;
    z[z.length - 1] = nTeg / (nTeg + nWater);
    z[z.length - 2] = nWater / (nTeg + nWater);
    lean.setMolarComposition(z);
    Stream leanTeg = new Stream("lean TEG", lean);
    leanTeg.setFlowRate(11.7 * 1114.0, "kg/hr");
    leanTeg.setTemperature(29.0, "C");
    leanTeg.setPressure(59.3, "bara");
    leanTeg.run();

    SimpleTEGAbsorber absorber = new SimpleTEGAbsorber("contactor");
    absorber.addGasInStream(wet);
    absorber.addSolventInStream(leanTeg);
    absorber.setNumberOfStages(4);
    absorber.setStageEfficiency(0.65);
    absorber.setInternalDiameter(3.1);
    return absorber;
  }

  public static void main(String[] args) {
    runCase("default_slates", buildDefaultCase(false));
    runCase("target_water_30ppm", buildDefaultCase(true));
    runCase("low_pressure_high_water", buildLowPressureCase());
    runCase("low_water_non_nan", buildLowWaterCase());
    runCase("hydrocarbon_gas_out", buildHydrocarbonCase(3.0, 29.75, 0.9992,
        SimpleTEGAbsorber.HydrocarbonLiquidRouting.GAS_OUTLET, true));
    runCase("hydrocarbon_rich_solvent_out", buildHydrocarbonCase(3.0, 29.75, 0.9992,
        SimpleTEGAbsorber.HydrocarbonLiquidRouting.RICH_SOLVENT_OUTLET, true));
    runCase("hydrocarbon_gas_out_no_check", buildHydrocarbonCase(3.0, 29.75, 0.9992,
        SimpleTEGAbsorber.HydrocarbonLiquidRouting.GAS_OUTLET, false));
    runCase("hydrocarbon_no_check_lean", buildHydrocarbonCase(0.0, 29.25, 0.99968,
        SimpleTEGAbsorber.HydrocarbonLiquidRouting.GAS_OUTLET, false));
    runCase("phase_diag_normal", buildPhaseDiagnosticsCase(14.4));
    runCase("phase_diag_high_hydrocarbon", buildPhaseDiagnosticsCase(21.6));
  }
}
