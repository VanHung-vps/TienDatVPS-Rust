use std::time::{Duration, Instant};

use knight_client::managed::{forge_item_name, forge_queue_entry, CauHinhFarm};

use crate::game_canvas::KhungGame;
use crate::model::{item::VatPham, rebuild::CheDoRen};
use crate::net::phase4_service::GoiLenhPhu;

use super::{task_popup, world_controls_available};

#[derive(Default)]
pub(super) struct CuongHoa {
    request: Option<YeuCau>,
    stopped: bool,
    ready_at: Option<Instant>,
    notice: Option<&'static str>,
    server_failure: Option<String>,
}

struct YeuCau {
    id: i16,
    name: String,
    tier: i8,
    world: (i16, i8),
    luck: Option<i16>,
    step: Buoc,
    until: Instant,
    answered: Option<(i16, i8)>,
}

#[derive(PartialEq, Eq)]
enum Buoc {
    ClearLuck,
    Select,
    Luck,
    Result { revision: u64, price: i64 },
    Inventory,
}

impl YeuCau {
    fn committed(&self) -> bool {
        matches!(self.step, Buoc::Result { .. } | Buoc::Inventory)
    }
}

impl CuongHoa {
    pub(super) fn settings_changed(
        &mut self,
        canvas: &mut KhungGame,
        before: &CauHinhFarm,
        after: &CauHinhFarm,
    ) {
        if before.enabled("enhance") != after.enabled("enhance")
            || before.text("enhance_queue") != after.text("enhance_queue")
            || before.number("enhance_level", 5) != after.number("enhance_level", 5)
            || before.number("enhance_luck", 0) != after.number("enhance_luck", 0)
        {
            if !self.request.as_ref().is_some_and(YeuCau::committed) {
                self.request = None;
                canvas.game.rebuild.managed_enhance = false;
            }
            if !before.enabled("enhance") && after.enabled("enhance") && self.request.is_none() {
                self.stopped = false;
            }
            if !self.stopped {
                self.notice = None;
                self.server_failure = None;
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        self.request.is_some()
    }

    pub(super) fn status(&self) -> Option<&str> {
        self.server_failure.as_deref().or(self.notice)
    }

    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.request {
            super::shift_instant(&mut request.until, paused);
        }
        super::extend_deadline(&mut self.ready_at, paused);
    }

    pub(super) fn interrupted(&mut self, canvas: &mut KhungGame) {
        canvas.game.rebuild.managed_enhance = false;
        canvas.game.rebuild.managed_error = None;
        canvas.game.rebuild.managed_result_popup = None;
        if self
            .request
            .take()
            .is_some_and(|request| request.committed())
        {
            self.stopped = true;
            self.notice = Some("Dừng · chưa xác nhận kết quả cường hóa");
        }
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
    ) -> Option<&'static str> {
        let enabled = profile.enabled("enhance");
        if let Some(request) = self.request.take() {
            if enabled || request.committed() {
                return self.advance(canvas, profile, now, request);
            }
        }
        canvas.game.rebuild.managed_enhance = false;
        if self.stopped || !enabled || canvas.game.is_selling() || !world_controls_available(canvas)
        {
            return None;
        }
        if self.ready_at.is_some_and(|at| now < at) {
            return self.notice;
        }
        let queue = profile.text("enhance_queue").unwrap_or_default();
        let target = profile.number("enhance_level", 5).clamp(1, 15) as i8;
        let inventory = &canvas.game.inven.inventory;
        let mut missing = false;
        let entry = queue
            .lines()
            .filter(|line| !line.trim().is_empty())
            .find_map(|line| {
                let item = resolve_queue_entry(line, inventory);
                missing |= item.is_none();
                item.filter(|item| item.tier < target)
            });
        let Some(item) = entry else {
            self.notice = Some(if queue.trim().is_empty() {
                "Chưa có trang bị trong hàng chờ"
            } else if missing {
                "Có trang bị đã rời hành trang hoặc không còn khớp hàng chờ"
            } else {
                "Trang bị trong hàng chờ đã đạt cấp đích"
            });
            return None;
        };
        let (id, tier, name) = (item.id as i16, item.tier, forge_item_name(&item.item_name));
        let policy = CoMayMan::for_tier(profile.number("enhance_luck", 0), tier);
        let Some(luck) = policy.select(inventory) else {
            self.notice = Some(policy.missing_status());
            return None;
        };
        if let Err(reason) = requirements(canvas, tier) {
            self.notice = Some(reason);
            return None;
        }
        let rebuild = &mut canvas.game.rebuild;
        let (action, wire_id, category, step) = if rebuild.is_lucky {
            let Some(previous) = rebuild.selected_luck else {
                self.notice = Some("Hãy gỡ vật phẩm may mắn đang đặt trong game");
                return None;
            };
            (1, previous, 7, Buoc::ClearLuck)
        } else {
            rebuild.selected_luck = None;
            (0, id, 3, Buoc::Select)
        };
        rebuild.item_re = None;
        rebuild.managed_enhance = true;
        rebuild.managed_error = None;
        canvas.game.cancel_managed_walk();
        send(canvas, action, wire_id, category);
        self.request = Some(YeuCau {
            id,
            tier,
            name,
            world: (canvas.load_map.id_map, canvas.load_map.area),
            luck,
            step,
            until: now + Duration::from_secs(8),
            answered: None,
        });
        self.working("Đang chọn trang bị tại chỗ")
    }

    fn advance(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
        mut request: YeuCau,
    ) -> Option<&'static str> {
        if let Some(text) = canvas.game.rebuild.managed_error.take() {
            self.server_failure = Some(format!("Máy chủ từ chối cường hóa · {text}"));
            return self.stop(canvas, "Máy chủ từ chối cường hóa");
        }
        if let Buoc::Result { revision, price } = request.step {
            let still_pending = canvas.game.rebuild.server_result.0 == revision
                && request.world == (canvas.load_map.id_map, canvas.load_map.area)
                && now < request.until;
            let allow = still_pending
                && profile.enabled("enhance")
                && requirements(canvas, request.tier) == Ok(price)
                && profile.text("enhance_queue").is_some_and(|queue| {
                    queue.lines().any(|entry| {
                        resolve_queue_entry(entry, &canvas.game.inven.inventory).is_some_and(
                            |item| {
                                item.id == i32::from(request.id)
                                    && item.tier == request.tier
                                    && forge_item_name(&item.item_name) == request.name
                            },
                        )
                    })
                })
                && i64::from(request.tier) < profile.number("enhance_level", 5).clamp(1, 15) as i64;
            if task_popup::answer_once(canvas, &mut request.answered, allow, |text| {
                task_popup::forge_payment(text, price)
            }) {
                self.request = Some(request);
                return self.working("Đã xác nhận cường hóa bằng vàng · chờ kết quả máy chủ");
            }
        }
        let rebuild = &canvas.game.rebuild;
        let inventory = &canvas.game.inven.inventory;
        let item = unique_equipment(inventory, Some(request.id), &request.name);
        let mut settled = None;
        if let Buoc::Result { revision, .. } = request.step {
            let (received, code) = rebuild.server_result;
            if received != revision {
                match code {
                    3 => {
                        request.step = Buoc::Inventory;
                        request.until = now + Duration::from_secs(10);
                    }
                    4 => settled = Some("Máy chủ báo cường hóa thất bại"),
                    _ => {}
                }
            }
        }
        if request.step == Buoc::Inventory && item.is_some_and(|item| item.tier > request.tier) {
            settled = Some("Đã cập nhật cấp trang bị");
        }
        if let Some(notice) = settled {
            self.ready_at = Some(
                now + Duration::from_millis(
                    profile.number("enhance_delay", 1000).clamp(1000, 60_000),
                ),
            );
            self.notice = Some(notice);
            canvas.game.rebuild.managed_enhance = false;
            return None;
        }
        if now >= request.until {
            return self.stop(
                canvas,
                if request.committed() {
                    "Dừng · chưa xác nhận kết quả, kiểm tra trang bị rồi tắt/bật lại"
                } else {
                    "Dừng · máy chủ chưa xác nhận lựa chọn, tắt/bật để thử lại"
                },
            );
        }
        if request.committed() {
            self.request = Some(request);
            return self.working("Đã gửi cường hóa · chờ kết quả máy chủ");
        }
        if request.world != (canvas.load_map.id_map, canvas.load_map.area) {
            canvas.game.rebuild.managed_enhance = false;
            self.notice = Some("Đã chuyển map hoặc khu · sẽ chọn lại trang bị");
            return None;
        }
        if !world_controls_available(canvas) || canvas.game.is_selling() {
            self.request = Some(request);
            return self.working("Chờ đóng giao diện trong game");
        }
        if !item.is_some_and(|item| item.tier == request.tier) {
            return self.stop(canvas, "Dừng · trang bị đã đổi trong hành trang");
        }
        let rebuild = &canvas.game.rebuild;
        let selected = rebuild.mode == CheDoRen::Rebuild
            && rebuild.item_re.as_ref().is_some_and(|item| {
                item.id == i32::from(request.id)
                    && item.tier == request.tier
                    && forge_item_name(&item.item_name) == request.name
            });
        match request.step {
            Buoc::ClearLuck if !rebuild.is_lucky => {
                send(canvas, 0, request.id, 3);
                request.step = Buoc::Select;
                request.until = now + Duration::from_secs(8);
            }
            Buoc::Select if selected && request.luck.is_some() => {
                let luck = request.luck.unwrap();
                if valid_luck(inventory, luck).is_none() || rebuild.is_lucky {
                    return self.stop(canvas, "Dừng · vật phẩm may mắn đã thay đổi");
                }
                send(canvas, 0, luck, 7);
                request.step = Buoc::Luck;
                request.until = now + Duration::from_secs(8);
            }
            Buoc::Select | Buoc::Luck
                if selected
                    && (rebuild.is_lucky == request.luck.is_some())
                    && rebuild.selected_luck == request.luck =>
            {
                let policy = CoMayMan::for_tier(profile.number("enhance_luck", 0), request.tier);
                if policy.select(inventory) != Some(request.luck) {
                    return self.stop(canvas, "Dừng · vật phẩm may mắn đã thay đổi hoặc đã hết");
                }
                let price = match requirements(canvas, request.tier) {
                    Ok(price) => price,
                    Err(reason) => return self.stop(canvas, reason),
                };
                let rebuild = &mut canvas.game.rebuild;
                request.step = Buoc::Result {
                    revision: rebuild.server_result.0,
                    price,
                };
                rebuild.is_next_rebuild = 0;
                rebuild.is_begin_eff = 0;
                send(canvas, 2, 0, 0);
                request.until = now + Duration::from_secs(12);
            }
            _ => {}
        }
        let notice = if request.committed() {
            "Đã gửi cường hóa · chờ kết quả máy chủ"
        } else {
            "Chờ xác nhận trang bị và vật phẩm may mắn"
        };
        self.request = Some(request);
        self.working(notice)
    }

    fn working(&mut self, notice: &'static str) -> Option<&'static str> {
        self.notice = Some(notice);
        Some(notice)
    }

    fn stop(&mut self, canvas: &mut KhungGame, notice: &'static str) -> Option<&'static str> {
        canvas.game.rebuild.managed_enhance = false;
        self.notice = Some(notice);
        self.stopped = true;
        None
    }
}

fn send(canvas: &KhungGame, action: i8, id: i16, category: i8) {
    GoiLenhPhu::send(
        &canvas.session,
        GoiLenhPhu::build_rebuild_item(action, id, category),
    );
}

fn requirements(canvas: &KhungGame, tier: i8) -> Result<i64, &'static str> {
    let rebuild = &canvas.game.rebuild;
    let row = usize::try_from(tier)
        .ok()
        .and_then(|tier| rebuild.data_rebuild.get(tier))
        .ok_or("Chờ bảng giá cường hóa của máy chủ")?;
    if !canvas.wallet_ready {
        return Err("Chờ cập nhật số dư vàng");
    }
    if row.price_coin <= 0 || canvas.game.player.coin < i64::from(row.price_coin) {
        return Err("Thiếu vàng hoặc cấp này chưa có giá cường hóa bằng vàng");
    }
    for (index, quantity) in row
        .values
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, qty)| *qty > 0)
    {
        let Some(&id) = rebuild.material_ids.get(index) else {
            return Err("Chưa có thông tin nguyên liệu cường hóa");
        };
        let count: i32 = canvas
            .game
            .inven
            .inventory
            .iter()
            .filter(|item| item.item_category == 7 && item.id == i32::from(id))
            .map(|item| i32::from(item.num_potion).max(0))
            .sum();
        if count < i32::from(quantity) {
            return Err("Thiếu nguyên liệu cường hóa trong hành trang");
        }
    }
    Ok(i64::from(row.price_coin))
}

fn resolve_queue_entry<'a>(entry: &str, items: &'a [VatPham]) -> Option<&'a VatPham> {
    let (id, name) = forge_queue_entry(entry);
    unique_equipment(items, id, &forge_item_name(name))
}

fn unique_equipment<'a>(
    items: &'a [VatPham],
    id: Option<i16>,
    name: &str,
) -> Option<&'a VatPham> {
    let mut matches = items.iter().filter(|item| {
        item.item_category == 3
            && (0..=i32::from(i16::MAX)).contains(&item.id)
            && id.map_or_else(
                || forge_item_name(&item.item_name) == name,
                |id| item.id == i32::from(id),
            )
    });
    let item = matches.next()?;
    (matches.next().is_none() && (name.is_empty() || forge_item_name(&item.item_name) == name))
        .then_some(item)
}

#[derive(Clone, Copy)]
enum CoMayMan {
    None,
    Clover(i16),
    Stone,
    ThreeColor,
    OptionalStone,
    StoneOrClover,
}

impl CoMayMan {
    fn for_tier(mode: u64, tier: i8) -> Self {
        match mode {
            1 => Self::Clover(12),
            2 => Self::Clover(13),
            3 => match tier + 1 {
                1..=3 => Self::OptionalStone,
                4 | 7 | 8 | 12 | 13 => Self::StoneOrClover,
                5 | 6 | 9 | 10 | 11 => Self::Clover(13),
                14 | 15 => Self::ThreeColor,
                _ => Self::None,
            },
            4 => Self::Stone,
            5 => Self::ThreeColor,
            _ => Self::None,
        }
    }

    fn select(self, items: &[VatPham]) -> Option<Option<i16>> {
        let named = |name| {
            items.iter().find_map(|item| {
                let id = i16::try_from(item.id).ok()?;
                (item.item_category == 7
                    && forge_item_name(&item.item_name) == name
                    && valid_luck(items, id).is_some())
                .then_some(id)
            })
        };
        let clover = |id| valid_luck(items, id).map(|_| id);
        match self {
            Self::None => Some(None),
            Self::Clover(id) => clover(id).map(Some),
            Self::Stone => named("da may man").map(Some),
            Self::ThreeColor => named("da ba mau").map(Some),
            Self::OptionalStone => Some(named("da may man")),
            Self::StoneOrClover => named("da may man").or_else(|| clover(12)).map(Some),
        }
    }

    fn missing_status(self) -> &'static str {
        match self {
            Self::Clover(12) => "Thiếu Cỏ 3 lá",
            Self::Clover(_) => "Thiếu Cỏ 4 lá",
            Self::Stone => "Thiếu Đá may mắn",
            Self::ThreeColor => "Thiếu Đá ba màu",
            _ => "Thiếu Đá may mắn hoặc Cỏ 3 lá",
        }
    }
}

fn valid_luck(items: &[VatPham], id: i16) -> Option<&VatPham> {
    let mut matches = items
        .iter()
        .filter(|item| item.id == i32::from(id) && item.item_category == 7);
    let item = matches.next()?;
    (id > 0 && matches.next().is_none() && item.type_material == 11 && item.num_potion > 0)
        .then_some(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::session_me::{GoiTin, PhienMang};
    use crate::game_canvas::LoaiManHinh;
    use crate::model::rebuild::VatLieuRen;

    fn selection_ack(canvas: &mut KhungGame, id: i16, category: i8) {
        let mut reply = GoiTin::new_out(67);
        reply.write_byte(0);
        reply.write_short(id);
        reply.write_byte(category);
        reply.write_utf("80%");
        canvas.handle_server_message(reply);
    }

    fn confirmation(canvas: &mut KhungGame, text: &str) {
        let mut reply = GoiTin::new_out(-32);
        reply.write_short(19);
        reply.write_byte(3);
        reply.write_utf(text);
        canvas.handle_server_message(reply);
    }

    #[test]
    fn forge_waits_for_the_same_item_and_never_repeats_an_unconfirmed_upgrade() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_map.id_map = 23;
        canvas.game.player.main.x = 432;
        canvas.game.player.main.y = 528;
        canvas.game.player.coin = 100;
        canvas.wallet_ready = true;
        let item = VatPham {
            id: 42,
            item_category: 3,
            item_name: "Áo chiến binh".into(),
            ..Default::default()
        };
        canvas.game.inven.inventory.push(item.clone());
        canvas.game.rebuild.data_rebuild.push(VatLieuRen {
            price_coin: 100,
            ..Default::default()
        });
        let mut profile = CauHinhFarm::default();
        profile.options.insert("enhance".into(), true.into());
        profile
            .options
            .insert("enhance_queue".into(), "42|Áo chiến binh".into());
        let mut forge = CuongHoa::default();
        let now = Instant::now();
        assert!(forge.update(&mut canvas, &profile, now).is_some());
        assert_eq!(sent.try_recv().unwrap().data, [0, 0, 42, 3]);
        forge.update(&mut canvas, &profile, now);
        assert!(sent.try_recv().is_err());
        selection_ack(&mut canvas, 24, 3);
        forge.update(&mut canvas, &profile, now);
        assert!(sent.try_recv().is_err());
        selection_ack(&mut canvas, 42, 3);
        assert!(!canvas.game.tab_screen.is_show);
        forge.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [2, 0, 0, 0]);
        assert!(forge
            .update(&mut canvas, &profile, now + Duration::from_secs(13))
            .is_none());
        assert!(forge
            .update(&mut canvas, &profile, now + Duration::from_secs(30))
            .is_none());
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn forge_checks_luck_ack_inventory_and_queue_edits_before_the_next_attempt() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.coin = 500;
        canvas.wallet_ready = true;
        canvas.game.inven.inventory.extend([
            VatPham {
                id: 42,
                item_category: 3,
                tier: 3,
                item_name: "Áo".into(),
                ..Default::default()
            },
            VatPham {
                id: 12,
                item_category: 7,
                type_material: 11,
                num_potion: 1,
                ..Default::default()
            },
        ]);
        canvas.game.rebuild.material_ids.push(8);
        canvas.game.rebuild.data_rebuild = vec![
            VatLieuRen {
                price_coin: 100,
                values: vec![2],
                ..Default::default()
            };
            5
        ];
        let mut profile = CauHinhFarm::default();
        profile.options.insert("enhance".into(), true.into());
        profile.options.insert("enhance_queue".into(), "42".into());
        profile.options.insert("enhance_luck".into(), 3.into());
        let mut forge = CuongHoa::default();
        let now = Instant::now();
        forge.update(&mut canvas, &profile, now);
        assert_eq!(
            forge.status(),
            Some("Thiếu nguyên liệu cường hóa trong hành trang")
        );
        assert!(sent.try_recv().is_err());

        canvas.game.inven.inventory.push(VatPham {
            id: 8,
            item_category: 7,
            num_potion: 2,
            ..Default::default()
        });
        forge.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [0, 0, 42, 3]);
        selection_ack(&mut canvas, 42, 3);
        forge.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [0, 0, 12, 7]);
        selection_ack(&mut canvas, 13, 7);
        forge.update(&mut canvas, &profile, now);
        assert!(sent.try_recv().is_err());
        selection_ack(&mut canvas, 12, 7);
        forge.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [2, 0, 0, 0]);

        for text in [
            "Bạn muốn cường hóa trang bị này với 101 vàng?",
            "Bạn muốn cường hóa với 100 ngọc?",
        ] {
            confirmation(&mut canvas, text);
            forge.update(&mut canvas, &profile, now);
            assert!(canvas.current_dialog.is_some());
            assert!(sent.try_recv().is_err());
        }
        for count in 0..2 {
            confirmation(&mut canvas, "Mi muốn cường hóa trang bị này với 100 Vàng?");
            forge.update(&mut canvas, &profile, now);
            assert!(canvas.current_dialog.is_none());
            if count == 0 {
                let reply = sent.try_recv().unwrap();
                assert_eq!((reply.command, reply.data), (-32, vec![0, 19, 3, 1]));
            }
            assert!(sent.try_recv().is_err());
        }

        let before = profile.clone();
        profile.options.remove("enhance_queue");
        forge.settings_changed(&mut canvas, &before, &profile);
        let mut result = GoiTin::new_out(67);
        result.write_byte(2);
        result.write_byte(3);
        result.write_utf("Thành công");
        canvas.handle_server_message(result);
        forge.update(&mut canvas, &profile, now);
        assert!(forge.active());
        canvas.game.inven.inventory[0].tier = 4;
        forge.update(&mut canvas, &profile, now);
        assert!(!forge.active());
        let mut notice = GoiTin::new_out(37);
        notice.write_utf("Chúc mừng cường hóa thành công!");
        notice.write_utf("");
        notice.write_byte(0);
        canvas.handle_server_message(notice);
        assert!(canvas.current_dialog.is_none());
        forge.update(&mut canvas, &profile, now + Duration::from_secs(2));
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn forge_queue_preserves_legacy_entries_and_rejects_reused_or_ambiguous_ids() {
        let first = VatPham {
            id: 12,
            item_category: 3,
            item_name: "Áo lửa".into(),
            ..Default::default()
        };
        let second = VatPham {
            id: 25,
            ..first.clone()
        };
        let items = [first.clone(), second];
        assert_eq!(resolve_queue_entry("25|Ao lua", &items).unwrap().id, 25);
        assert_eq!(resolve_queue_entry("12", &items).unwrap().id, 12);
        assert!(resolve_queue_entry("Áo lửa", &items).is_none());
        assert!(resolve_queue_entry("12|Áo băng", &items).is_none());
        assert!(resolve_queue_entry("12|Áo lửa", &[first.clone(), first]).is_none());
        assert_eq!(resolve_queue_entry("Áo lửa", &items[1..]).unwrap().id, 25);
    }

    #[test]
    fn forge_reports_its_native_refusal_and_preserves_manual_notification() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.wallet_ready = true;
        canvas.game.player.coin = 100;
        canvas.game.rebuild.data_rebuild.push(VatLieuRen {
            price_coin: 100,
            ..Default::default()
        });
        canvas.game.inven.inventory.push(VatPham {
            id: 42,
            item_category: 3,
            ..Default::default()
        });
        let mut profile = CauHinhFarm::default();
        profile.options.insert("enhance".into(), true.into());
        profile.options.insert("enhance_queue".into(), "42".into());
        let now = Instant::now();
        let mut forge = CuongHoa::default();
        forge.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [0, 0, 42, 3]);

        canvas.start_ok_dialog("Thông báo khác");
        let mut error = GoiTin::new_out(67);
        error.write_byte(3);
        error.write_utf("Trang bị không thể cường hóa");
        canvas.handle_server_message(error.clone());
        forge.update(&mut canvas, &profile, now);
        assert_eq!(
            canvas.current_dialog.as_ref().unwrap().message(),
            "Thông báo khác"
        );
        assert_eq!(
            forge.status(),
            Some("Máy chủ từ chối cường hóa · Trang bị không thể cường hóa")
        );
        assert!(sent.try_recv().is_err());
        assert!(canvas.game.pending_menu_request.is_none());
        canvas.handle_server_message(error);
        assert!(canvas.game.pending_menu_request.is_some());
    }
}
