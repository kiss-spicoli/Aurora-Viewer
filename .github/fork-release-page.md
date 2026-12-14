<!-- DRAFT: review and rewrite in your own words before the first release. -->

# @TAG@ (release preview)

> This software is not provided or supported by Linden Lab, the makers of Second Life.

**This is an unofficial test build of a personal fork of Aurora Viewer.** The Aurora Viewer
project does not provide, review or support it. It is built from the branch `@REF@` at commit
`@COMMIT@`, which holds changes that are not part of any official Aurora release.

## What's new

@CHANGES@

## Install

- **Windows (64-bit):** download the `windows-x64.zip`, extract it to a folder of its own (not the
  root of a drive, and not the folder of another Aurora install), then run `aurora-viewer.exe`. The
  build is unsigned, so Windows SmartScreen warns you before it runs.
- **Linux (x64):** download the `linux-x64.tar.gz`, extract it, and run `aurora-viewer` in the
  extracted folder.
- **macOS (Apple Silicon):** open the `.dmg` and drag Aurora Viewer to Applications. The app is not
  notarized: the first time, macOS refuses it. Open System Settings › Privacy & Security and choose
  **Open Anyway**.

Each file has a `.sha256` beside it to check the download.

## What may surprise you

- **No automatic updates.** This build never checks for updates and never replaces itself with an
  official Aurora release. New test builds appear on this Releases page.
- **No support.** This is a research prototype. There is no crash or issue support, and the
  official Aurora project doesn't support it either: please don't report its problems to Aurora.
  It has no Report a bug button, and its crash window keeps the report on your computer. If it
  misbehaves, go back to the
  [official Aurora release](https://github.com/Aurora-Viewer/Aurora-Viewer/releases).
- **Settings are shared with official Aurora.** If you also use the official viewer on this
  computer, both read the same settings folder. Settings that only this build has (such as
  Distance Bands or the fog's Base) may go back to their defaults after you use the official
  viewer.
- **Platforms.** The macOS build runs on Apple Silicon Macs only (M1 or later), not Intel Macs.
  The Linux build needs a recent distribution (Ubuntu 24.04 or newer, or one of the same age).

## My Lights

My Lights is a set of photography lights you carry with you. You place, aim and shape them to light
a subject or a scene the way a studio photographer would: a key light on a face, a rim light to
separate a model from the background, a spot that throws a window pattern onto a floor. You don't
need to rez prims, edit scripts or have build rights on the land. Your lights are saved with your
account, so they're ready the next time you log in.

### Who can see them

- **Only you.** My Lights are drawn by your own viewer and nothing about them is sent to Second
  Life. Other people in the region don't see them, and they don't change the region or anyone's
  objects.
- **Your photos do show them.** A snapshot is a picture of your own view, so the lighting is in the
  photo, while everyone around you still sees the scene as it was.
- **They are saved on your computer,** with your account's other files, every time you change
  something.
- **Only My Lights** is a switch that turns off every other local light: lamps, prims and lights
  worn by others. The scene is then lit only by your lights plus the sun, the moon and the sky. It
  gives you a clean, controlled starting point, like closing the blinds in a studio.

### The two kinds of light

Every light is either an **omni** or a **spot**.

- **Omni** shines in every direction, like a bare bulb. It's good for fill light, glow around a
  subject, or warming a corner.
- **Spot** shines in a cone in one direction, like a stage light or a softbox with a grid. It's good
  for key lights, rim lights, pools of light on a floor, and projected patterns.

Every light also has a **placement**: it either follows you or stays fixed.

- **Worn** lights follow your avatar. Choose a body part (head, chest, a hand, a foot…) and set how
  far away the light sits, how high, and at what angle around you. Walk, pose or sit, and the light
  stays in the same place relative to you, like an assistant holding a reflector.
- **Fixed** lights stay at one spot in one region, like a light stand on a set. They wait there when
  you leave and come back on when you return.

You can switch a light between worn and fixed at any time, and it stays exactly where it is when you
switch. The list names each light by both: "Worn Spot: Key", "Fixed Omni: Fill".

### The My Lights window

Open it from the bulb button on the toolbar, or from the Photo menu. If another window covers it,
the toolbar button brings it to the front.

**At the top: switches for the whole set**

- **My Lights on** turns every light on or off at once, so you can compare with and without your
  lighting.
- **Only My Lights** hides every other local light (see above).
- **Show beacons** marks where your lights are in the world, even when this window is closed.
- **Light Preferences** opens the graphics setting for how many nearby lights your viewer draws.

**The list**

- **Active here** lists the lights that can shine where you are: your worn lights and the lights
  fixed in this region. **All** also lists the lights waiting in other regions.
- Worn lights are listed first, then the fixed lights here, then the ones in other regions.
- Each row has an on/off switch at its left. Click a row to select the light, and click it again to
  switch it on or off.
- At most eight My Lights can shine at once. If you have more, or your graphics settings allow
  fewer, the extra rows are dimmed and say why.
- **Add** makes a new light in front of you, and **Delete** removes the selected one.
- **Clear region** deletes every light that can shine here, and **Clear away** deletes the lights
  left in other regions. Both ask before deleting anything.

**The selected light**

- **Name** and **Color**.
- **Intensity** goes from -1 to 4. Below 0 the light takes light away. Up to 1 is the brightness an
  ordinary prim light can reach, and beyond that it goes up to four times brighter, which helps for a
  strong key light or to light a large space. On the slider, the first fifth covers -1 to 0 and the
  next two fifths cover 0 to 1.
- **Radius** is how far the light reaches, up to 20 m.
- **Softness** sets how gradually the light fades toward the edge of its reach. A low value gives a
  hard edge; a high value gives a gentle fade.
- **Edit in world** shows handles on the light itself (see below).
- **Look at** flies your camera to the light. Escape brings the camera back.

**Placement**

The section title shows whether the light is set to Follow or Fixed.

- **Worn lights:**
  - Choose the body part to follow.
  - Set **Distance**, **Height** and **Azimuth** (the angle around you), each up to 10 m.
  - Or use the **Head**, **Chest** and **Back** presets, which put the light 1.5 m out and 1 m up.
- **Fixed lights:**
  - Shows which region the light is fixed in.
  - Fine-tune its position with **Offset X / Y / Z**.
  - Or drop it in one click with **Place at camera** or **Place at camera focus**.

**Spot**

The section title shows whether the light is a spot or not.

- **Spotlight** turns the cone on or off. A spot you turn off keeps its aim and image for when you
  turn it back on.
- **Cast shadows** works for both kinds of light. Turn it off for a light that should shine through
  everything, such as a fill light; that also costs less to draw. An omni casts shadows only when ray
  tracing is on.
- **Aim at:**
  - Choose a body part for a worn spot to track. The beam then follows your head or hands as you
    pose.
  - Or choose **Fixed aim**, with Heading (the compass direction) and Pitch (up or down).
  - A spot that tracks a body part can be nudged off it with **Aim yaw** and **Aim pitch**.
- **Roll** turns the projected image around the beam, for example to tilt window bars.
- **Field of view** sets the width of the cone, from a narrow pin spot to a wide flood.
- **Focus** sets how sharp or soft the edges of the projected image are.
- **Ambiance** sets how much the spot also lights the area around its cone.
- **Projector image** sets what the spot projects. With no image, the cone is plain white. You can
  pick any texture or snapshot in your inventory, or one of five built-in images:
  - **Circle**: a hard round pool.
  - **Circle 40–50**: a soft-edged pool. This is the default for a new spot.
  - **Circle 50–70**: a softer, wider pool.
  - **Gobo window**: window-frame shadows.
  - **Test pattern**: a different colour in each quarter, useful for checking aim and roll.

### Working in the live view

**Beacons**

- Beacons show while the window is open, or anytime with Show beacons on. Each light shows a dot in
  its own colour, and a spot also shows a line along its beam, so you can see where it points.
- A light that's switched off shows a ring instead of a dot, so you can still find it.
- Click a beacon to select that light. Click it again to switch the light on or off.
- Right-click a beacon for a menu: **On**, **Edit in world**, **Delete…** and **Open My Lights**.

**Lights out of view**

A light that is off screen or behind you gets a marker at the edge of your screen, pointing toward
it. The marker shows the light's name and its distance. Click it to fly the camera to the light, and
press Escape to come back.

**Handles**

Edit in world gives the light the same handles you use to edit objects:

- **Arrows and planes** move the light. For a worn light, the distance, height and angle in the
  window update as you drag.
- **Rings**, holding **Ctrl**, turn a spot's beam.
- **Boxes**, holding **Ctrl+Shift**, change the light's reach and widen or narrow a spot's cone.
- **Escape** undoes the drag in progress, or ends editing.

**Changes show immediately.** Every slider and handle updates the light in the live view as you move
it, so you can light by eye, then take the photo.

### Not there yet

These items are on the list but not built:

- Saved lighting presets, and "rigs" (groups of lights switched together)
- A visible glow on a light that stands in for a lamp
- Grid snapping, and a position readout on the handles

## Credits

- **My Lights** is a port of the light rig from KStorm. It was written by chanayane for
  [AyaneStorm](https://github.com/AyaneStorm/ayanestorm) and extended by Kissmy Spicoli in
  [KStorm](https://github.com/kiss-spicoli/KStorm) with spots, fixed placement, boost,
  fixed aim and rigs.
- **Distance Bands** follows KStorm's feature of the same name, written by Kissmy Spicoli.
- This build is based on [Aurora Viewer](https://github.com/Aurora-Viewer/Aurora-Viewer).
  Full copyright and licence notices are in
  [NOTICE.md](https://github.com/kiss-spicoli/Aurora-Viewer/blob/@TAG@/NOTICE.md).

## Privacy

This fork runs no servers and collects no data. To use Second Life, the viewer sends your login
details and activity to Linden Lab's servers; Linden Lab's
[privacy policy](https://lindenlab.com/privacy) covers this. GitHub hosts this page and has its own
privacy policy.
