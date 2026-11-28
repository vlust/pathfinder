// PF: the component models a Pathfinder design is simulated with.
//
// Every model is written for Rumoca: plain equations, connect, if-expressions,
// der, parameters and input and output Reals; no stream connectors, no
// replaceable classes, no algorithm sections, no external functions.
//
// Three rules hold for every class here, and the compiler relies on them:
//
// - A model is well posed with any of its connectors left unconnected: an
//   unconnected flow is zero, and no model divides by it or leaves a
//   potential undetermined by it.
// - No model fixes an absolute electrical potential. A device has an
//   internal reference node and a current balance over its pins; the
//   compiler puts one Ground on each electrical island.
// - Coupling between domains is a plain input or output Real: a coil's
//   `drive` opens a valve, a transmitter's process side outputs `pv` and its
//   electrical side turns it into loop current.
//
// Units are SI: Pa, kg/s, K, V, A, ohm, m3, s. A parameter whose value no
// datasheet gave says so as "assumed" in its description.
package PF
  package Interfaces
    connector Fluid "a fluid port: pressure, and mass flow into the component"
      Real p "pressure [Pa]";
      flow Real m "mass flow into the component [kg/s]";
    end Fluid;

    connector Heat "a thermal port: temperature, and heat flow into the component"
      Real T "temperature [K]";
      flow Real Q "heat flow into the component [W]";
    end Heat;

    connector Pin "an electrical pin: potential, and current into the component"
      Real v "potential [V]";
      flow Real i "current into the component [A]";
    end Pin;
  end Interfaces;

  package Fluid
    model Supply "a pressure boundary: the medium at a set pressure"
      PF.Interfaces.Fluid port;
      parameter Real p_set = 6e5 "supply pressure, absolute [Pa]";
    equation
      port.p = p_set;
    end Supply;

    model Vent "the atmosphere"
      PF.Interfaces.Fluid port;
      parameter Real p_amb = 101325 "ambient pressure [Pa]";
    equation
      port.p = p_amb;
    end Vent;

    model Tube "a pipe or hose: one volume, with a linear resistance at each end"
      PF.Interfaces.Fluid a;
      PF.Interfaces.Fluid b;
      parameter Real G = 1e-5 "conductance of each end [kg/s/Pa]";
      parameter Real C = 1e-8 "effective compliance of the volume [kg/Pa]";
      parameter Real p0 = 101325 "initial pressure [Pa]";
      Real p(start = p0) "pressure of the volume [Pa]";
      Real m "mass flow from a to b [kg/s]";
    equation
      a.m = G * (a.p - p);
      b.m = G * (b.p - p);
      C * der(p) = a.m + b.m;
      m = (a.m - b.m) / 2;
    end Tube;

    model Tank "a vessel: liquid below, ullage gas above"
      // Liquid enters and leaves at the bottom nozzle; gas at the tap and the
      // vent. Inflowing liquid flashes a fraction of itself into the ullage
      // (a warm tank chilling down), and liquid boils off slowly, so a tank
      // only fills while its vent is open and its pressure rises while the
      // vent is shut. The ullage is an ideal gas at the medium's boiling
      // point; the temperature is the saturation temperature at the tank
      // pressure while there is liquid, and ambient otherwise.
      //
      // A full tank overflows: over the last w_top of the volume the liquid
      // rises over the mouths of the top nozzles, and what leaves through
      // them turns from gas to liquid. That is what a real tank does with
      // its vent open, and it bounds the level by geometry alone: with the
      // nozzles flooded no gas leaves, so the ullage left holds the level
      // below 1, and the fill is limited by what the vent path carries away.
      // With the vent shut nothing leaves, the ullage compresses and the
      // fill stops on the pressure, as before. A tank that only compressed
      // its ullage would be full at ambient pressure while its vent bled the
      // gas away, and fill on without bound.
      PF.Interfaces.Fluid n1 "bottom nozzle: liquid";
      PF.Interfaces.Fluid n2 "pressure tap: gas, liquid when full";
      PF.Interfaces.Fluid n4 "vent nozzle: gas, liquid when full";
      PF.Interfaces.Heat well "a thermowell: carries the tank temperature";
      parameter Real V = 0.05 "volume [m3]";
      parameter Real rho = 1141 "liquid density [kg/m3]";
      parameter Real R_gas = 259.8 "specific gas constant of the vapour [J/kg/K]";
      parameter Real T_boil = 90.19 "normal boiling point [K]";
      parameter Real h_vap = 213e3 "latent heat of vaporisation [J/kg]";
      parameter Real T_amb = 293.15 "ambient temperature [K]";
      parameter Real p_amb = 101325 "ambient pressure [Pa]";
      parameter Real flash = 0.2 "fraction of inflowing liquid that flashes to gas (assumed)";
      parameter Real boil = 5e-5 "boil-off, kg gas per kg liquid per s (assumed: watchable, not a real heat leak)";
      parameter Real m_eps = 1e-3 "liquid mass below which the tank counts as empty [kg]";
      parameter Real w_top = 0.02 "fraction of the volume over which the liquid floods the top nozzles (assumed)";
      parameter Real RT = R_gas * T_boil;
      Real m_liq(start = 0) "liquid mass [kg]";
      Real m_gas(start = V * p_amb / (R_gas * T_boil)) "ullage gas mass [kg]";
      Real p "pressure [Pa]";
      Real T "temperature [K]";
      Real level "liquid level, 0 to 1";
      Real V_gas "ullage volume [m3]";
      Real fill "liquid mass flow in at the bottom [kg/s]";
      Real fill_in "inflowing part of fill [kg/s]";
      Real fill_out "outflowing part of fill [kg/s]";
      Real wet "1 with liquid in the tank, 0 empty";
      Real T_sat "saturation temperature at p [K]";
      Real flooded "liquid share of what leaves at the top nozzles, 0 to 1";
      Real spill "liquid leaving through the top nozzles [kg/s]";
    equation
      fill = n1.m;
      fill_in = max(fill, 0);
      fill_out = fill_in - fill;
      wet = max(m_liq, 0) / (max(m_liq, 0) + m_eps);
      flooded = min(max((level - (1 - w_top)) / w_top, 0), 1);
      spill = flooded * (max(-n2.m, 0) + max(-n4.m, 0));
      der(m_liq) = (1 - flash) * fill_in - wet * fill_out - boil * m_liq - spill;
      der(m_gas) = flash * fill_in - (1 - wet) * fill_out + n2.m + n4.m + boil * m_liq + spill;
      V_gas = 0.5 * (V - m_liq / rho + sqrt((V - m_liq / rho) ^ 2 + (1e-3 * V) ^ 2));
      p = m_gas * RT / V_gas;
      n1.p = p;
      n2.p = p;
      n4.p = p;
      level = m_liq / (rho * V);
      T_sat = 1 / (1 / T_boil - log(max(p, 1e3) / p_amb) * R_gas / h_vap);
      T = wet * T_sat + (1 - wet) * T_amb;
      well.T = T;
    end Tank;

    model SolenoidValve "a valve seat opened by a drive: normally closed, first-order opening"
      PF.Interfaces.Fluid a;
      PF.Interfaces.Fluid b;
      input Real drive "1 to open, 0 to close";
      parameter Real Kv = 2 "flow coefficient fully open [m3/h at 1 bar of water]";
      parameter Real rho = 1141 "density of the medium [kg/m3]";
      parameter Real tau = 0.05 "opening time constant [s] (assumed)";
      parameter Real dp0 = 1000 "pressure difference below which flow is linear [Pa]";
      parameter Real k = Kv / 3600 * sqrt(rho * 1e-2) "kg/s per square root of Pa, fully open";
      Real pos(start = 0) "position: 0 closed, 1 open";
      Real dp "pressure difference a to b [Pa]";
      Real m "mass flow from a to b [kg/s]";
    equation
      der(pos) = (min(max(drive, 0), 1) - pos) / tau;
      dp = a.p - b.p;
      m = k * pos * dp / sqrt(sqrt(dp * dp + dp0 * dp0));
      a.m = m;
      b.m = -m;
    end SolenoidValve;

    model PressureTransmitter "a pressure transmitter's process side: gauge pressure out"
      // A sensing volume behind a small restriction, so the transmitter is
      // well posed with its process port open, and reads with a lag of a few
      // milliseconds.
      PF.Interfaces.Fluid process;
      output Real pv "gauge pressure [Pa]";
      parameter Real p_ref = 101325 "reference of a gauge reading [Pa]";
      parameter Real G = 1e-6 "restriction to the sensing volume [kg/s/Pa]";
      parameter Real tau = 0.005 "time constant of the sensing volume [s]";
      Real p_s(start = p_ref) "pressure in the sensing volume [Pa]";
    equation
      process.m = G * (process.p - p_s);
      G * tau * der(p_s) = process.m;
      pv = p_s - p_ref;
    end PressureTransmitter;

    model Pt100Probe "an RTD probe's well side: the element's temperature out"
      // The element follows the well with a first-order lag, through a small
      // heat flow, so the probe is well posed with its well open.
      PF.Interfaces.Heat well;
      output Real T(start = 293.15) "element temperature [K]";
      parameter Real G = 0.1 "conductance well to element [W/K]";
      parameter Real tau = 2 "time constant of the element [s] (assumed)";
    equation
      well.Q = G * (well.T - T);
      G * tau * der(T) = well.Q;
    end Pt100Probe;
  end Fluid;

  package Electrical
    model Ground "the island's reference: its potential is zero"
      PF.Interfaces.Pin p;
    equation
      p.v = 0;
    end Ground;

    model Wire "a conductor: its resistance"
      PF.Interfaces.Pin a;
      PF.Interfaces.Pin b;
      parameter Real R = 0.01 "resistance [ohm]";
      Real i "current from a to b [A]";
    equation
      a.v - b.v = R * a.i;
      a.i + b.i = 0;
      i = a.i;
    end Wire;

    model Coil "a solenoid: its resistance, pulled in and dropped out on current"
      PF.Interfaces.Pin p;
      PF.Interfaces.Pin n;
      output Real drive "1 pulled in, 0 dropped out";
      parameter Real R = 60 "resistance [ohm]";
      parameter Real pull_in = 0.4 "current at which it pulls in [A]";
      parameter Real drop_out = 0.04 "current at which it drops out [A]";
      parameter Real tau = 0.01 "armature time constant [s] (assumed)";
      Real i "current p to n [A]";
      Real x(start = 0) "armature, 0 out to 1 in";
    equation
      i = (p.v - n.v) / R;
      p.i = i;
      n.i = -i;
      der(x) = ((if abs(i) > pull_in then 1 elseif abs(i) < drop_out then 0 elseif x > 0.5 then 1 else 0) - x) / tau;
      drive = x;
    end Coil;

    model LoopTransmitter "a 2-wire 4-20 mA transmitter's loop side"
      // It draws the current its process value asks for, 3.8 to 20.5 mA,
      // while the loop gives it at least v_min across its pins; below that
      // its current falls in proportion to the voltage, so it reads low.
      PF.Interfaces.Pin p "+ve supply";
      PF.Interfaces.Pin n "-ve supply";
      input Real pv "process value";
      parameter Real lo = 0 "process value at 4 mA";
      parameter Real hi = 16e5 "process value at 20 mA";
      parameter Real v_min = 8 "lift-off voltage [V]";
      Real v "voltage across the transmitter [V]";
      Real i_set "current the process value asks for [A]";
      Real i_lift "current the loop voltage allows [A]";
      Real i "loop current [A]";
    equation
      v = p.v - n.v;
      i_set = 0.004 + 0.016 * min(max((pv - lo) / (hi - lo), -0.0125), 1.03125);
      i_lift = i_set * v / v_min;
      i = 0.5 * (i_set + i_lift - sqrt((i_set - i_lift) ^ 2 + 1e-10));
      p.i = i;
      n.i = -i;
    end LoopTransmitter;

    model Pt100 "a Pt100 element: resistance from temperature, IEC 60751"
      PF.Interfaces.Pin p;
      PF.Interfaces.Pin n;
      input Real T "element temperature [K]";
      parameter Real R0 = 100 "resistance at 0 degC [ohm]";
      Real t "temperature [degC]";
      Real R "resistance [ohm]";
    equation
      t = T - 273.15;
      R = R0 * (1 + 3.9083e-3 * t - 5.775e-7 * t * t + (if t < 0 then -4.183e-12 * (t - 100) * t * t * t else 0));
      p.v - n.v = R * p.i;
      p.i + n.i = 0;
    end Pt100;

    model Supply24 "a DC power supply's output"
      PF.Interfaces.Pin p "+";
      PF.Interfaces.Pin n "-";
      parameter Real U = 24 "output voltage [V]";
      parameter Real R = 0.01 "output resistance [ohm] (assumed)";
    equation
      p.v - n.v = U + R * p.i;
      p.i + n.i = 0;
    end Supply24;

    model Fuse "a fuse, intact: its resistance"
      PF.Interfaces.Pin p;
      PF.Interfaces.Pin n;
      parameter Real R = 0.05 "resistance [ohm] (assumed)";
      Real i "current p to n [A]";
    equation
      p.v - n.v = R * p.i;
      p.i + n.i = 0;
      i = p.i;
    end Fuse;

    model Lamp "an LED indicator: lit above a few milliamperes"
      PF.Interfaces.Pin p;
      PF.Interfaces.Pin n;
      parameter Real R = 960 "resistance when forward biased [ohm]: 25 mA at 24 V";
      Real i "current p to n [A]";
      output Real on "1 lit, 0 dark";
    equation
      i = (p.v - n.v) * (if p.v > n.v then 1 / R else 1e-6);
      p.i = i;
      n.i = -i;
      on = if i > 0.005 then 1 else 0;
    end Lamp;

    model Contact "a switch contact, closed by an input"
      PF.Interfaces.Pin a;
      PF.Interfaces.Pin b;
      input Real closed "1 closed, 0 open";
      parameter Real R_on = 0.01 "closed resistance [ohm]";
      parameter Real G_off = 1e-9 "open leakage [S]";
    equation
      a.i = (a.v - b.v) * (if closed > 0.5 then 1 / R_on else G_off);
      a.i + b.i = 0;
    end Contact;

    package Parts "channel circuits a device is made of, each against its reference pin"
      model DigitalOutput "a high-side output from an internal supply, with its return"
        PF.Interfaces.Pin out;
        PF.Interfaces.Pin ret;
        PF.Interfaces.Pin ref "the device's internal 0 V";
        input Real set "1 on, 0 off";
        output Real actual "read-back: 1 where the output is high";
        parameter Real U = 24 "supply [V]";
        parameter Real R_on = 0.1 "on resistance [ohm]";
        parameter Real G_off = 1e-6 "off leakage to the reference [S]";
        parameter Real R_ret = 0.05 "return to the reference [ohm]";
      equation
        out.i = (if set > 0.5 then (out.v - ref.v - U) / R_on else (out.v - ref.v) * G_off);
        ret.v - ref.v = R_ret * ret.i;
        out.i + ret.i + ref.i = 0;
        actual = if out.v - ref.v > 0.5 * U then 1 else 0;
      end DigitalOutput;

      model HighSideSwitch "an output switching an external supply pin onto its point"
        PF.Interfaces.Pin sup "the supply it switches";
        PF.Interfaces.Pin out;
        PF.Interfaces.Pin ref "the 0 V the read-back is against";
        input Real set "1 on, 0 off";
        output Real actual "read-back: 1 where the output is high";
        parameter Real R_on = 0.1 "on resistance [ohm]";
        parameter Real G_off = 1e-6 "off leakage to the reference [S]";
        Real j "current from the supply to the point [A]";
      equation
        j = if set > 0.5 then (sup.v - out.v) / R_on else 0;
        out.i = (out.v - ref.v) * G_off - j;
        sup.i = j;
        ref.i = -(out.v - ref.v) * G_off;
        actual = if out.v - ref.v > 12 then 1 else 0;
      end HighSideSwitch;

      model LoopInput "a 4-20 mA input that supplies its loop: source and shunt"
        PF.Interfaces.Pin supply "the loop's +";
        PF.Interfaces.Pin inp "the loop's return";
        PF.Interfaces.Pin ref "the device's internal 0 V";
        output Real actual "current measured [A]";
        parameter Real U = 24 "loop supply [V]";
        parameter Real R_src = 10 "source resistance [ohm] (assumed)";
        parameter Real R_shunt = 100 "shunt [ohm] (assumed)";
      equation
        supply.v - ref.v = U + R_src * supply.i;
        inp.v - ref.v = R_shunt * inp.i;
        supply.i + inp.i + ref.i = 0;
        actual = inp.i;
      end LoopInput;

      model LoopShunt "a 4-20 mA input that only measures: the shunt to its 0 V"
        PF.Interfaces.Pin inp;
        PF.Interfaces.Pin ref "the 0 V the shunt returns to";
        output Real actual "current measured [A]";
        parameter Real R_shunt = 85 "shunt [ohm] (assumed)";
      equation
        inp.v - ref.v = R_shunt * inp.i;
        inp.i + ref.i = 0;
        actual = inp.i;
      end LoopShunt;

      model RtdInput "a 2-wire resistance input: a source through a resistor, and the reading"
        PF.Interfaces.Pin p;
        PF.Interfaces.Pin n;
        PF.Interfaces.Pin ref "the device's internal 0 V";
        output Real actual "resistance measured between p and n [ohm]";
        parameter Real U = 5 "source [V]";
        parameter Real R_src = 5000 "source resistance [ohm]: about 1 mA into a Pt100";
        parameter Real R_ret = 0.01 "n to the reference [ohm]";
        Real i "measuring current [A]";
      equation
        p.v - ref.v = U + R_src * p.i;
        n.v - ref.v = R_ret * n.i;
        p.i + n.i + ref.i = 0;
        i = -p.i;
        actual = (p.v - n.v) * i / (i * i + 1e-14);
      end RtdInput;

      model DigitalInput "a 24 V input: its input resistance and threshold"
        PF.Interfaces.Pin inp;
        PF.Interfaces.Pin ref "the 0 V the input is against";
        output Real actual "1 above the threshold";
        parameter Real R_in = 8000 "input resistance [ohm]: 3 mA at 24 V (assumed)";
        parameter Real threshold = 11 "on threshold [V], EN 61131-2 type 1";
      equation
        inp.v - ref.v = R_in * inp.i;
        inp.i + ref.i = 0;
        actual = if inp.v - ref.v > threshold then 1 else 0;
      end DigitalInput;
    end Parts;
  end Electrical;

  package Devices "one class per device type: every channel, one internal reference"
    model FlightComputer "methalox.FlightComputer: loops, RTDs, valve outputs and the contactor output"
      // The board's outputs run from the vehicle's 28 V bus, which it is fed
      // from inside the box: the supply is internal here, and so is its 0 V.
      PF.Interfaces.Pin lox_p_p;
      PF.Interfaces.Pin lox_p_n;
      PF.Interfaces.Pin lox_t_p;
      PF.Interfaces.Pin lox_t_n;
      PF.Interfaces.Pin lox_fill;
      PF.Interfaces.Pin lox_vent;
      PF.Interfaces.Pin lox_ret;
      PF.Interfaces.Pin ch4_p_p;
      PF.Interfaces.Pin ch4_p_n;
      PF.Interfaces.Pin ch4_t_p;
      PF.Interfaces.Pin ch4_t_n;
      PF.Interfaces.Pin ch4_fill;
      PF.Interfaces.Pin ch4_vent;
      PF.Interfaces.Pin ch4_ret;
      PF.Interfaces.Pin coil_out;
      PF.Interfaces.Pin coil_ret;
      parameter Real U = 28 "output supply, the vehicle bus [V]";
      input Real lox_fill_set;
      input Real lox_vent_set;
      input Real ch4_fill_set;
      input Real ch4_vent_set;
      input Real contactor_set;
      output Real lox_fill_actual;
      output Real lox_vent_actual;
      output Real ch4_fill_actual;
      output Real ch4_vent_actual;
      output Real contactor_actual;
      output Real lox_p_actual;
      output Real ch4_p_actual;
      output Real lox_t_actual;
      output Real ch4_t_actual;
      PF.Electrical.Parts.LoopInput lox_p;
      PF.Electrical.Parts.LoopInput ch4_p;
      PF.Electrical.Parts.RtdInput lox_t;
      PF.Electrical.Parts.RtdInput ch4_t;
      PF.Electrical.Parts.DigitalOutput lox_fill_do(U = U);
      PF.Electrical.Parts.DigitalOutput lox_vent_do(U = U);
      PF.Electrical.Parts.DigitalOutput ch4_fill_do(U = U);
      PF.Electrical.Parts.DigitalOutput ch4_vent_do(U = U);
      PF.Electrical.Parts.DigitalOutput contactor_do(U = U);
    equation
      connect(lox_p.supply, lox_p_p);
      connect(lox_p.inp, lox_p_n);
      connect(ch4_p.supply, ch4_p_p);
      connect(ch4_p.inp, ch4_p_n);
      connect(lox_t.p, lox_t_p);
      connect(lox_t.n, lox_t_n);
      connect(ch4_t.p, ch4_t_p);
      connect(ch4_t.n, ch4_t_n);
      connect(lox_fill_do.out, lox_fill);
      connect(lox_fill_do.ret, lox_ret);
      connect(lox_vent_do.out, lox_vent);
      connect(lox_vent_do.ret, lox_ret);
      connect(ch4_fill_do.out, ch4_fill);
      connect(ch4_fill_do.ret, ch4_ret);
      connect(ch4_vent_do.out, ch4_vent);
      connect(ch4_vent_do.ret, ch4_ret);
      connect(contactor_do.out, coil_out);
      connect(contactor_do.ret, coil_ret);
      connect(lox_p.ref, ch4_p.ref);
      connect(lox_p.ref, lox_t.ref);
      connect(lox_p.ref, ch4_t.ref);
      connect(lox_p.ref, lox_fill_do.ref);
      connect(lox_p.ref, lox_vent_do.ref);
      connect(lox_p.ref, ch4_fill_do.ref);
      connect(lox_p.ref, ch4_vent_do.ref);
      connect(lox_p.ref, contactor_do.ref);
      lox_fill_do.set = lox_fill_set;
      lox_vent_do.set = lox_vent_set;
      ch4_fill_do.set = ch4_fill_set;
      ch4_vent_do.set = ch4_vent_set;
      contactor_do.set = contactor_set;
      lox_fill_actual = lox_fill_do.actual;
      lox_vent_actual = lox_vent_do.actual;
      ch4_fill_actual = ch4_fill_do.actual;
      ch4_vent_actual = ch4_vent_do.actual;
      contactor_actual = contactor_do.actual;
      lox_p_actual = lox_p.actual;
      ch4_p_actual = ch4_p.actual;
      lox_t_actual = lox_t.actual;
      ch4_t_actual = ch4_t.actual;
    end FlightComputer;

    model EP2028 "beckhoff.EP2028-0032: eight outputs from UP, returning to GNDP"
      // The box's 7/8" feed is not drawn in the methalox skid, so UP is an
      // internal 24 V here against GNDP, its pins 3.
      PF.Interfaces.Pin out1;
      PF.Interfaces.Pin out2;
      PF.Interfaces.Pin out3;
      PF.Interfaces.Pin out4;
      PF.Interfaces.Pin out5;
      PF.Interfaces.Pin out6;
      PF.Interfaces.Pin out7;
      PF.Interfaces.Pin out8;
      PF.Interfaces.Pin gndp;
      input Real out1_set;
      input Real out2_set;
      input Real out3_set;
      input Real out4_set;
      input Real out5_set;
      input Real out6_set;
      input Real out7_set;
      input Real out8_set;
      output Real out1_actual;
      output Real out2_actual;
      output Real out3_actual;
      output Real out4_actual;
      output Real out5_actual;
      output Real out6_actual;
      output Real out7_actual;
      output Real out8_actual;
      PF.Electrical.Parts.DigitalOutput do1;
      PF.Electrical.Parts.DigitalOutput do2;
      PF.Electrical.Parts.DigitalOutput do3;
      PF.Electrical.Parts.DigitalOutput do4;
      PF.Electrical.Parts.DigitalOutput do5;
      PF.Electrical.Parts.DigitalOutput do6;
      PF.Electrical.Parts.DigitalOutput do7;
      PF.Electrical.Parts.DigitalOutput do8;
    equation
      connect(do1.out, out1);
      connect(do2.out, out2);
      connect(do3.out, out3);
      connect(do4.out, out4);
      connect(do5.out, out5);
      connect(do6.out, out6);
      connect(do7.out, out7);
      connect(do8.out, out8);
      connect(do1.ret, gndp);
      connect(do2.ret, gndp);
      connect(do3.ret, gndp);
      connect(do4.ret, gndp);
      connect(do5.ret, gndp);
      connect(do6.ret, gndp);
      connect(do7.ret, gndp);
      connect(do8.ret, gndp);
      connect(do1.ref, do2.ref);
      connect(do1.ref, do3.ref);
      connect(do1.ref, do4.ref);
      connect(do1.ref, do5.ref);
      connect(do1.ref, do6.ref);
      connect(do1.ref, do7.ref);
      connect(do1.ref, do8.ref);
      do1.set = out1_set;
      do2.set = out2_set;
      do3.set = out3_set;
      do4.set = out4_set;
      do5.set = out5_set;
      do6.set = out6_set;
      do7.set = out7_set;
      do8.set = out8_set;
      out1_actual = do1.actual;
      out2_actual = do2.actual;
      out3_actual = do3.actual;
      out4_actual = do4.actual;
      out5_actual = do5.actual;
      out6_actual = do6.actual;
      out7_actual = do7.actual;
      out8_actual = do8.actual;
    end EP2028;

    model EL3054 "beckhoff.EL3054: four 4-20 mA inputs, each a shunt to the 0 V power contact"
      // The supply points 2, 4, 6 and 8 are the +24 V power contact by the
      // terminal's own net; the loop's supply is the cabinet's, through it.
      PF.Interfaces.Pin in1;
      PF.Interfaces.Pin in2;
      PF.Interfaces.Pin in3;
      PF.Interfaces.Pin in4;
      PF.Interfaces.Pin zero "the 0 V power contact";
      output Real in1_actual;
      output Real in2_actual;
      output Real in3_actual;
      output Real in4_actual;
      PF.Electrical.Parts.LoopShunt ai1;
      PF.Electrical.Parts.LoopShunt ai2;
      PF.Electrical.Parts.LoopShunt ai3;
      PF.Electrical.Parts.LoopShunt ai4;
    equation
      connect(ai1.inp, in1);
      connect(ai2.inp, in2);
      connect(ai3.inp, in3);
      connect(ai4.inp, in4);
      connect(ai1.ref, zero);
      connect(ai2.ref, zero);
      connect(ai3.ref, zero);
      connect(ai4.ref, zero);
      in1_actual = ai1.actual;
      in2_actual = ai2.actual;
      in3_actual = ai3.actual;
      in4_actual = ai4.actual;
    end EL3054;

    model EL1008 "beckhoff.EL1008: eight 24 V inputs against the 0 V power contact"
      PF.Interfaces.Pin in1;
      PF.Interfaces.Pin in2;
      PF.Interfaces.Pin in3;
      PF.Interfaces.Pin in4;
      PF.Interfaces.Pin in5;
      PF.Interfaces.Pin in6;
      PF.Interfaces.Pin in7;
      PF.Interfaces.Pin in8;
      PF.Interfaces.Pin zero "the 0 V power contact";
      output Real in1_actual;
      output Real in2_actual;
      output Real in3_actual;
      output Real in4_actual;
      output Real in5_actual;
      output Real in6_actual;
      output Real in7_actual;
      output Real in8_actual;
      PF.Electrical.Parts.DigitalInput di1;
      PF.Electrical.Parts.DigitalInput di2;
      PF.Electrical.Parts.DigitalInput di3;
      PF.Electrical.Parts.DigitalInput di4;
      PF.Electrical.Parts.DigitalInput di5;
      PF.Electrical.Parts.DigitalInput di6;
      PF.Electrical.Parts.DigitalInput di7;
      PF.Electrical.Parts.DigitalInput di8;
    equation
      connect(di1.inp, in1);
      connect(di2.inp, in2);
      connect(di3.inp, in3);
      connect(di4.inp, in4);
      connect(di5.inp, in5);
      connect(di6.inp, in6);
      connect(di7.inp, in7);
      connect(di8.inp, in8);
      connect(di1.ref, zero);
      connect(di2.ref, zero);
      connect(di3.ref, zero);
      connect(di4.ref, zero);
      connect(di5.ref, zero);
      connect(di6.ref, zero);
      connect(di7.ref, zero);
      connect(di8.ref, zero);
      in1_actual = di1.actual;
      in2_actual = di2.actual;
      in3_actual = di3.actual;
      in4_actual = di4.actual;
      in5_actual = di5.actual;
      in6_actual = di6.actual;
      in7_actual = di7.actual;
      in8_actual = di8.actual;
    end EL1008;

    model EL2008 "beckhoff.EL2008: eight outputs switching the +24 V power contact"
      PF.Interfaces.Pin out1;
      PF.Interfaces.Pin out2;
      PF.Interfaces.Pin out3;
      PF.Interfaces.Pin out4;
      PF.Interfaces.Pin out5;
      PF.Interfaces.Pin out6;
      PF.Interfaces.Pin out7;
      PF.Interfaces.Pin out8;
      PF.Interfaces.Pin sup "the +24 V power contact";
      PF.Interfaces.Pin zero "the 0 V power contact";
      input Real out1_set;
      input Real out2_set;
      input Real out3_set;
      input Real out4_set;
      input Real out5_set;
      input Real out6_set;
      input Real out7_set;
      input Real out8_set;
      output Real out1_actual;
      output Real out2_actual;
      output Real out3_actual;
      output Real out4_actual;
      output Real out5_actual;
      output Real out6_actual;
      output Real out7_actual;
      output Real out8_actual;
      PF.Electrical.Parts.HighSideSwitch do1;
      PF.Electrical.Parts.HighSideSwitch do2;
      PF.Electrical.Parts.HighSideSwitch do3;
      PF.Electrical.Parts.HighSideSwitch do4;
      PF.Electrical.Parts.HighSideSwitch do5;
      PF.Electrical.Parts.HighSideSwitch do6;
      PF.Electrical.Parts.HighSideSwitch do7;
      PF.Electrical.Parts.HighSideSwitch do8;
    equation
      connect(do1.out, out1);
      connect(do2.out, out2);
      connect(do3.out, out3);
      connect(do4.out, out4);
      connect(do5.out, out5);
      connect(do6.out, out6);
      connect(do7.out, out7);
      connect(do8.out, out8);
      connect(do1.sup, sup);
      connect(do2.sup, sup);
      connect(do3.sup, sup);
      connect(do4.sup, sup);
      connect(do5.sup, sup);
      connect(do6.sup, sup);
      connect(do7.sup, sup);
      connect(do8.sup, sup);
      connect(do1.ref, zero);
      connect(do2.ref, zero);
      connect(do3.ref, zero);
      connect(do4.ref, zero);
      connect(do5.ref, zero);
      connect(do6.ref, zero);
      connect(do7.ref, zero);
      connect(do8.ref, zero);
      do1.set = out1_set;
      do2.set = out2_set;
      do3.set = out3_set;
      do4.set = out4_set;
      do5.set = out5_set;
      do6.set = out6_set;
      do7.set = out7_set;
      do8.set = out8_set;
      out1_actual = do1.actual;
      out2_actual = do2.actual;
      out3_actual = do3.actual;
      out4_actual = do4.actual;
      out5_actual = do5.actual;
      out6_actual = do6.actual;
      out7_actual = do7.actual;
      out8_actual = do8.actual;
    end EL2008;
  end Devices;
end PF;
