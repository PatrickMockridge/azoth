// NeqSim's criconden refinements and HC dew pressure, at 588eeac.
//
//     javac -proc:none -cp neqsim-588eeac.jar -d . Criconden.java
//     java -cp .:neqsim-588eeac.jar neqsim.thermodynamicoperations.flashops.saturationops.Criconden
//
// The probe declares NeqSim's `flashops.saturationops` package because
// `WilsonSaturationEstimate` is package-private and its dew-pressure estimate is what
// `HCdewPointPressureFlash` retries from. The measured facts, at the pin:
//
//   - `calcPTphaseEnvelope(1.0)` returns the scanned extrema and the phase compositions
//     at each. `calcCricoP` / `calcCricoT` seed `CricondenBarFlash` / `CricondenThermFlash`
//     from them; both call `EnvelopeExtremum.refine`, the bordered-continuation corrector
//     added by upstream #5474.
//   - `HCdewPointPressureFlash` runs `DewPointPressureFlash`, retries once from
//     `WilsonSaturationEstimate.dewPressure` when the first run is supercritical, and
//     restores the initial pressure when the retry is supercritical too.
//   - `ThermodynamicOperations.calcCricondenBar` is the `saturationops.CricondenbarFlash`
//     entry: a trace, then the same `calcCricoP` refinement.
//
// Every value is printed at full precision and with a stable key, so a pin move can be
// diffed rather than re-read. The phase state is printed after `init(3)`, which is what the
// classes themselves leave behind.

package neqsim.thermodynamicoperations.flashops.saturationops;

import java.util.Arrays;
import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class Criconden {

  private Criconden() {}

  static void section(String name) {
    System.out.printf("%n=== %s%n", name);
  }

  static void kv(String key, double value) {
    System.out.printf(Locale.ROOT, "%-64s %.17g%n", key, value);
  }

  static void txt(String key, String value) {
    System.out.printf("%-64s %s%n", key, value);
  }

  static SystemInterface fluid(String eos, double tK, double pBar, String[] names, double[] z) {
    SystemInterface system = eos.equals("srk") ? new SystemSrkEos(tK, pBar) : new SystemPrEos(tK, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule("classic");
    if (eos.equals("pr")) {
      system.setAttractiveTerm(1);
    }
    return system;
  }

  static void printState(String tag, SystemInterface system) {
    system.init(3);
    kv(tag + ".T_K", system.getTemperature());
    kv(tag + ".P_bara", system.getPressure());
    kv(tag + ".phases", system.getNumberOfPhases());
    kv(tag + ".system_beta", system.getBeta());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      txt(tag + ".phase" + p + ".type", phase.getType().toString());
      kv(tag + ".phase" + p + ".beta", phase.getBeta());
      kv(tag + ".phase" + p + ".molar_volume", phase.getMolarVolume());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        String name = phase.getComponent(i).getName();
        kv(tag + ".phase" + p + ".x." + name, phase.getComponent(i).getx());
        kv(tag + ".phase" + p + ".K." + name, phase.getComponent(i).getK());
      }
    }
  }

  /// `EnvelopeExtremum.seedFugacityError`'s tie: both root assignments at the seed, with
  /// the molar volumes and compositions the class compares.
  static void seedTie(
      String tag, String eos, String[] names, double[] z, double[] point, double[] x, double[] y) {
    SystemInterface trial = fluid(eos, point[0], point[1], names, z);
    trial.init(0);
    int n = trial.getPhase(0).getNumberOfComponents();
    double beta = 1.0 - 1e-10;
    double xDistance = 0.0;
    double yDistance = 0.0;
    for (int i = 0; i < n; i++) {
      double k = y[i] / x[i];
      trial.getPhase(0).getComponent(i).setK(k);
      trial.getPhase(1).getComponent(i).setK(k);
      xDistance += Math.abs(x[i] - z[i]);
      yDistance += Math.abs(y[i] - z[i]);
    }
    if (Math.min(beta, 1.0 - beta) < 1e-8) {
      beta = yDistance < xDistance ? Math.max(beta, 1.0 - beta) : Math.min(beta, 1.0 - beta);
    }
    trial.setBeta(beta);
    trial.calc_x_y();
    for (boolean gasFirst : new boolean[] {true, false}) {
      SystemInterface state = trial.clone();
      state.setPhaseType(0, gasFirst ? PhaseType.GAS : PhaseType.OIL);
      state.setPhaseType(1, gasFirst ? PhaseType.OIL : PhaseType.GAS);
      state.init(1);
      double error = 0.0;
      for (int i = 0; i < n; i++) {
        if (z[i] > 0.0) {
          double residual = Math.log(state.getPhase(0).getComponent(i).getK())
              + state.getPhase(0).getComponent(i).getLogFugacityCoefficient()
              - state.getPhase(1).getComponent(i).getLogFugacityCoefficient();
          error += residual * residual;
        }
      }
      String side = gasFirst ? "gas" : "liquid";
      kv(tag + ".tie.beta", beta);
      kv(tag + ".tie." + side + ".error", error);
      kv(tag + ".tie." + side + ".v0", state.getPhase(0).getMolarVolume());
      kv(tag + ".tie." + side + ".v1", state.getPhase(1).getMolarVolume());
      for (int i = 0; i < n; i++) {
        String name = state.getPhase(0).getComponent(i).getName();
        kv(tag + ".tie." + side + ".x0." + name, state.getPhase(0).getComponent(i).getx());
        kv(tag + ".tie." + side + ".x1." + name, state.getPhase(1).getComponent(i).getx());
      }
    }
  }

  /// The `DewPointPressureFlash` loop's first state: phase 0 is the feed (vapour) and
  /// phase 1 the same composition split by K = 1, which is what `init(0)` leaves.
  static void dewFirst(String tag, String eos, double tK, double pBar, String[] names, double[] z) {
    section(tag);
    SystemInterface state = fluid(eos, tK, pBar, names, z);
    try {
      state.init(0);
      state.setBeta(0, 1.0 - 1e-10);
      state.setBeta(1, 1e-10);
      state.setNumberOfPhases(2);
      for (int i = 0; i < names.length; i++) {
        state.getPhase(0).getComponent(i).setx(z[i]);
        state.getPhase(1).getComponent(i).setx(z[i]);
      }
      state.getPhase(1).normalize();
      state.init(1);
      kv(tag + ".P_bara", state.getPressure());
      for (int p = 0; p < 2; p++) {
        txt(tag + ".phase" + p + ".type", state.getPhase(p).getType().toString());
        kv(tag + ".phase" + p + ".Z", state.getPhase(p).getZ());
        kv(tag + ".phase" + p + ".molar_volume", state.getPhase(p).getMolarVolume());
        for (int i = 0; i < names.length; i++) {
          kv(tag + ".phase" + p + ".lnphi." + names[i],
              state.getPhase(p).getComponent(i).getLogFugacityCoefficient());
          kv(tag + ".phase" + p + ".x." + names[i], state.getPhase(p).getComponent(i).getx());
        }
      }
      for (int i = 0; i < names.length; i++) {
        kv(tag + ".k." + names[i],
            Math.exp(state.getPhase(1).getComponent(i).getLogFugacityCoefficient()
                - state.getPhase(0).getComponent(i).getLogFugacityCoefficient()));
      }
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName());
      txt(tag + ".message", String.valueOf(ex.getMessage()));
    }
  }

  static void refine(String tag, String eos, String[] names, double[] z) {
    section(tag);
    SystemInterface system;
    try {
      system = fluid(eos, 273.15, 1.0, names, z);
    } catch (Throwable ex) {
      txt(tag + ".build.error", ex.getClass().getSimpleName());
      txt(tag + ".build.message", String.valueOf(ex.getMessage()));
      return;
    }
    ThermodynamicOperations ops = new ThermodynamicOperations(system);
    double[] bar;
    double[] therm;
    double[] barX;
    double[] barY;
    double[] thermX;
    double[] thermY;
    try {
      ops.calcPTphaseEnvelope(1.0);
      bar = (double[]) ops.get("cricondenbar");
      therm = (double[]) ops.get("cricondentherm");
      barX = (double[]) ops.get("cricondenbarX");
      barY = (double[]) ops.get("cricondenbarY");
      thermX = (double[]) ops.get("cricondenthermX");
      thermY = (double[]) ops.get("cricondenthermY");
    } catch (Throwable ex) {
      txt(tag + ".trace.error", ex.getClass().getSimpleName());
      txt(tag + ".trace.message", String.valueOf(ex.getMessage()));
      return;
    }
    kv(tag + ".seed.bar.T_K", bar[0]);
    kv(tag + ".seed.bar.P_bara", bar[1]);
    kv(tag + ".seed.bar.x_len", barX.length);
    kv(tag + ".seed.bar.y_len", barY.length);
    txt(tag + ".seed.bar.x", Arrays.toString(barX));
    txt(tag + ".seed.bar.y", Arrays.toString(barY));
    seedTie(tag, eos, names, z, bar, barX, barY);
    kv(tag + ".seed.therm.T_K", therm[0]);
    kv(tag + ".seed.therm.P_bara", therm[1]);
    kv(tag + ".seed.therm.x_len", thermX.length);
    kv(tag + ".seed.therm.y_len", thermY.length);
    txt(tag + ".seed.therm.x", Arrays.toString(thermX));
    txt(tag + ".seed.therm.y", Arrays.toString(thermY));

    double[] barRefined = {bar[0], bar[1], 0.0};
    double[] barXRefined = barX.clone();
    double[] barYRefined = barY.clone();
    try {
      ops.calcCricoP(barRefined, barXRefined, barYRefined);
      kv(tag + ".refined.bar.T_K", barRefined[0]);
      kv(tag + ".refined.bar.P_bara", barRefined[1]);
      txt(tag + ".refined.bar.x", Arrays.toString(barXRefined));
      txt(tag + ".refined.bar.y", Arrays.toString(barYRefined));
      printState(tag + ".refined.bar.state", system);
    } catch (Throwable ex) {
      txt(tag + ".refined.bar.error", ex.getClass().getSimpleName());
      txt(tag + ".refined.bar.message", String.valueOf(ex.getMessage()));
    }

    double[] thermRefined = {therm[0], therm[1], 0.0};
    double[] thermXRefined = thermX.clone();
    double[] thermYRefined = thermY.clone();
    try {
      ops.calcCricoT(thermRefined, thermXRefined, thermYRefined);
      kv(tag + ".refined.therm.T_K", thermRefined[0]);
      kv(tag + ".refined.therm.P_bara", thermRefined[1]);
      txt(tag + ".refined.therm.x", Arrays.toString(thermXRefined));
      txt(tag + ".refined.therm.y", Arrays.toString(thermYRefined));
      printState(tag + ".refined.therm.state", system);
    } catch (Throwable ex) {
      txt(tag + ".refined.therm.error", ex.getClass().getSimpleName());
      txt(tag + ".refined.therm.message", String.valueOf(ex.getMessage()));
    }
  }

  static void cricondenBar(String tag, String eos, String[] names, double[] z) {
    section(tag);
    SystemInterface system;
    try {
      system = fluid(eos, 273.15, 1.0, names, z);
    } catch (Throwable ex) {
      txt(tag + ".build.error", ex.getClass().getSimpleName());
      return;
    }
    ThermodynamicOperations ops = new ThermodynamicOperations(system);
    try {
      double pressure = ops.calcCricondenBar();
      kv(tag + ".P_bara", pressure);
      kv(tag + ".T_K", system.getTemperature());
      printState(tag + ".state", system);
    } catch (Throwable ex) {
      txt(tag + ".error", ex.getClass().getSimpleName());
      txt(tag + ".message", String.valueOf(ex.getMessage()));
    }
  }

  static void hcDew(String tag, String eos, double tK, double pBar, String[] names, double[] z) {
    section(tag);
    SystemInterface first;
    try {
      first = fluid(eos, tK, pBar, names, z);
    } catch (Throwable ex) {
      txt(tag + ".build.error", ex.getClass().getSimpleName());
      return;
    }
    kv(tag + ".initial.T_K", first.getTemperature());
    kv(tag + ".initial.P_bara", first.getPressure());
    kv(tag + ".components", names.length);
    try {
      DewPointPressureFlash dew = new DewPointPressureFlash(first);
      dew.run();
      kv(tag + ".first.supercritical", dew.isSuperCritical() ? 1.0 : 0.0);
      kv(tag + ".first.P_bara", first.getPressure());
      if (dew.isSuperCritical() && names.length > 1) {
        kv(tag + ".first.wilson_estimate_bara", WilsonSaturationEstimate.dewPressure(first));
      }
      printState(tag + ".first", first);
    } catch (Throwable ex) {
      txt(tag + ".first.error", ex.getClass().getSimpleName());
      txt(tag + ".first.message", String.valueOf(ex.getMessage()));
      kv(tag + ".first.P_bara_left", first.getPressure());
      kv(tag + ".first.T_K_left", first.getTemperature());
    }

    SystemInterface hc;
    try {
      hc = fluid(eos, tK, pBar, names, z);
    } catch (Throwable ex) {
      txt(tag + ".hc.build.error", ex.getClass().getSimpleName());
      return;
    }
    try {
      HCdewPointPressureFlash op = new HCdewPointPressureFlash(hc);
      op.run();
      kv(tag + ".hc.supercritical", op.isSuperCritical() ? 1.0 : 0.0);
      kv(tag + ".hc.P_bara", hc.getPressure());
      printState(tag + ".hc", hc);
    } catch (Throwable ex) {
      txt(tag + ".hc.error", ex.getClass().getSimpleName());
      txt(tag + ".hc.message", String.valueOf(ex.getMessage()));
      kv(tag + ".hc.P_bara_left", hc.getPressure());
      kv(tag + ".hc.T_K_left", hc.getTemperature());
    }
  }

  static void filtered() {
    String tag = "criconden.pr.filtered";
    section(tag);
    String[] names = {"methane", "n-butane", "n-heptane"};
    double[] z = {0.5, 0.5, 0.0};
    SystemInterface system;
    try {
      system = fluid("pr", 273.15, 1.0, names, z);
    } catch (Throwable ex) {
      txt(tag + ".build.error", ex.getClass().getSimpleName());
      txt(tag + ".build.message", String.valueOf(ex.getMessage()));
      return;
    }
    ThermodynamicOperations ops = new ThermodynamicOperations(system);
    double[] bar;
    double[] barX;
    double[] barY;
    try {
      ops.calcPTphaseEnvelope(1.0);
      bar = (double[]) ops.get("cricondenbar");
      barX = (double[]) ops.get("cricondenbarX");
      barY = (double[]) ops.get("cricondenbarY");
    } catch (Throwable ex) {
      txt(tag + ".trace.error", ex.getClass().getSimpleName());
      txt(tag + ".trace.message", String.valueOf(ex.getMessage()));
      return;
    }
    kv(tag + ".seed.T_K", bar[0]);
    kv(tag + ".seed.P_bara", bar[1]);
    kv(tag + ".seed.x_len", barX.length);
    kv(tag + ".seed.y_len", barY.length);
    txt(tag + ".seed.x", Arrays.toString(barX));
    txt(tag + ".seed.y", Arrays.toString(barY));
    double[] refined = {bar[0], bar[1], 0.0};
    double[] xRefined = barX.clone();
    double[] yRefined = barY.clone();
    try {
      ops.calcCricoP(refined, xRefined, yRefined);
      kv(tag + ".refined.T_K", refined[0]);
      kv(tag + ".refined.P_bara", refined[1]);
      txt(tag + ".refined.x", Arrays.toString(xRefined));
      txt(tag + ".refined.y", Arrays.toString(yRefined));
      printState(tag + ".refined.state", system);
    } catch (Throwable ex) {
      txt(tag + ".refined.error", ex.getClass().getSimpleName());
      txt(tag + ".refined.message", String.valueOf(ex.getMessage()));
    }
  }

  public static void main(String[] args) {
    String[] binary = {"methane", "n-butane"};
    double[] half = {0.5, 0.5};
    String[] ternary = {"methane", "n-butane", "n-heptane"};
    double[] fourThreeThree = {0.4, 0.3, 0.3};
    String[] condensate = {"methane", "ethane", "propane", "n-butane", "n-pentane"};
    double[] condensateMoles = {0.80, 0.10, 0.05, 0.03, 0.02};
    String[] propane = {"propane"};
    double[] one = {1.0};

    refine("criconden.pr.binary", "pr", binary, half);
    refine("criconden.pr.ternary", "pr", ternary, fourThreeThree);
    refine("criconden.srk.condensate", "srk", condensate, condensateMoles);
    cricondenBar("cricondenbar.pr.binary", "pr", binary, half);
    cricondenBar("cricondenbar.pr.ternary", "pr", ternary, fourThreeThree);
    cricondenBar("cricondenbar.srk.condensate", "srk", condensate, condensateMoles);

    dewFirst("dewfirst.pr.binary_300K_1bar", "pr", 300.0, 1.0, binary, half);
    dewFirst("dewfirst.pr.binary_300K_50bar", "pr", 300.0, 50.0, binary, half);
    hcDew("hcdew.pr.binary_300K_1bar", "pr", 300.0, 1.0, binary, half);
    hcDew("hcdew.pr.binary_300K_50bar", "pr", 300.0, 50.0, binary, half);
    hcDew("hcdew.pr.binary_300K_100bar", "pr", 300.0, 100.0, binary, half);
    hcDew("hcdew.pr.binary_300K_200bar", "pr", 300.0, 200.0, binary, half);
    hcDew("hcdew.pr.binary_400K_1bar", "pr", 400.0, 1.0, binary, half);
    hcDew("hcdew.pr.propane_300K_1bar", "pr", 300.0, 1.0, propane, one);
    hcDew("hcdew.pr.propane_380K_1bar", "pr", 380.0, 1.0, propane, one);
    filtered();
  }
}
