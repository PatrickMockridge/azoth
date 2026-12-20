import neqsim.thermo.component.ComponentPCSAFT;
import neqsim.thermo.component.ComponentPCSAFTa;
import neqsim.thermo.phase.PhasePCSAFT;
import neqsim.thermo.phase.PhasePCSAFTa;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPCSAFT;
import neqsim.thermo.system.SystemPCSAFTa;

/**
 * Associating PC-SAFT beside non-associating PC-SAFT at the same phase states.
 *
 * <pre>
 * javac -proc:none -cp neqsim-d9957c3.jar PcsaftaProbe.java
 * java -cp .:neqsim-d9957c3.jar PcsaftaProbe
 * </pre>
 */
public final class PcsaftaProbe {

  private PcsaftaProbe() {}

  private static SystemInterface system(boolean associating, double t, double pBar, String[] names,
      double[] z) {
    SystemInterface system = associating ? new SystemPCSAFTa(t, pBar) : new SystemPCSAFT(t, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule("classic");
    return system;
  }

  private static void probe(String label, boolean associating, double t, double pBar, String[] names,
      double[] z, PhaseType type) {
    String kind = associating ? "PCSAFTa" : "PCSAFT";
    System.out.printf("## %s %s T=%.15g P=%.15g side=%s%n", label, kind, t, pBar, type);
    try {
      SystemInterface system = system(associating, t, pBar, names, z);
      system.init(0);
      system.setPhaseType(0, type);
      system.init(1);
      system.init(2);
      PhasePCSAFT phase = (PhasePCSAFT) system.getPhase(0);
      int n = phase.getNumberOfComponents();
      double nmoles = phase.getNumberOfMolesInPhase();
      System.out.printf(
          "system=%s phase=%s component0=%s model=%s type=%s mixingRule=%s%n",
          system.getClass().getSimpleName(), phase.getClass().getSimpleName(),
          phase.getComponent(0).getClass().getSimpleName(), system.getModelName(), type,
          system.getMixingRuleName());
      System.out.printf("Z=%.15g v=%.15g HresTP=%.15g SresTP=%.15g dFdV=%.15g dFdVdV=%.15g%n",
          phase.getZ(), phase.getVolume() * 1.0e-5 / nmoles, phase.getHresTP() / nmoles,
          phase.getSresTP() / nmoles, phase.dFdV(), phase.dFdVdV());
      if (phase instanceof PhasePCSAFTa) {
        PhasePCSAFTa cpa = (PhasePCSAFTa) phase;
        System.out.printf("sites=%d gcpa=%.15g gcpav=%.15g hcpatot=%.15g FCPA=%.15g "
            + "dFCPAdV=%.15g dFCPAdVdV=%.15g dFCPAdT=%.15g%n",
            cpa.getTotalNumberOfAccociationSites(), cpa.getGcpa(), cpa.getGcpav(),
            cpa.getHcpatot(), cpa.FCPA(), cpa.dFCPAdV(), cpa.dFCPAdVdV(), cpa.dFCPAdT());
      }
      for (int i = 0; i < n; i++) {
        ComponentPCSAFT c = (ComponentPCSAFT) phase.getComponent(i);
        System.out.printf("component[%d] name=%s class=%s m=%.15g sigma=%.15g epsik=%.15g "
            + "sites=%d scheme=%s energySAFT=%.15g volumeSAFT=%.15g lnPhi=%.15g%n",
            i, names[i], c.getClass().getSimpleName(), c.getmSAFTi(), c.getSigmaSAFTi(),
            c.getEpsikSAFT(), c.getNumberOfAssociationSites(), c.getAssociationScheme(),
            c.getAssociationEnergySAFT(), c.getAssociationVolumeSAFT(),
            Math.log(c.getFugacityCoefficient()));
        if (c instanceof ComponentPCSAFTa) {
          double[] x = ((ComponentPCSAFTa) c).getXsite();
          for (int a = 0; x != null && a < x.length; a++) {
            System.out.printf("xsite[%d][%d]=%.15g%n", i, a, x[a]);
          }
        }
      }
    } catch (Throwable error) {
      System.out.printf("failed=%s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
  }

  private static void run(String label, double t, double pBar, String[] names, double[] z,
      PhaseType type) {
    probe(label, false, t, pBar, names, z, type);
    probe(label, true, t, pBar, names, z, type);
  }

  private static void all() {
    run("water", 300.0, 1.0, new String[] {"water"}, new double[] {1.0}, PhaseType.LIQUID);
    run("water", 300.0, 10.0, new String[] {"water"}, new double[] {1.0}, PhaseType.LIQUID);
    run("methanol", 300.0, 1.0, new String[] {"methanol"}, new double[] {1.0},
        PhaseType.LIQUID);
    run("water/methanol", 356.0, 1.0, new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, PhaseType.LIQUID);
    run("water/methanol", 356.0, 1.0, new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, PhaseType.GAS);
    run("water/MEG", 300.0, 20.0, new String[] {"water", "MEG"}, new double[] {0.5, 0.5},
        PhaseType.LIQUID);
    run("water/methane", 300.0, 50.0, new String[] {"water", "methane"},
        new double[] {0.1, 0.9}, PhaseType.GAS);
    run("methane/n-butane", 350.0, 30.0, new String[] {"methane", "n-butane"},
        new double[] {0.6, 0.4}, PhaseType.GAS);
  }

  public static void main(String[] args) {
    System.out.println("# azoth PcsaftaProbe - SystemPCSAFTa beside SystemPCSAFT.");
    all();
  }
}
