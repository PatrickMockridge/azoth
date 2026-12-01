// The oracle for the component-side classes in `tier1.cubic_eos_breadth.port`:
// `ComponentSrk` (constants, RacketZ volume shift, surface-tension influence),
// `ComponentRK`, `ComponentTST`, `ComponentSrkPeneloux`, `ComponentBNS` and
// `ComponentAmmoniaEos`, plus the already-ported TST/BWRS/Peneloux phase states
// re-measured at this pin.
//
//     javac -proc:none -cp neqsim-0e34f48.jar CubicComponentProbe.java
//     java -cp .:neqsim-0e34f48.jar CubicComponentProbe > captures/cubic_component_probe.tsv
//
// NeqSim 3.30.0, commit 0e34f48d4fea4810feab5404541d7faf3f6fd8b1.

import java.util.Locale;
import java.util.function.Supplier;
import neqsim.thermo.component.ComponentAmmoniaEos;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.component.ComponentRK;
import neqsim.thermo.component.ComponentSrk;
import neqsim.thermo.component.ComponentSrkPeneloux;
import neqsim.thermo.component.ComponentTST;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemAmmoniaEos;
import neqsim.thermo.system.SystemBWRSEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemSrkPenelouxEos;
import neqsim.thermo.system.SystemTSTEos;
import neqsim.thermo.system.SystemRKEos;

public final class CubicComponentProbe {

  private CubicComponentProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-56s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-56s %s%n", label, value);
  }

  private static SystemInterface build(Supplier<SystemInterface> supplier, String[] names,
      double[] fractions, double temperature, double pressure) {
    SystemInterface fluid = supplier.get();
    fluid.setTemperature(temperature);
    fluid.setPressure(pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], fractions[i]);
    }
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    return fluid;
  }

  private static PhaseInterface forced(SystemInterface fluid, PhaseType type) {
    fluid.setPhaseType(0, type);
    fluid.init(3);
    return fluid.getPhase(0);
  }

  private static void phaseState(String label, PhaseInterface p) {
    System.out.println("=== " + label);
    row("phase_class", p.getClass().getSimpleName());
    row("phase_type", p.getType().toString());
    row("T_K", p.getTemperature());
    row("P_bar", p.getPressure());
    row("Z", p.getZ());
    row("density_kg_per_m3", p.getDensity());
    row("molar_volume_internal", p.getMolarVolume());
    row("molar_volume_m3_per_mol", p.getMolarVolume() * 1.0e-5);
    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("Cpres_J_per_molK", p.getCpres());
    if (p instanceof PhaseEos eos) {
      row("mixing_rule_class", eos.getMixingRule().getClass().getSimpleName());
    }
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentEos c = (ComponentEos) p.getComponent(i);
      String prefix = "comp." + i + ".";
      row(prefix + "name", c.getComponentName());
      row(prefix + "x", c.getx());
      row(prefix + "tc_K", c.getTC());
      row(prefix + "pc_bar", c.getPC());
      row(prefix + "omega", c.getAcentricFactor());
      row(prefix + "molar_mass_kg_per_mol", c.getMolarMass());
      row(prefix + "racket_z", c.getRacketZ());
      row(prefix + "volume_correction", c.getVolumeCorrection());
      row(prefix + "volume_correction_const", c.getVolumeCorrectionConst());
      row(prefix + "a", c.geta());
      row(prefix + "calca", c.calca());
      row(prefix + "b", c.getb());
      row(prefix + "calcb", c.calcb());
      row(prefix + "Ai", c.getAi());
      row(prefix + "Bi", c.getBi());
      row(prefix + "ln_phi", c.getLogFugacityCoefficient());
    }
    System.out.println();
  }

  private static void constants(String label, Supplier<SystemInterface> supplier, String name,
      double temperature, double pressure, PhaseType type) {
    PhaseInterface p = forced(build(supplier, new String[] {name}, new double[] {1.0},
        temperature, pressure), type);
    phaseState(label, p);
  }

  private static void influence(String label, SystemInterface fluid, double[] temperatures) {
    System.out.println("=== " + label);
    PhaseInterface p = forced(fluid, PhaseType.LIQUID);
    ComponentSrk c = (ComponentSrk) p.getComponent(0);
    row("component", c.getComponentName());
    row("tc_K", c.getTC());
    row("omega", c.getAcentricFactor());
    for (double t : temperatures) {
      row("influence_at_T_" + t, c.getSurfaceTenisionInfluenceParameter(t));
    }
    System.out.println();
  }

  private static void ammonia(String label, double temperature, double pressure, PhaseType type) {
    SystemInterface fluid = build(() -> new SystemAmmoniaEos(temperature, pressure),
        new String[] {"ammonia"}, new double[] {1.0}, temperature, pressure);
    PhaseInterface p = forced(fluid, type);
    System.out.println("=== " + label);
    row("phase_class", p.getClass().getSimpleName());
    row("phase_type", p.getType().toString());
    row("Z", p.getZ());
    row("molar_volume_internal", p.getMolarVolume());
    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("Cpres_J_per_molK", p.getCpres());
    ComponentAmmoniaEos c = (ComponentAmmoniaEos) p.getComponent(0);
    row("calca", c.calca());
    row("calcb", c.calcb());
    row("alpha_1", c.alpha(1.0));
    row("volume_correction", c.getVolumeCorrection());
    row("dFdN", c.dFdN(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
    row("dFdNdT", c.dFdNdT(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
    row("dFdNdV", c.dFdNdV(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
    row("fugcoef", c.fugcoef(p));
    row("ln_phi", c.getLogFugacityCoefficient());
    System.out.println();
  }

  public static void main(String[] args) {
    String[] srkComponents = {"methane", "propane", "water", "helium", "CO2"};
    for (String name : srkComponents) {
      constants("component_srk_" + name, () -> new SystemSrkEos(300.0, 10.0), name, 300.0, 10.0,
          PhaseType.GAS);
    }
    constants("component_rk_methane", () -> new SystemRKEos(300.0, 10.0), "methane", 300.0,
        10.0, PhaseType.GAS);
    constants("component_rk_propane", () -> new SystemRKEos(300.0, 10.0), "propane", 300.0,
        10.0, PhaseType.LIQUID);
    constants("component_tst_methane", () -> new SystemTSTEos(300.0, 10.0), "methane", 300.0,
        10.0, PhaseType.GAS);
    constants("component_srk_peneloux_methane", () -> new SystemSrkPenelouxEos(300.0, 10.0),
        "methane", 300.0, 10.0, PhaseType.GAS);

    // `ComponentRK.getQpure` and its derivatives, on the RK phase's component.
    SystemInterface rk = build(() -> new SystemRKEos(300.0, 10.0),
        new String[] {"propane"}, new double[] {1.0}, 300.0, 10.0);
    PhaseInterface rkp = forced(rk, PhaseType.LIQUID);
    ComponentRK rkc = (ComponentRK) rkp.getComponent(0);
    System.out.println("=== component_rk_qpure_propane");
    for (double t : new double[] {250.0, 300.0, 350.0, 400.0}) {
      row("qpure_at_T_" + t, rkc.getQpure(t));
      row("dqpure_dT_at_T_" + t, rkc.getdQpuredT(t));
      row("d2qpure_dT2_at_T_" + t, rkc.getdQpuredTdT(t));
    }
    System.out.println();

    double[] grid = {250.0, 300.0, 400.0};
    String[] influenceNames = {"methane", "CO2", "water", "MEG", "TEG"};
    for (String name : influenceNames) {
      SystemInterface fluid = build(() -> new SystemSrkEos(300.0, 1.0), new String[] {name},
          new double[] {1.0}, 300.0, 1.0);
      influence("influence_srk_" + name, fluid, grid);
    }
    SystemInterface co2 = build(() -> new SystemSrkEos(300.0, 1.0), new String[] {"CO2"},
        new double[] {1.0}, 300.0, 1.0);
    influence("influence_srk_CO2_above_tc", co2, new double[] {304.13, 400.0, 500.0});
    SystemInterface water = build(() -> new SystemSrkEos(300.0, 1.0), new String[] {"water"},
        new double[] {1.0}, 300.0, 1.0);
    influence("influence_srk_water_above_tc", water, new double[] {647.1, 700.0, 800.0});

    ammonia("ammonia_298K_10bar_gas", 298.15, 10.0, PhaseType.GAS);
    ammonia("ammonia_300K_1bar_gas", 300.0, 1.0, PhaseType.GAS);
    ammonia("ammonia_350K_100bar_gas", 350.0, 100.0, PhaseType.GAS);
    ammonia("ammonia_293K_5bar_gas", 293.15, 5.0, PhaseType.GAS);
    ammonia("ammonia_293K_5bar_liquid", 293.15, 5.0, PhaseType.LIQUID);
    ammonia("ammonia_293K_10bar_liquid", 293.15, 10.0, PhaseType.LIQUID);

    // The already-ported phases, re-measured at this pin.
    PhaseInterface tst = forced(build(() -> new SystemTSTEos(300.0, 50.0),
        new String[] {"methane"}, new double[] {1.0}, 300.0, 50.0), PhaseType.GAS);
    phaseState("tst_phase_methane_300K_50bar", tst);
    PhaseInterface bwrs = forced(build(() -> new SystemBWRSEos(300.0, 50.0),
        new String[] {"methane", "n-butane"}, new double[] {0.9, 0.1}, 300.0, 50.0),
        PhaseType.GAS);
    phaseState("bwrs_phase_methane_butane_300K_50bar", bwrs);
    PhaseInterface peneloux = forced(build(() -> new SystemSrkPenelouxEos(300.0, 50.0),
        new String[] {"methane", "ethane", "n-butane"}, new double[] {0.7, 0.2, 0.1}, 300.0,
        50.0), PhaseType.GAS);
    phaseState("srk_peneloux_phase_ternary_300K_50bar", peneloux);
  }
}
