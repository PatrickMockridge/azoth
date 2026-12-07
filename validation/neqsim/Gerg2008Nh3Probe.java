import java.lang.reflect.Field;
import neqsim.thermo.util.gerg.GERG2008;
import neqsim.thermo.util.gerg.GERG2008NH3;
import org.netlib.util.StringW;
import org.netlib.util.doubleW;
import org.netlib.util.intW;

// GERG-2008-NH3 at the pin: the property states and the post-setup coefficient tables.
//
// `GERG2008NH3 extends GERG2008` and overrides `SetupGERG()` and `AlpharGERG(...)`. The
// setup adds ammonia as component 22 and fills its pure-fluid entry, its binary reducing
// parameters and the two GBS departure pairs; the tables are read after `SetupGERG()` by
// reflection, because the setup's paper-to-code transforms make the post-setup values the
// ones the port stores.
//
//   javac -proc:none -cp neqsim-588eeac.jar Gerg2008Nh3Probe.java
//   java -cp .:neqsim-588eeac.jar Gerg2008Nh3Probe > captures/gerg2008_nh3_probe.tsv

public class Gerg2008Nh3Probe {

  public static void main(String[] args) throws Exception {
    GERG2008 base = new GERG2008();
    base.SetupGERG();
    GERG2008NH3 nh3 = new GERG2008NH3();
    nh3.SetupGERG();

    System.out.println("# coefficient tables after SetupGERG()");
    dump(base, nh3);

    System.out.println("# states");
    state("pure_nh3_300k_0.1mpa", 300.0, 100.0, mix(new int[] {22}, new double[] {1.0}), base, nh3);
    state("pure_nh3_400k_5mpa", 400.0, 5000.0, mix(new int[] {22}, new double[] {1.0}), base, nh3);
    state("pure_nh3_430k_5mpa", 430.0, 5000.0, mix(new int[] {22}, new double[] {1.0}), base, nh3);
    state(
        "pure_nh3_500k_10mpa", 500.0, 10000.0, mix(new int[] {22}, new double[] {1.0}), base, nh3);
    state(
        "ch4_nh3_300k_5mpa",
        300.0,
        5000.0,
        mix(new int[] {1, 22}, new double[] {0.95, 0.05}),
        base,
        nh3);
    state(
        "n2_nh3_300k_5mpa",
        300.0,
        5000.0,
        mix(new int[] {2, 22}, new double[] {0.50, 0.50}),
        base,
        nh3);
    state(
        "o2_co_nh3_300k_5mpa",
        300.0,
        5000.0,
        mix(new int[] {16, 17, 22}, new double[] {0.30, 0.30, 0.40}),
        base,
        nh3);
    state(
        "h2_nh3_350k_2mpa",
        350.0,
        2000.0,
        mix(new int[] {15, 22}, new double[] {0.70, 0.30}),
        base,
        nh3);
    state(
        "ar_nh3_300k_5mpa",
        300.0,
        5000.0,
        mix(new int[] {21, 22}, new double[] {0.50, 0.50}),
        base,
        nh3);
    state(
        "ng_h2_nh3_300k_5mpa",
        300.0,
        5000.0,
        mix(
            new int[] {1, 2, 3, 4, 15, 22},
            new double[] {0.55, 0.10, 0.05, 0.10, 0.10, 0.10}),
        base,
        nh3);
    state(
        "pure_methane_300k_10mpa",
        300.0,
        10000.0,
        mix(new int[] {1}, new double[] {1.0}),
        base,
        nh3);
    state(
        "aga8_400k_5mpa",
        400.0,
        5000.0,
        mix(new int[] {1, 2, 3, 4, 5}, new double[] {0.85, 0.06, 0.03, 0.04, 0.02}),
        base,
        nh3);
  }

  private static double[] mix(int[] index, double[] fraction) {
    double[] x = new double[23];
    for (int i = 0; i < index.length; i++) {
      x[index[i]] = fraction[i];
    }
    return x;
  }

  private static void dump(GERG2008 base, GERG2008NH3 nh3) throws Exception {
    System.out.printf("base.NcGERG\t%d%n", (Integer) field(GERG2008.class, base, "NcGERG"));
    System.out.printf("nh3.NcGERG\t%d%n", (Integer) field(GERG2008.class, nh3, "NcGERG"));

    double[] mm = (double[]) field(GERG2008.class, nh3, "MMiGERG");
    double[] dc = (double[]) field(GERG2008.class, nh3, "Dc");
    double[] tc = (double[]) field(GERG2008.class, nh3, "Tc");
    int[] kpol = (int[]) field(GERG2008.class, nh3, "kpol");
    int[] kexp = (int[]) field(GERG2008.class, nh3, "kexp");
    double[][] n0i = (double[][]) field(GERG2008.class, nh3, "n0i");
    double[][] th0i = (double[][]) field(GERG2008.class, nh3, "th0i");
    row("nh3.MMiGERG[22]", mm[22]);
    row("nh3.Dc[22]", dc[22]);
    row("nh3.Tc[22]", tc[22]);
    System.out.printf("nh3.kpol[22]\t%d%n", kpol[22]);
    System.out.printf("nh3.kexp[22]\t%d%n", kexp[22]);
    for (int j = 1; j <= 7; j++) {
      row("nh3.n0i[22][" + j + "]", n0i[22][j]);
    }
    for (int j = 4; j <= 7; j++) {
      row("nh3.th0i[22][" + j + "]", th0i[22][j]);
    }

    for (String matrix : new String[] {"bvij", "gvij", "btij", "gtij"}) {
      double[][] values = (double[][]) field(GERG2008.class, nh3, matrix);
      for (int i = 1; i <= 22; i++) {
        row("nh3.pair[" + i + "][22]." + matrix, values[i][22]);
      }
    }

    double[] powN = (double[]) field(GERG2008NH3.class, nh3, "gaoPowN");
    int[] powD = (int[]) field(GERG2008NH3.class, nh3, "gaoPowD");
    double[] powT = (double[]) field(GERG2008NH3.class, nh3, "gaoPowT");
    int[] powL = (int[]) field(GERG2008NH3.class, nh3, "gaoPowL");
    for (int k = 0; k < powN.length; k++) {
      String key = "nh3.gao.pow[" + k + "]";
      row(key + ".n", powN[k]);
      System.out.printf("%s.d\t%d%n", key, powD[k]);
      row(key + ".t", powT[k]);
      System.out.printf("%s.l\t%d%n", key, powL[k]);
    }

    double[] gaussN = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussN");
    int[] gaussD = (int[]) field(GERG2008NH3.class, nh3, "gaoGaussD");
    double[] gaussT = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussT");
    double[] gaussEta = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussEta");
    double[] gaussBeta = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussBeta");
    double[] gaussGamma = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussGamma");
    double[] gaussEps = (double[]) field(GERG2008NH3.class, nh3, "gaoGaussEps");
    for (int k = 0; k < gaussN.length; k++) {
      String key = "nh3.gao.gauss[" + k + "]";
      row(key + ".n", gaussN[k]);
      System.out.printf("%s.d\t%d%n", key, gaussD[k]);
      row(key + ".t", gaussT[k]);
      row(key + ".eta", gaussEta[k]);
      row(key + ".beta", gaussBeta[k]);
      row(key + ".gamma", gaussGamma[k]);
      row(key + ".eps", gaussEps[k]);
    }

    double[] bN = (double[]) field(GERG2008NH3.class, nh3, "gaoBN");
    int[] bD = (int[]) field(GERG2008NH3.class, nh3, "gaoBD");
    double[] bT = (double[]) field(GERG2008NH3.class, nh3, "gaoBT");
    double[] bEta = (double[]) field(GERG2008NH3.class, nh3, "gaoBEta");
    double[] bBeta = (double[]) field(GERG2008NH3.class, nh3, "gaoBBeta");
    double[] bGamma = (double[]) field(GERG2008NH3.class, nh3, "gaoBGamma");
    double[] bEps = (double[]) field(GERG2008NH3.class, nh3, "gaoBEps");
    double[] bB = (double[]) field(GERG2008NH3.class, nh3, "gaoBb");
    for (int k = 0; k < bN.length; k++) {
      String key = "nh3.gao.gaob[" + k + "]";
      row(key + ".n", bN[k]);
      System.out.printf("%s.d\t%d%n", key, bD[k]);
      row(key + ".t", bT[k]);
      row(key + ".eta", bEta[k]);
      row(key + ".beta", bBeta[k]);
      row(key + ".gamma", bGamma[k]);
      row(key + ".eps", bEps[k]);
      row(key + ".b", bB[k]);
    }

    int[] depI = (int[]) field(GERG2008NH3.class, nh3, "nh3DepI");
    double[] depFij = (double[]) field(GERG2008NH3.class, nh3, "nh3DepFij");
    int[] depKpol = (int[]) field(GERG2008NH3.class, nh3, "nh3DepKpol");
    int[] depKgbs = (int[]) field(GERG2008NH3.class, nh3, "nh3DepKgbs");
    double[][] polN = (double[][]) field(GERG2008NH3.class, nh3, "nh3PolN");
    double[][] polD = (double[][]) field(GERG2008NH3.class, nh3, "nh3PolD");
    double[][] polT = (double[][]) field(GERG2008NH3.class, nh3, "nh3PolT");
    double[][] gbsN = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsN");
    double[][] gbsD = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsD");
    double[][] gbsT = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsT");
    double[][] gbsEta = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsEta");
    double[][] gbsEps = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsEps");
    double[][] gbsBet = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsBet");
    double[][] gbsGam = (double[][]) field(GERG2008NH3.class, nh3, "nh3GbsGam");
    for (int p = 0; p < depI.length; p++) {
      String key = "nh3.dep[" + p + "]";
      System.out.printf("%s.i\t%d%n", key, depI[p]);
      row(key + ".fij", depFij[p]);
      System.out.printf("%s.kpol\t%d%n", key, depKpol[p]);
      System.out.printf("%s.kgbs\t%d%n", key, depKgbs[p]);
      for (int k = 0; k < depKpol[p]; k++) {
        String term = key + ".pol[" + k + "]";
        row(term + ".n", polN[p][k]);
        row(term + ".d", polD[p][k]);
        row(term + ".t", polT[p][k]);
      }
      for (int k = 0; k < depKgbs[p]; k++) {
        String term = key + ".gbs[" + k + "]";
        row(term + ".n", gbsN[p][k]);
        row(term + ".d", gbsD[p][k]);
        row(term + ".t", gbsT[p][k]);
        row(term + ".eta", gbsEta[p][k]);
        row(term + ".eps", gbsEps[p][k]);
        row(term + ".beta", gbsBet[p][k]);
        row(term + ".gamma", gbsGam[p][k]);
      }
    }
  }

  private static void state(
      String id, double t, double p, double[] x, GERG2008 base, GERG2008NH3 nh3) {
    System.out.printf("# state %s T=%.17g P=%.17g%n", id, t, p);
    report("base." + id, base, t, p, x);
    report("nh3." + id, nh3, t, p, x);
  }

  private static void report(String label, GERG2008 gerg, double t, double p, double[] x) {
    try {
      doubleW mm = new doubleW(0.0);
      gerg.MolarMassGERG(x, mm);
      row(label + ".molar_mass", mm.val);

      doubleW d = new doubleW(0.0);
      intW ierr = new intW(0);
      StringW herr = new StringW("");
      gerg.DensityGERG(0, t, p, x, d, ierr, herr);
      System.out.printf("%s.ierr\t%d%n", label, ierr.val);
      if (ierr.val != 0) {
        System.out.printf("%s.herr\t%s%n", label, herr.val);
      }
      row(label + ".density", d.val);

      doubleW pp = new doubleW(0.0);
      doubleW z = new doubleW(0.0);
      doubleW dPdd = new doubleW(0.0);
      doubleW d2Pdd2 = new doubleW(0.0);
      doubleW d2PdTd = new doubleW(0.0);
      doubleW dPdT = new doubleW(0.0);
      doubleW u = new doubleW(0.0);
      doubleW h = new doubleW(0.0);
      doubleW s = new doubleW(0.0);
      doubleW cv = new doubleW(0.0);
      doubleW cp = new doubleW(0.0);
      doubleW w = new doubleW(0.0);
      doubleW g = new doubleW(0.0);
      doubleW jt = new doubleW(0.0);
      doubleW kappa = new doubleW(0.0);
      doubleW a = new doubleW(0.0);
      gerg.PropertiesGERG(
          t, d.val, x, pp, z, dPdd, d2Pdd2, d2PdTd, dPdT, u, h, s, cv, cp, w, g, jt, kappa, a);
      row(label + ".pressure", pp.val);
      row(label + ".z", z.val);
      row(label + ".u", u.val);
      row(label + ".h", h.val);
      row(label + ".s", s.val);
      row(label + ".cv", cv.val);
      row(label + ".cp", cp.val);
      row(label + ".w", w.val);
      row(label + ".g", g.val);
      row(label + ".jt", jt.val);
      row(label + ".kappa", kappa.val);
    } catch (Throwable thrown) {
      System.out.printf("REFUSED %s %s%n", label, thrown.getMessage());
    }
  }

  private static Object field(Class<?> owner, Object target, String name) throws Exception {
    Field field = owner.getDeclaredField(name);
    field.setAccessible(true);
    return field.get(target);
  }

  private static void row(String key, double value) {
    System.out.printf("%s\t%.17g%n", key, value);
  }
}
