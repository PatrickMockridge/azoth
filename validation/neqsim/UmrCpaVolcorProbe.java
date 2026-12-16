import java.util.Locale;
import java.util.function.Supplier;
import neqsim.thermo.component.ComponentEosInterface;
import neqsim.thermo.component.ComponentUMRCPA;
import neqsim.thermo.component.ComponentUMRCPAvolcor;
import neqsim.thermo.mixingrule.EosMixingRulesInterface;
import neqsim.thermo.phase.PhaseCPAInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.phase.PhaseUMRCPAvolcor;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemUMRCPAvolcor;
import neqsim.thermo.system.SystemUMRCPAEoS;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * NeqSim's volume-translated UMR-CPA phase, beside the untranslated system.
 *
 * <p>
 * {@code SystemUMRCPAvolcor} replaces {@code SystemUMRCPAEoS}'s phases with
 * {@code PhaseUMRCPAvolcor}. The translation is the inherited UMR-CPA Peneloux shift:
 * {@code umrCpaRacketZ} when non-zero, else {@code racketZCPA}, zero for an associating
 * component with both zero, else {@code ComponentPR.getVolumeCorrection}'s correlation.
 * {@code calccT()} returns zero at this pin, so {@code C} does not move with temperature.
 *
 * <pre>
 * javac -proc:none -cp neqsim-588eeac.jar UmrCpaVolcorProbe.java
 * java -cp .:neqsim-588eeac.jar UmrCpaVolcorProbe > captures/umr_cpa_volcor_probe.tsv
 * </pre>
 */
public final class UmrCpaVolcorProbe {

  private UmrCpaVolcorProbe() {}

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%-58s %.17g%n", key, value);
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%-58s %s%n", key, value);
  }

  private static SystemInterface build(Supplier<SystemInterface> supplier, String[] names,
      double[] z, double temperature, double pressure) {
    SystemInterface fluid = supplier.get();
    fluid.setTemperature(temperature);
    fluid.setPressure(pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    return fluid;
  }

  private static void translation(PhaseInterface phase, String prefix) {
    text(prefix + "phase_class", phase.getClass().getSimpleName());
    row(prefix + "bmixType",
        ((EosMixingRulesInterface) phase.getMixingRule()).getBmixType());
    row(prefix + "totalAssociationSites",
        ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    if (phase instanceof PhaseUMRCPAvolcor) {
      PhaseUMRCPAvolcor volcor = (PhaseUMRCPAvolcor) phase;
      row(prefix + "C", volcor.getC());
      row(prefix + "CT", volcor.getCT());
      row(prefix + "c", volcor.getc());
    }
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      String cprefix = prefix + "component." + i + ".";
      ComponentEosInterface component = (ComponentEosInterface) phase.getComponent(i);
      text(cprefix + "name", component.getComponentName());
      row(cprefix + "x", phase.getComponent(i).getx());
      if (component instanceof ComponentUMRCPAvolcor) {
        ComponentUMRCPAvolcor volcor = (ComponentUMRCPAvolcor) component;
        row(cprefix + "c", volcor.getc());
        row(cprefix + "cT", volcor.getcT());
        row(cprefix + "calccT", volcor.calccT());
        row(cprefix + "Ci", volcor.getCi());
        row(cprefix + "CiT", volcor.getCiT());
        for (int j = 0; j < phase.getNumberOfComponents(); j++) {
          row(cprefix + "Cij." + j, volcor.getCij(j));
        }
        row(cprefix + "dFdN",
            volcor.dFdN(phase, phase.getNumberOfComponents(), phase.getTemperature(),
                phase.getPressure()));
        row(cprefix + "dFCPAdN",
            volcor.dFCPAdN(phase, phase.getNumberOfComponents(), phase.getTemperature(),
                phase.getPressure()));
        row(cprefix + "FCxC_i",
            ((PhaseUMRCPAvolcor) phase).FC() * volcor.getCi());
      }
      row(cprefix + "Fn", phase.Fn());
      row(cprefix + "FBxBi", phase.FB() * component.getBi());
      row(cprefix + "FDxAi", phase.FD() * component.getAi());
      if (component instanceof ComponentUMRCPA) {
        ComponentUMRCPA cpa = (ComponentUMRCPA) component;
        row(cprefix + "associationEnergy", cpa.getAssociationEnergy());
        row(cprefix + "associationVolume", cpa.getAssociationVolume());
        row(cprefix + "associationSites", cpa.getNumberOfAssociationSites());
        text(cprefix + "associationScheme", cpa.getAssociationScheme());
      }
      row(cprefix + "Ader", component.getAder());
      row(cprefix + "Bi", component.getBi());
      row(cprefix + "Ai", component.getAi());
      row(cprefix + "aT", component.getaT());
      row(cprefix + "b", component.getb());
      row(cprefix + "lnPhi", Math.log(phase.getComponent(i).getFugacityCoefficient()));
    }
  }

  private static void state(PhaseInterface phase, String prefix) {
    row(prefix + "temperature_K", phase.getTemperature());
    row(prefix + "pressure_bar", phase.getPressure());
    row(prefix + "Z", phase.getZ());
    row(prefix + "molarVolume_internal_1e5", phase.getMolarVolume());
    row(prefix + "molarVolume_SI_ZRT_over_P",
        phase.getZ() * 8.3144621 * phase.getTemperature() / (phase.getPressure() * 1.0e5));
    row(prefix + "A", phase.getA());
    row(prefix + "B", phase.getB());
    row(prefix + "HresTP_J_per_mol", phase.getHresTP() / phase.getNumberOfMolesInPhase());
    row(prefix + "SresTP_J_per_molK", phase.getSresTP() / phase.getNumberOfMolesInPhase());
    translation(phase, prefix);
  }

  private static void run(String label, Supplier<SystemInterface> supplier, String[] names,
      double[] z, double temperature, double pressure) {
    System.out.printf("%n=== %s%n", label);
    try {
      SystemInterface fluid = build(supplier, names, z, temperature, pressure);
      fluid.init(0);
      PhaseInterface initial = fluid.getPhase(0);
      text("init0.phase_class", initial.getClass().getSimpleName());
      if (initial instanceof PhaseUMRCPAvolcor) {
        PhaseUMRCPAvolcor volcor = (PhaseUMRCPAvolcor) initial;
        row("init0.C", volcor.getC());
        row("init0.CT", volcor.getCT());
      }
      for (int i = 0; i < initial.getNumberOfComponents(); i++) {
        ComponentEosInterface component = (ComponentEosInterface) initial.getComponent(i);
        row("init0.component." + i + ".volumeCorrection",
            component.getVolumeCorrection());
        if (component instanceof ComponentUMRCPAvolcor) {
          ComponentUMRCPAvolcor volcor = (ComponentUMRCPAvolcor) component;
          row("init0.component." + i + ".c", volcor.getc());
          row("init0.component." + i + ".cT", volcor.getcT());
        }
      }
      new ThermodynamicOperations(fluid).TPflash();
      fluid.init(3);
      row("phase_count", fluid.getNumberOfPhases());
      for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
        PhaseInterface phase = fluid.getPhase(p);
        text("flash.phase." + p + ".type", phase.getType().toString());
        row("flash.phase." + p + ".beta", fluid.getBeta(p));
        state(phase, "flash.phase." + p + ".");
      }
    } catch (RuntimeException error) {
      text(label + ".refused", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }

  public static void main(String[] args) {
    text("probe", "UmrCpaVolcorProbe");
    text("commit", "588eeac33876026318887e4ef4a5697e0cfe9a80");

    String[] methaneEthane = {"methane", "ethane"};
    double[] methaneEthaneZ = {0.7, 0.3};
    String[] heptane = {"n-heptane"};
    double[] heptaneZ = {1.0};
    String[] methaneWater = {"methane", "water"};
    double[] methaneWaterZ = {0.999, 0.001};
    String[] tegWater = {"TEG", "water"};
    double[] tegWaterZ = {0.9, 0.1};
    String[] methanolWater = {"methanol", "water"};
    double[] methanolWaterZ = {0.5, 0.5};
    String[] methaneWaterFlash = {"methane", "water"};
    double[] methaneWaterFlashZ = {0.9, 0.1};

    Supplier<SystemInterface> base = () -> new SystemUMRCPAEoS(300.0, 50.0);
    Supplier<SystemInterface> volcor = () -> new SystemUMRCPAvolcor(300.0, 50.0);

    run("base_methane_ethane_gas", base, methaneEthane, methaneEthaneZ, 300.0, 50.0);
    run("volcor_methane_ethane_gas", volcor, methaneEthane, methaneEthaneZ, 300.0, 50.0);
    run("base_n_heptane_liquid", base, heptane, heptaneZ, 300.0, 1.0);
    run("volcor_n_heptane_liquid", volcor, heptane, heptaneZ, 300.0, 1.0);
    run("base_methane_water_gas", base, methaneWater, methaneWaterZ, 350.0, 30.0);
    run("volcor_methane_water_gas", volcor, methaneWater, methaneWaterZ, 350.0, 30.0);
    run("base_teg_water_liquid", base, tegWater, tegWaterZ, 320.0, 1.0);
    run("volcor_teg_water_liquid", volcor, tegWater, tegWaterZ, 320.0, 1.0);
    run("base_methanol_water_liquid", base, methanolWater, methanolWaterZ, 300.0, 1.0);
    run("volcor_methanol_water_liquid", volcor, methanolWater, methanolWaterZ, 300.0, 1.0);
    run("base_methane_water_flash", base, methaneWaterFlash, methaneWaterFlashZ, 298.15, 50.0);
    run("volcor_methane_water_flash", volcor, methaneWaterFlash, methaneWaterFlashZ, 298.15,
        50.0);
  }
}
