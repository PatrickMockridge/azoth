// The oracle for `PhaseSrkEosvolcor` / `PhasePrEosvolcor`: the translated-volume
// phases behind `SystemSrkEosvolcor` / `SystemPrEosvolcor`. The class writes the
// base cubic at `u = v + C/n`; this probe prints every member of that surface
// beside the untranslated base system's state, so the reduction can be checked
// from the capture alone.
//
// The init sequence is printed separately for the ternary state: after `init(0)`,
// after the first `init(3)` and after a second, because the SRK class fills its
// C caches after `super.init` and the PR class solves the untranslated cubic first.
//
//     javac -proc:none -cp neqsim-588eeac.jar VolcorPhaseProbe.java
//     java -cp .:neqsim-588eeac.jar VolcorPhaseProbe > captures/volcor_phase_probe.tsv
//
// NeqSim 3.30.0, commit 0e34f48d4fea4810feab5404541d7faf3f6fd8b1.

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Locale;
import java.util.function.Supplier;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.component.ComponentPRvolcor;
import neqsim.thermo.component.ComponentSrkvolcor;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhasePrEosvolcor;
import neqsim.thermo.phase.PhaseSrkEosvolcor;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemPrEosvolcor;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemSrkEosvolcor;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class VolcorPhaseProbe {

  private VolcorPhaseProbe() {}

  private static final String[] PHASE_MEMBERS = {"calcg", "calcf", "gV", "gVV", "gVVV", "fv",
      "fVV", "fVVV", "gb", "gc", "fc", "fb", "fcc", "fbc", "fcv", "fBV", "fBB", "gBV", "gBB",
      "gBC", "gCV", "gCC", "F", "FC", "FnC", "FTC", "FBC", "FCV", "FCC", "FCD", "dFdV",
      "dFdVdV", "dFdVdVdV", "dFdT", "dFdTdV", "dFdTdT"};

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-56s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-56s %s%n", label, value);
  }

  private static SystemInterface build(Supplier<SystemInterface> supplier, String[] names,
      double[] fractions, double temperature, double pressure, int phases) {
    SystemInterface fluid = supplier.get();
    fluid.setTemperature(temperature);
    fluid.setPressure(pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], fractions[i]);
    }
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    fluid.setNumberOfPhases(phases);
    fluid.setMaxNumberOfPhases(phases);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    return fluid;
  }

  private static void reflective(String prefix, Object target, String name) {
    try {
      Method method = target.getClass().getMethod(name);
      Object value = method.invoke(target);
      if (value instanceof Double d) {
        row(prefix + name, d);
      } else if (value instanceof Integer i) {
        row(prefix + name, i.doubleValue());
      } else {
        row(prefix + name, String.valueOf(value));
      }
    } catch (NoSuchMethodException ex) {
      row(prefix + name, "absent");
    } catch (IllegalAccessException | InvocationTargetException ex) {
      row(prefix + name, "failed: " + ex.getClass().getSimpleName());
    }
  }

  private static void volcorPhase(String prefix, PhaseInterface p) {
    if (p instanceof PhaseSrkEosvolcor || p instanceof PhasePrEosvolcor) {
      for (String member : PHASE_MEMBERS) {
        reflective(prefix, p, member);
      }
      reflective(prefix, p, "getc");
      reflective(prefix, p, "getC");
      reflective(prefix, p, "getCT");
      reflective(prefix, p, "getCTT");
    }
  }

  private static void componentRows(String prefix, ComponentEos c, PhaseInterface p) {
    row(prefix + "name", c.getComponentName());
    row(prefix + "x", c.getx());
    row(prefix + "tc_K", c.getTC());
    row(prefix + "pc_bar", c.getPC());
    row(prefix + "omega", c.getAcentricFactor());
    row(prefix + "term_class", c.getAttractiveParameter().getClass().getSimpleName());
    row(prefix + "a", c.geta());
    row(prefix + "aT", c.getaT());
    row(prefix + "aDiffT", c.getaDiffT());
    row(prefix + "b", c.getb());
    row(prefix + "Ai", c.getAi());
    row(prefix + "Bi", c.getBi());
    row(prefix + "ln_phi", c.getLogFugacityCoefficient());
    if (c instanceof ComponentSrkvolcor s) {
      row(prefix + "c", s.getc());
      row(prefix + "cT", s.getcT());
      row(prefix + "Ci", s.getCi());
      row(prefix + "CiT", s.getCiT());
      row(prefix + "dFdN", s.dFdN(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "getFC",
          s.getFC(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "dFdNdT",
          s.dFdNdT(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "dFdNdV",
          s.dFdNdV(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      for (int j = 0; j < p.getNumberOfComponents(); j++) {
        row(prefix + "Cij." + j, s.getCij(j));
      }
    } else if (c instanceof ComponentPRvolcor q) {
      row(prefix + "c", q.getc());
      row(prefix + "cT", q.getcT());
      row(prefix + "Ci", q.getCi());
      row(prefix + "CiT", q.getCiT());
      row(prefix + "dFdN", q.dFdN(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "getFC",
          q.getFC(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "dFdNdT",
          q.dFdNdT(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      row(prefix + "dFdNdV",
          q.dFdNdV(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      for (int j = 0; j < p.getNumberOfComponents(); j++) {
        row(prefix + "Cij." + j, q.getCij(j));
      }
    }
  }

  private static void phase(String label, PhaseInterface p) {
    System.out.println("=== " + label);
    row("phase_class", p.getClass().getSimpleName());
    row("phase_type", p.getType().toString());
    row("n_components", p.getNumberOfComponents());
    row("n_phase", p.getNumberOfMolesInPhase());
    row("T_K", p.getTemperature());
    row("P_bar", p.getPressure());
    row("Z", p.getZ());
    row("Zvolcorr", p.getZvolcorr());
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
      volcorPhase("", p);
    }
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      componentRows("comp." + i + ".", (ComponentEos) p.getComponent(i), p);
    }
    System.out.println();
  }

  private record Case(String label, Supplier<SystemInterface> system, String[] names,
      double[] fractions, double temperature, double pressure) {}

  private static final String[] TERNARY = {"methane", "ethane", "n-butane"};
  private static final double[] TERNARY_X = {0.7, 0.2, 0.1};

  private static void forced(Case c, PhaseType type) {
    SystemInterface fluid = build(c.system(), c.names(), c.fractions(), c.temperature(),
        c.pressure(), 1);
    fluid.setPhaseType(0, type);
    fluid.init(3);
    phase(c.label() + "_first_init", fluid.getPhase(0));
    fluid.init(3);
    phase(c.label() + "_second_init", fluid.getPhase(0));
  }

  private static void initSequence(Case c) {
    SystemInterface fluid = build(c.system(), c.names(), c.fractions(), c.temperature(),
        c.pressure(), 1);
    phase(c.label() + "_after_init0", fluid.getPhase(0));
    fluid.setPhaseType(0, PhaseType.GAS);
    fluid.init(3);
    phase(c.label() + "_after_init3_first", fluid.getPhase(0));
    fluid.init(3);
    phase(c.label() + "_after_init3_second", fluid.getPhase(0));
  }

  private static void flashed(Case c) {
    SystemInterface fluid = build(c.system(), c.names(), c.fractions(), c.temperature(),
        c.pressure(), 2);
    new ThermodynamicOperations(fluid).TPflash();
    for (int i = 0; i < fluid.getNumberOfPhases(); i++) {
      phase(c.label() + "_flash_phase" + i, fluid.getPhase(i));
    }
  }

  private static Case state(String label, Supplier<SystemInterface> system, String[] names,
      double[] fractions, double temperature, double pressure) {
    return new Case(label, system, names, fractions, temperature, pressure);
  }

  public static void main(String[] args) {
    String[] tags = {"srk_base", "srk_volcor", "pr_base", "pr_volcor"};
    @SuppressWarnings("unchecked")
    Supplier<SystemInterface>[] systems = new Supplier[] {
        () -> new SystemSrkEos(300.0, 50.0), () -> new SystemSrkEosvolcor(300.0, 50.0),
        () -> new SystemPrEos(300.0, 50.0), () -> new SystemPrEosvolcor(300.0, 50.0)};

    for (int k = 0; k < tags.length; k++) {
      Supplier<SystemInterface> s = systems[k];
      Case methane = state(tags[k] + "_methane_300K_50bar", s, new String[] {"methane"},
          new double[] {1.0}, 300.0, 50.0);
      Case heptane = state(tags[k] + "_nc10_300K_1bar", s, new String[] {"nC10"},
          new double[] {1.0}, 300.0, 1.0);
      Case ternary = state(tags[k] + "_ternary_298K_30bar", s, TERNARY, TERNARY_X, 298.15,
          30.0);
      Case water = state(tags[k] + "_water_298K_1bar", s, new String[] {"water"},
          new double[] {1.0}, 298.0, 1.0);

      forced(methane, PhaseType.GAS);
      forced(heptane, PhaseType.LIQUID);
      forced(ternary, PhaseType.GAS);
      forced(ternary, PhaseType.LIQUID);
      forced(water, PhaseType.LIQUID);
      initSequence(ternary);
      flashed(ternary);
    }

    // The caller-set translation branch the model excludes: CT/CTT are then nonzero.
    SystemInterface driven = build(() -> new SystemSrkEosvolcor(298.15, 30.0), TERNARY,
        TERNARY_X, 298.15, 30.0, 1);
    for (int i = 0; i < driven.getPhase(0).getNumberOfComponents(); i++) {
      ComponentSrkvolcor c = (ComponentSrkvolcor) driven.getPhase(0).getComponent(i);
      c.setVolumeCorrection(1.23e-4);
      c.setVolumeCorrectionT(-4.56e-7);
    }
    driven.setPhaseType(0, PhaseType.LIQUID);
    driven.init(3);
    phase("srk_volcor_caller_volume_correction", driven.getPhase(0));
  }
}
