//! Backdrop painting around holes. egui cannot subtract shapes, so the backdrop
//! is painted as the rectangles left after cutting the holes out of the bounds.

/// The parts of `bounds` not covered by any of `holes`, as non-overlapping
/// rectangles. Holes may overlap each other and may stick out of `bounds`.
pub(super) fn subtract(bounds: egui::Rect, holes: &[egui::Rect]) -> Vec<egui::Rect> {
    let holes: Vec<egui::Rect> = holes.iter().map(|h| h.intersect(bounds)).filter(|h| h.width() > 0.0 && h.height() > 0.0).collect();
    // Horizontal bands between consecutive hole edges; inside one band every
    // hole spans it fully or not at all, so the gaps are a 1D problem.
    let mut ys = vec![bounds.min.y, bounds.max.y];
    ys.extend(holes.iter().flat_map(|h| [h.min.y, h.max.y]));
    ys.sort_by(f32::total_cmp);
    ys.dedup();

    let mut out = Vec::new();
    for band in ys.windows(2) {
        let (top, bottom) = (band[0], band[1]);
        let mut spans: Vec<(f32, f32)> = holes.iter().filter(|h| h.min.y <= top && h.max.y >= bottom).map(|h| (h.min.x, h.max.x)).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut x = bounds.min.x;
        for (from, to) in spans {
            if from > x {
                out.push(egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(from, bottom)));
            }
            x = x.max(to);
        }
        if x < bounds.max.x {
            out.push(egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(bounds.max.x, bottom)));
        }
    }
    out
}

/// Fills `bounds` with `color` except where `holes` are.
pub(super) fn paint_around(painter: &egui::Painter, bounds: egui::Rect, holes: &[egui::Rect], color: egui::Color32) {
    for r in subtract(bounds, holes) {
        painter.rect_filled(r, 0.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    }

    /// Shared area, not just touching edges (which `Rect::intersects` counts).
    fn overlaps(a: egui::Rect, b: egui::Rect) -> bool {
        let i = a.intersect(b);
        i.width() > 0.0 && i.height() > 0.0
    }

    fn area(rects: &[egui::Rect]) -> f32 {
        rects.iter().map(|r| r.width() * r.height()).sum()
    }

    #[test]
    fn no_holes_leaves_bounds() {
        let b = rect(0.0, 0.0, 100.0, 50.0);
        assert_eq!(subtract(b, &[]), vec![b]);
    }

    #[test]
    fn hole_covering_bounds_leaves_nothing() {
        let b = rect(0.0, 0.0, 100.0, 50.0);
        assert!(subtract(b, &[rect(-5.0, -5.0, 200.0, 200.0)]).is_empty());
    }

    #[test]
    fn inner_hole_leaves_frame() {
        let b = rect(0.0, 0.0, 100.0, 100.0);
        let h = rect(20.0, 30.0, 60.0, 70.0);
        let out = subtract(b, &[h]);
        assert_eq!(area(&out), 10000.0 - 1600.0);
        assert!(out.iter().all(|r| !overlaps(*r, h)));
    }

    #[test]
    fn overlapping_holes_are_not_double_counted() {
        let b = rect(0.0, 0.0, 100.0, 100.0);
        let holes = [rect(0.0, 0.0, 60.0, 60.0), rect(40.0, 40.0, 100.0, 100.0)];
        let out = subtract(b, &holes);
        assert_eq!(area(&out), 10000.0 - (3600.0 + 3600.0 - 400.0));
        assert!(out.iter().all(|r| holes.iter().all(|h| !overlaps(*r, *h))));
    }

    #[test]
    fn pieces_do_not_overlap() {
        let b = rect(0.0, 0.0, 100.0, 100.0);
        let out = subtract(b, &[rect(10.0, 10.0, 30.0, 90.0), rect(50.0, 20.0, 80.0, 60.0)]);
        for (i, a) in out.iter().enumerate() {
            for c in &out[i + 1..] {
                assert!(!overlaps(*a, *c), "{a:?} overlaps {c:?}");
            }
        }
    }
}
