import neqsim.thermo.component.ComponentCPAInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.mixingrule.CPAMixingRulesInterface;
import neqsim.thermo.phase.PhaseCPAInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseSrkCPA;
import neqsim.thermo.phase.PhaseSrkCPABroydenImplicit;
import neqsim.thermo.phase.PhaseSrkCPAfullyImplicit;
import neqsim.thermo.phase.PhaseSrkCPAfullyImplicitReduced;
import neqsim.thermo.phase.PhaseSrkCPAreduced;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermo.system.SystemSrkCPAstatoilBroydenImplicit;
import neqsim.thermo.system.SystemSrkCPAstatoilFullyImplicit;
import neqsim.thermo.system.SystemSrkCPAstatoilFullyImplicitReduced;
import neqsim.thermo.system.SystemSrkCPAstatoilReduced;

/**
 * The Statoil simplified CPA and all four coupled site-fraction solvers at the same
 * states. The equations of state must agree; each solver's counters show whether its
 * own path ran or the parent solver was used.
 */
public final class CpaCoupledSolversProbe {

  private CpaCoupledSolversProbe() {}

  private enum Variant {
    STANDARD,
    FULLY_IMPLICIT,
    BROYDEN_IMPLICIT,
    FULLY_IMPLICIT_REDUCED,
    REDUCED
  }

  private static void row(String key, Object value) {
    System.out.printf("%s\t%s%n", key, value);
  }

  private static SystemInterface system(Variant variant, double t, double pBar) {
    switch (variant) {
      case FULLY_IMPLICIT:
        return new SystemSrkCPAstatoilFullyImplicit(t, pBar);
      case BROYDEN_IMPLICIT:
        return new SystemSrkCPAstatoilBroydenImplicit(t, pBar);
      case FULLY_IMPLICIT_REDUCED:
        return new SystemSrkCPAstatoilFullyImplicitReduced(t, pBar);
      case REDUCED:
        return new SystemSrkCPAstatoilReduced(t, pBar);
      default:
        return new SystemSrkCPAstatoil(t, pBar);
    }
  }

  private static String variantName(Variant variant) {
    switch (variant) {
      case FULLY_IMPLICIT:
        return "fully_implicit";
      case BROYDEN_IMPLICIT:
        return "broyden_implicit";
      case FULLY_IMPLICIT_REDUCED:
        return "fully_implicit_reduced";
      case REDUCED:
        return "reduced";
      default:
        return "standard";
    }
  }

  private static void profile(PhaseInterface phase, Variant variant) {
    if (variant == Variant.FULLY_IMPLICIT) {
      row("profile.summary", PhaseSrkCPAfullyImplicit.getProfileSummary());
    } else if (variant == Variant.BROYDEN_IMPLICIT) {
      row("profile.summary", PhaseSrkCPABroydenImplicit.getProfileSummary());
    } else if (variant == Variant.FULLY_IMPLICIT_REDUCED) {
      PhaseSrkCPAfullyImplicitReduced p = (PhaseSrkCPAfullyImplicitReduced) phase;
      row("profile.calls", p.getCallCount());
      row("profile.total_iters", p.getTotalIters());
      row("profile.jacobian_evals", p.getJacobianEvals());
      row("profile.fallbacks", p.getFallbackCount());
      row("profile.last_num_types", p.getLastNumTypes());
      row("profile.last_full_sites", p.getLastFullSites());
    } else if (variant == Variant.REDUCED) {
      PhaseSrkCPAreduced p = (PhaseSrkCPAreduced) phase;
      row("profile.calls", p.getCallCount());
      row("profile.total_iters", p.getTotalIters());
      row("profile.jacobian_evals", p.getJacobianEvals());
      row("profile.broyden_updates", p.getBroydenUpdates());
      row("profile.fallbacks", p.getFallbackCount());
      row("profile.last_num_types", p.getLastNumTypes());
      row("profile.last_full_sites", p.getLastFullSites());
    }
  }

  private static void state(String label, String[] names, double[] z, double t, double pBar,
      PhaseType pt, Variant variant) {
    SystemInterface system = system(variant, t, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule(10);
    system.init(0);
    system.setPhaseType(0, pt);
    system.init(1);
    system.init(2);
    PhaseInterface phase = system.getPhase(0);
    PhaseSrkCPA cpa = (PhaseSrkCPA) phase;

    System.out.println("=== " + label + "_" + variantName(variant));
    row("system", system.getClass().getName());
    row("phase", phase.getClass().getName());
    row("model", system.getModelName());
    row("mixing_rule_class", ((PhaseCPAInterface) phase).getCpaMixingRule().getClass().getName());
    row("total_sites", ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    row("Z", phase.getZ());
    row("v_molar_m3_per_mol", phase.getMolarVolume() * 1.0e-5 / phase.getNumberOfMolesInPhase());
    row("h_res_J_per_mol", phase.getHresTP());
    row("s_res_J_per_molK", phase.getSresTP());
    row("gcpa", ((PhaseCPAInterface) phase).getGcpa());
    row("hcpatot", ((PhaseCPAInterface) phase).getHcpatot());
    row("FCPA", cpa.FCPA());
    row("dFCPAdV", cpa.dFCPAdV());
    row("dFCPAdVdV", cpa.dFCPAdVdV());
    row("dFCPAdVdVdV", cpa.dFCPAdVdVdV());
    row("dFdV", cpa.dFdV());
    row("dFdVdV", cpa.dFdVdV());
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface c = phase.getComponent(i);
      row("comp." + i + ".class", c.getClass().getName());
      row("comp." + i + ".name", c.getComponentName());
      row("comp." + i + ".sites", c.getNumberOfAssociationSites());
      row("comp." + i + ".ln_phi", Math.log(c.getFugacityCoefficient()));
      double[] xs = ((ComponentCPAInterface) c).getXsite();
      for (int s = 0; s < xs.length; s++) {
        row("comp." + i + ".X[" + s + "]", xs[s]);
      }
    }
    profile(phase, variant);
    System.out.println();
  }

  private static void pair(String label, String[] names, double[] z, double t, double pBar,
      PhaseType pt) {
    state(label, names, z, t, pBar, pt, Variant.STANDARD);
    PhaseSrkCPAfullyImplicit.resetProfileCounters();
    state(label, names, z, t, pBar, pt, Variant.FULLY_IMPLICIT);
    PhaseSrkCPABroydenImplicit.resetProfileCounters();
    state(label, names, z, t, pBar, pt, Variant.BROYDEN_IMPLICIT);
    state(label, names, z, t, pBar, pt, Variant.FULLY_IMPLICIT_REDUCED);
    state(label, names, z, t, pBar, pt, Variant.REDUCED);
  }

  public static void main(String[] args) {
    System.out.println(
        "# azoth CpaCoupledSolversProbe - SystemSrkCPAstatoil and the four coupled solvers.");
    String[] wm = {"water", "methanol"};
    double[] wmz = {0.6, 0.4};
    pair("water_methanol_356K_1bar_liquid", wm, wmz, 356.0, 1.0, PhaseType.LIQUID);
    pair("water_methanol_356K_1bar_gas", wm, wmz, 356.0, 1.0, PhaseType.GAS);
    pair("water_methanol_340K_1bar_liquid", wm, wmz, 340.0, 1.0, PhaseType.LIQUID);
    pair("water_methanol_340K_1bar_gas", wm, wmz, 340.0, 1.0, PhaseType.GAS);
    pair("water_meg_300K_20bar_liquid", new String[] {"water", "MEG"}, new double[] {0.5, 0.5},
        300.0, 20.0, PhaseType.LIQUID);
    pair("methane_water_300K_50bar_gas", new String[] {"methane", "water"},
        new double[] {0.9, 0.1}, 300.0, 50.0, PhaseType.GAS);
    pair("methane_ethane_300K_50bar_gas", new String[] {"methane", "ethane"},
        new double[] {0.9, 0.1}, 300.0, 50.0, PhaseType.GAS);
    pair("water_300K_10bar_liquid", new String[] {"water"}, new double[] {1.0}, 300.0, 10.0,
        PhaseType.LIQUID);
    pair("methanol_300K_10bar_liquid", new String[] {"methanol"}, new double[] {1.0}, 300.0, 10.0,
        PhaseType.LIQUID);
  }
}
