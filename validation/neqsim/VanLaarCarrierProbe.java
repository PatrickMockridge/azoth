// The oracle for the `SystemVanLaarActivitySRK` carrier hooks and its public helper
// family. `eos.ge_flash` already carries the direct gamma-phi loop for the Van Laar
// liquid; this probe records what the system adds to it:
//
//   - initial K values (CO2 1e20, water 1e-5, nitric acid 1e-10, sulfuric acid 1e-30);
//   - the CO2-rich trace-carrier vapour fugacity override for water/HNO3/H2SO4;
//   - the 0.45 cap on material nitric acid's K;
//   - the 0.25 (0.05 near a phase boundary) damped log-K update;
//   - the trace-phase collapse and gamma-phi acceptance;
//   - the HNO3 critical-constant tuning and the CO2-water/CO2-acid kij fits;
//   - the public acid/water solubility helpers and the pure-CO2 density.
//
//     javac -proc:none -cp neqsim-0e34f48.jar VanLaarCarrierProbe.java
//     java -cp .:neqsim-0e34f48.jar VanLaarCarrierProbe > captures/van_laar_carrier_probe.tsv

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseGEVanLaarAcid;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemVanLaarActivitySRK;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class VanLaarCarrierProbe {

  private static final double PASCALS_PER_BAR = 1.0e5;
  private static final String[] ACTIVITY = {"water", "nitric acid", "sulfuric acid"};

  private VanLaarCarrierProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-52s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-52s %s%n", label, value);
  }

  private static SystemVanLaarActivitySRK build(double temperature, double pressure, String[] names,
      double[] moles) {
    SystemVanLaarActivitySRK system = new SystemVanLaarActivitySRK(temperature, pressure);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], moles[i]);
    }
    system.createDatabase(true);
    system.setMixingRule("classic");
    return system;
  }

  private static PhaseInterface vanLaarLiquid(SystemInterface system) {
    for (int i = 0; i < system.getNumberOfPhases(); i++) {
      if (system.getPhase(i) instanceof PhaseGEVanLaarAcid) {
        return system.getPhase(i);
      }
    }
    return null;
  }

  private static PhaseInterface co2Rich(SystemInterface system) {
    PhaseInterface best = null;
    double bestX = -1.0;
    for (int i = 0; i < system.getNumberOfPhases(); i++) {
      PhaseInterface phase = system.getPhase(i);
      if (phase.hasComponent("CO2") && phase.getComponent("CO2").getx() > bestX) {
        bestX = phase.getComponent("CO2").getx();
        best = phase;
      }
    }
    return best;
  }

  private static void flash(String label, double temperature, double pressure, String[] names,
      double[] moles) {
    System.out.println("=== " + label);
    SystemVanLaarActivitySRK system = build(temperature, pressure, names, moles);
    row("T_K", system.getTemperature());
    row("P_bar", system.getPressure());
    row("n_total", system.getTotalNumberOfMoles());
    for (int i = 0; i < names.length; i++) {
      row("feed.z." + names[i], moles[i] / system.getTotalNumberOfMoles());
    }
    try {
      new ThermodynamicOperations(system).TPflash();
      system.init(1);
    } catch (RuntimeException ex) {
      row("flash_failed", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      System.out.println();
      return;
    }
    system.initProperties();
    row("n_phases", system.getNumberOfPhases());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      String prefix = "phase." + p + ".";
      row(prefix + "class", phase.getClass().getSimpleName());
      row(prefix + "type", phase.getType().toString());
      row(prefix + "creation_index", system.getPhaseIndex(p));
      row(prefix + "beta", phase.getBeta());
      row(prefix + "density_kg_per_m3", phase.getPhysicalProperties().getDensity());
      row(prefix + "Z", phase.getZ());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface c = phase.getComponent(i);
        row(prefix + "x." + c.getComponentName(), c.getx());
        row(prefix + "moles." + c.getComponentName(), c.getNumberOfMolesInPhase());
        row(prefix + "K." + c.getComponentName(), c.getK());
        row(prefix + "ln_phi." + c.getComponentName(), c.getLogFugacityCoefficient());
      }
    }
    PhaseInterface vapour = co2Rich(system);
    PhaseInterface liquid = vanLaarLiquid(system);
    if (vapour != null) {
      boolean rich = vapour.hasComponent("CO2") && vapour.getComponent("CO2").getx() >= 0.80;
      row("co2_rich_phase_is_predominant", rich ? 1.0 : 0.0);
      row("co2_rich_phase_co2_x", vapour.hasComponent("CO2") ? vapour.getComponent("CO2").getx() : Double.NaN);
      for (String name : ACTIVITY) {
        if (vapour.hasComponent(name)) {
          row("carrier_phi." + name, system.carbonDioxideCarrierFugacityCoefficient(name));
          row("gamma_phi_vapour_phi." + name,
              system.getGammaPhiVapourFugacityCoefficient(vapour.getComponent(name), vapour));
        }
      }
    }
    row("liquid_present", liquid == null ? 0.0 : 1.0);
    System.out.println();
  }

  private static void helpers() {
    System.out.println("=== helpers.kij_and_density");
    for (double density : new double[] {0.0, 100.0, 319.0, 400.0, 700.0, 1054.0, 1200.0}) {
      row("kij_from_density.d_" + density,
          SystemVanLaarActivitySRK.carbonDioxideNitricAcidKijFromDensity(density));
    }
    double[][] solubilityStates = {
        {0.0, 100.0}, {24.0, 98.6}, {40.0, 100.0}, {48.0, 119.0},
        {53.0, 98.6}, {53.0, 101.3}, {25.0, 94.6}, {-21.0, 20.0}, {-29.0, 20.0},
    };
    for (double[] state : solubilityStates) {
      double t = state[0];
      double p = state[1];
      row("pure_co2_density.T_" + t + ".P_" + p,
          SystemVanLaarActivitySRK.pureCarbonDioxideDensityKgM3(t, p));
      row("kij_hno3.T_" + t + ".P_" + p, SystemVanLaarActivitySRK.carbonDioxideNitricAcidKij(t, p));
      row("kij_h2so4.T_" + t, SystemVanLaarActivitySRK.carbonDioxideSulfuricAcidKij(t));
    }
    row("kij_hno3.density_probe.48.99_3", SystemVanLaarActivitySRK.carbonDioxideNitricAcidKij(48.0, 99.3));
    row("kij_hno3.density_probe.48.169_1", SystemVanLaarActivitySRK.carbonDioxideNitricAcidKij(48.0, 169.1));

    System.out.println();
    System.out.println("=== helpers.solubility");
    double[][] acidStates = {
        {65.0, 35.0, 0.0, 100.0}, {65.0, 35.0, 24.0, 98.6}, {65.0, 35.0, 40.0, 100.0},
        {65.0, 35.0, 48.0, 119.0}, {65.0, 35.0, 53.0, 98.6}, {65.0, 35.0, 53.0, 101.3},
        {65.0, 35.0, -21.0, 20.0}, {65.0, 35.0, -29.0, 20.0},
    };
    for (double[] state : acidStates) {
      double t = state[2];
      double p = state[3];
      row("hno3_ppm.T_" + t + ".P_" + p,
          SystemVanLaarActivitySRK.acidSolubilityInCarbonDioxidePpm("nitric acid",
              state[0], state[1], t, p));
      row("water_in_hno3_source_ppm.T_" + t + ".P_" + p,
          SystemVanLaarActivitySRK.componentSolubilityInCarbonDioxidePpm("water", "nitric acid",
              state[0], state[1], t, p));
    }
    row("h2so4_ppm.98_2.25C.94_6bar",
        SystemVanLaarActivitySRK.acidSolubilityInCarbonDioxidePpm("sulfuric acid", 98.0, 2.0, 25.0, 94.6));
    row("water_in_h2so4_source_ppm.98_2.40C.100bar",
        SystemVanLaarActivitySRK.componentSolubilityInCarbonDioxidePpm("water", "sulfuric acid",
            98.0, 2.0, 40.0, 100.0));
    System.out.println();
  }

  private static void hooks() {
    System.out.println("=== hooks.relax_and_constrain");
    SystemVanLaarActivitySRK system = new SystemVanLaarActivitySRK(293.15, 20.0);
    system.setBeta(0.5);
    row("relax_interior.prev_1.target_1e-4", system.relaxGammaPhiKValue(1.0, 1.0e-4));
    system.setBeta(1.0 - 1.0e-6);
    row("relax_boundary.prev_1.target_1e-4", system.relaxGammaPhiKValue(1.0, 1.0e-4));
    row("relax_invalid_prev", system.relaxGammaPhiKValue(-1.0, 1.0e-4));
    system.setBeta(0.5);
    system.addComponent("CO2", 1.0);
    system.addComponent("water", 1.0e-8);
    system.addComponent("nitric acid", 1.0);
    system.createDatabase(true);
    system.setMixingRule("classic");
    system.init(0);
    ComponentInterface nitric = system.getPhase(0).getComponent("nitric acid");
    row("constrain_material_hno3.target_1000", system.constrainGammaPhiKValue(nitric, 1000.0));
    row("constrain_material_hno3.target_0_1", system.constrainGammaPhiKValue(nitric, 0.1));
    system.getPhase(0).getComponent("nitric acid").setz(0.0);
    row("constrain_trace_hno3.target_1000", system.constrainGammaPhiKValue(nitric, 1000.0));
    System.out.println();
  }

  public static void main(String[] args) {
    helpers();
    hooks();

    flash("two_phase_273_15K_1bar",
        273.15, 1.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {10.0, 0.70, 0.15, 0.15});
    flash("co2_rich_313_15K_100bar",
        313.15, 100.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 1000.0, 3.0, 1.0});
    flash("raw_sulfuric_split_313_15K_100bar",
        313.15, 100.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 1000.0, 1.0e-30, 3.0});
    flash("mixed_acid_53C_100bar",
        273.15 + 53.0, 100.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 30.0, 3.0, 1.0});
    flash("low_ppm_sulfuric_20C_20bar",
        273.15 + 20.0, 20.0,
        new String[] {"CO2", "water", "sulfuric acid"},
        new double[] {1.0e6, 50.0, 1.0});
    for (double sulfuric : new double[] {1.0e-6, 0.01, 0.1}) {
      flash("mixed_trace_sulfuric_" + sulfuric + "_20C_20bar",
          273.15 + 20.0, 20.0,
          new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
          new double[] {1.0e6, 50.0, 50.0, sulfuric});
    }
    flash("dry_hno3_-20C_20bar",
        273.15 - 20.0, 20.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 0.0, 1.0e6, 0.0});
    flash("hno3_lower_inventory_20C_100bar",
        273.15, 100.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 5.0e5, 10000.0, 0.0});
    flash("hno3_higher_inventory_20C_100bar",
        273.15, 100.0,
        new String[] {"CO2", "water", "nitric acid", "sulfuric acid"},
        new double[] {1.0e6, 5.0e5, 20000.0, 0.0});
  }
}
