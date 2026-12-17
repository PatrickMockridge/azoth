// Power generation tables, for the gas-turbine catalog and CO2 tax schedule ids.
//
//     javac -proc:none -cp neqsim-d9957c3.jar PowerGenerationProbe.java
//     java -cp .:neqsim-d9957c3.jar PowerGenerationProbe > captures/powergeneration_probe.tsv
//
// `GasTurbineCatalog` loads `gas_turbine_catalog.csv` and selects a unit by model name
// or by demand; `GasTurbineSpec` exposes the catalog row. `CO2TaxSchedule` loads
// `co2_tax_norway.csv` and interpolates the total yearly cost. Every getter, every
// lookup form, each best-fit boundary, both refusals and every supported tax year
// are probed. Output is tab-separated.

import neqsim.process.equipment.powergeneration.gasturbine.CO2TaxSchedule;
import neqsim.process.equipment.powergeneration.gasturbine.GasTurbineCatalog;
import neqsim.process.equipment.powergeneration.gasturbine.GasTurbineSpec;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;

public class PowerGenerationProbe {
  static final String HEADER = "label\tkind\tinput\tdemand_w\tredundancy\tfallback\tstatus"
      + "\tmodel\ttype\trated_power_w\trated_power_mw\theat_rate_kj_per_kwh\tiso_efficiency"
      + "\texhaust_flow_kg_s\texhaust_temperature_k\tnox_ppm_dle\tmass_tonnes"
      + "\ttotal_nok_per_tonne\tdescription\terror_type\tmessage";

  public static void main(String[] args) {
    System.out.println(HEADER);
    emitEntries();
    emitLookups();
    emitBestFits();
    emitCo2();
  }

  static void emitEntries() {
    for (Map.Entry<String, GasTurbineSpec> entry : GasTurbineCatalog.all().entrySet()) {
      String label = "entry__" + slug(entry.getKey());
      specRow(label, "entry", entry.getKey(), "ok", entry.getValue(), "", "");
    }
    List<GasTurbineSpec> sorted = GasTurbineCatalog.sortedByPower();
    for (int i = 0; i < sorted.size(); i++) {
      GasTurbineSpec spec = sorted.get(i);
      specRow("order__" + String.format(Locale.ROOT, "%02d", i), "order", spec.getModel(), "ok", spec,
          "", "");
    }
  }

  static void emitLookups() {
    for (String model : GasTurbineCatalog.all().keySet()) {
      lookup("get__" + slug(model), model);
    }
    lookup("get_lowercase", "lm2500");
    lookup("get_spaces", "LM2500PLUS G4");
    lookup("get_hyphens", "lm2500plus-g4");
    lookup("get_trimmed", "  LM2500PLUS_G4  ");
    lookup("get_blank", "");
    lookup("get_whitespace", "   ");
    lookup("get_unknown", "NOT_A_TURBINE");
    lookup("get_null", null);
  }

  static void lookup(String label, String model) {
    String input = model == null ? "<null>" : model;
    try {
      GasTurbineSpec spec = GasTurbineCatalog.get(model);
      specRow(label, "lookup", input, "ok", spec, "", "");
    } catch (RuntimeException ex) {
      emptyRow(label, "lookup", input, "", "", "", "refused", ex, "");
    }
  }

  static void emitBestFits() {
    List<Double> powers = new ArrayList<Double>();
    for (GasTurbineSpec spec : GasTurbineCatalog.sortedByPower()) {
      powers.add(spec.getRatedPowerW());
      double p = spec.getRatedPowerW();
      bestFit("fit_2arg_exact__" + slug(spec.getModel()), p, 1.0, null);
      bestFit("fit_2arg_below__" + slug(spec.getModel()), p - 1.0, 1.0, null);
      bestFit("fit_2arg_above__" + slug(spec.getModel()), p + 1.0, 1.0, null);
      bestFit("fit_2arg_half_times_two__" + slug(spec.getModel()), p / 2.0, 2.0, null);
      bestFit("fit_3arg_exact__" + slug(spec.getModel()), p, 1.0, Boolean.FALSE);
      bestFit("fit_3arg_below__" + slug(spec.getModel()), p - 1.0, 1.0, Boolean.FALSE);
      bestFit("fit_3arg_above__" + slug(spec.getModel()), p + 1.0, 1.0, Boolean.FALSE);
    }
    double max = powers.get(powers.size() - 1);
    double min = powers.get(0);
    bestFit("fit_below_min", min / 2.0, 1.0, null);
    bestFit("fit_below_min_fallback_false", min / 2.0, 1.0, Boolean.FALSE);
    bestFit("fit_below_min_fallback_true", min / 2.0, 1.0, Boolean.TRUE);
    bestFit("fit_above_max", max + 1.0, 1.0, null);
    bestFit("fit_above_max_fallback_false", max + 1.0, 1.0, Boolean.FALSE);
    bestFit("fit_above_max_fallback_true", max + 1.0, 1.0, Boolean.TRUE);
    bestFit("fit_zero_demand", 0.0, 1.0, null);
    bestFit("fit_negative_demand", -1.0, 1.0, null);
    bestFit("fit_zero_demand_fallback_true", 0.0, 1.0, Boolean.TRUE);
    bestFit("fit_negative_demand_fallback_true", -1.0, 1.0, Boolean.TRUE);
    bestFit("fit_zero_redundancy", max, 0.0, null);
    bestFit("fit_negative_redundancy", max, -1.0, null);
    bestFit("fit_zero_redundancy_fallback_true", max, 0.0, Boolean.TRUE);
    bestFit("fit_nan_demand", Double.NaN, 1.0, null);
    bestFit("fit_nan_demand_fallback_true", Double.NaN, 1.0, Boolean.TRUE);
    bestFit("fit_infinite_demand", Double.POSITIVE_INFINITY, 1.0, null);
    bestFit("fit_infinite_demand_fallback_true", Double.POSITIVE_INFINITY, 1.0, Boolean.TRUE);
  }

  static void bestFit(String label, double demand, double redundancy, Boolean fallback) {
    GasTurbineSpec spec;
    try {
      if (fallback == null) {
        spec = GasTurbineCatalog.findBestFit(demand, redundancy);
      } else {
        spec = GasTurbineCatalog.findBestFit(demand, redundancy, fallback.booleanValue());
      }
    } catch (RuntimeException ex) {
      emptyRow(label, "best_fit", "", Double.toString(demand), Double.toString(redundancy),
          fallback == null ? "" : fallback.toString(), "refused", ex, "");
      return;
    }
    String fallbackText = fallback == null ? "" : fallback.toString();
    if (spec == null) {
      emptyRow(label, "best_fit", "", Double.toString(demand), Double.toString(redundancy),
          fallbackText, "none", null, "");
    } else {
      specRow(label, "best_fit", "", "ok", spec, Double.toString(demand), Double.toString(redundancy),
          fallbackText, null);
    }
  }

  static void emitCo2() {
    CO2TaxSchedule schedule = CO2TaxSchedule.loadDefault();
    for (Map.Entry<Integer, Double> entry : schedule.asMap().entrySet()) {
      System.out.println(join(entry.getKey().toString(), "co2_map", Integer.toString(entry.getKey()),
          "", "", "", "ok", "", "", "", "", "", "", "", "", "", "",
          Double.toString(entry.getValue()), "", "", ""));
    }
    for (int year = 2017; year <= 2043; year++) {
      co2Row("tax__" + year, schedule, year);
    }
    TreeMap<Integer, Double> custom = new TreeMap<Integer, Double>();
    custom.put(2000, 1.0);
    custom.put(2002, 3.0);
    CO2TaxSchedule customSchedule = new CO2TaxSchedule(custom);
    co2Row("custom__1999", customSchedule, 1999);
    co2Row("custom__2000", customSchedule, 2000);
    co2Row("custom__2001", customSchedule, 2001);
    co2Row("custom__2002", customSchedule, 2002);
    co2Row("custom__2003", customSchedule, 2003);
    CO2TaxSchedule empty = new CO2TaxSchedule(new TreeMap<Integer, Double>());
    co2Row("empty__2000", empty, 2000);
  }

  static void co2Row(String label, CO2TaxSchedule schedule, int year) {
    double total;
    try {
      total = schedule.getTotalNOKPerTonne(year);
    } catch (RuntimeException ex) {
      emptyRow(label, "co2", Integer.toString(year), "", "", "", "refused", ex, "");
      return;
    }
    System.out.println(join(label, "co2", Integer.toString(year), "", "", "", "ok",
        "", "", "", "", "", "", "", "", "", "", Double.toString(total), "", "", ""));
  }

  static void specRow(String label, String kind, String input, String status, GasTurbineSpec spec,
      String demand, String redundancy) {
    specRow(label, kind, input, status, spec, demand, redundancy, "", null);
  }

  static void specRow(String label, String kind, String input, String status, GasTurbineSpec spec,
      String demand, String redundancy, String fallback, RuntimeException error) {
    System.out.println(join(label, kind, input, demand, redundancy, fallback, status,
        spec.getModel(), spec.getType().name(), Double.toString(spec.getRatedPowerW()),
        Double.toString(spec.getRatedPowerMW()), Double.toString(spec.getHeatRateKJPerKWh()),
        Double.toString(spec.getIsoEfficiency()), Double.toString(spec.getExhaustFlowKgPerS()),
        Double.toString(spec.getExhaustTemperatureK()), Double.toString(spec.getNoxPpmDLE()),
        Double.toString(spec.getMassTonnes()), "", spec.getDescription(),
        error == null ? "" : error.getClass().getName(),
        error == null ? "" : clean(error.getMessage())));
  }

  static void emptyRow(String label, String kind, String input, String demand, String redundancy,
      String fallback, String status, RuntimeException error, String message) {
    System.out.println(join(label, kind, input, demand, redundancy, fallback, status,
        "", "", "", "", "", "", "", "", "", "", "", "",
        error == null ? "" : error.getClass().getName(),
        error == null ? clean(message) : clean(error.getMessage())));
  }

  static String join(String... fields) {
    StringBuilder out = new StringBuilder();
    for (int i = 0; i < fields.length; i++) {
      if (i > 0) {
        out.append('\t');
      }
      out.append(fields[i] == null ? "" : fields[i]);
    }
    return out.toString();
  }

  static String clean(String text) {
    return String.valueOf(text).replace('\t', ' ').replace('\n', ' ').replace('\r', ' ');
  }

  static String slug(String text) {
    return text.toLowerCase(Locale.ROOT).replace(' ', '_').replace('-', '_');
  }
}
