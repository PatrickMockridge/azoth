import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.util.List;
import java.util.Locale;
import neqsim.process.equipment.heatexchanger.LNGHeatExchanger;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

/**
 * The pinned LNGHeatExchanger test's streams and scenarios, with every getter the port reads.
 *
 * <pre>
 *   javac -proc:none -cp neqsim-588eeac.jar LNGHeatExchangerProbe.java
 *   java -cp .:neqsim-588eeac.jar LNGHeatExchangerProbe > captures/lng_heat_exchanger_probe.tsv
 * </pre>
 */
public final class LNGHeatExchangerProbe {
  private static final Gson GSON = new GsonBuilder().serializeSpecialFloatingPointValues().create();
  private static final String[] COMPONENTS = {"nitrogen", "CO2", "methane", "ethane", "propane"};
  private static final double[] HOT = {0.02, 0.0, 0.90, 0.05, 0.03};
  private static final double[] COLD = {0.0, 0.0, 0.40, 0.30, 0.30};
  private static final double[] FREEZE_HOT = {0.02, 0.08, 0.85, 0.05, 0.0};

  private LNGHeatExchangerProbe() {}

  private static Stream stream(String name, double tC, double pBara, double kgHr, double[] z) {
    SystemInterface fluid = new SystemSrkEos(tC + 273.15, pBara);
    for (int i = 0; i < z.length; i++) {
      if (z[i] != 0.0) {
        fluid.addComponent(COMPONENTS[i], z[i]);
      }
    }
    fluid.setMixingRule("classic");
    Stream s = new Stream(name, fluid);
    s.setFlowRate(kgHr, "kg/hr");
    s.setTemperature(tC, "C");
    s.setPressure(pBara, "bara");
    return s;
  }

  private static Stream hot() {
    return stream("hot_feed", 30.0, 50.0, 100000.0, HOT);
  }

  private static Stream cold() {
    return stream("cold_ref", -33.0, 3.0, 150000.0, COLD);
  }

  private static Stream freezeHot() {
    return stream("hot_with_co2", 30.0, 50.0, 100000.0, FREEZE_HOT);
  }

  private static Stream deepCold() {
    return stream("cold_deep", -80.0, 3.0, 200000.0, COLD);
  }

  private static LNGHeatExchanger exchanger(String name, Stream hot, Stream cold) {
    LNGHeatExchanger hx = new LNGHeatExchanger(name);
    hx.addInStream(hot);
    hx.addInStream(cold);
    return hx;
  }

  private static void run(LNGHeatExchanger hx, Stream... streams) {
    ProcessSystem process = new ProcessSystem();
    for (Stream s : streams) {
      process.add(s);
    }
    process.add(hx);
    process.run();
  }

  public static void main(String[] args) {
    basic();
    dpExergy();
    adaptive();
    finDp();
    cooldown();
    coreSizing();
    freezeOut();
    maldistribution();
    thermalStress();
    mercury("mercury_5ppb", 5.0);
    mercury("mercury_15ppb", 15.0);
    allFeatures();
    pinnedOutlets();
    oneUnknown();
  }

  private static void basic() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE", h, c);
    hx.setNumberOfZones(10);
    hx.setExchangerType("BAHX");
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("basic", hx, in);
  }

  private static void dpExergy() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-PD", h, c);
    hx.setNumberOfZones(10);
    hx.setStreamPressureDrop(0, 2.0);
    hx.setStreamPressureDrop(1, 0.5);
    hx.setReferenceTemperature(15.0);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("dp_exergy", hx, in);
  }

  private static void adaptive() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-adaptive", h, c);
    hx.setNumberOfZones(10);
    hx.setAdaptiveRefinement(true);
    hx.setMaxAdaptiveZones(50);
    hx.setAdaptiveThresholdFactor(1.5);
    hx.setReuseZoneFlashState(true);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("adaptive", hx, in);
  }

  private static void finDp() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-fin", h, c);
    hx.setNumberOfZones(10);
    LNGHeatExchanger.FinGeometry fin = new LNGHeatExchanger.FinGeometry();
    hx.setStreamFinGeometry(0, fin);
    hx.setStreamFinGeometry(1, fin);
    LNGHeatExchanger.CoreGeometry core = new LNGHeatExchanger.CoreGeometry();
    core.setLength(6.0);
    core.setWidth(1.2);
    core.setHeight(1.2);
    hx.setCoreGeometry(core);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("fin_dp", hx, in);
  }

  private static void cooldown() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-transient", h, c);
    hx.setNumberOfZones(10);
    hx.setCoreThermalMass(4500.0);
    double[] cooldown = {-150.0, 20.0, 100.0, 24.0};
    JsonObject in = inputs(hx, h, c, cooldown, null, 0.0, false);
    run(hx, h, c);
    hx.runCooldownTransient(-150.0, 20.0, 100, 24.0);
    capture("cooldown", hx, in);
  }

  private static void coreSizing() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-sizing", h, c);
    hx.setNumberOfZones(10);
    LNGHeatExchanger.FinGeometry fin = new LNGHeatExchanger.FinGeometry();
    hx.setStreamFinGeometry(0, fin);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, true);
    run(hx, h, c);
    hx.sizeCore();
    capture("core_sizing", hx, in);
  }

  private static void freezeOut() {
    Stream h = freezeHot();
    Stream c = deepCold();
    LNGHeatExchanger hx = exchanger("MCHE-freeze", h, c);
    hx.setNumberOfZones(10);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("freeze_out", hx, in);
  }

  private static void maldistribution() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-maldist", h, c);
    hx.setNumberOfZones(10);
    hx.setFlowMaldistributionFactor(0.90);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("maldistribution", hx, in);
  }

  private static void thermalStress() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-stress", h, c);
    hx.setNumberOfZones(10);
    LNGHeatExchanger.CoreGeometry core = new LNGHeatExchanger.CoreGeometry();
    core.setLength(6.0);
    hx.setCoreGeometry(core);
    hx.setMaxAllowableThermalGradient(0.1);
    JsonObject in = inputs(hx, h, c, null, null, 0.0, false);
    run(hx, h, c);
    capture("thermal_stress", hx, in);
  }

  private static void mercury(String block, double ppb) {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-Hg", h, c);
    hx.setNumberOfZones(5);
    hx.setExchangerType("BAHX");
    JsonObject in = inputs(hx, h, c, null, null, ppb, false);
    run(hx, h, c);
    hx.assessMercuryRisk(ppb);
    capture(block, hx, in);
  }

  private static void allFeatures() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger hx = exchanger("MCHE-full", h, c);
    hx.setNumberOfZones(15);
    hx.setStreamPressureDrop(0, 1.5);
    hx.setStreamPressureDrop(1, 0.3);
    hx.setReferenceTemperature(15.0);
    hx.setAdaptiveRefinement(true);
    hx.setMaxAdaptiveZones(60);
    LNGHeatExchanger.FinGeometry fin = new LNGHeatExchanger.FinGeometry();
    hx.setStreamFinGeometry(0, fin);
    hx.setStreamFinGeometry(1, fin);
    LNGHeatExchanger.CoreGeometry core = new LNGHeatExchanger.CoreGeometry();
    core.setLength(6.0);
    core.setWidth(1.2);
    core.setHeight(1.2);
    hx.setCoreGeometry(core);
    hx.setFlowMaldistributionFactor(0.95);
    hx.setMaxAllowableThermalGradient(5.0);
    double[] cooldown = {-160.0, 20.0, 50.0, 48.0};
    JsonObject in = inputs(hx, h, c, cooldown, null, 0.5, true);
    run(hx, h, c);
    hx.sizeCore();
    hx.runCooldownTransient(-160.0, 20.0, 50, 48.0);
    hx.assessMercuryRisk(0.5);
    capture("all_features", hx, in);
  }

  /** The solved outlets of the basic case, pinned, so the zone pass alone is exercised. */
  private static void pinnedOutlets() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger solution = exchanger("MCHE-solution", h, c);
    solution.setNumberOfZones(10);
    run(solution, h, c);
    double hotOut = solution.getOutTemperature(0);
    double coldOut = solution.getOutTemperature(1);

    Stream h2 = hot();
    Stream c2 = cold();
    LNGHeatExchanger hx = new LNGHeatExchanger("MCHE-pinned");
    hx.addInStreamMSHE(h2, "hot", hotOut);
    hx.addInStreamMSHE(c2, "cold", coldOut);
    hx.setNumberOfZones(10);
    JsonObject in = inputs(hx, h2, c2, null,
        new Double[] {hotOut + 273.15, coldOut + 273.15}, 0.0, false);
    run(hx, h2, c2);
    capture("pinned_outlets", hx, in);
  }

  /** One outlet pinned, the other solved by the one-unknown Newton pass. */
  private static void oneUnknown() {
    Stream h = hot();
    Stream c = cold();
    LNGHeatExchanger solution = exchanger("MCHE-solution2", h, c);
    solution.setNumberOfZones(10);
    run(solution, h, c);
    double hotOut = solution.getOutTemperature(0);

    Stream h2 = hot();
    Stream c2 = cold();
    LNGHeatExchanger hx = new LNGHeatExchanger("MCHE-one");
    hx.addInStreamMSHE(h2, "hot", hotOut);
    hx.addInStreamMSHE(c2, "cold", null);
    hx.setNumberOfZones(10);
    JsonObject in = inputs(hx, h2, c2, null, new Double[] {hotOut + 273.15, null}, 0.0, false);
    run(hx, h2, c2);
    capture("one_unknown", hx, in);
  }

  // ======================================================================
  // Recording
  // ======================================================================

  private static void capture(String block, LNGHeatExchanger hx, JsonObject inputs) {
    System.out.printf(Locale.ROOT, "%n%s%n", block);
    System.out.printf(Locale.ROOT, "%s.inputs=%s%n", block, GSON.toJson(inputs));

    print(block, "solver_status", quote(hx.getSolverStatus().name()));
    print(block, "solver_message", quote(hx.getSolverMessage()));
    print(block, "duty_w", hx.getDuty());
    print(block, "energy_residual_kw", hx.energyDiff());
    print(block, "pinch_c", hx.pinch());
    print(block, "specified_approach_c", hx.getSpecifiedTemperatureApproach());
    print(block, "maximum_feasible_approach_c", hx.getMaximumFeasibleApproach());
    print(block, "ua_w_per_k", hx.getUA());
    print(block, "outlet_t_c", GSON.toJson(new double[] {hx.getOutTemperature(0), hx.getOutTemperature(1)}));
    print(block, "mita_c", hx.getMITA());
    print(block, "mita_zone_index", hx.getMITAZoneIndex());
    print(block, "ua_per_zone", GSON.toJson(hx.getUAPerZone()));
    print(block, "mita_per_zone_c", GSON.toJson(hx.getMITAPerZone()));
    print(block, "exergy_per_zone_kw", GSON.toJson(hx.getExergyDestructionPerZone()));
    print(block, "total_exergy_kw", hx.getTotalExergyDestruction());
    print(block, "eta_ii", hx.getSecondLawEfficiency());
    print(block, "freeze_risk", GSON.toJson(hx.getFreezeOutRiskPerZone()));
    print(block, "has_freeze_risk", hx.hasFreezeOutRisk());
    print(block, "gradient_per_zone_c_per_m", GSON.toJson(hx.getThermalGradientPerZone()));
    print(block, "stress_warning", hx.hasThermalStressWarning());
    print(block, "zone_hot_c", GSON.toJson(hx.getZoneTempProfileHotC()));
    print(block, "zone_cold_c", GSON.toJson(hx.getZoneTempProfileColdC()));
    print(block, "hot_curve", GSON.toJson(hx.getHotCompositeCurve()));
    print(block, "cold_curve", GSON.toJson(hx.getColdCompositeCurve()));
    print(block, "computed_dp_bar", GSON.toJson(hx.getComputedStreamDP()));
    print(block, "j_factor", GSON.toJson(hx.getStreamJFactor()));
    print(block, "f_factor", GSON.toJson(hx.getStreamFFactor()));
    print(block, "mercury_risk", hx.isMercuryRiskPresent());
    print(block, "mercury_message", quote(hx.getMercuryRiskMessage()));
    LNGHeatExchanger.CoreGeometry core = hx.getCoreGeometry();
    print(block, "core_length_m", core.getLength());
    print(block, "core_width_m", core.getWidth());
    print(block, "core_height_m", core.getHeight());
    print(block, "core_layers", core.getNumberOfLayers());
    print(block, "core_weight_kg", core.getWeight());
    print(block, "core_volume_m3", core.getVolume());
    print(block, "core_thermal_mass_kj_per_k", hx.getCoreThermalMass());

    List<LNGHeatExchanger.TransientPoint> points = hx.getTransientResults();
    JsonArray transientPoints = new JsonArray();
    for (LNGHeatExchanger.TransientPoint p : points) {
      JsonObject row = new JsonObject();
      row.addProperty("time_h", p.timeHours);
      row.addProperty("metal_c", p.metalTempC);
      row.addProperty("fluid_c", p.fluidOutTempC);
      row.addProperty("duty_kw", p.dutyKW);
      transientPoints.add(row);
    }
    print(block, "transient", GSON.toJson(transientPoints));
  }

  private static void print(String block, String key, Object value) {
    System.out.printf(Locale.ROOT, "%s.%s=%s%n", block, key, value);
  }

  private static String quote(String value) {
    return GSON.toJson(value);
  }

  private static JsonObject inputs(LNGHeatExchanger hx, Stream h, Stream c, double[] cooldown,
      Double[] pinned, double ppb, boolean sized) {
    JsonObject json = new JsonObject();
    json.addProperty("eos", "srk");
    JsonArray components = new JsonArray();
    for (String name : COMPONENTS) {
      components.add(name);
    }
    json.add("components", components);

    JsonArray zRows = new JsonArray();
    JsonArray streams = new JsonArray();
    Stream[] all = {h, c};
    for (int i = 0; i < all.length; i++) {
      Stream s = all[i];
      JsonArray row = new JsonArray();
      for (String name : COMPONENTS) {
        row.add(s.getFluid().getPhase(0).hasComponent(name)
            ? s.getFluid().getPhase(0).getComponent(name).getz()
            : 0.0);
      }
      zRows.add(row);

      JsonObject stream = new JsonObject();
      stream.addProperty("inlet_t", s.getTemperature("K"));
      stream.addProperty("inlet_p", s.getPressure("bara") * 1.0e5);
      stream.addProperty("mass_flow", s.getFlowRate("kg/sec"));
      stream.addProperty("pressure_drop", hx.getStreamPressureDrop(i) * 1.0e5);
      if (pinned != null && pinned[i] != null) {
        stream.addProperty("outlet_t", pinned[i]);
      }

      LNGHeatExchanger.FinGeometry fin = hx.getStreamFinGeometry(i);
      stream.addProperty("fin_enabled", fin != null);
      if (fin != null) {
        stream.addProperty("fin_height", fin.getFinHeight());
        stream.addProperty("fin_thickness", fin.getFinThickness());
        stream.addProperty("fin_pitch", fin.getFinPitch());
        stream.addProperty("strip_length", fin.getStripLength());
        stream.addProperty("plate_thickness", fin.getPlateThickness());
        stream.addProperty("fin_conductivity", fin.getFinConductivity());
        stream.addProperty("fin_type", fin.getType());
      }
      streams.add(stream);
    }
    json.add("stream_z", zRows);
    json.add("streams", streams);

    json.addProperty("number_of_zones", hx.getNumberOfZones());
    json.addProperty("temperature_approach", 5.0);
    json.addProperty("reference_temperature", hx.getReferenceTemperature() + 273.15);
    json.addProperty("adaptive_refinement", hx.getAdaptiveRefinement());
    json.addProperty("max_adaptive_zones", hx.getMaxAdaptiveZones());
    json.addProperty("adaptive_threshold_factor", hx.getAdaptiveThresholdFactor());
    json.addProperty("reuse_zone_flash_state", hx.getReuseZoneFlashState());
    json.addProperty("flow_maldistribution_factor", hx.getFlowMaldistributionFactor());
    json.addProperty("max_allowable_thermal_gradient", hx.getMaxAllowableThermalGradient());
    LNGHeatExchanger.CoreGeometry core = hx.getCoreGeometry();
    json.addProperty("core_length", core.getLength());
    json.addProperty("core_width", core.getWidth());
    json.addProperty("core_height", core.getHeight());
    json.addProperty("core_thermal_mass", hx.getCoreThermalMass() * 1000.0);
    json.addProperty("exchanger_type", hx.getExchangerType());
    json.addProperty("size_core", sized);
    if (cooldown != null) {
      json.addProperty("cooldown_target_t", cooldown[0] + 273.15);
      json.addProperty("cooldown_ambient_t", cooldown[1] + 273.15);
      json.addProperty("cooldown_steps", (int) cooldown[2]);
      json.addProperty("cooldown_hours", cooldown[3]);
    }
    if (ppb != 0.0) {
      json.addProperty("mercury_ppb", ppb);
    }
    return json;
  }
}
