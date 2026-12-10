// The AGA8-DETAIL equation, printed so each layer can be ported and checked.
//
// `NeqSimAGA8Detail` normalizes a phase into `DETAIL`'s fixed 21-component order and
// asks `DETAIL` for the density at (T, P), the molar mass, and the fifteen-value
// property vector. `DETAIL.SetupDetail` carries the coefficients; this probe prints the
// phase-level answer and, beneath it, the core's own `PropertiesDetail` at three fixed
// molar densities so the arithmetic can be checked without the density solve.
//
// Units are DETAIL's own: p kPa, D mol/L, dpdd kPa/(mol/L), d2pdd2 kPa/(mol/L)^2,
// d2pdtd kPa/(mol/L)/K, dpdt kPa/K, u/h/g J/mol, s/cv/cp J/(mol K), w m/s, jt K/kPa.
// This probe prints SI: Pa, mol/m3, J/mol, J/(mol K), m/s, K/Pa.
//
// **`getProperties` is not the contract** (see EosCgPropertiesProbe): the numeric
// `propertiesDetail()` is.
//
//     javac -proc:none -cp neqsim-588eeac.jar Aga8DetailProbe.java
//     java -cp .:neqsim-588eeac.jar Aga8DetailProbe > captures/aga8_detail_probe.tsv
//
// NeqSim 3.30.0, commit 588eeac33876026318887e4ef4a5697e0cfe9a80.

import java.util.Locale;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.util.gerg.DETAIL;
import neqsim.thermo.util.gerg.NeqSimAGA8Detail;
import org.netlib.util.StringW;
import org.netlib.util.doubleW;
import org.netlib.util.intW;

public final class Aga8DetailProbe {

  private Aga8DetailProbe() {}

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s = %.17g%n", key, value);
  }

  private static int detailIndex(String name) {
    switch (name) {
      case "methane": return 1;
      case "nitrogen": return 2;
      case "CO2": return 3;
      case "ethane": return 4;
      case "propane": return 5;
      case "i-butane": return 6;
      case "n-butane": return 7;
      case "i-pentane": return 8;
      case "n-pentane": return 9;
      case "n-hexane": return 10;
      case "n-heptane": return 11;
      case "n-octane": return 12;
      case "n-nonane": return 13;
      case "nC10": return 14;
      case "hydrogen": return 15;
      case "oxygen": return 16;
      case "CO": return 17;
      case "water": return 18;
      case "H2S": return 19;
      case "helium": return 20;
      case "argon": return 21;
      default: throw new IllegalArgumentException("no DETAIL index for " + name);
    }
  }

  private static double[] detailX(String[] names, double[] fractions) {
    double[] x = new double[22];
    for (int i = 0; i < names.length; i++) {
      x[detailIndex(names[i])] += fractions[i];
    }
    return x;
  }

  private static SystemInterface build(double temperature, double pressure, String[] names,
      double[] fractions) {
    SystemInterface fluid = new SystemSrkEos(temperature, pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], fractions[i]);
    }
    fluid.createDatabase(true);
    fluid.init(0);
    return fluid;
  }

  private static void emitPhase(String header, NeqSimAGA8Detail aga8) {
    System.out.println("# " + header);
    double densityMolPerL = aga8.getMolarDensity();
    double[] v = aga8.propertiesDetail();
    row("molar_density", densityMolPerL * 1000.0);
    row("molar_volume", 1.0 / (densityMolPerL * 1000.0));
    row("molar_mass", aga8.getMolarMass());
    row("pressure", aga8.getPressure() * 1000.0);
    row("z_factor", v[1]);
    row("dp_dd", v[2]);
    row("d2p_dd2", v[3] * 1.0e-3);
    row("d2p_dtd", v[4]);
    row("dp_dt", v[5] * 1000.0);
    row("u", v[6]);
    row("h", v[7]);
    row("s", v[8]);
    row("cv", v[9]);
    row("cp", v[10]);
    row("w", v[11]);
    row("g", v[12]);
    row("jt", v[13] * 1.0e-3);
    row("kappa", v[14]);
  }

  private static void phase(String label, String[] names, double[] fractions, double temperature,
      double pressure) {
    SystemInterface fluid = build(temperature, pressure, names, fractions);
    NeqSimAGA8Detail aga8 = new NeqSimAGA8Detail(fluid.getPhase(0));
    emitPhase("phase " + label + " T=" + temperature + " P=" + pressure, aga8);
  }

  private static void fixed(String label, DETAIL detail, double temperature,
      double densityMolPerL, double[] x) {
    System.out.println("# fixed " + label + " T=" + temperature + " D_mol_per_L="
        + densityMolPerL);
    doubleW p = new doubleW(0.0);
    doubleW z = new doubleW(0.0);
    doubleW dpdd = new doubleW(0.0);
    doubleW d2pdd2 = new doubleW(0.0);
    doubleW d2pdtd = new doubleW(0.0);
    doubleW dpdt = new doubleW(0.0);
    doubleW u = new doubleW(0.0);
    doubleW h = new doubleW(0.0);
    doubleW s = new doubleW(0.0);
    doubleW cv = new doubleW(0.0);
    doubleW cp = new doubleW(0.0);
    doubleW w = new doubleW(0.0);
    doubleW g = new doubleW(0.0);
    doubleW jt = new doubleW(0.0);
    doubleW kappa = new doubleW(0.0);
    doubleW mm = new doubleW(0.0);
    detail.MolarMassDetail(x, mm);
    detail.PropertiesDetail(temperature, densityMolPerL, x, p, z, dpdd, d2pdd2, d2pdtd, dpdt, u,
        h, s, cv, cp, w, g, jt, kappa);
    row("molar_density", densityMolPerL * 1000.0);
    row("molar_volume", 1.0 / (densityMolPerL * 1000.0));
    row("molar_mass", mm.val / 1000.0);
    row("pressure", p.val * 1000.0);
    row("z_factor", z.val);
    row("dp_dd", dpdd.val);
    row("d2p_dd2", d2pdd2.val * 1.0e-3);
    row("d2p_dtd", d2pdtd.val);
    row("dp_dt", dpdt.val * 1000.0);
    row("u", u.val);
    row("h", h.val);
    row("s", s.val);
    row("cv", cv.val);
    row("cp", cp.val);
    row("w", w.val);
    row("g", g.val);
    row("jt", jt.val * 1.0e-3);
    row("kappa", kappa.val);
  }

  public static void main(String[] args) {
    phase("methane", new String[] {"methane"}, new double[] {1.0}, 300.0, 10.0);
    phase("test_mix", new String[] {"methane", "CO2", "helium"}, new double[] {0.94, 0.05, 0.01},
        300.0, 10.0);
    phase("aga8_main_mix", new String[] {"methane", "nitrogen", "CO2", "ethane", "propane",
        "i-butane", "n-butane", "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane",
        "n-nonane", "nC10", "hydrogen", "oxygen", "CO", "water", "H2S", "helium", "argon"},
        new double[] {0.77824, 0.02, 0.06, 0.08, 0.03, 0.0015, 0.003, 0.0005, 0.00165, 0.00215,
            0.00088, 0.00024, 0.00015, 0.00009, 0.004, 0.005, 0.002, 0.0001, 0.0025, 0.007, 0.001},
        400.0, 500.0);
    phase("rich_gas", new String[] {"methane", "ethane", "propane", "n-butane", "CO2",
        "nitrogen"}, new double[] {0.85, 0.08, 0.03, 0.01, 0.02, 0.01}, 300.0, 50.0);
    phase("hydrogen_rich", new String[] {"hydrogen", "methane"}, new double[] {0.3, 0.7}, 300.0,
        50.0);
    phase("co2_rich", new String[] {"CO2", "methane"}, new double[] {0.9, 0.1}, 300.0, 50.0);

    // The core's arithmetic at a fixed density, without the density solve.
    DETAIL detail = new DETAIL();
    detail.SetupDetail();
    double[] main = detailX(new String[] {"methane", "nitrogen", "CO2", "ethane", "propane",
        "i-butane", "n-butane", "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane",
        "n-nonane", "nC10", "hydrogen", "oxygen", "CO", "water", "H2S", "helium", "argon"},
        new double[] {0.77824, 0.02, 0.06, 0.08, 0.03, 0.0015, 0.003, 0.0005, 0.00165, 0.00215,
            0.00088, 0.00024, 0.00015, 0.00009, 0.004, 0.005, 0.002, 0.0001, 0.0025, 0.007, 0.001});
    for (double density : new double[] {1.0, 5.0, 10.0}) {
      fixed("aga8_main_mix", detail, 400.0, density, main);
    }
  }
}
