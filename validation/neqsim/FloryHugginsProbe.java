// The Flory-Huggins asphaltene model at a ladder of states, for the port's cases.
//
// The oil is a three-component live oil on `SystemSrkEos` with mixing rule 2, and the
// model reads only the oil phase's density and the configured asphaltene parameters.
// Both solubility-parameter methods are printed, as is the three-slice gamma split, so
// the port has one capture for the state and one for the onset scan.
//
//   javac -proc:none -cp neqsim-588eeac.jar FloryHugginsProbe.java
//   java -cp .:neqsim-588eeac.jar FloryHugginsProbe > captures/flory_huggins_probe.tsv

import neqsim.pvtsimulation.flowassurance.FloryHugginsAsphalteneModel;
import neqsim.pvtsimulation.flowassurance.FloryHugginsAsphalteneModel.SolubilityParameterMethod;
import neqsim.thermo.characterization.PedersenAsphalteneCharacterization;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class FloryHugginsProbe {

  private static final double TEMPERATURE = 333.15;
  private static final double[] PRESSURES = {100.0, 80.0, 60.0, 50.0, 40.0, 30.0, 20.0, 10.0, 5.0, 1.0};

  private FloryHugginsProbe() {}

  public static void main(String[] args) {
    SystemInterface oil = liveOil();
    FloryHugginsAsphalteneModel model = new FloryHugginsAsphalteneModel(oil, TEMPERATURE);
    printDefaults(model);

    System.out.printf("%n# states at %.15g K%n", TEMPERATURE);
    for (double pressure : PRESSURES) {
      printState(model, pressure, SolubilityParameterMethod.DENSITY_CORRELATION);
    }

    System.out.println();
    for (double pressure : new double[] {60.0}) {
      printState(model, pressure, SolubilityParameterMethod.EOS);
    }

    System.out.printf("%n# gamma split, mean 750 g/mol, min 375, shape 2.5, 3 slices%n");
    double[][] split = PedersenAsphalteneCharacterization.gammaSplit(750.0, 375.0, 2.5, 3);
    for (int i = 0; i < split[0].length; i++) {
      System.out.printf("  split.mw[%d] = %.15g%n", i, split[0][i]);
      System.out.printf("  split.mole[%d] = %.15g%n", i, split[1][i]);
    }

    System.out.printf("%n# onsets%n");
    for (int fractions : new int[] {1, 3}) {
      model.setNumberOfAsphalteneFractions(fractions);
      for (SolubilityParameterMethod method : SolubilityParameterMethod.values()) {
        model.setSolubilityParameterMethod(method);
        for (double start : new double[] {60.0, 100.0}) {
          double upper = model.calculateOnsetPressure(TEMPERATURE, start, 1.0);
          double lower = model.calculateLowerOnsetPressure(TEMPERATURE, start, 1.0);
          System.out.printf(
              "  onset[n=%d,method=%s,start=%.12g] = %.15g%n", fractions, method, start, upper);
          System.out.printf(
              "  lower_onset[n=%d,method=%s,start=%.12g] = %.15g%n", fractions, method, start, lower);
        }
      }
    }

    model.setNumberOfAsphalteneFractions(1);
    model.setSolubilityParameterMethod(SolubilityParameterMethod.DENSITY_CORRELATION);
    System.out.printf("%n# stateless: the same call twice%n");
    System.out.printf("  repeat.one = %.15g%n", model.calculatePrecipitatedFraction(60.0, TEMPERATURE));
    System.out.printf("  repeat.two = %.15g%n", model.calculatePrecipitatedFraction(60.0, TEMPERATURE));

    // A fluid that is stable at high pressure: the default delta_a leaves the oil
    // supersaturated everywhere, so the scan returns its own start. Calibrating to a
    // measured onset gives a state where the scan has something to bracket.
    System.out.printf("%n# calibrated to an 80 bara onset at %.15g K%n", TEMPERATURE);
    FloryHugginsAsphalteneModel calibrated = new FloryHugginsAsphalteneModel(liveOil(), TEMPERATURE);
    double delta = calibrated.calibrateToOnsetPressure(TEMPERATURE, 80.0);
    System.out.printf("  calibrated.delta_a = %.15g%n", delta);
    System.out.printf("  calibrated.reference_temperature_K = %.15g%n",
        calibrated.getSolubilityParameterReferenceTemperature());
    for (double pressure : new double[] {100.0, 85.0, 80.0, 75.0, 60.0}) {
      System.out.printf("  calibrated.precipitated[%.12g] = %.15g%n", pressure,
          calibrated.calculatePrecipitatedFraction(pressure, TEMPERATURE));
    }
    for (double start : new double[] {100.0, 60.0}) {
      System.out.printf("  calibrated.onset[%.12g] = %.15g%n", start,
          calibrated.calculateOnsetPressure(TEMPERATURE, start, 1.0));
      System.out.printf("  calibrated.lower_onset[%.12g] = %.15g%n", start,
          calibrated.calculateLowerOnsetPressure(TEMPERATURE, start, 1.0));
    }

    System.out.printf("%n# configured from API gravity 30%n");
    FloryHugginsAsphalteneModel fromApi = new FloryHugginsAsphalteneModel(liveOil(), TEMPERATURE);
    fromApi.configureFromAPIGravity(30.0);
    System.out.printf("  api.molar_mass = %.15g%n", fromApi.getAsphalteneMW());
    System.out.printf("  api.solubility_parameter = %.15g%n", fromApi.getAsphalteneSolubilityParameter());
    System.out.printf("  api.molar_volume_cm3 = %.15g%n", fromApi.getAsphaltMolarVolume());
    System.out.printf("  api.precipitated[100] = %.15g%n",
        fromApi.calculatePrecipitatedFraction(100.0, TEMPERATURE));
    System.out.printf("  api.onset[100] = %.15g%n", fromApi.calculateOnsetPressure(TEMPERATURE, 100.0, 1.0));
  }

  private static SystemInterface liveOil() {
    SystemInterface oil = new SystemSrkEos(TEMPERATURE, 100.0);
    oil.addComponent("methane", 0.30);
    oil.addComponent("n-butane", 0.10);
    oil.addComponent("nC10", 0.60);
    oil.setMixingRule(2);
    return oil;
  }

  private static void printDefaults(FloryHugginsAsphalteneModel model) {
    System.out.printf("defaults.asphalt_molar_volume_cm3 = %.15g%n", model.getAsphaltMolarVolume());
    System.out.printf("defaults.solubility_parameter_MPa05 = %.15g%n",
        model.getAsphalteneSolubilityParameter());
    System.out.printf("defaults.molar_mass = %.15g%n", model.getAsphalteneMW());
    System.out.printf("defaults.density_kg_m3 = %.15g%n", model.getAsphalteneDensity());
    System.out.printf("defaults.mass_fraction = %.15g%n", model.getAsphalteneWeightFraction());
    System.out.printf("defaults.onset_threshold = %.15g%n", model.getOnsetDetectionThreshold());
    System.out.printf("defaults.live_oil_basis = %.15g%n", model.isLiveOilBasis() ? 1.0 : 0.0);
    System.out.printf("defaults.fractions = %d%n", model.getNumberOfAsphalteneFractions());
    System.out.printf("defaults.shape = %.15g%n", model.getDistributionShape());
    System.out.printf("defaults.reference_temperature_K = %.15g%n",
        model.getSolubilityParameterReferenceTemperature());
    System.out.printf("defaults.temperature_coefficient = %.15g%n",
        model.getSolubilityParameterTemperatureCoefficient());
  }

  private static PhaseInterface oilPhase(FloryHugginsAsphalteneModel model, double pressure,
      double temperature) {
    SystemInterface work = model.getSystem().clone();
    work.setPressure(pressure);
    work.setTemperature(temperature);
    new ThermodynamicOperations(work).TPflash();
    work.initProperties();
    if (work.hasPhaseType("oil")) {
      return work.getPhase("oil");
    }
    return work.getNumberOfPhases() > 0 ? work.getPhase(0) : null;
  }

  private static void printState(FloryHugginsAsphalteneModel model, double pressure,
      SolubilityParameterMethod method) {
    model.setSolubilityParameterMethod(method);
    double precipitated = model.calculatePrecipitatedFraction(pressure, TEMPERATURE);
    PhaseInterface phase = oilPhase(model, pressure, TEMPERATURE);
    double density = phase.getDensity("kg/m3");
    double molarVolume = phase.getMolarMass() * 1000.0 / (density / 1000.0);
    double deltaDensity = model.calculateLiquidSolubilityParameter(density);
    double deltaEos = FloryHugginsAsphalteneModel.calculateEosSolubilityParameter(phase);
    double chi = model.calculateChiParameter(deltaDensity, TEMPERATURE);
    double limit =
        model.calculateMaxDissolvedFraction(deltaDensity, molarVolume, TEMPERATURE);
    System.out.printf("state[%.12g].method = %s%n", pressure, method);
    System.out.printf("  state[%.12g].oil_density = %.15g%n", pressure, density);
    System.out.printf("  state[%.12g].oil_molar_volume_cm3 = %.15g%n", pressure, molarVolume);
    System.out.printf("  state[%.12g].delta_l_density = %.15g%n", pressure, deltaDensity);
    System.out.printf("  state[%.12g].delta_l_eos = %.15g%n", pressure, deltaEos);
    System.out.printf("  state[%.12g].chi = %.15g%n", pressure, chi);
    System.out.printf("  state[%.12g].max_dissolved = %.15g%n", pressure, limit);
    System.out.printf("  state[%.12g].precipitated = %.15g%n", pressure, precipitated);
  }
}
