"""STMicroelectronics microcontrollers, as their datasheets state them.

A microcontroller's pins are named by the port pin they are (`pa5`), not by
a job: which job a pin does is the board's choice, among the alternate
functions the datasheet's tables offer it. The board's sheet says, pin by
pin, which function it uses.
"""
load("@pf/board.star", "Footprint", "KicadSymbol")
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "IC")

# Source: STM32G031x4/x6/x8 datasheet, DS12992 Rev 4, June 2025.
_STM32G031 = "https://www.st.com/resource/en/datasheet/stm32g031k8.pdf"

"""STM32G031K8T7: Arm Cortex-M0+, 64 KB flash, 8 KB RAM, LQFP-32, -40 °C to 105 °C."""
STM32G031K8T7 = ComponentType("st.STM32G031K8T7", parent = IC,
    pins = {"pb9": "1", "pc14": "2", "pc15": "3", "vdd": "4", "vss": "5", "nrst": "6",
            "pa0": "7", "pa1": "8", "pa2": "9", "pa3": "10", "pa4": "11", "pa5": "12",
            "pa6": "13", "pa7": "14", "pb0": "15", "pb1": "16", "pb2": "17", "pa8": "18",
            "pa9": "19", "pc6": "20", "pa10": "21", "pa11": "22", "pa12": "23", "pa13": "24",
            "pa14": "25", "pa15": "26", "pb3": "27", "pb4": "28", "pb5": "29", "pb6": "30",
            "pb7": "31", "pb8": "32"},
    part = Part(manufacturer = "STMicroelectronics", mpn = "STM32G031K8T7",
        package = "LQFP-32 7x7 mm", datasheet = _STM32G031),
    footprint = Footprint("@hardware/footprints/LQFP-32_7x7mm_P0.8mm.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/STM32G031K8Tx.kicad_sym"),
    datasheet = _STM32G031,
    doc = """Arm Cortex-M0+ microcontroller, 64 MHz, 1.7 V to 3.6 V, in LQFP-32.

    The pinout is figure 7, page 33, checked against table 12, pages 36 to
    39. VDD/VDDA on pin 4 and VSS/VSSA on pin 5 are its only supply pair, so
    the ADC's reference is VDD; they take 100 nF and 4.7 µF (figure 13,
    page 44). NRST on pin 6 takes 100 nF to ground (figure 24, page 77).
    PA13 and PA14 are SWDIO and SWCLK after reset, with a pull-up on PA13
    and a pull-down on PA14; PA14 is also BOOT0 where the option bytes
    select it. Pins 22 and 23 are PA11 and PA12 unless remapped to PA9 and
    PA10 (note 4, page 39). PC14 and PC15 sink only 3 mA through the power
    switch and must not source current, so they drive no LED (note 1,
    page 39). The alternate functions are tables 13 and 14, pages 40 and 41;
    the temperature range digit 7 is -40 °C to 105 °C (page 122).
    """)
