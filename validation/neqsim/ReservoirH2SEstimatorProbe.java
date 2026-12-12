import java.util.List;
import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.mineral.ReservoirH2SEstimator;

// `ReservoirH2SEstimator`: the buffered H2S of a reservoir gas from the pyrite-siderite
// reaction, its stability margins, the equilibration-temperature inversion, and the
// warnings. The fluids are the NeqSim test's North Sea type gas condensates.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ReservoirH2SEstimatorProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar ReservoirH2SEstimatorProbe \
//         > captures/reservoir_h2s_estimator_probe.tsv
//
// The test asserts bands; this probe records NeqSim's own answer, which is the oracle.

public final class ReservoirH2SEstimatorProbe {
  private ReservoirH2SEstimatorProbe() {}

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

  private static SystemInterface fluid(double temperatureC, double pressure, double co2) {
    SystemInterface fluid = new SystemSrkEos(273.15 + temperatureC, pressure);
    fluid.addComponent("nitrogen", 0.005);
    fluid.addComponent("CO2", co2);
    fluid.addComponent("methane", 0.80 - co2);
    fluid.addComponent("ethane", 0.08);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-butane", 0.025);
    fluid.addComponent("n-hexane", 0.05);
    fluid.setMixingRule("classic");
    return fluid;
  }

  private static SystemInterface docFluid(double temperatureC, double pressure) {
    SystemInterface fluid = new SystemSrkEos(273.15 + temperatureC, pressure);
    fluid.addComponent("CO2", 0.03);
    fluid.addComponent("methane", 0.80);
    fluid.addComponent("ethane", 0.08);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-hexane", 0.05);
    fluid.setMixingRule("classic");
    return fluid;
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

  private static void estimate(String key, ReservoirH2SEstimator estimator, SystemInterface fluid) {
    input(key, fluid);
    print(key + ".input.has_h2s", () -> fluid.hasComponent("H2S") ? 1.0 : 0.0);
    ReservoirH2SEstimator.Estimate estimate;
    try {
      estimate = estimator.estimate(fluid);
    } catch (RuntimeException error) {
      printText(key + ".estimate", "REFUSED\t" + error.getMessage());
      return;
    }
    printText(key + ".estimate", "OK");
    print(key + ".h2s_ppm", estimate::getH2SPpm);
    print(key + ".h2s_fugacity_bar", estimate::getH2SFugacity);
    print(key + ".siderite_margin_log10", estimate::getSideriteStabilityMargin);
    print(key + ".pyrite_margin_log10", estimate::getPyriteStabilityMargin);
    printFlag(key + ".buffer_consistent", estimate.isBufferConsistent());
    printFlag(key + ".converged", estimate.isConverged());
    print(key + ".fe_carbonate_activity", estimate::getFeCarbonateActivity);
    print(key + ".water_activity", estimate::getWaterActivity);
    warnings(key, estimate.getWarnings());
    SystemInterface equilibrium = estimate.getFluid();
    print(key + ".equilibrium.total_moles", equilibrium::getTotalNumberOfMoles);
    print(key + ".equilibrium.h2s_moles",
        () -> equilibrium.getPhase(0).getComponent("H2S").getNumberOfmoles());
    print(key + ".equilibrium.h2s_z", () -> equilibrium.getPhase(0).getComponent("H2S").getz());
    print(key + ".equilibrium.phase_count", () -> equilibrium.getNumberOfPhases());
    for (int index = 0; index < equilibrium.getNumberOfPhases(); index++) {
      final int p = index;
      PhaseInterface phase = equilibrium.getPhase(p);
      print(key + ".equilibrium.phase." + index + ".beta", () -> equilibrium.getBeta(p));
      print(key + ".equilibrium.phase." + index + ".beta_name", () -> {
        String type = phase.getPhaseTypeName();
        return "gas".equals(type) ? 0.0 : ("aqueous".equals(type) ? 2.0 : 1.0);
      });
      printText(key + ".equilibrium.phase." + index + ".type", phase.getPhaseTypeName());
      print(key + ".equilibrium.phase." + index + ".x_h2s",
          () -> phase.getComponent("H2S").getx());
      print(key + ".equilibrium.phase." + index + ".x_methane",
          () -> phase.getComponent("methane").getx());
      print(key + ".equilibrium.phase." + index + ".x_co2",
          () -> phase.getComponent("CO2").getx());
      print(key + ".equilibrium.phase." + index + ".phi_h2s",
          () -> phase.getComponent("H2S").getFugacityCoefficient());
      print(key + ".equilibrium.phase." + index + ".phi_methane",
          () -> phase.getComponent("methane").getFugacityCoefficient());
      print(key + ".equilibrium.phase." + index + ".phi_co2",
          () -> phase.getComponent("CO2").getFugacityCoefficient());
      print(key + ".equilibrium.phase." + index + ".f_h2s_bar",
          () -> phase.getComponent("H2S").getx()
              * phase.getComponent("H2S").getFugacityCoefficient() * phase.getPressure());
    }
    print(key + ".reestimate_ppm", estimator.estimate(fluid)::getH2SPpm);
    print(key + ".input_untouched_h2s", () -> fluid.hasComponent("H2S") ? 1.0 : 0.0);
  }

  private static void inversion(String key, ReservoirH2SEstimator estimator,
      SystemInterface fluid, double ppm) {
    print(key, () -> estimator.equilibrationTemperature(fluid, ppm));
  }

  private static void inversion(String key, ReservoirH2SEstimator estimator,
      SystemInterface fluid, double ppm, double low, double high) {
    print(key, () -> estimator.equilibrationTemperature(fluid, ppm, low, high));
  }

  public static void main(String[] args) {
    ReservoirH2SEstimator estimator = new ReservoirH2SEstimator();
    estimate("h2s.100c_320b_co2_1pct", estimator, fluid(100.0, 320.0, 0.01));
    estimate("h2s.160c_800b_co2_4pct", estimator, fluid(160.0, 800.0, 0.04));
    estimate("h2s.140c_500b_co2_3pct", estimator, fluid(140.0, 500.0, 0.03));
    estimate("h2s.140c_500b_co2_3pct_seeded_h2s",
        estimator, seeded(fluid(140.0, 500.0, 0.03), 1.0e-5));
    estimate("h2s.150c_600b_low_co2", estimator, fluid(150.0, 600.0, 1.0e-6));

    ReservoirH2SEstimator warnings = new ReservoirH2SEstimator();
    warnings.setSulfateMineralsPresent(true);
    estimate("h2s.50c_150b_co2_halfpct_sulfate", warnings, fluid(50.0, 150.0, 0.005));
    estimate("h2s.150c_600b_co2_3pct_sulfate", warnings, fluid(150.0, 600.0, 0.03));

    ReservoirH2SEstimator docs = new ReservoirH2SEstimator();
    docs.setWaterActivity(0.97);
    estimate("h2s.doc.140c_550b_aw_097", docs, docFluid(140.0, 550.0));

    ReservoirH2SEstimator fePure = new ReservoirH2SEstimator();
    fePure.setFeCarbonateActivity(1.0);
    estimate("h2s.activity.fe_1.130c_450b_co2_3pct", fePure, fluid(130.0, 450.0, 0.03));
    ReservoirH2SEstimator feQuarter = new ReservoirH2SEstimator();
    feQuarter.setFeCarbonateActivity(0.25);
    estimate("h2s.activity.fe_0p25.130c_450b_co2_3pct",
        feQuarter, fluid(130.0, 450.0, 0.03));
    ReservoirH2SEstimator water = new ReservoirH2SEstimator();
    water.setWaterActivity(0.9);
    estimate("h2s.activity.aw_0p9.130c_450b_co2_3pct", water, fluid(130.0, 450.0, 0.03));
    ReservoirH2SEstimator pureWater = new ReservoirH2SEstimator();
    pureWater.setFeCarbonateActivity(1.0);
    pureWater.setWaterActivity(0.9);
    estimate("h2s.activity.fe_1_aw_0p9.130c_450b_co2_3pct",
        pureWater, fluid(130.0, 450.0, 0.03));

    SystemInterface base = fluid(140.0, 500.0, 0.03);
    double ppm = estimator.estimate(base).getH2SPpm();
    print("h2s.inversion.base_ppm", () -> ppm);
    inversion("h2s.inversion.base", estimator, base, ppm);
    inversion("h2s.inversion.double", estimator, base, 2.0 * ppm);
    inversion("h2s.inversion.out_of_range", estimator, base, 1.0e6);
    inversion("h2s.inversion.custom_bounds", estimator, base, ppm, 350.0, 450.0);
    inversion("h2s.inversion.reversed_bounds", estimator, base, ppm, 450.0, 350.0);
    inversion("h2s.inversion.zero", estimator, base, 0.0);
    print("h2s.inversion.ppm_at_390", () -> new ReservoirH2SEstimator().estimate(
        at(fluid(140.0, 500.0, 0.03), 390.0)).getH2SPpm());
    print("h2s.inversion.ppm_at_430", () -> new ReservoirH2SEstimator().estimate(
        at(fluid(140.0, 500.0, 0.03), 430.0)).getH2SPpm());

    SystemInterface noCo2 = new SystemSrkEos(373.15, 300.0);
    noCo2.addComponent("methane", 1.0);
    noCo2.setMixingRule("classic");
    estimate("h2s.refusal.no_co2", estimator, noCo2);
    SystemInterface noMethane = new SystemSrkEos(373.15, 300.0);
    noMethane.addComponent("CO2", 1.0);
    noMethane.setMixingRule("classic");
    estimate("h2s.refusal.no_methane", estimator, noMethane);
    ReservoirH2SEstimator bad = new ReservoirH2SEstimator();
    print("h2s.refusal.fe_activity_zero", () -> {
      bad.setFeCarbonateActivity(0.0);
      return 0.0;
    });
    print("h2s.refusal.water_activity_high", () -> {
      bad.setWaterActivity(1.5);
      return 0.0;
    });
  }

  private static SystemInterface seeded(SystemInterface fluid, double h2s) {
    fluid.addComponent("H2S", h2s);
    fluid.setMixingRule("classic");
    return fluid;
  }

  private static SystemInterface at(SystemInterface fluid, double temperature) {
    fluid.setTemperature(temperature);
    return fluid;
  }
}
