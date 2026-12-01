use std::time::{Duration, Instant};

use knight_client::managed::{write_line, DongDiemDanh, CauHinhFarm, ATTENDANCE_LOG_FILE};

use crate::clib::rms::{load_rms, local_rms_dir, try_save_rms};
use crate::game_canvas::KhungGame;
use crate::net::phase3_service::GoiLenhGame;
use crate::net::phase4_service::GoiLenhPhu;
use crate::net::server_events::SuKienMayChu;

use super::folded;

#[derive(Default)]
pub(super) struct DiemDanh {
    last_request: Option<(String, u32)>,
    request: Option<YeuCau>,
    scroll: Option<(u32, i16, Instant)>,
}

struct YeuCau {
    day: u32,
    epoch: u64,
    cursor: u64,
    until: Instant,
}

impl DiemDanh {
    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.request {
            super::shift_instant(&mut request.until, paused);
        }
    }

    pub(super) fn waiting(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let Some(request) = &self.request else {
            return false;
        };
        let fresh_list = canvas.server_events.epoch() == request.epoch
            && canvas
                .server_events
                .since(request.cursor)
                .any(|event| matches!(event, SuKienMayChu::CompetitionList))
            && canvas.game.social.server_list_kind == 6;
        let notice = canvas.current_dialog.as_ref().filter(|dialog| {
            dialog.server_dialog_meta.is_none()
                && !dialog.is_waiting
                && dialog.cmd_list.len() == 1
                && canvas.server_events.epoch() == request.epoch
                && ["diem danh", "bao danh"]
                    .iter()
                    .any(|label| folded(dialog.message()).contains(label))
                && canvas.server_events.since(request.cursor)
                    .any(|event| matches!(event, SuKienMayChu::Notice(msg) if msg == dialog.message()))
        }).map(|dialog| dialog.message().chars().take(300).collect::<String>());
        let (result, rank) = if fresh_list {
            let mut rows = canvas.game.social.server_list_entries.iter().filter(|row| {
                row.name.eq_ignore_ascii_case(&canvas.game.player.main.name)
                    && (0..1_000_000).contains(&row.rank)
            });
            let rank = rows
                .next()
                .filter(|_| rows.next().is_none())
                .map(|row| row.rank + 1);
            canvas.game.server_list_screen.is_show = false;
            (
                if rank.is_some() {
                    "Có tên trong danh sách thi đấu"
                } else {
                    "Danh sách chưa có tên nhân vật"
                }
                .into(),
                rank,
            )
        } else if let Some(notice) = notice {
            canvas.current_dialog = None;
            (notice, None)
        } else if now < request.until && canvas.server_events.epoch() == request.epoch {
            return true;
        } else {
            ("Đã gửi, chưa có xác nhận từ máy chủ".into(), None)
        };
        append_log(canvas, request.day, result, rank);
        self.request = None;
        canvas.game.managed_route_pending = false;
        false
    }

    pub(super) fn due(&mut self, canvas: &KhungGame, profile: &CauHinhFarm) -> Option<u32> {
        if !profile.enabled("daily_enabled") {
            return None;
        }
        let (today, weekday, minute) = local_day_and_minute()?;
        let after_midnight = scheduled(profile, weekday, minute)?;
        let day = if after_midnight {
            previous_day(today)
        } else {
            today
        };
        let key = canvas.attendance_record_key()?;
        if self
            .last_request
            .as_ref()
            .is_none_or(|(previous, _)| previous != &key)
        {
            let recorded = load_rms(&key)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_le_bytes);
            self.last_request = Some((key, recorded.unwrap_or(0)));
        }
        (self.last_request.as_ref()?.1 < day).then_some(day)
    }

    pub(super) fn send(&mut self, canvas: &KhungGame, day: u32, now: Instant) -> bool {
        let Some((key, previous)) = self.last_request.as_mut() else {
            return false;
        };
        let request = GoiLenhGame::build_dynamic_menu(-32, 0, 6);
        if !canvas.session.try_send_message(request) {
            return false;
        }
        *previous = day;
        let _ = try_save_rms(key, &day.to_le_bytes());
        self.request = Some(YeuCau {
            day,
            epoch: canvas.server_events.epoch(),
            cursor: canvas.server_events.cursor(),
            until: now + Duration::from_secs(8),
        });
        true
    }

    pub(super) fn use_return_scroll(
        &mut self,
        canvas: &KhungGame,
        day: u32,
        now: Instant,
    ) -> bool {
        let map = canvas.load_map.id_map;
        if let Some((_, source, until)) = self
            .scroll
            .filter(|(attempt_day, _, _)| *attempt_day == day)
        {
            return source == map && now < until;
        }
        let Some(item) = canvas.game.inven.inventory.iter().find(|item| {
            item.id == 142 && item.num_potion > 0 && matches!(item.item_category, 4 | 7)
        }) else {
            return false;
        };
        let packet = if item.item_category == 4 {
            GoiLenhGame::build_use_potion(142)
        } else {
            GoiLenhPhu::build_use_material(142)
        };
        if !canvas.session.try_send_message(packet) {
            return false;
        }
        self.scroll = Some((day, map, now + Duration::from_secs(8)));
        true
    }
}

fn append_log(canvas: &KhungGame, day: u32, result: String, rank: Option<i32>) {
    let (day, _, minute) = local_day_and_minute().unwrap_or((day, 0, 0));
    let entry = DongDiemDanh {
        day,
        minute,
        character: canvas.game.player.main.name.clone(),
        result,
        rank,
    };
    let path = local_rms_dir().join(ATTENDANCE_LOG_FILE);
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = write_line(file, &entry);
    }
}

fn scheduled(profile: &CauHinhFarm, weekday: u64, minute: u16) -> Option<bool> {
    let start = minute_of_day(profile.text("daily_hour").unwrap_or_default()).unwrap_or(0);
    let end = minute_of_day(profile.text("daily_end").unwrap_or_default()).unwrap_or(1439);
    let overnight = start > end;
    let after_midnight = overnight && minute <= end;
    let weekday = if after_midnight {
        (weekday + 5) % 7 + 1
    } else {
        weekday
    };
    if profile
        .options
        .get("daily_days")
        .and_then(|days| days.as_array())
        .is_some_and(|days| !days.iter().any(|day| day.as_u64() == Some(weekday)))
    {
        return None;
    }
    let within = if overnight {
        minute >= start || after_midnight
    } else {
        (start..=end).contains(&minute)
    };
    within.then_some(after_midnight)
}

fn previous_day(date: u32) -> u32 {
    let (mut year, mut month, day) = (date / 10_000, date / 100 % 100, date % 100);
    if day > 1 {
        return date - 1;
    }
    if month == 1 {
        year -= 1;
        month = 12;
    } else {
        month -= 1;
    }
    let days = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    year * 10_000 + month * 100 + days
}

pub(super) fn minute_of_day(value: &str) -> Option<u16> {
    let (hour, minute) = value.split_once(':')?;
    let (hour, minute) = (hour.parse::<u16>().ok()?, minute.parse::<u16>().ok()?);
    (hour < 24 && minute < 60).then(|| hour * 60 + minute)
}

#[cfg(windows)]
pub(super) fn local_day_and_minute() -> Option<(u32, u64, u16)> {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut time = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    // GetLocalTime writes all SYSTEMTIME fields to the supplied pointer.
    let time = unsafe {
        GetLocalTime(time.as_mut_ptr());
        time.assume_init()
    };
    let date = u32::from(time.wYear) * 10_000 + u32::from(time.wMonth) * 100 + u32::from(time.wDay);
    let weekday = if time.wDayOfWeek == 0 {
        7
    } else {
        u64::from(time.wDayOfWeek)
    };
    Some((date, weekday, time.wHour * 60 + time.wMinute))
}

#[cfg(not(windows))]
pub(super) fn local_day_and_minute() -> Option<(u32, u64, u16)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attendance_uses_selected_days_and_runs_after_the_scheduled_minute() {
        let profile: CauHinhFarm = serde_json::from_value(serde_json::json!({ "options": {
            "daily_hour": "08:30", "daily_days": [1, 7]
        }}))
        .unwrap();
        assert_eq!(scheduled(&profile, 1, 509), None);
        assert_eq!(scheduled(&profile, 7, 510), Some(false));
        assert_eq!(scheduled(&profile, 1, 900), Some(false));
        assert_eq!(scheduled(&profile, 2, 900), None);
        assert_eq!(minute_of_day("24:00"), None);
        assert_eq!(minute_of_day("00:60"), None);
    }

    #[test]
    fn attendance_window_honors_the_end_and_belongs_to_the_start_day() {
        let mut profile = CauHinhFarm::default();
        profile.options.insert("daily_hour".into(), "23:30".into());
        profile.options.insert("daily_end".into(), "00:30".into());
        profile
            .options
            .insert("daily_days".into(), serde_json::json!([1]));
        assert_eq!(scheduled(&profile, 1, 1409), None);
        assert_eq!(scheduled(&profile, 1, 1410), Some(false));
        assert_eq!(scheduled(&profile, 2, 30), Some(true));
        assert_eq!(scheduled(&profile, 2, 31), None);
        assert_eq!(scheduled(&profile, 3, 1), None);
        assert_eq!(previous_day(20240301), 20240229);
        assert_eq!(previous_day(20260101), 20251231);
    }
}
