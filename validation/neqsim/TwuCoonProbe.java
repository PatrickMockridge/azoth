// What the two SRK Twu-Coon systems compute, before either is ported.
//
//     javac -proc:none -cp neqsim-588eeac.jar TwuCoonProbe.java
//     java -cp .:neqsim-588eeac.jar TwuCoonProbe > captures/twu_coon_probe.tsv
//
// The register's `capture` pointer for `tier1.cubic_eos_breadth_system` is
// `FreezingProbe`, which does not touch either class, and upstream has no test for
// them. This probe is the oracle: it prints the term each component actually gets,
// the parameters that term reads, and the phases a TP flash produces.
//
// Three things the source says in one line and this prints as evidence:
//
//   1. `SystemSrkTwuCoonParamEos` sets attractiveTermNumber 12, so every component
//      gets `AttractiveTermTwuCoonParam` with its own COMP.csv TwuCoon1..3.
//   2. `SystemSrkTwuCoonStatoilEos` sets 18, but `ComponentEos.selectAttractiveTerm`
//      installs `AttractiveTermTwuCoonStatoil` **only when the component is named
//      mercury**; every other component gets `AttractiveTermSrk`. A mercury-free
//      Statoil fluid is numerically plain SystemSrkEos, and the capture prints that
//      reference beside it.
//   3. 205 of the 349 databank rows carry TwuCoon1..3 = 0,0,0. The formula then gives
//      alpha = 1, which is a value rather than an absent parameter; methanol is one
//      of them and is in the grid.
//
// `setMixingRule("classic")` is mixing rule 2, the KIJSRK matrix. Rule 1 is the
// all-zero-kij classic rule and would silently diverge from `mixture_of(..., Srk)`.
//
// The models are fed a phase composition, so the capture records each flashed phase's
// own `x`, `Z` and `ln phi`; it does not try to force a metastable cubic root by
// `setPhaseType`, which NeqSim recomputes from the root after `init`.

import java.util.Arrays;
import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemSrkTwuCoonParamEos;
import neqsim.thermo.system.SystemSrkTwuCoonStatoilEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class TwuCoonProbe {
  private static final String[] TERNARY = {"methane", "CO2", "n-heptane"};
  private static final double[] TERNARY_Z = {0.50, 0.10, 0.40};

  private static final String[] METHANOL = {"methane", "methanol"};
  private static final double[] METHANOL_Z = {0.90, 0.10};

  private static final String[] MERCURY = {"mercury", "methane", "n-heptane"};
  private static final double[] MERCURY_Z = {1e-4, 0.60, 0.3999};

  private static SystemInterface build(SystemInterface system, String[] names, double[] z,
      double temperatureK, double pressureBara) {
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i], "mole/sec");
    }
    system.setMixingRule("classic");
    system.setTemperature(temperatureK);
    system.setPressure(pressureBara, "bara");
    system.setTotalFlowRate(1.0, "mole/sec");
    return system;
  }

  private static SystemInterface param(String[] names, double[] z, double t, double p) {
    return build(new SystemSrkTwuCoonParamEos(t, p), names, z, t, p);
  }

  private static SystemInterface statoil(String[] names, double[] z, double t, double p) {
    return build(new SystemSrkTwuCoonStatoilEos(t, p), names, z, t, p);
  }

  private static SystemInterface srk(String[] names, double[] z, double t, double p) {
    return build(new SystemSrkEos(t, p), names, z, t, p);
  }

  /** A TP flash, then every phase's own state and every component's term. */
  private static void flash(String label, SystemInterface system) {
    System.out.printf(Locale.ROOT, "%s_model\t%s%n", label, system.getModelName());
    try {
      new ThermodynamicOperations(system).TPflash();
      system.initProperties();
      System.out.printf(Locale.ROOT, "%s_phases\t%d%n", label, system.getNumberOfPhases());
      for (int p = 0; p < system.getNumberOfPhases(); p++) {
        PhaseInterface phase = system.getPhase(p);
        String tag = label + "_p" + p;
        System.out.printf(Locale.ROOT, "%s_phase_type\t%s%n", tag, phase.getPhaseTypeName());
        System.out.printf(Locale.ROOT, "%s_beta\t%.15g%n", tag, phase.getBeta());
        System.out.printf(Locale.ROOT, "%s_T\t%.15g%n", tag, phase.getTemperature());
        System.out.printf(Locale.ROOT, "%s_P\t%.15g%n", tag, phase.getPressure());
        System.out.printf(Locale.ROOT, "%s_Z\t%.15g%n", tag, phase.getZ());

        for (int i = 0; i < phase.getNumberOfComponents(); i++) {
          ComponentInterface component = phase.getComponent(i);
          String name = component.getComponentName();
          System.out.printf(Locale.ROOT, "%s_term_%s\t%s%n", tag, name,
              component.getAttractiveTerm().getClass().getSimpleName());
          System.out.printf(Locale.ROOT, "%s_term_number_%s\t%d%n", tag, name,
              component.getAttractiveTermNumber());
          System.out.printf(Locale.ROOT, "%s_params_%s\t%s%n", tag, name,
              Arrays.toString(component.getTwuCoonParams()));
          System.out.printf(Locale.ROOT, "%s_alpha_%s\t%.15g%n", tag, name,
              component.getAttractiveTerm().alpha(phase.getTemperature()));
          System.out.printf(Locale.ROOT, "%s_x_%s\t%.15g%n", tag, name, component.getx());
          System.out.printf(Locale.ROOT, "%s_lnphi_%s\t%.15g%n", tag, name,
              Math.log(component.getFugacityCoefficient()));
        }
      }
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s_error\t%s: %s%n", label,
          error.getClass().getSimpleName(), error.getMessage());
      for (StackTraceElement frame : error.getStackTrace()) {
        if (frame.getClassName().startsWith("neqsim.")) {
          System.out.printf(Locale.ROOT, "%s_at\t%s%n", label, frame);
        }
      }
    }
  }

  /** The upstream alpha and its two temperature derivatives, for one component. */
  private static void derivatives(String label, SystemInterface system, String componentName) {
    system.init(0);
    PhaseInterface phase = system.getPhase(0);
    ComponentInterface component = null;
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      if (phase.getComponent(i).getComponentName().equalsIgnoreCase(componentName)) {
        component = phase.getComponent(i);
      }
    }
    if (component == null) {
      System.out.printf(Locale.ROOT, "%s\tmissing%n", label);
      return;
    }
    System.out.printf(Locale.ROOT, "%s_term\t%s%n", label,
        component.getAttractiveTerm().getClass().getSimpleName());
    for (double t : new double[] {250.0, 300.0, 350.0, 400.0}) {
      double alpha = component.getAttractiveTerm().alpha(t);
      double diffalphaT = component.getAttractiveTerm().diffalphaT(t);
      double diffdiffalphaT = component.getAttractiveTerm().diffdiffalphaT(t);
      System.out.printf(Locale.ROOT, "%s_alpha_%.2f\t%.15g%n", label, t, alpha);
      System.out.printf(Locale.ROOT, "%s_diffalphaT_%.2f\t%.15g%n", label, t, diffalphaT);
      System.out.printf(Locale.ROOT, "%s_diffdiffalphaT_%.2f\t%.15g%n", label, t,
          diffdiffalphaT);
      // The two identities the alpha-term trait's `psi` and `psi_t` must satisfy.
      System.out.printf(Locale.ROOT, "%s_psi_%.2f\t%.15g%n", label, t, t * diffalphaT / alpha);
      System.out.printf(Locale.ROOT, "%s_psi_t_%.2f\t%.15g%n", label, t,
          t * t * diffdiffalphaT / alpha);
    }
  }

  public static void main(String[] args) {
    System.out.println("system=SystemSrkTwuCoonParamEos");
    flash("param_ternary", param(TERNARY, TERNARY_Z, 300.0, 50.0));
    flash("param_methanol", param(METHANOL, METHANOL_Z, 350.0, 10.0));
    derivatives("param_methane_derivatives", param(TERNARY, TERNARY_Z, 300.0, 50.0), "methane");

    System.out.println("system=SystemSrkTwuCoonStatoilEos");
    flash("statoil_mercury", statoil(MERCURY, MERCURY_Z, 300.0, 50.0));
    derivatives("statoil_mercury_derivatives", statoil(MERCURY, MERCURY_Z, 300.0, 50.0),
        "mercury");
    flash("statoil_nomercury", statoil(TERNARY, TERNARY_Z, 300.0, 50.0));

    System.out.println("system=SystemSrkEos");
    flash("srk_reference", srk(TERNARY, TERNARY_Z, 300.0, 50.0));
  }
}
