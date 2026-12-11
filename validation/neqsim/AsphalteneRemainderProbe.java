// The six remaining asphaltene classes, pinned at the pin.
//
// The row's earlier probes pinned the family's defect and the temperature scan. This one
// exercises what is left: the pressure onset flash on the pin's own synthetic SRK fixture
// (methane 0.30 / n-heptane 0.65 / asphaltene 0.05 at 450 K), the stability analyzer's
// onset/envelope/CII, the method comparison on its asphaltene-free cubic, the onset
// function's two cubic modes and their fallbacks, the Levenberg-Marquardt fitting, and the
// multi-method benchmark's four screening arms, agreement matrix, error statistics and
// literature cases.
//
//   javac -proc:none -cp neqsim-588eeac.jar AsphalteneRemainderProbe.java
//   java -cp .:neqsim-588eeac.jar AsphalteneRemainderProbe > captures/asphaltene_remainder_probe.tsv

import java.util.List;
import java.util.Locale;
import java.util.Map;
import neqsim.pvtsimulation.flowassurance.AsphalteneMethodComparison;
import neqsim.pvtsimulation.flowassurance.AsphalteneMultiMethodBenchmark;
import neqsim.pvtsimulation.flowassurance.AsphalteneStabilityAnalyzer;
import neqsim.pvtsimulation.flowassurance.DeBoerAsphalteneScreening;
import neqsim.pvtsimulation.util.parameterfitting.AsphalteneOnsetFitting;
import neqsim.pvtsimulation.util.parameterfitting.AsphalteneOnsetFunction;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.saturationops.AsphalteneOnsetPressureFlash;

public final class AsphalteneRemainderProbe {

  private static final double[] ONSET_Z = {0.30, 0.65, 0.05};

  private AsphalteneRemainderProbe() {}

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    pressureFlash();
    stabilityAnalyzer();
    methodComparison();
    onsetFunction();
    onsetFitting();
    benchmark();
  }

  // ---------------------------------------------------------------- pressure onset

  private static SystemInterface onsetFluid(double temperature, double pressure) {
    SystemInterface fluid = new SystemSrkEos(temperature, pressure);
    fluid.addComponent("methane", ONSET_Z[0]);
    fluid.addComponent("n-heptane", ONSET_Z[1]);
    fluid.addComponent("asphaltene", ONSET_Z[2]);
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static double solidFraction(SystemInterface fluid) {
    double inventory = 0.0;
    double solid = 0.0;
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      String type = fluid.getPhase(p).getPhaseTypeName().toLowerCase();
      for (int c = 0; c < fluid.getPhase(p).getNumberOfComponents(); c++) {
        String name = fluid.getPhase(p).getComponent(c).getComponentName().toLowerCase();
        if (!name.contains("asphalten")) {
          continue;
        }
        double moles = fluid.getPhase(p).getComponent(c).getNumberOfMolesInPhase();
        if (p == 0) {
          inventory += fluid.getPhase(p).getComponent(c).getNumberOfmoles();
        }
        if (type.contains("solid") || type.contains("asphalten")) {
          solid += moles;
        }
      }
    }
    return inventory > 0.0 ? solid / inventory : 0.0;
  }

  private static double solidFractionAt(double temperature, double pressure) {
    SystemInterface fluid = onsetFluid(temperature, pressure);
    fluid.setSolidPhaseCheck("asphaltene");
    new ThermodynamicOperations(fluid).TPflash();
    return solidFraction(fluid);
  }

  private static void pressureFlash() {
    System.out.println("# pressure onset: methane 0.30 / n-heptane 0.65 / asphaltene 0.05, SRK");
    // {temperature K, start bara, min bara, step bara}
    double[][] ranges = {{450.0, 500.0, 200.0, 25.0}, {450.0, 500.0, 495.0, 10.0},
        {350.0, 500.0, 490.0, 5.0}, {450.0, 500.0, 495.0, 0.001}};
    for (double[] range : ranges) {
      SystemInterface fluid = onsetFluid(range[0], range[1]);
      System.out.printf("%nstate.temperature_K = %.15g%n", range[0]);
      System.out.printf("state.start_bara = %.15g%n", range[1]);
      System.out.printf("state.min_bara = %.15g%n", range[2]);
      System.out.printf("state.step_bara = %.15g%n", range[3]);
      try {
        AsphalteneOnsetPressureFlash onset =
            new AsphalteneOnsetPressureFlash(fluid, range[1], range[2]);
        onset.setPressureStep(range[3]);
        onset.run();
        System.out.printf("  onset_pressure_bara = %.15g%n", onset.getOnsetPressure());
        System.out.printf("  lower_onset_pressure_bara = %.15g%n", onset.getLowerOnsetPressure());
        System.out.printf("  onset_found = %.15g%n", onset.isOnsetFound() ? 1.0 : 0.0);
        System.out.printf("  precipitated_fraction = %.15g%n", onset.getPrecipitatedFraction());
        System.out.printf("  final_temperature_K = %.15g%n", fluid.getTemperature());
        System.out.printf("  final_pressure_bara = %.15g%n", fluid.getPressure());
        if (onset.isOnsetFound()) {
          System.out.printf("  onset_MPa = %.15g%n", onset.getOnsetPressure("MPa"));
          System.out.printf("  onset_psia = %.15g%n", onset.getOnsetPressure("psia"));
          System.out.printf("  onset_Pa = %.15g%n", onset.getOnsetPressure("Pa"));
          System.out.printf("  solid_at_onset_minus = %.15g%n",
              solidFractionAt(range[0], onset.getOnsetPressure() - 0.2));
          System.out.printf("  solid_at_onset_plus = %.15g%n",
              solidFractionAt(range[0], onset.getOnsetPressure() + 0.2));
        }
      } catch (RuntimeException error) {
        System.out.printf("  # search failed: %s: %s%n",
            error.getClass().getSimpleName(), error.getMessage());
      }
    }
    // Invalid settings, recorded so the port's refusals are the class's.
    SystemInterface fluid = onsetFluid(450.0, 500.0);
    for (double step : new double[] {0.0, -1.0, Double.NaN}) {
      try {
        AsphalteneOnsetPressureFlash onset =
            new AsphalteneOnsetPressureFlash(fluid, 500.0, 200.0);
        onset.setPressureStep(step);
        onset.run();
        System.out.printf("step[%.15g] = accepted%n", step);
      } catch (RuntimeException error) {
        System.out.printf("step[%.15g] = refused: %s%n", step,
            error.getClass().getSimpleName());
      }
    }
  }

  // ---------------------------------------------------------------- stability analyzer

  private static void stabilityAnalyzer() {
    System.out.println("\n# stability analyzer");
    SystemInterface fluid = onsetFluid(450.0, 500.0);
    AsphalteneStabilityAnalyzer analyzer = new AsphalteneStabilityAnalyzer(fluid);
    for (double[] sara : new double[][] {{0.4, 0.35, 0.15, 0.1}, {0.5, 0.3, 0.15, 0.05}}) {
      analyzer.setSARAFractions(sara[0], sara[1], sara[2], sara[3]);
      System.out.printf("sara[%.15g,%.15g,%.15g,%.15g].cii = %.15g%n",
          sara[0], sara[1], sara[2], sara[3], analyzer.getColloidalInstabilityIndex());
      System.out.printf("sara[%.15g].resin_ratio = %.15g%n", sara[3],
          analyzer.getResinToAsphalteneRatio());
      System.out.printf("sara[%.15g].risk = %s%n", sara[3],
          analyzer.evaluateSARAStability().name());
    }
    System.out.printf("deboer[200,180,850] = %s%n",
        analyzer.deBoerScreening(200.0, 180.0, 850.0).name());
    System.out.printf("deboer[800,100,700] = %s%n",
        analyzer.deBoerScreening(800.0, 100.0, 700.0).name());
    System.out.printf("onset_pressure[450] = %.15g%n", analyzer.calculateOnsetPressure(450.0));
    System.out.printf("lower_onset_pressure = %.15g%n", analyzer.getLowerOnsetPressure());
    System.out.printf("onset_temperature[500] = %.15g%n", analyzer.calculateOnsetTemperature(500.0));
    System.out.printf("bubble_point[450] = %.15g%n", analyzer.calculateBubblePointPressure(450.0));
    System.out.printf("bubble_point[373.15] = %.15g%n", analyzer.calculateBubblePointPressure(373.15));
    double[][] envelope = analyzer.generatePrecipitationEnvelope(449.0, 451.0, 5);
    for (int i = 0; i < envelope[0].length; i++) {
      System.out.printf("envelope[%d] = %.15g,%.15g,%.15g,%.15g%n", i, envelope[0][i],
          envelope[1][i], envelope[2][i], envelope[3][i]);
    }
    // The uncharacterized feed's refusal: the analyzer's own exception text.
    SystemInterface dry = new SystemSrkEos(450.0, 500.0);
    dry.addComponent("methane", 0.5);
    dry.addComponent("n-heptane", 0.5);
    dry.setMixingRule("classic");
    dry.init(0);
    try {
      new AsphalteneStabilityAnalyzer(dry).calculateOnsetPressure(450.0);
      System.out.println("dry.onset = accepted");
    } catch (RuntimeException error) {
      System.out.printf("dry.onset = refused: %s%n", error.getClass().getSimpleName());
    }
  }

  // ---------------------------------------------------------------- method comparison

  private static SystemInterface comparisonFluid() {
    SystemInterface fluid = new SystemSrkEos(373.15, 300.0);
    String[] names = {"methane", "ethane", "propane", "n-butane", "n-pentane", "n-hexane",
        "n-heptane", "n-octane", "nC10"};
    double[] z = {0.15, 0.05, 0.05, 0.05, 0.05, 0.10, 0.15, 0.15, 0.25};
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static void methodComparison() {
    System.out.println("\n# method comparison");
    AsphalteneMethodComparison comparison =
        new AsphalteneMethodComparison(comparisonFluid(), 400.0, 373.15);
    comparison.setSARAFractions(0.50, 0.30, 0.15, 0.05);
    String report = comparison.runComparison();
    for (String line : report.split("\\R")) {
      if (line.contains("Onset Pressure:")) {
        System.out.printf("report.line = %s%n", line.trim());
      }
    }
    System.out.printf("bubble_point_bara = %.15g%n", comparison.getBubblePointPressure());
    System.out.printf("in_situ_density = %.15g%n", comparison.getInSituDensity());
    System.out.printf("cpa_onset_bara = %.15g%n", comparison.getCpaOnsetPressure());
    DeBoerAsphalteneScreening deBoer = comparison.getDeBoerScreening();
    System.out.printf("deboer.risk = %s%n", deBoer.evaluateRisk().name());
    System.out.printf("deboer.index = %.15g%n", deBoer.calculateRiskIndex());
    System.out.printf("deboer.api = %.15g%n", deBoer.getAPIGravity());
    System.out.printf("cii = %.15g%n",
        comparison.getCpaAnalyzer().getColloidalInstabilityIndex());
    System.out.printf("resin_ratio = %.15g%n",
        comparison.getCpaAnalyzer().getResinToAsphalteneRatio());
    System.out.printf("sara_risk = %s%n",
        comparison.getCpaAnalyzer().evaluateSARAStability().name());
  }

  // ---------------------------------------------------------------- onset function

  private static SystemInterface cubicOil() {
    SystemInterface fluid = new SystemSrkEos(363.15, 400.0);
    fluid.addComponent("methane", 0.40);
    fluid.addComponent("ethane", 0.06);
    fluid.addComponent("propane", 0.04);
    fluid.addComponent("n-heptane", 0.25);
    fluid.addComponent("nC10", 0.20);
    fluid.addComponent("asphaltene", 0.004);
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static double functionOnset(SystemInterface fluid,
      AsphalteneOnsetFunction.FittingParameterType type, double value, double temperature) {
    AsphalteneOnsetFunction function = new AsphalteneOnsetFunction();
    function.setThermodynamicSystem(fluid);
    function.setParameterType(type);
    function.setPressureRange(600.0, 10.0, 10.0);
    function.setFittingParams(0, value);
    return function.calcValue(new double[] {temperature});
  }

  private static void onsetFunction() {
    System.out.println("\n# onset function: cubicOil at 363.15 K");
    double a = functionOnset(cubicOil(),
        AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, -0.05, 363.15);
    double b = functionOnset(cubicOil(),
        AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, -0.08, 363.15);
    double c = functionOnset(cubicOil(),
        AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, 0.0, 363.15);
    System.out.printf("binary[-0.05] = %.15g%n", a);
    System.out.printf("binary[-0.08] = %.15g%n", b);
    System.out.printf("binary[0.00] = %.15g%n", c);
    System.out.printf("binary.separation = %.15g%n", a - b);

    SystemInterface light = cubicOil();
    functionOnset(light, AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, -0.06,
        363.15);
    double massBefore = asphalteneMass(light);
    double lightOnset = functionOnset(light,
        AsphalteneOnsetFunction.FittingParameterType.MOLAR_MASS, 600.0, 363.15);
    System.out.printf("molar_mass[600] = %.15g%n", lightOnset);
    System.out.printf("molar_mass[600].mass_before = %.15g%n", massBefore);
    System.out.printf("molar_mass[600].mass_after = %.15g%n", asphalteneMass(light));
    System.out.printf("molar_mass[600].molar_mass = %.15g%n",
        light.getPhase(0).getComponent("asphaltene").getMolarMass());

    SystemInterface heavy = cubicOil();
    functionOnset(heavy, AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, -0.06,
        363.15);
    double heavyOnset = functionOnset(heavy,
        AsphalteneOnsetFunction.FittingParameterType.MOLAR_MASS, 2000.0, 363.15);
    System.out.printf("molar_mass[2000] = %.15g%n", heavyOnset);
    System.out.printf("molar_mass.separation = %.15g%n", Math.abs(lightOnset - heavyOnset));

    AsphalteneOnsetFunction association = new AsphalteneOnsetFunction();
    association.setThermodynamicSystem(cubicOil());
    association.setParameterType(
        AsphalteneOnsetFunction.FittingParameterType.ASSOCIATION_PARAMETERS);
    association.setFittingParams(0, 3000.0);
    association.setFittingParams(1, 0.01);
    try {
      association.calcValue(new double[] {363.15});
      System.out.println("association.on_cubic = accepted");
    } catch (RuntimeException error) {
      System.out.printf("association.on_cubic = refused: %s%n",
          error.getClass().getSimpleName());
    }
  }

  private static double asphalteneMass(SystemInterface fluid) {
    return fluid.getPhase(0).getComponent("asphaltene").getNumberOfmoles()
        * fluid.getPhase(0).getComponent("asphaltene").getMolarMass();
  }

  // ---------------------------------------------------------------- onset fitting

  private static void onsetFitting() {
    System.out.println("\n# onset fitting: cubicOil, binary interaction");
    double[] temperatures = {355.0, 363.15, 375.0};
    double[] measured = new double[temperatures.length];
    for (int i = 0; i < temperatures.length; i++) {
      measured[i] = functionOnset(cubicOil(),
          AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION, -0.05,
          temperatures[i]);
      System.out.printf("data[%.15g] = %.15g%n", temperatures[i], measured[i]);
    }
    AsphalteneOnsetFitting fitter = new AsphalteneOnsetFitting(cubicOil());
    fitter.setParameterType(AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION);
    fitter.setPressureRange(600.0, 10.0, 10.0);
    for (int i = 0; i < temperatures.length; i++) {
      fitter.addOnsetPoint(temperatures[i], measured[i], 5.0);
    }
    fitter.setInitialGuess(-0.02);
    boolean solved = fitter.solve();
    System.out.printf("solved = %.15g%n", solved ? 1.0 : 0.0);
    double[] fitted = fitter.getFittedParameters();
    if (fitted != null) {
      for (int i = 0; i < fitted.length; i++) {
        System.out.printf("fitted[%d] = %.15g%n", i, fitted[i]);
      }
    }
    for (double temperature : temperatures) {
      System.out.printf("predicted[%.15g] = %.15g%n", temperature,
          fitter.calculateOnsetPressure(temperature));
    }
    System.out.printf("iterations = %d%n", fitter.getOptimizer().getResult().getIterations());
    System.out.printf("chi_square = %.15g%n",
        fitter.getOptimizer().getResult().getFinalChiSquare());
    System.out.printf("converged = %.15g%n",
        fitter.getOptimizer().getResult().isConverged() ? 1.0 : 0.0);
    System.out.printf("convergence_reason = %s%n",
        fitter.getOptimizer().getResult().getConvergenceReason().name());

    AsphalteneOnsetFitting noData = new AsphalteneOnsetFitting(cubicOil());
    noData.setParameterType(AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION);
    noData.setInitialGuess(-0.02);
    System.out.printf("no_data.solved = %.15g%n", noData.solve() ? 1.0 : 0.0);
    AsphalteneOnsetFitting noGuess = new AsphalteneOnsetFitting(cubicOil());
    noGuess.setParameterType(AsphalteneOnsetFunction.FittingParameterType.BINARY_INTERACTION);
    noGuess.addOnsetPoint(363.15, measured[1], 5.0);
    System.out.printf("no_guess.solved = %.15g%n", noGuess.solve() ? 1.0 : 0.0);
  }

  // ---------------------------------------------------------------- benchmark

  private static SystemInterface benchmarkCubic() {
    SystemInterface fluid = new SystemSrkEos(373.15, 300.0);
    fluid.addComponent("methane", 0.40);
    fluid.addComponent("ethane", 0.05);
    fluid.addComponent("propane", 0.03);
    fluid.addComponent("n-heptane", 0.45);
    fluid.addComponent("nC10", 0.05);
    fluid.setMixingRule("classic");
    fluid.init(0);
    return fluid;
  }

  private static SystemInterface benchmarkCpa() {
    SystemInterface fluid = new SystemSrkCPAstatoil(373.15, 300.0);
    fluid.addComponent("methane", 0.40);
    fluid.addComponent("ethane", 0.05);
    fluid.addComponent("propane", 0.03);
    fluid.addComponent("n-heptane", 0.45);
    fluid.addComponent("nC10", 0.05);
    fluid.addComponent("asphaltene", 0.02);
    fluid.setMixingRule(10);
    fluid.init(0);
    return fluid;
  }

  private static void printBenchmark(String label, AsphalteneMultiMethodBenchmark benchmark) {
    benchmark.runAllMethods();
    System.out.printf("%nbenchmark[%s]%n", label);
    for (Map.Entry<String, AsphalteneMultiMethodBenchmark.MethodResult> entry
        : benchmark.getAllResults().entrySet()) {
      AsphalteneMultiMethodBenchmark.MethodResult result = entry.getValue();
      System.out.printf("  method[%s].name = %s%n", entry.getKey(), result.methodName);
      System.out.printf("  method[%s].risk = %s%n", entry.getKey(), result.riskLevel);
      System.out.printf("  method[%s].onset = %.15g%n", entry.getKey(), result.onsetPressure);
      System.out.printf("  method[%s].bubble = %.15g%n", entry.getKey(),
          result.bubblePointPressure);
      System.out.printf("  method[%s].abs_error = %.15g%n", entry.getKey(),
          result.onsetPressureError);
      System.out.printf("  method[%s].rel_error = %.15g%n", entry.getKey(),
          result.onsetPressureRelativeError);
      if (result.details != null) {
        for (Map.Entry<String, Object> detail : result.details.entrySet()) {
          if (detail.getValue() instanceof Number) {
            System.out.printf("  method[%s].detail[%s] = %.15g%n", entry.getKey(),
                detail.getKey(), ((Number) detail.getValue()).doubleValue());
          } else if (detail.getValue() != null && !detail.getKey().equals("calibration")) {
            System.out.printf("  method[%s].detail[%s] = %s%n", entry.getKey(),
                detail.getKey(), detail.getValue());
          }
        }
      }
      if (result.precipCurvePressures != null) {
        System.out.printf("  method[%s].curve_points = %d%n", entry.getKey(),
            result.precipCurvePressures.length);
        for (int i = 0; i < result.precipCurvePressures.length; i += 10) {
          System.out.printf("  method[%s].curve[%d] = %.15g,%.15g%n", entry.getKey(), i,
              result.precipCurvePressures[i], result.precipCurveWtPct[i]);
        }
      }
    }
    double[][] agreement = benchmark.getAgreementMatrix();
    List<String> keys = new java.util.ArrayList<>(benchmark.getAllResults().keySet());
    for (int i = 0; i < agreement.length; i++) {
      for (int j = 0; j < agreement[i].length; j++) {
        System.out.printf("  agreement[%s,%s] = %.15g%n", keys.get(i), keys.get(j),
            agreement[i][j]);
      }
    }
    for (Map.Entry<String, Object> entry : benchmark.getErrorStatistics().entrySet()) {
      if (entry.getValue() instanceof Number) {
        System.out.printf("  statistics[%s] = %.15g%n", entry.getKey(),
            ((Number) entry.getValue()).doubleValue());
      } else {
        System.out.printf("  statistics[%s] = %s%n", entry.getKey(), entry.getValue());
      }
    }
  }

  private static void benchmark() {
    System.out.println("\n# multi-method benchmark");
    AsphalteneMultiMethodBenchmark cubic =
        new AsphalteneMultiMethodBenchmark(350.0, 373.15);
    cubic.setInSituDensity(750.0);
    cubic.setSARAFractions(0.45, 0.25, 0.20, 0.10);
    cubic.setCubicSystem(benchmarkCubic());
    cubic.setMeasuredOnsetPressure(180.0);
    printBenchmark("cubic", cubic);

    AsphalteneMultiMethodBenchmark cpa = new AsphalteneMultiMethodBenchmark(350.0, 373.15);
    cpa.setInSituDensity(750.0);
    cpa.setSARAFractions(0.45, 0.25, 0.20, 0.10);
    cpa.setCpaSystem(benchmarkCpa());
    cpa.setCubicSystem(benchmarkCubic());
    cpa.setMeasuredOnsetPressure(180.0);
    printBenchmark("cpa", cpa);

    System.out.println("\nliterature_cases");
    for (AsphalteneMultiMethodBenchmark.LiteratureCase literature
        : AsphalteneMultiMethodBenchmark.getLiteratureCases()) {
      System.out.printf("  case[%s].reference = %s%n", literature.label, literature.reference);
      System.out.printf("  case[%s].reservoir_bara = %.15g%n", literature.label,
          literature.reservoirPressure);
      System.out.printf("  case[%s].reservoir_K = %.15g%n", literature.label,
          literature.reservoirTemperature);
      System.out.printf("  case[%s].bubble_bara = %.15g%n", literature.label,
          literature.bubblePointPressure);
      System.out.printf("  case[%s].onset_bara = %.15g%n", literature.label,
          literature.measuredOnsetPressure);
      System.out.printf("  case[%s].density = %.15g%n", literature.label,
          literature.inSituDensity);
      System.out.printf("  case[%s].sara = %.15g,%.15g,%.15g,%.15g%n", literature.label,
          literature.saturates, literature.aromatics, literature.resins,
          literature.asphaltenes);
      System.out.printf("  case[%s].api = %.15g%n", literature.label, literature.apiGravity);
      System.out.printf("  case[%s].observation = %s%n", literature.label,
          literature.fieldObservation);
    }
  }
}
