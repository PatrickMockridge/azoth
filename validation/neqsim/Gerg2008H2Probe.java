import java.lang.reflect.Field;
import neqsim.thermo.util.gerg.GERG2008;
import neqsim.thermo.util.gerg.GERG2008H2;
import org.netlib.util.StringW;
import org.netlib.util.doubleW;
import org.netlib.util.intW;

// GERG-2008-H2 at the pin: the property states and the post-setup coefficient tables.
//
// `GERG2008H2 extends GERG2008` and overrides `SetupGERG()` only, so the property arithmetic
// is the base class's over a variant table set. The tables are read after `SetupGERG()` by
// reflection: they hold the transformed values the parent's paper-to-code transform produces,
// which is what the port stores.
//
//   javac -proc:none -cp neqsim-588eeac.jar Gerg2008H2Probe.java
//   java -cp .:neqsim-588eeac.jar Gerg2008H2Probe > captures/gerg2008_h2_probe.tsv

public class Gerg2008H2Probe {

  public static void main(String[] args) throws Exception {
    GERG2008 base = new GERG2008();
    base.SetupGERG();
    GERG2008H2 h2 = new GERG2008H2();
    h2.SetupGERG();

    System.out.println("# coefficient tables after SetupGERG()");
    tables("base", base, new int[] {1, 2, 3}, 7);
    tables("h2", h2, new int[] {1, 2, 3}, 7);
    for (int model : new int[] {8, 9}) {
      tables("h2", h2, new int[0], model);
    }

    System.out.println("# states");
    state("pure_h2_300k_10mpa", 300.0, 10000.0, mixture(new int[] {15}, new double[] {1.0}), base, h2);
    state(
        "ch4_n2_h2_300k_10mpa",
        300.0,
        10000.0,
        mixture(new int[] {1, 2, 15}, new double[] {0.80, 0.05, 0.15}),
        base,
        h2);
    state(
        "ch4_h2_300k_5mpa",
        300.0,
        5000.0,
        mixture(new int[] {1, 15}, new double[] {0.90, 0.10}),
        base,
        h2);
    state(
        "n2_h2_300k_10mpa",
        300.0,
        10000.0,
        mixture(new int[] {2, 15}, new double[] {0.50, 0.50}),
        base,
        h2);
    state(
        "co2_h2_350k_5mpa",
        350.0,
        5000.0,
        mixture(new int[] {3, 15}, new double[] {0.70, 0.30}),
        base,
        h2);
    state(
        "blend_288k_7mpa",
        288.15,
        7000.0,
        mixture(
            new int[] {1, 4, 5, 2, 3, 15},
            new double[] {0.70, 0.05, 0.05, 0.03, 0.02, 0.15}),
        base,
        h2);
  }

  private static double[] mixture(int[] index, double[] fraction) {
    double[] x = new double[22];
    for (int i = 0; i < index.length; i++) {
      x[index[i]] = fraction[i];
    }
    return x;
  }

  private static void tables(String label, GERG2008 gerg, int[] fijPairs, int model)
      throws Exception {
    if (fijPairs.length > 0) {
      for (String matrix : new String[] {"bvij", "gvij", "btij", "gtij"}) {
        double[][] values = (double[][]) field(gerg, matrix);
        for (int i = 1; i <= 14; i++) {
          row(label + ".pair[" + i + "][15]." + matrix, values[i][15]);
        }
      }
      double[][] fij = (double[][]) field(gerg, "fij");
      int[][] mNumb = (int[][]) field(gerg, "mNumb");
      for (int i : fijPairs) {
        row(label + ".fij[" + i + "][15]", fij[i][15]);
        System.out.printf("%s.mNumb[%d][15]\t%d%n", label, i, mNumb[i][15]);
      }
    }
    int[] kpolij = (int[]) field(gerg, "kpolij");
    int[] kexpij = (int[]) field(gerg, "kexpij");
    int[][] dijk = (int[][]) field(gerg, "dijk");
    double[][] tijk = (double[][]) field(gerg, "tijk");
    double[][] cijk = (double[][]) field(gerg, "cijk");
    double[][] eijk = (double[][]) field(gerg, "eijk");
    double[][] gijk = (double[][]) field(gerg, "gijk");
    double[][] nijk = (double[][]) field(gerg, "nijk");
    System.out.printf("%s.model[%d].kpolij\t%d%n", label, model, kpolij[model]);
    System.out.printf("%s.model[%d].kexpij\t%d%n", label, model, kexpij[model]);
    for (int k = 1; k <= kpolij[model] + kexpij[model]; k++) {
      String key = label + ".model[" + model + "].term[" + k + "]";
      System.out.printf("%s.d\t%d%n", key, dijk[model][k]);
      row(key + ".t", tijk[model][k]);
      row(key + ".c", cijk[model][k]);
      row(key + ".e", eijk[model][k]);
      row(key + ".g", gijk[model][k]);
      row(key + ".n", nijk[model][k]);
    }
  }

  private static void state(
      String id, double t, double p, double[] x, GERG2008 base, GERG2008H2 h2) {
    System.out.printf("# state %s T=%.17g P=%.17g%n", id, t, p);
    report("base." + id, base, t, p, x);
    report("h2." + id, h2, t, p, x);
  }

  private static void report(String label, GERG2008 gerg, double t, double p, double[] x) {
    doubleW mm = new doubleW(0.0);
    gerg.MolarMassGERG(x, mm);
    row(label + ".molar_mass", mm.val);

    doubleW d = new doubleW(0.0);
    intW ierr = new intW(0);
    StringW herr = new StringW("");
    gerg.DensityGERG(0, t, p, x, d, ierr, herr);
    System.out.printf("%s.ierr\t%d%n", label, ierr.val);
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
  }

  private static Object field(Object target, String name) throws Exception {
    Field field = GERG2008.class.getDeclaredField(name);
    field.setAccessible(true);
    return field.get(target);
  }

  private static void row(String key, double value) {
    System.out.printf("%s\t%.17g%n", key, value);
  }
}
