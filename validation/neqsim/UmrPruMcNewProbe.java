import java.util.Locale;
import neqsim.thermo.component.ComponentPRvolcor;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhasePrEosvolcor;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemUMRPRUEos;
import neqsim.thermo.system.SystemUMRPRUMCEos;
import neqsim.thermo.system.SystemUMRPRUMCEosNew;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * NeqSim's term-19 UMR-PRU-MC variant beside term 13 and term 1 at the same states.
 *
 * <p>
 * {@code SystemUMRPRUMCEosNew} sets attractive term 19 and replaces the phases with
 * {@code PhasePrEosvolcor}, then calls {@code useVolumeCorrection(false)}. Whether the
 * Helmholtz translation is actually switched off is what the {@code C}/{@code c} rows
 * measure: {@code PhasePrEosvolcor.calcB} computes {@code C} from each
 * {@code ComponentPRvolcor}, and that component computes {@code calcc()} in its
 * constructor without reading the phase flag.
 *
 * <pre>
 * javac -proc:none -cp neqsim-588eeac.jar UmrPruMcNewProbe.java
 * java -cp .:neqsim-588eeac.jar UmrPruMcNewProbe > captures/umr_pru_mc_new_probe.tsv
 * </pre>
 */
public final class UmrPruMcNewProbe {

  private UmrPruMcNewProbe() {}

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%-62s %.17g%n", key, value);
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%-62s %s%n", key, value);
  }

  private static SystemInterface fluid(String model, double temperature, double pressure,
      String[] names, double[] z) {
    SystemInterface fluid;
    if ("term19".equals(model)) {
      fluid = new SystemUMRPRUMCEosNew(temperature, pressure);
    } else if ("term13".equals(model)) {
      fluid = new SystemUMRPRUMCEos(temperature, pressure);
    } else {
      fluid = new SystemUMRPRUEos(temperature, pressure);
    }
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  private static void flash(String label, String model, double temperature, double pressure,
      String[] names, double[] z) {
    System.out.printf("%n=== %s%n", label);
    SystemInterface fluid = fluid(model, temperature, pressure, names, z);
    text("model.name", fluid.getClass().getSimpleName());
    row("temperature_K", fluid.getTemperature());
    row("pressure_bar", fluid.getPressure());
    row("attractiveTermNumber", fluid.getPhase(0).getComponent(0).getAttractiveTermNumber());
    try {
      new ThermodynamicOperations(fluid).TPflash();
      fluid.init(3);
    } catch (RuntimeException error) {
      text("flash.refused", error.getClass().getSimpleName() + ": " + error.getMessage());
      return;
    }
    text("flash", "OK");
    row("phase_count", fluid.getNumberOfPhases());
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      String prefix = "phase." + p + ".";
      text(prefix + "type", phase.getType().toString());
      text(prefix + "phase_class", phase.getClass().getSimpleName());
      row(prefix + "beta", fluid.getBeta(p));
      row(prefix + "Z", phase.getZ());
      row(prefix + "molarVolume_internal_1e5", phase.getMolarVolume());
      row(prefix + "molarVolume_SI_ZRT_over_P",
          phase.getZ() * 8.3144621 * phase.getTemperature() / (phase.getPressure() * 1.0e5));
      row(prefix + "HresTP_J_per_mol", phase.getHresTP() / phase.getNumberOfMolesInPhase());
      row(prefix + "SresTP_J_per_molK", phase.getSresTP() / phase.getNumberOfMolesInPhase());
      if (phase instanceof PhasePrEosvolcor) {
        PhasePrEosvolcor volcor = (PhasePrEosvolcor) phase;
        row(prefix + "C", volcor.getC());
        row(prefix + "CT", volcor.getCT());
        row(prefix + "c", volcor.getc());
      }
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        String cprefix = prefix + "component." + i + ".";
        text(cprefix + "name", phase.getComponent(i).getComponentName());
        row(cprefix + "x", phase.getComponent(i).getx());
        row(cprefix + "lnPhi", Math.log(phase.getComponent(i).getFugacityCoefficient()));
        if (phase.getComponent(i) instanceof ComponentPRvolcor) {
          ComponentPRvolcor component = (ComponentPRvolcor) phase.getComponent(i);
          row(cprefix + "c", component.getc());
          row(cprefix + "cT", component.getcT());
          row(cprefix + "volumeCorrection", component.getVolumeCorrection());
        }
      }
    }
  }

  public static void main(String[] args) {
    text("probe", "UmrPruMcNewProbe");
    text("commit", "588eeac33876026318887e4ef4a5697e0cfe9a80");

    String[] nitrogenEthane = {"nitrogen", "ethane"};
    double[] nitrogenEthaneZ = {0.7, 0.3};
    String[] methaneEthane = {"methane", "ethane"};
    double[] methaneEthaneZ = {0.6, 0.4};
    String[] waterMethane = {"water", "methane"};
    double[] waterMethaneZ = {0.1, 0.9};

    for (String model : new String[] {"term19", "term13", "term1"}) {
      flash("nitrogen_ethane_298K_10bar." + model, model, 298.15, 10.0, nitrogenEthane,
          nitrogenEthaneZ);
      flash("methane_ethane_250K_30bar." + model, model, 250.0, 30.0, methaneEthane,
          methaneEthaneZ);
      flash("methane_ethane_220K_20bar." + model, model, 220.0, 20.0, methaneEthane,
          methaneEthaneZ);
      flash("water_methane_298K_50bar." + model, model, 298.15, 50.0, waterMethane,
          waterMethaneZ);
    }
  }
}
