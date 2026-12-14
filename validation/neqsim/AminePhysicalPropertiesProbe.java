// `AminePhysicalProperties`: the four model classes its constructor assigns, every input
// those models read, and every value they answer at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AminePhysicalPropertiesProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AminePhysicalPropertiesProbe > captures/amine_physical_properties_probe.tsv
//
// The fluid is the SRK amine state the transport row already probes: forced to a single
// AQUEOUS phase and given `PhysicalPropertyModel.AMINE`, so the phase carries the class
// itself. The probe prints the state, the installed model classes, every component field
// the models read, the direct calculator outputs, and the diffusivity matrix and effective
// vector after the first and second `calcDiffusionCoefficients` calls - the class is
// call-order dependent there and both states are recorded. A call that throws is REFUSED
// with its class and message, never dropped.
//
// The last block is evidence: the class's own carrier, `AmineSystem.createSystem()`, an
// electrolyte-CPA system that installs the same physical-property model.

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.physicalproperties.system.PhysicalProperties;
import neqsim.physicalproperties.system.PhysicalPropertyModel;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.amines.AmineSystem;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class AminePhysicalPropertiesProbe {

  private AminePhysicalPropertiesProbe() {}

  private interface Call {
    double evaluate() throws Exception;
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

  private static void row(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void row(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void refuse(String key, Throwable error) {
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
        String.valueOf(error.getMessage()).replace('\n', ' '));
  }

  private static void matrix(String prefix, double[][] values) {
    for (int i = 0; i < values.length; i++) {
      for (int j = 0; j < values[i].length; j++) {
        row(prefix + "." + i + "." + j, values[i][j]);
      }
    }
  }

  private static SystemInterface srk(double temperature, double pressure, String[] names,
      double[] moles) {
    SystemInterface fluid = new SystemSrkEos(temperature, pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], moles[i]);
    }
    fluid.setMixingRule("classic");
    new ThermodynamicOperations(fluid).TPflash();
    fluid.initProperties();
    fluid.initPhysicalProperties();
    return fluid;
  }

  private static void forcePhase(SystemInterface fluid, PhaseType type) {
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, type);
    fluid.init(3);
    fluid.initProperties();
    fluid.initPhysicalProperties();
  }

  private static SystemInterface amineFluid(String[] names, double[] moles, double temperature,
      double pressure) {
    SystemInterface fluid = srk(temperature, pressure, names, moles);
    forcePhase(fluid, PhaseType.AQUEOUS);
    fluid.resetPhysicalProperties();
    fluid.setPhysicalPropertyModel(PhysicalPropertyModel.AMINE);
    fluid.initPhysicalProperties();
    return fluid;
  }

  private static void dumpState(String label, PhaseInterface phase) {
    row("temperature_K", phase.getTemperature());
    row("pressure_bar", phase.getPressure());
    row("phase_class", phase.getClass().getSimpleName());
    row("phase_type", phase.getType().toString());
    row("number_of_components", phase.getNumberOfComponents());
    row("phase_density_kg_per_m3", phase.getDensity());
    row("molar_volume_internal", phase.getMolarVolume());
    row("molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
    row("molar_mass_kg_per_mol", phase.getMolarMass());
    row("use_volume_correction", phase.useVolumeCorrection());
    for (int c = 0; c < phase.getNumberOfComponents(); c++) {
      ComponentInterface component = phase.getComponent(c);
      String prefix = "comp." + c + ".";
      row(prefix + "name", component.getName());
      row(prefix + "x", component.getx());
      row(prefix + "mass_fraction", phase.getWtFrac(c));
      row(prefix + "tc_K", component.getTC());
      row(prefix + "pc_bar", component.getPC());
      row(prefix + "molar_mass_kg_per_mol", component.getMolarMass());
      row(prefix + "omega", component.getAcentricFactor());
      row(prefix + "normal_liquid_density", component.getNormalLiquidDensity());
      row(prefix + "critical_volume", component.getCriticalVolume());
      row(prefix + "liquid_conductivity.0", component.getLiquidConductivityParameter(0));
      row(prefix + "liquid_conductivity.1", component.getLiquidConductivityParameter(1));
      row(prefix + "liquid_conductivity.2", component.getLiquidConductivityParameter(2));
      row(prefix + "volume_correction", component.getVolumeCorrection());
      row(prefix + "volume_correction_t", component.getVolumeCorrectionT());
      row(prefix + "racket_z", component.getRacketZ());
    }
  }

  private static void amineBreakdown(PhaseInterface phase, PhysicalProperties properties) {
    try {
      Method detect = properties.viscosityCalc.getClass().getDeclaredMethod("detectAmineType");
      detect.setAccessible(true);
      row("detected_amine_type", String.valueOf(detect.invoke(properties.viscosityCalc)));
    } catch (Throwable error) {
      refuse("detected_amine_type", error);
    }
  }

  private static void scenario(String label, String[] names, double[] moles, double temperature,
      double pressure) {
    System.out.println("=== scenario=" + label);
    SystemInterface fluid = amineFluid(names, moles, temperature, pressure);
    PhaseInterface phase = fluid.getPhase(0);
    dumpState(label, phase);
    try {
      PhysicalProperties properties = phase.getPhysicalProperties();
      row("properties_class", properties.getClass().getSimpleName());
      row("viscosity_model_class", properties.viscosityCalc.getClass().getSimpleName());
      row("conductivity_model_class", properties.conductivityCalc.getClass().getSimpleName());
      row("diffusivity_model_class", properties.diffusivityCalc.getClass().getSimpleName());
      row("density_model_class", properties.densityCalc.getClass().getSimpleName());
      row("stored_viscosity", properties.getViscosity());
      row("stored_conductivity", properties.getConductivity());
      row("stored_density", properties.getDensity());
      row("kinematic_viscosity_stored", properties.getKinematicViscosity());
      for (int c = 0; c < phase.getNumberOfComponents(); c++) {
        row("stored_d_effective." + c, properties.getEffectiveDiffusionCoefficient(c));
      }
      amineBreakdown(phase, properties);

      // A fresh object run through the class's own `init`, to record the post-init state
      // and the matrix the first call wrote; the repeated call records the order effect.
      PhysicalProperties fresh = new neqsim.physicalproperties.system.liquidphysicalproperties.AminePhysicalProperties(
          phase, 0, 0);
      fresh.setMixingRule(properties.getMixingRule());
      fresh.init(phase);
      row("fresh_viscosity", fresh.getViscosity());
      row("fresh_conductivity", fresh.getConductivity());
      row("fresh_density", fresh.getDensity());
      row("fresh_kinematic_viscosity", fresh.getKinematicViscosity());
      for (int c = 0; c < phase.getNumberOfComponents(); c++) {
        row("init_d_effective." + c, fresh.getEffectiveDiffusionCoefficient(c));
      }
      matrix("diffusion_matrix", fresh.diffusivityCalc.calcDiffusionCoefficients(0, 0));
      for (int c = 0; c < phase.getNumberOfComponents(); c++) {
        row("repeat_d_effective." + c, fresh.getEffectiveDiffusionCoefficient(c));
      }
    } catch (Throwable error) {
      refuse(label + ".properties", error);
    }
    System.out.println();
  }

  private static void cpaSystem(String label, AmineSystem.AmineType type, double concentration,
      double loading) {
    System.out.println("=== cpa_system=" + label);
    try {
      AmineSystem amine = new AmineSystem(type, 313.15, 1.01325);
      amine.setAmineConcentration(concentration);
      amine.setCO2Loading(loading);
      SystemInterface fluid = amine.createSystem();
      new ThermodynamicOperations(fluid).TPflash();
      fluid.initProperties();
      fluid.initPhysicalProperties();
      row("number_of_phases", fluid.getNumberOfPhases());
      for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
        PhaseInterface phase = fluid.getPhase(p);
        String prefix = "phase" + p + ".";
        row(prefix + "phase_type", phase.getType().toString());
        row(prefix + "number_of_components", phase.getNumberOfComponents());
        row(prefix + "temperature_K", phase.getTemperature());
        row(prefix + "pressure_bar", phase.getPressure());
        row(prefix + "phase_density_kg_per_m3", phase.getDensity());
        row(prefix + "molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
        row(prefix + "molar_mass_kg_per_mol", phase.getMolarMass());
        PhysicalProperties properties = phase.getPhysicalProperties();
        row(prefix + "properties_class", properties.getClass().getSimpleName());
        row(prefix + "viscosity_model_class", properties.viscosityCalc.getClass().getSimpleName());
        row(prefix + "conductivity_model_class",
            properties.conductivityCalc.getClass().getSimpleName());
        row(prefix + "diffusivity_model_class",
            properties.diffusivityCalc.getClass().getSimpleName());
        row(prefix + "density_model_class", properties.densityCalc.getClass().getSimpleName());
        row(prefix + "viscosity_Pa_s", properties.getViscosity());
        row(prefix + "conductivity_W_per_mK", properties.getConductivity());
        row(prefix + "density_kg_per_m3", properties.getDensity());
        row(prefix + "kinematic_viscosity_m2_per_s", properties.getKinematicViscosity());
        for (int c = 0; c < phase.getNumberOfComponents(); c++) {
          row(prefix + "stored_d_effective." + c,
              properties.getEffectiveDiffusionCoefficient(c));
        }
        matrix(prefix + "d_binary",
            properties.diffusivityCalc.calcDiffusionCoefficients(0, 0));
        for (int c = 0; c < phase.getNumberOfComponents(); c++) {
          row(prefix + "repeat_d_effective." + c,
              properties.getEffectiveDiffusionCoefficient(c));
        }
        for (int c = 0; c < phase.getNumberOfComponents(); c++) {
          ComponentInterface component = phase.getComponent(c);
          row(prefix + "comp." + c + ".name", component.getName());
          row(prefix + "comp." + c + ".x", component.getx());
          row(prefix + "comp." + c + ".molar_mass_kg_per_mol", component.getMolarMass());
          row(prefix + "comp." + c + ".volume_correction", component.getVolumeCorrection());
          row(prefix + "comp." + c + ".volume_correction_t",
              component.getVolumeCorrectionT());
        }
      }
    } catch (Throwable error) {
      refuse(label, error);
    }
    System.out.println();
  }

  public static void main(String[] args) {
    scenario("mdea_loaded_313k_10bar", new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.05, 0.05, 0.75}, 313.15, 10.0);
    scenario("mdea_light_loading_313k_10bar", new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.0001, 0.0499, 0.8}, 313.15, 10.0);
    scenario("mdea_unloaded_313k_10bar", new String[] {"MDEA", "CO2", "water"},
        new double[] {0.15, 0.05, 0.8}, 313.15, 10.0);
    scenario("amdea_pz_313k_10bar",
        new String[] {"MDEA", "MDEA+", "Piperazine", "Piperazine+", "CO2", "water"},
        new double[] {0.12, 0.03, 0.03, 0.02, 0.05, 0.75}, 313.15, 10.0);
    scenario("mea_loaded_313k_10bar", new String[] {"MEA", "MEA+", "CO2", "water"},
        new double[] {0.15, 0.05, 0.05, 0.75}, 313.15, 10.0);
    scenario("dea_loaded_313k_10bar", new String[] {"DEA", "DEA+", "CO2", "water"},
        new double[] {0.15, 0.05, 0.05, 0.75}, 313.15, 10.0);
    scenario("mdea_light_loading_353k_10bar", new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.0001, 0.0499, 0.8}, 353.15, 10.0);
    scenario("mdea_light_loading_313k_1000bar",
        new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.0001, 0.0499, 0.8}, 313.15, 1000.0);

    cpaSystem("mdea_50wt_l0_4", AmineSystem.AmineType.MDEA, 0.50, 0.4);
  }
}
