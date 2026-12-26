//! GarmentSpec corsets: the 1860 closed-front corset drafted from the avatar's measurements.
//! It compiles on the 1.75 m mannequin and on the mannequin reshaped to 161 cm, is sewn cleanly
//! with every seam exactly as long on both sides, starts clear of the avatar, and its gores are
//! as wide at the waist and the bust as the block says (the body's girths, taken in). Laced
//! shut spirally through the eyelets down its back, it closes on an avatar reshaped to the
//! corseted girths and rests where it was drafted; on the avatar as it is the lacing stays
//! further open: the body does not compress, so the reduction is not lost. Everything here
//! runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    garment::CompiledGarment,
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::{GarmentTemplate, arrangement::load_sidecar, seam::audit},
    garment_spec::{self, Body, GarmentSpec},
    model::State,
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

type Avatar = (SurfaceMesh, BTreeMap<String, DVec3>);

fn mannequin() -> Avatar {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let joints = load_sidecar(&path)
        .unwrap()
        .unwrap()
        .landmarks
        .into_iter()
        .map(|l| (l.id, l.position_m))
        .collect();
    (SurfaceMesh::load_obj(&path).unwrap(), joints)
}

/// The mannequin reshaped to a 1.61 m woman's proportions, as the library's first avatar.
fn petite() -> Avatar {
    let (surface, joints) = mannequin();
    let now = measure(&surface, &joints).unwrap();
    reshape(
        &surface,
        &joints,
        &BodyMeasurements {
            height_m: 1.61,
            bust_m: now.bust_m - 0.02,
            waist_m: now.waist_m - 0.03,
            hip_m: now.hip_m,
            arm_m: now.arm_m - 0.05,
            inseam_m: now.inseam_m * 1.61 / 1.75,
        },
    )
    .unwrap()
}

/// `avatar` reshaped to a waist and bust `waist` and `bust` metres smaller than its own: the
/// body a corset cut to its reduction closes on.
fn corseted(avatar: &Avatar, waist: f64, bust: f64) -> Avatar {
    let now = measure(&avatar.0, &avatar.1).unwrap();
    reshape(
        &avatar.0,
        &avatar.1,
        &BodyMeasurements {
            height_m: now.height_m,
            bust_m: now.bust_m - bust,
            waist_m: now.waist_m - waist,
            hip_m: now.hip_m,
            arm_m: now.arm_m,
            inseam_m: now.inseam_m,
        },
    )
    .unwrap()
}

fn spec(v: Value) -> GarmentSpec {
    serde_json::from_value(v).unwrap()
}

fn build(v: &Value, avatar: &Avatar) -> garment_spec::Compiled {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec(v.clone()), &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
}

fn compile_error(v: Value) -> String {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    match serde_json::from_value::<GarmentSpec>(v.clone()) {
        Err(e) => e.to_string(),
        Ok(s) => garment_spec::compile(&s, &body, None)
            .err()
            .unwrap_or_default(),
    }
}

/// The sewing audit is valid and every seam joins equal lengths along every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    assert_eq!(
        report.seams.len(),
        9,
        "{what}: four seams a side and the busk"
    );
    for s in &report.seams {
        assert!(s.errors.is_empty(), "{what}: {} {:?}", s.seam_id, s.errors);
        assert!(!s.allow_ease, "{what}: {} is eased", s.seam_id);
        assert!(
            s.intervals.iter().all(|i| !i.requires_easing),
            "{what}: {} would need easing",
            s.seam_id
        );
    }
}

/// Says which pieces an initialization error's faces belong to.
fn whose(garment: &fashioncraft::garment::CompiledGarment, e: &str) -> String {
    let names: Vec<String> = e
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse::<usize>().ok())
        .map(|f| {
            garment
                .panels
                .iter()
                .find(|p| p.triangles.contains(&f))
                .map_or("the avatar".to_owned(), |p| {
                    let t = &garment.mesh.triangles[f];
                    let c: DVec3 = t
                        .vertices
                        .iter()
                        .map(|v| garment.initial_state.x[*v])
                        .sum::<DVec3>()
                        / 3.;
                    format!(
                        "{} at x {:.0} y {:.0} z {:.0} cm",
                        p.id,
                        c.x * 100.,
                        c.y * 100.,
                        c.z * 100.
                    )
                })
        })
        .collect();
    format!("{e} ({})", names.join(", "))
}

fn starts_clear(t: &GarmentTemplate, surface: &SurfaceMesh, what: &str) {
    let garment = Arc::new(t.compile().unwrap());
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// A gore's width at a station: at the waist the length of its waist line (an internal line
/// from its back waist corner to its front one); at the bust the distance between its back
/// and front bust corners (the start of `front-bust` and the end of `back-bust`).
fn width(t: &GarmentTemplate, panel: &str, station: &str) -> f64 {
    let p = t.panels.iter().find(|p| p.id == panel).unwrap();
    let poly = p.polygon.as_ref().unwrap();
    if station == "waist" {
        let line = poly.lines.iter().find(|l| l.id == "waist").unwrap();
        return line.points[0].distance(line.points[1]);
    }
    // A segment is named for where it starts, so the back edge's segments (run upward) end
    // at the corner named: the next segment's point.
    let at = |edge: &str, next: usize| {
        poly.points[(poly
            .edges
            .iter()
            .position(|e| e == edge)
            .unwrap_or_else(|| panic!("{panel} has {edge}"))
            + next)
            % poly.points.len()]
            .x
    };
    (at(&format!("front-{station}"), 0) - at(&format!("back-{station}"), 1)).abs()
}

/// The lacing's eyelets paired across the centre back, right and left, from the top down:
/// each pair's material points.
fn back_eyelets(t: &GarmentTemplate) -> Vec<[fashioncraft::garment::template::TackPoint; 2]> {
    let mut rows: [Vec<fashioncraft::garment::template::TackPoint>; 2] = [vec![], vec![]];
    for l in &t.lacings {
        for e in &l.eyelets {
            let row = if e.panel.ends_with("-right") { 0 } else { 1 };
            if !rows[row].iter().any(|q| q.uv.distance(e.uv) < 1e-9) {
                rows[row].push(e.clone());
            }
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.uv.y.total_cmp(&b.uv.y));
    }
    assert_eq!(rows[0].len(), rows[1].len(), "as many eyelets a side");
    let [r, l] = rows;
    r.into_iter().zip(l).map(|(a, b)| [a, b]).collect()
}

/// How far open the laced back is at each pair of eyelets across it, from the top down.
fn back_openings(t: &GarmentTemplate, garment: &CompiledGarment, state: &State) -> Vec<f64> {
    let at = |p: &fashioncraft::garment::template::TackPoint| -> DVec3 {
        garment
            .material_point(&p.panel, p.uv)
            .unwrap()
            .iter()
            .map(|(v, w)| state.x[*v] * *w)
            .sum()
    };
    back_eyelets(t)
        .iter()
        .map(|[a, b]| at(a).distance(at(b)))
        .collect()
}

/// How far open the laced back is: the mean distance between paired eyelets across it (the
/// pairs at the ends, held by one strand's diagonal alone, splay a little wider).
fn back_opening(t: &GarmentTemplate, garment: &CompiledGarment, state: &State) -> f64 {
    let openings = back_openings(t, garment, state);
    openings.iter().sum::<f64>() / openings.len().max(1) as f64
}

/// Drapes `t` on `avatar` on the CPU until it rests or `seconds`, and checks it: the widest
/// gap of its sewn seams, how far open the laced back is at its widest pair of eyelets, the
/// mean height it rests at, the check and the simulated time.
/// Drapes `t` on `avatar` on the CPU until it rests or `seconds`: the compiled garment and
/// its state.
fn drape(t: &GarmentTemplate, avatar: &Avatar, seconds: f64, what: &str) -> (Arc<CompiledGarment>, State) {
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
    let settings = VbdSettings {
        dt: 1. / 120.,
        iterations: 24,
        friction: 0.3,
        ..Default::default()
    };
    let mut steps = 0;
    while state.time < seconds {
        solver.step(&mut state, &settings, None).unwrap();
        steps += 1;
        if steps % 30 == 0 && state.time >= 1. {
            let (sum, max) = state.v.iter().fold((0., 0f64), |(s, m), v| {
                (s + v.length_squared(), m.max(v.length()))
            });
            let rms = (sum / state.v.len() as f64).sqrt();
            if max < agent_check::SETTLED_MAX_SPEED && rms < agent_check::SETTLED_RMS_SPEED {
                break;
            }
        }
    }
    assert!(state.x.iter().chain(&state.v).all(|p| p.is_finite()));
    (garment, state)
}

fn check_or_set(
    t: &GarmentTemplate,
    avatar: &Avatar,
    seconds: f64,
    what: &str,
) -> (f64, f64, f64, f64, Value, f64) {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let (garment, state) = drape(t, avatar, seconds, what);
    let surface = Arc::new(avatar.0.clone());
    // The window's collider (FittingProject's contact stiffness, no clearance).
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let seams = garment
        .seams
        .iter()
        .filter(|s| !s.is_lace())
        .map(|s| s.max_gap(&state.x))
        .fold(0., f64::max);
    let lacing = back_opening(t, &garment, &state);
    let openings: Vec<String> = back_openings(t, &garment, &state)
        .iter()
        .map(|o| format!("{:.0}", o * 1000.))
        .collect();
    eprintln!("{what}: the back open, pair by pair from the top, mm: {}", openings.join(" "));
    if std::env::var_os("CORSET_LACE_DUMP").is_some() {
        for l in &t.lacings {
            let lengths = fashioncraft::garment::lacing::current_lengths(l, &garment, &state.x).unwrap();
            let pulls = fashioncraft::garment::lacing::tensions(l, &garment, &state.x).unwrap();
            let rows: Vec<String> = lengths
                .iter()
                .zip(&l.rest_m)
                .zip(&pulls)
                .map(|((len, rest), pull)| format!("{:.1}/{:.1}:{pull:.1}N", len * 1000., rest * 1000.))
                .collect();
            eprintln!("{what}: {} stretches length/rest mm: {}", l.id, rows.join(" "));
        }
        let at = |p: &fashioncraft::garment::template::TackPoint| -> DVec3 {
            garment.material_point(&p.panel, p.uv).unwrap().iter().map(|(v, w)| state.x[*v] * *w).sum()
        };
        for [a, b] in back_eyelets(t) {
            let (pa, pb) = (at(&a), at(&b));
            eprintln!("{what}: pair right {:.3?} left {:.3?} d={:.1} dy={:.1}", pa.to_array(), pb.to_array(), pa.distance(pb) * 1000., (pa.y - pb.y) * 1000.);
        }
    }
    let pull = t
        .lacings
        .iter()
        .filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x))
        .flatten()
        .fold(0., f64::max);
    let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
    eprintln!(
        "{what}: after {:.2} s at {:.1} cm mean height, widest seam gap {:.1} mm, the back \
         open {:.1} mm on average across its eyelets, the cord pulling {pull:.1} N at most",
        state.time,
        mean_y * 100.,
        seams * 1000.,
        lacing * 1000.
    );
    let report = agent_check::check(&agent_check::Input {
        template: t,
        live: agent_ops::Live {
            garment: &garment,
            x: &state.x,
            simulated: true,
        },
        v: &state.v,
        body: Some(&collider),
        pressure: None,
        body_cm: Some([
            body.height * 100.,
            body.bust * 100.,
            body.waist * 100.,
            body.hip * 100.,
            body.arm * 100.,
            0.,
        ]),
    });
    (seams, lacing, pull, mean_y, report, state.time)
}

/// Most simulated seconds of a drape.
const SECONDS: f64 = 10.0;

#[test]
fn the_1860_corset_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        let s = body.scale();
        for (what, v) in [
            ("default", json!({"kind": "corset"})),
            ("named", json!({"kind": "corset", "corset": "corset_1860"})),
            (
                "not reduced",
                json!({"kind": "corset", "waist_reduction_cm": 0}),
            ),
        ] {
            let t = build(&v, &avatar).template;
            sewn_cleanly(&t, what);
            starts_clear(&t, &avatar.0, what);
            assert_eq!(t.panels.len(), 10, "{what}: panels");
            assert!(
                t.panels
                    .iter()
                    .all(|p| t.strengthened_panels.contains(&p.id)),
                "{what}: every gore interfaced"
            );
            // The lacing: one cord spiralling through the eyelets down the centre back, no
            // tacks, every stretch with the cord it needs when the edges touch.
            assert!(t.tacks.is_empty(), "{what}: the back is laced, not tacked");
            assert_eq!(t.lacings.len(), 1, "{what}: one cord");
            for l in &t.lacings {
                assert!(l.eyelets.len() >= 16, "{what}: {} eyelets", l.eyelets.len());
                assert_eq!(l.rest_m.len(), l.stretches(), "{what}: a cord length per stretch");
                assert!(l.tied);
                assert!(l.validate(|_| true).is_ok());
            }
            let eyelets = back_eyelets(&t);
            assert!(eyelets.len() >= 8, "{what}: {} pairs of eyelets", eyelets.len());
            let reduction = match what {
                "not reduced" => 0.,
                _ => 0.05 * s,
            };
            let waist: f64 = (1..=5)
                .map(|k| width(&t, &format!("panel-{k}-right"), "waist"))
                .sum();
            assert!(
                (waist - (body.waist - reduction) / 2.).abs() < 1e-3,
                "{what} on {name}: gores {:.1} cm wide at the waist, the block's {:.1}",
                waist * 100.,
                (body.waist - reduction) / 2. * 100.
            );
            let bust: f64 = (1..=5)
                .map(|k| width(&t, &format!("panel-{k}-right"), "bust"))
                .sum();
            assert!(
                (bust - (body.bust - 0.02 * s) / 2.).abs() < 1e-3,
                "{what} on {name}: gores {:.1} cm wide at the bust, the block's {:.1}",
                bust * 100.,
                (body.bust - 0.02 * s) / 2. * 100.
            );
            // The left half is the right's mirror image: each piece is laid out from its own
            // left edge, so the right's least x and the left's greatest x are the same point.
            for k in 1..=5 {
                let xs = |side: &str| {
                    let p = t
                        .panels
                        .iter()
                        .find(|p| p.id == format!("panel-{k}-{side}"))
                        .unwrap();
                    let mut v: Vec<f64> = p
                        .polygon
                        .as_ref()
                        .unwrap()
                        .points
                        .iter()
                        .map(|q| q.x)
                        .collect();
                    v.sort_by(f64::total_cmp);
                    v
                };
                let (r, mut l) = (xs("right"), xs("left"));
                l.reverse();
                let (span_r, span_l) = (r[r.len() - 1] - r[0], l[0] - l[l.len() - 1]);
                assert!(
                    (span_r - span_l).abs() < 1e-9,
                    "{what} on {name}: panel {k} is not mirrored: {span_r} {span_l}"
                );
            }
        }
    }
}

#[test]
fn the_corset_closes_on_the_reshaped_avatar_it_was_cut_for_and_its_lace_pulls_harder_on_one_that_is_not()
{
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let t = build(&json!({"kind": "corset"}), &avatar).template;
    let worn = corseted(&avatar, 0.05 * s, 0.02 * s);
    let (seams, lacing, pull, mean_y, report, time) =
        check_or_set(&t, &worn, SECONDS, "reshaped avatar");
    eprintln!(
        "1860 corset on the avatar reshaped to its girths: check ok {}, strain spots {}, inside \\
         body {}, problems {}",
        report["ok"], report["strain_over_limit"], report["inside_body"], report["problems"]
    );
    assert!(seams <= 0.006, "a seam is {:.1} mm open", seams * 1000.);
    // The back laced shut: the rows of eyelets 1 cm apart (the two insets), the centre-back
    // edges meeting, the cord barely pulling on the body it was cut for.
    assert!(
        lacing < 0.013,
        "the back is {:.1} mm open on average across its eyelets",
        lacing * 1000.
    );
    assert!(pull < 12., "the cord pulls {pull:.1} N on the avatar it was cut for");
    assert_eq!(
        report["inside_body"].as_array().map_or(0, Vec::len),
        0,
        "{report:#}"
    );
    // The cord loads one mesh vertex at each eyelet, so the triangle there strains (a point
    // load on a 2.5 cm mesh); it must stay a spot, under 1 % of its piece.
    for spot in report["strain_over_limit"].as_array().into_iter().flatten() {
        assert!(
            spot["share_of_piece_over_limit_percent"]
                .as_f64()
                .unwrap_or(0.)
                < 1.,
            "strained on the avatar it was cut for: {spot:#}"
        );
    }
    // It rests where it was drafted: laced shut it is a closed tube, and hangs on nothing.
    let start_y = {
        let x = &Arc::new(t.compile().unwrap()).initial_state.x;
        x.iter().map(|p| p.y).sum::<f64>() / x.len() as f64
    };
    assert!(
        (mean_y - start_y).abs() < 0.03,
        "the corset rested {:.1} cm from where it was drafted",
        (mean_y - start_y) * 100.
    );
    let _ = time;
    // The same corset laced on the avatar as it is: the body does not give, so the cord
    // carries the difference (pulling at least twice as hard, the back no further shut) and
    // the corset strains at its seams: the reduction is not lost.
    let (_, lacing_open, pull_open, _, report, _) =
        check_or_set(&t, &avatar, SECONDS, "avatar as it is");
    eprintln!(
        "1860 corset on the avatar as it is: strain spots {}, problems {}",
        report["strain_over_limit"], report["problems"]
    );
    assert!(
        pull_open > 2. * pull && lacing_open > lacing - 0.001,
        "the lace pulls {pull_open:.1} N on the unreduced avatar against {pull:.1} N on the \
         reshaped one, the back {:.1} mm open against {:.1} mm: the waist reduction did nothing",
        lacing_open * 1000.,
        lacing * 1000.
    );
}

/// Writes the 1860 corset, cut to the mannequin's own waist, as a fitting project beside the
/// mannequin for the editor to open (`CORSET_PROJECT_OUT=<dir> cargo test -- --ignored`).
#[test]
#[ignore = "writes a project where CORSET_PROJECT_OUT says"]
fn write_the_1860_project() {
    let Some(dir) = std::env::var_os("CORSET_PROJECT_OUT") else {
        return;
    };
    let avatar = mannequin();
    let c = build(
        &json!({"kind": "corset", "waist_reduction_cm": 0, "color_rgb": [120, 40, 30]}),
        &avatar,
    );
    let mannequin_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let mut project = fashioncraft::fitting::FittingProject::empty(mannequin_path);
    project.template = c.template;
    project.simulation = Some(VbdSettings {
        dt: 1. / 60.,
        friction: fashioncraft::vbd::EDITOR_FRICTION,
        ..Default::default()
    });
    let path = PathBuf::from(dir).join("corset-1860-laced.json");
    project.save_json(&path).unwrap();
    eprintln!("wrote {}", path.display());
}

#[test]
fn corset_fields_are_refused_elsewhere_and_other_fields_on_a_corset() {
    for (v, why) in [
        (json!({"kind": "dress", "corset": "corset_1860"}), "corset"),
        (
            json!({"kind": "dress", "waist_reduction_cm": 5}),
            "waist_reduction_cm",
        ),
        (
            json!({"kind": "corset", "corset": "corset_1820"}),
            "unknown variant",
        ),
        (json!({"kind": "corset", "collar": "stand"}), "collar"),
        (json!({"kind": "corset", "pockets": "patch"}), "pockets"),
        (
            json!({"kind": "corset", "waist_reduction_cm": 40}),
            "0 to 25",
        ),
    ] {
        let e = compile_error(v.clone());
        assert!(e.contains(why), "{v}: {e}");
    }
    // A style named as the kind, and a field of a dress's left out with a note.
    let c = build(&json!({"kind": "1860"}), &mannequin());
    assert!(
        c.summary.contains("1860 closed-front corset"),
        "{}",
        c.summary
    );
    assert!(
        c.notes.iter().any(|n| n.contains("reshape")),
        "{:?}",
        c.notes
    );
    let c = build(
        &json!({"kind": "corset", "silhouette": "fitted"}),
        &mannequin(),
    );
    assert!(c.notes.iter().any(|n| n.contains("silhouette")));
}

/// Drapes the corset cut to the mannequin's own waist on the mannequin as the editor does
/// (dt 1/60, 16 iterations, its friction), writes pictures of the back with the lacing drawn
/// where `CORSET_PROJECT_OUT` says, and prints how the laced back fares: a diagnostic for what
/// the editor shows (`CORSET_PROJECT_OUT=<dir> cargo test -- --ignored`).
#[test]
#[ignore = "writes pictures where CORSET_PROJECT_OUT says"]
fn drape_the_project_like_the_editor() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let Some(dir) = std::env::var_os("CORSET_PROJECT_OUT") else {
        return;
    };
    let avatar = mannequin();
    let t = build(&json!({"kind": "corset", "waist_reduction_cm": 0}), &avatar).template;
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1. / 60.,
        friction: fashioncraft::vbd::EDITOR_FRICTION,
        ..Default::default()
    };
    let seconds: f64 = std::env::var("CORSET_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4.);
    let at = |p: &fashioncraft::garment::template::TackPoint, x: &[DVec3]| -> DVec3 {
        garment.material_point(&p.panel, p.uv).unwrap().iter().map(|(v, w)| x[*v] * *w).sum()
    };
    let report = |state: &State, when: &str| {
        let pairs = back_eyelets(&t);
        let openings: Vec<String> = pairs.iter().map(|[a, b]| format!("{:.0}", at(a, &state.x).distance(at(b, &state.x)) * 1000.)).collect();
        let along = |row: usize| -> Vec<String> {
            pairs.windows(2).map(|w| format!("{:.0}", at(&w[0][row], &state.x).distance(at(&w[1][row], &state.x)) * 1000.)).collect()
        };
        let seams = garment.seams.iter().filter(|s| !s.is_lace()).map(|s| s.max_gap(&state.x)).fold(0., f64::max);
        let pull = t.lacings.iter().filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x)).flatten().fold(0., f64::max);
        eprintln!("{when} t={:.2}: pairs across mm: {}", state.time, openings.join(" "));
        eprintln!("{when}: right row along mm: {}", along(0).join(" "));
        eprintln!("{when}: left row along mm: {}", along(1).join(" "));
        eprintln!("{when}: widest seam gap {:.1} mm, cord pull {pull:.1} N at most", seams * 1000.);
    };
    report(&state, "start");
    let mut next = 1.;
    while state.time < seconds {
        solver.step(&mut state, &settings, None).unwrap();
        if state.time >= next {
            report(&state, "drape");
            next += 1.;
        }
    }
    let dir = PathBuf::from(dir);
    let mut tris = Vec::new();
    for tri in &avatar.0.triangles {
        tris.push(raster::Tri { p: tri.map(|i| avatar.0.vertices[i]), rgb: [214, 208, 204] });
    }
    for range in &garment.panels {
        for tri in &garment.mesh.triangles[range.triangles.clone()] {
            tris.push(raster::Tri { p: tri.vertices.map(|v| state.x[v]), rgb: [120, 40, 30] });
        }
    }
    for tri in fashioncraft::garment::lacing::lacing_triangles(&t.lacings, &garment, &state.x) {
        tris.push(raster::Tri { p: tri.points, rgb: tri.color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8) });
    }
    for (view, _) in raster::VIEWS.iter().filter(|(v, _)| matches!(*v, "back" | "three_quarter_left")) {
        let (yaw, pitch) = raster::view_angles(view).unwrap();
        let png = raster::png(&tris, &raster::Frame { yaw_degrees: yaw, pitch_degrees: pitch, width: 900, height: 1200 }).unwrap();
        let path = dir.join(format!("editor-drape-{view}.png"));
        std::fs::File::create(&path).unwrap().write_all(&png).unwrap();
        eprintln!("wrote {}", path.display());
    }
}

/// Every block compiles on both avatars, is sewn cleanly (a seam between neighbouring gores
/// and the busk, every seam exactly equal on both sides and none eased), starts clear of the
/// avatar, is laced, and its gores sum to the block's reduced girths at the waist.
#[test]
fn every_block_compiles_is_sewn_cleanly_and_starts_clear() {
    use fashioncraft::garment_spec::CorsetStyle;
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        for style in CorsetStyle::ALL {
            let key = serde_json::to_value(style).unwrap();
            let what = format!("{} on {name}", style.name());
            let c = build(&json!({"kind": "corset", "corset": key}), &avatar);
            assert!(c.summary.contains(style.name()), "{what}: {}", c.summary);
            let t = &c.template;
            let gores = t.panels.len() / 2;
            assert!(t.panels.len() % 2 == 0 && gores >= 4, "{what}: {} panels", t.panels.len());
            let report = audit::report(t).unwrap();
            assert!(report.valid, "{what}: {}", serde_json::to_string(&report.seams).unwrap());
            assert_eq!(report.seams.len(), 2 * (gores - 1) + 1, "{what}: seams");
            for sm in &report.seams {
                assert!(sm.errors.is_empty(), "{what}: {} {:?}", sm.seam_id, sm.errors);
                assert!(!sm.allow_ease, "{what}: {} is eased", sm.seam_id);
                assert!(
                    sm.intervals.iter().all(|i| !i.requires_easing),
                    "{what}: {} would need easing",
                    sm.seam_id
                );
            }
            starts_clear(t, &avatar.0, &what);
            assert_eq!(t.lacings.len(), 1, "{what}: laced");
            assert!(t.lacings[0].eyelets.len() >= 10, "{what}: eyelets");
            // The gores' waist widths sum to the reduced half waist: the waist line is an
            // internal line of each gore from its back waist corner to its front one.
            let waist: f64 = t
                .panels
                .iter()
                .filter(|p| p.id.ends_with("-right"))
                .filter_map(|p| p.polygon.as_ref())
                .filter_map(|poly| poly.lines.iter().find(|l| l.id == "waist"))
                .map(|l| l.points[0].distance(l.points[1]))
                .sum();
            let s = body.scale();
            assert!(
                (waist - (body.waist - 0.05 * s) / 2.).abs() < 2e-3,
                "{what}: gores {:.1} cm wide at the waist, the block's {:.1}",
                waist * 100.,
                (body.waist - 0.05 * s) / 2. * 100.
            );
        }
    }
}

/// Every block, cut to the mannequin's own waist, drapes on the mannequin as the editor does
/// (its step, friction and iterations): it rests near where it was drafted, its seams close,
/// no cloth ends inside the body, and the laced back holds shut to within a few millimetres
/// of the rows' spacing.
#[test]
fn every_block_drapes_laced_shut_on_the_mannequin() {
    use fashioncraft::garment_spec::CorsetStyle;
    let avatar = mannequin();
    let surface = Arc::new(avatar.0.clone());
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    for style in CorsetStyle::ALL {
        let key = serde_json::to_value(style).unwrap();
        let what = style.name();
        let t = build(
            &json!({"kind": "corset", "corset": key, "waist_reduction_cm": 0}),
            &avatar,
        )
        .template;
        let garment = Arc::new(t.compile().unwrap());
        let mut state = garment.initial_state.clone();
        let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
            .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
        let settings = VbdSettings {
            dt: 1. / 60.,
            friction: fashioncraft::vbd::EDITOR_FRICTION,
            ..Default::default()
        };
        while state.time < 2.5 {
            solver.step(&mut state, &settings, None).unwrap();
        }
        assert!(state.x.iter().all(|p| p.is_finite()), "{what}");
        let start_y = garment.initial_state.x.iter().map(|p| p.y).sum::<f64>()
            / garment.initial_state.x.len() as f64;
        let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
        let (seams, worst) = garment
            .seams
            .iter()
            .filter(|s| !s.is_lace())
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
        let back = back_opening(&t, &garment, &state);
        let pull = t
            .lacings
            .iter()
            .filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x))
            .flatten()
            .fold(0., f64::max);
        eprintln!(
            "{what}: after {:.1} s rests {:.1} cm from its draft, widest seam gap {:.1} mm \
             ({worst}), the back open {:.1} mm on average, the cord pulling {pull:.1} N at most",
            state.time,
            (mean_y - start_y) * 100.,
            seams * 1000.,
            back * 1000.
        );
        let report = agent_check::check(&agent_check::Input {
            template: &t,
            live: agent_ops::Live {
                garment: &garment,
                x: &state.x,
                simulated: true,
            },
            v: &state.v,
            body: Some(&collider),
            pressure: None,
            body_cm: None,
        });
        assert_eq!(
            report["inside_body"].as_array().map_or(0, Vec::len),
            0,
            "{what}: {:#}",
            report["inside_body"]
        );
        assert!(
            (mean_y - start_y).abs() < 0.04,
            "{what} rested {:.1} cm from where it was drafted",
            (mean_y - start_y) * 100.
        );
        // Most blocks' seams close to 5–7 mm; the 1830's sheared third gore and the 1905's
        // back gore (small beside its wide neighbour) stay 11–13 mm open.
        assert!(seams <= 0.015, "{what}: a seam is {:.1} mm open", seams * 1000.);
        assert!(back < 0.016, "{what}: the back is {:.1} mm open", back * 1000.);
    }
}

/// Every block's pattern as an SVG and the block draped on the mannequin reshaped to its
/// girths, from the avatar's left front with the lacing drawn, into `docs/images/corsets/`
/// (`cargo test -- --ignored`): one picture per block, to show one against another.
#[test]
#[ignore = "rewrites docs/images/corsets/corset-<block>-*"]
fn write_every_block() {
    use fashioncraft::agent_headless::raster;
    use fashioncraft::garment_spec::CorsetStyle;
    use std::io::Write;
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/corsets");
    for style in CorsetStyle::ALL {
        let key = serde_json::to_value(style).unwrap();
        let slug = key.as_str().unwrap().replace('_', "-");
        let c = build(
            &json!({"kind": "corset", "corset": key, "color_rgb": [120, 40, 30]}),
            &avatar,
        );
        let svg = fashioncraft::garment::export::pattern_svg(&c.template);
        let path = dir.join(format!("{slug}.svg"));
        std::fs::File::create(&path).unwrap().write_all(svg.as_bytes()).unwrap();
        // The block's own reduction at the bust (2 or 3 cm) and the waist (5 cm).
        let bust_reduction = if style == CorsetStyle::Corset1915Skirted { 0.03 } else { 0.02 };
        let worn = corseted(&avatar, 0.05 * s, bust_reduction * s);
        let t = c.template;
        let (garment, state) = drape(&t, &worn, SECONDS, style.name());
        let mut tris = Vec::new();
        for tri in &worn.0.triangles {
            tris.push(raster::Tri { p: tri.map(|i| worn.0.vertices[i]), rgb: [214, 208, 204] });
        }
        for range in &garment.panels {
            for tri in &garment.mesh.triangles[range.triangles.clone()] {
                tris.push(raster::Tri { p: tri.vertices.map(|v| state.x[v]), rgb: [120, 40, 30] });
            }
        }
        for tri in fashioncraft::garment::lacing::lacing_triangles(&t.lacings, &garment, &state.x) {
            tris.push(raster::Tri {
                p: tri.points,
                rgb: tri.color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8),
            });
        }
        if style == CorsetStyle::Corset1860 {
            let obj = fashioncraft::garment::export::obj(&garment, &state);
            let path = dir.join(format!("{slug}-on-the-mannequin.obj"));
            std::fs::File::create(&path).unwrap().write_all(obj.as_bytes()).unwrap();
        }
        for view in ["three_quarter_left", "back"] {
            let (yaw, pitch) = raster::view_angles(view).unwrap();
            let png = raster::png(
                &tris,
                &raster::Frame { yaw_degrees: yaw, pitch_degrees: pitch, width: 540, height: 720 },
            )
            .unwrap();
            let path = dir.join(format!("{slug}-on-the-mannequin-{view}.png"));
            std::fs::File::create(&path).unwrap().write_all(&png).unwrap();
        }
        eprintln!("{}: wrote {slug}.svg and its pictures after {:.2} s", style.name(), state.time);
    }
}
