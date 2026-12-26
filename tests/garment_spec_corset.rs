//! GarmentSpec corsets: the 1860 closed-front corset drafted from the avatar's measurements.
//! It compiles on the 1.75 m mannequin and on the mannequin reshaped to 161 cm, is sewn cleanly
//! with every seam exactly as long on both sides, starts clear of the avatar, and its gores are
//! as wide at the waist and the bust as the block says (the body's girths, taken in). Laced
//! shut, it closes on an avatar reshaped to the corseted girths and rests where it was drafted;
//! on the avatar as it is the lacing stays further open: the body does not compress, so the
//! reduction is not lost. Everything here runs on the CPU.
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
                .map_or("the avatar".to_owned(), |p| p.id.clone())
        })
        .collect();
    format!("{e} ({})", names.join(", "))
}

fn starts_clear(t: &GarmentTemplate, surface: &SurfaceMesh, what: &str) {
    let garment = Arc::new(t.compile().unwrap());
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// A gore's width at a station: the distance between its back and front corners there.
fn width(t: &GarmentTemplate, panel: &str, station: &str) -> f64 {
    let p = t.panels.iter().find(|p| p.id == panel).unwrap();
    let poly = p.polygon.as_ref().unwrap();
    // A segment is named for where it starts, so the back edge's segments (run upward) end
    // at the corner named: the next segment's point.
    let at = |edge: &str, next: usize| {
        poly.points[poly
            .edges
            .iter()
            .position(|e| e == edge)
            .unwrap_or_else(|| panic!("{panel} has {edge}"))
            + next]
            .x
    };
    (at(&format!("front-{station}"), 0) - at(&format!("back-{station}"), 1)).abs()
}

/// Drapes `t` on `avatar` on the CPU until it rests or `seconds`, and checks it: the widest
/// gap of its sewn seams (the lacing's tacks aside), the widest gap of the lacing's tacks, the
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
) -> (f64, f64, f64, Value, f64) {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let (garment, state) = drape(t, avatar, seconds, what);
    let surface = Arc::new(avatar.0.clone());
    // The window's collider (FittingProject's contact stiffness, no clearance).
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let gaps = |tacks: bool| {
        garment
            .seams
            .iter()
            .filter(|s| s.id.starts_with("tack:") == tacks)
            .map(|s| s.max_gap(&state.x))
            .fold(0., f64::max)
    };
    let (seams, lacing) = (gaps(false), gaps(true));
    let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
    eprintln!(
        "{what}: after {:.2} s at {:.1} cm mean height, widest seam gap {:.1} mm, widest \
         lacing tack {:.1} mm",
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
    (seams, lacing, mean_y, report, state.time)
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
            // The lacing: a tack across the centre back at every eyelet.
            let lacing = t
                .tacks
                .iter()
                .filter(|k| k.id.starts_with("lacing-"))
                .count();
            assert!(lacing >= 8, "{what}: {lacing} lacing tacks");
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
fn the_corset_closes_on_the_reshaped_avatar_it_was_cut_for_and_stays_open_on_one_that_is_not() {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let t = build(&json!({"kind": "corset"}), &avatar).template;
    let worn = corseted(&avatar, 0.05 * s, 0.02 * s);
    let (seams, lacing, mean_y, report, time) = check_or_set(&t, &worn, SECONDS, "reshaped avatar");
    eprintln!(
        "1860 corset on the avatar reshaped to its girths: check ok {}, strain spots {}, inside \\
         body {}, problems {}",
        report["ok"], report["strain_over_limit"], report["inside_body"], report["problems"]
    );
    assert!(seams <= 0.006, "a seam is {:.1} mm open", seams * 1000.);
    assert_eq!(
        report["inside_body"].as_array().map_or(0, Vec::len),
        0,
        "{report:#}"
    );
    // A lacing tack loads one mesh vertex, so the triangle at each eyelet strains (a point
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
    // The same corset laced on the avatar as it is: the body does not give, so the lacing
    // cannot close as far, and the corset strains: the reduction is not lost.
    let (_, lacing_open, _, report, _) = check_or_set(&t, &avatar, SECONDS, "avatar as it is");
    eprintln!(
        "1860 corset on the avatar as it is: strain spots {}, problems {}",
        report["strain_over_limit"], report["problems"]
    );
    assert!(
        lacing_open > lacing + 0.004,
        "the lacing closed as far on the unreduced avatar ({:.1} mm) as on the reshaped one \\
         ({:.1} mm): the waist reduction did nothing",
        lacing_open * 1000.,
        lacing * 1000.
    );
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

/// Writes the 1860 corset's pattern as an SVG into `docs/images/corsets/`, to look at and to
/// show one block against another (`cargo test -- --ignored`).
#[test]
#[ignore = "rewrites docs/images/corsets/corset-1860-closed-front.svg"]
fn write_the_1860_pattern() {
    use std::io::Write;
    let avatar = mannequin();
    let c = build(&json!({"kind": "corset"}), &avatar);
    let svg = fashioncraft::garment::export::pattern_svg(&c.template);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs/images/corsets/corset-1860-closed-front.svg");
    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(svg.as_bytes()).unwrap();
    eprintln!("{}", c.summary);
    for n in &c.notes {
        eprintln!("note: {n}");
    }
}

/// Pictures of the laced 1860 corset draped on the mannequin reshaped to the corset's own
/// girths, from the front, a three-quarter view, the side and the back, and the draped mesh
/// as an OBJ, into `docs/images/corsets/` (`cargo test -- --ignored`).
#[test]
#[ignore = "rewrites docs/images/corsets/corset-1860-closed-front-on-the-mannequin-*"]
fn write_the_1860_on_the_mannequin() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let worn = corseted(&avatar, 0.05 * s, 0.02 * s);
    let t = build(
        &json!({"kind": "corset", "color_rgb": [120, 40, 30]}),
        &avatar,
    )
    .template;
    let (garment, state) = drape(&t, &worn, SECONDS, "pictures");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/corsets");
    let mut tris = Vec::new();
    for t in &worn.0.triangles {
        tris.push(raster::Tri {
            p: t.map(|i| worn.0.vertices[i]),
            rgb: [214, 208, 204],
        });
    }
    let x = &state.x;
    for range in &garment.panels {
        for t in &garment.mesh.triangles[range.triangles.clone()] {
            if t.vertices.iter().all(|v| *v < x.len()) {
                tris.push(raster::Tri {
                    p: t.vertices.map(|v| x[v]),
                    rgb: [120, 40, 30],
                });
            }
        }
    }
    let base = "corset-1860-closed-front-on-the-mannequin";
    for (view, _) in raster::VIEWS.iter().filter(|(v, _)| {
        matches!(*v, "front" | "three_quarter_left" | "left" | "back")
    }) {
        let (yaw, pitch) = raster::view_angles(view).unwrap();
        let png = raster::png(
            &tris,
            &raster::Frame {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                width: 720,
                height: 960,
            },
        )
        .unwrap();
        let path = dir.join(format!("{base}-{view}.png"));
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&png).unwrap();
        eprintln!("wrote {}", path.display());
    }
    let obj = fashioncraft::garment::export::obj(&garment, &state);
    let path = dir.join(format!("{base}.obj"));
    let mut f = std::fs::File::create(&path).unwrap();
    f.write_all(obj.as_bytes()).unwrap();
    eprintln!(
        "wrote {} after {:.2} s, {} triangles",
        path.display(),
        state.time,
        garment.mesh.triangles.len()
    );
}
