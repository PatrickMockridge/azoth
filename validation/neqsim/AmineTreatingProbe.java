// `SimpleAmineAbsorber` and `SimpleAmineRegenerator` at pin 588eeac: defaults, clamps,
// screening calculations, stream runs and refusals.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineTreatingProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineTreatingProbe > captures/amine_treating_probe.tsv
//
// SRK rows are the classes' own test states; PR rows use the port's cubic (PR, mixing rule 2)
// in SI flow units so the stream record's n is the model input.

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import neqsim.process.equipment.absorber.SimpleAmineAbsorber;
import neqsim.process.equipment.absorber.SimpleAmineRegenerator;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;

public final class AmineTreatingProbe {
  private static final double C = 273.15;
  private static final double P_BARA = 1.0;

  private AmineTreatingProbe() {}

  private interface Call {
    double evaluate() throws Exception;
  }

  private static void section(String kind, String name) {
    System.out.printf(Locale.ROOT, "=== %s=%s%n", kind, name);
  }

  private static void row(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (Throwable error) {
      refuse(key, error);
    }
  }

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void flag(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%d%n", key, value ? 1L : 0L);
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value.replace('\n', ' '));
  }

  private static void refuse(String key, Throwable error) {
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key,
        error.getClass().getName(),
        String.valueOf(error.getMessage()).replace('\n', ' '));
  }

  private static void attempt(String key, Runnable runnable) {
    try {
      runnable.run();
      text(key, "OK");
    } catch (Throwable error) {
      refuse(key, error);
    }
  }

  private static Object field(Object target, String name) throws ReflectiveOperationException {
    Class<?> type = target.getClass();
    while (type != null) {
      try {
        Field declared = type.getDeclaredField(name);
        declared.setAccessible(true);
        return declared.get(target);
      } catch (NoSuchFieldException missing) {
        type = type.getSuperclass();
      }
    }
    throw new NoSuchFieldException(name);
  }

  private static double privateDouble(Object target, String name) throws ReflectiveOperationException {
    return (double) field(target, name);
  }

  private static String composition(SystemInterface fluid) {
    double[] values = fluid.getMolarComposition();
    StringBuilder out = new StringBuilder();
    for (int i = 0; i < fluid.getPhase(0).getNumberOfComponents(); i++) {
      if (i > 0) {
        out.append(' ');
      }
      out.append(fluid.getPhase(0).getComponent(i).getName()).append(':').append(values[i]);
    }
    return out.toString();
  }

  private static void printStream(String port, StreamInterface stream) {
    if (stream == null) {
      flag(port + ".present", false);
      return;
    }
    flag(port + ".present", true);
    SystemInterface fluid = stream.getThermoSystem();
    double total = fluid.getTotalNumberOfMoles();
    row(port + ".n_mol_per_s", stream.getFlowRate("mol/sec"));
    row(port + ".n_kg_per_s", stream.getFlowRate("kg/sec"));
    row(port + ".total_moles", total);
    row(port + ".p_bara", stream.getPressure("bara"));
    row(port + ".p_pa", stream.getPressure("bara") * 1.0e5);
    row(port + ".t_k", stream.getTemperature("K"));
    row(port + ".h_j_per_mol", total == 0.0 ? Double.NaN : fluid.getEnthalpy() / total);
    text(port + ".z", composition(fluid));
    if (stream.getFluid() != null) {
      row(port + ".fluid_total_moles", stream.getFluid().getTotalNumberOfMoles());
    }
  }

  private static Stream makeStream(boolean pr, String name, String[] names, double[] z,
      double temperatureK, double pressureBar, String flowUnit, double flow) {
    SystemInterface fluid = pr ? new SystemPrEos(temperatureK, pressureBar)
        : new SystemSrkEos(temperatureK, pressureBar);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    if (pr) {
      fluid.setMixingRule(2);
    } else {
      fluid.setMixingRule("classic");
    }
    Stream stream = new Stream(name, fluid);
    stream.setFlowRate(flow, flowUnit);
    stream.run();
    return stream;
  }

  private static void printValidate(String prefix, SimpleAmineAbsorber absorber) {
    Map<String, SimpleAmineAbsorber.DesignCheck> checks = absorber.validateDesign();
    row(prefix + ".count", checks.size());
    int index = 0;
    for (Map.Entry<String, SimpleAmineAbsorber.DesignCheck> entry : checks.entrySet()) {
      text(prefix + "." + index + ".key", entry.getKey());
      flag(prefix + "." + entry.getKey() + ".passed", entry.getValue().isPassed());
      text(prefix + "." + entry.getKey() + ".detail", entry.getValue().getDetail());
      index++;
    }
  }

  private static void printAbsorberGetters(String prefix, SimpleAmineAbsorber absorber) {
    text(prefix + ".amine_type", absorber.getAmineType());
    row(prefix + ".amine_concentration_wt_pct", absorber.getAmineConcentrationWtPct());
    row(prefix + ".co2_removal_efficiency", absorber.getCO2RemovalEfficiency());
    row(prefix + ".h2s_removal_efficiency", absorber.getH2SRemovalEfficiency());
    row(prefix + ".foaming_design_margin", absorber.getFoamingDesignMargin());
    row(prefix + ".max_packing_height_per_section", absorber.getMaxPackingHeightPerSection());
    row(prefix + ".approach_to_equilibrium", absorber.getApproachToEquilibrium());
    row(prefix + ".lean_amine_loading", absorber.getLeanAmineLoading());
    row(prefix + ".amine_temperature_margin_c", absorber.getAmineTemperatureMarginC());
    row(prefix + ".rich_amine_loading", absorber.getRichAmineLoading());
    row(prefix + ".required_circulation_rate", absorber.getRequiredCirculationRate());
    row(prefix + ".required_packing_height", absorber.getRequiredPackingHeight());
    row(prefix + ".number_of_packing_sections", absorber.getNumberOfPackingSections());
    row(prefix + ".max_demister_k_factor", absorber.getMaxDemisterKFactor());
    row(prefix + ".calculated_demister_k_factor", absorber.getCalculatedDemisterKFactor());
    flag(prefix + ".demister_within_limit", absorber.isDemisterWithinLimit());
    row(prefix + ".gas_carry_under", absorber.getGasCarryUnder());
    flag(prefix + ".amine_temperature_adequate", absorber.isAmineTemperatureAdequate());
    row(prefix + ".htu", absorber.getHTU());
    row(prefix + ".ntu", absorber.getNTU());
    try {
      row(prefix + ".target_co2_mol_fraction",
          privateDouble(absorber, "targetCO2MolFraction"));
      row(prefix + ".target_h2s_ppmv", privateDouble(absorber, "targetH2SPpmv"));
      row(prefix + ".max_reboiler_temperature_c",
          privateDouble(absorber, "maxReboilerTemperatureC"));
      row(prefix + ".calculated_theoretical_stages",
          privateDouble(absorber, "calculatedTheoreticalStages"));
      row(prefix + ".heat_of_absorption", privateDouble(absorber, "heatOfAbsorption"));
      row(prefix + ".amine_loss_rate", privateDouble(absorber, "amineLossRate"));
    } catch (ReflectiveOperationException error) {
      refuse(prefix + ".private_state", error);
    }
  }

  private static void printRegeneratorGetters(String prefix, SimpleAmineRegenerator regenerator) {
    text(prefix + ".amine_type", regenerator.getAmineType());
    row(prefix + ".amine_concentration_wt_pct", regenerator.getAmineConcentrationWtPct());
    row(prefix + ".lean_loading_target", regenerator.getLeanLoadingTarget());
    row(prefix + ".regeneration_efficiency", regenerator.getRegenerationEfficiency());
    row(prefix + ".reboiler_temperature_c", regenerator.getReboilerTemperatureC());
    row(prefix + ".condenser_temperature_c", regenerator.getCondenserTemperatureC());
    row(prefix + ".stripping_steam_mol_ratio", regenerator.getStrippingSteamMolRatio());
    row(prefix + ".rich_loading", regenerator.getRichLoading());
    row(prefix + ".lean_loading", regenerator.getLeanLoading());
    row(prefix + ".desorption_duty_kw", regenerator.getDesorptionDutyKW());
    row(prefix + ".sensible_duty_kw", regenerator.getSensibleDutyKW());
    row(prefix + ".stripping_duty_kw", regenerator.getStrippingDutyKW());
    row(prefix + ".reboiler_duty_kw", regenerator.getReboilerDutyKW());
    row(prefix + ".specific_reboiler_duty_mj_per_kg_co2",
        regenerator.getSpecificReboilerDutyMJperKgCO2());
    try {
      row(prefix + ".overhead_water_mol_ratio",
          privateDouble(regenerator, "overheadWaterMolRatio"));
      row(prefix + ".stripped_co2_moles", privateDouble(regenerator, "strippedCO2Moles"));
    } catch (ReflectiveOperationException error) {
      refuse(prefix + ".private_state", error);
    }
  }

  private static void absorberDefaultsAndClamps() {
    section("scenario", "absorber_defaults");
    SimpleAmineAbsorber absorber = new SimpleAmineAbsorber("A");
    printAbsorberGetters("absorber", absorber);
    printValidate("validate", absorber);
    row("effective_capacity_100", absorber.getEffectiveGasCapacityWithFoamingMargin(100.0));

    section("scenario", "absorber_clamps");
    SimpleAmineAbsorber clamped = new SimpleAmineAbsorber("A");
    clamped.setAmineConcentrationWtPct(5.0);
    row("clamp.concentration_low", clamped.getAmineConcentrationWtPct());
    clamped.setAmineConcentrationWtPct(70.0);
    row("clamp.concentration_high", clamped.getAmineConcentrationWtPct());
    clamped.setAmineConcentrationWtPct(Double.NaN);
    row("clamp.concentration_nan", clamped.getAmineConcentrationWtPct());
    clamped = new SimpleAmineAbsorber("A");
    clamped.setCO2RemovalEfficiency(-1.0);
    row("clamp.co2_eff_low", clamped.getCO2RemovalEfficiency());
    clamped.setCO2RemovalEfficiency(2.0);
    row("clamp.co2_eff_high", clamped.getCO2RemovalEfficiency());
    clamped = new SimpleAmineAbsorber("A");
    clamped.setH2SRemovalEfficiency(-1.0);
    row("clamp.h2s_eff_low", clamped.getH2SRemovalEfficiency());
    clamped.setH2SRemovalEfficiency(2.0);
    row("clamp.h2s_eff_high", clamped.getH2SRemovalEfficiency());
    clamped = new SimpleAmineAbsorber("A");
    clamped.setFoamingDesignMargin(-1.0);
    row("clamp.foaming_low", clamped.getFoamingDesignMargin());
    clamped.setFoamingDesignMargin(0.9);
    row("clamp.foaming_high", clamped.getFoamingDesignMargin());
    clamped = new SimpleAmineAbsorber("A");
    clamped.setApproachToEquilibrium(0.01);
    row("clamp.approach_low", clamped.getApproachToEquilibrium());
    clamped.setApproachToEquilibrium(2.0);
    row("clamp.approach_high", clamped.getApproachToEquilibrium());
    clamped = new SimpleAmineAbsorber("A");
    clamped.setLeanAmineLoading(-0.5);
    row("clamp.lean_loading_low", clamped.getLeanAmineLoading());
    clamped.setMaxPackingHeightPerSection(-2.0);
    row("noclamp.max_packing_height", clamped.getMaxPackingHeightPerSection());
    clamped.setAmineTemperatureMarginC(-3.0);
    row("noclamp.temperature_margin_c", clamped.getAmineTemperatureMarginC());
    clamped.setGasCarryUnder(0.07);
    row("noclamp.gas_carry_under", clamped.getGasCarryUnder());
    clamped.setAmineType("DEA");
    text("noclamp.amine_type", clamped.getAmineType());
  }

  private static void absorberScreening() {
    section("scenario", "absorber_rich_loading");
    SimpleAmineAbsorber rich = new SimpleAmineAbsorber("A");
    rich.setLeanAmineLoading(0.01);
    rich.setApproachToEquilibrium(0.70);
    row("result", rich.calcRichAmineLoading(0.50));
    row("getter", rich.getRichAmineLoading());
    row("negative_eq", rich.calcRichAmineLoading(-0.25));

    section("scenario", "absorber_circulation");
    SimpleAmineAbsorber circ = new SimpleAmineAbsorber("A");
    circ.setAmineConcentrationWtPct(50.0);
    circ.setLeanAmineLoading(0.01);
    circ.setApproachToEquilibrium(0.70);
    circ.calcRichAmineLoading(0.50);
    row("rich_loading", circ.getRichAmineLoading());
    row("result", circ.calcRequiredCirculationRate(10.0, 1050.0, 0.119));
    row("getter", circ.getRequiredCirculationRate());
    row("negative_flow", circ.calcRequiredCirculationRate(-10.0, 1050.0, 0.119));
    row("getter_after_negative", circ.getRequiredCirculationRate());

    section("scenario", "absorber_circulation_guard");
    SimpleAmineAbsorber guard = new SimpleAmineAbsorber("A");
    guard.setLeanAmineLoading(0.01);
    guard.setApproachToEquilibrium(0.70);
    guard.calcRichAmineLoading(0.50);
    row("valid_before", guard.calcRequiredCirculationRate(10.0, 1050.0, 0.119));
    row("zero_density", guard.calcRequiredCirculationRate(10.0, 0.0, 0.119));
    row("getter_after_guard", guard.getRequiredCirculationRate());
    row("zero_molar_mass", guard.calcRequiredCirculationRate(10.0, 1050.0, 0.0));
    row("getter_after_molar_guard", guard.getRequiredCirculationRate());
    SimpleAmineAbsorber guard_fresh = new SimpleAmineAbsorber("A");
    row("fresh_guard", guard_fresh.calcRequiredCirculationRate(10.0, 1050.0, 0.119));
    row("fresh_getter", guard_fresh.getRequiredCirculationRate());

    section("scenario", "absorber_packing");
    SimpleAmineAbsorber packing = new SimpleAmineAbsorber("A");
    packing.setMaxPackingHeightPerSection(5.0);
    packing.calcPackingHeight(1.0, 12.0);
    row("height", packing.getRequiredPackingHeight());
    row("sections", packing.getNumberOfPackingSections());
    row("htu", packing.getHTU());
    row("ntu", packing.getNTU());
    SimpleAmineAbsorber single = new SimpleAmineAbsorber("A");
    single.setMaxPackingHeightPerSection(6.0);
    single.calcPackingHeight(0.7, 5.0);
    row("single_height", single.getRequiredPackingHeight());
    row("single_sections", single.getNumberOfPackingSections());
    SimpleAmineAbsorber zero = new SimpleAmineAbsorber("A");
    zero.setMaxPackingHeightPerSection(5.0);
    zero.calcPackingHeight(0.0, 5.0);
    row("zero_height", zero.getRequiredPackingHeight());
    row("zero_sections", zero.getNumberOfPackingSections());

    section("scenario", "absorber_packing_edge");
    SimpleAmineAbsorber negative = new SimpleAmineAbsorber("A");
    negative.setMaxPackingHeightPerSection(5.0);
    negative.calcPackingHeight(-1.0, 2.0);
    row("negative_height", negative.getRequiredPackingHeight());
    row("negative_sections", negative.getNumberOfPackingSections());
    SimpleAmineAbsorber zero_max = new SimpleAmineAbsorber("A");
    zero_max.setMaxPackingHeightPerSection(0.0);
    zero_max.calcPackingHeight(1.0, 2.0);
    row("zero_max_height", zero_max.getRequiredPackingHeight());
    row("zero_max_sections", zero_max.getNumberOfPackingSections());
    SimpleAmineAbsorber neg_max = new SimpleAmineAbsorber("A");
    neg_max.setMaxPackingHeightPerSection(-2.0);
    neg_max.calcPackingHeight(1.0, 2.0);
    row("negative_max_height", neg_max.getRequiredPackingHeight());
    row("negative_max_sections", neg_max.getNumberOfPackingSections());

    section("scenario", "absorber_demister");
    SimpleAmineAbsorber demister = new SimpleAmineAbsorber("A");
    row("over_limit", demister.calcDemisterKFactor(2.0, 50.0, 1050.0));
    row("over_limit_getter", demister.getCalculatedDemisterKFactor());
    flag("over_limit_within", demister.isDemisterWithinLimit());
    SimpleAmineAbsorber within = new SimpleAmineAbsorber("A");
    row("within", within.calcDemisterKFactor(0.3, 5.0, 1050.0));
    flag("within_limit", within.isDemisterWithinLimit());
    SimpleAmineAbsorber guard_d = new SimpleAmineAbsorber("A");
    row("valid_before", guard_d.calcDemisterKFactor(0.3, 5.0, 1050.0));
    row("guard_result", guard_d.calcDemisterKFactor(1.0, 1050.0, 1050.0));
    row("getter_after_guard", guard_d.getCalculatedDemisterKFactor());
    SimpleAmineAbsorber negative_d = new SimpleAmineAbsorber("A");
    row("negative_gas_density", negative_d.calcDemisterKFactor(1.0, -1.0, 1050.0));

    section("scenario", "absorber_temperature_margin");
    SimpleAmineAbsorber margin = new SimpleAmineAbsorber("A");
    margin.setAmineTemperatureMarginC(6.0);
    flag("true_case", margin.checkAmineTemperatureMargin(30.0, 37.0));
    flag("true_getter", margin.isAmineTemperatureAdequate());
    flag("false_case", margin.checkAmineTemperatureMargin(30.0, 33.0));
    flag("false_getter", margin.isAmineTemperatureAdequate());
    flag("equal_case", margin.checkAmineTemperatureMargin(30.0, 36.0));

    section("scenario", "absorber_foaming_capacity");
    SimpleAmineAbsorber foaming = new SimpleAmineAbsorber("A");
    foaming.setFoamingDesignMargin(0.20);
    row("capacity_100", foaming.getEffectiveGasCapacityWithFoamingMargin(100.0));

    section("scenario", "absorber_validate_design");
    SimpleAmineAbsorber vd = new SimpleAmineAbsorber("A");
    vd.setFoamingDesignMargin(0.05);
    vd.setApproachToEquilibrium(0.90);
    vd.setMaxPackingHeightPerSection(5.0);
    vd.calcPackingHeight(1.0, 12.0);
    vd.calcDemisterKFactor(2.0, 50.0, 1050.0);
    vd.checkAmineTemperatureMargin(30.0, 33.0);
    printValidate("populated", vd);
  }

  private static void absorberRuns() {
    // SRK rows reproduce the class's own tests' states.
    section("scenario", "absorber_run_gas_only_srk");
    Stream sour = makeStream(false, "sour", new String[] {"methane", "CO2"},
        new double[] {0.90, 0.10}, 40.0 + C, 70.0, "kg/hr", 50000.0);
    printStream("sour_gas", sour);
    SimpleAmineAbsorber gas_only = new SimpleAmineAbsorber("abs", sour);
    gas_only.setCO2RemovalEfficiency(0.90);
    gas_only.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", gas_only.getSweetGasOutStream());
    flag("rich_amine.present", gas_only.getRichAmineOutStream() != null);

    section("scenario", "absorber_run_full_srk");
    Stream sour_full = makeStream(false, "sour", new String[] {"methane", "CO2", "H2S"},
        new double[] {0.85, 0.10, 0.05}, 35.0 + C, 60.0, "kg/hr", 30000.0);
    Stream lean_srk = makeStream(false, "lean", new String[] {"MDEA", "water", "CO2"},
        new double[] {0.50, 0.495, 0.005}, 42.0 + C, 60.0, "kg/hr", 20000.0);
    printStream("sour_gas", sour_full);
    printStream("lean_amine", lean_srk);
    SimpleAmineAbsorber full = new SimpleAmineAbsorber("abs", sour_full);
    full.setLeanAmineInStream(lean_srk);
    full.setCO2RemovalEfficiency(0.95);
    full.setH2SRemovalEfficiency(0.99);
    full.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", full.getSweetGasOutStream());
    printStream("rich_amine", full.getRichAmineOutStream());

    // PR rows are the port oracle; flows are n mol/s and states single-phase.
    section("scenario", "absorber_run_gas_only_pr");
    Stream sour_pr = makeStream(true, "sour", new String[] {"methane", "co2"},
        new double[] {0.90, 0.10}, 40.0 + C, 70.0, "mol/sec", 20.0);
    printStream("sour_gas", sour_pr);
    SimpleAmineAbsorber absorber_pr = new SimpleAmineAbsorber("abs", sour_pr);
    absorber_pr.setCO2RemovalEfficiency(0.90);
    absorber_pr.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", absorber_pr.getSweetGasOutStream());
    flag("rich_amine.present", absorber_pr.getRichAmineOutStream() != null);

    section("scenario", "absorber_run_full_pr");
    Stream sour_pr_full = makeStream(true, "sour", new String[] {"methane", "co2", "h2s"},
        new double[] {0.85, 0.10, 0.05}, 35.0 + C, 60.0, "mol/sec", 25.0);
    Stream lean_pr = makeStream(true, "lean", new String[] {"mdea", "water", "co2"},
        new double[] {0.50, 0.495, 0.005}, 42.0 + C, 60.0, "mol/sec", 50.0);
    printStream("sour_gas", sour_pr_full);
    printStream("lean_amine", lean_pr);
    SimpleAmineAbsorber full_pr = new SimpleAmineAbsorber("abs", sour_pr_full);
    full_pr.setLeanAmineInStream(lean_pr);
    full_pr.setCO2RemovalEfficiency(0.95);
    full_pr.setH2SRemovalEfficiency(0.99);
    full_pr.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", full_pr.getSweetGasOutStream());
    printStream("rich_amine", full_pr.getRichAmineOutStream());

    section("scenario", "absorber_run_full_pr_screen");
    Stream sour_screen = makeStream(true, "sour", new String[] {"methane", "co2", "h2s"},
        new double[] {0.85, 0.10, 0.05}, 35.0 + C, 60.0, "mol/sec", 25.0);
    Stream lean_screen = makeStream(true, "lean", new String[] {"mdea", "water", "co2"},
        new double[] {0.50, 0.495, 0.005}, 42.0 + C, 60.0, "mol/sec", 50.0);
    printStream("sour_gas", sour_screen);
    printStream("lean_amine", lean_screen);
    SimpleAmineAbsorber screened = new SimpleAmineAbsorber("abs", sour_screen);
    screened.setLeanAmineInStream(lean_screen);
    screened.setCO2RemovalEfficiency(0.95);
    screened.setH2SRemovalEfficiency(0.99);
    screened.setAmineConcentrationWtPct(50.0);
    screened.setFoamingDesignMargin(0.20);
    screened.setMaxPackingHeightPerSection(5.0);
    screened.setLeanAmineLoading(0.01);
    screened.setApproachToEquilibrium(0.70);
    screened.setAmineTemperatureMarginC(6.0);
    screened.run(java.util.UUID.randomUUID());
    screened.calcRichAmineLoading(0.50);
    screened.calcRequiredCirculationRate(10.0, 1050.0, 0.119);
    screened.calcPackingHeight(1.0, 12.0);
    screened.calcDemisterKFactor(2.0, 50.0, 1050.0);
    screened.checkAmineTemperatureMargin(303.15, 310.15);
    row("result.rich_amine_loading", screened.getRichAmineLoading());
    row("result.required_circulation_rate", screened.getRequiredCirculationRate());
    row("result.required_packing_height", screened.getRequiredPackingHeight());
    row("result.number_of_packing_sections", screened.getNumberOfPackingSections());
    row("result.calculated_demister_k_factor", screened.getCalculatedDemisterKFactor());
    flag("result.demister_within_limit", screened.isDemisterWithinLimit());
    flag("result.amine_temperature_adequate", screened.isAmineTemperatureAdequate());
    row("result.effective_gas_capacity",
        screened.getEffectiveGasCapacityWithFoamingMargin(100.0));
    printValidate("validate", screened);
    printStream("sweet_gas", screened.getSweetGasOutStream());
    printStream("rich_amine", screened.getRichAmineOutStream());

    section("scenario", "absorber_run_missing_components_pr");
    Stream sour_missing = makeStream(true, "sour", new String[] {"methane", "co2", "h2s"},
        new double[] {0.85, 0.10, 0.05}, 35.0 + C, 60.0, "mol/sec", 25.0);
    Stream lean_missing = makeStream(true, "lean", new String[] {"mea", "water"},
        new double[] {0.50, 0.50}, 42.0 + C, 60.0, "mol/sec", 50.0);
    SimpleAmineAbsorber missing = new SimpleAmineAbsorber("abs", sour_missing);
    missing.setLeanAmineInStream(lean_missing);
    missing.setCO2RemovalEfficiency(0.95);
    missing.setH2SRemovalEfficiency(0.99);
    missing.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", missing.getSweetGasOutStream());
    printStream("rich_amine", missing.getRichAmineOutStream());

    section("scenario", "absorber_run_lean_without_sour_pr");
    Stream lean_only = makeStream(true, "lean", new String[] {"mdea", "water", "co2"},
        new double[] {0.50, 0.495, 0.005}, 42.0 + C, 60.0, "mol/sec", 50.0);
    printStream("lean_amine", lean_only);
    SimpleAmineAbsorber lean_no_sour = new SimpleAmineAbsorber("abs");
    lean_no_sour.setLeanAmineInStream(lean_only);
    lean_no_sour.run(java.util.UUID.randomUUID());
    flag("sweet_gas.present", lean_no_sour.getSweetGasOutStream() != null);
    printStream("rich_amine", lean_no_sour.getRichAmineOutStream());

    section("scenario", "absorber_run_no_streams");
    SimpleAmineAbsorber no_streams = new SimpleAmineAbsorber("abs");
    no_streams.run(java.util.UUID.randomUUID());
    flag("sweet_gas.present", no_streams.getSweetGasOutStream() != null);
    flag("rich_amine.present", no_streams.getRichAmineOutStream() != null);

    section("scenario", "absorber_run_pure_co2_pr");
    Stream pure_co2 = makeStream(true, "sour", new String[] {"co2"},
        new double[] {1.0}, 40.0 + C, 30.0, "mol/sec", 10.0);
    printStream("sour_gas", pure_co2);
    SimpleAmineAbsorber pure = new SimpleAmineAbsorber("abs", pure_co2);
    pure.setCO2RemovalEfficiency(1.0);
    pure.run(java.util.UUID.randomUUID());
    printStream("sweet_gas", pure.getSweetGasOutStream());
  }

  private static void printHeatType(String key, SimpleAmineRegenerator regenerator)
      throws ReflectiveOperationException {
    Method method = SimpleAmineRegenerator.class.getDeclaredMethod("mapHeatType");
    method.setAccessible(true);
    Object result = method.invoke(regenerator);
    text(key, String.valueOf(result));
  }

  private static void regeneratorDefaultsAndScreening() {
    section("scenario", "regenerator_defaults");
    SimpleAmineRegenerator regenerator = new SimpleAmineRegenerator("R");
    printRegeneratorGetters("regenerator", regenerator);

    section("scenario", "regenerator_clamps");
    SimpleAmineRegenerator clamped = new SimpleAmineRegenerator("R");
    clamped.setAmineConcentrationWtPct(5.0);
    row("clamp.concentration_low", clamped.getAmineConcentrationWtPct());
    clamped.setAmineConcentrationWtPct(70.0);
    row("clamp.concentration_high", clamped.getAmineConcentrationWtPct());
    clamped = new SimpleAmineRegenerator("R");
    clamped.setLeanLoadingTarget(-0.2);
    row("clamp.lean_loading_target_low", clamped.getLeanLoadingTarget());
    clamped.setLeanLoadingTarget(0.5);
    row("clamp.lean_loading_target", clamped.getLeanLoadingTarget());
    clamped = new SimpleAmineRegenerator("R");
    clamped.setRegenerationEfficiency(-1.0);
    row("clamp.efficiency_low", clamped.getRegenerationEfficiency());
    clamped.setRegenerationEfficiency(2.0);
    row("clamp.efficiency_high", clamped.getRegenerationEfficiency());
    clamped = new SimpleAmineRegenerator("R");
    clamped.setStrippingSteamMolRatio(-2.0);
    row("clamp.stripping_ratio_low", clamped.getStrippingSteamMolRatio());
    clamped.setStrippingSteamMolRatio(2.5);
    row("clamp.stripping_ratio", clamped.getStrippingSteamMolRatio());
    clamped.setReboilerTemperatureC(-10.0);
    row("noclamp.reboiler_temperature_c", clamped.getReboilerTemperatureC());
    clamped.setCondenserTemperatureC(75.0);
    row("noclamp.condenser_temperature_c", clamped.getCondenserTemperatureC());
    clamped.setAmineType("DEA");
    text("noclamp.amine_type", clamped.getAmineType());

    section("scenario", "regenerator_map_heat_type");
    String[] types = {"MEA", "DEA", "MDEA", "AMDEA", "mdea-pz", " dea ", "unknown", ""};
    for (int i = 0; i < types.length; i++) {
      SimpleAmineRegenerator r = new SimpleAmineRegenerator("R");
      if (types[i].isEmpty()) {
        r.setAmineType(null);
      } else {
        r.setAmineType(types[i]);
      }
      final int index = i;
      attempt("mapping." + index, () -> {
        try {
          printHeatType("type." + index, r);
        } catch (ReflectiveOperationException error) {
          throw new RuntimeException(error);
        }
      });
      text("input." + index, types[i]);
    }
  }

  private static void regeneratorRuns() {
    section("scenario", "regenerator_standalone_srk");
    Stream rich_srk = makeStream(false, "rich", new String[] {"CO2", "water", "MDEA"},
        new double[] {0.04, 0.78, 0.18}, 333.15, 2.0, "kg/hr", 50000.0);
    printStream("rich_amine", rich_srk);
    SimpleAmineRegenerator reg_srk = new SimpleAmineRegenerator("regen", rich_srk);
    reg_srk.setAmineType("MDEA");
    reg_srk.setReboilerTemperatureC(120.0);
    reg_srk.setLeanLoadingTarget(0.02);
    reg_srk.setRegenerationEfficiency(0.95);
    reg_srk.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_srk);
    printStream("lean_amine", reg_srk.getLeanAmineOutStream());
    printStream("acid_gas", reg_srk.getAcidGasOutStream());

    section("scenario", "regenerator_standalone_pr");
    Stream rich_pr = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
        new double[] {0.04, 0.78, 0.18}, 333.15, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_pr);
    SimpleAmineRegenerator reg_pr = new SimpleAmineRegenerator("regen", rich_pr);
    reg_pr.setAmineType("MDEA");
    reg_pr.setReboilerTemperatureC(120.0);
    reg_pr.setLeanLoadingTarget(0.02);
    reg_pr.setRegenerationEfficiency(0.95);
    reg_pr.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_pr);
    printStream("lean_amine", reg_pr.getLeanAmineOutStream());
    printStream("acid_gas", reg_pr.getAcidGasOutStream());

    section("scenario", "regenerator_co2_h2s_pr");
    Stream rich_h2s = makeStream(true, "rich", new String[] {"co2", "h2s", "water", "mdea"},
        new double[] {0.03, 0.005, 0.78, 0.185}, 340.0, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_h2s);
    SimpleAmineRegenerator reg_h2s = new SimpleAmineRegenerator("regen", rich_h2s);
    reg_h2s.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_h2s);
    printStream("lean_amine", reg_h2s.getLeanAmineOutStream());
    printStream("acid_gas", reg_h2s.getAcidGasOutStream());

    section("scenario", "regenerator_no_amine_pr");
    Stream rich_no_amine = makeStream(true, "rich", new String[] {"co2", "water"},
        new double[] {0.04, 0.96}, 333.15, 2.0, "mol/sec", 50.0);
    printStream("rich_amine", rich_no_amine);
    SimpleAmineRegenerator reg_no_amine = new SimpleAmineRegenerator("regen", rich_no_amine);
    reg_no_amine.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_no_amine);
    printStream("lean_amine", reg_no_amine.getLeanAmineOutStream());
    printStream("acid_gas", reg_no_amine.getAcidGasOutStream());

    section("scenario", "regenerator_no_acid_pr");
    Stream rich_no_acid = makeStream(true, "rich", new String[] {"mdea", "water"},
        new double[] {0.50, 0.50}, 333.15, 10.0, "mol/sec", 50.0);
    printStream("rich_amine", rich_no_acid);
    SimpleAmineRegenerator reg_no_acid = new SimpleAmineRegenerator("regen", rich_no_acid);
    reg_no_acid.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_no_acid);
    printStream("lean_amine", reg_no_acid.getLeanAmineOutStream());
    printStream("acid_gas", reg_no_acid.getAcidGasOutStream());

    section("scenario", "regenerator_target_above_rich_pr");
    Stream rich_target = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
        new double[] {0.01, 0.80, 0.19}, 333.15, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_target);
    SimpleAmineRegenerator reg_target = new SimpleAmineRegenerator("regen", rich_target);
    reg_target.setLeanLoadingTarget(0.05);
    reg_target.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_target);
    printStream("lean_amine", reg_target.getLeanAmineOutStream());
    printStream("acid_gas", reg_target.getAcidGasOutStream());

    section("scenario", "regenerator_zero_efficiency_pr");
    Stream rich_zero_eff = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
        new double[] {0.04, 0.78, 0.18}, 333.15, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_zero_eff);
    SimpleAmineRegenerator reg_zero_eff = new SimpleAmineRegenerator("regen", rich_zero_eff);
    reg_zero_eff.setRegenerationEfficiency(0.0);
    reg_zero_eff.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_zero_eff);
    printStream("lean_amine", reg_zero_eff.getLeanAmineOutStream());
    printStream("acid_gas", reg_zero_eff.getAcidGasOutStream());

    section("scenario", "regenerator_zero_strip_ratio_pr");
    Stream rich_zero_strip = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
        new double[] {0.04, 0.78, 0.18}, 333.15, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_zero_strip);
    SimpleAmineRegenerator reg_zero_strip = new SimpleAmineRegenerator("regen", rich_zero_strip);
    reg_zero_strip.setStrippingSteamMolRatio(0.0);
    reg_zero_strip.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_zero_strip);

    section("scenario", "regenerator_reboiler_below_inlet_pr");
    Stream rich_reboiler = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
        new double[] {0.04, 0.78, 0.18}, 400.0, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_reboiler);
    SimpleAmineRegenerator reg_reboiler = new SimpleAmineRegenerator("regen", rich_reboiler);
    reg_reboiler.setReboilerTemperatureC(120.0);
    reg_reboiler.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_reboiler);

    String[] families = {"MEA", "DEA", "AMDEA"};
    for (String family : families) {
      section("scenario", "regenerator_" + family.toLowerCase(Locale.ROOT) + "_pr");
      Stream rich_family = makeStream(true, "rich", new String[] {"co2", "water", "mdea"},
          new double[] {0.04, 0.78, 0.18}, 333.15, 2.0, "mol/sec", 100.0);
      SimpleAmineRegenerator reg_family = new SimpleAmineRegenerator("regen", rich_family);
      reg_family.setAmineType(family);
      reg_family.run(java.util.UUID.randomUUID());
      printRegeneratorGetters("result", reg_family);
    }

    section("scenario", "regenerator_missing_water_pr");
    Stream rich_no_water = makeStream(true, "rich", new String[] {"co2", "mdea"},
        new double[] {0.04, 0.96}, 333.15, 2.0, "mol/sec", 100.0);
    printStream("rich_amine", rich_no_water);
    SimpleAmineRegenerator reg_no_water = new SimpleAmineRegenerator("regen", rich_no_water);
    reg_no_water.run(java.util.UUID.randomUUID());
    printRegeneratorGetters("result", reg_no_water);
    printStream("lean_amine", reg_no_water.getLeanAmineOutStream());
    printStream("acid_gas", reg_no_water.getAcidGasOutStream());

    section("scenario", "absorber_refusals");
    SimpleAmineAbsorber refusal = new SimpleAmineAbsorber("abs");
    attempt("get_fs_factor", () -> refusal.getFsFactor());
    attempt("get_wetting_rate", () -> refusal.getWettingRate());
  }

  public static void main(String[] args) {
    absorberDefaultsAndClamps();
    absorberScreening();
    absorberRuns();
    regeneratorDefaultsAndScreening();
    regeneratorRuns();
  }
}
