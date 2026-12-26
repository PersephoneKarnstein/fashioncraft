//! Corsets and stays: historical blocks drafted from the avatar's own measurements.
//!
//! The blocks follow the method of Mandy Barrington, *Stays and Corsets: Historical Patterns
//! Translated for the Modern Body* (Focal Press, 2016) and *Volume 2* (Routledge, 2019): the
//! corset is cut from gores, each as wide at the bust, waist and hip lines as its share of the
//! body's girth there *taken in* (a corset is smaller than the body it reshapes), sewn edge to
//! edge round the torso with the front closed by a busk and the back left open for lacing.
//! Nothing is copied from the books: the gore widths are held as shares of the reduced girth
//! (the books give them as centimetres for each size, and the shares hold to a percent or so
//! across every size), and the geometry is drafted here from the avatar.
//!
//! How a gore gets its shape. The gores of a half are laid out from the centre back to the
//! centre front on a frame as wide as the widest half-girth (the hip, usually): the back gore
//! against the centre back, the front gore against the centre front, the others centred on
//! their own vertical lines, evenly placed between. Each is a wedge, narrow at the waist and
//! wide at the bust and hip, so neighbouring gores do not touch in the flat: their edges are
//! different lines of the same length (the shorter is lengthened at its top and bottom corners,
//! as the books "transfer" a measurement from one panel to the next). Sewn, two edges that bow
//! opposite ways make a seam curved in space, and the corset its three-dimensional shape: the
//! same trick as a cup made from gores.
//!
//! Every gore is interfaced (strengthened cloth stands in for the bones or cording), starts bent
//! round the body on one elliptical ring from the centre back round to the centre front, and
//! carries its bone channel and waist line as internal lines. The back is laced shut: a named
//! tack crosses the centre back at each pair of eyelets, as a polo's buttons are fastened to their
//! buttonholes, so the corset is a closed tube (without it the bent start flattens out and slides
//! off the body). The avatar does not compress, so a corset cut to its reduction closes only on
//! an avatar reshaped to the corseted girths; `waist_reduction_cm: 0` cuts it to the body's own
//! waist instead.
use super::outerwear::sew_flat;
use super::underwear::samples;
use super::{Body, CorsetStyle, Draft, GarmentSpec, Piece, curved, mirror_path, seg};
use crate::garment::domain::InternalLine;
use crate::garment::lacing::Lacing;
use crate::garment::template::{PanelWrap, TackPoint};
use glam::{DVec2, DVec3};

/// How far of the way from the waist line down to the hip line the gores' hip widths are set
/// at: the books' "lower mid-hip line", three quarters of the way.
const HIP_ROW: f64 = 0.75;
/// Where a gore's top corners start above the fullest bust: a corset's top edge rides just
/// over the bust, and under the armpit the arm hangs close beside the torso, so the top
/// corners may not stand higher than [`TOP_MOST`] above it: what equalising an edge would add
/// above that goes to its bottom corner instead.
const TOP_START: f64 = 0.005;
const TOP_MOST: f64 = 0.02;
/// How much the top and bottom edges bow, metres.
const EDGE_BOW: f64 = 0.004;
/// How far apart, in depth, the rings neighbouring gores and the two halves start on, metres.
const LAYER_GAP: f64 = 0.012;
/// How far apart the lacing's eyelets are down the centre back, and how far in from the top and
/// bottom edges the first and last lie, on a 1.75 m body.
const LACING_SPACING: f64 = 0.025;
const LACING_END: f64 = 0.03;
/// Stiffness of the lacing cord, N/m per stretch: stiffer than a new lace's, as a corset's
/// cord holds the back shut against a body the corset is cut smaller than (see
/// `docs/garment-spec.md`, Corsets).
const LACE_STIFFNESS: f64 = 5000.;
/// How wide a bone channel is, and how far in from the centre lines the first runs.
const CHANNEL: f64 = 0.007;
const EYELET_CHANNEL: f64 = 0.01;
/// How far from the avatar's torso a wrapped gore starts, metres: the upper arm hangs beside
/// a corset's top corners, so the ring cannot be wide enough to start 2 cm from everything.
const CLEARANCE: f64 = 0.008;
/// How far beside the torso the ring's sides are, metres: no more than a corset's top corners
/// can spare under the arms, and more than the solver's contact radius.
const SIDE_CLEARANCE: f64 = 0.004;
/// Avatar vertices no further from the centre line than this, on a 1.75 m body, are the torso's.
const TORSO_REACH: f64 = 0.2;
/// An upper arm's radius, on a 1.75 m body: where its inner surface lies beside the torso.
const ARM_RADIUS: f64 = 0.055;
/// How far inside the upper arm's inner surface the ring's sides stay, on a 1.75 m body.
const ARM_CLEARANCE: f64 = 0.005;
/// How far behind the back the ring starts per metre of its depth, beyond the clearance: an
/// ellipse curves forward along the back faster than a flat back does.
const BACK_SHEAR: f64 = 0.12;

/// A historical block: its gores' widths at the bust, waist and hip lines as shares of the half
/// reduced girth there (centre back to centre front), what it takes off the body, and how its
/// edges run.
struct Style {
    /// Its name, as the answer gives it.
    name: &'static str,
    /// The gores of one half.
    gores: usize,
    bust: &'static [f64],
    waist: &'static [f64],
    hip: &'static [f64],
    /// Taken off the body's bust, waist and hip girths, on a 1.75 m body.
    reduction: [f64; 3],
    /// Each gore's bottom corners below the hip line it is measured at, as a share of the
    /// distance from there to the hip line; the centre front corner of the last gore.
    bottom: &'static [f64],
    cf_bottom: f64,
    /// What the books say of the garment, in a line.
    description: &'static str,
}

const CORSET_1860: Style = Style {
    name: "1860 closed-front corset",
    gores: 5,
    bust: &[0.197, 0.188, 0.177, 0.23, 0.208],
    waist: &[0.263, 0.216, 0.195, 0.137, 0.188],
    hip: &[0.263, 0.274, 0.244, 0.091, 0.127],
    reduction: [0.02, 0.05, 0.02],
    bottom: &[0.4, 0.0, 0.1, 0.45, 0.65],
    cf_bottom: 1.0,
    description: "ten panels, closed at the front by a wooden busk and laced at the back, its \
                  front longer than its back",
};

fn style_of(style: CorsetStyle) -> &'static Style {
    match style {
        CorsetStyle::Corset1860 => &CORSET_1860,
    }
}

impl Style {
    /// Whether the shares of each row sum to one: a table transcribed wrong does not.
    fn sane(&self) -> bool {
        [self.bust, self.waist, self.hip]
            .iter()
            .all(|row| row.len() == self.gores && (row.iter().sum::<f64>() - 1.).abs() < 5e-3)
            && self.bottom.len() == self.gores
    }
}

/// A gore's corners, in the frame (x from the centre back, y down): its top, bust, waist, hip
/// and bottom corners on each side, `[back, front]`, and the directions its top and bottom
/// corners move along when its edges are lengthened.
struct Gore {
    t: [DVec2; 2],
    b: [DVec2; 2],
    w: [DVec2; 2],
    h: [DVec2; 2],
    e: [DVec2; 2],
    up: [DVec2; 2],
    down: [DVec2; 2],
}

impl Gore {
    /// The length of an edge above the waist corner, and below it.
    fn parts(&self, side: usize) -> (f64, f64) {
        let (t, b, w, h, e) = (
            self.t[side],
            self.b[side],
            self.w[side],
            self.h[side],
            self.e[side],
        );
        (t.distance(b) + b.distance(w), w.distance(h) + h.distance(e))
    }
}

/// Drafts the corset `spec` asks for into `d`.
pub(super) fn draft(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    _fabric: &str,
) -> Result<(), String> {
    let st = style_of(spec.corset.unwrap_or_default());
    if !st.sane() {
        return Err(format!(
            "The {} block's gore widths do not sum to its girths",
            st.name
        ));
    }
    let s = body.scale();
    let reduction = spec
        .waist_reduction_cm
        .map(|cm| cm / 100.)
        .unwrap_or(st.reduction[1] * s);
    if body.waist - reduction < 0.35 {
        return Err(format!(
            "A waist reduced by {:.1} cm is too small for this avatar",
            reduction * 100.
        ));
    }
    // The three lines the gores are measured on, and half the corset's girth at each.
    let drop = body.waist_y - body.hip_y;
    if drop < 0.08 {
        return Err("This avatar's hip is too close to its waist for a corset".into());
    }
    let rows = [body.bust_y, body.waist_y, body.waist_y - HIP_ROW * drop];
    let half = [
        (body.bust - st.reduction[0] * s) / 2.,
        (body.waist - reduction) / 2.,
        (body.hip - st.reduction[2] * s) / 2.,
    ];
    let frame = half.iter().copied().fold(0., f64::max);
    let n = st.gores;
    // Each row's shares are divided by their sum: the tables are rounded, and the row must
    // be exactly the reduced girth.
    let sums = [
        st.bust.iter().sum::<f64>(),
        st.waist.iter().sum::<f64>(),
        st.hip.iter().sum::<f64>(),
    ];
    let shares: Vec<Vec<f64>> = [st.bust, st.waist, st.hip]
        .iter()
        .zip(sums)
        .map(|(row, sum)| row.iter().map(|w| w / sum).collect())
        .collect();
    let centres = centres(st, &half, frame, &shares[1]);
    let laid = |row: usize, k: usize| -> [f64; 2] {
        let w = shares[row][k] * half[row];
        match k {
            0 => [0., w],
            k if k == n - 1 => [frame - w, frame],
            _ => [centres[k] - w / 2., centres[k] + w / 2.],
        }
    };
    let x = laid;
    // The frame's origin: the top of the corset, above the bust; material y runs down from it.
    let top_y = body.bust_y + TOP_START * s;
    let p = |world: f64| top_y - world;
    let mut gores: Vec<Gore> = Vec::with_capacity(n);
    for k in 0..n {
        let corner = |row: usize, side: usize| DVec2::new(x(row, k)[side], p(rows[row]));
        let mut g = Gore {
            t: [DVec2::ZERO; 2],
            b: [corner(0, 0), corner(0, 1)],
            w: [corner(1, 0), corner(1, 1)],
            h: [corner(2, 0), corner(2, 1)],
            e: [DVec2::ZERO; 2],
            up: [DVec2::ZERO; 2],
            down: [DVec2::ZERO; 2],
        };
        for side in 0..2 {
            // The top corner `TOP_START` up the edge, the bottom corner where the block sets it.
            let u = (g.b[side] - g.w[side]).normalize_or_zero();
            let v = (g.h[side] - g.w[side]).normalize_or_zero();
            g.up[side] = u;
            g.down[side] = v;
            g.t[side] = g.b[side] + u * TOP_START * s;
            let below = match (k, side) {
                (k, 1) if k == n - 1 => st.cf_bottom,
                _ => st.bottom[k],
            } * (1. - HIP_ROW)
                * drop;
            g.e[side] = g.h[side] + v * (below / v.y.max(1e-9));
        }
        gores.push(g);
    }
    // Equalise neighbouring edges above and below the waist corner, lengthening the shorter at
    // its top or bottom corner along its edge, so the waist corners meet when they are sewn.
    for k in 0..n - 1 {
        let (ua, la) = gores[k].parts(1);
        let (ub, lb) = gores[k + 1].parts(0);
        let dt = ub - ua;
        let de = lb - la;
        let (front, back) = gores.split_at_mut(k + 1);
        let (a, b) = (&mut front[k], &mut back[0]);
        // Lengthen the shorter edge at its top corner as far as [`TOP_MOST`] allows, the rest
        // of the way at its bottom corner.
        let top_room =
            |g: &Gore, side: usize| (g.t[side].y - (p(body.bust_y) - TOP_MOST * s)).max(0.);
        let grow = |g: &mut Gore, side: usize, amount: f64| {
            let up = amount.min(top_room(g, side));
            g.t[side] += g.up[side] * up;
            g.e[side] += g.down[side] * (amount - up);
        };
        if dt > 0. {
            grow(a, 1, dt);
        } else {
            grow(b, 0, -dt);
        }
        if de > 0. {
            a.e[1] += a.down[1] * de;
        } else {
            b.e[0] += b.down[0] * -de;
        }
    }
    let bow = |from: DVec2, to: DVec2, sign: f64| -> [DVec2; 2] {
        let ch = to - from;
        let off = DVec2::new(0., sign * EDGE_BOW / 0.75 * s);
        [from + ch / 3. + off, from + ch * 2. / 3. + off]
    };
    let origin = DVec3::new(0., top_y, 0.);
    for k in 0..n {
        let g = &gores[k];
        let [tb, tf] = g.t;
        let [bb, bf] = g.b;
        let [wb, wf] = g.w;
        let [hb, hf] = g.h;
        let [eb, ef] = g.e;
        let [ct, cb] = bow(tb, tf, -1.);
        let [ce, cf] = bow(ef, eb, 1.);
        let outline = vec![
            curved(tb, "top", ct, cb),
            seg(tf.x, tf.y, "front-top"),
            seg(bf.x, bf.y, "front-bust"),
            seg(wf.x, wf.y, "front-waist"),
            seg(hf.x, hf.y, "front-hip"),
            curved(ef, "bottom", ce, cf),
            seg(eb.x, eb.y, "back-hip"),
            seg(hb.x, hb.y, "back-waist"),
            seg(wb.x, wb.y, "back-bust"),
            seg(bb.x, bb.y, "back-top"),
        ];
        let id = format!("panel-{}-right", k + 1);
        let left = format!("panel-{}-left", k + 1);
        let name = format!("panel {} right", k + 1);
        let mirrored = mirror_path(&outline, tb);
        d.pieces.push(Piece::new(&id, &name, outline, origin));
        d.pieces.push(Piece::new(
            &left,
            &format!("panel {} left", k + 1),
            mirrored,
            origin,
        ));
    }
    // The gores sewn to each other, front edge to back edge, and the busk at the centre front.
    for k in 0..n - 1 {
        for side in ["right", "left"] {
            let a = format!("panel-{}-{side}", k + 1);
            let b = format!("panel-{}-{side}", k + 2);
            let chain = |piece: String, names: [&str; 4]| chain_in_order(d, &piece, &names);
            sew_flat(
                d,
                &format!("seam-{side}-{}", k + 1),
                chain(a, ["front-top", "front-bust", "front-waist", "front-hip"]),
                chain(b, ["back-hip", "back-waist", "back-bust", "back-top"]),
                false,
            );
        }
    }
    let front = format!("panel-{n}-");
    let busk = |piece: String| {
        chain_in_order(
            d,
            &piece,
            &["front-top", "front-bust", "front-waist", "front-hip"],
        )
    };
    sew_flat(
        d,
        "busk",
        busk(format!("{front}right")),
        busk(format!("{front}left")),
        false,
    );
    // Bone channels down each gore's middle, the waist line across it, and the busk and eyelet
    // channels at the centre lines.
    let line = |id: &str, points: Vec<DVec2>| InternalLine {
        id: id.into(),
        tangents: vec![DVec2::ZERO; points.len()],
        points,
        closed: false,
        group: None,
    };
    for k in 0..n {
        let g = &gores[k];
        let cx = centres[k].clamp(x(1, k)[0] + CHANNEL, x(1, k)[1] - CHANNEL);
        let top = g.t.iter().map(|t| t.y).fold(f64::INFINITY, f64::min) + CHANNEL + EDGE_BOW * s;
        let bottom = g.e.iter().map(|e| e.y).fold(0., f64::max) - CHANNEL - EDGE_BOW * s;
        let waist = line("waist", vec![g.w[0], g.w[1]]);
        let mut lines = vec![(
            format!("panel-{}-right", k + 1),
            line("bone", vec![DVec2::new(cx, top), DVec2::new(cx, bottom)]),
        )];
        lines.push((format!("panel-{}-right", k + 1), waist.clone()));
        let flipped = |q: DVec2| DVec2::new(-q.x, q.y);
        let left = format!("panel-{}-left", k + 1);
        lines.push((
            left.clone(),
            line("bone", vec![DVec2::new(-cx, top), DVec2::new(-cx, bottom)]),
        ));
        lines.push((
            left,
            InternalLine {
                points: waist.points.iter().map(|q| flipped(*q)).collect(),
                ..waist
            },
        ));
        d.lines.extend(lines);
    }
    // The eyelet channels beside the centre back, two a side, and the busk channel beside the
    // centre front, each down its gore's whole height.
    let bottom_of = |k: usize, side: usize| gores[k].e[side].y - CHANNEL - EDGE_BOW * s;
    let top_line = gores[0].t[0].y + CHANNEL + EDGE_BOW * s;
    let front_top = gores[n - 1].t[1].y + CHANNEL + EDGE_BOW * s;
    let mut channel = |piece: String, id: &str, xs: [f64; 2], bottom: f64| {
        let points = match xs[0] == xs[1] {
            true => vec![DVec2::new(xs[0], top_line), DVec2::new(xs[0], bottom)],
            false => vec![
                DVec2::new(xs[0], top_line),
                DVec2::new(xs[0], bottom),
                DVec2::new(xs[1], bottom),
                DVec2::new(xs[1], top_line),
            ],
        };
        d.lines.push((piece, line(id, points)));
    };
    channel(
        "panel-1-right".into(),
        "eyelet",
        [0., EYELET_CHANNEL * s],
        bottom_of(0, 0),
    );
    channel(
        "panel-1-left".into(),
        "eyelet",
        [0., -EYELET_CHANNEL * s],
        bottom_of(0, 0),
    );
    for side in ["right", "left"] {
        let x = if side == "right" {
            frame - CHANNEL
        } else {
            -frame + CHANNEL
        };
        d.lines.push((
            format!("{front}{side}"),
            InternalLine {
                points: vec![DVec2::new(x, front_top), DVec2::new(x, bottom_of(n - 1, 1))],
                ..line("busk", vec![DVec2::ZERO; 2])
            },
        ));
    }
    // The lacing: an eyelet in the middle of each eyelet channel every LACING_SPACING down the
    // centre back, and one cord laced spirally through them (a bar across each pair, a
    // diagonal up to the next), tied with just the cord each stretch needs when the two
    // centre-back edges touch, so the corset is a closed tube that stays round on the body
    // and the cord pulls only as the back opens (`crate::garment::lacing`). The eyelets lie on an internal line each, so every stretch
    // of cord meets mesh vertices. Untie the lace to open the back.
    // An eyelet in the middle of a 1 cm channel: 5 mm from the edge, so the two rows are 1 cm
    // apart when the centre-back edges meet, as wide as the gores were cut for.
    let eyelet_x = EYELET_CHANNEL / 2. * s;
    let lace_top = gores[0].t[0].y + LACING_END * s;
    let lace_bottom = gores[0].e[0].y - LACING_END * s;
    let count = if lace_bottom > lace_top {
        (((lace_bottom - lace_top) / (LACING_SPACING * s)).round() as usize).clamp(2, 40)
    } else {
        0
    };
    let mut ys = Vec::with_capacity(count);
    for k in 0..count {
        ys.push(lace_top + (lace_bottom - lace_top) * k as f64 / (count.max(2) - 1) as f64);
    }
    for (side, sign) in [("panel-1-right", 1.), ("panel-1-left", -1.)] {
        if count < 2 {
            break;
        }
        d.lines.push((
            side.into(),
            line(
                "eyelets",
                ys.iter().map(|y| DVec2::new(sign * eyelet_x, *y)).collect(),
            ),
        ));
    }
    if count >= 2 {
        let eyelet = |right: bool, k: usize| TackPoint {
            panel: if right { "panel-1-right" } else { "panel-1-left" }.into(),
            uv: DVec2::new(if right { eyelet_x } else { -eyelet_x }, ys[k]),
        };
        // The cord between two eyelets with the edges touching: the rows' 1 cm apart across,
        // the eyelets' spacing along.
        let cord = |a: &TackPoint, b: &TackPoint| {
            let across = if a.panel == b.panel { 0. } else { 2. * eyelet_x };
            (across * across + (a.uv.y - b.uv.y).powi(2)).sqrt()
        };
        let strand = |id: &str, order: Vec<TackPoint>| {
            let rest_m = order.windows(2).map(|w| cord(&w[0], &w[1])).collect();
            Lacing {
                rest_m,
                stiffness: LACE_STIFFNESS,
                ..Lacing::new(id, order)
            }
        };
        // Spiral: one cord, a bar straight across at every pair of eyelets and a diagonal up
        // to the next pair on the other side. The bars hold the back shut pair by pair
        // whatever the edge does between them; laced criss-cross (two strands of
        // diagonals, no bars) the lower back, where the edge curls round the hip, opened
        // to 20 mm with every diagonal at its rest length.
        let order: Vec<TackPoint> = (0..count)
            .flat_map(|k| [eyelet(true, k), eyelet(false, k)])
            .collect();
        d.lacings.push(strand("back-lacing", order));
    }
    let lowest = gores
        .iter()
        .flat_map(|g| g.e)
        .map(|e| top_y - e.y)
        .fold(f64::INFINITY, f64::min);
    // The ring each gore starts on: the first on which it overlaps none before it (two gores
    // that overlap from the centre back must not share a ring).
    let extent = |k: usize| {
        (0..3).fold([f64::INFINITY, f64::NEG_INFINITY], |e, row| {
            let [lo, hi] = x(row, k);
            [e[0].min(lo), e[1].max(hi)]
        })
    };
    let mut rings = vec![0usize; n];
    for k in 1..n {
        let e = extent(k);
        rings[k] = (0..=k)
            .find(|&r| {
                (0..k)
                    .filter(|&j| rings[j] == r)
                    .all(|j| extent(j)[1] <= e[0] || extent(j)[0] >= e[1])
            })
            .unwrap_or(k);
    }
    wrap(d, body, vertices, top_y, lowest, &rings)?;

    d.built.push(format!(
        "{}: {}, its {} gores cut {:.0} cm under the waist, {:.0} cm under the bust and \
         {:.0} cm under the hip, sewn round the torso and strengthened like interfaced cloth; \
         the centre back laced shut spirally through {} pairs of eyelets (untie the lace \
         to open it)",
        st.name,
        st.description,
        2 * n,
        reduction * 100.,
        st.reduction[0] * s * 100.,
        st.reduction[2] * s * 100.,
        count,
    ));
    if reduction > 0. {
        d.notes.push(format!(
            "The avatar does not compress: to see the fit, reshape it to a {:.0} cm waist and \
             {:.0} cm bust (the corset's girths there), or set waist_reduction_cm to 0",
            (body.waist - reduction) * 100.,
            (body.bust - st.reduction[0] * s) * 100.
        ));
    }
    d.notes.push(
        "Bones are stood in for by the interfacing and drawn as channels only; the lacing \
         cord keeps the length it was tied with between each pair of eyelets (it does not \
         slide through them)"
            .into(),
    );
    Ok(())
}

/// A chain of a piece's segments named `names`, in the piece's own outline order: a mirrored
/// gore runs its edges the other way round, and a seam's direction is read from where its
/// chain's ends lie.
fn chain_in_order(d: &Draft, piece: &str, names: &[&str; 4]) -> Vec<(String, String)> {
    let outline = &d.piece(piece).outline;
    let mut chain: Vec<(usize, &str)> = names
        .iter()
        .map(|e| {
            (
                outline
                    .iter()
                    .position(|s| s.name == *e)
                    .unwrap_or_else(|| panic!("{piece} has {e}")),
                *e,
            )
        })
        .collect();
    chain.sort_by_key(|(i, _)| *i);
    chain
        .into_iter()
        .map(|(_, e)| (piece.to_owned(), e.to_string()))
        .collect()
}

/// Where each gore's middle lies along the waist line, between the back gore against the
/// centre back and the front gore against the centre front: those two where their widths put
/// them, the middle one (with an odd count) on the frame's centre line, the rest evenly
/// between their neighbours' inner waist corners.
fn centres(st: &Style, half: &[f64; 3], frame: f64, waist: &[f64]) -> Vec<f64> {
    let n = st.gores;
    let w = |k: usize| waist[k] * half[1];
    let mut c = vec![0.; n];
    c[0] = w(0) / 2.;
    c[n - 1] = frame - w(n - 1) / 2.;
    if n % 2 == 1 {
        c[(n - 1) / 2] = frame / 2.;
    }
    let pins: Vec<usize> = (0..n).filter(|&k| c[k] > 0.).collect();
    for (i, j) in pins.windows(2).map(|w| (w[0], w[1])) {
        let (a, b) = (c[i] + w(i) / 2., c[j] - w(j) / 2.);
        for k in i + 1..j {
            c[k] = a + (b - a) * (k - i) as f64 / (j - i) as f64;
        }
    }
    c
}

/// Starts every gore bent round the body on one elliptical ring about the centre line, from
/// the centre back round past the side to the centre front. The ring's half width is the
/// torso's at the shoulder joints (as a jacket's shell's wrap is), never wider than the upper
/// arms' inner surfaces beside it, so the gores start under the arms, not in them; its depth
/// is half the body's reach front to back. The ring is deepened, and when deepening alone
/// cannot clear a flat back or a full bust, widened a step at a time: it grows as a larger
/// copy of the body's own shape, starting further behind the back as it deepens, until every
/// point of every gore starts [`CLEARANCE`] clear of the torso's vertices.
fn wrap(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    top: f64,
    bottom: f64,
    rings: &[usize],
) -> Result<(), String> {
    let s = body.scale();
    let v = vertices.unwrap_or_default();
    let lo = bottom - 0.05;
    let hi = top + 0.08;
    // The torso's half width over the corset's height, from its vertices (the arms beside it
    // lie beyond the widest the torso is, within the shoulder joints' reach).
    let torso_half = v
        .iter()
        .filter(|p| p.y >= lo && p.y <= hi && p.z.abs() < 0.12 && p.x.abs() < TORSO_REACH * s)
        .map(|p| p.x.abs())
        .fold(f64::NEG_INFINITY, f64::max);
    let a0 = if torso_half.is_finite() {
        torso_half
    } else {
        0.16 * s
    } + SIDE_CLEARANCE;
    // How far in from the centre line the upper arms' inner surfaces are, over the corset's
    // height: the ring's sides stay inside them.
    let arm_inner = |y: f64| {
        body.arms
            .iter()
            .copied()
            .map(|[shoulder, elbow]| {
                let t = ((shoulder.y - y) / (shoulder.y - elbow.y)).clamp(0., 1.);
                shoulder.lerp(elbow, t).x.abs() - ARM_RADIUS * s - ARM_CLEARANCE * s
            })
            .fold(f64::INFINITY, f64::min)
    };
    let a_max = (0..=((top - lo) / 0.02) as usize)
        .map(|i| arm_inner(lo + 0.02 * i as f64))
        .fold(f64::INFINITY, f64::min)
        .max(a0);
    let [f, k] = body.z_extent(lo, hi).unwrap_or(body.torso_z);
    // The torso's vertices, not the arms' beside it: within the shoulder joints' width.
    let near: Vec<DVec3> = v
        .iter()
        .filter(|p| p.y > lo - 0.08 && p.y < hi + 0.08 && p.x.abs() < TORSO_REACH * s)
        .copied()
        .collect();
    let samples: Vec<(DVec3, Vec<DVec2>)> = d
        .pieces
        .iter()
        .map(|p| (p.origin, samples(&p.outline)))
        .collect();
    // Where the ring starts, behind the back: a clearance, and more as it deepens.
    let back_of = |b: f64| k - CLEARANCE - BACK_SHEAR * b;
    let clear = |a: f64, b: f64| {
        let wr = PanelWrap {
            axis_x_m: 0.,
            radius_m: -b,
            max_angle_degrees: 180.,
            half_width_m: Some(a),
            taper_per_m: None,
        };
        let back = back_of(b);
        samples.iter().all(|(o, pts)| {
            pts.iter().all(|q| {
                let bent = wr.bend(DVec3::new(q.x, -q.y, 0.));
                let world = DVec3::new(bent.x, o.y + bent.y, back + bent.z);
                near.iter()
                    .all(|n| n.distance_squared(world) >= CLEARANCE * CLEARANCE)
            })
        })
    };
    let mut found = None;
    'rings: for j in 0..=((a_max - a0) / 0.005) as usize {
        let a = a0 + 0.005 * j as f64;
        let mut b = (f - k) / 2. + 2. * CLEARANCE;
        while b <= 0.6 {
            if clear(a, b) {
                found = Some((a, b));
                break 'rings;
            }
            b += 0.005;
        }
    }
    let Some((a, b)) = found else {
        return Err(format!(
            "The corset's gores could not be started clear of this avatar's torso inside \
             its arms (the ring would be {:.0} cm wide at most)",
            a_max * 2. * 100.
        ));
    };
    for p in d.pieces.iter_mut() {
        // Neighbouring gores overlap where they lie from the centre back (each is a wedge, and
        // they are cut apart), so they start on two rings a gap apart, alternately: a gore
        // passes outside its neighbours, as the sewn corset's do. The left half starts a
        // further gap out, so the busk edges begin apart rather than in each other.
        let (k, left) = match p.id.split_once('-') {
            Some(("panel", rest)) => (
                rest.split('-')
                    .next()
                    .unwrap_or("1")
                    .parse::<usize>()
                    .unwrap_or(1)
                    - 1,
                p.id.ends_with("-left"),
            ),
            _ => (0, false),
        };
        let g = LAYER_GAP * (rings[k] + usize::from(left)) as f64;
        // Deeper, not wider: the gores overlap at the back and the side, where the ring's
        // surface faces front and back, and the arm beside the top corners leaves no width to
        // spare. The left half starts a ring of its own, so the halves meet apart at the
        // centre front and centre back.
        p.origin.z = back_of(b) - g;
        d.wraps.push((
            p.id.clone(),
            PanelWrap {
                axis_x_m: 0.,
                radius_m: -(b + g),
                max_angle_degrees: 180.,
                half_width_m: Some(a),
                taper_per_m: None,
            },
        ));
    }
    Ok(())
}
