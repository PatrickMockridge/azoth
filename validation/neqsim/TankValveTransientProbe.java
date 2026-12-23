import java.util.UUID;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.tank.Tank;
import neqsim.process.equipment.valve.ThrottlingValve;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;

public class TankValveTransientProbe {
  static Stream feed(double flow) {
    SystemInterface fluid = new SystemPrEos(300.0, 50.0);
    fluid.addComponent("methane", 1.0);
    fluid.setMixingRule(2);
    Stream stream = new Stream("feed", fluid);
    stream.setFlowRate(flow, "mol/sec");
    stream.run();
    return stream;
  }

  public static void main(String[] args) {
    Stream inlet = feed(100.0);
    Tank tank = new Tank("tank", inlet);
    tank.setSeparatorDiameter(2.0);
    tank.setSeparatorLength(5.0);
    tank.run(UUID.randomUUID());
    tank.setCalculateSteadyState(false);
    tank.getGasOutStream().setFlowRate(10.0, "mol/sec");
    tank.getGasOutStream().run(UUID.randomUUID());
    ThrottlingValve valve = new ThrottlingValve("valve", tank.getGasOutStream());
    valve.setKv(0.01);
    valve.setPercentValveOpening(100.0);
    valve.setOutletPressure(1.0);
    valve.run(UUID.randomUUID());
    valve.setCalculateSteadyState(false);
    // No inflow during the discharge.
    inlet.setFlowRate(1.0e-12, "mol/sec");
    inlet.run(UUID.randomUUID());
    tank.getLiquidOutStream().setFlowRate(1.0e-12, "mol/sec");
    tank.getLiquidOutStream().run(UUID.randomUUID());
    double dt = 5.0;
    valve.runTransient(dt, UUID.randomUUID());
    neqsim.thermo.system.SystemInterface inletFluid = valve.getInletStream().getFluid();
    System.out.printf(java.util.Locale.ROOT, "props gamma=%.12g Z=%.12g rho=%.12g MW=%.12g T=%.12g P=%.12g%n",
        inletFluid.getGamma2(), inletFluid.getZ(),
        inletFluid.getDensity("kg/m3"), inletFluid.getMolarMass("kg/mol"),
        inletFluid.getTemperature(), inletFluid.getPressure());
    System.out.println("time\ttankP\ttankT\ttankN\twallT\tvalveFlow\tinletFlow");
    System.out.printf(java.util.Locale.ROOT, "%.6f\t%.12g\t%.12g\t%.12g\t%.12g\t%.12g\t%.12g%n",
        0.0, tank.getPressure("bara"), tank.getTemperature("K"),
        tank.getThermoSystem().getTotalNumberOfMoles(), Double.NaN,
        valve.getOutletStream().getFlowRate("mole/sec"), inlet.getFlowRate("mole/sec"));
    for (int i = 1; i <= 4; i++) {
      tank.runTransient(dt, UUID.randomUUID());
      valve.runTransient(dt, UUID.randomUUID());
      System.out.printf(java.util.Locale.ROOT, "%.6f\t%.12g\t%.12g\t%.12g\t%.12g\t%.12g\t%.12g%n",
          i * dt, tank.getPressure("bara"), tank.getTemperature("K"),
          tank.getThermoSystem().getTotalNumberOfMoles(), Double.NaN,
          valve.getOutletStream().getFlowRate("mole/sec"), inlet.getFlowRate("mole/sec"));
    }
  }
}
