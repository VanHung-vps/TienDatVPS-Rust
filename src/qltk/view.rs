use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Rect, RichText, Stroke, Ui};
use knight_client::managed::{TacVuDangChay, NhanVat, LoiKetNoi, CauHinhFarm, TrangThaiPhien, AUTO_CREATE_CHARACTER, TRADE_ENABLED};
use knight_client::{boss, market};
use std::collections::BTreeSet;
use std::time::Instant;

use super::{rgb, HopThoaiQLTK, QuanLyAcc, TrangThaiProxy};
use crate::model::LuaChonProxy;
use crate::{panels, process};

#[path = "dialogs.rs"]
mod dialogs;

const MAT: Color32 = rgb(213, 225, 237);
pub(crate) const PANEL: Color32 = rgb(225, 235, 245);
const BAND: Color32 = rgb(211, 226, 241);
pub(crate) const EDGE: Color32 = rgb(158, 177, 199);
pub(crate) const TEXT: Color32 = rgb(20, 43, 68);
const MUTED: Color32 = rgb(54, 84, 115);
const ACCENT: Color32 = rgb(36, 75, 115);
pub(crate) const GOLD: Color32 = rgb(220, 175, 59);
pub(crate) const GOLD_EDGE: Color32 = rgb(188, 145, 39);
pub(crate) const CONTROL: Color32 = rgb(246, 250, 255);
pub(crate) const STEP: Color32 = rgb(164, 194, 244);
const SPLIT_MIN_WIDTH: f32 = 790.0;
const PANE_GAP: f32 = 10.0;
const ACCOUNT_ROW_HEIGHT: f32 = 30.0;
const BOLD: &str = "Manager bold";

pub(super) struct KeoChonAcc {
    start: usize,
    end: Option<usize>,
    base: BTreeSet<u64>,
}

pub(crate) fn strong(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(egui::FontId::new(size, egui::FontFamily::Name(BOLD.into())))
}

pub(super) fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = MAT;
    visuals.window_fill = PANEL;
    visuals.selection.bg_fill = rgb(205, 225, 248);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.extreme_bg_color = CONTROL;
    visuals.widgets.noninteractive.fg_stroke.color = TEXT;
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, CONTROL),
        (&mut visuals.widgets.hovered, rgb(233, 244, 255)),
        (&mut visuals.widgets.active, rgb(214, 232, 251)),
        (&mut visuals.widgets.open, CONTROL),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, EDGE);
        widget.fg_stroke.color = TEXT;
        widget.corner_radius = 4.into();
        widget.expansion = 0.0;
    }
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 3.0);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
        style.spacing.interact_size.y = 22.0;
        style.spacing.icon_width = 14.0;
        style.spacing.icon_width_inner = 9.0;
        style.spacing.icon_spacing = 5.0;
        for (kind, size) in [
            (egui::TextStyle::Body, 12.5),
            (egui::TextStyle::Button, 12.0),
            (egui::TextStyle::Small, 11.0),
        ] {
            style.text_styles.get_mut(&kind).unwrap().size = size;
        }
    });
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(font) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        fonts
            .font_data
            .insert("Segoe UI".into(), egui::FontData::from_owned(font).into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "Segoe UI".into());
    }
    let mut bold = fonts.families[&egui::FontFamily::Proportional].clone();
    if let Ok(font) = std::fs::read("C:/Windows/Fonts/segoeuib.ttf") {
        fonts
            .font_data
            .insert(BOLD.into(), egui::FontData::from_owned(font).into());
        bold.insert(0, BOLD.into());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(fonts);
}

fn region(ui: &mut Ui, fill: Color32, margin: i8, draw: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(8)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            draw(ui);
        });
}

fn band(
    ui: &mut Ui,
    height: f32,
    inset: f32,
    fill: Color32,
    corners: CornerRadius,
    draw: impl FnOnce(&mut Ui),
) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, corners, fill);
    let edge = if corners.sw == 0 {
        rect.bottom() - 0.5
    } else {
        rect.top() + 0.5
    };
    ui.painter()
        .hline(rect.x_range(), edge, Stroke::new(1.0_f32, EDGE));
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(inset, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.shrink_clip_rect(rect);
    draw(&mut row);
}

fn top_corners() -> CornerRadius {
    CornerRadius {
        nw: 7,
        ne: 7,
        sw: 0,
        se: 0,
    }
}

fn bottom_corners() -> CornerRadius {
    CornerRadius {
        nw: 0,
        ne: 0,
        sw: 7,
        se: 7,
    }
}

fn band_labels(ui: &mut Ui, leading: impl Into<egui::WidgetText>, trailing: &str) {
    ui.add(egui::Label::new(leading).truncate());
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add(egui::Label::new(RichText::new(trailing).size(11.0).color(MUTED)).truncate());
    });
}

fn tool_modes(ui: &mut Ui, selected: &mut usize) {
    band(ui, 40.0, 7.0, rgb(211, 224, 237), top_corners(), |ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
        for (i, label) in panels::MODES.into_iter().enumerate() {
            let active = i == *selected;
            let text = strong(label, 13.0).color(if active { rgb(36, 28, 10) } else { TEXT });
            let button = egui::Button::new(text)
                .fill(if active { GOLD } else { rgb(218, 221, 223) })
                .stroke(Stroke::new(
                    1.0_f32,
                    if active {
                        GOLD_EDGE
                    } else {
                        rgb(182, 192, 203)
                    },
                ))
                .corner_radius(5);
            if ui.add_sized([width, 29.0], button).clicked() {
                *selected = i;
            }
        }
    });
}

fn nav(ui: &mut Ui, labels: &[&str], selected: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 5.0;
        for (i, label) in labels.iter().enumerate() {
            let active = i == *selected;
            let title = strong(*label, 12.0).color(ACCENT);
            if ui.selectable_label(active, title).clicked() {
                *selected = i;
            }
        }
    });
}

fn farm_tabs(ui: &mut Ui, selected: &mut usize, inner: bool) {
    let (labels, height, fill): (&[&str], f32, Color32) = if inner {
        (&panels::INNER, 29.0, rgb(220, 231, 241))
    } else {
        (&panels::FARM_TABS, 31.0, rgb(219, 231, 242))
    };
    let tabs: Vec<_> = labels.iter().enumerate().map(|(i, &label)| {
        let title = if i == *selected || !inner {
            strong(label, if inner { 12.0 } else { 11.0 })
        } else {
            RichText::new(label).size(12.0)
        };
        egui::WidgetText::from(title.color(ACCENT)).into_galley(
            ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button,
        )
    }).collect();
    let needed = tabs.iter().map(|galley| galley.size().x.ceil() + 4.0).sum::<f32>()
        + 3.0 * (tabs.len() - 1) as f32 + 14.0;
    let per_row = if needed > ui.available_width() { tabs.len().div_ceil(2) } else { tabs.len() };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (row, tabs) in tabs.chunks(per_row).enumerate() {
            band(ui, height, 7.0, fill, CornerRadius::ZERO, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let width = ui.available_width() - 3.0 * (tabs.len() - 1) as f32;
                let text_total: f32 = tabs.iter().map(|galley| galley.size().x.ceil()).sum();
                let padding = ((width - text_total) / (2.0 * tabs.len() as f32))
                    .clamp(2.0, ui.spacing().button_padding.x);
                ui.spacing_mut().button_padding.x = padding;
                let extra = ((width - text_total) / tabs.len() as f32 - 2.0 * padding).max(0.0);
                for (column, galley) in tabs.iter().enumerate() {
                    let i = row * per_row + column;
                    let active = i == *selected;
                    let min_width = galley.size().x.ceil() + 2.0 * padding;
                    let button = egui::Button::new(galley.clone())
                        .frame(!inner && active)
                        .fill(if !inner && active { rgb(208, 225, 242) } else { Color32::TRANSPARENT })
                        .stroke(if !inner && active { Stroke::new(1.0_f32, EDGE) } else { Stroke::NONE });
                    let size = if inner {
                        [min_width + extra.min((70.0 - min_width).max(0.0)), height]
                    } else {
                        [min_width + extra, 23.0]
                    };
                    let response = ui.add_sized(size, button);
                    if inner && active {
                        ui.painter().hline(
                            response.rect.x_range(),
                            response.rect.bottom() - 1.0,
                            Stroke::new(2.0_f32, rgb(80, 135, 188)),
                        );
                    }
                    if response.clicked() {
                        *selected = i;
                    }
                }
            });
        }
    });
}

fn account_cell(ui: &mut Ui, width: f32, center: bool, draw: impl FnOnce(&mut Ui)) {
    let (cell, _) = ui.allocate_exact_size(
        egui::vec2(width, ui.available_height()),
        egui::Sense::hover(),
    );
    let mut layout = Layout::left_to_right(Align::Center);
    if center {
        layout = layout.with_main_align(Align::Center);
    }
    let mut cell_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(cell.shrink2(egui::vec2(4.0, 0.0)))
            .layout(layout),
    );
    cell_ui.shrink_clip_rect(cell);
    draw(&mut cell_ui);
}

fn configured_tasks(profile: &CauHinhFarm) -> impl Iterator<Item = &'static str> {
    let market_name = match market::NoiBan::from_profile(profile) {
        market::NoiBan::Equipment => "Khu mua bán",
        market::NoiBan::Materials => "Chợ nguyên liệu",
    };
    let farm_name = if profile.farms_as_disciple() { "Up đệ" } else { "Farm" };
    [
        (profile.enabled(boss::HUNT_ENABLED), "Săn boss"),
        (profile.enabled(TRADE_ENABLED), "Đi buôn"),
        (profile.enabled(market::ENABLED), market_name),
        (profile.enabled("vip_Chiến Trường"), "Chiến trường"),
        (profile.enabled("dungeon"), "Phó bản"),
        (profile.enabled("enhance"), "Cường hóa"),
        (profile.enabled("lottery"), "Mở ly"),
        (profile.enabled("pro_Nhiệm vụ bang"), "Nhiệm vụ bang"),
        (profile.attack, farm_name),
        (profile.enabled(AUTO_CREATE_CHARACTER), "Chính tuyến"),
        (profile.enabled("daily_enabled"), "Điểm danh"),
    ]
    .into_iter()
    .filter_map(|(enabled, name)| enabled.then_some(name))
}

fn running_task_label(profile: &CauHinhFarm, activity: Option<TacVuDangChay>) -> Option<&'static str> {
    match activity {
        Some(TacVuDangChay::Farm) => Some("Farm"),
        Some(TacVuDangChay::DiscipleFarm) => Some("Up đệ"),
        Some(TacVuDangChay::BossHunt) => Some("Săn boss"),
        Some(TacVuDangChay::Battlefield) => Some("Chiến trường"),
        None => match configured_tasks(profile).find(|&task| task != "Săn boss") {
            Some("Khu mua bán" | "Chợ nguyên liệu") => Some("Bán đồ"),
            Some("Nhiệm vụ bang") => Some("NV bang"),
            task => task,
        },
    }
}

impl QuanLyAcc {
    pub(super) fn draw(&mut self, ctx: &egui::Context) {
        let compact = ctx.content_rect().width() < SPLIT_MIN_WIDTH;
        let header_height = (104.0 + (ctx.content_rect().height() - 590.0) * 0.13)
            .clamp(96.0, 129.0)
            .round();
        if compact {
            egui::TopBottomPanel::top("compact-navigation")
                .frame(Frame::new().fill(BAND).inner_margin(5))
                .show(ctx, |ui| {
                    if self.dialog.is_some() {
                        ui.disable();
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.compact_tools, false, "Tài khoản");
                        ui.selectable_value(&mut self.compact_tools, true, "Công cụ");
                    });
                });
        }
        let mode = panels::MODES[self.mode];
        let page = match self.mode {
            0 => panels::FARM_TABS[self.page],
            1 => panels::VIP[self.page],
            _ => panels::PRO[self.page],
        };
        let breadcrumb = if self.mode == 0 && self.page == 0 {
            format!("{mode} · {page} · {}", panels::INNER[self.inner])
        } else {
            format!("{mode} · {page}")
        };
        let notice = self.selected.first()
            .filter(|_| self.selected.len() == 1)
            .and_then(|id| self.runtime.sessions.get(id))
            .filter(|session| !session.stopping())
            .and_then(|session| session.latest.as_ref())
            .filter(|report| {
                (report.phase == TrangThaiPhien::NeedsAttention || report.captcha_pending || report.battlefield_verification_pending)
                    && !report.detail.is_empty()
            })
            .map_or(self.notice.as_str(), |report| report.detail.as_str());
        egui::TopBottomPanel::bottom("notice")
            .frame(
                Frame::new()
                    .fill(rgb(208, 222, 236))
                    .stroke(Stroke::new(1.0_f32, EDGE))
                    .inner_margin(egui::Margin::symmetric(9, 3)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    band_labels(
                        ui,
                        RichText::new(notice).size(11.0).color(MUTED),
                        &breadcrumb,
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(MAT).inner_margin(10))
            .show(ctx, |ui| {
                if self.dialog.is_some() {
                    ui.disable();
                }
                if compact {
                    if self.compact_tools {
                        self.tools(ui, None);
                    } else {
                        self.account_pane(ui, 77.0);
                    }
                } else {
                    self.split_panes(ui, header_height);
                }
            });
        self.show_dialog(ctx);
    }

    fn split_panes(&mut self, ui: &mut Ui, header_height: f32) {
        let area = ui.available_rect_before_wrap();
        let width = area.width() - PANE_GAP;
        let min = 304.0;
        let max = (width - 444.0).min(476.0);
        let id = ui.make_persistent_id("pane divider");
        let share = ui
            .ctx()
            .data(|data| data.get_temp::<f32>(id))
            .unwrap_or(0.342);
        let divider_rect = |tools_width: f32| {
            let right = area.max.x - tools_width;
            Rect::from_min_max(
                egui::pos2(right - PANE_GAP, area.min.y),
                egui::pos2(right, area.max.y),
            )
        };
        let mut divider = divider_rect((width * share).clamp(min, max).round());
        let resize = ui
            .interact(divider, id, egui::Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if resize.dragged() {
            if let Some(pointer) = resize.interact_pointer_pos() {
                let tools_width = (area.max.x - pointer.x - PANE_GAP / 2.0)
                    .clamp(min, max)
                    .round();
                divider = divider_rect(tools_width);
                ui.ctx()
                    .data_mut(|data| data.insert_temp(id, tools_width / width));
            }
        }
        if resize.hovered() || resize.dragged() {
            ui.painter().vline(
                divider.center().x,
                divider.y_range(),
                Stroke::new(1.0_f32, EDGE),
            );
        }
        let mut accounts = ui.new_child(egui::UiBuilder::new().id_salt("account pane").max_rect(
            Rect::from_min_max(area.min, egui::pos2(divider.min.x, area.max.y)),
        ));
        let mut tools = ui.new_child(egui::UiBuilder::new().id_salt("tool pane").max_rect(
            Rect::from_min_max(egui::pos2(divider.max.x, area.min.y), area.max),
        ));
        self.account_pane(&mut accounts, header_height);
        self.tools(&mut tools, Some(header_height));
    }

    fn account_pane(&mut self, ui: &mut Ui, header_height: f32) {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.toolbar(ui, header_height);
        ui.add_space(PANE_GAP);
        self.accounts(ui);
    }

    fn tools(&mut self, ui: &mut Ui, header_height: Option<f32>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.summary(ui, header_height);
        ui.add_space(PANE_GAP);
        self.settings_panel(ui);
    }

    fn toolbar(&mut self, ui: &mut Ui, header_height: f32) {
        let palette = [
            (rgb(208, 190, 240), rgb(178, 154, 223), rgb(65, 41, 100)),
            (rgb(229, 235, 242), rgb(180, 196, 212), rgb(36, 59, 84)),
            (rgb(154, 219, 208), rgb(115, 188, 175), rgb(22, 73, 64)),
            (rgb(203, 213, 245), rgb(169, 185, 221), rgb(41, 61, 112)),
            (rgb(200, 226, 242), rgb(162, 197, 222), rgb(35, 77, 107)),
            (rgb(214, 228, 236), rgb(179, 201, 214), rgb(41, 77, 98)),
            (rgb(244, 204, 159), rgb(217, 172, 125), rgb(99, 58, 28)),
            (rgb(237, 195, 207), rgb(212, 162, 179), rgb(108, 43, 67)),
        ];
        let labels = [
            "Thêm Acc",
            "Sửa",
            "Chạy",
            "Cài đặt",
            "Thêm Proxy",
            "Xếp",
            "Dừng",
            "Xóa",
        ];
        let mut clicked = None;
        region(ui, rgb(221, 232, 242), 8, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(7.0, 0.0);
            let available_width = ui.available_width();
            let button_width = ((available_width - 21.0) / 4.0).min(112.0);
            let button_height = ((header_height - 24.0) / 2.0).min(37.0);
            let inset = ((available_width - 4.0 * button_width - 21.0) / 2.0).max(0.0);
            let vertical_inset = (header_height - 24.0 - 2.0 * button_height) / 2.0;
            ui.add_space(vertical_inset);
            for row in 0..2 {
                if row > 0 {
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    ui.add_space(inset);
                    for column in 0..4 {
                        let i = row * 4 + column;
                        let (face, border, text) = palette[i];
                        let button = egui::Button::new(strong(labels[i], 13.0).color(text))
                            .fill(face)
                            .corner_radius(6)
                            .stroke(Stroke::new(1.0_f32, border));
                        if ui
                            .add_sized([button_width, button_height], button)
                            .clicked()
                        {
                            clicked = Some(i);
                        }
                    }
                });
            }
            ui.add_space(vertical_inset);
        });
        match clicked {
            Some(0) => self.add_dialog(),
            Some(1) => self.edit_dialog(),
            Some(2) => self.open_selected(),
            Some(3) => {
                self.dialog = Some(HopThoaiQLTK::Settings {
                    draft: Box::new(self.data.settings.clone()),
                    error: String::new(),
                    advanced: false,
                })
            }
            Some(4) => self.proxy_dialog(),
            Some(5) => self.arrange_selected(),
            Some(6) => self.stop_selected(),
            Some(7) if self.selected.is_empty() => self.notice = "Chọn tài khoản cần xóa.".into(),
            Some(7) => self.dialog = Some(HopThoaiQLTK::Delete),
            _ => {}
        }
    }

    fn selected_session(&self) -> Option<&process::PhienGame> {
        self.selected
            .first()
            .and_then(|id| self.runtime.sessions.get(id))
    }

    fn selected_character(&self) -> Option<&NhanVat> {
        self.selected_session()
            .and_then(|s| s.latest.as_ref())
            .and_then(|r| r.character.as_ref())
    }

    fn open_count(&self) -> usize {
        self.runtime
            .sessions
            .keys()
            .filter(|id| {
                self.data
                    .account(**id)
                    .is_some_and(|a| a.group == self.group())
            })
            .count()
    }

    fn summary(&self, ui: &mut Ui, header_height: Option<f32>) {
        region(ui, PANEL, 6, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 0.0);
            if let Some(height) = header_height {
                ui.set_min_height(height - 14.0);
            }
            let counts = [
                (
                    "Tổng acc",
                    self.data
                        .accounts
                        .iter()
                        .filter(|a| a.group == self.group())
                        .count()
                        .to_string(),
                ),
                ("Tab mở", self.open_count().to_string()),
                ("Chọn", self.selected.len().to_string()),
                ("CPU", format!("{}%", self.stats.cpu)),
                ("RAM", format!("{}%", self.stats.ram)),
            ];
            let card_height = header_height.unwrap_or(104.0);
            let tile_height = (card_height - 70.0).clamp(28.0, 43.0);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 20.0) / 5.0;
                for (label, value) in counts {
                    let (rect, _) = ui
                        .allocate_exact_size(egui::vec2(width, tile_height), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 5, rgb(212, 228, 245));
                    let mut tile = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(egui::vec2(1.0, 0.0)))
                            .layout(Layout::top_down(Align::Center)),
                    );
                    tile.add_space((tile_height - 28.0) / 2.0);
                    tile.add(
                        egui::Label::new(RichText::new(label).size(10.5).color(MUTED)).truncate(),
                    );
                    tile.add(egui::Label::new(strong(value, 13.0).color(ACCENT)).truncate());
                }
            });
            let character = self.selected_character();
            if header_height.is_none() && character.is_none() {
                return;
            }
            ui.add_space(3.0);
            let y = ui.next_widget_position().y + 0.5;
            ui.painter().hline(
                ui.available_rect_before_wrap().x_range(),
                y,
                Stroke::new(1.0_f32, EDGE),
            );
            ui.add_space(3.0);
            ui.spacing_mut().interact_size.y = ((card_height - 20.0 - tile_height) / 4.0)
                .floor()
                .clamp(12.0, 16.0);
            let value =
                |f: fn(&NhanVat) -> String| character.map(f).unwrap_or_else(|| "—".into());
            let health = |f: fn(&NhanVat) -> (i32, i32)| {
                character.map_or_else(
                    || "— / —".into(),
                    |c| {
                        let (current, max) = f(c);
                        format!("{current} / {max}")
                    },
                )
            };
            let wallet = character.filter(|character| character.wallet_ready);
            let balance = |f: fn(&NhanVat) -> String| wallet.map_or_else(|| "—".to_owned(), f);
            let gold_per_hour = wallet.map_or_else(|| "—".to_owned(), |_| {
                self.selected_session()
                    .and_then(|session| session.gold_per_hour(Instant::now()))
                    .map_or_else(|| "Đang đo".to_owned(), |rate| rate.to_string())
            });
            ui.spacing_mut().item_spacing.x = 11.0;
            ui.columns(2, |columns| {
                stat_line(&mut columns[0], "Tên", value(|c| c.name.clone()));
                stat_line(&mut columns[0], "HP", health(|c| (c.hp, c.max_hp)));
                stat_line(&mut columns[0], "Vàng", balance(|c| c.gold.to_string()));
                stat_line(&mut columns[1], "Vàng/h", gold_per_hour).on_hover_text(
                    "Thay đổi số vàng mỗi giờ, tính từ khi nhận số dư từ game. Bắt đầu hiện số sau 1 phút.",
                );
                stat_line(&mut columns[1], "MP", health(|c| (c.mp, c.max_mp)));
                stat_line(&mut columns[1], "Ngọc", balance(|c| c.gems.to_string()));
            });
            let location = value(character_location);
            stat_line(ui, "Vị trí", location.clone()).on_hover_text(location);
        });
    }

    fn accounts(&mut self, ui: &mut Ui) {
        let mut click = None;
        let mut window_request = None;
        let show_all = self.runtime.sessions.values()
            .filter_map(process::PhienGame::window_shown)
            .reduce(|all, shown| all && shown)
            .map(|all_shown| !all_shown);
        let mut notice = None;
        let mut proxy_change = None;
        let mut selection_label = None;
        let mut painted_rows = None;
        let mut account_drag = self.account_drag.take();
        let mut dragged_range = None;
        let primary = egui::PointerButton::Primary;
        let (pressed, held, origin, modifiers, dt) = ui.input(|input| (
            input.pointer.button_pressed(primary),
            input.pointer.button_down(primary),
            input.pointer.press_origin(),
            input.modifiers,
            input.stable_dt.min(0.05),
        ));
        let group = self.group();
        let accounts: Vec<_> = self
            .data
            .accounts
            .iter()
            .filter(|a| a.group == group)
            .collect();
        region(ui, PANEL, 0, |ui| {
            band(ui, 33.0, 10.0, BAND, top_corners(), |ui| {
                let rect = ui.max_rect();
                ui.add(egui::Label::new(strong("Danh sách tài khoản", 14.0)).truncate());
                selection_label = Some((ui.painter().clone(), rect.right_center()));
            });
            let min_widths = [42.0, 76.0, 42.0, 66.0, 22.0, 38.0, 89.0, 65.0];
            let extra = (ui.available_width() - min_widths.iter().sum::<f32>() - 10.0).max(0.0);
            let weights = [0.0, 0.33, 0.16, 0.17, 0.0, 0.0, 0.14, 0.20];
            let widths = std::array::from_fn::<_, 8, _>(|i| min_widths[i] + weights[i] * extra);
            band(
                ui,
                29.0,
                0.0,
                rgb(203, 221, 239),
                CornerRadius::ZERO,
                |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (i, (label, width)) in [
                        "Xem",
                        "Tài khoản",
                        "Tên",
                        "Server",
                        "Ô",
                        "Level",
                        "Trạng thái",
                        "Proxy",
                    ]
                    .into_iter()
                    .zip(widths)
                    .enumerate()
                    {
                        account_cell(ui, width, matches!(i, 0 | 4 | 5), |ui| {
                            let heading =
                                egui::Label::new(strong(label, 12.0).color(ACCENT)).truncate();
                            if let Some(show) = show_all.filter(|_| i == 0) {
                                let hint = if show {
                                    "Hiện tất cả tab đang chạy"
                                } else {
                                    "Ẩn tất cả tab đang chạy"
                                };
                                if ui
                                    .add(heading.sense(egui::Sense::click()))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(hint)
                                    .clicked()
                                {
                                    window_request = Some((None, show));
                                }
                            } else {
                                ui.add(heading);
                            }
                        });
                    }
                },
            );
            let scroll_height = (ui.available_height() - 27.0).max(0.0);
            let scroll_top = ui.next_widget_position().y;
            let scroll = egui::ScrollArea::vertical()
                .id_salt("accounts")
                .max_height(scroll_height)
                .min_scrolled_height(0.0)
                .animated(false)
                .scroll_source(egui::scroll_area::ScrollSource { drag: false, ..Default::default() })
                .auto_shrink([false, false]);
            if accounts.is_empty() {
                account_drag = None;
                scroll.show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Bấm Thêm Acc để nhập tài khoản Knight.").color(MUTED),
                        );
                    });
                });
            } else {
                scroll.show_rows(ui, ACCOUNT_ROW_HEIGHT, accounts.len(), |ui, range| {
                    let row_height = ACCOUNT_ROW_HEIGHT + ui.spacing().item_spacing.y;
                    let top = ui.max_rect().top() - range.start as f32 * row_height;
                    let bottom = top + accounts.len() as f32 * row_height;
                    let viewport = Rect::from_x_y_ranges(
                        ui.max_rect().x_range(),
                        scroll_top..=scroll_top + scroll_height,
                    ).intersect(ui.clip_rect());
                    let rows_rect = viewport.intersect(Rect::from_x_y_ranges(
                        viewport.x_range(), top..=bottom,
                    ));
                    let table = ui.interact(
                        rows_rect,
                        ui.make_persistent_id("account selection"),
                        egui::Sense::click_and_drag(),
                    );
                    let row_at = |pos: egui::Pos2| {
                        ((pos.y - top) / row_height) as usize
                    };
                    if !ui.is_enabled() {
                        account_drag = None;
                    }
                    if pressed && table.is_pointer_button_down_on() {
                        if let Some(origin) = origin.filter(|&pos| rows_rect.contains(pos)) {
                            let start = self.selection_anchor.filter(|_| modifiers.shift)
                                .and_then(|anchor| accounts.iter().position(|account| account.id == anchor))
                                .unwrap_or_else(|| row_at(origin).min(accounts.len() - 1));
                            let base = if modifiers.ctrl || modifiers.command {
                                self.selected.clone()
                            } else {
                                BTreeSet::new()
                            };
                            account_drag = Some(KeoChonAcc { start, end: None, base });
                        }
                    }
                    let dragging = table.dragged_by(primary);
                    if let Some((drag, pointer)) = account_drag.as_mut()
                        .filter(|_| dragging || table.drag_stopped_by(primary))
                        .zip(table.interact_pointer_pos())
                    {
                        let end = row_at(rows_rect.clamp(pointer)).min(accounts.len() - 1);
                        if drag.end != Some(end) {
                            drag.end = Some(end);
                            dragged_range = Some((drag.start.min(accounts.len() - 1), end));
                        }
                        if dragging {
                            let edge = 20.0_f32.min(viewport.height() / 2.0);
                            let delta = if pointer.y < viewport.top() + edge && top < viewport.top() {
                                edge
                            } else if pointer.y > viewport.bottom() - edge && bottom > viewport.bottom() {
                                -edge
                            } else {
                                0.0
                            };
                            if delta != 0.0 {
                                ui.scroll_with_delta(egui::vec2(0.0, delta * 27.5 * dt));
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                    if table.clicked_by(primary) {
                        click = table.interact_pointer_pos()
                            .and_then(|pos| accounts.get(row_at(pos)))
                            .map(|account| account.id);
                    }

                    ui.style_mut().interaction.selectable_labels = false;
                    let mut row_backgrounds = Vec::with_capacity(range.len());
                    for row in range {
                        let account = accounts[row];
                        let session = self.runtime.sessions.get(&account.id);
                        ui.push_id(account.id, |ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), ACCOUNT_ROW_HEIGHT),
                                egui::Sense::hover(),
                            );
                            // Reserve the background layer before child controls handle their clicks.
                            let background = ui.painter().add(egui::Shape::Noop);
                            row_backgrounds.push((account.id, row, rect, background, ui.rect_contains_pointer(rect)));
                            ui.painter().hline(
                                rect.x_range(),
                                rect.bottom() - 0.5,
                                Stroke::new(1.0_f32, rgb(174, 196, 220)),
                            );
                            let mut row_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect)
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            row_ui.spacing_mut().item_spacing.x = 0.0;
                            row_ui.shrink_clip_rect(rect);
                            let ui = &mut row_ui;
                            account_cell(ui, widths[0], true, |ui| {
                                if let Some(shown) = session.and_then(process::PhienGame::window_shown) {
                                    let label = if shown { "Ẩn" } else { "Hiện" };
                                    if ui.add(egui::Button::new(label).small()).clicked() {
                                        window_request = Some((Some(account.id), !shown));
                                    }
                                } else {
                                    ui.label("—");
                                }
                            });
                            account_cell(ui, widths[1], false, |ui| {
                                ui.add(egui::Label::new(&account.username).truncate())
                                    .on_hover_text(&account.username);
                            });
                            let character = session
                                .and_then(|s| s.latest.as_ref())
                                .and_then(|r| r.character.as_ref());
                            let values = [
                                character.map(|c| c.name.as_str()).unwrap_or("—").to_owned(),
                                account.server.clone(),
                                account.slot.to_string(),
                                character
                                    .map(|c| c.level.to_string())
                                    .unwrap_or_else(|| "—".into()),
                            ];
                            for (i, (width, value)) in widths[2..6].iter().zip(values).enumerate() {
                                account_cell(ui, *width, i >= 2, |ui| {
                                    ui.add(egui::Label::new(value).truncate());
                                });
                            }
                            let report = session.filter(|session| !session.stopping()).and_then(|session| session.latest.as_ref());
                            let proxy_endpoint = session.map(|session| session.proxy_endpoint.as_deref()).unwrap_or_else(|| {
                                match &account.proxy {
                                    LuaChonProxy::Fixed(endpoint) => Some(endpoint.as_str()),
                                    _ => None,
                                }
                            });
                            let proxy_status = self.proxy_status(proxy_endpoint, report);
                            let (label, active, issue) = self.row_status(account);
                            let profile = account.farm.as_ref().unwrap_or(&self.data.settings.farm);
                            let mut tasks = configured_tasks(profile);
                            let first_task = tasks.next();
                            let verification_hint = report.and_then(|report| {
                                    if report.battlefield_verification_pending {
                                        Some("Mở cửa sổ game để nhập mã đăng ký Chiến Trường.")
                                    } else if report.captcha_pending {
                                        Some("Mở cửa sổ game để nhập mã Diệt Ma.")
                                    } else {
                                        None
                                    }
                                });
                            let (color, fill) = if verification_hint.is_some() {
                                (rgb(115, 72, 20), rgb(248, 230, 189))
                            } else if issue.is_some() {
                                (rgb(138, 37, 48), rgb(251, 224, 229))
                            } else if active {
                                (rgb(36, 109, 72), rgb(214, 242, 229))
                            } else {
                                (ACCENT, rgb(230, 243, 255))
                            };
                            let info = self
                                .runtime
                                .errors
                                .get(&account.id)
                                .or_else(|| self.runtime.level_holds.get(&account.id))
                                .map(String::as_str)
                                .or_else(|| {
                                    session
                                        .and_then(|s| s.latest.as_ref())
                                        .map(|r| r.detail.as_str())
                                        .filter(|s| !s.is_empty())
                                });
                            account_cell(ui, widths[6], false, |ui| {
                                let badge_label = if active && verification_hint.is_none() {
                                    running_task_label(profile, report.and_then(|report| report.activity)).unwrap_or(label)
                                } else {
                                    label
                                };
                                let mut status = ui.add(
                                    egui::Button::new(strong(badge_label, 11.0).color(color))
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .small()
                                        .truncate(),
                                );
                                let info = verification_hint.or(issue).or(info);
                                if let Some(first) = first_task {
                                    status = status.on_hover_ui(|ui| {
                                        let names = std::iter::once(first).chain(tasks).collect::<Vec<_>>();
                                        ui.label(format!("Cấu hình · {}", names.join(", ")));
                                        ui.label(format!("Trạng thái tab · {badge_label}"));
                                        if let Some(info) = info {
                                            ui.label(info);
                                        }
                                    });
                                } else if let Some(info) = info {
                                    status = status.on_hover_text(info);
                                }
                                if status.clicked() {
                                    if verification_hint.is_some() {
                                        window_request = Some((Some(account.id), true));
                                        click = Some(account.id);
                                    } else if let Some(error) = issue.or_else(|| self.runtime.errors.get(&account.id).map(String::as_str)) {
                                        notice = Some(error.to_owned());
                                    } else {
                                        click = Some(account.id);
                                    }
                                }
                            });
                            account_cell(ui, widths[7], false, |ui| {
                                let assigned = proxy_endpoint.unwrap_or_else(|| match &account.proxy {
                                    LuaChonProxy::Direct => "Không dùng",
                                    LuaChonProxy::Pool => "Xoay vòng",
                                    LuaChonProxy::Fixed(s) => s.as_str(),
                                });
                                let (label, color, detail) = match proxy_status {
                                    Some(TrangThaiProxy::Live) => ("Live", rgb(36, 109, 72), None),
                                    Some(TrangThaiProxy::Failed(problem, detail)) => {
                                        let label = match problem {
                                            LoiKetNoi::ProxyUnavailable => "Die",
                                            LoiKetNoi::ProxyAuthentication => "Lỗi xác thực",
                                            _ => "Lỗi tới game",
                                        };
                                        (label, rgb(138, 37, 48), Some(detail))
                                    }
                                    None => (assigned, TEXT, None),
                                };
                                let response = ui
                                    .add(
                                        egui::Label::new(RichText::new(label).color(color))
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_ui(|ui| {
                                        if let Some(endpoint) = proxy_endpoint {
                                            ui.label(endpoint);
                                        }
                                        if let Some(detail) = detail {
                                            ui.label(detail);
                                        }
                                        if session.is_none() && !self.runtime.queued(account.id) {
                                            ui.label("Bấm phải để gán proxy cho tài khoản");
                                        }
                                    });
                                if response.clicked() {
                                    click = Some(account.id);
                                }
                                response.context_menu(|ui| {
                                    if session.is_some() || self.runtime.queued(account.id) {
                                        ui.label("Dừng tab trước khi gán proxy.");
                                        return;
                                    }
                                    let choices = [
                                        (LuaChonProxy::Direct, "Không dùng".to_owned()),
                                        (LuaChonProxy::Pool, "Xoay vòng".to_owned()),
                                    ]
                                    .into_iter()
                                    .chain(
                                        self.data.proxies.iter().map(|proxy| {
                                            let endpoint = proxy.endpoint();
                                            (LuaChonProxy::Fixed(endpoint.clone()), endpoint)
                                        }),
                                    );
                                    for (choice, title) in choices {
                                        if ui
                                            .selectable_label(account.proxy == choice, title)
                                            .clicked()
                                        {
                                            proxy_change = Some((account.id, choice));
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        });
                    }
                    painted_rows = Some((ui.painter().clone(), row_backgrounds));
                });
            }
            band(ui, 27.0, 10.0, BAND, bottom_corners(), |ui| {
                band_labels(
                    ui,
                    RichText::new(format!("{} tài khoản", accounts.len()))
                        .size(11.0)
                        .color(MUTED),
                    &format!("{} tab mở", self.open_count()),
                );
            });
        });
        if let Some(((start, end), drag)) = dragged_range.zip(account_drag.as_ref()) {
            self.selected.clone_from(&drag.base);
            self.selected.extend(accounts[start.min(end)..=start.max(end)]
                .iter().map(|account| account.id));
            self.selection_anchor = Some(accounts[start].id);
        } else if let Some(id) = click {
            let additive = modifiers.ctrl || modifiers.command;
            let range = self.selection_anchor.filter(|_| modifiers.shift).and_then(|anchor| {
                let first = accounts.iter().position(|account| account.id == anchor)?;
                let last = accounts.iter().position(|account| account.id == id)?;
                Some(first.min(last)..=first.max(last))
            });
            if let Some(range) = range {
                if !additive { self.selected.clear(); }
                self.selected.extend(accounts[range].iter().map(|account| account.id));
            } else {
                self.apply_selection(id, additive);
            }
        }
        self.account_drag = account_drag.filter(|_| held);
        if let Some((painter, rows)) = painted_rows {
            for (id, row, rect, background, hovered) in rows {
                let selected = self.selected.contains(&id);
                let fill = if selected {
                    rgb(51, 153, 255)
                } else if hovered {
                    rgb(211, 230, 249)
                } else if row % 2 == 1 {
                    rgb(217, 231, 244)
                } else {
                    PANEL
                };
                painter.set(background, egui::epaint::RectShape::filled(rect, 0, fill));
                if selected {
                    painter.rect_filled(
                        Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                        0,
                        rgb(33, 108, 179),
                    );
                }
            }
        }
        if let Some((painter, pos)) = selection_label {
            painter.text(pos, egui::Align2::RIGHT_CENTER, format!("Đã chọn {}", self.selected.len()),
                egui::FontId::proportional(11.0), MUTED);
        }
        if let Some(notice) = notice {
            self.notice = notice;
        }
        if let Some((id, proxy)) = proxy_change {
            let mut data = self.data.clone();
            if let Some(account) = data.accounts.iter_mut().find(|account| account.id == id) {
                account.proxy = proxy;
                self.notice = match self.commit(data) {
                    Ok(()) => "Đã lưu proxy cho tài khoản.".into(),
                    Err(message) => message,
                };
            }
        }
        if let Some((account, shown)) = window_request {
            self.runtime.set_windows_shown(account, shown);
            ui.ctx().request_repaint();
        }
    }

    fn settings_panel(&mut self, ui: &mut Ui) {
        region(ui, PANEL, 0, |ui| {
            let mut mode = self.mode;
            tool_modes(ui, &mut mode);
            self.change_mode(mode);
            if self.mode == 0 {
                farm_tabs(ui, &mut self.page, false);
                if self.page == 0 {
                    farm_tabs(ui, &mut self.inner, true);
                }
            } else {
                let tabs = if self.mode == 1 {
                    &panels::VIP[..]
                } else {
                    &panels::PRO[..]
                };
                Frame::new()
                    .fill(rgb(219, 231, 242))
                    .inner_margin(5)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 3.0;
                        nav(ui, tabs, &mut self.page);
                    });
            }
            let account = self
                .selected
                .first()
                .and_then(|id| self.data.account(*id));
            let account_id = account.map(|a| a.id);
            let multiple = self.selected.len() > 1;
            let attendance_tab = self.mode == 0 && panels::FARM_TABS[self.page] == "Điểm danh";
            if let Some(id) = account_id.filter(|_| attendance_tab && !multiple) {
                let now = Instant::now();
                if self.attendance_log.as_ref().is_none_or(|(cached, due, _)| *cached != id || now >= *due) {
                    let entries = self.store.as_ref().map_or_else(Vec::new, |store| read_attendance_log(store.root(), id));
                    self.attendance_log = Some((id, now + std::time::Duration::from_secs(1), entries));
                }
            }
            let attendance_log = account_id.filter(|_| attendance_tab && !multiple)
                .and_then(|id| self.attendance_log.as_ref().filter(|(cached, _, _)| id == *cached))
                .map(|(_, _, entries)| entries.as_slice());
            let character = account_id.filter(|_| !multiple).and_then(|_| self.selected_character()).cloned();
            if self.character_name_draft.0 != self.selected {
                self.character_name_draft = (self.selected.clone(), String::new());
            }
            let mut names = panels::TenNhanVat {
                selected: self.selected.len(),
                draft: &mut self.character_name_draft.1,
                submitted: None,
            };
            let saved_profile = account
                .and_then(|a| a.farm.as_ref())
                .unwrap_or(&self.data.settings.farm);
            let mut profile = saved_profile.clone();
            let previous_timing = self.data.settings.launch_timing(account);
            let mut timing = previous_timing;
            let tool_tab = match self.mode {
                0 => panels::FARM_TABS[self.page],
                1 => panels::VIP[self.page],
                _ => "",
            };
            let market_tab = tool_tab == "Khu mua bán";
            let forge_tab = tool_tab == "Cường hóa";
            let lottery_tab = tool_tab == "Mở ly";
            let battlefield_tab = tool_tab == "Chiến Trường";
            let battle_log = account_id.filter(|_| battlefield_tab && !multiple).map(|id| {
                let now = Instant::now();
                if self.battle_log.as_ref().is_none_or(|(cached, due, _)| *cached != id || now >= *due) {
                    let entries = self.store.as_ref().map_or_else(Vec::new, |store| read_battle_log(store.root(), id));
                    self.battle_log = Some((id, now + std::time::Duration::from_secs(1), entries));
                }
                self.battle_log.as_ref().map_or(&[][..], |(_, _, entries)| entries.as_slice())
            });
            let tool_session = account_id.filter(|_| !multiple)
                .and_then(|id| self.runtime.sessions.get(&id))
                .filter(|session| !session.stopping());
            let market_session = tool_session.filter(|_| market_tab);
            let boss_tab = tool_tab == "Săn Boss";
            let boss_report = account_id.filter(|_| boss_tab && !multiple)
                .and_then(|id| self.runtime.sessions.get(&id))
                .filter(|session| !session.stopping())
                .and_then(|session| session.latest.as_ref())
                .filter(|report| report.phase == TrangThaiPhien::Online);
            let mut market_action = None;
            let move_to = ui
                .scope(|ui| {
                    ui.spacing_mut().scroll = egui::style::ScrollStyle {
                        bar_inner_margin: 2.0,
                        bar_outer_margin: 2.0,
                        active_background_opacity: 1.0,
                        active_handle_opacity: 1.0,
                        ..egui::style::ScrollStyle::solid()
                    };
                    ui.visuals_mut().widgets.noninteractive.bg_fill = rgb(145, 168, 193);
                    ui.visuals_mut().widgets.inactive.bg_fill = rgb(145, 168, 193);
                    ui.visuals_mut().extreme_bg_color = rgb(215, 229, 241);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .id_salt((self.mode, self.page, self.inner))
                        .show(ui, |ui| {
                            *ui.visuals_mut() = ui.ctx().style().visuals.clone();
                            Frame::new()
                                .inner_margin(egui::Margin::symmetric(7, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.spacing_mut().interact_size.y = 21.0;
                                    if multiple {
                                        ui.label(strong(&format!("Chỉnh chung {} tài khoản", self.selected.len()), 12.0))
                                            .on_hover_text("Hiển thị cấu hình của dòng đã chọn đầu tiên. Mục vừa chỉnh được lưu cho các dòng đang chọn.");
                                    }
                                    let form = ui.add_enabled_ui(account_id.is_some(), |ui| {
                                        if market_tab {
                                            market_action = ui.push_id(account_id, |ui| {
                                                let status = market_session.and_then(|session| session.latest.as_ref())
                                                    .map(|report| report.detail.as_str())
                                                    .filter(|detail| detail.starts_with("Khu mua bán · "));
                                                if let Some(status) = status {
                                                    ui.label(status);
                                                }
                                                let scan = market_session.filter(|session| {
                                                    session.latest.as_ref().is_some_and(|report| report.phase == TrangThaiPhien::Online)
                                                }).map(|session| &session.market_scan);
                                                let sales = market_session.and_then(|session| session.latest.as_ref())
                                                    .and_then(|report| report.market_sales.as_ref());
                                                panels::market_panel(ui, &mut profile, character.as_ref(), scan, sales)
                                            }).inner;
                                            None
                                        } else if forge_tab {
                                            let status = tool_session.and_then(|session| session.latest.as_ref())
                                                .and_then(|report| report.enhance_status.as_deref()
                                                    .or_else(|| report.detail.strip_prefix("Cường hóa · ")));
                                            let scan = tool_session.filter(|session| {
                                                session.latest.as_ref().is_some_and(|report| report.phase == TrangThaiPhien::Online)
                                            }).map(|session| &session.market_scan);
                                            market_action = ui.push_id(account_id, |ui| {
                                                panels::enhance(ui, &mut profile, scan, status, multiple)
                                            }).inner;
                                            None
                                        } else if lottery_tab {
                                            let status = tool_session.and_then(|session| session.latest.as_ref())
                                                .and_then(|report| report.lottery_status.as_deref()
                                                    .or_else(|| report.detail.strip_prefix("Mở ly · ")));
                                            panels::lottery(ui, &mut profile, status);
                                            None
                                        } else if attendance_tab {
                                            panels::attendance(ui, &mut profile, attendance_log);
                                            None
                                        } else if battlefield_tab {
                                            let scan = tool_session.filter(|session| {
                                                session.latest.as_ref().is_some_and(|report| report.phase == TrangThaiPhien::Online)
                                            }).map(|session| &session.market_scan);
                                            market_action = ui.push_id(account_id, |ui| {
                                                panels::battlefield(ui, &mut profile, scan, battle_log)
                                            }).inner;
                                            None
                                        } else if boss_tab {
                                            let schedule = boss_report.and_then(|report| report.boss_schedule.as_ref());
                                            if let Some(report) = boss_report.filter(|report| report.detail.starts_with("Săn Boss · ")) {
                                                ui.label(&report.detail);
                                            }
                                            panels::boss_settings(ui, &mut profile, schedule, multiple, boss_report.is_some());
                                            None
                                        } else {
                                            let scan = tool_session.filter(|session| {
                                                session.latest.as_ref().is_some_and(|report| report.phase == TrangThaiPhien::Online)
                                            }).map(|session| &session.market_scan);
                                            ui.push_id(account_id, |ui| panels::render(ui, self.mode, self.page, self.inner,
                                                &mut profile, &mut timing, character.as_ref(), &mut names,
                                                scan, &mut market_action)).inner
                                        }
                                    });
                                    if account_id.is_none() {
                                        form.response.on_hover_text(
                                            "Chọn tài khoản để chỉnh cấu hình. Giữ chuột trái và rê qua các dòng để chọn nhiều tài khoản.",
                                        );
                                    }
                                    form.inner
                                })
                                .inner
                        })
                        .inner
                })
                .inner;
            let submitted_names = names.submitted;
            if account_id.is_some() && (profile != *saved_profile || timing != previous_timing || submitted_names.is_some()) {
                match self.save_account_tools(&profile, timing, submitted_names.as_deref()) {
                    Ok(()) if submitted_names.is_some() => self.character_name_draft.1.clear(),
                    Ok(()) => {}
                    Err(message) => self.notice = message,
                }
            }
            if let Some(destination) = move_to {
                self.notice = if self.selected.len() == 1 {
                    match self
                        .runtime
                        .move_to_map(*self.selected.first().unwrap(), &destination)
                    {
                        Ok(()) => format!("Đã gửi lệnh đi tới cổng {destination}."),
                        Err(error) => error.to_string(),
                    }
                } else {
                    "Chọn một tài khoản đang trong game để di chuyển.".into()
                };
            }
            if let Some((id, action)) = account_id.filter(|_| !multiple).zip(market_action) {
                let result = match action {
                    panels::ThaoTacGianHang::Scan => self.runtime.scan_market_inventory(id),
                    panels::ThaoTacGianHang::Invite => self.runtime.invite_market_buyer(id),
                };
                match result {
                    Ok(()) if battlefield_tab => self.dialog = Some(HopThoaiQLTK::ThongKeCT { id }),
                    Ok(()) => {}
                    Err(error) => self.notice = error.to_string(),
                }
            }
        });
    }
}

fn read_attendance_log(root: &std::path::Path, id: u64) -> Vec<knight_client::managed::DongDiemDanh> {
    use std::io::BufRead;
    let path = root.join("rms").join(id.to_string()).join(knight_client::managed::ATTENDANCE_LOG_FILE);
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let mut recent = std::collections::VecDeque::with_capacity(30);
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        if let Ok(entry) = serde_json::from_str(&line) {
            if recent.len() == 30 { recent.pop_front(); }
            recent.push_back(entry);
        }
    }
    recent.into_iter().rev().collect()
}

fn read_battle_log(root: &std::path::Path, id: u64) -> Vec<panels::DongNhatKyCT> {
    use std::io::{BufRead, Read, Seek, SeekFrom};
    use std::time::{SystemTime, UNIX_EPOCH};

    let path = root.join("rms").join(id.to_string()).join("knight-diagnostics.log");
    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    let Ok(metadata) = file.metadata() else { return Vec::new() };
    // Chỉ đọc phần cuối nhật ký của nick đang chọn để tránh quét cả tệp lớn.
    let start = metadata.len().saturating_sub(32 * 1024);
    if file.seek(SeekFrom::Start(start)).is_err() { return Vec::new() }
    let mut reader = std::io::BufReader::new(file.take(metadata.len() - start));
    if start > 0 { let _ = reader.read_until(b'\n', &mut Vec::new()); }
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else { return Vec::new() };
    const UTC_PLUS_7: u64 = 7 * 3600;
    const DAY: u64 = 24 * 3600;
    let today = (now.as_secs() + UTC_PLUS_7) / DAY;
    let mut entries = std::collections::VecDeque::with_capacity(20);
    for line in reader.lines().map_while(Result::ok) {
        let Some((time, rest)) = line.split_once(' ') else { continue };
        let Some((_, event)) = rest.split_once(' ') else { continue };
        let Ok(time) = time.parse::<u64>() else { continue };
        let time = time / 1000 + UTC_PLUS_7;
        if time / DAY != today { continue }
        let ket_qua = if event.starts_with("ct registration started ") {
            "Bắt đầu đăng ký"
        } else if let Some(result) = event.strip_prefix("ct registration result=") {
            match result.split_whitespace().next() {
                _ if result.ends_with("saved=false") => "Chưa lưu được kết quả",
                Some("Registered") => "Đã đăng ký",
                Some("IncorrectCode") => "Sai mã xác minh",
                Some("Rejected") => "Máy chủ từ chối đăng ký",
                _ => continue,
            }
        } else {
            continue;
        };
        let gio = format!("{:02}:{:02}:{:02}", time % DAY / 3600, time % 3600 / 60, time % 60);
        if entries.len() == 20 { entries.pop_front(); }
        entries.push_back(panels::DongNhatKyCT { gio, ket_qua });
    }
    entries.into_iter().rev().collect()
}

fn character_location(character: &NhanVat) -> String {
    let map = character.map.trim();
    if map.is_empty() {
        return "—".into();
    }
    let (x, y) = (character.x, character.y);
    match character.area {
        Some(area) => format!("{map} · Khu {area} · {x}, {y}"),
        None => format!("{map} · {x}, {y}"),
    }
}

fn stat_line(ui: &mut Ui, label: &str, value: String) -> egui::Response {
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let mut line = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    line.spacing_mut().item_spacing.x = 4.0;
    line.add_sized(
        [39.0, size.y],
        egui::Label::new(RichText::new(label).size(10.5).color(MUTED)).truncate(),
    );
    line.add_sized(
        [line.available_width(), size.y],
        egui::Label::new(RichText::new(value).size(10.5).color(ACCENT)).truncate(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{show_window_on_captcha, TaiKhoan, DuLieuQLTK, NhomAcc, KhoTaiKhoan};
    use knight_client::managed::FARM_DISCIPLE;

    fn draw_at(
        manager: &mut QuanLyAcc,
        ctx: &egui::Context,
        width: f32,
        height: f32,
    ) -> egui::FullOutput {
        draw_with_input(manager, ctx, width, height, Vec::new())
    }

    fn draw_with_input(
        manager: &mut QuanLyAcc,
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, height),
                )),
                events,
                ..Default::default()
            },
            |ctx| manager.draw(ctx),
        )
    }

    fn visible_text(output: &egui::FullOutput, label: &str) -> Option<egui::Rect> {
        output.shapes.iter().rev().find_map(|shape| {
            if let egui::Shape::Text(text) = &shape.shape {
                let rect = text.visual_bounding_rect();
                if text.galley.text() == label && shape.clip_rect.expand(1.0).contains_rect(rect) {
                    return Some(rect);
                }
            }
            None
        })
    }

    #[test]
    fn offline_account_status_shows_only_off_with_saved_configurations() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut data = DuLieuQLTK::default();
        data.settings.farm.attack = true;
        for (index, options) in [
            None,
            Some(vec![FARM_DISCIPLE]),
            Some(vec![TRADE_ENABLED]),
            Some(vec![boss::HUNT_ENABLED, TRADE_ENABLED]),
            Some(vec![market::ENABLED]),
        ].into_iter().enumerate() {
            let farm = options.map(|options| {
                let mut profile = CauHinhFarm::default();
                profile.attack = options.contains(&FARM_DISCIPLE);
                for key in options {
                    profile.options.insert(key.into(), true.into());
                }
                profile.options.insert(market::VENUE.into(), 1.into());
                profile
            });
            data.accounts.push(TaiKhoan {
                id: index as u64 + 1,
                username: format!("nick-{index}"),
                farm,
                ..Default::default()
            });
        }
        let mut manager = QuanLyAcc::with_data(None, data, String::new());
        assert_eq!(
            configured_tasks(manager.data.accounts[3].farm.as_ref().unwrap()).collect::<Vec<_>>(),
            ["Săn boss", "Đi buôn"],
        );
        assert_eq!(
            configured_tasks(manager.data.accounts[4].farm.as_ref().unwrap()).next(),
            Some("Chợ nguyên liệu"),
        );
        for width in [550.0, SPLIT_MIN_WIDTH, 890.0] {
            let frame = draw_at(&mut manager, &ctx, width, 590.0);
            let status = visible_text(&frame, "Trạng thái").unwrap();
            let proxy = visible_text(&frame, "Proxy").unwrap();
            for index in 0..manager.data.accounts.len() {
                let row = visible_text(&frame, &format!("nick-{index}")).unwrap();
                let labels: Vec<_> = frame.shapes.iter().filter_map(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else { return None };
                    let rect = text.visual_bounding_rect();
                    ((rect.center().y - row.center().y).abs() < ACCOUNT_ROW_HEIGHT / 2.0
                        && rect.min.x >= status.min.x - 1.0 && rect.min.x < proxy.min.x
                        && shape.clip_rect.expand(1.0).contains_rect(rect))
                        .then(|| text.galley.text())
                }).collect();
                assert_eq!(labels, ["OFF"], "unexpected status for row {index} at width {width}");
            }
        }
    }

    #[test]
    fn running_badge_uses_client_activity_instead_of_the_boss_switch() {
        let mut profile = CauHinhFarm::default();
        profile.options.insert(boss::HUNT_ENABLED.into(), true.into());
        assert_eq!(running_task_label(&profile, None), None);

        profile.attack = true;
        assert_eq!(running_task_label(&profile, None), Some("Farm"));
        assert_eq!(running_task_label(&profile, Some(TacVuDangChay::Farm)), Some("Farm"));
        assert_eq!(running_task_label(&profile, Some(TacVuDangChay::BossHunt)), Some("Săn boss"));
        assert_eq!(running_task_label(&profile, Some(TacVuDangChay::DiscipleFarm)), Some("Up đệ"));
    }

    #[test]
    fn account_table_shows_failed_proxy_and_prefers_the_current_connection_result() {
        use super::super::{connection_label, KiemTraProxy};
        use knight_client::managed::BaoCao;

        let ctx = egui::Context::default();
        style(&ctx);
        let mut data = DuLieuQLTK::default();
        let endpoint = "192.0.2.12:1080";
        data.accounts.push(TaiKhoan {
            id: 1,
            username: "nick-proxy".into(),
            proxy: LuaChonProxy::Fixed(endpoint.into()),
            ..Default::default()
        });
        let mut manager = QuanLyAcc::with_data(None, data, String::new());
        manager.proxy_results.insert(endpoint.into(), KiemTraProxy::Unavailable("Hết thời gian kết nối".into()));
        for width in [550.0, SPLIT_MIN_WIDTH, 890.0] {
            let frame = draw_at(&mut manager, &ctx, width, 590.0);
            let status = visible_text(&frame, "OFF").unwrap();
            let proxy = visible_text(&frame, "Die").unwrap();
            assert!(status.max.x < proxy.min.x);
            assert!((status.center().y - proxy.center().y).abs() < 4.0);
            assert!(visible_text(&frame, "Proxy Die").is_none());
        }
        let mut report: BaoCao = serde_json::from_value(serde_json::json!({
            "version": 1, "phase": "NeedsAttention", "detail": "Máy chủ từ chối",
            "character": null, "connection_problem": "InvalidCredentials"
        })).unwrap();
        assert_eq!(connection_label(report.connection_problem.unwrap()), "Sai TK/MK");
        assert!(matches!(manager.proxy_status(Some(endpoint), Some(&report)), Some(TrangThaiProxy::Live)));

        report.connection_problem = Some(LoiKetNoi::ProxyDestination);
        assert!(matches!(manager.proxy_status(Some(endpoint), Some(&report)),
            Some(TrangThaiProxy::Failed(LoiKetNoi::ProxyDestination, "Máy chủ từ chối"))));
        assert!(manager.proxy_status(None, Some(&report)).is_none());
    }

    #[test]
    fn farm_tabs_show_full_labels_and_stay_clickable_at_compact_widths() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        manager.compact_tools = true;
        for width in [550.0, SPLIT_MIN_WIDTH, 890.0] {
            for (label, page) in [("Khu mua bán", 4), ("Phó bản", 1), ("Mở ly", 3), ("Điểm danh", 5), ("Farm", 0)] {
                let frame = draw_at(&mut manager, &ctx, width, 600.0);
                let button = frame.shapes.iter().find_map(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else { return None };
                    (text.galley.text() == label && !text.galley.elided)
                        .then(|| text.visual_bounding_rect().center())
                });
                let pos = button.unwrap();
                let outer_y = visible_text(&frame, "Farm").unwrap().center().y;
                let inner_y = (manager.page == 0)
                    .then(|| visible_text(&frame, "Nhân Vật").unwrap().center().y);
                let rows = [(&panels::FARM_TABS[..], Some(outer_y)), (&panels::INNER[..], inner_y)];
                for (tabs, center_y) in rows {
                    let Some(center_y) = center_y else { continue };
                    for tab in tabs {
                        let tolerance = if tabs == &panels::FARM_TABS[..] { 35.0 } else { 5.0 };
                        assert!(frame.shapes.iter().any(|shape| {
                            let egui::Shape::Text(text) = &shape.shape else { return false };
                            let rect = text.visual_bounding_rect();
                            text.galley.text() == *tab && !text.galley.elided
                                && shape.clip_rect.expand(1.0).contains_rect(rect)
                                && (rect.center().y - center_y).abs() < tolerance
                        }), "{tab} is truncated at window width {width}");
                    }
                }
                for pressed in [true, false] {
                    let _ = draw_with_input(&mut manager, &ctx, width, 600.0, vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                        },
                    ]);
                }
                assert_eq!(manager.page, page);
            }
        }
    }

    #[test]
    fn vip_tabs_omit_pages_already_in_farm() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        manager.compact_tools = true;
        for width in [550.0, SPLIT_MIN_WIDTH, 890.0] {
            manager.change_mode(1);
            let frame = draw_at(&mut manager, &ctx, width, 600.0);
            for label in ["Buôn", "Bảo hộ", "Cướp", "Chiến Trường", "Săn Boss"] {
                assert!(visible_text(&frame, label).is_some(), "{label} missing at {width}");
            }
            for label in ["Khu Mua Bán", "Khu mua bán", "Phó bản", "Mở ly", "Cường hóa"] {
                assert!(visible_text(&frame, label).is_none(), "{label} still visible at {width}");
            }
            manager.change_mode(0);
            manager.page = panels::FARM_TABS.iter().position(|&tab| tab == "Cường hóa").unwrap();
            let farm = draw_at(&mut manager, &ctx, width, 600.0);
            assert!(visible_text(&farm, "Bật Auto Cường hóa").is_some());
        }
    }

    #[test]
    fn boss_roles_fit_the_small_pane_and_save_separate_boss_and_zone_options() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-boss-roles-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let id = data.import("boss-fixture|example|Rồng Lửa|1", NhomAcc::FarmVip).unwrap()[0];
        let mut farm = data.settings.farm.clone();
        farm.options.insert(boss::DISCIPLE.into(), true.into());
        farm.options.insert("boss_zone_3".into(), false.into());
        farm.options.insert("boss_doubar_10".into(), true.into());
        farm.options.insert("boss_map".into(), "Boss cũ | Map cũ".into());
        data.accounts[0].farm = Some(farm);
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.mode = 1;
        manager.page = 4;
        manager.compact_tools = true;
        manager.selected.insert(id);

        let positions = |frame: &egui::FullOutput, label: &str| {
            let mut matches: Vec<_> = frame.shapes.iter().filter_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else { return None };
                let bounds = text.visual_bounding_rect();
                (text.galley.text() == label && !text.galley.elided
                    && text.galley.rows.len() == 1
                    && shape.clip_rect.expand(1.0).contains_rect(bounds)).then(|| bounds.center())
            }).collect();
            matches.sort_by(|a, b| a.y.total_cmp(&b.y));
            matches
        };
        for width in [550.0, 790.0, 890.0] {
            let frame = draw_at(&mut manager, &ctx, width, 1250.0);
            for label in ["Săn Boss Sư phụ", "Săn Boss Đệ tử"] {
                assert!(visible_text(&frame, label).is_some(), "{label} missing at {width}");
            }
            for label in ["Khu 1", "Khu 2", "Khu 3", "Khu 4", "Khu 5", "Kỵ sĩ địa ngục", "Phù thủy bóng đêm"] {
                assert!(positions(&frame, label).len() >= 2, "{label} should fit both roles at {width}");
            }
            assert!(visible_text(&frame, "Khu 6").is_none());
            for label in ["Danh sách lịch boss", "Cả hai", "Tài khoản chưa vào game."] {
                assert!(visible_text(&frame, label).is_some(), "{label} missing at {width}");
            }
            assert!(visible_text(&frame, "Boss ngoài Doubar").is_none());
        }

        for (label, role) in [("Khu 3", 0), ("Phù thủy bóng đêm", 1)] {
            let frame = draw_at(&mut manager, &ctx, 790.0, 1050.0);
            let pos = positions(&frame, label)[role];
            for pressed in [true, false] {
                draw_with_input(&mut manager, &ctx, 790.0, 1050.0, vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
        let frame = draw_at(&mut manager, &ctx, 790.0, 1250.0);
        assert!(visible_text(&frame, "Sư phụ").is_some());
        assert!(visible_text(&frame, "Cả hai").is_none());
        drop(manager);
        let (store, data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let options = &data.account(id).unwrap().farm.as_ref().unwrap().options;
        assert_eq!(options["boss_main_zone_3"], true);
        assert_eq!(options["boss_disciple_doubar_10"], false);
        assert!(!options.contains_key("boss_disciple_zone_3"));
        assert!(!options.contains_key("boss_main_doubar_10"));
        assert_eq!(options["boss_zone_3"], false);
        assert_eq!(options["boss_doubar_10"], true);
        assert_eq!(options["boss_map"], "Boss cũ | Map cũ");
        drop(store);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn boss_schedule_table_assigns_each_zone_and_fits_the_minimum_width() {
        use knight_client::boss::{KetQuaDoBoss, LichBoss, DongLichBoss, KiemTraKhuBoss};

        let mut farm = CauHinhFarm::default();
        farm.options.insert(boss::DISCIPLE.into(), true.into());
        farm.options.insert("boss_main_doubar_0".into(), true.into());
        farm.options.insert("boss_disciple_doubar_0".into(), true.into());
        farm.options.insert("boss_disciple_doubar_9".into(), true.into());
        for zone in 1..=5 {
            farm.options.insert(format!("boss_main_zone_{zone}"), (zone <= 2).into());
            farm.options.insert(format!("boss_disciple_zone_{zone}"), (zone == 2 || zone == 3).into());
        }
        let schedule = LichBoss {
            rows: vec![
                DongLichBoss { boss: 0, time: "09:02:03".into(), zone: 1, map: "Vịnh Caribe".into() },
                DongLichBoss { boss: 0, time: "10:02:03".into(), zone: 2, map: "Làng Sói Trắng".into() },
                DongLichBoss { boss: 0, time: String::new(), zone: 3, map: "Làng Sói Trắng".into() },
                DongLichBoss { boss: 0, time: "11:02:03".into(), zone: 4, map: "Khu đã bỏ".into() },
                DongLichBoss { boss: 9, time: "18:34:57".into(), zone: 3, map: "Đầm Lầy".into() },
            ],
            status: "Đã đọc lịch boss từ NPC".into(),
            zone_checks: vec![KiemTraKhuBoss { boss: 0, zone: 2, result: KetQuaDoBoss::Alive }],
        };
        let ctx = egui::Context::default();
        style(&ctx);
        let draw = |farm: &mut CauHinhFarm| ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(304.0, 1100.0))),
            ..Default::default()
        }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                panels::boss_settings(ui, farm, Some(&schedule), false, true);
            });
        });
        let frame = draw(&mut farm);
        for label in ["Boss / Map", "Vai trò", "Khu", "Giờ", "Vịnh Caribe", "Làng Sói Trắng", "Còn sống", "Chờ dò"] {
            assert!(visible_text(&frame, label).is_some(), "{label} is clipped");
        }
        for (role, time) in [("Sư phụ", "09:02:03"), ("Cả hai", "10:02:03")] {
            let role = visible_text(&frame, role).unwrap();
            let time = visible_text(&frame, time).unwrap();
            assert!((role.center().y - time.center().y).abs() < 3.0);
        }
        assert!(visible_text(&frame, "11:02:03").is_none());
        assert!(visible_text(&frame, "18:34:57").is_some());

        farm.options.insert(boss::DISCIPLE.into(), false.into());
        let frame = draw(&mut farm);
        for label in ["Đệ tử", "Cả hai", "Chờ dò", "18:34:57"] {
            assert!(visible_text(&frame, label).is_none(), "{label} shown with Đệ tử off");
        }
        assert!(visible_text(&frame, "10:02:03").is_some());
        assert!(farm.enabled("boss_disciple_doubar_9"));
    }

    #[test]
    fn farm_market_saves_a_valid_list_for_the_selected_accounts() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-market-ui-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import("market-first|example|Rồng Lửa|1\nmarket-second|example|Rồng Lửa|1", NhomAcc::FarmVip).unwrap();
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.selected.extend(ids.iter().copied());
        let frame = |manager: &mut QuanLyAcc| draw_at(manager, &ctx, 890.0, 1000.0);
        let click = |manager: &mut QuanLyAcc, pos| {
            for pressed in [true, false] {
                let _ = draw_with_input(manager, &ctx, 890.0, 1000.0, vec![
                    egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                        pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        };
        let tab = visible_text(&frame(&mut manager), "Khu mua bán").unwrap();
        click(&mut manager, tab.center());
        let panel = frame(&mut manager);
        for label in ["Bật Auto Khu mua bán", "Nơi bán", "Khu", "Tự tìm chỗ trống", "Lưu tọa độ",
            "Tự treo đợt tiếp theo", "Lưu danh sách bán", "Quét hành trang", "Tên gian hàng", "Bán cho ai"] {
            assert!(visible_text(&panel, label).is_some(), "market label missing: {label}");
        }
        click(&mut manager, visible_text(&panel, "KhuMuaBan").unwrap().center());
        let _ = draw_with_input(&mut manager, &ctx, 890.0, 1000.0, vec![egui::Event::Text("Đồ tốt".into())]);
        click(&mut manager, visible_text(&panel, "Trống = công khai").unwrap().center());
        let _ = draw_with_input(&mut manager, &ctx, 890.0, 1000.0, vec![egui::Event::Text("NguoiMua".into())]);
        click(&mut manager, visible_text(&panel, "Nhập danh sách theo dòng").unwrap().center());
        for _ in 0..15 { let _ = frame(&mut manager); }
        let expanded = frame(&mut manager);
        let hint = visible_text(&expanded, "Mỗi dòng dùng mẫu ID hoặc Tên|Giá|Cấp|Màu. Có thể bỏ trống cấp và màu.").unwrap();
        click(&mut manager, egui::pos2(hint.left() + 25.0, hint.bottom() + 11.0));
        let _ = draw_with_input(&mut manager, &ctx, 890.0, 1000.0, vec![egui::Event::Text("112|3.500|+2|Vàng".into())]);
        for &id in &ids {
            assert!(manager.data.account(id).unwrap().farm.is_none());
        }
        let panel = frame(&mut manager);
        click(&mut manager, visible_text(&panel, "Lưu danh sách bán").unwrap().center());
        let key = knight_client::market::NoiBan::Equipment.fields().stock;
        for &id in &ids {
            assert_eq!(manager.data.account(id).unwrap().farm.as_ref().and_then(|farm| farm.text(key)),
                Some("112|3.500|+2|Vàng"));
            let farm = manager.data.account(id).unwrap().farm.as_ref().unwrap();
            assert_eq!(farm.text(knight_client::market::STORE_NAME), Some("Đồ tốt"));
            assert_eq!(farm.text(knight_client::market::BUYER_NAME), Some("NguoiMua"));
        }
        drop(manager);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn forge_picker_adds_only_a_fresh_equipment_id_for_one_account() {
        use knight_client::market::{MonTrongTui, AnhTuiDo};
        let ctx = egui::Context::default();
        style(&ctx);
        let mut profile = CauHinhFarm::default();
        let now = Instant::now();
        let draw = |profile: &mut CauHinhFarm, received, multiple, events| ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(390.0, 800.0))),
            events, ..Default::default()
        }, |ctx| {
            let item = |id, category, name: &str| MonTrongTui {
                id, category, name: name.into(), quantity: 1, tier: 4, color: 0, locked: false,
            };
            let scan = process::QuetHanhTrang::Ready {
                snapshot: AnhTuiDo {
                    items: vec![item(42, 3, "Áo chiến binh"), item(21, 7, "Đá")],
                    ..Default::default()
                },
                received,
            };
            egui::CentralPanel::default().show(ctx, |ui| panels::enhance(ui, profile, Some(&scan), None, multiple));
        });
        let expired = draw(&mut profile, now - std::time::Duration::from_secs(31), false, Vec::new());
        assert!(visible_text(&expired, "Thêm").is_none());
        let multiple = draw(&mut profile, now, true, Vec::new());
        assert!(visible_text(&multiple, "Thêm đồ").is_none());
        let frame = draw(&mut profile, now, false, Vec::new());
        assert!(visible_text(&frame, "Đá").is_none());
        let pos = visible_text(&frame, "Thêm").unwrap().center();
        for pressed in [true, false] {
            draw(&mut profile, now, false, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
            }]);
        }
        assert_eq!(profile.text("enhance_queue"), Some("42|Áo chiến binh"));
    }

    #[test]
    fn farm_inventory_picker_saves_use_and_drop_separately() {
        use knight_client::market::{MonTuDong, QuyTacVatPham, AnhTuiDo};

        let ctx = egui::Context::default();
        style(&ctx);
        let now = Instant::now();
        let drink = QuyTacVatPham { name: "Kẹo sữa".into(), category: 4, level: 0, color: 0, tier: 0 };
        let coat = QuyTacVatPham { name: "Áo vải".into(), category: 3, level: 12, color: 1, tier: 0 };
        let scan = process::QuetHanhTrang::Ready {
            snapshot: AnhTuiDo {
                automation_items: vec![
                    MonTuDong { rule: drink.clone(), quantity: 2, usable: true, discardable: false },
                    MonTuDong { rule: coat.clone(), quantity: 1, usable: false, discardable: true },
                ],
                ..Default::default()
            },
            received: now,
        };
        let mut profile = CauHinhFarm::default();
        let draw = |profile: &mut CauHinhFarm, events| ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 1000.0))),
            events,
            ..Default::default()
        }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| panels::equipment(ui, profile, Some(&scan)));
        });
        let click = |profile: &mut CauHinhFarm, label| {
            let frame = draw(profile, Vec::new());
            let pos = visible_text(&frame, label).unwrap_or_else(|| panic!("missing {label}")).center();
            for pressed in [true, false] {
                draw(profile, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                }]);
            }
        };
        click(&mut profile, "Chọn đồ để dùng");
        click(&mut profile, "Kẹo sữa ×2");
        click(&mut profile, "Thêm món đã chọn");
        assert_eq!(profile.inventory_rules("use_items"), vec![drink]);
        click(&mut profile, "Chọn đồ để vứt");
        click(&mut profile, "Áo vải · Cấp 12 · xanh ×1");
        click(&mut profile, "Thêm món đã chọn");
        assert_eq!(profile.inventory_rules("drop_items"), vec![coat]);
    }

    #[test]
    fn vip_trade_controls_fit_and_save_only_the_selected_accounts_settings() {
        use knight_client::managed::{TRADE_REVIVE_MODE, HoiSinhBuon};

        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-trade-ui-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import("trade-first|example|Rồng Lửa|1\ntrade-second|example|Rồng Lửa|1", NhomAcc::FarmVip).unwrap();
        let mut farm = data.settings.farm.clone();
        farm.options.insert("trade_point".into(), "Vách đá cheo leo".into());
        farm.options.insert("trade_break_start".into(), "18:15".into());
        farm.options.insert("trade_break_end".into(), "20:30".into());
        farm.options.insert(TRADE_REVIVE_MODE.into(), (HoiSinhBuon::Gems as u8).into());
        farm.options.insert("trade_revive_seconds".into(), 12.into());
        farm.options.insert("trade_revive_home_seconds".into(), 4.into());
        farm.options.insert(HoiSinhBuon::Item.seconds_key().unwrap().into(), 6.into());
        data.accounts[0].farm = Some(farm);
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.mode = 1;
        manager.page = 0;
        manager.compact_tools = true;
        manager.selected.insert(ids[0]);
        for width in [550.0, 790.0, 1000.0] {
            let frame = draw_at(&mut manager, &ctx, width, 1250.0);
            for label in ["Vách đá cheo leo", "Thú buôn", "Hồi sinh khi buôn", "Về làng", "Tại chỗ bằng vật phẩm", "Tại chỗ bằng ngọc", "Saphia", "Ruby", "Kim cương", "Ngọc Trai Đen",
                "Nghỉ thêm từ", "Nghỉ thêm đến", "Thống kê buôn"]
            {
                assert!(visible_text(&frame, label).is_some(), "{label} is clipped at {width}");
            }
            let delay_labels = frame.shapes.iter().filter(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "giây")
            });
            assert_eq!(delay_labels.count(), 2);
        }
        for label in ["Bật Auto Buôn", "Tại chỗ bằng vật phẩm", "Bò vàng", "Voi vàng", "Ngọc Trai Đen"] {
            let frame = draw_at(&mut manager, &ctx, 790.0, 1250.0);
            let pos = visible_text(&frame, label).unwrap().center();
            for pressed in [true, false] {
                draw_with_input(&mut manager, &ctx, 790.0, 1250.0, vec![egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed,
                        modifiers: egui::Modifiers::NONE }]);
            }
        }
        let frame = draw_at(&mut manager, &ctx, 550.0, 1250.0);
        assert!(visible_text(&frame, "Cổng địa ngục").is_some());
        let saved = manager.data.account(ids[0]).unwrap().farm.as_ref().unwrap();
        assert!(saved.enabled("vip_Buôn"));
        assert_eq!(saved.number("trade_animal", 0), 3);
        assert_eq!(saved.options.get("trade_black_pearl").and_then(|value| value.as_bool()), Some(false));
        assert_eq!(saved.text("trade_point"), Some("Vách đá cheo leo"));
        assert!(saved.trade_revival() == Some(HoiSinhBuon::Item));
        assert_eq!(saved.trade_revive_seconds(HoiSinhBuon::Home), 0);
        assert_eq!(saved.trade_revive_seconds(HoiSinhBuon::Item), 6);
        assert_eq!(saved.trade_revive_seconds(HoiSinhBuon::Gems), 12);
        assert_eq!(saved.text("trade_break_start"), Some("18:15"));
        assert_eq!(saved.text("trade_break_end"), Some("20:30"));
        assert!(manager.data.account(ids[1]).unwrap().farm.is_none());
        drop(manager);
        let (_, saved) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert!(saved.account(ids[0]).unwrap().farm.as_ref().unwrap().enabled("vip_Buôn"));
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn market_picker_searches_the_snapshot_and_saves_multiple_priced_materials() {
        use knight_client::market::{self, MonTrongTui, AnhTuiDo, TenMon, NoiBan};
        let ctx = egui::Context::default();
        style(&ctx);
        let item = |id, name: &str| MonTrongTui {
            id, category: 7, name: name.into(), quantity: 8, tier: 0, color: 0, locked: false,
        };
        let scan = process::QuetHanhTrang::Ready {
            snapshot: AnhTuiDo { items: vec![item(68, "Thạch anh"), item(82, "Tinh tú")],
                tickets: 1, ..Default::default() },
            received: std::time::Instant::now(),
        };
        let mut profile = CauHinhFarm::default();
        profile.options.insert(market::VENUE.into(), 1.into());
        let draw = |profile: &mut CauHinhFarm, events| ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 800.0))),
            events, ..Default::default()
        }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| panels::market_panel(ui, profile, None, Some(&scan), None));
        });
        let click = |profile: &mut CauHinhFarm, label: &str| {
            let frame = draw(profile, Vec::new());
            let pos = visible_text(&frame, label).unwrap_or_else(|| panic!("missing {label}")).center();
            for pressed in [true, false] {
                let _ = draw(profile, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }]);
            }
        };
        click(&mut profile, "Chọn món trong hành trang");
        click(&mut profile, "Thạch anh ×8");
        click(&mut profile, "Tìm tên hoặc ID");
        let filtered = draw(&mut profile, vec![egui::Event::Text("#82".into())]);
        assert!(visible_text(&filtered, "Tinh tú ×8").is_some());
        assert!(visible_text(&filtered, "Thạch anh ×8").is_none());
        click(&mut profile, "Tinh tú ×8");
        click(&mut profile, "Xong");
        click(&mut profile, "Nhập giá cả lô");
        let _ = draw(&mut profile, vec![egui::Event::Text("5.300".into())]);
        click(&mut profile, "Thêm món đã chọn");
        let stock_key = NoiBan::Materials.fields().stock;
        assert!(profile.text(stock_key).is_none());
        click(&mut profile, "5300");
        let _ = draw(&mut profile, vec![egui::Event::Key {
            key: egui::Key::A, physical_key: None, pressed: true, repeat: false,
            modifiers: egui::Modifiers { ctrl: true, command: true, ..Default::default() },
        }, egui::Event::Text("6200".into())]);
        click(&mut profile, "Lưu danh sách bán");
        let rows = market::parse_listings(NoiBan::Materials, profile.text(stock_key).unwrap()).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(matches!(rows[0].item, TenMon::Id(68)));
        assert!(matches!(rows[1].item, TenMon::Id(82)));
        assert_eq!((rows[0].price, rows[0].quantity), (5300, 1));
        assert_eq!((rows[1].price, rows[1].quantity), (6200, 1));
    }

    #[test]
    fn farm_exp_options_share_a_row_and_edits_auto_save_for_selected_account() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root =
            std::env::temp_dir().join(format!("tdvps-test-auto-save-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data
            .import(
                "first|example|Rồng Lửa|1\nsecond|example|Rồng Lửa|1",
                NhomAcc::FarmVip,
            )
            .unwrap();
        let custom_route = "2-999|3|4|25:36";
        let mut farm = CauHinhFarm::default();
        for (key, value) in [
            ("route", custom_route.into()),
            ("saved_position", "Vịnh Caribe | 8 | 288:720".into()),
            ("saved_map_id", 73.into()),
            ("fog_position", "Làng Phủ Sương | 288:120".into()),
            ("fog_map_id", 127.into()),
        ] {
            farm.options.insert(key.into(), value);
        }
        data.accounts.iter_mut().find(|account| account.id == ids[0]).unwrap().farm = Some(farm);
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.apply_selection(ids[0], false);
        let output = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        let fire = visible_text(&output, "Lửa thiêng").unwrap();
        for label in ["Bình dầu", "Sách tri thức"] {
            let option = visible_text(&output, label).unwrap();
            assert!(
                (fire.center().y - option.center().y).abs() < 5.0,
                "{label} wraps to another row: {fire:?} {option:?}"
            );
        }
        let captcha = visible_text(&output, "Diệt Ma").unwrap();
        let materials = visible_text(&output, "Đóng nguyên liệu").unwrap();
        let stars = visible_text(&output, "Tinh tú").unwrap();
        assert!(captcha.min.y > materials.min.y);
        assert!((stars.center().y - captcha.center().y).abs() < 5.0);
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(icon)
                if icon.fill == GOLD
                    && (icon.rect.center().y - captcha.center().y).abs() < 5.0
                    && (0.0..=12.0).contains(&(captcha.left() - icon.rect.right())))
        }), "expected a gold checkbox beside the captcha label");

        let click_at = |manager: &mut QuanLyAcc, pos: egui::Pos2| {
            for pressed in [true, false] {
                draw_with_input(manager, &ctx, 890.0, 1200.0, vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                ]);
            }
        };
        let click = |manager: &mut QuanLyAcc, label: &str| {
            let output = draw_at(manager, &ctx, 890.0, 1200.0);
            click_at(manager, visible_text(&output, label).unwrap().center());
        };
        click(&mut manager, "Chống kẹt");
        click(&mut manager, "Khởi động an toàn");
        click(&mut manager, "Diệt Ma");
        manager.inner = 1;
        let output = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        assert!(!output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text)
                if text.galley.text().starts_with("Dán bảng Java") || text.galley.text() == custom_route)
        }));
        let top_button = |label| {
            output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some(text.visual_bounding_rect()),
                _ => None,
            }).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap()
        };
        let save = top_button("Lưu tọa độ hiện tại");
        let delete = top_button("Xóa bãi");
        assert!(save.right() < delete.left() && (save.center().y - delete.center().y).abs() < 2.0);
        click_at(&mut manager, delete.center());
        assert!(!manager.data.account(ids[0]).unwrap().farm.as_ref().unwrap().options.contains_key("saved_position"), "{}", manager.notice);
        drop(manager);
        let (store, edited) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let farm = edited.account(ids[0]).unwrap().farm.as_ref().unwrap();
        assert_eq!(farm.level_route(), custom_route);
        assert!(!farm.options.contains_key("saved_position"));
        assert!(!farm.options.contains_key("saved_map_id"));
        assert_eq!(farm.options["fog_position"], "Làng Phủ Sương | 288:120");
        assert_eq!(farm.options["fog_map_id"], 127);
        assert!(!show_window_on_captcha(farm));
        assert!(edited.account(ids[1]).unwrap().farm.is_none());
        let mut manager = QuanLyAcc::with_data(Some(store), edited, String::new());
        manager.apply_selection(ids[0], false);
        manager.inner = 1;
        click(&mut manager, "second");
        assert_eq!(manager.selected.first(), Some(&ids[1]));
        drop(manager);

        let (store, loaded) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let first = loaded.account(ids[0]).unwrap();
        assert_eq!(
            first
                .farm
                .as_ref()
                .unwrap()
                .options
                .get("anti_stall")
                .and_then(|v| v.as_bool()),
            Some(true),
        );
        let second = loaded.account(ids[1]).unwrap();
        assert!(second.farm.is_none());
        assert!(!loaded.settings.safe_start);
        assert!(loaded.settings.launch_timing(Some(first)).safe_start);
        assert!(!loaded.settings.launch_timing(Some(second)).safe_start);
        assert_eq!(first.delay_ms, None);
        assert_eq!(first.timeout_s, None);
        drop(store);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn selecting_a_range_and_toggling_rows_applies_only_edited_tool_settings() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-batch-settings-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import(
            "first|example|Rồng Lửa|1\nmiddle|example|Rồng Lửa|1\nthird|example|Rồng Lửa|1\nfourth|example|Rồng Lửa|1",
            NhomAcc::FarmVip,
        ).unwrap();
        let mut individual = CauHinhFarm { attack_range: 125, ..CauHinhFarm::default() };
        individual.options.insert("saved_position".into(), "Vịnh Caribe | 288:720".into());
        data.accounts[2].farm = Some(individual);
        data.accounts[2].timeout_s = Some(61);
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());

        let pointer = |manager: &mut QuanLyAcc, pos, pressed, modifiers| {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers,
                });
            }
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(890.0, 1200.0))),
                events,
                modifiers,
                ..Default::default()
            };
            ctx.run(input, |ctx| manager.draw(ctx))
        };
        let click = |manager: &mut QuanLyAcc, label: &str, modifiers| {
            let output = draw_at(manager, &ctx, 890.0, 1200.0);
            let pos = visible_text(&output, label).unwrap().center();
            let _ = pointer(manager, pos, Some(true), modifiers);
            pointer(manager, pos, Some(false), modifiers)
        };
        let normal = egui::Modifiers::NONE;
        let clicked = click(&mut manager, "first", normal);
        let first = visible_text(&clicked, "first").unwrap().center();
        assert!(visible_text(&clicked, "Đã chọn 1").is_some());
        assert!(clicked.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect)
                if rect.fill == rgb(51, 153, 255) && rect.rect.contains(first))
        }));
        let _ = click(&mut manager, "third", egui::Modifiers::SHIFT);
        assert!(manager.selected.iter().copied().eq(ids[..3].iter().copied()));
        let output = click(&mut manager, "fourth", normal);
        let middle = visible_text(&output, "middle").unwrap().center();
        let third = visible_text(&output, "third").unwrap().center();
        let status_x = visible_text(&output, "OFF").unwrap().center().x;
        let start = egui::pos2(status_x, third.y);
        let _ = pointer(&mut manager, start, Some(true), normal);
        assert_eq!(manager.selected.first(), Some(&ids[3]));
        let dragged = pointer(&mut manager, first, None, normal);
        assert!(manager.selected.iter().copied().eq(ids[..3].iter().copied()));
        assert!(visible_text(&dragged, "Đã chọn 3").is_some());
        assert!(visible_text(&dragged, "Chỉnh chung 3 tài khoản").is_some());
        let _ = pointer(&mut manager, middle, None, normal);
        assert!(manager.selected.iter().copied().eq(ids[1..3].iter().copied()));
        let _ = pointer(&mut manager, first, Some(false), normal);
        assert!(manager.selected.iter().copied().eq(ids[..3].iter().copied()));
        assert!(manager.data.account(ids[0]).unwrap().farm.is_none());
        let _ = click(&mut manager, "Chống kẹt", normal);
        let _ = click(&mut manager, "middle", egui::Modifiers::CTRL);
        assert!(manager.selected.iter().copied().eq([ids[0], ids[2]]));
        let _ = click(&mut manager, "Khởi động an toàn", normal);

        let output = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        let proxy = visible_text(&output, "Không dùng").unwrap().center();
        let mut menu = draw_with_input(&mut manager, &ctx, 890.0, 1200.0, vec![
            egui::Event::PointerMoved(proxy),
            egui::Event::PointerButton { pos: proxy, button: egui::PointerButton::Secondary, pressed: true, modifiers: normal },
            egui::Event::PointerButton { pos: proxy, button: egui::PointerButton::Secondary, pressed: false, modifiers: normal },
        ]);
        if visible_text(&menu, "Xoay vòng").is_none() {
            menu = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        }
        assert!(visible_text(&menu, "Xoay vòng").is_some());
        assert!(manager.selected.iter().copied().eq([ids[0], ids[2]]));

        drop(manager);
        let (store, loaded) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        for &id in &ids[..3] {
            assert!(loaded.account(id).unwrap().farm.as_ref().unwrap().enabled("anti_stall"));
        }
        assert_eq!(loaded.account(ids[0]).unwrap().safe_start, Some(true));
        assert_eq!(loaded.account(ids[1]).unwrap().safe_start, None);
        let third = loaded.account(ids[2]).unwrap();
        assert_eq!(third.safe_start, Some(true));
        assert_eq!(third.timeout_s, Some(61));
        let farm = third.farm.as_ref().unwrap();
        assert_eq!(farm.attack_range, 125);
        assert_eq!(farm.text("saved_position"), Some("Vịnh Caribe | 288:720"));
        assert!(loaded.account(ids[3]).unwrap().farm.is_none());
        assert_eq!(loaded.account(ids[3]).unwrap().safe_start, None);
        drop(store);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn dragging_account_rows_extends_selection_beyond_the_visible_rows() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut data = DuLieuQLTK::default();
        let names: Vec<_> = (1..=40).map(|row| format!("row-{row:02}")).collect();
        let input = names.iter().map(|name| format!("{name}|example|Rồng Lửa|1"))
            .collect::<Vec<_>>().join("\n");
        let ids = data.import(&input, NhomAcc::FarmVip).unwrap();
        let mut manager = QuanLyAcc::with_data(None, data, String::new());
        let frame = |manager: &mut QuanLyAcc| draw_at(manager, &ctx, 890.0, 590.0);
        let input = |manager: &mut QuanLyAcc, events| draw_with_input(manager, &ctx, 890.0, 590.0, events);
        let first = visible_text(&frame(&mut manager), &names[0]).unwrap().center();
        let _ = input(&mut manager, vec![egui::Event::PointerMoved(first), egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -300.0), modifiers: egui::Modifiers::NONE,
        }]);
        let mut scrolled = frame(&mut manager);
        for _ in 0..25 {
            scrolled = frame(&mut manager);
        }
        assert!(visible_text(&scrolled, &names[0]).is_none());
        let visible: Vec<_> = names.iter().enumerate().filter_map(|(index, name)|
            visible_text(&scrolled, name).map(|rect| (index, rect.center()))).collect();
        let (start, pos) = visible[1];
        let last_visible = visible.last().unwrap().0;
        let edge = egui::pos2(pos.x, visible_text(&scrolled, "40 tài khoản").unwrap().center().y);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
        };
        let _ = input(&mut manager, vec![egui::Event::PointerMoved(pos), button(pos, true)]);
        let _ = input(&mut manager, vec![egui::Event::PointerMoved(edge)]);
        for _ in 0..30 {
            let _ = frame(&mut manager);
        }
        let _ = input(&mut manager, vec![button(edge, false)]);
        assert_eq!(manager.selected.first(), Some(&ids[start]));
        assert!(manager.selected.contains(&ids[last_visible + 1]));
        assert!(manager.selected.iter().copied().eq(ids[start..start + manager.selected.len()].iter().copied()));
    }

    #[test]
    fn farm_panels_show_area_pet_and_mount_options() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        let attack = draw_at(&mut manager, &ctx, 890.0, 1800.0);
        for label in ["Né khu (ví dụ 2, 6)", "Khu Tự chọn (0 = tắt)", "Cài đặt khu 2"] {
            assert!(visible_text(&attack, label).is_some(), "missing {label}");
        }
        manager.inner = 3;
        let character = draw_at(&mut manager, &ctx, 890.0, 1800.0);
        for label in ["Chỉ đồ không khóa", "SM", "TT", "TL", "KL", "The", "B.hà", "Sữa", "Tự dùng", "Khác"] {
            assert!(visible_text(&character, label).is_some(), "missing {label}");
        }
    }

    #[test]
    fn character_panel_shows_map_picker_and_ten_levels_in_each_skill_branch() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        manager.inner = 3;
        let output = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        for label in ["Chọn map", "Giữ level", "Level mục tiêu", "% EXP mục tiêu",
            "Tự thoát khi đạt mốc", "Tinh thần", "Nhánh trái", "Nhánh phải"] {
            assert!(visible_text(&output, label).is_some(), "missing {label}");
        }
        let last_skills: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Skill 10" => Some(text.pos),
                _ => None,
            })
            .collect();
        assert_eq!(last_skills.len(), 2);
        assert!(last_skills[0].x < last_skills[1].x);
        assert!((last_skills[0].y - last_skills[1].y).abs() < 2.0);
    }

    #[test]
    fn level_hold_checkbox_applies_the_same_threshold_to_selected_accounts() {
        use knight_client::managed::{GiuCap, LEVEL_HOLD};

        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-level-hold-ui-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import("level-a|example|Rồng Lửa|1\nlevel-b|example|Rồng Lửa|1", NhomAcc::FarmVip).unwrap();
        let hold = GiuCap { enabled: false, level: 70, exp_tenths: 955 };
        data.settings.farm.options.insert(LEVEL_HOLD.into(), serde_json::json!(hold));
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.inner = 3;
        manager.selected.extend(ids.iter().copied());

        let output = draw_at(&mut manager, &ctx, 890.0, 1050.0);
        assert!(visible_text(&output, "95,5%").is_some());
        let pos = visible_text(&output, "Tự thoát khi đạt mốc").unwrap().center();
        for pressed in [true, false] {
            let _ = draw_with_input(&mut manager, &ctx, 890.0, 1050.0, vec![
                egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        for id in ids {
            let saved = manager.data.account(id).unwrap().farm.as_ref().unwrap().level_hold();
            assert_eq!(saved, GiuCap { enabled: true, ..hold });
        }
        drop(manager);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn new_character_checkbox_saves_under_farm_for_the_selected_accounts() {
        use knight_client::managed::{AUTO_CREATE_CHARACTER, NEW_CHARACTER_NAME};

        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-new-character-ui-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import(
            "new-a|example|Rồng Lửa|1\nnew-b|example|Rồng Lửa|1\nnew-c|example|Rồng Lửa|1",
            NhomAcc::FarmVip,
        ).unwrap();
        for (&id, name) in ids.iter().zip(["TanBinh01", "TanBinh02", "TanBinh03"]) {
            let mut farm = data.settings.farm.clone();
            farm.options.insert(NEW_CHARACTER_NAME.into(), name.into());
            data.accounts.iter_mut().find(|account| account.id == id).unwrap().farm = Some(farm);
        }
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.inner = 3;
        manager.selected.extend(ids[..2].iter().copied());

        let output = draw_at(&mut manager, &ctx, 890.0, 1050.0);
        let pos = visible_text(&output, "Tự tạo nhân vật và làm chính tuyến").unwrap().center();
        for pressed in [true, false] {
            let _ = draw_with_input(&mut manager, &ctx, 890.0, 1050.0, vec![
                egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        for (i, &id) in ids.iter().enumerate() {
            let farm = manager.data.account(id).unwrap().farm.as_ref().unwrap();
            let name = format!("TanBinh0{}", i + 1);
            assert_eq!(farm.enabled(AUTO_CREATE_CHARACTER), i < 2);
            assert_eq!(farm.new_character_name(), Some(name.as_str()));
        }
        drop(manager);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn batch_character_names_follow_table_order_and_are_persisted_per_account() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-batch-names-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data.import(
            "nick-a|fixture|Rồng Lửa|1\nnick-b|fixture|Rồng Lửa|2\nnick-c|fixture|Rồng Lửa|1",
            NhomAcc::FarmVip,
        ).unwrap();
        data.accounts.swap(0, 1);
        let mut farm = data.settings.farm.clone();
        farm.options.insert(knight_client::managed::AUTO_CREATE_CHARACTER.into(), true.into());
        data.accounts.iter_mut().find(|account| account.id == ids[0]).unwrap().farm = Some(farm);
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.inner = 3;
        manager.selected.extend(ids[..2].iter().copied());
        manager.character_name_draft = (manager.selected.clone(), "TenThuB\nTenThuA".into());
        let frame = draw_at(&mut manager, &ctx, 890.0, 1050.0);
        let pos = visible_text(&frame, "Gán tên").unwrap().center();
        for pressed in [true, false] {
            draw_with_input(&mut manager, &ctx, 890.0, 1050.0, vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE },
            ]);
        }
        assert_eq!(manager.data.account(ids[0]).unwrap().farm.as_ref().unwrap().new_character_name(), Some("TenThuA"));
        assert_eq!(manager.data.account(ids[1]).unwrap().farm.as_ref().unwrap().new_character_name(), Some("TenThuB"));
        assert!(manager.data.account(ids[2]).unwrap().farm.is_none());
        drop(manager);
        let (store, data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert_eq!(data.account(ids[0]).unwrap().farm.as_ref().unwrap().new_character_name(), Some("TenThuA"));
        assert_eq!(data.account(ids[1]).unwrap().slot, 2);
        drop(store);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn switching_farm_and_vip_keeps_the_selected_accounts_and_range_anchor() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut data = DuLieuQLTK::default();
        let ids = data.import(
            "nick-a|fixture|Rồng Lửa|1\nnick-b|fixture|Rồng Lửa|2",
            NhomAcc::FarmVip,
        ).unwrap();
        data.import("nick-pro|fixture|Rồng Lửa|1", NhomAcc::Pro).unwrap();
        let mut manager = QuanLyAcc::with_data(None, data, String::new());
        manager.apply_selection(ids[0], false);
        manager.apply_selection(ids[1], true);
        let selected = manager.selected.clone();

        let click = |manager: &mut QuanLyAcc, label| {
            let frame = draw_at(manager, &ctx, 890.0, 590.0);
            let pos = visible_text(&frame, label).unwrap().center();
            for pressed in [true, false] {
                draw_with_input(manager, &ctx, 890.0, 590.0, vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        };
        for (label, mode) in [("Tool VIP", 1), ("Tool Farm", 0)] {
            click(&mut manager, label);
            assert_eq!(manager.mode, mode);
            assert_eq!(manager.selected, selected);
            assert_eq!(manager.selection_anchor, Some(ids[1]));
            let frame = draw_at(&mut manager, &ctx, 890.0, 590.0);
            assert!(visible_text(&frame, "Chỉnh chung 2 tài khoản").is_some());
        }

        click(&mut manager, "Tool Pro");
        assert_eq!(manager.mode, 2);
        assert!(manager.selected.is_empty());
        assert_eq!(manager.selection_anchor, None);
    }

    #[test]
    fn farm_combat_checkbox_labels_stay_on_one_line_as_the_pane_resizes() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        for width in [890.0, 990.0, 1030.0, 1080.0, 1140.0, 1210.0, 1360.0] {
            let frame = draw_at(&mut manager, &ctx, width, 640.0);
            let labels = ["Đánh xa", "Đổi mục tiêu quái liên tục", "Chống kẹt"];
            let disciple = visible_text(&frame, "Up Đệ tử").unwrap();
            for label in labels {
                assert!(frame.shapes.iter().any(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else { return false };
                    let rect = text.visual_bounding_rect();
                    text.galley.text() == label && text.galley.rows.len() == 1 && !text.galley.elided
                        && shape.clip_rect.expand(1.0).contains_rect(rect)
                        && rect.max.x < width - 14.0 && rect.max.y < disciple.min.y
                }), "'{label}' wraps or is clipped at window width {width}");
            }
        }
    }

    #[test]
    fn resized_layout_keeps_navigation_visible_without_profile_buttons() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut data = DuLieuQLTK::default();
        data.accounts.push(TaiKhoan {
            id: 1,
            username: "account-with-a-very-long-display-name@example.invalid".into(),
            server: "Thiên Hà (New)".into(),
            ..Default::default()
        });
        let mut manager = QuanLyAcc::with_data(None, data, "Sẵn sàng".into());
        let wide = draw_at(&mut manager, &ctx, 890.0, 590.0);
        let proxy = visible_text(&wide, "Proxy").expect("account table fits wide layout");
        let view = visible_text(&wide, "Xem").expect("view column heading is visible");
        assert!(
            !wide.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.rect.width() < 55.0 && rect.rect.contains_rect(view))
            }),
            "the view heading should have no frame or fill"
        );
        let farm = visible_text(&wide, "Tool Farm").expect("tools fit wide layout");
        assert!(proxy.max.x < farm.min.x);
        let table_title = visible_text(&wide, "Danh sách tài khoản").unwrap();
        assert!(
            (table_title.center().y - farm.center().y).abs() < 6.0,
            "panels start on different rows: {table_title:?}, {farm:?}"
        );
        assert!(visible_text(&wide, "Cường hóa").is_some());
        assert!(visible_text(&wide, "1 tài khoản").is_some());
        assert!(visible_text(&wide, "Tiến Đạt VPS").is_none());
        assert!(visible_text(&wide, "Tổng acc").is_some());
        assert!(visible_text(&wide, "Vị trí").is_some());
        assert!(visible_text(&wide, "Vàng/h").is_some());
        let attack = visible_text(&wide, "Tự đánh").expect("attack checkbox is visible");
        let disciple = visible_text(&wide, "Up Đệ tử").expect("disciple checkbox is visible");
        let mode = visible_text(&wide, "Farm theo cấp").expect("farm mode is visible");
        let zone = visible_text(&wide, "Đổi khu ít người").expect("zone mode is visible");
        assert!(attack.max.x < mode.min.x);
        assert!((mode.min.x - zone.min.x).abs() < 2.0, "dropdowns are misaligned");
        assert!(
            (attack.center().y - mode.center().y).abs() < 3.0,
            "attack={attack:?}, mode={mode:?}"
        );
        let startup = visible_text(&wide, "Khởi động").expect("startup group fits");
        for label in ["Đánh xa", "Tầm đánh (px)", "Chống kẹt"] {
            let rect = visible_text(&wide, label).unwrap_or_else(|| panic!("{label} is clipped"));
            assert!(
                rect.min.y > mode.max.y && rect.max.y < disciple.min.y,
                "{label} should be above the disciple checkbox: {rect:?}"
            );
        }
        assert!(disciple.max.y < startup.min.y);
        assert!((disciple.min.x - attack.min.x).abs() < 2.0);
        let tall = draw_at(&mut manager, &ctx, 890.0, 1050.0);
        let startup = visible_text(&tall, "Khởi động").unwrap();
        let next_group = visible_text(&tall, "Cài đặt khu 2").expect("zone 2 group fits in a taller window");
        for label in ["Delay mở tab (ms)", "Timeout (s)"] {
            let rect = visible_text(&tall, label).unwrap_or_else(|| panic!("{label} is clipped"));
            assert!(rect.min.y > startup.max.y && rect.max.y < next_group.min.y);
        }

        for label in ["Lưu mặc định", "Lưu cho nick"] {
            assert!(
                visible_text(&wide, label).is_none(),
                "{label} in main window"
            );
        }

        let accounts = draw_at(&mut manager, &ctx, 550.0, 410.0);
        assert!(visible_text(&accounts, "Công cụ").is_some());
        assert!(visible_text(&accounts, "Proxy").is_some());
        assert!(visible_text(&accounts, "Xem").is_some());
        assert!(visible_text(&accounts, "Tool Farm").is_none());

        manager.compact_tools = true;
        let tools = draw_at(&mut manager, &ctx, 550.0, 410.0);
        for label in ["Tool Farm", "Nhân Vật", "Up Đệ tử"] {
            let rect = visible_text(&tools, label).unwrap_or_else(|| panic!("{label} is clipped"));
            assert!(rect.max.y < 410.0, "{label} is outside the viewport");
        }
        assert!(visible_text(&tools, "Danh sách tài khoản").is_none());
        let range = visible_text(&tools, "Tầm đánh (px)").unwrap();
        assert!(range.max.y < visible_text(&tools, "Up Đệ tử").unwrap().min.y);
        assert!(visible_text(&tools, "Lưu mặc định").is_none());
        assert!(visible_text(&tools, "Lưu cho nick").is_none());

        manager.dialog = Some(HopThoaiQLTK::Settings {
            draft: Box::new(manager.data.settings.clone()),
            error: String::new(),
            advanced: false,
        });
        let _ = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let settings = draw_at(&mut manager, &ctx, 550.0, 410.0);
        for label in [
            "Nền đen",
            "Giản lược",
            "Khởi động ẩn",
            "MultiTab",
            "Size tab",
        ] {
            assert!(
                visible_text(&settings, label).is_some(),
                "{label} missing in settings"
            );
        }
        for label in [
            "Lưu mặc định",
            "Lưu cho nick",
            "Đường dẫn client Knight",
            "knight_client.exe cạnh Tiến Đạt VPS",
        ] {
            assert!(
                visible_text(&settings, label).is_none(),
                "{label} in settings"
            );
        }
    }

    #[test]
    fn account_and_proxy_forms_fit_the_small_window() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        manager.add_dialog();
        let _ = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let account = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let server = visible_text(&account, "Server").unwrap();
        let slot = visible_text(&account, "Slot").unwrap();
        let bulk = visible_text(&account, "TK|MK|Server|Slot (1–3) · Bỏ qua cột dư").unwrap();
        let submit = visible_text(&account, "Thêm vào lưới").unwrap();
        assert!(server.bottom() < slot.top());
        assert!(slot.bottom() < bulk.top());
        assert!(bulk.bottom() < submit.top());

        if let Some(HopThoaiQLTK::Account { account, .. }) = &mut manager.dialog {
            account.id = 1;
        }
        let _ = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let edit = draw_at(&mut manager, &ctx, 550.0, 410.0);
        assert!(visible_text(&edit, "Sửa nick Farm").is_some());
        assert!(visible_text(&edit, "Lưu thay đổi").is_some());
        assert!(visible_text(&edit, "TK|MK|Server|Slot (1–3) · Bỏ qua cột dư").is_none());

        manager.proxy_dialog();
        if let Some(HopThoaiQLTK::Proxy { text, .. }) = &mut manager.dialog {
            *text = "192.0.2.12:1080\n192.0.2.13:1080".into();
        }
        manager
            .proxy_results
            .insert("192.0.2.12:1080".into(), super::super::KiemTraProxy::Live(17));
        manager.proxy_results.insert(
            "192.0.2.13:1080".into(),
            super::super::KiemTraProxy::Rejected("SOCKS5 từ chối".into()),
        );
        let _ = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let proxy = draw_at(&mut manager, &ctx, 550.0, 410.0);
        for label in [
            "Tổng: 2 proxy  |  Live: 1  |  Die: 0  |  Lỗi: 1",
            "Live",
            "Lỗi xác thực",
            "Kiểm tra tất cả",
            "Lưu kho Proxy",
        ] {
            assert!(
                visible_text(&proxy, label).is_some(),
                "{label} clipped in Proxy"
            );
        }
        let check = visible_text(&proxy, "Kiểm tra tất cả").unwrap();
        let status = visible_text(&proxy, "Trạng thái").unwrap();
        assert!(check.bottom() < status.top());
    }

    #[test]
    fn schedules_keep_the_hour_fields_visible_and_save_only_account_edits() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-test-schedules-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let [id] = data.import("schedule|example|Rồng Lửa|1", NhomAcc::FarmVip).unwrap()[..] else {
            panic!("fixture account missing");
        };
        let mut farm = knight_client::managed::CauHinhFarm::default();
        farm.options.insert("dungeon_start".into(), "6:30".into());
        farm.options.insert("dungeon_end".into(), "22:45".into());
        farm.options.insert("daily_hour".into(), "12:20".into());
        farm.options.insert("battle_zone".into(), 3.into());
        let account = data.accounts.iter_mut().find(|account| account.id == id).unwrap();
        account.farm = Some(farm);
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.apply_selection(id, false);
        manager.page = 1;

        let click = |manager: &mut QuanLyAcc, label: &str| {
            let frame = draw_at(manager, &ctx, 890.0, 590.0);
            let pos = visible_text(&frame, label).unwrap_or_else(|| panic!("missing {label}")).center();
            let mut events = vec![egui::Event::PointerMoved(pos)];
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = draw_with_input(manager, &ctx, 890.0, 590.0, events);
        };
        click(&mut manager, "06");
        click(&mut manager, "03");
        click(&mut manager, "Theo giờ");
        click(&mut manager, "Theo lượt");
        let locked = draw_at(&mut manager, &ctx, 890.0, 590.0);
        for label in ["Bắt đầu (HH:mm)", "Kết thúc (HH:mm)", "03", "22"] {
            assert!(visible_text(&locked, label).is_some(), "{label} hidden in count mode");
        }
        click(&mut manager, "03");
        let still_locked = draw_at(&mut manager, &ctx, 890.0, 590.0);
        assert!(visible_text(&still_locked, "08").is_none(), "locked hours opened");

        manager.page = 5;
        let attendance = draw_at(&mut manager, &ctx, 890.0, 590.0);
        for label in ["Từ (HH:mm)", "Đến (HH:mm)", "Ngày chạy", "T2", "CN"] {
            assert!(visible_text(&attendance, label).is_some(), "missing {label}");
        }
        click(&mut manager, "T3");
        manager.mode = 1;
        manager.page = 3;
        manager.compact_tools = true;
        let before_viewing = std::fs::read(root.join("accounts.dat")).unwrap();
        let _ = draw_at(&mut manager, &ctx, 890.0, 590.0);
        let registration = "Bật Auto Chiến Trường";
        for width in [550.0, SPLIT_MIN_WIDTH, 890.0] {
            let battlefield = draw_at(&mut manager, &ctx, width, 590.0);
            for label in [
                registration, "Giờ đăng ký", "20:45", "Auto đánh nhà chính",
                "Auto ưu tiên Xà nữ", "Tầm đánh (px)", "Khu chỉ định", "Đổi khu",
                "Không đổi khu", "Thống kê NL CT", "Nhật ký Chiến Trường", "Lịch đăng ký",
            ] {
                assert!(visible_text(&battlefield, label).is_some(), "{label} clipped at width {width}");
            }
            let range = visible_text(&battlefield, "Tầm đánh (px)").unwrap();
            let zone = visible_text(&battlefield, "Khu chỉ định").unwrap();
            assert!((range.center().y - zone.center().y).abs() < 2.0);
            assert!(range.right() < zone.left());
            assert!(visible_text(&battlefield, "Ngày chạy").is_none());
        }
        assert_eq!(std::fs::read(root.join("accounts.dat")).unwrap(), before_viewing);
        click(&mut manager, registration);
        click(&mut manager, "Auto đánh nhà chính");
        click(&mut manager, "Auto ưu tiên Xà nữ");
        click(&mut manager, "Không đổi khu");
        let zone_choices = draw_at(&mut manager, &ctx, 890.0, 590.0);
        assert!(visible_text(&zone_choices, "Khu ít người").is_some());
        click(&mut manager, "Khu chỉ định");
        click(&mut manager, "20:45");
        let hours = draw_at(&mut manager, &ctx, 890.0, 590.0);
        assert!(visible_text(&hours, "20:46").is_some(), "registration times did not open");
        click(&mut manager, "20:46");
        click(&mut manager, "Lịch đăng ký");
        let _ = draw_at(&mut manager, &ctx, 890.0, 590.0);
        click(&mut manager, "T2");
        drop(manager);

        let (store, data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let saved = &data.account(id).unwrap().farm.as_ref().unwrap().options;
        assert_eq!(saved["dungeon_mode"], 1);
        assert_eq!(saved["dungeon_start"], "03:30");
        assert_eq!(saved["dungeon_end"], "22:45");
        assert_eq!(saved["daily_hour"], "12:20");
        assert_eq!(saved["daily_days"], serde_json::json!([1, 3, 4, 5, 6, 7]));
        assert_eq!(saved["vip_Chiến Trường"], true);
        assert_eq!(saved["battle_attack_house"], true);
        assert_eq!(saved["battle_prioritize_xa_nu"], true);
        assert_eq!(saved["battle_zone_mode"], 1);
        assert_eq!(saved["battle_hour"], "20:46");
        assert_eq!(saved["battle_days"], serde_json::json!([1, 2, 4, 6]));
        assert!(!saved.contains_key("battle_auto_register"));
        assert!(!saved.contains_key("battle_auto_enter"));
        assert_eq!(saved["battle_zone"], 3, "preserve legacy account data");
        assert!(data.settings.farm.options.is_empty());
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ct_thong_ke_cong_cac_chong_nguyen_lieu_trong_tui() {
        use knight_client::market::{MonTrongTui, AnhTuiDo};
        use super::super::process::QuetHanhTrang;

        let ctx = egui::Context::default();
        style(&ctx);
        let items = [(7, "Da rắn", 2), (7, "Da rắn", 3), (7, "Chân kỳ đà", 6),
            (7, "Tinh tú", 20), (3, "Da rắn", 1)].into_iter().enumerate()
            .map(|(id, (category, name, quantity))| MonTrongTui {
                id: id as i16, category, name: name.into(), quantity, tier: 0, color: 0, locked: false,
            }).collect();
        let scan = QuetHanhTrang::Ready {
            snapshot: AnhTuiDo { items, ..AnhTuiDo::default() },
            received: Instant::now(),
        };
        let mut profile = CauHinhFarm::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(350.0, 1000.0))),
            ..Default::default()
        };
        let page = ctx.run(input.clone(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = panels::battlefield(ui, &mut profile, Some(&scan), None);
            });
        });
        assert!(visible_text(&page, "Thống kê NL CT").is_some());
        assert!(visible_text(&page, "Tổng trong hành trang · 11").is_none());
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                panels::battlefield_materials(ui, Some(&scan));
            });
        });
        assert!(visible_text(&output, "Tổng trong hành trang · 11").is_some());
        assert!(visible_text(&output, "Tinh tú").is_none());
        assert!(profile.options.is_empty());
    }

    #[test]
    fn ct_nhat_ky_doc_ket_qua_trong_ngay_cua_nick_dang_chon() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let root = std::env::temp_dir().join(format!("qltk-battle-log-{}", std::process::id()));
        let nick = root.join("rms").join("17");
        std::fs::create_dir_all(&nick).unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
        let previous_day = now - 86_400_000;
        std::fs::write(nick.join("knight-diagnostics.log"), format!(
            "{previous_day} pid=1 ct registration result=Rejected submitted=true saved=true\n\
             {now} pid=1 area changed cmd=51\n\
             {now} pid=1 ct registration started retry=false\n\
             {now} pid=1 ct registration result=Registered submitted=true saved=true\n"
        )).unwrap();
        let entries = read_battle_log(&root, 17);
        assert_eq!(entries.iter().map(|entry| entry.ket_qua).collect::<Vec<_>>(), [
            "Đã đăng ký", "Bắt đầu đăng ký",
        ]);
        assert!(read_battle_log(&root, 18).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn settings_controls_stay_put_when_advanced_options_open() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
        manager.dialog = Some(HopThoaiQLTK::Settings {
            draft: Box::new(manager.data.settings.clone()),
            error: String::new(),
            advanced: false,
        });
        let _ = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let compact = draw_at(&mut manager, &ctx, 550.0, 410.0);
        let Some(HopThoaiQLTK::Settings { advanced, .. }) = &mut manager.dialog else {
            panic!("settings closed without input");
        };
        *advanced = true;
        for _ in 0..3 {
            let expanded = draw_at(&mut manager, &ctx, 550.0, 410.0);
            assert!(visible_text(&expanded, "Khôi phục phiên khi mở QLTK").is_some());
            for label in ["Nền đen", "MultiTab", "Size tab"] {
                assert_eq!(
                    visible_text(&expanded, label).unwrap(),
                    visible_text(&compact, label).unwrap(),
                    "{label} moved when settings expanded",
                );
            }
        }
    }

    #[test]
    fn settings_frame_does_not_move_between_repaints_at_windows_display_scales() {
        for scale in [1.25, 1.5, 1.75] {
            for physical_width in [900.0, 901.0, 1112.0, 1113.0, 1537.0] {
                if physical_width / scale < 550.0 {
                    continue;
                }
                let ctx = egui::Context::default();
                style(&ctx);
                let mut manager = QuanLyAcc::with_data(None, DuLieuQLTK::default(), String::new());
                manager.dialog = Some(HopThoaiQLTK::Settings {
                    draft: Box::new(manager.data.settings.clone()),
                    error: String::new(),
                    advanced: false,
                });
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(physical_width / scale, 741.0 / scale),
                    )),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let settings_id = egui::Id::new(("qltk-dialog", "Cài đặt"));
                let mut last = None;
                for _ in 0..10 {
                    let frame = ctx.run(input.clone(), |ctx| manager.draw(ctx));
                    let Some(label) = visible_text(&frame, "Nền đen") else {
                        continue;
                    };
                    let area = egui::AreaState::load(&ctx, settings_id).unwrap().rect();
                    if let Some(previous) = last {
                        assert_eq!((area, label), previous, "scale={scale}, width={physical_width}");
                    }
                    last = Some((area, label));
                }
                let (area, label) = last.expect("settings never rendered");
                if scale == 1.25 && physical_width == 1113.0 {
                    let root = std::env::temp_dir().join(format!("tdvps-test-settings-dpi-{}", std::process::id()));
                    let (store, _) = KhoTaiKhoan::open_at(root.clone()).unwrap();
                    manager.store = Some(store);
                    for control in ["Không giới hạn", "X20", "Nền đen"] {
                        let frame = ctx.run(input.clone(), |ctx| manager.draw(ctx));
                        let pos = visible_text(&frame, control).unwrap().center();
                        let mut click = input.clone();
                        click.events.push(egui::Event::PointerMoved(pos));
                        for pressed in [true, false] {
                            click.events.push(egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: egui::Modifiers::NONE,
                            });
                        }
                        let _ = ctx.run(click, |ctx| manager.draw(ctx));
                        let frame = ctx.run(input.clone(), |ctx| manager.draw(ctx));
                        assert_eq!(visible_text(&frame, "Nền đen"), Some(label));
                        assert_eq!(egui::AreaState::load(&ctx, settings_id).unwrap().rect(), area);
                    }
                    assert_eq!(manager.data.settings.multi_tab, Some(20));
                    assert!(manager.data.settings.black);
                    drop(manager);
                    std::fs::remove_dir_all(root).unwrap();
                }
            }
        }
    }

    #[test]
    fn saving_proxies_keeps_the_dialog_open_and_populates_the_results_table() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-test-proxy-save-{}", std::process::id()));
        let (store, data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.proxy_dialog();
        let Some(HopThoaiQLTK::Proxy { text, .. }) = &mut manager.dialog else {
            panic!("proxy dialog did not open");
        };
        *text = "127.0.0.1:1080".into();
        let _ = draw_at(&mut manager, &ctx, 890.0, 590.0);
        let before = draw_at(&mut manager, &ctx, 890.0, 590.0);
        let pos = visible_text(&before, "Lưu kho Proxy").unwrap().center();
        let mut events = vec![egui::Event::PointerMoved(pos)];
        for pressed in [true, false] {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = draw_with_input(&mut manager, &ctx, 890.0, 590.0, events);
        let after = draw_at(&mut manager, &ctx, 890.0, 590.0);
        assert!(matches!(&manager.dialog, Some(HopThoaiQLTK::Proxy { text, saved: true, .. }) if text == "127.0.0.1:1080"));
        assert!(visible_text(&after, "Chưa kiểm tra").is_some());
        assert_eq!(visible_text(&before, "Trạng thái"), visible_text(&after, "Trạng thái"));
        drop(manager);
        let (store, data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert_eq!(data.proxies[0].endpoint(), "127.0.0.1:1080");
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn diet_ma_checkbox_is_saved_and_restored_independently_per_account() {
        let ctx = egui::Context::default();
        style(&ctx);
        let root = std::env::temp_dir().join(format!("tdvps-test-diet-ma-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        let ids = data
            .import(
                "acc1|secret|Rồng Lửa|1\nacc2|secret|Rồng Lửa|1",
                NhomAcc::FarmVip,
            )
            .unwrap();
        store.save(&data).unwrap();
        let mut manager = QuanLyAcc::with_data(Some(store), data, String::new());
        manager.apply_selection(ids[0], false);
        let output = draw_at(&mut manager, &ctx, 890.0, 1200.0);
        let pos = visible_text(&output, "Diệt Ma").unwrap().center();
        let mut events = vec![egui::Event::PointerMoved(pos)];
        for pressed in [true, false] {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = draw_with_input(&mut manager, &ctx, 890.0, 1200.0, events);
        drop(manager);

        let (store, reloaded) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert!(!show_window_on_captcha(
            reloaded.account(ids[0]).unwrap().farm.as_ref().unwrap()
        ));
        assert!(show_window_on_captcha(
            reloaded
                .account(ids[1])
                .unwrap()
                .farm
                .as_ref()
                .unwrap_or(&reloaded.settings.farm)
        ));
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }
}
