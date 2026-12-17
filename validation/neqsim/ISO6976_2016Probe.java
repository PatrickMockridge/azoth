// ISO 6976:2016 gas quality, for the `standards.iso6976_2016` id.
//
//     javac -proc:none -cp neqsim-d9957c3.jar ISO6976_2016Probe.java
//     java -cp .:neqsim-d9957c3.jar ISO6976_2016Probe > captures/iso6976_2016_probe.tsv
//
// `Standard_ISO6976_2016` queries the second ISO 6976 table. The reference type is `molar`
// so the calorific values come back per mole, and the reference state is `real`; the
// compression factor, relative density and densities are returned before the reference-type
// scaling. Every volumetric reference in the standard's set is covered, including the 15.55 C
// (60 F) branch that reads the table's explicit 60 F summation and calorific columns.

import neqsim.standards.gasquality.Standard_ISO6976_2016;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;

public class ISO6976_2016Probe {
  public static void main(String[] args) {
    neqsim.util.database.NeqSimDataBase.createTemporaryTables();

    String[] testGas = new String[] { "methane", "ethane", "nitrogen", "CO2" };
    double[] testGasZ = new double[] { 0.931819, 0.025618, 0.010335, 0.015391 };

    String[] binary = new String[] { "methane", "n-butane" };
    double[] binaryZ = new double[] { 0.9, 0.1 };

    String[] sales = new String[] { "methane", "ethane", "propane", "n-butane", "nitrogen" };
    double[] salesZ = new double[] { 0.85, 0.07, 0.03, 0.02, 0.03 };

    row("test_gas_0_15_55", testGas, testGasZ, 0.0, 15.55);
    row("test_gas_15_55_15_55", testGas, testGasZ, 15.55, 15.55);
    row("test_gas_15_25", testGas, testGasZ, 15.0, 25.0);
    row("test_gas_20_25", testGas, testGasZ, 20.0, 25.0);

    row("methane_butane_0_15_55", binary, binaryZ, 0.0, 15.55);
    row("methane_butane_15_55_15_55", binary, binaryZ, 15.55, 15.55);
    row("methane_butane_15_25", binary, binaryZ, 15.0, 25.0);
    row("methane_butane_20_25", binary, binaryZ, 20.0, 25.0);

    row("sales_gas_0_15_55", sales, salesZ, 0.0, 15.55);
    row("sales_gas_15_55_15_55", sales, salesZ, 15.55, 15.55);
    row("sales_gas_15_25", sales, salesZ, 15.0, 25.0);
    row("sales_gas_20_25", sales, salesZ, 20.0, 25.0);
  }

  static void row(String label, String[] names, double[] z, double volumetricC, double energyC) {
    SystemInterface fluid = new SystemPrEos(288.15, 1.01325);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.setMixingRule(2);
    fluid.init(0);

    Standard_ISO6976_2016 standard =
        new Standard_ISO6976_2016(fluid.clone(), volumetricC, energyC, "molar");
    standard.setReferenceState("real");
    standard.calculate();

    System.out.println(label);
    System.out.println("volumetric_reference_C=" + volumetricC);
    System.out.println("energy_reference_C=" + energyC);
    System.out.println("molar_mass_g_per_mol=" + standard.getValue("MolarMass"));
    System.out.println("compression_factor=" + standard.getValue("CompressionFactor"));
    System.out.println("relative_density=" + standard.getValue("RelativeDensity"));
    System.out.println("density_ideal=" + standard.getValue("DensityIdeal"));
    System.out.println("density_real=" + standard.getValue("DensityReal"));
    System.out.println("superior_calorific_value_kj_per_mol=" + standard.getValue("SuperiorCalorificValue"));
    System.out.println("inferior_calorific_value_kj_per_mol=" + standard.getValue("InferiorCalorificValue"));
    System.out.println();
  }
}
