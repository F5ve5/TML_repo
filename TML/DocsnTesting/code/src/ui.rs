use crate::{
    biner, misc,
    ui_postproc::{self, UPOpcode, UiPayload},
};

use std::{collections::BTreeMap, ops::Sub, sync::mpsc};

use eframe::egui::{self, StrokeKind, pos2};
use egui_plot::{self, BarChart};

use std::ops::RangeInclusive;

use eframe::egui::{Color32, Pos2, Response, Shape, Ui};

use biner::EventFinal;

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

struct dw_status {
    currently_displaying: Vec<EventFinal>,
    scroll_delta: f32,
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
    optional_payload_buffer: Vec<Option<UiPayload>>,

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

    dw_status: dw_status,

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
            optional_payload_buffer: vec![None; 255],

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

            dw_status: dw_status {
                currently_displaying: Vec::new(),
                scroll_delta: 0f32,
            },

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
            println!("snapshot time received!");
            self.snapshot_time = misc::round_filetime_to_nearest_second(&sst);
            self.green_flag = true;
        }

        if let (Some(UiPayload::events_at_time(uat)), Some(UiPayload::events_at_time(needs))) = (
            self.current_payloads[8].take(),
            self.optional_payload_buffer[8].as_ref(),
        ) {
            if uat.0 == needs.0 {
                println!("yabadooble len: {}", uat.1.len());
                self.optional_payload_buffer[8] = Some(UiPayload::events_at_time(uat));
            }
        }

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

            if bar_res.clicked() {
                let spot_filetime = ((i * 10_000_000) as u64 + self.snapshot_time);

                self.current_requests.push(UPOpcode {
                    xI: 8,
                    xII: spot_filetime,
                    xIII: 0,
                });

                self.optional_payload_buffer[8] =
                    Some(UiPayload::events_at_time((spot_filetime, Vec::new())));
            }
        }

        //

        let display_rect = egui::Rect::from_min_max(
            pos2(
                self.ui_preset.window_offset_size,
                self.ui_preset.window_offset_size,
            ),
            pos2(
                c_x / 2f32 - self.ui_preset.window_offset_size,
                c_y / 2f32 - self.ui_preset.window_offset_size,
            ),
        );
        let display_res = ctx.allocate_rect(display_rect, egui::Sense::hover());

        if display_res.hovered() {
            let sd = ctx.input(|i| i.smooth_scroll_delta.y);
            if sd != 0f32 {
                self.dw_status.scroll_delta += sd * 0.001;
                self.dw_status.scroll_delta = self.dw_status.scroll_delta.max(0f32);
            }
        }

        ctx.painter().rect_stroke(
            display_rect,
            0.0,
            egui::Stroke::new(
                self.ui_preset.window_outline_size,
                egui::Color32::LIGHT_BLUE,
            ),
            StrokeKind::Outside,
        );

        if let Some(UiPayload::events_at_time(eat)) = self.optional_payload_buffer[8].as_ref() {
            if !eat.1.is_empty() {
                if let UiPayload::events_at_time(eat0) =
                    self.optional_payload_buffer[8].take().unwrap()
                {
                    self.dw_status.currently_displaying = eat0.1;
                }
            }
        }
        let sd = self.dw_status.scroll_delta;

        let sd_u = sd as usize;
        let entry_height: f32 = display_rect.height() / 10f32;
        let clip_painter = ctx.painter().with_clip_rect(display_rect);

        let dr_l = display_rect.left();
        let dr_r = display_rect.right();
        let dr_b = display_rect.bottom();
        let dr_t = display_rect.top();

        for e in self.dw_status.currently_displaying
            [sd_u..(sd_u + 11).min(self.dw_status.currently_displaying.len())]
            .iter()
            .enumerate()
        {
            let x0 = display_rect.left();

            let x1 = display_rect.right();

            let y0 = display_rect.top() - sd.fract() + entry_height * e.0 as f32;

            let y1 = y0 + entry_height;

            let info_rect = egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));

            clip_painter.text(
                info_rect.left_top(),
                egui::Align2::LEFT_TOP,
                "chrome.exe",
                egui::FontId::proportional(12.0),
                egui::Color32::WHITE,
            );
        }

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
