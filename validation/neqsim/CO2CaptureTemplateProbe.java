// `CO2CaptureTemplate` at pin 588eeac: the amine table, parsing, applicability,
// circulation estimate, specific reboiler duty, amine loss and the create() structure.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CO2CaptureTemplateProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CO2CaptureTemplateProbe \
//       > captures/co2_capture_template_probe.tsv
//
// The static helpers are public; `parseAmineType` and `estimateAmineCirculationRate` are
// private and are reached by reflection as the class boundary.

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.List;
import java.util.Locale;
import neqsim.process.design.ProcessBasis;
import neqsim.process.design.template.CO2CaptureTemplate;
import neqsim.process.design.template.CO2CaptureTemplate.AmineType;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

public final class CO2CaptureTemplateProbe {
  private static final double C = 273.15;

  private CO2CaptureTemplateProbe() {}

  private interface Call {
    double evaluate() throws Exception;
  }

  private static void section(String name) {
    System.out.printf(Locale.ROOT, "=== section=%s%n", name);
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
    System.out.printf(Locale.ROOT, "%s\t%s%n", key,
        String.valueOf(value).replace('\n', ' '));
  }

  private static void refuse(String key, Throwable error) {
    Throwable cause = error instanceof InvocationTargetException
        ? ((InvocationTargetException) error).getTargetException()
        : error;
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key,
        cause.getClass().getName(),
        String.valueOf(cause.getMessage()).replace('\n', ' '));
  }

  private static SystemInterface fluid(String[] names, double[] z) {
    SystemInterface fluid = new SystemSrkEos(313.15, 1.1);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static double circulation(CO2CaptureTemplate template,
      SystemInterface feed, double gasFlowKgPerHr, double concentration,
      double target) throws Exception {
    Method method = CO2CaptureTemplate.class.getDeclaredMethod(
        "estimateAmineCirculationRate", SystemInterface.class, double.class,
        double.class, double.class);
    method.setAccessible(true);
    try {
      return (double) method.invoke(template, feed, gasFlowKgPerHr, concentration, target);
    } catch (InvocationTargetException error) {
      Throwable cause = error.getTargetException();
      if (cause instanceof Exception) {
        throw (Exception) cause;
      }
      throw error;
    }
  }

  private static AmineType parse(String value) throws Exception {
    Method method = CO2CaptureTemplate.class.getDeclaredMethod("parseAmineType", String.class);
    method.setAccessible(true);
    return (AmineType) method.invoke(new CO2CaptureTemplate(), value);
  }

  private static void enumTable() {
    section("enum");
    for (AmineType type : AmineType.values()) {
      String key = type.name().toLowerCase(Locale.ROOT);
      text("enum." + key + ".name", type.getAmineName());
      row("enum." + key + ".typical_concentration", type.getTypicalConcentration());
      row("enum." + key + ".reboiler_temp_c", type.getReboilerTemp());
      row("enum." + key + ".reboiler_temp_k", type.getReboilerTemp() + C);
      row("enum." + key + ".max_rich_loading", type.getMaxRichLoading());
    }
  }

  private static void parsing() {
    section("parse");
    String[] values = {null, "", "  mdea  ", "MEA", "dea", "MDEA+PZ", "mdea+pz",
        "unknown", "MDEA-PZ"};
    for (int i = 0; i < values.length; i++) {
      String value = values[i];
      String key = "parse." + i + "." + (value == null ? "null" : value.trim().isEmpty()
          ? "blank" : value.replace(" ", "_").replace("+", "p"));
      try {
        text(key + ".input", value == null ? "<null>" : value);
        text(key + ".result", parse(value).name());
      } catch (Throwable error) {
        refuse(key, error);
      }
    }
  }

  private static void applicability() {
    section("applicable");
    CO2CaptureTemplate template = new CO2CaptureTemplate();
    flag("applicable.null", template.isApplicable(null));
    flag("applicable.no_co2", template.isApplicable(fluid(
        new String[] {"nitrogen", "oxygen"}, new double[] {0.8, 0.2})));
    flag("applicable.co2", template.isApplicable(fluid(
        new String[] {"nitrogen", "co2"}, new double[] {0.8, 0.2})));
    flag("applicable.co2_upper", template.isApplicable(fluid(
        new String[] {"nitrogen", "CO2"}, new double[] {0.8, 0.2})));
    flag("applicable.carbon_dioxide", template.isApplicable(fluid(
        new String[] {"nitrogen", "carbon dioxide"}, new double[] {0.8, 0.2})));
    flag("applicable.carbon_dioxide_mixed", template.isApplicable(fluid(
        new String[] {"nitrogen", "Carbon Dioxide"}, new double[] {0.8, 0.2})));
  }

  private static void circulation() throws Exception {
    section("circulation");
    SystemInterface noCo2 = fluid(new String[] {"nitrogen", "oxygen"}, new double[] {0.8, 0.2});
    SystemInterface co2 = fluid(new String[] {"nitrogen", "co2", "water"},
        new double[] {0.75, 0.20, 0.05});
    SystemInterface carbonDioxide = fluid(new String[] {"nitrogen", "carbon dioxide"},
        new double[] {0.75, 0.25});
    for (AmineType type : AmineType.values()) {
      String key = type.name().toLowerCase(Locale.ROOT);
      CO2CaptureTemplate template = new CO2CaptureTemplate(type);
      row("circulation." + key + ".no_co2", () -> circulation(
          template, noCo2, 100000.0, type.getTypicalConcentration(), 0.90));
      row("circulation." + key + ".co2", () -> circulation(
          template, co2, 100000.0, type.getTypicalConcentration(), 0.90));
    }
    CO2CaptureTemplate mdea = new CO2CaptureTemplate(AmineType.MDEA);
    row("circulation.carbon_dioxide", () -> circulation(
        mdea, carbonDioxide, 100000.0, 0.45, 0.90));
    row("circulation.target_half", () -> circulation(
        mdea, co2, 100000.0, 0.45, 0.50));
    row("circulation.flow_double", () -> circulation(
        mdea, co2, 200000.0, 0.45, 0.90));
    row("circulation.concentration_double", () -> circulation(
        mdea, co2, 100000.0, 0.90, 0.90));
    row("circulation.negative_flow", () -> circulation(
        mdea, co2, -100000.0, 0.45, 0.90));
    row("circulation.zero_concentration", () -> circulation(
        mdea, co2, 100000.0, 0.0, 0.90));
  }

  private static void duty() {
    section("duty");
    for (AmineType type : AmineType.values()) {
      String key = type.name().toLowerCase(Locale.ROOT);
      row("duty." + key + ".typical", () -> CO2CaptureTemplate
          .calculateSpecificReboilerDuty(type, 0.50, 0.20));
      row("duty." + key + ".normal_delta", () -> CO2CaptureTemplate
          .calculateSpecificReboilerDuty(type, type.getMaxRichLoading(), 0.20));
      row("duty." + key + ".small_delta", () -> CO2CaptureTemplate
          .calculateSpecificReboilerDuty(type, 0.25, 0.22));
      row("duty." + key + ".negative_delta", () -> CO2CaptureTemplate
          .calculateSpecificReboilerDuty(type, 0.18, 0.20));
    }
  }

  private static void loss() {
    section("loss");
    for (AmineType type : AmineType.values()) {
      String key = type.name().toLowerCase(Locale.ROOT);
      row("loss." + key + ".zero_flow", () -> CO2CaptureTemplate
          .estimateAmineLoss(type, 0.0));
      row("loss." + key + ".flow_100", () -> CO2CaptureTemplate
          .estimateAmineLoss(type, 100.0));
      row("loss." + key + ".flow_1000", () -> CO2CaptureTemplate
          .estimateAmineLoss(type, 1000.0));
    }
  }

  private static void create() {
    section("create");
    try {
      ProcessBasis basis = new ProcessBasis();
      basis.setFeedFluid(fluid(new String[] {"nitrogen", "CO2", "water"},
          new double[] {0.75, 0.15, 0.10}));
      basis.setFeedPressure(1.1);
      basis.setFeedTemperature(313.15);
      basis.setFeedFlowRate(100000.0);
      ProcessSystem process = new CO2CaptureTemplate().create(basis);
      row("create.unit_count", process.getUnitOperations().size());
      List<neqsim.process.equipment.ProcessEquipmentInterface> units =
          process.getUnitOperations();
      for (int i = 0; i < units.size(); i++) {
        text("create." + i + ".name", units.get(i).getName());
        text("create." + i + ".type", units.get(i).getClass().getSimpleName());
      }
    } catch (Throwable error) {
      refuse("create", error);
    }
    try {
      new CO2CaptureTemplate().create(null);
      text("create.null_basis", "OK");
    } catch (Throwable error) {
      refuse("create.null_basis", error);
    }
  }

  public static void main(String[] args) throws Exception {
    enumTable();
    parsing();
    applicability();
    circulation();
    duty();
    loss();
    create();
  }
}
