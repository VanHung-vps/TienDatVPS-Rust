use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;

use crate::game_canvas::KhungGame;
use crate::net::phase3_service::GoiLenhGame;
use crate::net::phase4_service::GoiLenhPhu;

pub(super) const AREA_TWO: i8 = 1;

#[derive(Default)]
pub(super) struct VaoKhuHai {
    pub(super) entered: u16,
    reset: u64,
    retry_at: Option<Instant>,
    request: Option<YeuCau>,
}

struct YeuCau {
    map: i16,
    until: Instant,
    step: Buoc,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Buoc {
    List,
    Payment,
    Entering,
}

impl VaoKhuHai {
    pub(super) fn active(&self) -> bool { self.request.is_some() }

    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.request {
            super::shift_instant(&mut request.until, paused);
        }
        super::extend_deadline(&mut self.retry_at, paused);
    }

    pub(super) fn paid_entry_enabled(profile: &CauHinhFarm, avoided: &BTreeSet<i8>) -> bool {
        (1..=3).contains(&profile.number("zone2", 0)) && !avoided.contains(&AREA_TWO)
    }

    pub(super) fn exhausted(&self, profile: &CauHinhFarm) -> bool {
        self.entered >= profile.zone2_limit()
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        at_farm_map: bool,
        now: Instant,
    ) -> bool {
        let reset = profile.number("zone2_reset", 0);
        if self.reset != reset {
            self.reset = reset;
            self.entered = 0;
            self.retry_at = None;
        }
        let map = canvas.load_map.id_map;
        let area = canvas.load_map.area;
        let mode = profile.number("zone2", 0);
        let farming = profile.attack && canvas.game.auto_combat_engaged;
        if area == AREA_TWO {
            if self
                .request
                .take()
                .is_some_and(|request| request.map == map && request.step != Buoc::List)
            {
                self.entered += 1;
            }
            return false;
        }
        if !farming || !at_farm_map || self.exhausted(profile)
            || !Self::paid_entry_enabled(profile, &profile.avoided_farm_areas())
        {
            self.request = None;
            return false;
        }
        if let Some(request) = &mut self.request {
            if now >= request.until || map != request.map {
                self.request = None;
                self.retry_at = Some(now + Duration::from_secs(60));
                return false;
            }
            match request.step {
                Buoc::List => {
                    if let Some(statuses) = canvas.farm_area_reply.take() {
                        if statuses.len() < 2 {
                            self.request = None;
                            self.retry_at = Some(now + Duration::from_secs(60));
                            return false;
                        }
                        GoiLenhPhu::send(
                            &canvas.session,
                            GoiLenhPhu::build_change_area(AREA_TWO),
                        );
                        request.step = Buoc::Payment;
                        request.until = now + Duration::from_secs(8);
                    }
                }
                Buoc::Payment if canvas.menu2.is_show_menu && canvas.menu2.is_sv => {
                    if let Some(menu) = canvas.game.pending_dynamic_menu.as_ref() {
                        if is_payment_menu(&menu.title, &menu.options) {
                            let packet = payment_index(&menu.options, mode).map(|index| {
                                GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, index)
                            });
                            canvas.menu2.do_close_menu();
                            canvas.game.pending_dynamic_menu = None;
                            let Some(packet) = packet else {
                                self.request = None;
                                self.retry_at = Some(now + Duration::from_secs(60));
                                return false;
                            };
                            GoiLenhGame::send(&canvas.session, packet);
                            request.step = Buoc::Entering;
                            request.until = now + Duration::from_secs(8);
                        }
                    }
                }
                _ => {}
            }
            return true;
        }
        if self.retry_at.is_some_and(|until| now < until)
            || !super::world_controls_available(canvas)
            || canvas.game.is_selling()
            || canvas.area_request.is_some_and(|(until, _)| now < until)
        {
            return false;
        }
        canvas.farm_area_reply = None;
        if !canvas.request_area_list(false, now) {
            return false;
        }
        canvas.game.prepare_managed_travel();
        self.request = Some(YeuCau {
            map,
            until: now + Duration::from_secs(5),
            step: Buoc::List,
        });
        true
    }
}

fn is_payment_menu(title: &str, options: &[String]) -> bool {
    folded(title).contains("khu 2") || options.iter().any(|label| folded(label).contains("tyche"))
}

fn payment_index(options: &[String], mode: u64) -> Option<i8> {
    let labels: Vec<_> = options.iter().map(|option| folded(option)).collect();
    let ticket = labels
        .iter()
        .position(|label| label.contains("tyche") || label.starts_with("dung ve"));
    let gems = labels.iter().position(|label| {
        label.starts_with("dung ngoc")
            || label.starts_with("dung luot")
            || label.starts_with("vao bang ngoc")
    });
    let index = match mode {
        1 => ticket,
        2 => gems,
        3 => ticket.or(gems),
        _ => None,
    }?;
    i8::try_from(index).ok()
}

pub(crate) use knight_client::fold_vietnamese as folded;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_configured_zone_two_payment_is_selected() {
        let options = ["Đóng".into(), "Dùng Ngọc".into(), "Dùng vé Tyche".into()];
        assert_eq!(payment_index(&options, 1), Some(2));
        assert_eq!(payment_index(&options, 2), Some(1));
        assert_eq!(payment_index(&options, 3), Some(2));
        assert_eq!(payment_index(&options[..2], 1), None);
        assert_eq!(payment_index(&options[..2], 3), Some(1));
        assert!(!is_payment_menu("Cửa hàng", &options[..2]));
    }
}
