// The mercury process analyzer: the recorded process inputs and the report.
//
// One block per scenario. The `inputs` line is one compact JSON object with the
// model's arrays (the union component slate, the per-stream state, the unit
// graph); every other line is `key=value` in Locale.ROOT. The report's own JSON
// is one line as well, newlines replaced by spaces.
//
//     javac -proc:none -cp neqsim-588eeac.jar MercuryProcessAnalyzerProbe.java
//     java -cp .:neqsim-588eeac.jar MercuryProcessAnalyzerProbe > captures/mercury_process_analysis_probe.tsv

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import neqsim.process.equipment.ProcessEquipmentInterface;
import neqsim.process.equipment.adsorber.MercuryRemovalBed;
import neqsim.process.equipment.compressor.Compressor;
import neqsim.process.equipment.heatexchanger.Cooler;
import neqsim.process.equipment.mixer.Mixer;
import neqsim.process.equipment.separator.Separator;
import neqsim.process.equipment.separator.ThreePhaseSeparator;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.equipment.valve.ThrottlingValve;
import neqsim.process.processmodel.ProcessModel;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.process.util.mercury.MercuryProcessAnalyzer;
import neqsim.process.util.mercury.MercuryProcessReport;
import neqsim.process.util.mercury.MercuryStreamResult;
import neqsim.process.util.mercury.MercuryUnitResult;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemUMRPRUMCEos;
import neqsim.thermo.util.mercury.MercuryPhaseEquilibrium;

public final class MercuryProcessAnalyzerProbe {
  private static final Gson GSON = new Gson();

  private MercuryProcessAnalyzerProbe() {}

  public static void main(String[] args) {
    solidOff();
    solidOn();
    liquidOn();
    bedOn();
    twoAreas();
    noMercury();
    jsonSmall();
  }

  // ======================================================================
  // The pinned test's fluids and gas process
  // ======================================================================

  private static SystemInterface createFeedFluid(double mercury) {
    SystemInterface fluid = new SystemUMRPRUMCEos(273.15 + 60.0, 60.0);
    fluid.addComponent("nitrogen", 0.01);
    fluid.addComponent("CO2", 0.02);
    fluid.addComponent("methane", 0.70);
    fluid.addComponent("ethane", 0.07);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-butane", 0.02);
    fluid.addComponent("n-pentane", 0.01);
    fluid.addComponent("n-heptane", 0.03);
    fluid.addComponent("n-decane", 0.03);
    fluid.addComponent("water", 0.07);
    fluid.addComponent("mercury", mercury);
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  private static ProcessSystem createGasProcess(double mercury, double coldTemperature,
      boolean mercuryRemovalBed) {
    ProcessSystem process = new ProcessSystem();
    Stream feed = new Stream("feed", createFeedFluid(mercury));
    feed.setFlowRate(100000.0, "kg/hr");
    process.add(feed);
    ThreePhaseSeparator inletSeparator = new ThreePhaseSeparator("HP separator", feed);
    process.add(inletSeparator);
    ThrottlingValve valve = new ThrottlingValve("LP valve", inletSeparator.getOilOutStream());
    valve.setOutletPressure(8.0);
    process.add(valve);
    ThreePhaseSeparator lowPressureSeparator =
        new ThreePhaseSeparator("LP separator", valve.getOutletStream());
    process.add(lowPressureSeparator);
    Compressor recompressor = new Compressor("recompressor", lowPressureSeparator.getGasOutStream());
    recompressor.setOutletPressure(60.0);
    recompressor.setPolytropicEfficiency(0.75);
    process.add(recompressor);
    Cooler recompressionCooler = new Cooler("recompression cooler", recompressor.getOutletStream());
    recompressionCooler.setOutTemperature(273.15 + 30.0);
    process.add(recompressionCooler);
    Separator recompressionScrubber =
        new Separator("recompression scrubber", recompressionCooler.getOutletStream());
    process.add(recompressionScrubber);
    Mixer gasMixer = new Mixer("gas mixer");
    gasMixer.addStream(inletSeparator.getGasOutStream());
    gasMixer.addStream(recompressionScrubber.getGasOutStream());
    process.add(gasMixer);
    Cooler gasCooler = new Cooler("gas cooler", gasMixer.getOutletStream());
    gasCooler.setOutTemperature(273.15 + 25.0);
    process.add(gasCooler);
    Separator gasScrubber = new Separator("gas scrubber", gasCooler.getOutletStream());
    process.add(gasScrubber);
    StreamInterface chillerFeed = gasScrubber.getGasOutStream();
    if (mercuryRemovalBed) {
      MercuryRemovalBed bed = new MercuryRemovalBed("mercury removal bed", chillerFeed);
      process.add(bed);
      chillerFeed = bed.getOutletStream();
    }
    Cooler chiller = new Cooler("chiller", chillerFeed);
    chiller.setOutTemperature(273.15 + coldTemperature);
    process.add(chiller);
    Separator coldSeparator = new Separator("cold separator", chiller.getOutletStream());
    process.add(coldSeparator);
    Compressor exportCompressor = new Compressor("export compressor", coldSeparator.getGasOutStream());
    exportCompressor.setOutletPressure(150.0);
    process.add(exportCompressor);
    Cooler exportCooler = new Cooler("export cooler", exportCompressor.getOutletStream());
    exportCooler.setOutTemperature(273.15 + 30.0);
    process.add(exportCooler);
    return process;
  }

  // ======================================================================
  // The scenarios
  // ======================================================================

  private static void solidOff() {
    ProcessSystem process = createGasProcess(5.0e-8, -45.0, false);
    process.run();
    capture("solid_off", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "umr_pru_mc");
  }

  private static void solidOn() {
    ProcessSystem process = createGasProcess(5.0e-8, -45.0, false);
    MercuryProcessAnalyzer.setFreeMercuryAccumulation(process, true);
    process.run();
    capture("solid_on", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "umr_pru_mc");
  }

  private static void liquidOn() {
    ProcessSystem process = createGasProcess(3.0e-6, -20.0, false);
    MercuryProcessAnalyzer.setFreeMercuryAccumulation(process, true);
    process.run();
    capture("liquid_on", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "umr_pru_mc");
  }

  private static void bedOn() {
    ProcessSystem process = createGasProcess(5.0e-8, -45.0, true);
    MercuryProcessAnalyzer.setFreeMercuryAccumulation(process, true);
    process.run();
    capture("bed_on", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "umr_pru_mc");
  }

  private static void twoAreas() {
    ProcessSystem separation = new ProcessSystem();
    Stream feed = new Stream("feed", createFeedFluid(5.0e-8));
    feed.setFlowRate(100000.0, "kg/hr");
    separation.add(feed);
    ThreePhaseSeparator inletSeparator = new ThreePhaseSeparator("HP separator", feed);
    separation.add(inletSeparator);

    ProcessSystem gasTreatment = new ProcessSystem();
    Cooler chiller = new Cooler("chiller", inletSeparator.getGasOutStream());
    chiller.setOutTemperature(273.15 - 45.0);
    gasTreatment.add(chiller);
    Separator coldSeparator = new Separator("cold separator", chiller.getOutletStream());
    gasTreatment.add(coldSeparator);

    ProcessModel plant = new ProcessModel();
    plant.add("separation", separation);
    plant.add("gas treatment", gasTreatment);
    MercuryProcessAnalyzer.setFreeMercuryAccumulation(plant, true);
    plant.run();

    List<ProcessEquipmentInterface> units = new ArrayList<>();
    for (ProcessSystem process : plant.getAllProcesses()) {
      units.addAll(process.getUnitOperations());
    }
    capture("two_areas", units, MercuryProcessAnalyzer.analyze(plant), "umr_pru_mc");
  }

  private static void noMercury() {
    SystemInterface fluid = new SystemSrkEos(273.15 + 30.0, 50.0);
    fluid.addComponent("methane", 0.9);
    fluid.addComponent("n-heptane", 0.1);
    fluid.setMixingRule("classic");
    ProcessSystem process = new ProcessSystem();
    Stream feed = new Stream("feed", fluid);
    feed.setFlowRate(1000.0, "kg/hr");
    process.add(feed);
    Separator separator = new Separator("separator", feed);
    process.add(separator);
    MercuryProcessAnalyzer.setFreeMercuryAccumulation(process, true);
    process.run();
    capture("no_mercury", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "srk");
  }

  private static void jsonSmall() {
    ProcessSystem process = new ProcessSystem();
    Stream feed = new Stream("feed", createFeedFluid(5.0e-8));
    feed.setFlowRate(100000.0, "kg/hr");
    process.add(feed);
    Separator separator = new Separator("separator", feed);
    process.add(separator);
    process.run();
    capture("json_small", unitsOf(process), MercuryProcessAnalyzer.analyze(process), "umr_pru_mc");
  }

  private static List<ProcessEquipmentInterface> unitsOf(ProcessSystem process) {
    return new ArrayList<>(process.getUnitOperations());
  }

  // ======================================================================
  // Recording the process inputs and printing the report
  // ======================================================================

  private static void capture(String block, List<ProcessEquipmentInterface> units,
      MercuryProcessReport report, String eos) {
    Discovery discovery = discovery(units);
    System.out.printf(Locale.ROOT, "%n%s%n", block);
    System.out.printf(Locale.ROOT, "%s.inputs=%s%n", block, GSON.toJson(inputs(units, eos, discovery)));
    printStreams(block, report, discovery.order);
    printUnits(block, report);
    printBalance(block, report);
    System.out.printf(Locale.ROOT, "%s.report_json=%s%n", block,
        report.toJson().replace("\n", " ").replace("\r", " "));
  }

  /** The streams in the analyzer's discovery order, the union slate and the unit graph. */
  private static JsonObject inputs(List<ProcessEquipmentInterface> units, String eos,
      Discovery discovery) {
    Map<StreamInterface, Integer> index = discovery.index;
    List<StreamInterface> order = discovery.order;

    List<String> components = new ArrayList<>();
    for (StreamInterface stream : order) {
      SystemInterface fluid = stream.getFluid();
      for (int i = 0; i < fluid.getPhase(0).getNumberOfComponents(); i++) {
        String name = fluid.getPhase(0).getComponent(i).getComponentName();
        if (!components.contains(name)) {
          components.add(name);
        }
      }
    }

    JsonObject json = new JsonObject();
    json.addProperty("eos", eos);
    JsonArray componentArray = new JsonArray();
    for (String component : components) {
      componentArray.add(component);
    }
    json.add("components", componentArray);

    JsonArray labels = new JsonArray();
    JsonArray n = new JsonArray();
    JsonArray z = new JsonArray();
    JsonArray p = new JsonArray();
    JsonArray t = new JsonArray();
    JsonArray mass = new JsonArray();
    for (StreamInterface stream : order) {
      SystemInterface fluid = stream.getFluid();
      labels.add(stream.getName());
      n.add(fluid.getTotalNumberOfMoles());
      p.add(fluid.getPressure("bara") * 1.0e5);
      t.add(fluid.getTemperature());
      mass.add(stream.getFlowRate("kg/sec"));
      JsonArray row = new JsonArray();
      for (String component : components) {
        row.add(fluid.getPhase(0).hasComponent(component)
            ? fluid.getPhase(0).getComponent(component).getz()
            : 0.0);
      }
      z.add(row);
    }
    json.add("stream_labels", labels);
    json.add("stream_n", n);
    json.add("stream_z", z);
    json.add("stream_p", p);
    json.add("stream_t", t);
    json.add("stream_mass_flow", mass);

    JsonArray unitArray = new JsonArray();
    JsonArray edgeArray = new JsonArray();
    for (int i = 0; i < units.size(); i++) {
      ProcessEquipmentInterface unit = units.get(i);
      JsonObject u = new JsonObject();
      u.addProperty("name", unit.getName());
      u.addProperty("unit_class", unit.getClass().getSimpleName());
      boolean isStream = unit instanceof StreamInterface;
      u.addProperty("is_stream", isStream);
      if (isStream) {
        u.addProperty("stream_index", index.get((StreamInterface) unit));
      }
      boolean isSeparator = unit instanceof Separator;
      u.addProperty("is_separator", isSeparator);
      u.addProperty("free_mercury_state", isSeparator
          ? ((Separator) unit).getFreeMercuryState() : "none");
      u.addProperty("free_mercury_accumulation", isSeparator
          ? ((Separator) unit).getFreeMercuryAccumulationRate("mole/sec") : 0.0);
      unitArray.add(u);

      if (isStream) {
        int position = 0;
        for (StreamInterface inlet : unit.getInletStreams()) {
          if (inlet != null && inlet != unit) {
            edgeArray.add(edge(unit.getName(), i, index.get(inlet), "inlet", position++));
          }
        }
      } else {
        int position = 0;
        for (StreamInterface inlet : unit.getInletStreams()) {
          if (inlet != null) {
            edgeArray.add(edge(unit.getName(), i, index.get(inlet), "inlet", position++));
          }
        }
        position = 0;
        for (StreamInterface outlet : unit.getOutletStreams()) {
          if (outlet != null) {
            edgeArray.add(edge(unit.getName(), i, index.get(outlet), "outlet", position++));
          }
        }
      }
    }
    json.add("units", unitArray);
    json.add("edges", edgeArray);
    return json;
  }

  private static Discovery discovery(List<ProcessEquipmentInterface> units) {
    Discovery discovery = new Discovery();
    for (ProcessEquipmentInterface unit : units) {
      if (unit instanceof StreamInterface) {
        register((StreamInterface) unit, discovery.index, discovery.order);
        for (StreamInterface inlet : unit.getInletStreams()) {
          if (inlet != null && inlet != unit) {
            register(inlet, discovery.index, discovery.order);
          }
        }
      } else {
        for (StreamInterface inlet : unit.getInletStreams()) {
          if (inlet != null) {
            register(inlet, discovery.index, discovery.order);
          }
        }
        for (StreamInterface outlet : unit.getOutletStreams()) {
          if (outlet != null) {
            register(outlet, discovery.index, discovery.order);
          }
        }
      }
    }
    return discovery;
  }

  private static final class Discovery {
    private final Map<StreamInterface, Integer> index = new IdentityHashMap<>();
    private final List<StreamInterface> order = new ArrayList<>();
  }

  private static void register(StreamInterface stream, Map<StreamInterface, Integer> index,
      List<StreamInterface> order) {
    if (!index.containsKey(stream)) {
      index.put(stream, order.size());
      order.add(stream);
    }
  }

  private static JsonObject edge(String unit, int unitOrder, int streamIndex, String side,
      int streamOrder) {
    JsonObject edge = new JsonObject();
    edge.addProperty("unit_name", unit);
    edge.addProperty("unit_order", unitOrder);
    edge.addProperty("stream_index", streamIndex);
    edge.addProperty("side", side);
    edge.addProperty("stream_order", streamOrder);
    return edge;
  }

  private static void printStreams(String block, MercuryProcessReport report,
      List<StreamInterface> order) {
    List<MercuryStreamResult> streams = report.getStreams();
    for (int i = 0; i < streams.size(); i++) {
      MercuryStreamResult s = streams.get(i);
      String prefix = block + ".streams." + i;
      print(prefix + ".label", s.getLabel());
      print(prefix + ".stream_name", s.getStreamName());
      print(prefix + ".source_unit", s.getSourceUnit());
      print(prefix + ".feed", s.isFeed());
      print(prefix + ".product", s.isProduct());
      print(prefix + ".status", s.getStatus());
      print(prefix + ".temperature_k", s.getTemperature());
      print(prefix + ".pressure_pa", s.getPressure() * 1.0e5);
      print(prefix + ".mass_flow_kg_s", s.getMassFlowRate() / 3600.0);
      print(prefix + ".mercury_flow_mol_s", s.getMercuryFlowRate("mole/sec"));
      print(prefix + ".free_mercury_flow_mol_s", s.getFreeMercuryFlowRate("mole/sec"));
      print(prefix + ".dissolved_mercury_flow_mol_s", s.getDissolvedMercuryFlowRate("mole/sec"));
      print(prefix + ".saturation_ratio", s.getSaturationRatio());
      print(prefix + ".free_mercury_state", s.getFreeMercuryState());
      print(prefix + ".phase_count", s.getNumberOfPhases());
      double[] masses = phaseMasses(order.get(i), s);
      for (int p = 0; p < s.getNumberOfPhases(); p++) {
        String phase = prefix + ".phase." + p;
        print(phase + ".type", s.getPhaseType(p));
        print(phase + ".mercury_mole_fraction", s.getMercuryMoleFraction(p));
        print(phase + ".mercury_flow_mol_s", s.getPhaseMercuryFlowRate(p, "mole/sec"));
        print(phase + ".molar_mass_kg_mol", masses[p]);
        print(phase + ".mercury_ug_sm3", s.getMercuryConcentration(p, "ug/Sm3"));
        print(phase + ".mercury_ug_nm3", s.getMercuryConcentration(p, "ug/Nm3"));
        print(phase + ".mercury_ug_kg", s.getMercuryConcentration(p, "ug/kg"));
        print(phase + ".mercury_ppb", s.getMercuryConcentration(p, "ppb"));
      }
    }
  }

  private static void printUnits(String block, MercuryProcessReport report) {
    List<MercuryUnitResult> units = report.getUnits();
    for (int i = 0; i < units.size(); i++) {
      MercuryUnitResult u = units.get(i);
      String prefix = block + ".units." + i;
      print(prefix + ".name", u.getName());
      print(prefix + ".type", u.getType());
      print(prefix + ".mercury_in_mol_s", u.getInletMercuryFlowRate("mole/sec"));
      print(prefix + ".mercury_out_mol_s", u.getOutletMercuryFlowRate("mole/sec"));
      print(prefix + ".mercury_retained_mol_s", u.getRetainedMercuryFlowRate("mole/sec"));
      print(prefix + ".free_mercury_accumulation_mol_s",
          u.getFreeMercuryAccumulationRate("mole/sec"));
      print(prefix + ".free_mercury_state", u.getFreeMercuryState());
      print(prefix + ".mercury_in_g_day", u.getInletMercuryFlowRate("g/day"));
      print(prefix + ".mercury_out_g_day", u.getOutletMercuryFlowRate("g/day"));
      print(prefix + ".mercury_retained_g_day", u.getRetainedMercuryFlowRate("g/day"));
      print(prefix + ".free_mercury_accumulation_g_day",
          u.getFreeMercuryAccumulationRate("g/day"));
    }
  }

  private static void printBalance(String block, MercuryProcessReport report) {
    print(block + ".balance.feed_mol_s", report.getFeedMercuryFlowRate("mole/sec"));
    print(block + ".balance.product_mol_s", report.getProductMercuryFlowRate("mole/sec"));
    print(block + ".balance.retained_mol_s", report.getRetainedMercuryFlowRate("mole/sec"));
    print(block + ".balance.free_mol_s", report.getFreeMercuryAccumulationRate("mole/sec"));
    print(block + ".balance.error_mol_s", report.getMercuryBalanceError("mole/sec"));
    print(block + ".balance.feed_g_day", report.getFeedMercuryFlowRate("g/day"));
    print(block + ".balance.product_g_day", report.getProductMercuryFlowRate("g/day"));
    print(block + ".balance.retained_g_day", report.getRetainedMercuryFlowRate("g/day"));
    print(block + ".balance.free_g_day", report.getFreeMercuryAccumulationRate("g/day"));
    print(block + ".balance.error_g_day", report.getMercuryBalanceError("g/day"));
    print(block + ".balance.max_saturation_ratio", report.getMaximumSaturationRatio());
    print(block + ".balance.has_free_mercury", report.hasFreeMercury());
    print(block + ".balance.molar_mass_kg_mol", mercuryMolarMass(report));
    print(block + ".balance.streams_with_free_mercury", report.getStreamsWithFreeMercury().size());
  }

  /** The analyzer's molar-mass rule: the first mercury-bearing stream, else 0.20059. */
  private static double mercuryMolarMass(MercuryProcessReport report) {
    for (MercuryStreamResult stream : report.getStreams()) {
      if (stream.getStatus().equals(MercuryStreamResult.STATUS_OK)) {
        double moles = stream.getMercuryFlowRate("mole/sec");
        if (moles > 0.0) {
          return stream.getMercuryFlowRate("kg/sec") / moles;
        }
      }
    }
    return 0.20059;
  }

  /** The per-phase molar masses, recomputed on the stream's fluid (the class has no getter). */
  private static double[] phaseMasses(StreamInterface stream, MercuryStreamResult result) {
    double[] masses = new double[result.getNumberOfPhases()];
    java.util.Arrays.fill(masses, Double.NaN);
    if (masses.length == 0) {
      return masses;
    }
    try {
      MercuryPhaseEquilibrium equilibrium = new MercuryPhaseEquilibrium(stream.getFluid());
      equilibrium.run();
      SystemInterface phases = equilibrium.getFluid();
      for (int p = 0; p < Math.min(masses.length, phases.getNumberOfPhases()); p++) {
        masses[p] = phases.getPhase(p).getMolarMass();
      }
    } catch (RuntimeException ex) {
      // the report already carries the failed status; the molar mass stays absent
    }
    return masses;
  }

  private static void print(String key, double value) {
    System.out.printf(Locale.ROOT, "%s=%s%n", key, Double.toString(value));
  }

  private static void print(String key, int value) {
    System.out.printf(Locale.ROOT, "%s=%d%n", key, value);
  }

  private static void print(String key, String value) {
    System.out.printf(Locale.ROOT, "%s=%s%n", key, value);
  }

  private static void print(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s=%b%n", key, value);
  }
}
