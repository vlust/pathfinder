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
//   potential undetermined by it. One exception, by its physics: a part
//   with no mass (a pivot, a cylinder's mechanical side, a sensor) cannot
//   position a frame; a mechanical cluster that no body, Fixed or Anchor
//   positions is anchored by the compiler, as an electrical island is
//   grounded.
// - No model fixes an absolute electrical potential. A device has an
//   internal reference node and a current balance over its pins; the
//   compiler puts one Ground on each electrical island.
// - Coupling between domains is a plain input or output Real: a coil's
//   `drive` opens a valve, a transmitter's process side outputs `pv` and its
//   electrical side turns it into loop current. Two behaviours of one part
//   couple by a variable of one name, an output of one and an input of the
//   other: a cylinder's mechanical side outputs `s` and `v`, its fluid side
//   takes them and outputs `F`.
//
// Units are SI: Pa, kg/s, m3/s, K, V, A, ohm, m, m3, kg, N, N.m, rad, rad/s,
// W, s. A parameter whose value no datasheet gave says so as "assumed" in
// its description. A drive's or a pump's speed in rpm and a frequency in Hz
// are stated as such, as datasheets give them.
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

    connector Frame "a planar mounting point: position and angle, and the force and torque on the component"
      Real x "position, x [m]";
      Real y "position, y: up [m]";
      Real phi "angle, counter-clockwise from x [rad]";
      flow Real fx "force on the component, x [N]";
      flow Real fy "force on the component, y [N]";
      flow Real tau "torque on the component [N.m]";
    end Frame;

    connector Shaft "a rotating shaft end: speed, and the torque on the component"
      Real w "angular velocity [rad/s]";
      flow Real tau "torque on the component [N.m]";
    end Shaft;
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

      // Leaves out: the oil column's inertia: a line's flow follows its pressures at once.

      // Leaves out: temperature: the medium's properties are constant.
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
      PF.Interfaces.Fluid n1 "bottom nozzle: liquid";
      PF.Interfaces.Fluid n2 "pressure tap: gas";
      PF.Interfaces.Fluid n4 "vent nozzle: gas";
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
    equation
      fill = n1.m;
      fill_in = max(fill, 0);
      fill_out = fill_in - fill;
      wet = max(m_liq, 0) / (max(m_liq, 0) + m_eps);
      der(m_liq) = (1 - flash) * fill_in - wet * fill_out - boil * m_liq;
      der(m_gas) = flash * fill_in - (1 - wet) * fill_out + n2.m + n4.m + boil * m_liq;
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
      // milliseconds. Its compliance, G * tau, is that of a few cubic
      // millimetres of oil: at 1e-6 kg/s/Pa it took 0.1 kg of oil at
      // 200 bar, eight times a cylinder chamber's own compliance, and made
      // the hydraulics soft.
      PF.Interfaces.Fluid process;
      output Real pv "gauge pressure [Pa]";
      parameter Real p_ref = 101325 "reference of a gauge reading [Pa]";
      parameter Real G = 1e-9 "restriction to the sensing volume [kg/s/Pa]";
      parameter Real tau = 0.005 "time constant of the sensing volume [s]";
      Real p_s(start = p_ref) "pressure in the sensing volume [Pa]";
    equation
      process.m = G * (process.p - p_s);
      G * tau * der(p_s) = process.m;
      pv = p_s - p_ref;
    end PressureTransmitter;

    model Reservoir "an atmospheric oil tank: its oil volume, the head at its outlets"

      // Leaves out: the oil's temperature and its air: the level is the oil's volume over the footprint.
      PF.Interfaces.Fluid suction "the pump's suction line";
      PF.Interfaces.Fluid ret "the return line";
      PF.Interfaces.Fluid drain "a drain or leak line";
      parameter Real V = 0.1 "tank volume [m3]";
      parameter Real V0 = 0.07 "oil volume at the start [m3] (assumed)";
      parameter Real area = 0.25 "footprint, the oil surface [m2]";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real p_amb = 101325 "ambient pressure [Pa]";
      parameter Real g = 9.81 "gravity [m/s2]";
      Real V_oil(start = V0) "oil volume [m3]";
      Real level "oil volume over tank volume, 0 to 1";
      Real p "pressure at the bottom [Pa]";
    equation
      rho * der(V_oil) = suction.m + ret.m + drain.m;
      level = V_oil / V;
      p = p_amb + rho * g * max(V_oil, 0) / area;
      suction.p = p;
      ret.p = p;
      drain.p = p;
    end Reservoir;

    model Accumulator "a gas-charged accumulator: oil against a precharged gas behind a diaphragm"

      // Leaves out: the gas's heat exchange (one polytropic exponent), the diaphragm's stiffness, and the oil's inertia in the port.
      // Below its precharge the accumulator is empty: what is left is the
      // oil in its port, at the oil's bulk modulus. Above it the gas
      // compresses as p V^n = p0 V0^n, so its compliance is V / (n p). The
      // pressure is the state; the oil volume follows from it.
      PF.Interfaces.Fluid port "the oil port";
      parameter Real V0 = 0.75e-3 "gas volume at the precharge, the nominal volume [m3]";
      parameter Real p0 = 60e5 "precharge pressure, absolute [Pa]";
      parameter Real n = 1.4 "polytropic exponent: 1.4 adiabatic, for quick cycles (assumed)";
      parameter Real V_port = 2e-5 "oil volume in the port when empty [m3] (assumed)";
      parameter Real K = 1.4e9 "bulk modulus of the oil [Pa]";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real p_start = 101325 "pressure at the start [Pa]";
      parameter Real dp_knee = 1e5 "width over which the gas takes over from the port's oil [Pa] (assumed)";
      Real p(start = p_start) "pressure of the oil [Pa]";
      Real charged "0 empty, 1 the gas carries the oil";
      Real V_oil "oil in it above the precharge [m3]";
      Real level "the oil's share of its nominal volume, 0 to 1";
      Real C "compliance [m3/Pa]";
    equation
      charged = min(max((p - p0) / dp_knee, 0), 1);
      V_oil = V0 * (1 - (p0 / max(p, p0)) ^ (1 / n));
      level = V_oil / V0;
      C = V_port / K + charged * V0 * (p0 / max(p, p0)) ^ (1 / n) / (n * max(p, p0));
      C * der(p) = port.m / rho;
      port.p = p;
    end Accumulator;

    model Pump "a fixed displacement pump's fluid side: flow from its speed, torque from its pressure"

      // Leaves out: flow ripple and cavitation: the flow is its displacement less a leak in proportion to the pressure.
      // The volumetric loss is a leak from outlet to inlet in proportion to
      // the pressure rise, sized so the rated point loses 1 - eta_v; the
      // torque is that of the displacement at the pressure rise over the
      // hydromechanical efficiency. No flow ripple.
      PF.Interfaces.Fluid inlet;
      PF.Interfaces.Fluid outlet;
      input Real w "shaft speed [rad/s]";
      output Real tau "torque the pumping takes [N.m]";
      parameter Real displacement = 16e-6 "geometric displacement per revolution [m3]";
      parameter Real eta_v = 0.93 "volumetric efficiency at the rated point";
      parameter Real eta_hm = 0.88 "hydromechanical efficiency";
      parameter Real p_rated = 200e5 "pressure rise of the rated point [Pa]";
      parameter Real n_rated = 1500 "speed of the rated point [rpm]";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real G_leak = (1 - eta_v) * displacement * n_rated / 60 / p_rated "internal leakage [m3/s/Pa]";
      Real dp "pressure rise [Pa]";
      Real Q "delivered flow [m3/s]";
      Real P_hyd "hydraulic power delivered [W]";
    equation
      dp = outlet.p - inlet.p;
      Q = displacement * w / (2 * 3.141592653589793) - G_leak * dp;
      outlet.m = -rho * Q;
      inlet.m = rho * Q;
      tau = displacement * dp / (2 * 3.141592653589793 * eta_hm);
      P_hyd = Q * dp;
    end Pump;

    model ReliefValve "a direct-acting relief valve: shut below its cracking pressure, opening above"

      // Leaves out: its dynamics and hysteresis: it opens with the pressure at once.
      // Flow rises linearly above cracking to the rated flow at the
      // cracking pressure plus the override, with a smoothed knee: the
      // softplus max(x, 0) + knee log(1 + exp(-|x|/knee)), whose tail below
      // cracking vanishes exponentially. (The knee was the hyperbola
      // (x + sqrt(x^2 + knee^2))/2, whose tail falls only as knee^2/4|x|:
      // a check valve shut against 13 bar still passed 0.01 l/min forward,
      // enough to pull the trapped volume before it below vacuum.)
      PF.Interfaces.Fluid P "inlet";
      PF.Interfaces.Fluid T "to tank";
      parameter Real p_crack = 180e5 "cracking pressure, difference P to T [Pa]";
      parameter Real dp_override = 15e5 "pressure rise over cracking at the rated flow [Pa] (assumed)";
      parameter Real Q_rated = 40 / 60000 "rated flow [m3/s]";
      parameter Real G_leak = 1e-14 "leakage when shut [m3/s/Pa] (assumed)";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real dp_knee = 1e5 "width of the knee at cracking [Pa] (assumed)";
      Real dp "pressure difference P to T [Pa]";
      Real Q "flow P to T [m3/s]";
    equation
      dp = P.p - T.p;
      Q = Q_rated / dp_override * (max(dp - p_crack, 0) + dp_knee * log(1 + exp(-abs(dp - p_crack) / dp_knee))) + G_leak * dp;
      P.m = rho * Q;
      T.m = -rho * Q;
    end ReliefValve;

    model CheckValve "a check valve: flow a to b above its cracking pressure, none back"
      PF.Interfaces.Fluid a "inlet";
      PF.Interfaces.Fluid b "outlet";
      parameter Real p_crack = 0.5e5 "cracking pressure [Pa]";
      parameter Real Q_rated = 40 / 60000 "rated flow [m3/s]";
      parameter Real dp_rated = 3e5 "pressure drop over cracking at the rated flow [Pa]";
      parameter Real G_leak = 1e-14 "back leakage [m3/s/Pa] (assumed)";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real dp_knee = 0.2e5 "width of the knee at cracking [Pa] (assumed)";
      Real dp "pressure difference a to b [Pa]";
      Real Q "flow a to b [m3/s]";
    equation
      dp = a.p - b.p;
      // The knee as the relief valve's, a softplus whose tail vanishes.
      Q = Q_rated / dp_rated * (max(dp - p_crack, 0) + dp_knee * log(1 + exp(-abs(dp - p_crack) / dp_knee))) + G_leak * dp;
      a.m = rho * Q;
      b.m = -rho * Q;
    end CheckValve;

    model Filter "a filter element with its bypass valve and a clogging indicator"

      // Leaves out: the element's dependence on viscosity: its drop is linear in the flow at one temperature.
      // The element's drop is linear in the flow, rated at Q_rated; fouling
      // (0 clean, 1 blocked) is set by hand and takes the element's
      // conductance down to a thousandth of it, so a blocked element passes
      // nearly nothing at any flow and the oil goes over the bypass. (It
      // was ten times the drop, so at a quarter of the rated flow a
      // blocked element never reached the indicator's setting.) The bypass
      // opens at dp_bypass; the indicator closes at dp_switch.
      PF.Interfaces.Fluid a "inlet";
      PF.Interfaces.Fluid b "outlet";
      input Real fouling "0 clean, 1 blocked";
      output Real clogged "1 while the drop is above the indicator's setting";
      parameter Real Q_rated = 40 / 60000 "rated flow [m3/s]";
      parameter Real dp_clean = 0.3e5 "clean element's drop at the rated flow [Pa] (assumed)";
      parameter Real dp_switch = 2.2e5 "indicator setting [Pa]";
      parameter Real dp_bypass = 3e5 "bypass opening pressure [Pa]";
      parameter Real G_bypass = 40 / 60000 / 0.5e5 "bypass conductance once open [m3/s/Pa] (assumed)";
      parameter Real rho = 870 "oil density [kg/m3]";
      Real dp "pressure difference a to b [Pa]";
      Real Q "flow a to b [m3/s]";
    equation
      dp = a.p - b.p;
      Q = Q_rated / dp_clean * dp * (1.001 - min(max(fouling, 0), 1)) + G_bypass * 0.5 * (dp - dp_bypass + sqrt((dp - dp_bypass) ^ 2 + 1e8));
      a.m = rho * Q;
      b.m = -rho * Q;
      clogged = if dp > dp_switch then 1 else 0;
    end Filter;

    model ProportionalValve43 "a 4/3 proportional directional valve, closed centre: P, T, A, B and a spool"

      // Leaves out: hysteresis and flow forces; the overlap and the leakage are assumed where a data sheet states none.
      // command +1 opens P to A and B to T, -1 P to B and A to T. The spool
      // follows its command with a first-order lag; each land's flow is the
      // orifice law from the rated flow at the rated drop per land, with the
      // overlap as dead band, linear below dp_lin. Every land leaks.
      PF.Interfaces.Fluid P;
      PF.Interfaces.Fluid T;
      PF.Interfaces.Fluid A;
      PF.Interfaces.Fluid B;
      input Real command "spool command, -1 to 1";
      parameter Real Q_nom = 20 / 60000 "rated flow fully open, at dp_nom per land [m3/s]";
      parameter Real dp_nom = 35e5 "pressure drop per land of the rated flow [Pa]";
      parameter Real overlap = 0.05 "spool overlap, a fraction of its travel (assumed)";
      parameter Real tau = 0.03 "spool time constant [s]";
      parameter Real Q_leak = 0.1 / 60000 "leakage P to T at p_leak [m3/s]";
      parameter Real p_leak = 100e5 "pressure of the stated leakage [Pa]";
      parameter Real dp_lin = 1e4 "drop below which a land's flow is linear [Pa]";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real k = Q_nom / sqrt(dp_nom) "flow coefficient of a land fully open [m3/s/Pa^0.5]";
      parameter Real G = Q_leak / p_leak "leakage of a land [m3/s/Pa]";
      Real x(start = 0) "spool position, -1 to 1";
      Real open_a "opening P to A and B to T, 0 to 1";
      Real open_b "opening P to B and A to T, 0 to 1";
      Real Q_pa "flow P to A [m3/s]";
      Real Q_pb "flow P to B [m3/s]";
      Real Q_at "flow A to T [m3/s]";
      Real Q_bt "flow B to T [m3/s]";
    equation
      tau * der(x) = min(max(command, -1), 1) - x;
      open_a = max(x - overlap, 0) / (1 - overlap);
      open_b = max(-x - overlap, 0) / (1 - overlap);
      Q_pa = (k * open_a / sqrt(sqrt((P.p - A.p) ^ 2 + dp_lin * dp_lin)) + G) * (P.p - A.p);
      Q_pb = (k * open_b / sqrt(sqrt((P.p - B.p) ^ 2 + dp_lin * dp_lin)) + G) * (P.p - B.p);
      Q_at = (k * open_b / sqrt(sqrt((A.p - T.p) ^ 2 + dp_lin * dp_lin)) + G) * (A.p - T.p);
      Q_bt = (k * open_a / sqrt(sqrt((B.p - T.p) ^ 2 + dp_lin * dp_lin)) + G) * (B.p - T.p);
      P.m = rho * (Q_pa + Q_pb);
      T.m = -rho * (Q_at + Q_bt);
      A.m = rho * (Q_at - Q_pa);
      B.m = rho * (Q_bt - Q_pb);
    end ProportionalValve43;

    model Cylinder "a double-acting cylinder's fluid side: two chambers of compressible oil"

      // Leaves out: gas release and vapour cavitation (a chamber drawn on stays just above vacuum on its entrained air), the oil's temperature, and seal leakage unless stated.
      // Chamber A is the cap side, B the rod side. Each chamber's pressure
      // integrates its inflow less the volume the piston sweeps, at the
      // oil's bulk modulus (hose and barrel elasticity are not in it). The
      // rod side's outer face is at ambient. Entrained air softens the oil
      // at low pressure, so a chamber drawn on stays at a positive absolute
      // pressure instead of going below vacuum: without it, a boom sinking
      // with the pump off drew its rod side to -10 bar. Gas release and
      // vapour cavitation are not modelled; no piston seal leakage unless
      // stated.
      PF.Interfaces.Fluid A "cap side port";
      PF.Interfaces.Fluid B "rod side port";
      input Real s "stroke [m]";
      input Real v "stroke velocity, extending [m/s]";
      output Real F "hydraulic force, extending [N]";
      parameter Real bore = 0.08 "piston diameter [m]";
      parameter Real rod = 0.045 "rod diameter [m]";
      parameter Real stroke = 0.5 "stroke [m]";
      parameter Real V_dead_A = 0.2e-3 "cap side volume at zero stroke, port and hose fitting [m3] (assumed)";
      parameter Real V_dead_B = 0.2e-3 "rod side volume at full stroke [m3] (assumed)";
      parameter Real K = 1.4e9 "bulk modulus of the oil [Pa]";
      parameter Real p_air = 1e5 "pressure at which entrained air halves the bulk modulus [Pa] (assumed)";
      parameter Real G_seal = 0 "piston seal leakage A to B [m3/s/Pa]";
      parameter Real rho = 870 "oil density [kg/m3]";
      parameter Real p_amb = 101325 "ambient pressure [Pa]";
      parameter Real pA0 = 101325 "cap side pressure at the start [Pa]";
      parameter Real pB0 = 101325 "rod side pressure at the start [Pa]";
      parameter Real area_A = 3.141592653589793 / 4 * bore * bore "cap side area [m2]";
      parameter Real area_B = 3.141592653589793 / 4 * (bore * bore - rod * rod) "rod side area [m2]";
      Real pA(start = pA0) "cap side pressure [Pa]";
      Real pB(start = pB0) "rod side pressure [Pa]";
      Real K_A "effective bulk modulus, cap side [Pa]";
      Real K_B "effective bulk modulus, rod side [Pa]";
      Real Q_seal "leak A to B [m3/s]";
    equation
      Q_seal = G_seal * (pA - pB);
      K_A = K * max(pA, 1e3) ^ 2 / (max(pA, 1e3) ^ 2 + p_air * p_air);
      K_B = K * max(pB, 1e3) ^ 2 / (max(pB, 1e3) ^ 2 + p_air * p_air);
      (V_dead_A + area_A * max(s, 0)) * der(pA) = K_A * (A.m / rho - Q_seal - area_A * v);
      (V_dead_B + area_B * max(stroke - s, 0)) * der(pB) = K_B * (B.m / rho + Q_seal + area_B * v);
      A.p = pA;
      B.p = pB;
      F = pA * area_A - pB * area_B - p_amb * (area_A - area_B);
    end Cylinder;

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

  package Mechanical
    // Planar mechanics: x right, y up, gravity along -y, angles
    // counter-clockwise from +x. A frame's flows are the force and torque
    // the connection exerts on the component through it.
    //
    // Bodies are free bodies, each integrating its own pose; a Pivot is a
    // rigid constraint between two frames, and Rumoca's index reduction
    // finds the joint angles as the states. That only works with
    // `stateSelect`: Rumoca selects states once, statically, and left to
    // itself it chose a link's position over its angle. A double pendulum
    // then stopped where the boom passed -90 degrees, the projection onto
    // the constraints failing ("algebraic projection did not establish
    // coordinate convergence", target boom.y) with every solver and
    // tolerance tried (auto, bdf, rk-like, velimplicit; 1e-6 to 1e-10); the
    // whole arm did not even initialise (target stick.x). With positions
    // avoided and angles preferred, the pendulum swings chaotically for
    // 10 s holding its energy to 1e-4, and the arm runs end stop to end
    // stop with the stick through vertical and its valves commanded at
    // random every 20 ms against 1.4 GPa oil. No compliant joint, no
    // softened oil and no solver flag was needed.
    //
    // What a step costs is not the stiffness but the inputs: a step after
    // an input changed costs Rumoca as much as a restart of its
    // integration (setting the same value again costs nothing), so the
    // arm steps in
    // under 0.1 ms holding still, about 1 ms moving on steady commands,
    // and 5 to 20 ms when a controller changes its commands every step
    // (softening the oil fifteenfold saved a sixth of that).
    //
    // A part that is only a force or a sensor between two frames (a
    // cylinder, a sensor, a pivot) has no mass, so it cannot position a
    // frame nothing else positions: such a cluster is held by an Anchor,
    // which the compiler places and reports, as it grounds an electrical
    // island.
    model Fixed "the ground, or a pedestal bolted to it: frames at fixed coordinates"
      PF.Interfaces.Frame a;
      PF.Interfaces.Frame b;
      PF.Interfaces.Frame c;
      PF.Interfaces.Frame d;
      PF.Interfaces.Frame e;
      parameter Real a_x = 0 "frame a, x [m]";
      parameter Real a_y = 0 "frame a, y [m]";
      parameter Real b_x = 0 "frame b, x [m]";
      parameter Real b_y = 0 "frame b, y [m]";
      parameter Real c_x = 0 "frame c, x [m]";
      parameter Real c_y = 0 "frame c, y [m]";
      parameter Real d_x = 0 "frame d, x [m]";
      parameter Real d_y = 0 "frame d, y [m]";
      parameter Real e_x = 0 "frame e, x [m]";
      parameter Real e_y = 0 "frame e, y [m]";
      parameter Real phi = 0 "orientation of every frame [rad]";
    equation
      a.x = a_x;
      a.y = a_y;
      a.phi = phi;
      b.x = b_x;
      b.y = b_y;
      b.phi = phi;
      c.x = c_x;
      c.y = c_y;
      c.phi = phi;
      d.x = d_x;
      d.y = d_y;
      d.phi = phi;
      e.x = e_x;
      e.y = e_y;
      e.phi = phi;
    end Fixed;

    model Anchor "what holds a mechanical cluster nothing else positions: the compiler puts it there"
      PF.Interfaces.Frame frame;
      parameter Real x0 = 0 "x [m]";
      parameter Real y0 = 0 "y [m]";
      parameter Real phi0 = 0 "orientation [rad]";
    equation
      frame.x = x0;
      frame.y = y0;
      frame.phi = phi0;
    end Anchor;

    model Link "a rigid body: mass, centre of mass, inertia, gravity, and five frames on it"

      // Leaves out: flexibility: a body is rigid.
      // The body's pose is that of its local origin: x, y and phi. Each
      // frame sits at local coordinates; one left open carries no force.
      PF.Interfaces.Frame a;
      PF.Interfaces.Frame b;
      PF.Interfaces.Frame c;
      PF.Interfaces.Frame d;
      PF.Interfaces.Frame e;
      parameter Real m = 50 "mass [kg] (assumed)";
      parameter Real J = 15 "moment of inertia about the centre of mass [kg.m2] (assumed)";
      parameter Real cm_x = 1 "centre of mass, local x [m] (assumed)";
      parameter Real cm_y = 0 "centre of mass, local y [m] (assumed)";
      parameter Real g = 9.81 "gravity [m/s2]";
      parameter Real a_x = 0 "frame a, local x [m]";
      parameter Real a_y = 0 "frame a, local y [m]";
      parameter Real b_x = 2 "frame b, local x [m]";
      parameter Real b_y = 0 "frame b, local y [m]";
      parameter Real c_x = 0 "frame c, local x [m]";
      parameter Real c_y = 0 "frame c, local y [m]";
      parameter Real d_x = 0 "frame d, local x [m]";
      parameter Real d_y = 0 "frame d, local y [m]";
      parameter Real e_x = 0 "frame e, local x [m]";
      parameter Real e_y = 0 "frame e, local y [m]";
      parameter Real x0 = 0 "initial x of the local origin [m]";
      parameter Real y0 = 0 "initial y of the local origin [m]";
      parameter Real phi0 = 0 "initial orientation [rad]";
      Real x(start = x0, stateSelect = StateSelect.avoid) "x of the local origin [m]";
      Real y(start = y0, stateSelect = StateSelect.avoid) "y of the local origin [m]";
      Real phi(start = phi0, stateSelect = StateSelect.prefer) "orientation [rad]";
      Real w(start = 0, stateSelect = StateSelect.prefer) "angular velocity [rad/s]";
      Real xc(start = x0 + cos(phi0) * cm_x - sin(phi0) * cm_y, stateSelect = StateSelect.avoid) "centre of mass, x [m]";
      Real yc(start = y0 + sin(phi0) * cm_x + cos(phi0) * cm_y, stateSelect = StateSelect.avoid) "centre of mass, y [m]";
      Real vx "centre of mass, x velocity [m/s]";
      Real vy "centre of mass, y velocity [m/s]";
    equation
      xc = x + cos(phi) * cm_x - sin(phi) * cm_y;
      yc = y + sin(phi) * cm_x + cos(phi) * cm_y;
      vx = der(xc);
      vy = der(yc);
      w = der(phi);
      m * der(vx) = a.fx + b.fx + c.fx + d.fx + e.fx;
      m * der(vy) = a.fy + b.fy + c.fy + d.fy + e.fy - m * g;
      J * der(w) = a.tau + b.tau + c.tau + d.tau + e.tau + (a.x - xc) * a.fy - (a.y - yc) * a.fx + (b.x - xc) * b.fy - (b.y - yc) * b.fx + (c.x - xc) * c.fy - (c.y - yc) * c.fx + (d.x - xc) * d.fy - (d.y - yc) * d.fx + (e.x - xc) * e.fy - (e.y - yc) * e.fx;
      a.x = x + cos(phi) * a_x - sin(phi) * a_y;
      a.y = y + sin(phi) * a_x + cos(phi) * a_y;
      a.phi = phi;
      b.x = x + cos(phi) * b_x - sin(phi) * b_y;
      b.y = y + sin(phi) * b_x + cos(phi) * b_y;
      b.phi = phi;
      c.x = x + cos(phi) * c_x - sin(phi) * c_y;
      c.y = y + sin(phi) * c_x + cos(phi) * c_y;
      c.phi = phi;
      d.x = x + cos(phi) * d_x - sin(phi) * d_y;
      d.y = y + sin(phi) * d_x + cos(phi) * d_y;
      d.phi = phi;
      e.x = x + cos(phi) * e_x - sin(phi) * e_y;
      e.y = y + sin(phi) * e_x + cos(phi) * e_y;
      e.phi = phi;
    end Link;

    model Pivot "a pin joint: the two frames share a point and turn freely, against bearing friction"

      // Leaves out: play in the pin: a joint is exact.
      PF.Interfaces.Frame a;
      PF.Interfaces.Frame b;
      parameter Real d = 20 "viscous friction [N.m.s/rad] (assumed)";
      Real angle "angle of b relative to a [rad]";
      Real w "angular velocity of b relative to a [rad/s]";
    equation
      angle = b.phi - a.phi;
      a.x = b.x;
      a.y = b.y;
      a.fx + b.fx = 0;
      a.fy + b.fy = 0;
      a.tau + b.tau = 0;
      w = der(b.phi) - der(a.phi);
      b.tau = d * w;
    end Pivot;

    model Payload "a point mass hung on a frame, with a small inertia of its own"
      PF.Interfaces.Frame frame;
      parameter Real m = 100 "mass [kg] (assumed)";
      parameter Real J = 1 "moment of inertia about its point [kg.m2] (assumed)";
      parameter Real g = 9.81 "gravity [m/s2]";
      parameter Real x0 = 0 "initial x, where nothing else positions it [m]";
      parameter Real y0 = 0 "initial y, where nothing else positions it [m]";
      Real x(start = x0, stateSelect = StateSelect.avoid) "x [m]";
      Real y(start = y0, stateSelect = StateSelect.avoid) "y [m]";
      Real phi(start = 0, stateSelect = StateSelect.avoid) "orientation [rad]";
      Real vx "x velocity [m/s]";
      Real vy "y velocity [m/s]";
      Real w "angular velocity [rad/s]";
    equation
      frame.x = x;
      frame.y = y;
      frame.phi = phi;
      vx = der(x);
      vy = der(y);
      w = der(phi);
      m * der(vx) = frame.fx;
      m * der(vy) = frame.fy - m * g;
      J * der(w) = frame.tau;
    end Payload;

    model LinearActuator "a cylinder's mechanical side: a force along the line between its two eyes"

      // Leaves out: the barrel's and the rod's mass: a cylinder is a force between its eyes.
      // Eye a is the barrel's, b the rod's. F pushes them apart. The stroke
      // is the eye-to-eye length less the retracted length; beyond either
      // end a stiff, damped stop holds it. Seal friction is viscous plus a
      // smoothed Coulomb force. Barrel and rod mass are neglected.
      PF.Interfaces.Frame a "the barrel's eye";
      PF.Interfaces.Frame b "the rod's eye";
      input Real F "hydraulic force, extending [N]";
      output Real s(stateSelect = StateSelect.avoid) "stroke [m]";
      output Real v(stateSelect = StateSelect.avoid) "stroke velocity, extending [m/s]";
      parameter Real L_retracted = 0.8 "eye-to-eye length retracted [m]";
      parameter Real stroke = 0.5 "stroke [m]";
      parameter Real k_stop = 1e8 "end stop stiffness [N/m] (assumed)";
      parameter Real d_stop = 1e5 "end stop damping [N.s/m] (assumed)";
      parameter Real F_c = 200 "seal friction, Coulomb [N] (assumed)";
      parameter Real d = 2000 "seal friction, viscous [N.s/m] (assumed)";
      parameter Real v_c = 1e-3 "velocity over which the Coulomb friction builds up [m/s] (assumed)";
      Real L "eye-to-eye length [m]";
      Real ux "unit vector from a to b, x";
      Real uy "unit vector from a to b, y";
      Real F_stop "end stop force, extending [N]";
      Real F_friction "friction force, extending [N]";
      Real F_total "force on the rod's eye along the line, extending [N]";
    equation
      L = sqrt((b.x - a.x) ^ 2 + (b.y - a.y) ^ 2 + 1e-12);
      ux = (b.x - a.x) / L;
      uy = (b.y - a.y) / L;
      s = L - L_retracted;
      v = der(s);
      F_stop = if s < 0 then max(-k_stop * s - d_stop * v, 0) elseif s > stroke then min(-k_stop * (s - stroke) - d_stop * v, 0) else 0;
      F_friction = -d * v - F_c * v / sqrt(v * v + v_c * v_c);
      F_total = F + F_stop + F_friction;
      b.fx = -F_total * ux;
      b.fy = -F_total * uy;
      a.fx = F_total * ux;
      a.fy = F_total * uy;
      a.tau = 0;
      b.tau = 0;
    end LinearActuator;

    model LinearSensor "a position transducer between two frames: their distance, no force"
      PF.Interfaces.Frame a;
      PF.Interfaces.Frame b;
      output Real position "distance less the zero length [m]";
      parameter Real L0 = 0 "distance at which it reads zero [m]";
      Real L "distance between the frames [m]";
    equation
      L = sqrt((b.x - a.x) ^ 2 + (b.y - a.y) ^ 2 + 1e-12);
      position = L - L0;
      a.fx = 0;
      a.fy = 0;
      a.tau = 0;
      b.fx = 0;
      b.fy = 0;
      b.tau = 0;
    end LinearSensor;

    model AngleSensor "an angle sensor between two frames: b's angle relative to a, no torque"
      PF.Interfaces.Frame a "the housing's";
      PF.Interfaces.Frame b "the shaft's";
      output Real angle "angle of b relative to a, less the offset [rad]";
      parameter Real offset = 0 "relative angle at which it reads zero [rad]";
    equation
      angle = b.phi - a.phi - offset;
      a.fx = 0;
      a.fy = 0;
      a.tau = 0;
      b.fx = 0;
      b.fy = 0;
      b.tau = 0;
    end AngleSensor;

    model InductionMotor "a cage induction motor fed at frequency f: quasi-steady torque against slip"

      // Leaves out: the electrical transients and the winding's temperature: the torque is quasi-steady in the slip.
      // Fed by a drive at constant V/f, the torque is Kloss's curve in the
      // slip speed, with the breakdown slip speed found from the rating
      // plate's rated point and its breakdown torque ratio; above the rated
      // frequency the field weakens and the torque with it as (f_n/f)^2.
      // Electrical power and current are estimates from the rating plate:
      // air-gap power plus stator copper and iron losses split half and
      // half from the rated efficiency (assumed); the current from a
      // magnetising part sin(phi_n) and a torque part cos(phi_n) of I_n.
      PF.Interfaces.Shaft shaft;
      input Real f "supply frequency [Hz]";
      parameter Real P_n = 7500 "rated power [W]";
      parameter Real U_n = 400 "rated voltage, line to line [V]";
      parameter Real I_n = 14.5 "rated current [A]";
      parameter Real f_n = 50 "rated frequency [Hz]";
      parameter Real n_n = 1460 "rated speed [rpm]";
      parameter Real cos_phi_n = 0.82 "rated power factor";
      parameter Real eta_n = 0.9 "rated efficiency";
      parameter Real T_b_ratio = 3 "breakdown torque over rated torque";
      parameter Real pole_pairs = 2 "pole pairs";
      parameter Real J = 0.03 "rotor inertia [kg.m2]";
      parameter Real w_n = n_n * 2 * 3.141592653589793 / 60 "rated speed [rad/s]";
      parameter Real T_n = P_n / w_n "rated torque [N.m]";
      parameter Real T_b = T_b_ratio * T_n "breakdown torque [N.m]";
      parameter Real slip_n = 2 * 3.141592653589793 * f_n / pole_pairs - w_n "rated slip speed [rad/s]";
      parameter Real slip_b = slip_n * (T_b_ratio + sqrt(T_b_ratio * T_b_ratio - 1)) "breakdown slip speed [rad/s]";
      parameter Real P_loss = P_n / eta_n - P_n - T_n * slip_n "rated stator copper and iron loss [W]";
      Real w(start = 0) "speed [rad/s]";
      Real n "speed [rpm]";
      Real w_s "synchronous speed [rad/s]";
      Real field "flux relative to rated, 1 up to f_n";
      Real T "electromagnetic torque [N.m]";
      Real P_mech "shaft power [W]";
      Real P_el "electrical power drawn, estimated [W]";
      Real I "line current, estimated [A]";
    equation
      w_s = 2 * 3.141592653589793 * f / pole_pairs;
      field = min(1, (f_n / max(abs(f), 1e-3)) ^ 2);
      T = field * 2 * T_b * (w_s - w) * slip_b / ((w_s - w) ^ 2 + slip_b * slip_b);
      J * der(w) = T + shaft.tau;
      shaft.w = w;
      n = w * 60 / (2 * 3.141592653589793);
      P_mech = -shaft.tau * w;
      P_el = T * w_s + 0.5 * P_loss * (T / T_n) ^ 2 + 0.5 * P_loss * min(abs(f) / f_n, 1);
      I = I_n * sqrt((1 - cos_phi_n ^ 2) * min(field, 1) + (cos_phi_n * T / T_n) ^ 2);
    end InductionMotor;

    model PumpShaft "a pump's shaft: its inertia, loaded by the torque its fluid side asks"
      PF.Interfaces.Shaft shaft;
      input Real tau "torque the pumping takes [N.m]";
      output Real w "speed [rad/s]";
      parameter Real J = 0.002 "inertia of the rotating group [kg.m2] (assumed)";
    equation
      J * der(w) = shaft.tau - tau;
      shaft.w = w;
    end PumpShaft;
  end Mechanical;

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

    model Load "a supply input of some electronics: the current it draws, as a resistance"
      PF.Interfaces.Pin p "+";
      PF.Interfaces.Pin n "-";
      parameter Real R = 24 "resistance [ohm]: 1 A at 24 V (assumed)";
      Real i "current p to n [A]";
    equation
      p.v - n.v = R * p.i;
      p.i + n.i = 0;
      i = p.i;
    end Load;

    model CommandInput "a differential voltage command input: its input resistance, and the variable it commands"
      // The commanded variable is linear in the voltage across the input:
      // lo at v_lo, hi at v_hi, unclamped, so whatever reads it clamps.
      PF.Interfaces.Pin p "command +";
      PF.Interfaces.Pin n "command -";
      output Real command "the commanded variable";
      parameter Real R_in = 100e3 "input resistance [ohm] (assumed)";
      parameter Real v_lo = -10 "voltage of lo [V]";
      parameter Real v_hi = 10 "voltage of hi [V]";
      parameter Real lo = -1 "commanded value at v_lo";
      parameter Real hi = 1 "commanded value at v_hi";
      Real v "voltage across the input [V]";
    equation
      v = p.v - n.v;
      p.v - n.v = R_in * p.i;
      p.i + n.i = 0;
      command = lo + (hi - lo) * (v - v_lo) / (v_hi - v_lo);
    end CommandInput;

    model ValveAmplifier "a proportional valve's on-board amplifier: a differential command input that commands only while it is supplied"
      // The command is linear in the voltage across D and E, as in
      // CommandInput, times how far the supply is up: none below v_off,
      // all from v_on, the data sheet's least supply voltage. A valve whose
      // supply is cut centres its spool: that is what an emergency stop
      // that switches the valves' 24 V relies on. The amplifier draws its
      // own current from the supply as a resistance; the coil current that
      // follows the spool is not in it.
      PF.Interfaces.Pin p "command +";
      PF.Interfaces.Pin n "command -";
      PF.Interfaces.Pin sup "+24 V supply";
      PF.Interfaces.Pin zero "0 V of the supply";
      output Real command "the commanded variable";
      parameter Real R_in = 100e3 "input resistance [ohm] (assumed)";
      parameter Real v_lo = -10 "voltage of lo [V]";
      parameter Real v_hi = 10 "voltage of hi [V]";
      parameter Real lo = -1 "commanded value at v_lo";
      parameter Real hi = 1 "commanded value at v_hi";
      parameter Real v_on = 19.4 "least supply voltage at which it commands fully [V]";
      parameter Real v_off = 17 "supply voltage below which it commands nothing [V] (assumed)";
      parameter Real R_supply = 48 "its own draw from the supply [ohm]: 0.5 A at 24 V (assumed)";
      Real v "voltage across the input [V]";
      Real v_supply "supply voltage [V]";
      Real supplied "0 unsupplied to 1 supplied";
    equation
      v = p.v - n.v;
      p.v - n.v = R_in * p.i;
      p.i + n.i = 0;
      v_supply = sup.v - zero.v;
      sup.v - zero.v = R_supply * sup.i;
      sup.i + zero.i = 0;
      supplied = min(max((v_supply - v_off) / (v_on - v_off), 0), 1);
      command = supplied * (lo + (hi - lo) * (v - v_lo) / (v_hi - v_lo));
    end ValveAmplifier;

    model CurrentOutputSensor "a 3-wire 4-20 mA sensor: supplied, it sources its signal current"
      // The signal current is what the process value asks for, 3.8 to
      // 20.5 mA, while the supply leaves it at least v_head across its
      // output stage; below that it falls with the headroom. The
      // electronics draw their own current from supply to 0 V.
      PF.Interfaces.Pin sup "+24 V supply";
      PF.Interfaces.Pin zero "0 V";
      PF.Interfaces.Pin sig "signal out, 4-20 mA sourcing";
      input Real pv "process value";
      parameter Real lo = 0 "process value at 4 mA";
      parameter Real hi = 1 "process value at 20 mA";
      parameter Real v_head = 3 "least voltage from supply to signal at which it regulates [V] (assumed)";
      parameter Real R_own = 1200 "its own consumption, supply to 0 V, as a resistance [ohm] (assumed)";
      Real i_set "current the process value asks for [A]";
      Real i_head "current the headroom allows [A]";
      Real i "signal current [A]";
    equation
      i_set = 0.004 + 0.016 * min(max((pv - lo) / (hi - lo), -0.0125), 1.03125);
      i_head = i_set * (sup.v - sig.v) / v_head;
      i = 0.5 * (i_set + i_head - sqrt((i_set - i_head) ^ 2 + 1e-10));
      sig.i = -i;
      sup.i = i + (sup.v - zero.v) / R_own;
      zero.i = -(sup.v - zero.v) / R_own;
    end CurrentOutputSensor;

    package Parts "channel circuits a device is made of, each against its reference pin"
      model AnalogOutput "a voltage output against its ground point: a source with output resistance and current limit"
        // The output is set within v_lo to v_hi and drives through R_out;
        // the current it can source or sink is limited to I_max, so a short
        // circuit pulls the output down instead of drawing any current. The
        // limit is a steep resistance beyond I_max, the voltage written as a
        // function of the current: written the other way, a clamped current,
        // an open output's initialisation found no slope and stopped.
        PF.Interfaces.Pin out;
        PF.Interfaces.Pin ret "the channel's ground point";
        PF.Interfaces.Pin ref "the device's internal 0 V";
        input Real set "set voltage [V]";
        output Real actual "read-back: the output against the reference [V]";
        parameter Real v_lo = -10 "lowest output [V]";
        parameter Real v_hi = 10 "highest output [V]";
        parameter Real R_out = 0.1 "output resistance [ohm] (assumed)";
        parameter Real I_max = 0.005 "current limit [A] (assumed)";
        parameter Real R_ret = 0.01 "ground point to the reference [ohm] (assumed)";
        parameter Real R_limit = 1e6 "slope of the current limit beyond I_max [ohm] (assumed)";
        Real i "current sourced at out [A]";
      equation
        out.v - ref.v = min(max(set, v_lo), v_hi) - R_out * i - R_limit * 0.5 * (i - I_max + sqrt((i - I_max) ^ 2 + 1e-12) - (-i - I_max + sqrt((i + I_max) ^ 2 + 1e-12)));
        out.i = -i;
        ret.v - ref.v = R_ret * ret.i;
        out.i + ret.i + ref.i = 0;
        actual = out.v - ref.v;
      end AnalogOutput;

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

    model EL4034 "beckhoff.EL4034: four -10 to +10 V outputs with a common ground"
      // Beckhoff's page states "a common ground potential" of the outputs,
      // a load above 5 kOhm, short-circuit proof, and the supply via the
      // 24 V power contacts (typ. 40 mA). That the ground is the 0 V power
      // contact is assumed (R_gnd), as is the current limit: the
      // documentation read states neither.
      PF.Interfaces.Pin out1;
      PF.Interfaces.Pin out2;
      PF.Interfaces.Pin out3;
      PF.Interfaces.Pin out4;
      PF.Interfaces.Pin gnd "the outputs' ground points";
      PF.Interfaces.Pin sup "the +24 V power contact";
      PF.Interfaces.Pin zero "the 0 V power contact";
      parameter Real I_max = 0.005 "current limit of an output [A] (assumed)";
      parameter Real R_gnd = 0.01 "ground points to the 0 V power contact [ohm] (assumed)";
      parameter Real R_supply = 600 "draw from the power contacts [ohm]: 40 mA at 24 V";
      input Real out1_set;
      input Real out2_set;
      input Real out3_set;
      input Real out4_set;
      output Real out1_actual;
      output Real out2_actual;
      output Real out3_actual;
      output Real out4_actual;
      PF.Electrical.Parts.AnalogOutput ao1(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao2(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao3(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao4(I_max = I_max);
      PF.Electrical.Load supply(R = R_supply);
      PF.Electrical.Wire bond(R = R_gnd);
    equation
      connect(ao1.out, out1);
      connect(ao2.out, out2);
      connect(ao3.out, out3);
      connect(ao4.out, out4);
      connect(ao1.ret, gnd);
      connect(ao2.ret, gnd);
      connect(ao3.ret, gnd);
      connect(ao4.ret, gnd);
      connect(ao1.ref, gnd);
      connect(ao2.ref, gnd);
      connect(ao3.ref, gnd);
      connect(ao4.ref, gnd);
      connect(gnd, bond.a);
      connect(bond.b, zero);
      connect(supply.p, sup);
      connect(supply.n, zero);
      ao1.set = out1_set;
      ao2.set = out2_set;
      ao3.set = out3_set;
      ao4.set = out4_set;
      out1_actual = ao1.actual;
      out2_actual = ao2.actual;
      out3_actual = ao3.actual;
      out4_actual = ao4.actual;
    end EL4034;

    model EL4134 "beckhoff.EL4134: four -10 to +10 V outputs powered from the E-bus, with a common ground"
      // el41xxen.pdf v4.9, section 2.8: outputs powered from the E-bus
      // (typ. 190 mA), no power contacts used, 500 V isolation from the
      // E-bus, the four GND points one node, load over 5 kOhm,
      // short-circuit proof. So unlike the EL4034 its ground is bonded to
      // nothing on the field side: an island of its own unless the wiring
      // bonds it. The current limit is assumed: the documentation read does
      // not state it.
      PF.Interfaces.Pin out1;
      PF.Interfaces.Pin out2;
      PF.Interfaces.Pin out3;
      PF.Interfaces.Pin out4;
      PF.Interfaces.Pin gnd "the outputs' GND points";
      parameter Real I_max = 0.01 "current limit of an output [A] (assumed)";
      input Real out1_set;
      input Real out2_set;
      input Real out3_set;
      input Real out4_set;
      output Real out1_actual;
      output Real out2_actual;
      output Real out3_actual;
      output Real out4_actual;
      PF.Electrical.Parts.AnalogOutput ao1(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao2(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao3(I_max = I_max);
      PF.Electrical.Parts.AnalogOutput ao4(I_max = I_max);
    equation
      connect(ao1.out, out1);
      connect(ao2.out, out2);
      connect(ao3.out, out3);
      connect(ao4.out, out4);
      connect(ao1.ret, gnd);
      connect(ao2.ret, gnd);
      connect(ao3.ret, gnd);
      connect(ao4.ret, gnd);
      connect(ao1.ref, gnd);
      connect(ao2.ref, gnd);
      connect(ao3.ref, gnd);
      connect(ao4.ref, gnd);
      ao1.set = out1_set;
      ao2.set = out2_set;
      ao3.set = out3_set;
      ao4.set = out4_set;
      out1_actual = ao1.actual;
      out2_actual = ao2.actual;
      out3_actual = ao3.actual;
      out4_actual = ao4.actual;
    end EL4134;
  end Devices;

  package Drives "variable frequency drives: what a drive does, and its control terminals"
    model Vfd "a drive's function: a reference and a run command to an output frequency, on a ramp"
      // Leaves out: current limit, slip compensation and the motor's flux: the output frequency follows the reference on a ramp.
      // In no physical network: its power output reaches the motor's `f` by
      // a trace over the wiring, not by a simulated circuit. The ramp is
      // the datasheet's acceleration and deceleration times from 0 to
      // f_max; within it the output follows its target in about 1/k. A
      // fault (set by hand) drops ready and ramps the output down; a real
      // drive would let the motor coast.
      input Real ref "speed reference, 0 to 1";
      input Real run "1 to run";
      input Real fault "1 in fault";
      output Real f "output frequency [Hz]";
      output Real ready "1 ready to run";
      parameter Real f_min = 0 "frequency at reference 0 [Hz]";
      parameter Real f_max = 50 "frequency at reference 1 [Hz]";
      parameter Real t_acc = 2 "acceleration time, 0 to f_max [s]";
      parameter Real t_dec = 2 "deceleration time, f_max to 0 [s]";
      parameter Real k = 20 "how fast the output follows its target within the ramp [1/s] (assumed)";
      Real f_target "frequency asked for [Hz]";
    equation
      ready = if fault > 0.5 then 0 else 1;
      f_target = if run > 0.5 and fault < 0.5 then f_min + (f_max - f_min) * min(max(ref, 0), 1) else 0;
      der(f) = max(min(k * (f_target - f), f_max / t_acc), -f_max / t_dec);
    end Vfd;

    model VfdTerminals "a drive's control terminals: analog reference in, run in, ready relay out"
      // Coupled to the drive's function by its outputs ref and run and its
      // input ready.
      PF.Interfaces.Pin ai "analog input +";
      PF.Interfaces.Pin agnd "analog input -, its ground";
      PF.Interfaces.Pin di "run input";
      PF.Interfaces.Pin dcom "digital inputs' common";
      PF.Interfaces.Pin ro_com "ready relay, common";
      PF.Interfaces.Pin ro_no "ready relay, normally open";
      input Real ready "1 closes the ready relay";
      output Real ref "speed reference, 0 to 1";
      output Real run "1 to run";
      parameter Real R_ai = 100e3 "analog input resistance [ohm] (assumed)";
      parameter Real v_ref = 10 "analog input voltage of reference 1 [V]";
      parameter Real R_di = 6000 "run input resistance [ohm] (assumed)";
      parameter Real threshold = 11 "run input threshold [V]";
      parameter Real R_on = 0.05 "relay contact closed [ohm] (assumed)";
      parameter Real G_off = 1e-9 "relay contact open [S]";
      Real v_ai "voltage on the analog input [V]";
      Real v_di "voltage on the run input [V]";
    equation
      v_ai = ai.v - agnd.v;
      ai.v - agnd.v = R_ai * ai.i;
      ai.i + agnd.i = 0;
      ref = min(max(v_ai / v_ref, 0), 1);
      v_di = di.v - dcom.v;
      di.v - dcom.v = R_di * di.i;
      di.i + dcom.i = 0;
      run = if v_di > threshold then 1 else 0;
      ro_com.i = (ro_com.v - ro_no.v) * (if ready > 0.5 then 1 / R_on else G_off);
      ro_com.i + ro_no.i = 0;
    end VfdTerminals;
  end Drives;
end PF;
