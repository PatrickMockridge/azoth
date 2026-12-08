import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemGERG2008Eos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemLeachmanEos;
import neqsim.thermo.util.gerg.GERG2008Type;
import neqsim.thermodynamicoperations.flashops.PHflashGERG2008;
import neqsim.thermodynamicoperations.flashops.PHflashLeachman;
import neqsim.thermodynamicoperations.flashops.PSFlashGERG2008;
import neqsim.thermodynamicoperations.flashops.PSFlashLeachman;
import neqsim.thermodynamicoperations.flashops.TPflash;

/**
 * Captures the single-phase PH/PS flash wrappers over the GERG-2008 and Leachman surfaces.
 *
 * <p>The wrappers run a TPflash and return without solving when it reports more than one phase;
 * every row here records that early return where it occurs. The reference H/S is read at
 * (T_ref, P_ref) from the phase's own 15-slot array, times the phase moles; the wrapper is then
 * run at P_target from the reference temperature.
 */
public final class GergLeachmanFlashProbe {

  private static final double T_REF = 298.0;

  private GergLeachmanFlashProbe() {}

  public static void main(String[] args) {
    System.out.println("# GERG-2008 PH");
    gerg("gerg_ph_standard", 50.0, 10.0, GERG2008Type.STANDARD,
        new String[] {"nitrogen", "CO2", "methane"}, new double[] {0.01, 0.01, 0.98}, true, 0.0);
    gerg("gerg_ph_standard_plus100", 50.0, 10.0, GERG2008Type.STANDARD,
        new String[] {"nitrogen", "CO2", "methane"}, new double[] {0.01, 0.01, 0.98}, true, 100.0);
    gerg("gerg_ph_h2", 50.0, 10.0, GERG2008Type.HYDROGEN_ENHANCED,
        new String[] {"methane", "hydrogen"}, new double[] {0.85, 0.15}, true, 0.0);
    gerg("gerg_ph_nh3", 5.0, 10.0, GERG2008Type.AMMONIA_EXTENDED,
        new String[] {"methane", "ammonia"}, new double[] {0.9, 0.1}, true, 0.0);

    System.out.println("# GERG-2008 PS");
    gerg("gerg_ps_standard", 10.0, 20.0, GERG2008Type.STANDARD,
        new String[] {"nitrogen", "CO2", "methane"}, new double[] {0.01, 0.01, 0.98}, false, 0.0);
    gerg("gerg_ps_h2", 10.0, 20.0, GERG2008Type.HYDROGEN_ENHANCED,
        new String[] {"methane", "hydrogen"}, new double[] {0.85, 0.15}, false, 0.0);
    gerg("gerg_ps_nh3", 5.0, 10.0, GERG2008Type.AMMONIA_EXTENDED,
        new String[] {"methane", "ammonia"}, new double[] {0.9, 0.1}, false, 0.0);

    System.out.println("# Leachman PH");
    leachman("leachman_ph_normal", 50.0, 10.0, "hydrogen", true, 0.0);
    leachman("leachman_ph_normal_plus100", 50.0, 10.0, "hydrogen", true, 100.0);
    leachman("leachman_ph_para", 50.0, 10.0, "para-hydrogen", true, 0.0);
    leachman("leachman_ph_ortho", 50.0, 10.0, "ortho-hydrogen", true, 0.0);

    System.out.println("# Leachman PS");
    leachman("leachman_ps_normal", 10.0, 20.0, "hydrogen", false, 0.0);
    leachman("leachman_ps_para", 10.0, 20.0, "para-hydrogen", false, 0.0);

    System.out.println("# two-phase early return");
    twoPhaseGerg("gerg_two_phase", 230.0, 18.0,
        new String[] {"methane", "ethane"}, new double[] {0.5, 0.5});
    twoPhaseLeachman("leachman_two_phase");

    System.out.println("# system configuration");
    systemConfiguration();
  }

  private static void gerg(String id, double pRef, double pTarget, GERG2008Type type,
      String[] names, double[] z, boolean enthalpy, double shift) {
    try {
      SystemGERG2008Eos system = new SystemGERG2008Eos(T_REF, pRef);
      for (int i = 0; i < names.length; i++) {
        system.addComponent(names[i], z[i]);
      }
      if (type != GERG2008Type.STANDARD) {
        system.setGergModelType(type);
      }
      run(system, id, type.toString(), String.join("/", names), pRef, pTarget, enthalpy, shift);
    } catch (Throwable t) {
      printRefused(id, t);
    }
  }

  private static void leachman(String id, double pRef, double pTarget, String component,
      boolean enthalpy, double shift) {
    try {
      SystemInterface system = new SystemLeachmanEos(T_REF, pRef, component, false);
      run(system, id, component, component, pRef, pTarget, enthalpy, shift);
    } catch (Throwable t) {
      printRefused(id, t);
    }
  }

  private static void run(SystemInterface system, String id, String model, String components,
      double pRef, double pTarget, boolean enthalpy, double shift) {
    system.init(0);
    new TPflash(system).run();
    system.init(3);
    PhaseInterface phase = system.getPhase(0);
    double n = phase.getNumberOfMolesInPhase();
    double[] props = isLeachman(model)
        ? phase.getProperties_Leachman()
        : phase.getProperties_GERG2008();
    double hSpec = props[7] * n + (enthalpy ? shift : 0.0);
    double sSpec = props[8] * n;

    text(id + ".model", model);
    text(id + ".components", components);
    row(id + ".T_ref", T_REF);
    row(id + ".P_ref_bar", pRef);
    row(id + ".P_target_bar", pTarget);
    row(id + ".phases_ref", system.getNumberOfPhases());
    text(id + ".phase_type_ref", String.valueOf(phase.getType()));
    row(id + ".moles_ref", n);
    row(id + ".z_ref", props[1]);
    row(id + ".h_ref", props[7] * n);
    row(id + ".s_ref", props[8] * n);
    row(id + ".cp_ref", props[10] * n);
    row(id + ".Hspec", hSpec);
    row(id + ".Sspec", sSpec);

    system.setPressure(pTarget);
    new TPflash(system).run();
    system.init(3);
    phase = system.getPhase(0);
    row(id + ".phases_target", system.getNumberOfPhases());
    text(id + ".phase_type_target", String.valueOf(phase.getType()));
    if (system.getNumberOfPhases() > 1) {
      row(id + ".early_return", 1.0);
      row(id + ".T_after", system.getTemperature());
      return;
    }
    row(id + ".early_return", 0.0);

    if (enthalpy) {
      if (isLeachman(model)) {
        new PHflashLeachman(system, hSpec).run();
      } else {
        new PHflashGERG2008(system, hSpec).run();
      }
      PhaseInterface finalPhase = system.getPhase(0);
      double nf = finalPhase.getNumberOfMolesInPhase();
      double[] finalProps = isLeachman(model)
          ? finalPhase.getProperties_Leachman()
          : finalPhase.getProperties_GERG2008();
      row(id + ".T_final", system.getTemperature());
      row(id + ".phases_final", system.getNumberOfPhases());
      text(id + ".phase_type_final", String.valueOf(finalPhase.getType()));
      row(id + ".z_final", finalProps[1]);
      row(id + ".h_final", finalProps[7] * nf);
      row(id + ".s_final", finalProps[8] * nf);
      row(id + ".cp_final", finalProps[10] * nf);
      row(id + ".H_closure_abs", finalProps[7] * nf - hSpec);
      row(id + ".H_closure_rel", (finalProps[7] * nf - hSpec) / Math.abs(hSpec));
    } else {
      if (isLeachman(model)) {
        new PSFlashLeachman(system, sSpec).run();
      } else {
        new PSFlashGERG2008(system, sSpec).run();
      }
      PhaseInterface finalPhase = system.getPhase(0);
      double nf = finalPhase.getNumberOfMolesInPhase();
      double[] finalProps = isLeachman(model)
          ? finalPhase.getProperties_Leachman()
          : finalPhase.getProperties_GERG2008();
      row(id + ".T_final", system.getTemperature());
      row(id + ".phases_final", system.getNumberOfPhases());
      text(id + ".phase_type_final", String.valueOf(finalPhase.getType()));
      row(id + ".z_final", finalProps[1]);
      row(id + ".h_final", finalProps[7] * nf);
      row(id + ".s_final", finalProps[8] * nf);
      row(id + ".cp_final", finalProps[10] * nf);
      row(id + ".S_closure_abs", finalProps[8] * nf - sSpec);
    }
  }

  private static boolean isLeachman(String model) {
    return model.equals("hydrogen") || model.equals("para-hydrogen") || model.equals("ortho-hydrogen");
  }

  private static void twoPhaseGerg(String id, double t, double p, String[] names, double[] z) {
    try {
      SystemInterface system = new SystemGERG2008Eos(t, p);
      for (int i = 0; i < names.length; i++) {
        system.addComponent(names[i], z[i]);
      }
      system.init(0);
      new TPflash(system).run();
      system.init(3);
      text(id + ".components", String.join("/", names));
      row(id + ".T", t);
      row(id + ".P_bar", p);
      row(id + ".phases", system.getNumberOfPhases());
      text(id + ".phase_type", String.valueOf(system.getPhase(0).getType()));
      double[] props = system.getPhase(0).getProperties_GERG2008();
      double n = system.getPhase(0).getNumberOfMolesInPhase();
      double hSpec = props[7] * n;
      new PHflashGERG2008(system, hSpec).run();
      row(id + ".early_return", system.getNumberOfPhases() > 1 ? 1.0 : 0.0);
      row(id + ".T_after", system.getTemperature());
      row(id + ".phases_after", system.getNumberOfPhases());
    } catch (Throwable t2) {
      printRefused(id, t2);
    }
  }

  private static void twoPhaseLeachman(String id) {
    double[][] candidates = {{20.0, 1.0}, {20.3, 1.0}, {20.6, 1.0}, {19.5, 1.0}, {21.0, 1.5}};
    for (double[] candidate : candidates) {
      try {
        SystemInterface system = new SystemLeachmanEos(candidate[0], candidate[1], "hydrogen", false);
        system.init(0);
        new TPflash(system).run();
        system.init(3);
        if (system.getNumberOfPhases() > 1) {
          text(id + ".component", "hydrogen");
          row(id + ".T", candidate[0]);
          row(id + ".P_bar", candidate[1]);
          row(id + ".phases", system.getNumberOfPhases());
          text(id + ".phase_type", String.valueOf(system.getPhase(0).getType()));
          double[] props = system.getPhase(0).getProperties_Leachman();
          double n = system.getPhase(0).getNumberOfMolesInPhase();
          double hSpec = props[7] * n;
          new PHflashLeachman(system, hSpec).run();
          row(id + ".early_return", system.getNumberOfPhases() > 1 ? 1.0 : 0.0);
          row(id + ".T_after", system.getTemperature());
          row(id + ".phases_after", system.getNumberOfPhases());
          return;
        }
      } catch (Throwable t) {
        printRefused(id + ".candidate." + candidate[0] + "." + candidate[1], t);
      }
    }
    System.out.println("NO_TWO_PHASE\t" + id + "\tnone of the candidates split");
  }

  private static void systemConfiguration() {
    try {
      SystemGERG2008Eos gerg = new SystemGERG2008Eos(298.0, 1.0);
      row("system.gerg.phases_default", gerg.getNumberOfPhases());
      text("system.gerg.model_name_standard", gerg.getModelName());
      row("system.gerg.type_standard", gerg.getGergModelType() == GERG2008Type.STANDARD ? 1.0 : 0.0);
      gerg.setGergModelType(GERG2008Type.HYDROGEN_ENHANCED);
      row("system.gerg.type_h2", gerg.getGergModelType() == GERG2008Type.HYDROGEN_ENHANCED ? 1.0 : 0.0);
      row("system.gerg.is_h2", gerg.isUsingHydrogenEnhancedModel() ? 1.0 : 0.0);
      text("system.gerg.model_name_h2", gerg.getModelName());
      gerg.useAmmoniaExtendedModel();
      row("system.gerg.is_nh3", gerg.isUsingAmmoniaExtendedModel() ? 1.0 : 0.0);
      text("system.gerg.model_name_nh3", gerg.getModelName());
    } catch (Throwable t) {
      printRefused("system.gerg", t);
    }
    try {
      SystemLeachmanEos leachman = new SystemLeachmanEos(298.0, 1.0, "hydrogen", false);
      leachman.init(0);
      row("system.leachman.phases", leachman.getNumberOfPhases());
      text("system.leachman.component", leachman.getPhase(0).getComponent(0).getComponentName());
      text("system.leachman.model_name", leachman.getModelName());
    } catch (Throwable t) {
      printRefused("system.leachman", t);
    }
  }

  private static void printRefused(String id, Throwable t) {
    String message = String.valueOf(t.getMessage()).replace('\t', ' ').replace('\n', ' ');
    System.out.println("REFUSED\t" + id + "\t" + t.getClass().getName() + "\t" + message);
  }

  private static void text(String key, String value) {
    System.out.println(key + "\t" + value);
  }

  private static void row(String key, double value) {
    System.out.println(key + "\t" + String.format(Locale.ROOT, "%.17g", value));
  }
}
