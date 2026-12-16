// The `DehydrationTemplate.create` topology, defaults and screening correlations at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar DehydrationTemplateProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar DehydrationTemplateProbe \
//       > captures/dehydration_template_probe.tsv
//
// The template builds classic SRK streams and wires a SimpleTEGAbsorber into a flash,
// regeneration and pump/cooler sequence. This probe records the built units, their stream
// endpoints and parameters, and the two static correlations.

import java.lang.reflect.Method;
import java.util.List;
import java.util.Locale;
import neqsim.process.design.ProcessBasis;
import neqsim.process.design.template.DehydrationTemplate;
import neqsim.process.equipment.ProcessEquipmentInterface;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

public class DehydrationTemplateProbe {
  private static void number(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value == null ? "" : value.replace('\n', ' '));
  }

  private static void refused(String key, Throwable error) {
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
        String.valueOf(error.getMessage()).replace('\n', ' '));
  }

  private static StreamInterface callStream(Object target, String method) {
    try {
      Method declared = target.getClass().getMethod(method);
      declared.setAccessible(true);
      return (StreamInterface) declared.invoke(target);
    } catch (Throwable error) {
      return null;
    }
  }

  private static Double callDouble(Object target, String method) {
    try {
      Method declared = target.getClass().getMethod(method);
      declared.setAccessible(true);
      Object value = declared.invoke(target);
      return value instanceof Number ? ((Number) value).doubleValue() : null;
    } catch (Throwable error) {
      return null;
    }
  }

  private static Double fieldDouble(Object target, String name) {
    for (Class<?> type = target.getClass(); type != null; type = type.getSuperclass()) {
      try {
        java.lang.reflect.Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        Object value = field.get(target);
        return value instanceof Number ? ((Number) value).doubleValue() : null;
      } catch (NoSuchFieldException error) {
        // continue
      } catch (Throwable error) {
        return null;
      }
    }
    return null;
  }

  private static void dumpStream(String prefix, StreamInterface stream) {
    if (stream == null) {
      text(prefix + ".present", "false");
      return;
    }
    text(prefix + ".present", "true");
    text(prefix + ".name", stream.getName());
    number(prefix + ".kg_per_hr", stream.getFlowRate("kg/hr"));
    number(prefix + ".mole_per_sec", stream.getFlowRate("mole/sec"));
    SystemInterface fluid = stream.getThermoSystem();
    number(prefix + ".temperature_K", fluid.getTemperature());
    number(prefix + ".pressure_bara", fluid.getPressure());
    number(prefix + ".total_moles", fluid.getTotalNumberOfMoles());
    number(prefix + ".component_count", fluid.getNumberOfComponents());
    for (int i = 0; i < fluid.getNumberOfComponents(); i++) {
      ComponentInterface component = fluid.getComponent(i);
      String cp = prefix + ".component." + i;
      text(cp + ".name", component.getName());
      number(cp + ".moles", component.getNumberOfmoles());
      number(cp + ".z", component.getz());
    }
  }

  private static void dumpUnit(String id, int index, ProcessEquipmentInterface unit) {
    String prefix = id + ".unit." + index;
    text(prefix + ".name", unit.getName());
    text(prefix + ".type", unit.getClass().getSimpleName());
    if (unit instanceof StreamInterface) {
      dumpStream(prefix + ".stream", (StreamInterface) unit);
    }
    String[] streamGetters = {"getGasInStream", "getSolventInStream", "getGasOutStream",
        "getSolventOutStream", "getLiquidOutStream", "getOutletStream", "getInletStream",
        "getOutletStream", "getFeedStream", "getVapourOutStream", "getVaporOutStream"};
    for (String getter : streamGetters) {
      StreamInterface stream = callStream(unit, getter);
      if (stream != null) {
        dumpStream(prefix + "." + getter, stream);
      }
    }
    for (String getter : new String[] {"getNumberOfStages", "getNumberOfTheoreticalStages",
        "getStageEfficiency", "getScale", "getPressure", "getTemperature"}) {
      Double value = callDouble(unit, getter);
      if (value != null) {
        number(prefix + "." + getter, value);
      }
    }
    for (String field : new String[] {"outletPressure", "pressure", "temperatureOut",
        "specifiedOutletTemperature", "internalDiameter", "numberOfStages",
        "numberOfTheoreticalStages", "stageEfficiency", "NTU", "HTU"}) {
      Double value = fieldDouble(unit, field);
      if (value != null) {
        number(prefix + ".field." + field, value);
      }
    }
  }

  private static void scenario(String id, ProcessBasis basis) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      ProcessSystem process = new DehydrationTemplate().create(basis);
      List<ProcessEquipmentInterface> units = process.getUnitOperations();
      number(id + ".unit_count", units.size());
      for (int i = 0; i < units.size(); i++) {
        dumpUnit(id, i, units.get(i));
      }
    } catch (Throwable error) {
      refused(id + ".create", error);
    }
    System.out.println();
  }

  private static SystemSrkEos feed() {
    SystemSrkEos fluid = new SystemSrkEos(303.15, 70.0);
    fluid.addComponent("methane", 0.90);
    fluid.addComponent("ethane", 0.05);
    fluid.addComponent("propane", 0.02);
    fluid.addComponent("CO2", 0.01);
    fluid.addComponent("nitrogen", 0.01);
    fluid.addComponent("water", 0.01);
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static ProcessBasis basis(double pressure, double temperature, double flowRate) {
    ProcessBasis basis = new ProcessBasis();
    basis.setFeedFluid(feed());
    basis.setFeedPressure(pressure);
    basis.setFeedTemperature(temperature);
    basis.setFeedFlowRate(flowRate);
    return basis;
  }

  public static void main(String[] args) {
    number("calculate_teg_rate_10_7_1", DehydrationTemplate.calculateTEGRate(10.0, 7.0, 1.0));
    number("calculate_teg_rate_100_50_5", DehydrationTemplate.calculateTEGRate(100.0, 50.0, 5.0));
    number("calculate_teg_rate_0_0_0", DehydrationTemplate.calculateTEGRate(0.0, 0.0, 0.0));
    number("estimate_equilibrium_water_099_30_70",
        DehydrationTemplate.estimateEquilibriumWater(0.99, 30.0, 70.0));
    number("estimate_equilibrium_water_098_45_70",
        DehydrationTemplate.estimateEquilibriumWater(0.98, 45.0, 70.0));
    number("estimate_equilibrium_water_0995_30_100",
        DehydrationTemplate.estimateEquilibriumWater(0.995, 30.0, 100.0));
    number("estimate_equilibrium_water_1_30_70",
        DehydrationTemplate.estimateEquilibriumWater(1.0, 30.0, 70.0));
    System.out.println();

    scenario("explicit", basis(70.0, 303.15, 10000.0));

    ProcessBasis defaults = new ProcessBasis();
    defaults.setFeedFluid(feed());
    scenario("defaults", defaults);

    ProcessBasis custom = basis(50.0, 300.0, 5000.0);
    custom.setParameter("numberOfStages", 6.0);
    custom.setParameter("reboilerTemperature", 210.0);
    custom.setParameter("leanGlycolTemperature", 40.0);
    custom.setParameter("tegCirculationRate", 2.5);
    scenario("custom", custom);
  }
}
