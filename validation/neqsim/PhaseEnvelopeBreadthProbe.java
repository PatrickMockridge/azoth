package neqsim.thermodynamicoperations;

import java.util.List;
import java.util.Locale;
import java.util.function.Function;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.flashops.saturationops.BubblePointPressureFlashDer;
import neqsim.thermodynamicoperations.flashops.saturationops.BubblePointTemperatureNoDer;
import neqsim.thermodynamicoperations.flashops.saturationops.ConstantDutyFlash;
import neqsim.thermodynamicoperations.flashops.saturationops.DewPointTemperatureFlashDer;
import neqsim.thermodynamicoperations.flashops.saturationops.HCdewPointPressureFlash;
import neqsim.thermodynamicoperations.phaseenvelopeops.multicomponentenvelopeops.PTphaseEnvelopeNew3;

/**
 * The phase-envelope row at NeqSim `0e34f48`.
 *
 * <p>
 * One probe for the five models this slice ports: the four saturation variants
 * (`BubblePointPressureFlashDer`, `BubblePointTemperatureNoDer`,
 * `DewPointTemperatureFlashDer`, `HCdewPointPressureFlash`) and `PTphaseEnvelopeNew3`. It
 * prints the class's state after `run()`, both phases' compositions and K, the
 * supercritical flag, the dispatchers a caller uses, and the New3 grid/transitions.
 *
 * <pre>
 * javac -proc:none -cp neqsim-0e34f48.jar -d . PhaseEnvelopeBreadthProbe.java
 * java -cp .:neqsim-0e34f48.jar neqsim.thermodynamicoperations.PhaseEnvelopeBreadthProbe
 * </pre>
 */
public final class PhaseEnvelopeBreadthProbe {

  private PhaseEnvelopeBreadthProbe() {}

  private static void section(String name) {
    System.out.printf("%n=== %s%n", name);
  }

  private static void kv(String key, double value) {
    System.out.printf(Locale.ROOT, "%-48s %.17g%n", key, value);
  }

  private static void txt(String key, String value) {
    System.out.printf("%-48s %s%n", key, value);
  }

  private static SystemInterface system(String eos, double tK, double pBar, String[] names,
      double[] z) {
    SystemInterface s = eos.equals("srk") ? new SystemSrkEos(tK, pBar) : new SystemPrEos(tK, pBar);
    for (int i = 0; i < names.length; i++) {
      s.addComponent(names[i], z[i]);
    }
    s.setMixingRule("classic");
    if (eos.equals("pr")) {
      s.setAttractiveTerm(1);
    }
    return s;
  }

  private static void printState(String tag, SystemInterface s) {
    s.init(3);
    kv(tag + ".T_K", s.getTemperature());
    kv(tag + ".P_bara", s.getPressure());
    kv(tag + ".phases", s.getNumberOfPhases());
    kv(tag + ".beta0", s.getBeta());
    for (int p = 0; p < s.getNumberOfPhases(); p++) {
      PhaseInterface ph = s.getPhase(p);
      txt(tag + ".phase" + p + ".type", ph.getType().toString());
      kv(tag + ".phase" + p + ".beta", ph.getBeta());
      for (int i = 0; i < ph.getNumberOfComponents(); i++) {
        String name = ph.getComponent(i).getName();
        kv(tag + ".phase" + p + ".x." + name, ph.getComponent(i).getx());
        kv(tag + ".phase" + p + ".K." + name, ph.getComponent(i).getK());
      }
    }
  }

  private static void runVariant(String tag, SystemInterface s,
      Function<SystemInterface, ConstantDutyFlash> make) {
    section(tag);
    ConstantDutyFlash op = make.apply(s);
    try {
      op.run();
      kv(tag + ".supercritical", op.isSuperCritical() ? 1.0 : 0.0);
      printState(tag, s);
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName());
      txt(tag + ".message", String.valueOf(ex.getMessage()));
      kv(tag + ".T_K_left", s.getTemperature());
      kv(tag + ".P_bara_left", s.getPressure());
    }
  }

  private static void dispatch(String tag, SystemInterface s, String which) {
    section(tag);
    ThermodynamicOperations ops = new ThermodynamicOperations(s);
    try {
      switch (which) {
        case "bubbleP_der":
          ops.bubblePointPressureFlash(true);
          break;
        case "bubbleP_base":
          ops.bubblePointPressureFlash(false);
          break;
        case "bubbleT":
          ops.bubblePointTemperatureFlash();
          break;
        case "dewT_der":
          ops.dewPointTemperatureFlash(true);
          break;
        case "dewP_hc":
          ops.dewPointPressureFlashHC();
          break;
        default:
          throw new IllegalArgumentException(which);
      }
      printState(tag, s);
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName());
      txt(tag + ".message", String.valueOf(ex.getMessage()));
    }
  }

  private static void betaAt(String tag, String eos, String[] names, double[] z, double pBar,
      double tC) {
    SystemInterface s = system(eos, tC + 273.15, pBar, names, z);
    try {
      new ThermodynamicOperations(s).TPflash();
      kv(tag + ".T_K", s.getTemperature());
      kv(tag + ".P_bara", s.getPressure());
      kv(tag + ".phases", s.getNumberOfPhases());
      kv(tag + ".getBeta", s.getBeta());
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  private static void grid(String tag, SystemInterface s, double minP, double maxP, double pStep,
      double minC, double maxC, double tStep) {
    section(tag);
    try {
      PTphaseEnvelopeNew3 op = new PTphaseEnvelopeNew3(s, minP, maxP, minC, maxC, pStep, tStep);
      op.run();
      double[][] betta = op.getBettaMatrix();
      kv(tag + ".grid_rows", betta.length);
      kv(tag + ".grid_cols", betta[0].length);
      for (int j = 0; j < betta.length; j++) {
        StringBuilder row = new StringBuilder();
        for (int i = 0; i < betta[j].length; i++) {
          if (i > 0) {
            row.append('\t');
          }
          row.append(String.format(Locale.ROOT, "%.17g", betta[j][i]));
        }
        txt(tag + ".betta[" + j + "]", row.toString());
      }
      List<double[]> points = op.getRefinedTransitionPoints();
      kv(tag + ".transitions", points.size());
      for (int k = 0; k < points.size(); k++) {
        double[] point = points.get(k);
        txt(tag + ".transition[" + k + "]",
            String.format(Locale.ROOT, "%.17g\t%.17g\t%.17g", point[0], point[1], point[2]));
      }
      kv(tag + ".cricondenbar_bara", op.getCricondenbar());
      kv(tag + ".cricondentherm_C", op.getCricondentherm());
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName());
      txt(tag + ".message", String.valueOf(ex.getMessage()));
    }
  }

  public static void main(String[] args) {
    String[] binary = {"methane", "n-butane"};
    double[] half = {0.5, 0.5};
    String[] ternary = {"methane", "n-butane", "n-heptane"};
    double[] fourThreeThree = {0.4, 0.3, 0.3};
    String[] pure = {"propane"};
    double[] one = {1.0};

    for (String eos : new String[] {"pr", "srk"}) {
      runVariant("bubbleP_der." + eos + ".mix", system(eos, 300.0, 1.0, binary, half),
          BubblePointPressureFlashDer::new);
      runVariant("bubbleP_der." + eos + ".propane_300K", system(eos, 300.0, 1.0, pure, one),
          BubblePointPressureFlashDer::new);
      runVariant("bubbleP_der." + eos + ".propane_380K", system(eos, 380.0, 1.0, pure, one),
          BubblePointPressureFlashDer::new);
      runVariant("bubbleT_no_der." + eos + ".mix", system(eos, 300.0, 10.0, binary, half),
          BubblePointTemperatureNoDer::new);
      runVariant("bubbleT_no_der." + eos + ".propane_5bar", system(eos, 300.0, 5.0, pure, one),
          BubblePointTemperatureNoDer::new);
      runVariant("bubbleT_no_der." + eos + ".propane_50bar", system(eos, 300.0, 50.0, pure, one),
          BubblePointTemperatureNoDer::new);
      runVariant("dewT_der." + eos + ".mix", system(eos, 300.0, 10.0, binary, half),
          DewPointTemperatureFlashDer::new);
      runVariant("dewT_der." + eos + ".propane_5bar", system(eos, 300.0, 5.0, pure, one),
          DewPointTemperatureFlashDer::new);
      runVariant("dewT_der." + eos + ".propane_50bar", system(eos, 300.0, 50.0, pure, one),
          DewPointTemperatureFlashDer::new);
      runVariant("dewP_hc." + eos + ".mix", system(eos, 300.0, 1.0, binary, half),
          HCdewPointPressureFlash::new);
      runVariant("dewP_hc." + eos + ".propane_300K", system(eos, 300.0, 1.0, pure, one),
          HCdewPointPressureFlash::new);
      runVariant("dewP_hc." + eos + ".propane_380K", system(eos, 380.0, 1.0, pure, one),
          HCdewPointPressureFlash::new);
      runVariant("bubbleP_der." + eos + ".mix_400K", system(eos, 400.0, 1.0, binary, half),
          BubblePointPressureFlashDer::new);
      runVariant("bubbleT_no_der." + eos + ".mix_200bar", system(eos, 300.0, 200.0, binary, half),
          BubblePointTemperatureNoDer::new);
      runVariant("dewT_der." + eos + ".mix_200bar", system(eos, 300.0, 200.0, binary, half),
          DewPointTemperatureFlashDer::new);
      runVariant("dewP_hc." + eos + ".mix_400K", system(eos, 400.0, 1.0, binary, half),
          HCdewPointPressureFlash::new);
      runVariant("bubbleP_der." + eos + ".mix_50bar", system(eos, 300.0, 50.0, binary, half),
          BubblePointPressureFlashDer::new);
      runVariant("bubbleP_der." + eos + ".methane_rich_50bar",
          system(eos, 300.0, 50.0, binary, new double[] {0.8, 0.2}), BubblePointPressureFlashDer::new);
      runVariant("dewP_hc." + eos + ".mix_50bar", system(eos, 300.0, 50.0, binary, half),
          HCdewPointPressureFlash::new);
      runVariant("dewP_hc." + eos + ".mix_100bar", system(eos, 300.0, 100.0, binary, half),
          HCdewPointPressureFlash::new);
      runVariant("dewP_hc." + eos + ".mix_200bar", system(eos, 300.0, 200.0, binary, half),
          HCdewPointPressureFlash::new);
    }

    dispatch("dispatch.bubbleP_der", system("pr", 300.0, 1.0, binary, half), "bubbleP_der");
    dispatch("dispatch.bubbleP_base", system("pr", 300.0, 1.0, binary, half), "bubbleP_base");
    dispatch("dispatch.bubbleT", system("pr", 300.0, 10.0, binary, half), "bubbleT");
    dispatch("dispatch.dewT_der", system("pr", 300.0, 10.0, binary, half), "dewT_der");
    dispatch("dispatch.dewP_hc", system("pr", 300.0, 1.0, binary, half), "dewP_hc");

    betaAt("betaAt.pr.single_phase", "pr", binary, half, 1.0, 100.0);
    betaAt("betaAt.pr.two_phase", "pr", binary, half, 30.0, 0.0);
    betaAt("betaAt.srk.single_phase", "srk", binary, half, 1.0, 100.0);
    betaAt("betaAt.srk.two_phase", "srk", binary, half, 30.0, 0.0);

    grid("grid.pr.methane_nbutane", system("pr", 273.15, 1.0, binary, half), 1.0, 50.0, 5.0,
        -50.0, 100.0, 10.0);
    grid("grid.srk.methane_nbutane_nheptane", system("srk", 273.15, 1.0, ternary, fourThreeThree),
        1.0, 50.0, 5.0, -50.0, 150.0, 10.0);
  }
}
