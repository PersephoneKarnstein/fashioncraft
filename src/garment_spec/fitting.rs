//! Fitting the drafted blocks to the individual figure: the pattern alterations of the
//! fitting books, re-expressed as geometric operations on the drafted outlines, and the
//! figure analysis that sizes them from the avatar.
//!
//! A block drafted to the body's girths and lengths fits a figure of standard shape. The
//! fitting books alter it for the figure's departures from that shape: the slope of the
//! shoulders, shoulders set forward, a rounded back, the bust point above or below the
//! block's, a fuller upper arm, the hollow of a swayed back, a fuller abdomen or seat. Each
//! alteration is a slash-and-spread (or overlap) of the paper pattern, which this module does
//! on the drafted outlines before they are sewn: a group of points moves by an amount that
//! tapers to nothing where the slash ends. The amounts are given in centimetres
//! (`alterations: {...}`, the books' own measures) or measured from the avatar
//! (`alterations: "figure"`) against the standard figure the blocks were drafted for, the
//! mannequin.
//!
//! Re-expressed, nothing copied, from Aldrich, *Metric Pattern Cutting for Women's Wear*
//! (6th ed.), ch. 15 "Drafting blocks and fitting for individual figures" (the numbered
//! fitting problems: square and sloping shoulders slashed from the armscye to the neck point
//! with the underarm moved to keep the armscye; the dowager hump opened across the high back
//! line into a wider shoulder dart; the large arm opened up the sleeve's centre with the
//! armscye lowered about a centimetre; the high and low bust by the dart point; large
//! buttocks or abdomen by length at the centre waistline; the sway back by the waist-to-hip
//! length at the centre back, and the one-piece dress folded across the waistline); Rustin,
//! *How to Draft a Pattern* (2014), the figure types (the rounded back, the swayed back with
//! a full seat, the curved spine; a standard shoulder slant of 12 to 13 degrees in her
//! reckoning); Zieman, *Pattern Fitting with Confidence*, the pivot-and-slide changes
//! (shoulders changed a quarter or half inch at the end of the seam; the curved back and
//! swayback by sliding the back piece at the centre and pivoting at the neck); *The Vogue
//! Sewing Book of Fitting, Adjustments, and Alterations* (1972), the posture test against a
//! wall, the erect and rounded back fitted at the neck and shoulder seams; *The Perfect Fit*
//! (Singer), the minor and major adjustments with their limits (shoulders raised or lowered
//! up to 1.3 cm by the seam, 2.5 by a slash; the seam brought forward up to 1 cm; the rounded
//! back opened 5 to 7.5 cm at most; the back waist lowered up to 2 cm for a swayback, more
//! meaning a flat seat; the upper arm widened up to 7.5 cm); and *The Tailoring Book* (DK),
//! the square, sloping, broad and narrow shoulder and sway back alterations.
use super::{Body, Draft, GarmentSpec, Seg};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The alterations by name, centimetres, each signed as the books give them: positive is
/// the fuller, squarer, higher or more forward figure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Alterations {
    /// Square shoulders (positive: the shoulder tip raised) or sloping (negative: lowered),
    /// the armhole and underarm moved with it.
    pub shoulder_slope_cm: Option<f64>,
    /// Shoulders set forward: the shoulder seam moved forward over the shoulder.
    pub forward_shoulders_cm: Option<f64>,
    /// A rounded back: length opened across the high back line at the centre back.
    pub round_back_cm: Option<f64>,
    /// The bust point above (positive) or below the block's.
    pub bust_height_cm: Option<f64>,
    /// A fuller upper arm: the sleeve widened, the armhole lowered a little with it.
    pub upper_arm_cm: Option<f64>,
    /// A swayed back: the centre back shortened below the waist.
    pub sway_back_cm: Option<f64>,
    /// A fuller abdomen: length added at the centre front waist of skirts and trousers.
    pub abdomen_cm: Option<f64>,
    /// A fuller seat: length added at the centre back waist of skirts and trousers.
    pub seat_cm: Option<f64>,
}

/// `alterations: "figure"` measures them from the avatar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureWord {
    Figure,
}

/// The spec's `alterations`: the word `figure`, or the amounts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AlterationsSpec {
    Figure(FigureWord),
    Given(Alterations),
}

/// The books' limits for each alteration, metres: beyond them the figure needs another
/// remedy (a different size, a flat-seat alteration, shoulder pads), and the spec is refused.
const LIMITS: [(&str, f64, f64); 8] = [
    ("shoulder_slope_cm", -0.025, 0.025),
    ("forward_shoulders_cm", -0.015, 0.015),
    ("round_back_cm", -0.02, 0.05),
    ("bust_height_cm", -0.05, 0.05),
    ("upper_arm_cm", -0.03, 0.075),
    ("sway_back_cm", -0.02, 0.03),
    ("abdomen_cm", -0.025, 0.025),
    ("seat_cm", -0.025, 0.025),
];

/// The alterations resolved for a body, metres, in the sign of [`Alterations`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fitted {
    pub shoulder_slope: f64,
    pub forward_shoulders: f64,
    pub round_back: f64,
    pub bust_height: f64,
    pub upper_arm: f64,
    pub sway_back: f64,
    pub abdomen: f64,
    pub seat: f64,
    /// Measured from the figure rather than given.
    pub from_figure: bool,
    /// The spec asked for alterations at all (a note says what was done, even nothing).
    pub asked: bool,
}

/// Which alterations a block applies, for its note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applies {
    pub shoulders: bool,
    pub back: bool,
    pub bust: bool,
    pub sleeve: bool,
    pub waist: bool,
}

impl Fitted {
    fn fields(&self) -> [f64; 8] {
        [
            self.shoulder_slope,
            self.forward_shoulders,
            self.round_back,
            self.bust_height,
            self.upper_arm,
            self.sway_back,
            self.abdomen,
            self.seat,
        ]
    }

    /// Amounts under this are not worth a note.
    const SAID: f64 = 0.0015;

    /// What this block did for the figure, for its notes: nothing when nothing was asked.
    pub fn describe(&self, applies: Applies) -> Option<String> {
        let cm = |v: f64| format!("{:.1} cm", v.abs() * 100.);
        let mut parts = Vec::new();
        let say = |parts: &mut Vec<String>, on: bool, v: f64, pos: &str, neg: &str| {
            if on && v.abs() >= Self::SAID {
                parts.push(format!("{} {}", if v > 0. { pos } else { neg }, cm(v)));
            }
        };
        say(
            &mut parts,
            applies.shoulders,
            self.shoulder_slope,
            "the shoulder tips raised",
            "the shoulder tips lowered",
        );
        say(
            &mut parts,
            applies.shoulders,
            self.forward_shoulders,
            "the shoulder seams brought forward",
            "the shoulder seams moved back",
        );
        say(
            &mut parts,
            applies.back,
            self.round_back,
            "the back lengthened over the blades",
            "the back shortened over the blades",
        );
        say(
            &mut parts,
            applies.bust,
            self.bust_height,
            "the bust point raised",
            "the bust point lowered",
        );
        say(
            &mut parts,
            applies.sleeve,
            self.upper_arm,
            "the sleeve widened at the upper arm",
            "the sleeve narrowed at the upper arm",
        );
        say(
            &mut parts,
            applies.waist,
            self.sway_back,
            "the centre back shortened below the waist (sway back)",
            "the centre back lengthened below the waist",
        );
        say(
            &mut parts,
            applies.waist,
            self.abdomen,
            "the centre front waist raised for the abdomen",
            "the centre front waist lowered for the abdomen",
        );
        say(
            &mut parts,
            applies.waist,
            self.seat,
            "the centre back waist raised for the seat",
            "the centre back waist lowered for the seat",
        );
        if !self.asked {
            return None;
        }
        let any = self.fields().iter().any(|v| v.abs() >= Self::SAID);
        Some(if !parts.is_empty() {
            if self.from_figure {
                format!("Fitted to the figure: {}", parts.join(", "))
            } else {
                format!("Altered: {}", parts.join(", "))
            }
        } else if !any && self.from_figure {
            "Fitted to the figure: nothing to alter, it is within a few millimetres of the \
             standard figure"
                .into()
        } else if !any {
            "Altered: nothing, no amounts were given".into()
        } else {
            "Alterations: none of those asked for apply to this block".into()
        })
    }

    /// Pushes [`describe`](Self::describe) as a note, and remembers that the block took the
    /// alterations.
    pub(super) fn note(&self, d: &mut Draft, applies: Applies) {
        if let Some(n) = self.describe(applies) {
            d.notes.push(n);
        }
    }

    /// With the sleeve's alteration only when the block has sleeves.
    pub(super) fn sleeved(self, sleeves: bool) -> Self {
        Self {
            upper_arm: if sleeves { self.upper_arm } else { 0. },
            ..self
        }
    }
}

/// The spec's alterations for `body`: none when it has none, the amounts within the books'
/// limits, or the figure's own measured against the standard figure.
pub fn resolve(spec: &GarmentSpec, body: &Body) -> Result<Fitted, String> {
    match spec.alterations {
        None => Ok(Fitted::default()),
        Some(AlterationsSpec::Figure(_)) => Ok(Figure::of(body)?.alterations(body)),
        Some(AlterationsSpec::Given(a)) => {
            let given = [
                a.shoulder_slope_cm,
                a.forward_shoulders_cm,
                a.round_back_cm,
                a.bust_height_cm,
                a.upper_arm_cm,
                a.sway_back_cm,
                a.abdomen_cm,
                a.seat_cm,
            ];
            let mut m = [0f64; 8];
            for (i, (v, (name, lo, hi))) in given.iter().zip(LIMITS).enumerate() {
                let v = v.unwrap_or(0.) / 100.;
                if !v.is_finite() || v < lo || v > hi {
                    return Err(format!(
                        "{name} is {:.0} to {:.0} cm (the fitting books' limit for one alteration)",
                        lo * 100.,
                        hi * 100.
                    ));
                }
                m[i] = v;
            }
            Ok(Fitted {
                shoulder_slope: m[0],
                forward_shoulders: m[1],
                round_back: m[2],
                bust_height: m[3],
                upper_arm: m[4],
                sway_back: m[5],
                abdomen: m[6],
                seat: m[7],
                from_figure: false,
                asked: true,
            })
        }
    }
}

/// The figure as a fitter reads it: the shape measures the blocks do not draft from, each
/// beside the standard figure's (the mannequin's, scaled by height) that the blocks fit
/// without alteration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// The shoulder line's slope from the neck point to the shoulder tip, degrees below the
    /// horizontal, both shoulders averaged.
    pub shoulder_slope_deg: f64,
    /// The shoulder line's length, neck point to tip, metres.
    pub shoulder_length: f64,
    /// How far the shoulder joints sit ahead of the torso's middle at the hip, metres.
    pub shoulders_forward: f64,
    /// How far the back stands out at the shoulder blades from the chord between the nape
    /// and the back waist, metres.
    pub back_curve: f64,
    /// How far the back hollows at the waist from the chord between the blades and the
    /// seat, metres.
    pub waist_hollow: f64,
    /// The front's length over the abdomen from the waist to the hip, less the drop.
    pub abdomen_length: f64,
    /// The back's length over the seat from the waist to the hip, less the drop.
    pub seat_length: f64,
    /// Round the upper arm, metres.
    pub upper_arm: f64,
    /// The shoulder line to the bust level, metres.
    pub bust_drop: f64,
}

/// The standard figure: the mannequin at 1.75 m as it stands (its arms raised in the A-pose
/// it was made in, which lifts the tops of its shoulders: the slope is read in the body's
/// pose, so a body is compared with the standard as it stands), measured by [`Figure::of`];
/// the womenswear test pins these to the mannequin.
pub const STANDARD: Figure = Figure {
    shoulder_slope_deg: 13.75,
    shoulder_length: 0.1235,
    shoulders_forward: -0.0024,
    back_curve: 0.0291,
    waist_hollow: 0.0625,
    abdomen_length: 0.0020,
    seat_length: 0.0189,
    upper_arm: 0.2714,
    bust_drop: 0.2135,
};

/// The standard figure's bust, metres (the mannequin's).
pub const STANDARD_BUST: f64 = 0.859;

/// The standard upper arm for a bust, metres: the standard figure's, a centimetre more a
/// size of 4 cm of bust (Aldrich's size chart's rate).
pub fn standard_upper_arm(bust: f64) -> f64 {
    STANDARD.upper_arm + 0.25 * (bust - STANDARD_BUST)
}

/// The torso's reach behind and in front (min and max z) where the horizontal plane at `y`
/// cuts the surface within `half` of the centre line (the arms left out): the triangles cut
/// exactly, so a coarse mesh reads the same as a fine one.
fn reach_at(body: &Body, y: f64, half: f64) -> Option<(f64, f64)> {
    let v = &body.surface.vertices;
    let mut m: Option<(f64, f64)> = None;
    let mut take = |p: DVec3| {
        if p.x.abs() < half {
            m = Some(m.map_or((p.z, p.z), |(k, f)| (k.min(p.z), f.max(p.z))));
        }
    };
    for &[ia, ib, ic] in &body.surface.triangles {
        for (p, q) in [(v[ia], v[ib]), (v[ib], v[ic]), (v[ic], v[ia])] {
            if (p.y - y) * (q.y - y) <= 0. && (p.y - q.y).abs() > 1e-12 {
                let t = (y - p.y) / (q.y - p.y);
                take(p.lerp(q, t));
            }
        }
    }
    m
}

/// The torso's reach behind and in front from the hip to the waist, every centimetre, as
/// (height, back z, front z): the profile the abdomen and seat are read from.
pub fn waist_to_hip_profile(body: &Body) -> Vec<(f64, Option<f64>, Option<f64>)> {
    let half = 0.08 * body.scale();
    let drop = body.waist_y - body.hip_y;
    let n = ((drop / 0.01).round() as usize).max(2);
    (0..=n)
        .map(|i| {
            let y = body.hip_y + drop * i as f64 / n as f64;
            let r = reach_at(body, y, half);
            (y, r.map(|(k, _)| k), r.map(|(_, f)| f))
        })
        .collect()
}

/// The surface's height at `x` within `dz` of `z` (the ridge of the shoulder, wherever it
/// runs in depth), under `below`: the plane x = `x` cuts the triangles, the highest point of
/// the cut in the band is taken.
fn top_near(body: &Body, x: f64, z: f64, dz: f64, below: f64) -> Option<f64> {
    let v = &body.surface.vertices;
    let mut best: Option<f64> = None;
    for &[ia, ib, ic] in &body.surface.triangles {
        for (p, q) in [(v[ia], v[ib]), (v[ib], v[ic]), (v[ic], v[ia])] {
            if (p.x - x) * (q.x - x) <= 0. && (p.x - q.x).abs() > 1e-12 {
                let t = (x - p.x) / (q.x - p.x);
                let c = p.lerp(q, t);
                if (c.z - z).abs() < dz && c.y < below && best.is_none_or(|m| c.y > m) {
                    best = Some(c.y);
                }
            }
        }
    }
    best
}

/// The shoulder's top line on one side: the top of the surface over the shoulder joint (the
/// tip) and the neck point, found by walking the top surface inward from the tip until it
/// turns up into the neck (steeper than 60°). Returns (neck point, tip) as (x, y), x by its
/// magnitude.
fn shoulder_line(body: &Body, shoulder: DVec3, below: f64) -> Option<(DVec2, DVec2)> {
    let sign = shoulder.x.signum();
    let top = |x: f64| top_near(body, sign * x, shoulder.z, 0.05, below);
    let tip_x = shoulder.x.abs();
    let tip = DVec2::new(tip_x, top(tip_x)?);
    let step = 0.005;
    let mut np = tip;
    let mut x = tip_x - step;
    while x > 0.02 {
        let Some(y) = top(x) else {
            break;
        };
        if y - np.y > step * 60f64.to_radians().tan() {
            break;
        }
        np = DVec2::new(x, y);
        x -= step;
    }
    (np.x < tip_x - 0.03).then_some((np, tip))
}

impl Figure {
    /// Reads the figure off the avatar.
    pub fn of(body: &Body) -> Result<Self, String> {
        let s = body.scale();
        let half = 0.08 * s;
        let back = |y: f64| reach_at(body, y, half).map(|(k, _)| k);
        let front = |y: f64| reach_at(body, y, half).map(|(_, f)| f);
        let need = |v: Option<f64>, what: &str| {
            v.ok_or_else(|| format!("The figure could not be read: no surface at the {what}"))
        };
        // The shoulders: the surface's top over each shoulder joint, and the neck point
        // where the top of the shoulder turns up into the neck.
        let mut slopes = Vec::new();
        let mut lengths = Vec::new();
        for [shoulder, _] in body.arms {
            let (np, tip) = shoulder_line(body, shoulder, body.shoulder_y + 0.03 * s)
                .ok_or("The figure could not be read: no shoulder line over the joint")?;
            slopes.push((np.y - tip.y).atan2(tip.x - np.x).to_degrees());
            lengths.push(np.distance(tip));
        }
        let shoulder_slope_deg = slopes.iter().sum::<f64>() / slopes.len() as f64;
        let shoulder_length = lengths.iter().sum::<f64>() / lengths.len() as f64;
        let (hip_back, hip_front) = reach_at(body, body.hip_y, half)
            .ok_or("The figure could not be read: no surface at the hip")?;
        let shoulders_forward =
            (body.arms[0][0].z + body.arms[1][0].z) / 2. - (hip_back + hip_front) / 2.;
        // The back's profile: the blades against the nape-to-waist chord, the waist's hollow
        // against the blades-to-seat chord.
        let y_nape = body.shoulder_y - 0.03 * s;
        let y_blade = body.shoulder_y - 0.14 * s;
        let (z_nape, z_blade, z_waist) = (
            need(back(y_nape), "nape")?,
            need(back(y_blade), "shoulder blades")?,
            need(back(body.waist_y), "back waist")?,
        );
        let chord = |y: f64, (y0, z0): (f64, f64), (y1, z1): (f64, f64)| {
            z0 + (z1 - z0) * (y - y0) / (y1 - y0)
        };
        let back_curve = chord(y_blade, (y_nape, z_nape), (body.waist_y, z_waist)) - z_blade;
        let waist_hollow =
            z_waist - chord(body.waist_y, (y_blade, z_blade), (body.hip_y, hip_back));
        // The front and back from the waist to the hip, over the abdomen and the seat, as a
        // tape would run down the centre, less the drop.
        let over = |side: &dyn Fn(f64) -> Option<f64>| -> Option<f64> {
            let drop = body.waist_y - body.hip_y;
            let n = ((drop / 0.01).round() as usize).max(2);
            let pts: Vec<DVec2> = (0..=n)
                .filter_map(|i| {
                    let y = body.hip_y + drop * i as f64 / n as f64;
                    side(y).map(|z| DVec2::new(y, z))
                })
                .collect();
            (pts.len() == n + 1)
                .then(|| pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() - drop)
        };
        let abdomen_length = need(over(&front), "abdomen")?;
        let seat_length = need(over(&back), "seat")?;
        Ok(Self {
            shoulder_slope_deg,
            shoulder_length,
            shoulders_forward,
            back_curve,
            waist_hollow,
            abdomen_length,
            seat_length,
            upper_arm: body.upper_arm_girth,
            bust_drop: body.shoulder_y - body.bust_y,
        })
    }

    /// The figure's departures from the standard figure, as the alterations that fit them,
    /// each within the books' limits.
    pub fn alterations(&self, body: &Body) -> Fitted {
        let s = body.scale();
        let within = |v: f64, i: usize| v.clamp(LIMITS[i].1, LIMITS[i].2);
        // A squarer shoulder than the standard raises the tip: the difference of the slopes
        // over the shoulder's run.
        let run = self.shoulder_length * self.shoulder_slope_deg.to_radians().cos();
        let shoulder_slope = run
            * (STANDARD.shoulder_slope_deg.to_radians().tan()
                - self.shoulder_slope_deg.to_radians().tan());
        Fitted {
            shoulder_slope: within(shoulder_slope, 0),
            forward_shoulders: within(self.shoulders_forward - STANDARD.shoulders_forward * s, 1),
            round_back: within(self.back_curve - STANDARD.back_curve * s, 2),
            bust_height: within(STANDARD.bust_drop * s - self.bust_drop, 3),
            upper_arm: within(self.upper_arm - standard_upper_arm(body.bust), 4),
            sway_back: within(self.waist_hollow - STANDARD.waist_hollow * s, 5),
            abdomen: within(self.abdomen_length - STANDARD.abdomen_length * s, 6),
            seat: within(self.seat_length - STANDARD.seat_length * s, 7),
            from_figure: true,
            asked: true,
        }
    }

    /// The figure in a fitter's words, each measure beside the standard figure's.
    pub fn describe(&self, body: &Body) -> Vec<String> {
        let s = body.scale();
        let cm = |v: f64| v * 100.;
        vec![
            format!(
                "shoulders slope {:.1}° (the standard figure's {:.1}°) over {:.1} cm",
                self.shoulder_slope_deg,
                STANDARD.shoulder_slope_deg,
                cm(self.shoulder_length)
            ),
            format!(
                "shoulder joints {:.1} cm ahead of the hip's middle ({:.1})",
                cm(self.shoulders_forward),
                cm(STANDARD.shoulders_forward * s)
            ),
            format!(
                "back {:.1} cm out at the blades ({:.1})",
                cm(self.back_curve),
                cm(STANDARD.back_curve * s)
            ),
            format!(
                "back {:.1} cm hollow at the waist ({:.1})",
                cm(self.waist_hollow),
                cm(STANDARD.waist_hollow * s)
            ),
            format!(
                "front {:.1} cm longer than the drop from waist to hip over the abdomen ({:.1})",
                cm(self.abdomen_length),
                cm(STANDARD.abdomen_length * s)
            ),
            format!(
                "back {:.1} cm longer than the drop from waist to hip over the seat ({:.1})",
                cm(self.seat_length),
                cm(STANDARD.seat_length * s)
            ),
            format!(
                "upper arm {:.1} cm round (the standard {:.1} for the bust)",
                cm(self.upper_arm),
                cm(standard_upper_arm(body.bust))
            ),
            format!(
                "bust level {:.1} cm below the shoulder line",
                cm(self.bust_drop)
            ),
        ]
    }
}

/// Moves the points of `outline` by `factor(p) * by` (y down), a cubic's control points by
/// the mean of its ends' factors so the curve goes with them.
fn move_by(outline: &mut [Seg], by: DVec2, factor: impl Fn(DVec2) -> f64) {
    let n = outline.len();
    let f: Vec<f64> = outline.iter().map(|sg| factor(sg.at)).collect();
    for i in 0..n {
        let next = f[(i + 1) % n];
        let m = 0.5 * (f[i] + next);
        if let Some(b) = outline[i].bend.as_mut() {
            b[0] += by * m;
            b[1] += by * m;
        }
        outline[i].at += by * f[i];
    }
}

/// The shoulder tip moved down by `by` (negative: up) with the shoulder line tapering to
/// nothing at the neck point (`neck_x`), the armhole and underarm with it down to `under_y`
/// when `armhole` is set (Aldrich 10 and 11: the armscye measurement kept, the underarm
/// moved the same), or the shoulder line alone, the armhole blended (Aldrich 13, The
/// Perfect Fit's forward shoulders). Works on a right half or a symmetric outline: x is taken
/// by its magnitude.
pub(super) fn shoulder(
    outline: &mut [Seg],
    neck_x: f64,
    tip: DVec2,
    under_y: f64,
    by: f64,
    armhole: bool,
) {
    if by.abs() < 1e-9 {
        return;
    }
    let (nx, tx) = (neck_x.abs(), tip.x.abs());
    let floor = if armhole { under_y } else { tip.y } + 1e-6;
    // Along the shoulder line by the distance from the neck point; the armhole, which dips
    // inward under the tip before it reaches the side, all the way down to the underarm.
    move_by(outline, DVec2::new(0., by), |p| {
        if p.y > floor {
            return 0.;
        }
        let along = ((p.x.abs() - nx) / (tx - nx).max(1e-6)).clamp(0., 1.);
        if p.y > tip.y + 1e-6 && along > 0.6 {
            1.
        } else {
            along
        }
    });
}

/// Opens the outline across the horizontal `y_line` at the centre by `by` (negative: overlaps
/// it): the part above the line when `above`, else the part below, moves away from the line,
/// tapering to nothing at `x_side`. Aldrich 17 (the high back line opened for a rounded
/// back), 20 (length at the centre waistline for the abdomen or seat) and 22 with the
/// one-piece sway back (the centre back overlapped at the waist).
pub(super) fn open_centre(outline: &mut [Seg], y_line: f64, above: bool, x_side: f64, by: f64) {
    if by.abs() < 1e-9 {
        return;
    }
    let dy = if above { -by } else { by };
    move_by(outline, DVec2::new(0., dy), |p| {
        let side = if above { p.y <= y_line } else { p.y >= y_line };
        if side {
            (1. - p.x.abs() / x_side.max(1e-6)).clamp(0., 1.)
        } else {
            0.
        }
    });
}

/// Lowers the underarm point `under` (the top of the side seam) by `by`, the armhole's lower
/// half blended down to it (Aldrich 2: the armscye lowered about a centimetre when the sleeve
/// is widened for a large arm).
pub(super) fn lower_underarm(outline: &mut [Seg], under: DVec2, by: f64) {
    if by.abs() < 1e-9 {
        return;
    }
    move_by(outline, DVec2::new(0., by), |p| {
        if (p.x.abs() - under.x.abs()).abs() < 0.002 && (p.y - under.y).abs() < 0.002 {
            1.
        } else {
            0.
        }
    });
}

/// The darts along an outline, as (the index of the first leg, the dart's length): a leg
/// named `…-a`, the dart's point `…-b` after it, and the other leg's end after that.
pub(super) fn darts(outline: &[Seg]) -> Vec<(usize, f64)> {
    let n = outline.len();
    (0..n)
        .filter(|&i| outline[i].name.ends_with("-a") && outline[(i + 1) % n].name.ends_with("-b"))
        .map(|i| {
            let (a, apex, b) = (
                outline[i].at,
                outline[(i + 1) % n].at,
                outline[(i + 2) % n].at,
            );
            (i, apex.distance((a + b) / 2.))
        })
        .collect()
}

/// Puts each dart's point back on the perpendicular bisector of its mouth at the dart's
/// length, so its legs stay equal after the mouth moved with an alteration (the books redraw
/// the darts after every waistline change).
pub(super) fn true_darts(outline: &mut [Seg], darts: &[(usize, f64)]) {
    let n = outline.len();
    for &(i, length) in darts {
        let (a, b) = (outline[i].at, outline[(i + 2) % n].at);
        let along = (b - a).normalize_or(DVec2::X);
        let down = DVec2::new(-along.y, along.x);
        outline[(i + 1) % n].at = (a + b) / 2. + down * length;
    }
}

/// The underarm is lowered this share of the sleeve's widening for a fuller upper arm
/// (Aldrich: about a centimetre for the usual 2 to 3 cm).
pub(super) const UNDERARM_PER_SLEEVE: f64 = 0.4;

/// The high back line, metres below the shoulder line on a 1.75 m body: Aldrich's line
/// across the back at the blades, The Perfect Fit's 10 cm below the neck.
pub(super) const HIGH_BACK: f64 = 0.115;
