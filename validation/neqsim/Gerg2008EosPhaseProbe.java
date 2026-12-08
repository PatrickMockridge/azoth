package neqsim.thermo.util.gerg;

import java.util.function.DoubleUnaryOperator;
import neqsim.thermo.component.ComponentGERG2008Eos;
import neqsim.thermo.phase.PhaseGERG2008Eos;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemGERG2008Eos;
import org.netlib.util.StringW;
import org.netlib.util.doubleW;
import org.netlib.util.intW;

// The GERG-2008 phase surface at the pin: both density roots, the 15-property set, the
// fugacity coefficients by composition perturbation, and the liquid-density solver.
//
// `PhaseGERG2008Eos.init` chooses the root from the phase type (LIQUID|OIL|AQUEOUS -> the
// high-density root), and the fugacity is a centred or one-sided difference of n*alpha^R at
// constant molar density. The probe is in the class's package because `phaseDensity`,
// `DensityGERG` and the `dPdDsave` slope supplier are package-private.
//
//   javac -proc:none -cp neqsim-588eeac.jar -d /tmp/azoth-probes \
//     validation/neqsim/Gerg2008EosPhaseProbe.java
//   java -cp /tmp/azoth-probes:validation/neqsim/neqsim-588eeac.jar \
//     neqsim.thermo.util.gerg.Gerg2008EosPhaseProbe > captures/gerg2008_eos_phase_probe.tsv

public class Gerg2008EosPhaseProbe {

  public static void main(String[] args) {
    System.out.println("# phase states");
    state("pure_methane_298k_10bar", 298.15, 10.0, GERG2008Type.STANDARD,
        new String[] {"methane"}, new double[] {1.0});
    state("methane_hydrogen_298k_10bar", 298.15, 10.0, GERG2008Type.STANDARD,
        new String[] {"methane", "hydrogen"}, new double[] {0.85, 0.15});
    state("methane_ethane_298k_10bar", 298.15, 10.0, GERG2008Type.STANDARD,
        new String[] {"methane", "ethane"}, new double[] {0.8, 0.2});
    state("methane_co2_ethane_293k_50bar", 293.15, 50.0, GERG2008Type.STANDARD,
        new String[] {"methane", "CO2", "ethane"}, new double[] {0.7, 0.2, 0.1});
    state("methane_ethane_230k_1_8mpa", 230.0, 18.0, GERG2008Type.STANDARD,
        new String[] {"methane", "ethane"}, new double[] {0.5, 0.5});
    state("methane_ethane_180k_0_5mpa", 180.0, 5.0, GERG2008Type.STANDARD,
        new String[] {"methane", "ethane"}, new double[] {0.5, 0.5});
    state("rich_natural_gas_180k_3_8mpa", 180.0, 38.0, GERG2008Type.STANDARD,
        new String[] {"methane", "ethane", "propane", "n-butane", "nitrogen"},
        new double[] {0.9, 0.06, 0.025, 0.01, 0.005});
    state("co2_hydrogen_245k_6_8mpa", 245.0, 68.0, GERG2008Type.STANDARD,
        new String[] {"CO2", "hydrogen"}, new double[] {0.9677, 0.0323});
    state("n_butane_298k_10bar", 298.15, 10.0, GERG2008Type.STANDARD,
        new String[] {"n-butane"}, new double[] {1.0});
    state("n_butane_298k_100bar", 298.15, 100.0, GERG2008Type.STANDARD,
        new String[] {"n-butane"}, new double[] {1.0});
    state("methane_hydrogen_298k_10bar_h2", 298.15, 10.0, GERG2008Type.HYDROGEN_ENHANCED,
        new String[] {"methane", "hydrogen"}, new double[] {0.85, 0.15});
    state("methane_ammonia_300k_5bar_nh3", 300.0, 5.0, GERG2008Type.AMMONIA_EXTENDED,
        new String[] {"methane", "ammonia"}, new double[] {0.9, 0.1});
    state("pure_ammonia_300k_5bar_nh3", 300.0, 5.0, GERG2008Type.AMMONIA_EXTENDED,
        new String[] {"ammonia"}, new double[] {1.0});
    state("methane_co2_trace_ethane_293k_50bar", 293.15, 50.0, GERG2008Type.STANDARD,
        new String[] {"methane", "CO2", "ethane"}, new double[] {0.7999999, 0.2, 0.0000001});
    state("pure_methane_500k_5bar_liquid", 500.0, 5.0, GERG2008Type.STANDARD,
        new String[] {"methane"}, new double[] {1.0});

    System.out.println("# liquid density solver");
    solver();
  }

  private static void state(
      String id, double tBar, double pBar, GERG2008Type type, String[] names, double[] z) {
    System.out.printf("# state %s T=%.17g P=%.17g model=%s%n", id, tBar, pBar, type);
    SystemGERG2008Eos system = new SystemGERG2008Eos(tBar, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    if (type != GERG2008Type.STANDARD) {
      system.setGergModelType(type);
    }
    system.init(0);
    PhaseGERG2008Eos phase = (PhaseGERG2008Eos) system.getPhase(0);
    report(id + ".gas", phase, type, PhaseType.GAS);
    report(id + ".liquid", phase, type, PhaseType.LIQUID);
  }

  private static void report(String label, PhaseGERG2008Eos phase, GERG2008Type type, PhaseType pt) {
    try {
      double n = phase.getNumberOfMolesInPhase();
      int nc = phase.getNumberOfComponents();
      phase.init(n, nc, 1, pt, 1.0);

      System.out.printf("%s.phase_type\t%s%n", label, phase.getType());
      NeqSimGERG2008 gerg = new NeqSimGERG2008(phase, type);
      row(label + ".molar_density", gerg.getMolarDensity());
      row(label + ".density_kg_m3", phase.getDensity_GERG2008());
      row(label + ".molar_mass", phase.getMolarMass());

      double[] props = phase.getProperties_GERG2008();
      String[] names = {"pressure", "z", "dpdd", "d2pdd2", "d2pdtd", "dpdt", "u", "h", "s",
          "cv", "cp", "w", "g", "jt", "kappa"};
      for (int i = 0; i < props.length; i++) {
        row(label + ".props." + names[i], props[i]);
      }

      row(label + ".get_z", phase.getZ());
      row(label + ".molar_volume", phase.molarVolume(phase.getPressure(),
          phase.getTemperature(), 0.0, 0.0, pt));
      row(label + ".dP_dT_Vn", phase.getdPdTVn());
      row(label + ".dP_dV_Tn", phase.getdPdVTn());
      row(label + ".dP_drho", phase.getdPdrho());
      row(label + ".h_res_molar", phase.getHresTP() / n);
      row(label + ".g_res_molar", phase.getGresTP() / n);
      row(label + ".jt_k_per_bar", phase.getJouleThomsonCoefficient());
      row(label + ".get_kappa", phase.getKappa());
      row(label + ".sound_speed", phase.getSoundSpeed());
      row(label + ".calc_pressure", phase.calcPressure());
      row(label + ".calc_pressure_dV", phase.calcPressuredV());

      for (int k = 0; k < nc; k++) {
        row(label + ".ln_phi[" + k + "]", phase.getLogFugacityCoefficient(k));
        row(label + ".mu_res[" + k + "]", phase.getResidualChemicalPotential(k));
        row(label + ".fugcoef[" + k + "]", phase.getComponent(k).fugcoef(phase));
        row(label + ".log_fugcoef_field[" + k + "]",
            phase.getComponent(k).getLogFugacityCoefficient());
        row(label + ".dFdN[" + k + "]",
            ((ComponentGERG2008Eos) phase.getComponent(k))
                .dFdN(phase, nc, phase.getTemperature(), phase.getPressure()));
      }

      ComponentGERG2008Eos component = (ComponentGERG2008Eos) phase.getComponent(0);
      row(label + ".component.calca", component.calca());
      row(label + ".component.calcb", component.calcb());
      row(label + ".component.alpha", component.alpha(phase.getTemperature()));
      row(label + ".component.diffaT", component.diffaT(phase.getTemperature()));
      row(label + ".component.diffdiffaT", component.diffdiffaT(phase.getTemperature()));
      row(label + ".component.volume_correction", component.getVolumeCorrection());
    } catch (Throwable thrown) {
      System.out.printf("REFUSED %s %s%n", label, thrown);
    }
  }

  private static void solver() {
    GERG2008 model = new GERG2008();
    model.SetupGERG();

    double[][] compositions = new double[3][23];
    compositions[0][1] = compositions[0][4] = 0.5;
    compositions[1][1] = 0.9;
    compositions[1][4] = 0.06;
    compositions[1][5] = 0.025;
    compositions[1][7] = 0.01;
    compositions[1][2] = 0.005;
    compositions[2][3] = 0.9677;
    compositions[2][15] = 0.0323;
    String[] names = {"ch4_c2h6", "rich_gas", "co2_h2"};
    double[][] temperatures = {{180.0, 195.0, 215.0, 230.0}, {180.0, 195.0, 215.0},
        {245.0, 260.0, 275.0, 280.0}};

    for (int mixture = 0; mixture < compositions.length; mixture++) {
      double[] x = compositions[mixture];
      for (double temperature : temperatures[mixture]) {
        for (double target : new double[] {500.0, 1800.0, 3800.0, 6800.0}) {
          String label = "solver." + names[mixture] + "." + (long) temperature + "k."
              + (long) target + "kpa";
          DoubleUnaryOperator pressure = density -> {
            doubleW p = new doubleW(0.0);
            doubleW z = new doubleW(0.0);
            model.PressureGERG(temperature, density, x, p, z);
            return p.val;
          };
          row(label + ".baseline", ReferenceEosLiquidDensitySolver.solve(target, pressure));
          row(label + ".slope", ReferenceEosLiquidDensitySolver.solve(target, pressure,
              () -> model.dPdDsave));
          row(label + ".legacy",
              ReferenceEosLiquidDensitySolver.solve(target, pressure, null));
          row(label + ".phase_density_0",
              model.phaseDensity(0, temperature, target, x, false));
          row(label + ".phase_density_2",
              model.phaseDensity(2, temperature, target, x, false));
          row(label + ".dPdD", model.dPdDsave);
        }
      }
    }

    double[] butane = new double[23];
    butane[7] = 1.0;
    doubleW density = new doubleW(0.0);
    intW ierr = new intW(0);
    StringW herr = new StringW("");
    model.DensityGERG(2, 298.15, 1000.0, butane, density, ierr, herr);
    row("solver.n_butane_298k_10bar.density_gerf2", density.val);
    System.out.printf("solver.n_butane_298k_10bar.ierr\t%d%n", ierr.val);
    DoubleUnaryOperator butanePressure = d -> {
      doubleW p = new doubleW(0.0);
      doubleW z = new doubleW(0.0);
      model.PressureGERG(298.15, d, butane, p, z);
      return p.val;
    };
    row("solver.n_butane_298k_10bar.baseline",
        ReferenceEosLiquidDensitySolver.solve(1000.0, butanePressure));
    row("solver.n_butane_298k_10bar.slope", ReferenceEosLiquidDensitySolver.solve(1000.0,
        butanePressure, () -> model.dPdDsave));
    row("solver.n_butane_298k_10bar.phase_density_2",
        model.phaseDensity(2, 298.15, 1000.0, butane, false));

    try {
      model.phaseDensity(0, 0.0, 1000.0, butane, false);
      System.out.println("REFUSED solver.zero_temperature NOT THROWN");
    } catch (Throwable thrown) {
      System.out.printf("REFUSED solver.zero_temperature %s%n", thrown);
    }
    try {
      model.phaseDensity(2, 298.15, 0.0, butane, false);
      System.out.println("REFUSED solver.zero_pressure NOT THROWN");
    } catch (Throwable thrown) {
      System.out.printf("REFUSED solver.zero_pressure %s%n", thrown);
    }
  }

  private static void row(String key, double value) {
    System.out.printf("%s\t%.17g%n", key, value);
  }
}
