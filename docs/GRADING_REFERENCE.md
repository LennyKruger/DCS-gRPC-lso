# Grading and outcome reference

LSO produces a project training score. It is never a USN/USMC certification or an official LSO
grade. Every executable rule below is labelled `OFFICIAL` or `PROJECT-DERIVED`.

## Sources and provenance

`OFFICIAL` references used for vocabulary and symbols:

- NAVAIR 00-80T-104, 1 May 2009, section 6.3.2 for qualification touch-and-go terminology,
  section 6.6.4 for foul-deck waveoff context, and section 11.4.1 for grade symbols;
- NAVAIR 00-80T-111, 15 December 2004, chapter 23 and cards A-5/A-9 for V/STOL phases and the
  human assessment of hover, cross, VL, power, attitude, spot and relative heading.

These publications do not prescribe this module's gate formulas, geometric thresholds, episode
sizes, V/STOL tolerances or V/STOL spot letters. Those rules are `PROJECT-DERIVED`.

## Structural result

The persisted result separates outcome, display grade, optional points, comment/cause, confidence,
completeness, grading version, cable estimate and DCS cable evidence.

An incomplete observation has grade `NC` and `points = null`. `WO?` means a go-around/waveoff was
observed but its initiator was not proven. The initiator is only ever taken from the DCS landing
quality mark: `GRADE:WO` gives `WO` (ordered by the LSO), `GRADE:OWO` gives `OWO` (own waveoff);
the module never invents either, nor a WOP. DCS writes the mark only for a pilot who has checked
in with the ship's ATC; without the check-in it writes `GRADE: NC : No proper communications` as a
plain comment event the module does not receive, and the pass stays `WO?`.

A recognisable final that never rolled out on the centreline (no groove entry) is a pattern
waveoff, `WO(P)`, `points = null`, whatever its gate readings say. The gates of such a pass were
captured in a turn and do not describe an approach (18 September 2026, 20:30).

A deck contact after a DCS waveoff call (a trap, a bolter or a touch-and-go with a correlated
touchdown event) is graded on the approach flown like any other pass: a human LSO may overrule
the DCS call, so the DCS mark never changes a graded pass. The grade reason records that DCS
called a waveoff. Only a bolter decided from geometry alone, with no touchdown event at all, is
refused when DCS says waveoff (confirmed live, 5 September 2026).

## Gates

`PROJECT-DERIVED`, `project-derived-v1`:

| Gate | Distance | Acceptance |
|---|---:|---|
| 3/4 NM | 1,389 m | valid inbound bracket, ordered/fresh/skew-valid samples |
| 1/2 NM | 926 m | same |
| 1/4 NM | 463 m | same |

At threshold `x`:

```text
ideal_alt = base_alt + x * tan(aircraft_glide_slope)
gs_deg    = atan2(observed_alt - ideal_alt, x)
lineup    = atan2(lateral_offset, x)
```

Both bracket endpoints must be valid, in phase and lined up. A bracket gap above 300 ms, skew above
300 ms, or non-increasing DCS time invalidates the gate. Starting inside a gate records `Late` and
does not manufacture a historical observation. The three valid gate times must be strictly ordered.

## CATOBAR score

All numerical boundaries and point mappings in this table are `PROJECT-DERIVED`, retained from the
historical module/MOOSE-inspired model pending validation:

| Result | Rule | Points |
|---|---|---:|
| `OK` | all three gates valid; `abs(GS) < 0.5 deg`, `abs(LU) < 1.0 deg` | 4.0 |
| `(OK)` | no significant deviation; `abs(GS) >= 0.5 deg` or `abs(LU) >= 1.0 deg` | 3.0 |
| `--` | `abs(GS) >= 1.0 deg` or `abs(LU) >= 2.0 deg` | 2.0 |
| `C` | GS strictly below `-2.5 deg` at the quarter-NM gate or on any continuous sample inside 463 m; or, on three consecutive samples inside 463 m, sink rate `>= 8.0 m/s` or bank `>= 30 deg` | 0.0 |
| `B` | confirmed bolter, final covered (`final_coverage`) and none of the `C` conditions; a dangerous approach followed by a bolter is `C`, with the outcome still `Bolter` | 2.5 |
| `WO` | DCS LSO ordered a waveoff and the aircraft never touched the deck (`OFFICIAL` symbol, `PROJECT-DERIVED` points) | 1.0 |
| `OWO` | own waveoff named by the DCS LSO (`GRADE:OWO`), no deck contact | none |
| `WO?` | neutral waveoff/go-around, initiator unknown (no DCS mark) | none |
| `WO(P)` | pattern waveoff: a recognisable final with no groove entry, never rolled out on the centreline | none |
| `NC` | not counted: insufficient/invalid telemetry or unconfirmed trap | none |

A hook-up deck contact (`T&G (CQ)`) keeps the measured approach grade and never receives wire or
trap upgrades. The waveoff grades (`WO`, `OWO`, `WO?`, `WO(P)`) do not require coverage,
but the 1.0 point of a `WO` does: with incomplete coverage the symbol stays and no point is given; `OK`,
`(OK)`, `--`, `C` and `B` require the final to be covered (`catobar_final_coverage`,
`src/track.rs`): the continuous trajectory, from groove entry, comes inside 463 m with strictly
increasing times and no interval over 300 ms between two samples, wherever it starts; otherwise
the cause is `insufficient_coverage`. The point gates decide only for a report without a continuous
trajectory: 1/2 NM and 1/4 NM, plus 3/4 NM when it was captured after the groove entry or on a
Case III straight-in (`insufficient_gates`). V/STOL has its own coverage rule
(see "V/STOL experimental score").

`OFFICIAL`: `_OK_` is a documented grade symbol in NAVAIR 00-80T-104 section 11.4.1, and the 15 to
18 second groove is NAVAIR 00-80T-105 section 6.2.4.3. `PROJECT-DERIVED`: the automatic rule that
emits it (`grade_from_gates_with_reason_and_policy`, `compute_catobar_assessment_with_policy`).
`_OK_`, 5.0 points, is given to a pass already graded `OK` with no glideslope or lineup episode
and no grading AoA episode, no worsening trend (0.075 deg/s) and no oscillation (two reversals of
0.3 deg) over the last four seconds, every gate and every continuous sample within +0.4 / -0.3 deg
of glideslope and 0.5 deg of lineup (one isolated sample is forgiven on the continuous
trajectory, never on a gate), and a groove time of 15.0 to 18.0 s. A Case III straight-in is
exempt from the groove-time condition. The estimated wire never takes part; the former local
"wire 3 plus 15-18.99 seconds" Unicorn rule is disabled. A touch-and-go cannot receive `_OK_`; it
keeps the points of its measured approach grade, capped at `OK`. An approach whose outcome is
unknown (`approach only`) keeps its measured grade but receives no points.

The `OK`, `(OK)` and `--` rows of the table above are the historical three-gate model and still
decide a pass that has no continuous trajectory (`legacy_gate_only_grade`). Since the episode
grader (next section) a CATOBAR pass with a recorded
groove is graded from its episodes, and AoA does grade the T-45C, the F-14 and the F/A-18C: the
T-45C and F-14 bands were measured on the cockpit indexer on 14 September 2026
(`docs/AOA_CALIBRATION_REVIEW_2026-09-14.md`), the F/A-18C band is documented but not yet verified.
Power, wind, weight and LSO calls are still not scored.

## Episode grading (CATOBAR, continuous trajectory)

`PROJECT-DERIVED`. From groove entry to touchdown the glideslope, lineup and AoA series are cut
into episodes: a run of samples outside the target band, at least two samples long, ended by two
consecutive samples back inside it. Each episode carries a size, a zone and a correction verdict.

| Size | Glideslope | Lineup | AoA | LSO shorthand |
|---|---|---|---|---|
| small | 0.5 to 1.0 deg | 1.0 to 2.0 deg | donut plus a chevron ("slightly") | `(X)`, a little |
| medium | 1.0 to 2.5 deg | 2.0 to 3.0 deg | chevron alone ("fast", "slow") | `X`, moderate |
| large | 2.5 deg and above | 3.0 deg and above | more than 2.0 deg outside the on-speed band (`aoa_large_error_deg`) | `_X_`, gross |

The glideslope thresholds are the code's (`DeviationSizes` in `src/grading.rs`, adjustable in `lso.toml`, unchanged since the
episode grader was introduced); an earlier version of this table said 1.5 deg for gross. Lowering
it to 1.5 was tried on the 45 recorded passes on 15 September 2026 and moved one grade
(`docs/RECOVERY_REVIEW_2026-09-15.md`, section 8).

Three rules added on 15 September 2026 (`docs/RECOVERY_REVIEW_2026-09-15.md`, section 12), all
part of `CONVENTION`:

- **Gross AoA needs one second** (`aoa_large_min_duration_s`). A run of consecutive gross AoA
  samples shorter than one second is demoted to moderate, sample by sample; the episode keeps its
  length and its peak. In the cockpit: the chevron alone, 2 deg past the donut edge (F-14 below
  7.95 or above 12.8 deg, T-45C below 6.25 or above 10.75), held for a full second. Without it a
  single gross sample as the nose drops at touchdown made a three-second moderate episode gross.
- **The series end at the physical touchdown** (`series_ends_at_physical_touchdown`,
  `physical_touchdown_time`): the first ramp-zone sample with the aircraft within 1.2 m of the
  deck and its sink rate under 1.5 m/s after a descent of 2 m/s or more in the preceding second.
  The DCS touchdown event arrives 0.6 to 0.9 s after the wheels; the samples in between are
  rollout and are not graded. A pass still flying over the landing point is not cut.
- **The last 100 m are judged in height** (`near_deck_reference_distance_m`,
  `near_deck_equivalent_deg`): inside 100 m a glideslope deviation is sized as the angle the same
  height error would make at 100 m, so the thresholds above become 0.87 / 1.75 / 4.4 m of height
  and a foot of height at 5 m is no longer ten degrees. The height error is recovered with the
  denominator the trajectory really used, `max(x, 75 m)`. Lineup is not rescaled: the trajectory
  already computes it against `max(x, 150 m)`, so its thresholds mean 2.6 / 5.2 / 7.9 m of
  lateral error, constant from 150 m to touchdown.

Zones by distance to the landing point: START from groove entry to 926 m, MIDDLE to 463 m, IN CLOSE
to 150 m, RAMP the last 150 m. The correction verdict looks at what happened after the peak: good
(durable improvement within the zone's deadline, 3.0 s at the start down to 0.75 s at the ramp, and
back inside the band), average (real but late or incomplete improvement, or a series that ended at
touchdown before anything could be seen), poor (no improvement, worsening after an improvement, or
two or more reversals larger than the swing threshold: 0.3 deg for glideslope and lineup, 1.0 deg
for AoA under `CONVENTION`, because the computed AoA carries about 0.8 deg of spread). An AoA
episode shorter than one second is written to the report but does not grade.

Two scoring models exist behind `CatobarGradingPolicy` (`src/grading.rs`):

- **Weighted ladder** (`BASELINE`, `PROTOTYPE`): effective severity = corrected level (size, minus
  one for good, plus one for poor) times the zone weight (1.0 / 1.2 / 1.5 / 2.0). The pass grade
  is `OK` below 1.5, `(OK)` below 3.0, `--` otherwise, from the worst episode.
- **Convention table** (`CONVENTION`, the production default since 15 September 2026): the grade
  band of each episode is read from the written LSO convention (NAVAIR 00-80T-104 grade
  definitions, LSO NATOPS shorthand), on the same scale:

  | Deviation | Correction | START, MIDDLE | IN CLOSE, RAMP |
  |---|---|---|---|
  | a little | good | `OK` | `OK` |
  | a little | average | `OK` | `(OK)` |
  | a little | poor | `(OK)` | `(OK)` |
  | moderate | good | `OK` | `(OK)` |
  | moderate | average | `(OK)` | `(OK)` |
  | moderate | poor | `--` | `--` |
  | gross | good | `(OK)` | `--` |
  | gross | average or poor | `--` | `--` |

  "Good" in this table also requires that the axis came back inside its band; a gross excursion
  reduced to a moderate one and held there is an average correction. The serialized
  `effective_severity` is 1.0 (`OK`), 2.0 (`(OK)`) or 3.0 (`--`) plus a tenth per zone step (START
  0.0 to RAMP 0.3): the tenth never changes the grade, it makes the later of two episodes of the
  same grade the deciding one. `corrected_severity` and `zone_weight` are still written to each
  episode but take no part in the convention table. A deviation still open when the series ends
  (touchdown) reads as an average correction while
  `grading.catobar.corrections.benefit_of_doubt_at_touchdown` is `true` (the default, `lso.toml`),
  as a poor one when it is `false`. With `grading.catobar.aoa.cap_at_ok_parentheses = true`
  (default `false`), an AoA episode in the `--` band is moved to the `(OK)` band. The three cells where the
  weighted ladder disagreed with the convention were: moderate with average correction in close or
  at the ramp (ladder `--`, convention `(OK)`), a little with poor correction in close or at the
  ramp (ladder `--`, convention `(OK)`), and gross with good correction at the start or middle
  (ladder `(OK)`, convention `--` unless back in the band).

`lso grade-ab <reports>` prints both models and every intermediate step per recorded pass. The
comparison on 44 recorded passes is in `docs/GRADING_CONVENTION_PROTOTYPE_2026-09-15.md`.

## Commanded hook state

`PROJECT-DERIVED`, validated on the 2026-09-02/03 live corpus. The external draw argument
(`25` on F/A-18C and T-45, `1305` on all F-14 variants; `0` = up, `1` = down) is the *animated*
hook position: on a real trap it drops into the up band 0.5-1.4 s before `RunwayTouch` and returns
1.7-6.5 s later. The commanded state is therefore latched from the latest stable run (at most 3 s,
at least 5 samples spanning 0.5 s, all in one band) of in-groove samples that ends 1.5 s before the
earliest contact evidence (touchdown event or deck-threshold crossing). Modules without a validated
argument, unstable baselines and mixed bands stay `unknown`, which keeps today's conservative
behaviour. The persisted `hook_observation.baseline_*` fields show the window that was used.

## Arrest confirmation

An arrested outcome is confirmed by, in order of preference: a DCS `WIRE#`; a complete hook
transient correlated with a cable crossing (below); or `PROJECT-DERIVED` deck kinematics, validated
on the same corpus: the carrier-relative horizontal displacement over a one-second window falls to
6 m/s or less and stays below 8 m/s for two consecutive seconds, starting within eight seconds of
contact, inside the run-out band (-160 m to +60 m along the deck) with no telemetry gap above
300 ms. The arresting cable pulls the aircraft back at 10-15 m/s for about 1.5 s before it settles,
which is why the rule looks for any qualifying window rather than the first slow sample. Bolters and
hook-up touch-and-go passes leave the deck at 45-60 m/s and never qualify. Kinematics confirm the
arrest only; they never name a wire, so the outcome reads `Arrested (wire unknown)` and
`arrest_evidence: kinematic`. Deck contact without any of the three proofs stays
`unconfirmed_arrest` / `NC`.

## Wire evidence

`PROJECT-DERIVED` estimation continuously records when the transformed hook crosses each finite
pendant while the aircraft is in the groove. A crossing is rejected if the hook is outside the cable
endpoints, more than 3 m vertically from the cable, or the telemetry bracket exceeds 300 ms. This
prevents an overhead or high-altitude crossing of an infinite cable plane from suppressing the real
deck crossing.

Three methods name the wire, tried in this order, each running only when the previous one named
nothing:

1. **Hook transient.** The last valid crossing no more than 200 ms before a complete external hook
   transient: stable down (`raw >= 0.8`) for at least 0.2 s, deflected (`raw <= 0.7`) within 2 s of
   the touchdown reference, then recovered to down within 8 s. A transient with no crossing in
   that window (the deflection came before the first crossing, or more than 200 ms after the
   last) is a non-answer, not a verdict: its timings are kept in `wire_estimation`
   (`hook_deflection_time_dcs`, `hook_recovered_time_dcs`, `correlation_lag_ms`) and the next
   method runs.
2. **Stop position.** On a hook-down pass whose deck kinematics confirmed the stop, and for a
   type with a measured run-out (`arresting_run_out_m`, 87 m on every F-14 variant), the crossing
   whose aircraft position lies within 6 m of `stop + run_out`; reason `stop_position_run_out`,
   medium confidence.
3. **Crossing selection.** The earliest crossing at or after the arrest deceleration onset, else
   the last crossing before the touchdown reference, provided the reference is within 300 ms of
   the onset (or of that crossing when no onset was seen); reason `continuous_hook_plane_crossing`,
   or `hypothetical_hook_up_plane_crossing` on a hook-up pass.

A stable hook-up value, a transition that does not recover and stale samples leave method 1
silent; geometry without any of the three produces no estimate.

`wire_dcs` is parsed independently from LQM text and remains authoritative whenever present. The
estimate is the labelled fallback when DCS supplies no wire, including a recovery supervised by a
human LSO. `wire_divergent` remains true when both sources exist and differ. A completed correlated
estimate can confirm an arrested trap for scoring; a touchdown event or cable-plane crossing alone
cannot.

## V/STOL experimental score

Everything in this section except the cited doctrinal vocabulary is `PROJECT-DERIVED` and
experimental. It must not be represented as NAVAIR scoring.

Phase 1 activates only AV-8B NA on Tarawa, with `intended_spot = 7.5`. The active geometric catalog
contains only calibrated spot 7.5, so `actual_nearest_spot` is independently selected as 7.5 when a
touchdown position exists. Spots 7 and 8 are explicit future catalog candidates; they are neither
active nor scored until live calibration is available.

Since `project-derived-v8` the V/STOL grade is a grading by episodes (`vstol_assessment`,
`src/vstol_grading.rs`): the CATOBAR episode engine and convention table, applied to each part of
the recovery, without AOA. Every size below is `PROJECT-DERIVED`; no human flight has calibrated
them yet. They are the built-in values: the `[grading.vstol]` tables of `lso.toml` can change them.

| Part | Graded | Small / moderate / gross |
|---|---|---|
| Groove | glideslope and lineup, from the roll-out (Case I) or the straight-in entry (Case III) to abeam spot 7.5, over the stern to the ramp, or to the start of the hover, cross or descent | CATOBAR sizes, no `RAMP` zone |
| Hover abeam | height against 120 ft above the water | 3 / 6 / 12 m |
| Hover abeam | position fore and aft of abeam the spot | 5 / 10 / 20 m |
| Hover abeam | distance from the port approach axis | 5 / 10 / 15 m |
| Cross | height against 50 ft above the deck | 3 / 6 / 12 m |
| Cross | position fore and aft of the spot | 5 / 10 / 20 m |
| Over the stern, level over the deck | height of the pilot's eye against 50 ft above the deck | 3 / 6 / 12 m |
| Over the stern, level over the deck | distance from the tramline | 5 / 10 / 15 m |
| Over the stern, hover over the spot | height of the pilot's eye against 50 ft above the deck | 3 / 6 / 12 m |
| Over the stern, hover over the spot | distance from spot 7.5 | 5 / 10 / 15 m |
| Vertical descent | horizontal distance from the touchdown point | 2 / 4 / 8 m |
| Touchdown | sink rate at the contact | 2 / 3 / 4 m/s |
| Touchdown | drift at the contact, after a vertical descent only | 0.5 / 1 / 2 m/s |
| Touchdown | distance from spot 7.5 | 1 / 3 / 5 m |

Offset to port, the glideslope reference is the 3 degree slope to 120 ft abeam the spot. Over the
stern it comes down to the pilot's eye 50 ft above the deck at the ramp (`OFFICIAL` height, NAVAIR
00-80T-111 section 6.5.2.1), with no deviation read between 3 degrees (the manual) and 3.5 degrees
(the optical landing system of the DCS Tarawa); the level flight over the deck and the hover over the
spot are then graded in place of the hover abeam and the cross (`project-derived-v10`). Level flight
between 300 ft and the slope is on reference on both. The lineup reference is the approach axis the
aircraft flew, offset to port or over the stern on the tramline (both `OFFICIAL`, NAVAIR
00-80T-111 sections 6.3 and 6.5.2): the one with the smallest worst lineup angle between 463 and 50 m
astern of the spot, the port one on a tie; an aircraft 3 degrees or more off both is read from the one
whose slope it followed best (`PROJECT-DERIVED`,
`vstol_assessment.approach_axis`). Each touchdown value is a single reading: small reads `OK`,
moderate `(OK)`, gross `--`. The worst episode or reading decides, and the points follow the grade: `_OK_`
5.0, `OK` 4.0, `(OK)` 3.0, `--` 2.0, `WO` 1.0, `C` 0.0 (`OFFICIAL` scale, NAVAIR 00-80T-111
section 16.7).

- `C`: a CATOBAR Cut in the last 463 m of the groove, or a contact at 5 m/s of sink rate or more.
- `_OK_`: landed, no episode, the groove inside the `_OK_` band, every touchdown reading under its
  small size. No groove-time condition.
- A contact followed by a departure is graded on its groove only, capped at `OK`. A waveoff takes
  `WO`, `OWO` or `WO?` from the DCS mark, as in CATOBAR.
- The groove is graded at any height; a final flown above 500 ft all the way reads `--` at best
  (`PROJECT-DERIVED`).
- An unsteady hover, or one held away from its station, is graded as such. A phase that was not flown
  is not graded. Points are withheld with the cause
  `insufficient_coverage` when the groove is not covered down to 463 m or has an interval over
  300 ms, when a capture gap hides or cuts a phase, or when the contact or the spot distance was not
  measured; `vstol_assessment.cause` names the reason.

The three gates are measured and shown, and decide nothing. The spot letter is shown (A under 1 m,
B under 3 m, C under 5 m, otherwise D) and adds no bonus. The grade used up to
`project-derived-v7`, the mean of the three gates plus a spot bonus, stays in `vstol_gate_grade` for
comparison only. The full specification is in [VSTOL.md](../VSTOL.md).

The 15 m zone around 7.5 records entry/presence/exit for information only. It never creates a
penalty or `foul deck` result.

The exact Tarawa event behaviour, spot geometry, wire accuracy, hook polarity and VL/RVL boundaries
remain live-validation items. Raw touchdown horizontal speed and raw hook values are retained so
those decisions can later be made without rewriting history.
