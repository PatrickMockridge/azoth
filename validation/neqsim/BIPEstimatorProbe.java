// NeqSim's `BIPEstimator`, so azoth's three BIP estimates have an oracle this repo re-runs.
//
//     javac -proc:none -cp neqsim-b40bb11.jar BIPEstimatorProbe.java
//     java -cp .:neqsim-b40bb11.jar BIPEstimatorProbe > captures/bip_estimator_probe.tsv
//
// The upstream `BIPEstimatorTest` gives exact expectations only for the mercury C10 pair and
// for the two equality branches (same component, and the Katz/Chueh fallback); the general
// Chueh-Prausnitz and Katz-Firoozabadi values are bounded, not pinned. This probe prints the
// values the specs pin, including the boundary rows and the source's `0.0` sentinels.
//
// **The critical volume is the class's own unit, cm^3/mol.** `Component.getCriticalVolume()`
// returns the `critvol` column unconverted; the vendored databank column and the calc's input
// are m^3/mol, so every row prints both. `getMolarMass()` is kg/mol; the Katz correlation and
// the mercury correlation convert to g/mol, and every row prints g/mol beside the kg/mol.
//
// The TBP rows use `addTBPfraction(name, moles, molarMass, density)` with the molar mass in
// kg/mol, which is the upstream test's own construction for the C10 cut.

import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.mixingrule.BIPEstimator;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

public class BIPEstimatorProbe {

  private static final double T = 298.15;
  private static final double P = 10.0;

  public static void main(String[] args) {
    System.out.println("# azoth BIPEstimatorProbe - NeqSim's thermo.mixingrule.BIPEstimator at b40bb113.");
    System.out.println("# Critical volume is cm^3/mol as the class stores it; m^3/mol is that / 1e6.");
    System.out.println("# Molar mass is kg/mol as the class stores it; g/mol is that * 1000.");
    System.out.println("# Tb is K; kij is dimensionless.");

    chueh();
    katz();
    mercury();
    classification();
  }

  /** A fluid of named databank components, one mole each, with the database created. */
  private static SystemInterface fluid(String... names) {
    SystemInterface fluid = new SystemSrkEos(T, P);
    for (String name : names) {
      fluid.addComponent(name, 1.0);
    }
    fluid.createDatabase(true);
    return fluid;
  }

  private static void row(String key, double value) {
    System.out.println(key + " = " + value);
  }

  private static void row(String key, String value) {
    System.out.println(key + " = " + value);
  }

  private static void chueh() {
    System.out.println();
    System.out.println("# Chueh-Prausnitz (1967): kij = 1 - (2*sqrt(r1*r2)/(r1+r2))^n, n default 3.0");

    chuehPair("chueh.methane_n_heptane", "methane", "n-heptane");
    chuehPair("chueh.ethane_propane", "ethane", "propane");

    SystemInterface same = fluid("methane");
    ComponentInterface methane = same.getComponent("methane");
    row("chueh.methane_methane.kij", BIPEstimator.estimateChuehPrausnitz(methane, methane));

    SystemInterface custom = fluid("methane", "n-heptane");
    row("chueh.methane_n_heptane.exponent_2_5.kij",
        BIPEstimator.estimateChuehPrausnitz(custom.getComponent("methane"),
            custom.getComponent("n-heptane"), 2.5));

    row("chueh.null_pair.kij", BIPEstimator.estimateChuehPrausnitz(null, null));

    SystemInterface zero = fluid("methane", "n-heptane");
    ComponentInterface zeroMethane = zero.getComponent("methane");
    zeroMethane.setCriticalVolume(0.0);
    row("chueh.zero_vc.kij",
        BIPEstimator.estimateChuehPrausnitz(zeroMethane, zero.getComponent("n-heptane")));
  }

  private static void chuehPair(String label, String first, String second) {
    SystemInterface fluid = fluid(first, second);
    ComponentInterface c1 = fluid.getComponent(first);
    ComponentInterface c2 = fluid.getComponent(second);
    row(label + ".Vc1_cm3", c1.getCriticalVolume());
    row(label + ".Vc2_cm3", c2.getCriticalVolume());
    row(label + ".Vc1_m3", c1.getCriticalVolume() / 1.0e6);
    row(label + ".Vc2_m3", c2.getCriticalVolume() / 1.0e6);
    row(label + ".kij", BIPEstimator.estimateChuehPrausnitz(c1, c2));
    row(label + ".kij_reverse", BIPEstimator.estimateChuehPrausnitz(c2, c1));
  }

  private static void katz() {
    System.out.println();
    System.out.println("# Katz-Firoozabadi (1978): A + B*sqrt(MW - 86) for MW > 86 g/mol, else Chueh-Prausnitz");

    SystemInterface c10 = new SystemSrkEos(T, P);
    c10.addComponent("methane", 1.0);
    c10.addTBPfraction("C10", 0.1, 0.140, 0.78);
    c10.createDatabase(true);
    katzRow("katz.methane_C10", c10.getPhase(0).getComponent(0), c10.getPhase(0).getComponent(1));

    SystemInterface light = fluid("methane", "propane");
    katzRow("katz.methane_propane_fallback", light.getComponent("methane"),
        light.getComponent("propane"));
    row("katz.methane_propane_fallback.chueh",
        BIPEstimator.estimateChuehPrausnitz(light.getComponent("methane"),
            light.getComponent("propane")));

    katzTbp(0.086, "katz.boundary_86");
    katzTbp(0.086001, "katz.boundary_above_86");
    katzTbp(0.2, "katz.heavy_200");

    row("katz.null_pair.kij", BIPEstimator.estimateKatzFiroozabadi(null, null));
  }

  private static void katzRow(String label, ComponentInterface methane, ComponentInterface heavy) {
    row(label + ".Tb_K", heavy.getNormalBoilingPoint());
    row(label + ".MW_g_per_mol", heavy.getMolarMass() * 1000.0);
    row(label + ".Vc_methane_cm3", methane.getCriticalVolume());
    row(label + ".Vc_heavy_cm3", heavy.getCriticalVolume());
    row(label + ".kij", BIPEstimator.estimateKatzFiroozabadi(methane, heavy));
  }

  private static void katzTbp(double molarMassKgPerMol, String label) {
    SystemInterface fluid = new SystemSrkEos(T, P);
    fluid.addComponent("methane", 1.0);
    fluid.addTBPfraction("CUT", 0.1, molarMassKgPerMol, 0.78);
    fluid.createDatabase(true);
    katzRow(label, fluid.getPhase(0).getComponent(0), fluid.getPhase(0).getComponent(1));
  }

  private static void mercury() {
    System.out.println();
    System.out.println("# Mercury-hydrocarbon (mercury-solubility thesis Eq. 7.2): A*Tb + B*MW + C");
    System.out.println("# eligibility: MW > 30.07 g/mol and Tb > 0; an ineligible pair returns 0.0");

    SystemInterface c10 = new SystemSrkEos(T, P);
    c10.addComponent("mercury", 1.0e-6);
    c10.addTBPfraction("C10", 0.1, 0.140, 0.78);
    c10.createDatabase(true);
    mercuryPair("mercury.C10_paraffinic", c10.getPhase(0).getComponent(0),
        c10.getPhase(0).getComponent(1));

    mercuryPair("mercury.benzene_aromatic", "benzene");
    mercuryPair("mercury.c_hexane_naphthenic", "c-hexane");
    mercuryPair("mercury.n_heptane_paraffinic", "n-heptane");
    mercuryPair("mercury.ethane_ineligible_mw", "ethane");
    mercuryPair("mercury.water_ineligible_hydrocarbon", "water");

    SystemInterface zeroTb = mercuryNamed("n-heptane");
    ComponentInterface heptane = zeroTb.getComponent("n-heptane");
    heptane.setNormalBoilingPoint(0.0);
    mercuryPair("mercury.n_heptane_ineligible_tb", zeroTb.getComponent("mercury"), heptane);
  }

  private static SystemInterface mercuryNamed(String hydrocarbon) {
    SystemInterface fluid = new SystemSrkEos(T, P);
    fluid.addComponent("mercury", 1.0e-6);
    fluid.addComponent(hydrocarbon, 0.3);
    fluid.createDatabase(true);
    return fluid;
  }

  private static void mercuryPair(String label, String hydrocarbon) {
    SystemInterface fluid = mercuryNamed(hydrocarbon);
    mercuryPair(label, fluid.getComponent("mercury"), fluid.getComponent(hydrocarbon));
  }

  private static void mercuryPair(String label, ComponentInterface mercury,
      ComponentInterface hydrocarbon) {
    row(label + ".Tb_K", hydrocarbon.getNormalBoilingPoint());
    row(label + ".MW_g_per_mol", hydrocarbon.getMolarMass() * 1000.0);
    row(label + ".type",
        BIPEstimator.classifyHydrocarbonType(hydrocarbon).name().toLowerCase());
    row(label + ".can_estimate",
        BIPEstimator.canEstimateMercuryHydrocarbonKij(mercury, hydrocarbon) ? "true" : "false");
    row(label + ".kij_srk_twu",
        BIPEstimator.estimateMercuryHydrocarbonKij(mercury, hydrocarbon, false));
    row(label + ".kij_pr_mc",
        BIPEstimator.estimateMercuryHydrocarbonKij(mercury, hydrocarbon, true));
  }

  private static void classification() {
    System.out.println();
    System.out.println("# classifyHydrocarbonType: the name rule the mercury correlation dispatches on");
    SystemInterface fluid = fluid("benzene", "c-hexane", "n-heptane");
    for (String name : new String[] {"benzene", "c-hexane", "n-heptane"}) {
      row("classify." + name.replace('-', '_'),
          BIPEstimator.classifyHydrocarbonType(fluid.getComponent(name)).name().toLowerCase());
    }
  }
}
