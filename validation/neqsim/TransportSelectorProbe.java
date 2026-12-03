// The oracle for the tier-1 transport-properties row. Drives every class through the
// public selector (`setViscosityModel`, `setConductivityModel`,
// `setDiffusionCoefficientModel`) and through the automatic construction, prints the
// installed model class, the phase state and the per-component parameters the class
// reads, then every result. The two orphan classes are evaluated directly, and the
// `SurfaceTension` base's helpers are exercised through a subclass.
//
//     javac -proc:none -cp neqsim-0e34f48.jar TransportSelectorProbe.java
//     java -cp .:neqsim-0e34f48.jar TransportSelectorProbe > captures/transport_selector_probe.tsv
//
// NeqSim 3.30.0, commit 0e34f48d4fea4810feab5404541d7faf3f6fd8b1. The pressure the
// classes read is `getPressure()` in bara; the probe prints it as the class sees it.

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.physicalproperties.interfaceproperties.surfacetension.SurfaceTension;
import neqsim.physicalproperties.methods.liquidphysicalproperties.diffusivity.AmineDiffusivity;
import neqsim.physicalproperties.methods.liquidphysicalproperties.diffusivity.SiddiqiLucasMethod;
import neqsim.physicalproperties.methods.liquidphysicalproperties.diffusivity.HighPressureDiffusivity;
import neqsim.physicalproperties.methods.commonphasephysicalproperties.viscosity.LeeViscosityMethod;
import neqsim.physicalproperties.methods.commonphasephysicalproperties.viscosity.PFCTViscosityMethod;
import neqsim.physicalproperties.methods.gasphysicalproperties.GasPhysicalPropertyMethod;
import neqsim.physicalproperties.system.PhysicalProperties;
import neqsim.physicalproperties.system.PhysicalPropertyModel;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseBNS;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemBnsEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSpanWagnerEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.spanwagner.NeqSimSpanWagner;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class TransportSelectorProbe {

  private TransportSelectorProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-48s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-48s %s%n", label, value);
  }

  private static void matrix(String prefix, double[][] values) {
    if (values == null) {
      row(prefix, "absent");
      return;
    }
    for (int i = 0; i < values.length; i++) {
      for (int j = 0; j < values[i].length; j++) {
        row(prefix + "." + i + "." + j, values[i][j]);
      }
    }
  }

  private static void failure(Throwable error) {
    row("error_class", error.getClass().getName());
    row("error_message", String.valueOf(error.getMessage()));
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

  private static SystemInterface amineFluid(String[] names, double[] moles) {
    SystemInterface fluid = srk(313.15, 10.0, names, moles);
    forcePhase(fluid, PhaseType.AQUEOUS);
    fluid.resetPhysicalProperties();
    fluid.setPhysicalPropertyModel(PhysicalPropertyModel.AMINE);
    fluid.initPhysicalProperties();
    return fluid;
  }

  private static int densest(SystemInterface fluid) {
    int index = 0;
    double density = -1.0;
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      double candidate = fluid.getPhase(p).getDensity();
      if (candidate > density) {
        density = candidate;
        index = p;
      }
    }
    return index;
  }

  private static void state(SystemInterface fluid, int phaseNumber, String label) {
    PhaseInterface phase = fluid.getPhase(phaseNumber);
    System.out.println("[state " + label + " phase " + phaseNumber + "]");
    row("phase_class", phase.getClass().getSimpleName());
    row("phase_type", phase.getType().toString());
    row("phase_count", fluid.getNumberOfPhases());
    row("number_of_components", phase.getNumberOfComponents());
    row("temperature_K", phase.getTemperature());
    row("pressure_bar", phase.getPressure());
    row("density_kg_per_m3", phase.getDensity());
    // Several classes read the *physical-properties* density, which is the Peneloux-
    // translated one where the phase is cubic; printing both keeps them separable.
    try {
      row("physical_density_kg_per_m3", phase.getPhysicalProperties().getDensity());
    } catch (RuntimeException error) {
      failure(error);
    }
    try {
      row("phase_viscosity_Pa_s", phase.getPhysicalProperties().getViscosity());
    } catch (RuntimeException error) {
      failure(error);
    }
    row("molar_volume_internal", phase.getMolarVolume());
    row("molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
    row("molar_mass_kg_per_mol", phase.getMolarMass());
    row("compressibility_Z", phase.getZ());
    if (phase instanceof PhaseBNS bns) {
      row("bns_molar_volume_translation", bns.getMolarVolumeTranslation());
    }
    for (int c = 0; c < phase.getNumberOfComponents(); c++) {
      ComponentInterface component = phase.getComponent(c);
      String prefix = "comp." + c + ".";
      row(prefix + "name", component.getComponentName());
      row(prefix + "x", component.getx());
      row(prefix + "mass_fraction", phase.getWtFrac(c));
      row(prefix + "tc_K", component.getTC());
      row(prefix + "pc_bar", component.getPC());
      row(prefix + "molar_mass_kg_per_mol", component.getMolarMass());
      row(prefix + "critical_volume", component.getCriticalVolume());
      row(prefix + "omega", component.getAcentricFactor());
      row(prefix + "dipole_debye", component.getDebyeDipoleMoment());
      row(prefix + "viscosity_correction", component.getViscosityCorrectionFactor());
      row(prefix + "normal_liquid_density_kg_per_m3", component.getNormalLiquidDensity());
      row(prefix + "liquid_viscosity_model", component.getLiquidViscosityModel());
      for (int k = 0; k < 4; k++) {
        row(prefix + "liqvisc." + k, component.getLiquidViscosityParameter(k));
      }
      row(prefix + "cv0_J_per_molK", component.getCv0(phase.getTemperature()));
    }
    if (phase.getNumberOfComponents() == 1
        && "hydrogen".equalsIgnoreCase(phase.getComponent(0).getComponentName())) {
      try {
        row("density_leachman_kg_per_m3", phase.getDensity_Leachman());
      } catch (RuntimeException error) {
        failure(error);
      }
    }
  }

  private static void phaseList(SystemInterface fluid, String label) {
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      state(fluid, p, label);
    }
  }

  private static void pfctReference(PhysicalProperties properties) {
    try {
      Object calculation = properties.viscosityCalc;
      Field field = calculation.getClass().getDeclaredField("referenceSystem");
      field.setAccessible(true);
      SystemInterface reference = (SystemInterface) field.get(calculation);
      PhaseInterface phase = reference.getPhase(0);
      ComponentInterface methane = phase.getComponent(0);
      row("pfct_reference_T_K", phase.getTemperature());
      row("pfct_reference_P_bar", phase.getPressure());
      row("pfct_reference_density_kg_per_m3", phase.getDensity());
      row("pfct_reference_molar_volume_internal", phase.getMolarVolume());
      row("pfct_reference_component_name", methane.getComponentName());
      row("pfct_reference_component_molar_mass_kg_per_mol", methane.getMolarMass());
      row("pfct_reference_component_tc_K", methane.getTC());
      row("pfct_reference_component_pc_bar", methane.getPC());
    } catch (ReflectiveOperationException error) {
      failure(error);
    }
  }

  private static void co2Fallback(PhaseInterface phase) {
    if (phase.getNumberOfComponents() != 1
        || !"CO2".equalsIgnoreCase(phase.getComponent(0).getComponentName())) {
      return;
    }
    try {
      double[] properties = NeqSimSpanWagner.getProperties(phase.getTemperature(),
          phase.getPressure() * 1.0e5, phase.getType());
      row("span_wagner_density_kg_per_m3",
          properties[0] * phase.getComponent(0).getMolarMass());
      for (int i = 0; i < properties.length; i++) {
        row("span_wagner_property." + i, properties[i]);
      }
    } catch (RuntimeException error) {
      failure(error);
    }
  }

  private static void amineBreakdown(PhaseInterface phase, PhysicalProperties properties) {
    try {
      Method detect = properties.viscosityCalc.getClass().getDeclaredMethod("detectAmineType");
      detect.setAccessible(true);
      row("detected_amine_type", String.valueOf(detect.invoke(properties.viscosityCalc)));
    } catch (ReflectiveOperationException error) {
      failure(error);
    }
    double mixtureMass = phase.getMolarMass();
    String[][] pairs = {{"MEA", "MEA+"}, {"DEA", "DEA+"}, {"MDEA", "MDEA+"},
        {"Piperazine", "Piperazine+"}};
    for (String[] pair : pairs) {
      double neutral = 0.0;
      double ion = 0.0;
      double weight = 0.0;
      for (String name : pair) {
        try {
          ComponentInterface component = phase.getComponent(name);
          double x = component.getx();
          if (name.endsWith("+")) {
            ion = x;
          } else {
            neutral = x;
          }
          weight += x * component.getMolarMass() / mixtureMass;
        } catch (RuntimeException absent) {
          // the component is not in this fluid
        }
      }
      if (neutral + ion > 0.0) {
        row(pair[0] + "_weight_fraction", weight);
        row(pair[0] + "_protonated_fraction", neutral + ion > 0.0 ? ion / (neutral + ion) : 0.0);
      }
    }
  }

  private static void viscosity(String label, SystemInterface fluid, String model) {
    System.out.println("=== viscosity_model=" + model + " state=" + label);
    phaseList(fluid, label);
    int index = densest(fluid);
    try {
      PhysicalProperties properties = fluid.getPhase(index).getPhysicalProperties();
      properties.setViscosityModel(model);
      fluid.initProperties();
      properties = fluid.getPhase(index).getPhysicalProperties();
      row("selected_phase", index);
      row("model_class", properties.viscosityCalc.getClass().getSimpleName());
      row("viscosity_Pa_s", properties.getViscosity());
      if ("PFCT".equals(model)) {
        pfctReference(properties);
      }
      if ("CO2Model".equals(model)) {
        co2Fallback(fluid.getPhase(index));
      }
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void conductivity(String label, SystemInterface fluid, String model) {
    System.out.println("=== conductivity_model=" + model + " state=" + label);
    phaseList(fluid, label);
    int index = densest(fluid);
    try {
      PhysicalProperties properties = fluid.getPhase(index).getPhysicalProperties();
      properties.setConductivityModel(model);
      fluid.initProperties();
      properties = fluid.getPhase(index).getPhysicalProperties();
      row("selected_phase", index);
      row("model_class", properties.conductivityCalc.getClass().getSimpleName());
      row("conductivity_W_per_mK", properties.getConductivity());
      if ("CO2Model".equals(model)) {
        co2Fallback(fluid.getPhase(index));
      }
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void diffusivity(String label, SystemInterface fluid, String model) {
    System.out.println("=== diffusivity_model=" + model + " state=" + label);
    phaseList(fluid, label);
    int index = densest(fluid);
    try {
      PhysicalProperties properties = fluid.getPhase(index).getPhysicalProperties();
      properties.setDiffusionCoefficientModel(model);
      fluid.initProperties();
      properties = fluid.getPhase(index).getPhysicalProperties();
      row("selected_phase", index);
      row("model_class", properties.diffusivityCalc.getClass().getSimpleName());
      if (properties.diffusivityCalc instanceof HighPressureDiffusivity highPressure) {
        row("pressure_correction_factor", highPressure.getPressureCorrectionFactor());
        java.lang.reflect.Field baseField =
            HighPressureDiffusivity.class.getDeclaredField("baseDiffusivityModel");
        baseField.setAccessible(true);
        neqsim.physicalproperties.methods.methodinterface.DiffusivityInterface base =
            (neqsim.physicalproperties.methods.methodinterface.DiffusivityInterface) baseField.get(
                highPressure);
        matrix("base_binary_matrix", base.calcDiffusionCoefficients(0, 0));
      }
      if (properties.diffusivityCalc instanceof AmineDiffusivity) {
        amineBreakdown(fluid.getPhase(index), properties);
        SiddiqiLucasMethod sl = new SiddiqiLucasMethod(properties);
        matrix("sl_binary_matrix", sl.calcDiffusionCoefficients(0, 0));
        sl.calcEffectiveDiffusionCoefficients();
        for (int c = 0; c < fluid.getPhase(index).getNumberOfComponents(); c++) {
          row("sl_effective." + c, sl.getEffectiveDiffusionCoefficient(c));
        }
      }
      matrix("d_binary_matrix", properties.diffusivityCalc.calcDiffusionCoefficients(0, 0));
      for (int c = 0; c < fluid.getPhase(index).getNumberOfComponents(); c++) {
        row("d_effective." + c, properties.diffusivityCalc.getEffectiveDiffusionCoefficient(c));
        for (int j = 0; j < fluid.getPhase(index).getNumberOfComponents(); j++) {
          row("d_maxwell_stefan." + c + "." + j,
              properties.diffusivityCalc.getMaxwellStefanBinaryDiffusionCoefficient(c, j));
        }
      }
      // The class's effective vector is assembled from the matrix already present, so a
      // second call sees the first call's matrix. The pair is printed to make that visible.
      matrix("d_binary_matrix_second",
          properties.diffusivityCalc.calcDiffusionCoefficients(0, 0));
      for (int c = 0; c < fluid.getPhase(index).getNumberOfComponents(); c++) {
        row("d_effective_second." + c,
            properties.diffusivityCalc.getEffectiveDiffusionCoefficient(c));
      }
      if (properties.diffusivityCalc instanceof GasPhysicalPropertyMethod gas) {
        for (int c = 0; c < fluid.getPhase(index).getNumberOfComponents(); c++) {
          for (int j = 0; j < fluid.getPhase(index).getNumberOfComponents(); j++) {
            row("lj_diameter." + c + "." + j, gas.binaryMolecularDiameter[c][j]);
            row("lj_energy." + c + "." + j, gas.binaryEnergyParameter[c][j]);
            row("lj_mass_g_per_mol." + c + "." + j, gas.binaryMolecularMass[c][j]);
          }
        }
      }
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void automatic(String label, SystemInterface fluid, int index) {
    System.out.println("=== automatic=" + label);
    state(fluid, index, label);
    try {
      PhysicalProperties properties = fluid.getPhase(index).getPhysicalProperties();
      row("properties_class", properties.getClass().getSimpleName());
      row("viscosity_model_class", properties.viscosityCalc.getClass().getSimpleName());
      row("conductivity_model_class", properties.conductivityCalc.getClass().getSimpleName());
      row("diffusivity_model_class", properties.diffusivityCalc.getClass().getSimpleName());
      row("viscosity_Pa_s", properties.getViscosity());
      row("conductivity_W_per_mK", properties.getConductivity());
      row("d_effective.0", properties.getEffectiveDiffusionCoefficient(0));
      if ("AminePhysicalProperties".equals(properties.getClass().getSimpleName())) {
        amineBreakdown(fluid.getPhase(index), properties);
      }
      co2Fallback(fluid.getPhase(index));
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void automaticPaths() {
    System.out.println("## Automatic phase-type selection");

    SystemInterface waterGas = srk(400.0, 1.0, new String[] {"water"}, new double[] {1.0});
    forcePhase(waterGas, PhaseType.GAS);
    automatic("pure_water_gas", waterGas, 0);

    SystemInterface waterLiquid = srk(300.0, 1.0, new String[] {"water"}, new double[] {1.0});
    forcePhase(waterLiquid, PhaseType.OIL);
    automatic("pure_water_oil", waterLiquid, 0);

    SystemInterface hydrogen = srk(300.0, 10.0, new String[] {"hydrogen"}, new double[] {1.0});
    forcePhase(hydrogen, PhaseType.GAS);
    automatic("pure_hydrogen_gas", hydrogen, 0);

    try {
      SystemInterface co2 = new SystemSpanWagnerEos(300.0, 50.0);
      co2.init(0);
      co2.initProperties();
      co2.initPhysicalProperties();
      automatic("span_wagner_co2_300K_50bar", co2, 0);
    } catch (Throwable error) {
      System.out.println("=== automatic=span_wagner_co2_300K_50bar");
      failure(error);
      System.out.println();
    }

    try {
      SystemBnsEos bns = new SystemBnsEos(300.0, 100.0);
      bns.setComposition(0.65, 0.02, 0.01, 0.01, 0.0, 0.005, false);
      forcePhase(bns, PhaseType.GAS);
      automatic("bns_phase_gas_300K_100bar", bns, 0);
    } catch (Throwable error) {
      System.out.println("=== automatic=bns_phase_gas_300K_100bar");
      failure(error);
      System.out.println();
    }

    try {
      SystemBnsEos bnsOil = new SystemBnsEos(300.0, 100.0);
      bnsOil.setComposition(0.90, 0.10, 0.0, 0.05, 0.01, 0.0, true);
      forcePhase(bnsOil, PhaseType.OIL);
      automatic("bns_phase_oil_300K_100bar", bnsOil, 0);
    } catch (Throwable error) {
      System.out.println("=== automatic=bns_phase_oil_300K_100bar");
      failure(error);
      System.out.println();
    }

    SystemInterface amine = amineFluid(new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.05, 0.05, 0.75});
    automatic("amine_mdea_co2_water_313K_10bar", amine, 0);

    // The class's loading term is ((alpha*a+b)w/T + (alpha*c+d)w)(alpha*e+1) with no /T on
    // the second bracket: a 0.25 protonated fraction answers 1e152 Pa*s. The unloaded and
    // lightly loaded states are recorded so the port has a sane case beside the evidence.
    SystemInterface amineUnloaded = amineFluid(new String[] {"MDEA", "CO2", "water"},
        new double[] {0.15, 0.05, 0.8});
    automatic("amine_unloaded_313K_10bar", amineUnloaded, 0);

    SystemInterface amineLight = amineFluid(new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.0001, 0.0499, 0.8});
    automatic("amine_light_loading_313K_10bar", amineLight, 0);

    SystemInterface amineActivated = amineFluid(
        new String[] {"MDEA", "MDEA+", "Piperazine", "Piperazine+", "CO2", "water"},
        new double[] {0.12, 0.03, 0.03, 0.02, 0.05, 0.75});
    automatic("amine_amdea_313K_10bar", amineActivated, 0);
  }

  private static void viscosityModels() {
    System.out.println("## Viscosity selector");

    viscosity("methane_n_butane_300K_20bar", srk(300.0, 20.0,
        new String[] {"methane", "n-butane"}, new double[] {0.5, 0.5}), "LBC");
    viscosity("methane_n_butane_300K_20bar", srk(300.0, 20.0,
        new String[] {"methane", "n-butane"}, new double[] {0.5, 0.5}), "PFCT");
    viscosity("n_heptane_300K_1bar", srk(300.0, 1.0,
        new String[] {"n-heptane"}, new double[] {1.0}), "LBC");
    viscosity("methane_300K_10bar", srk(300.0, 10.0,
        new String[] {"methane"}, new double[] {1.0}), "PFCT");
    viscosity("methane_300K_10bar", srk(300.0, 10.0,
        new String[] {"methane"}, new double[] {1.0}), "MethaneModel");
    viscosity("helium_300K_10bar", srk(300.0, 10.0,
        new String[] {"helium"}, new double[] {1.0}), "KTA");
    viscosity("helium_300K_10bar", srk(300.0, 10.0,
        new String[] {"helium"}, new double[] {1.0}), "KTA_mod");
    viscosity("hydrogen_300K_10bar", srk(300.0, 10.0,
        new String[] {"hydrogen"}, new double[] {1.0}), "Muzny");
    viscosity("hydrogen_300K_10bar", srk(300.0, 10.0,
        new String[] {"hydrogen"}, new double[] {1.0}), "Muzny_mod");
    viscosity("co2_300K_50bar", srk(300.0, 50.0,
        new String[] {"CO2"}, new double[] {1.0}), "CO2Model");
    viscosity("benzene_500K_40bar", srk(500.0, 40.0,
        new String[] {"benzene"}, new double[] {1.0}), "Letsou-Stiel");
    viscosity("water_313K_10bar", srk(313.15, 10.0,
        new String[] {"water"}, new double[] {1.0}), "LBC");
  }

  private static void conductivityModels() {
    System.out.println("## Conductivity selector");

    conductivity("methane_n_butane_300K_20bar", srk(300.0, 20.0,
        new String[] {"methane", "n-butane"}, new double[] {0.5, 0.5}), "Chung-dense");
    conductivity("methane_methanol_300K_20bar", srk(300.0, 20.0,
        new String[] {"methane", "methanol"}, new double[] {0.5, 0.5}), "Chung-dense");
    conductivity("co2_300K_50bar", srk(300.0, 50.0,
        new String[] {"CO2"}, new double[] {1.0}), "CO2Model");
    conductivity("water_400K_1bar", srk(400.0, 1.0,
        new String[] {"water"}, new double[] {1.0}), "WaterModel");
    conductivity("water_300K_1bar", srk(300.0, 1.0,
        new String[] {"water"}, new double[] {1.0}), "WaterModel");
    conductivity("hydrogen_300K_10bar", srk(300.0, 10.0,
        new String[] {"hydrogen"}, new double[] {1.0}), "H2Model");
  }

  private static void diffusivityModels() {
    System.out.println("## Diffusivity selector");

    SystemInterface hydrocarbonLiquid = srk(313.15, 1.0,
        new String[] {"n-hexane", "n-decane"}, new double[] {0.5, 0.5});
    diffusivity("n_hexane_n_decane_313K_1bar", hydrocarbonLiquid, "CSP");
    forcePhase(hydrocarbonLiquid, PhaseType.LIQUID);
    diffusivity("n_hexane_n_decane_313K_1bar_forced_liquid", hydrocarbonLiquid, "CSP");
    diffusivity("n_hexane_n_decane_313K_100bar", srk(313.15, 100.0,
        new String[] {"n-hexane", "n-decane"}, new double[] {0.5, 0.5}), "High Pressure");
    diffusivity("methane_n_butane_300K_20bar", srk(300.0, 20.0,
        new String[] {"methane", "n-butane"}, new double[] {0.5, 0.5}), "Wilke Lee");

    SystemInterface amine = amineFluid(new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.05, 0.05, 0.75});
    diffusivity("amine_mdea_co2_water_313K_10bar", amine, "Alkanol amine");

    SystemInterface amineUnloaded = amineFluid(new String[] {"MDEA", "CO2", "water"},
        new double[] {0.15, 0.05, 0.8});
    diffusivity("amine_unloaded_313K_10bar", amineUnloaded, "Alkanol amine");

    SystemInterface amineLight = amineFluid(new String[] {"MDEA", "MDEA+", "CO2", "water"},
        new double[] {0.15, 0.0001, 0.0499, 0.8});
    diffusivity("amine_light_loading_313K_10bar", amineLight, "Alkanol amine");

    // The class's liquid branch keys on PhaseType.LIQUID, which an SRK oil phase is not.
    // Set the type after the properties are built and call the model directly, so the
    // branch's own arithmetic is captured rather than only the gas fallback.
    SystemInterface liquidBranch = srk(313.15, 1.0,
        new String[] {"n-hexane", "n-decane"}, new double[] {0.5, 0.5});
    System.out.println(
        "=== diffusivity_model=CSP_forced_liquid_type state=n_hexane_n_decane_313K_1bar");
    int branchIndex = densest(liquidBranch);
    try {
      PhysicalProperties properties = liquidBranch.getPhase(branchIndex).getPhysicalProperties();
      properties.setDiffusionCoefficientModel("CSP");
      liquidBranch.initProperties();
      properties = liquidBranch.getPhase(branchIndex).getPhysicalProperties();
      liquidBranch.getPhase(branchIndex).setType(PhaseType.LIQUID);
      state(liquidBranch, branchIndex, "csp_forced_liquid_type");
      row("model_class", properties.diffusivityCalc.getClass().getSimpleName());
      for (int i = 0; i < liquidBranch.getPhase(branchIndex).getNumberOfComponents(); i++) {
        for (int j = 0; j < liquidBranch.getPhase(branchIndex).getNumberOfComponents(); j++) {
          row("d_pair_liquid_branch." + i + "." + j,
              properties.diffusivityCalc.calcBinaryDiffusionCoefficient(i, j, 0));
        }
      }
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void guards() {
    System.out.println("## Pure-component guards");
    guard("kta_on_methane", srk(300.0, 10.0, new String[] {"methane"}, new double[] {1.0}),
        "KTA");
    guard("muzny_on_helium", srk(300.0, 10.0, new String[] {"helium"}, new double[] {1.0}),
        "Muzny");
    guard("methane_model_on_ethane", srk(300.0, 10.0, new String[] {"ethane"}, new double[] {1.0}),
        "MethaneModel");
    guard("co2_model_on_methane", srk(300.0, 10.0, new String[] {"methane"}, new double[] {1.0}),
        "CO2Model");
    guard("letsou_stiel_on_gas", srk(300.0, 1.0, new String[] {"n-butane"}, new double[] {1.0}),
        "Letsou-Stiel");
  }

  private static void guard(String label, SystemInterface fluid, String model) {
    System.out.println("=== guard=" + label + " model=" + model);
    int index = densest(fluid);
    try {
      PhysicalProperties properties = fluid.getPhase(index).getPhysicalProperties();
      properties.setViscosityModel(model);
      fluid.initProperties();
      properties = fluid.getPhase(index).getPhysicalProperties();
      row("model_class", properties.viscosityCalc.getClass().getSimpleName());
      row("viscosity_Pa_s", properties.getViscosity());
      // PhysicalProperties.init catches Exception; an IllegalArgument guard is invisible
      // through getViscosity, so the model is asked directly for its own refusal.
      try {
        row("direct_viscosity_Pa_s", properties.viscosityCalc.calcViscosity());
      } catch (Throwable direct) {
        failure(direct);
      }
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void orphans() {
    System.out.println("## Orphan classes");
    SystemInterface gas = srk(300.0, 100.0,
        new String[] {"methane", "nC10"}, new double[] {0.5, 0.5});
    state(gas, 0, "methane_nC10_300K_100bar_gas");
    PhysicalProperties properties = gas.getPhase(0).getPhysicalProperties();
    try {
      row("pfct_base_class", new PFCTViscosityMethod(properties).getClass().getSimpleName());
      row("pfct_base_viscosity_Pa_s", new PFCTViscosityMethod(properties).calcViscosity());
    } catch (Throwable error) {
      failure(error);
    }
    try {
      double density = gas.getPhase(0).getDensity();
      double molarMass = gas.getPhase(0).getMolarMass();
      row("lee_static_viscosity_Pa_s",
          LeeViscosityMethod.calcViscosity(300.0, density, molarMass));
      row("lee_instance_class",
          new LeeViscosityMethod(properties).getClass().getSimpleName());
      row("lee_instance_viscosity_Pa_s", new LeeViscosityMethod(properties).calcViscosity());
      row("lee_low_pressure_viscosity_Pa_s",
          LeeViscosityMethod.calcLowPressureViscosity(300.0, molarMass));
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  private static void surfaceTensionBase() {
    System.out.println("## SurfaceTension base");

    SystemInterface one = srk(300.0, 1.0, new String[] {"methane"}, new double[] {1.0});
    Exposed single = new Exposed(one);
    try {
      row("one_phase_validate", String.valueOf(single.exposeValidate(0, 0)));
    } catch (Throwable error) {
      failure(error);
    }

    SystemInterface two = srk(300.0, 20.0,
        new String[] {"methane", "n-butane"}, new double[] {0.5, 0.5});
    Exposed pair = new Exposed(two);
    for (int[] indices : new int[][] {{0, 0}, {0, 5}, {0, 1}}) {
      try {
        row("validate_" + indices[0] + "_" + indices[1],
            String.valueOf(pair.exposeValidate(indices[0], indices[1])));
      } catch (Throwable error) {
        failure(error);
      }
    }
    try {
      row("physical_density_kg_per_m3", pair.exposePhysicalDensity(0));
    } catch (Throwable error) {
      failure(error);
    }
    try {
      row("reference_component", pair.exposeReference(0, 1));
    } catch (Throwable error) {
      failure(error);
    }
    try {
      row("highest_boiling_component", pair.exposeHighestBoiling());
    } catch (Throwable error) {
      failure(error);
    }
    try {
      row("fallback_surface_tension_N_per_m",
          pair.exposeFallback(0, 1, new RuntimeException("probe failure")));
    } catch (Throwable error) {
      failure(error);
    }

    two.getPhase(0).getComponent(0).setx(0.6);
    try {
      row("non_normalized_validate", String.valueOf(pair.exposeValidate(0, 1)));
    } catch (Throwable error) {
      failure(error);
    }
    System.out.println();
  }

  static final class Exposed extends SurfaceTension {
    Exposed(SystemInterface system) {
      super(system);
    }

    boolean exposeValidate(int first, int second) {
      return validateInterface(first, second);
    }

    double exposePhysicalDensity(int index) {
      return physicalDensity(index);
    }

    int exposeReference(int first, int second) {
      return getReferenceComponent(first, second);
    }

    int exposeHighestBoiling() {
      return getComponentWithHighestBoilingpoint();
    }

    double exposeFallback(int first, int second, RuntimeException failure) {
      return correlationFallback(first, second, failure);
    }
  }

  public static void main(String[] args) {
    automaticPaths();
    viscosityModels();
    conductivityModels();
    diffusivityModels();
    guards();
    orphans();
    surfaceTensionBase();
  }
}
