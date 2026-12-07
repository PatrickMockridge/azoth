import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import neqsim.physicalproperties.interfaceproperties.solidadsorption.BETAdsorption;
import neqsim.physicalproperties.interfaceproperties.solidadsorption.FreundlichAdsorption;
import neqsim.physicalproperties.interfaceproperties.solidadsorption.LangmuirAdsorption;
import neqsim.physicalproperties.interfaceproperties.solidadsorption.SipsAdsorption;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;

// `LangmuirAdsorption`, `FreundlichAdsorption`, `SipsAdsorption` and `BETAdsorption`,
// every parameter getter and the surface excess they compute over the vendored
// `AdsorptionParameters` table.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AdsorptionProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar AdsorptionProbe \
//         > captures/adsorption_probe.tsv
//
// The classes read their parameters from NeqSim's H2 `adsorptionparameters` table, which
// `NeqSimDataBase` builds from the CSV resources; the probe's pairs are read from the
// vendored copy so the capture's keys and the compiled table cannot drift. A state the
// class throws on is `REFUSED` with its message; a state it computes with NaN or an
// infinity is printed as the class answers it. The `BET` saturation pressure is the
// class's own (`getSaturationPressure`), which is what the port takes as an input.

public final class AdsorptionProbe {
  private AdsorptionProbe() {}

  private interface Call {
    double evaluate();
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (IllegalArgumentException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  private static String slug(String text) {
    return text.replace(' ', '_').replace('/', '_');
  }

  private static String unquote(String field) {
    String trimmed = field.trim();
    if (trimmed.length() >= 2 && trimmed.startsWith("\"") && trimmed.endsWith("\"")) {
      return trimmed.substring(1, trimmed.length() - 1);
    }
    return trimmed;
  }

  private static List<String[]> pairs() throws IOException {
    List<String[]> out = new ArrayList<String[]>();
    Path table = Path.of("databank/sources/neqsim/AdsorptionParameters.csv");
    if (!Files.exists(table)) {
      table = Path.of("../../databank/sources/neqsim/AdsorptionParameters.csv");
    }
    for (String line : Files.readAllLines(table)) {
      if (line.isBlank() || line.startsWith("\"ID\"")) {
        continue;
      }
      String[] fields = line.split(",");
      out.add(new String[] {unquote(fields[1]), unquote(fields[2])});
    }
    return out;
  }

  private static SystemInterface fluid(String component, double temperature, double pressure) {
    SystemInterface system = new SystemSrkEos(temperature, pressure);
    system.addComponent(component, 1.0);
    system.createDatabase(true);
    system.setMixingRule("classic");
    system.setNumberOfPhases(1);
    system.setMaxNumberOfPhases(1);
    system.setForcePhaseTypes(true);
    system.init(0);
    return system;
  }

  private static LangmuirAdsorption langmuir(String component, String solid, double temperature,
      double pressure) {
    LangmuirAdsorption model = new LangmuirAdsorption(fluid(component, temperature, pressure));
    model.setSolidMaterial(solid);
    model.calcAdsorption(0);
    return model;
  }

  private static FreundlichAdsorption freundlich(String component, String solid,
      double temperature, double pressure) {
    FreundlichAdsorption model =
        new FreundlichAdsorption(fluid(component, temperature, pressure));
    model.setSolidMaterial(solid);
    model.calcAdsorption(0);
    return model;
  }

  private static SipsAdsorption sips(String component, String solid, double temperature,
      double pressure) {
    SipsAdsorption model = new SipsAdsorption(fluid(component, temperature, pressure));
    model.setSolidMaterial(solid);
    model.calcAdsorption(0);
    return model;
  }

  private static BETAdsorption bet(String component, String solid, double temperature,
      double pressure) {
    BETAdsorption model = new BETAdsorption(fluid(component, temperature, pressure));
    model.setSolidMaterial(solid);
    model.calcAdsorption(0);
    return model;
  }

  private static void parameters(String tag, String component, String solid) {
    String key = tag + "." + slug(component) + "." + slug(solid);
    LangmuirAdsorption langmuir = langmuir(component, solid, 298.15, 1.0);
    print(key + ".langmuir.qmax", () -> langmuir.getQmax(0));
    print(key + ".langmuir.k", () -> langmuir.getKLangmuir(0));
    print(key + ".langmuir.dh", () -> langmuir.getHeatOfAdsorption(0));
    FreundlichAdsorption freundlich = freundlich(component, solid, 298.15, 1.0);
    print(key + ".freundlich.k", () -> freundlich.getKFreundlich(0));
    print(key + ".freundlich.n", () -> freundlich.getNFreundlich(0));
    print(key + ".freundlich.dh", () -> freundlich.getHeatOfAdsorption(0));
    SipsAdsorption sips = sips(component, solid, 298.15, 1.0);
    print(key + ".sips.qmax", () -> sips.getQmax(0));
    print(key + ".sips.k", () -> sips.getKSips(0));
    print(key + ".sips.n", () -> sips.getNSips(0));
    print(key + ".sips.dh", () -> sips.getHeatOfAdsorption(0));
    BETAdsorption bet = bet(component, solid, 298.15, 1.0);
    print(key + ".bet.qmax", () -> bet.getMonolayerCapacity(0));
    print(key + ".bet.c", () -> bet.getBETConstant(0));
    print(key + ".bet.psat", () -> bet.getSaturationPressure(0));
  }

  private static void grid(String component, String solid, double temperature, double pressure) {
    String key = String.format(Locale.ROOT, "q.%s.%s.T_%.17g.P_%.17g", slug(component),
        slug(solid), temperature, pressure);
    LangmuirAdsorption langmuir = langmuir(component, solid, temperature, pressure);
    print(key + ".langmuir", () -> langmuir.getSurfaceExcess(0));
    print(key + ".langmuir.coverage", () -> langmuir.getCoverage(0));
    FreundlichAdsorption freundlich = freundlich(component, solid, temperature, pressure);
    print(key + ".freundlich", () -> freundlich.getSurfaceExcess(0));
    SipsAdsorption sips = sips(component, solid, temperature, pressure);
    print(key + ".sips", () -> sips.getSurfaceExcess(0));
    print(key + ".sips.coverage", () -> sips.getCoverage(0));
    BETAdsorption bet = bet(component, solid, temperature, pressure);
    print(key + ".bet", () -> bet.getSurfaceExcess(0));
    print(key + ".bet.layers", () -> bet.getNumberOfLayers(0));
    print(key + ".bet.relative_pressure", () -> bet.getRelativePressure(0, 0));
  }

  public static void main(String[] args) throws IOException {
    List<String[]> pairs = pairs();

    // Every row's parameters, read through the class getters.
    for (String[] pair : pairs) {
      parameters("params", pair[0], pair[1]);
    }

    // Fourteen CO2 rows cover every solid; the remainder cover the other components.
    String[][] gridPairs = {
        {"CO2", "AC"}, {"CO2", "AC BPL"}, {"CO2", "AC Calgon F400"}, {"CO2", "AC Norit R1"},
        {"CO2", "Alumina"}, {"CO2", "CMS"}, {"CO2", "MCM-41"}, {"CO2", "MOF-5"},
        {"CO2", "MOF HKUST-1"}, {"CO2", "Silica Gel"}, {"CO2", "Zeolite 13X"},
        {"CO2", "Zeolite 4A"}, {"CO2", "Zeolite 5A"}, {"CO2", "Zeolite ZSM-5"},
        {"argon", "AC Norit R1"}, {"ethane", "AC"}, {"hydrogen", "AC"},
        {"H2S", "AC"}, {"methane", "Zeolite 13X"}, {"nitrogen", "AC Norit R1"},
        {"propane", "Zeolite ZSM-5"}, {"water", "Zeolite 13X"},
    };
    double[] temperatures = {298.15, 323.15};
    double[] pressures = {0.01, 1.0, 10.0};
    for (String[] pair : gridPairs) {
      for (double temperature : temperatures) {
        for (double pressure : pressures) {
          grid(pair[0], pair[1], temperature, pressure);
        }
      }
    }

    // The zero-pressure end, one component and solid.
    for (double temperature : temperatures) {
      grid("CO2", "Zeolite 13X", temperature, 0.0);
    }

    // The default path: a solid the table does not carry.
    parameters("default", "CO2", "NOPE");
    for (double pressure : pressures) {
      grid("CO2", "NOPE", 298.15, pressure);
    }

    // BET's saturation pressure per component, and its branches.
    String[] components = {"CO2", "H2S", "argon", "ethane", "hydrogen", "methane", "nitrogen",
        "propane", "water"};
    for (String component : components) {
      BETAdsorption model = bet(component, "AC", 298.15, 1.0);
      print("bet.psat." + slug(component), () -> model.getSaturationPressure(0));
      print("bet.molar_mass." + slug(component),
          () -> model.getSystem().getPhase(0).getComponent(0).getMolarMass());
    }
    double waterPsat = bet("water", "Zeolite 13X", 298.15, 1.0).getSaturationPressure(0);
    for (double fraction : new double[] {0.0, 0.5, 1.0, 1.5}) {
      double pressure = fraction * waterPsat;
      BETAdsorption model = bet("water", "Zeolite 13X", 298.15, pressure);
      print(String.format(Locale.ROOT, "bet.water_x_%.17g", fraction),
          () -> model.getSurfaceExcess(0));
      print(String.format(Locale.ROOT, "bet.water_x_%.17g.layers", fraction),
          () -> model.getNumberOfLayers(0));
    }
    BETAdsorption finite = new BETAdsorption(fluid("water", 298.15, 0.5 * waterPsat));
    finite.setSolidMaterial("Zeolite 13X");
    finite.setMaxLayers(3);
    finite.calcAdsorption(0);
    print("bet.water_max_layers_3", () -> finite.getSurfaceExcess(0));
    print("bet.water_max_layers_3.layers", () -> finite.getNumberOfLayers(0));

    // A negative pressure is refused by `SystemThermo`'s own constructor before an
    // isotherm is built, so the classes never see it; the port's range reproduces that
    // refusal. A zero temperature is accepted by the constructor and the classes answer
    // NaN there, which is the value the port's range refuses.
    print("langmuir.zero_temperature",
        () -> langmuir("CO2", "Zeolite 13X", 0.0, 1.0).getSurfaceExcess(0));
    print("freundlich.zero_temperature",
        () -> freundlich("CO2", "Zeolite 13X", 0.0, 1.0).getSurfaceExcess(0));
    print("sips.zero_temperature",
        () -> sips("CO2", "Zeolite 13X", 0.0, 1.0).getSurfaceExcess(0));
    print("bet.zero_temperature",
        () -> bet("CO2", "Zeolite 13X", 0.0, 1.0).getSurfaceExcess(0));
  }
}
