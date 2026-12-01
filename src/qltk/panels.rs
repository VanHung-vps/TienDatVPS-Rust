use std::collections::BTreeSet;
use std::time::Duration;

use eframe::egui::{self, Align, CornerRadius, Layout, Stroke, Ui};
use knight_client::boss::{self, VaiTro, DISCIPLE, DOUBAR_BOSSES, MAIN, LichBoss};
use knight_client::managed::{format_exp, DongDiemDanh, NhanVat, CauHinhFarm, BATTLE_REGISTRATION_FEE, FARM_MOUNTS, LEVEL_HOLD, MAX_LEVEL};
use knight_client::managed::{BATTLE_ENABLED, BATTLE_HOUSE, BATTLE_MATERIALS, BATTLE_RANGE, BATTLE_XA_NU, BATTLE_ZONE, BATTLE_ZONE_MODE};
use knight_client::managed::{valid_character_name, AUTO_CREATE_CHARACTER, CHARACTER_CLASSES, NEW_CHARACTER_CLASS, NEW_CHARACTER_NAME};
use knight_client::managed::{
    FARM_DISCIPLE, FARM_MINES, MINE_DESTINATION,
    forge_item_name, forge_queue_entry, lottery_reward_index, LOTTERY_EVENT_REWARDS, LOTTERY_NORMAL_REWARDS,
    HoiSinhBuon, TRADE_ENABLED, TRADE_REVIVE_MODE, TRADE_REVIVE_MAX_SECONDS,
};
use knight_client::map_catalog::{is_world_destination, world_map_name};
use knight_client::market::{self, MonTuDong, MonTrongTui, QuyTacVatPham, TenMon, LichSuBan, NoiBan, KetLuan};

use super::app::{
    rgb,
    view::{strong, CONTROL, EDGE, GOLD, GOLD_EDGE, PANEL, STEP},
};
use super::model::{show_window_on_captcha, GioMoTab, SHOW_WINDOW_ON_CAPTCHA};
use super::process::QuetHanhTrang;

pub const MODES: [&str; 3] = ["Tool Farm", "Tool VIP", "Tool Pro"];
pub const FARM_TABS: [&str; 6] = ["Farm", "Phó bản", "Cường hóa", "Mở ly", "Khu mua bán", "Điểm danh"];
pub const INNER: [&str; 4] = ["Tự đánh", "Tọa độ", "Trang bị", "Nhân Vật"];
pub const VIP: [&str; 6] = [
    "Buôn",
    "Bảo hộ",
    "Cướp",
    "Chiến Trường",
    "Săn Boss",
    "Cường hóa",
];
pub const PRO: [&str; 5] = [
    "Phó bản VIP",
    "NV Hàng Ngày",
    "Nhiệm vụ bang",
    "Gom Vàng",
    "Cày Clone",
];

pub fn card(ui: &mut Ui, title: &str, draw: impl FnOnce(&mut Ui)) {
    let fill = rgb(219, 232, 245);
    let caption = strong(title, 12.0).color(rgb(38, 73, 104));
    let galley = egui::WidgetText::from(caption).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        ui.available_width() - 22.0,
        egui::TextStyle::Body,
    );
    ui.add_space(8.0);
    let start = ui.next_widget_position();
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(6)
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 11,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            draw(ui);
        });
    let title_pos = start + egui::vec2(12.0, 0.0);
    let mask_start = title_pos - egui::vec2(4.0, 0.0);
    let half = galley.size().y / 2.0;
    let mask = egui::vec2(galley.size().x + 8.0, half);
    ui.painter().rect_filled(
        egui::Rect::from_min_size(mask_start - egui::vec2(0.0, half), mask),
        0,
        PANEL,
    );
    ui.painter()
        .rect_filled(egui::Rect::from_min_size(mask_start, mask), 0, fill);
    ui.painter()
        .galley(title_pos - egui::vec2(0.0, half), galley, rgb(38, 73, 104));
}

fn field(ui: &mut Ui, input_width: f32, label: impl FnOnce(&mut Ui), draw: impl FnOnce(&mut Ui)) {
    let height = ui.spacing().interact_size.y;
    let label_width = (ui.available_width() - input_width - ui.spacing().item_spacing.x).max(0.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            [label_width, height].into(),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(label_width);
                label(ui);
            },
        );
        draw(ui);
    });
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(text).truncate());
}

pub fn integer<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
) {
    let width = 72.0;
    field(
        ui,
        width,
        |ui| field_label(ui, label),
        |ui| stepper(ui, width, value, range, 1.0),
    );
}

pub(super) fn stepper<T: egui::emath::Numeric>(
    ui: &mut Ui,
    width: f32,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    step: f64,
) {
    let min = range.start().to_f64();
    let max = range.end().to_f64();
    let height = ui.spacing().interact_size.y;
    let button_width = if width < 95.0 { 17.0 } else { 21.0 };
    egui::Frame::new()
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(5)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().interact_size = egui::vec2(0.0, height - 2.0);
            ui.spacing_mut().button_padding = egui::vec2(2.0, 0.0);
            ui.horizontal(|ui| {
                let end = |sign, radius| {
                    egui::Button::new(sign)
                        .fill(STEP)
                        .stroke(Stroke::NONE)
                        .corner_radius(radius)
                };
                let left = CornerRadius {
                    nw: 4,
                    ne: 0,
                    sw: 4,
                    se: 0,
                };
                let right = CornerRadius {
                    nw: 0,
                    ne: 4,
                    sw: 0,
                    se: 4,
                };
                if ui
                    .add_sized([button_width, height - 2.0], end("−", left))
                    .clicked()
                {
                    *value = T::from_f64((value.to_f64() - step).clamp(min, max));
                }
                ui.scope(|ui| {
                    let widgets = &mut ui.visuals_mut().widgets;
                    for widget in [
                        &mut widgets.inactive,
                        &mut widgets.hovered,
                        &mut widgets.active,
                    ] {
                        widget.bg_stroke = Stroke::NONE;
                        widget.corner_radius = CornerRadius::ZERO;
                    }
                    ui.add_sized(
                        [width - 2.0 * button_width - 2.0, height - 2.0],
                        egui::DragValue::new(value).range(range).clamp_existing_to_range(false).speed(step),
                    );
                });
                if ui
                    .add_sized([button_width, height - 2.0], end("+", right))
                    .clicked()
                {
                    *value = T::from_f64((value.to_f64() + step).clamp(min, max));
                }
            });
        });
}

pub fn choice(ui: &mut Ui, key: &str, label: &str, value: &mut usize, labels: &[&str]) {
    choice_row(ui, key, |ui| field_label(ui, label), value, labels);
}

fn option_width(ui: &Ui) -> f32 {
    (ui.available_width() * 0.54).clamp(124.0, 174.0)
}

fn choice_row(
    ui: &mut Ui,
    key: &str,
    label: impl FnOnce(&mut Ui),
    value: &mut usize,
    labels: &[&str],
) {
    if *value >= labels.len() {
        *value = 0;
    }
    let width = option_width(ui);
    field(ui, width, label, |ui| {
        egui::ComboBox::from_id_salt(key)
            .width(width)
            .truncate()
            .selected_text(labels[*value])
            .show_ui(ui, |ui| {
                for (i, name) in labels.iter().enumerate() {
                    ui.selectable_value(value, i, *name);
                }
            });
    });
}

fn flag(
    ui: &mut Ui,
    farm: &mut CauHinhFarm,
    key: &str,
    label: impl Into<egui::RichText>,
) -> egui::Response {
    flag_with_default(ui, farm, key, label, false)
}

fn flag_with_default(
    ui: &mut Ui,
    farm: &mut CauHinhFarm,
    key: &str,
    label: impl Into<egui::RichText>,
    default: bool,
) -> egui::Response {
    let mut enabled = farm
        .options
        .get(key)
        .and_then(|v| v.as_bool())
        .unwrap_or(default);
    let label: egui::RichText = label.into();
    let response = check(ui, &mut enabled, label);
    if response.changed() {
        farm.options.insert(key.into(), enabled.into());
    }
    response
}

fn check(ui: &mut Ui, enabled: &mut bool, label: impl Into<egui::WidgetText>) -> egui::Response {
    ui.scope(|ui| {
        if *enabled {
            let widgets = &mut ui.visuals_mut().widgets;
            for widget in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                widget.bg_fill = GOLD;
                widget.bg_stroke = Stroke::new(1.0_f32, GOLD_EDGE);
            }
        }
        ui.checkbox(enabled, label)
    })
    .inner
}
fn number(ui: &mut Ui, farm: &mut CauHinhFarm, key: &str, label: &str, default: i32, max: i32) {
    let mut value = farm
        .options
        .get(key)
        .and_then(|v| v.as_i64())
        .map(|v| v as i32)
        .unwrap_or(default);
    let previous = value;
    integer(ui, label, &mut value, 0..=max);
    if previous != value {
        farm.options.insert(key.into(), value.into());
    }
}

fn select(ui: &mut Ui, farm: &mut CauHinhFarm, key: &str, label: &str, options: &[&str]) {
    select_row(ui, farm, key, |ui, _| field_label(ui, label), options);
}

fn select_row(
    ui: &mut Ui,
    farm: &mut CauHinhFarm,
    key: &str,
    label: impl FnOnce(&mut Ui, &mut CauHinhFarm),
    options: &[&str],
) {
    let mut value = farm
        .options
        .get(key)
        .and_then(|v| v.as_u64())
        .unwrap_or_default() as usize;
    let previous = value;
    choice_row(ui, key, |ui| label(ui, farm), &mut value, options);
    if value != previous {
        farm.options.insert(key.into(), value.into());
    }
}

fn text(ui: &mut Ui, farm: &mut CauHinhFarm, key: &str, label: &str, lines: usize) {
    let mut value = farm
        .options
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    if !label.is_empty() {
        ui.label(label);
    }
    let response = if lines > 1 {
        ui.add(
            egui::TextEdit::multiline(&mut value)
                .id_salt(key)
                .desired_rows(lines)
                .desired_width(f32::INFINITY),
        )
    } else {
        ui.add(
            egui::TextEdit::singleline(&mut value)
                .id_salt(key)
                .desired_width(f32::INFINITY),
        )
    };
    if response.changed() {
        farm.options.insert(key.into(), value.into());
    }
}

fn clock_component(ui: &mut Ui, label: &str, value: &mut Option<u8>, limit: u8) {
    egui::ComboBox::from_id_salt(label)
        .width(59.0)
        .height(210.0)
        .selected_text(value.map_or_else(|| label.to_owned(), |value| format!("{value:02}")))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, "—");
            for part in 0..limit {
                ui.selectable_value(value, Some(part), format!("{part:02}"));
            }
        })
        .response
        .on_hover_text(label);
}

fn parse_clock(value: &str) -> Option<(u8, u8)> {
    let (hour, minute) = value.trim().split_once(':')?;
    let hour: u8 = hour.parse().ok()?;
    let minute: u8 = minute.parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn clock(ui: &mut Ui, profile: &mut CauHinhFarm, key: &str, label: &str) {
    let stored = profile.options.get(key).and_then(|value| value.as_str());
    let (mut hour, mut minute) = stored
        .and_then(parse_clock)
        .map_or((None, None), |(hour, minute)| (Some(hour), Some(minute)));
    let previous = (hour, minute);
    ui.push_id(key, |ui| {
        field(ui, 135.0, |ui| field_label(ui, label), |ui| {
            clock_component(ui, "Giờ", &mut hour, 24);
            ui.label(":");
            clock_component(ui, "Phút", &mut minute, 60);
        });
    });
    if (hour, minute) != previous {
        let value = if (previous.0.is_some() && hour.is_none())
            || (previous.1.is_some() && minute.is_none())
        {
            String::new()
        } else {
            format!("{:02}:{:02}", hour.unwrap_or(0), minute.unwrap_or(0))
        };
        profile.options.insert(key.into(), value.into());
    }
}

pub(super) fn attendance(ui: &mut Ui, profile: &mut CauHinhFarm, log: Option<&[DongDiemDanh]>) {
    const DAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
    card(ui, "Điểm danh tự động", |ui| {
        flag(ui, profile, "daily_enabled", "Bật điểm danh tự động");
        clock(ui, profile, "daily_hour", "Từ (HH:mm)");
        clock(ui, profile, "daily_end", "Đến (HH:mm)");
        ui.label("Ngày chạy");
        let saved_days = profile.options.get("daily_days").and_then(|value| value.as_array());
        let mut days = std::array::from_fn::<_, 7, _>(|index| {
            saved_days.is_none_or(|saved| saved.iter().any(|day| day.as_u64() == Some(index as u64 + 1)))
        });
        let previous = days;
        ui.horizontal_wrapped(|ui| {
            for (name, selected) in DAYS.into_iter().zip(&mut days) {
                if ui.selectable_label(*selected, name).clicked() {
                    *selected = !*selected;
                }
            }
        });
        if previous != days {
            profile.options.insert(
                "daily_days".into(),
                serde_json::Value::Array(days.into_iter().enumerate()
                    .filter(|(_, selected)| *selected)
                    .map(|(index, _)| (index + 1).into())
                    .collect()),
            );
        }
    });
    card(ui, "Nhật ký điểm danh", |ui| {
        let Some(entries) = log else {
            ui.label("Chọn một tài khoản để xem nhật ký.");
            return;
        };
        if entries.is_empty() {
            ui.label("Chưa có lượt điểm danh.");
        }
        for entry in entries {
            let date = entry.day;
            let time = entry.minute;
            ui.label(strong(
                format!("{:02}/{:02}/{} {:02}:{:02} · {}", date % 100, date / 100 % 100, date / 10_000,
                    time / 60, time % 60, entry.character), 11.0,
            ));
            if let Some(rank) = entry.rank {
                ui.label(format!("Hạng {rank} · {}", entry.result));
            } else {
                ui.label(&entry.result);
            }
            ui.separator();
        }
    });
}

pub(super) struct TenNhanVat<'a> {
    pub selected: usize,
    pub draft: &'a mut String,
    pub submitted: Option<Vec<String>>,
}

pub fn render(
    ui: &mut Ui,
    mode: usize,
    page: usize,
    inner: usize,
    profile: &mut CauHinhFarm,
    timing: &mut GioMoTab,
    character: Option<&NhanVat>,
    names: &mut TenNhanVat<'_>,
    inventory_scan: Option<&QuetHanhTrang>,
    inventory_action: &mut Option<ThaoTacGianHang>,
) -> Option<String> {
    if mode == 2 {
        pro(ui, page, profile, timing);
        return None;
    }
    let tab = if mode == 0 {
        FARM_TABS[page]
    } else {
        VIP[page]
    };
    match tab {
        "Farm" => match inner {
            0 => attack(ui, profile, timing, character),
            1 => location(ui, profile, character, names.selected > 1),
            2 => *inventory_action = equipment(ui, profile, inventory_scan),
            _ => return character_panel(ui, profile, character, names),
        },
        "Phó bản" => dungeon(ui, profile, character),
        "Cường hóa" => { enhance(ui, profile, None, None, false); }
        "Mở ly" => lottery(ui, profile, None),
        _ => vip(ui, tab, profile),
    }
    None
}

fn attack(ui: &mut Ui, profile: &mut CauHinhFarm, timing: &mut GioMoTab, character: Option<&NhanVat>) {
    card(ui, "Tự đánh & đổi khu", |ui| {
        let width = option_width(ui);
        select_row(
            ui,
            profile,
            "farm_mode",
            |ui, profile| {
                check(ui, &mut profile.attack, "Tự đánh");
            },
            &[
                "Farm theo cấp",
                "Farm theo bãi đã lưu",
                "Farm làng phủ sương",
                "Farm mỏ ngọc",
            ],
        );
        let previous = profile.farm_zone_choice();
        let mut choice = previous;
        choice_row(
            ui,
            "zone_choice",
            |ui| {
                flag(ui, profile, "zone", "Đổi khu")
                    .on_hover_text("Bật để farm tự chuyển khu theo chế độ đã chọn. Đổi khu theo cài đặt lấy khu trong cấu hình bãi.");
            },
            &mut choice,
            &["Đổi khu ít người", "Đổi khu theo cài đặt", "Khu Tự chọn"],
        );
        if choice != previous {
            profile.options.insert("zone_choice".into(), choice.into());
        }
        field(
            ui,
            width,
            |ui| field_label(ui, "Né khu (ví dụ 2, 6)"),
            |ui| text(ui, profile, "zone_avoid", "", 1),
        );
        if ui.available_width() >= 430.0 {
            ui.columns(2, |columns| {
                number(&mut columns[0], profile, "zone_fixed", "Khu Tự chọn (0 = tắt)", 0, 127);
                integer(&mut columns[1], "Tầm đánh (px)", &mut profile.attack_range, 30..=500);
            });
        } else {
            number(ui, profile, "zone_fixed", "Khu Tự chọn (0 = tắt)", 0, 127);
            integer(ui, "Tầm đánh (px)", &mut profile.attack_range, 30..=500);
        }
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (key, label, hint) in [
                ("ranged_attack", "Đánh xa", None),
                ("rotate_targets", "Đổi mục tiêu quái liên tục", Some("Tự đánh luân phiên các quái hợp lệ trong tầm farm theo từng lượt đánh.")),
                ("anti_stall", "Chống kẹt", None),
            ] {
                let text = egui::WidgetText::from(label).into_galley(
                    ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body,
                );
                let spacing = ui.spacing();
                let width = (text.size().x + spacing.icon_width + spacing.icon_spacing).ceil();
                // Reserve the complete checkbox before laying it out so a wrap moves it as one unit.
                ui.allocate_ui_with_layout(
                    egui::vec2(width, spacing.interact_size.y), Layout::left_to_right(Align::Center), |ui| {
                        let response = flag(ui, profile, key, label);
                        if let Some(hint) = hint {
                            response.on_hover_text(hint);
                        }
                    },
                );
            }
        });
        flag(ui, profile, FARM_DISCIPLE, "Up Đệ tử")
            .on_hover_text("Áp dụng khi Farm theo cấp hoặc theo bãi đã lưu. Vé luyện đệ tử dùng trong game.");
    });
    card(ui, "Khởi động", |ui| {
        let width = option_width(ui);
        field(
            ui,
            width,
            |ui| field_label(ui, "Delay mở tab (ms)"),
            |ui| {
                stepper(ui, width, &mut timing.delay_ms, 500..=60_000, 100.0);
            },
        );
        field(
            ui,
            width,
            |ui| {
                check(ui, &mut timing.safe_start, "Khởi động an toàn");
            },
            |ui| {
                let label_width = 57.0;
                ui.add_sized(
                    [label_width, ui.spacing().interact_size.y],
                    egui::Label::new(egui::RichText::new("Timeout (s)").size(11.0)).truncate(),
                );
                stepper(
                    ui,
                    width - label_width - ui.spacing().item_spacing.x,
                    &mut timing.timeout_s,
                    15..=120,
                    1.0,
                );
            },
        );
    });
    card(ui, "Cài đặt khu 2", |ui| {
        select(
            ui,
            profile,
            "zone2",
            "Chế độ vào",
            &["Tắt", "Dùng vé", "Dùng ngọc", "Dùng vé và ngọc"],
        );
        let mut limit = profile.zone2_limit();
        integer(ui, "Số lượt", &mut limit, 1..=99);
        if limit != profile.zone2_limit() {
            profile.options.insert("zone2_count".into(), limit.into());
        }
        ui.horizontal(|ui| {
            let count = character.map_or(0, |active| active.zone2_entered);
            ui.label(format!("Đã đi {count}/{limit} lượt"));
            if ui.button("Đặt lại").clicked() {
                let reset = profile.number("zone2_reset", 0).wrapping_add(1);
                profile.options.insert("zone2_reset".into(), reset.into());
            }
        });
    });
    card(ui, "Tự bơm HP/MP", |ui| {
        check(ui, &mut profile.heal, "Tự bơm HP/MP");
        ui.columns(2, |columns| {
            integer(&mut columns[0], "HP (%)", &mut profile.hp, 10..=90);
            integer(&mut columns[1], "MP (%)", &mut profile.mp, 10..=90);
        });
    });
    card(ui, "Tự mua HP/MP", |ui| {
        flag(ui, profile, "auto_buy", "Tự mua HP/MP");
        ui.columns(2, |columns| {
            number(&mut columns[0], profile, "buy_hp_left", "HP còn", 10, 999);
            number(&mut columns[0], profile, "buy_mp_left", "MP còn", 10, 999);
            number(&mut columns[1], profile, "buy_hp", "Mua HP", 100, 999);
            number(&mut columns[1], profile, "buy_mp", "Mua MP", 100, 999);
        });
    });
    card(ui, "Tăng Exp", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().icon_width = 13.0;
            for (key, label) in [
                ("fire", "Lửa thiêng"),
                ("oil", "Bình dầu"),
                ("book", "Sách tri thức"),
            ] {
                flag(ui, profile, key, egui::RichText::new(label).size(12.0));
            }
        });
    });
    card(ui, "Lọc quái", |ui| {
        text(
            ui,
            profile,
            "prefer",
            "Tên quái ưu tiên, cách nhau bằng dấu phẩy",
            1,
        );
        text(
            ui,
            profile,
            "ignore",
            "Tên quái bỏ qua, cách nhau bằng dấu phẩy",
            1,
        );
    });
    card(ui, "Kỹ năng bị động", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (i, buff) in profile.buffs.iter_mut().enumerate() {
                check(ui, buff, format!("Buff {}", i + 1));
            }
        });
    });
    card(ui, "Đóng nguyên liệu", |ui| {
        ui.horizontal_wrapped(|ui| {
            flag(ui, profile, "medal", "Mề đay trắng");
            flag(ui, profile, "stars", "Tinh tú");
            let mut enabled = show_window_on_captcha(profile);
            if check(ui, &mut enabled, "Diệt Ma")
                .on_hover_text("Dùng Thánh giá nếu ma còn sau 30 giây. Mở game nếu cần nhập mã.")
                .changed()
            {
                profile.options.insert(SHOW_WINDOW_ON_CAPTCHA.into(), enabled.into());
            }
        });
    });
}

fn location(ui: &mut Ui, profile: &mut CauHinhFarm, character: Option<&NhanVat>, multiple: bool) {
    if multiple {
        ui.label("Chọn một tài khoản để lưu hoặc xóa bãi.");
    }
    for (key, title, ticket) in [
        ("saved", "Farm theo bãi đã lưu", None),
        ("fog", "Farm làng phủ sương", Some("dùng ngọc")),
        ("mine", "Farm mỏ ngọc", Some("dùng vàng")),
    ] {
        if multiple && ticket.is_none() { continue; }
        card(ui, title, |ui| {
            let mut mine = profile.mine_choice();
            if key == "mine" {
                let previous = mine;
                choice(ui, MINE_DESTINATION, "Khu mỏ", &mut mine, &FARM_MINES.map(|(_, name)| name));
                if mine != previous {
                    profile.options.insert(MINE_DESTINATION.into(), FARM_MINES[mine].0.into());
                }
            }
            if let Some(currency) = ticket {
                flag(
                    ui,
                    profile,
                    &format!("{key}_ticket"),
                    &format!("Tự mua vé khi hết ({currency})"),
                );
                number(ui, profile, &format!("{key}_count"), "Số vé mỗi lần", 1, 99);
            }
            if multiple {
                return;
            }
            let position_key = format!("{key}_position");
            let map_id_key = format!("{key}_map_id");
            if let Some(last) = profile.options.get(&position_key).and_then(|v| v.as_str()) {
                ui.label(last);
            }
            let character = character.filter(|character| {
                key != "mine" || character.map_id == Some(FARM_MINES[mine].0)
            });
            ui.horizontal(|ui| {
                let save = ui.add_enabled(character.is_some(), egui::Button::new("Lưu tọa độ hiện tại"));
                if let Some(character) = character.filter(|_| save.clicked()) {
                    let area = character.area.map_or_else(String::new, |area| format!(" | {area}"));
                    let position = format!("{}{area} | {}:{}", character.map, character.x, character.y);
                    if let Some(map_id) = character.map_id.filter(|&id| id >= 0) {
                        profile.options.insert(map_id_key.clone(), map_id.into());
                    } else {
                        profile.options.remove(&map_id_key);
                    }
                    profile.options.insert(position_key.clone(), position.into());
                }
                let has_spot = profile.options.contains_key(&position_key)
                    || profile.options.contains_key(&map_id_key);
                if ui.add_enabled(has_spot, egui::Button::new("Xóa bãi")).clicked() {
                    profile.options.remove(&position_key);
                    profile.options.remove(&map_id_key);
                }
            });
        });
    }
}

pub(super) fn equipment(ui: &mut Ui, profile: &mut CauHinhFarm, scan: Option<&QuetHanhTrang>) -> Option<ThaoTacGianHang> {
    card(ui, "Tự mặc trang bị", |ui| {
        flag(ui, profile, "equip", "Tự mặc đồ tốt nhất theo cấp")
            .on_hover_text("Chọn đồ đúng hệ và đủ cấp. Cùng cấp thì ưu tiên màu và mức cường hóa cao hơn.");
        ui.collapsing("Giới hạn theo tên", |ui| {
            flag(ui, profile, "equip_limit_names", "Chỉ mặc đồ trong danh sách");
            if profile.enabled("equip_limit_names") {
                text(ui, profile, "equip_names", "Mỗi tên trang bị một dòng", 2);
            }
        });
    });
    card(ui, "Tự bán đồ rác", |ui| {
        flag(ui, profile, "sell", "Tự bán đồ rác (Farm / Phó bản)");
        number(ui, profile, "bag_space", "Ô túi trống dưới", 5, 100);
        number(ui, profile, "sell_delay", "Delay bán (ms)", 1000, 60_000);
        number(ui, profile, "sell_level", "Cường hóa ≤", 2, 20);
        select(
            ui,
            profile,
            "sell_lock",
            "Trạng thái đồ",
            &["Chỉ không khóa", "Chỉ đã khóa", "Cả hai"],
        );
        text(
            ui,
            profile,
            "sell_keep",
            "Tên đồ giữ lại, cách nhau bằng dấu phẩy",
            2,
        );
    });
    card(ui, "Hút đồ theo màu", |ui| {
        check(ui, &mut profile.loot, "Auto Hút Đồ")
            .on_hover_text("Yêu cầu nhặt đồ đủ điều kiện trên toàn bản đồ của khu hiện tại khi máy chủ báo có đồ.");
        let mut color = (profile.loot_color.clamp(-1, 4) + 1) as usize;
        let previous = color;
        choice(
            ui,
            "loot-color",
            "Chất lượng",
            &mut color,
            &[
                "Không nhặt trang bị",
                "Từ đồ trắng",
                "Từ đồ xanh",
                "Từ đồ vàng",
                "Từ đồ tím",
                "Từ đồ cam",
            ],
        );
        if color != previous { profile.loot_color = color as i8 - 1; }
    });
    card(ui, "Nhặt ưu tiên theo tên", |ui| {
        flag(ui, profile, "loot_priority", "Auto Nhặt ưu tiên");
        text(
            ui,
            profile,
            "loot_names",
            "Tên vật phẩm, cách nhau bằng dấu phẩy",
            2,
        );
    });
    let scan_requested = ui.horizontal(|ui| {
        let can_scan = scan.is_some_and(|state| !matches!(state, QuetHanhTrang::Waiting { .. }));
        let scan_requested = ui.add_enabled(can_scan, egui::Button::new("Quét hành trang"))
            .on_disabled_hover_text("Chọn một tài khoản đang trong game.").clicked();
        match scan {
            Some(QuetHanhTrang::Waiting { .. }) => { ui.label("Đang đọc hành trang…"); }
            Some(QuetHanhTrang::Error(message)) => { ui.label(message); }
            _ => {}
        }
        scan_requested
    }).inner;
    let items = match scan {
        Some(QuetHanhTrang::Ready { snapshot, .. }) => Some(snapshot.automation_items.as_slice()),
        _ => None,
    };
    for (key, title, label) in [
        ("use", "Tự động sử dụng vật phẩm", "Auto Dùng"),
        ("drop", "Tự động vứt vật phẩm", "Auto Vứt"),
    ] {
        card(ui, title, |ui| {
            flag(ui, profile, key, label);
            number(
                ui,
                profile,
                &format!("{key}_delay"),
                "Delay (ms)",
                3000,
                if key == "use" { 600_000 } else { 60_000 },
            );
            automation_item_picker(ui, profile, key, items);
            ui.collapsing("Nhập tên thủ công", |ui| {
                text(ui, profile, &format!("{key}_list"), "Mỗi món đồ một dòng", 2);
            });
        });
    }
    scan_requested.then_some(ThaoTacGianHang::Scan)
}

#[derive(Clone, Default)]
struct ChonTuHanhTrang {
    search: String,
    picked: BTreeSet<QuyTacVatPham>,
}

fn automation_item_picker(ui: &mut Ui, profile: &mut CauHinhFarm, key: &str, items: Option<&[MonTuDong]>) {
    let option = format!("{key}_items");
    let mut saved = profile.inventory_rules(&option);
    let mut changed = false;
    if let Some(items) = items {
        let options: Vec<_> = items.iter().filter(|item| {
            (if key == "use" { item.usable } else { item.discardable }) && !saved.contains(&item.rule)
        }).collect();
        let id = ui.make_persistent_id((&option, "picker"));
        let mut draft = ui.data(|data| data.get_temp::<ChonTuHanhTrang>(id)).unwrap_or_default();
        draft.picked.retain(|rule| options.iter().any(|item| &item.rule == rule));
        let title = if draft.picked.is_empty() {
            if key == "use" { "Chọn đồ để dùng" } else { "Chọn đồ để vứt" }.to_owned()
        } else {
            format!("Đã chọn {} món", draft.picked.len())
        };
        if options.is_empty() {
            ui.label("Hành trang hết món phù hợp để thêm.");
        } else {
            egui::ComboBox::from_id_salt(id).width(ui.available_width()).height(170.0).truncate()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(title).show_ui(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut draft.search).hint_text("Tìm tên vật phẩm"));
                    let search = knight_client::fold_vietnamese(&draft.search);
                    for item in options.iter().filter(|item| knight_client::fold_vietnamese(&item.rule.name).contains(&search)) {
                        let mut checked = draft.picked.contains(&item.rule);
                        let label = format!("{} ×{}", inventory_rule_title(&item.rule), item.quantity);
                        if check(ui, &mut checked, label).changed() {
                            if checked { draft.picked.insert(item.rule.clone()); }
                            else { draft.picked.remove(&item.rule); }
                        }
                    }
                    if ui.add_enabled(!draft.picked.is_empty(), egui::Button::new("Thêm món đã chọn")).clicked() {
                        saved.extend(std::mem::take(&mut draft.picked));
                        changed = true;
                        ui.close();
                    }
                });
        }
        ui.data_mut(|data| data.insert_temp(id, draft));
    }
    if !saved.is_empty() {
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt((&option, "saved")).max_height(112.0).show(ui, |ui| {
            for (index, rule) in saved.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("Xóa").clicked() { remove = Some(index); }
                    ui.label(inventory_rule_title(rule));
                });
            }
        });
        if let Some(index) = remove {
            saved.remove(index);
            changed = true;
        }
    }
    if changed {
        profile.options.insert(option, serde_json::json!(saved));
    }
}

fn inventory_rule_title(rule: &QuyTacVatPham) -> String {
    match rule.category {
        3 => {
            let color = usize::try_from(rule.color).ok()
                .and_then(|color| ["trắng", "xanh", "vàng", "tím", "cam"].get(color))
                .copied().unwrap_or("khác");
            format!("{} · Cấp {} · {}", rule.name, rule.level, color)
        }
        7 => format!("{} · Nguyên liệu", rule.name),
        _ => rule.name.clone(),
    }
}

fn character_panel(
    ui: &mut Ui,
    profile: &mut CauHinhFarm,
    character: Option<&NhanVat>,
    names: &mut TenNhanVat<'_>,
) -> Option<String> {
    let mut move_to = None;
    card(ui, "Di chuyển", |ui| {
        if names.selected > 1 {
            ui.label("Chọn một tài khoản để di chuyển.");
            return;
        }
        let mut destination = profile
            .options
            .get("move_map")
            .and_then(|v| v.as_str())
            .filter(|name| is_world_destination(name))
            .unwrap_or_default()
            .to_owned();
        let exits = character.map_or(&[][..], |value| value.map_exits.as_slice());
        ui.label("Map đích");
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 91.0).max(100.0);
            egui::ComboBox::from_id_salt("move_map")
                .width(width)
                .height(270.0)
                .truncate()
                .selected_text(if destination.is_empty() {
                    "Chọn map"
                } else {
                    destination.as_str()
                })
                .show_ui(ui, |ui| {
                    let filter_id = ui.id().with("map_search");
                    let mut query = ui
                        .data_mut(|data| data.get_temp::<String>(filter_id))
                        .unwrap_or_default();
                    if ui
                        .add(egui::TextEdit::singleline(&mut query).hint_text("Tìm map"))
                        .changed()
                    {
                        ui.data_mut(|data| data.insert_temp(filter_id, query.clone()));
                    }
                    let query = query.trim().to_lowercase();
                    for map in exits
                        .iter()
                        .filter(|name| is_world_destination(name) && name.to_lowercase().contains(&query))
                    {
                        ui.selectable_value(
                            &mut destination,
                            map.clone(),
                            format!("{map} · có cổng nối"),
                        );
                    }
                    ui.separator();
                    for map in (0..=136).filter_map(world_map_name)
                        .filter(|name| name.to_lowercase().contains(&query))
                    {
                        if !exits.iter().any(|exit| exit == map) {
                            ui.selectable_value(&mut destination, map.to_owned(), map);
                        }
                    }
                });
            if ui
                .add_enabled(character.is_some() && !destination.is_empty(), egui::Button::new("Di chuyển"))
                .on_disabled_hover_text("Mở nhân vật và chọn map đích.")
                .clicked()
            {
                move_to = Some(destination.clone());
            }
        });
        if !destination.is_empty()
            && profile.options.get("move_map").and_then(|v| v.as_str()) != Some(&destination)
        {
            profile
                .options
                .insert("move_map".into(), destination.into());
        }
    });
    card(ui, "Tạo nhân vật mới", |ui| {
        flag(ui, profile, AUTO_CREATE_CHARACTER, "Tự tạo nhân vật và làm chính tuyến");
        if profile.enabled(AUTO_CREATE_CHARACTER) {
            if names.selected > 1 {
                ui.add(egui::TextEdit::multiline(names.draft)
                    .id_salt("batch character names")
                    .hint_text("Mỗi dòng một tên, theo thứ tự trong bảng")
                    .desired_rows(3).desired_width(f32::INFINITY));
                let list: Vec<_> = names.draft
                    .split(['\n', ',']).map(str::trim)
                    .filter(|name| !name.is_empty()).collect();
                let ready = list.len() == names.selected && list.iter().all(|name| valid_character_name(name));
                ui.horizontal(|ui| {
                    if ui.add_enabled(ready, egui::Button::new("Gán tên")).clicked() {
                        names.submitted = Some(list.iter().map(|name| (*name).to_owned()).collect());
                    }
                    ui.small(format!("{}/{} tên", list.len(), names.selected))
                        .on_hover_text("Tên gồm 6–12 chữ không dấu hoặc chữ số.");
                });
            } else {
                let mut name = profile.text(NEW_CHARACTER_NAME).unwrap_or_default().to_owned();
                let previous = name.clone();
                market_name_field(ui, "Tên nhân vật", &mut name, "6–12 chữ hoặc số");
                if name != previous {
                    profile.options.insert(NEW_CHARACTER_NAME.into(), name.into());
                }
            }
            select(ui, profile, NEW_CHARACTER_CLASS, "Hệ nhân vật", &CHARACTER_CLASSES);
        }
    });
    card(ui, "Giữ level", |ui| {
        let saved = profile.level_hold();
        let mut hold = saved;
        ui.add_enabled_ui(!hold.enabled, |ui| {
            integer(ui, "Level mục tiêu", &mut hold.level, 0..=MAX_LEVEL);
            let mut percent = f64::from(hold.exp_tenths) / 10.0;
            field(ui, 72.0, |ui| field_label(ui, "% EXP mục tiêu"), |ui| {
                ui.add_sized([72.0, ui.spacing().interact_size.y], egui::DragValue::new(&mut percent)
                    .range(0.0..=100.0).speed(0.1).fixed_decimals(1).suffix("%")
                    .custom_formatter(|value, _| format!("{value:.1}").replace('.', ","))
                    .custom_parser(|text| text.replace(',', ".").parse().ok()));
            });
            hold.exp_tenths = (percent * 10.0).round() as u16;
        }).response.on_disabled_hover_text("Tắt Giữ level để sửa mốc.");
        ui.add_enabled_ui(hold.level > 0, |ui| {
            check(ui, &mut hold.enabled, "Tự thoát khi đạt mốc");
        }).response.on_disabled_hover_text("Đặt level mục tiêu từ 1 trở lên.");
        if let Some(character) = character {
            let exp = character.exp_tenths.map_or_else(String::new, |value| format!(" · {} EXP", format_exp(value)));
            ui.small(format!("Hiện tại · Level {}{exp}", character.level));
        }
        if hold != saved {
            profile.options.insert(LEVEL_HOLD.into(), serde_json::json!(hold));
        }
    });
    card(ui, "Hồi sinh", |ui| {
        select(
            ui,
            profile,
            "revive_mode",
            "Chế độ",
            &["Tắt", "Về làng", "Tại chỗ"],
        );
        number(ui, profile, "revive_delay", "Chờ dùng vật phẩm (giây)", 1, 300);
        ui.label("Bị Đồ sát: dùng vàng sau 10 giây.");
    });
    card(ui, "Hiển thị", |ui| {
        flag(ui, profile, "hide_name", "Ẩn tên");
    });
    card(ui, "Tiềm năng / Kỹ năng", |ui| {
        let mut stat = profile.potential_stat_index();
        let previous = stat;
        choice_row(
            ui,
            "potential_stat",
            |ui| {
                flag(
                    ui,
                    profile,
                    "potential",
                    egui::RichText::new("Tự cộng tiềm năng").size(12.0),
                );
            },
            &mut stat,
            &["Tinh thần", "Sức mạnh", "Thể lực", "Khéo léo"],
        );
        if stat != previous {
            profile.options.insert("potential_stat".into(), stat.into());
        }
        flag(ui, profile, "hotkeys", "Tự động gán skill")
            .on_hover_text("Gán kỹ năng đã học vào phím tắt. Tự bơm HP/MP dùng thuốc trong túi.");
        flag(ui, profile, "skills", "Tự cộng kỹ năng");
        ui.separator();
        ui.columns(2, |columns| {
            for (column, (branch, heading)) in columns
                .iter_mut()
                .zip([("left", "Nhánh trái"), ("right", "Nhánh phải")])
            {
                column.vertical_centered(|ui| {
                    ui.strong(heading);
                });
                for slot in 1..=10 {
                    let key = format!("skill_{branch}_{slot}");
                    let mut target = profile
                        .options
                        .get(&key)
                        .and_then(|v| v.as_u64())
                        .unwrap_or_default()
                        .min(99) as u8;
                    let previous = target;
                    let width = 68.0;
                    field(
                        column,
                        width,
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("Skill {slot}")).size(11.0),
                                )
                                .truncate(),
                            );
                        },
                        |ui| stepper(ui, width, &mut target, 0..=99, 1.0),
                    );
                    if target != previous {
                        profile.options.insert(key, target.into());
                    }
                }
            }
        });
    });
    card(ui, "Auto Cho Pet Ăn", |ui| {
        flag(ui, profile, "pet", "Auto Cho Pet Ăn");
        select(
            ui,
            profile,
            "pet_threshold",
            "Ngưỡng",
            &["50%", "60%", "70%", "80%", "90%"],
        );
        select(ui, profile, "pet_lock", "Khóa", &["Chỉ đồ không khóa", "Chỉ đồ khóa", "Cả hai"]);
        for (label, options) in [
            ("Màu", [
                ("pet_blue", "Xanh"),
                ("pet_yellow", "Vàng"),
                ("pet_purple", "Tím"),
                ("pet_orange", "Cam"),
            ]),
            ("Nhóm", [("pet_str", "SM"), ("pet_spi", "TT"), ("pet_vit", "TL"), ("pet_dex", "KL")]),
            ("Kẹo", [("pet_candy_the", "The"), ("pet_candy_orange", "Cam"), ("pet_mint", "B.hà"), ("pet_milk", "Sữa")]),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(label);
                for (key, name) in options { flag(ui, profile, key, name); }
            });
        }
        if profile.text("pet_items").is_some_and(|names| !names.trim().is_empty()) {
            text(ui, profile, "pet_items", "Tên thức ăn đã lưu", 1);
        }
    });
    card(ui, "Thú cưỡi & Thời trang", |ui| {
        let previous = profile.mount_choice();
        let mut choice = previous;
        choice_row(ui, "mount_kind", |ui| { flag(ui, profile, "mount", "Tự dùng"); }, &mut choice, &FARM_MOUNTS);
        if choice != previous {
            profile.options.insert("mount_kind".into(), choice.into());
        }
        ui.add_enabled_ui(choice == FARM_MOUNTS.len() - 1, |ui| {
            text(ui, profile, "mount_names", "Tên thú cưỡi", 1);
        });
        flag(ui, profile, "wing", "Auto dùng cánh");
        flag(ui, profile, "wolf", "Auto dùng sói");
    });
    move_to
}

fn dungeon(ui: &mut Ui, profile: &mut CauHinhFarm, character: Option<&NhanVat>) {
    card(ui, "Auto Phó Bản thường", |ui| {
        flag(ui, profile, "dungeon", "Bật Auto Phó Bản");
        select(
            ui,
            profile,
            "dungeon_mode",
            "Chế độ",
            &["Theo giờ", "Theo lượt", "Liên tục"],
        );
        number(ui, profile, "dungeon_runs", "Số lượt sẽ chạy", 1, 999);
        let entered = u64::from(character.map_or(0, |active| active.dungeon_entered));
        let remaining = if profile.number("dungeon_mode", 0) == 2 { "Không giới hạn".into() }
            else { profile.number("dungeon_runs", 1).saturating_sub(entered).to_string() };
        ui.label(format!("Số lượt còn lại: {remaining}"));
    });
    card(ui, "Lịch theo giờ", |ui| {
        let by_hour = profile.options.get("dungeon_mode").and_then(|value| value.as_u64()).unwrap_or(0) == 0;
        ui.add_enabled_ui(by_hour, |ui| {
            clock(ui, profile, "dungeon_start", "Bắt đầu (HH:mm)");
            clock(ui, profile, "dungeon_end", "Kết thúc (HH:mm)");
        })
        .response
        .on_disabled_hover_text("Chọn chế độ Theo giờ để chỉnh lịch.");
    });
}

pub(super) fn enhance(
    ui: &mut Ui,
    profile: &mut CauHinhFarm,
    scan: Option<&QuetHanhTrang>,
    status: Option<&str>,
    multiple: bool,
) -> Option<ThaoTacGianHang> {
    card(ui, "Cường hóa tự động", |ui| {
        flag(ui, profile, "enhance", "Bật Auto Cường hóa");
        market_number(ui, profile, "enhance_level", "Cấp đích", 5, 1..=15);
        select(
            ui,
            profile,
            "enhance_luck",
            "May mắn",
            &["Không dùng", "Cỏ 3 lá", "Cỏ 4 lá", "Thông minh", "Đá may mắn", "Đá ba màu"],
        );
        market_number(ui, profile, "enhance_delay", "Nghỉ giữa lượt (ms)", 1000, 1000..=60_000);
    });
    if multiple {
        card(ui, "Hàng chờ trang bị", |ui| {
            ui.label("Chọn một tài khoản để chỉnh hàng chờ trang bị.");
        });
        return None;
    }
    let fresh_items = scan.and_then(|scan| match scan {
        QuetHanhTrang::Ready { snapshot, received } if received.elapsed() <= Duration::from_secs(30) => {
            Some(snapshot.items.as_slice())
        }
        _ => None,
    });
    let mut action = None;
    let original = profile.text("enhance_queue").unwrap_or_default();
    let mut queue: Vec<_> = original.lines().map(str::trim).filter(|entry| !entry.is_empty())
        .map(str::to_owned).collect();
    let original_queue = queue.clone();
    card(ui, "Hàng chờ trang bị", |ui| {
        ui.horizontal(|ui| {
            let can_scan = scan.is_some_and(|scan| !matches!(scan, QuetHanhTrang::Waiting { .. }));
            if ui.add_enabled(can_scan, egui::Button::new("Thêm đồ")).clicked() {
                action = Some(ThaoTacGianHang::Scan);
            }
            if ui.add_enabled(!queue.is_empty(), egui::Button::new("Xóa DS")).clicked() {
                queue.clear();
            }
        });
        if let Some(status) = status {
            ui.label(status);
        }
        if queue.is_empty() {
            ui.label("Hàng chờ trống");
        } else {
            let mut remove = None;
            egui::ScrollArea::vertical().id_salt("forge-queue").max_height(150.0).show(ui, |ui| {
                for (index, entry) in queue.iter().enumerate() {
                    let (id, name) = forge_queue_entry(entry);
                    let live = id.and_then(|id| scanned_equipment(fresh_items.unwrap_or_default(), id))
                        .filter(|item| name.is_empty() || forge_item_name(name) == forge_item_name(&item.name));
                    let label = if name.is_empty() {
                        live.map_or_else(|| entry.clone(), |item| item.name.clone())
                    } else {
                        name.to_owned()
                    };
                    let tier = live.map(|item| format!("+{}", item.tier));
                    ui.horizontal(|ui| {
                        if ui.small_button("Xóa").clicked() { remove = Some(index); }
                        if let Some(tier) = tier { ui.label(tier); }
                        ui.add(egui::Label::new(label).truncate());
                    });
                }
            });
            if let Some(index) = remove { queue.remove(index); }
        }
    });
    match scan {
        Some(QuetHanhTrang::Waiting { .. }) => { ui.label("Đang đọc hành trang…"); }
        Some(QuetHanhTrang::Error(message)) => { ui.label(message); }
        Some(QuetHanhTrang::Ready { .. }) if fresh_items.is_none() => {
            ui.label("Lần quét đã quá 30 giây. Bấm Thêm đồ để quét lại.");
        }
        Some(QuetHanhTrang::Ready { .. }) => {
            card(ui, "Trang bị trong hành trang", |ui| {
                egui::ScrollArea::vertical().id_salt("forge-inventory").max_height(180.0).show(ui, |ui| {
                    let items = fresh_items.unwrap_or_default();
                    let mut available = items.iter().filter(|item| item.category == 3).peekable();
                    if available.peek().is_none() { ui.label("Hành trang chưa có trang bị"); }
                    for item in available {
                        let queued = queue.iter().any(|entry| {
                            let (id, name) = forge_queue_entry(entry);
                            id == Some(item.id)
                                || id.is_none() && forge_item_name(name) == forge_item_name(&item.name)
                        });
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!queued && scanned_equipment(items, item.id).is_some(),
                                egui::Button::new("Thêm")).clicked()
                            {
                                let name = item.name.replace(['\n', '\r', '|'], " ");
                                queue.push(format!("{}|{name}", item.id));
                            }
                            ui.label(format!("+{}", item.tier));
                            ui.add(egui::Label::new(&item.name).truncate());
                        });
                    }
                });
            });
        }
        _ => {}
    }
    if queue != original_queue {
        profile.options.insert("enhance_queue".into(), queue.join("\n").into());
    }
    action
}

fn scanned_equipment(items: &[MonTrongTui], id: i16) -> Option<&MonTrongTui> {
    let mut matching = items.iter().filter(|item| item.category == 3 && item.id == id);
    let item = matching.next()?;
    (id >= 0 && !item.name.trim().is_empty() && matching.next().is_none()).then_some(item)
}

pub(super) fn lottery(ui: &mut Ui, profile: &mut CauHinhFarm, status: Option<&str>) {
    card(ui, "Auto Mở ly", |ui| {
        let enabled = flag(ui, profile, "lottery", "Bật Auto Mở ly").changed() && profile.enabled("lottery");
        let previous_kind = profile.number("lottery_kind", 0);
        select(
            ui,
            profile,
            "lottery_kind",
            "Loại ly",
            &["Ly thường", "Ly sự kiện"],
        );
        let kind = profile.number("lottery_kind", 0);
        let rewards = if kind == 1 { LOTTERY_EVENT_REWARDS.as_slice() } else { LOTTERY_NORMAL_REWARDS.as_slice() };
        let stored = profile.text("lottery_reward").unwrap_or_default();
        let mut choices = rewards.to_vec();
        if !stored.trim().is_empty() && lottery_reward_index(rewards, stored).is_none() && kind == previous_kind {
            choices.push(stored);
        }
        let old = lottery_reward_index(&choices, stored).unwrap_or(0);
        let mut reward = old;
        choice(ui, "lottery_reward", "Quà", &mut reward, &choices);
        if reward != old || enabled && stored.trim().is_empty() || kind != previous_kind {
            let name = choices[reward].to_owned();
            profile.options.insert("lottery_reward".into(), name.into());
        }
        select(
            ui,
            profile,
            "lottery_cup",
            "Chọn ly",
            &["Ngẫu nhiên", "Ly 1", "Ly 2", "Ly 3", "Ly 4", "Ly 5", "Vị trí server báo"],
        );
        number(
            ui,
            profile,
            "lottery_delay",
            "Nghỉ giữa lượt (ms)",
            0,
            60_000,
        );
        number(
            ui,
            profile,
            "lottery_rounds",
            "Số lượt (0 = liên tục)",
            0,
            99,
        );
        if let Some(status) = status { ui.label(status); }
    });
}

#[derive(Clone, PartialEq, Eq)]
struct VanBanGianHang {
    stock: String,
    title: String,
    buyer: String,
}

#[derive(Clone)]
struct NhapDanhSachBan {
    saved: VanBanGianHang,
    edited: VanBanGianHang,
    search: String,
    picked: BTreeSet<i16>,
    pick_price: String,
}

pub(crate) enum ThaoTacGianHang {
    Scan,
    Invite,
}

pub(crate) fn market_panel(ui: &mut Ui, profile: &mut CauHinhFarm, character: Option<&NhanVat>,
    scan: Option<&QuetHanhTrang>,
    sales: Option<&LichSuBan>,
) -> Option<ThaoTacGianHang> {
    let snapshot = match scan {
        Some(QuetHanhTrang::Ready { snapshot, .. }) => Some(snapshot),
        _ => None,
    };
    card(ui, "Khu mua bán", |ui| {
        flag(ui, profile, market::ENABLED, "Bật Auto Khu mua bán");
        select(ui, profile, market::VENUE, "Nơi bán", &NoiBan::LABELS);
        let venue = NoiBan::from_profile(profile);
        let fields = venue.fields();
        ui.label(format!("Tối đa {} ô mỗi đợt", venue.capacity()));
        market_number(ui, profile, fields.area, "Khu", 1, 1..=64);
        flag(ui, profile, fields.find_spot, "Tự tìm chỗ trống");
        if profile.enabled(fields.find_spot) {
            market_number(ui, profile, market::CLEARANCE, "Cách nhân vật khác (px)", 300, 100..=1000);
        } else {
            market_number(ui, profile, fields.x, "X ô (−1 = tại chỗ)", -1, -1..=999);
            market_number(ui, profile, fields.y, "Y ô (−1 = tại chỗ)", -1, -1..=999);
            let position = character.filter(|character| character.map_id == Some(venue.map())
                && (0..24_000).contains(&character.x) && (0..24_000).contains(&character.y))
                .and_then(|character| Some((character.area?, character.x / 24, character.y / 24)));
            if ui.add_enabled(position.is_some(), egui::Button::new("Lưu tọa độ"))
                .on_disabled_hover_text("Chọn một nhân vật đang ở nơi bán.").clicked()
            {
                if let Some((area, x, y)) = position {
                    profile.options.insert(fields.area.into(), area.into());
                    profile.options.insert(fields.x.into(), x.into());
                    profile.options.insert(fields.y.into(), y.into());
                }
            }
        }
        flag(ui, profile, market::RESTOCK, "Tự treo đợt tiếp theo");
        if profile.enabled(market::RESTOCK) {
            let previous = venue.restock_remaining(profile) as i32;
            let mut remaining = previous;
            integer(ui, "Treo lại khi còn (ô đang bán)", &mut remaining, 0..=(venue.capacity() as i32 - 1));
            if remaining != previous {
                profile.options.insert(market::RESTOCK_REMAINING.into(), remaining.into());
            }
            ui.label("0 = chờ bán hết. Cần có vé và món chờ đã đặt giá.");
        }
        ui.collapsing("Cách kiếm vé bán đồ", |ui| {
            ui.label("Tìm Vé đăng kí bán đồ trong quà đăng nhập hoặc tại cửa hàng NPC Lisa / Emma. Xem giá hiện tại ở NPC.");
            if let Some(snapshot) = snapshot {
                ui.label(format!("Lần quét gần nhất có {} vé trong hành trang.", snapshot.tickets));
            }
        });
    });
    let venue = NoiBan::from_profile(profile);
    let key = venue.fields().stock;
    let mut action = None;
    card(ui, "Danh sách bán", |ui| {
        let id = ui.make_persistent_id(key);
        let saved = VanBanGianHang {
            stock: profile.text(key).unwrap_or_default().into(),
            title: market::saved_name(profile, market::STORE_NAME).into(),
            buyer: market::saved_name(profile, market::BUYER_NAME).into(),
        };
        let mut draft = ui.data_mut(|data| data.get_temp::<NhapDanhSachBan>(id))
            .filter(|draft| draft.saved == saved)
            .unwrap_or_else(|| NhapDanhSachBan {
                saved: saved.clone(), edited: saved, search: String::new(), picked: BTreeSet::new(),
                pick_price: String::new(),
            });
        market_name_field(ui, "Tên gian hàng", &mut draft.edited.title, market::DEFAULT_STORE_NAME);
        market_name_field(ui, "Bán cho ai", &mut draft.edited.buyer, "Trống = công khai");
        ui.separator();
        let can_scan = scan.is_some_and(|state| !matches!(state, QuetHanhTrang::Waiting { .. }));
        if ui.add_enabled(can_scan, egui::Button::new("Quét hành trang"))
            .on_disabled_hover_text("Chọn một tài khoản đang trong game.").clicked()
        {
            draft.picked.clear();
            action = Some(ThaoTacGianHang::Scan);
        }
        match scan {
            Some(QuetHanhTrang::Waiting { .. }) => { ui.label("Đang đọc hành trang…"); }
            Some(QuetHanhTrang::Error(message)) => { ui.label(message); }
            Some(QuetHanhTrang::Ready { snapshot, .. }) => market_inventory_picker(ui, venue, &snapshot.items, &mut draft),
            _ => {}
        }
        if !draft.edited.stock.trim().is_empty() {
            egui::ScrollArea::vertical().id_salt("market sale list").max_height(145.0).show(ui, |ui| {
                market_listing_rows(ui, venue, &mut draft.edited.stock);
            });
        }
        ui.collapsing("Nhập danh sách theo dòng", |ui| {
            let hint = match venue {
                NoiBan::Equipment => "Mỗi dòng dùng mẫu ID hoặc Tên|Giá|Cấp|Màu. Có thể bỏ trống cấp và màu.",
                NoiBan::Materials => "Mỗi dòng dùng mẫu Tên|Số lượng|Giá.",
            };
            ui.label(hint);
            ui.add(egui::TextEdit::multiline(&mut draft.edited.stock).id_salt(key)
                .desired_rows(4).desired_width(f32::INFINITY));
        });
        let parsed = market::parse_listings(venue, &draft.edited.stock);
        if let Err(error) = &parsed {
            ui.label(egui::RichText::new(error).color(rgb(170, 48, 36)));
        }
        let valid_names = market::valid_name(draft.edited.title.trim()) && market::valid_name(draft.edited.buyer.trim());
        if !valid_names { ui.label("Tên gian hàng và người mua phải dùng ký tự hiển thị được."); }
        if ui.add_enabled(parsed.is_ok() && valid_names && draft.edited != draft.saved,
            egui::Button::new("Lưu danh sách bán")).clicked()
        {
            draft.edited.title = draft.edited.title.trim().to_owned();
            draft.edited.buyer = draft.edited.buyer.trim().to_owned();
            for (key, next, previous) in [
                (key, &draft.edited.stock, &draft.saved.stock),
                (market::STORE_NAME, &draft.edited.title, &draft.saved.title),
                (market::BUYER_NAME, &draft.edited.buyer, &draft.saved.buyer),
            ] {
                if next != previous { profile.options.insert(key.into(), next.clone().into()); }
            }
            draft.saved.clone_from(&draft.edited);
        }
        if !draft.edited.buyer.trim().is_empty() {
            ui.label("Mời người mua đang ở gần và xác nhận giao dịch trong game.");
            let saved_buyer = draft.edited.buyer == draft.saved.buyer && valid_names;
            if ui.add_enabled(scan.is_some() && saved_buyer, egui::Button::new("Mời giao dịch"))
                .on_disabled_hover_text("Lưu tên người mua và chọn một tài khoản đang trong game.").clicked()
            {
                action = Some(ThaoTacGianHang::Invite);
            }
        }
        ui.collapsing("Xem trước khi treo", |ui| {
            market_preview(ui, venue, &draft, scan, profile.enabled(market::RESTOCK));
        });
        ui.data_mut(|data| data.insert_temp(id, draft));
    });
    card(ui, "Lịch sử bán", |ui| market_sales_history(ui, sales));
    action
}

fn market_name_field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    field(ui, option_width(ui), |ui| field_label(ui, label), |ui| {
        ui.add(egui::TextEdit::singleline(value).id_salt(label).hint_text(hint)
            .char_limit(market::NAME_LIMIT).desired_width(f32::INFINITY));
    });
}

fn inventory_item_title(item: &MonTrongTui) -> String {
    if item.category == NoiBan::Materials.category() {
        format!("{} ×{}", item.name, item.quantity)
    } else if item.tier > 0 {
        format!("{} +{} · #{}", item.name, item.tier, item.id)
    } else {
        format!("{} · #{}", item.name, item.id)
    }
}

fn market_inventory_picker(ui: &mut Ui, venue: NoiBan, items: &[MonTrongTui], draft: &mut NhapDanhSachBan) {
    let mut options: Vec<_> = items.iter()
        .filter(|item| item.category == venue.category() && item.quantity > 0)
        .collect();
    if options.is_empty() {
        ui.label("Hành trang chưa có món phù hợp với nơi bán này.");
        return;
    }
    options.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    draft.picked.retain(|id| options.iter().any(|item| item.id == *id && !item.locked));
    let title = if draft.picked.is_empty() {
        "Chọn món trong hành trang".into()
    } else {
        format!("Đã chọn {} món", draft.picked.len())
    };
    egui::ComboBox::from_id_salt("market inventory picker").width(ui.available_width())
        .height(200.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .truncate().selected_text(title).show_ui(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut draft.search).hint_text("Tìm tên hoặc ID"));
            let search = draft.search.trim().to_lowercase();
            for item in options.iter().filter(|item| item.name.to_lowercase().contains(&search)
                || search.strip_prefix('#').unwrap_or(&search).parse::<i16>() == Ok(item.id))
            {
                let mut checked = draft.picked.contains(&item.id);
                let label = inventory_item_title(item);
                if ui.add_enabled(!item.locked, egui::Checkbox::new(&mut checked, label))
                    .on_disabled_hover_text("Vật phẩm đang khóa.").changed()
                {
                    if checked { draft.picked.insert(item.id); } else { draft.picked.remove(&item.id); }
                }
            }
            if ui.button("Xong").clicked() {
                ui.close();
            }
        });
    if draft.picked.is_empty() {
        return;
    }
    market_name_field(ui, "Giá chung (vàng)", &mut draft.pick_price, "Nhập giá cả lô");
    let price = market::parse_price(&draft.pick_price);
    if ui.add_enabled(price.is_some(), egui::Button::new("Thêm món đã chọn")).clicked() {
        if let Some(price) = price {
            for item in options.into_iter().filter(|item| draft.picked.contains(&item.id)) {
                let quantity = draft.edited.stock.lines().find_map(|line| {
                    let row = market::parse_listing(venue, line).ok()?;
                    matches!(row.item, TenMon::Id(id) if id == item.id).then_some(row.quantity)
                }).unwrap_or(1);
                stage_scanned_item(&mut draft.edited.stock, venue, item, price, quantity);
            }
            draft.picked.clear();
        }
    }
}

fn market_preview(ui: &mut Ui, venue: NoiBan, draft: &NhapDanhSachBan, scan: Option<&QuetHanhTrang>, restock: bool) {
    let Ok(rows) = market::parse_listings(venue, &draft.edited.stock) else {
        ui.label("Sửa các dòng chưa hợp lệ để xem trước.");
        return;
    };
    if rows.is_empty() {
        ui.label("Thêm món và nhập giá trước khi xem.");
        return;
    }
    if draft.edited != draft.saved {
        ui.label("Đang xem danh sách chỉnh sửa. Bấm lưu để dùng khi treo.");
    }
    if !draft.edited.buyer.trim().is_empty() {
        ui.label("Đã chọn người mua riêng. Gian công khai chỉ treo khi để trống tên người mua.");
    }
    let reviewed = if let Some(QuetHanhTrang::Ready { snapshot, received }) = scan {
        if received.elapsed() > Duration::from_secs(30) {
            ui.label("Lần quét đã quá 30 giây. Quét lại để cập nhật.");
        }
        if snapshot.tickets == 0 {
            ui.label("Lần quét gần nhất chưa có Vé đăng kí bán đồ.");
        }
        let reviewed = market::review_listings(venue, &rows, snapshot);
        let ready = reviewed.iter().filter(|row| row.verdict == KetLuan::Ready).count();
        let queued = reviewed.iter().filter(|row| row.verdict == KetLuan::Queued).count();
        ui.label(format!("{ready} món đủ điều kiện vào ô · {queued} món chờ · tối đa {} ô", venue.capacity()));
        if !restock && (queued > 0 || snapshot.reserved.iter().any(|stock| {
            stock.item.category == venue.category() && stock.state == market::TrangThaiHang::Listed
        })) {
            ui.label("Đang tắt tự treo đợt tiếp theo.");
        }
        Some(reviewed)
    } else {
        ui.label("Quét hành trang của một tài khoản đang online để kiểm tra tồn kho.");
        None
    };
    egui::ScrollArea::vertical().id_salt("market preview rows").max_height(200.0).show(ui, |ui| {
        for (index, row) in rows.iter().enumerate() {
            let review = reviewed.as_ref().map(|reviewed| &reviewed[index]);
            let item = review.and_then(|review| review.item);
            let name = item.map(|item| item.name.clone()).or_else(|| row.label.map(str::to_owned))
                .unwrap_or_else(|| match row.item {
                    TenMon::Id(id) => format!("#{id}"),
                    TenMon::Name(name) => name.to_owned(),
                });
            let state = match review.map(|review| review.verdict) {
                Some(KetLuan::Ready) => "Đủ điều kiện vào ô".into(),
                Some(KetLuan::Queued) => "Chờ đợt sau".into(),
                Some(KetLuan::Listed) => "Đang treo".into(),
                Some(KetLuan::Removed) => "Đã rời gian, chờ xác nhận bán".into(),
                Some(KetLuan::Sold) => "Đã bán".into(),
                Some(KetLuan::Missing) => "Không thấy món khớp".into(),
                Some(KetLuan::Locked) => "Đang khóa".into(),
                Some(KetLuan::Ambiguous) => "Nhiều món khớp · chọn theo ID".into(),
                Some(KetLuan::Duplicate) => "Trùng món ở dòng trước".into(),
                Some(KetLuan::Insufficient) => format!("Thiếu số lượng · có {}", item.map_or(0, |item| item.quantity)),
                None => "Chưa đối chiếu".into(),
            };
            ui.label(format!("{name} ×{} · {} vàng cả lô", row.quantity, market_gold(i64::from(row.price))));
            ui.small(state);
        }
    });
}

fn market_sales_history(ui: &mut Ui, history: Option<&LichSuBan>) {
    let gold = history.map_or(0, |history| history.gold);
    let lots = history.map_or(0, |history| history.lots);
    ui.label(format!("Tổng vàng xác nhận · {} vàng · {lots} lô", market_gold(gold)));
    ui.small(format!("Giữ {} lô gần nhất đến khi đóng tab game.", LichSuBan::LIMIT));
    if let Some(history) = history {
        egui::ScrollArea::vertical().id_salt("market confirmed sales").max_height(160.0).show(ui, |ui| {
            for sale in &history.recent {
                ui.label(format!("{} ×{} · {} vàng", sale.name, sale.quantity, market_gold(i64::from(sale.gold))));
                ui.small(NoiBan::LABELS[usize::from(sale.venue == NoiBan::Materials)]);
            }
        });
    }
}

fn market_gold(value: i64) -> String {
    let digits = value.to_string();
    let mut formatted = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            formatted.push('.');
        }
        formatted.push(digit);
    }
    formatted
}

fn stage_scanned_item(stock: &mut String, venue: NoiBan, item: &MonTrongTui, price: i32, quantity: i16) {
    let label = market::item_label(&item.name);
    let entry = match venue {
        NoiBan::Equipment => {
            let tier = if (0..=15).contains(&item.tier) { item.tier.to_string() } else { "-".into() };
            let color = if (0..=4).contains(&item.color) { item.color.to_string() } else { "-".into() };
            format!("#{}|{price}|{tier}|{color}|{label}", item.id)
        }
        NoiBan::Materials => format!("#{}|{quantity}|{price}|{label}", item.id),
    };
    let existing = |line: &str| {
        let key = line.split('|').next().unwrap_or_default().trim();
        key.strip_prefix('#').or_else(|| (venue == NoiBan::Equipment).then_some(key))
            .and_then(|id| id.parse::<i16>().ok()) == Some(item.id)
    };
    let mut replaced = false;
    let mut lines: Vec<_> = stock.lines().filter_map(|line| {
        if !existing(line) { return Some(line); }
        if replaced { return None; }
        replaced = true;
        Some(entry.as_str())
    }).collect();
    if !replaced { lines.push(&entry); }
    *stock = lines.join("\n");
}

#[cfg(test)]
#[test]
fn market_scanned_stock_keeps_the_item_identity_and_updates_price_in_place() {
    let mut stock = "Tinh tú|1|100".to_owned();
    let item = MonTrongTui { id: 42, category: 7, quantity: 8, name: "Thạch anh".into(), tier: 0, color: 0, locked: false };
    stage_scanned_item(&mut stock, NoiBan::Materials, &item, 1500, 4);
    stage_scanned_item(&mut stock, NoiBan::Materials, &item, 2250, 3);
    let rows = market::parse_listings(NoiBan::Materials, &stock).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(matches!(rows[1].item, TenMon::Id(42)));
    assert_eq!((rows[1].label, rows[1].price, rows[1].quantity), (Some("Thạch anh"), 2250, 3));
}

fn market_listing_rows(ui: &mut Ui, venue: NoiBan, stock: &mut String) {
    let mut lines: Vec<_> = stock.lines().map(str::to_owned).collect();
    let mut changed = false;
    let mut remove = None;
    for (index, line) in lines.iter_mut().take(200).enumerate() {
        if line.trim().is_empty() { continue; }
        ui.push_id(index, |ui| {
            let mut row_changed = false;
            let mut parts: Vec<_> = line.split('|').map(|part| part.trim().to_owned()).collect();
            let (price_col, label_col) = if venue == NoiBan::Equipment { (1, 4) } else { (2, 3) };
            let display = parts.get(label_col).filter(|label| !label.is_empty()).unwrap_or(&parts[0]);
            ui.add(egui::Label::new(display).truncate()).on_hover_text(display);
            ui.horizontal(|ui| {
                if venue == NoiBan::Materials && parts.len() > price_col {
                    ui.label("SL");
                    if ui.add(egui::TextEdit::singleline(&mut parts[1]).id_salt("quantity").desired_width(44.0)).changed() {
                        row_changed = true;
                    }
                }
                if let Some(price) = parts.get_mut(price_col) {
                    ui.label("Giá (vàng)");
                    if ui.add(egui::TextEdit::singleline(price).id_salt("price").desired_width(80.0)).changed() {
                        row_changed = true;
                    }
                }
                if ui.small_button("Xóa").clicked() { remove = Some(index); }
            });
            if row_changed { *line = parts.join("|"); changed = true; }
        });
    }
    if let Some(index) = remove { lines.remove(index); changed = true; }
    if changed { *stock = lines.join("\n"); }
}

fn market_number(ui: &mut Ui, profile: &mut CauHinhFarm, key: &str, label: &str,
    default: i32, range: std::ops::RangeInclusive<i32>,
) {
    let previous = profile.options.get(key).and_then(|value| value.as_i64())
        .and_then(|value| i32::try_from(value).ok()).filter(|value| range.contains(value)).unwrap_or(default);
    let mut value = previous;
    integer(ui, label, &mut value, range);
    if value != previous {
        profile.options.insert(key.into(), value.into());
    }
}

fn vip(ui: &mut Ui, tab: &str, profile: &mut CauHinhFarm) {
    if tab == "Buôn" {
        trade(ui, profile);
        return;
    }
    let key = format!("vip_{tab}");
    card(ui, tab, |ui| {
        flag(ui, profile, &key, "Kích hoạt");
        text(ui, profile, &format!("{key}_note"), "Cấu hình tác vụ", 3);
    });
}

pub(super) struct DongNhatKyCT {
    pub gio: String,
    pub ket_qua: &'static str,
}

pub(super) fn battlefield(
    ui: &mut Ui,
    profile: &mut CauHinhFarm,
    scan: Option<&QuetHanhTrang>,
    journal: Option<&[DongNhatKyCT]>,
) -> Option<ThaoTacGianHang> {
    const OPEN: u16 = 20 * 60 + 45;
    const START: u16 = 21 * 60 + 30;
    const ZONES: [&str; 3] = ["Không đổi khu", "Khu chỉ định", "Khu ít người"];

    let mut action = None;
    let width = ui.available_width().min(340.0);
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        card(ui, "Auto Chiến Trường", |ui| {
            flag(ui, profile, BATTLE_ENABLED, "Bật Auto Chiến Trường")
                .on_hover_text(format!("{BATTLE_REGISTRATION_FEE} ngọc/lượt đăng ký"));
            flag(ui, profile, BATTLE_HOUSE, "Auto đánh nhà chính");
            flag(ui, profile, BATTLE_XA_NU, "Auto ưu tiên Xà nữ");

            let previous_mode = match profile.number(BATTLE_ZONE_MODE, 0) {
                1 => 1,
                2 => 2,
                _ => 0,
            };
            let mut mode = previous_mode;
            let previous_range = profile.number(BATTLE_RANGE, 120).clamp(30, 500);
            let previous_zone = profile.number(BATTLE_ZONE, 1).clamp(1, 64);
            let mut range = previous_range;
            let mut zone = previous_zone;
            ui.columns(2, |columns| {
                let [left, right] = columns else { unreachable!() };
                left.label("Tầm đánh (px)");
                let width = left.available_width();
                stepper(left, width, &mut range, 30..=500, 10.0);
                right.label("Khu chỉ định");
                right.add_enabled_ui(mode == 1, |ui| {
                    let width = ui.available_width();
                    stepper(ui, width, &mut zone, 1..=64, 1.0);
                });
            });
            if range != previous_range {
                profile.options.insert(BATTLE_RANGE.into(), range.into());
            }
            if zone != previous_zone {
                profile.options.insert(BATTLE_ZONE.into(), zone.into());
            }

            let previous = profile.battle_registration_minute();
            let mut selected = previous;
            let display_time = |minute: u16| format!("{:02}:{:02}", minute / 60, minute % 60);
            ui.columns(2, |columns| {
                let [left, right] = columns else { unreachable!() };
                left.label("Giờ đăng ký");
                egui::ComboBox::from_id_salt("battle_hour")
                    .width(left.available_width())
                    .height(210.0)
                    .truncate()
                    .selected_text(selected.map_or_else(|| "Chọn giờ".into(), display_time))
                    .show_ui(left, |ui| {
                        for minute in OPEN..START {
                            ui.selectable_value(&mut selected, Some(minute), display_time(minute));
                        }
                    });
                right.label("Đổi khu");
                egui::ComboBox::from_id_salt(BATTLE_ZONE_MODE)
                    .width(right.available_width())
                    .truncate()
                    .selected_text(ZONES[mode])
                    .show_ui(right, |ui| {
                        for (index, label) in ZONES.into_iter().enumerate() {
                            ui.selectable_value(&mut mode, index, label);
                        }
                    });
            });
            if let Some(minute) = selected.filter(|_| selected != previous) {
                profile.options.insert("battle_hour".into(), display_time(minute).into());
            }
            if mode != previous_mode {
                profile.options.insert(BATTLE_ZONE_MODE.into(), mode.into());
            }
            match selected {
                Some(minute) if minute < OPEN => { ui.small("Đăng ký sớm nhất lúc 20:45."); }
                Some(minute) if minute < START => {}
                _ => { ui.colored_label(rgb(170, 48, 36), "Chọn giờ từ 20:45 đến 21:29."); }
            }

            let can_scan = scan.is_some_and(|scan| !matches!(scan, QuetHanhTrang::Waiting { .. }));
            let button = egui::Button::new("Thống kê NL CT")
                .min_size(egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
            if ui.add_enabled(can_scan, button)
                .on_disabled_hover_text("Chọn một nick đang trong game để đọc hành trang.")
                .clicked()
            {
                action = Some(ThaoTacGianHang::Scan);
            }
        });

        card(ui, "Nhật ký Chiến Trường", |ui| {
            match journal {
                None => { ui.small("Chọn một nick để xem nhật ký."); }
                Some([]) => { ui.small("Hôm nay chưa có nhật ký đăng ký."); }
                Some(entries) => {
                    egui::ScrollArea::vertical().id_salt("battle_journal").max_height(125.0)
                        .show(ui, |ui| {
                            egui::Grid::new("battle_entries").striped(true).show(ui, |ui| {
                                ui.strong("Giờ");
                                ui.strong("Kết quả đăng ký");
                                ui.end_row();
                                for entry in entries {
                                    ui.label(&entry.gio);
                                    ui.label(entry.ket_qua);
                                    ui.end_row();
                                }
                            });
                        });
                }
            }
        });
        ui.collapsing("Lịch đăng ký", |ui| battlefield_schedule(ui, profile));
    });
    action
}

fn battlefield_schedule(ui: &mut Ui, profile: &mut CauHinhFarm) {
    const DAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            flag_with_default(ui, profile, "battle_auto_register", "Tự đăng ký", true);
            ui.small("20:45–21:30 · UTC+7");
        });

        let previous_days = std::array::from_fn::<_, 7, _>(|index| profile.battle_day_allowed(index as u64 + 1));
        let mut days = previous_days;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label("Ngày chạy");
            for (day, enabled) in DAYS.into_iter().zip(&mut days) {
                if ui.selectable_label(*enabled, day).clicked() {
                    *enabled = !*enabled;
                }
            }
        });
        if days != previous_days {
            let active_days = days.into_iter().enumerate()
                .filter_map(|(index, enabled)| enabled.then_some(index + 1))
                .collect::<Vec<_>>();
            profile.options.insert("battle_days".into(), serde_json::json!(active_days));
        }

        ui.horizontal_wrapped(|ui| {
            flag_with_default(ui, profile, "battle_auto_enter", "Tự vào lại", true)
                .on_hover_text("Tối đa 3 lần, cách nhau ít nhất 10 giây.");
            ui.small("21:30–22:30");
        });
        ui.small("Nhập mã xác minh trong cửa sổ game.");
    });
}

pub(super) fn battlefield_materials(ui: &mut Ui, scan: Option<&QuetHanhTrang>) {
    match scan {
        Some(QuetHanhTrang::Waiting { .. }) => { ui.small("Đang đọc hành trang…"); }
        Some(QuetHanhTrang::Error(error)) => { ui.label(error); }
        Some(QuetHanhTrang::Ready { snapshot, .. }) => {
            let mut counts = [0i32; BATTLE_MATERIALS.len()];
            let names = BATTLE_MATERIALS.map(forge_item_name);
            for item in &snapshot.items {
                if item.category != 7 || item.quantity <= 0 { continue; }
                let name = forge_item_name(&item.name);
                if let Some(index) = names.iter().position(|expected| *expected == name
                    || *expected == "chan ki da" && name == "chan ky da")
                {
                    counts[index] += i32::from(item.quantity);
                }
            }
            ui.label(format!("Tổng trong hành trang · {}", counts.iter().sum::<i32>()));
            egui::Grid::new("battle_material_counts").striped(true).show(ui, |ui| {
                ui.strong("Nguyên liệu");
                ui.strong("Số lượng");
                ui.end_row();
                for (name, count) in BATTLE_MATERIALS.into_iter().zip(counts) {
                    ui.label(name);
                    ui.label(count.to_string());
                    ui.end_row();
                }
            });
        }
        _ => { ui.label("Chưa đọc được hành trang của nick này."); }
    }
}

fn trade(ui: &mut Ui, profile: &mut CauHinhFarm) {
    const POINTS: [&str; 3] = ["Cửa biển", "Vách đá cheo leo", "Cổng địa ngục"];
    const ANIMALS: [&str; 4] = ["Bò vàng", "Lừa vàng", "Lạc đà vàng", "Voi vàng"];
    const ELEPHANT: u64 = 3;
    const PEARL_POINT: usize = 2;
    let stored = profile.text("trade_point").unwrap_or_default().to_owned();
    let mut points = POINTS.to_vec();
    let mut point = if stored.trim().is_empty() {
        0
    } else if let Some(index) = POINTS.iter().position(|point| forge_item_name(point) == forge_item_name(&stored)) {
        index
    } else {
        points.push(&stored);
        POINTS.len()
    };
    let previous_point = point;
    let mut guild_trade = false;
    card(ui, "Auto Buôn", |ui| {
        ui.label("Cấu hình chuyến buôn · Chưa chạy tự động");
        flag(ui, profile, TRADE_ENABLED, "Bật Auto Buôn");
        select(ui, profile, "trade_animal", "Thú buôn", &ANIMALS);
        guild_trade = profile.number("trade_animal", 0) == ELEPHANT;
        if guild_trade {
            point = PEARL_POINT;
        }
        ui.add_enabled_ui(!guild_trade, |ui| {
            choice(ui, "trade_point", "Điểm mua", &mut point, &points);
        });
    });
    if !guild_trade && point != previous_point {
        profile.options.insert("trade_point".into(), POINTS[point].into());
    }
    card(ui, "Thú buôn và di chuyển", |ui| {
        let mut replacement = profile.number("trade_replace_hp", 1) as usize;
        let previous = replacement;
        choice(ui, "trade_replace_hp", "Thay thú (%)", &mut replacement, &["30%", "50%", "70%", "90%"]);
        if replacement != previous { profile.options.insert("trade_replace_hp".into(), replacement.into()); }
        select(ui, profile, "trade_mount", "Thú cưỡi", &FARM_MOUNTS[..7]);
        flag(ui, profile, "trade_buy_animal", "Tự mua thú buôn khi hết");
        ui.add_enabled_ui(profile.enabled("trade_buy_animal"), |ui| {
            market_number(ui, profile, "trade_buy_quantity", "Mua mỗi lần (con)", 3, 1..=99);
        });
    });
    card(ui, "Hồi sinh khi buôn", |ui| {
        let previous_mode = profile.trade_revival();
        let mut mode = previous_mode;
        ui.radio_value(&mut mode, None, "Tắt");
        for (revival, label) in [
            (HoiSinhBuon::Home, "Về làng"),
            (HoiSinhBuon::Item, "Tại chỗ bằng vật phẩm"),
            (HoiSinhBuon::Gems, "Tại chỗ bằng ngọc"),
        ] {
            let Some(key) = revival.seconds_key() else {
                ui.radio_value(&mut mode, Some(revival), label);
                continue;
            };
            let previous_seconds = profile.trade_revive_seconds(revival) as i32;
            let mut seconds = previous_seconds;
            field(ui, 108.0, |ui| { ui.radio_value(&mut mode, Some(revival), label); }, |ui| {
                stepper(ui, 72.0, &mut seconds, 1..=TRADE_REVIVE_MAX_SECONDS, 1.0);
                ui.label("giây");
            });
            if seconds != previous_seconds {
                profile.options.insert(key.into(), seconds.into());
            }
        }
        if mode != previous_mode {
            profile.options.insert(TRADE_REVIVE_MODE.into(), mode.map_or(0, |mode| mode as u8).into());
        }
    });
    card(ui, "Đá quý", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (index, (key, label)) in [
                ("trade_sapphire", "Saphia"), ("trade_ruby", "Ruby"), ("trade_diamond", "Kim cương"),
            ].into_iter().enumerate() {
                if !guild_trade && point < POINTS.len() && index <= point {
                    flag_with_default(ui, profile, key, label, true);
                } else {
                    ui.add_enabled(false, egui::Checkbox::new(&mut false, label));
                }
            }
            if guild_trade {
                flag_with_default(ui, profile, "trade_black_pearl", "Ngọc Trai Đen", true);
            } else {
                ui.add_enabled(false, egui::Checkbox::new(&mut false, "Ngọc Trai Đen"));
            }
        });
        ui.add_enabled_ui(!guild_trade, |ui| {
            flag_with_default(ui, profile, "trade_move_on_empty", "Tự chuyển map khi hết đá", true);
        });
    });
    card(ui, "Giờ nghỉ", |ui| {
        flag_with_default(ui, profile, "trade_default_break", "Nghỉ mặc định 10h–16h", true);
        clock(ui, profile, "trade_break_start", "Nghỉ thêm từ");
        clock(ui, profile, "trade_break_end", "Nghỉ thêm đến");
    });
    card(ui, "Thống kê buôn", |ui| {
        ui.label("Số chuyến: —");
        ui.label("Tổng vàng lãi: —");
        ui.label("Thời gian đã buôn: —");
    });
}

pub(super) fn boss_settings(ui: &mut Ui, profile: &mut CauHinhFarm, schedule: Option<&LichBoss>,
    multiple: bool, online: bool,
) {
    card(ui, "Săn Boss", |ui| {
        flag(ui, profile, boss::HUNT_ENABLED, "Bật Săn Boss");
        select(ui, profile, "boss_role_priority", "Ưu tiên nhân vật",
            &["Luân phiên", "Sư phụ", "Đệ tử"]);
        let priority: Vec<_> = std::iter::once("Theo lịch").chain(DOUBAR_BOSSES).collect();
        select(ui, profile, "boss_priority", "Ưu tiên Boss", &priority);
        select(ui, profile, "boss_zone2_payment", "Vào Khu 2",
            &["Dùng lượt (5 ngọc)", "Dùng vé Tyche", "Ưu tiên vé Tyche"]);
    });
    boss_role_settings(ui, profile, MAIN, "Săn Boss Sư phụ", "Bật cho Sư phụ", true);
    boss_role_settings(ui, profile, DISCIPLE, "Săn Boss Đệ tử", "Bật cho Đệ tử", false);
    boss_schedule_table(ui, profile, schedule, multiple, online);
}

fn boss_role_settings(
    ui: &mut Ui,
    profile: &mut CauHinhFarm,
    key: &str,
    title: &str,
    toggle_label: &str,
    enabled_by_default: bool,
) {
    card(ui, title, |ui| {
        flag_with_default(ui, profile, key, toggle_label, enabled_by_default);
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for zone in boss::ZONES {
                let selected = boss::zone_selected(profile, key, zone);
                flag_with_default(ui, profile, &format!("{key}_zone_{zone}"), format!("Khu {zone}"), selected);
            }
        });
        ui.label("Boss Doubar");
        let spacing = ui.spacing();
        let icon_width = spacing.icon_width + spacing.icon_spacing;
        let largest_label = DOUBAR_BOSSES.iter().map(|label| {
            egui::WidgetText::from(*label).into_galley(
                ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button,
            ).size().x
        }).fold(0.0_f32, f32::max);
        let two_columns = 2.0 * (largest_label + icon_width + 4.0) + spacing.item_spacing.x;
        let columns = if ui.available_width() >= two_columns { 2 } else { 1 };
        ui.columns(columns, |uis| {
            for (index, label) in DOUBAR_BOSSES.into_iter().enumerate() {
                let ui = &mut uis[index % columns];
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let selected = boss::selected(profile, key, index);
                flag_with_default(ui, profile, &format!("{key}_doubar_{index}"), label, selected);
            }
        });
    });
}

fn boss_schedule_table(ui: &mut Ui, profile: &CauHinhFarm, schedule: Option<&LichBoss>,
    multiple: bool, online: bool,
) {
    card(ui, "Danh sách lịch boss", |ui| {
        let rows = boss_table_rows(profile, schedule);
        if rows.is_empty() {
            ui.label("Bật vai trò và chọn boss để xem lịch.");
            return;
        }
        ui.label(if multiple {
            "Chọn một tài khoản để xem lịch đã đọc."
        } else if let Some(schedule) = schedule {
            schedule.status.as_str()
        } else if online {
            "Đang chờ đọc lịch Doubar."
        } else {
            "Tài khoản chưa vào game."
        });

        let spacing = 5.0;
        let widths = [(ui.available_width() - 155.0 - 3.0 * spacing).max(48.0), 53.0, 46.0, 56.0];
        egui::Grid::new("doubar_schedule").striped(true).spacing([spacing, 3.0]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for (heading, width) in ["Boss / Map", "Vai trò", "Khu", "Giờ"].into_iter().zip(widths) {
                    ui.add_sized([width, 19.0], egui::Label::new(strong(heading, 12.0)).wrap());
                }
            });
            ui.end_row();
            for row in rows {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;
                    ui.allocate_ui_with_layout([widths[0], 19.0].into(), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(widths[0]);
                        ui.add(egui::Label::new(row.name).wrap());
                        if let Some(map) = row.map {
                            ui.add(egui::Label::new(egui::RichText::new(map).size(11.0)).wrap());
                        }
                    });
                    let role = egui::RichText::new(row.role).color(row.color);
                    for (label, width) in [role, row.zones.into()].into_iter().zip(widths[1..].iter()) {
                        ui.add_sized([*width, 19.0], egui::Label::new(label).wrap());
                    }
                    ui.allocate_ui_with_layout([widths[3], 19.0].into(), Layout::top_down(Align::Center), |ui| {
                        if !row.time.is_empty() {
                            ui.add(egui::Label::new(row.time).wrap());
                        }
                        if let Some(result) = row.result {
                            ui.add(egui::Label::new(egui::RichText::new(result).size(11.0)).wrap());
                        }
                    });
                });
                ui.end_row();
            }
        });
    });
}

struct DongBangBoss<'a> {
    name: &'static str,
    role: &'static str,
    color: egui::Color32,
    zones: String,
    time: &'a str,
    map: Option<&'a str>,
    result: Option<&'static str>,
}

fn boss_table_rows<'a>(profile: &CauHinhFarm, schedule: Option<&'a LichBoss>) -> Vec<DongBangBoss<'a>> {
    let selected_zones: [[bool; 6]; 2] = VaiTro::ALL.map(|role| {
        std::array::from_fn(|zone| zone != 0 && boss::zone_selected(profile, role.key(), zone as u8))
    });
    let mut rows = Vec::new();
    for (index, name) in DOUBAR_BOSSES.into_iter().enumerate() {
        let picked = VaiTro::ALL.map(|role| role.selects_boss(profile, index));
        if picked == [false, false] { continue; }
        let assignment = |zone| [0, 1].map(|role| picked[role] && selected_zones[role][usize::from(zone)]);
        let mut covered = [false; 6];
        let mut add_row = |roles: [bool; 2], zones, time: &'a str, map: Option<&'a str>, result| {
            let (role, color) = match roles {
                [true, true] => ("Cả hai", rgb(43, 83, 94)),
                [true, false] => ("Sư phụ", rgb(34, 75, 122)),
                [false, true] => ("Đệ tử", rgb(108, 61, 132)),
                [false, false] => return,
            };
            rows.push(DongBangBoss { name, role, color, zones, time, map, result });
        };
        for row in schedule.into_iter().flat_map(|schedule| &schedule.rows)
            .filter(|row| row.boss == index && boss::ZONES.contains(&row.zone))
        {
            covered[usize::from(row.zone)] = true;
            let check = schedule.and_then(|schedule| schedule.zone_checks.iter().find(|check| {
                check.boss == index && check.zone == row.zone
            }));
            let result = check.map(|check| check.result.label())
                .or_else(|| row.time.is_empty().then_some("Chờ dò"));
            add_row(assignment(row.zone), row.zone.to_string(), row.time.as_str(), Some(row.map.as_str()), result);
        }
        for roles in [[true, true], [true, false], [false, true]] {
            let zones: Vec<_> = boss::ZONES.filter(|&zone| !covered[usize::from(zone)] && assignment(zone) == roles)
                .map(|zone| zone.to_string()).collect();
            if !zones.is_empty() {
                add_row(roles, zones.join(", "), "—", None, None);
            }
        }
        let no_zone = [0, 1].map(|role| picked[role] && !selected_zones[role].contains(&true));
        add_row(no_zone, "—".into(), "—", None, None);
    }
    rows
}

fn pro(ui: &mut Ui, page: usize, profile: &mut CauHinhFarm, timing: &mut GioMoTab) {
    let name = PRO[page];
    let key = format!("pro_{name}");
    card(ui, name, |ui| {
        flag(ui, profile, &key, "Kích hoạt");
        number(ui, profile, "pro_workers", "Số luồng chạy", 1, 20);
        integer(ui, "Delay mở tab (ms)", &mut timing.delay_ms, 500..=60_000);
        if page == 0 {
            number(ui, profile, "pro_dungeon_runs", "Số lượt", 1, 999);
            number(ui, profile, "pro_dungeon_wave", "Thoát khi tới đợt", 1, 99);
            number(
                ui,
                profile,
                "pro_dungeon_points",
                "Điểm đổi rương",
                0,
                99_999,
            );
        } else if page == 2 {
            select(ui, profile, "guild_reward", "Loại nhiệm vụ", &["Ngọc", "Vàng"]);
            number(ui, profile, "guild_runs", "Số lượt mỗi lần bật", 1, 99);
        } else {
            text(ui, profile, &format!("{key}_config"), "Cấu hình tác vụ", 4);
        }
    });
}
