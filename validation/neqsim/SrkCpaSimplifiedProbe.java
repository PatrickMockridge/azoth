import neqsim.thermo.component.ComponentSrkCPA;
import neqsim.thermo.phase.PhaseSrkCPA;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPA;
import neqsim.thermo.system.SystemSrkCPAs;
import neqsim.thermo.system.SystemSrkCPAstatoil;

/**
 * Simplified CPA and the Statoil system at one state.
 *
 * <p>javac -proc:none -cp neqsim-d9957c3.jar SrkCpaSimplifiedProbe.java
 * <p>java -cp .:neqsim-d9957c3.jar SrkCpaSimplifiedProbe srkcpa|srcpas|statoil T P_bara
 * name z ...
 */
public final class SrkCpaSimplifiedProbe {

  private SrkCpaSimplifiedProbe() {}

  private static SystemInterface build(String kind, double t, double pBar, String[] names,
      double[] z) {
    SystemInterface system;
    if ("srcpas".equals(kind)) {
      system = new SystemSrkCPAs(t, pBar);
    } else if ("statoil".equals(kind)) {
      system = new SystemSrkCPAstatoil(t, pBar);
    } else {
      system = new SystemSrkCPA(t, pBar);
    }
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule(10);
    return system;
  }

  private static void probe(String kind, double t, double pBar, String[] names, double[] z,
      PhaseType type) {
    SystemInterface system = build(kind, t, pBar, names, z);
    system.init(0);
    system.setPhaseType(0, type);
    system.init(1);
    system.init(2);

    PhaseSrkCPA phase = (PhaseSrkCPA) system.getPhase(0);
    int n = phase.getNumberOfComponents();
    double nmoles = phase.getNumberOfMolesInPhase();

    System.out.printf("system=%s phase=%s component0=%s model=%s type=%s T=%.15g P=%.15g%n",
        system.getClass().getSimpleName(), phase.getClass().getSimpleName(),
        phase.getComponent(0).getClass().getSimpleName(), system.getModelName(), type,
        t, pBar);
    System.out.printf("attractiveTermNumber=%d attractiveTerm=%s useVolumeCorrection=%s%n",
        phase.getComponent(0).getAttractiveTermNumber(),
        phase.getComponent(0).getAttractiveTerm().getClass().getSimpleName(),
        system.getPhase(0).useVolumeCorrection());
    System.out.printf("g=%.15g lngV=%.15g lngVV=%.15g hcpatot=%.15g FCPA=%.15g "
        + "dFCPAdV=%.15g%n", phase.calc_g(), phase.calc_lngV(), phase.calc_lngVV(),
        phase.getHcpatot(), phase.FCPA(), phase.dFCPAdV());
    System.out.printf("Z=%.15g v=%.15g HresTP=%.15g SresTP=%.15g%n", phase.getZ(),
        phase.getVolume() * 1.0e-5 / nmoles, phase.getHresTP() / nmoles,
        phase.getSresTP() / nmoles);
    for (int i = 0; i < n; i++) {
      ComponentSrkCPA c = (ComponentSrkCPA) phase.getComponent(i);
      double[] x = c.getXsite();
      System.out.printf("component[%d] name=%s alpha=%.15g m=%.15g a=%.15g b=%.15g "
          + "sites=%d lnPhi=%.15g%n", i, names[i],
          c.getAttractiveTerm().alpha(t), c.getAttractiveTerm().getParameters(0),
          c.geta(), c.getb(), x == null ? 0 : x.length,
          Math.log(c.getFugacityCoefficient()));
      for (int a = 0; x != null && a < x.length; a++) {
        System.out.printf("xsite[%d][%d]=%.15g%n", i, a, x[a]);
      }
    }
  }

  private static void all() {
    double[] wm = {0.6, 0.4};
    String[] wmNames = {"water", "methanol"};
    for (String kind : new String[] {"srkcpa", "srcpas"}) {
      for (PhaseType type : new PhaseType[] {PhaseType.LIQUID, PhaseType.GAS}) {
        System.out.printf("## %s water/methanol 356 K, 1 bara, %s%n", kind, type);
        probe(kind, 356.0, 1.0, wmNames, wm, type);
      }
    }
    System.out.println("## statoil water/methanol 356 K, 1 bara, LIQUID");
    probe("statoil", 356.0, 1.0, wmNames, wm, PhaseType.LIQUID);
    System.out.println("## srcpas water 300 K, 10 bara, LIQUID");
    probe("srcpas", 300.0, 10.0, new String[] {"water"}, new double[] {1.0}, PhaseType.LIQUID);
    for (String kind : new String[] {"srkcpa", "srcpas", "statoil"}) {
      System.out.printf("## %s TEG 300 K, 1 bara, LIQUID%n", kind);
      probe(kind, 300.0, 1.0, new String[] {"TEG"}, new double[] {1.0}, PhaseType.LIQUID);
    }
    for (String kind : new String[] {"srkcpa", "srcpas"}) {
      System.out.printf("## %s methane/n-butane 350 K, 30 bara, GAS%n", kind);
      probe(kind, 350.0, 30.0, new String[] {"methane", "n-butane"}, new double[] {0.6, 0.4},
          PhaseType.GAS);
    }
  }

  public static void main(String[] args) {
    if (args.length == 0) {
      all();
      return;
    }
    int end = args.length;
    PhaseType type = PhaseType.LIQUID;
    if (end > 0 && (args[end - 1].equals("--vapour") || args[end - 1].equals("--liquid"))) {
      type = args[end - 1].equals("--vapour") ? PhaseType.GAS : PhaseType.LIQUID;
      end--;
    }
    if (end < 5 || (end - 3) % 2 != 0) {
      throw new IllegalArgumentException(
          "usage: srkcpa|srcpas|statoil T P_bara name z ... [--vapour|--liquid]");
    }
    String kind = args[0];
    double t = Double.parseDouble(args[1]);
    double p = Double.parseDouble(args[2]);
    int n = (end - 3) / 2;
    String[] names = new String[n];
    double[] z = new double[n];
    for (int i = 0; i < n; i++) {
      names[i] = args[3 + 2 * i];
      z[i] = Double.parseDouble(args[4 + 2 * i]);
    }
    probe(kind, t, p, names, z, type);
  }
}
