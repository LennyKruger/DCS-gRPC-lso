# AV-8B / LHA Tarawa V/STOL support

This branch keeps the native CATOBAR path intact and adds a separate recovery path for:

- Aircraft: `AV8BNA`
- Carrier: `LHA_Tarawa`

Pilots can read the grading in [notation-harrier.html](notation-harrier.html) (French, illustrated,
provisional values).

## Geometry

- AV-8B reference: pilot station projected vertically onto the calibrated ground-contact plane: `(3.43, -1.89645, 0.0)` m aircraft-local.
- Tarawa spot 7.5: `(-3.10, 19.95, -64.81)` m carrier-local.
- V/STOL approach axes, both parallel to the Tarawa BRC and equally valid (see "Approach axis"):
  - offset to port: `27.24 m` port of ship centerline (18 m half deck width + 9.24 m AV-8B wingspan);
  - over the stern on the tramline: straight in to spot 7.5, `20.71 m` to starboard of the port axis for the aircraft origin.
- Ideal glide slope, offset to port: `3.0°` to `120 ft` above water at the 7.5 longitudinal station, the hover reference.
- Ideal glide slope, over the stern: `3.0°` to `3.5°` to the pilot's eye `50 ft` above the deck at the ramp, then level (see "Over the stern").
- Ramp (stern edge of the flight deck): `59.29 m` astern of spot 7.5, from the DCS ship file (`X_tail`).
- Pilot's eye: `0.703 m` above the aircraft origin, `2.60 m` above the ground-contact plane, from the DCS aircraft file, nose level.
- AV-8B target AoA for trace colouring: `10–12°`. AoA is not part of the numeric V/STOL grade.

## Recovery grading

Since `project-derived-v8` the V/STOL grade is the grading by episodes described below
(`vstol_assessment`): the grade, the points, Discord, the PNG and SQLite come from it. Points
follow the grade, as in the V/STOL LSO grading criteria of NAVAIR 00-80T-111 section 16.7:

- `_OK_` = 5.0
- `OK` = 4.0
- `(OK)` = 3.0
- `--` = 2.0
- `WO` = 1.0
- `C` = 0.0

The spot 7.5 letter is still shown (A `< 1 m`, B `1–<3 m`, C `3–<5 m`, D `>=5 m`) but adds no
bonus: the distance from the spot is one of the touchdown readings. The three gates (3/4, 1/2 and
1/4 NM) are measured and shown; they no longer decide the grade or whether the pass is graded.

### Former grade (comparison only)

Up to `project-derived-v7` the grade was the mean of the three gate scores (`OK` 4, `(OK)` 3,
`--` 2, `C` 0) plus a spot bonus (A `+1.00`, B `+0.75`, C `+0.50`, D `+0.00`), capped at 5.0, the
grade read from the points, with no `_OK_`. The report keeps it in `vstol_gate_grade` for
comparison while human flights calibrate the episodes; nothing reads it.

## Touchdown

The touchdown is the correlated DCS `Land`/`RunwayTouch` event, accepted within 200 m of the nearest
active spot (`touchdown_basis = "dcs_event"`). DCS does not always send it: in an AI capture on
21 December 2026 only two of eight landings did. Without it, the landing is read from the aircraft
resting on the deck after groove entry: the ground-contact plane stays within 1 m of the deck,
inside a 0.2 m height band, within 18 m of the ship's centerline, for 2 s with no capture gap over
300 ms. The contact is the first sample of that rest (`touchdown_basis` and `cause` =
`settled_on_deck_without_dcs_event`). DCS lets an AI AV-8B that reaches the deck fall through it
and puts it back on it 6 to 10 s later: the contact is then the sample where the aircraft reached
the deck (`vstol_phases.deck_fall_through`). It gets the same admission, spot reading and points
as an event, and the recording stops 10 s after the start of the rest.

A hovering aircraft is not leaving the ship: while it stays within 60 m above the deck and 600 m of
the spot, and is either within 10 m/s of the ship or getting closer to the spot, a distance to the spot that has grown by more than 150 m does not
close the pass as a waveoff, nor turn a landing into a touch-and-go. These thresholds are `PROJECT-DERIVED`, set on AI
landings, and not yet flown by a human pilot.

## Phases after the last gate

The JSON report of a V/STOL pass carries a `vstol_phases` block (`src/vstol_phases.rs`). The
grading by episodes below grades the phases it finds. Discord and the approach PNG show it as one line per phase, with no
grade symbol, and the PNG adds a top view of the track in the ship's frame, from the arrival in
slow flight by the ship to the contact, coloured by phase. Nothing of it goes to SQLite.

| Phase | What is measured |
|---|---|
| `approach` | from groove entry to the next phase: duration only, glide slope and lineup stay in `trajectory_deviations` |
| `hover_abeam` | duration, altitude above the water, position against the spot, fore-and-aft and lateral excursions, highest speed relative to the ship |
| `cross` | duration, height above the deck, fore-and-aft drift and excursion |
| `level_over_deck` | over the stern, from the ramp to the hover over the spot: duration, height of the pilot's eye above the deck, distance from the tramline, highest speed relative to the ship |
| `hover_over_spot` | over the stern: duration, height of the pilot's eye above the deck, position against the spot and distance from it, highest speed relative to the ship |
| `vertical_descent` | hold over the landing point, start height, mean and highest sink rate, drift |
| `touchdown` | speed relative to the ship, then sink rate, drift along and across the tramline and relative heading just before the contact |

`level_over_deck` starts at the last crossing of the ramp, at most 10 m from the tramline, and needs a
hover or a vertical descent after it: a rolling landing has none. `hover_over_spot` is held within 30 m
of the spot, at 2 m/s or less for 2 s, and starts once the aircraft is down to 0.5 m/s: a slow creep up
to the spot still belongs to the level flight. A pass offset to port has neither, and a pass over the
stern has no `hover_abeam` and no `cross`; Discord and the PNG show the two that belong to the approach
graded.

A phase that cannot be determined is left out and named in `absent_phases` with the reason. The
detection thresholds are in `criteria`; they are `PROJECT-DERIVED` and were set on a simulated pass.
The manual's 120 ft abeam and 50 ft above the deck (NAVAIR 00-80T-111 section 6.3), and the eye 50 ft
above the deck over the stern (section 6.5.2), are in `manual_references` for comparison only. `series` holds the samples the measurements come from.

## Approach axis

NAVAIR 00-80T-111 knows two approaches: offset to port, then a hover abeam the spot and a cross
(sections 6.3, 6.5.2 and 6.6), or over the stern on the tramline, as at night without NVGs (sections
6.3 and 6.5.2.1). The groove lineup is measured from the one the aircraft flew
(`project-derived-v9`), and its slope from the one of that approach (`project-derived-v10`). LSO reads
the axis from the trajectory: it cannot know whether the pilot wears NVGs, so neither the
night nor the ordered case decides, and neither approach is penalised.

- The axis kept is the one with the smallest worst lineup angle between 463 m and 50 m astern of
  abeam the spot. Farther out the two read alike; nearer, the aircraft may already be crossing. The
  port axis stands on a tie, or when nothing was measured there. A sample more than 10° from both
  axes is graded from neither, and does not count.
- The whole groove is then graded from that axis, including the limit of 10° beyond which a sample is
  not graded.
- An aircraft that stayed between the two, or changed axis late, is graded from the nearest one: the
  way across reads as a lineup deviation. When it held neither, 3° or more off both (7.9 to 12.9 m to
  starboard of the port axis), the lineup no longer tells which approach was flown and the slope it
  followed best decides (`project-derived-v11`); the lineup alone still reads `--`.

`vstol_assessment.approach_axis` holds the axis, the reason and the worst angle from each axis. The
gates, `trajectory_deviations` and `datums` of the report, and the former gate grade, stay measured
from the port axis; Discord, the PNG and the pilot notes show the axis kept.

The criterion is `PROJECT-DERIVED` and has only been tried on simulated passes.

### Over the stern

- **Slope.** The V/STOL OLS brings the pilot to the ramp with the eye about 50 ft above the deck
  (section 6.5.2.1). The manual sets it at 3°, the DCS Tarawa at 3.5° (`GT.OLS`). The two are 12 m apart
  at 3/4 NM, 3.5 m at 1/4 NM, and meet at the ramp; between them the aircraft is on reference. Level
  flight at 300 ft or more until the slope is met is on reference too, as on the port axis. The groove
  ends at the ramp.
- **Over the deck.** The pilot flies level along the tramline, stops over the spot with the eye 50 ft
  above the deck (section 6.5.2.4), then descends: `level_over_deck` and `hover_over_spot` are graded
  in place of the hover abeam and the cross.
- **Offset to port, the slope stays 3° to 120 ft abeam the spot** (section 6.3), in Case III as in
  Case I. A pilot who follows the ball down to the ramp is then low, down to `C`: the ball leads over
  the stern.

On simulated passes: on the 3.5° ball or at 3°, `_OK_`; aimed at 120 ft over the spot, 5 m high at the
ramp, `--`; the eye at 40 ft at the ramp, `(OK)`; at 34 ft, `C`; 12 m off the tramline all the way,
`--` on either side. LSO does not know the pitch: with the nose 8° up, the eye is about
0.5 m higher than it reads.

## Recovery case

The `recovery_case` block of the report grades nothing. On the Tarawa its NATOPS reading follows
NAVAIR 00-80T-111 (sections 6.3.1, 6.4.1 and 6.5.1): Case 3 below 1,000 ft or 5 NM, or at night
without night vision devices; otherwise Case 1 from 3,000 ft and 5 NM, Case 2 in between, by day or
with the devices. LSO cannot know whether the pilot wears them, so a night in better weather reads
`indeterminate`, with both answers in `natops.night_readings`. `flown_approach` says whether the
graded groove came from a pattern (`overhead_pattern`) or a long final (`straight_in`); the night by
itself contradicts neither. The case shown on Discord and the PNG is ED's rule for the DCS Marshal,
whatever the ship; when darkness alone makes it Case III, the case allowed with the devices follows:
"Case III (night), or Case I with NVG".

## Grading by episodes

The JSON report carries `vstol_assessment` (`src/vstol_grading.rs`, policy `vstol-episodes-v6`),
the production V/STOL grade since `project-derived-v8`. It was switched on by user decision on
21 December 2026, before any human flight; only AI landings and simulated passes have exercised
it. `lso grade-ab` replays it for every V/STOL report, in a table of its own, next to the recorded
grade.

- **Groove**: from the roll-out (Case I detector) or a straight-in arrival (Case III detector) to
  abeam spot 7.5, over the stern to the ramp, or to the start of the hover, the cross or the descent if one comes first. If
  the aircraft passed abeam the spot before (the AI flies over the ship at 800 ft before its
  pattern), the later groove is the one graded. Graded like CATOBAR on glideslope and lineup,
  without AoA and without a `RAMP` zone: `START` beyond 926 m, `MIDDLE` to 463 m, `IN CLOSE` in the
  last 463 m. Offset to port, the reference is the 3° slope to 120 ft abeam the spot; above it the
  aircraft is high, and in level flight between 300 ft and that slope it is on reference. The slope
  over the stern and the lineup reference are described above ("Approach axis"). The samples must
  come inside 463 m with no interval over 300 ms between two captures; the three gates are measures
  only. The groove is graded at any height; one flown above 500 ft all the way reads `--` at best. A
  last turn finished above 600 ft, up to 1,100 ft, is looked for only when there is no lower one. A
  pass over the ship followed by a departure is not the final.
- **Hover** (`hover_abeam`): the aircraft held slow to port of the spot, from 30 m astern of it to
  anywhere ahead near the deck; an unsteady hover, or one held farther to port, is graded too. Height against 120 ft above the water (3/6/12 m), position fore and
  aft of abeam the spot (5/10/20 m), distance from the port axis (5/10/15 m).
- **Cross**: height against 50 ft above the deck (3/6/12 m), position fore and aft of the spot
  (5/10/20 m).
- **Level over the deck** (`level_over_deck`, over the stern): height of the pilot's eye against 50 ft
  above the deck (3/6/12 m), distance from the tramline (5/10/15 m).
- **Hover over the spot** (`hover_over_spot`, over the stern): from the first stop over the deck, even
  short of the spot. Height of the pilot's eye against 50 ft
  above the deck (3/6/12 m), distance from the spot (5/10/15 m). These sizes are those of the hover
  abeam and the cross, so that the same error reads the same on either approach.
- **Vertical descent**: horizontal drift from the touchdown point (2/4/8 m).
- **Touchdown**, three single readings sized like a deviation left at the end of the pass (small
  `OK`, moderate `(OK)`, gross `--`): sink rate at the contact (2/3/4 m/s), drift at the contact
  (0.5/1/2 m/s, only after a vertical descent) and distance from spot 7.5 (1/3/5 m).

Each phase is graded by the CATOBAR episode engine on its samples: a deviation still there when
the pilot leaves the level flight, the hover or the cross was not corrected; one still there at the contact had no
time left. A phase that was not flown is not graded; a phase hidden by a capture gap, or
holding one over 300 ms, takes the points away, and so does a contact or a spot distance that was
not measured; the report's `cause` is then `insufficient_coverage` and `vstol_assessment.cause`
names the reason. The worst of the groove, the phases and the readings decides. Points follow the
grade (see "Recovery grading"); the spot letter stays shown, without bonus. `C`: the CATOBAR Cuts in the last 463 m of the
groove, or a contact at 5 m/s of sink rate or more; never for the hover. `_OK_`: no deviation
anywhere, the groove inside the `_OK_` band, every reading under its small size (so on the spot
within 1 m); no groove time. Every value is `PROJECT-DERIVED` (user decisions of 21 December
2026, and the reuse above for the two phases over the stern); the heights of NAVAIR 00-80T-111
sections 6.3 and 6.5.2 are references, not tolerances.

The sizes above, the hard-landing limit and the correction times of the phases can be changed in the
`[grading.vstol]` tables of [lso.toml](lso.toml), by hand or with
[tools/reglages-lso.html](tools/reglages-lso.html). The two phases over the stern follow the hover and
the cross. The correction times, Cuts and `_OK_` band of the groove, the choice of the axis and the
references stay built in. `lso --config <file> grade-ab <reports>` shows what a file changes on
recorded passes.

## Rendering

V/STOL uses its own two-panel renderer and Tarawa assets:

- `img/tarawa-vstol-recovery-side.png`
- `img/tarawa-vstol-recovery-top.png`
- `img/tarawa-vstol-pattern-top.png`

The side and top recovery sprites use the same displayed longitudinal scale and are independently anchored to the calibrated 7.5 reference. For a pass graded over the stern, the guides of the top view go through the 7.5 marker instead of the port axis, and those of the side view converge on the ramp, around the two slopes, then run level to the spot. The CATOBAR renderer and carrier assets remain on their original branch.

## Production cleanup

Calibration/debug tooling is intentionally not included in this production source tree. The normal CLI remains the original `run` / `file` workflow.
