// The `CO2CaptureTemplate.create` topology and defaults at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CO2CaptureTemplateCreateProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CO2CaptureTemplateCreateProbe > captures/co2_capture_template_create_probe.tsv
//
// The probe records the built unit list, every stream endpoint a unit references, the
// stream states, and the parameter values `create` sets. Two scenarios cover the probe's
// custom basis and the class defaults.

import java.lang.reflect.Method;
import java.util.List;
import java.util.Locale;
import neqsim.process.design.ProcessBasis;
import neqsim.process.design.template.CO2CaptureTemplate;
import neqsim.process.equipment.ProcessEquipmentInterface;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.process.processmodel.ProcessSystem;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

public class CO2CaptureTemplateCreateProbe {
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
        // continue up the hierarchy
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
    number(prefix + ".molar_rate_mol_per_sec", stream.getFlowRate("mole/sec"));
    SystemInterface fluid = stream.getThermoSystem();
    number(prefix + ".temperature", fluid.getTemperature());
    number(prefix + ".pressure_bara", fluid.getPressure());
    number(prefix + ".total_moles", fluid.getTotalNumberOfMoles());
    int count = fluid.getNumberOfComponents();
    number(prefix + ".component_count", count);
    for (int i = 0; i < count; i++) {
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
    String[] streamGetters = {
        "getGasInStream", "getSolventInStream", "getGasOutStream", "getSolventOutStream",
        "getInletStream", "getOutletStream", "getFeedStream", "getLiquidOutStream",
        "getVapourOutStream", "getVaporOutStream", "getStream"
    };
    for (String getter : streamGetters) {
      StreamInterface stream = callStream(unit, getter);
      if (stream != null) {
        dumpStream(prefix + "." + getter, stream);
      }
    }
    for (String getter : new String[] {"getNumberOfStages", "getOutletPressure",
        "getOutletTemperature", "getSpecifiedOutletTemperature", "getIsentropicEfficiency",
        "getPressure", "getTemperature"}) {
      Double value = callDouble(unit, getter);
      if (value != null) {
        number(prefix + "." + getter, value);
      }
    }
    if (unit instanceof neqsim.process.equipment.pump.Pump) {
      Double pumpPressure = fieldDouble(unit, "pressure");
      if (pumpPressure != null) {
        number(prefix + ".declared.outlet_pressure_bara", pumpPressure);
      }
    }
    if (unit instanceof neqsim.process.equipment.heatexchanger.Heater) {
      Double heaterTemperature = fieldDouble(unit, "temperatureOut");
      if (heaterTemperature != null) {
        number(prefix + ".declared.outlet_temperature", heaterTemperature);
      }
    }
  }

  private static void scenario(String id, ProcessBasis basis) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      ProcessSystem process = new CO2CaptureTemplate().create(basis);
      List<ProcessEquipmentInterface> units = process.getUnitOperations();
      number(id + ".unit_count", units.size());
      for (int i = 0; i < units.size(); i++) {
        dumpUnit(id, i, units.get(i));
      }
      for (int i = 0; i < units.size(); i++) {
        ProcessEquipmentInterface unit = units.get(i);
        // The streams reached through the specific accessors above are all the endpoints the
        // class wires; identity is visible through names and the repeated stream records.
        if (i == 2) {
          StreamInterface gasIn = callStream(unit, "getGasInStream");
          StreamInterface solventIn = callStream(unit, "getSolventInStream");
          StreamInterface gasOut = callStream(unit, "getGasOutStream");
          StreamInterface solventOut = callStream(unit, "getSolventOutStream");
          text(id + ".absorber.same_gas_in", String.valueOf(gasIn == units.get(0)));
          text(id + ".absorber.same_solvent_in", String.valueOf(solventIn == units.get(1)));
          if (gasOut != null) {
            text(id + ".absorber.gas_out_name", gasOut.getName());
          }
          if (solventOut != null) {
            text(id + ".absorber.solvent_out_name", solventOut.getName());
          }
          if (i + 1 < units.size()) {
            StreamInterface valveIn = callStream(units.get(i + 1), "getInletStream");
            text(id + ".absorber.same_solvent_out_to_valve",
                String.valueOf(solventOut == valveIn));
          }
        }
      }
    } catch (Throwable error) {
      refused(id + ".create", error);
    }
    System.out.println();
  }

  private static SystemSrkEos feed() {
    SystemSrkEos fluid = new SystemSrkEos(313.15, 1.1);
    fluid.addComponent("nitrogen", 0.75);
    fluid.addComponent("CO2", 0.15);
    fluid.addComponent("water", 0.10);
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  public static void main(String[] args) {
    ProcessBasis explicit = new ProcessBasis();
    explicit.setFeedFluid(feed());
    explicit.setFeedPressure(1.1);
    explicit.setFeedTemperature(313.15);
    explicit.setFeedFlowRate(100000.0);
    scenario("explicit_defaults", explicit);

    ProcessBasis fallback = new ProcessBasis();
    fallback.setFeedFluid(feed());
    scenario("default_fallbacks", fallback);

    ProcessBasis custom = new ProcessBasis();
    custom.setFeedFluid(feed());
    custom.setFeedPressure(2.0);
    custom.setFeedTemperature(300.0);
    custom.setFeedFlowRate(50000.0);
    custom.setParameterString("amineType", "MEA");
    custom.setParameter("amineConcentration", 0.30);
    custom.setParameter("reboilerTemperature", 130.0);
    custom.setParameter("leanAmineTemperature", 50.0);
    custom.setParameter("co2RemovalTarget", 0.80);
    custom.setParameter("absorberStages", 12.0);
    custom.setParameter("regeneratorStages", 7.0);
    scenario("custom_basis", custom);
  }
}
