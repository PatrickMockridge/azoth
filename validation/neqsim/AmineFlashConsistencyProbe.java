// The phase-equilibrium residual of `AmineSystem.runTPflash` at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineFlashConsistencyProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineFlashConsistencyProbe > captures/amine_flash_consistency_probe.tsv
//
// The probe runs the MDEA electrolyte-CPA TP flash and prints, per component, the stored
// K-value, the final fugacity-coefficient ratio, and the final y/x ratio. A converged
// vapour-liquid equilibrium needs `K = phi1/phi0 = y/x`; the capture records where the
// final chemistry pass leaves it.

import java.util.Locale;
import neqsim.chemicalreactions.ChemicalReactionOperations;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.util.amines.AmineSystem;

public class AmineFlashConsistencyProbe {
  private static void number(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void scenario(String id, AmineSystem.AmineType type, double concentration,
      double loading) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    AmineSystem amine = new AmineSystem(type, 313.15, 1.01325);
    amine.setAmineConcentration(concentration);
    amine.setCO2Loading(loading);
    try {
      SystemInterface system = amine.runTPflash();
      number(id + ".phase_count", system.getNumberOfPhases());
      for (int p = 0; p < system.getNumberOfPhases(); p++) {
        String pref = id + ".phase." + p;
        System.out.printf(Locale.ROOT, "%s.type\t%s%n", pref,
            system.getPhase(p).getPhaseTypeName());
        number(pref + ".beta", system.getPhase(p).getBeta());
        number(pref + ".moles", system.getPhase(p).getNumberOfMolesInPhase());
        number(pref + ".pH", system.getPhase(p).getpH("activity"));
      }
      double worst = 0.0;
      double worst_neutral = 0.0;
      String worst_neutral_name = "";
      int count = system.getPhase(0).getNumberOfComponents();
      for (int i = 0; i < count; i++) {
        ComponentInterface c0 = system.getPhase(0).getComponent(i);
        ComponentInterface c1 = system.getPhase(1).getComponent(i);
        String pref = id + ".component." + i;
        String name = c0.getName();
        double k = c0.getK();
        double phi0 = c0.getFugacityCoefficient();
        double phi1 = c1.getFugacityCoefficient();
        double x0 = c0.getx();
        double x1 = c1.getx();
        double ratio = phi1 / phi0;
        double yx = x0 / x1;
        double residual = Math.abs(Math.log(yx) - Math.log(ratio));
        System.out.printf(Locale.ROOT, "%s.name\t%s%n", pref, name);
        number(pref + ".ionic_charge", c0.getIonicCharge());
        number(pref + ".K", k);
        number(pref + ".phi1_over_phi0", ratio);
        number(pref + ".y_over_x", yx);
        number(pref + ".ln_yx_minus_ln_phi_ratio", residual);
        worst = Math.max(worst, residual);
        if (c0.getIonicCharge() == 0.0) {
          if (residual >= worst_neutral) {
            worst_neutral = residual;
            worst_neutral_name = name;
          }
        }
      }
      number(id + ".max_ln_phase_residual_all", worst);
      number(id + ".max_ln_phase_residual_neutral", worst_neutral);
      System.out.printf(Locale.ROOT, "%s.max_residual_neutral_component\t%s%n", id,
          worst_neutral_name);
      ChemicalReactionOperations ops = system.getChemicalReactionOperations();
      number(id + ".max_reaction_log_residual",
          ops == null ? Double.NaN : ops.getMaximumAbsoluteReactionLogResidual());
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.refused\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    System.out.println();
  }

  public static void main(String[] args) {
    scenario("mdea_50wt_l0.4_313K_1bar", AmineSystem.AmineType.MDEA, 0.50, 0.40);
    scenario("mdea_50wt_l0.2_313K_1bar", AmineSystem.AmineType.MDEA, 0.50, 0.20);
    scenario("mdea_30wt_l0.1_313K_1bar", AmineSystem.AmineType.MDEA, 0.30, 0.10);
  }
}
