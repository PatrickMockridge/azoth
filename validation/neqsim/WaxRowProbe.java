// The wax row: the characterisation, the four solid-solution models, the WAT and the curve.
//
//   javac -proc:none -cp neqsim-0e34f48.jar WaxRowProbe.java
//   java -cp .:neqsim-0e34f48.jar WaxRowProbe > captures/wax_row_probe.tsv
//
// **Two feeds and why.** `WaxModelProbe`'s characterised feed (a C19 TBP cut and a C20 plus
// fraction, split by `characterisePlusFraction` and then by `addTBPWax`) is what the classes
// actually run on, and it is the characterisation section's subject. It is not expressible in
// a case, because its components exist only because the characterisation invented them. The
// **named** feed (methane, n-heptane, nC14, nC20), the same one `WaxAmountProbe` uses, is
// the flash's own case feed and carries the four models to the databank, so it is the
// models', the WAT's and the curve's oracle.
//
// **The model is chosen before the wax phase exists.** `SystemThermo.setWaxModelType` stores
// the name and `addSolidComplexPhase` applies it while building the phase; a selection after
// the phase is built is a silent no-op and the phase answers with Pedersen's numbers. Each
// section therefore builds a fresh fluid, like the model probe does.

import java.lang.reflect.Field;
import java.util.Locale;
import neqsim.pvtsimulation.flowassurance.WaxCurveCalculator;
import neqsim.thermo.component.ComponentCoutinhoWax;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.component.ComponentWaxWilson;
import neqsim.thermo.component.ComponentWonWax;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.saturationops.WATcalc;
import neqsim.util.database.NeqSimDataBase;

public class WaxRowProbe {

  private static final String[] MODELS = {"Pedersen", "Won", "Wilson", "Coutinho"};

  private static void row(String key, double value) {
    System.out.printf("%s = %.17g%n", key, value);
  }

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    characterisation();
    modelsOnTheNamedFeed();
    appearanceTemperature();
    fractionCurve();
    guards();
  }

  /** Section 1: the characterisation slate, before, after, twice, and reversed. */
  private static void characterisation() {
    System.out.println("# section = characterisation, the model probe's own feed");
    try {
      NeqSimDataBase.setCreateTemporaryTables(true);
      SystemInterface system = new SystemSrkEos(298.0, 10.0);
      system.addComponent("methane", 6.78);
      system.addTBPfraction("C19", 10.13, 170.0 / 1000.0, 0.7814);
      system.addPlusFraction("C20", 10.62, 381.0 / 1000.0, 0.850871882888);
      system.getCharacterization().characterisePlusFraction();
      NeqSimDataBase.setCreateTemporaryTables(false);

      slate("before", system);
      system.getWaxModel().addTBPWax();
      slate("after_first", system);
      system.getWaxModel().addTBPWax();
      slate("after_second", system);
      system.getWaxModel().removeWax();
      slate("after_remove", system);
    } catch (Exception error) {
      System.out.printf("# failed: %s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }

  /** The placeholder fusion data: nC15, nC17-nC24 carry 273.0 K and 6000 J/mol. */
  private static void namedFormers() {
    System.out.println("# section = named formers, placeholder fusion data");
    try {
      SystemInterface system = new SystemSrkEos(298.0, 10.0);
      system.addComponent("methane", 70.0);
      system.addComponent("nc15", 10.0);
      system.addComponent("nc17", 10.0);
      system.addComponent("nc24", 10.0);
      slate("named_before", system);
      system.getWaxModel().addTBPWax();
      slate("named_after", system);
    } catch (Exception error) {
      System.out.printf("# failed: %s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }

  private static void slate(String label, SystemInterface system) {
    int count = system.getPhase(0).getNumberOfComponents();
    System.out.printf("# slate = %s, %d components%n", label, count);
    for (int i = 0; i < count; i++) {
      ComponentInterface component = system.getPhase(0).getComponent(i);
      String key = "slate[" + label + "][" + component.getName() + "]";
      row(key + ".moles", component.getNumberOfmoles());
      row(key + ".molar_mass", component.getMolarMass());
      row(key + ".density", component.getNormalLiquidDensity());
      row(key + ".pc", component.getPC());
      row(key + ".triple_point_temperature", component.getTriplePointTemperature());
      row(key + ".heat_of_fusion", component.getHeatOfFusion());
      row(key + ".wax_former", component.isWaxFormer() ? 1.0 : 0.0);
      row(key + ".is_tbp", component.isIsTBPfraction() ? 1.0 : 0.0);
      row(key + ".is_plus", component.isIsPlusFraction() ? 1.0 : 0.0);
    }
  }

  /** Section 2: each model on the feed a case can name, at a temperature it forms wax at. */
  private static void modelsOnTheNamedFeed() {
    namedFormers();
    double[] temperatures = {265.0, 265.0, 250.0, 230.0};
    for (int m = 0; m < MODELS.length; m++) {
      String model = MODELS[m];
      System.out.printf("# section = model, %s, T = %.17g K%n", model, temperatures[m]);
      try {
        SystemInterface fluid = namedFeed(model);
        fluid.setTemperature(temperatures[m]);
        fluid.setPressure(5.0);
        new ThermodynamicOperations(fluid).TPflash();
        PhaseInterface wax = null;
        for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
          if (fluid.getPhase(p).getType() == PhaseType.WAX) {
            wax = fluid.getPhase(p);
          }
        }
        System.out.printf("# wax_component_class = %s%n",
            wax == null ? "none" : wax.getComponent(0).getClass().getSimpleName());
        row("phases", fluid.getNumberOfPhases());
        if (wax == null) {
          System.out.println("note = no wax phase in the system");
          System.out.println();
          continue;
        }
        row("wax_beta", wax.getBeta());
        for (int i = 0; i < wax.getNumberOfComponents(); i++) {
          ComponentInterface component = wax.getComponent(i);
          String name = component.getName();
          boolean former = component.isWaxFormer();
          row("wax_x[" + name + "]", component.getx());
          row("wax_former[" + name + "]", former ? 1.0 : 0.0);
          if (!former) {
            continue;
          }
          row("wax_molar_mass_g[" + name + "]", component.getMolarMass() * 1000.0);
          row("wax_tc[" + name + "]", component.getTC());
          row("wax_omega[" + name + "]", component.getAcentricFactor());
          row("wax_heat_of_fusion[" + name + "]", component.getHeatOfFusion());
          row("wax_triple_point[" + name + "]", component.getTriplePointTemperature());
          if (component instanceof ComponentWonWax won) {
            row("wax_gamma[" + name + "]", won.getWonActivityCoefficient(wax));
            row("wax_volume[" + name + "]", won.getWonVolume(wax));
            row("wax_param[" + name + "]", won.getWonParam(wax));
          }
          if (component instanceof ComponentWaxWilson wilson) {
            row("wax_gamma[" + name + "]", wilson.getWilsonActivityCoefficient(wax));
          }
          if (component instanceof ComponentCoutinhoWax coutinho) {
            row("wax_ln_gamma[" + name + "]", coutinho.calcLnGammaUNIQUAC(wax));
          }
          row("wax_phi[" + name + "]", component.getFugacityCoefficient());
          row("wax_phi_direct[" + name + "]", component.fugcoef(wax));
        }
      } catch (Exception error) {
        System.out.printf("# failed: %s: %s%n",
            error.getClass().getSimpleName(), error.getMessage());
      }
      System.out.println();
    }
  }

  private static SystemInterface namedFeed(String model) {
    SystemInterface system = new SystemSrkEos(320.0, 5.0);
    system.addComponent("methane", 70.0);
    system.addComponent("n-heptane", 10.0);
    system.addComponent("nc14", 10.0);
    system.addComponent("nc20", 10.0);
    system.setMixingRule(2);
    system.setWaxModelType(model);
    system.addSolidComplexPhase("wax");
    system.setMultiphaseWaxCheck(true);
    system.setMultiPhaseCheck(true);
    system.init(0);
    system.init(1);
    return system;
  }

  /** Section 3: the WAT bracket from a start above and below the onset, for each model. */
  private static void appearanceTemperature() {
    for (String model : MODELS) {
      for (double start : new double[] {290.0, 260.0}) {
        System.out.printf("# section = wat, %s, start = %.17g K%n", model, start);
        try {
          SystemInterface fluid = namedFeed(model);
          fluid.setTemperature(start);
          fluid.setPressure(5.0);
          WATcalc operation = new WATcalc(fluid);
          operation.run();
          row("wat_temperature", fluid.getTemperature());
          row("bracket_lower", privateField(operation, "lowerTemperature"));
          row("bracket_upper", privateField(operation, "upperTemperature"));
          row("flash_evaluations", privateField(operation, "flashEvaluations"));
        } catch (Exception error) {
          System.out.printf("# failed: %s: %s%n",
              error.getClass().getSimpleName(), error.getMessage());
        }
        System.out.println();
      }
    }
    System.out.println("# section = wat, no wax former");
    try {
      SystemInterface fluid = new SystemSrkEos(290.0, 5.0);
      fluid.addComponent("methane", 50.0);
      fluid.addComponent("ethane", 50.0);
      fluid.setMixingRule(2);
      fluid.addSolidComplexPhase("wax");
      fluid.setMultiphaseWaxCheck(true);
      fluid.setMultiPhaseCheck(true);
      fluid.init(0);
      fluid.init(1);
      new WATcalc(fluid).run();
      System.out.println("note = no refusal");
    } catch (Exception error) {
      System.out.printf("# refused: %s: %s%n",
          error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }

  private static double privateField(Object target, String name) throws Exception {
    Field field = target.getClass().getDeclaredField(name);
    field.setAccessible(true);
    return field.getDouble(target);
  }

  /** Section 4: the curve, enforced and raw, and one model other than Pedersen. */
  private static void fractionCurve() {
    for (String model : new String[] {"Pedersen", "Won"}) {
      for (boolean enforce : new boolean[] {true, false}) {
        System.out.printf("# section = curve, %s, monotonicity = %b%n", model, enforce);
        try {
          SystemInterface fluid = namedFeed(model);
          WaxCurveCalculator curve = new WaxCurveCalculator(fluid);
          curve.setPressure(5.0);
          curve.setTemperatureRange(-10.0, 80.0, 5.0);
          curve.setEnforceMonotonicity(enforce);
          curve.calculate();
          row("wat_celsius", curve.getWaxAppearanceTemperatureC());
          row("success_count", curve.getSuccessCount());
          row("fail_count", curve.getFailCount());
          row("monotonicity_corrections", curve.getMonotonicityCorrections());
          double[] temperatures = curve.getTemperaturesC();
          double[] raw = curve.getRawWaxFractions();
          double[] enforced = curve.getWaxWeightFractions();
          for (int i = 0; i < temperatures.length; i++) {
            row("curve[" + i + "].temperature_c", temperatures[i]);
            row("curve[" + i + "].raw", raw == null ? Double.NaN : raw[i]);
            row("curve[" + i + "].enforced", enforced == null ? Double.NaN : enforced[i]);
          }
        } catch (Exception error) {
          System.out.printf("# failed: %s: %s%n",
              error.getClass().getSimpleName(), error.getMessage());
        }
        System.out.println();
      }
    }
  }

  /** Section 5: a feed with no former under each model, and the class it installs. */
  private static void guards() {
    for (String model : MODELS) {
      System.out.printf("# section = guard, no former, %s%n", model);
      try {
        SystemInterface fluid = new SystemSrkEos(290.0, 5.0);
        fluid.addComponent("methane", 50.0);
        fluid.addComponent("ethane", 50.0);
        fluid.setMixingRule(2);
        fluid.setWaxModelType(model);
        fluid.addSolidComplexPhase("wax");
        fluid.setMultiphaseWaxCheck(true);
        fluid.setMultiPhaseCheck(true);
        fluid.init(0);
        fluid.init(1);
        reportNoFormerFeed(fluid);
      } catch (Exception error) {
        System.out.printf("# failed: %s: %s%n",
            error.getClass().getSimpleName(), error.getMessage());
      }
      System.out.println();
    }
  }

  private static void reportNoFormerFeed(SystemInterface fluid) {
    new ThermodynamicOperations(fluid).TPflash();
    System.out.printf("# wax_phase = %s%n", fluid.hasPhaseType("wax") ? "in the split" : "not in the split");
    row("phases", fluid.getNumberOfPhases());
  }
}
