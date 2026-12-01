//! Signed-distance helpers used to rasterise the built-in symbols.

pub type P = (f32, f32);

pub fn len(a: P, b: P) -> f32 {
  ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

pub fn seg(p: P, a: P, b: P) -> f32 {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let l2 = dx * dx + dy * dy;
  let t = if l2 == 0.0 {
    0.0
  } else {
    (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
  };
  len(p, (a.0 + t * dx, a.1 + t * dy))
}

pub fn poly(p: P, pts: &[P]) -> f32 {
  let mut d = f32::MAX;
  let mut inside = false;
  let mut j = pts.len() - 1;
  for i in 0..pts.len() {
    d = d.min(seg(p, pts[i], pts[j]));
    let (pi, pj) = (pts[i], pts[j]);
    if (pi.1 > p.1) != (pj.1 > p.1) && p.0 < (pj.0 - pi.0) * (p.1 - pi.1) / (pj.1 - pi.1) + pi.0 {
      inside = !inside;
    }
    j = i;
  }
  if inside { -d } else { d }
}

pub fn tri_left(p: P, tip: f32, base: f32) -> bool {
  poly(p, &[(tip + 0.07, 0.5), (base - 0.045, 0.29), (base - 0.045, 0.71)]) - 0.045 <= 0.0
}

pub fn circle(p: P, c: P, r: f32) -> f32 {
  len(p, c) - r
}

pub fn line(p: P, a: P, b: P, w: f32) -> f32 {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
  len(p, (a.0 + t * dx, a.1 + t * dy)) - w / 2.0
}

pub fn rrect(p: P, c: P, h: P, r: f32) -> f32 {
  let (qx, qy) = ((p.0 - c.0).abs() - (h.0 - r), (p.1 - c.1).abs() - (h.1 - r));
  (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

pub fn ring(p: P, c: P, r: f32, w: f32) -> f32 {
  (len(p, c) - r).abs() - w / 2.0
}

pub fn arc(p: P, c: P, r: f32, w: f32, half: f32) -> f32 {
  let ang = (p.0 - c.0).atan2(-(p.1 - c.1));
  let a = ang.clamp(-half, half);
  let q = (c.0 + r * a.sin(), c.1 - r * a.cos());
  len(p, q) - w / 2.0
}
