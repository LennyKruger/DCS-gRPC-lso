# LSO Changelog

This file records user-visible changes. The crate version is `0.5.0` on the integration lineage
(the first number after both the `astra-review` 0.4.0 line and the refonte 0.2.0 line); changes
since the `0.2.0` tag are listed under Unreleased.

## Unreleased

### Changed

- V/STOL: passes that lost their points, or a part of their grade, for what the pilot flew are now
  graded; `GRADING_VERSION` `project-derived-v13`, `VSTOL_GRADING_POLICY` `vstol-episodes-v6`. The
  same grades come out of `grade-ab .ignore`. Tried on simulated passes only.
  - The groove (`replay_vstol_groove`, `src/track.rs`) is graded from its entry at any height, and its
    coverage counts every valid capture. Why: a sample left out above 500 ft or beyond 10° of the axis
    read as a capture gap, although nothing was missing.
  - A last turn finished between 600 and 1,100 ft is found when there is no lower one; it was `NC`.
  - A pass over the ship followed by a departure never stands for the final.
  - An unsteady hover, or one held away from its station, is recognised and graded, offset to port and
    over the stern; so is a cross flown ahead of the spot by an aircraft that landed (`find_hover`,
    `find_spot_hover`, `find_cross`, `src/vstol_phases.rs`). They used to be reported absent, at no
    cost.
- V/STOL: a final flown above 500 ft all the way reads `--` with its points instead of `NC`;
  `GRADING_VERSION` `project-derived-v12`, `VSTOL_GRADING_POLICY` `vstol-episodes-v5`. Why: the 500 ft
  guard left no groove sample to grade, although the pass was seen from end to end.
  `replay_vstol_groove` (`src/track.rs`) measures it on the samples above the guard, unless the
  aircraft flew away afterwards (a pass over the ship, not the final). New JSON:
  `vstol_assessment.groove.ceiling_ft` and `flown_above_ceiling`. `grade-ab .ignore` reads the same
  grades. Tried on simulated passes only.
- V/STOL at night: when darkness alone orders Case III, Discord and the PNG name the case an aided
  pilot may fly, "Case III (night), or Case I with NVG" (`RecoveryCaseReport::label`,
  `src/recovery_case.rs`). Why: LSO cannot know whether the pilot wears night vision devices. JSON and
  SQLite are unchanged.
- `tools/reglages-lso.html` and `notation-appontage.html`: the drawn logo of the header is replaced
  by the Albatross emblem, embedded so that both pages still work offline as single files. The notice
  now draws its aircraft with the F/A-18 outlines of the settings page.
- V/STOL: an aircraft that held neither approach axis is read from the one whose slope it followed;
  `GRADING_VERSION` `project-derived-v11`, `VSTOL_GRADING_POLICY` `vstol-episodes-v4`. Why: over the
  stern, 12 m kept to port of the tramline left the port axis nearest, whose higher slope turned the
  pass into a `C`, while the same error to starboard read `--`. When the lineup error is gross (3°)
  from both axes, `ApproachAxisChoice::settled_by_slope` (`src/vstol_grading.rs`) keeps the smallest
  worst slope error up to the ramp. A pass that held one axis reads as before; `grade-ab .ignore` is
  unchanged. Tried on simulated passes, and read live on three AI approaches that did not land.
- V/STOL recovery case (no grade reads it): the NATOPS diagnostic of a V/STOL ship follows NAVAIR
  00-80T-111 (`natops-vstol-minima-v1`, `NatopsRule`, `src/recovery_case.rs`). Why: the carrier rule
  called every night Case III, while the V/STOL manual does so only without night vision devices,
  which LSO cannot know. Such a night now reads `indeterminate` with both readings in
  `natops.night_readings`; below 1,000 ft or 5 NM it stays Case III, and the day reads as before.
  `recovery_case.flown_approach` and its SQLite column are now filled for V/STOL, from the entry of
  the graded groove (`classify_vstol_flown_approach`, `src/flown_approach.rs`), and the mismatch
  diagnostic no longer follows the night alone on that ship. `lso weather --carrier` picks the rule
  from the ship type, and `lso groove-ab` shows the approach flown for V/STOL. ED's rule, the
  displayed case and the CATOBAR output are unchanged.
- V/STOL over the stern: own glide slope and own phases; `GRADING_VERSION` `project-derived-v10`,
  `VSTOL_GRADING_POLICY` `vstol-episodes-v3`. Why: the only slope was 3° to 120 ft abeam the spot, so
  a pass that followed the ship's optical landing system over the stern read `C`, and nothing flown
  above the deck before the descent was graded. `GrooveSlope` (`src/vstol_grading.rs`) now comes down
  to the pilot's eye 50 ft above the deck at the ramp (NAVAIR 00-80T-111 §6.5.2.1), where the groove
  ends. No deviation is read between 3° (the manual) and 3.5° (`GT.OLS` of the DCS Tarawa). The ramp
  (59.29 m astern of the spot), that angle and the pilot's eye (0.703 m above the aircraft origin)
  come from the DCS files (`src/data.rs`). `detect_phases` (`src/vstol_phases.rs`) finds
  `level_over_deck` and `hover_over_spot`, graded in place of `hover_abeam` and `cross` with their
  tolerances. Discord, the PNG (guides, phase lines, top view), the pilot notes and the French
  reasons follow. New JSON: `vstol_phases.level_over_deck`, `hover_over_spot`, `deck_geometry`,
  `vstol_assessment.groove.slope`. The approach offset to port is unchanged: same grades on
  `grade-ab .ignore` (45 AI reports) and byte-identical PNGs. Tried on simulated passes only.
- V/STOL: the groove lineup is measured from the approach axis the aircraft flew, offset to port or
  over the stern on the tramline; `GRADING_VERSION` `project-derived-v9`, `VSTOL_GRADING_POLICY`
  `vstol-episodes-v2` (user decision, 28 December 2026). Why: a clean Case III pass over the stern,
  as flown at night without NVGs (NAVAIR 00-80T-111 §6.5.2.1, §6.6), was more than 20 m from the only
  reference and read `--` for a gross lineup error. `ApproachAxisChoice` (`src/vstol_grading.rs`)
  keeps the axis with the smallest worst lineup angle between 463 and 50 m astern of the spot, the
  port one on a tie or without a measurement; `replay_vstol_groove` (`src/track.rs`) then grades the
  whole groove from it, 10° guard included. Neither the night nor the ordered case decides. New JSON
  block `vstol_assessment.approach_axis` (axis, reason, worst angle from each axis); `gate_deviations`,
  `trajectory_deviations`, `datums` and `vstol_gate_grade` stay measured from the port axis. The gates
  on Discord and the PNG, the pilot notes and the PNG top view follow the axis kept, with a mention
  when it is the tramline. `lso grade-ab` gains an `approach axis` column in its V/STOL table. No grade
  changes on `grade-ab .ignore` (45 AI reports, all on the port axis). Tried on simulated passes only.
- Case III AV-8B passes added to `src/vstol_simulation.rs` (`CaseThreePass`): both axes, offset at
  several distances, real lineup errors, OLS slope; two over-the-stern PNGs in
  `generate_vstol_chart_images`.
- V/STOL: a single invalid source reading inside a gate bracket is judged like any other short
  hole, as in CATOBAR: diagnostic when the two valid readings around it are at most 300 ms apart.
  Why: since `project-derived-v8` the V/STOL grade reads continuous series, not the gates.
  `assess_invalid_source_observation_coverage` (`src/track.rs`) no longer takes the gates; the
  test of the former gate rule is removed, the V/STOL one now expects `diagnostic_covered_short_gap`.
- V/STOL graded by episodes in production, `GRADING_VERSION` `project-derived-v8` (user decision,
  21 December 2026, before any human flight). `Track::finish` (`src/track.rs`) takes grade, points
  and reason from `vstol_assessment` (`src/vstol_grading.rs`, `verdict_effect =
  "production_grade"`): groove, hover, cross, descent and touchdown, worst episode decides, points
  follow the grade as in NAVAIR 00-80T-111 §16.7 (`_OK_` 5, `OK` 4, `(OK)` 3, `--` 2, `WO` 1,
  `C` 0). Why: the former rule averaged three gates plus a spot bonus, gave `OK` with 5 points and
  no `_OK_`, contrary to §16.7, and missed the hover, cross and descent. The spot letter stays
  shown without bonus (root `spot_bonus_points` now absent; Discord and PNG drop the `+pt`); the
  gates no longer decide coverage (no `insufficient_gates` in V/STOL); a pass the assessment could
  not observe (no groove entry, groove not covered, phase hidden by a gap, contact or spot not
  measured) gets `insufficient_coverage`, `vstol_assessment.cause` naming the reason. The former
  grade is kept for comparison in the new JSON block `vstol_gate_grade` (policy
  `gate-average-plus-spot-bonus-v7`). Pilot notes and `lso_notation_measured` write the V/STOL
  groove episodes in LSO shorthand (`src/tasks/record_recovery.rs`). `vstol_phases.verdict_effect`
  is now `phases_graded_by_vstol_episodes`; Discord field renamed `V/STOL phases (measured)`. CATOBAR
  grading unchanged. Simulation tests rewritten against the new grade, the former one asserted in
  `vstol_gate_grade`.
- Debrief PNGs restyled after the ESF website's Ouija Board and greenie board (`src/draw.rs`,
  new `src/draw/theme.rs`): navy page with a tactical grid, chamfered panels with bracket corners,
  a header with pilot, aircraft, outcome tag and a grade badge in the greenie board tone, one
  card per gate, an AoA legend, and a glow on the grade symbol only (a glow on the flown traces
  was tried and removed: it made the deviations harder to read). Labels read `4.0 PTS`/`NO PTS` instead of `Grade: … (… pts)`; gate, outcome and
  phase texts are unchanged. Text uses Orbitron and Manrope embedded from `fonts/` (SIL OFL,
  provenance in `fonts/README.md`), drawn with `ab_glyph` so glyphs keep their side bearing;
  `plotters` is built without its system-font backend, so the PNGs no longer depend on the fonts
  of the server, and `font-kit` and its dependencies leave `Cargo.lock`. The approach PNG is
  1 048 px wide; its plots stay 1 000 px, so the Tarawa sprite calibration is unchanged.
- Pattern PNG at the same scale on both axes (896 × 1 142 px, 152 px/nm) with its ¼/½/¾ NM rings
  at their true distance: the plot was about 14 % compressed along the ship's axis and the rings,
  drawn as pixel circles, were about 7 % too large across and 25 % too large along that axis. The
  ring labels now read `¼`, `½`, `¾`, ahead to starboard of the ship, away from a Case I circuit.
- New test `generate_vstol_chart_images` (`src/vstol_simulation.rs`) renders the V/STOL
  reference pass next to the CATOBAR images of `generate_chart_images` in `target/test-charts/`.
- CATOBAR: the continuous trajectory, not the point gates, decides whether a pass can be graded
  (`catobar_final_coverage`, `FinalCoverage`, `src/track.rs`; `src/grading.rs`). From groove
  entry, it must come inside 463 m with strictly increasing times and no interval over 300 ms
  between two samples; where it starts does not matter. A gate refused in the final turn (for
  example before a groove entry inside 1/2 NM) no longer makes the pass `NC`. A failure gives the
  new cause `insufficient_coverage` and a pilot reason naming where the recording stopped or the
  hole. The 1/4 NM gate Cut and the gate `_OK_` band apply only without a trajectory (old reports
  replayed); V/STOL keeps its three gates. New JSON block `final_coverage`
  (`src/tasks/record_recovery.rs`). User decision: a gate adds a way to lose a well-flown pass
  without adding information the trajectory does not already carry. No grade changes on
  `grade-ab .ignore` or on the `tests/recordings` replays.
- CATOBAR: a single invalid source reading bounded by two valid ones at most 300 ms apart stays
  diagnostic even when it falls inside a gate bracket; only V/STOL, graded on its gates, still
  blocks it there (`assess_invalid_source_observation_coverage`, `src/track.rs`). No local report
  is affected: no CATOBAR report holds a blocking invalid reading.
- Documentation aligned with the production CATOBAR grader. `CatobarGradingPolicy::CONVENTION`
  (`src/grading.rs`) has been the default since 15 September 2026: an episode's grade is read
  from the convention table (`convention_effective_severity`: size of the peak, correction
  quality, early or late zone) and no longer computed as "corrected level × zone weight"
  (1.0/1.2/1.5/2.0), which only `BASELINE`/`PROTOTYPE` keep for tests and `lso grade-ab`.
  AGENTS.md, primer.md, tasking-roadmap.md and `docs/HOW_GRADING_WORKS_PLAIN_LANGUAGE.md` still
  described the weighted score, "no gross AoA tier" and the pre-calibration AoA bands;
  `docs/GRADING_REFERENCE.md` still said that no automatic rule emits `_OK_` and that lineup is
  rescaled to 100 m near the deck. AGENTS.md also now describes the `WO`, `OWO` and `WO(P)` grades,
  a deck contact after a DCS waveoff call, and that the `WO` point needs complete coverage; its
  header no longer copies the last commit. Session history was removed from AGENTS.md, and its
  wire-estimate, arrest-evidence and hook-state text now matches the code (three wire methods, hook
  transient and deck kinematics confirm an arrest). No code or grading rule changed.
- The pilot-facing reason of a deviation still open when the pass ends no longer reads
  "correction réelle après le pic, mais tardive ou incomplète": no correction was observed, so it
  now reads "encore présent en fin de passe, sans avoir eu le temps de le corriger"
  (`episode_reason`, `src/grading.rs`). The grade is unchanged.
- A CATOBAR bolter is now checked for danger first: more than 2.5° low, or a sustained 8 m/s sink
  rate or 30° bank, inside 1/4 NM grades `C` (0 points) instead of `B` (2.5 points), with the
  outcome still `Bolter`. Missing every wire no longer earned more than a trap graded `--`, and
  the same approach was already a Cut on a trap or a touch-and-go. The checks are shared through
  `danger_cut_reason` (`src/grading.rs`). On the local reports one bolter of the 19 that carry a
  continuous trajectory changes (6 September 2026, 2.9° low at 73 m). V/STOL is unchanged.
- An approach whose outcome is unknown (`ApproachOnly`: the aircraft left the recording before any
  contact, waveoff mark or geometric departure) keeps its measured grade but no longer earns
  points, for CATOBAR and V/STOL alike: `grade_points` is absent and `points_eligible` false in
  the JSON, `points_awarded`/`points_eligible` are 0 in SQLite, Discord and the PNG read
  "(no points)". A crash or a disconnect on final could otherwise add points to a pilot's average.
  `grading_availability`, `cause` and `outcome` are unchanged (`src/track.rs`). A touch-and-go
  still earns the points of its capped grade; `docs/GRADING_REFERENCE.md` said otherwise and is
  corrected.
- Straight-in finals are now graded (phase 6 of
  `docs/CASE_RECOVERY_DETECTION_PLAN_2026-09-26.md`, decisions D3/D4). `CaseIIIGrooveDetector`
  (`src/track.rs`) runs beside the Case I roll-out detector, live and in replay: a continuous
  wings-level, inbound, on-centerline segment from beyond 2 NM enters the groove at 3/4 NM (the
  ball call), without any turn and without blocking on lineup quality; the first detector to
  confirm owns the groove. Such a pass sets `gate_deviations.case_iii_straight_in`, which always
  counts the 3/4 NM gate and grants `_OK_` on amplitude alone (no 15-18 s groove time,
  `src/grading.rs`). Previously a straight-in had no groove entry and was left ungraded or graded
  from gate readings only. On the local corpora the Case I passes are unchanged; of the four
  straight-ins, 6 September 03:20 moves from a recorded `--` to OK. First live validation on
  25 October 2026 (one night Case III straight-in, F-14B(U), test C9-a of
  `docs/CASE_RECOVERY_CALIBRATION_2026-09-27.md`): Case III groove entry at 1,388.5 m, three
  measured gates, ordered case `III` by darkness, `flown_approach = straight_in`, no mismatch,
  grade `(OK)` with the DCS wire; details in AGENTS.md. The same session gave the C7-a no-fog
  reading (runtime fog values exactly 0). Other C9 tests and the human-LSO comparison remain open.

### Added

- Pilot guide `notation-harrier.html` (French, one offline file, same style as the CATOBAR guide): how
  an AV-8B pass on the Tarawa is graded, with to-scale drawings of the two approach paths, the slopes,
  the hover, the cross, the level flight and the descent, the touchdown readings, the grade table with
  a small form to read one deviation, and six simulated passes. Marked as provisional values: no pilot
  has flown with this grading yet. The CATOBAR guide is unchanged.
- V/STOL settings: the `[grading.vstol]` tables of `lso.toml` hold the 37 tolerances of the Harrier
  grade (groove, hover, cross, descent, touchdown, corrections, hard landing), with the compiled
  values by default (`VstolSettings`, `src/config.rs`; `VstolGradingPolicy`, `src/vstol_grading.rs`).
  Why: the first recorded human passes can then be graded again with other values without a new
  build. `tools/reglages-lso.html` edits them in five drawn sections, and `lso --config <file>
  grade-ab` adds its comparison column to the V/STOL table too. The CATOBAR tables do not change a
  V/STOL grade, nor the reverse. The settings fingerprint changes, since it covers every setting.
  An earlier `lso.exe` refuses a file holding these tables: deploy both together.
- SQLite migration 11 adds `grade_reason`, the "Why This Grade" text of the Discord embed, now built
  by one function for both (`why_this_grade`, `src/tasks/record_recovery.rs`). Why: `lso_notes` only
  describes the approach, so a V/STOL pass graded `--` for landing far from the spot had no
  explanation in `lso.db`. NULL for earlier rows; the dashboard has to read the new column.
- Approach PNG: the reason of the grade is written under the gates, CATOBAR and V/STOL
  (`shown_reason`, `src/draw.rs`). Why: it was only on Discord (and in the JSON for V/STOL), and on a
  V/STOL pass decided by the landing nothing on the image told the pilot what cost the grade. It is
  left out when missing evidence replaced the grade it explains by `NC`.
- V/STOL grading by episodes, computed beside the production grade and written in the JSON
  report as information only (`vstol_assessment`, policy `vstol-episodes-v1`;
  `src/vstol_grading.rs`, `replay_vstol_groove` in `src/track.rs`). The groove, from a Case I
  roll-out or a Case III straight-in to abeam spot 7.5 (or the start of the hover), is graded by
  the CATOBAR episode engine without AoA and without a `RAMP` zone, against a reference whose
  level segment down to 300 ft reads no deviation; continuous coverage replaces the three gates.
  The hover, the cross and the vertical descent are graded by the same engine on their own
  measures in metres, the touchdown by three readings (sink rate, drift, spot distance); the
  worst decides, points follow the grade, a contact at 5 m/s or more is a Cut, `_OK_` exists.
  Grade, points, Discord, PNG and SQLite stay the production ones (gates and spot bonus).
  `lso grade-ab` now prints the V/STOL reports in a second table, recorded grade against this
  one. User decisions of 21 December 2026; every value is `PROJECT-DERIVED`, waiting for human
  flights before any switch. The engine itself gained zones and axes for the phases
  (`GradingAxis`, `ApproachZone`, `CatobarGradingPolicy::ramp_distance_m`, `src/grading.rs`)
  without changing any CATOBAR grade: `grade-ab .ignore`, the `tests/recordings` replays and
  their PNGs are identical.
- V/STOL phases shown on Discord and on the approach PNG, still without any grade
  (`VstolPhaseReport::display_lines`, `src/vstol_phases.rs`; `draw_vstol_phases`,
  `src/draw.rs`; `src/tasks/record_recovery.rs`): one line per phase (hover against 120 ft, cross
  against 50 ft, descent, reading before contact, or why a phase was not identified), and a top
  view of the track in metres of the ship's frame, from the arrival in slow flight to the contact,
  coloured by phase, with the deck edges, spot 7.5 and the contact. Nothing goes to SQLite.
- Continuous V/STOL recording in the ship's frame, with phases (`src/vstol_phases.rs`): the
  existing `trajectory_deviations` stops when the aircraft stops closing, exactly where a V/STOL
  hover begins. A separate bounded series now runs from groove entry to touchdown (height, position
  against the spot, velocity relative to the ship, relative heading), and a pure detector finds the
  approach, the hover abeam, the cross, the vertical descent and the touchdown, with measurements
  for each and the speed relative to the ship at first contact
  (`touchdown_horizontal_speed_mps` is a world-frame speed and keeps its meaning). Additive JSON
  block `vstol_phases`, absent for CATOBAR, `schema_version` stays 9. Diagnostic only: no grade, no
  points, no PNG, Discord or SQLite change (`lso grade-ab` output identical on the local reports).
  Thresholds are `PROJECT-DERIVED` and set on the simulated pass only; never flown in DCS.
  `src/vstol_simulation.rs` covers the textbook values, a high or wandering hover, drift in the
  cross, a hard landing, any ship heading and speed, and a touchdown event that arrives early or
  late.
- Simulated AV-8B/Tarawa Case 1 pass (`src/vstol_simulation.rs`, tests only): a pattern built
  from the NAVAIR 00-80T-111 section 6.3 numbers is flown through the real `Track` from the
  downwind leg to the vertical landing, on a moving ship. It gives V/STOL its first end-to-end
  tests (recovery on the spot, three gates, spot bonus, duplicate `Land`, any ship heading and
  speed) and records how the gates-only rule reads a short groove, a 300 ft groove and a groove
  shorter than the manual allows. A geometric simulation, not evidence of DCS behaviour.
- Pilot guide `notation-appontage.html` (French, one offline file, embedded fonts): how a CATOBAR
  pass is graded, from detection to the grade, with drawings of the zones, the deviation sizes,
  the AoA bands of each aircraft, the Cut limits, the episodes, the convention table, `_OK_` and
  six invented passes. It shows the compiled values and names no setting.
- Settings page `tools/reglages-lso.html` (French, one offline file): explains every `lso.toml` key
  in plain words with drawings that follow the values, compares the built-in and edited rules on an
  invented Case I pass, opens an existing `lso.toml` and writes a new one. The page uses the dark
  pilot-guide style and embedded fonts. The page only ever holds values that LSO accepts: sliders
  and step buttons stop at the range and at the ordered neighbours and say why, and a typed value
  that does not fit stays in its field until it does, so the drawings, the bench and the download
  never go away. A file is checked whole before it replaces the settings; opening one (button or
  drag-and-drop) or resetting everything can be undone. In Chrome and Edge the page links to the
  LSO folder, saves `lso.toml` in place (the first replacement of a file it did not write keeps a
  `.bak` copy) and shows whether the running LSO uses the values on screen or has to be restarted.
  Every line of the written file recalls its built-in value in a comment. The page has no profile
  name field: one settings file is tuned in place, and an existing `profile` line is kept as it
  is. The drawings use an F/A-18 traced from NASA's public-domain F-18 HARV three-view and a
  Nimitz-class deck from the CC0 "Aircraft carrier comparison.svg" on Wikimedia Commons.
  Tests in `src/config.rs` and `src/grading.rs` check the settings contract, convention table,
  points and aircraft AoA boundaries.
- Status file `lso.status.json` (`src/status_file.rs`): `lso run` writes, beside the settings file
  it read (or beside `lso.exe`), the configuration it loaded, its start time, a time refreshed
  every 10 s and a stop mark on a clean exit, so that the settings page can tell whether LSO has
  to be restarted. A write failure is logged once and changes nothing else.
- Settings for AoA durations and for oscillation (`lso.toml`, defaults unchanged, no grade changes):
  `grading.catobar.aoa.min_duration_s`, `gross_min_duration_s` (1.0 s) and `oscillation_swing_deg`
  (1.0 degree), and `grading.catobar.corrections.oscillation_swing_deg` (0.3 degree).
- Settings for the limits of `C` and `_OK_` (`lso.toml`, defaults unchanged, no grade changes):
  `grading.catobar.cut` (`glideslope_low_deg`, `sink_rate_mps`, `bank_deg`) and
  `grading.catobar.perfect` (three amplitudes and the groove-time window). The Cut limits are
  bounded (1.5-4 degrees, 6-12 m/s, 15-45 degrees) so that a file can move them but not switch
  them off (`CutLimits`, `PerfectLimits`, `src/grading.rs`).
- Settings for how fast a correction must come to be good (`lso.toml`,
  `grading.catobar.corrections.deadlines`, defaults unchanged at 3.0/2.5/1.5/0.75 s, no grade
  changes): `start_s`, `middle_s`, `in_close_s`, `ramp_s` (`CorrectionDeadlines`,
  `src/grading.rs`). A deadline longer than that of the zone before it stops LSO at start-up.
- Settings for how big a deviation is (`lso.toml`, defaults unchanged, no grade changes):
  `small_deg`, `moderate_deg` and `gross_deg` under `grading.catobar.glideslope` (0.5/1.0/2.5) and
  `grading.catobar.lineup` (1.0/2.0/3.0), and `grading.catobar.aoa.gross_deg` (2.0). Sizes out of
  order, out of range or not finite stop LSO at start-up. The Cut and `_OK_` limits and V/STOL do
  not follow them (`DeviationSizes`, `src/grading.rs`; `CatobarSettings::validate`,
  `src/config.rs`). The gates-only reason for a lineup past the moderate size now reads "well
  outside tolerance" instead of "more than double what OK allows".
- Setting `grading.catobar.aoa.cap_at_ok_parentheses` (`lso.toml`, default `false`, no grade
  changes): when `true`, an angle-of-attack deviation costs at most `(OK)`, so only glideslope,
  lineup or a Cut can give less (`aoa_capped_at_ok_parentheses`, `src/grading.rs`). Switched on,
  12 of the 84 graded human local passes move from `--` to `(OK)` and none reaches `OK`. The
  settings fingerprint changes with the added key.
- Optional settings file (`src/config.rs`, `lso.toml`): read once at start-up from the global
  `--config <file>` flag, else `lso.toml` beside `lso.exe`, else compiled defaults; no hot
  reload. An absent key keeps its compiled value; an unknown key, a wrong type or an unsupported
  `schema_version` stops LSO with exit code 2. First setting:
  `grading.catobar.corrections.benefit_of_doubt_at_touchdown` (default `true`, the current
  behaviour; `false` grades a deviation still open at touchdown as poorly corrected). Each track
  keeps the configuration it started with; reports carry it as `grading_config` (profile, source,
  SHA-256 of the effective settings, settings) and SQLite migration 10 adds `grading_profile` and
  `grading_config_sha256`. `lso.exe grade-ab` adds a column and a change count for a
  configuration that grades differently from the compiled defaults: with the setting off, 23 of
  the 110 graded local passes move from `(OK)` to `--`. The earlier `lso.toml` draft, which no
  binary ever read, is replaced by a file that only lists supported keys. New dependencies:
  `toml` 1, `sha2` 0.10.
- `--log-dir <dir>` and `--log-max-files <n>` (global flags, `src/logging.rs`, `src/main.rs`):
  daily rolling UTF-8 log files `lso.YYYY-MM-DD.log` beside the console output, the oldest
  deleted beyond `n` (default 14), written from a background thread (`tracing-appender` 0.2,
  lossy queue) and flushed before exit; an unwritable directory or `n = 0` stops LSO with exit
  code 2. Replaces the launch script's `Tee-Object -Append`, which never rotated and wrote
  UTF-16 (1.39 GB between 7 September and 25 October 2026).
- Mission weather source for recovery-case detection (phase 1 of
  `docs/CASE_RECOVERY_DETECTION_PLAN_2026-09-26.md`): `src/mission_weather.rs` sends one fixed,
  read-only Lua chunk through `CustomService.Eval` (`src/client/custom_client.rs`) and parses the
  raw clouds, legacy fog, `fog2`, runtime fog, visibility, dust, dynamic-weather flag, mission date
  and `timer.getAbsTime()` strictly: a wrong type or out-of-range value becomes absent plus a
  recorded issue, and a missing Eval (`PERMISSION_DENIED`), timeout, script error or malformed reply
  becomes `unavailable` with a typed reason, never an error. No case logic in Lua and no grade
  change; the fork is not modified because Eval is enabled on the production server. New read-only
  command `lso.exe weather [--raw] [--output <new file>]` prints the snapshot for the live smoke
  test and the calibration missions, optionally also writing it to a file that must not exist yet.
  `run` now builds its channel through the shared `client::connect_authenticated`.
- Ordered recovery case (phases 2, 3 and 5 of the same plan), diagnostic only, no grade change.
  `src/recovery_case.rs` classifies Case I/II/III with ED's rule (`dcs-ed-statement-v1`) and,
  beside it, the NATOPS minima (`natops-minima-v1`, NAVAIR 00-80T-105 §4.2/§6.4, decision D6),
  in three-valued logic so an unknown input gives `indeterminate`, never a guess; sun elevation
  and the NATOPS night window use the NOAA equations at the carrier, with MOOSE's theatre UTC
  offsets. `src/cloud_presets.rs` embeds `data/dcs_cloud_presets.json`, generated from DCS
  2.9.29.27468 `Config/Effects/clouds.lua` by the new offline command `lso.exe cloud-presets`;
  a preset's density comes from ED's METAR description, because `coverage` is a rendering
  parameter. The calibration hypotheses are serialised in every assessment. `src/flown_approach.rs`
  classifies the approach flown (`overhead_pattern`, `straight_in`, `unknown`) and the report
  raises `approach_does_not_match_ordered_case` when it contradicts the ordered case. Each live
  recording runs two background weather queries (attempt start, groove entry) off the position
  loop and writes JSON `recovery_case`, SQLite migration 9 (`ordered_case`, `natops_case`,
  `night`, `flown_approach`), a Discord "Recovery" field and a PNG label (omitted when
  indeterminate). `lso.exe weather --carrier <unit>` prints the prediction; `groove-ab` gains a
  `flown_approach` column.

### Fixed

- V/STOL: a landing without a DCS touchdown event is now read from the deck even when the aircraft
  never came below 300 ft in the groove, or landed after a DCS waveoff call (`Track::next_sample`,
  `src/track.rs`). The first was not published, the second stayed a waveoff.
- V/STOL with the 10 Hz unary source: pattern samples are kept at least every 0.2 s, so that a
  roll-out beyond 3/4 NM is confirmed and covered (`VSTOL_PATTERN_DATUM_SPACING_S`). At 20 Hz the
  report is unchanged.
- V/STOL: the hover, the descent and the contact of a final that never came below 300 ft were not
  recorded, since the series starts at the live groove entry; its grade lost its points for
  `contact_not_measured`. `VstolRecorder` (`src/vstol_phases.rs`) now also keeps the current stay near
  the deck, and forgets it when the aircraft leaves. Seen and corrected on simulated passes.
- Approach PNG, V/STOL: the trace of a go-around over the deck was stretched down to the deck like a
  landing. Without a touchdown it now keeps the altitude flown (`terminal_altitude_scale`,
  `src/draw.rs`). Seen on a live run with AI AV-8Bs.
- V/STOL approach axis: an aircraft that had turned 60° away was said to be flown over the stern,
  since the two axes were compared on samples graded from neither. Only samples within the 10° groove
  limit of one axis now count (`within_groove_lineup`, `src/vstol_grading.rs`). Seen on the same run,
  on a pass without points.
- CATOBAR waveoff named by the DCS mark (`WO`, `OWO`): the reason still said nobody could tell who
  caused it, next to a grade that named the initiator, on Discord. It now names the initiator, with
  the V/STOL wording (`dcs_waveoff_reason`, `src/grading.rs`). No grade or point changes.
- Approach PNG, V/STOL phases panel: a long touchdown line ran past the right edge and was cut
  (seen on the first live `project-derived-v8` run with AI AV-8Bs). The four lines now share the
  largest size at which the longest one fits (`src/draw.rs`).
- A gate refused for its lineup, altitude or an invalid sample ended up labelled
  `stale_gate_bracket`: the bracket search is retried on later samples against the same outside
  samples, so it only widens and every retry past 300 ms read as stale. A stale retry no longer
  replaces an earlier refusal reason (`capture_gate_from_window`, `src/track.rs`, shared with
  CATOBAR). The gate status, hence the grade, is unchanged.
- A V/STOL pass whose aircraft drifted far from the spot while hovering was closed as a waveoff
  (`WO?`) before it landed: the departure rule shared with CATOBAR (distance to the touchdown
  point regrowing by more than 150 m) took a slow hover for a go-around. All four AI passes on the
  crosswind Tarawa of 21 December 2026 were lost that way (hover 15 m above the deck, 141 m
  forward and 73 m to port of the spot, 2 to 3.5 m/s; later out to 420 m, then back at 59 m/s
  reached in one sample). The rule is now held back while the aircraft stays within 60 m above
  the deck and 600 m of the spot and is either within 10 m/s of the ship or getting closer to
  the spot, both measured from the latest positions so it also works in replay (`holding_near_the_deck`,
  `src/vstol_phases.rs`; `src/track.rs`). This also keeps a V/STOL aircraft landed far from the
  spot from reading as a touch-and-go. New `criteria` `holding_*`.
- An AI AV-8B that reached the deck fell 44 to 53 m through it and was put back on it 6 to 10 s
  later; the landing read without a DCS event was dated at the put-back. The contact is now the
  sample where the aircraft reached the deck, and its position gives the spot distance; the same
  dating applies in `vstol_phases` to a DCS event received during the fall. The sample that
  reached the deck, already falling, is left out of the readings before the contact. New
  additive `vstol_phases.deck_fall_through` and contact basis
  `deck_reached_before_falling_through_it` (`src/vstol_phases.rs`); the recording now stops 10 s
  after the start of the rest on the deck, not after the contact (`src/track.rs`).
- A V/STOL landing that DCS did not report was never recorded as a landing. In the AI capture of
  21 December 2026 only two of eight AV-8B landings on the Tarawa emitted `Land`/`RunwayTouch`;
  the others ended as `ApproachOnly`/`telemetry_gap` or `WO?`. When no event comes, the landing is
  now read from the aircraft resting on the deck: ground-contact plane within 1 m of the deck,
  inside a 0.2 m height band, within 18 m of the centerline, for 2 s without a capture gap over
  300 ms (`VstolRecorder::settled_contact`, `src/vstol_phases.rs`; `Track::settled_on_deck`,
  `src/track.rs`). The contact is the first sample of that rest; it gets the same 200 m admission,
  `Recovered` outcome, spot reading and points as an event, and the track stops 10 s later. New
  additive JSON fields `touchdown_basis` (`dcs_event` or `settled_on_deck_without_dcs_event`, also
  the `cause`) and `vstol_phases.touchdown_source`, new `criteria`
  `settled_height_band_m`/`settled_min_duration_s`/`deck_max_lateral_from_centerline_m`. A height
  band rather than a rate between samples because DCS positions step 2 to 14 cm on an aircraft at
  rest. `lso file` no longer restarts a track that already holds a recovery without an event (an
  eventless arrest or this landing) and so keeps its chart (`src/commands/file.rs`). CATOBAR is
  unchanged; replayed, three of the six eventless AI landings are now read (the other three are
  closed as `WO?` before they land).
- A recovered V/STOL pass lost the fraction of its points whenever the spot bonus moved it to
  another grade than its approach grade: an approach averaging 3.33 landed on the spot earned
  4.0 instead of 4.33, while 3.67 plus 0.75 kept its 4.42. The comparison that gives a `WO`/`OWO`
  waveoff its own points was made against the approach grade; it is now made against the grade
  held just before the DCS waveoff mark is applied (`Track::finish`, `src/track.rs`). CATOBAR
  points are unchanged.
- Lineup and glideslope errors in the last 100 m were shrunk in proportion to the remaining
  distance, so the grader was nearly blind at the wires. The 16 September near-deck sizing
  (`near_deck_equivalent_deg`, `src/grading.rs`) recovered the error as tan(angle) × distance,
  but the trajectory angles it received already carried a fixed reference (150 m for lineup
  since 12 September, 75 m for glideslope since 5 September, `src/track.rs`): the lateral error
  was divided by 150 / x inside 100 m and the height error by 75 / x inside 75 m. On the 25
  October 2026 night Case III pass, 4.1 m right of centerline at the wires (DCS: landed right in
  the wires, gross) read 0.16 degrees and the only lineup episode was judged corrected while the
  drift was still growing. The glideslope sizing now undoes the 75 m reference before sizing at
  100 m, and lineup is used as the fixed 150 m angle it already is (bands 2.6 / 5.2 / 7.9 m from
  150 m to touchdown, continuous, no jump at 100 m). `lso grade-ab` converts reports written
  before 12 September (no `lineup_deviation_m`, lineup against 75 m) to the 150 m reference so
  both generations re-grade on the same lateral metres (`src/commands/grade_ab.rs`). On 192 local
  reports 9 grade symbols move (5 `--` → `(OK)`, 4 `OK` → `(OK)`); no DCS `_OK_` pass is demoted.
  Two regression tests. Not revalidated live.
- The Discord "LSO Notes" line and the greenie board's `lso_notes` misread nearly every real
  DCS comment: the translator was written from invented examples and a 25-symbol table. The
  NATOPS underline (`_LOAR_`, the gross deviation) was rendered "slightly" and lost its
  position, `_EGIW_` (eased gun in the wires, present on 97 of 160 recorded comments) became
  four separate axes, `_TMRDAR_` (too much rate of descent at the ramp) became "slightly
  turning, slightly drift", and every `GRADE:WO` comment was prefixed with six spurious
  deviations because its label is not followed by ` : `. `src/lso_notation.rs` now parses the
  comment against the NAVAIR 00-80T-104 glossary (about seventy symbols, the position suffixes
  `X`/`IM`/`IC`/`AR`/`TL`/`IW`/`AW`, the three modifiers, the grade labels, `WIRE#` and `[BC]`)
  into a typed `Notation`; all 160 distinct comments recorded up to 20 September 2026
  (`tests/fixtures/dcs_lso_comments.txt`) parse with no unknown token, and an unknown token is
  now reported as "not understood" instead of being skipped character by character
  (`docs/LSO_NOTATION_PARSER_PROTOTYPE_2026-09-21.md`). The `WIRE#` reader (`parse_dcs_wire`,
  `src/track.rs`), the waveoff-initiator reader (`dcs_waveoff_initiator`, `src/grading.rs`) and
  the grade label of `grade-ab` now read the same parse; `WOP` (pattern waveoff, NATOPS) no
  longer counts as an LSO waveoff.
- The greenie board (DCS Web Dashboard LSO page) still showed the old translation of every DCS
  comment after the glossary parser shipped, because it re-translated `dcs_grading` with its
  own copy of the pre-glossary translator, and it showed nothing for passes DCS never comments
  on, where Discord shows LSO's measured notation (23 September 2026: waveoff #547 read "Low,
  slow, glide slope, drift, energy (AoA)..." on the board; touch-and-go #546 read "-"). SQLite
  migration 8 adds `lso_notation`, `lso_notes` and `lso_notes_source` (`dcs` or `measured`),
  written from the same `pilot_notes` computation that fills the Discord embed
  (`src/tasks/record_recovery.rs`, `src/db.rs`); the dashboard shows those columns and keeps an
  up-to-date copy of the glossary reader only for rows written before the migration.
- A hook-animation transient that named no wire (deflection more than 200 ms after the last
  crossing, or before any crossing) was returned as the final wire estimate, so the stop
  position and the crossing selection never ran: two Tomcat traps of 20 September 2026 read
  "Rust estimate unavailable" although the aircraft's stop named the wire to within 2 m (18:57,
  DCS 3-wire; 09:04, no DCS wire). The transient's non-answer now falls through to the stop
  position, then the crossing selection, and its timings stay in `wire_estimation` as
  diagnostics (`Track::wire_estimate_with`, `src/track.rs`;
  `docs/RECOVERY_REVIEW_2026-09-20.md`, section 3).
- AoA readings 2 to 3 degrees outside the on-speed band were dropped from the graded series:
  the distance-to-band search stepped geometrically and gave up when it overshot the band, so
  on the F-14 every reading between 6.8 and 7.95 deg and between 12.8 and 13.95 deg (on the
  T-45C between 4.75 and 6.25 and between 6.75 and 7.25) never reached the grader, and the gross
  AoA tier of `CONVENTION` only fired beyond about 3 degrees. Fixed-step search
  (`normalized_aoa_error`, `src/grading.rs`); `docs/RECOVERY_REVIEW_2026-09-15.md`, section 4.

### Changed

- When DCS wrote no comment (touch-and-go, no ball call, a straight-in it never saw), the
  Discord embed now writes the project's own graded episodes in the same LSO shorthand and the
  same English: a new "LSO Notation (measured by LSO, not a DCS comment)" field (for example
  `_LULX_ SLOX FIM (SLOIM) SLOAR`) and the "LSO Notes (measured by LSO, not a DCS comment)"
  field rendered from it (`crate::lso_notation::from_episodes`). Only episodes that affected
  the grade are written, sized by their peak severity and placed by their peak zone. The gate
  summary (`describe_measured_deviations`) remains the fallback when there are no episodes
  (V/STOL, gates-only grading).
- The JSON report gains two additive fields: `dcs_grading_parsed`, the DCS comment read against
  the glossary (grade label, wire, deviations as symbols/magnitude/suffix, ball call, unknown
  tokens), and `lso_notation_measured`, the graded episodes in the same shorthand. Both are
  absent when there is nothing to write; `schema_version` stays 9.
- `lso grade-ab` gains a last column, "DCS vs LSO (CONVENTION)": the DCS LSO's deviations
  against the production grader's episodes, axis by axis (glideslope, lineup, AoA) and zone by
  zone (start, middle, in close, ramp), as `= LU@X · DCS only AoA@X · LSO only GS@IC`,
  `agree (n)`, `nothing to compare` or `no DCS comment` (`crate::lso_notation::compare`).
  Sizes are not compared. Power, attitude and landing symbols and the `TL`/`IW` positions take
  no part.
- New `docs/LSO_SHORTHAND_GLOSSARY.md`: every NATOPS symbol, suffix, grade label and modifier,
  with the number of recorded DCS comments using each, the grader axis it is compared against,
  and the three readings settled on 21 September 2026: `[BC]` is the ball call made (DCS records
  it only when comms work), `W` is "wings not level", parentheses after `WO` hold the reason.
- A recognisable final with no groove entry (the aircraft never rolled out on the centreline) is
  a pattern waveoff: new grade `WO(P)` (`PassGrade::PatternWaveoff`), no points, instead of a
  gate grade computed from readings taken in the turn (`compute_pass_grade_with_reason_and_policy`,
  `src/grading.rs`); report `cause` `pattern_waveoff_no_groove_entry`. 18 September 2026, 20:30:
  an overhead pattern abandoned at the 90 had been graded `--` with 2 points
  (`docs/RECOVERY_REVIEW_2026-09-18.md`, section 4).
- A deck contact after a DCS waveoff call is graded on the approach flown: a bolter with a
  correlated touchdown event is no longer turned into a waveoff by the DCS `GRADE:WO` mark (only
  a geometry-only bolter without any touchdown event still is), and the grade reason notes "DCS
  called a waveoff on this pass" on any trap, bolter or touch-and-go that carries such a mark
  (`Track::finish`, `src/track.rs`). The documented "`C` for landing after a waveoff" rule, which
  was never implemented, is withdrawn: a human LSO may overrule the DCS call.
- The DCS landing quality mark names the waveoff initiator: `GRADE:WO` gives the grade `WO`
  (1.0 point, as `docs/GRADING_REFERENCE.md` already listed), `GRADE:OWO` gives `OWO` (no
  points); without a mark the grade stays `WO?`. `GRADE:OWO` now also establishes the waveoff
  outcome the way `GRADE:WO` did (`dcs_waveoff_initiator`, `apply_dcs_waveoff_initiator`,
  `src/grading.rs`; `Track::finish`, `src/track.rs`). Report `cause` gains `dcs_lso_waveoff`
  and `dcs_own_waveoff`; `lso grade-ab` applies the same mapping to its columns.
- `CatobarGradingPolicy::CONVENTION` gains three rules (`src/grading.rs`,
  `docs/GRADING_REFERENCE.md`): gross AoA needs one second of gross readings before an episode
  is gross; the graded series end at the physical touchdown (sink rate collapsed on the deck)
  instead of at the DCS touchdown event; inside 100 m of the landing point glideslope and lineup
  deviations are sized in height, not angle. `lso grade-ab` shows them as steps P7 to P9. On the
  53 recorded passes: five touchdown artifacts return from `--` to `(OK)`, one pass reaches `OK`.
- Wire estimate without a DCS landing mark (`src/track.rs`, `src/data.rs`): on a confirmed
  arrestment the wire is taken from where the aircraft came to rest (`stop position + run-out`,
  `AirplaneInfo::arresting_run_out_m`, 87 m for the F-14 on ten of ten traps; the T-45C and the
  F/A-18C run-outs vary between recordings and stay unset), reason `stop_position_run_out`. On a
  hook-up pass the crossing-based estimate is kept as the wire the hook would have caught,
  reason `hypothetical_hook_up_plane_crossing`, `wire_primary` `rust_hypothetical`, and the
  outcome reads "T&G (CQ) — would have caught wire N".

### Security

- `cargo audit` failed on 32 advisories published since August 2026, on `main` as well. 23 are gone,
  by newer versions or because the crate is no longer pulled in: `rusqlite` 0.44 (bundled SQLite),
  `rustls` 0.23.49, `rustls-webpki` 0.103.17, `serde_json`, `url`, `webpki-roots`, `quinn-*`.
  `serenity` is built without its default features (webhooks only, no gateway) and the unused direct
  `zip` dependency is removed: 314 locked packages instead of 376. The other 9
  have no fix LSO can take (`rustls` 0.22 through `serenity`, `zip` 2 through `tacview`) and sit in
  code LSO never calls; they join the reviewed list, with the reason, in `.cargo/audit.toml`.
- `cargo audit` failed on RUSTSEC-2026-0285 (rustls 0.23.40: TLS 1.3 handshake messages accepted
  across encryption levels), pulled transitively by `serenity` → `reqwest`. `Cargo.lock` now
  resolves `rustls` 0.23.45 and `rustls-webpki` 0.103.15; no `Cargo.toml` change.

## [0.5.0] - 2026-09-13

### Fixed

- CI pins `cargo-audit` 0.22.2: 0.21.2 failed on every run since the RustSec database started
  publishing CVSS 4.0 scores ("unsupported CVSS version: 4.0"). The reviewed ignore list gains
  the `ttf-parser` unmaintained notice (`.github/workflows/ci.yml`, `.cargo/audit.toml`).
- JSON files saved with a UTF-8 byte-order mark (Windows PowerShell 5.1's default) now load: the
  baseline manifest downloaded from the live server started with one and would have been
  rejected as invalid JSON at line 1, column 1 (`src/commands/run.rs`).
- A duplicate `Land`/`RunwayTouch` (DCS sends two for one V/STOL landing) is rejected before any
  mutation, so the spot distance, nearest spot and terminal datum measured at the first accepted
  contact are never overwritten by the second event a few metres further on. The V/STOL
  admissibility check now measures to the nearest active spot instead of the approach axis, so a
  legitimate landing on another spot of the same ship is not rejected as foreign geometry
  (review finding F03; `src/track.rs`).
- Non-finite positions, altitudes, orientations or velocities are rejected on every acquisition
  path with the new `non_finite_value` invalid reason (unary aligner, replay, buffered pair), and
  the tracker has one invalid-sample boundary: an invalid sample still feeds the telemetry-quality
  accounting but no longer moves the carrier smoothing, the pattern trace, the distance floor,
  hook evidence, deck contact or the outcome decision (review finding F05; `src/telemetry.rs`,
  `src/transform.rs`, `src/track.rs`).
- A datum whose AoA is unknown (`NaN`) is painted neutral grey on the charts instead of falling
  through every module's threshold chain to the Slow colour (review finding F17; `src/draw.rs`).
- Ctrl-C now reaches finalisation: the recorder's merged tick/event stream ends on shutdown
  (the event half never ended on its own, parking the loop), the recording is finalised with the
  evidence in hand and a `shutdown` event, and `lso run` waits up to 30 s for the recoveries still
  in flight before returning instead of dropping the runtime under them (review finding F01,
  Ctrl-C half; `src/tasks/record_recovery.rs`, `src/commands/run.rs`).
- Buffered `ReadRecoveryTelemetry` calls are paced by a process-wide token bucket shared by every
  concurrent recovery, `--buffered-read-budget-per-second` (default 16, i.e. 80 % of the server's
  `recoveryTelemetry.readsPerSecond` default of 20). Three or more simultaneous recoveries no
  longer exceed the server quota and storm `RESOURCE_EXHAUSTED` retries until the watchdog;
  a remaining quota refusal is logged with the two knobs to adjust. The JSON `recovery_telemetry`
  block adds `read_budget_per_second`, `read_budget_waits` and `read_budget_wait_total_ms`
  (review finding F08; `src/tasks/position_collector.rs`).
- The 10 s post-touchdown cutoff is evaluated once per tick, outside the per-sample loop, so a
  unit that vanished right after touchdown in buffered mode (empty or invalid batches only) is
  finalised after 10 s instead of waiting for the 29 s watchdog and being downgraded to
  `telemetry_gap` (review finding F02, buffered half; `src/tasks/record_recovery.rs`).
- A buffered `id_mismatch` observation (the aircraft or carrier name now resolves to another unit
  incarnation) ends the attempt with a typed `unit_identity_mismatch` event and finalises the
  evidence recorded so far, instead of polling the new incarnation until the watchdog (review
  finding F14; `src/tasks/record_recovery.rs`, `src/tasks/position_collector.rs`).

### Removed

- The embedded loopback web greenie board (`src/web.rs`, `--web-port`, `/api/passes`) and the
  direct `axum` dependency. The greenie board is the LSO page of the DCS Web Dashboard, which reads
  `<out-dir>/lso.db` directly. `--web-port` and `--web-expose-ucid` remain parseable for one
  release and stop LSO with an explanatory error (`src/commands/run.rs`).

### Changed

- `dcs-grpc-stubs` is pinned to the fork release `v0.10.0` (commit `a0dea7f`), the release the
  deployed server must run. `build.rs` now reads the resolved stubs version from `Cargo.lock` and
  exposes it as `crate::client::DCS_GRPC_STUBS_VERSION`; the server compatibility check and the
  `dcs_grpc_client_stubs` report field use it instead of a typed `"0.10.0"` literal, which had
  misreported every report while the lockfile resolved `0.9.2` (review finding F15;
  `build.rs`, `build_support.rs`, `src/client/mod.rs`, `src/commands/run.rs`,
  `src/tasks/record_recovery.rs`).
- `releases/lso.exe`, `trap sample/` (recorded passes with real callsigns and a SQLite file) and
  `graphify-out/` are no longer tracked and are ignored; launch scripts (`run-live*.ps1`) stay
  untracked so the Discord webhook never enters source control. `docs/ADMIN_GUIDE.md` documents
  the server release, `recoveryTelemetry.enabled`, the read quota, run, stop and rollback.
- JSON reports are `schema_version: 9`, the first number of the merged lineage after the
  `astra-review` schema 8 and the refonte schema 3. The field layout is the refonte's; the number
  only guarantees that a consumer can tell the three lineages apart (`src/tasks/record_recovery.rs`).
- `lso.db` is opened in SQLite WAL mode with a 2 s busy timeout so an external reader (the DCS Web
  Dashboard) can query the board while a pass is being inserted. Database mutex poisoning is
  recovered instead of propagated (`src/db.rs`, `src/utils/mod.rs`).

- CASE I CATOBAR grading is versioned `project-derived-v7`: correction quality is measured from
  the deterministic episode peak, uses START/MIDDLE/IN_CLOSE/RAMP deadlines of 3.0/2.5/1.5/0.75 s,
  requires two stabilizing samples, and weights corrected severity by the peak zone. AoA trend and
  reversal analysis uses signed distance to the existing aircraft OnSpeed band. Episode JSON adds
  peak, delay, stabilization, aggravation, inversion and qualification evidence (`src/grading.rs`,
  `src/tasks/record_recovery.rs`). All coefficients and correction rules remain PROJECT-DERIVED
  pending comparison with human-LSO assessments.

### Added

- Arrest confirmation without a DCS `WIRE#` (human-LSO policy, ported from `astra-review`): a
  completed hook-deflection transient correlated with a finite pendant crossing, or the
  displacement-based deck kinematics (aircraft stopped relative to the raw carrier position
  within 8 s of contact and held 2 s), now confirm an arrested-carrier contact as `Recovered`
  at medium confidence instead of leaving it `unconfirmed_arrest`. No wire number is invented:
  the hook transient names the crossed wire, the kinematic path leaves `cable_estimated` to the
  independent estimate or `None`. The velocity-based signature (`arrest_confirmation.kinematic`)
  stays diagnostic. JSON adds `hook_state`, `arrest_evidence` (`dcs_wire`, `hook_transient`,
  `kinematic`, `unconfirmed`, `none`), `arrest_confirmation.deck_kinematics` and
  `wire_estimation.hook_deflection_time_dcs`/`hook_recovered_time_dcs`/`correlation_lag_ms`;
  SQLite migration 7 adds `arrest_evidence` and `hook_state`; `cause` gains
  `hook_transient_arrest_without_dcs_wire` and `kinematic_arrest_without_wire` (`src/track.rs`,
  `src/tasks/record_recovery.rs`, `src/db.rs`).
- Wire-plane crossings require the hook to be between the two pendant end points and within 3 m
  of the wire (`finite_hook_plane_crossing`), and the hook-transient estimate takes precedence
  over the deceleration-onset selection when a complete transient exists. The commanded hook
  state is latched from the in-groove baseline ending 1.5 s before the earliest contact evidence,
  falling back to the pre-contact freeze; a hook-up deck contact that nothing confirms as an arrest
  finalises as a touch-and-go (`src/track.rs`).
- An arrest with no `Land`/`RunwayTouch` at all is established from deck kinematics once the
  aircraft crossed the touchdown point, and the track ends after a bounded 10 s evidence window
  from the moment it went slow (review finding F04).
- Fourteen live regression fixtures (T-45 and F-14B(U), 2 and 3 September 2026) with hook
  draw-argument sidecars in `tests/recordings/live_2026-09/`, each replayed as recorded, without
  the DCS LSO message, and without any hook data. Offline replay (`lso file`, `extract_recoveries_with_hook`)
  reads an `LSOHook` ACMI property when present, accepts sidecar samples with their own
  timestamps, keeps feeding 10 s after touchdown, and restarts a fresh track after an attempt that
  ended without touchdown instead of stopping at the first one (`src/commands/file.rs`,
  `src/tests.rs`).
- Additive schema-v3 `grading_episodes` audit trail records CASE I CATOBAR axis, timing, duration,
  most severe zone and weight, raw/corrected/effective severity, peak, evolution, return to a lower
  band, oscillations, correction quality and whether the episode affected the grade. Unreliable
  AoA remains visible with zero grade effect; V/STOL emits an empty list (`src/grading.rs`,
  `src/track.rs`, `src/tasks/record_recovery.rs`).
- Session-level `StreamEvents` hub with in-place reconnect, a 512-event DCS-time journal, exact
  aircraft/carrier correlation and a two-second finalization grace period for late LQM/contact
  events. JSON event correlation reports interruption and reconnection counts
  (`src/tasks/event_hub.rs`, `src/commands/run.rs`, `src/tasks/record_recovery.rs`).
- `ApproachOnly` distinguishes a recognisable final with no proven outcome from both a waveoff and
  a false start. A complete positional assessment keeps its project grade and points even when the
  event outcome is unavailable; attempts with no groove, significant gate or outcome remain
  unpublished (`src/track.rs`, `src/grading.rs`, `src/tasks/record_recovery.rs`).

- Additive `pattern_rendering` JSON diagnostic records the number of continuous pattern branches,
  the zero-based primary branch selected for normal display, why it was selected and how many
  older branches were attenuated (`src/draw.rs`, `src/tasks/record_recovery.rs`).
- Additive graduated-assessment contract across JSON, SQLite, Discord and the board:
  `assessment_scope`, `observed_from_distance_m`, `missing_coverage`, `points_eligible` and
  `fallback_source`. A measured partial approach remains visible without points, independently of
  a certain bolter/T&G/waveoff/trap outcome or DCS wire (`src/track.rs`,
  `src/tasks/record_recovery.rs`, `src/db.rs`, `src/web.rs`).
- `trajectory_deviations[].track_angle_deg` preserves the fitted post-roll-out ground route as an
  additive diagnostic without changing grading (`src/track.rs`).

### Changed

- CASE I CATOBAR grading is versioned `project-derived-v6` and classifies persistent glideslope,
  lineup and aircraft-specific AoA episodes by START/MIDDLE/IN_CLOSE/RAMP zone and correction
  quality. Good/average/poor correction adjusts raw severity by -1/0/+1 before the zone weight;
  only the worst effective episode decides OK/(OK)/--, so axes are never summed. Existing Cut,
  `_OK_`, T&G cap, outcome, completeness, wire and V/STOL paths remain separate. All new zones,
  weights, thresholds and correction rules are PROJECT-DERIVED and await human-LSO validation
  (`src/grading.rs`, `src/track.rs`, `src/tasks/record_recovery.rs`).
- Grading is now versioned `project-derived-v5`. Continuous lineup inside the final 150 m uses a
  dedicated 150 m angular reference instead of the vertical 75 m flare reference, so the 1.5°
  late-lineup threshold consistently represents about 3.93 m throughout that window. The raw
  signed lateral displacement is serialized additively as
  `trajectory_deviations[].lineup_deviation_m`; the 75 m glideslope guard is unchanged
  (`src/track.rs`, `src/tasks/record_recovery.rs`).
- Case I CATOBAR groove entry now follows an explicit port-pattern/final-turn/roll-out state
  machine: the last turn arms only inbound below 600 ft, and `|bank| <= 10°` must then persist for
  0.75 source seconds. The 3/4 NM distance, lineup, ground route and lineup trend no longer delay a
  physical roll-out; the `-0.75°` port corridor remains an optional interception diagnostic.
  Capture gaps above 300 ms reset confirmation, while source-time reversal and a new outbound
  branch reset branch state. V/STOL and implicit Case II/III activation remain unchanged/disabled
  (`src/track.rs`, `lso.toml`).
- Read-only replay of the 44 human JSON reports from 7-8 September 2026 finds 44 entries versus 41
  with the preceding stable-axis detector. Of the 41 comparable entries, 23 move earlier and 18
  remain identical; 38 comparable groove durations grow by 0-31.50 s (3.99 s mean). One geometric
  grade changes from `(OK)` to `--` because newly included corrections are no longer hidden. This
  is offline corpus evidence only, not live DCS validation (`src/commands/groove_ab.rs`).

### Fixed

- `GetWind` queries (groove-entry low probe and the end-of-attempt report query) now retry once,
  bounded, when the raw response looks like DCS's `180deg/0.0 m/s` zero-wind sentinel, confirmed by
  inspecting `../DCS-gRPC` to come from the DCS engine itself rather than this crate or the fork. If
  the groove-entry low probe still looks suspect after its retry, the AoA correction reuses the
  high probe's wind vector for both interpolation points instead; the end-of-attempt query falls
  back to that same high probe if it too is still suspect after its own retry. Raw probe readings
  are still serialized as observed, never overwritten; the two new additive JSON fields
  `wind_reference_probes.low_reading_overridden_by_high` and
  `wind_reading_is_groove_entry_fallback` record when a fallback fired (`src/track.rs`,
  `src/tasks/record_recovery.rs`).
- Missing point-in-time gate objects can be replaced as coverage evidence by adjacent valid,
  inbound continuous-trajectory samples that chronologically bracket the required distance within
  300 ms. Serialized gate quality records this provenance, PNG/Discord identify it, V/STOL keeps
  its three-distance rule, and incomplete wording no longer incorrectly requires “three” gates
  when CATOBAR 3/4 NM is legitimately excluded (`src/track.rs`, `src/grading.rs`, `src/draw.rs`,
  `src/tasks/record_recovery.rs`).

- Live CATOBAR validation on 8 September 2026 (28 clean-build F-14B(U) reports, two human pilots)
  confirms the pattern renderer separates and attenuates earlier circuits without spurious joins:
  8 reports contain two branches, 18 contain three and 2 contain five. The same corpus confirms
  clean attempt separation for `GRADE:WO -> three T&G -> WIRE# 2`, with one accepted LQM in the
  waveoff and trap tracks and no cross-track contamination (`src/draw.rs`, `src/track.rs`,
  `src/tasks/record_recovery.rs`).
- Live buffered-source validation on that corpus confirms late delivery alone no longer suppresses
  grading: all 28 reports retain continuous 20 Hz capture (50 ms maximum gap), no invalid source
  snapshots and no reader sequence loss; 23 are `available/full` despite delivery p95 650-880 ms
  and a 1,030 ms maximum. The five partial reports are explained solely by unconfirmed arrest, not
  telemetry delivery (`src/telemetry.rs`, `src/track.rs`).
- Live concurrency validation on that corpus confirms two human F-14B(U) recoveries can be
  collected and published concurrently without output collision or cross-track contamination.
  Multiple overlapping pairs completed, including simultaneous T&G reports and an overlapping
  bolter/T&G pair (`src/commands/run.rs`, `src/tasks/report_pipeline.rs`).

- `InvalidTelemetry` is now proportional to proven loss of scored-segment coverage. One isolated
  invalid buffered-source sequence is diagnostic when immediately bounded by real valid
  sequence/tick/time anchors within 300 ms and outside every valid gate bracket; consecutive,
  longer, gate-touching or unbounded errors remain blocking. Missing source time may be bounded
  without inventing a timestamp, and receipt time is never substituted. JSON retains every
  observation with its attribution basis, real bounds, coverage gap and explicit verdict effect
  (`src/telemetry.rs`, `src/tasks/position_collector.rs`, `src/track.rs`).
- Buffered delivery latency no longer invalidates otherwise continuous source capture; it remains
  visible in health metrics and warnings. Buffered RPC/empty-batch recovery now uses the source
  ring's advertised retention (one-second safety margin, 30-second cap), while unary keeps its
  two-second watchdog (`src/telemetry.rs`, `src/tasks/position_collector.rs`,
  `src/tasks/record_recovery.rs`).
- Exhaustion of the old pattern-chart history now compacts only that non-scoring history and emits
  `pattern_history_truncated`; it no longer creates a scoring `BufferLimit` (`src/track.rs`).

- `groove_entry` in schema-v3 JSON records the exact DCS confirmation and roll-out-start times,
  receipt-clock evidence, distance, relative altitude, lineup, bank, fitted track angle, lineup
  trend, inbound progress, approach side, optional port-corridor crossing, arm reason,
  confirmation duration/sample count, trigger and all effective thresholds that latched CATOBAR
  groove entry. Existing fields remain present; `stability_duration_s` and
  `stability_sample_count` now mean roll-out confirmation, not stabilized lineup/route/trend.
  Because the current RPC
  has no exact DCS-to-UTC anchor, the report says so explicitly instead of presenting receipt time
  as capture UTC (`src/track.rs`, `src/tasks/record_recovery.rs`).
- `lso.exe groove-ab <json-or-directory>` replays the production gate/trajectory/Case-I-roll-out
  geometry from persisted schema-v3 `datums` and prints a read-only TSV comparison of old/new
  entry distance/time, duration delta, geometric grade, confirmation evidence and newly retained
  lineup/bank/route amplitudes. It cannot reconstruct events,
  RPC timing, UTC mapping or velocities that the JSON did not persist (`src/commands/groove_ab.rs`).
- Per-observation invalid-source evidence now retains source sequence/tick/time, aircraft versus
  carrier entity, exact status code/name, source read time, client receipt time, scored-segment
  attribution and verdict effect. Missing source time is explicit and never replaced by receipt
  time (`src/telemetry.rs`, `src/tasks/position_collector.rs`, `src/track.rs`).
- `arrest_confirmation` adds a structured Phase-A kinematic arrest signature: correlated contact,
  deceleration onset, aircraft/carrier relative-speed stop and hold, capture continuity,
  on-deck/bounce/departure checks, thresholds, provenance and rejection reason. Source snapshots
  older than the contact are excluded even when their batch is delivered later. It is diagnostic
  only: without a DCS `WIRE#` it is capped at `medium` and never lifts `unconfirmed_arrest`, invents
  a wire or awards points (`src/track.rs`).
- `arrest_deceleration_onset_time` (diagnostic-only, `wire_estimation`): `wire_estimate_at`
  (`src/track.rs`) now prefers the earliest wire-plane crossing at or after a detected sustained
  horizontal-speed deceleration (`WIRE_ARREST_DECELERATION_MPS2 = 5.0 m/s^2` over
  `WIRE_ARREST_DECELERATION_MIN_CONSECUTIVE_SAMPLES = 2` samples, `PROJECT-DERIVED`) over the
  previous plain last-crossing-before-event selection — this is the deceleration proxy the P1
  wire-bias fix left open on 6 September 2026 (see `tasking-roadmap.md`): cable stretch can carry
  the hook geometrically past the wire actually caught into the next wire's threshold while the
  aircraft is already decelerating on deck, and the old logic would report that later, higher
  crossing. Falls back to the previous behaviour whenever no onset was observed (every bolter/
  touch-and-go/waveoff, and any arrest whose deceleration signature was lost to a gap). Relies on
  `plane.velocity`, populated only by the live DCS-gRPC path; `lso.exe file` (ACMI/Tacview replay)
  never sets it, so every offline-replayed fixture still resolves through the fallback path
  unchanged.
- Wire-estimate event correlation (`wire_estimate_at`, `src/track.rs`) now anchors on
  `arrest_deceleration_onset_time` when one was observed, instead of always comparing the DCS
  touchdown event to the last raw wire-plane crossing. Confirmed live 6 September 2026 (evening,
  human F-14B(U) session, 6 recoveries) that the last raw crossing sits 505-1953 ms before the DCS
  event on every single pass — always outside `SAMPLE_GAP_WARNING_MS` (300 ms) — blocking every
  wire estimate that evening, including both DCS-confirmed `WIRE# 1` arrests; the onset itself sat
  only 180-280 ms before that same event on those two arrests. Falls back to the previous
  last-crossing anchor whenever no onset was observed, unchanged. The same live data showed the
  aircraft coasting at near-constant speed for 0.895-0.990 s after the hook geometrically crossed
  wire 1 — well after it had already swept past all four wire thresholds (in ~0.62-0.66 s) — before
  a measurable deceleration began, so `WIRE_ARREST_ONSET_TOLERANCE_S` is widened from 0.5 to 1.2 s
  to still select that earliest (actually caught) crossing rather than a later one the hook merely
  slid past. Both changes are `PROJECT-DERIVED`, calibrated on only 2 live samples (same pilot/
  aircraft type), and still need revalidation on a broader live corpus and on a fresh live
  recording (this fix was derived from an already-captured log, not exercised by a new live test).
- `groove_time_secs`: the recovery report now serializes the groove duration (previously computed
  but visible only in the Discord embed), so `_OK_` eligibility can be checked without Discord
  configured.
- `wind_reference_probes`: diagnostic-only field surfacing the two raw `GetWind` responses (each
  altitude/heading/speed) behind `wind_reference_established`, plus a DEBUG-level log of each probe
  individually (and of the separate report-time `GetWind` query, previously only logged on failure).
  Added to investigate a confirmed live anomaly (two reports out of eight reading `180deg/0.0 m/s`
  against a consistent `95deg/0.99-1.42 m/s` on the other six, same ship/mission/timeframe) — no
  change to the AoA correction logic itself; see `tasking-roadmap.md` for what this is meant to
  determine on the next live test.
- Automatic `_OK_` grade (`is_amplitude_perfect`/`grade_from_gates`, `project-derived-v4`): a pass
  already `Ok` by every existing rule is upgraded to `_OK_` (5.0 points) when every gate and every
  continuous sample stays inside a tighter GS/lineup band (`PROJECT-DERIVED`, borrowed from the
  MOOSE `Ops.Airboss` mod) and `groove_time_secs` falls within the NATOPS-documented 15-18 s groove
  window (NAVAIR 00-80T-105 §6.2.4.3). Independent of the wire number caught; never available to a
  touch-and-go.
- Hook-position calibration (touch-and-go vs bolter) extended from the F/A-18C to the VNAO T-45
  (draw argument index 25, shared with the F/A-18C) and the F-14A/B/B(U) (index 1305), via new
  `AirplaneInfo::hook_draw_argument`. The `<=0.2`=up/`>=0.8`=down polarity is empirically
  confirmed for the F/A-18C and was subsequently confirmed live in both directions for the T-45
  and F-14B(U); F-14A/F-14B still reuse it as an assumption pending type-specific live validation.
- A dedicated sink-rate/bank-angle Cut (`dangerous_sink_rate_or_bank`, `src/grading.rs`): a
  sustained (>=3 consecutive samples) sink rate >=8.0 m/s or bank >=30 degrees inside the
  quarter-NM grades the pass `C`. `PROJECT-DERIVED`; NATOPS documents sink rate and bank as
  waveoff-judgment factors but codifies no numeric threshold for either.
- CATOBAR groove-entry stable-axis detector (`groove_stability_measurement`, `src/track.rs`): in
  addition to the distance/altitude box, entry requires `|lineup| <= 2°`, `|bank| <= 10°`, fitted
  ground-track error `<= 10°`, fitted one-second lineup trend `<= 0.5°/s`, all continuously true
  for 0.75 source seconds with any capture gap above 300 ms resetting persistence. Calibrated over
  all 12 F-14B(U) reports from 7 September 2026; it delays the two confirmed premature entries but
  does not force a 15–18-second duration. CATOBAR only; V/STOL keeps the box alone.
- A persistence guard on continuous-trajectory amplitude (`PERSISTENCE_MIN_CONSECUTIVE_SAMPLES =
  2`): an isolated frame above the slight/significant threshold no longer counts alone. Never
  applied to the Cut threshold or the late-approach weighting, which stay sensitive to a single
  sample. An overcorrection/oscillation check (`OSCILLATION_MIN_REVERSALS`/
  `OSCILLATION_MIN_SWING_DEG`) also caps a pass at `(OK)` when GS/lineup shows repeated direction
  reversals over the same 4-second window used by the correction-trend check, even when the net
  deviation is near zero.
- `sink_rate_mps`/`bank_deg` in `trajectory_deviations`, and `roll_deg` in `datums`: contextual
  telemetry, scored only through the dedicated Cut above.
- `trajectory_deviations`: a continuous GS/lineup series computed from groove entry to touchdown
  (additive JSON field alongside `gate_deviations`), and used as a second, continuous source of
  amplitude for `PassGrade` next to the three point-in-time gates (`PROJECT-DERIVED`; see
  `AGENTS.md`).
- A correction-trend check on that same trajectory: a pass whose GS/lineup deviation is still
  measurably worsening in the final 4 seconds before touchdown is capped at `(OK)` instead of
  `Ok`, matching NATOPS' own OK ("reasonable deviations with good corrections") vs (OK) ("fair —
  reasonable deviations") distinction. Never used to raise a grade amplitude placed lower, and
  never checked once a pass is already below `Ok` (`PROJECT-DERIVED`; see
  `AGENTS.md`, "Gates, outcomes et câble").
- A late-approach severity check: a moderate GS/lineup deviation (above `LATE_WINDOW_GS_DEG`/
  `LATE_WINDOW_LU_DEG`, between the general slight/significant thresholds) found inside the last
  150 m before the ramp caps an otherwise-`Ok`/`(OK)` pass at `--` instead, since there is no
  distance left to correct it there. The identical deviation earlier in the approach is graded
  normally. Never raises a grade, never affects an already-`NoGrade`/`Cut` result, never touches
  Cut itself (`PROJECT-DERIVED`; see `AGENTS.md`, "Gates, outcomes et câble").
- `wind_heading_deg`/`wind_speed_mps`: contextual wind at the carrier's position, in the JSON
  report for every recovery (previously queried only for the Discord embed, and not persisted).
  Never affects `pass_grade`/`grade_points`; absent in `--positions-only`.
- `aoa` in `datums`/`pattern_datums` is now wind-corrected once a wind reference is established
  (two `AtmosphereService.GetWind` calls at groove entry, interpolated by altitude for the rest of
  the recovery — DCS wind is deterministic and altitude-dependent, not time-varying) instead of
  the raw nose-vs-ground-velocity angle, which was systematically biased by wind (always present
  during carrier ops) and mixed sideslip/crab into a single always-positive value. New additive
  `wind_reference_established` field records whether the correction applied; falls back to the raw
  approximation, never a fabricated value, when it did not (`PROJECT-DERIVED`; see
  `AGENTS.md`, "Gates, outcomes et câble"). Still chart/report context only, never scored.
- `lso.exe cadence-ab`: an offline diagnostic that replays already-recorded JSON reports'
  `datums` with an artificially reduced pre-groove sampling cadence and compares the resulting
  gates/trajectory/grade to the full cadence actually recorded, over a file or a directory
  searched recursively. Purely a measurement tool for the still-open adaptive-cadence question
  (B.2 of the notation/cadence work); it never changes live recording, the fork, or the input
  files.
- Source-buffered `RecoveryTelemetry` acquisition with idempotent start/read/stop lifecycle,
  exclusive sequence cursors, full-batch processing, epoch/identity validation, explicit
  retention/capacity loss and invalid-unit diagnostics, plus unary rollback through
  `--position-source unary`.
- Optional global DCS-gRPC `X-API-Key` injection from `DCS_GRPC_API_KEY` (or the variable selected by
  `--api-key-env`), with sensitive metadata marking and no token logging.
- Independent `EventCorrelator` and `ReportPipeline` components, including additive event-stream
  status/outcome-confirmation evidence in schema-v3 JSON.
- A priority `PositionCollector`, `--positions-only` baseline mode, optional suspension of background
  detector transforms, `Skip` missed-tick scheduling and per-recovery acquisition percentiles.
- Build Git commit/dirty provenance, explicit DCS-gRPC client/server API-line compatibility, sliding
  telemetry health and additive primary/secondary causes (SQLite migration 6).
- Hook gRPC status codes and recent-evidence ring retention.

- Session/generation-aware supervision, two-second RPC/watchdog deadlines, monotonic freshness and
  explicit skew/gap diagnostics with conservative short extrapolation.
- Strict AV-8B/Tarawa and hook-aircraft/arrested-carrier pairing, slot/UCID human identity and
  session-scoped AI identity.
- Bracketed gate interpolation with `Valid`, `Late`, `Missing` and `Invalid` evidence, plus ordered
  raw `Land`/`RunwayTouch`/LQM evidence and raw hook observations.
- Separate estimated/DCS wire provenance, divergence, confidence, completeness, cause and grading
  version in structured reports and additive SQLite migrations.
- Bounded telemetry/event buffers and runtime RPC, stream, queue, IO and render metrics.
- Simplified NAVAIR-style grading from 3/4, 1/2, and 1/4 nm glideslope and lineup samples, with
  `_OK_`, `OK`, `(OK)`, `--`, `C`, `B`, and `WO` labels and numeric points.
- Neutral unknown-initiator waveoff/go-around evidence, conservative touch-and-go handling, and
  explicit pass outcome storage.
- A second PNG showing the overhead carrier pattern in the BRC frame.
- Pretty-printed JSON recovery reports with gate samples, final-approach datums, and mission time.
- Persistent `<out-dir>/lso.db` storage, automatic migrations for older databases, and pilot UCID,
  aircraft, map, UTC grade time, mission time, points, and outcome fields.
- Optional HTTP greenie board (`--web-port`) and `/api/passes` JSON endpoint.
- Session greenie board printed on shutdown.
- Richer Discord embeds with map, UTC and mission time, grade/points, outcome, gate deviations, DCS
  notation translated to plain English, wind, and groove time. Both approach and pattern PNGs are
  attached; ACMI is attached unless disabled.
- `--no-acmi` to keep charts and JSON without saving Tacview recordings.
- `--no-acmi` now also skips TacView serialization and ACMI-only metadata/unit RPCs instead of only
  suppressing the final file.
- Discord "Why This Grade" field: a short, plain-language explanation of the specific rule that
  produced the pass grade (e.g. "(OK): drifted 0.6° high on glideslope — OK needs better than
  0.5°."), or the existing telemetry-unavailability message when grading itself was unavailable.
  Built by new `grade_from_gates_with_reason`/`compute_pass_grade_with_reason` (`src/grading.rs`),
  which `grade_from_gates`/`compute_pass_grade` now wrap, so the displayed reason can never diverge
  from the actual grade (same single-source-of-truth rationale as the `wire_estimated`/
  `wire_estimation` fix above). Stored on `TrackResult::grade_reason`. Replaces the separate
  "Technical status" field, which is now folded into this one.
- Discord "LSO Notes" fallback (`describe_measured_deviations`, `src/grading.rs`) for a touch-and-go,
  which DCS never sends a `LandingQualityMark` comment for (confirmed live 6 September 2026: 3 of 3
  T&G passes in one session had no `dcs_grading` at all). Explicitly labelled as measured by LSO,
  never phrased to resemble a DCS/NATOPS comment.
- Diagnostic logging for the next live investigation round: `wire_estimate_at` confidence/reason,
  3/4 NM gate eligibility, groove/touchdown timing summary, and the roll-out bank/track-angle check
  are now logged (DEBUG/TRACE); a geometric `Bolter` refused by `GRADE:WO` is now logged (INFO); a
  new `ActivePriorityPlanes::active_count` surfaces genuine concurrent-recovery overlap (INFO) when
  `--suspend-detectors-during-recovery` is set; the two false-start abandon paths in
  `record_recovery` are promoted from DEBUG to INFO with elapsed time and lowest altitude reached.

### Fixed

- A matching DCS `GRADE:WO` LQM now establishes `WaveoffUnknown` on the current track immediately,
  allowing the existing departure guard to finalize that attempt before the next circuit. This
  prevents successive waveoffs and a later arrested landing from being collapsed into one report,
  where the first WO consumed the later authoritative `WIRE#` as a duplicate. Event diagnostics
  now report such an explicit DCS waveoff as outcome-confirmed while retaining unknown initiator;
  regression coverage uses the observed `WO -> WO -> WIRE# 2` sequence
  (`src/track.rs`, `src/tasks/event_correlator.rs`).
- Invalid buffered unit observations were reduced to an aggregate count and attributed using the
  track's state when a late batch arrived; post-touch errors could therefore revoke an otherwise
  usable pass. Attribution now runs at finish from each observation's own source capture time:
  before-groove and post-touch are diagnostic only, in-groove is blocking, and genuinely missing
  source time is explicitly indeterminate with conservative unavailability. Source statuses are
  preserved rather than relabelled `TimeWentBackwards` (`src/tasks/position_collector.rs`,
  `src/track.rs`).
- `wire_estimated` could diverge from the diagnostic `wire_estimation` when the `Land` event
  correlation raced ahead of the positional wire-crossing update that produced the same value;
  `cable_estimated` is now always reconciled once, in `Track::finish()`, against the full
  wire-crossing history.
- `trajectory_deviations`' `atan2`-based GS/lineup angles could explode as the remaining distance
  to the deck approached zero: samples below `TRAJECTORY_MIN_DISTANCE_M = 3 m` are no longer pushed
  at all, and below `NEAR_TOUCHDOWN_ANGLE_REFERENCE_M = 75 m` the angle is computed against that
  fixed reference distance instead of the shrinking true distance — an ordinary few-decimetre
  flare/reference offset near the ramp no longer manufactures a many-degree deviation, while a real,
  larger offset still degrades the grade or trips the Cut as before.
- A go-around that overflew the deck well above deck level was classified `Bolter` instead of
  `WaveoffUnknown`; `crossed_deck_threshold` now also requires the aircraft to be near deck level
  (`DECK_CROSSING_ALT_CAP_FT = 50 ft`) at the moment of crossing.
- Confirmed live 5 September 2026 (evening, human test): the 50 ft guard above still let a
  purely geometric deck crossing with no confirmed contact and no DCS event at all (survol
  measured at 8.7 m) be classified `Bolter`. The geometry-only `Bolter` path (no event ever
  correlated) now additionally requires hook altitude at the crossing to be at or below
  `DECK_CONTACT_CONFIRMATION_ALT_M = 1.0 m` (`deck_crossing_confirmed_contact`); otherwise the
  pass is `WaveoffUnknown`. Separately, `Track::finish()` now refuses a `Bolter` outright when the
  DCS LQM itself opens with `GRADE:WO` (`dcs_grade_is_waveoff`) — not inventing a waveoff author,
  only declining a bolter DCS's own grading directly contradicts, as observed on a pass graded
  `GRADE:WO ... WO(AFU)IC` by the LSO with no `runway_touch`/`land` event.
- F-14 (all variants) hook geometry (`F14_HOOK`, `src/data.rs`) modelled the hook ~0.8-1.1 m below
  actual deck level while the aircraft was physically on deck/rolling through a wire (T-45 reads
  ~0.0 m at touchdown by comparison). Corrected with an empirical `+1.0 m` vertical offset on top
  of the ModelViewer2-extracted position, pending a fresh ModelViewer2 remeasurement and human
  confirmation on F-14A/F-14B specifically (see `tasking-roadmap.md`). This bias was feeding a
  spurious "hook below deck ⇒ contact" reading on the item above, inflating near-deck GS
  deviations, and is the likely common cause of the wire-estimate bias tracked separately.
- Hook-position calibration (`calibrated_hook_state`) could read a raw sample taken while the
  crosse was physically pressed against the deck (reads `0.0`, i.e. "up") as evidence, because the
  cut-off used to select which samples to interpret was the event-correlated `landing_time`, which
  lags true physical contact by ~0.2-1 s. On a confirmed live T-45 trap this window alone would
  have produced an invented `TouchAndGo` on a real arrest without the DCS LQM as a safety net.
  Interpretation is now frozen at the first *geometric* hook contact
  (`first_hook_ground_contact_time`, `alt <= 0.0`), whichever of that or `landing_time` fires
  first.
- `wire_estimate_at` (`Track::finish()`) could report `confidence: "high"` from tight timing
  brackets alone, even though a tight bracket only proves the crossing was measured precisely, not
  that the aircraft actually stopped there — confirmed live 5 September 2026 (evening) on
  survols/bolters with no arrest at all reading a semantically false "high" wire estimate. `"high"`
  now additionally requires a DCS-confirmed arrest (a parsed LQM `WIRE#`); without one, confidence
  is capped at `"medium"`. Wire selection separately uses the sustained-deceleration onset and its
  1.2 s crossing window described under Added; both remain pending fresh live revalidation.
- Event-stream errors and clean closure no longer become positional `telemetry_gap`; existing gates
  remain intact while outcome availability is assessed separately.
- Plane/carrier respawns with a changed ID abort every stale same-name task within the current
  session/generation, preventing old-ID collectors from polling a current name.
- DCS/LQM wire parsing accepts only cables 1-4 and rejects zero, overflow and malformed suffixes.
- JSON, ACMI and rendered files use atomic create-if-absent publication on Windows and Unix; the JSON
  winner alone may continue to SQLite/render/Discord, and temporary files/directories are cleaned.
- Positions-only ignores missing or invalid Discord user configuration and does not start event,
  hook, ACMI, SQLite, dashboard, render, board or Discord components.
- Errors now retain useful IO paths, JSON line/column data and underlying JSON, SQLite, rendering,
  ACMI and Discord causes.
- Git dirty provenance now intentionally covers tracked files only, with tracked-path/index/HEAD
  rebuild triggers and deterministic parser tests; untracked files and `target/` are excluded.
- CI uses locked build/tests, all-target Clippy with warnings denied, rustfmt, and a pinned locked
  `cargo-audit` installation that consumes the existing `.cargo/audit.toml` ignore list unchanged.
- Detector suspension is scoped to the aircraft already being collected, so a second aircraft can
  still start a simultaneous recovery; positions-only no longer opens or migrates SQLite.
- Unconfirmed arrest no longer overwrites telemetry/gate causes; all independent unavailability
  causes are retained and SQLite completeness values now use the JSON snake-case vocabulary.
- Hook gRPC codes use documented snake-case names, baseline manifests are strict, Git dirty-state
  rebuild tracking covers every tracked file, and acquisition percentiles use bounded online
  histograms instead of unbounded vectors and end-of-pass sorting.
- Positions-only skips TacView update construction, and the direct Axum dependency is aligned with
  Tonic's 0.8 dependency line.
- Repaired the malformed Discord block left by the previous merge.
- Hook/event diagnostic truncation no longer changes positional completeness or masks
  `insufficient_gates`; hook history retains the newest 512 observations.
- Wire crossings are segmented at final entry, DCS/LQM wire evidence remains visible when the Rust
  estimate is unavailable, and each invalid gate displays its own bracket gap.
- Additional F-14 type aliases and distinct F-14A, F-14B, and F-14B(U) display names.
- Carrier-position EMA smoothing for final-approach geometry.
- Independent, timestamped hook sampling with configurable 2-4 Hz cadence, 250-300 ms timeout and
  a legacy-inline A/B switch; per-RPC and loop/tick latency percentiles; live telemetry health.
- Schema-v3 report evidence for hook freshness, component versions, grading availability and
  continuous wire-plane crossings; additive SQLite migration version 5.
- Recovery-monitor tasks for respawned units replace stale tasks instead of accumulating duplicate
  recordings after mission changes.
- Recording ends when a plane exits the 3.5 nm / 1,100 ft pattern envelope, preventing indefinite
  ACMI capture after a missed approach or mission change.
- Carrier-position smoothing reduces periodic sawtooth artifacts in final-approach charts and gate
  measurements.
- CATOBAR charts select the latest continuous inbound branch, preventing earlier overhead-pattern
  points from joining the real final as a false vertical drop.
- F-14B(U) identification and trap-sheet naming.
- Gate brackets use only their actual endpoint interval and can recover from an isolated degraded
  sample without crossing a real cut; frozen DCS timestamps now age and trip the watchdog.
- Pattern-only gaps no longer invalidate the scored groove, while gate/groove gaps remain blocking.
- Fragmented CATOBAR grooves render as separate labelled fragments instead of disappearing or being
  connected artificially. A late RunwayTouch transform can no longer manufacture a wire-4 crossing;
  an estimate now requires a continuous crossing correlated within 300 ms of the event.

### Changed

- Multi-circuit pattern PNGs no longer draw every circuit as one equally prominent polyline. The
  renderer splits confirmed approach/departure reversals and telemetry discontinuities into
  independent branches, keeps AoA colours on the branch containing groove entry (touchdown/latest
  fallback), and draws older branches as thin grey context without artificial joins. Track
  lifecycle, telemetry and grading are unchanged (`src/draw.rs`).
- Telemetry health now reports source capture spacing and delivery age as separate maxima, scored
  maxima, warning ratios and p50/p95/p99 distributions while retaining legacy worst-of gap fields.
  Reader-observed sequence loss/continuity is separate from source ring capacity/retention churn;
  no 300 ms/1,000 ms rule was relaxed and delayed capture is not interpolated
  (`src/track.rs`, `src/tasks/position_collector.rs`).
- Hook history is a documented recent-evidence ring of 2,048 entries (~8.5 minutes at 4 Hz), with
  capacity, policy, retained DCS interval, truncation reason and dropped count in JSON. It preserves
  final-window/contact evidence and remains independent from position collection; polarity and
  stability logic are unchanged (`src/track.rs`).
- The CATOBAR ground-track proxy fits least-squares position over all valid inbound samples in its
  two-second buffer rather than relying on two endpoints. The stricter stable-axis contract is
  documented under Added. The geometric AoA remains excluded because it is not a reliable on-speed
  signal (`src/track.rs`).
- CATOBAR `_OK_`/`OK`/`(OK)` no longer unconditionally requires the 3/4 NM gate
  (`GateDeviations::all_valid`/`three_quarter_counts`, `src/track.rs`; `grade_from_gates`,
  `src/grading.rs`): when that gate was captured *before* roll-out-confirmed groove entry
  (`Track::groove_entry_time`) -- present or not, valid or not -- it counts toward neither
  completeness nor GS/lineup amplitude, and only the 1/2 NM and 1/4 NM gates (plus the continuous
  trajectory) are required/scored. On a real Case I pattern the 3/4 NM gate routinely falls in the
  base-to-final turn rather than the groove (confirmed live 5 September 2026, evening: 7 of 8 human
  passes, lineup up to -10.5° at that gate), imposing `--` regardless of the actual groove that
  followed. A 3/4 NM gate captured *after* groove entry is unaffected. V/STOL keeps the historical
  unconditional rule (it has no roll-out-confirmed groove entry to anchor this on); `cadence-ab`
  also keeps it, since it never re-derives groove entry from a replay. `PROJECT-DERIVED`; not
  revalidated on live mission data yet (no NATOPS text makes any fixed gate crossing a
  qualification requirement in the first place -- see `AGENTS.md`, "Gates, outcomes et câble").
- CATOBAR grading now takes the worst GS/lineup amplitude across the continuous trajectory as well
  as the three gates, not the three gates alone; a significant excursion strictly between two gates
  (previously invisible to grading) can now downgrade the pass, and a dip below the Cut threshold
  anywhere at or inside the quarter-NM distance is caught, not only exactly at the gate crossing.
  This can only make the reported amplitude equal or worse than before, never better.
- Pilot-facing surfaces (Discord embed, PNG chart, SQLite/greenie-board log) now always show the
  DCS/LQM wire alone when it is available, instead of ever displaying it next to a diverging Rust
  geometric estimate (`Grading::pilot_facing_outcome`); the full JSON `outcome` field still records
  both wire values side by side for diagnostics.
- Full-pattern JSON `datums` are now subsampled to one in four outside the scoring-relevant window
  (before groove entry and beyond ¾ nm / 500 ft); the scoring zone itself, gate evidence and
  grading are unaffected, only the pattern/break portion of the report shrinks.
- DCS-gRPC client stubs are aligned with the sibling `0.10.0` server checkout while its commit is
  unpublished; release packaging must replace the local path with a reviewed immutable remote pin.
- The original MOOSE-style automatic `_OK_` rule (wire-3 plus a 15-18.99 s groove-time window) was
  disabled; `_OK_` was reserved for an explicit official/manual grade for a time. A different,
  wire-independent automatic `_OK_` rule was later added — see "Added" above.
- PNG rendering and SQLite work run outside latency-sensitive sampling tasks. Atomic artifact names
  include session/generation/unit identity and database inserts are idempotent.
- The HTTP dashboard now binds to `127.0.0.1` and returns HTTP 500 on database failure.
- The detection envelope now captures the full pattern: 200 m to 3.5 nm from the carrier and at or
  below 1,100 ft MSL, without nose-pointing or rear-hemisphere checks.
- Gate sampling is restricted to inbound crossings below 500 ft above the deck, and groove entry
  also requires lineup within 10 degrees.
- The earlier DCS-gRPC migration moved client stubs to the official sevenfifty777 fork release tag `v0.9.0`,
  resolved in `Cargo.lock` to commit `5bd6d6e42491c8697a5c5a95e80a2e689923bd3b`; `tonic` was
  updated to 0.13.
- Unit discovery safely ignores DCS units whose optional type field is absent.
- T-45 AoA brackets now use values derived from the VNAO T-45 display-electronics data instead of
  the former F/A-18C copy.
- F/A-18C CQ touch-and-go recognition now requires stable, timestamped pre-touch hook evidence;
  uncalibrated modules remain unknown. Technical unavailability is separate from pilot performance.
- Discord "Gates (GS / LU)" field now shows degrees instead of feet, matching every other angle
  shown in the embed.

### Security and dependencies

- The lockfile was refreshed for DCS-gRPC 0.9.0 and its gRPC stack.
- Known vulnerable transitive versions identified during the migration were updated; the audit was
  clean at that time. Current `cargo audit` allowances are tracked directly in `.cargo/audit.toml`,
  not duplicated here since they change independently of this migration.

## 0.2.0 - 2024-11-10

- Initial tagged `0.2.0` release. It provided live DCS-gRPC monitoring, carrier-relative recovery
  charts, wire estimation, compressed ACMI recording, Discord webhook delivery, and ACMI replay.

Earlier tags: `0.1.1`, `0.1.0`.
