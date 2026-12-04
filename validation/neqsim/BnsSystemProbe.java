// The oracle for `SystemBnsEos`'s characterisation: the pseudo-criticals, the
// hydrocarbon specific gravity, the fixed six-slot arrays, the heat-capacity
// polynomials and the helium row. The class keeps its arrays private; this probe
// reads them reflectively, prints them beside the phase's own component state,
// and records the composition-call statefulness (helum, once present, stays).
//
//     javac -proc:none -cp neqsim-588eeac.jar BnsSystemProbe.java
//     java -cp .:neqsim-588eeac.jar BnsSystemProbe > captures/bns_system_probe.tsv
//
// NeqSim 3.30.0, commit 0e34f48d4fea4810feab5404541d7faf3f6fd8b1.

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.thermo.component.ComponentBNS;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemBnsEos;
import neqsim.thermo.system.SystemInterface;

public final class BnsSystemProbe {

  private BnsSystemProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-44s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-44s %s%n", label, value);
  }

  private static void rows(String prefix, double[] values) {
    if (values == null) {
      row(prefix, "absent");
      return;
    }
    for (int i = 0; i < values.length; i++) {
      row(prefix + i, values[i]);
    }
  }

  private static Object field(Object target, String name) {
    try {
      Field f = target.getClass().getDeclaredField(name);
      f.setAccessible(true);
      return f.get(target);
    } catch (ReflectiveOperationException ex) {
      return "absent: " + ex.getClass().getSimpleName();
    }
  }

  private static double scalar(Object target, String name) {
    Object value = field(target, name);
    return value instanceof Double d ? d : Double.NaN;
  }

  private static boolean truth(Object target, String name) {
    Object value = field(target, name);
    return value instanceof Boolean b && b;
  }

  private static void arrays(String title, SystemInterface fluid) {
    System.out.println("=== " + title);
    row("class", fluid.getClass().getSimpleName());
    row("model_name", fluid.getModelName());
    row("component_count", fluid.getNumberOfComponents());
    row("relative_density", scalar(fluid, "relativeDensity"));
    row("associated_gas", String.valueOf(truth(fluid, "associatedGas")));
    row("helium_mole_fraction", scalar(fluid, "heliumMoleFraction"));
    row("components_initialized", String.valueOf(truth(fluid, "componentsInitialized")));
    try {
      Method m = fluid.getClass().getDeclaredMethod("hydrocarbonSg");
      m.setAccessible(true);
      row("hydrocarbon_sg", (Double) m.invoke(fluid));
    } catch (ReflectiveOperationException ex) {
      row("hydrocarbon_sg", "absent: " + ex.getClass().getSimpleName());
    }
    rows("zfractions.", (double[]) field(fluid, "zfractions"));
    rows("tc_K.", (double[]) field(fluid, "tcs"));
    rows("pc_bar.", (double[]) field(fluid, "pcs"));
    rows("molar_mass_kg_per_mol.", (double[]) field(fluid, "mws"));
    rows("acentric_factor.", (double[]) field(fluid, "acfs"));
    rows("omega_a.", (double[]) field(fluid, "omegaA"));
    rows("omega_b.", (double[]) field(fluid, "omegaB"));
    rows("volume_shift.", (double[]) field(fluid, "vshift"));
    System.out.println();
  }

  private static void phaseState(String title, SystemInterface fluid) {
    System.out.println("=== " + title);
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, PhaseType.GAS);
    try {
      fluid.init(3);
    } catch (RuntimeException ex) {
      row("phase_failed", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      System.out.println();
      return;
    }
    PhaseInterface p = fluid.getPhase(0);
    row("phase_class", p.getClass().getSimpleName());
    row("phase_type", p.getType().toString());
    row("Z", p.getZ());
    row("density_kg_per_m3", p.getDensity());
    row("molar_volume_internal", p.getMolarVolume());
    row("molar_volume_m3_per_mol", p.getMolarVolume() * 1.0e-5);
    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("Cpres_J_per_molK", p.getCpres());
    if (p instanceof PhaseEos eos) {
      row("mixing_rule_class", eos.getMixingRule().getClass().getSimpleName());
      double[][] bip = eos.getMixingRule().getBinaryInteractionParameters();
      for (int i = 0; i < bip.length; i++) {
        for (int j = 0; j < bip[i].length; j++) {
          row("kij." + i + "." + j, bip[i][j]);
        }
      }
    }
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentBNS c = (ComponentBNS) p.getComponent(i);
      String prefix = "comp." + i + ".";
      row(prefix + "name", c.getComponentName());
      row(prefix + "x", c.getx());
      row(prefix + "tc_K", c.getTC());
      row(prefix + "pc_bar", c.getPC());
      row(prefix + "molar_mass_kg_per_mol", c.getMolarMass());
      row(prefix + "omega", c.getAcentricFactor());
      row(prefix + "omega_b", c.getOmegaB());
      row(prefix + "volume_correction", c.getVolumeCorrection());
      row(prefix + "volume_correction_const", c.getVolumeCorrectionConst());
      row(prefix + "a", c.geta());
      row(prefix + "b", c.getb());
      row(prefix + "ln_phi", c.getLogFugacityCoefficient());
      row(prefix + "cp_a", c.getCpA());
      row(prefix + "cp_b", c.getCpB());
      row(prefix + "cp_c", c.getCpC());
      row(prefix + "cp_d", c.getCpD());
      row(prefix + "cp_e", c.getCpE());
    }
    System.out.println();
  }

  private static SystemBnsEos composed(double sg, double yco2, double yh2s, double yn2,
      double yh2, double yhe, boolean associated) {
    SystemBnsEos fluid = new SystemBnsEos(300.0, 100.0);
    fluid.setComposition(sg, yco2, yh2s, yn2, yh2, yhe, associated);
    return fluid;
  }

  private static void composition(String title, double sg, double yco2, double yh2s, double yn2,
      double yh2, double yhe, boolean associated) {
    arrays(title, composed(sg, yco2, yh2s, yn2, yh2, yhe, associated));
  }

  public static void main(String[] args) {
    composition("bns_sg065_co2_002_h2s_001_n2_001", 0.65, 0.02, 0.01, 0.01, 0.0, 0.0, false);
    composition("bns_sg065_associated", 0.65, 0.02, 0.01, 0.01, 0.0, 0.0, true);
    composition("bns_sg055_dry", 0.55, 0.0, 0.0, 0.0, 0.0, 0.0, false);
    composition("bns_sg090_co2_010_n2_005_associated", 0.90, 0.10, 0.0, 0.05, 0.0, 0.0, true);
    composition("bns_helium_0005", 0.75, 0.0, 0.0, 0.0, 0.0, 0.005, false);

    // Helium, once present, stays in the slot count across a second composition call.
    SystemBnsEos sticky = composed(0.75, 0.0, 0.0, 0.0, 0.0, 0.005, false);
    sticky.setComposition(0.75, 0.0, 0.0, 0.0, 0.0, false);
    arrays("bns_helium_then_five_argument", sticky);

    state("bns_phase_sg065_hexane_slots_300K_100bar",
        composed(0.65, 0.02, 0.01, 0.01, 0.0, 0.005, false));
    state("bns_phase_sg090_associated_300K_100bar",
        composed(0.90, 0.10, 0.0, 0.05, 0.01, 0.0, true));

    error("negative_fraction", 0.65, -0.01, 0.0, 0.0, 0.0, 0.0, false);
    error("fractions_sum_over_one", 0.65, 0.5, 0.3, 0.3, 0.0, 0.0, false);
    error("relative_density_zero", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, false);
  }

  private static void state(String title, SystemInterface fluid) {
    arrays(title + "_arrays", fluid);
    phaseState(title + "_phase", fluid);
  }

  private static void error(String title, double sg, double yco2, double yh2s, double yn2,
      double yh2, double yhe, boolean associated) {
    System.out.println("=== bns_error_" + title);
    try {
      composed(sg, yco2, yh2s, yn2, yh2, yhe, associated);
      row("error", "none");
    } catch (RuntimeException ex) {
      row("error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    System.out.println();
  }
}
