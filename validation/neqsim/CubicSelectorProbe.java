// The oracle for the eleven `System*` selector classes in
// `tier1.cubic_eos_breadth.port`: each constructor sets NeqSim's
// `attractiveTermNumber` and builds `PhaseSrkEos`, `PhasePrEos` or `PhaseRK`.
// The installed term after `init(0)` decides whether the table parameters
// survive or a fallback replaces them.
//
//     javac -proc:none -cp neqsim-0e34f48.jar CubicSelectorProbe.java
//     java -cp .:neqsim-0e34f48.jar CubicSelectorProbe > captures/cubic_selector_probe.tsv
//
// NeqSim 3.30.0, commit 0e34f48d4fea4810feab5404541d7faf3f6fd8b1.

import java.util.Locale;
import java.util.function.Supplier;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.component.attractiveeosterm.AttractiveTermInterface;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrDanesh;
import neqsim.thermo.system.SystemPrEos1978;
import neqsim.thermo.system.SystemPrEosDelft1998;
import neqsim.thermo.system.SystemPrGassemEos;
import neqsim.thermo.system.SystemPrLeeKeslerEos;
import neqsim.thermo.system.SystemPrMathiasCopeman;
import neqsim.thermo.system.SystemRKEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemSrkMathiasCopeman;
import neqsim.thermo.system.SystemSrkSchwartzentruberEos;
import neqsim.thermo.system.SystemSrkTwuCoonEos;

public final class CubicSelectorProbe {

  private CubicSelectorProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-52s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-52s %s%n", label, value);
  }

  private record Case(String label, Supplier<SystemInterface> system, String[] names,
      double[] fractions, double temperature, double pressure, PhaseType type) {}

  private static SystemInterface build(Case c) {
    SystemInterface fluid = c.system().get();
    fluid.setTemperature(c.temperature());
    fluid.setPressure(c.pressure());
    for (int i = 0; i < c.names().length; i++) {
      fluid.addComponent(c.names()[i], c.fractions()[i]);
    }
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, c.type());
    fluid.init(3);
    return fluid;
  }

  private static void state(String label, Case c) {
    System.out.println("=== " + label);
    try {
      SystemInterface fluid = build(c);
      PhaseInterface p = fluid.getPhase(0);
      row("model_name", fluid.getModelName());
      row("phase_class", p.getClass().getSimpleName());
      row("phase_type", p.getType().toString());
      row("n_components", p.getNumberOfComponents());
      row("n_phase", p.getNumberOfMolesInPhase());
      row("T_K", p.getTemperature());
      row("P_bar", p.getPressure());
      row("Z", p.getZ());
      row("density_kg_per_m3", p.getDensity());
      row("molar_volume_internal", p.getMolarVolume());
      row("molar_volume_m3_per_mol", p.getMolarVolume() * 1.0e-5);
      row("A", p.getA());
      row("B", p.getB());
      row("HresTP_J_per_mol", p.getHresTP());
      row("SresTP_J_per_molK", p.getSresTP());
      row("Cpres_J_per_molK", p.getCpres());
      if (p instanceof PhaseEos eos) {
        row("mixing_rule_class", eos.getMixingRule().getClass().getSimpleName());
        row("AT", eos.getAT());
        row("ATT", eos.getATT());
        row("F", eos.getF());
        row("dFdT", eos.dFdT());
        row("dFdTdT", eos.dFdTdT());
        row("dFdV", eos.dFdV());
        row("dFdVdV", eos.dFdVdV());
        row("dFdVdVdV", eos.dFdVdVdV());
      }
      for (int i = 0; i < p.getNumberOfComponents(); i++) {
        ComponentEos comp = (ComponentEos) p.getComponent(i);
        AttractiveTermInterface term = comp.getAttractiveParameter();
        String prefix = "comp." + i + ".";
        row(prefix + "name", comp.getComponentName());
        row(prefix + "x", comp.getx());
        row(prefix + "tc_K", comp.getTC());
        row(prefix + "pc_bar", comp.getPC());
        row(prefix + "omega", comp.getAcentricFactor());
        row(prefix + "attractive_term_number", comp.getAttractiveTermNumber());
        row(prefix + "term_class", term.getClass().getSimpleName());
        row(prefix + "term_n_parameters", term.getNumberOfParameters());
        for (int k = 0; k < term.getNumberOfParameters(); k++) {
          row(prefix + "term_parameter." + k, term.getParameters(k));
        }
        row(prefix + "a", comp.geta());
        row(prefix + "aT", comp.getaT());
        row(prefix + "aDiffT", comp.getaDiffT());
        row(prefix + "aDiffDiffT", comp.getaDiffDiffT());
        row(prefix + "b", comp.getb());
        row(prefix + "Ai", comp.getAi());
        row(prefix + "AiT", comp.getAiT());
        row(prefix + "Bi", comp.getBi());
        row(prefix + "ln_phi", comp.getLogFugacityCoefficient());
        double tc = comp.getTC();
        for (double tr : new double[] {0.7, 0.9, 1.0, 1.1, 1.5}) {
          row(prefix + "alpha_at_Tr_" + tr, term.alpha(tr * tc));
        }
      }
    } catch (RuntimeException ex) {
      row("failed", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    System.out.println();
  }

  private static Case mix(String label, Supplier<SystemInterface> system, double t, double p,
      PhaseType type) {
    return new Case(label, system, new String[] {"methane", "ethane", "n-butane"},
        new double[] {0.7, 0.2, 0.1}, t, p, type);
  }

  private static Case pure(String label, Supplier<SystemInterface> system, String name, double t,
      double p, PhaseType type) {
    return new Case(label, system, new String[] {name}, new double[] {1.0}, t, p, type);
  }

  public static void main(String[] args) {
    String[] tags = {"srk", "pr78", "pr_delft1998", "pr_gassem", "pr_danesh", "pr_matcop",
        "pr_lee_kesler", "srk_matcop", "srk_schwartzentruber", "srk_twucoon", "rk"};
    Supplier<SystemInterface>[] systems = new Supplier[] {
        () -> new SystemSrkEos(300.0, 50.0),
        () -> new SystemPrEos1978(300.0, 50.0),
        // **The two-argument constructor is `super(T, P, false)` and never sets
        // `attractiveTermNumber = 7`; the three-argument one is the Delft system.**
        () -> new SystemPrEosDelft1998(300.0, 50.0, false),
        () -> new SystemPrGassemEos(300.0, 50.0),
        () -> new SystemPrDanesh(300.0, 50.0),
        () -> new SystemPrMathiasCopeman(300.0, 50.0),
        () -> new SystemPrLeeKeslerEos(300.0, 50.0),
        () -> new SystemSrkMathiasCopeman(300.0, 50.0),
        () -> new SystemSrkSchwartzentruberEos(300.0, 50.0),
        () -> new SystemSrkTwuCoonEos(300.0, 50.0),
        () -> new SystemRKEos(300.0, 50.0)};

    for (int k = 0; k < tags.length; k++) {
      state(tags[k] + "_ternary_gas_300K_50bar",
          mix(tags[k], systems[k], 300.0, 50.0, PhaseType.GAS));
      state(tags[k] + "_ternary_liquid_250K_50bar",
          mix(tags[k], systems[k], 250.0, 50.0, PhaseType.LIQUID));
    }

    // Branch states: the Delft methane-by-name alpha, a heavy component for the
    // omega-dependent terms, Danesh above Tc, MatCopPr's water/TEG overrides, and a
    // supercritical Gassem state.
    state("pr_delft1998_methane_180K_20bar",
        pure("pr_delft1998", () -> new SystemPrEosDelft1998(180.0, 20.0, false), "methane", 180.0,
            20.0, PhaseType.LIQUID));
    state("pr78_decane_400K_20bar",
        pure("pr78", () -> new SystemPrEos1978(400.0, 20.0), "nC10", 400.0, 20.0,
            PhaseType.LIQUID));
    state("pr_matcop_decane_400K_20bar",
        pure("pr_matcop", () -> new SystemPrMathiasCopeman(400.0, 20.0), "nC10", 400.0,
            20.0, PhaseType.LIQUID));
    state("pr_lee_kesler_decane_400K_20bar",
        pure("pr_lee_kesler", () -> new SystemPrLeeKeslerEos(400.0, 20.0), "nC10", 400.0,
            20.0, PhaseType.LIQUID));
    state("pr_danesh_methane_250K_50bar",
        pure("pr_danesh", () -> new SystemPrDanesh(250.0, 50.0), "methane", 250.0, 50.0,
            PhaseType.GAS));
    state("srk_matcop_water_300K_1bar",
        pure("srk_matcop", () -> new SystemSrkMathiasCopeman(300.0, 1.0), "water", 300.0,
            1.0, PhaseType.LIQUID));
    state("srk_matcop_water_700K_200bar",
        pure("srk_matcop", () -> new SystemSrkMathiasCopeman(700.0, 200.0), "water", 700.0,
            200.0, PhaseType.GAS));
    state("pr_matcop_water_300K_1bar",
        pure("pr_matcop", () -> new SystemPrMathiasCopeman(300.0, 1.0), "water", 300.0,
            1.0, PhaseType.LIQUID));
    state("pr_matcop_water_700K_200bar",
        pure("pr_matcop", () -> new SystemPrMathiasCopeman(700.0, 200.0), "water", 700.0,
            200.0, PhaseType.GAS));
    state("pr_matcop_teg_400K_1bar",
        pure("pr_matcop", () -> new SystemPrMathiasCopeman(400.0, 1.0), "TEG", 400.0, 1.0,
            PhaseType.LIQUID));
    state("pr_gassem_methane_250K_100bar",
        pure("pr_gassem", () -> new SystemPrGassemEos(250.0, 100.0), "methane", 250.0,
            100.0, PhaseType.GAS));
  }
}
