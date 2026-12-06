use crate::{
    misc,
    ui_postproc::{self, UPOpcode, UiPayload},
};

use std::{collections::BTreeMap, ops::Sub, sync::mpsc};

use eframe::egui::{self, StrokeKind, pos2};
use egui_plot::{self, BarChart};

use std::ops::RangeInclusive;

use eframe::egui::{Color32, Pos2, Response, Shape, Ui};

#[derive(Default)]
struct bw_status {
    x_offset: f32,
    y_offset: f32,
    x_zoom: f32,
    y_zoom: f32,

    being_adjusted: bool,
    ba_display_reserve: Vec<i32>,
    xo_d: f32,
    yo_d: f32,
}

struct ui_preset {
    window_outline_size: f32,
    window_offset_size: f32,
}

struct AppState {
    green_flag: bool,
    lime_flag: bool,

    request_tx: mpsc::Sender<UPOpcode>,
    payload_rx: mpsc::Receiver<UiPayload>,
    current_requests: Vec<UPOpcode>,
    current_payloads: Vec<Option<UiPayload>>,

    snapshot_time: u64,
    initial_event_amount: i32,
    shown_length_map: BTreeMap<u64, i32>,
    graph_start_time: u64,

    nano_tokens: u32,
    frame_delay_micros: std::time::Duration,
    frame_counter: u16,
    fc_delta_map_c_request: u16,

    biggest_bar: i32,
    bars: Vec<i32>,
    bw_status: bw_status,

    ui_preset: ui_preset,
}

impl AppState {
    fn new(
        _cc: &eframe::CreationContext<'_>,
        request_tx: mpsc::Sender<UPOpcode>,
        payload_rx: mpsc::Receiver<UiPayload>,
    ) -> Self {
        let zeroed_vec = vec![0i32; 1];

        Self {
            green_flag: false,
            lime_flag: false,

            request_tx: request_tx,
            payload_rx: payload_rx,
            current_requests: Vec::new(),
            current_payloads: vec![None; 255],

            snapshot_time: 0,
            initial_event_amount: 0,
            shown_length_map: BTreeMap::new(),
            graph_start_time: 0,

            nano_tokens: 10_000,
            frame_delay_micros: std::time::Duration::from_micros(16666),
            frame_counter: 10_000,
            fc_delta_map_c_request: 200,

            biggest_bar: i32::MAX,
            bars: zeroed_vec,
            bw_status: bw_status::default(),

            ui_preset: ui_preset {
                window_outline_size: 2.0,
                window_offset_size: 19.3,
            },
        }
    }
}

impl AppState {
    pub fn payloads(&mut self) {
        if self.green_flag && self.lime_flag {
            //REQUEST SCHEDULING
            if self.frame_counter % self.fc_delta_map_c_request == 0 {
                self.current_requests.push(ui_postproc::UPOpcode {
                    xI: 6,
                    xII: 0,
                    xIII: 0,
                });
            }

            //REQUEST SENDING
            if self.current_requests.len() > 0 {
                for r in self.current_requests.drain(..) {
                    self.request_tx.send(r).expect("Request TX failed");
                }
            }
        }

        //PAYLOAD RECEIVING
        //Each type of payload has a u8 tag which designates it to a slot in the current_payloads vector
        //This is to make it so that each process currently waiting for a payload can just look in the right slot
        //rather than having to look through a collection of payloads in order to find what they need
        while let Ok(p) = self.payload_rx.try_recv() {
            let index = p.tag();
            self.current_payloads[index as usize] = Some(p);
        }

        //PAYLOAD HANDLING
        //Said looking and processing of the payload is done below
        if let Some(UiPayload::iea(iea)) = self.current_payloads[1].take() {
            self.initial_event_amount = iea;
        }
        if let Some(UiPayload::sst(sst)) = self.current_payloads[7].take() {
            self.snapshot_time = misc::round_filetime_to_nearest_second(&sst);
            self.green_flag = true;
        }

        if let Some(UiPayload::length_map(mut lm)) = self.current_payloads[4].take() {}

        if let Some(UiPayload::length_map_c(lmc)) = self.current_payloads[6].take() {
            for (time, delta) in lmc {
                let ft_diff = time.saturating_sub(self.snapshot_time) as usize;

                if ft_diff == 0 {
                    self.bars[0] = delta;
                } else {
                    let s_diff = ft_diff / 10_000_000;

                    if self.bars.len() <= s_diff {
                        let bars_growth = s_diff - self.bars.len() + 1;

                        let last_entry = *self.bars.last().unwrap();

                        self.bars.extend(vec![last_entry; bars_growth]);
                    }

                    self.bars[s_diff] = delta;

                    if self.biggest_bar < delta || self.biggest_bar == i32::MAX {
                        self.biggest_bar = delta;
                    }
                }
            }

            self.lime_flag = true;
        }
    }
}

impl eframe::App for AppState {
    fn ui(&mut self, ctx: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let start_instant = std::time::Instant::now();

        if self.frame_counter > 10000 {
            self.frame_counter = 1;
        } else {
            self.frame_counter += 1;
        }

        let nt = self.nano_tokens;
        //////

        self.payloads();

        ////

        let current_window_size = ctx.available_size();
        let c_x = current_window_size.x;
        let c_y = current_window_size.y;

        ///
        let bw_rect = egui::Rect::from_min_max(
            egui::pos2(
                self.ui_preset.window_offset_size,
                c_y / 2f32 + self.ui_preset.window_offset_size,
            ),
            egui::pos2(
                c_x - self.ui_preset.window_offset_size,
                c_y - self.ui_preset.window_offset_size,
            ),
        );
        let bw_res = ctx.allocate_rect(bw_rect, egui::Sense::click_and_drag());

        if bw_res.dragged() {
            self.bw_status.being_adjusted = true;
            self.bw_status.xo_d = bw_res.drag_delta().x;
            self.bw_status.yo_d = bw_res.drag_delta().y;
        }
        if bw_res.drag_stopped() {
            self.bw_status.being_adjusted = false;
            self.bw_status.x_offset += self.bw_status.xo_d;
            self.bw_status.y_offset += self.bw_status.yo_d;
            self.bw_status.xo_d = 0f32;
            self.bw_status.yo_d = 0f32;
        }

        ctx.painter().rect_stroke(
            bw_rect,
            0.0,
            egui::Stroke::new(
                self.ui_preset.window_outline_size,
                egui::Color32::LIGHT_BLUE,
            ),
            egui::StrokeKind::Outside,
        );

        let bar_width = bw_rect.width() / self.bars.len() as f32;
        for (i, value) in self.bars.iter().enumerate() {
            let ratio = *value as f32 / self.biggest_bar as f32;

            let bar_height = bw_rect.height() * ratio * 0.5;

            let x0 = bw_rect.left() + i as f32 * bar_width;

            let x1 = x0 + bar_width;

            let y1 = bw_rect.bottom();

            let y0 = y1 - bar_height;

            let bar_rect = egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
            let bar_res = ctx.allocate_rect(bar_rect, egui::Sense::click());

            if bar_res.hovered() {
                ctx.painter()
                    .rect_filled(bar_rect, 0, egui::Color32::LIGHT_BLUE);
            } else {
                ctx.painter().rect_filled(bar_rect, 0, egui::Color32::BLUE);
            }
            if bar_res.is_pointer_button_down_on() {
                ctx.painter().rect_filled(bar_rect, 0, egui::Color32::WHITE);
            }

            if bar_res.clicked() {}
        }

        //

        let ts_rect = egui::Rect::from_min_max(
            pos2(
                self.ui_preset.window_offset_size,
                self.ui_preset.window_offset_size,
            ),
            pos2(
                c_x / 2f32 - self.ui_preset.window_offset_size,
                c_y / 2f32 - self.ui_preset.window_offset_size,
            ),
        );
        ctx.painter().rect_stroke(
            ts_rect,
            0.0,
            egui::Stroke::new(
                self.ui_preset.window_outline_size,
                egui::Color32::LIGHT_BLUE,
            ),
            StrokeKind::Outside,
        );

        //////
        let end_elapsed = start_instant.elapsed();

        if end_elapsed >= self.frame_delay_micros {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(self.frame_delay_micros - end_elapsed);
        }
    }
}
pub fn start_egui(request_tx: mpsc::Sender<UPOpcode>, payload_rx: mpsc::Receiver<UiPayload>) {
    let options = eframe::NativeOptions::default();

    eframe::run_native(
        "ProcessGaze",
        options,
        Box::new(move |_cc| Ok(Box::new(AppState::new(_cc, request_tx, payload_rx)))),
    )
    .unwrap();
}
