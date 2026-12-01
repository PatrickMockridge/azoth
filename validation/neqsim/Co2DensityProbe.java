import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class Co2DensityProbe {
  private Co2DensityProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-32s %.17g%n", label, value);
  }

  public static void main(String[] args) {
    SystemInterface fluid = new SystemSrkEos(273.15, 100.0);
    fluid.addComponent("CO2", 1.0);
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    System.out.println("--- before flash");
    row("Tc", fluid.getPhase(0).getComponent(0).getTC());
    row("Pc", fluid.getPhase(0).getComponent(0).getPC());
    row("omega", fluid.getPhase(0).getComponent(0).getAcentricFactor());
    row("volume_correction", fluid.getPhase(0).getComponent(0).getVolumeCorrection());
    new ThermodynamicOperations(fluid).TPflash();
    fluid.initProperties();
    row("phases", fluid.getNumberOfPhases());
    for (int i = 0; i < fluid.getNumberOfPhases(); i++) {
      PhaseInterface phase = fluid.getPhase(i);
      row("phase." + i + ".type", 0.0);
      System.out.println("  type " + phase.getPhaseTypeName() + " beta " + phase.getBeta());
      row("phase." + i + ".Z", phase.getZ());
      row("phase." + i + ".density", phase.getPhysicalProperties().getDensity());
      row("phase." + i + ".molar_volume_internal", phase.getMolarVolume());
      row("phase." + i + ".volume_correction", phase.getComponent(0).getVolumeCorrection());
    }
    row("fluid_density", fluid.getDensity("kg/m3"));
  }
}
