//! Active Edit-Mode drag & resize gesture stepping for [`DesktopCanvas`].

use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_hit::{
    size_tier_for_dims, CanvasSnapshot, MAX_WIDGET_H_DIP, MAX_WIDGET_W_DIP, MIN_WIDGET_H_DIP,
    MIN_WIDGET_W_DIP,
};

#[derive(Debug, Clone)]
pub(crate) enum ActiveGesture {
    DragWidget {
        id: String,
        grab_dx: f32,
        grab_dy: f32,
        card_w: f32,
        card_h: f32,
        pre_snapshot: CanvasSnapshot,
        moved: bool,
    },
    ResizeWidget {
        id: String,
        origin_x: f32,
        origin_y: f32,
        start_x: f32,
        start_y: f32,
        start_w: f32,
        start_h: f32,
        pre_snapshot: CanvasSnapshot,
        moved: bool,
    },
}

impl DesktopCanvas {
    pub(crate) fn step_active_gesture(
        &mut self,
        mut gesture: ActiveGesture,
        x_dip: f32,
        y_dip: f32,
    ) -> (ActiveGesture, bool) {
        let mut changed = false;
        match &mut gesture {
            ActiveGesture::DragWidget {
                id,
                grab_dx,
                grab_dy,
                card_w,
                card_h,
                pre_snapshot,
                moved,
            } => {
                let raw_x = (x_dip - *grab_dx).round() as i32;
                let raw_y = (y_dip - *grab_dy).round() as i32;
                let sx = if self.snap_enabled {
                    self.snap_coord(raw_x)
                } else {
                    raw_x
                };
                let sy = if self.snap_enabled {
                    self.snap_coord(raw_y)
                } else {
                    raw_y
                };
                let max_x = (self.viewport_w_dip - *card_w - 12.0).max(12.0).round() as i32;
                let max_y = (self.viewport_h_dip - *card_h - 12.0).max(12.0).round() as i32;
                let nx = sx.clamp(12, max_x);
                let ny = sy.clamp(12, max_y);

                if let Some(pos) = self.widgets.iter().position(|w| w.id == *id) {
                    let cur = self.resolve_widget_rect(&self.widgets[pos]);
                    if nx != cur.x.round() as i32 || ny != cur.y.round() as i32 {
                        if !*moved {
                            self.push_undo_raw(pre_snapshot.clone());
                            *moved = true;
                        }
                        self.widgets[pos].x = nx;
                        self.widgets[pos].y = ny;
                        changed = true;
                    }
                }
            }
            ActiveGesture::ResizeWidget {
                id,
                origin_x,
                origin_y,
                start_x,
                start_y,
                start_w,
                start_h,
                pre_snapshot,
                moved,
            } => {
                let raw_w = *start_w + (x_dip - *start_x);
                let raw_h = *start_h + (y_dip - *start_y);
                let sw = if self.snap_enabled {
                    self.snap_coord(raw_w.round() as i32) as f32
                } else {
                    raw_w
                };
                let sh = if self.snap_enabled {
                    self.snap_coord(raw_h.round() as i32) as f32
                } else {
                    raw_h
                };
                let max_w = MAX_WIDGET_W_DIP
                    .min(self.viewport_w_dip - *origin_x - 12.0)
                    .max(MIN_WIDGET_W_DIP);
                let max_h = MAX_WIDGET_H_DIP
                    .min(self.viewport_h_dip - *origin_y - 12.0)
                    .max(MIN_WIDGET_H_DIP);
                let nw = sw.clamp(MIN_WIDGET_W_DIP, max_w);
                let nh = sh.clamp(MIN_WIDGET_H_DIP, max_h);

                if let Some(pos) = self.widgets.iter().position(|w| w.id == *id) {
                    let (cw, ch) = self.widget_size_dip(&self.widgets[pos]);
                    if (nw - cw).abs() >= 0.5 || (nh - ch).abs() >= 0.5 {
                        if !*moved {
                            self.push_undo_raw(pre_snapshot.clone());
                            *moved = true;
                        }
                        self.widgets[pos].x = origin_x.round() as i32;
                        self.widgets[pos].y = origin_y.round() as i32;
                        self.widgets[pos].size = size_tier_for_dims(nw, nh).into();
                        self.custom_sizes.insert(id.clone(), (nw, nh));
                        changed = true;
                    }
                }
            }
        }
        (gesture, changed)
    }
}
