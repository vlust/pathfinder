"""The one tree of part types: std's root, the types under it, and the
generics a sheet places while a part is not chosen.

Every type of a part has a parent (`ComponentType(..., parent = ...)`)
and takes from it what a part of it states, each attribute declared once
with its shape and meaning, and the ports and drawing its instances
share. The root, `PART`, holds what Pathfinder reads from any part;
`SWITCHGEAR` under it, and `CONTACTOR` under that, add what their parts
state, and each introduces the word it is known by, `"contactor"`, which
a part record carries in `kind` and `kinds`. A rating is declared once,
in `@pf/ratings.star`'s `RATINGS`, and each type that has it includes it.

A type with no part number is a generic. Every type is placed by calling
it: `CONTACTOR("K1")` is a contactor not yet known to the pin, and
`Contactor3`, its three poles, coil and auxiliary contact marked as IEC
60947-4-1 marks them, is one whose sheet line a library's part under it
takes later. A library adds its parts as children of the type whose ports
they have, and its own generics or words under them where its parts state
what std's do not, `ComponentType(..., parent = CONTACTOR, kind =
"vacuum-contactor", ...)`; a word is unique across the libraries a
project loads.

A required attribute is one a part with a part number states, or names in
its datasheet's `unread` with why: `pf library check` lists each other one
as a gap. `pf library show <type>` shows a type, its attributes, settings,
ports and the types under it, and `pf library find <word or type>` the
parts under it.

A generic connector of any count is made by `connector(n, gender)` or
`Connector(...)`; a cable is a cable type of a library, generic ones too.

```python
load("@pf/generics.star", "Contactor3")
k1 = Contactor3("K1", l1 = q_l1, l2 = q_l2, l3 = q_l3, t1 = u, t2 = v, t3 = w, A1 = coil, A2 = zero)
```
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/specs.star", "Landing")
load("@pf/allocation.star", "allocation")
load("@pf/symbols.star", "EarthTerminalBlock", "TerminalBlock", "breaker", "contactor", "converter",
     "residual_current_device", "switch_disconnector", _connector_symbol = "connector",
     _DisconnectSymbol = "DisconnectTerminalBlock", _FuseSymbol = "Fuse", _MotorProtectionSymbol = "MotorProtectionSwitch",
     _PushButtonSymbol = "PushButton", _RelaySymbol = "Relay")
load("@pf/components.star", "Attribute", "ComponentType", "Datasheet", "Made", "Pair", "Part", "Pin", "Range", "Ratings", "Setting", "Shaft", "Solid", "Steps", "makes", "part_with")
load("@pf/ratings.star", "RATINGS")

def _a(ty, doc, required = False, allowed = None):
    return Attribute(ty, doc = doc, required = required, allowed = allowed)

def _ratings(*names, required = []):
    """The ratings `names` from `RATINGS`, those in `required` required."""
    return {name: RATINGS[name] | ({"required": True} if name in required else {}) for name in names}

_LENGTH = [mm, Pair(mm)]

def _pins(pairs):
    """Pins as `(parameter, marking, doc)` triples, in order."""
    return {parameter: Pin(marking, doc = doc) for parameter, marking, doc in pairs}

_BLOCK = [("p1", "1", "one side"), ("p2", "2", "the other side")]
_THREE_POLES = [("l1", "1", "pole 1, line"), ("t1", "2", "pole 1, load"), ("l2", "3", "pole 2, line"),
                ("t2", "4", "pole 2, load"), ("l3", "5", "pole 3, line"), ("t3", "6", "pole 3, load")]
_NEUTRAL = [("n_in", "7", "neutral, line"), ("n_out", "8", "neutral, load")]

"""Any part: who makes it, how it is ordered, its size as the datasheet
gives it, and where its values were read."""
PART = ComponentType("pf.Part", kind = "part", doc = "Any bought or made part: the root every kind is under.", attributes = {
    "manufacturer": _a(str, "who makes it"),
    "mpn": _a(str, "the manufacturer's part number, as it is ordered"),
    "designation": _a(str, "the maker's type designation, as printed on the part"),
    "series": _a(str, "the maker's product series"),
    "datasheet": _a(Datasheet, "where its values were read: a link, or Datasheet(...) with the day and what it leaves unread"),
    "doc": _a(str, "what the part is, where its record says it"),
    "width": _a(mm, "its width as the datasheet gives it: along a rail, across a front"),
    "height": _a(mm, "its height as the datasheet gives it: on the panel"),
    "depth": _a(mm, "its depth as the datasheet gives it: off the panel"),
    "weight": _a(str, "its weight as the datasheet gives it, with its unit"),
    "colour": _a(str, "its colour as the maker names it"),
    "material": _a(str, "what it is made of"),
    "standard": _a(str, "the standard it is made to"),
    "protection": _a(str, "its degree of protection, IP20, IP65"),
    "temperature": _a([Range(degC), str], "the temperatures it works over"),
    "solid": _a(Solid, "the maker's 3D model of it, as a layout draws it"),
    "made": _a(Made, "what it is made from and how, for a part made rather than bought"),
    "units": _a(int, "its height in rack units, for a part that stands on a 19-inch rack's posts"),
    "front": _a(_LENGTH, "the size of its front seen through a door or a wall: its diameter, or width and height"),
    "behind": _a(mm, "how deep it stands behind the door or wall it is mounted through"),
    "hole": _a(mm, "the hole it is mounted through, across"),
    "cutout": _a(Pair(mm), "the cut-out it is mounted in, width and height"),
    "installation_depth": _a([mm, Range(mm)], "the depth it needs behind its mounting face"),
    "pack": _a(int, "how many come in the pack it is ordered in"),
    "included_with": _a(str, "the part it comes with, so it is not ordered again"),
    "status": _a(str, "where the maker has it in its life: active, discontinued"),
    "replaces": _a(str, "the part it replaces"),
    "alternative": _a(str, "a part the maker offers in its place"),
})

# --- Terminal blocks -----------------------------------------------------------

"""A terminal block: a rail-mounted block that joins conductors at
clamps."""
TERMINAL_BLOCK = ComponentType("pf.TerminalBlock", parent = PART, kind = "terminal-block",
    doc = "A rail-mounted block that joins the conductors landed on its clamps.",
    attributes = _ratings("rated_current", "rated_voltage", "impulse_voltage") | {
        "gauge": _a([mm2, awg, Range(mm2), Range(awg)], "the conductor sizes its clamps take"),
    })

"""A terminal block that passes each conductor through to another."""
FEED_THROUGH_TERMINAL_BLOCK = ComponentType("pf.FeedThroughTerminalBlock", parent = TERMINAL_BLOCK, kind = "feed-through-terminal-block",
    doc = "A terminal block whose clamps on each level are one node: a conductor in, one out.",
    attributes = _ratings("rated_current", required = ["rated_current"]))

"""A terminal block that lands a protective conductor on its rail."""
PE_TERMINAL_BLOCK = ComponentType("pf.PETerminalBlock", parent = TERMINAL_BLOCK, kind = "pe-terminal-block",
    doc = "A protective earth terminal block: its foot joins its clamps to the rail.")

"""A terminal block that holds a fuse between its sides."""
FUSE_TERMINAL_BLOCK = ComponentType("pf.FuseTerminalBlock", parent = TERMINAL_BLOCK, kind = "fuse-terminal-block",
    doc = "A terminal block with a fuse holder between its two sides.",
    attributes = _ratings("rated_current", required = ["rated_current"]) | {"fuse": _a(str, "the fuse it holds, 5 x 20 mm")})

"""A terminal block whose sides a knife opens."""
DISCONNECT_TERMINAL_BLOCK = ComponentType("pf.DisconnectTerminalBlock", parent = TERMINAL_BLOCK, kind = "disconnect-terminal-block",
    doc = "A terminal block whose two sides a knife or a plug opens without a conductor being touched.",
    attributes = _ratings("rated_current", required = ["rated_current"]))

"""What a terminal block needs beside it: an end cover, a jumper."""
TERMINAL_ACCESSORY = ComponentType("pf.TerminalAccessory", parent = PART, kind = "terminal-accessory",
    doc = "A part a terminal block or a busbar needs beside it, with no connection of its own.",
    attributes = {"fits": _a([str, Range(mm)], "what it fits: the series or the parts it is for"),
                  "suitable_for": _a(str, "the parts it is made for, as the maker lists them")})

"""A cover that closes the open side of a terminal block or a busbar's end."""
END_COVER = ComponentType("pf.EndCover", parent = TERMINAL_ACCESSORY, kind = "end-cover",
    doc = "A cover that closes the open side of the last terminal block, or a busbar's end.",
    attributes = {"closes": _a(str, "what it closes"), "use": _a(str, "where it is used")})

"""A jumper or a plug-in bridge that joins neighbouring blocks."""
JUMPER = ComponentType("pf.Jumper", parent = TERMINAL_ACCESSORY, kind = "jumper",
    doc = "A jumper bar or a plug-in bridge that joins neighbouring terminal blocks.",
    attributes = _ratings("rated_current", "rated_voltage") | {
        "ways": _a(int, "how many blocks it joins"),
        "positions": _a([int, str], "the positions it joins"),
        "pitch": _a(mm, "the spacing of the blocks it joins"),
    })

"""A cover that guards a device's terminals."""
TERMINAL_COVER = ComponentType("pf.TerminalCover", parent = TERMINAL_ACCESSORY, kind = "terminal-cover",
    doc = "A cover that guards a device's terminals against touch.",
    attributes = {"count": _a(int, "how many come together")})

# --- Connectors -----------------------------------------------------------------

"""A connector: a part that mates with another to join conductors."""
CONNECTOR = ComponentType("pf.Connector", parent = PART, kind = "connector",
    doc = "A part that mates with another to join conductors, or the generic one a sheet writes.",
    attributes = _ratings("rated_current", "rated_voltage") | {
        "gender": _a(str, "male or female: pins or sockets"),
        "contacts": _a([int, str], "how many contacts it has, or how they are arranged"),
        "key": _a(str, "the coding that keeps it from mating with the wrong one"),
        "spec": _a([str, dict], "what it is when it has no part number: a generic connector's description"),
        "thread": _a(str, "the thread it is fixed by"),
        "torque": _a(Nm, "the torque it is tightened to"),
        "cable": _a(Range(mm), "the cable diameters it takes"),
        "length": _a(mm, "the length of its leads or cable"),
        "shield": _a([str, mm], "how it carries a cable's screen"),
        "mounting": _a(str, "how it is mounted"),
        "style": _a(str, "its style: straight plug, jam nut receptacle, panel mounting base, cable hood"),
        "shell_size": _a([int, str], "the shell size of a circular or heavy-duty connector"),
        "arrangement": _a(str, "its insert arrangement, as the standard or maker numbers it"),
        "finish": _a(str, "its shell's plating or finish"),
    })

"""A contact crimped onto a conductor and pushed into a connector."""
CONTACT = ComponentType("pf.Contact", parent = CONNECTOR, kind = "contact",
    doc = "A contact crimped onto a conductor's end and pushed into a connector's cavity.",
    attributes = {"size": _a(str, "the contact size its cavity takes"),
                  "gauge": _a([mm2, awg, Range(mm2), Range(awg)], "the conductor sizes it is crimped onto")})

"""A connector's housing that holds its inserts or contacts."""
CONNECTOR_HOUSING = ComponentType("pf.ConnectorHousing", parent = CONNECTOR, kind = "connector-housing",
    doc = "A connector's housing: what holds its inserts or contacts and mates or mounts.",
    attributes = {"cable_entry": _a(str, "where a cable enters it, and by what thread")})

"""A connector's insert that carries its contacts."""
CONTACT_INSERT = ComponentType("pf.ContactInsert", parent = CONNECTOR, kind = "contact-insert",
    doc = "A connector's insert: the part that carries its contacts inside a housing.")

"""A connector's backshell that holds and seals the cable."""
BACKSHELL = ComponentType("pf.Backshell", parent = CONNECTOR, kind = "backshell",
    doc = "A connector's backshell, which holds, seals or screens the cable behind it.")

"""A plug that seals a connector's empty cavity."""
SEALING_PLUG = ComponentType("pf.SealingPlug", parent = CONNECTOR, kind = "sealing-plug",
    doc = "A plug that seals a connector's cavity left without a contact.",
    attributes = {"contact_size": _a(str, "the contact size of the cavity it seals")})

"""A connector mounted in a panel or a wall, or one that passes through it."""
PANEL_CONNECTOR = ComponentType("pf.PanelConnector", parent = CONNECTOR, kind = "panel-connector",
    doc = "A connector mounted in a panel, a door or a wall, or a feedthrough with a socket on each side.",
    attributes = _ratings("insulation_voltage") | {
        "inside": _a(str, "what it is inside the wall"),
        "outside": _a(str, "what it is outside the wall"),
        "wall_min": _a(mm, "the thinnest wall it fits"),
        "wall_max": _a(mm, "the thickest wall it fits"),
        "flats": _a(mm, "the width across its flats"),
        "fixing": _a(Pair(mm), "its fixing holes' spacing"),
        "axis": _a(mm, "where its axis stands from its edge"),
        "category": _a(str, "the data category it carries: Cat.6A"),
        "shielded": _a(bool, "it carries a screen through"),
        "transmission": _a(str, "the transmission it carries"),
        "cycles": _a(int, "how many mating cycles it is rated for"),
        "ambient": _a(degC, "the ambient temperature it is rated at"),
        "cable_outlet": _a(mm, "where its cable leaves it"),
        "rated_current_ul": _a(A, "its rated current to UL"),
        "thermocouple": _a(str, "the thermocouple type it carries"),
        "pitch": _a([mm, Pair(mm)], "the spacing of its contacts: one, or across a row and between rows"),
    })

"""A header that a cable's connector or a board's mates with."""
PIN_HEADER = ComponentType("pf.PinHeader", parent = CONNECTOR, kind = "pin-header",
    doc = "A pin header or socket on a board, which a cable's or another board's connector mates with.",
    attributes = {
        "pitch": _a(mm, "the spacing of its pins"),
        "circuits": _a(int, "how many pins it has"),
        "mates": _a(str, "what mates with it"),
        "mount": _a(str, "how it is mounted: SMD or THT"),
        "orientation": _a(str, "which way it points: vertical or horizontal"),
    })

"""A plug for a power socket: a CEE plug."""
POWER_PLUG = ComponentType("pf.PowerPlug", parent = CONNECTOR, kind = "power-plug",
    doc = "A plug for a mains or power socket: a CEE plug.",
    attributes = {"poles": _a([int, str], "its poles"), "diameter": _a(mm, "its body's diameter")})

"""A socket outlet: a service socket in a cabinet."""
SOCKET_OUTLET = ComponentType("pf.SocketOutlet", parent = CONNECTOR, kind = "socket-outlet",
    doc = "A socket outlet, on a rail or in a wall: a cabinet's service socket.",
    attributes = {"poles": _a([int, str], "its poles"), "outlets": _a(int, "how many sockets it has"),
                  "modules": _a(str, "the modules it is wide"), "socket": _a(str, "the socket system: Schuko"),
                  "shutter": _a(bool, "its contacts are shuttered"),
                  "fixing": _a(Pair(mm), "the centres of its fixing holes, across and down")})

# --- Protection and switching ---------------------------------------------------

"""Protection and switching: breakers, fuses, contactors, relays."""
SWITCHGEAR = ComponentType("pf.Switchgear", parent = PART, kind = "switchgear",
    doc = "A device that protects a circuit or switches it: a breaker, a fuse, a contactor, a relay.",
    attributes = _ratings("rated_voltage", "insulation_voltage", "impulse_voltage") | {
        "poles": _a([int, str], "its poles: 3, or as the maker writes them, 3+N"),
        "contacts": _a(str, "its contacts as the maker writes them: 3 NO, 1 NO + 1 NC"),
    })

"""A circuit breaker: it breaks an overcurrent and a short circuit."""
CIRCUIT_BREAKER = ComponentType("pf.CircuitBreaker", parent = SWITCHGEAR, kind = "circuit-breaker",
    doc = "A breaker that trips on an overcurrent and a short circuit, and is switched on again.",
    attributes = _ratings("rated_current", "icn", "icu", "icw") | {
        "curve": _a(str, "its tripping characteristic: B, C, D"),
    })

"""A motor protection switch: a breaker with an overload set to a motor."""
MOTOR_PROTECTION_SWITCH = ComponentType("pf.MotorProtectionSwitch", parent = CIRCUIT_BREAKER, kind = "motor-protection-switch",
    doc = "A breaker with an adjustable thermal overload set to its motor, and a magnetic release.",
    attributes = _ratings("setting", "trip_class", "short_circuit_release", "utilisation", required = ["setting"]))

"""An electronic circuit breaker: channels that trip on their set current."""
ELECTRONIC_CIRCUIT_BREAKER = ComponentType("pf.ElectronicCircuitBreaker", parent = CIRCUIT_BREAKER, kind = "electronic-circuit-breaker",
    doc = "An electronic breaker for a DC supply: channels that each trip at the current they are set to.",
    attributes = _ratings("settings", "input", required = ["settings"]) | {
        "channels": _a(int, "how many outputs it protects"),
    })

"""A residual current device: it trips on a current to earth."""
RESIDUAL_CURRENT_DEVICE = ComponentType("pf.ResidualCurrentDevice", parent = SWITCHGEAR, kind = "residual-current-device",
    doc = "A device that trips when a circuit's current leaks to earth.",
    attributes = _ratings("rated_current", "residual_current", required = ["residual_current"]) | {
        "rcd_type": _a(str, "what residual current it detects: A, F, B"),
    })

"""A fuse: a cartridge or a board fuse that melts on an overcurrent."""
FUSE = ComponentType("pf.Fuse", parent = SWITCHGEAR, kind = "fuse",
    doc = "A fuse link that melts on an overcurrent: a cartridge in a holder or a fuse on a board.",
    attributes = _ratings("rated_current", "breaking_capacity", required = ["rated_current"]) | {
        "characteristic": _a(str, "how fast it melts: F, T, gG"),
        "size": _a(str, "its body's size: 5 x 20 mm"),
        "body": _a(str, "what its body is: glass, ceramic"),
        "marking": _a(str, "what is printed on it"),
        "melting_i2t": _a([A2s, str], "its melting integral"),
        "resistance": _a(ohm, "its cold resistance"),
        "package": _a(str, "a board fuse's package"),
    })

"""A surge protective device: it diverts an overvoltage to earth."""
SURGE_PROTECTIVE_DEVICE = ComponentType("pf.SurgeProtectiveDevice", parent = SWITCHGEAR, kind = "surge-protective-device",
    doc = "A device that diverts a surge on a line to earth.",
    attributes = {
        "spd_type": _a(str, "its type to IEC 61643-11: 1, 2, 3"),
        "uc": _a(V, "its maximum continuous operating voltage, Uc"),
        "up": _a(V, "its voltage protection level, Up"),
        "imax": _a(A, "its maximum discharge current, Imax"),
        "inominal": _a(A, "its nominal discharge current, In"),
        "network": _a(str, "the network it is for: TN-S, TT"),
        "remote_signal": _a(str, "its remote signalling contact"),
        "backup": _a(str, "the protection it needs before it"),
    })

"""A switch disconnector: it switches a load and isolates it."""
SWITCH_DISCONNECTOR = ComponentType("pf.SwitchDisconnector", parent = SWITCHGEAR, kind = "switch-disconnector",
    doc = "A switch that switches a circuit under load and isolates it when open.",
    attributes = _ratings("rated_current", "thermal_current", "utilisation", "icw", "conditional_short_circuit",
                          required = ["utilisation"]) | {
        "operation": _a(str, "how it is operated: by a handle, through the door"),
        "shaft": _a(Shaft, "where a shaft turns it through its enclosure's door"),
    })

"""A contactor: a switch its coil closes."""
CONTACTOR = ComponentType("pf.Contactor", parent = SWITCHGEAR, kind = "contactor",
    doc = "A switch for a load that its coil holds closed.",
    attributes = _ratings("rated_current", "thermal_current", "utilisation", "coil", "coil_pull_in", "coil_holding",
                          required = ["utilisation", "coil"]))

"""A solid-state contactor: it switches a load with semiconductors."""
SOLID_STATE_CONTACTOR = ComponentType("pf.SolidStateContactor", parent = SWITCHGEAR, kind = "solid-state-contactor",
    doc = "A contactor that switches its load with semiconductors, driven by a control input.",
    attributes = _ratings("rated_current", "utilisation", "control", required = ["utilisation", "control"]) | {
        "switching": _a(str, "when it switches: at zero crossing, at once"),
        "leakage": _a(A, "the current it leaks when off"),
        "minimum_current": _a(A, "the least load current it switches"),
        "i2t": _a(str, "its semiconductors' I²t"),
    })

"""A relay: contacts a coil switches."""
RELAY = ComponentType("pf.Relay", parent = SWITCHGEAR, kind = "relay",
    doc = "Contacts a coil or an input switches: an interface relay, a relay module.",
    attributes = _ratings("coil", "contact_rating", "utilisation", "supply"))

"""A safety relay: it monitors a safety function and opens its outputs."""
SAFETY_RELAY = ComponentType("pf.SafetyRelay", parent = RELAY, kind = "safety-relay",
    doc = "A relay that monitors a safety function, an emergency stop or a door, and opens its outputs.",
    attributes = {"safety": _a(str, "the safety level it reaches: PL e, SIL 3"),
                  "performance": _a(str, "its performance level as the maker states it"),
                  "outputs": _a(str, "its safety outputs")})

"""A monitoring relay: it switches when what it measures crosses a limit."""
MONITORING_RELAY = ComponentType("pf.MonitoringRelay", parent = RELAY, kind = "monitoring-relay",
    doc = "A relay that switches when what it measures crosses a limit: a phase, a level, a temperature.",
    attributes = {
        "measuring": _a(str, "what it measures"),
        "monitors": _a(str, "what faults it monitors for"),
        "threshold": _a(Ratings, "where it switches"),
        "electrode_voltage": _a(Ratings, "a level relay's electrode voltage"),
        "sensitivity": _a(Range(ohm), "a level relay's sensitivity"),
        "isolation": _a(str, "how its input is isolated"),
        "alarm_relay": _a(Ratings, "its alarm relay's rating"),
        "alarm_relay_fuse": _a(str, "the fuse its alarm relay needs"),
        "prealarm_relay": _a(Ratings, "its pre-alarm relay's rating"),
        "max_upstream_fuse": _a(A, "the largest fuse before it"),
    })

"""An auxiliary contact a contactor or a breaker carries."""
AUXILIARY_CONTACT = ComponentType("pf.AuxiliaryContact", parent = SWITCHGEAR, kind = "auxiliary-contact",
    doc = "A contact block fitted to a contactor, a breaker or a switch, that signals its state.",
    attributes = _ratings("utilisation", "thermal_current") | {
        "fits": _a(str, "the devices it fits"),
        "mounting": _a(str, "where on the device it is fitted"),
        "operation": _a(str, "when it switches: with the main contacts, early, late"),
    })

# --- Control and signalling -----------------------------------------------------

"""A control or signalling device on a door: a button, a light, a tower."""
CONTROL_DEVICE = ComponentType("pf.ControlDevice", parent = PART, kind = "control-device",
    doc = "A device an operator works or watches, on a door or a panel: a button, a switch, a light.",
    attributes = _ratings("utilisation", "thermal_current", "insulation_voltage", "supply") | {
        "contacts": _a(str, "its contacts as the maker writes them: 1 NO"),
        "actuator": _a(str, "its actuator: flush, mushroom"),
        "legend": _a(str, "what its legend reads"),
        "light": _a(str, "its light, where it has one"),
    })

"""A push button."""
PUSH_BUTTON = ComponentType("pf.PushButton", parent = CONTROL_DEVICE, kind = "push-button",
    doc = "A button that switches its contacts while it is pressed, or until pressed again; lit or not.",
    attributes = {"lamp": _a(str, "the lamp that lights it")})

"""An emergency stop."""
EMERGENCY_STOP = ComponentType("pf.EmergencyStop", parent = CONTROL_DEVICE, kind = "emergency-stop",
    doc = "An emergency stop button that latches when pressed.",
    attributes = {"release": _a(str, "how it is released: turn, pull, key")})

"""A selector switch, by hand or by key."""
SELECTOR_SWITCH = ComponentType("pf.SelectorSwitch", parent = CONTROL_DEVICE, kind = "selector-switch",
    doc = "A switch turned between positions, by hand or by key.",
    attributes = {"positions": _a([int, str], "its positions"), "key": _a(str, "the key that turns it")})

"""An indicator light."""
INDICATOR_LIGHT = ComponentType("pf.IndicatorLight", parent = CONTROL_DEVICE, kind = "indicator-light",
    doc = "A light that shows a state.")

"""A contact element fitted behind a control device."""
CONTACT_ELEMENT = ComponentType("pf.ContactElement", parent = CONTROL_DEVICE, kind = "contact-element",
    doc = "A contact element clipped behind a button or a switch.")

"""A lamp element fitted behind a control device."""
LAMP_ELEMENT = ComponentType("pf.LampElement", parent = CONTROL_DEVICE, kind = "lamp-element",
    doc = "An LED element clipped behind a light or a lit button.")

"""A legend plate or disk."""
LEGEND_PLATE = ComponentType("pf.LegendPlate", parent = CONTROL_DEVICE, kind = "legend-plate",
    doc = "A legend plate or disk that says what a device does.")

"""An adapter a control device's elements are clipped to."""
MOUNTING_ADAPTER = ComponentType("pf.MountingAdapter", parent = CONTROL_DEVICE, kind = "mounting-adapter",
    doc = "An adapter that holds a control device on its door and carries its elements.",
    attributes = {"places": _a(int, "how many elements it takes")})

"""A signal tower."""
SIGNAL_TOWER = ComponentType("pf.SignalTower", parent = CONTROL_DEVICE, kind = "signal-tower",
    doc = "A signal tower: lights and a sounder stacked on a base.",
    attributes = {"elements": _a(str, "its elements"), "thread": _a(str, "the thread it stands on"),
                  "diameter": _a(mm, "its diameter")})

"""An element of a signal tower: a light or a sounder."""
SIGNAL_TOWER_ELEMENT = ComponentType("pf.SignalTowerElement", parent = CONTROL_DEVICE, kind = "signal-tower-element",
    doc = "One element of a signal tower: a light or a sounder.",
    attributes = {"sound": _a(str, "its sound"), "role": _a(str, "what it is in the tower")})

"""A signal tower's base."""
SIGNAL_TOWER_BASE = ComponentType("pf.SignalTowerBase", parent = CONTROL_DEVICE, kind = "signal-tower-base",
    doc = "The base a signal tower stands on, and its tube.",
    attributes = {"tube": _a(str, "its tube"), "pinout": _a(str, "how its connector is wired"),
                  "diameter": _a(mm, "its diameter")})

# --- Power -----------------------------------------------------------------------

"""A power part: a supply, a transformer, a battery, a drive."""
POWER = ComponentType("pf.Power", parent = PART, kind = "power",
    doc = "A part that supplies or converts power: a supply, a transformer, a battery, a drive.",
    attributes = _ratings("input", "output", "contact_rating"))

"""A power supply."""
POWER_SUPPLY = ComponentType("pf.PowerSupply", parent = POWER, kind = "power-supply",
    doc = "A supply that makes a DC voltage from the line.",
    attributes = _ratings("output", required = ["output"]) | {
        "backup_fuse": _a(str, "the fuse it needs before it"),
        "input_protection": _a(Ratings, "the protection its input needs"),
    })

"""A redundancy module."""
REDUNDANCY_MODULE = ComponentType("pf.RedundancyModule", parent = POWER, kind = "redundancy-module",
    doc = "A module that joins two supplies so either keeps the load fed.")

"""A transformer."""
TRANSFORMER = ComponentType("pf.Transformer", parent = POWER, kind = "transformer",
    doc = "A transformer: a control transformer's secondary for a cabinet's control circuit.",
    attributes = _ratings("input", "output", required = ["input", "output"]) | {
        "apparent_power": _a(VA, "its rated apparent power"),
        "core": _a(str, "its core"),
        "output_fuse": _a(Ratings, "the fuse its secondary needs"),
    })

"""A battery."""
BATTERY = ComponentType("pf.Battery", parent = POWER, kind = "battery",
    doc = "A battery.",
    attributes = {"capacity": _a(str, "its capacity"), "chemistry": _a(str, "its chemistry"),
                  "voltage": _a([V, str], "its nominal voltage"), "terminals": _a(str, "its terminals")})

"""A battery charger."""
BATTERY_CHARGER = ComponentType("pf.BatteryCharger", parent = POWER, kind = "battery-charger",
    doc = "A charger that keeps a battery charged.")

"""A drive: a frequency converter."""
DRIVE = ComponentType("pf.Drive", parent = POWER, kind = "drive",
    doc = "A drive that feeds a motor: a frequency converter.",
    attributes = _ratings("input", "output", required = ["input", "output"]) | {
        "frame": _a(str, "its frame size"),
        "losses": _a(W, "its losses"),
        "sto": _a(str, "its safe torque off"),
        "line_protection": _a(list, "the protection its line needs"),
    })

# --- Automation ------------------------------------------------------------------

"""Automation: a controller, a bus's coupler and its I/O, a switch."""
AUTOMATION = ComponentType("pf.Automation", parent = PART, kind = "automation",
    doc = "A part of a control system: a controller, a bus coupler and its I/O, a network switch.",
    attributes = _ratings("supply") | {
        "ebus_current": _a(A, "the current it draws from a bus, or feeds it"),
        "ebus_power": _a(W, "the power it feeds a bus"),
        "housing": _a(str, "its housing"),
    })

"""A bus coupler."""
BUS_COUPLER = ComponentType("pf.BusCoupler", parent = AUTOMATION, kind = "bus-coupler",
    doc = "A coupler that joins a block of I/O to a fieldbus.")

"""An I/O module: a bus terminal, a box, a card."""
IO_MODULE = ComponentType("pf.IOModule", parent = AUTOMATION, kind = "io-module",
    doc = "A module that reads or drives signals for a controller: a bus terminal, an I/O box, a card.",
    attributes = {
        "signal": _a(str, "what it reads or drives: digital, analog, rtd, thermocouple, bridge, counter, pwm, serial",
                     required = True),
        "direction": _a(str, "input or output", allowed = ["input", "output", "input/output"], required = True),
        "channels": _a(int, "how many channels it has", required = True),
        "logic": _a(str, "a safety module's logic"),
        "output_current": _a(str, "what each output drives"),
    })

"""A system terminal: a bus's power feed, a potential distribution, an end."""
SYSTEM_TERMINAL = ComponentType("pf.SystemTerminal", parent = AUTOMATION, kind = "system-terminal",
    doc = "A bus terminal that carries no I/O: a power feed, a potential distribution, an end cap, an extension.")

"""A controller: a PLC, an embedded PC, a panel PC."""
CONTROLLER = ComponentType("pf.Controller", parent = AUTOMATION, kind = "controller",
    doc = "A controller that runs a program: a PLC, an embedded PC, a panel PC.",
    attributes = {
        "processor": _a(str, "its processor"),
        "memory": _a(str, "its memory"),
        "operating_system": _a(str, "its operating system"),
        "ethernet": _a(str, "its Ethernet ports"),
        "io": _a(str, "its own I/O"),
        "display": _a(str, "its display"),
        "wall": _a(str, "the wall it is mounted in"),
    })

"""A network switch."""
NETWORK_SWITCH = ComponentType("pf.NetworkSwitch", parent = AUTOMATION, kind = "network-switch",
    doc = "A switch that joins Ethernet links.",
    attributes = {"port_count": _a(str, "its ports, as the maker counts them"), "managed": _a(str, "whether and how it is managed")})

"""An interface: a bus adapter, an isolator."""
INTERFACE = ComponentType("pf.Interface", parent = AUTOMATION, kind = "interface",
    doc = "An interface between a computer and a bus or a line: a USB to CAN adapter, an isolator.",
    attributes = {"connector": _a(str, "its connectors")})

# --- Sensors and instruments -----------------------------------------------------

"""A sensor or an instrument."""
INSTRUMENT = ComponentType("pf.Instrument", parent = PART, kind = "instrument",
    doc = "A part that measures: a sensor, a transmitter, a shunt, a test instrument.",
    attributes = _ratings("supply") | {"connector": _a(str, "its connector")})

"""A sensor or a transmitter."""
SENSOR = ComponentType("pf.Sensor", parent = INSTRUMENT, kind = "sensor",
    doc = "A sensor or a transmitter on a plant: a pressure transmitter, an RTD probe, a flow sensor.",
    attributes = {
        "measures": _a(str, "what it measures: pressure, temperature, flow", required = True),
        "element": _a(str, "its sensing element: Pt100"),
        "electronics": _a(str, "its electronics"),
        "variant": _a(str, "the variant ordered"),
        "ordered": _a(str, "how it is ordered"),
    })

"""A limit switch."""
LIMIT_SWITCH = ComponentType("pf.LimitSwitch", parent = INSTRUMENT, kind = "limit-switch",
    doc = "A switch a moving part works at a position.",
    attributes = _ratings("utilisation") | {"contacts": _a(str, "its contacts")})

"""A current shunt."""
SHUNT = ComponentType("pf.Shunt", parent = INSTRUMENT, kind = "shunt",
    doc = "A shunt whose voltage measures a current.",
    attributes = _ratings("rated_current") | {
        "resistance": _a(ohm, "its resistance"),
        "tolerance": _a(percent, "its resistance's tolerance"),
        "output": _a(V, "its voltage at its rated current"),
        "power": _a(Ratings, "the power it dissipates"),
    })

"""A thermostat."""
THERMOSTAT = ComponentType("pf.Thermostat", parent = INSTRUMENT, kind = "thermostat",
    doc = "A thermostat that switches its contact at a set temperature: an enclosure's heater or fan.",
    attributes = _ratings("utilisation", "contact_rating", "rated_voltage") | {
        "contacts": _a(str, "its contacts"),
        "setting": _a(str, "the temperatures it is set between"),
        "differential": _a(str, "its switching difference"),
        "switching_difference": _a(str, "its switching difference, as the maker writes it"),
        "alarm_relay": _a(Ratings, "what its alarm relay's contact switches"),
        "alarm_relay_fuse": _a(str, "the fuse in its alarm relay's pole"),
        "prealarm_relay": _a(Ratings, "what its pre-alarm relay's contact switches"),
        "max_upstream_fuse": _a(A, "the largest fuse it may stand behind"),
    })

"""A test instrument and its accessories."""
TEST_INSTRUMENT = ComponentType("pf.TestInstrument", parent = INSTRUMENT, kind = "test-instrument",
    doc = "A test instrument, an oscilloscope, or an accessory of one, an attenuator.",
    attributes = {"bandwidth": _a(str, "its bandwidth"), "channels": _a(int, "its channels"),
                  "ratio": _a(str, "an attenuator's ratio")})

# --- Fluid parts -----------------------------------------------------------------

"""A fluid part: a valve, a tube, a fitting."""
FLUID_PART = ComponentType("pf.FluidPart", parent = PART, kind = "fluid-part",
    doc = "A part of a fluid system: a valve, a tube, a fitting.",
    attributes = {"medium": _a(str, "the medium it is for"), "connection": _a(str, "its process connection"),
                  "pressure_rating": _a(str, "the pressure it is rated for, as the maker writes it"),
                  "pn": _a(bar, "its nominal pressure, PN"), "dn": _a(DN, "its nominal size, DN")})

"""A valve."""
VALVE = ComponentType("pf.Valve", parent = FLUID_PART, kind = "valve",
    doc = "A valve, by hand or actuated.",
    attributes = {"normally": _a(str, "where it rests: open or closed"), "model": _a(str, "its model"),
                  "option": _a(str, "the option ordered"), "ordered": _a(str, "how it is ordered"),
                  "system_pressure": _a(str, "the system pressure it works at")})

"""A solenoid valve."""
SOLENOID_VALVE = ComponentType("pf.SolenoidValve", parent = VALVE, kind = "solenoid-valve",
    doc = "A valve its coil opens or closes.",
    attributes = _ratings("coil", "coil_pull_in") | {"connector": _a(str, "its coil's connector")})

"""A tube."""
TUBE = ComponentType("pf.Tube", parent = FLUID_PART, kind = "tube",
    doc = "A tube, bought by length.")

"""A vessel: a tank."""
VESSEL = ComponentType("pf.Vessel", parent = FLUID_PART, kind = "vessel",
    doc = "A vessel that holds a volume: a tank.",
    attributes = {"volume_l": _a(int, "its volume, in litres")})

"""A fitting: a tee."""
FITTING = ComponentType("pf.Fitting", parent = FLUID_PART, kind = "fitting",
    doc = "A fitting that joins tubes: a tee.")

# --- Enclosures ------------------------------------------------------------------

"""An enclosure: a cabinet, a box."""
ENCLOSURE = ComponentType("pf.Enclosure", parent = PART, kind = "enclosure",
    doc = "An enclosure: a cabinet, a junction box, a rack.",
    attributes = {
        "door": _a(str, "its door"),
        "door_thickness": _a(mm, "how thick its door is"),
        "wall_thickness": _a(mm, "how thick its walls are"),
        "cover_height": _a(mm, "how high its cover is"),
        "overall_depth": _a(mm, "its depth with its door and its fittings"),
        "gasket": _a(str, "its gasket"),
        "locks": _a(str, "its locks"),
        "impact": _a(str, "its impact protection, IK"),
        "nema": _a(str, "its NEMA type"),
        "mounting_depth": _a(mm, "a rack's depth between its front and rear posts"),
        "mounting_panel": _a(dict, "the mounting plate it takes, a part record"),
        "gland_plates": _a(list, "the gland plates it takes, part records"),
    })

"""A part an enclosure takes: a plate, a gland, a handle."""
ENCLOSURE_ACCESSORY = ComponentType("pf.EnclosureAccessory", parent = PART, kind = "enclosure-accessory",
    doc = "A part an enclosure takes or that goes through its walls: a plate, a gland, a handle, a fan.",
    attributes = {"fits": _a([str, Range(mm)], "what it fits")})

"""A mounting plate."""
MOUNTING_PLATE = ComponentType("pf.MountingPlate", parent = ENCLOSURE_ACCESSORY, kind = "mounting-plate",
    doc = "The plate an enclosure's parts are mounted on.",
    attributes = {"thickness": _a(mm, "how thick it is"), "holes": _a(str, "its holes"),
                  "fixing": _a(Pair(mm), "its fixing holes' spacing")})

"""A gland plate."""
GLAND_PLATE = ComponentType("pf.GlandPlate", parent = ENCLOSURE_ACCESSORY, kind = "gland-plate",
    doc = "A plate in an enclosure's wall that its cable glands go through.",
    attributes = {"thickness": _a(mm, "how thick it is"), "size": _a(str, "its size")})

"""A cable gland."""
CABLE_GLAND = ComponentType("pf.CableGland", parent = ENCLOSURE_ACCESSORY, kind = "cable-gland",
    doc = "A gland that seals and holds a cable where it enters an enclosure.",
    attributes = {
        "thread": _a(str, "its thread: M20 x 1.5"),
        "thread_length": _a(mm, "how long its thread is"),
        "cable": _a(Range(mm), "the cable diameters it seals"),
        "screen": _a([str, Range(mm)], "how it takes a cable's screen"),
        "emc": _a([bool, str], "it contacts a cable's screen"),
        "shield": _a([str, mm], "how it carries a cable's screen"),
        "length": _a(mm, "its length"),
        "across_corners": _a(mm, "its nut's width across corners"),
        "wrench": _a(mm, "the wrench it takes"),
        "torque": _a(Nm, "the torque it is tightened to"),
    })

"""A door handle."""
DOOR_HANDLE = ComponentType("pf.DoorHandle", parent = ENCLOSURE_ACCESSORY, kind = "door-handle",
    doc = "A handle on an enclosure's door that turns a switch through it by a shaft.",
    attributes = {
        "shaft": _a(Shaft, "where the shaft enters it, and how much of one it takes"),
        "shafts": _a(list, "the shafts it is sold with, part records"),
        "interlock": _a(str, "how it locks the door"),
        "padlocks": _a(int, "how many padlocks it takes"),
        "hinge_distance": _a(mm, "how far it stands from the hinge"),
        "instruction": _a(str, "its fitting instruction"),
        "use": _a(str, "what it is used for"),
    })

"""A shaft between a door handle and its switch."""
HANDLE_SHAFT = ComponentType("pf.HandleShaft", parent = ENCLOSURE_ACCESSORY, kind = "handle-shaft",
    doc = "The shaft between a door handle and the switch it turns, bought by length.",
    attributes = {"length": _a(mm, "its length"), "size": _a(mm, "its section, across"),
                  "end": _a(str, "its ends"), "instruction": _a(str, "its fitting instruction")})

"""A filter fan, an outlet filter: an enclosure's climate."""
CLIMATE_CONTROL = ComponentType("pf.ClimateControl", parent = ENCLOSURE_ACCESSORY, kind = "climate-control",
    doc = "A part that keeps an enclosure's air: a filter fan, an outlet filter.",
    attributes = _ratings("supply") | {"airflow": _a(str, "the air it moves"),
                                       "pre_fuse": _a(A, "the fuse it needs before it")})

"""A panel that stands on a rack's posts: a rail panel, a shelf."""
RACK_PANEL = ComponentType("pf.RackPanel", parent = ENCLOSURE_ACCESSORY, kind = "rack-panel",
    doc = "A panel that stands on a 19-inch rack's posts: a rail panel, a shelf.",
    attributes = {"rails": _a(Steps(mm), "where its rails stand, from its bottom"),
                  "setback": _a(mm, "how far it stands back from the posts"),
                  "static_load": _a(str, "the load it bears"),
                  "usable_width": _a(mm, "the width it holds between the posts")})

# --- Mounting ---------------------------------------------------------------------

"""Mounting hardware: a rail, a duct, a bracket, a busbar."""
MOUNTING = ComponentType("pf.Mounting", parent = PART, kind = "mounting",
    doc = "Mounting hardware: a rail, a wiring duct, a bracket, a busbar, a bolt.")

"""A mounting rail."""
DIN_RAIL = ComponentType("pf.DinRail", parent = MOUNTING, kind = "din-rail",
    doc = "A mounting rail parts snap onto, bought by length.",
    attributes = {"profile": _a(str, "its profile: TS 35 x 7.5"), "stock_length": _a(mm, "the length it is sold in")})

"""A wiring duct."""
WIRING_DUCT = ComponentType("pf.WiringDuct", parent = MOUNTING, kind = "wiring-duct",
    doc = "A slotted duct conductors run in between rails, bought by length.",
    attributes = {"cover": _a(bool, "it comes with its cover"), "cut_to_length": _a(bool, "it is cut to length")})

"""An end bracket."""
END_BRACKET = ComponentType("pf.EndBracket", parent = MOUNTING, kind = "end-bracket",
    doc = "A bracket clamped on a rail that holds the blocks beside it.")

"""A bracket, a stand, a clip."""
BRACKET = ComponentType("pf.Bracket", parent = MOUNTING, kind = "bracket",
    doc = "A bracket, a stand, a clip or a frame that holds a part.")

"""A busbar."""
BUSBAR = ComponentType("pf.Busbar", parent = MOUNTING, kind = "busbar",
    doc = "A busbar that feeds a row of devices.",
    attributes = _ratings("rated_current") | {
        "cross_section": _a(mm2, "its conductors' cross-section"),
        "phases": _a(int, "its phases"),
        "pin_count": _a(int, "how many pins it has"),
        "pitch": _a(mm, "its pins' spacing"),
        "devices": _a(str, "the devices it feeds"),
        "length": _a(mm, "its length"),
        "suitable_for": _a(str, "the devices it is for"),
        "use": _a(str, "what it is for, as its maker says"),
    })

"""A bolt, a stud."""
FASTENER = ComponentType("pf.Fastener", parent = MOUNTING, kind = "fastener",
    doc = "A bolt, a stud or a nut.",
    attributes = {"thread": _a(str, "its thread")})

# --- Wiring -----------------------------------------------------------------------

"""Wiring: a conductor, a cable, what finishes and marks them."""
WIRING = ComponentType("pf.Wiring", parent = PART, kind = "wiring",
    doc = "What a connection is built of and finished with: a conductor, a cable, a ferrule, a marker.",
    attributes = {"gauge": _a([mm2, awg, Range(mm2), Range(awg)], "the conductor size, or the sizes it takes")})

"""A conductor, bought by length."""
CONDUCTOR = ComponentType("pf.Conductor", parent = WIRING, kind = "conductor",
    doc = "A single conductor, bought by length.",
    attributes = {"spec": _a([str, dict], "what it is when it has no part number"),
                  "insulation": _a(mm, "its insulation's outside diameter"),
                  "stranding": _a(str, "solid, stranded or fine"),
                  "strands": _a(str, "its strands, as its standard writes them: 19/34"),
                  "connection": _a(str, "what each end is fixed with: M8 – M8")})

"""A cable: several conductors in one jacket."""
CABLE = ComponentType("pf.Cable", parent = WIRING, kind = "cable",
    doc = "A cable: conductors in one jacket, bought by length or made with its ends.",
    attributes = {
        "type": _a(str, "its type's name"),
        "spec": _a([str, dict], "its conductors, pairs, screens and jacket"),
        "diameter": _a(mm, "its outside diameter, which a harness section and a gland are sized by"),
        "outer_diameter": _a(Range(mm), "its outside diameter as a range"),
        "diameter_tolerance": _a(str, "its diameter's tolerance"),
        "moulded": _a(bool, "it is bought made, with a moulded connector"),
        "length": _a(mm, "the length it is bought made in: a lead's, a moulded cordset's"),
        "jacket": _a(str, "its jacket"),
        "screen": _a(str, "its screen"),
        "shield": _a(str, "its shield"),
        "voltage": _a([V, str], "its rated voltage"),
        "test_voltage": _a(str, "the voltage it is tested at"),
        "approval": _a(str, "its approvals"),
        "colour_code": _a(str, "how its conductors are coloured"),
        "colour_scheme": _a(str, "the colour scheme's standard"),
        "copper_index": _a(str, "its copper index"),
        "transfer_impedance": _a(str, "its screen's transfer impedance"),
        "leads": _a(str, "its leads"),
    })

"""A cable bought made, with its ends finished: a cordset, a patch cord."""
CABLE_ASSEMBLY = ComponentType("pf.CableAssembly", parent = WIRING, kind = "cable-assembly",
    doc = "A cable bought made, with its ends finished: a cordset, a patch cord, an earth strap.",
    attributes = _ratings("rated_current", "rated_voltage") | {
        "spec": _a([str, dict], "what it is"),
        "conductors": _a(str, "its conductors"),
        "category": _a(str, "the data category it is made to"),
        "jacket": _a(str, "its jacket"),
        "diameter": _a(mm, "its outside diameter"),
        "diameter_tolerance": _a(str, "its diameter's tolerance"),
        "bending_radius": _a(mm, "its least bending radius"),
        "moulded": _a(bool, "its connectors are moulded on"),
        "length": _a(mm, "its length"),
        "connection": _a(str, "what its ends are"),
    })

"""A termination: what finishes a conductor's end."""
TERMINATION = ComponentType("pf.Termination", parent = WIRING, kind = "termination",
    doc = "What finishes a conductor's end: a ferrule, a lug, a splice.",
    attributes = {"spec": _a(str, "what it is when it has no part number")})

"""A ferrule."""
FERRULE = ComponentType("pf.Ferrule", parent = TERMINATION, kind = "ferrule",
    doc = "A ferrule crimped on a stranded conductor's end, or a twin one on two.",
    attributes = {"conductors": _a(int, "how many conductors it takes: 2 for a twin ferrule"),
                  "length": _a(mm, "its sleeve's length"),
                  "insulated": _a([bool, str], "it has an insulating collar")})

"""A lug: a ring, a fork, a tab receptacle."""
LUG = ComponentType("pf.Lug", parent = TERMINATION, kind = "lug",
    doc = "A crimped lug that is screwed or pushed on: a ring, a fork, a tab receptacle.",
    attributes = {"stud": _a(str, "the stud or screw it takes"), "shape": _a(str, "its shape: ring, fork, receptacle"),
                  "din": _a(str, "its designation in the DIN standard it is made to"),
                  "l": _a(mm, "its length, l in its maker's table"),
                  "tab": _a(str, "the tab a receptacle is pushed on"),
                  "insulation": _a(str, "its insulating sleeve"),
                  "length": _a(mm, "its length"),
                  "strip": _a(str, "the strip length its conductor takes"),
                  "stranding": _a(str, "the conductor classes it is crimped on"),
                  "vibration": _a(str, "the vibration class it is tested to")})

"""A splice."""
SPLICE = ComponentType("pf.Splice", parent = TERMINATION, kind = "splice",
    doc = "A splice that joins conductors' ends to one another.",
    attributes = {"wire_range": _a([Range(mm2), Range(awg)], "the conductor sizes it joins")})

"""A sleeve: braided, heat-shrink."""
SLEEVE = ComponentType("pf.Sleeve", parent = WIRING, kind = "sleeve",
    doc = "A sleeve over a bundle or a conductor: braided, heat-shrink.",
    attributes = {"expansion": _a(Range(mm), "the diameters it takes"), "shrink": _a(str, "how far it shrinks"),
                  "diameter": _a(mm, "its diameter")})

"""A marker."""
MARKER = ComponentType("pf.Marker", parent = WIRING, kind = "marker",
    doc = "A marker that names a conductor, a cable or a block: a sleeve, a card, a strip.",
    attributes = {"fits": _a([str, Range(mm)], "what it fits"), "shrink": _a(str, "how far it shrinks"),
                  "markers": _a(int, "how many markers come on one"), "marker_width": _a(mm, "each marker's width"),
                  "pitch": _a(mm, "its markers' spacing")})

# --- Board parts -------------------------------------------------------------------

"""A part on a printed circuit board."""
BOARD_PART = ComponentType("pf.BoardPart", parent = PART, kind = "board-part",
    doc = "A part soldered on a printed circuit board.",
    attributes = {"package": _a(str, "its package or chip size")})

"""A resistor."""
RESISTOR = ComponentType("pf.Resistor", parent = BOARD_PART, kind = "resistor",
    doc = "A resistor.",
    attributes = {"value": _a(ohm, "its resistance"), "tolerance": _a(percent, "its value's tolerance"),
                  "voltage": _a(V, "its maximum operating voltage"), "power": _a(W, "the power it dissipates")})

"""A capacitor."""
CAPACITOR = ComponentType("pf.Capacitor", parent = BOARD_PART, kind = "capacitor",
    doc = "A capacitor.",
    attributes = {"value": _a(nF, "its capacitance"), "tolerance": _a(percent, "its value's tolerance"),
                  "voltage": _a(V, "its rated voltage"), "dielectric": _a(str, "its dielectric: X7R, C0G"),
                  "esr": _a(ohm, "its equivalent series resistance")})

"""An inductor."""
INDUCTOR = ComponentType("pf.Inductor", parent = BOARD_PART, kind = "inductor",
    doc = "An inductor.",
    attributes = {"value": _a(uH, "its inductance"), "tolerance": _a(percent, "its value's tolerance"),
                  "current": _a(A, "its rated current"), "dcr": _a(ohm, "its DC resistance"),
                  "inductance": _a(str, "its inductance as the maker writes it, where it gives no value")})

"""A ferrite bead."""
FERRITE_BEAD = ComponentType("pf.FerriteBead", parent = BOARD_PART, kind = "ferrite-bead",
    doc = "A ferrite bead.",
    attributes = {"value": _a(ohm, "its impedance at its rated frequency"), "frequency": _a(MHz, "that frequency"),
                  "current": _a(A, "its rated current"), "dcr": _a(ohm, "its DC resistance")})

"""An LED."""
LED = ComponentType("pf.LED", parent = BOARD_PART, kind = "led",
    doc = "A light-emitting diode.",
    attributes = {"color": _a(str, "the colour of its light"), "forward_voltage": _a(V, "its forward voltage"),
                  "forward_current": _a(A, "its forward current")})

"""A diode: a rectifier, a zener, a TVS."""
DIODE = ComponentType("pf.Diode", parent = BOARD_PART, kind = "diode",
    doc = "A diode: a rectifier, a zener or a transient voltage suppressor, single or in an array.",
    attributes = {
        "function": _a(str, "what it is for", allowed = ["rectifier", "zener", "TVS"], required = True),
        "technology": _a(str, "its junction: PN or Schottky"),
        "configuration": _a(str, "how many and how joined, where it is more than one: pair, array"),
        "direction": _a(str, "a TVS's: unidirectional or bidirectional"),
        "reverse_voltage": _a(V, "its maximum repetitive reverse voltage"),
        "forward_current": _a(A, "its continuous average forward current"),
        "forward_voltage": _a(V, "its maximum forward voltage drop"),
        "zener_voltage": _a(V, "a zener's nominal breakdown voltage"),
        "power": _a(W, "the power it dissipates"),
        "reverse_standoff_voltage": _a(V, "a TVS's maximum steady reverse voltage"),
        "reverse_clamping_voltage": _a(V, "a TVS's clamping voltage, at most"),
        "peak_pulse_power": _a(W, "a TVS's peak pulse power"),
        "capacitance": _a(pF, "its capacitance"),
    })

"""A crystal."""
CRYSTAL = ComponentType("pf.Crystal", parent = BOARD_PART, kind = "crystal",
    doc = "A quartz crystal.",
    attributes = {"frequency": _a(MHz, "its frequency"), "load_capacitance": _a(pF, "its load capacitance"),
                  "esr": _a(ohm, "its equivalent series resistance")})

"""An integrated circuit."""
IC = ComponentType("pf.IC", parent = BOARD_PART, kind = "ic",
    doc = "An integrated circuit: a microcontroller, a transceiver, a regulator, a switch.",
    attributes = {"function": _a(str, "what it does: microcontroller, RS-485 transceiver, buck regulator", required = True)})

"""A terminal a lug is screwed to on a board."""
BOARD_TERMINAL = ComponentType("pf.BoardTerminal", parent = BOARD_PART, kind = "board-terminal",
    doc = "A power terminal soldered on a board that a ring lug screws onto.",
    attributes = _ratings("rated_current") | {"thread": _a(str, "its thread"), "torque": _a(Nm, "its torque")})

# --- Generics with ports -----------------------------------------------------------
#
# A type with ports and no part number: a sheet places it while the part
# is not chosen, and a library's part under it, the type whose ports it
# has as its parent, takes the same sheet line later. Its markings are the
# ones the standard or the common part prints; a part that prints others
# gives the type's parameters its own. Types that differ in their poles or
# contacts are types of their own.

"""A feed-through terminal block with one clamp a side, both one node:
`p1` and `p2`."""
FeedThroughTerminalBlock2 = ComponentType("pf.FeedThroughTerminalBlock2", parent = FEED_THROUGH_TERMINAL_BLOCK,
    pins = _pins(_BLOCK), nets = [["1", "2"]], symbol = TerminalBlock(a = "1", b = "2"),
    doc = "A feed-through terminal block, its part not chosen: a clamp each side, one node.")

"""A protective earth terminal block: `p1` and `p2`, and its foot on the
rail, which the layout's rail joins."""
PETerminalBlock2 = ComponentType("pf.PETerminalBlock2", parent = PE_TERMINAL_BLOCK,
    pins = _pins(_BLOCK) | {"rail": Pin("rail", optional = True, doc = "its foot on the rail")},
    nets = [["1", "2", "rail"]], foot = "rail", symbol = EarthTerminalBlock(a = "1", b = "2", rail = "rail"),
    doc = "A protective earth terminal block, its part not chosen: its clamps and its foot are one node.")

"""A fuse terminal block: `p1` and `p2`, the fuse between them."""
FuseTerminalBlock2 = ComponentType("pf.FuseTerminalBlock2", parent = FUSE_TERMINAL_BLOCK,
    pins = _pins(_BLOCK), symbol = _FuseSymbol(a = "1", b = "2"),
    doc = "A fuse terminal block, its part not chosen: the fuse it holds between its two sides.")

"""A disconnect terminal block: `p1` and `p2`, a link that opens between
them."""
DisconnectTerminalBlock2 = ComponentType("pf.DisconnectTerminalBlock2", parent = DISCONNECT_TERMINAL_BLOCK,
    pins = _pins(_BLOCK), opens = [("1", "2")], symbol = _DisconnectSymbol(a = "1", b = "2"),
    doc = "A disconnect terminal block, its part not chosen: its two sides a link joins and opens.")

"""A miniature circuit breaker, one pole: `l_in` and `l_out`."""
CircuitBreaker1P = ComponentType("pf.CircuitBreaker1P", parent = CIRCUIT_BREAKER,
    pins = _pins([("l_in", "1", "line side"), ("l_out", "2", "load side")]),
    part = Part(poles = 1), symbol = breaker(1)(a1 = "1", b1 = "2"),
    doc = "A circuit breaker, one pole, its part not chosen.")

"""A miniature circuit breaker, two poles: `l1`, `t1`, `l2`, `t2`."""
CircuitBreaker2P = ComponentType("pf.CircuitBreaker2P", parent = CIRCUIT_BREAKER,
    pins = _pins(_THREE_POLES[:4]), part = Part(poles = 2),
    symbol = breaker(2)(a1 = "1", b1 = "2", a2 = "3", b2 = "4"),
    doc = "A circuit breaker, two poles tripped together, its part not chosen.")

"""A miniature circuit breaker, three poles: `l1` to `t3`."""
CircuitBreaker3P = ComponentType("pf.CircuitBreaker3P", parent = CIRCUIT_BREAKER,
    pins = _pins(_THREE_POLES), part = Part(poles = 3),
    symbol = breaker(3)(a1 = "1", b1 = "2", a2 = "3", b2 = "4", a3 = "5", b3 = "6"),
    doc = "A circuit breaker, three poles tripped together, its part not chosen.")

"""A motor protection switch, three poles, its overload `set` to its
motor: `l1`, `l2`, `l3` in, `t1`, `t2`, `t3` out."""
MotorProtectionSwitch3 = ComponentType("pf.MotorProtectionSwitch3", parent = MOTOR_PROTECTION_SWITCH,
    pins = _pins([("l1", "1L1", "pole 1, line"), ("l2", "3L2", "pole 2, line"), ("l3", "5L3", "pole 3, line"),
                  ("t1", "2T1", "pole 1, load"), ("t2", "4T2", "pole 2, load"), ("t3", "6T3", "pole 3, load")]),
    settings = {"set": Setting(A, doc = "where its overload is set, within its setting range: the motor's rated current")},
    part = Part(poles = 3),
    symbol = _MotorProtectionSymbol(a1 = "1L1", b1 = "2T1", a2 = "3L2", b2 = "4T2", a3 = "5L3", b3 = "6T3"),
    doc = "A motor protection switch, three poles, its part not chosen; its overload set to its motor.")

"""A residual current device, one phase and the neutral: `l_in`,
`l_out`, `n_in`, `n_out`."""
ResidualCurrentDevice2P = ComponentType("pf.ResidualCurrentDevice2P", parent = RESIDUAL_CURRENT_DEVICE,
    pins = _pins([("l_in", "1", "phase, line"), ("l_out", "2", "phase, load"),
                  ("n_in", "3", "neutral, line"), ("n_out", "4", "neutral, load")]),
    part = Part(poles = 2), symbol = residual_current_device(2)(a1 = "1", b1 = "2", aN = "3", bN = "4"),
    doc = "A residual current device, 1P+N, its part not chosen.")

"""A residual current device, three phases and the neutral: `l1` to
`t3`, `n_in` and `n_out`."""
ResidualCurrentDevice4P = ComponentType("pf.ResidualCurrentDevice4P", parent = RESIDUAL_CURRENT_DEVICE,
    pins = _pins(_THREE_POLES + [("n_in", "7", "neutral, line"), ("n_out", "8", "neutral, load")]),
    part = Part(poles = 4),
    symbol = residual_current_device(4)(a1 = "1", b1 = "2", a2 = "3", b2 = "4", a3 = "5", b3 = "6", aN = "7", bN = "8"),
    doc = "A residual current device, 3P+N, its part not chosen.")

"""A switch disconnector, three poles: `l1` to `t3`."""
SwitchDisconnector3P = ComponentType("pf.SwitchDisconnector3P", parent = SWITCH_DISCONNECTOR,
    pins = _pins(_THREE_POLES), part = Part(poles = 3),
    symbol = switch_disconnector(3)(a1 = "1", b1 = "2", a2 = "3", b2 = "4", a3 = "5", b3 = "6"),
    doc = "A switch disconnector, three poles, its part not chosen.")

"""A switch disconnector, three poles and the neutral: `l1` to `t3`,
`n_in` and `n_out`."""
SwitchDisconnector4P = ComponentType("pf.SwitchDisconnector4P", parent = SWITCH_DISCONNECTOR,
    pins = _pins(_THREE_POLES + [("n_in", "7", "neutral, line"), ("n_out", "8", "neutral, load")]),
    part = Part(poles = 4),
    symbol = switch_disconnector(4)(a1 = "1", b1 = "2", a2 = "3", b2 = "4", a3 = "5", b3 = "6", aN = "7", bN = "8"),
    doc = "A switch disconnector, three poles and a switched neutral, its part not chosen.")

"""A contactor, three main poles and one normally open auxiliary contact,
as IEC 60947-4-1 marks them: `l1` to `t3`, the coil's `A1` and `A2`, and
`c13`, `c14`."""
Contactor3 = ComponentType("pf.Contactor3", parent = CONTACTOR,
    pins = _pins([("l1", "1L1", "main contact 1, line"), ("t1", "2T1", "main contact 1, load"),
                  ("l2", "3L2", "main contact 2, line"), ("t2", "4T2", "main contact 2, load"),
                  ("l3", "5L3", "main contact 3, line"), ("t3", "6T3", "main contact 3, load"),
                  ("A1", "A1", "coil"), ("A2", "A2", "coil")]) |
           {"c13": Pin("13", optional = True, doc = "auxiliary contact, normally open"),
            "c14": Pin("14", optional = True, doc = "auxiliary contact, normally open")},
    part = Part(poles = 3),
    symbol = contactor(3, ["no"])(a1 = "1L1", b1 = "2T1", a2 = "3L2", b2 = "4T2", a3 = "5L3", b3 = "6T3",
        aux1a = "13", aux1b = "14"),
    doc = "A contactor, three poles and one normally open auxiliary contact, its part not chosen.")

"""A relay with one changeover contact: the coil's `A1` and `A2`, the
contact's common `c11`, normally closed `c12` and normally open `c14`."""
Relay1CO = ComponentType("pf.Relay1CO", parent = RELAY, part = Part(contacts = "1 CO"),
    pins = _pins([("A1", "A1", "coil"), ("A2", "A2", "coil"), ("c11", "11", "changeover contact, common"),
                  ("c12", "12", "changeover contact, normally closed"), ("c14", "14", "changeover contact, normally open")]),
    symbol = _RelaySymbol(com = "11", nc = "12", no = "14", A1 = "A1", A2 = "A2"),
    doc = "A relay, one changeover contact, its part not chosen.")

"""A safety relay for a two-channel emergency stop with a monitored
reset: its supply `A1` and `A2`, each channel's test output and input,
the reset input, and three normally open safety outputs, `c13` to
`c34`."""
SafetyRelay2Channel = ComponentType("pf.SafetyRelay2Channel", parent = SAFETY_RELAY,
    pins = _pins([("A1", "A1", "supply"), ("A2", "A2", "supply"),
                  ("test1", "T1", "channel 1, its test output"), ("in1", "R1", "channel 1, its input"),
                  ("test2", "T2", "channel 2, its test output"), ("in2", "R2", "channel 2, its input"),
                  ("reset", "X1", "the reset input")]) |
           {"c%d" % n: Pin(str(n), optional = True, doc = "safety output %d, normally open" % (n // 10))
            for n in [13, 14, 23, 24, 33, 34]},
    doc = "A safety relay, two channels with test pulses and a monitored reset, three safety outputs, its part not chosen.")

"""An emergency stop with two break contacts, one a channel: `c11`, `c12`
and `c21`, `c22`."""
EmergencyStop2NC = ComponentType("pf.EmergencyStop2NC", parent = EMERGENCY_STOP,
    pins = _pins([("c11", "11", "channel 1, break contact"), ("c12", "12", "channel 1, break contact"),
                  ("c21", "21", "channel 2, break contact"), ("c22", "22", "channel 2, break contact")]),
    part = Part(contacts = "2 NC"),
    doc = "An emergency stop with two break contacts, its part not chosen.")

"""A push button with one make contact: `a` and `b`, marked 13 and 14."""
PushButtonNO = ComponentType("pf.PushButtonNO", parent = PUSH_BUTTON,
    pins = _pins([("a", "13", "make contact"), ("b", "14", "make contact")]),
    part = Part(contacts = "1 NO"), symbol = _PushButtonSymbol(a = "13", b = "14"),
    doc = "A push button with one make contact, its part not chosen.")

"""A socket outlet on one phase: `L`, `N` and `PE`."""
SocketOutlet1P = ComponentType("pf.SocketOutlet1P", parent = SOCKET_OUTLET,
    pins = ["L", "N", "PE"],
    doc = "A socket outlet on one phase and the neutral, its part not chosen.")

"""A DC power supply on one phase: `L`, `N`, `PE` in, `p` and `n` out."""
PowerSupply1P = ComponentType("pf.PowerSupply1P", parent = POWER_SUPPLY,
    pins = _pins([("L", "L", "phase"), ("N", "N", "neutral"), ("PE", "PE", "protective conductor"),
                  ("p", "+", "output, positive"), ("n", "-", "output, negative")]),
    symbol = converter(3, 2)(in1 = "L", in2 = "N", in3 = "PE", out1 = "+", out2 = "-"),
    doc = "A DC power supply on one phase, its part not chosen.")

"""A DC power supply on three phases: `L1`, `L2`, `L3`, `PE` in, `p` and
`n` out."""
PowerSupply3P = ComponentType("pf.PowerSupply3P", parent = POWER_SUPPLY,
    pins = _pins([("L1", "L1", "phase 1"), ("L2", "L2", "phase 2"), ("L3", "L3", "phase 3"),
                  ("PE", "PE", "protective conductor"), ("p", "L+", "output, positive"), ("n", "L-", "output, negative")]),
    symbol = converter(4, 2)(in1 = "L1", in2 = "L2", in3 = "L3", in4 = "PE", out1 = "L+", out2 = "L-"),
    doc = "A DC power supply on three phases, its part not chosen.")

# --- Generic connectors -----------------------------------------------------------

def _checked(ITF, name, value, label):
    if type(value) == "component":
        missing = [field for field in ITF.fields if not hasattr(value, field)]
        if missing:
            fail("%s of %s is a part with no port for %s" % (label, name, ", ".join(missing)))
        return
    if not conforms(value, ITF):
        fail("interface mismatch for %s of %s: expected a bundle of fields %s, or a part with a port for each" % (label, name, ", ".join(ITF.fields)))

_CONNECTOR_DOC = """One mating face and its back connections.

`face.*` ports mate, `back.*` ports are wired inside the assembly, and one net
per port joins each pair. Two connectors whose faces sit on the same nets
are a mated pair; whether they are one male and one female is a check's
question, not a rule of the drawing."""

def _connector_type(designations):
    """The type of a generic connector with these pins: one type per set of
    pins, as `din_cable(n)` makes one cable type per count, since a type
    lists the ports it has. `pf.Connector4` has pins 1 to 4; any other set
    is named by its pins, `pf.Connector(a, b)`.

    A conductor lands on each back port; a generic connector has no datasheet
    to say how it ends there, so the landing states no form. Its faces take a
    net only: they mate."""
    numbered = all([d.isdigit() for d in designations])
    pins = sorted(designations, key = lambda d: int(d)) if numbered else sorted(designations)
    if numbered and pins == [str(i + 1) for i in range(len(pins))]:
        name = "pf.Connector%d" % len(pins)
    else:
        name = "pf.Connector(%s)" % ", ".join(pins)
    generic = Landing(source = "generic: no datasheet behind it")
    return {"name": name, "doc": _CONNECTOR_DOC, "parent": "pf.Connector", "lineage": ["pf.Part", "pf.Connector", name],
            "landing": {"back." + pin: generic for pin in pins}}

def Connector(name, ITF, face, gender, back = None, pins = None, tag = None):
    """A generic mating connector with one port per field of `ITF`,
    `face.*` to `back.*`.

    Each port is one net joining its mating end and the end a conductor
    lands on. Two connectors whose faces sit on the same nets are a mated
    pair; whether their port assignments and genders agree is a check's finding, not
    an evaluation error. Each back port is also reached by its field,
    `X1.loop_p`.

    Args:
      name: the connector's name.
      ITF: the interface its ports carry.
      face: the interface instance its mating face is on.
      back: the interface instance its back ports are on, each field a net
        or a conductor's end that lands there, `Signals(enable = w1.a7, ...)`;
        left out, each is on a net of its own.
      gender: `male` or `female`, recorded in its part.
      pins: field to pin designation, every field once; without it each
        pin is named after its field.
      tag: the connector's tag on drawings.

    Examples:

    ```python
    Connector(name = "J1", ITF = Signals, face = mating, back = internal,
        gender = "female", pins = {"enable": "7", "return_": "2"})
    ```
    """
    _checked(ITF, name, face, "face")
    if back != None:
        _checked(ITF, name, back, "back")
    if gender not in ["male", "female"]:
        fail("%s: connector gender must be male or female" % name)
    assigned = allocation(ITF.fields, pins)
    # Drawing anchors are not port numbers: rows are numbered, and bound to the
    # allocated ports in field order.
    fields = sorted(ITF.fields) if pins == None else ITF.fields
    symbol = _connector_symbol(len(ITF.fields), gender)(
        **({"face%d" % (i + 1): "face." + assigned[f] for i, f in enumerate(fields)} |
           {"back%d" % (i + 1): "back." + assigned[f] for i, f in enumerate(fields)}))
    return Component(name,
        ports = {"face." + assigned[f]: face[f] for f in ITF.fields} |
               {"back." + assigned[f]: back[f] if back != None else None for f in ITF.fields},
        parameters = {f: "back." + assigned[f] for f in ITF.fields},
        # One net per port: its mating end and the end a wire lands on.
        nets = [{"name": assigned[f], "ports": ["face." + assigned[f], "back." + assigned[f]]}
                for f in ITF.fields],
        type = _connector_type([assigned[f] for f in ITF.fields]),
        attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
        aspects = {
            "part": part_with(CONNECTOR, gender = gender),
            "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
            "mating": {"face": ["face." + assigned[f] for f in ITF.fields], "gender": gender} |
                      ({"allocation": assigned} if pins != None else {}),
        })

def connector(contacts, gender):
    """The generic mating connector with `contacts` contacts numbered 1 up,
    as a type, for a sheet that writes each contact out: as `din_cable(n)`
    makes a cable type for a count. Its instances are those `Connector`
    makes for pins 1 to n, `pf.Connector8` for eight, with a parameter for
    each contact's mating end and each's back, `face1` and `back1`.

    Args:
      contacts: how many, 1 to 64.
      gender: `male` or `female`, recorded in each instance's part.

    Examples:

    ```python
    MaleConnector8 = connector(8, "male")
    x1 = MaleConnector8("X1", face1 = cab.loop_p, back1 = w1.a1)
    ```
    """
    if type(contacts) != "int" or contacts < 1 or contacts > 64:
        fail("a generic connector has 1 to 64 contacts")
    if gender not in ["male", "female"]:
        fail("connector gender must be male or female")
    pins = [str(i + 1) for i in range(contacts)]
    parameters = ["face" + p for p in pins] + ["back" + p for p in pins]
    symbol = _connector_symbol(contacts, gender)(
        **({"face" + p: "face." + p for p in pins} | {"back" + p: "back." + p for p in pins}))

    def make(name, tag = None, **given):
        for key in given:
            if key not in parameters:
                fail("%s: a %d-contact connector has no %s; it takes face1 to face%d and back1 to back%d" % (
                    name, contacts, key, contacts, contacts))
        return Component(name,
            ports = {"face." + p: given.get("face" + p) for p in pins} |
                    {"back." + p: given.get("back" + p) for p in pins},
            # One net per contact: its mating end and the end a wire lands on.
            nets = [{"name": p, "ports": ["face." + p, "back." + p]} for p in pins],
            type = _connector_type(pins),
            attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
            aspects = {
                "part": part_with(CONNECTOR, gender = gender),
                "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
                "mating": {"face": ["face." + p for p in pins], "gender": gender},
            })
    return make

connector = makes(CONNECTOR, connector, example = 'connector(8, "male")("X1", face1 = cab.loop_p, back1 = w1.a1)')
