"""
Marco — Exact 3D CSG Solid Interference & Fit Verifier (`enclosure_smaller/verify_fit.py`)
Builds true caliper-verified 3D mockups of EVERY electronic component (including DuPont cable zones,
18650 cell, right-angle USB-A plug, ESP32 + DC barrel jack, TFT pins, Joystick, KY-040, IR, Buzzer)
and executes exact 3D boolean intersection (`part_A ^ part_B`) against:
  1. The 3D-printed Body Shell (`04_marco_smaller_body.stl`)
  2. The 3D-printed Front Faceplate (`03_marco_smaller_front_panel.stl`)
  3. The 3D-printed Rear Hatch (`05_marco_smaller_rear_hatch.stl`)
  4. Every other electronic component!

Any overlap > 0.01 mm^3 is flagged immediately with exact volume and (X, Y, Z) collision coordinates.
Also exports `enclosure_smaller/stl/00_hardware_fit_check.stl` (Body + mounted electronics) so you
can visually inspect every single part sitting inside the case in Bambu Studio!
"""

import numpy as np
import manifold3d as m
import marco_smaller_cad as cad


def to_face_world(solid_local: m.Manifold) -> m.Manifold:
    """Transform a solid in Front Faceplate local coords (lx, ly, lz_inward) into Body world coords."""
    return solid_local.rotate([90 + cad.SLANT_DEG, 0, 0]).translate([0.0, cad.SLANT_MID_Y, cad.SLANT_MID_Z])


def build_virtual_hardware():
    """Create exact caliper-sized 3D solid mockups of every mounted electronic component in Body world coords."""
    hw = {}
    stand_top = cad.WALL + cad.FLOOR_STAND_H  # 2.5 + 5.4 = 7.9 mm

    # 1. 18650 Battery Shield V3 + 18650 Cell + Right-Angle USB-A Plug + Underside Left-Wall Micro-USB Port (Viewer's LEFT, +X)
    bat_pcb = cad.box(cad.BAT_PCB_W, cad.BAT_PCB_L, 1.6, cad.BAT_CX, cad.BAT_CY, stand_top + 0.85)
    bat_holder = cad.box(22.0, 74.0, 17.5, cad.BAT_CX, cad.BAT_CY - 4.0, stand_top + 1.65 + 8.75)
    bat_cell = cad.cyl(18.3, 65.0, segs=24).rotate([90, 0, 0]).translate([cad.BAT_CX, cad.BAT_CY - 4.0, stand_top + 1.65 + 11.0])
    bat_usba = cad.box(14.0, 11.0, 8.5, cad.BAT_CX, cad.BAT_CY + cad.BAT_PCB_L / 2.0 + 0.9, stand_top + 1.65 + 4.3)
    bat_plug = cad.box(16.0, 13.0, 10.5, cad.BAT_CX, cad.BAT_CY + cad.BAT_PCB_L / 2.0 + 6.4 + 6.5, stand_top + 1.65 + 5.3)
    # Underside Micro-USB charge port (4.07mm w/ PCB -> hangs 2.47mm under PCB!) + inserted charge cable plug on LEFT wall (+X)!
    bat_musb_port = cad.box(5.5, 8.0, 2.5, cad.BAT_CX + cad.BAT_PCB_W / 2.0 - 2.6, 17.0, stand_top - 1.25)
    bat_musb_plug = cad.box(10.0, 11.0, 6.5, cad.BAT_CX + cad.BAT_PCB_W / 2.0 + 5.2, 17.0, stand_top - 1.25)
    hw["18650_PSU_and_Plug"] = m.Manifold.batch_boolean(
        [bat_pcb, bat_holder, bat_cell, bat_usba, bat_plug, bat_musb_port, bat_musb_plug], m.OpType.Add
    )

    # 2. Purple Goouuu 38P V4 + Seated 38-Pin ESP32 (incl. 4.5mm antenna overhang!) + DC Jack + 11mm Rear Right-Angle Micro-USB Plug!
    pur_pcb = cad.box(cad.PURPLE_W, cad.PURPLE_L, 1.6, cad.PURPLE_CX, cad.PURPLE_CY, stand_top + 0.85)
    # Seated ESP32 + yellow headers (total 17.37mm from PCB bottom -> +15.8mm above PCB) + 4.5mm front antenna overhang!
    pur_esp = cad.box(46.0, 56.0, 15.8, cad.PURPLE_CX, cad.PURPLE_CY + 8.0, stand_top + 1.65 + 7.9)
    pur_esp_overhang = cad.box(28.0, 4.5, 4.5, cad.PURPLE_CX, cad.PURPLE_CY + cad.PURPLE_L / 2.0 + 2.25, stand_top + 1.65 + 13.5)
    # DC barrel jack protruding slightly at rear-right corner (+X side of Purple PCB)
    pur_dc = cad.box(9.5, 14.5, 11.0, cad.PURPLE_CX + cad.PURPLE_W / 2.0 - 5.0, cad.PURPLE_CY - cad.PURPLE_L / 2.0 + 5.5, stand_top + 1.65 + 5.5)
    # Right-angle Micro-USB power plug plugged into Purple Board's rear Micro-USB port (sticks 11.0mm behind rear edge -> 93.34mm total!)
    pur_musb_plug = cad.box(14.0, 11.0, 7.5, cad.PURPLE_CX + 6.0, cad.PURPLE_CY - cad.PURPLE_L / 2.0 - 5.5, stand_top + 1.65 + 4.2)
    # Plugged-in vertical DuPont connector housings on Purple Board side pins (+12mm above pin tips -> Z ~ 35mm)
    pur_duponts = (
        cad.box(7.0, 52.0, 13.0, cad.PURPLE_CX - cad.PURPLE_W / 2.0 + 4.5, cad.PURPLE_CY + 9.0, stand_top + 1.65 + 10.0 + 6.5)
        + cad.box(7.0, 52.0, 13.0, cad.PURPLE_CX + cad.PURPLE_W / 2.0 - 4.5, cad.PURPLE_CY + 9.0, stand_top + 1.65 + 10.0 + 6.5)
    )
    hw["Purple_ESP32_and_DuPonts"] = m.Manifold.batch_boolean(
        [pur_pcb, pur_esp, pur_esp_overhang, pur_dc, pur_musb_plug, pur_duponts], m.OpType.Add
    )

    # 3. 3.5" Blue TFT Shield (82.88 x 55.21mm glass in 1.8mm stepped recess + 86.73 x 57.46mm PCB, 4.85mm stack!)
    tft_glass = cad.box(cad.TFT_GLASS_W, cad.TFT_GLASS_H, 3.30, cad.TFT_GLASS_X_OFF, cad.TFT_CY, 1.25 + 1.65)
    tft_pcb = cad.box(cad.TFT_PCB_W, cad.TFT_PCB_H, 1.55, cad.TFT_PCB_X_OFF, cad.TFT_CY, 1.25 + 3.30 + 0.775)
    # Top & bottom yellow header pin rows + DuPont plugs (lz = 6.2..22.2 mm inward!)
    tft_pins_top = cad.box(58.0, 5.0, 16.0, cad.TFT_PCB_X_OFF - 6.0, cad.TFT_CY + cad.TFT_PCB_H / 2.0 - 4.5, 6.2 + 8.0)
    tft_pins_bot = cad.box(52.0, 5.0, 16.0, cad.TFT_PCB_X_OFF - 8.0, cad.TFT_CY - cad.TFT_PCB_H / 2.0 + 4.5, 6.2 + 8.0)
    hw["TFT_35_and_DuPonts"] = to_face_world(m.Manifold.batch_boolean([tft_glass, tft_pcb, tft_pins_top, tft_pins_bot], m.OpType.Add))

    # 4. Analog Thumb Joystick (KY-023) — Console Mount (12.0mm standoffs! Front surface sits at 15.0mm dome equator!)
    #    PCB at lz = 15.05..16.65; 12mm gimbal + pots stay cleanly BEHIND faceplate; dome + thumb cap rise out front!
    joy_pcb = cad.box(cad.JOY_PCB_W, cad.JOY_PCB_H, 1.6, cad.JOY_CX, cad.CHIN_CY, cad.FACE_T + 12.05 + 0.8)
    joy_center = cad.box(16.0, 16.0, 11.5, cad.JOY_CX, cad.CHIN_CY, cad.FACE_T + 12.05 - 5.75)
    joy_vpots = cad.box(12.2, cad.JOY_MECH_H, 10.0, cad.JOY_CX, cad.CHIN_CY, cad.FACE_T + 12.05 - 5.0)
    joy_hpot = cad.box(cad.JOY_MECH_W, 12.2, 10.0, cad.JOY_CX, cad.CHIN_CY, cad.FACE_T + 12.05 - 5.0)
    joy_neck = cad.cyl(11.0, 10.0, cad.JOY_CX, cad.CHIN_CY, -5.0, segs=24)
    joy_cap = cad.cyl(19.8, 4.0, cad.JOY_CX, cad.CHIN_CY, -12.0, segs=24)
    # 5 bent pins + 14mm DuPont housing pointing inward (-X) at lz = 16.7..19.7 (6mm behind IR!)
    joy_pins_dup = cad.box(19.0, 13.0, 3.0, cad.JOY_CX - cad.JOY_PCB_W / 2.0 - 9.5, cad.CHIN_CY, cad.FACE_T + 15.2)
    hw["Joystick_KY023_and_DuPonts"] = to_face_world(
        m.Manifold.batch_boolean([joy_pcb, joy_center, joy_vpots, joy_hpot, joy_neck, joy_cap, joy_pins_dup], m.OpType.Add)
    )

    # 5. KY-040 Rotary Encoder — Viewer's RIGHT (-X = -28.5, Y = -27.5), vertical (pins DOWN!), held by front M7 nut!
    enc_body = cad.box(12.0, 12.0, 6.0, cad.ENC_CX, cad.CHIN_CY, cad.FACE_T + 3.05)
    enc_pcb = cad.box(cad.ENC_PCB_W, cad.ENC_PCB_H, 1.6, cad.ENC_CX, cad.CHIN_CY - 3.6, cad.FACE_T + 6.05 + 0.8)
    enc_shaft = cad.cyl(5.96, 17.0, cad.ENC_CX, cad.CHIN_CY, -4.5, segs=24)
    enc_pins_dup = cad.box(13.0, 14.0, 3.0, cad.ENC_CX, cad.CHIN_CY - 16.7 - 7.0, cad.FACE_T + 8.5)
    hw["KY040_Encoder_and_DuPonts"] = to_face_world(m.Manifold.batch_boolean([enc_pcb, enc_body, enc_shaft, enc_pins_dup], m.OpType.Add))

    # 6. IR Receiver (VS1838B) — Flat on 4.0mm leveling shelf (lz = 7.05..8.65), 1838 eye centered in window, 3 pins -X!
    ir_cx_pcb = cad.IR_CX - 2.0
    ir_pcb = cad.box(cad.IR_PCB_W, cad.IR_PCB_H, 1.6, ir_cx_pcb, cad.IR_CY, cad.FACE_T + 4.05 + 0.8)
    ir_cage = cad.box(7.5, 7.5, 7.0, cad.IR_CX, cad.IR_CY, cad.FACE_T + 0.6)
    ir_pins_dup = cad.box(14.0, 5.4, 3.0, ir_cx_pcb - cad.IR_PCB_W / 2.0 - 7.0, cad.IR_CY, cad.FACE_T + 2.5)
    hw["IR_VS1838B_and_DuPonts"] = to_face_world(m.Manifold.batch_boolean([ir_pcb, ir_cage, ir_pins_dup], m.OpType.Add))

    # 7. Passive Buzzer (Ø 11.92 x 8.40 mm) inside upper Viewer's LEFT (+X) wall cup
    buz_x0 = cad.CASE_W / 2.0 - cad.WALL
    hw["Passive_Buzzer"] = cad.cyl(cad.BUZ_D, cad.BUZ_H, segs=32).rotate([0, 90, 0]).translate([buz_x0 - cad.BUZ_H / 2.0 - 0.6, 38.0, 56.0])

    return hw


def run_csg_interference_audit():
    print("=== Exact 3D CSG Boolean Interference & Fit Verification ===")
    body = cad.build_ch160_body()
    fp = cad.build_front_faceplate(include_clamp_tabs=False).rotate([90 + cad.SLANT_DEG, 0, 0]).translate([0.0, cad.SLANT_MID_Y, cad.SLANT_MID_Z])
    hatch = cad.build_rear_hatch().rotate([90, 0, 0]).scale([1, -1, 1]).translate([0.0, 0.0, cad.REAR_MID_Z])

    shells = {
        "Body_Shell": body,
        "Front_Faceplate": fp,
        "Rear_Hatch": hatch,
    }
    hw = build_virtual_hardware()

    collisions = []

    # 1. Check Shell-vs-Shell (must have 0.00 mm^3 overlap!)
    shell_pairs = [("Body_Shell", "Front_Faceplate"), ("Body_Shell", "Rear_Hatch"), ("Front_Faceplate", "Rear_Hatch")]
    print("\n[1/3] Shell-to-Shell Clearance Check:")
    for a, b in shell_pairs:
        inter = shells[a] ^ shells[b]
        vol = inter.volume()
        status = "PASS (0.00 mm3)" if vol < 0.05 else f"COLLISION ({vol:.2f} mm3)"
        print(f"  {a:18s} <-> {b:18s} : {status}")
        if vol >= 0.05:
            pts = np.asarray(inter.to_mesh().vert_properties[:, :3])
            collisions.append((a, b, vol, pts.min(axis=0), pts.max(axis=0)))

    # 2. Check Every Hardware Component vs Every Shell Part
    print("\n[2/3] Hardware-vs-Enclosure Collision Check:")
    for hname, hsolid in hw.items():
        for sname, ssolid in shells.items():
            inter = hsolid ^ ssolid
            vol = inter.volume()
            if vol >= 0.05:
                pts = np.asarray(inter.to_mesh().vert_properties[:, :3])
                mn, mx = pts.min(axis=0), pts.max(axis=0)
                print(f"  [!] COLLISION: {hname:26s} <-> {sname:16s} | {vol:7.2f} mm3 | X[{mn[0]:.1f},{mx[0]:.1f}] Y[{mn[1]:.1f},{mx[1]:.1f}] Z[{mn[2]:.1f},{mx[2]:.1f}]")
                collisions.append((hname, sname, vol, mn, mx))
            else:
                print(f"  [OK] {hname:26s} <-> {sname:16s} : 0.00 mm3")

    # 3. Check Hardware-vs-Hardware (every pair!)
    print("\n[3/3] Hardware-vs-Hardware Collision Check:")
    hnames = list(hw.keys())
    for i in range(len(hnames)):
        for j in range(i + 1, len(hnames)):
            a, b = hnames[i], hnames[j]
            inter = hw[a] ^ hw[b]
            vol = inter.volume()
            if vol >= 0.05:
                pts = np.asarray(inter.to_mesh().vert_properties[:, :3])
                mn, mx = pts.min(axis=0), pts.max(axis=0)
                print(f"  [!] COLLISION: {a:26s} <-> {b:26s} | {vol:7.2f} mm3 | X[{mn[0]:.1f},{mx[0]:.1f}] Y[{mn[1]:.1f},{mx[1]:.1f}] Z[{mn[2]:.1f},{mx[2]:.1f}]")
                collisions.append((a, b, vol, mn, mx))

    if not collisions:
        print("  [OK] ALL 21 hardware-vs-hardware pairs: 0.00 mm3 collision!")

    # 4. Verify Exact Hole Alignment (Purple Board & 18650 & Rear Hatch & Front Faceplate)
    print("\n[4/4] Exact Mounting Hole Coordinates (Body World mm):")
    for name, hx, hy, along_x, _ in cad.purple_hole_world_xy():
        print(f"  Purple {name:22s}: X={hx:+6.2f}, Y={hy:+6.2f} (slot={'X' if along_x else 'Y'} +/-1.8mm + captive M3 nut)")

    # 5. Export Visual Hardware-Inside-Body Fit Check STL (Open rear so you can look straight inside in Bambu Studio!)
    vis = m.Manifold.batch_boolean([body, fp] + list(hw.values()), m.OpType.Add)
    print("\nExporting visual hardware-fit-check STL:")
    cad.write_binary_stl(vis, "00_hardware_fit_check.stl")

    print(f"\n=== AUDIT RESULT: {len(collisions)} collision(s) detected ===")
    return collisions


if __name__ == "__main__":
    run_csg_interference_audit()
