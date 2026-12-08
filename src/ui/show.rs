use super::action::{self, AreaAction};
use super::active::ActiveArea;
use super::area::draw_area;
use super::corner_drag::{cancel_on_escape, handle_corner_drags};
use super::dividers::{GAP, interact_dividers, paint_dividers};
use super::hint::TilingHint;
use super::header::{HeaderInfo, header_height};
use super::host::AreaHost;
use super::pixels::to_pixels;
use super::shortcuts;
use crate::{NodeId, UnitRect, Workspace};

/// Draws the whole workspace into the space `ui` has left: the maximized area
/// alone, or every area with draggable dividers between them. `active` is
/// updated from the pointer and tells each editor whether it is the active one.
/// Returns what the status bar should tell the user about tiling.
pub fn show_workspace(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    active: &mut ActiveArea,
    host: &mut dyn AreaHost,
) -> TilingHint {
    cancel_on_escape(ui);
    let bounds = ui.available_rect_before_wrap();
    active.update(workspace, bounds, ui.input(|i| i.pointer.hover_pos()), ui.input(|i| i.pointer.any_down() && !i.pointer.any_pressed()));
    let maximized = workspace.maximized().is_some();
    let mut actions = Vec::new();
    let mut drawn = Vec::new();

    // Areas whose editor draws its own background: their bodies are left out of
    // the backdrop so what the editor drew behind egui shows through.
    let areas: Vec<_> = workspace
        .visible_areas(UnitRect::UNIT)
        .into_iter()
        .filter_map(|(id, unit)| {
            let kind = workspace.tree.area(id)?.kind.clone();
            let rect = to_pixels(unit, bounds).shrink(GAP / 2.0);
            let transparent = host.body_is_transparent(&kind);
            Some((id, rect, kind, transparent))
        })
        .collect();
    let holes: Vec<_> = areas.iter().filter(|a| a.3).map(|a| body_rect(ui, a.1)).collect();
    super::backdrop::paint_around(ui.painter(), bounds, &holes, super::rounding::backdrop(ui));
    let mut hint = if maximized { TilingHint::Maximized } else { TilingHint::None };
    let mut dividers = Default::default();
    if !maximized {
        dividers = interact_dividers(ui, &mut workspace.tree, bounds);
        if dividers.engaged {
            hint = TilingHint::Divider;
        }
    }
    for (id, rect, kind, transparent) in areas {
        let info = header_info(workspace, id, &kind);
        draw_area(ui, rect, id, &kind, &info, active.is(id), transparent, host, &mut actions);
        drawn.push((id, rect));
    }
    active.set_held(active.get().is_some_and(|a| host.holds_focus(a)));
    if !maximized {
        paint_dividers(ui, &workspace.tree, bounds, &dividers);
        if let Some(h) = handle_corner_drags(ui, workspace, bounds, &drawn, &mut actions) {
            hint = h;
        }
    }
    shortcuts::collect(ui, active, &mut actions);

    for a in actions {
        if let AreaAction::PopOut { area } = &a {
            if let Some(found) = workspace.tree.area(*area) {
                let size = drawn.iter().find(|(id, _)| id == area).map_or(egui::vec2(900.0, 600.0), |(_, r)| r.size());
                host.request_pop_out(&found.kind, found.view, size);
            }
            continue;
        }
        // An earlier action this frame may have made this one stale (its area
        // is gone); the tree refuses it unchanged, so it is simply dropped.
        if let Ok(Some(focus)) = action::apply(workspace, a) {
            // The tree was rebuilt, so ids held by actions still waiting (and by
            // the maximized marker) may now name other areas: drop them.
            active.set(focus);
            workspace.maximized = None;
            break;
        }
    }
    hint
}

/// The part of an area's rect below its header.
fn body_rect(ui: &egui::Ui, rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.min.y + header_height(ui)), rect.max)
}

fn header_info(ws: &Workspace, area: NodeId, kind: &crate::EditorKind) -> HeaderInfo {
    let tree = &ws.tree;
    HeaderInfo {
        area,
        view: tree.area(area).expect("drawn nodes are areas").view,
        same_kind_count: tree.areas().iter().filter(|&&a| tree.area(a).is_some_and(|x| &x.kind == kind)).count(),
        maximized: ws.maximized() == Some(area),
    }
}
