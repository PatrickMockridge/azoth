// `AmineBufferedPH` and the `BufferAmine`/result classes at pin 588eeac: helper values,
// the temperature correction, the zero-margin bisection and the alkaline reserve.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineBufferedPHProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineBufferedPHProbe > captures/amine_buffered_ph_probe.tsv
//
// Temperatures are recorded in the class's Celsius and in kelvin beside it; the acid load
// and molar mass are recorded in the class's mg/L and g/mol. A call that throws is
// REFUSED with its class and message, never dropped.

import java.util.List;
import java.util.Locale;
import neqsim.process.corrosion.AlkalineMarginVerdict;
import neqsim.process.corrosion.AlkalineReserveResult;
import neqsim.process.corrosion.AmineBufferedPH;
import neqsim.process.corrosion.AmineBufferedPHResult;
import neqsim.process.corrosion.BufferAmine;

public final class AmineBufferedPHProbe {

  private AmineBufferedPHProbe() {}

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

  private static void dumpWarnings(List<String> warnings) {
    row("warnings.count", warnings.size());
    for (int i = 0; i < warnings.size(); i++) {
      text("warnings." + i, warnings.get(i));
    }
  }

  private static void dumpPHResult(String id, AmineBufferedPH calc, BufferAmine amine,
      double measuredPH, double measurementC, double operatingC, Double glycol) {
    section("scenario", id);
    text("input.amine", amine.name());
    row("input.measured_ph", measuredPH);
    row("input.measurement_temperature_c", measurementC);
    row("input.measurement_temperature_k", measurementC + 273.15);
    row("input.operating_temperature_c", operatingC);
    row("input.operating_temperature_k", operatingC + 273.15);
    row("input.glycol_mass_fraction", glycol == null ? 0.0 : glycol);
    AmineBufferedPHResult r = calc.calculate();
    text("result.amine", r.getAmine().name());
    row("result.measured_ph", r.getMeasuredPH());
    row("result.measurement_temperature_c", r.getMeasurementTemperatureC());
    row("result.operating_temperature_c", r.getOperatingTemperatureC());
    row("result.pka_at_measurement", r.getPKaAtMeasurement());
    row("result.pka_at_operating", r.getPKaAtOperating());
    row("result.ph_shift", r.getPHShift());
    row("result.operating_ph", r.getOperatingPH());
    row("result.neutral_ph_at_measurement", r.getNeutralPHAtMeasurement());
    row("result.neutral_ph_at_operating", r.getNeutralPHAtOperating());
    row("result.margin_at_measurement", r.getMarginAtMeasurement());
    row("result.margin_at_operating", r.getMarginAtOperating());
    row("result.margin_loss", r.getMarginLoss());
    text("result.verdict", r.getVerdict().name());
    dumpWarnings(r.getWarnings());
  }

  private static AmineBufferedPH phCalculator(BufferAmine amine, double measuredPH,
      double measurementC, double operatingC) {
    AmineBufferedPH calc = new AmineBufferedPH();
    if (amine != null) {
      calc.setAmine(amine);
    }
    calc.setMeasuredPH(measuredPH, measurementC);
    calc.setOperatingTemperature(operatingC);
    return calc;
  }

  private static void phScenario(String id, BufferAmine amine, double measuredPH,
      double measurementC, double operatingC, Double glycol) {
    AmineBufferedPH calc = phCalculator(amine, measuredPH, measurementC, operatingC);
    if (glycol != null) {
      calc.setGlycolMassFraction(glycol);
    }
    dumpPHResult(id, calc, amine == null ? BufferAmine.DEA : amine, measuredPH, measurementC,
        operatingC, glycol);
  }

  private static void zeroMarginScenario(String id, BufferAmine amine, double measuredPH,
      double measurementC, double operatingC) {
    section("scenario", id);
    text("input.amine", amine.name());
    row("input.measured_ph", measuredPH);
    row("input.measurement_temperature_c", measurementC);
    row("input.measurement_temperature_k", measurementC + 273.15);
    row("input.operating_temperature_c", operatingC);
    row("input.operating_temperature_k", operatingC + 273.15);
    AmineBufferedPH calc = phCalculator(amine, measuredPH, measurementC, operatingC);
    row("result.measured_ph_at_zero_margin", calc::findMeasuredPHAtZeroMargin);
    AmineBufferedPHResult restored = calc.calculate();
    row("result.margin_at_operating_after_restore", restored.getMarginAtOperating());
    row("result.operating_ph_after_restore", restored.getOperatingPH());
  }

  private static void dumpReserve(String id, BufferAmine amine, double measuredPH,
      double measurementC, double operatingC, Double glycol, Double acidMgPerL,
      Double molarMassGPerMol) {
    section("scenario", id);
    text("input.amine", amine.name());
    row("input.measured_ph", measuredPH);
    row("input.measurement_temperature_c", measurementC);
    row("input.measurement_temperature_k", measurementC + 273.15);
    row("input.operating_temperature_c", operatingC);
    row("input.operating_temperature_k", operatingC + 273.15);
    row("input.glycol_mass_fraction", glycol == null ? 0.0 : glycol);
    if (acidMgPerL == null) {
      text("input.acid_load_mg_per_l", "absent");
    } else {
      row("input.acid_load_mg_per_l", acidMgPerL);
    }
    if (molarMassGPerMol == null) {
      text("input.acid_molar_mass_g_per_mol", "absent");
    } else {
      row("input.acid_molar_mass_g_per_mol", molarMassGPerMol);
    }
    AmineBufferedPH calc = phCalculator(amine, measuredPH, measurementC, operatingC);
    if (glycol != null) {
      calc.setGlycolMassFraction(glycol);
    }
    AlkalineReserveResult r;
    if (acidMgPerL == null && molarMassGPerMol == null) {
      r = calc.calculateAlkalineReserve();
    } else {
      r = calc.calculateAlkalineReserve(
          acidMgPerL == null ? Double.NaN : acidMgPerL,
          molarMassGPerMol == null ? Double.NaN : molarMassGPerMol);
    }
    text("result.amine", r.getAmine().name());
    row("result.measured_ph", r.getMeasuredPH());
    row("result.measurement_temperature_c", r.getMeasurementTemperatureC());
    row("result.operating_temperature_c", r.getOperatingTemperatureC());
    row("result.pka_at_measurement", r.getPKaAtMeasurement());
    row("result.measured_ph_at_zero_margin", r.getMeasuredPHAtZeroMargin());
    row("result.free_base_fraction_as_found", r.getFreeBaseFractionAsFound());
    row("result.free_base_fraction_at_zero_margin", r.getFreeBaseFractionAtZeroMargin());
    row("result.reserve_spent_fraction", r.getReserveSpentFraction());
    row("result.reserve_remaining_fraction", r.getReserveRemainingFraction());
    row("result.measured_acid_mg_per_l", r.getMeasuredAcidMgPerL());
    row("result.acid_molar_mass_g_per_mol", r.getAcidMolarMassGPerMol());
    row("result.remaining_acid_capacity_mg_per_l", r.getRemainingAcidCapacityMgPerL());
    row("result.remaining_acid_capacity_mmol_per_l", r.getRemainingAcidCapacityMmolPerL());
    row("result.derived_amine_inventory_mmol_per_l", r.getDerivedAmineInventoryMmolPerL());
    dumpWarnings(r.getWarnings());
  }

  private static void reserveScenario(String id, BufferAmine amine, double measuredPH,
      double measurementC, double operatingC, Double glycol, Double acidMgPerL,
      Double molarMassGPerMol) {
    dumpReserve(id, amine, measuredPH, measurementC, operatingC, glycol, acidMgPerL,
        molarMassGPerMol);
  }

  private static void helpers() {
    section("helpers", "buffer_amine");
    double[] temperatures = {273.15, 293.15, 298.15, 313.15, 373.15, 423.15, 473.15};
    for (BufferAmine amine : BufferAmine.values()) {
      for (double temperature : temperatures) {
        final double t = temperature;
        row("pka." + amine.name() + "." + temperature, () -> amine.getPKa(t));
      }
      text("full_name." + amine.name(), amine.getFullName());
      row("pka_refuse." + amine.name() + ".zero", () -> amine.getPKa(0.0));
      row("pka_refuse." + amine.name() + ".negative", () -> amine.getPKa(-1.0));
      row("pka_refuse." + amine.name() + ".nan", () -> amine.getPKa(Double.NaN));
    }

    section("helpers", "neutral_ph");
    double[] neutralTemperatures = {-100.0, 0.0, 20.0, 25.0, 100.0, 150.0, 170.0, 200.0, 300.0};
    for (double temperature : neutralTemperatures) {
      final double t = temperature;
      row("neutral_ph." + temperature, () -> AmineBufferedPH.neutralPH(t));
    }
    row("neutral_ph_refuse.absolute_zero", () -> AmineBufferedPH.neutralPH(-273.15));
    row("neutral_ph_refuse.below_absolute_zero", () -> AmineBufferedPH.neutralPH(-274.0));
    row("neutral_ph_refuse.nan", () -> AmineBufferedPH.neutralPH(Double.NaN));

    section("helpers", "classify");
    double[] margins = {2.4, 2.0, 1.9, 1.5, 1.4, 1.0, 0.9, 0.4, 0.0, -1.0};
    for (double margin : margins) {
      text("classify." + margin, AmineBufferedPH.classify(margin).name());
    }
    text("classify.nan", AmineBufferedPH.classify(Double.NaN).name());

    section("helpers", "free_base_fraction");
    double[][] pairs = {
        {9.0, 9.0}, {10.0, 9.0}, {8.0, 9.0}, {9.5, 9.0}, {8.7, 8.9159}, {14.0, 8.9159},
        {0.0, 8.9159},
    };
    for (double[] pair : pairs) {
      row("free_base_fraction." + pair[0] + "." + pair[1],
          () -> AmineBufferedPH.freeBaseFraction(pair[0], pair[1]));
    }
  }

  private static void refusals() {
    section("refusals", "ph_calculator");
    attempt("refuse.set_measured_ph.negative", () -> new AmineBufferedPH().setMeasuredPH(-0.1, 20.0));
    attempt("refuse.set_measured_ph.above_14", () -> new AmineBufferedPH().setMeasuredPH(14.1, 20.0));
    attempt("refuse.set_measured_ph.nan", () -> new AmineBufferedPH().setMeasuredPH(Double.NaN, 20.0));
    attempt("refuse.set_glycol.negative", () -> new AmineBufferedPH().setGlycolMassFraction(-0.1));
    attempt("refuse.set_glycol.above_one", () -> new AmineBufferedPH().setGlycolMassFraction(1.1));
    attempt("refuse.set_glycol.nan", () -> new AmineBufferedPH().setGlycolMassFraction(Double.NaN));
    attempt("refuse.set_amine.null", () -> new AmineBufferedPH().setAmine(null));
    attempt("refuse.calculate.no_measured_ph", () -> new AmineBufferedPH()
        .setOperatingTemperature(150.0).calculate());
    attempt("refuse.calculate.no_operating_temperature", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).calculate());
    attempt("refuse.calculate.measurement_at_absolute_zero", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, -273.15).setOperatingTemperature(150.0).calculate());
    attempt("refuse.calculate.measurement_below_absolute_zero", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, -274.0).setOperatingTemperature(150.0).calculate());
    attempt("refuse.calculate.measurement_nan", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, Double.NaN).setOperatingTemperature(150.0).calculate());
    attempt("refuse.calculate.operating_at_absolute_zero", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).setOperatingTemperature(-273.15).calculate());
    attempt("refuse.calculate.operating_below_absolute_zero", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).setOperatingTemperature(-274.0).calculate());
    attempt("refuse.calculate.operating_nan", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).setOperatingTemperature(Double.NaN).calculate());
    attempt("refuse.zero_margin.no_operating_temperature", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).findMeasuredPHAtZeroMargin());

    section("refusals", "alkaline_reserve");
    attempt("refuse.reserve.no_measured_ph", () -> new AmineBufferedPH()
        .setOperatingTemperature(150.0).calculateAlkalineReserve());
    attempt("refuse.reserve.no_operating_temperature", () -> new AmineBufferedPH()
        .setMeasuredPH(8.7, 20.0).calculateAlkalineReserve());
    attempt("refuse.reserve.acid_zero", () -> phCalculator(BufferAmine.DEA, 8.7, 20.0, 150.0)
        .calculateAlkalineReserve(0.0, 52.03));
    attempt("refuse.reserve.acid_negative", () -> phCalculator(BufferAmine.DEA, 8.7, 20.0, 150.0)
        .calculateAlkalineReserve(-1.0, 52.03));
    attempt("refuse.reserve.molar_mass_zero", () -> phCalculator(BufferAmine.DEA, 8.7, 20.0, 150.0)
        .calculateAlkalineReserve(310.0, 0.0));
    attempt("refuse.reserve.molar_mass_negative", () -> phCalculator(BufferAmine.DEA, 8.7, 20.0, 150.0)
        .calculateAlkalineReserve(310.0, -1.0));
  }

  public static void main(String[] args) {
    helpers();

    phScenario("dea_8p7_at20_to150", BufferAmine.DEA, 8.7, 20.0, 150.0, null);
    phScenario("default_amine_dea_8p7_at20_to150", null, 8.7, 20.0, 150.0, null);
    phScenario("mdea_8p7_at20_to150", BufferAmine.MDEA, 8.7, 20.0, 150.0, null);
    phScenario("dea_9p0_at20_to100", BufferAmine.DEA, 9.0, 20.0, 100.0, null);
    phScenario("dea_10p0_at20_to150", BufferAmine.DEA, 10.0, 20.0, 150.0, null);
    phScenario("dea_8p7_at20_to170_glycol45", BufferAmine.DEA, 8.7, 20.0, 170.0, 0.45);
    phScenario("dea_8p7_at25_to150_glycol005", BufferAmine.DEA, 8.7, 25.0, 150.0, 0.05);
    phScenario("dea_8p7_at25_to150_exact_limit", BufferAmine.DEA, 8.7, 25.0, 150.0, null);
    phScenario("dea_ph0_at20_to150", BufferAmine.DEA, 0.0, 20.0, 150.0, null);
    phScenario("dea_ph14_at20_to150", BufferAmine.DEA, 14.0, 20.0, 150.0, null);
    phScenario("mdea_8p7_at20_to250_extrapolated", BufferAmine.MDEA, 8.7, 20.0, 250.0, null);

    zeroMarginScenario("zero_margin_dea_20_to150", BufferAmine.DEA, 8.7, 20.0, 150.0);
    zeroMarginScenario("zero_margin_mdea_20_to150", BufferAmine.MDEA, 8.7, 20.0, 150.0);
    zeroMarginScenario("zero_margin_dea_20_to100", BufferAmine.DEA, 8.7, 20.0, 100.0);

    section("scenario", "zero_margin_no_measured_ph");
    AmineBufferedPH noPH = new AmineBufferedPH();
    noPH.setOperatingTemperature(150.0);
    row("result.measured_ph_at_zero_margin", noPH::findMeasuredPHAtZeroMargin);

    reserveScenario("dea_ref_acid310_M52p03", BufferAmine.DEA, 8.7, 20.0, 150.0, null,
        310.0, 52.03);
    reserveScenario("dea_ref_no_acid", BufferAmine.DEA, 8.7, 20.0, 150.0, null, null, null);
    reserveScenario("dea_ref_acid_only", BufferAmine.DEA, 8.7, 20.0, 150.0, null, 310.0, null);
    reserveScenario("dea_ref_molar_mass_only", BufferAmine.DEA, 8.7, 20.0, 150.0, null, null,
        52.03);
    reserveScenario("mdea_8p52_at25_to150_acid200_M60", BufferAmine.MDEA, 8.52, 25.0, 150.0,
        null, 200.0, 60.0);
    reserveScenario("dea_highph9p5_acid310_M52p03", BufferAmine.DEA, 9.5, 20.0, 150.0, null,
        310.0, 52.03);
    reserveScenario("dea_lowph6p5_acid310_M52p03", BufferAmine.DEA, 6.5, 20.0, 150.0, null,
        310.0, 52.03);
    reserveScenario("dea_ph14_acid310_M52p03", BufferAmine.DEA, 14.0, 20.0, 150.0, null,
        310.0, 52.03);
    reserveScenario("dea_8p7_at20_to170_glycol45_acid310_M52p03", BufferAmine.DEA, 8.7, 20.0,
        170.0, 0.45, 310.0, 52.03);

    refusals();
  }
}
