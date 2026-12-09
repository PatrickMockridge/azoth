// `SystemGERGwaterEos`: PR with `attractiveTermNumber = 10`, which
// `ComponentEos.selectAttractiveTerm` turns into `AttractiveTermGERG` on every
// component. Water takes the GERG alpha (the liquid set at 273.16 K and above, the
// solid set below); every other component delegates to `AttractiveTermPr`'s Soave
// form. The phase is `PhasePrEos` and the mixing rule is the classic one.
//
// The states below exercise the solid-set branch, the liquid and gas roots, and a
// mixture where only water takes the override.
//
//     javac -proc:none -cp neqsim-588eeac.jar GergWaterEosProbe.java
//     java -cp .:neqsim-588eeac.jar GergWaterEosProbe > captures/gerg_water_eos_probe.tsv
//
// NeqSim 3.30.0, commit 588eeac33876026318887e4ef4a5697e0cfe9a80.

import java.util.Locale;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.component.attractiveeosterm.AttractiveTermInterface;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemGERGwaterEos;
import neqsim.thermo.system.SystemInterface;

public final class GergWaterEosProbe {

  private GergWaterEosProbe() {}

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s = %.17g%n", key, value);
  }

  private static void row(String key, String value) {
    System.out.printf(Locale.ROOT, "%s = %s%n", key, value);
  }

  private static void state(String label, String[] names, double[] fractions, double temperature,
      double pressure, PhaseType type) {
    System.out.println("# " + label + " T=" + temperature + " P=" + pressure + " phase=" + type);
    SystemInterface fluid = new SystemGERGwaterEos(temperature, pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], fractions[i]);
    }
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, type);
    fluid.init(3);

    PhaseInterface p = fluid.getPhase(0);
    row("model_name", fluid.getModelName());
    row("phase_class", p.getClass().getSimpleName());
    row("T_K", p.getTemperature());
    row("P_bar", p.getPressure());
    row("z_factor", p.getZ());
    row("molar_volume", p.getMolarVolume() * 1.0e-5);
    row("h_res", p.getHresTP());
    row("s_res", p.getSresTP());
    row("cp_res", p.getCpres());
    StringBuilder lnPhi = new StringBuilder("[");
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      if (i > 0) {
        lnPhi.append(", ");
      }
      ComponentEos comp = (ComponentEos) p.getComponent(i);
      lnPhi.append(String.format(Locale.ROOT, "%.17g", comp.getLogFugacityCoefficient()));
    }
    lnPhi.append("]");
    row("ln_phi", lnPhi.toString());
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentEos comp = (ComponentEos) p.getComponent(i);
      AttractiveTermInterface term = comp.getAttractiveParameter();
      String prefix = "comp[" + i + "] ";
      row(prefix + "name", comp.getComponentName());
      row(prefix + "x", comp.getx());
      row(prefix + "tc_K", comp.getTC());
      row(prefix + "omega", comp.getAcentricFactor());
      row(prefix + "attractive_term_number", comp.getAttractiveTermNumber());
      row(prefix + "term_class", term.getClass().getSimpleName());
      row(prefix + "alpha_at_T", term.alpha(temperature));
      if ("water".equals(comp.getComponentName())) {
        row("water_alpha_at_300", term.alpha(300.0));
        row("water_alpha_at_250", term.alpha(250.0));
      }
    }
  }

  public static void main(String[] args) {
    state("water_liquid_cold", new String[] {"water"}, new double[] {1.0}, 250.0, 1.0,
        PhaseType.LIQUID);
    state("water_liquid", new String[] {"water"}, new double[] {1.0}, 300.0, 1.0,
        PhaseType.LIQUID);
    state("water_gas", new String[] {"water"}, new double[] {1.0}, 700.0, 200.0,
        PhaseType.GAS);
    state("methane_water", new String[] {"methane", "water"}, new double[] {0.9, 0.1}, 300.0,
        50.0, PhaseType.GAS);
    state("gas_mix", new String[] {"methane", "ethane", "CO2"}, new double[] {0.7, 0.2, 0.1},
        300.0, 50.0, PhaseType.GAS);
    state("liquid_mix", new String[] {"methane", "ethane", "CO2"}, new double[] {0.7, 0.2, 0.1},
        250.0, 50.0, PhaseType.LIQUID);
  }
}
