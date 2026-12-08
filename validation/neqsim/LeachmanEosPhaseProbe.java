package neqsim.thermo.util.leachman;

import java.util.Locale;
import neqsim.thermo.component.ComponentLeachmanEos;
import neqsim.thermo.phase.PhaseLeachmanEos;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemLeachmanEos;
import neqsim.thermo.util.gerg.ReferenceEosLiquidDensitySolver;
import org.netlib.util.StringW;
import org.netlib.util.doubleW;
import org.netlib.util.intW;

/**
 * Captures the Leachman phase surface of NeqSim at the pin for the azoth port.
 *
 * <p>The probe declares the kernel's package so it can read {@code R_L}, {@code M_L}, {@code Tc},
 * {@code Dc} and {@code dPdDsave}, and call the package-private kernel routines. It prints one
 * {@code key\tvalue} row per line at {@code %.17g}; failed states print {@code REFUSED}.
 */
public final class LeachmanEosPhaseProbe {

  private static final String[] PROPERTY_NAMES = {
      "p_kpa", "z", "dpdd", "d2pdd2", "d2pdtd", "dpdt", "u", "h", "s", "cv", "cp", "w", "g", "jt",
      "kappa"
  };

  private LeachmanEosPhaseProbe() {}

  public static void main(String[] args) throws Exception {
    System.out.println("# phase states");
    state("normal_300k_10bar", 300.0, 10.0, "hydrogen", "normal");
    state("para_300k_10bar", 300.0, 10.0, "para-hydrogen", "para");
    state("ortho_300k_10bar", 300.0, 10.0, "ortho-hydrogen", "ortho");
    state("para_triple_point_13_8033k", 13.8033, 0.07042, "para-hydrogen", "para");
    state("normal_13_8k_7042pa", 13.8, 0.07042, "hydrogen", "normal");
    state("para_14_4k_18_8bar", 14.4, 18.8, "para-hydrogen", "para");
    state("para_freezing_state", 14.3982923022496, 18.76432785899884, "para-hydrogen", "para");
    state("normal_supercritical_40k_50bar", 40.0, 50.0, "hydrogen", "normal");
    state("normal_400k_100bar", 400.0, 100.0, "hydrogen", "normal");

    System.out.println("# kernel");
    kernel("normal", 300.0, 1000.0);
    kernel("para", 300.0, 1000.0);
    kernel("ortho", 300.0, 1000.0);
    kernel("para", 13.8033, 7.041);
    kernel("para", 14.4, 1880.0);
    kernel("normal", 13.8, 7.042);
    kernel("normal", 40.0, 5000.0);

    System.out.println("# solver");
    liquidSolver("para_triple_point", "para", 13.8033, 7.042);
    liquidSolver("para_14_4k", "para", 14.4, 1880.0);
    liquidSolver("normal_13_8k", "normal", 13.8, 7.042);
    liquidSolver("normal_20k_100kpa", "normal", 20.0, 100.0);

    System.out.println("# system");
    system("hydrogen", 298.15, 10.0);
    system("para-hydrogen", 13.8033, 0.07041);

    System.out.println("# refused");
    refused("zero_t.gas", () -> {
      PhaseLeachmanEos phase = raw(300.0, 10.0, "hydrogen");
      phase.setTemperature(0.0);
      phase.init(1.0, 1, 2, PhaseType.GAS, 1.0);
    });
    refused("zero_p.gas", () -> {
      PhaseLeachmanEos phase = raw(20.0, 10.0, "hydrogen");
      phase.setPressure(0.0);
      phase.init(1.0, 1, 2, PhaseType.GAS, 1.0);
    });
    refused("para_no_liquid_root_low", () -> {
      PhaseLeachmanEos phase = build(20.0, 0.001, "para-hydrogen", PhaseType.LIQUID);
      new NeqSimLeachman(phase, "para").getMolarDensity();
    });
    refused("para_no_liquid_root_high", () -> {
      PhaseLeachmanEos phase = build(20.0, 1.0e9, "para-hydrogen", PhaseType.LIQUID);
      new NeqSimLeachman(phase, "para").getMolarDensity();
    });
  }

  private static PhaseLeachmanEos raw(double tK, double pBar, String name) throws Exception {
    SystemLeachmanEos system = new SystemLeachmanEos(tK, pBar, name, false);
    system.init(0);
    PhaseLeachmanEos phase = (PhaseLeachmanEos) system.getPhase(0);
    phase.setTemperature(tK);
    phase.setPressure(pBar);
    return phase;
  }

  private static PhaseLeachmanEos build(double tK, double pBar, String name, PhaseType pt)
      throws Exception {
    PhaseLeachmanEos phase = raw(tK, pBar, name);
    phase.init(1.0, 1, 2, pt, 1.0);
    return phase;
  }

  private static void state(String id, double tK, double pBar, String name, String isomer)
      throws Exception {
    System.out.println("# state " + id + " T=" + tK + " K P=" + pBar + " bara " + name);
    for (PhaseType pt : new PhaseType[] {PhaseType.GAS, PhaseType.LIQUID}) {
      String label = id + "." + (pt == PhaseType.LIQUID ? "liquid" : "gas");
      try {
        PhaseLeachmanEos phase = build(tK, pBar, name, pt);
        report(label, phase, isomer, tK, pBar);
      } catch (Throwable t) {
        printRefused(label, t);
      }
    }
  }

  private static void report(String label, PhaseLeachmanEos phase, String isomer, double tK,
      double pBar) throws Exception {
    NeqSimLeachman model = new NeqSimLeachman(phase, isomer);
    double[] props = phase.getProperties_Leachman();
    double molarDensity = model.getMolarDensity();
    doubleW[] a0 = model.getAlpha0_Leachman();
    doubleW[][] ar = model.getAlphares_Leachman();

    row(label + ".T_input", tK);
    row(label + ".P_input_bar", pBar);
    row(label + ".P_phase_bar", phase.getPressure());
    row(label + ".liquid_requested", phase.isLiquidRootRequested() ? 1.0 : 0.0);
    row(label + ".phase_type_ordinal", phase.getType().ordinal());
    row(label + ".phase_z", phase.getZ());
    row(label + ".molar_density_mol_per_l", molarDensity);
    row(label + ".density_kg_m3", phase.getDensity());
    row(label + ".molar_mass_kg_per_mol", phase.getMolarMass());
    row(label + ".molar_volume_internal",
        phase.molarVolume(phase.getPressure(), phase.getTemperature(), 0.0, 0.0, phase.getType()));
    row(label + ".molar_volume_m3_per_mol", 1.0e-3 / molarDensity);
    for (int i = 0; i < PROPERTY_NAMES.length; i++) {
      row(label + ".props." + PROPERTY_NAMES[i], props[i]);
    }
    for (int i = 0; i < a0.length; i++) {
      row(label + ".a0." + i, a0[i].val);
    }
    for (int i = 0; i < ar.length; i++) {
      for (int j = 0; j < ar[i].length; j++) {
        row(label + ".ar." + i + "." + j, ar[i][j].val);
      }
    }
    row(label + ".model_pressure_kpa", model.getPressure());
    row(label + ".model_density_kg_m3", model.getDensity());
    row(label + ".dPdT_Vn", phase.getdPdTVn());
    row(label + ".dP_dV_Tn", phase.getdPdVTn());
    row(label + ".dP_drho", phase.getdPdrho());
    row(label + ".jt_k_per_bar", phase.getJouleThomsonCoefficient());
    row(label + ".get_kappa", phase.getKappa());
    row(label + ".sound_speed", phase.getSoundSpeed());
    row(label + ".calc_pressure", phase.calcPressure());
    row(label + ".calc_pressure_dV", phase.calcPressuredV());
    row(label + ".enthalpy_total", phase.getEnthalpy());
    row(label + ".gibbs_total", phase.getGibbsEnergy());

    ComponentLeachmanEos component = (ComponentLeachmanEos) phase.getComponent(0);
    double phi = component.fugcoef(phase);
    row(label + ".component.fugcoef", phi);
    row(label + ".component.ln_fugcoef", Math.log(phi));
    row(label + ".component.dFdN",
        component.dFdN(phase, phase.getNumberOfComponents(), phase.getTemperature(),
            phase.getPressure()));
    row(label + ".component.calca", component.calca());
    row(label + ".component.calcb", component.calcb());
    row(label + ".component.alpha", component.alpha(phase.getTemperature()));
    row(label + ".component.diffaT", component.diffaT(phase.getTemperature()));
    row(label + ".component.diffdiffaT", component.diffdiffaT(phase.getTemperature()));
    row(label + ".component.volume_correction", component.getVolumeCorrection());
  }

  private static void kernel(String type, double tK, double pKpa) {
    String label = "kernel." + type + "." + tK + "k." + pKpa + "kpa";
    Leachman leachman = new Leachman();
    leachman.SetupLeachman(type);
    row(label + ".R_L", leachman.R_L);
    row(label + ".M_L", leachman.M_L);
    row(label + ".Tc", leachman.Tc);
    row(label + ".Dc_mol_per_l", leachman.Dc);
    for (int flag : new int[] {0, 2}) {
      doubleW density = new doubleW(0.0);
      intW ierr = new intW(0);
      StringW herr = new StringW("");
      leachman.DensityLeachman(flag, tK, pKpa, density, ierr, herr);
      row(label + ".flag" + flag + ".density_mol_per_l", density.val);
      row(label + ".flag" + flag + ".ierr", ierr.val);
      System.out.println(label + ".flag" + flag + ".herr\t" + herr.val);
      doubleW pressure = new doubleW(0.0);
      doubleW z = new doubleW(0.0);
      leachman.PressureLeachman(tK, density.val, pressure, z);
      row(label + ".flag" + flag + ".pressure_kpa", pressure.val);
      row(label + ".flag" + flag + ".z", z.val);
      row(label + ".flag" + flag + ".dpdd_kpa_per_mol_l", leachman.dPdDsave);
      doubleW p = new doubleW(0.0);
      doubleW zp = new doubleW(0.0);
      doubleW dpdd = new doubleW(0.0);
      doubleW d2pdd2 = new doubleW(0.0);
      doubleW d2pdtd = new doubleW(0.0);
      doubleW dpdt = new doubleW(0.0);
      doubleW u = new doubleW(0.0);
      doubleW h = new doubleW(0.0);
      doubleW s = new doubleW(0.0);
      doubleW cv = new doubleW(0.0);
      doubleW cp = new doubleW(0.0);
      doubleW w = new doubleW(0.0);
      doubleW g = new doubleW(0.0);
      doubleW jt = new doubleW(0.0);
      doubleW kappa = new doubleW(0.0);
      doubleW a = new doubleW(0.0);
      leachman.propertiesLeachman(tK, density.val, p, zp, dpdd, d2pdd2, d2pdtd, dpdt, u, h, s, cv,
          cp, w, g, jt, kappa, a);
      double[] values = {p.val, zp.val, dpdd.val, d2pdd2.val, d2pdtd.val, dpdt.val, u.val, h.val,
          s.val, cv.val, cp.val, w.val, g.val, jt.val, kappa.val, a.val};
      String[] names = {"p_kpa", "z", "dpdd", "d2pdd2", "d2pdtd", "dpdt", "u", "h", "s", "cv", "cp",
          "w", "g", "jt", "kappa", "A"};
      for (int i = 0; i < values.length; i++) {
        row(label + ".flag" + flag + ".props." + names[i], values[i]);
      }
    }
  }

  private static void liquidSolver(String label, String type, double tK, double pKpa) {
    Leachman leachman = new Leachman();
    leachman.SetupLeachman(type);
    double minimum = leachman.Dc * (1.0 + 1.0e-8);
    double maximum = Math.max(4.0 * leachman.Dc, 1.5 * 45.0);
    doubleW pressure = new doubleW(0.0);
    doubleW z = new doubleW(0.0);
    double candidate = ReferenceEosLiquidDensitySolver.solve(pKpa, density -> {
      leachman.PressureLeachman(tK, density, pressure, z);
      return pressure.val;
    }, () -> leachman.dPdDsave, minimum, maximum);
    row("solver." + label + ".candidate", candidate);
    double residual = pressureResidual(leachman, tK, candidate, pKpa);
    row("solver." + label + ".residual", residual);
    row("solver." + label + ".slope", leachman.dPdDsave);
    double scanned = scanLiquidRoot(leachman, tK, pKpa, minimum, maximum);
    row("solver." + label + ".scan_root", scanned);
  }

  private static double pressureResidual(Leachman leachman, double tK, double density,
      double targetKpa) {
    doubleW pressure = new doubleW(0.0);
    doubleW z = new doubleW(0.0);
    leachman.PressureLeachman(tK, density, pressure, z);
    return pressure.val - targetKpa;
  }

  private static double scanLiquidRoot(Leachman leachman, double tK, double targetKpa,
      double minimum, double maximum) {
    double step = (maximum - minimum) / 2000.0;
    double upper = maximum;
    double upperResidual = pressureResidual(leachman, tK, upper, targetKpa);
    for (int interval = 0; interval < 2000; interval++) {
      double lower = upper - step;
      double lowerResidual = pressureResidual(leachman, tK, lower, targetKpa);
      if (Double.isFinite(upperResidual) && Double.isFinite(lowerResidual)
          && haveOppositeSigns(upperResidual, lowerResidual)) {
        double root = bisect(leachman, tK, targetKpa, lower, upper, lowerResidual, upperResidual);
        pressureResidual(leachman, tK, root, targetKpa);
        if (leachman.dPdDsave > 0.0) {
          return root;
        }
      }
      upper = lower;
      upperResidual = lowerResidual;
    }
    return Double.NaN;
  }

  private static double bisect(Leachman leachman, double tK, double targetKpa, double lower,
      double upper, double lowerResidual, double upperResidual) {
    double tolerance = Math.max(1.0e-10, Math.abs(targetKpa) * 1.0e-10);
    for (int iteration = 0; iteration < 100; iteration++) {
      double middle = 0.5 * (lower + upper);
      double middleResidual = pressureResidual(leachman, tK, middle, targetKpa);
      if (Math.abs(middleResidual) <= tolerance || Math.abs(upper - lower) <= 1.0e-12) {
        return middle;
      }
      if (haveOppositeSigns(lowerResidual, middleResidual)) {
        upper = middle;
        upperResidual = middleResidual;
      } else {
        lower = middle;
        lowerResidual = middleResidual;
      }
    }
    return 0.5 * (lower + upper);
  }

  private static boolean haveOppositeSigns(double a, double b) {
    return (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0);
  }

  private static void system(String name, double tK, double pBar) throws Exception {
    SystemLeachmanEos system = new SystemLeachmanEos(tK, pBar, name, false);
    system.init(0);
    String label = "system." + name;
    row(label + ".phase_count", system.getNumberOfPhases());
    row(label + ".first_phase_is_leachman",
        system.getPhase(0) instanceof PhaseLeachmanEos ? 1.0 : 0.0);
    System.out.println(label + ".component_name\t"
        + system.getPhase(0).getComponent(0).getComponentName());
    System.out.println(label + ".phase_class\t" + system.getPhase(0).getClass().getName());
    try {
      system.addComponent("methane", 1.0);
      System.out.println("REFUSED\t" + label + ".methane_add\tno_exception");
    } catch (Throwable t) {
      printRefused(label + ".methane_add", t);
    }
  }

  private static void refused(String label, Action action) {
    try {
      action.run();
      System.out.println("NO_REFUSAL\t" + label + "\tno_exception");
    } catch (Throwable t) {
      printRefused(label, t);
    }
  }

  private static void printRefused(String label, Throwable t) {
    String message = String.valueOf(t.getMessage()).replace('\t', ' ').replace('\n', ' ');
    System.out.println("REFUSED\t" + label + "\t" + t.getClass().getName() + "\t" + message);
  }

  private static void row(String key, double value) {
    System.out.println(key + "\t" + String.format(Locale.ROOT, "%.17g", value));
  }

  @FunctionalInterface
  private interface Action {
    void run() throws Exception;
  }
}
