import java.util.List;
import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.mercury.MercuryFluidConverter;
import neqsim.thermo.util.mercury.MercuryPhaseEquilibrium;
import neqsim.thermo.util.mineral.ReservoirMercuryEstimator;

// `ReservoirMercuryEstimator`: the sulfide and liquid-mercury limits of a reservoir fluid,
// the controlling phase, the saturation indices and apparent HgS activity of a measured
// content, the saturation-temperature inversion, and the cross-check against
// `MercuryPhaseEquilibrium`. The fluids are the NeqSim test's North Sea type condensate
// and the UMR-PRU-MC fluid of the documentation example.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ReservoirMercuryEstimatorProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar ReservoirMercuryEstimatorProbe \
//         > captures/reservoir_mercury_estimator_probe.tsv
//
// The test asserts bands; this probe records NeqSim's own answer, which is the oracle.

public final class ReservoirMercuryEstimatorProbe {
  private ReservoirMercuryEstimatorProbe() {}

  private interface Call {
    double evaluate();
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (RuntimeException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  private static void printText(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void printFlag(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void warnings(String key, List<String> warnings) {
    print(key + ".warning_count", () -> warnings.size());
    for (int index = 0; index < warnings.size(); index++) {
      printText(key + ".warning." + index, warnings.get(index));
    }
  }

  private static SystemInterface fluid(double temperatureC, double pressure, double h2s,
      double mercury) {
    SystemInterface fluid = new SystemSrkEos(273.15 + temperatureC, pressure);
    fluid.addComponent("nitrogen", 0.005);
    fluid.addComponent("CO2", 0.02);
    fluid.addComponent("methane", 0.78);
    fluid.addComponent("ethane", 0.08);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-butane", 0.025);
    fluid.addComponent("n-hexane", 0.05);
    if (h2s > 0.0) {
      fluid.addComponent("H2S", h2s);
    }
    if (mercury > 0.0) {
      fluid.addComponent("mercury", mercury);
    }
    fluid.setMixingRule("classic");
    return fluid;
  }

  private static SystemInterface docFluid() {
    SystemInterface gas = new SystemSrkEos(273.15 + 110.0, 350.0);
    gas.addComponent("nitrogen", 0.5);
    gas.addComponent("CO2", 2.0);
    gas.addComponent("methane", 78.0);
    gas.addComponent("ethane", 8.0);
    gas.addComponent("propane", 4.0);
    gas.addComponent("n-butane", 2.5);
    gas.addComponent("n-hexane", 5.0);
    gas.setMixingRule("classic");
    return MercuryFluidConverter.toUmrPruMc(gas, 1.0, "ug/Sm3");
  }

  private static void input(String key, SystemInterface fluid) {
    print(key + ".input.total_moles", fluid::getTotalNumberOfMoles);
    print(key + ".input.temperature", fluid::getTemperature);
    print(key + ".input.pressure", fluid::getPressure);
    for (int index = 0; index < fluid.getPhase(0).getNumberOfComponents(); index++) {
      final int i = index;
      String name = fluid.getPhase(0).getComponent(index).getComponentName();
      printText(key + ".input.component." + index + ".name", name);
      print(key + ".input.component." + index + ".z",
          () -> fluid.getComponent(name).getNumberOfmoles() / fluid.getTotalNumberOfMoles());
    }
  }

  private static void estimate(String key, ReservoirMercuryEstimator estimator,
      SystemInterface fluid) {
    input(key, fluid);
    ReservoirMercuryEstimator.Estimate estimate;
    try {
      estimate = estimator.estimate(fluid);
    } catch (RuntimeException error) {
      printText(key + ".estimate", "REFUSED\t" + error.getMessage());
      return;
    }
    printText(key + ".estimate", "OK");
    print(key + ".sulfide_limit", estimate::getSulfideLimitMoleFraction);
    print(key + ".liquid_limit", estimate::getLiquidLimitMoleFraction);
    print(key + ".limit", estimate::getLimitMoleFraction);
    printText(key + ".controlling_phase", estimate.getControllingPhase());
    printFlag(key + ".has_measured", estimate.hasMeasuredMercury());
    print(key + ".measured", estimate::getMeasuredMoleFraction);
    print(key + ".sulfide_saturation_index", estimate::getSulfideSaturationIndex);
    print(key + ".liquid_saturation_index", estimate::getLiquidSaturationIndex);
    print(key + ".apparent_hgs_activity", estimate::getApparentMercurySulfideActivity);
    print(key + ".sulfide_mercury_fugacity_bar", estimate::getSulfideMercuryFugacity);
    print(key + ".liquid_mercury_fugacity_bar", estimate::getLiquidMercuryFugacity);
    print(key + ".mercury_fugacity_coefficient", estimate::getMercuryFugacityCoefficient);
    print(key + ".sulfide_limit_log10_uncertainty", estimate::getSulfideLimitLog10Uncertainty);
    print(key + ".h2s_fugacity_bar", estimate::getH2SFugacity);
    print(key + ".h2s_ppm", estimate::getH2SPpm);
    print(key + ".temperature", estimate::getTemperature);
    print(key + ".pressure", estimate::getPressure);
    print(key + ".mercury_sulfide_activity", estimate::getMercurySulfideActivity);
    printText(key + ".sulfide_phase", estimate.getSulfidePhase().name());
    printText(key + ".h2s_basis", estimate.getHydrogenSulfideBasis().name());
    warnings(key, estimate.getWarnings());
    print(key + ".sulfide_limit_ug_sm3", () -> estimate.getSulfideLimit("ug/Sm3"));
    print(key + ".sulfide_limit_ug_nm3", () -> estimate.getSulfideLimit("ug/Nm3"));
    print(key + ".sulfide_limit_ppb", () -> estimate.getSulfideLimit("ppb"));
    print(key + ".liquid_limit_ug_sm3", () -> estimate.getLiquidLimit("ug/Sm3"));
    print(key + ".liquid_limit_ug_nm3", () -> estimate.getLiquidLimit("ug/Nm3"));
    print(key + ".liquid_limit_ppb", () -> estimate.getLiquidLimit("ppb"));
    print(key + ".limit_ug_sm3", () -> estimate.getLimit("ug/Sm3"));
    print(key + ".limit_ug_nm3", () -> estimate.getLimit("ug/Nm3"));
    print(key + ".limit_ppb", () -> estimate.getLimit("ppb"));
    SystemInterface limitFluid = estimate.getFluid();
    print(key + ".limit_fluid.total_moles", limitFluid::getTotalNumberOfMoles);
    print(key + ".limit_fluid.mercury_moles",
        () -> limitFluid.getPhase(0).getComponent("mercury").getNumberOfmoles());
    print(key + ".limit_fluid.mercury_z",
        () -> limitFluid.getPhase(0).getComponent("mercury").getz());
    print(key + ".limit_fluid.phase_count", () -> limitFluid.getNumberOfPhases());
    for (int index = 0; index < limitFluid.getNumberOfPhases(); index++) {
      final int p = index;
      PhaseInterface phase = limitFluid.getPhase(p);
      print(key + ".limit_fluid.phase." + index + ".beta", () -> limitFluid.getBeta(p));
      printText(key + ".limit_fluid.phase." + index + ".type", phase.getPhaseTypeName());
      print(key + ".limit_fluid.phase." + index + ".x_mercury",
          () -> phase.getComponent("mercury").getx());
      print(key + ".limit_fluid.phase." + index + ".phi_mercury",
          () -> phase.getComponent("mercury").getFugacityCoefficient());
      print(key + ".limit_fluid.phase." + index + ".x_methane",
          () -> phase.getComponent("methane").getx());
      print(key + ".limit_fluid.phase." + index + ".x_co2",
          () -> phase.getComponent("CO2").getx());
    }
    print(key + ".reestimate_limit", () -> estimator
        .estimate(fluid).getLimitMoleFraction());
    print(key + ".input_untouched_mercury", () -> fluid.hasComponent("mercury") ? 1.0 : 0.0);
  }

  private static void inversion(String key, ReservoirMercuryEstimator estimator,
      SystemInterface fluid, double content) {
    print(key, () -> estimator.sulfideSaturationTemperature(fluid, content));
  }

  private static void inversion(String key, ReservoirMercuryEstimator estimator,
      SystemInterface fluid, double content, double low, double high) {
    print(key, () -> estimator.sulfideSaturationTemperature(fluid, content, low, high));
  }

  public static void main(String[] args) {
    ReservoirMercuryEstimator estimator = new ReservoirMercuryEstimator();
    estimate("mercury.50c_150b", estimator, fluid(50.0, 150.0, 0.0, 0.0));
    estimate("mercury.110c_350b", estimator, fluid(110.0, 350.0, 0.0, 0.0));
    estimate("mercury.170c_800b", estimator, fluid(170.0, 800.0, 0.0, 0.0));

    ReservoirMercuryEstimator trace = new ReservoirMercuryEstimator();
    trace.setMercurySulfideActivity(0.003);
    estimate("mercury.hgs_activity_0p003.90c_280b", trace, fluid(90.0, 280.0, 0.0, 0.0));
    estimate("mercury.90c_280b", estimator, fluid(90.0, 280.0, 0.0, 0.0));

    ReservoirMercuryEstimator fluidBasis = new ReservoirMercuryEstimator();
    fluidBasis.setHydrogenSulfideBasis(ReservoirMercuryEstimator.HydrogenSulfideBasis.FLUID);
    estimate("mercury.fluid_basis.120c_400b_h2s_1e-6", fluidBasis,
        fluid(120.0, 400.0, 1.0e-6, 0.0));
    estimate("mercury.fluid_basis.120c_400b_h2s_1e-5", fluidBasis,
        fluid(120.0, 400.0, 1.0e-5, 0.0));
    estimate("mercury.fluid_basis.no_h2s", fluidBasis, fluid(120.0, 400.0, 0.0, 0.0));
    estimate("mercury.fluid_basis.zero_h2s", fluidBasis, fluid(120.0, 400.0, 0.0, 1.0e-9));

    ReservoirMercuryEstimator meta = new ReservoirMercuryEstimator();
    meta.setSulfidePhase(ReservoirMercuryEstimator.SulfidePhase.METACINNABAR);
    estimate("mercury.metacinnabar.120c_400b", meta, fluid(120.0, 400.0, 0.0, 0.0));

    double oneUgSm3 = 1.0 / ReservoirMercuryEstimator.convertMoleFraction(1.0, "ug/Sm3");
    print("mercury.conversion.1ug_sm3", () -> oneUgSm3);
    print("mercury.conversion.1e-9_ug_sm3",
        () -> ReservoirMercuryEstimator.convertMoleFraction(1.0e-9, "ug/Sm3"));
    estimate("mercury.measured_1ug_sm3.50c_150b", estimator,
        fluid(50.0, 150.0, 0.0, oneUgSm3));
    estimate("mercury.measured_10ug_sm3.120c_400b", estimator,
        fluid(120.0, 400.0, 0.0, 10.0 * oneUgSm3));

    SystemInterface base = fluid(120.0, 400.0, 0.0, 0.0);
    double limit = estimator.estimate(base).getSulfideLimitMoleFraction();
    print("mercury.inversion.limit", () -> limit);
    inversion("mercury.inversion.at_limit", estimator, base, limit);
    inversion("mercury.inversion.hundredfold_less", estimator, base, limit / 100.0);
    inversion("mercury.inversion.out_of_range", estimator, base, 0.5);
    inversion("mercury.inversion.custom_bounds", estimator, base, limit, 350.0, 450.0);
    inversion("mercury.inversion.reversed_bounds", estimator, base, limit, 450.0, 350.0);
    inversion("mercury.inversion.zero", estimator, base, 0.0);

    ReservoirMercuryEstimator docs = new ReservoirMercuryEstimator();
    SystemInterface docsFluid = docFluid();
    estimate("mercury.doc.110c_350b_1ug_sm3", docs, docsFluid);
    ReservoirMercuryEstimator docsTrace = new ReservoirMercuryEstimator();
    docsTrace.setMercurySulfideActivity(0.003);
    estimate("mercury.doc.hgs_activity_0p003.110c_350b_1ug_sm3", docsTrace, docFluid());

    try {
      MercuryPhaseEquilibrium equilibrium =
          new MercuryPhaseEquilibrium(MercuryFluidConverter.toUmrPruMc(
              reservoirGas(), 1.0e6, "ug/Sm3"));
      equilibrium.run();
      printFlag("mercury.mpe.100c_300b_1e6_ug_sm3.has_free", equilibrium.hasFreeMercury());
      print("mercury.mpe.100c_300b_1e6_ug_sm3.phase_count",
          () -> equilibrium.getFluid().getNumberOfPhases());
      for (int index = 0; index < equilibrium.getFluid().getNumberOfPhases(); index++) {
        final int p = index;
        print("mercury.mpe.100c_300b_1e6_ug_sm3.phase." + index + ".mercury_ug_sm3",
            () -> equilibrium.getMercuryConcentration(p, "ug/Sm3"));
      }
      ReservoirMercuryEstimator mpeLimit = new ReservoirMercuryEstimator();
      SystemInterface mpeFluid = MercuryFluidConverter.toUmrPruMc(
          reservoirGas(), 1.0e6, "ug/Sm3");
      estimate("mercury.mpe.100c_300b_1e6_ug_sm3.estimate", mpeLimit, mpeFluid);
    } catch (RuntimeException error) {
      printText("mercury.mpe", "REFUSED\t" + error.getMessage());
    }

    SystemInterface noCo2 = new SystemSrkEos(373.15, 300.0);
    noCo2.addComponent("methane", 1.0);
    noCo2.setMixingRule("classic");
    estimate("mercury.refusal.no_co2", estimator, noCo2);
    ReservoirMercuryEstimator bad = new ReservoirMercuryEstimator();
    print("mercury.refusal.hgs_activity_zero", () -> {
      bad.setMercurySulfideActivity(0.0);
      return 0.0;
    });
    print("mercury.refusal.water_activity_high", () -> {
      bad.setWaterActivity(1.5);
      return 0.0;
    });
    print("mercury.refusal.null_phase", () -> {
      bad.setSulfidePhase(null);
      return 0.0;
    });
    print("mercury.refusal.unit_kg", () -> ReservoirMercuryEstimator
        .convertMoleFraction(1.0e-9, "kg"));
  }

  private static SystemInterface reservoirGas() {
    SystemInterface fluid = new SystemSrkEos(273.15 + 100.0, 300.0);
    fluid.addComponent("nitrogen", 0.005);
    fluid.addComponent("CO2", 0.02);
    fluid.addComponent("methane", 0.78);
    fluid.addComponent("ethane", 0.08);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-butane", 0.025);
    fluid.addComponent("n-hexane", 0.05);
    fluid.setMixingRule("classic");
    return fluid;
  }
}
