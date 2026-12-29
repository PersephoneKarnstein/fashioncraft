//! Womenswear blocks drafted from the avatar's measurements after the women's pattern-cutting
//! books, re-expressed as the other blocks are: the books' constructions are followed in their
//! principles, the geometry is drafted here from the body, and nothing of any book (text,
//! tables, figures) is copied. Provenance per block in `docs/garment-spec.md`.
//!
//! **The basic bodice** (`kind: bodice`, or `bodice: block` on a top or a dress): the
//! close-fitting bodice block. Aldrich's frame (*Metric Pattern Cutting for Women's Wear*,
//! "The Close Fitting Bodice Block"): a rectangle half the bust and the ease wide, the scye
//! depth, the waist and the hip squared across from the centre back, the back shoulder a
//! centimetre longer than the front with a dart to match, a bust dart from the front neck
//! point to the bust point as wide as the figure's bust asks, the armhole round the back
//! width's and the chest's verticals with a stated clearance at each corner, the side seam
//! halfway between them, and the waist taken in at the side seams and in a dart on each
//! piece. Bray's bodice block (*Dress Pattern Designing*, "The Bodice Block") agrees in its
//! proportions and trues the darts' legs equal; Armstrong's basic pattern (*Patternmaking for
//! Fashion Design*) ends the waist dart short of the bust point. Here every length is the
//! avatar's own: the bust, the waist, the neck, the shoulder seam, the back width (the
//! shoulder joints sit inside the deltoids, where the sleeve seams run), the scye depth from
//! the book's size rule checked against the armpit, and the bust dart from the bust's
//! projection over the ribcage.
use super::{
    Block, Body, Draft, GarmentSpec, Neckline, Piece, Seg, Sew, Straps, UNDERARM_ABOVE_WAIST,
    bodice_z, curved, seg, symmetric,
};
use glam::DVec2;

/// Ease round the bust, metres (Aldrich's close fitting block: 5 cm on the half block).
const BUST_EASE: f64 = 0.10;
/// Ease round the waist, metres (half waist and 3 cm).
const WAIST_EASE: f64 = 0.06;
/// How the waist's reduction is shared: back dart, each side seam, front dart (Aldrich's
/// classic shaping 3.5, 1.5 and 2.5, 4.5, the side seams equalised so both pieces' side
/// seams are exactly as long).
const WAIST_SHARES: [f64; 3] = [3.5 / 12., 2. / 12., 4.5 / 12.];
/// The back neck rises this much from the nape to the side neck point, metres.
const BACK_NECK_RISE: f64 = 0.015;
/// The back shoulder dart: its width along the shoulder and its length, metres.
const BACK_SHOULDER_DART: (f64, f64) = (0.01, 0.05);
/// The armhole clears the corner of its vertical and the scye line by this much, back and
/// front, metres (Aldrich's sizes 8 to 14).
const ARMHOLE_CLEARANCE: [f64; 2] = [0.025, 0.02];
/// The bust point sits this far under the scye line on the front dart's axis, metres.
const BUST_POINT_DROP: f64 = 0.025;
/// A waist dart ends this far from the bust point (Armstrong, Aldrich's working pattern).
const DART_SHORT_OF_BUST: f64 = 0.02;
/// The bust dart, turned to the underarm, leaves the side seam this far under the scye line
/// (Bray's underarm dart; Aldrich's toile moves the block's dart there), metres.
const SIDE_DART_DOWN: f64 = 0.06;

/// The measurements the block is drafted from, metres.
struct Measures {
    bust: f64,
    waist: f64,
    /// The neck's girth, reported.
    neck: f64,
    /// The shoulder seam's length, the neck point to the shoulder tip.
    shoulder: f64,
    back_width: f64,
    chest: f64,
    /// The bust dart's width along the front's top line.
    dart: f64,
    /// The nape to the scye line.
    scye_depth: f64,
    /// The nape to the waist, along the back.
    nape_to_waist: f64,
    /// The front neck point to the waist over the bust, along the front.
    front_to_waist: f64,
}

/// The length of the body's surface from `top` down to `bottom` (metres above the floor's
/// origin) along its front (the farthest-forward reach at each height: over the bust) or
/// its back (the farthest-back: over the shoulder blades), from the body's profile, which is
/// taken every 5 cm with the arms left out; None without enough of the profile. The avatar's
/// vertices alone are too sparse down the back for a finer line.
fn surface_length(body: &Body, top: f64, bottom: f64, front: bool) -> Option<f64> {
    let points: Vec<DVec2> = body
        .profile
        .iter()
        .map(|[y, f, k]| DVec2::new(*y + 0.025, if front { *f } else { *k }))
        .filter(|p| p.x >= bottom - 0.03 && p.x <= top + 0.03 && p.y.is_finite())
        .collect();
    (points.len() >= 3).then(|| {
        points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()
            + (points[0].x - bottom).abs()
            + (points[points.len() - 1].x - top).abs()
    })
}

/// What the nape to the waist is at the least, before the surface is measured: the drop.
fn nape_to_waist_guess(body: &Body, b: &Block) -> f64 {
    body.shoulder_y - BACK_NECK_RISE - body.waist_y + b.shoulder_length
}

/// The figure's measurements for the block. The scye depth follows the book's rule by size
/// (21 cm at a 88 cm bust, half a centimetre a size, scaled by height) and is kept at least a
/// centimetre under the armpit and above the waist.
fn measures(body: &Body, b: &Block) -> Result<Measures, String> {
    let s = body.scale();
    let bust = body.bust;
    let by_rule = 0.21 * (body.height / 1.65).clamp(0.7, 1.3) + 0.125 * (bust - 0.88);
    let armpit = body.shoulder_y - body.underarm_y - BACK_NECK_RISE;
    let deepest = nape_to_waist_guess(body, b) - UNDERARM_ABOVE_WAIST - 0.005;
    let scye_depth = by_rule.max(armpit + 0.01);
    if scye_depth > deepest {
        return Err("This avatar's waist is too close to its armpits for a bodice block".into());
    }
    let back_width = (body.shoulders - 0.02 * s).max(0.3 * bust);
    // The lengths to the waist are taken along the body, as a tape takes them: down the
    // centre back from the nape, and down the front over the bust from the neck point.
    // Drafted to the vertical drop alone, the block's waist rested 8 cm above the body's.
    let nape_y = body.shoulder_y - BACK_NECK_RISE;
    // Hung from the shoulders, a bodice sits above the shoulder line and loses length going
    // round the body (the engine's `shoulder_length`, 6 cm, measured): drafted to the back's
    // length alone the block's waist rode 7 cm up the body.
    let hang = nape_y - body.waist_y + b.shoulder_length;
    let nape_to_waist =
        surface_length(body, nape_y, body.waist_y, false).map_or(hang, |l| l.max(hang));
    let front_to_waist = surface_length(body, body.shoulder_y, body.waist_y, true)
        .map_or(nape_to_waist, |l| l.max(nape_to_waist));
    Ok(Measures {
        bust,
        waist: body.waist,
        neck: body.neck_girth,
        shoulder: (b.shoulder - b.neck).max(0.08 * s),
        back_width,
        chest: back_width - 0.02 * s,
        dart: (0.01 + 1.2 * body.bust_projection).clamp(0.02, 0.10),
        scye_depth,
        nape_to_waist,
        front_to_waist,
    })
}

/// A cubic from `tip` (the shoulder tip) to `under` (the top of the side seam, on the scye
/// line) that runs down beside the vertical at `x_pitch`, rounds the corner where that
/// vertical meets the scye line keeping `clearance` from it, and arrives along the line.
fn armhole(tip: DVec2, under: DVec2, x_pitch: f64, clearance: f64, name: &str) -> Seg {
    let c1 = DVec2::new(
        x_pitch + 0.2 * (tip.x - x_pitch),
        tip.y + 0.5 * (under.y - tip.y),
    );
    let corner = DVec2::new(x_pitch, under.y);
    let clears = |c2: DVec2| {
        (0..=64)
            .map(|i| f64::from(i) / 64.)
            .map(|t| {
                let u = 1. - t;
                u * u * u * tip + 3. * u * u * t * c1 + 3. * u * t * t * c2 + t * t * t * under
            })
            .all(|p| p.distance(corner) >= clearance)
    };
    let reach = (under.x - x_pitch).max(0.);
    let mut c2 = DVec2::new(x_pitch, under.y);
    for i in 0..=30 {
        let candidate = DVec2::new(x_pitch + reach * f64::from(i) / 30., under.y);
        c2 = candidate;
        if clears(candidate) {
            break;
        }
    }
    curved(tip, name, c1, c2)
}

/// The close-fitting bodice block's front and back, sewn at the shoulders, the sides and
/// their darts, in place of the engine's top block (`bodice_pieces`).
pub(super) fn bodice(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem_y: Option<f64>,
) -> Result<(), String> {
    if spec.straps != Straps::Sleeveless {
        return Err("The bodice block is drafted sleeveless (straps: sleeveless)".into());
    }
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The bodice block keeps its own neckline: leave neckline out".into());
    }
    let m = measures(body, b)?;
    let y_w = BACK_NECK_RISE + m.nape_to_waist;
    // The hem: the waist, or a top's hem below it (no waist darts then, the sides shaped).
    let to_waist = hem_y.is_none_or(|h| h <= y_w + 0.03);
    let hem = if to_waist { y_w } else { hem_y.unwrap_or(y_w) };
    // The frame.
    let y_s = BACK_NECK_RISE + m.scye_depth + 0.005;
    let half = m.bust / 2. + BUST_EASE / 2.;
    // The neck: the book's fifth of the neck size less 2 mm is the engine's neck point on the
    // shoulder line (the avatar's neck girth is taken low on the neck, where the trapezius
    // widens it); the front's is 5 mm narrower and the front neck as deep as the back is wide.
    let nw_back = b.neck;
    let nw_front = b.neck - 0.005;
    let neck_depth = b.neck;
    let x_back_scye = m.back_width / 2. + 0.005;
    let x_front_scye = m.chest / 2. + m.dart / 2.;
    let between = half - x_back_scye - x_front_scye;
    if between < 0.02 {
        return Err(
            "This avatar's shoulders are too broad for its bust to draft a bodice block".into(),
        );
    }
    let w_back = x_back_scye + between / 2.;
    let w_front = half - w_back;
    // The waist's reduction, shared out.
    let reduction = (half - (m.waist / 2. + WAIST_EASE / 2.)).max(0.);
    let [back_dart, side_in, front_dart] = WAIST_SHARES.map(|k| k * reduction);
    let hip_half = (body.hip + 0.05) / 4.;
    // The back.
    let y10 = BACK_NECK_RISE + m.scye_depth / 5. - 0.007;
    let back_shoulder = m.shoulder + BACK_SHOULDER_DART.0;
    let p9 = DVec2::new(nw_back, 0.);
    let p11 = DVec2::new(
        nw_back + (back_shoulder * back_shoulder - y10 * y10).max(0.).sqrt(),
        y10,
    );
    let along = (p11 - p9).normalize();
    let down = DVec2::new(-along.y, along.x);
    let p12 = (p9 + p11) / 2.;
    let dart_a = p12 - along * (BACK_SHOULDER_DART.0 / 2.);
    let dart_b = p12 + along * (BACK_SHOULDER_DART.0 / 2.);
    let p13 = p12 + down * BACK_SHOULDER_DART.1;
    let x_back_dart = x_back_scye / 2.;
    let back_apex_y = y_s + 0.35 * (y_w - y_s);
    let mut back = vec![
        curved(
            DVec2::new(0., BACK_NECK_RISE),
            "neck-right",
            DVec2::new(0.5 * nw_back, BACK_NECK_RISE),
            DVec2::new(0.85 * nw_back, 0.4 * BACK_NECK_RISE),
        ),
        Seg {
            at: p9,
            name: "shoulder-right".into(),
            bend: None,
        },
        Seg {
            at: dart_a,
            name: "shoulder-dart-right-a".into(),
            bend: None,
        },
        Seg {
            at: p13,
            name: "shoulder-dart-right-b".into(),
            bend: None,
        },
        Seg {
            at: dart_b,
            name: "shoulder-right-2".into(),
            bend: None,
        },
        armhole(
            p11,
            DVec2::new(w_back, y_s),
            x_back_scye,
            ARMHOLE_CLEARANCE[0],
            "armhole-right",
        ),
    ];
    // The back's side seam is bent where the front's bust dart leaves it, so the two are
    // exactly as long.
    back.push(Seg {
        at: DVec2::new(w_back, y_s),
        name: "side-right".into(),
        bend: None,
    });
    lower_from(
        &mut back,
        DVec2::new(w_back, y_s + SIDE_DART_DOWN * body.scale()),
        "side-right-2",
        w_back,
        y_w,
        side_in,
        hip_half + (w_back - half / 2.),
        hem,
        to_waist.then_some((x_back_dart, back_apex_y, back_dart)),
    );
    // The front: its top line as much above the back's as the front is longer to the waist
    // over the bust (Aldrich's "front shoulder to waist" setting the centre front's top).
    let y_top = -(m.front_to_waist - m.nape_to_waist).clamp(0., 0.06);
    // The front shoulder must still reach its tip, 1.5 cm under the back's level.
    let y_top = y_top.max(y10 + 0.015 - 0.9 * m.shoulder);
    let p20 = DVec2::new(nw_front, y_top);
    let x_front_dart = x_front_scye / 2.;
    let bust_point = DVec2::new(x_front_dart, y_s + BUST_POINT_DROP);
    let dart_point = bust_point - DVec2::new(0., DART_SHORT_OF_BUST);
    let leg = p20.distance(dart_point);
    let p27 = DVec2::new(
        dart_point.x
            + (leg * leg - (dart_point.y - y_top) * (dart_point.y - y_top))
                .max(0.)
                .sqrt(),
        y_top,
    );
    let y30 = y10 + 0.015;
    let p30 = DVec2::new(
        p27.x
            + (m.shoulder * m.shoulder - (y30 - y_top) * (y30 - y_top))
                .max(0.)
                .sqrt(),
        y30,
    );
    // The block's bust dart runs from the neck point to the bust point (Aldrich); drafted so
    // and draped, its 24 cm mouth at the neck crumpled the neckline, so it is turned to the
    // underarm about its point, as Aldrich's toile and Bray's underarm dart have it: the
    // shoulder, the armhole and the side seam above the dart turn about the point until the
    // dart's far leg lies on its near one, and the wedge opens at the side seam instead.
    let turn = {
        let (a, c) = (p20 - dart_point, p27 - dart_point);
        glam::DMat2::from_angle(a.y.atan2(a.x) - c.y.atan2(c.x))
    };
    let turned = |p: DVec2| dart_point + turn * (p - dart_point);
    let side_top = DVec2::new(w_front, y_s);
    let side_dart = DVec2::new(w_front, y_s + SIDE_DART_DOWN * body.scale());
    let front_armhole = armhole(
        p30,
        side_top,
        x_front_scye,
        ARMHOLE_CLEARANCE[1],
        "armhole-right",
    );
    let front_armhole = Seg {
        at: turned(front_armhole.at),
        name: front_armhole.name,
        bend: front_armhole.bend.map(|[c1, c2]| [turned(c1), turned(c2)]),
    };
    let mut front = vec![
        curved(
            DVec2::new(0., y_top + neck_depth),
            "neck-right",
            DVec2::new(0.55 * nw_front, y_top + neck_depth),
            DVec2::new(nw_front, y_top + 0.45 * neck_depth),
        ),
        Seg {
            at: p20,
            name: "shoulder-right".into(),
            bend: None,
        },
        front_armhole,
        Seg {
            at: turned(side_top),
            name: "side-right".into(),
            bend: None,
        },
        Seg {
            at: turned(side_dart),
            name: "bust-dart-right-a".into(),
            bend: None,
        },
        Seg {
            at: dart_point,
            name: "bust-dart-right-b".into(),
            bend: None,
        },
    ];
    lower_from(
        &mut front,
        side_dart,
        "side-right-2",
        w_front,
        y_w,
        side_in,
        hip_half + (w_front - half / 2.),
        hem,
        to_waist.then_some((x_front_dart, bust_point.y + DART_SHORT_OF_BUST, front_dart)),
    );
    let back_darted = back.iter().any(|s| s.name == "dart-right-a");
    let front_darted = front.iter().any(|s| s.name == "dart-right-a");
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |z: f64| glam::DVec3::new(0., body.shoulder_y, z);
    let centre_end = DVec2::new(0., hem);
    d.pieces.push(Piece::new(
        "bodice-front",
        "bodice front",
        symmetric(front, centre_end),
        origin(front_z),
    ));
    d.pieces.push(Piece::new(
        "bodice-back",
        "bodice back",
        symmetric(back, centre_end),
        origin(back_z),
    ));
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    // Shoulders: the front's seam against the back's, in two lengths round its dart.
    d.sew(
        "shoulder-right",
        vec![r("bodice-front", "shoulder-right")],
        vec![
            r("bodice-back", "shoulder-right"),
            r("bodice-back", "shoulder-right-2"),
        ],
        false,
        false,
    );
    d.sew(
        "shoulder-left",
        vec![r("bodice-front", "shoulder-left")],
        vec![
            r("bodice-back", "shoulder-left-2"),
            r("bodice-back", "shoulder-left"),
        ],
        false,
        false,
    );
    // Sides: each in two lengths, the front's round its bust dart and the back's bent to
    // match.
    for edge in ["side-right", "side-left"] {
        let second = format!("{edge}-2");
        let chain = |piece: &str| {
            if edge == "side-right" {
                vec![r(piece, edge), r(piece, &second)]
            } else {
                vec![r(piece, &second), r(piece, edge)]
            }
        };
        d.sew(
            edge,
            chain("bodice-front"),
            chain("bodice-back"),
            false,
            false,
        );
        if !to_waist {
            let more = edge.replace("side", "hip");
            d.sew_same(&more, "bodice-front", "bodice-back", &more, false);
        }
    }
    // Darts: each leg against its other, run the other way.
    let mut dart = |id: &str, piece: &str, a: &str, b: &str| {
        d.sews.push(Sew {
            id: id.into(),
            a: vec![r(piece, a)],
            b: vec![r(piece, b)],
            reverse_b: true,
            ease: false,
        });
    };
    dart(
        "shoulder-dart-right",
        "bodice-back",
        "shoulder-dart-right-a",
        "shoulder-dart-right-b",
    );
    dart(
        "shoulder-dart-left",
        "bodice-back",
        "shoulder-dart-left-b",
        "shoulder-dart-left-a",
    );
    dart(
        "bust-dart-right",
        "bodice-front",
        "bust-dart-right-a",
        "bust-dart-right-b",
    );
    dart(
        "bust-dart-left",
        "bodice-front",
        "bust-dart-left-b",
        "bust-dart-left-a",
    );
    for (piece, darted) in [("bodice-front", front_darted), ("bodice-back", back_darted)] {
        if !darted {
            continue;
        }
        let side = &piece["bodice-".len()..];
        dart(
            &format!("dart-{side}-right"),
            piece,
            "dart-right-a",
            "dart-right-b",
        );
        dart(
            &format!("dart-{side}-left"),
            piece,
            "dart-left-b",
            "dart-left-a",
        );
    }
    d.built.push("round neckline".into());
    d.built.push("sleeveless".into());
    d.built.push(format!(
        "close-fitting bodice block: a bust dart {:.0} mm wide, turned to the underarm, a \
         back shoulder dart, waist darts {:.0} and {:.0} mm",
        m.dart * 1000.,
        front_dart * 1000.,
        back_dart * 1000.
    ));
    d.notes.push(format!(
        "Bodice block: bust {:.0} cm and {:.0} of ease, waist {:.0} and {:.0}, back width \
         {:.1}, chest {:.1}, shoulder {:.1}, neck {:.1}, scye depth {:.1}, bust dart {:.1}, \
         nape to waist {:.1}, front to waist {:.1}",
        m.bust * 100.,
        BUST_EASE * 100.,
        m.waist * 100.,
        WAIST_EASE * 100.,
        m.back_width * 100.,
        m.chest * 100.,
        m.shoulder * 100.,
        m.neck * 100.,
        m.scye_depth * 100.,
        m.dart * 100.,
        m.nape_to_waist * 100.,
        m.front_to_waist * 100.
    ));
    Ok(())
}

/// From `from` on the side seam, as the segment `name`, down to the waist at `w` taken in
/// `side_in`, then (to the waist) across it with a dart on `axis` to `apex_y`, `width` wide,
/// or (below it) out to the hip's `hip_half` and down to `hem`, then to the centre.
#[allow(clippy::too_many_arguments)]
fn lower_from(
    right: &mut Vec<Seg>,
    from: DVec2,
    name: &str,
    w: f64,
    y_w: f64,
    side_in: f64,
    hip_half: f64,
    hem: f64,
    dart: Option<(f64, f64, f64)>,
) {
    let waist = DVec2::new(w - side_in, y_w);
    right.push(Seg {
        at: from,
        name: name.into(),
        bend: None,
    });
    match dart {
        Some((axis, apex_y, width)) if width > 0.004 => {
            right.push(Seg {
                at: waist,
                name: "waist-right".into(),
                bend: None,
            });
            right.push(seg(axis + width / 2., y_w, "dart-right-a"));
            right.push(seg(axis, apex_y, "dart-right-b"));
            right.push(seg(axis - width / 2., y_w, "waist-centre-right"));
        }
        Some(_) => {
            right.push(Seg {
                at: waist,
                name: "waist-right".into(),
                bend: None,
            });
        }
        None => {
            right.push(Seg {
                at: waist,
                name: "hip-right".into(),
                bend: None,
            });
            right.push(seg(hip_half.max(waist.x), hem, "hem-right"));
        }
    }
}
