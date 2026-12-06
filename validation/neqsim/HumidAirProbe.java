import java.util.Locale;
import neqsim.thermo.util.humidair.HumidAir;

// `HumidAir`, every public static.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar HumidAirProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar HumidAirProbe > captures/humid_air_probe.tsv
//
// `saturationPressureWater` is the Wagner-Pruss liquid series at and above 273.16 K and a
// two-term ice-sublimation fit below it. The rows record both branches (273.15 ice,
// 273.16 liquid, 173.15/200/250 below the turn), the critical point, and the NaN the
// liquid branch produces at 700 K. Humidity ratio and enthalpy are printed in the class's
// own units beside the SI value the spec states; the class returns Pa for the pressure.

public class HumidAirProbe {
  public static void main(String[] args) {
    double[] temperatures = {0.0, 173.15, 200.0, 250.0, 273.15, 273.16, 298.15, 373.15, 473.15, 573.15,
        647.0, 647.096, 700.0};
    for (double temperature : temperatures) {
      System.out.printf(Locale.ROOT, "saturation.T_%.17g\t%.17g%n", temperature,
          HumidAir.saturationPressureWater(temperature));
    }

    double[][] humidityStates = {{303.15, 101325.0, 0.5}, {298.15, 101325.0, 0.0}, {298.15, 101325.0, 0.5},
        {298.15, 101325.0, 1.0}, {323.15, 101325.0, 0.5}, {273.15, 101325.0, 0.8},
        {303.15, 101325.0, 1.2}, {373.15, 101325.0, 1.0}};
    for (double[] state : humidityStates) {
      System.out.printf(Locale.ROOT, "humidity_ratio.T_%.17g_P_%.17g_RH_%.17g\t%.17g%n", state[0], state[1],
          state[2], HumidAir.humidityRatioFromRH(state[0], state[1], state[2]));
    }

    double[][] relativeStates = {{303.15, 101325.0, 0.0133}, {298.15, 101325.0, 0.010}};
    for (double[] state : relativeStates) {
      System.out.printf(Locale.ROOT, "relative_humidity.T_%.17g_P_%.17g_w_%.17g\t%.17g%n", state[0],
          state[1], state[2], HumidAir.relativeHumidity(state[0], state[1], state[2]));
    }

    double[][] dewStates = {{0.001, 101325.0}, {0.005, 101325.0}, {0.01, 101325.0}, {0.0133, 101325.0},
        {0.02, 101325.0}, {0.1, 101325.0}, {0.0001, 101325.0}, {0.0, 101325.0}};
    for (double[] state : dewStates) {
      System.out.printf(Locale.ROOT, "dew_point.w_%.17g_P_%.17g\t%.17g%n", state[0], state[1],
          HumidAir.dewPointTemperature(state[0], state[1]));
    }

    double[][] enthalpyStates = {{298.15, 0.01}, {303.15, 0.0133}, {273.15, 0.0}, {320.15, 0.02}};
    for (double[] state : enthalpyStates) {
      double kilojoules = HumidAir.enthalpy(state[0], state[1]);
      System.out.printf(Locale.ROOT, "enthalpy.T_%.17g_w_%.17g\t%.17g\t%.17g%n", state[0], state[1],
          kilojoules, kilojoules * 1000.0);
    }

    double[] cairTemperatures = {240.0, 250.0, 275.0, 298.15, 300.0, 350.0};
    for (double temperature : cairTemperatures) {
      double kilojoules = HumidAir.cairSat(temperature);
      System.out.printf(Locale.ROOT, "cair_sat.T_%.17g\t%.17g\t%.17g%n", temperature, kilojoules,
          kilojoules * 1000.0);
    }
  }
}
