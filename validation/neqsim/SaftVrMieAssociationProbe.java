import neqsim.thermo.component.ComponentSAFTVRMie;
import neqsim.thermo.phase.PhaseSAFTVRMie;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSAFTVRMie;

/**
 * SAFT-VR-Mie's association state at one temperature, pressure and composition.
 *
 * <pre>
 * javac -proc:none -cp neqsim-3.32.0.jar SaftVrMieAssociationProbe.java
 * java -cp .:neqsim-3.32.0.jar SaftVrMieAssociationProbe [T_K P_bara name z ...]
 * </pre>
 */
public final class SaftVrMieAssociationProbe {

  private SaftVrMieAssociationProbe() {}

  private static void probe(double t, double pBar, String[] names, double[] z) {
    SystemInterface system = new SystemSAFTVRMie(t, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule("classic");
    system.init(0);
    system.init(1);
    system.init(2);

    System.out.printf("# %s at T=%g K, P=%g bara%n", String.join("/", names), t, pBar);
    System.out.printf("numberOfPhases=%d%n", system.getNumberOfPhases());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseSAFTVRMie phase = (PhaseSAFTVRMie) system.getPhase(p);
      int n = phase.getNumberOfComponents();
      double nmoles = phase.getNumberOfMolesInPhase();
      System.out.printf("phase[%d] class=%s type=%s beta=%.15g Z=%.15g v=%.15g%n", p,
          phase.getClass().getSimpleName(), phase.getType(), phase.getBeta(), phase.getZ(),
          phase.getVolume() * 1.0e-5 / nmoles);
      System.out.printf("phase[%d] HresTP=%.15g SresTP=%.15g%n", p,
          phase.getHresTP() / nmoles, phase.getSresTP() / nmoles);
      System.out.printf("phase[%d] useASSOC=%d sites=%d hcpatot=%.15g gcpaAssoc=%.15g "
          + "F_assoc=%.15g%n", p, phase.getUseASSOC(), phase.getTotalNumberOfAssociationSites(),
          phase.getHcpatot(), phase.getGcpaAssoc(), phase.F_ASSOC_SAFT());
      for (int i = 0; i < n; i++) {
        ComponentSAFTVRMie c = (ComponentSAFTVRMie) phase.getComponent(i);
        System.out.printf("phase[%d] component[%d] class=%s %s m=%.15g sigma=%.15g epsik=%.15g "
            + "sites=%d scheme=%s energySAFT=%.15g volumeSAFT=%.15g%n", p, i,
            c.getClass().getSimpleName(), names[i], c.getmSAFTi(), c.getSigmaSAFTi(),
            c.getEpsikSAFT(), c.getNumberOfAssociationSites(), c.getAssociationScheme(),
            c.getAssociationEnergySAFTVRMie(), c.getAssociationVolumeSAFTVRMie());
        double[] x = c.getXsiteAssoc();
        for (int a = 0; x != null && a < x.length; a++) {
          System.out.printf("phase[%d] xsite[%d][%d]=%.15g%n", p, i, a, x[a]);
        }
        System.out.printf("phase[%d] lnPhi[%d]=%.15g%n", p, i,
            Math.log(c.getFugacityCoefficient()));
      }
      int sites = phase.getTotalNumberOfAssociationSites();
      for (int a = 0; a < sites; a++) {
        for (int b = 0; b < sites; b++) {
          double delta = phase.getDeltaAssoc(a, b);
          if (delta != 0.0) {
            System.out.printf("phase[%d] delta[%d][%d]=%.15g%n", p, a, b, delta);
          }
        }
      }
    }
  }

  public static void main(String[] args) {
    if (args.length >= 4) {
      if ((args.length - 2) % 2 != 0) {
        throw new IllegalArgumentException("a component name without a mole fraction");
      }
      double t = Double.parseDouble(args[0]);
      double p = Double.parseDouble(args[1]);
      String[] names = new String[(args.length - 2) / 2];
      double[] z = new double[names.length];
      for (int i = 0; i < names.length; i++) {
        names[i] = args[2 + 2 * i];
        z[i] = Double.parseDouble(args[3 + 2 * i]);
      }
      probe(t, p, names, z);
      return;
    }
    probe(300.0, 10.0, new String[] {"water"}, new double[] {1.0});
  }
}
