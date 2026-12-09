// The EOS-CG wrapper's two surfaces, printed so each can be ported and checked.
//
// `NeqSimEOSCG` is the composition-normalising wrapper over `EOSCGModel`: the phase
// decides the fixed 28-component order, `propertiesEOSCG(double)` returns the
// fifteen-value property vector at a molar density in mol/L, and
// `getMolarDensity(PhaseType)` solves the gas or liquid root at the phase's (T, P).
//
// **The string-keyed `getProperties` is not the contract.** Both `NeqSimEOSCG` and
// `NeqSimAGA8Detail` index the vector by `"density" -> [0]`, `"Cp" -> [1]`, `"Cv" -> [2]`,
// `"soundSpeed" -> [3]`, which read pressure, Z, dP/dD and d2P/dD2; the numeric
// `propertiesEOSCG(double)` below is what the port follows. Filed upstream.
//
// Units are the model's own: p kPa, D mol/L, dpdd kPa/(mol/L), d2pdd2 kPa/(mol/L)^2,
// d2pdtd kPa/(mol/L)/K, dpdt kPa/K, u/h/g J/mol, s/cv/cp J/(mol K), w m/s,
// jt K/kPa. This probe prints SI: Pa, mol/m3, J/mol, J/(mol K), m/s, K/Pa.
//
//     javac -proc:none -cp neqsim-588eeac.jar EosCgPropertiesProbe.java
//     java -cp .:neqsim-588eeac.jar EosCgPropertiesProbe > captures/eos_cg_properties_probe.tsv
//
// NeqSim 3.30.0, commit 588eeac33876026318887e4ef4a5697e0cfe9a80.

import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemEOSCGEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.util.gerg.NeqSimEOSCG;

public final class EosCgPropertiesProbe {

  private EosCgPropertiesProbe() {}

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s = %.17g%n", key, value);
  }

  private static SystemInterface build(double temperature, double pressure, String[] names,
      double[] fractions) {
    SystemInterface fluid = new SystemEOSCGEos(temperature, pressure);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], fractions[i]);
    }
    fluid.createDatabase(true);
    fluid.init(0);
    return fluid;
  }

  /** The fifteen-value vector at a molar density, converted to SI. */
  private static void properties(String header, NeqSimEOSCG eos, double densityMolPerL) {
    System.out.println("# " + header);
    double[] v = eos.propertiesEOSCG(densityMolPerL);
    row("molar_density", densityMolPerL * 1000.0);
    row("molar_volume", 1.0 / (densityMolPerL * 1000.0));
    row("molar_mass", eos.getMolarMass());
    row("pressure", v[0] * 1000.0);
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

  /** The two roots at the phase's (T, P), each with its property vector. */
  private static void roots(String label, String[] names, double[] fractions, double temperature,
      double pressure) {
    SystemInterface fluid = build(temperature, pressure, names, fractions);
    NeqSimEOSCG eos = new NeqSimEOSCG(fluid.getPhase(0));
    for (PhaseType type : new PhaseType[] {PhaseType.GAS, PhaseType.LIQUID}) {
      String header = "phase " + label + " T=" + temperature + " P=" + pressure + " root="
          + type;
      try {
        double density = eos.getMolarDensity(type);
        properties(header, eos, density);
      } catch (RuntimeException ex) {
        System.out.println("# " + header + " refused: " + ex.getClass().getSimpleName() + ": "
            + ex.getMessage());
      }
    }
  }

  private static void fixed(String label, String[] names, double[] fractions, double temperature,
      double pressure, double densityMolPerL) {
    SystemInterface fluid = build(temperature, pressure, names, fractions);
    NeqSimEOSCG eos = new NeqSimEOSCG(fluid.getPhase(0));
    properties("fixed " + label + " T=" + temperature + " D_mol_per_L=" + densityMolPerL, eos,
        densityMolPerL);
  }

  public static void main(String[] args) {
    fixed("CO2", new String[] {"CO2"}, new double[] {1.0}, 298.15, 1.0, 0.4);
    fixed("CO2", new String[] {"CO2"}, new double[] {1.0}, 298.15, 1.0, 4.0);
    fixed("methane", new String[] {"methane"}, new double[] {1.0}, 298.15, 1.0, 0.4);
    fixed("natural_gas", new String[] {"methane", "ethane", "CO2", "nitrogen"},
        new double[] {0.8, 0.1, 0.05, 0.05}, 250.0, 1.0, 3.0);

    roots("CO2", new String[] {"CO2"}, new double[] {1.0}, 298.15, 10.0);
    roots("methane_ethane", new String[] {"methane", "ethane"}, new double[] {0.7, 0.3}, 230.0,
        18.0);
    roots("rich_gas", new String[] {"methane", "ethane", "propane", "n-butane"},
        new double[] {0.8, 0.12, 0.05, 0.03}, 180.0, 38.0);
    roots("CO2_hydrogen", new String[] {"CO2", "hydrogen"}, new double[] {0.9677, 0.0323}, 245.0,
        68.0);
  }
}
