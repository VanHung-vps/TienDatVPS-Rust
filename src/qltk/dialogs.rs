use super::{
    band, rgb, strong, top_corners, Align, Color32, Frame, Layout, QuanLyAcc, RichText, Stroke, Ui,
    BAND, CONTROL, EDGE, MUTED, PANEL, STEP, TEXT,
};
use crate::app::{HopThoaiQLTK, KiemTraProxy};
use crate::model::{parse_proxies, TaiKhoan, NhomAcc, CaiDatQLTK, SERVERS};
use crate::panels;
use eframe::egui;

const LIVE: (Color32, Color32) = (rgb(204, 235, 221), rgb(38, 105, 69));
const DOWN: (Color32, Color32) = (rgb(247, 221, 225), rgb(141, 49, 72));
const REJECTED: (Color32, Color32) = (rgb(248, 230, 189), rgb(115, 72, 20));

impl QuanLyAcc {
    pub(super) fn show_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let (title, preferred): (_, f32) = match &dialog {
            HopThoaiQLTK::Account { account, .. } if account.id != 0 && account.group == NhomAcc::Pro => {
                ("Sửa nick Pro", 380.0)
            }
            HopThoaiQLTK::Account { account, .. } if account.id != 0 => ("Sửa nick Farm", 380.0),
            HopThoaiQLTK::Account { .. } => ("Thêm Acc", 380.0),
            HopThoaiQLTK::Proxy { .. } => ("Kho Proxy", 940.0),
            HopThoaiQLTK::Settings { .. } => ("Cài đặt", 425.0),
            HopThoaiQLTK::ThongKeCT { .. } => ("Thống kê NL CT", 360.0),
            HopThoaiQLTK::Delete => ("Xóa tài khoản", 320.0),
        };
        let viewport = ctx.content_rect().size();
        let width = preferred.min(viewport.x - 24.0);
        let id = egui::Id::new(("qltk-dialog", title));
        let mut area = egui::Modal::default_area(id).default_width(width + 2.0);
        let max_body_height = match &dialog {
            HopThoaiQLTK::Settings { .. } => {
                let left = (viewport.x - width - 2.0) / 2.0;
                let inset = (viewport.y - 290.0) / 2.0;
                // Anchor the top-left using the requested width so DPI rounding of the
                // measured width cannot move the dialog on the next repaint.
                area = area
                    .anchor(egui::Align2::LEFT_TOP, [left, inset])
                    .fade_in(false);
                viewport.y - inset - 51.0
            }
            HopThoaiQLTK::Proxy { .. } => {
                area = area
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
                    .fade_in(false);
                viewport.y - 55.0
            }
            _ => viewport.y - 93.0,
        };
        let modal = egui::Modal::new(id)
            .area(area)
            .backdrop_color(Color32::from_black_alpha(24))
            .frame(
                Frame::popup(&ctx.style())
                    .fill(PANEL)
                    .inner_margin(0)
                    .corner_radius(8)
                    .stroke(Stroke::new(1.0_f32, EDGE)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut close = false;
                band(ui, 34.0, 12.0, rgb(238, 243, 249), top_corners(), |ui| {
                    ui.label(RichText::new(title).size(15.0).color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui
                            .add_sized(
                                [22.0, 24.0],
                                egui::Button::new(RichText::new("×").size(17.0)).frame(false),
                            )
                            .on_hover_text("Đóng")
                            .clicked();
                    });
                });
                let submitted = egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(max_body_height)
                    .min_scrolled_height(max_body_height)
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 13))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 7.0);
                                ui.spacing_mut().interact_size.y = 27.0;
                                for kind in [egui::TextStyle::Body, egui::TextStyle::Button] {
                                    ui.style_mut().text_styles.get_mut(&kind).unwrap().size = 14.0;
                                }
                                match &mut dialog {
                                    HopThoaiQLTK::Account {
                                        account,
                                        bulk,
                                        error,
                                    } => {
                                        account_fields(ui, account);
                                        if account.id == 0 {
                                            ui.add_space(3.0);
                                            let hint = if account.group == NhomAcc::Pro {
                                                "TK|MK|Server|Slot (1–3 hoặc 1,2,3) · Bỏ qua cột dư"
                                            } else {
                                                "TK|MK|Server|Slot (1–3) · Bỏ qua cột dư"
                                            };
                                            ui.label(hint);
                                            let height = (viewport.y - 413.0).clamp(48.0, 185.0);
                                            multiline_editor(ui, bulk, height, "");
                                        } else {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("Cập nhật thông tin nick đang chọn")
                                                    .color(MUTED),
                                            );
                                        }
                                        show_error(ui, error);
                                        false
                                    }
                                    HopThoaiQLTK::Proxy { text, error, saved } => self.proxy_form(
                                        ui,
                                        text,
                                        error,
                                        saved,
                                        max_body_height - 26.0,
                                    ),
                                    HopThoaiQLTK::Settings {
                                        draft,
                                        error,
                                        advanced,
                                    } => {
                                        settings_fields(ui, draft, advanced);
                                        show_error(ui, error);
                                        false
                                    }
                                    HopThoaiQLTK::ThongKeCT { id } => {
                                        if let Some(account) = self.data.account(*id) {
                                            ui.strong(&account.username);
                                        }
                                        let scan = self.runtime.sessions.get(id)
                                            .filter(|session| !session.stopping())
                                            .map(|session| &session.market_scan);
                                        panels::battlefield_materials(ui, scan);
                                        false
                                    }
                                    HopThoaiQLTK::Delete => {
                                        ui.label(format!(
                                            "Xóa {} tài khoản đang chọn khỏi kho?",
                                            self.selected.len()
                                        ));
                                        false
                                    }
                                }
                            })
                            .inner
                    })
                    .inner;
                close || submitted || self.dialog_footer(ui, &mut dialog)
            });
        let closed = modal.inner || (!modal.backdrop_response.clicked() && modal.should_close());
        if let HopThoaiQLTK::Settings { draft, error, .. } = &mut dialog {
            if **draft != self.data.settings
                && (closed || !ctx.input(|input| input.pointer.primary_down()))
            {
                let mut data = self.data.clone();
                data.settings = (**draft).clone();
                match self.commit(data) {
                    Ok(()) => {
                        error.clear();
                        self.notice = "Đã lưu cài đặt.".into();
                    }
                    Err(message) => {
                        **draft = self.data.settings.clone();
                        self.notice = message.clone();
                        *error = message;
                    }
                }
                ctx.request_repaint();
            }
        }
        if !closed {
            self.dialog = Some(dialog);
        } else if matches!(dialog, HopThoaiQLTK::Proxy { .. }) {
            self.reset_proxy_checks();
        }
    }

    fn proxy_form(
        &mut self,
        ui: &mut Ui,
        text: &mut String,
        error: &mut String,
        saved: &mut bool,
        height: f32,
    ) -> bool {
        let (mut live, mut down, mut rejected) = (0, 0, 0);
        for result in self.proxy_results.values() {
            match result {
                KiemTraProxy::Live(_) => live += 1,
                KiemTraProxy::Unavailable(_) => down += 1,
                KiemTraProxy::Rejected(_) => rejected += 1,
                KiemTraProxy::Pending | KiemTraProxy::Unchecked => {}
            }
        }
        ui.horizontal(|ui| {
            ui.set_min_height(24.0);
            ui.label("Mỗi dòng một proxy · Kiểm tra SOCKS5 trực tiếp");
            if *saved {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("Đã lưu").color(LIVE.1));
                });
            }
        });
        let mut check = false;
        let mut save = false;
        let mut cancel = false;
        let total = text.lines().filter(|line| !line.trim().is_empty()).count();
        let counts =
            format!("Tổng: {total} proxy  |  Live: {live}  |  Die: {down}  |  Lỗi: {rejected}");
        let mut actions = |ui: &mut Ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                cancel = ui
                    .add_sized([79.0, 32.0], action_button("Hủy", false))
                    .clicked();
                save = ui
                    .add_sized([135.0, 32.0], action_button("Lưu kho Proxy", true))
                    .clicked();
                check = ui
                    .add_enabled(
                        self.proxy_rx.is_none(),
                        action_button("Kiểm tra tất cả", false).min_size(egui::vec2(127.0, 32.0)),
                    )
                    .clicked();
            });
        };
        let compact = ui.available_width() < 630.0;
        if compact {
            ui.label(&counts);
            ui.horizontal(actions);
        } else {
            ui.horizontal(|ui| {
                ui.label(&counts);
                actions(ui);
            });
        }
        if cancel {
            return true;
        }
        if check {
            *error = self.check_proxies(text).err().unwrap_or_default();
        }
        if save {
            match parse_proxies(text).and_then(|proxies| {
                let mut data = self.data.clone();
                data.proxies = proxies;
                self.commit(data)
            }) {
                Ok(()) => {
                    *saved = true;
                    error.clear();
                    for proxy in &self.data.proxies {
                        self.proxy_results
                            .entry(proxy.endpoint())
                            .or_insert(KiemTraProxy::Unchecked);
                    }
                    self.notice = format!("Đã lưu {} proxy.", self.data.proxies.len());
                }
                Err(message) => *error = message,
            }
        }
        show_error(ui, error);
        let toolbar_height = if compact { 87.0 } else { 72.0 };
        let error_height = if error.is_empty() { 0.0 } else { 44.0 };
        let list_height = (height - toolbar_height - error_height).clamp(100.0, 450.0);
        ui.columns(2, |columns| {
            let [input, results] = columns else {
                unreachable!()
            };
            if multiline_editor(
                input,
                text,
                list_height,
                "host:cổng hoặc host:cổng:user:mật_khẩu",
            )
            .changed()
            {
                self.reset_proxy_checks();
                error.clear();
                *saved = false;
            }
            proxy_table(results, &self.proxy_results, list_height);
        });
        false
    }

    fn dialog_footer(&mut self, ui: &mut Ui, dialog: &mut HopThoaiQLTK) -> bool {
        let primary = match dialog {
            HopThoaiQLTK::Account { account, .. } if account.id == 0 => "Thêm vào lưới",
            HopThoaiQLTK::Account { .. } => "Lưu thay đổi",
            HopThoaiQLTK::Delete => "Xóa",
            HopThoaiQLTK::Settings { .. } | HopThoaiQLTK::Proxy { .. }
            | HopThoaiQLTK::ThongKeCT { .. } => return false,
        };
        let mut accept = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let x = ((ui.available_width() - 258.0) / 2.0).max(0.0);
            ui.add_space(x);
            accept = ui
                .add_sized([143.0, 32.0], action_button(primary, true))
                .clicked();
            cancel = ui
                .add_sized([100.0, 32.0], action_button("Hủy", false))
                .clicked();
        });
        ui.add_space(22.0);
        if !accept {
            return cancel;
        }
        match dialog {
            HopThoaiQLTK::Account {
                account,
                bulk,
                error,
            } => {
                let mut data = self.data.clone();
                let saved = if account.id == 0 && !bulk.trim().is_empty() {
                    data.import(bulk, account.group)
                } else {
                    data.save_account((**account).clone()).map(|id| vec![id])
                };
                match saved.and_then(|ids| {
                    self.commit(data)?;
                    Ok(ids)
                }) {
                    Ok(ids) => {
                        self.selection_anchor = ids.first().copied();
                        self.selected = ids.into_iter().collect();
                        self.notice = format!("Đã lưu {} tài khoản.", self.selected.len());
                        true
                    }
                    Err(message) => {
                        *error = message;
                        false
                    }
                }
            }
            HopThoaiQLTK::Delete => {
                if let Err(error) = self.delete_selected() {
                    self.notice = error;
                }
                true
            }
            _ => unreachable!(),
        }
    }
}

fn action_button(label: &str, primary: bool) -> egui::Button<'_> {
    let fill = if primary { STEP } else { rgb(204, 221, 242) };
    egui::Button::new(strong(label, 13.0).color(TEXT))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, EDGE))
}

fn multiline_editor(ui: &mut Ui, text: &mut String, height: f32, hint: &str) -> egui::Response {
    Frame::new()
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(4)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(height - 2.0)
                .min_scrolled_height(height - 2.0)
                .show(ui, |ui| {
                    ui.add_sized(
                        [ui.available_width(), height - 2.0],
                        egui::TextEdit::multiline(text)
                            .font(egui::TextStyle::Body)
                            .hint_text(hint)
                            .desired_rows(1)
                            .frame(false),
                    )
                })
                .inner
        })
        .inner
}

fn field_row(ui: &mut Ui, label: &str, draw: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            [86.0, 27.0].into(),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(86.0, 27.0));
                ui.add(egui::Label::new(label).truncate());
            },
        );
        draw(ui);
    });
}

fn account_fields(ui: &mut Ui, account: &mut TaiKhoan) {
    field_row(ui, "Tài khoản", |ui| {
        ui.add_sized(
            [ui.available_width(), 27.0],
            egui::TextEdit::singleline(&mut account.username),
        );
    });
    field_row(ui, "Mật khẩu", |ui| {
        ui.add_sized(
            [ui.available_width(), 27.0],
            egui::TextEdit::singleline(&mut account.password).password(true),
        );
    });
    field_row(ui, "Server", |ui| {
        egui::ComboBox::from_id_salt("account-server")
            .width(ui.available_width())
            .truncate()
            .selected_text(&account.server)
            .show_ui(ui, |ui| {
                for server in SERVERS {
                    ui.selectable_value(&mut account.server, server.into(), server);
                }
            });
    });
    field_row(ui, "Slot", |ui| {
        egui::ComboBox::from_id_salt("account-slot")
            .width(ui.available_width())
            .truncate()
            .selected_text(format!("Nhân vật {}", account.slot))
            .show_ui(ui, |ui| {
                for slot in 1..=3 {
                    ui.selectable_value(&mut account.slot, slot, format!("Nhân vật {slot}"));
                }
            });
    });
}

fn settings_fields(ui: &mut Ui, draft: &mut CaiDatQLTK, advanced: &mut bool) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.spacing_mut().icon_width = 17.0;
        ui.spacing_mut().icon_spacing = 7.0;
        ui.checkbox(&mut draft.black, "Nền đen").on_hover_text(
            "Hiển thị nền đen sau khi vào bản đồ. Áp dụng cho tab mở sau khi đổi cài đặt.",
        );
        ui.checkbox(&mut draft.compact, "Giản lược");
        ui.checkbox(&mut draft.hidden, "Khởi động ẩn");
    });
    field_row(ui, "MultiTab", |ui| {
        let current = draft
            .multi_tab
            .map_or_else(|| "Không giới hạn".into(), |n| format!("X{n}"));
        egui::ComboBox::from_id_salt("multi-tab")
            .selected_text(current)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.multi_tab, None, "Không giới hạn");
                for limit in [5, 10, 20, 40] {
                    ui.selectable_value(&mut draft.multi_tab, Some(limit), format!("X{limit}"));
                }
            })
            .response
            .on_hover_text("Giới hạn số tab game chạy cùng lúc.");
    });
    field_row(ui, "Size tab", |ui| {
        let gap = 24.0;
        let width = (ui.available_width() - gap) / 2.0;
        ui.scope(|ui| panels::stepper(ui, width, &mut draft.width, 300..=1920, 1.0))
            .response
            .on_hover_text("Chiều rộng tab (px)");
        ui.add_space(gap - 2.0 * ui.spacing().item_spacing.x);
        ui.scope(|ui| panels::stepper(ui, width, &mut draft.height, 300..=1400, 1.0))
            .response
            .on_hover_text("Chiều cao tab (px)");
    });
    ui.toggle_value(advanced, "Tùy chọn mở tab");
    if *advanced {
        ui.checkbox(&mut draft.restore, "Khôi phục phiên khi mở QLTK");
        ui.checkbox(&mut draft.safe_start, "Khởi động an toàn");
        panels::integer(ui, "Delay mở tab (ms)", &mut draft.delay_ms, 500..=60_000);
        panels::integer(ui, "Timeout (s)", &mut draft.timeout_s, 15..=120);
    }
}

fn proxy_table(ui: &mut Ui, checks: &std::collections::BTreeMap<String, KiemTraProxy>, height: f32) {
    Frame::new()
        .fill(CONTROL)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            band(ui, 25.0, 6.0, BAND, egui::CornerRadius::ZERO, |ui| {
                proxy_row(ui, strong("Proxy", 12.0), |ui| {
                    ui.label(strong("Trạng thái", 12.0));
                });
            });
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(height - 27.0)
                .min_scrolled_height(height - 27.0)
                .show(ui, |ui| {
                    for (address, state) in checks {
                        Frame::new()
                            .inner_margin(egui::Margin::symmetric(6, 1))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                proxy_row(ui, address.as_str(), |ui| {
                                    let (label, palette, detail) = match state {
                                        KiemTraProxy::Unchecked => {
                                            ("Chưa kiểm tra", (BAND, MUTED), String::new())
                                        }
                                        KiemTraProxy::Pending => {
                                            ("Đang kiểm tra", (BAND, MUTED), String::new())
                                        }
                                        KiemTraProxy::Live(ms) => ("Live", LIVE, format!("{ms} ms")),
                                        KiemTraProxy::Unavailable(error) => {
                                            ("Die", DOWN, error.clone())
                                        }
                                        KiemTraProxy::Rejected(error) => {
                                            ("Lỗi xác thực", REJECTED, error.clone())
                                        }
                                    };
                                    Frame::new()
                                        .fill(palette.0)
                                        .corner_radius(3)
                                        .inner_margin(egui::Margin::symmetric(4, 1))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(label).small().color(palette.1),
                                                )
                                                .truncate(),
                                            )
                                        })
                                        .inner
                                        .on_hover_text(detail);
                                });
                            });
                        ui.add(egui::Separator::default().spacing(1.0));
                    }
                    let visible_rows = ((height - 27.0) / 23.0).floor() as usize;
                    for _ in checks.len()..visible_rows {
                        ui.add_space(22.0);
                        ui.add(egui::Separator::default().spacing(1.0));
                    }
                });
        });
}

fn proxy_row(ui: &mut Ui, address: impl Into<egui::WidgetText>, status: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let width = ui.available_width() * 0.55;
        ui.allocate_ui_with_layout(
            [width, 20.0].into(),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(width);
                ui.add(egui::Label::new(address).truncate());
            },
        );
        status(ui);
    });
}

fn show_error(ui: &mut Ui, error: &str) {
    if !error.is_empty() {
        ui.colored_label(DOWN.1, error);
    }
}
