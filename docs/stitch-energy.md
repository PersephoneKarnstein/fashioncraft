# The stitch energy: a bounded pull, and welded seams

A seam is sewn by stitch samples, each a point of one boundary paired with a point of the other
by rest arclength (`src/garment/seam.rs`, `CompiledSeam::samples`), with a weight `w` in metres
of seam. Until 29 December 2026 every sample was the quadratic penalty `½ k w |gap|²` with
`k` = `DEFAULT_SEAM_STIFFNESS` = 50 kN per metre of seam, inside the implicit objective of every
solver (the VBD sweeps, the coupled seam blocks, the Newton reference, the energy audit and the
GPU kernels). Its pull grows with the gap, so a shoulder seam that starts 43 cm open pulls with
about 3 kN on a piece that weighs a tenth of a kilogram, and the shell shuts in three steps at
8 m/s, turning or folding the pieces round the body (the made-to-measure blocks on
`feature/corset`, `docs/sewing.md` there; issue #107).

## The capped stitch energy (#107)

Each sample's pull along its gap is (`seam::capped_pull`, with `K = k w`):

- `K r` while the gap `r ≤ g₀`: the quadratic energy `½ K r²`, unchanged;
- `K g₀ (1 + s − s² / 2)` with `s = (r − g₀) / g₀` up to `r = 2 g₀`, rising smoothly from
  `K g₀` to `1.5 K g₀` with a level slope there (the energy `K g₀² (½ + s + s² / 2 − s³ / 6)`);
- `1.5 K g₀` beyond: the energy linear in the gap, `K g₀² · 11 / 6 + 1.5 K g₀ (r − 2 g₀)`.

A sample pulls with at most `1.5 K g₀` whatever the gap, about `1.5 k g₀` per metre of seam,
against the kilonewtons of the quadratic a few decimetres out. The energy is C² (continuous
with its gradient and Hessian at both joins) and convex, its Hessian
`φ′ ĝ ĝᵀ + φ / r (I − ĝ ĝᵀ)` positive semi-definite everywhere, so the sewing stays in the same
implicit objective, gradient and Hessian as the cloth, with nothing projected after a solve.
Under the cap gap nothing changes: a solver going on from a rested state whose gaps are all
under it takes the same steps bit for bit with or without the cap
(`tests/stitch_cap.rs::a_seam_at_rest_under_the_cap_is_exactly_where_it_was`).

**Opt-in.** Every seam compiles unbounded (`CompiledSeam::cap_gap_m` infinite: the quadratic
law every document has had, so every existing garment drafts, starts and drapes as before). A
garment is capped on purpose with `CompiledGarment::with_seam_cap(g₀)` (tacks stay unbounded,
as a button must hold whatever pulls on it) and handed to a running solver with
`VbdSolver::set_garment`, which refreshes each stitch's cap with its stiffness: a dressing
caps its start and lifts the cap once the seams are shut, in place of the stiffness ramp and
the per-seam 6 N cap on `feature/corset`, with the bound inside the objective on every solver
meanwhile. `seam::SEAM_CAP_GAP_M` = 3 cm is the measured value for that.

**Why not a default.** Drawn on every garment at `g₀` = 1 cm (a bound of 750 N per metre of
seam), the cap changed three drapes of the CPU suites for the worse: a leather bomber's
shoulder seam stayed 14.3 mm open, the bounded pull no longer enough to drag the stiff shell
over the body's friction, a muscular man's polo cuffs strained 12.9 % (7.3 % before) and the
trench's lapel notch settled at 9.2 mm (limit 10). At 3 cm (2.25 kN per metre) the bomber and
the polo were as before and the trench's notch still differed (6.5 mm on Woman · medium). A cap
low enough to bound the start is high enough to change how some seams settle, and that is a
judgement per garment, by eye, not a block decision: the same conclusion as the scye's on
`feature/scye-pitches`. The other failures at the capped default were tests that state the
quadratic law at large gaps or pin a bit-for-bit trajectory, and a torture sweep of seam folds
that crushed a face under the gentler pull; all pass unchanged with the law unbounded.

Issue #107 asked for a Huber energy, quadratic under `g₀` and linear past it. That was the first
cut: its gradient is continuous but its Hessian jumps at `g₀`, and the Newton reference solver,
whose line-searched steps crossed the kink on a multi-layer seam, converged only linearly. The
band from `g₀` to `2 g₀` smooths the Hessian; past it the energy is exactly the linear one
asked for, with the bound `1.5 K g₀` in place of `K g₀`.

**What the cap changes, and what it does not.** A drape whose *accepted* states keep every gap
under `g₀` can still differ from the unbounded one: the VBD local step backtracks along its
Newton direction and judges each trial by the energy there, and a far trial, with that vertex's
gap past the cap, has less sewing energy under the cap, so a trial the quadratic refused can be
accepted and the path on from it differs (the three-layer waistband skirt of
`tests/multilayer_seams.rs` closed to the same 0.3 mm with its layers swinging differently when
the cap was the default). The Newton reference solver needed one more thing: near a minimum
the decrease a step promises falls under the objective's floating-point resolution, and its
Armijo test passed or failed on roundoff, leaving the iterate crawling at a residual of
2 × 10⁻¹⁰ N on 0.13 J with steps that were random fractions of Newton's; the stiff quadratic
seams had hidden this by passing the full step by luck. The test now allows `16 ε |E|` of
roundoff, and the reference converges to its 10⁻¹² N tolerance on the fanned three-panel and
multi-layer fixtures with the cap on.

Where it lives, one expression for all (`seam::stitch_energy`, generic over the solvers'
scalar and automatic-differentiation types):

- `VbdSolver::local` (`src/vbd.rs`), the per-vertex energy the CPU sweeps minimise, and the
  coupled seam blocks (`src/vbd/seam_blocks.rs`);
- `CompiledSeam::energy` and `CompiledSeam::elements` (`StitchPoint::element`: the gradient and
  the exact semi-definite Hessian), which the Newton reference solver, the energy audit
  (`sewing_j`) and the solver lab assemble;
- the GPU kernel (`src/vbd.wgsl`, term kind 2: `b.y` carries the cap gap, 0 keeps the
  quadratic for a mouse grab or a tack), evaluated in both `evaluate` and `energy_value` with
  the same three stretches, so the GPU keeps the CPU's objective. The kernel validates without a GPU
  (`tests/vbd_shader.rs`); it was **not run on hardware** for this change (no GPU authorised in
  the session), so its parity with the CPU rests on the formulas, not a measurement.

The solver lab's constraints (`src/solver_lab/constraints.rs`) and its dense patch factor
the quadratic penalty only; a capped garment is not represented there. `VbdSolver::set_garment`
refreshes each stitch's cap with its stiffness, so a dressing may lower or raise the cap as it
does the stiffness.

**Measured** (CPU, 29 December 2026, `tests/stitch_cap.rs`, the two-panel demo's 40 × 60 cm
right panel moved 40 cm from the left one's sewn edge, no gravity, 120 Hz): at a 1 cm cap the
seam's bounded pull is 45 N on a 48 g piece and the fastest vertex reached 25.8 m/s against
51.6 m/s unbounded, the seam under 5 mm at 0.175 s against 0.133 s, 0.8 mm against 0.4 mm at
1.5 s; at the 3 cm value the bounded pull is 135 N, peak 46.8 m/s against 51.6, shut under 5 mm at 0.133 s like the unbounded seam, 0.3 mm at 1.5 s. The per-sample pull never exceeds `1.5 k w g₀` (checked
on every sample's gradient), the gradient and Hessian match finite differences of the energy
under the cap, in the band and past twice the cap, and the Hessian is semi-definite along
random directions. A bounded pull is not a gentle start by itself: the sibling engine measured
6.6 m/s under a 6 N cap per seam, and the corset branch's quiet sewing (stiffness from a
thousandth rising over 0.3 s, velocities dropped) is still what keeps the first steps from
whipping; the cap bounds the worst of it inside the objective, on every solver, without
refreshing the seams while it is on.

## Welded seams (#108)

WELD_SECTION
