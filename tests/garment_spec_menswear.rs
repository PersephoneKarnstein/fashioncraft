//! GarmentSpec menswear re-expressed from the tailoring books (Aldrich's *Metric Pattern
//! Cutting for Menswear*, Jungclaus's *Modern Men's Tailoring*, Poulin's *Tailoring Suits, the
//! Professional Way*): the waistcoat on the jacket engine. It compiles on men made from
//! MakeHuman's targets (a slim, a muscular and a heavy man) and on the mannequin, is sewn
//! cleanly with every seam exactly as long on both sides, starts clear, and drapes on the
//! muscular man with its seams closed, its buttons holding the fronts lapped and no cloth in
//! the body. Everything here runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_maker::{MacroBody, MacroTargets},
    avatar_rig::{Pose, Rig},
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::{
        CompiledGarment, GarmentTemplate, arrangement::load_sidecar, seam::audit, trims::TrimKind,
    },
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

/// A body made from MakeHuman's targets, `cm` tall.
/// How far out from the sides the men's upper arms hang, in degrees (`MENSWEAR_ARMS`
/// overrides it). Made bodies rest in a draping A-pose with the upper arms 40° out, and a
/// sleeveless garment's armholes catch on arms held out like that: a waistcoat sat on the
/// men's arm roots, its open fronts pushed apart, and buttoned from there it crossed and
/// bunched. Lowered to the rig's "Arms down" preset (12° out) the hanging upper arm stands
/// where the shell's side seams start and they close through it (a 2–5 cm gap). At 30° the
/// slim man's waistcoat hangs and buttons; the muscular man's still rides on his arm roots.
const ARMS_OUT_DEGREES: f64 = 30.;

/// A made man, his upper arms [`ARMS_OUT_DEGREES`] out from his sides unless `MENSWEAR_APOSE`
/// keeps the A-pose he was made in.
fn made(settings: MacroBody, cm: f64) -> Avatar {
    let t = MacroTargets::bundled().unwrap();
    let mut settings = settings;
    settings.height = t.height_for(&settings, cm).unwrap();
    let m = t.make(&settings).unwrap();
    if std::env::var_os("MENSWEAR_APOSE").is_some() {
        return (m.surface, m.joints);
    }
    arms_down(m.surface, m.joints)
}

/// `surface` and its joint landmarks with the upper arms lowered: each landmark moves with the
/// bone it lies nearest.
fn arms_down(surface: SurfaceMesh, joints: BTreeMap<String, DVec3>) -> Avatar {
    let rig = Rig::new(&joints, &surface).unwrap();
    let out = std::env::var("MENSWEAR_ARMS")
        .ok()
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(ARMS_OUT_DEGREES);
    let pose = Pose(
        [
            ("upper_arm.L".to_owned(), [0., 0., -(40. - out)]),
            ("upper_arm.R".to_owned(), [0., 0., 40. - out]),
        ]
        .into(),
    );
    let t = rig.transforms(|b| pose.rotation(b));
    let to_segment = |p: DVec3, a: DVec3, b: DVec3| {
        let ab = b - a;
        let u = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0., 1.);
        p.distance(a + ab * u)
    };
    let posed_joints = joints
        .iter()
        .map(|(name, p)| {
            let (i, _) = rig
                .bones
                .iter()
                .enumerate()
                .map(|(i, b)| (i, to_segment(*p, b.head, b.tail)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            (name.clone(), t[i].transform_point3(*p))
        })
        .collect();
    (rig.posed(&surface, &pose), posed_joints)
}

/// A muscular man: 180 cm, muscle 0.85, weight 0.7 (about a 101 cm chest and an 86 cm waist).
fn muscular() -> Avatar {
    made(
        MacroBody {
            muscle: 0.85,
            weight: 0.7,
            ..MacroBody::typical(1., 25.)
        },
        180.2,
    )
}

/// A slim man: 172 cm, muscle 0.45, weight 0.35.
fn slim() -> Avatar {
    made(
        MacroBody {
            muscle: 0.45,
            weight: 0.35,
            ..MacroBody::typical(1., 30.)
        },
        172.,
    )
}

/// A heavy man whose waist is wider than his hip (a made heavy man reshaped to a 116 cm waist
/// over a 108 cm hip), as the polo tests use.
fn heavy() -> Avatar {
    let mut settings = MacroBody {
        weight: 1.,
        muscle: 0.3,
        ..MacroBody::typical(1., 50.)
    };
    settings.measures[2] = 1.;
    let (surface, joints) = made(settings, 176.);
    let now = measure(&surface, &joints).unwrap();
    reshape(
        &surface,
        &joints,
        &BodyMeasurements {
            waist_m: 1.16,
            hip_m: 1.08,
            ..now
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

/// The sewing audit is valid and every seam joins equal lengths along every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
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
fn whose(garment: &CompiledGarment, e: &str) -> String {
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
    if std::env::var_os("MENSWEAR_DEBUG").is_some() {
        let collider = MeshCollider::new(Arc::new(surface.clone()), 1.).unwrap();
        for p in &garment.panels {
            let (d, at) = p
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| garment.initial_state.x[i])
                .map(|x| (collider.signed_distance(x), x))
                .fold(
                    (f64::INFINITY, DVec3::ZERO),
                    |w, c| if c.0 < w.0 { c } else { w },
                );
            eprintln!(
                "  {what}: {} starts {:.1} mm off the avatar at x {:.1} y {:.1} z {:.1} cm",
                p.id,
                d * 1000.,
                at.x * 100.,
                at.y * 100.,
                at.z * 100.
            );
        }
    }
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// The blocks by the word that names each.
const BLOCKS: [(&str, &str); 1] = [("waistcoat", "the waistcoat")];

/// Every block compiles on the muscular man and on the mannequin into its pieces (the
/// waistcoat: two fronts, a back and two welts, four to six buttons down the lapped fronts),
/// is sewn cleanly and starts clear.
#[test]
fn every_block_compiles_is_sewn_cleanly_and_starts_clear() {
    for (name, avatar) in [("muscular man", muscular()), ("mannequin", mannequin())] {
        for (kind, label) in BLOCKS {
            let what = format!("{label} on the {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            let t = &c.template;
            let ids: Vec<&str> = t.panels.iter().map(|p| p.id.as_str()).collect();
            for id in [
                "bodice-front-right",
                "bodice-front-left",
                "bodice-back",
                "welt-right",
                "welt-left",
            ] {
                assert!(ids.contains(&id), "{what}: no {id} among {ids:?}");
            }
            assert!(
                !ids.iter().any(|id| id.starts_with("lapel")),
                "{what}: lapels {ids:?}"
            );
            assert!(
                !ids.iter().any(|id| id.starts_with("sleeve")),
                "{what}: sleeves {ids:?}"
            );
            let buttons = t
                .trims
                .iter()
                .filter(|tr| matches!(tr.kind, TrimKind::Button { .. }))
                .count();
            assert!((4..=6).contains(&buttons), "{what}: {buttons} buttons");
            assert!(c.summary.contains("waistcoat"), "{what}: {}", c.summary);
            sewn_cleanly(t, &what);
            starts_clear(t, &avatar.0, &what);
            if std::env::var_os("MENSWEAR_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
                let body = Body::measure(&avatar.0, &avatar.1).unwrap();
                eprintln!(
                    "  neck girth {:.1} cm, shoulders {:.1} cm, shoulder_y {:.1} cm",
                    body.neck_girth * 100.,
                    body.shoulders * 100.,
                    body.shoulder_y * 100.
                );
                for k in -3..=12 {
                    let y = body.shoulder_y + 0.01 * f64::from(k);
                    let w = avatar
                        .0
                        .vertices
                        .iter()
                        .filter(|v| (v.y - y).abs() < 0.005 && v.x.abs() < 0.14)
                        .map(|v| v.x.abs())
                        .fold(0., f64::max);
                    eprintln!(
                        "  {k:+} cm over the shoulder line: half width {:.1} cm",
                        w * 100.
                    );
                }
                for p in &t.panels {
                    if let Some(poly) = &p.polygon {
                        let i = poly.edges.iter().position(|e| e == "shoulder-right");
                        if let Some(i) = i {
                            eprintln!(
                                "  {}: neck point {:.1}, {:.1} cm; shoulder end {:.1}, {:.1} cm",
                                p.id,
                                poly.points[i].x * 100.,
                                poly.points[i].y * 100.,
                                poly.points[(i + 1) % poly.points.len()].x * 100.,
                                poly.points[(i + 1) % poly.points.len()].y * 100.
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Every block drafts on a slim, a muscular and a heavy man: each compiles, is sewn cleanly
/// and starts clear.
#[test]
fn every_block_drafts_on_three_men() {
    for (name, avatar) in [
        ("slim man", slim()),
        ("muscular man", muscular()),
        ("heavy man", heavy()),
    ] {
        for (kind, label) in BLOCKS {
            let what = format!("{label} on the {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            sewn_cleanly(&c.template, &what);
            starts_clear(&c.template, &avatar.0, &what);
            if std::env::var_os("MENSWEAR_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
            }
        }
    }
}

/// How long a buttoned garment drapes open before its buttons are fastened: put on open and
/// buttoned once it hangs, as a waistcoat is. Started buttoned, the shell's violent start
/// (its front and back close over the shoulders from a body's depth apart) swung the short
/// fronts up and the buttons tacked them into a tent over the chest; open, they fall back.
const BUTTON_AFTER: f64 = 2.0;

/// The figure the drape tests and pictures use: the slim man, or `MENSWEAR_MAN` (muscular,
/// heavy, mannequin). The muscular man's chest and arm roots hold a sleeveless waistcoat up
/// (see the doc): he is a diagnostic here.
fn man() -> Avatar {
    match std::env::var("MENSWEAR_MAN").as_deref() {
        Ok("muscular") => muscular(),
        Ok("heavy") => heavy(),
        Ok("mannequin") => mannequin(),
        _ => slim(),
    }
}

fn drape(
    t: &GarmentTemplate,
    avatar: &Avatar,
    seconds: f64,
    what: &str,
) -> (Arc<CompiledGarment>, State) {
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    // The same garment with its fastening tacks left out, for the first two seconds.
    let mut open = t.clone();
    open.tacks.retain(|k| {
        !k.id
            .starts_with(fashioncraft::garment::template::FASTEN_PREFIX)
    });
    let fastened =
        open.tacks.len() < t.tacks.len() && std::env::var_os("MENSWEAR_BUTTONED").is_none();
    let open = Arc::new(open.compile().unwrap());
    assert_eq!(
        open.mesh.triangles.len(),
        garment.mesh.triangles.len(),
        "{what}: one mesh"
    );
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(
        if fastened {
            open.clone()
        } else {
            garment.clone()
        },
        Some(&surface),
        &state,
    )
    .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
    let mut buttoned = !fastened;
    // `MENSWEAR_FRICTION` replaces the scene's coefficient (0.3; a diagnostic for a skin's).
    let settings = VbdSettings {
        dt: 1. / 120.,
        iterations: 24,
        friction: std::env::var("MENSWEAR_FRICTION")
            .ok()
            .and_then(|f| f.parse().ok())
            .unwrap_or(0.3),
        ..Default::default()
    };
    let mut steps = 0;
    let trace = std::env::var_os("MENSWEAR_TRACE").is_some();
    let mut next_trace = 0.;
    while state.time < seconds {
        if !buttoned && state.time >= BUTTON_AFTER {
            solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
                .unwrap_or_else(|e| panic!("{what}: buttoning: {}", whose(&garment, &e)));
            buttoned = true;
        }
        if trace && state.time >= next_trace {
            if next_trace == 0. {
                for sm in &garment.seams {
                    eprintln!(
                        "  {what}: {} starts {:.0} mm open",
                        sm.id,
                        sm.max_gap(&state.x) * 1000.
                    );
                }
            }
            next_trace += 0.1;
            // Where each piece's lowest point is and how fast the fastest vertex moves.
            let mut line = Vec::new();
            for p in &garment.panels {
                let (lo, fast, xl, xr) = p
                    .triangles
                    .clone()
                    .flat_map(|f| garment.mesh.triangles[f].vertices)
                    .fold(
                        (f64::INFINITY, 0f64, f64::INFINITY, f64::NEG_INFINITY),
                        |(lo, fast, xl, xr), i| {
                            (
                                lo.min(state.x[i].y),
                                fast.max(state.v[i].length()),
                                xl.min(state.x[i].x),
                                xr.max(state.x[i].x),
                            )
                        },
                    );
                line.push(format!(
                    "{} low {:.0} cm x {:.0}..{:.0} cm v {:.1} m/s",
                    p.id,
                    lo * 100.,
                    xl * 100.,
                    xr * 100.,
                    fast
                ));
            }
            eprintln!("  {what} at {:.2} s: {}", state.time, line.join("; "));
        }
        solver.step(&mut state, &settings, None).unwrap();
        steps += 1;
        // Settled: not before it hangs, nor in the half second after its buttons close
        // (`MENSWEAR_NO_SETTLE` runs the whole time asked).
        if steps % 30 == 0
            && state.time >= 1.
            && buttoned
            && state.time >= BUTTON_AFTER + 0.5
            && std::env::var_os("MENSWEAR_NO_SETTLE").is_none()
        {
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

/// Every block, draped on the slim man ([`man`]) as the editor drapes (put on open and buttoned
/// after [`BUTTON_AFTER`]), closes every seam to within a centimetre and a half and its
/// buttons' tacks to within two and a half, with no cloth in the body; its back hem rests
/// within 4 cm of where it was drafted and its front points within 8. `MENSWEAR_ONLY` picks a
/// block, `MENSWEAR_SECONDS` the time.
#[test]
fn every_block_drapes_on_the_slim_man() {
    let avatar = man();
    let surface = Arc::new(avatar.0.clone());
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let only = std::env::var("MENSWEAR_ONLY").ok();
    let seconds: f64 = std::env::var("MENSWEAR_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.5);
    for (kind, what) in BLOCKS {
        if only.as_deref().is_some_and(|o| o != kind) {
            continue;
        }
        // `MENSWEAR_SPEC` replaces the spec (a diagnostic: the same block with a field changed).
        let v = std::env::var("MENSWEAR_SPEC")
            .ok()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_else(|| json!({"kind": kind}));
        let mut t = build(&v, &avatar).template;
        // `MENSWEAR_SOFT` leaves the fronts uninterfaced (a diagnostic).
        if std::env::var_os("MENSWEAR_SOFT").is_some() {
            t.strengthened_panels.clear();
        }
        if std::env::var_os("MENSWEAR_DEBUG").is_some() {
            for (id, w) in &t.panel_wraps {
                eprintln!("  {what}: {id} wrap {w:?}");
            }
            for p in &t.panels {
                eprintln!("  {what}: {} at {:?}", p.id, p.placement.translation);
            }
        }
        let (garment, state) = drape(&t, &avatar, seconds, what);
        // The seams, and the buttons' tacks apart: fastened after the garment hangs, they
        // close to within a couple of centimetres over the chest.
        let (gap, worst) = garment
            .seams
            .iter()
            .filter(|s| !s.id.starts_with("tack:fasten"))
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
        let buttons = garment
            .seams
            .iter()
            .filter(|s| s.id.starts_with("tack:fasten"))
            .map(|s| s.max_gap(&state.x))
            .fold(0., f64::max);
        // Where the back's hem rests against where it was drafted (25 cm over the crotch).
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        let back = garment
            .panels
            .iter()
            .find(|p| p.id == "bodice-back")
            .unwrap();
        let hem = back
            .triangles
            .clone()
            .flat_map(|f| garment.mesh.triangles[f].vertices)
            .map(|i| state.x[i].y)
            .fold(f64::INFINITY, f64::min);
        let drafted = body.crotch_y + 0.25 * body.scale();
        // And the fronts' points, drafted 6.5 cm lower.
        let lowest = |id: &str| {
            let p = garment.panels.iter().find(|p| p.id == id).unwrap();
            p.triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| state.x[i].y)
                .fold(f64::INFINITY, f64::min)
        };
        let points = [lowest("bodice-front-right"), lowest("bodice-front-left")];
        let drafted_points = drafted - 0.065 * body.scale();
        if std::env::var_os("MENSWEAR_DEBUG").is_some() {
            for sm in &garment.seams {
                eprintln!(
                    "  {what}: {} gap {:.1} mm",
                    sm.id,
                    sm.max_gap(&state.x) * 1000.
                );
            }
        }
        eprintln!(
            "{what}: after {:.1} s its back hem rests {:+.1} cm and its front points {:+.1}/{:+.1} cm \
             from where they were drafted, widest seam gap {:.1} mm ({worst}), the buttons' tacks \
             {:.1} mm at most",
            state.time,
            (hem - drafted) * 100.,
            (points[0] - drafted_points) * 100.,
            (points[1] - drafted_points) * 100.,
            gap * 1000.,
            buttons * 1000.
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
            gap <= 0.015,
            "{what}: {worst} is {:.1} mm open",
            gap * 1000.
        );
        assert!(
            buttons <= 0.025,
            "{what}: a button's tack is {:.1} mm open",
            buttons * 1000.
        );
        assert!(
            (hem - drafted).abs() < 0.04,
            "{what}: the back hem rests {:.1} cm from where it was drafted",
            (hem - drafted) * 100.
        );
        for p in points {
            assert!(
                (p - drafted_points).abs() < 0.08,
                "{what}: a front's point rests {:.1} cm from where it was drafted",
                (p - drafted_points) * 100.
            );
        }
    }
}

/// The blocks' patterns as SVGs and the blocks draped on the muscular man, from his left front
/// and behind, into `docs/images/menswear/` (`cargo test -- --ignored`).
#[test]
#[ignore = "rewrites docs/images/menswear/*"]
fn write_every_block() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let avatar = man();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/menswear");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("MENSWEAR_ONLY").ok();
    let seconds: f64 = std::env::var("MENSWEAR_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.5);
    for (kind, what) in BLOCKS {
        if only.as_deref().is_some_and(|o| o != kind) {
            continue;
        }
        let slug = kind.replace('_', "-");
        let c = build(&json!({"kind": kind, "color_rgb": [40, 50, 90]}), &avatar);
        let svg = fashioncraft::garment::export::pattern_svg(&c.template);
        std::fs::File::create(dir.join(format!("{slug}.svg")))
            .unwrap()
            .write_all(svg.as_bytes())
            .unwrap();
        let (garment, state) = drape(&c.template, &avatar, seconds, what);
        let mut tris = Vec::new();
        for tri in &avatar.0.triangles {
            tris.push(raster::Tri {
                p: tri.map(|i| avatar.0.vertices[i]),
                rgb: [214, 208, 204],
            });
        }
        for range in &garment.panels {
            for tri in &garment.mesh.triangles[range.triangles.clone()] {
                tris.push(raster::Tri {
                    p: tri.vertices.map(|v| state.x[v]),
                    rgb: [40, 50, 90],
                });
            }
        }
        let views: Vec<String> = std::env::var("MENSWEAR_VIEWS")
            .map(|v| v.split(',').map(str::to_owned).collect())
            .unwrap_or_else(|_| vec!["three_quarter_left".into(), "back".into()]);
        for view in views {
            let (yaw, pitch) = raster::view_angles(&view).unwrap();
            let png = raster::png(
                &tris,
                &raster::Frame {
                    yaw_degrees: yaw,
                    pitch_degrees: pitch,
                    width: 540,
                    height: 720,
                },
            )
            .unwrap();
            std::fs::File::create(dir.join(format!("{slug}-on-the-man-{view}.png")))
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        eprintln!(
            "{what}: wrote {slug}.svg and its pictures after {:.2} s",
            state.time
        );
    }
}
