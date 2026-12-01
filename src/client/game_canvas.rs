use crate::clib::m_font::BoPhongChu;
use crate::clib::m_graphics::DoHoa;
use crate::clib::m_system::{current_time_millis, HeThong};
use crate::clib::rms::{load_rms, save_rms, try_save_rms};
use crate::clib::session_me::{GoiTin, SuKienMang, PhienMang};
use crate::effect::HieuUngSo;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{
    distance, update_find_road, MauQuai, DoiTuongGame, BangCuaNhanVat, KhoAnhGame,
    AC_DIE, AC_FIRE, AC_STAND, CAT_MONSTER, CAT_NPC, CAT_PLAYER,
};
use crate::map::background::NenMap;
use crate::map::load_map::{CongDoiMap, BanDo, W_TILE};
use crate::map::map_background::NenBanDo;
use crate::managed_client::{YeuCauDiTau, DocLichBoss, DaDichChuyen, DongBoRotNguyenLieu};
use crate::model::av_main::TaiNguyenGiaoDien;
use crate::model::cres::random_int;
use crate::model::item::{DoRot, LoaiCuaHang};
use crate::model::text_vn::ChuGiaoDien;
use crate::net::global_service::DichVuMang;
use crate::net::phase3_decoder::{
    decode_combat_hits, decode_dynamic_menu, decode_fire_object, decode_get_item_tem, decode_item_drop,
    decode_item_template, decode_material_template, decode_npc_info, decode_quest_info,
    decode_skill_list, decode_update_inventory, TinNpcNhan,
};
use crate::net::phase3_service::{decode_png_mimage, GoiLenhGame};
use crate::net::server_events::{SuKienMayChu, NhatKyMayChu};
use crate::screen::create_char::ManTaoNhanVat;
use crate::screen::game_screen::{ManChoi, MucTieuNhiemVu};
use crate::screen::list_ip_server_screen::ManNhapMayChu;
use crate::screen::load_map_screen::ManTaiMap;
use crate::screen::login_screen::{ManDangNhap, VERSION_STR};
use crate::screen::logo_screen::ManLogo;
use crate::screen::select_char_screen::{ThaoTacChonNick, ManChonNhanVat};
use crate::screen::tab_screen::{ThaoTacTab, TAB_INVEN};
use crate::ui::chat::{ThaoTacChat, QUICK_CHAT_PHRASES};
use crate::ui::ghost_prompt_view::GhostPrompt;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use crate::ui::menu2::MenuGame;
use crate::ui::msg_dialog::HopThongBao;
use std::time::{Duration, Instant};
use knight_client::managed::{LoiKetNoi, MAX_EXP_TENTHS};
use knight_client::server_catalog::GAME_PORT;

const CAPTCHA_IMAGE_ID: i16 = 9999;

fn server_exp_tenths(value: i16) -> Option<u16> {
    u16::try_from(value).ok().filter(|&value| value <= MAX_EXP_TENTHS)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoaiManHinh {
    Logo,
    Login,
    ListIp,
    SelectChar,
    CreateChar,
    LoadMap,
    Sailing,
    Game,
}

struct BamNutChat {
    started_at_ms: i64,
    cancelled: bool,
}

impl BamNutChat {
    fn is_long_press(&self, now_ms: i64) -> bool {
        now_ms.saturating_sub(self.started_at_ms) > 500
    }
}

struct ChuyenTau {
    route: i8,
    end_ms: i64,
    next_arrival_request_ms: i64,
    speed_confirmed: bool,
    speed_attempts: u8,
    next_speed_attempt_ms: i64,
    wait_notice_until_ms: i64,
}

const SHIP_SPEED_ATTEMPTS: u8 = 3;
const SHIP_RETRY_MS: i64 = 2_000;
const AUTO_HPMP: u8 = 1;
const AUTO_PICKUP: u8 = 2;
const AUTO_BUFF: u8 = 4;
const LOGIN_REWARD_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum YeuCauKhu {
    Automatic,
    Boss,
    Battlefield,
    Manual,
    Discarded,
}

pub struct KhungGame {
    pub w: i32,
    pub h: i32,
    pub w_command: i32,
    pub h_command: i32,
    pub is_touch: bool,
    pub low_graphic: bool,
    pub is_vn_language: bool,
    pub index_res: i8,
    pub index_server: i32,
    pub index_char_par: i16,
    pub port_server: Vec<i32>,
    pub lang_server: Vec<i32>,
    pub link_ip: String,
    pub game_tick: i32,
    pub time_now: i64,
    pub sys: HeThong,
    pub text: ChuGiaoDien,
    pub fonts: BoPhongChu,
    pub assets: TaiNguyenGiaoDien,
    pub bg: NenMap,
    pub parts: KhoAnhBoPhan,
    pub world_imgs: KhoAnhGame,
    pub load_map: BanDo,
    pub current_screen: LoaiManHinh,
    pub logo: ManLogo,
    pub login: ManDangNhap,
    pub list_ip: Option<ManNhapMayChu>,
    pub select_char: ManChonNhanVat,
    pub create_char: Option<ManTaoNhanVat>,
    pub load_screen: ManTaiMap,
    pub game: ManChoi,
    pub current_dialog: Option<HopThongBao>,
    pub menu2: MenuGame,
    pub session: PhienMang,
    pub(crate) server_events: NhatKyMayChu,
    pub(crate) boss_schedule: DocLichBoss,
    pub(crate) boss_area_reply: Option<Vec<i8>>,
    pub(crate) battlefield_area_reply: Option<Vec<i8>>,
    pub(crate) local_role: Option<knight_client::boss::VaiTro>,
    pub(crate) local_info_revision: u64,
    pub(crate) paid_area_until_ms: i64,
    pub(crate) farm_materials: DongBoRotNguyenLieu,
    captcha_monster_id: Option<i32>,
    ghost_challenge_serial: u64,
    ghost_challenge_started_at: Instant,
    ghost_prompt: GhostPrompt,
    last_login: Option<(i32, String, String)>,
    pub(crate) startup_problem: Option<(LoiKetNoi, String)>,
    relogin_at_ms: Option<i64>,
    resume_character_id: Option<i32>,
    selected_character_id: Option<i32>,
    pub(crate) character_list_revision: u64,
    pub(crate) managed_creation_pending: bool,
    pub(crate) wallet_ready: bool,
    pub(crate) level_progress: Option<(u16, Option<u16>)>,
    pub(crate) local_death_by_pk: bool,
    awaiting_server_hotkeys: bool,
    server_auto_settings: Option<Vec<u8>>,
    pub(crate) area_request: Option<(Instant, YeuCauKhu)>,
    pub(crate) farm_area_reply: Option<Vec<i8>>,
    pub(crate) farm_boat: Option<(Instant, YeuCauDiTau)>,
    pub(crate) farm_stone: DaDichChuyen,
    pub(crate) farm_shop_until: Option<Instant>,
    pub(crate) farm_potion_shop: Option<crate::model::item::CuaHangNpc>,
    awaiting_server_auto_settings: bool,
    auto_settings_dirty: u8,
    server_auto_info_settings: Option<Vec<u8>>,
    awaiting_server_auto_info: bool,
    auto_info_dirty: bool,
    auto_touch_layout_dirty: bool,
    auto_summary_pending: bool,
    auto_summary_shown: bool,
    managed_auto_summary_suppressed: bool,
    login_reward_until: Option<Instant>,
    ship_trip: Option<ChuyenTau>,
    pub(crate) ship_landing: bool,
    pub should_exit: bool,
    chat_button_press: Option<BamNutChat>,

    // Input state
    pub px: i32,
    pub py: i32,
    pub px_press: i32,
    pub py_press: i32,
    pub px_last: i32,
    pub py_last: i32,
    pub is_pointer_down: bool,
    pub is_pointer_release: bool,
    pub is_pointer_select: bool,
    pub is_pointer_move: bool,
    pub is_pointer_click: bool,
    pub key_pressed: [bool; 30],
    pub key_hold: [bool; 30],
    pub pending_login: Option<(String, String)>,
}

impl KhungGame {
    pub fn new(w: i32, h: i32) -> Self {
        Self::with_server_discovery(w, h, true)
    }

    pub fn with_server_discovery(w: i32, h: i32, discover_servers: bool) -> Self {
        let is_touch = true;
        let w_command = 40;
        let h_command = 25;
        let low_graphic = load_rms("isLowDevice")
            .and_then(|b| b.first().copied())
            .map(|b| b == 1)
            .unwrap_or(false);
        let index_res = load_rms("isIndexRes")
            .and_then(|b| b.first().copied())
            .map(|b| b as i8)
            .unwrap_or(-1);
        let mut index_server = load_rms("isIndexServer")
            .and_then(|b| b.first().copied())
            .map(|b| b as i32)
            .unwrap_or(0);

        let mut sys = HeThong::new();
        let mut port_server = vec![GAME_PORT; sys.list_server.len()];
        let mut lang_server = vec![0; sys.list_server.len()];
        lang_server[2] = 1;
        let mut is_vn_language = true;
        let mut text = ChuGiaoDien::vietnamese();
        let link_ip = "http://knightageonline.com/srvip/".to_string();

        let fonts = BoPhongChu::load_all();
        let assets = TaiNguyenGiaoDien::load();
        let mut bg = NenMap::new();
        bg.load_background();

        let logo = ManLogo::new(
            &mut sys,
            &link_ip,
            &mut index_server,
            &mut port_server,
            &mut lang_server,
            &mut is_vn_language,
            &mut text,
            discover_servers,
        );

        let mut login = ManDangNhap::new(
            w,
            h,
            is_touch,
            &sys,
            index_server,
            &lang_server,
            &assets,
            &fonts,
            &text,
        );
        login.set_logo_for_lang(is_vn_language, sys.is_ip_truc_tiep);
        login.load_user_pass();
        login.set_cmd_cap(&text, &sys, index_server, is_touch);
        login.set_screen(h, is_touch);

        let select_char = ManChonNhanVat::new(w, h, is_touch, &assets, &text);
        let load_screen = ManTaiMap::new();
        let game = ManChoi::new(w, h, is_touch);

        Self {
            w,
            h,
            w_command,
            h_command,
            is_touch,
            low_graphic,
            is_vn_language,
            index_res,
            index_server,
            index_char_par: -1,
            port_server,
            lang_server,
            link_ip,
            game_tick: 0,
            time_now: current_time_millis(),
            sys,
            text,
            fonts,
            assets,
            bg,
            parts: KhoAnhBoPhan::new(),
            world_imgs: KhoAnhGame::new(),
            load_map: BanDo::new(w, h),
            current_screen: LoaiManHinh::Logo,
            logo,
            login,
            list_ip: None,
            select_char,
            create_char: None,
            load_screen,
            game,
            current_dialog: None,
            menu2: MenuGame::new(),
            session: PhienMang::new(),
            captcha_monster_id: None,
            ghost_challenge_serial: 0,
            ghost_challenge_started_at: Instant::now(),
            ghost_prompt: GhostPrompt::default(),
            server_events: NhatKyMayChu::default(),
            boss_schedule: DocLichBoss::default(),
            boss_area_reply: None,
            battlefield_area_reply: None,
            local_role: None,
            local_info_revision: 0,
            paid_area_until_ms: 0,
            farm_materials: DongBoRotNguyenLieu::default(),
            last_login: None,
            startup_problem: None,
            relogin_at_ms: None,
            resume_character_id: None,
            selected_character_id: None,
            character_list_revision: 0,
            managed_creation_pending: false,
            wallet_ready: false,
            level_progress: None,
            local_death_by_pk: false,
            awaiting_server_hotkeys: false,
            server_auto_settings: None,
            area_request: None,
            farm_area_reply: None,
            farm_boat: None,
            farm_stone: DaDichChuyen::default(),
            farm_shop_until: None,
            farm_potion_shop: None,
            awaiting_server_auto_settings: false,
            auto_settings_dirty: 0,
            server_auto_info_settings: None,
            awaiting_server_auto_info: false,
            auto_info_dirty: false,
            auto_touch_layout_dirty: false,
            auto_summary_pending: false,
            auto_summary_shown: false,
            managed_auto_summary_suppressed: false,
            login_reward_until: None,
            ship_trip: None,
            ship_landing: false,
            should_exit: false,
            chat_button_press: None,
            px: 0,
            py: 0,
            px_press: 0,
            py_press: 0,
            px_last: 0,
            py_last: 0,
            is_pointer_down: false,
            is_pointer_release: false,
            is_pointer_select: false,
            is_pointer_move: false,
            is_pointer_click: false,
            key_pressed: [false; 30],
            key_hold: [false; 30],
            pending_login: None,
        }
    }

    fn sync_party_dialog(&mut self) {
        if !self.current_dialog.as_ref().is_some_and(|dialog| dialog.dlg_type == crate::ui::msg_dialog::DLG_PARTY) { return; }
        if let Some(party) = self.game.social.party.as_ref() {
            self.current_dialog.as_mut().unwrap().sync_party(party, self.w, self.h, self.h_command, &self.fonts);
        } else {
            self.current_dialog = None;
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        if w <= 0 || h <= 0 || (self.w == w && self.h == h) {
            return;
        }
        self.chat_button_press = None;
        let camera = &mut self.game.camera_main;
        let camera_x = camera.x_cam + self.w / 2 - w / 2;
        let camera_y = camera.y_cam + self.h / 2 - h / 2;
        self.w = w;
        self.h = h;
        let saved_sec = self.login.section;
        let saved_user = self.login.tf_username.get_text().to_string();
        let saved_pass = self.login.tf_password.get_text().to_string();
        self.bg.init(w, h);
        self.load_map.update_viewport(w, h);
        camera.set_all(self.load_map.limit_w, self.load_map.limit_h, camera_x, camera_y);
        if let Some(background) = self.game.map_back.as_mut() {
            background.resize_viewport(w);
        }
        self.login = ManDangNhap::new(
            w,
            h,
            self.is_touch,
            &self.sys,
            self.index_server,
            &self.lang_server,
            &self.assets,
            &self.fonts,
            &self.text,
        );
        self.login.set_logo_for_lang(self.is_vn_language, self.sys.is_ip_truc_tiep);
        self.login.tf_username.set_text(&saved_user);
        self.login.tf_password.set_text(&saved_pass);
        self.login.section = saved_sec;
        self.login.set_cmd_cap(&self.text, &self.sys, self.index_server, self.is_touch);
        self.login.set_screen(h, self.is_touch);
        self.select_char.recompute_slots(w, h);
        self.select_char.cmd_exit.set_pos(
            self.assets.fra_back.frame_width / 2,
            h - self.assets.fra_back.frame_height / 2,
            true,
            self.text.exit,
        );
        self.game.resize(w, h);
        self.game.msg_chat.reflow_history(&self.fonts);
        if let Some(screen) = self.create_char.as_mut() { screen.resize(w, h, self.h_command, self.is_touch); }
        if let Some(dialog) = self.current_dialog.as_mut() { dialog.resize(w, h, self.h_command, &self.fonts); }
        self.game.input_dialog.resize(w, h, self.h_command);
        self.menu2.resize(w, h, self.h_command, &self.fonts);
        self.set_item_view_size(w, h);
    }

    pub fn set_item_view_size(&mut self, w: i32, h: i32) {
        let was_picking_food = self.game.tab_screen.pet_food_target().is_some();
        self.game.tab_screen.set_item_view_size(w, h);
        if !self.game.tab_screen.cell_tooltips_enabled()
            && (self.menu2.pet_profile.is_some()
                || was_picking_food && self.menu2.menu_items.iter().any(|cmd| {
                    cmd.index_menu == 67 && cmd.pet_food_target.is_some()
                }))
        {
            self.menu2.do_close_menu();
        }
    }

    pub fn show_login(&mut self) {
        self.server_events.reset();
        self.character_list_revision = 0;
        self.managed_creation_pending = false;
        self.login_reward_until = None;
        self.local_death_by_pk = false;
        self.game.battlefield_code_submitted = false;
        self.area_request = None;
        self.farm_area_reply = None;
        self.farm_stone = DaDichChuyen::default();
        self.captcha_monster_id = None;
        self.ghost_prompt.reset();
        self.game.hud.ghost_prompt_active = false;
        self.chat_button_press = None;
        self.ship_trip = None;
        self.ship_landing = false;
        self.selected_character_id = None;
        self.local_role = None;
        self.paid_area_until_ms = 0;
        self.level_progress = None;
        self.awaiting_server_hotkeys = false;
        self.relogin_at_ms = None;
        self.reset_auto_settings_sync();
        self.resume_character_id = None;
        self.bg.init(self.w, self.h);
        self.current_screen = LoaiManHinh::Login;
        self.current_dialog = None;
        self.menu2.is_show_menu = false;
        self.login.is_auto_login = false;
        self.login.section = 0;
        self.login.set_cmd_cap(&self.text, &self.sys, self.index_server, self.is_touch);
        self.login.set_screen(self.h, self.is_touch);
    }

    pub fn start_ok_dialog(&mut self, msg: &str) {
        if self.capture_farm_material_notice(msg) { return; }
        if self.current_screen == LoaiManHinh::Sailing {
            if let Some(trip) = &mut self.ship_trip {
                let notice = msg.trim_start().trim_end_matches(|c: char| {
                    c.is_whitespace() || matches!(c, '.' | ',' | '!' | '…')
                }).to_lowercase();
                if matches!(notice.as_str(), "xin chờ" | "vui lòng chờ" | "xin cho" | "please wait") {
                    trip.wait_notice_until_ms = current_time_millis() + 2_000;
                    return;
                }
            }
        }
        let cmd = LenhGiaoDien::new("Ok", -1, 0, NoiNhanLenh::MsgDialog);
        self.current_dialog = Some(HopThongBao::new_ok(
            msg,
            cmd,
            self.w,
            self.h,
            self.h_command,
            &self.fonts,
        ));
    }

    fn add_world_channel_history(&mut self, text: &str) -> bool {
        let notice = knight_client::fold_vietnamese(text);
        if notice.trim_end_matches(|ch: char| ch.is_whitespace() || matches!(ch, '.' | '!' | '…')) == "xin cho" {
            return false;
        }
        self.game.msg_chat.add_java_chat("Tin đến", "Kênh TG - ", text, false, &self.fonts);
        true
    }

    pub fn start_wait_dialog(&mut self, msg: &str, cancel: Option<LenhGiaoDien>) {
        self.current_dialog = Some(HopThongBao::new_wait(
            msg,
            cancel,
            self.w,
            self.h,
            self.h_command,
            &self.fonts,
        ));
    }

    pub fn connect_and_login(&mut self, username: String, password: String) {
        if self.relogin_at_ms.is_some() {
            return;
        }
        self.startup_problem = None;
        if username == "doiip" && password == "master" {
            self.link_ip = "http://hiepsionline.com/srvip2/".to_string();
            self.start_ok_dialog("Da doi ip thanh cong");
            return;
        }
        if !username.is_empty() && username != "1" {
            self.login.save_user_pass();
        }
        if !self.session.is_connected() {
            if let Some(sv) = self.sys.list_server.get(self.index_server as usize) {
                let port = self.port_server.get(self.index_server as usize).copied().unwrap_or(GAME_PORT);
                self.session.connect(&sv.host, port);
            }
        }
        self.last_login = Some((self.index_server, username.clone(), password.clone()));
        DichVuMang::login(
            &self.session,
            &username,
            &password,
            VERSION_STR,
            1,
            0,
            -1,
            -1,
            true,
            self.index_res,
            self.login.index_info_login,
            self.low_graphic,
            self.index_char_par,
            "",
        );
        DichVuMang::send_cmd_server(&self.session, 61);
        let cancel = LenhGiaoDien::new(self.text.close, 7, 0, NoiNhanLenh::MsgDialog);
        self.start_wait_dialog(self.text.dangdangnhap, Some(cancel));
    }

    pub fn managed_relogin_pending(&self) -> bool {
        self.relogin_at_ms.is_some()
    }

    pub(crate) fn login_notice_detail(&self, message: &str) -> String {
        let detail = match self.last_login.as_ref() {
            Some((_, _, password)) if !password.is_empty() => message.replace(password, "•••"),
            _ => message.to_owned(),
        };
        detail.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect()
    }

    pub fn preserve_managed_auto_settings(&mut self) {
        self.auto_settings_dirty |= AUTO_HPMP | AUTO_PICKUP | AUTO_BUFF;
    }

    pub(crate) fn consume_login_reward(&mut self, title: &str, now: Instant) -> bool {
        if !self.login_reward_until.is_some_and(|until| now < until)
            || !matches!(self.current_screen, LoaiManHinh::LoadMap | LoaiManHinh::Game)
            || self.game.lottery_screen.is_show
            || self.game.tab_screen.is_show
        {
            return false;
        }
        let title = crate::managed_client::folded(title);
        let caption = title.trim_end_matches(|ch: char| ch.is_whitespace() || matches!(ch, ':' | '：'));
        if !caption.split_whitespace().eq(["ban", "nhan", "duoc"]) {
            return false;
        }
        self.login_reward_until = None;
        true
    }

    pub(crate) fn suppress_managed_auto_summary(&mut self) {
        self.managed_auto_summary_suppressed = true;
        self.auto_summary_pending = false;
        self.auto_summary_shown = true;
        if self.current_dialog.as_ref().is_some_and(|dialog| {
            dialog.dlg_type == crate::ui::msg_dialog::DLG_SHOW_INFO
                && dialog.name_dialog == "Auto" && dialog.server_dialog_meta.is_none()
        }) {
            self.current_dialog = None;
        }
    }

    fn current_server_name(&self) -> String {
        self.sys
            .list_server
            .get(self.index_server as usize)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Server".to_string())
    }

    fn hotkey_record_key(&self) -> Option<String> {
        let actor_id = self.game.player.main.id;
        let id = self.selected_character_id.or_else(|| (actor_id > 0).then_some(actor_id))?;
        self.character_record_key_for("skill_keys", id)
    }

    fn character_record_key_for(&self, prefix: &str, id: i32) -> Option<String> {
        let server = self.sys.list_server.get(self.index_server as usize)?;
        let port = self.port_server.get(self.index_server as usize).copied().unwrap_or(19129);
        let host: String = server.host.chars().map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') { c.to_ascii_lowercase() } else { '_' }
        }).collect();
        Some(format!("{prefix}_{host}_{port}_{id}"))
    }

    pub(crate) fn attendance_record_key(&self) -> Option<String> {
        self.character_record_key_for("farm_attendance", self.selected_character_id?)
    }

    pub(crate) fn main_quest_record_key(&self) -> Option<String> {
        self.character_record_key_for("farm_main_quest_done", self.selected_character_id?)
    }

    pub(crate) fn entered_selected_character(&self) -> bool {
        let actor_id = self.game.player.main.id;
        self.selected_character_id.is_some_and(|id| id == actor_id || i32::from(id as i16) == actor_id)
    }

    pub(crate) fn battlefield_record_key(&self) -> Option<String> {
        let id = self.selected_character_id.or_else(|| (self.game.player.main.id > 0).then_some(self.game.player.main.id))?;
        self.character_record_key_for("battle_registration", id)
    }

    fn save_hotkey_layout(&mut self) {
        let saved = self.hotkey_record_key().is_some_and(|key| {
            try_save_rms(&key, &self.game.skills.hotkey_bytes()).is_ok()
        });
        if !saved {
            self.game.add_info_char("Chưa lưu được phím tắt xuống máy.");
        }
    }

    pub(crate) fn save_hotkey_assignment(&mut self) {
        self.save_hotkey_layout();
        self.awaiting_server_hotkeys = false;
        if self.selected_character_id.is_some() && self.session.is_connected() {
            self.send_hotkey_layout();
        }
    }

    fn send_hotkey_layout(&self) {
        let bytes = self.game.skills.server_hotkey_bytes();
        DichVuMang::save_rms_server(&self.session, 0, 0, Some(&bytes));
    }

    pub(crate) fn receive_server_hotkeys(&mut self, bytes: &[u8]) {
        if !self.awaiting_server_hotkeys || self.selected_character_id.is_none() {
            return;
        }
        if bytes.is_empty() {
            self.awaiting_server_hotkeys = false;
            if self.game.skills.server_hotkey_bytes() != crate::skill::BoKyNang::default().server_hotkey_bytes() {
                self.send_hotkey_layout();
            }
        } else if bytes.len() == crate::skill::SERVER_HOTKEY_BYTES && self.game.skills.restore_hotkeys(bytes) {
            self.awaiting_server_hotkeys = false;
            self.save_hotkey_layout();
        }
    }

    fn reset_auto_settings_sync(&mut self) {
        self.auto_summary_pending = false;
        self.auto_summary_shown = false;
        self.game.hud.set_touch_layout(false);
        self.server_auto_settings = None;
        self.awaiting_server_auto_settings = false;
        self.auto_settings_dirty = 0;
        self.server_auto_info_settings = None;
        self.awaiting_server_auto_info = false;
        self.auto_info_dirty = false;
        self.auto_touch_layout_dirty = false;
    }

    fn auto_info_record_key(&self) -> Option<String> {
        self.character_record_key_for("auto_info", self.selected_character_id?)
    }

    fn valid_auto_info_settings(bytes: &[u8]) -> bool {
        (1..=i16::MAX as usize).contains(&bytes.len())
            && bytes[0] <= 1 && bytes.get(1).is_none_or(|&flag| flag <= 1)
    }

    fn restore_auto_info_settings(&mut self) {
        self.server_auto_info_settings = None;
        self.auto_info_dirty = false;
        self.auto_touch_layout_dirty = false;
        self.game.hud.is_show_info_auto = true;
        self.game.hud.set_touch_layout(false);
        if let Some(bytes) = self.auto_info_record_key().and_then(|key| load_rms(&key))
            .filter(|bytes| Self::valid_auto_info_settings(bytes))
        {
            self.game.hud.is_show_info_auto = bytes.get(1).copied().unwrap_or(1) == 1;
            self.game.hud.set_touch_layout(bytes[0] == 1);
            self.server_auto_info_settings = Some(bytes);
        }
        self.awaiting_server_auto_info = self.selected_character_id.is_some() && self.session.is_connected();
        if self.awaiting_server_auto_info {
            DichVuMang::save_rms_server(&self.session, 1, 4, None);
        }
    }

    fn current_auto_info_bytes(&self) -> Vec<u8> {
        // MainRMS.setSaveTouch: [isLevelPoint, isShowInfoAuto], then opaque extensions.
        let mut bytes = self.server_auto_info_settings.clone().unwrap_or_else(|| vec![0, 1]);
        if bytes.len() < 2 { bytes.resize(2, 1); }
        bytes[0] = u8::from(self.game.hud.is_level_point);
        bytes[1] = u8::from(self.game.hud.is_show_info_auto);
        bytes
    }

    pub(crate) fn save_auto_info_settings(&mut self) {
        self.auto_info_dirty = true;
        self.persist_auto_info_settings();
    }

    fn save_changed_touch_layout(&mut self) {
        let saved_layout = self.server_auto_info_settings.as_ref()
            .and_then(|bytes| bytes.first()).copied().unwrap_or(0) == 1;
        if saved_layout == self.game.hud.is_level_point { return; }
        self.auto_touch_layout_dirty = true;
        self.persist_auto_info_settings();
    }

    fn persist_auto_info_settings(&mut self) {
        let bytes = self.current_auto_info_bytes();
        if let Some(key) = self.auto_info_record_key() { save_rms(&key, &bytes); }
        self.server_auto_info_settings = Some(bytes.clone());
        if !self.awaiting_server_auto_info && self.selected_character_id.is_some() && self.session.is_connected() {
            DichVuMang::save_rms_server(&self.session, 0, 4, Some(&bytes));
        }
    }

    pub(crate) fn receive_server_auto_info_settings(&mut self, bytes: &[u8]) {
        if !self.awaiting_server_auto_info || self.selected_character_id.is_none()
            || !bytes.is_empty() && !Self::valid_auto_info_settings(bytes)
        { return; }
        self.awaiting_server_auto_info = false;
        let had_local_settings = self.server_auto_info_settings.is_some();
        if !bytes.is_empty() {
            self.server_auto_info_settings = Some(bytes.to_vec());
            if !self.auto_touch_layout_dirty {
                self.game.hud.set_touch_layout(bytes[0] == 1);
            }
            if !self.auto_info_dirty {
                self.game.hud.is_show_info_auto = bytes.get(1).copied().unwrap_or(1) == 1;
            }
        }
        let merged = self.current_auto_info_bytes();
        self.server_auto_info_settings = Some(merged.clone());
        if let Some(key) = self.auto_info_record_key() { save_rms(&key, &merged); }
        if (self.auto_info_dirty || self.auto_touch_layout_dirty || bytes.is_empty() && had_local_settings) && self.session.is_connected() {
            DichVuMang::save_rms_server(&self.session, 0, 4, Some(&merged));
        }
        self.show_auto_login_summary();
    }

    fn show_auto_login_summary(&mut self) {
        // QLTK owns the Farm startup flow. Keep the native preference intact for
        // standalone play, including across character changes and reconnects.
        if self.managed_auto_summary_suppressed {
            self.auto_summary_pending = false;
            self.auto_summary_shown = true;
            return;
        }
        if !self.auto_summary_pending || self.auto_summary_shown
            || self.awaiting_server_auto_settings || self.awaiting_server_auto_info
            || self.current_screen != LoaiManHinh::Game || self.selected_character_id.is_none()
            || self.current_dialog.is_some() || self.menu2.is_show_menu
            || self.game.tab_screen.is_show || self.game.msg_chat.is_show || self.game.chat_bar.is_show
            || self.game.any_phase4_overlay_open() || self.game.pending_dialog_text.is_some()
            || self.game.pending_menu_request.is_some()
        { return; }
        self.auto_summary_pending = false;
        self.auto_summary_shown = true;
        if !self.game.hud.is_show_info_auto { return; }
        let mut sections = Vec::new();
        if self.game.auto_hpmp_enabled {
            sections.push(format!("Tự bơm máu\n  +Sử dụng HP khi còn dưới {}%\n  +Sử dụng MP khi còn dưới {}%",
                self.game.auto_hp_pct, self.game.auto_mp_pct));
        }
        if self.game.auto_get_item_enabled {
            let colors = ["nhặt tất cả", "nhặt từ đồ xanh", "nhặt từ đồ vàng", "nhặt từ đồ tím", "nhặt từ đồ cam", "không nhặt"];
            let potions = ["nhặt tất cả", "chỉ nhặt HP", "chỉ nhặt MP", "không nhặt"];
            let color = if self.game.auto_item_color_filter < 0 { 5 } else { self.game.auto_item_color_filter as usize };
            sections.push(format!("Tự nhặt đồ\n  +Vật phẩm: {}\n  +MP,HP: {}\n  +Vàng: {}",
                colors[color.min(5)], potions[(self.game.auto_potion_mode as usize).min(3)],
                if self.game.auto_money_mode == 0 { "nhặt" } else { "không nhặt" }));
        }
        if self.game.hud.auto_buff_active {
            if self.game.skills.skills.is_empty() {
                self.auto_summary_pending = true;
                self.auto_summary_shown = false;
                return;
            }
            let mut section = String::from("Tự động Buff");
            for (index, id) in self.game.auto_buff_ids.iter().enumerate() {
                if self.game.auto_buff_enabled.get(index) == Some(&true) {
                    if let Some(skill) = self.game.skills.get_skill(i32::from(*id)) {
                        section.push_str("\n  "); section.push_str(&skill.name);
                    }
                }
            }
            sections.push(section);
        }
        if !sections.is_empty() {
            self.current_dialog = Some(HopThongBao::new_show_info("Auto",
                &format!("Tự động đánh\n{}", sections.join("\n")), self.w, self.h, self.h_command, &self.fonts));
        }
    }

    fn auto_settings_record_key(&self) -> Option<String> {
        self.character_record_key_for("auto_settings", self.selected_character_id?)
    }

    fn valid_auto_settings(bytes: &[u8]) -> bool {
        bytes.len() >= 8 && bytes.len() <= i16::MAX as usize && bytes[0] <= 1
            && (10..=90).contains(&bytes[1]) && bytes[1] % 10 == 0
            && (10..=90).contains(&bytes[2]) && bytes[2] % 10 == 0
    }

    fn apply_auto_settings(&mut self, bytes: &[u8]) {
        if self.auto_settings_dirty & AUTO_HPMP == 0 {
            self.game.auto_hpmp_enabled = bytes[0] == 1;
            self.game.auto_hp_pct = i32::from(bytes[1]);
            self.game.auto_mp_pct = i32::from(bytes[2]);
            self.game.hud.auto_hpmp_active = self.game.auto_hpmp_enabled;
        }
        // MainRMS.setSaveAuto: enabled, color, money, potion. Keep invalid tails opaque.
        if self.auto_settings_dirty & AUTO_PICKUP == 0 && bytes[3] <= 1
            && (bytes[4] <= 4 || bytes[4] == 255) && bytes[5] <= 1 && bytes[6] <= 3
        {
            self.game.auto_get_item_enabled = bytes[3] == 1;
            self.game.auto_item_color_filter = bytes[4] as i8;
            self.game.auto_money_mode = bytes[5] as i8;
            self.game.auto_potion_mode = bytes[6] as i8;
            self.game.hud.auto_item_active = self.game.auto_get_item_enabled;
        }
        if self.auto_settings_dirty & AUTO_BUFF == 0 && bytes[7] <= 1 {
            for (i, enabled) in self.game.auto_buff_enabled.iter_mut().enumerate() {
                *enabled = bytes.get(8 + i) == Some(&1);
            }
            self.game.hud.auto_buff_active = bytes[7] == 1 && self.game.auto_buff_enabled.iter().any(|b| *b);
            self.game.refresh_auto_buff_ids();
        }
    }

    fn restore_auto_hpmp_settings(&mut self) {
        self.reset_auto_settings_sync();
        if let Some(bytes) = self.auto_settings_record_key().and_then(|key| load_rms(&key))
            .filter(|bytes| Self::valid_auto_settings(bytes))
        {
            self.apply_auto_settings(&bytes);
            self.server_auto_settings = Some(bytes);
        }
        if self.selected_character_id.is_some() && self.session.is_connected() {
            self.awaiting_server_auto_settings = true;
            DichVuMang::save_rms_server(&self.session, 1, 3, None);
        }
    }

    fn current_auto_settings_bytes(&self) -> Vec<u8> {
        // Merge only edited sections into the original Java slot, preserving unknown tail bytes.
        let mut bytes = self.server_auto_settings.clone().unwrap_or_else(|| {
            let buffs = self.game.skills.skills.iter().filter(|skill| skill.type_skill == 1).count().min(3);
            vec![0; 8 + buffs]
        });
        bytes[..3].copy_from_slice(&[
            u8::from(self.game.auto_hpmp_enabled),
            self.game.auto_hp_pct as u8,
            self.game.auto_mp_pct as u8,
        ]);
        if self.server_auto_settings.is_none() || self.auto_settings_dirty & AUTO_PICKUP != 0 {
            bytes[3] = u8::from(self.game.auto_get_item_enabled);
            bytes[4..7].copy_from_slice(&if self.game.auto_get_item_enabled {
                [self.game.auto_item_color_filter as u8, self.game.auto_money_mode as u8, self.game.auto_potion_mode as u8]
            } else { [0; 3] });
        }
        if self.server_auto_settings.is_none() || self.auto_settings_dirty & AUTO_BUFF != 0 {
            bytes[7] = u8::from(self.game.hud.auto_buff_active);
            let count = self.game.auto_buff_ids.len().min(self.game.auto_buff_enabled.len());
            if bytes.len() < 8 + count { bytes.resize(8 + count, 0); }
            for i in 0..count {
                bytes[8 + i] = u8::from(self.game.auto_buff_enabled[i]);
            }
        }
        bytes
    }

    pub(crate) fn save_auto_hpmp_settings(&mut self) {
        self.save_auto_settings(AUTO_HPMP);
    }

    pub(crate) fn save_auto_pickup_settings(&mut self) {
        self.save_auto_settings(AUTO_PICKUP);
    }

    fn save_auto_buff_settings(&mut self) {
        self.game.refresh_auto_buff_ids();
        self.save_auto_settings(AUTO_BUFF);
    }

    fn save_auto_settings(&mut self, changed: u8) {
        self.auto_settings_dirty |= changed;
        let bytes = self.current_auto_settings_bytes();
        if let Some(key) = self.auto_settings_record_key() {
            if try_save_rms(&key, &bytes).is_err() {
                self.game.add_info_char("Chưa lưu được cài đặt tự động xuống máy.");
            }
        }
        self.server_auto_settings = Some(bytes.clone());
        if !self.awaiting_server_auto_settings && self.selected_character_id.is_some() && self.session.is_connected() {
            DichVuMang::save_rms_server(&self.session, 0, 3, Some(&bytes));
        }
    }

    pub(crate) fn receive_server_auto_settings(&mut self, bytes: &[u8]) {
        if !self.awaiting_server_auto_settings || self.selected_character_id.is_none() {
            return;
        }
        if !bytes.is_empty() && !Self::valid_auto_settings(bytes) {
            return;
        }
        self.awaiting_server_auto_settings = false;
        self.auto_summary_pending = !self.auto_summary_shown;
        if !bytes.is_empty() {
            self.server_auto_settings = Some(bytes.to_vec());
            self.apply_auto_settings(bytes);
        }
        let merged = self.current_auto_settings_bytes();
        self.server_auto_settings = Some(merged.clone());
        if let Some(key) = self.auto_settings_record_key() {
            save_rms(&key, &merged);
        }
        if self.auto_settings_dirty != 0 || bytes.is_empty()
            && (self.game.auto_hpmp_enabled || self.game.auto_get_item_enabled || self.game.hud.auto_buff_active)
        {
            if self.session.is_connected() {
                DichVuMang::save_rms_server(&self.session, 0, 3, Some(&merged));
            }
        }
        self.show_auto_login_summary();
    }

    fn restore_hotkey_layout(&mut self) {
        let Some(key) = self.hotkey_record_key() else { return };
        if load_rms(&key).is_some_and(|raw| self.game.skills.restore_hotkeys(&raw)) {
            return;
        }
        let actor_id = self.game.player.main.id;
        if self.selected_character_id.is_some_and(|id| id != actor_id && i32::from(id as i16) == actor_id)
            && actor_id > 0
        {
            if let Some(raw) = self.character_record_key_for("skill_keys", actor_id).and_then(|legacy| load_rms(&legacy)) {
                if self.game.skills.restore_hotkeys(&raw) {
                    self.save_hotkey_layout();
                }
            }
        }
    }

    /// Populates a 3-slot `SelectCharScreen` preview from local JAR sprites for offline snapshot verification.
    pub fn load_demo_select_char(&mut self) {
        self.bg.init(self.w, self.h);
        let mut chars = Vec::new();
        for i in 0..2i16 {
            let mut ch = DoiTuongGame::new_player(i as i32 + 1, CAT_PLAYER, if i == 0 { "kiemhiep" } else { "phapsu" }, 0, 0);
            ch.clazz = (i * 2) as i8;
            ch.lv = 35 + i * 15;
            ch.set_info(0, 8 + i, i);
            ch.body = i;
            ch.leg = i;
            ch.hat = -1;
            ch.wing = -1;
            ch.weapon_type = 0;
            chars.push(ch);
        }
        self.select_char.set_pos_paint(chars, self.w, self.h);
        self.current_screen = LoaiManHinh::SelectChar;
        self.current_dialog = None;
    }

    /// Opens `CreateCharScreen` directly for offline visual snapshot inspection.
    pub fn load_demo_create_char(&mut self) {
        self.bg.init(self.w, self.h);
        let mut scr = ManTaoNhanVat::new(self.w, self.h, self.is_touch, 0, self.h_command, &self.text);
        scr.index_char = 0;
        scr.camera_sub.x_cam = 0;
        scr.camera_sub.x_to = 0;
        scr.sync_labels(&self.text);
        self.create_char = Some(scr);
        self.current_screen = LoaiManHinh::CreateChar;
        self.current_dialog = None;
    }

    /// Loads a 24x18 demo world combining `MapBackGround`, JAR water/waterfall tiles, NPC & chars for offline preview.
    pub fn load_demo_map(&mut self) {
        self.game.reset_for_char_select(self.w, self.h, self.is_touch);
        self.game.skills.seed_demo_skills();
        self.game.player.main = DoiTuongGame::new_player(1, CAT_PLAYER, "knight_rust", 210, 250);
        self.game.player.main.v_max = 6;
        self.game.player.main.clazz = 0;
        self.game.player.main.lv = 40;
        self.game.player.main.phantram_lv = 425;
        self.game.player.main.hp = 1250;
        self.game.player.main.max_hp = 1500;
        self.game.player.main.mp = 480;
        self.game.player.main.max_mp = 600;
        self.game.player.main.set_info(0, 8, 0);
        self.game.player.main.body = 0;
        self.game.player.main.leg = 0;
        self.game.player.main.weapon_type = 0;

        let mw = 24u8;
        let mh = 18u8;
        let mut raw = vec![mw, mh, 0u8];
        for y in 0..mh {
            for x in 0..mw {
                let b = if y < 6 {
                    0u8
                } else if y >= 15 {
                    37u8 // water tile index (> fWater=26 -> animated tilewater0)
                } else if x == 0 || x == mw - 1 {
                    27u8 // border wall
                } else {
                    1u8 // grass/walkable
                };
                raw.push(b);
            }
        }
        self.load_map.loadmap(
            &raw,
            None,
            self.w,
            self.h,
            self.game.player.main.x,
            self.game.player.main.y,
            &mut self.game.camera_main,
        );
        self.load_map.name_map = "Làng Sói Trắng".to_string();
        self.game.name_map_banner_timer = 0;
        self.game.map_back = Some(NenBanDo::set_background(1, 220, self.load_map.map_w, self.w, self.low_graphic));
        self.load_map.rebuild_minimap(self.game.map_back.as_ref().map(|b| b.color_mini));

        let mut p2 = DoiTuongGame::new_player(2, CAT_PLAYER, "satthu", 275, 258);
        p2.clazz = 1;
        p2.set_info(1, 9, 1);
        p2.body = 1;
        p2.leg = 1;
        p2.weapon_type = 0;
        self.game.vec_players.push(p2);

        let mut p3 = DoiTuongGame::new_player(3, CAT_PLAYER, "phapsu", 140, 265);
        p3.clazz = 2;
        p3.set_info(0, 10, 2);
        p3.body = 2;
        p3.leg = 2;
        p3.weapon_type = 0;
        self.game.vec_players.push(p3);

        self.current_screen = LoaiManHinh::Game;
        self.current_dialog = None;
    }

    pub fn load_demo_phase3(&mut self, mode: &str) {
        self.load_demo_map();
        self.game.seed_phase3_demo(&self.fonts, mode);
        self.game.seed_phase4_demo(&self.fonts, mode);
    }

    pub(crate) fn wait_to_login_again(&mut self, seconds: u8) {
        let character_id = if matches!(self.current_screen, LoaiManHinh::Game | LoaiManHinh::LoadMap) {
            self.select_char.vec_select_char.get(self.select_char.select_char as usize).map(|char| char.id)
        } else {
            None
        };
        self.session.close();
        self.session = self.session.fresh_connection();
        self.reset_world_transition();
        self.show_login();
        self.resume_character_id = character_id;
        self.relogin_at_ms = Some(current_time_millis() + i64::from(seconds) * 1000);
        let cancel = LenhGiaoDien::new("Hủy", 7, 0, NoiNhanLenh::MsgDialog);
        self.start_wait_dialog(&format!("Đăng nhập lại sau {seconds} giây"), Some(cancel));
    }

    pub(crate) fn relog_to_boss_main(&mut self) -> bool {
        if !self.last_login.as_ref().is_some_and(|(server, user, _)| *server == self.index_server && !user.is_empty())
            || self.select_char.vec_select_char.get(self.select_char.select_char as usize)
                .is_none_or(|character| Some(character.id) != self.selected_character_id)
        {
            return false;
        }
        self.wait_to_login_again(2);
        true
    }

    fn update_relogin(&mut self, now: i64) {
        let Some(deadline) = self.relogin_at_ms else { return };
        if now < deadline {
            if let Some(dialog) = &mut self.current_dialog {
                let seconds = (deadline - now + 999) / 1000;
                let text = format!("Đăng nhập lại sau {seconds} giây");
                if dialog.str_info.first() != Some(&text) {
                    dialog.str_info = vec![text];
                }
            }
            return;
        }
        self.relogin_at_ms = None;
        self.current_dialog = None;
        if let Some((server, username, password)) = self.last_login.clone() {
            if server == self.index_server && !username.is_empty() {
                self.connect_and_login(username, password);
                return;
            }
        }
        self.resume_character_id = None;
    }

    fn process_net_events(&mut self) {
        let events = self.session.poll_events();
        for ev in events {
            match ev {
                SuKienMang::Connected => {
                    self.server_events.reset();
                    self.game.battlefield_code_submitted = false;
                    self.ghost_prompt.reset();
                }
                event @ (SuKienMang::ConnectionFail(..) | SuKienMang::Disconnected) => {
                    if self.startup_problem.is_none() {
                        let login_notice = self.current_dialog.as_ref()
                            .filter(|dialog| self.current_screen == LoaiManHinh::Login && !dialog.is_waiting)
                            .map(|dialog| dialog.message().trim())
                            .filter(|message| !message.is_empty() && *message != self.text.disconnect);
                        self.startup_problem = Some(match event {
                            SuKienMang::Disconnected | SuKienMang::ConnectionFail(LoiKetNoi::ServerConnection, _)
                                if login_notice.is_some() => {
                                    let message = login_notice.unwrap();
                                    (LoiKetNoi::login_rejection(message), self.login_notice_detail(message))
                                }
                            SuKienMang::ConnectionFail(problem, detail) => (problem, detail),
                            _ => (LoiKetNoi::ServerConnection, "Mất kết nối với máy chủ game.".into()),
                        });
                    }
                    self.server_events.reset();
                    self.login_reward_until = None;
                    self.game.battlefield_code_submitted = false;
                    self.session.close();
                    self.area_request = None;
                    self.farm_area_reply = None;
                    self.farm_stone = DaDichChuyen::default();
                    self.captcha_monster_id = None;
                    self.ghost_prompt.reset();
                    self.resume_character_id = None;
                    self.select_char.is_select = false;
                    self.select_char.is_send = false;
                    self.select_char.time_select = 0;

                    // Preserve any explicit server notice (e.g. Login_Fail cmd 2 or InfoServer cmd 37)
                    // if the server closes the TCP socket right after sending that dialog.
                    let has_explicit_notice = self
                        .current_dialog
                        .as_ref()
                        .map(|d| !d.is_waiting)
                        .unwrap_or(false);
                    if has_explicit_notice {
                        if self.current_screen == LoaiManHinh::LoadMap {
                            self.bg.init(self.w, self.h);
                            self.current_screen = LoaiManHinh::Login;
                        }
                    } else if matches!(
                        self.current_screen,
                        LoaiManHinh::LoadMap
                            | LoaiManHinh::SelectChar
                            | LoaiManHinh::CreateChar
                            | LoaiManHinh::Game
                    ) {
                        let cmd = LenhGiaoDien::new(self.text.exit, 6, 0, NoiNhanLenh::MsgDialog);
                        self.current_dialog = Some(HopThongBao::new_ok(
                            self.text.disconnect,
                            cmd,
                            self.w,
                            self.h,
                            self.h_command,
                            &self.fonts,
                        ));
                    } else {
                        self.start_ok_dialog(self.text.disconnect);
                    }
                }
                SuKienMang::Message(msg) => {
                    self.handle_server_message(msg);
                    if self.relogin_at_ms.is_some() {
                        break;
                    }
                }
            }
        }
    }

    pub fn handle_server_message(&mut self, msg: GoiTin) {
        if std::mem::take(&mut self.game.battlefield_code_submitted) {
            self.server_events.push(SuKienMayChu::BattlefieldCodeSubmitted);
        }
        match msg.command {
            1 => self.handle_login_ok(&msg),
            2 => {
                self.resume_character_id = None;
                let mut r = msg.reader();
                let reason = r.read_utf().unwrap_or_else(|| self.text.disconnect.to_string());
                if matches!(self.current_screen, LoaiManHinh::Login | LoaiManHinh::SelectChar | LoaiManHinh::CreateChar) {
                    let problem = if reason == self.text.disconnect {
                        LoiKetNoi::ServerConnection
                    } else {
                        LoiKetNoi::login_rejection(&reason)
                    };
                    self.startup_problem = Some((problem, self.login_notice_detail(&reason)));
                }
                self.server_events.push(SuKienMayChu::Notice(reason.clone()));
                self.start_ok_dialog(&reason);
            }
            3 => self.handle_main_char_info(&msg),
            4 => self.handle_object_move(&msg),
            5 => self.handle_char_info(&msg),
            7 => self.handle_monster_info(&msg),
            8 => {
                let mut r = msg.reader();
                if let Some(id) = r.read_short() {
                    if id as i32 != self.game.player.main.id {
                        for o in &mut self.game.vec_players {
                            if o.id == id as i32 && (o.type_object == CAT_PLAYER || o.type_object == CAT_MONSTER) {
                                o.is_stop = true;
                            }
                        }
                        self.game.clear_invalid_focus();
                    }
                }
            }
            6 => self.handle_fire_object(&msg, CAT_PLAYER, CAT_PLAYER),
            9 => self.handle_fire_object(&msg, CAT_PLAYER, CAT_MONSTER),
            10 => self.handle_monster_fire(&msg),
            12 => self.handle_change_map(&msg),
            13 => self.handle_list_char(&msg),
            15 => self.handle_char_wearing(&msg),
            16 => {
                let tab = &self.game.tab_screen;
                let viewing_bag = !tab.is_shop_mode && tab.select_tab == crate::screen::tab_screen::TAB_INVEN;
                let selected = if viewing_bag {
                    self.game.inven.inventory.get(tab.id_select).map(|item| (item.item_category, item.id))
                } else {
                    None
                };
                let mut r = msg.reader();
                if let Some((coin, gold)) = decode_update_inventory(&mut r, &mut self.game.inven, 0) {
                    self.game.player.coin = coin;
                    self.game.player.gold = gold;
                    self.wallet_ready = true;
                }
                if viewing_bag {
                    let items = &self.game.inven.inventory;
                    let index = selected.and_then(|key| {
                        items.iter().position(|item| (item.item_category, item.id) == key)
                    });
                    let tab = &mut self.game.tab_screen;
                    tab.id_select = index.unwrap_or_else(|| tab.id_select.min(items.len().saturating_sub(1)));
                }
                // Auto-bind HP/MP potion hotkeys (`MainItem.setAddHotKey`) so real bag potions display
                for tab in 0..2 {
                    for slot in 0..5 {
                        let hk = self.game.skills.hotkeys[tab][slot];
                        if hk.kind == crate::skill::HOTKEY_POTION
                            && self.game.inven.find_inventory(4, hk.id as i32).is_none()
                        {
                            if let Some(found) = self
                                .game
                                .inven
                                .inventory
                                .iter()
                                .find(|it| it.item_category == 4 && it.type_potion == hk.type_potion && it.num_potion > 0)
                            {
                                self.game.skills.hotkeys[tab][slot].id = found.id as i16;
                            }
                        }
                    }
                }
            }
            17 => {
                let mut r = msg.reader();
                let (Some(killer), Some(mon_id)) = (r.read_short(), r.read_short()) else { return };
                let local_kill = i32::from(killer) == self.game.player.main.id;
                let mut mon_meta = None;
                if let Some((mx, my, mcat, mname, credit)) = self.game.find_object_mut(mon_id as i32, CAT_MONSTER).map(|m| {
                    m.mark_monster_dead(current_time_millis());
                    let credit = local_kill && !std::mem::replace(&mut m.quest_kill_credited, true);
                    (m.x, m.y, m.catalogy_monster, m.name.clone(), credit)
                }) {
                    if knight_client::boss::name_index(&mname).is_some() {
                        self.server_events.push(SuKienMayChu::MonsterDied(i32::from(mon_id)));
                    }
                    self.game.effects.add_end_effect(11, mx, my);
                    if credit {
                        mon_meta = Some((mcat, mname));
                    }
                }
                self.game.clear_invalid_focus();
                if let Some((mcat, mname)) = mon_meta {
                    if let Some(prog) = self.game.inven.update_quest_kill_monster(mcat, &mname) {
                        self.game.add_info_char(prog);
                    }
                }
            }
            19 => {
                let mut r = msg.reader();
                if let Some(d) = decode_item_drop(&mut r) {
                    let owner_id = (d.owner_id != -1).then_some(i32::from(d.owner_id));
                    let origin = self.game.find_object_mut(i32::from(d.obj_id), CAT_MONSTER)
                        .filter(|monster| !monster.is_remove)
                        .map(|monster| (monster.x, monster.y))
                        .or_else(|| {
                            let owner = owner_id?;
                            if owner == self.game.player.main.id {
                                Some((self.game.player.main.x, self.game.player.main.y))
                            } else {
                                self.game.find_object_mut(owner, CAT_PLAYER)
                                    .filter(|player| !player.is_remove)
                                    .map(|player| (player.x, player.y))
                            }
                        });
                    let id = i32::from(d.drop_id);
                    let mut drop = if let Some((x, y)) = origin {
                        DoRot::new(
                            id, d.cat, d.name, x, y, self.load_map.max_w_map,
                            self.load_map.max_h_map, d.icon_id, d.color_name,
                        )
                    } else {
                        DoRot::without_position(id, d.cat, d.name, d.icon_id, d.color_name)
                    };
                    drop.owner_id = owner_id;
                    self.game.inven.register_server_drop(drop);
                }
            }
            20 => {
                let mut r = msg.reader();
                let cat = r.read_byte().unwrap_or(0);
                let drop_id = r.read_short().unwrap_or(-1) as i32;
                let collector = r.read_short().unwrap_or(-1) as i32;
                let collector_position = if collector == self.game.player.main.id {
                    let player = &self.game.player.main;
                    Some((player.x, player.overhead_y() + player.h_one / 2))
                } else {
                    self.game.find_object_mut(collector, CAT_PLAYER)
                        .filter(|player| !player.is_remove)
                        .map(|player| (player.x, player.overhead_y() + player.h_one / 2))
                };
                let pull_to_player = collector == self.game.player.main.id && self.game.auto_get_item_enabled;
                let picked = self
                    .game
                    .inven
                    .active_drops
                    .iter_mut()
                    .find(|d| d.id == drop_id && d.type_object == cat && !d.is_remove && !d.is_run_attack)
                    .map(|drop| {
                        let name = drop.name.clone();
                        let cname = drop.color_name;
                        let img_id = drop.image_id;
                        match (drop.ground_position(), collector_position) {
                            (Some(_), Some((x, y))) if pull_to_player => drop.pull_to_local_collector(x, y),
                            (Some(_), Some((x, y))) => drop.start_pickup(x, y),
                            _ => drop.is_remove = true,
                        }
                        (name, cname, img_id)
                    });
                if let Some((name, cname, img_id)) = picked {
                    if (cat == 5 || cat == 4 || cat == 7) && collector == self.game.player.main.id {
                        if let Some(prog) = self.game.inven.update_quest_get_item(cat, img_id, &name) {
                            self.game.add_info_char(prog);
                        }
                    }
                    let num_color = if cat == 3 && cname > 0 {
                        -(cname as i32)
                    } else {
                        HieuUngSo::COLOR_PUT_ITEM
                    };
                    if let Some((x, y)) = collector_position {
                        self.game.effects.add_num(name, x, y, num_color);
                    }
                }
            }
            21 => {
                let mut r = msg.reader();
                let n = r.read_byte().unwrap_or(0).max(0) as usize;
                self.game.inven.item_more_info.clear();
                for _ in 0..n {
                    let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                    let aval = r.read_int().unwrap_or(0);
                    self.game
                        .inven
                        .item_more_info
                        .push(crate::model::item::ChiTietThuocTinh::new(aid, aval));
                }
            }
            23 => {
                let mut r = msg.reader();
                if let Some(res) = decode_npc_info(&mut r, &mut self.game.inven) {
                    match res {
                        TinNpcNhan::SpeechBubble { npc_id, text } => {
                            self.current_dialog = None;
                            if let Some(actor) = self.game.vec_players.iter_mut().rev().find(|actor| {
                                let id = i32::from(npc_id);
                                let wire = if actor.is_npc_server {
                                    i32::from(actor.id_image)
                                } else if actor.type_object == CAT_PLAYER {
                                    i32::from(actor.is_bot)
                                } else {
                                    actor.id
                                };
                                actor.is_npc_actor() && (wire == id || (actor.type_object == CAT_NPC && actor.id == id))
                            }).filter(|actor| !actor.is_remove) {
                                actor.popup_chat = Some(crate::effect::BongChat::new(
                                    &text, actor.x, actor.overhead_y() - 30, true, &self.fonts, 14,
                                ));
                            }
                        }
                        TinNpcNhan::OpenShop(shop) => {
                            if self.awaiting_farm_shop(Instant::now()) && shop.raw_tab == 0 && shop.kind == crate::model::item::LoaiCuaHang::Normal {
                                self.farm_potion_shop = Some(shop.clone());
                                self.farm_shop_until = None;
                                return;
                            }
                            self.menu2.do_close_menu();
                            self.game.pending_dynamic_menu = None;
                            let is_single = shop.is_single_tab;
                            self.game.inven.active_shop = Some(shop);
                            self.game.tab_screen.open_shop_with_kind(is_single);
                            self.current_dialog = None;
                        }
                        TinNpcNhan::OpenChest { title } => {
                            self.menu2.do_close_menu();
                            self.game.pending_dynamic_menu = None;
                            if self.game.inven.chest.is_empty() && self.session.is_connected() {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    &self.session,
                                    crate::net::phase4_service::GoiLenhPhu::build_update_char_chest(-1, 0, 0, 0),
                                );
                            }
                            self.game.inven.active_shop = Some(crate::model::item::CuaHangNpc {
                                title,
                                id_tab: 9,
                                raw_tab: 3,
                                kind: crate::model::item::LoaiCuaHang::InvenAndChest,
                                id_seller: 0,
                                cmd_name: String::new(),
                                is_clan: false,
                                is_single_tab: false,
                                items: Vec::new(),
                            });
                            self.game.tab_screen.open_shop();
                            self.current_dialog = None;
                        }
                        TinNpcNhan::OpenRebuild {
                            title,
                            raw_tab,
                            medal_mats,
                        } => {
                            self.menu2.do_close_menu();
                            self.game.pending_dynamic_menu = None;
                            use crate::model::item::VatPham;
                            use crate::model::rebuild::{LoaiVatLieuRen, CheDoRen};
                            self.game.rebuild.mode = match raw_tab {
                                9 => CheDoRen::ReplacePlus,
                                14 => CheDoRen::KhamNgoc,
                                15 => CheDoRen::GhepNgoc,
                                16 => CheDoRen::DucLo,
                                12 | 18 | 19 | 20 => CheDoRen::Any,
                                _ => CheDoRen::Rebuild,
                            };
                            self.game.rebuild.any_sub = match raw_tab {
                                12 => LoaiVatLieuRen::HopNguyenLieu,
                                19 => LoaiVatLieuRen::CreateMedal,
                                20 => LoaiVatLieuRen::UpgradeMedal,
                                _ => LoaiVatLieuRen::HopRac,
                            };
                            self.game.rebuild.is_tab_hop_nl = raw_tab == 12;
                            self.game.rebuild.content_show = title;
                            self.game.rebuild.item_re = None;
                            self.game.rebuild.item_plus = None;
                            self.game.rebuild.item_free = None;
                            self.game.rebuild.item_wing = None;
                            self.game.rebuild.vec_gem.clear();
                            self.game.rebuild.num_of_gem = Default::default();
                            self.game.rebuild.num_color = [0; 5];
                            self.game.rebuild.ti_le_may_man.clear();
                            self.game.rebuild.is_lucky = false;
                            self.game.rebuild.selected_luck = None;
                            self.game.rebuild.is_dap_nhanh = false;
                            self.game.rebuild_panel.info_scroll = 0;
                            self.game.rebuild.is_begin_eff = 0;
                            self.game.rebuild.is_next_rebuild = 0;
                            self.game.rebuild.eff_timer = 0;
                            if raw_tab == 19 {
                                for (idx, (mid, mqty)) in medal_mats.into_iter().take(5).enumerate() {
                                    let have: i32 = self
                                        .game
                                        .inven
                                        .inventory
                                        .iter()
                                        .filter(|it| it.item_category == 7 && it.id == mid as i32)
                                        .map(|it| it.num_potion as i32)
                                        .sum();
                                    let mat = if let Some(mut mat) = self.game.inven.material_tem.get(&mid).cloned() {
                                        mat.num_potion = mqty;
                                        mat
                                    } else {
                                        VatPham::new_material(
                                            mid as i32,
                                            format!("Nguyên liệu #{mid}"),
                                            mid,
                                            7,
                                            0,
                                            0,
                                            String::new(),
                                            0,
                                            0,
                                            mqty,
                                            1,
                                            1,
                                        )
                                    };
                                    self.game.rebuild.num_of_gem[idx] = format!("{have}/{mqty}");
                                    self.game.rebuild.num_color[idx] = if have >= mqty as i32 { 1 } else { 0 };
                                    self.game.rebuild.vec_gem.push(mat);
                                }
                            }
                            self.game.inven.active_shop = None;
                            self.game.rebuild_panel.is_show = false;
                            self.game.tab_screen.open_rebuild_tab();
                            self.current_dialog = None;
                        }
                    }
                }
            }
            25 => {
                let mut r = msg.reader();
                decode_item_template(&mut r, &mut self.game.inven);
            }
            26 => self.handle_catalogy_monster(&msg),
            27 => {
                let mut r = msg.reader();
                let obj_id = r.read_short().unwrap_or(-1) as i32;
                let obj_type = r.read_byte().unwrap_or(0);
                let text = r.read_utf().unwrap_or_default();
                if !text.trim().is_empty() {
                    self.game.add_player_chat_bubble(obj_id, obj_type, &text, &self.fonts);
                    let sender_name = if obj_id == self.game.player.main.id && obj_type == CAT_PLAYER {
                        self.game.player.main.name.clone()
                    } else {
                        self.game
                            .find_object_mut(obj_id, obj_type)
                            .map(|o| o.name.clone())
                            .unwrap_or_else(|| "Player".into())
                    };
                    self.game.msg_chat.add_java_chat(
                        "Tin đến",
                        &format!("{sender_name}: "),
                        &text,
                        false,
                        &self.fonts,
                    );
                }
            }
            28 => {
                let mut r = msg.reader();
                decode_get_item_tem(&mut r, &mut self.game.inven);
            }
            29 => {
                let mut r = msg.reader();
                decode_skill_list(&mut r, &mut self.game.skills);
                self.game.refresh_auto_buff_ids();
            }
            30 => {
                let mut r = msg.reader();
                let (Some(oid), Some(pct), Some(xp)) = (r.read_short(), r.read_short(), r.read_int()) else { return };
                let oid = i32::from(oid);
                if oid == self.game.player.main.id {
                    self.game.player.main.phantram_lv = pct;
                    if let Some((_, progress)) = &mut self.level_progress {
                        *progress = server_exp_tenths(pct);
                    }
                    let x = self.game.player.main.x;
                    let y = self.game.player.main.y - self.game.player.main.h_one;
                    self.game.effects.add_num(format!("{xp}xp"), x, y, HieuUngSo::COLOR_XP);
                } else if let Some((ox, oy)) = self.game.find_object_mut(oid, CAT_PLAYER).map(|o| {
                    o.phantram_lv = pct;
                    (o.x, o.y - o.h_one)
                }) {
                    self.game.effects.add_num(format!("{xp}xp"), ox, oy, HieuUngSo::COLOR_XP);
                }
            }
            32 => self.handle_use_potion(&msg),
            33 => {
                let mut r = msg.reader();
                let (Some(oid), Some(new_lv)) = (r.read_short(), r.read_unsigned_byte()) else { return };
                let oid = i32::from(oid);
                if oid == self.game.player.main.id {
                    self.game.player.main.lv = i16::from(new_lv);
                    if let Some((level, progress)) = &mut self.level_progress {
                        if new_lv > 0 && *level != u16::from(new_lv) {
                            *level = u16::from(new_lv);
                            // Wait for the first EXP update for the new level.
                            *progress = None;
                        }
                    }
                    self.game.effects.add_level_up((&self.game.player.main).into(), (self.w, self.h));
                } else if let Some(actor) = self.game.find_object_mut(oid, CAT_PLAYER).map(|o| {
                    o.lv = i16::from(new_lv);
                    crate::effect::AnhNhanVat::from(&*o)
                }) {
                    self.game.effects.add_level_up(actor, (self.w, self.h));
                }
            }
            34 => {
                let mut r = msg.reader();
                let tab = r.read_utf().unwrap_or_default();
                let msg_txt = r.read_utf().unwrap_or_default();
                if !msg_txt.trim().is_empty() {
                    let prefix = if tab == "Tin đến" {
                        self.server_events.push(SuKienMayChu::Notice(msg_txt.clone()));
                        "Thông báo: ".into()
                    } else if matches!(crate::ui::chat::chat_channel_name(&tab), "Thủ lĩnh" | "Bang hội" | "Nhóm") {
                        String::new()
                    } else {
                        format!("{tab}: ")
                    };
                    self.game.receive_tab_chat(&tab, &prefix, &msg_txt, &self.fonts);
                }
            }
            37 => {
                let mut r = msg.reader();
                let s1 = r.read_utf().unwrap_or_default();
                self.server_events.push(SuKienMayChu::Notice(s1.clone()));
                let s2 = r.read_utf().unwrap_or_default();
                let kind = r.read_byte().unwrap_or(0);
                if !s1.is_empty() && s2.is_empty() {
                    // Java's AutoUiHooks also sends plain, one-button notices to Tin đến.
                    if self.current_screen == LoaiManHinh::Game && kind != 15 && !s1.trim().is_empty()
                        && !s1.split(|ch: char| !ch.is_alphanumeric())
                            .any(|word| word.eq_ignore_ascii_case("hp") || word.eq_ignore_ascii_case("mp"))
                    {
                        self.add_world_channel_history(&s1);
                    }
                    if !self.capture_managed_task_notice(&s1) {
                        self.start_ok_dialog(&s1);
                    }
                } else if !s1.is_empty() {
                    self.current_dialog = Some(HopThongBao::new_download(
                        &s1,
                        &s2,
                        self.w,
                        self.h,
                        self.h_command,
                        &self.fonts,
                        &self.text,
                    ));
                }
            }
            40 => {
                let mut r = msg.reader();
                let parsed = (|| {
                    let _action = r.read_byte()?;
                    let class = r.read_byte()?;
                    let _caster = r.read_short()?;
                    let skill = r.read_byte()?;
                    let time = r.read_int()?;
                    let id = i32::from(r.read_short()?);
                    let category = r.read_byte()?;
                    let kind = *crate::skill::M_BUFF_ALL_CLASSES.get(usize::try_from(class).ok()?)?
                        .get(usize::try_from(skill).ok()?)?;
                    Some((id, category, crate::game_objects::main_object::BuffDangCo {
                        kind, effect: 0, expires_at: current_time_millis() + i64::from(time),
                        icon: None, attributes: Vec::new(),
                    }))
                })();
                if let Some((id, category, mut buff)) = parsed {
                    // Java applies addBuff before the optional local details. A
                    // short details tail must not erase an acknowledged buff.
                    if self.game.player.main.id == id && category == CAT_PLAYER {
                        if let Some(previous) = self.game.player.main.buffs.iter()
                            .find(|previous| (previous.kind, previous.effect) == (buff.kind, buff.effect)) {
                            buff.icon = previous.icon;
                            buff.attributes = previous.attributes.clone();
                        }
                        if let Some(icon) = r.read_unsigned_byte() {
                            buff.icon = Some(icon);
                        }
                        let attributes = (|| {
                            let count = usize::try_from(r.read_byte()?).ok()?;
                            let mut attributes = Vec::with_capacity(count);
                            for _ in 0..count {
                                attributes.push(crate::model::item::ChiTietThuocTinh::new(
                                    r.read_unsigned_byte()? as usize, r.read_int()?,
                                ));
                            }
                            Some(attributes)
                        })();
                        if let Some(attributes) = attributes {
                            buff.attributes = attributes;
                        }
                    }
                    self.apply_timed_buff(id, category, buff);
                }
            }
            41 => {
                // diePlayer: victim, killer, killer PK points, killer category.
                let mut r = msg.reader();
                let dead_id = r.read_short().unwrap_or(-1) as i32;
                let killer = (|| Some((i32::from(r.read_short()?), r.read_short()?, r.read_byte()?)))();
                let killer_pk = killer.and_then(|(id, points, category)| {
                    if category != CAT_PLAYER || id == dead_id { return None; }
                    if let Some(actor) = self.game.find_object_mut(id, CAT_PLAYER) {
                        actor.point_pk = points;
                        Some(actor.type_pk == 0)
                    } else {
                        None
                    }
                });
                if dead_id == self.game.player.main.id {
                    if let Some(pk) = killer_pk {
                        self.local_death_by_pk = pk;
                    } else if self.game.player.main.action != AC_DIE
                        || killer.is_some_and(|(_, _, category)| category != CAT_PLAYER)
                    {
                        self.local_death_by_pk = false;
                    }
                    self.game.player.main.hp = 0;
                    self.game.player.main.action = AC_DIE;
                    self.game.effects.add_end_effect(11, self.game.player.main.x, self.game.player.main.y);
                } else if let Some((ox, oy)) = self.game.find_object_mut(dead_id, CAT_PLAYER).map(|o| {
                    o.hp = 0;
                    o.action = AC_DIE;
                    (o.x, o.y)
                }) {
                    self.game.effects.add_end_effect(11, ox, oy);
                }
            }
            42 => {
                // PK mode update
                let mut r = msg.reader();
                let oid = r.read_short().unwrap_or(-1) as i32;
                let pk = r.read_byte().unwrap_or(-1);
                if oid == self.game.player.main.id {
                    self.game.player.type_pk = pk;
                    self.game.player.main.type_pk = pk;
                    if let Some(ppk) = r.read_short() {
                        self.game.player.main.point_pk = ppk;
                    }
                } else if let Some(o) = self.game.find_object_mut(oid, CAT_PLAYER) {
                    o.type_pk = pk;
                }
            }
            52 => {
                let mut r = msg.reader();
                let _ = decode_quest_info(&mut r, &mut self.game.inven);
            }
            53 => {
                let mut r = msg.reader();
                let txt = r.read_utf().unwrap_or_default();
                self.server_events.push(SuKienMayChu::Notice(txt.clone()));
                let kind = r.read_byte().unwrap_or(0);
                self.capture_farm_material_notice(&txt);
                if !txt.trim().is_empty() {
                    match kind {
                        0 => self.game.add_info_char(txt),
                        1 if self.add_world_channel_history(&txt) => {
                            self.game.hud.server_banner = txt;
                            self.game.hud.banner_scroll_x = 0;
                        }
                        _ => {}
                    }
                }
            }
            -30 => {
                let mut r = msg.reader();
                if let Some(dm) = decode_dynamic_menu(&mut r) {
                    self.server_events.push(SuKienMayChu::Menu(dm.npc_id, dm.menu_id));
                    if dm.npc_id == -53 {
                        self.server_events.push(SuKienMayChu::Notice(dm.title.clone()));
                    }
                    if dm.options.is_empty() && !dm.title.is_empty() {
                        self.server_events.push(SuKienMayChu::MenuNotice(dm.npc_id, dm.title.clone()));
                    }
                    let now = Instant::now();
                    if self.capture_farm_material_menu(dm.npc_id, dm.menu_id, &dm.options, now) { return; }
                    if !self.captcha_active() && self.farm_stone.capture_menu(&dm, &self.session, now) { return; }
                    if self.farm_boat.as_ref().is_some_and(|(until, request)| {
                        now < *until && matches!(request, YeuCauDiTau::Menu(id) if i16::from(*id) == dm.npc_id)
                    }) {
                        if let Some(index) = dm.options.iter().position(|label| {
                            matches!(label.trim().to_lowercase().as_str(), "qua đò" | "qua do")
                        }).and_then(|index| i8::try_from(index).ok()) {
                            self.farm_boat = Some((now + Duration::from_secs(5), YeuCauDiTau::Confirm));
                            self.session.send_message(GoiLenhGame::build_dynamic_menu(dm.npc_id, dm.menu_id, index));
                            return;
                        }
                        self.farm_boat = None;
                    }
                    if self.awaiting_farm_shop(now) && dm.npc_id == -3 && dm.menu_id == 0 {
                        if let Some(index) = dm.options.iter().position(|label| {
                            let label = label.trim().to_lowercase();
                            ["dược phẩm", "mua thuốc", "cửa hàng", "mua bình"].iter().any(|option| label.contains(option))
                        }).and_then(|index| i8::try_from(index).ok()) {
                            GoiLenhGame::send(&self.session, GoiLenhGame::build_dynamic_menu(dm.npc_id, dm.menu_id, index));
                            return;
                        }
                        self.farm_shop_until = None;
                    }
                    if self.boss_schedule.wants_reply() {
                        let mut reader = std::mem::take(&mut self.boss_schedule);
                        let captured = reader.capture(self, &dm, now);
                        self.boss_schedule = reader;
                        if captured { return; }
                    }
                    if dm.options.is_empty() {
                        self.menu2.do_close_menu();
                        self.game.pending_dynamic_menu = None;
                        if !dm.title.trim().is_empty() {
                            self.start_ok_dialog(&dm.title);
                        }
                        return;
                    }
                    let opts: Vec<LenhGiaoDien> = dm
                        .options
                        .iter()
                        .enumerate()
                        .map(|(i, label)| LenhGiaoDien::new(label, 30, i as i32, NoiNhanLenh::GameScreen))
                        .collect();
                    let title = dm.title.clone();
                    self.current_dialog = None;
                    self.game.pending_dynamic_menu = Some(dm);
                    self.menu2.start_at(
                        opts,
                        &title,
                        self.w,
                        self.h,
                        self.h_command,
                        self.is_touch,
                        &self.fonts,
                        &self.text,
                    );
                    self.menu2.is_sv = true;
                }
            }
            -32 => {
                // Exact `ReadMessenge.Dialog_server` (`lines 4515-4529`):
                // ALWAYS open a 2-button confirm dialog (`OK` -> sub=1, `Cancel` -> sub=0) sending `cmd -32` back,
                // even when `typeDialog == 0`!
                let mut r = msg.reader();
                let id_dlg = r.read_short().unwrap_or(0);
                let ty_dlg = r.read_byte().unwrap_or(0);
                let txt = r.read_utf().unwrap_or_default();
                self.server_events.push(SuKienMayChu::Notice(txt.clone()));
                self.server_events.push(SuKienMayChu::Confirm(id_dlg, ty_dlg));
                let now = Instant::now();
                if !self.captcha_active() && self.farm_stone.capture_confirm(id_dlg, ty_dlg, &txt, &self.session, now) { return; }
                if self.farm_boat.as_ref().is_some_and(|(until, request)| now < *until && matches!(request, YeuCauDiTau::Confirm)) {
                    let label = txt.to_lowercase();
                    if ["thuyền", "thuyen", "qua đò"].iter().any(|word| label.contains(word)) {
                        let mut reply = GoiTin::new_out(-32);
                        reply.write_short(id_dlg);
                        reply.write_byte(ty_dlg);
                        reply.write_byte(1);
                        self.farm_boat = Some((now + Duration::from_secs(15), YeuCauDiTau::Departing));
                        self.session.send_message(reply);
                        return;
                    }
                    self.farm_boat = None;
                }
                self.menu2.do_close_menu();
                self.current_dialog = Some(HopThongBao::new_server_confirm(
                    &txt,
                    id_dlg,
                    ty_dlg,
                    self.text.close,
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
            }
            -44 => self.handle_new_npc_info(&msg),
            -50 => self.handle_npc_big(&msg),
            -51 => {
                let mut r = msg.reader();
                if let Some(id) = r.read_short() {
                    let rem = r.available();
                    if id == CAPTCHA_IMAGE_ID {
                        if let Some(bytes) = r.read_bytes(rem) {
                            if !self.captcha_active() { self.ghost_prompt.cancel(); }
                            self.ghost_prompt.receive_image(&bytes);
                        }
                        return;
                    }
                    if let Some(bytes) = r.read_bytes(rem) {
                        self.load_map.on_receive_image(id, &bytes);
                        self.world_imgs.on_receive_image(id, &bytes);
                        if id >= 2000 {
                            save_rms(&format!("image{id}"), &bytes);
                            if let Some(img) = decode_png_mimage(&bytes) {
                                if id >= 6000 && id < 7000 {
                                    self.game.skills.store_loaded_image(id, img);
                                } else {
                                    self.game.inven.store_loaded_image(id, img);
                                }
                            }
                        }
                    }
                }
            }
            -52 => {
                if let Some((by, id, img_bytes)) = self.parts.on_receive_part_data(&msg) {
                    if by == 110 {
                        self.game.effects.store_loaded_eff_image(id, &img_bytes);
                        if let Some(box_) = self.current_dialog.as_mut().and_then(|d| d.open_box.as_mut()) {
                            box_.effects.store_loaded_eff_image(id, &img_bytes);
                        }
                    }
                }
            }
            -106 => {
                let mut r = msg.reader();
                decode_material_template(&mut r, &mut self.game.inven);
            }
            -90 | 90 => {
                let mut r = msg.reader();
                let ty = r.read_byte().unwrap_or(0);
                if let Some(id) = r.read_short() {
                    if let Some(o) = self.game.find_object_mut(id as i32, ty) {
                        o.is_stop = true;
                    }
                    if ty == CAT_MONSTER {
                        self.clear_ghost_challenge(i32::from(id));
                    }
                }
            }
            _ => {
                let _ = self.handle_phase4_message(&msg);
            }
        }
    }

    pub(crate) fn apply_timed_buff(
        &mut self,
        id: i32,
        category: i8,
        buff: crate::game_objects::main_object::BuffDangCo,
    ) {
        let actor = if id == self.game.player.main.id && category == CAT_PLAYER {
            Some(&mut self.game.player.main)
        } else {
            self.game.find_object_mut(id, category)
        };
        if let Some(actor) = actor.filter(|actor| !actor.is_remove) {
            let sprite_id = buff.sprite_id();
            actor.set_buff(buff);
            self.game.effects.prioritize_eff_image(sprite_id);
        }
    }

    fn handle_login_ok(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        if let Some(s) = r.read_short() {
            if let Some(bytes) = r.read_bytes(s.max(0) as usize) {
                self.load_map.load_table_map_bytes(&bytes);
            }
        }
    }

    fn handle_list_char(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let list = (|| {
            let count = r.read_unsigned_byte()?;
            if count > 3 { return None; }
            let mut list = Vec::with_capacity(usize::from(count));
            for _ in 0..count {
                let id = r.read_int()?;
                let name = r.read_utf()?;
                let head = i16::from(r.read_byte()?);
                let hair = i16::from(r.read_byte()?);
                let eye = i16::from(r.read_byte()?);
                let mut wearing = [-1i8; 12];
                for _ in 0..r.read_unsigned_byte()? {
                    let slot = r.read_unsigned_byte()?;
                    let value = r.read_byte()?;
                    if let Some(item) = wearing.get_mut(usize::from(slot)) {
                        *item = value;
                    }
                }
                let mut ch = DoiTuongGame::new_player(id, CAT_PLAYER, &name, 0, 0);
                ch.lv = r.read_short()?;
                ch.clazz = r.read_byte()?;
                r.read_byte()?;
                r.read_byte()?;
                let clan_id = r.read_short()?;
                if clan_id >= 0 {
                    ch.my_clan = Some(BangCuaNhanVat {
                        id: 0, id_icon: clan_id, short_name: r.read_utf()?, chuc_vu: r.read_byte()?,
                    });
                }
                ch.set_info(head, eye, hair);
                ch.set_wearing_list_char(&wearing);
                list.push(ch);
            }
            Some(list)
        })();
        let Some(list) = list else { return };

        self.startup_problem = None;
        self.character_list_revision += 1;
        self.selected_character_id = None;
        self.awaiting_server_hotkeys = false;
        self.reset_auto_settings_sync();
        if !self.login.tf_username.get_text().is_empty() {
            self.login.save_user_pass();
        }
        save_rms("isIndexServer", &[self.index_server as u8]);
        self.logo.save_selected_server(&self.sys, self.index_server);
        // Preserve `cmd 25` templates across `listChar`.
        self.game.reset_for_char_select(self.w, self.h, self.is_touch);
        self.current_dialog = None;

        let empty = list.is_empty();
        self.select_char.set_pos_paint(list, self.w, self.h);
        self.bg.init(self.w, self.h);
        if let Some(id) = self.resume_character_id.take() {
            if let Some(slot) = self.select_char.vec_select_char.iter().position(|char| char.id == id) {
                self.select_char.select_char = slot as i32;
                self.enter_game_with_character(id);
                return;
            }
        }
        if empty {
            self.create_char = Some(ManTaoNhanVat::new(
                self.w,
                self.h,
                self.is_touch,
                0,
                self.h_command,
                &self.text,
            ));
            self.current_screen = LoaiManHinh::CreateChar;
        } else {
            self.current_screen = LoaiManHinh::SelectChar;
        }
    }

    pub(crate) fn request_area_list(&mut self, manual: bool, now: Instant) -> bool {
        let request = if manual { YeuCauKhu::Manual } else { YeuCauKhu::Automatic };
        self.request_area_list_owned(request, now)
    }

    pub(crate) fn request_boss_area_list(&mut self, now: Instant) -> bool {
        self.request_area_list_owned(YeuCauKhu::Boss, now)
    }

    pub(crate) fn request_battlefield_area_list(&mut self, now: Instant) -> bool {
        self.request_area_list_owned(YeuCauKhu::Battlefield, now)
    }

    fn request_area_list_owned(&mut self, owner: YeuCauKhu, now: Instant) -> bool {
        use crate::clib::diagnostics::record;
        let manual = owner == YeuCauKhu::Manual;

        if !self.session.is_connected() {
            record(format_args!("area list unavailable: disconnected manual={manual}"));
            if manual {
                self.game.add_info_char("Mất kết nối, chưa thể lấy danh sách khu.");
            }
            return false;
        }
        if let Some((until, pending)) = self.area_request {
            if now < until {
                if !manual || pending == YeuCauKhu::Manual {
                    return false;
                }
                record(format_args!("area list: manual supersedes automatic request"));
            }
        }
        if manual {
            self.farm_area_reply = None;
            self.boss_area_reply = None;
            self.battlefield_area_reply = None;
        }
        let request = crate::net::phase4_service::GoiLenhPhu::build_request_area();
        if !self.session.try_send_message(request) {
            record(format_args!("area list request cmd=54 queue unavailable manual={manual}"));
            if manual {
                self.game.add_info_char("Chưa gửi được yêu cầu danh sách khu.");
            }
            return false;
        }
        self.area_request = Some((now + Duration::from_secs(5), owner));
        record(format_args!("area list request cmd=54 map={} area={} manual={manual}",
            self.load_map.id_map, self.load_map.area + 1));
        true
    }

    pub(crate) fn manual_area_open(&self, now: Instant) -> bool {
        self.area_request.is_some_and(|(until, request)| request == YeuCauKhu::Manual && now < until)
            || (self.menu2.is_show_menu && self.menu2.name_menu == "Khu vực")
    }

    pub(crate) fn discard_farm_area_request(&mut self) {
        self.farm_area_reply = None;
        if let Some((_, request @ YeuCauKhu::Automatic)) = &mut self.area_request {
            // The server does not include a request ID. Drain the reply before asking again.
            *request = YeuCauKhu::Discarded;
        }
    }

    pub(crate) fn discard_boss_area_request(&mut self) {
        self.boss_area_reply = None;
        if let Some((_, request @ YeuCauKhu::Boss)) = &mut self.area_request {
            *request = YeuCauKhu::Discarded;
        }
    }

    pub(crate) fn discard_battlefield_area_request(&mut self) {
        self.battlefield_area_reply = None;
        if let Some((_, request @ YeuCauKhu::Battlefield)) = &mut self.area_request {
            *request = YeuCauKhu::Discarded;
        }
    }

    fn expire_area_request(&mut self, now: Instant) {
        let Some((until, request)) = self.area_request else { return };
        if now < until {
            return;
        }
        self.area_request = None;
        let manual = request == YeuCauKhu::Manual;
        crate::clib::diagnostics::record(format_args!(
            "area list timeout map={} area={} manual={manual}", self.load_map.id_map, self.load_map.area + 1,
        ));
        if manual {
            self.game.add_info_char("Máy chủ chưa gửi danh sách khu. Hãy bấm Khu để thử lại.");
        }
    }

    fn reset_world_transition(&mut self) {
        self.server_events.reset();
        self.ship_landing = false;
        self.local_death_by_pk = false;
        self.captcha_monster_id = None;
        self.ghost_prompt.cancel();
        self.game.hud.ghost_prompt_active = false;
        self.area_request = None;
        self.farm_area_reply = None;
        self.boss_area_reply = None;
        self.battlefield_area_reply = None;
        self.farm_boat = None;
        self.farm_stone = DaDichChuyen::default();
        self.farm_shop_until = None;
        self.farm_potion_shop = None;
        self.chat_button_press = None;
        self.load_screen.is_next_map = false;
        self.menu2.do_close_menu();
        self.game.info_other.end_details_drag();
        self.is_pointer_down = false;
        self.is_pointer_release = false;
        self.is_pointer_select = false;
        self.is_pointer_move = false;
        self.is_pointer_click = false;
        self.key_hold.fill(false);
        self.key_pressed.fill(false);
        self.game.remove_change_map();
    }

    fn place_player_after_transition(&mut self, x: i32, y: i32) {
        let player = &mut self.game.player;
        player.main.x = x;
        player.main.y = y;
        player.main.x_stand = x;
        player.main.y_stand = y;
        player.main.reset_action();
        player.pos_trans_road.clear();
        player.count_auto_move = 0;
        player.x_stop_move = 0;
        player.y_stop_move = 0;
        player.is_lock_key = false;
        player.is_send_move = true;
        player.focus_pos = None;
        if let Some(pet) = &mut self.game.pet {
            pet.reset_position(x, y);
        }
    }

    pub(crate) fn handle_change_area(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let (Some(area), Some(tile_x), Some(tile_y)) =
            (r.read_byte(), r.read_short(), r.read_short())
        else {
            return;
        };

        crate::clib::diagnostics::record(format_args!(
            "area changed cmd=51 map={} from={} to={}",
            self.load_map.id_map, self.load_map.area + 1, i16::from(area) + 1,
        ));
        self.reset_world_transition();
        self.load_map.area = area;
        let x = i32::from(tile_x) * W_TILE;
        let y = i32::from(tile_y) * W_TILE;
        self.place_player_after_transition(x, y);
        self.game.camera_main.set_camera_with_lim(x - self.w / 2, y - self.h / 2);
        self.current_dialog = None;
        self.load_screen.is_tele = false;
        self.load_screen.is_next_map = true;
        // The load screen acknowledges the transition before normal gameplay resumes.
        self.current_screen = LoaiManHinh::LoadMap;
    }

    pub(crate) fn handle_ship_status(&mut self, mode: i8, seconds: i16) {
        let now = current_time_millis();
        if mode == 2 {
            if let Some(trip) = self.ship_trip.as_mut().filter(|trip| !trip.speed_confirmed) {
                trip.speed_confirmed = true;
                trip.wait_notice_until_ms = 0;
                trip.end_ms = trip.end_ms.min(now + i64::from(self.w) * 20);
                trip.next_arrival_request_ms = trip.next_arrival_request_ms.min(trip.end_ms);
                crate::clib::diagnostics::record(format_args!("ship speed confirmed route={}", trip.route));
            }
            return;
        }
        if mode != 0 || seconds <= 0 {
            return;
        }
        let route = match self.load_map.id_map {
            19 => 1,
            67 => 3,
            _ => return,
        };
        let end_ms = now + i64::from(seconds) * 1000;
        if self.current_screen == LoaiManHinh::Sailing {
            if let Some(trip) = self.ship_trip.as_mut().filter(|trip| trip.route == route) {
                if end_ms < trip.end_ms {
                    trip.end_ms = end_ms;
                    trip.next_arrival_request_ms = trip.next_arrival_request_ms.min(end_ms);
                }
                return;
            }
        }
        self.ship_trip = Some(ChuyenTau {
            route,
            end_ms,
            next_arrival_request_ms: end_ms,
            speed_confirmed: false,
            speed_attempts: 0,
            next_speed_attempt_ms: now,
            wait_notice_until_ms: 0,
        });
        self.menu2.do_close_menu();
        self.current_dialog = None;
        self.bg.init(self.w, self.h);
        self.current_screen = LoaiManHinh::Sailing;
    }

    pub(crate) fn request_ship_speed(&mut self, now: i64) {
        if let Some(trip) = &mut self.ship_trip {
            if !trip.speed_confirmed && trip.speed_attempts < SHIP_SPEED_ATTEMPTS
                && now >= trip.next_speed_attempt_ms && trip.end_ms - now > 10_000
                && self.session.is_connected()
                && self.session.try_send_message(crate::net::phase4_service::GoiLenhPhu::build_use_ship(2))
            {
                trip.speed_attempts += 1;
                trip.next_speed_attempt_ms = now + SHIP_RETRY_MS;
                crate::clib::diagnostics::record(format_args!(
                    "ship speed requested route={} attempt={}", trip.route, trip.speed_attempts,
                ));
            }
        }
    }

    fn handle_change_map(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some((id, px, py, mini, name, map_data, background, item_data, portals, area_info)) = (|| {
            let id = r.read_short()?;
            let px = i32::from(r.read_short()?) * W_TILE;
            let py = i32::from(r.read_short()?) * W_TILE;
            let mini = r.read_short()?;
            let name = r.read_utf()?;
            let map_len = r.read_short()?.max(0) as usize;
            let map_data = r.read_bytes(map_len)?;
            if !map_data.is_empty() {
                let [width, height, _, ..] = map_data.as_slice() else { return None };
                if *width == 0 || *height == 0 || map_data.len() < 3 + usize::from(*width) * usize::from(*height) {
                    return None;
                }
            }
            let bg_type = r.read_byte()?;
            let background = if bg_type >= 0 { Some((bg_type, r.read_short()?)) } else { None };
            let item_len = r.read_short()?.max(0) as usize;
            let item_data = r.read_bytes(item_len)?;
            if !item_data.is_empty() {
                let [hi, lo, ..] = item_data.as_slice() else { return None };
                let count = i16::from_be_bytes([*hi, *lo]).max(0) as usize;
                if item_data.len() < 2 + count * 6 { return None; }
            }
            let count = r.read_byte()?.max(0) as usize;
            let mut portals = Vec::with_capacity(count);
            for _ in 0..count {
                portals.push((r.read_short()?, r.read_short()?, r.read_utf()?));
            }
            let area_info = if r.available() > 0 {
                Some((r.read_byte()?, r.read_byte()?, r.read_byte()?, r.read_boolean().unwrap_or(false)))
            } else {
                None
            };
            Some((id, px, py, mini, name, map_data, background, item_data, portals, area_info))
        })() else { return };

        let first_entry = self.current_screen == LoaiManHinh::LoadMap;
        let ship_landing = self.current_screen == LoaiManHinh::Sailing
            && crate::managed_client::boat_destination(self.load_map.id_map) == Some(id);
        let (tele, area, map_type, is_village) = area_info.unwrap_or((0, 0, 0, false));
        let map_changed = id != self.load_map.id_map || tele == 1;
        self.ship_trip = None;
        self.reset_world_transition();
        if map_changed && self.game.tab_screen.select_tab == TAB_INVEN && !self.game.tab_screen.is_shop_mode {
            self.game.tab_screen.close();
        }
        self.ship_landing = ship_landing;
        self.load_map.id_map = id;
        self.place_player_after_transition(px, py);
        self.load_map.id_map_mini = mini;
        self.load_map.name_map = name;
        self.game.name_map_banner_timer = 80;
        if !map_data.is_empty() {
            self.load_map.loadmap(
                &map_data, Some(&self.session), self.w, self.h, px, py, &mut self.game.camera_main,
            );
        }
        self.game.map_back = background.map(|(kind, height)| {
            NenBanDo::set_background(kind, height, self.load_map.map_w, self.w, self.low_graphic)
        });
        if !map_data.is_empty() {
            self.load_map.m_item_map.clear();
        }
        if !item_data.is_empty() {
            self.load_map.load_item_map(&item_data);
        }
        // Java places the player exactly at the server spawn (no client-side unstuck teleport).
        self.game.player.main.x_stand = self.game.player.main.x;
        self.game.player.main.y_stand = self.game.player.main.y;
        self.game.player.main.to_x = self.game.player.main.x;
        self.game.player.main.to_y = self.game.player.main.y;

        self.load_map.vec_point_change.clear();
        for (x, y, name) in portals {
            let mut pt = CongDoiMap {
                x: i32::from(x),
                y: i32::from(y),
                x2: 0,
                y2: 0,
                dis: 0,
                f: 0,
                vx: 0,
                vy: 0,
                name,
            };
            let n2 = 100;
            if pt.x < n2 {
                pt.x2 = pt.x - 8;
                pt.y2 = pt.y - 18;
                pt.vx = -1;
            } else if pt.x > self.load_map.map_w * W_TILE - n2 {
                pt.dis = 1;
                pt.f = 1;
                pt.x2 = pt.x + 8;
                pt.y2 = pt.y - 18;
                pt.vx = 1;
            } else if pt.y < self.load_map.map_h * W_TILE / 2 {
                pt.y -= 10;
                pt.dis = 2;
                pt.f = 2;
                pt.x2 = pt.x;
                pt.y2 = pt.y + 10;
                pt.vy = -1;
            } else {
                pt.dis = 3;
                pt.f = 2;
                pt.x2 = pt.x;
                pt.y2 = pt.y - 20;
                pt.vy = 1;
            }
            self.load_map.vec_point_change.push(pt);
        }

        let bg_c = self.game.map_back.as_ref().map(|b| b.color_mini);
        self.load_map.rebuild_minimap(bg_c);

        self.load_map.area = area;
        self.load_screen.is_tele = tele == 1;
        self.load_map.type_map = map_type;
        self.game.is_map_lang = is_village;

        self.load_screen.is_next_map = true;
        self.current_dialog = None;
        self.current_screen = LoaiManHinh::Game;
        DichVuMang::ok_change_map(&self.session);
        DichVuMang::send_cmd_server(&self.session, 59);
        if first_entry && self.game.player.main.lv == 1 && self.game.player.is_new_player && self.session.is_connected() {
            if let Some(key) = (self.game.player.main.id > 0)
                .then(|| self.character_record_key_for("intro", self.game.player.main.id)).flatten()
            {
                if load_rms(&key).is_none() {
                    self.start_ok_dialog("Hành trình của bạn bắt đầu ở đây. Hãy tìm NPC có dấu nhiệm vụ để nhận việc. Mở mục Nhiệm vụ để xem tiến độ.");
                    save_rms(&key, &[1]);
                }
            }
        }
    }

    fn handle_main_char_info(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some(id) = r.read_short() else { return };
        let name = r.read_utf().unwrap_or_default().to_lowercase();
        let hp = r.read_int().unwrap_or(100);
        let max_hp = r.read_int().unwrap_or(100);
        let mp = r.read_int().unwrap_or(100);
        let max_mp = r.read_int().unwrap_or(100);
        let head = r.read_byte().unwrap_or(0) as i16;
        let clazz = r.read_byte().unwrap_or(0);
        let eye = r.read_byte().unwrap_or(8) as i16;
        let hair = r.read_byte().unwrap_or(0) as i16;

        let n_info = r.read_unsigned_byte().unwrap_or(0) as usize;
        let mut char_stats = Vec::with_capacity(n_info);
        self.game.inven.eff_skill_resists = ["0".into(), "0".into(), "0".into(), "0".into(), "0".into()];
        for _ in 0..n_info {
            let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
            let aval = r.read_int().unwrap_or(0);
            if (16..=20).contains(&aid) {
                self.game.inven.eff_skill_resists[aid - 16] =
                    crate::model::item::VatPham::no_percent_str(aval);
            }
            if !(23..=26).contains(&aid) {
                char_stats.push(crate::model::item::ChiTietThuocTinh::new(aid, aval));
            }
        }
        self.game.inven.player_info_char = char_stats;
        let lv = r.read_short();
        let phantram_lv = r.read_short();
        self.level_progress = lv.and_then(|level| u16::try_from(level).ok())
            .filter(|&level| level > 0)
            .map(|level| (level, phantram_lv.and_then(server_exp_tenths)));
        self.game.player.diem_tiem_nang = r.read_short().unwrap_or(0);
        self.game.player.diem_ky_nang = r.read_short().unwrap_or(0);
        for row in 0..2 {
            for col in 0..4 {
                self.game.player.tiem_nang[row][col] = r.read_short().unwrap_or(0) as i32;
            }
        }
        for i in 0..21 {
            self.game.skills.cur_lv_skill[i] = r.read_byte().unwrap_or(0) as i32;
        }
        for i in 0..21 {
            self.game.skills.plus_lv_skill[i] = r.read_byte().unwrap_or(0) as i32;
        }
        let type_pk = r.read_byte().unwrap_or(-1);
        let point_pk = r.read_short().unwrap_or(0);
        let max_inven = r.read_byte().unwrap_or(42) as i16;
        self.game.inven.max_inven = max_inven.max(42);
        let clan_id = r.read_short().unwrap_or(-1);
        self.game.player.main.my_clan = if clan_id >= 0 {
            let cid = r.read_int().unwrap_or(0);
            let sname = r.read_utf().unwrap_or_default();
            let cv = r.read_byte().unwrap_or(0);
            Some(BangCuaNhanVat {
                id: cid,
                id_icon: clan_id,
                short_name: sname,
                chuc_vu: cv,
            })
        } else {
            None
        };
        if let (Some(region), Some(until)) = (r.read_utf(), r.read_long()) {
            let region = knight_client::fold_vietnamese(&region).replace([' ', ':'], "");
            self.paid_area_until_ms = if matches!(region.as_str(), "k2" | "khu2") { until } else { 0 };
        }

        if let Some(role) = knight_client::boss::VaiTro::from_player_name(&name).filter(|_| lv.is_some_and(|lv| lv > 0)) {
            if self.local_role.is_some_and(|previous| previous != role || self.game.player.main.id != i32::from(id)) {
                // Tile and area can stay the same when the server swaps the active character.
                self.game.cancel_managed_walk();
                self.game.pause_auto_combat();
                self.game.pending_attack = None;
                self.game.managed_route_pending = true;
                self.farm_stone = DaDichChuyen::default();
                self.farm_boat = None;
                self.discard_farm_area_request();
            }
            self.local_role = Some(role);
            self.local_info_revision = self.local_info_revision.wrapping_add(1);
        }

        {
            self.game.player.type_pk = type_pk;
            let p = &mut self.game.player.main;
            p.id = id as i32;
            p.name = name;
            p.type_object = CAT_PLAYER;
            p.hp = hp;
            p.max_hp = max_hp.max(1);
            p.mp = mp;
            p.max_mp = max_mp.max(1);
            p.clazz = clazz;
            p.lv = lv.unwrap_or(1);
            p.phantram_lv = phantram_lv.unwrap_or(0);
            p.type_pk = type_pk;
            p.point_pk = point_pk;
            p.set_info(head, eye, hair);
        }

        if !self.game.player.is_new_player {
            self.game.player.is_new_player = true;
            self.restore_hotkey_layout();
            self.restore_auto_hpmp_settings();
            self.restore_auto_info_settings();
            if self.selected_character_id.is_some() && self.session.is_connected() {
                self.awaiting_server_hotkeys = true;
                DichVuMang::save_rms_server(&self.session, 1, 0, None);
            }
            DichVuMang::send_cmd_server(&self.session, 59);
        }

        if let Some(fash_len) = r.read_byte() {
            let mut fash = vec![-1i16; fash_len.max(0) as usize];
            for slot in &mut fash {
                *slot = r.read_short().unwrap_or(-1);
            }
            self.game.player.main.id_part_fashion = fash;
        }
        let _naptien = r.read_byte();
        self.game.player.main.id_matna = r.read_short().unwrap_or(-1);
        self.game.player.main.paint_matna_truoc_non = r.read_byte().unwrap_or(1) == 1;
        self.game.player.main.id_phi_phong = r.read_short().unwrap_or(-1);
        self.game.player.main.id_weapon = r.read_short().unwrap_or(-1);
        self.game.player.main.id_horse = r.read_short().unwrap_or(-1);
        self.game.player.main.id_hair = r.read_short().unwrap_or(-1);
        self.game.player.main.id_wing = r.read_short().unwrap_or(-1);
        self.game.player.main.id_name = r.read_short().unwrap_or(-1);
        self.game.player.main.id_body = r.read_short().unwrap_or(-1);
        self.game.player.main.id_leg = r.read_short().unwrap_or(-1);
        self.game.player.main.id_bienhinh = r.read_short().unwrap_or(-1);
    }

    fn handle_object_move(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        if !self.load_screen.is_next_map {
            return;
        }
        while r.available() > 0 {
            let Some(ty) = r.read_byte() else { break };
            let Some(cat) = r.read_short() else { break };
            let Some(id) = r.read_short() else { break };
            let Some(x) = r.read_short() else { break };
            let Some(y) = r.read_short() else { break };
            let Some(by2) = r.read_byte() else { break };

            if by2 == 127 {
                if let Some(o) = self.game.find_object_mut(id as i32, ty) {
                    o.is_remove = true;
                }
                self.game.clear_invalid_focus();
                continue;
            }
            if id as i32 == self.game.player.main.id && ty == CAT_PLAYER {
                let dx = (self.game.player.main.x - x as i32).abs();
                let dy = (self.game.player.main.y - y as i32).abs();
                if dx > 24 || dy > 24 {
                    if let Some(path) = update_find_road(
                        &self.load_map,
                        x as i32 / W_TILE,
                        y as i32 / W_TILE,
                        self.game.player.main.x / W_TILE,
                        self.game.player.main.y / W_TILE,
                        20,
                    ) {
                        self.game.player.is_lock_key = true;
                        self.game.player.is_send_move = false;
                        self.game.player.pos_trans_road = path;
                        self.game.player.count_auto_move = 0;
                        self.game.player.x_stop_move = x as i32;
                        self.game.player.y_stop_move = y as i32;
                    } else {
                        let player = &mut self.game.player;
                        player.main.x = i32::from(x);
                        player.main.y = i32::from(y);
                        player.main.x_stand = player.main.x;
                        player.main.y_stand = player.main.y;
                        player.main.reset_action();
                        player.pos_trans_road.clear();
                        player.count_auto_move = 0;
                        player.x_stop_move = 0;
                        player.y_stop_move = 0;
                        player.is_lock_key = false;
                        player.is_send_move = true;
                    }
                }
                continue;
            }

            if let Some(o) = self.game.find_object_mut(id as i32, ty) {
                o.to_x = x as i32;
                o.to_y = y as i32;
                o.is_move = true;
            } else {
                match ty {
                    CAT_MONSTER => {
                        let cat_info = self.world_imgs.get_catalogy(cat).cloned();
                        let (mtype, name, mhp, mlv) = match cat_info {
                            Some(c) => (c.type_move as i32, c.name, c.max_hp, c.lv),
                            None => (0, format!("Monster #{cat}"), 100, 1),
                        };
                        let mon = DoiTuongGame::new_monster(id as i32, cat, mtype, name, x as i32, y as i32, mhp, mlv);
                        self.game.add_or_update_object(mon);
                        DichVuMang::monster_info(&self.session, id);
                    }
                    CAT_PLAYER => {
                        let mut p = DoiTuongGame::new_player(id as i32, CAT_PLAYER, "", x as i32, y as i32);
                        p.has_char_info = false;
                        p.direction = random_int(4);
                        self.game.add_or_update_object(p);
                        DichVuMang::char_info(&self.session, id);
                    }
                    CAT_NPC => {
                        let mut p = DoiTuongGame::new_player(id as i32, CAT_NPC, "", x as i32, y as i32);
                        p.is_object_npc = true;
                        self.game.add_or_update_object(p);
                        DichVuMang::new_npc_info(&self.session, id);
                    }
                    _ => {}
                }
            }
        }
    }

    fn handle_char_info(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some(id) = r.read_short() else { return };
        let raw_name = r.read_utf().unwrap_or_default();
        let to_x = r.read_short().unwrap_or(0) as i32;
        let to_y = r.read_short().unwrap_or(0) as i32;
        let clazz = r.read_byte().unwrap_or(0);
        let is_bot = r.read_byte().unwrap_or(0);
        let name = if is_bot >= -100 && is_bot < -2 {
            raw_name
        } else {
            raw_name.to_lowercase()
        };
        let head = r.read_byte().unwrap_or(0) as i16;
        let eye = r.read_byte().unwrap_or(8) as i16;
        let hair = r.read_byte().unwrap_or(0) as i16;
        let lv = r.read_short().unwrap_or(1);
        let hp = r.read_int().unwrap_or(100);
        let max_hp = r.read_int().unwrap_or(100);
        let type_pk = r.read_byte().unwrap_or(-1);
        let _point_pk = r.read_short();

        let n4 = r.read_byte().unwrap_or(0).max(0) as usize;
        let mut wearing = [-1i8; 12];
        let mut eff_wearing: Vec<(u8, i32)> = Vec::new();
        for _ in 0..n4 {
            let slot = r.read_byte().unwrap_or(-1);
            let val = r.read_byte().unwrap_or(-1);
            if slot >= 0 && (slot as usize) < 12 {
                wearing[slot as usize] = val;
            }
            let by = r.read_byte().unwrap_or(0).max(0) as usize;
            for _ in 0..by {
                let _ = r.read_short();
            }
            let eff_id = r.read_short().unwrap_or(-1);
            if eff_id > 0 {
                match slot {
                    0 => eff_wearing.push((1, eff_id as i32)),
                    2 => eff_wearing.push((0, eff_id as i32)),
                    1 => eff_wearing.push((2, eff_id as i32)),
                    _ => {}
                }
            }
        }
        let clan_id = r.read_short().unwrap_or(-1);
        let mut clan = None;
        if clan_id >= 0 {
            let cid = r.read_int().unwrap_or(0);
            let sname = r.read_utf().unwrap_or_default();
            let cv = r.read_byte().unwrap_or(0);
            clan = Some(BangCuaNhanVat {
                id: cid,
                id_icon: clan_id,
                short_name: sname,
                chuc_vu: cv,
            });
        }
        let pet_type = r.read_byte().unwrap_or(-1);
        let companion = if pet_type >= 0 {
            let Some(image_id) = r.read_unsigned_byte() else { return };
            let Some(frame_rows) = r.read_byte() else { return };
            Some((i16::from(pet_type), i16::from(image_id), i32::from(frame_rows)))
        } else {
            None
        };
        let fash_len = r.read_byte().unwrap_or(0).max(0) as usize;
        let mut fash = vec![-1i16; fash_len];
        for slot in &mut fash {
            *slot = r.read_short().unwrap_or(-1);
        }
        let id_henshin = r.read_short().unwrap_or(-1);
        let type_mount = r.read_byte().unwrap_or(-1);
        let foot_snow = r.read_boolean().unwrap_or(false);
        let type_focus = r.read_byte().unwrap_or(1);
        let type_fire = r.read_byte().unwrap_or(1);
        let id_matna = r.read_short().unwrap_or(-1);
        let matna_front = r.read_byte().unwrap_or(1) == 1;
        let id_pp = r.read_short().unwrap_or(-1);
        let id_weapon = r.read_short().unwrap_or(-1);
        let id_horse = r.read_short().unwrap_or(-1);
        let id_hair = r.read_short().unwrap_or(-1);
        let id_wing = r.read_short().unwrap_or(-1);
        let id_name = r.read_short().unwrap_or(-1);
        let id_body = r.read_short().unwrap_or(-1);
        let id_leg = r.read_short().unwrap_or(-1);
        let id_bienhinh = r.read_short().unwrap_or(-1);

        if let Some(o) = self.game.find_object_mut(id as i32, CAT_PLAYER) {
            o.has_char_info = true;
            o.name = name;
            o.to_x = to_x;
            o.to_y = to_y;
            o.clazz = clazz;
            o.is_bot = is_bot;
            if is_bot >= -100 && is_bot < -2 {
                o.name_giaotiep = o.name.clone();
                o.is_person = 0;
            }
            o.lv = lv;
            o.hp = hp;
            o.max_hp = max_hp.max(1);
            o.type_pk = type_pk;
            o.type_mount = type_mount;
            o.foot_snow = foot_snow;
            match companion {
                Some((kind, image, rows)) => {
                    let unchanged = o.companion.as_ref().is_some_and(|pet| {
                        pet.matches_appearance(kind, image, rows)
                    });
                    if !unchanged {
                        o.companion = Some(crate::game_objects::pet_mount::ThuDongHanh::new(kind, image, rows, o.x, o.y));
                    }
                }
                None => o.companion = None,
            }
            o.type_focus = type_focus;
            o.type_fire = type_fire;
            o.id_image_henshin = id_henshin;
            o.id_matna = id_matna;
            o.paint_matna_truoc_non = matna_front;
            o.id_phi_phong = id_pp;
            o.id_weapon = id_weapon;
            o.id_horse = id_horse;
            o.id_hair = id_hair;
            o.id_wing = id_wing;
            o.id_name = id_name;
            o.id_body = id_body;
            o.id_leg = id_leg;
            o.id_bienhinh = id_bienhinh;
            o.clear_eff_char_wearing();
            for (wt, eid) in eff_wearing {
                o.add_eff_char_wearing(wt, eid);
            }
            o.set_info(head, eye, hair);
            o.set_wearing_list_char(&wearing);
            o.my_clan = clan;
            o.id_part_fashion = fash;
            if hp <= 0 {
                o.action = AC_DIE;
            }
        }
    }

    fn handle_fire_object(&mut self, msg: &GoiTin, attacker_ty: i8, target_ty: i8) {
        let mut r = msg.reader();
        let Some(ev) = decode_fire_object(&mut r, attacker_ty, target_ty) else {
            return;
        };
        let is_player_attacker = ev.attacker_id as i32 == self.game.player.main.id && attacker_ty == CAT_PLAYER;
        if !is_player_attacker {
            let targets = ev.targets.iter().map(|target| (i32::from(target.id), target_ty)).collect();
            self.game.queue_remote_attack(i32::from(ev.attacker_id), attacker_ty, ev.skill_idx as usize, targets);
        }
        for t in &ev.targets {
            let id = i32::from(t.id);
            if is_player_attacker && target_ty == CAT_MONSTER
                && self.game.last_boss_attack_logged == Some(id)
                && self.game.last_boss_reply_logged != Some(id)
                && matches!(self.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: locked, .. }) if locked == id)
            {
                self.game.last_boss_reply_logged = Some(id);
                crate::clib::diagnostics::record(format_args!(
                    "boss first attack reply cmd=9 target={id} skill={} damage={} hp={}",
                    ev.skill_idx, t.hp_show, t.hp_last,
                ));
            }
            let caster = self.game.combat_actor(i32::from(ev.attacker_id), attacker_ty);
            let target = self.game.combat_actor(i32::from(t.id), target_ty);
            let bonus_color = caster.zip(target).and_then(|(caster, target)|
                self.game.bonus_feedback(caster, target, &t.m_eff_type_plus, &t.m_eff_hp_plus));
            if is_player_attacker && ev.extra_dmg > 0 {
                if let Some(target) = target { self.game.effects.add_num(format!("-{}", ev.extra_dmg), target.x, target.y - target.height, i32::from(ev.extra_type)); }
            }
            if t.id as i32 == self.game.player.main.id && target_ty == CAT_PLAYER {
                self.game.player.main.hp = t.hp_last;
                let tx = self.game.player.main.x;
                let ty = self.game.player.main.y - self.game.player.main.h_one;
                self.game.effects.add_num(format!("-{}", t.hp_show), tx, ty, HieuUngSo::COLOR_FIRE_PERSON);
                if self.game.player.main.hp <= 0 {
                    if self.game.player.main.action != AC_DIE {
                        self.local_death_by_pk = !is_player_attacker && attacker_ty == CAT_PLAYER
                            && self.game.vec_players.iter().any(|actor| {
                                actor.id == i32::from(ev.attacker_id) && actor.type_object == CAT_PLAYER
                                    && !actor.is_remove && actor.type_pk == 0
                            });
                    }
                    self.game.player.main.action = AC_DIE;
                }
            } else {
                let info = self.game.find_object_mut(t.id as i32, target_ty).map(|target| {
                    target.hp = t.hp_last;
                    let killed_mon = target.type_object == CAT_MONSTER && target.hp <= 0;
                    if killed_mon {
                        target.mark_monster_dead(current_time_millis());
                    }
                    let credit = killed_mon && is_player_attacker
                        && !std::mem::replace(&mut target.quest_kill_credited, true);
                    (
                        target.x,
                        target.y,
                        target.y - target.h_one,
                        killed_mon,
                        credit,
                        target.catalogy_monster,
                        target.name.clone(),
                    )
                });
                if let Some((tx, raw_y, ty, killed_mon, credit, mcat, mname)) = info {
                    let txt = if t.hp_show == 0 { "Hút".into() } else { format!("-{}", t.hp_show) };
                    let col = if t.hp_show == 0 { HieuUngSo::COLOR_FIRE_PERSON } else { bonus_color.unwrap_or(HieuUngSo::COLOR_FIRE) };
                    self.game.effects.add_num(txt, tx, ty, col);
                    if killed_mon {
                        self.game.clear_invalid_focus();
                        self.game.effects.add_end_effect(11, tx, raw_y);
                        if credit {
                            if let Some(prog) = self.game.inven.update_quest_kill_monster(mcat, &mname) {
                                self.game.add_info_char(prog);
                            }
                        }
                    }
                }
            }
        }
        if is_player_attacker {
            self.game.player.main.hp = ev.attacker_hp;
            self.game.player.main.mp = ev.attacker_mp;
        } else if let Some(att) = self.game.find_object_mut(ev.attacker_id as i32, attacker_ty) {
            att.hp = ev.attacker_hp;
            att.mp = ev.attacker_mp;
        }
    }

    fn handle_monster_fire(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let (Some(kind), Some(mon_id)) = (r.read_byte(), r.read_short()) else { return };
        let mon_id = i32::from(mon_id);
        let cast = if kind == 1 {
            let (Some(hp), Some(category), Some(count)) = (r.read_int(), r.read_byte(), r.read_unsigned_byte()) else { return };
            let Some((hits, skill)) = decode_combat_hits(&mut r, usize::from(count), category, true, 0) else { return };
            Some((hp, category, hits, skill))
        } else {
            None
        };
        let Some(monster) = self.game.vec_players.iter_mut().find(|o| o.id == mon_id && o.type_object == CAT_MONSTER && !o.is_remove && !o.is_stop) else { return };
        if monster.action == AC_DIE || monster.is_die {
            if monster.monster_revive_seconds < 0 { return; }
            monster.revive_monster(&self.load_map);
        }
        monster.is_move = false; monster.vx = 0; monster.vy = 0;
        monster.pending_monster_cast = None;
        let Some((monster_hp, target_type, hits, skill_id)) = cast else { return };
        monster.hp = monster_hp;
        let caster: crate::effect::AnhNhanVat = (&*monster).into();
        let mut targets = Vec::new();
        let mut any_dead = false;
        for hit in hits {
            let id = i32::from(hit.id);
            let Some(target) = self.game.combat_actor(id, target_type) else { continue };
            any_dead |= hit.hp_last <= 0;
            self.game.apply_combat_hp(id, target_type, hit.hp_last);
            let color = self.game.bonus_feedback(caster, target, &hit.m_eff_type_plus, &hit.m_eff_hp_plus)
                .unwrap_or(HieuUngSo::COLOR_EFF_MON_FIRE);
            self.game.effects.add_num(format!("-{}", hit.hp_show), target.x, target.y - target.height / 2 - 12, color);
            targets.push(target);
        }
        let Some(target) = targets.first().copied() else { return };
        let range = i32::from(self.game.monster_skill_ranges[usize::from(skill_id)]).max(0);
        let range = if range == 0 { 40 } else { range };
        let monster = self.game.find_object_mut(mon_id, CAT_MONSTER).unwrap();
        if !any_dead && distance(caster.x, caster.y, target.x, target.y) > range {
            monster.pending_monster_cast = Some(crate::game_objects::main_object::QuaiRaSkill {
                range, deadline_ms: current_time_millis() + 3000, skill_id, targets,
            });
            monster.to_x = target.x; monster.to_y = target.y;
        } else {
            monster.action = AC_FIRE; monster.fplash = 0;
            self.game.effects.add_monster_cast(skill_id, caster, &targets, (self.w, self.h));
        }
    }

    fn handle_use_potion(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let cat_obj = r.read_byte().unwrap_or(0);
        let oid = r.read_short().unwrap_or(-1) as i32;
        let pot_id = r.read_short().unwrap_or(-1);
        let kind = r.read_byte().unwrap_or(0);
        if pot_id != -1 && oid == self.game.player.main.id && cat_obj == CAT_PLAYER {
            if let Some(idx) = self.game.inven.inventory.iter().position(|i| i.item_category == 4 && i.id == pot_id as i32) {
                self.game.inven.inventory[idx].num_potion -= 1;
                if self.game.inven.inventory[idx].num_potion <= 0 {
                    self.game.inven.inventory.remove(idx);
                }
            }
        }
        let max_v = r.read_int().unwrap_or(100);
        let cur_v = r.read_int().unwrap_or(100);
        let delta = r.read_int().unwrap_or(0);
        if oid == self.game.player.main.id && cat_obj == CAT_PLAYER {
            if kind == 1 {
                self.game.player.main.max_mp = max_v.max(1);
                self.game.player.main.mp = cur_v;
            } else {
                self.game.player.main.max_hp = max_v.max(1);
                self.game.player.main.hp = cur_v;
                if cur_v > 0 && self.game.player.main.action == AC_DIE {
                    self.local_death_by_pk = false;
                    self.game.player.main.action = AC_STAND;
                    self.game.player.main.is_die = false;
                    self.game.player.main.reset_action();
                    self.game.player.main.buffs.clear();
                }
            }
            let ctype = if kind == 1 { HieuUngSo::COLOR_PLUS_MP } else if delta >= 0 { HieuUngSo::COLOR_PLUS_HP } else { HieuUngSo::COLOR_FIRE_PERSON };
            let sign = if delta > 0 { format!("+{delta}") } else { delta.to_string() };
            self.game.effects.add_num(sign, self.game.player.main.x, self.game.player.main.y - self.game.player.main.h_one / 2, ctype);
        } else if let Some(o) = self.game.find_object_mut(oid, cat_obj) {
            if kind == 1 {
                o.max_mp = max_v.max(1);
                o.mp = cur_v;
            } else {
                o.max_hp = max_v.max(1);
                o.hp = cur_v;
                if cur_v > 0 && (o.action == AC_DIE || o.is_die) {
                    o.action = AC_STAND;
                    o.is_die = false;
                    o.monster_died_at_ms = None;
                    o.quest_kill_credited = false;
                    o.reset_action();
                    o.buffs.clear();
                } else if cur_v <= 0 && cat_obj == CAT_MONSTER {
                    o.mark_monster_dead(current_time_millis());
                }
            }
        }
    }

    fn handle_char_wearing(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some(id) = r.read_short() else { return };
        let is_self = id as i32 == self.game.player.main.id;
        let Some(count) = r.read_byte().filter(|&count| count >= 0) else { return };
        let n4 = count as usize;
        let mut wearing = vec![-1i8; n4.max(12)];
        let mut equipment = std::collections::BTreeMap::new();
        let mut eff_wearing: Vec<(u8, i32)> = Vec::new();
        let mut foot_snow = false;
        for slot in wearing.iter_mut().take(n4) {
            let Some(n) = r.read_byte() else { return };
            if n > -1 {
                let Some(item_name) = r.read_utf() else { return };
                let Some(clazz_req) = r.read_byte() else { return };
                let Some(equip_type) = r.read_byte() else { return };
                let Some(icon_id) = r.read_short() else { return };
                let Some(part_id) = r.read_byte() else { return };
                let Some(tier) = r.read_byte() else { return };
                let Some(lv_req) = r.read_short() else { return };
                let Some(color_name) = r.read_byte() else { return };
                *slot = part_id;
                let Some(info_count) = r.read_byte().filter(|&count| count >= 0) else { return };
                let n_info = info_count as usize;
                let mut info_vec = Vec::with_capacity(n_info);
                for _ in 0..n_info {
                    let Some(aid) = r.read_unsigned_byte().map(usize::from) else { return };
                    let Some(aval) = r.read_int() else { return };
                    foot_snow |= n == 8 && aid == 67;
                    if aid == 71 && aval > 0 {
                        match equip_type {
                            1 => eff_wearing.push((2, aval)),
                            0 => eff_wearing.push((1, aval)),
                            2 => eff_wearing.push((0, aval)),
                            _ => {}
                        }
                    }
                    info_vec.push(crate::model::item::ChiTietThuocTinh::new(aid, aval));
                }
                if r.read_byte().is_none() { return; }
                if is_self {
                    equipment.insert(
                        n as u8,
                        crate::model::item::VatPham {
                            id: n as i32,
                            id_is_slot: true,
                            item_name,
                            image_id: icon_id,
                            tier,
                            color_name_item: color_name,
                            class_char_item: clazz_req,
                            item_category: 3,
                            type_only_item: equip_type,
                            lv_item: lv_req,
                            minfo: info_vec,
                            ..Default::default()
                        },
                    );
                }
            }
        }
        // Optional equipped pet (`ReadMessenge.java:1255-1301`)
        if let Some(pet_slot) = r.read_byte() {
            let mut equipped_pet = None;
            if pet_slot > -1 {
                let pet_name = r.read_utf().unwrap_or_default();
                let pet_class = r.read_byte().unwrap_or(-1);
                let pet_level = r.read_short().unwrap_or(1);
                let experience = r.read_short().unwrap_or(0);
                let pet_part = r.read_byte().unwrap_or(-1);
                let pet_img = r.read_unsigned_byte().map(i16::from).unwrap_or(-1);
                let frame_rows = i32::from(r.read_byte().unwrap_or(0));
                let color = r.read_byte().unwrap_or(0);
                let age_hours = r.read_int().unwrap_or(0);
                let food = r.read_short().unwrap_or(0);
                let food_max = r.read_short().unwrap_or(0);
                let mut groups = [0; 4];
                for group in &mut groups {
                    *group = r.read_short().unwrap_or(0);
                }
                let group_max = r.read_short().unwrap_or(0);
                let n9 = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut stats = Vec::with_capacity(n9);
                for _ in 0..n9 {
                    let Some(attr) = r.read_unsigned_byte() else { return };
                    let Some(value) = r.read_int() else { return };
                    let Some(max) = r.read_int() else { return };
                    stats.push(crate::model::item::ChiTietThuocTinh::with_max_dam(usize::from(attr), value, max));
                }
                if r.read_byte() == Some(1) {
                    let _ = r.read_int();
                    let _ = r.read_utf();
                }
                if wearing.len() > 5 {
                    wearing[5] = pet_part;
                }
                if is_self && pet_part >= 0 && pet_img >= 0 {
                    equipment.insert(pet_slot as u8, crate::model::item::VatPham {
                        id: i32::from(pet_slot),
                        id_is_slot: true,
                        item_name: pet_name,
                        image_id: i16::from(pet_part),
                        lv_item: pet_level,
                        color_name_item: color,
                        class_char_item: pet_class,
                        item_category: 9,
                        type_only_item: 14,
                        minfo: stats,
                        pet_stats: Some(crate::model::item::ChiSoPet {
                            age_hours, experience, food, food_max, groups, group_max,
                            sprite_id: pet_img, sprite_rows: frame_rows,
                        }),
                        ..Default::default()
                    });
                    equipped_pet = Some((i16::from(pet_part), pet_img, frame_rows));
                }
            }
            if is_self {
                match equipped_pet {
                    Some((kind, image, rows)) => {
                        if !self.game.pet.as_ref().is_some_and(|pet| pet.matches_appearance(kind, image, rows)) {
                            self.game.pet = Some(crate::game_objects::pet_mount::ThuDongHanh::new(
                                kind, image, rows, self.game.player.main.x, self.game.player.main.y,
                            ));
                        }
                    }
                    None => self.game.pet = None,
                }
            }
        }
        // Optional fashion part overrides (`ReadMessenge.java:1312-1318`)
        let mut fash_opt = None;
        if let Some(fash_len) = r.read_byte() {
            if fash_len >= 0 {
                let mut fash = vec![-1i16; fash_len as usize];
                for s in &mut fash {
                    *s = r.read_short().unwrap_or(-1);
                }
                fash_opt = Some(fash);
            }
        }
        if is_self {
            self.game.inven.equip_player = equipment;
            self.game.inven.equipment_ready = true;
        }
        let target = if is_self {
            Some(&mut self.game.player.main)
        } else {
            self.game.find_object_mut(id as i32, CAT_PLAYER)
        };
        if let Some(o) = target {
            o.set_wearing_equip(&wearing);
            o.foot_snow = foot_snow;
            o.clear_eff_char_wearing();
            for (wt, eid) in eff_wearing {
                o.add_eff_char_wearing(wt, eid);
            }
            if let Some(f) = fash_opt {
                o.id_part_fashion = f;
            }
        }
    }

    fn handle_monster_info(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some(id) = r.read_short() else { return };
        let lv = r.read_unsigned_byte().unwrap_or(1) as i16;
        let to_x = r.read_short().unwrap_or(0) as i32;
        let to_y = r.read_short().unwrap_or(0) as i32;
        let hp = r.read_int().unwrap_or(100);
        let max_hp = r.read_int().unwrap_or(100);
        let _skill = r.read_byte();
        let t_revive = r.read_int().unwrap_or(0);
        if t_revive == -3 {
            if r.read_utf().is_none() { return; }
        } else if t_revive == -4 || t_revive == -5 {
            let _ = r.read_short();
            let _ = r.read_short();
        }
        let clan_id = r.read_short().unwrap_or(-1);
        let mut clan = None;
        if clan_id >= 0 {
            let cid = r.read_int().unwrap_or(0);
            let sname = r.read_utf().unwrap_or_default();
            let cv = r.read_byte().unwrap_or(0);
            clan = Some(BangCuaNhanVat { id: cid, id_icon: clan_id, short_name: sname, chuc_vu: cv });
        }
        let mut new_captcha = false;
        let ghost_player = (t_revive == -3).then(|| self.game.player.main.name.clone());
        if let Some(o) = self.game.find_object_mut(id as i32, CAT_MONSTER) {
            o.lv = lv;
            o.type_boss = match t_revive { -2 => 1, -3 => 2, -4 => 3, -5 => 4, _ => 0 };
            o.monster_revive_seconds = t_revive;
            o.to_x = to_x;
            o.to_y = to_y;
            o.hp = hp;
            o.max_hp = max_hp.max(1);
            o.my_clan = clan;
            if o.type_monster == 7 {
                o.name = r.read_utf().unwrap_or_default();
            }
            let sc = r.read_byte().unwrap_or(0);
            let vmax = r.read_byte().unwrap_or(3) as i32;
            let dir = r.read_byte().unwrap_or(0) as i32;
            o.is_server_control = sc == 1;
            o.v_max = vmax.max(1);
            o.direction = dir;
            let owner = r.read_utf();
            let _tlive = r.read_long();
            o.color_name = r.read_byte().unwrap_or(0);
            if hp <= 0 {
                o.mark_monster_dead(current_time_millis());
            }
            new_captcha = ghost_player.as_ref().is_some_and(|player| {
                owner.as_deref().is_none_or(|owner| owner.is_empty() || owner == player)
                    && Self::live_ghost(o)
            });
        }
        if !new_captcha {
            self.clear_ghost_challenge(i32::from(id));
        } else if self.current_screen == LoaiManHinh::Game && self.captcha_monster_id != Some(i32::from(id)) {
            self.captcha_monster_id = Some(i32::from(id));
            self.ghost_challenge_serial = self.ghost_challenge_serial.wrapping_add(1);
            self.ghost_challenge_started_at = Instant::now();
            self.ghost_prompt.set_target(self.captcha_monster_id);
            self.game.hud.ghost_prompt_active = true;
            self.game.hud.show_quick_menu = false;
            self.game.obj_focus = Some((i32::from(id), CAT_MONSTER));
            self.game.add_info_char("Hãy bấm đúng các ký tự gợi ý để tiêu diệt con ma!");
            self.chat_button_press = None;
            self.px_press = -1;
            self.py_press = -1;
            self.game.pending_attack = None;
            self.game.pending_npc_walk = None;
            self.game.player.pos_trans_road.clear();
            self.game.player.main.reset_action();
        }
        self.game.clear_invalid_focus();
    }

    fn clear_ghost_challenge(&mut self, monster_id: i32) {
        if self.captcha_monster_id != Some(monster_id) { return; }
        self.captcha_monster_id = None;
        self.ghost_prompt.cancel();
        self.game.hud.ghost_prompt_active = false;
        if self.game.obj_focus == Some((monster_id, CAT_MONSTER)) {
            self.game.obj_focus = None;
        }
    }

    pub(crate) fn captcha_active(&self) -> bool {
        let Some(monster_id) = self.captcha_monster_id else { return false };
        if self.current_screen != LoaiManHinh::Game || !self.session.is_connected()
            || self.game.player.main.action == AC_DIE
        {
            return false;
        }
        self.game.vec_players.iter().any(|monster| monster.id == monster_id && Self::live_ghost(monster))
    }

    fn live_ghost(monster: &DoiTuongGame) -> bool {
        monster.type_object == CAT_MONSTER && monster.type_boss == 2 && monster.hp > 0
            && !monster.is_remove && !monster.is_stop && !monster.is_die && monster.action != AC_DIE
    }

    pub(crate) fn active_ghost_challenge(&self) -> Option<(u64, Instant)> {
        self.captcha_active().then_some((self.ghost_challenge_serial, self.ghost_challenge_started_at))
    }

    pub(crate) fn has_single_live_ghost(&self) -> bool {
        self.game.vec_players.iter().filter(|actor| Self::live_ghost(actor)).take(2).count() == 1
    }

    pub(crate) fn battlefield_verification_open(&self) -> bool {
        self.current_screen == LoaiManHinh::Game && self.session.is_connected()
            && self.game.input_dialog.is_show
            && self.game.input_dialog.purpose.is_battlefield_verification()
    }

    fn update_ghost_prompt(&mut self, now: Instant) {
        let target = self.captcha_monster_id.filter(|_| self.captcha_active());
        self.ghost_prompt.set_target(target);
        self.game.hud.ghost_prompt_active = target.is_some();
        if target.is_some() && self.current_dialog.is_none()
            && self.ghost_prompt.needs_image(now)
        {
            DichVuMang::load_image(&self.session, CAPTCHA_IMAGE_ID);
        }
    }

    pub(crate) fn handle_ghost_key(&mut self, key: &str) -> bool {
        if !self.captcha_active() || self.current_dialog.is_some()
            || self.menu2.is_show_menu || self.game.input_dialog.is_show
            || self.game.tab_screen.is_show || self.game.msg_chat.is_show
            || self.game.chat_bar.is_show || self.game.any_phase4_overlay_open()
        {
            return false;
        }
        let digit = match key {
            "1" | "r" | "R" => 1,
            "3" | "t" | "T" => 3,
            "5" | "y" | "Y" => 5,
            "7" | "u" | "U" => 7,
            "9" | "i" | "I" => 9,
            _ => return false,
        };
        self.press_ghost_digit(digit);
        true
    }

    fn press_ghost_digit(&mut self, digit: u8) {
        if !self.captcha_active() { return; }
        if let Some(message) = GoiLenhGame::build_ghost_key(digit) {
            self.session.send_message(message);
            self.ghost_prompt.set_target(self.captcha_monster_id);
            self.ghost_prompt.record_key(digit);
            self.game.hud.trigger_highlight(i32::from(digit));
        }
    }

    fn pause_for_captcha(&mut self) -> bool {
        if !self.captcha_active() {
            if let Some(id) = self.captcha_monster_id.take() {
                if self.game.obj_focus == Some((id, CAT_MONSTER)) {
                    self.game.obj_focus = None;
                }
            }
            self.ghost_prompt.cancel();
            self.game.hud.ghost_prompt_active = false;
            return false;
        }
        if self.current_dialog.is_some() || self.battlefield_verification_open() { return false; }
        self.game.hud.update();
        if self.is_pointer_select && !self.menu2.is_show_menu && !self.game.input_dialog.is_show
            && !self.game.tab_screen.is_show && !self.game.msg_chat.is_show
            && !self.game.chat_bar.is_show && !self.game.any_phase4_overlay_open()
            && self.game.hud.hotkey_slot_at(self.px_press, self.py_press)
                == self.game.hud.hotkey_slot_at(self.px, self.py)
        {
            if let Some(slot) = self.game.hud.hotkey_slot_at(self.px, self.py) {
                self.press_ghost_digit([1, 3, 5, 7, 9][slot]);
            }
        }
        self.is_pointer_click = false;
        self.is_pointer_select = false;
        self.is_pointer_release = false;
        self.is_pointer_down = false;
        self.key_hold.fill(false);
        self.key_pressed.fill(false);
        true
    }

    fn handle_npc_big(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let n = r.read_byte().unwrap_or(0).max(0) as usize;
        for _ in 0..n {
            let name = r.read_utf().unwrap_or_default();
            let name_gt = r.read_utf().unwrap_or_default();
            let id = r.read_byte().unwrap_or(0);
            let id_img = r.read_byte().unwrap_or(-1) as i16;
            let x = r.read_short().unwrap_or(0);
            let y = r.read_short().unwrap_or(0);
            let wb = r.read_byte().unwrap_or(0) as i32;
            let hb = r.read_byte().unwrap_or(0) as i32;
            let nf = r.read_byte().unwrap_or(1) as i32;
            let raw_ava = r.read_byte().unwrap_or(-1) as i16;
            // Exact `ReadMessenge.java:2428`: `IdBigAvatar = readByte() + 500`!
            let big_ava = if raw_ava >= 0 { raw_ava + 500 } else { -1 };
            let info = r.read_utf().unwrap_or_default();
            let is_person = r.read_byte().unwrap_or(0);
            let show_hp = r.read_byte().unwrap_or(0) == 1;

            self.load_map.set_block_npc(x as i32, y as i32 - 24, wb, hb);
            let mut npc = DoiTuongGame::new_npc(name, name_gt, id as i32, id_img, x, y, nf);
            npc.id_big_avatar = big_ava;
            npc.w_block = wb;
            npc.h_block = hb;
            npc.info_object = info;
            npc.is_person = is_person;
            npc.is_show_hp = show_hp;
            self.game.add_or_update_object(npc);
        }
    }

    fn handle_new_npc_info(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let Some(id) = r.read_short() else { return };
        let name = r.read_utf().unwrap_or_default();
        let max_hp = r.read_int().unwrap_or(100);
        let hp = r.read_int().unwrap_or(100);
        let lv = r.read_short().unwrap_or(1);
        let x = r.read_short().unwrap_or(0) as i32;
        let y = r.read_short().unwrap_or(0) as i32;
        let _b1 = r.read_byte();
        let _b2 = r.read_byte();
        let _s2 = r.read_utf();
        let img_id = r.read_short().unwrap_or(-1);
        if let Some(o) = self.game.find_object_mut(id as i32, CAT_NPC) {
            o.name = name;
            o.x = x;
            o.y = y;
            o.to_x = x;
            o.to_y = y;
            o.lv = lv;
            o.max_hp = max_hp.max(1);
            o.hp = hp;
            o.id_image = img_id;
            if img_id == -1 {
                let h = r.read_byte().unwrap_or(0) as i16;
                let e = r.read_byte().unwrap_or(8) as i16;
                let ha = r.read_byte().unwrap_or(0) as i16;
                o.set_info(h, e, ha);
                let wc = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut arr = [-1i8; 12];
                for _ in 0..wc {
                    let sl = r.read_byte().unwrap_or(-1);
                    let val = r.read_byte().unwrap_or(-1);
                    if sl >= 0 && (sl as usize) < 12 {
                        arr[sl as usize] = val;
                    }
                }
                o.set_wearing_list_char(&arr);
                let clan_id = r.read_short().unwrap_or(-1);
                if clan_id != -1 {
                    let cid = r.read_int().unwrap_or(0);
                    let sname = r.read_utf().unwrap_or_default();
                    let cv = r.read_byte().unwrap_or(0);
                    o.my_clan = Some(BangCuaNhanVat {
                        id: cid,
                        id_icon: clan_id,
                        short_name: sname,
                        chuc_vu: cv,
                    });
                } else {
                    o.my_clan = None;
                }
            } else {
                o.n_frame = r.read_byte().unwrap_or(1).max(1) as i32;
                o.id_big_avatar = r.read_short().unwrap_or(-1);
            }
        }
    }

    fn handle_catalogy_monster(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let count = r.read_short().unwrap_or(0).max(0) as usize;
        self.world_imgs.catalogy_monster.clear();
        for _ in 0..count {
            let id = r.read_short().unwrap_or(0);
            let name = r.read_utf().unwrap_or_default();
            let lv = r.read_unsigned_byte().unwrap_or(1) as i16;
            let max_hp = r.read_int().unwrap_or(100);
            let type_move = r.read_byte().unwrap_or(0);
            self.world_imgs.catalogy_monster.push(MauQuai {
                id,
                lv,
                max_hp,
                type_move,
                name,
            });
        }
        // Exact `ReadMessenge.catalogyMonster` (`lines 2151-2333`): parse `MountTemplate` + `EffectSkill.arrInfoEff` + `Arr_Fly`!
        let read_byte_matrix = |r: &mut crate::clib::session_me::DocGoiTin| -> Option<Vec<Vec<i8>>> {
            let rows = r.read_byte()?.max(0) as usize;
            let mut out = Vec::with_capacity(rows);
            for _ in 0..rows {
                let cols = r.read_byte()?.max(0) as usize;
                let mut row = Vec::with_capacity(cols);
                for _ in 0..cols {
                    row.push(r.read_byte()?);
                }
                out.push(row);
            }
            Some(out)
        };
        let read_byte_vec = |r: &mut crate::clib::session_me::DocGoiTin| -> Option<Vec<i8>> {
            let len = r.read_byte()?.max(0) as usize;
            let mut out = Vec::with_capacity(len);
            for _ in 0..len {
                out.push(r.read_byte()?);
            }
            Some(out)
        };

        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.frame_ve_truoc = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.dy_char_stand = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.dy_char_move = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.dx = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.dy = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.frame_move_lr = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.frame_move_down = m;
            }
        } else {
            return;
        }
        if let Some(m) = read_byte_matrix(&mut r) {
            if !m.is_empty() {
                self.world_imgs.mount_templates.frame_move_up = m;
            }
        } else {
            return;
        }
        if let Some(spd) = read_byte_vec(&mut r) {
            if !spd.is_empty() {
                self.world_imgs.mount_templates.speed = spd;
            }
        } else {
            return;
        }
        // Attribute formats excluded from item details by the server catalog.
        if let Some(formats) = read_byte_vec(&mut r) {
            self.game.inven.hidden_attr_formats = formats;
        }
        if let Some(types) = read_byte_vec(&mut r).filter(|types| !types.is_empty()) {
            self.world_imgs.pet_move_types = types;
        }
        // `mItem_Equip_Tem`, `mItem_Rotate_Tem_Equip`
        let _ = read_byte_vec(&mut r);
        let _ = read_byte_vec(&mut r);
        // `MainMonster.idBossNew` (`short[by]`)
        if let Some(nboss) = r.read_byte() {
            for _ in 0..(nboss.max(0) as usize) {
                let _ = r.read_short();
            }
        }
        // `Player.ID_HAIR_NO_HAT`
        let _ = read_byte_vec(&mut r);
        // Custom pet sprite sheets carry frame data in the monster catalog.
        if let Some(npet) = r.read_byte() {
            let mut animations = std::collections::HashMap::new();
            for _ in 0..npet.max(0) {
                let Some(id) = r.read_unsigned_byte() else { return };
                let Some(len) = r.read_short() else { return };
                let Some(data) = r.read_bytes(len.max(0) as usize) else { return };
                if !data.is_empty() {
                    let animation = crate::game_objects::pet_mount::DongHinhPet::read(data);
                    animations.insert(i16::from(id), animation);
                }
            }
            self.world_imgs.pet_animations = animations;
        }
        // `EffectSkill.arrInfoEff` (`short count`, each row `byte cols` -> `[fw, fh, nf]`)
        if let Some(neff) = r.read_short() {
            let n = neff.max(0) as usize;
            if n > 0 && n <= 2048 {
                let mut table = Vec::with_capacity(n);
                let mut ok = true;
                for _ in 0..n {
                    let Some(cols) = r.read_byte() else {
                        ok = false;
                        break;
                    };
                    let cols = cols.max(0) as usize;
                    let mut vals = Vec::with_capacity(cols);
                    for _ in 0..cols {
                        if let Some(b) = r.read_unsigned_byte() {
                            vals.push(b as i32);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                    let fw = vals.first().copied().unwrap_or(0);
                    let fh = vals.get(1).copied().unwrap_or(0);
                    let nf = vals.get(2).copied().unwrap_or(0);
                    table.push((fw, fh, nf));
                }
                if ok && !table.is_empty() {
                    self.game.effects.set_arr_info_eff(table);
                }
            }
        }
        // `MountTemplate.Arr_Fly`
        if let Some(fly) = read_byte_vec(&mut r) {
            self.world_imgs.mount_templates.arr_fly = fly;
        }
    }

    fn inspection_details_accept_input(&self) -> bool {
        self.current_screen == LoaiManHinh::Game
            && self.game.info_other.is_show
            && !self.game.input_dialog.is_show
            && self.current_dialog.is_none()
            && !self.menu2.is_show_menu
    }

    fn chat_button_accepts_input(&self) -> bool {
        self.current_screen == LoaiManHinh::Game && self.game.player.main.action != AC_DIE
            && self.current_dialog.is_none() && !self.menu2.is_show_menu
            && !self.game.tab_screen.is_show && !self.game.msg_chat.is_show && !self.game.chat_bar.is_show
            && !self.game.any_phase4_overlay_open() && !self.captcha_active()
    }

    pub fn pointer_pressed(&mut self, x: i32, y: i32) {
        self.pointer_pressed_at(x, y, current_time_millis());
    }

    pub(crate) fn pointer_pressed_at(&mut self, x: i32, y: i32, at_ms: i64) {
        self.chat_button_press = (self.chat_button_accepts_input() && self.game.hud.contains_chat_button(x, y))
            .then(|| BamNutChat { started_at_ms: at_ms, cancelled: false });
        if self.chat_button_press.is_some() { self.game.hud.trigger_highlight(101); }
        if self.current_screen == LoaiManHinh::Game && self.current_dialog.is_none()
            && !self.menu2.is_show_menu && !self.game.input_dialog.is_show
        {
            self.game.world_map.begin_chart_drag(x, y);
        }
        if self.inspection_details_accept_input() {
            self.game.info_other.begin_details_drag(x, y, &self.fonts, &self.game.inven);
        }
        self.is_pointer_down = true;
        self.is_pointer_move = false;
        self.is_pointer_select = false;
        self.is_pointer_release = false;
        self.px_press = x;
        self.py_press = y;
        self.px_last = x;
        self.py_last = y;
        self.px = x;
        self.py = y;
    }

    fn scroll_forge_info_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some() || self.menu2.is_show_menu
            || self.game.input_dialog.is_show || self.game.info_other.is_show || self.game.msg_chat.is_show
            || self.game.buy_sell_screen.is_show || self.game.server_list_screen.is_show || self.game.lottery_screen.is_show
        { return false; }
        let panel = &self.game.rebuild_panel;
        let tab = &self.game.tab_screen;
        let (ix,iy,iw,ih) = if panel.is_show {
            (panel.x_info,panel.y_info,panel.w_info,panel.h_box)
        } else if tab.is_show && tab.is_rebuild_mode && tab.select_tab == 1 {
            (tab.x_long,tab.y_long,tab.w_long,tab.h_small)
        } else { return false; };
        if iw <= 0 || !(ix..ix+iw).contains(&x) || !(iy..iy+ih-34).contains(&y) { return false; }
        let rows = crate::screen::rebuild::BangRen::wrapped_info(&self.game.rebuild,&self.game.inven,&self.fonts,iw);
        let maximum = (rows.len() as i32*12-(ih-38).max(1)).max(0);
        self.game.rebuild_panel.info_scroll = panel.info_scroll.saturating_add(delta).clamp(0,maximum);
        true
    }

    fn scroll_modal_body_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        if !self.menu2.is_show_menu {
            if let Some(dialog) = self.current_dialog.as_mut() {
                if dialog.contains_text_body(x, y) { dialog.scroll_text(delta); return true; }
                return false;
            }
        }
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some() || self.menu2.is_show_menu { return false; }
        if self.game.input_dialog.is_show {
            if self.game.input_dialog.contains_body(x, y) { self.game.input_dialog.scroll_by(delta); return true; }
            return false;
        }
        if self.game.msg_chat.is_show && !self.game.any_phase4_overlay_open() && self.game.msg_chat.contains_body(x, y) {
            self.game.msg_chat.scroll_by(delta); return true;
        }
        self.scroll_forge_info_at(x, y, delta)
    }

    fn scroll_menus_by_pointer(&mut self, x: i32, y: i32) {
        if (self.is_pointer_move || (y - self.py_press).abs() >= 4)
            && self.scroll_modal_body_at(self.px_press, self.py_press, self.py_last - y)
        {
            self.py_last = y;
            self.is_pointer_move = true;
            self.is_pointer_select = false;
        } else if self.current_dialog.is_none() && self.menu2.is_show_menu
            && self.menu2.cmx_lim > 0
            && self.menu2.contains_scroll_body(self.px_press, self.py_press)
            && (self.is_pointer_move || (y - self.py_press).abs() >= 4)
        {
            self.menu2.scroll(self.py_last - y);
            self.py_last = y;
            self.is_pointer_move = true;
        } else if (self.is_pointer_move || (y - self.py_press).abs() >= 4)
            && self.scroll_preview_at(self.px_press, self.py_press, self.py_last - y)
        {
            self.py_last = y;
            self.is_pointer_move = true;
        } else if (self.is_pointer_move || (y - self.py_press).abs() >= 4)
            && self.scroll_social_list_at(self.px_press, self.py_press, self.py_last - y)
        {
            self.py_last = y;
            self.is_pointer_move = true;
        } else if (self.is_pointer_move || (y - self.py_press).abs() >= 4)
            && self.scroll_character_quest_at(self.px_press, self.py_press, self.py_last - y)
        {
            self.py_last = y;
            self.is_pointer_move = true;
        } else if self.quick_menu_accepts_scroll()
            && self.game.hud.contains_quick_bar(self.px_press, self.py_press)
            && (self.is_pointer_move || (x - self.px_press).abs() >= 4)
        {
            self.game.hud.scroll_quick_menu(self.px_last - x);
            self.px_last = x;
            self.is_pointer_move = true;
        }
    }

    fn quick_menu_accepts_scroll(&self) -> bool {
        self.current_screen == LoaiManHinh::Game && self.game.hud.show_quick_menu
            && self.current_dialog.is_none() && !self.menu2.is_show_menu && !self.game.tab_screen.is_show
            && !self.game.msg_chat.is_show && !self.game.chat_bar.is_show
            && !self.game.any_phase4_overlay_open()
    }

    pub fn pointer_dragged(&mut self, x: i32, y: i32) {
        self.px = x;
        self.py = y;
        if let Some(press) = &mut self.chat_button_press {
            // Keep the button captured while the mouse/finger wobbles around it.
            // An aborted hold also owns its release, so it cannot turn into a world tap.
            press.cancelled |= !self.game.hud.retains_chat_button_press(x, y);
            self.is_pointer_move |= press.cancelled;
            return;
        }
        self.game.world_map.handle_pointer_drag(x, y);
        if self.game.world_map.is_show && self.game.world_map.chart.as_ref().is_some_and(|chart| chart.dragged) {
            self.is_pointer_move = true;
        }
        self.scroll_menus_by_pointer(x, y);
        if !self.is_pointer_move
            && ((self.px - self.px_press).abs() >= 12 || (self.py - self.py_press).abs() >= 12)
        {
            self.is_pointer_move = true;
            self.px_last = x;
            self.py_last = y;
        }
        if self.inspection_details_accept_input()
            && self.game.info_other.drag_details_to(y, self.is_pointer_move)
        {
            self.is_pointer_move = true;
        }
    }

    pub fn pointer_released(&mut self, x: i32, y: i32) {
        self.pointer_released_at(x, y, current_time_millis());
    }

    pub(crate) fn pointer_released_at(&mut self, x: i32, y: i32, at_ms: i64) {
        if let Some(press) = self.chat_button_press.take() {
            let valid = !press.cancelled && !self.is_pointer_move && self.is_pointer_down
                && self.chat_button_accepts_input() && self.game.hud.retains_chat_button_press(x, y);
            self.is_pointer_down = false;
            self.is_pointer_select = false;
            self.is_pointer_click = false;
            self.is_pointer_release = false;
            self.is_pointer_move = false;
            self.px = x;
            self.py = y;
            self.game.info_other.end_details_drag();
            if valid {
                if press.is_long_press(at_ms) {
                    self.open_game_menu(crate::screen::game_screen::LoaiMenuGame::QuickChat);
                } else {
                    self.game.chat_bar.toggle();
                }
            }
            return;
        }
        self.game.world_map.handle_pointer_drag(x, y);
        if self.game.world_map.is_show && self.game.world_map.chart.as_ref().is_some_and(|chart| chart.dragged) {
            self.is_pointer_move = true;
        }
        self.game.world_map.handle_pointer_up();
        self.scroll_menus_by_pointer(x, y);
        if self.inspection_details_accept_input()
            && self.game.info_other.drag_details_to(y, self.is_pointer_move)
        {
            self.is_pointer_move = true;
        }
        self.game.info_other.end_details_drag();
        if !self.is_pointer_move {
            self.is_pointer_select = true;
        }
        self.is_pointer_down = false;
        self.is_pointer_release = true;
        self.is_pointer_move = false;
        self.is_pointer_click = true;
        self.px = x;
        self.py = y;
    }

    pub fn is_typing_text(&self) -> bool {
        (self.current_screen == LoaiManHinh::Login && self.login.section == 1)
            || self.current_screen == LoaiManHinh::CreateChar
            || (self.current_screen == LoaiManHinh::Game
                && (self.game.input_dialog.is_show
                    || self.game.chat_bar.is_show
                    || self.game.msg_chat.is_show))
    }

    pub fn edit_text_field(&mut self, edit: impl FnOnce(&mut crate::clib::t_field::OVanBan, &BoPhongChu)) -> bool {
        if self.current_dialog.is_some() || self.menu2.is_show_menu {
            return false;
        }
        let field = match self.current_screen {
            LoaiManHinh::Login if self.login.section == 1 => {
                if self.login.tf_password.is_focus {
                    Some(&mut self.login.tf_password)
                } else if self.login.tf_username.is_focus {
                    Some(&mut self.login.tf_username)
                } else {
                    None
                }
            }
            LoaiManHinh::CreateChar => self.create_char.as_mut().map(|screen| &mut screen.tf_name_char),
            LoaiManHinh::Game if self.game.input_dialog.is_show => {
                let dialog = &mut self.game.input_dialog;
                dialog.fields.get_mut(dialog.focus_idx)
            }
            _ => None,
        };
        if let Some(field) = field {
            edit(field, &self.fonts);
            field.update(&self.fonts);
            return true;
        }
        false
    }

    pub fn export_item_ids(&mut self) {
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some() || self.is_typing_text() {
            return;
        }
        let (csv, count) = self.game.inven.item_ids_csv();
        let result = if count == 0 {
            "Chưa có dữ liệu vật phẩm để xuất.".to_owned()
        } else if crate::clib::rms::write_item_catalog(csv.as_bytes()).is_ok() {
            format!("Đã xuất {count} dòng vào rms/item-ids.csv.")
        } else {
            "Không ghi được tệp rms/item-ids.csv.".to_owned()
        };
        self.start_ok_dialog(&result);
    }

    pub fn handle_game_shortcut(&mut self, key: &str) -> bool {
        if self.captcha_active() { return self.handle_ghost_key(key); }
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some() || self.menu2.is_show_menu {
            return false;
        }
        if self.game.tab_screen.is_show
            || self.game.msg_chat.is_show
            || self.game.chat_bar.is_show
            || self.game.any_phase4_overlay_open()
        {
            return false;
        }
        match key {
            "1" => self.game.trigger_hotkey(0, Some(&self.session), &self.fonts),
            "2" => self.game.trigger_hotkey(1, Some(&self.session), &self.fonts),
            "3" => self.game.trigger_hotkey(2, Some(&self.session), &self.fonts),
            "4" => self.game.trigger_hotkey(3, Some(&self.session), &self.fonts),
            "5" | "6" => self.game.trigger_hotkey(4, Some(&self.session), &self.fonts),
            "b" | "B" | "i" | "I" | "u" | "U" => {
                self.game.tab_screen.open_hero_tabs(TAB_INVEN);
                DichVuMang::send_cmd_server(&self.session, 59);
            }
            "c" | "C" => self.game.chat_bar.toggle(),
            "m" | "M" => {
                self.game.msg_chat.is_show = !self.game.msg_chat.is_show;
            }
            "r" | "R" => {
                self.game.skills.level_tab = (self.game.skills.level_tab + 1) % 2;
                self.save_hotkey_layout();
            }
            "g" | "G" => {
                let _ = self.game.pickup_nearest_drop(Some(&self.session));
            }
            "n" | "N" => self.game.next_focus(),
            _ => return false,
        }
        true
    }

    pub fn on_space(&mut self) {
        if self.current_dialog.is_some() || self.menu2.is_show_menu {
            return;
        }
        if self.current_screen == LoaiManHinh::Game
            && self.game.any_phase4_overlay_open() && !self.game.input_dialog.is_show
        {
            return;
        }
        if self.is_typing_text() {
            self.on_char_input(' ');
        } else if self.current_screen == LoaiManHinh::Game && !self.game.tab_screen.is_show {
            self.game.trigger_hotkey(2, Some(&self.session), &self.fonts);
        }
    }

    pub fn on_char_input(&mut self, ch: char) {
        if self.current_dialog.is_some() {
            return;
        }
        if self.current_screen == LoaiManHinh::Game {
            if self.game.input_dialog.is_show {
                if ch == '\x08' {
                    self.game.input_dialog.backspace(&self.fonts);
                } else {
                    self.game.input_dialog.insert_char(ch, &self.fonts);
                }
            } else if self.game.chat_bar.is_show {
                self.game.chat_bar.push_char(ch);
            } else if self.game.msg_chat.is_show {
                self.game.msg_chat.push_char(ch);
            }
            return;
        }
        if self.current_screen == LoaiManHinh::Login && self.login.section == 1 {
            if !self.login.tf_username.is_focus && !self.login.tf_password.is_focus {
                self.login.tf_username.set_focus(true);
            }
            if self.login.tf_username.is_focus {
                self.login.tf_username.insert_char(ch, &self.fonts);
            } else if self.login.tf_password.is_focus {
                self.login.tf_password.insert_char(ch, &self.fonts);
            }
        } else if self.current_screen == LoaiManHinh::CreateChar {
            if let Some(ref mut cc) = self.create_char {
                cc.tf_name_char.insert_char(ch, &self.fonts);
            }
        }
    }

    pub fn on_backspace(&mut self) {
        if self.current_dialog.is_some() {
            return;
        }
        if self.current_screen == LoaiManHinh::Login && self.login.section == 1 {
            if self.login.tf_username.is_focus {
                self.login.tf_username.clear();
            } else if self.login.tf_password.is_focus {
                self.login.tf_password.clear();
            }
        } else if self.current_screen == LoaiManHinh::CreateChar {
            if let Some(ref mut cc) = self.create_char {
                cc.tf_name_char.clear();
            }
        } else if self.current_screen == LoaiManHinh::Game {
            if self.game.input_dialog.is_show {
                self.game.input_dialog.backspace(&self.fonts);
            } else if self.game.chat_bar.is_show {
                self.game.chat_bar.backspace();
            } else if self.game.msg_chat.is_show {
                self.game.msg_chat.backspace();
            }
        }
    }

    pub fn on_tab(&mut self) {
        if self.current_dialog.is_some() || self.menu2.is_show_menu {
            return;
        }
        if self.current_screen == LoaiManHinh::Game {
            if self.game.input_dialog.is_show {
                self.game.input_dialog.handle_key(8, &self.fonts);
                return;
            }
            if self.game.buy_sell_screen.is_show {
                self.game.buy_sell_screen.focus_buttons(&self.game.social.trade);
                return;
            }
            if self.game.any_phase4_overlay_open() || self.game.msg_chat.is_show || self.game.chat_bar.is_show {
                return;
            }
            if self.game.tab_screen.is_show {
                if !self.game.tab_screen.close_pet_food_inventory() {
                    self.game.tab_screen.is_show = false;
                }
            } else {
                self.game.tab_screen.open_hero_tabs(TAB_INVEN);
                DichVuMang::send_cmd_server(&self.session, 59);
            }
            return;
        }
        if self.current_screen == LoaiManHinh::Login && self.login.section == 1 {
            if self.login.tf_username.is_focus {
                self.login.tf_username.set_focus(false);
                self.login.tf_password.set_focus(true);
            } else {
                self.login.tf_username.set_focus(true);
                self.login.tf_password.set_focus(false);
            }
        }
    }

    pub fn on_soft_menu(&mut self) {
        if self.current_screen == LoaiManHinh::Game && self.current_dialog.is_none()
            && !self.menu2.is_show_menu && !self.game.input_dialog.is_show && self.game.buy_sell_screen.is_show {
            self.game.handle_phase4_key(12, Some(&self.session), &self.fonts, self.w, self.h);
            if let Some(menu) = self.game.pending_menu_request.take() { self.open_game_menu(menu); }
        }
    }

    pub fn on_enter(&mut self) {
        if self.managed_creation_pending {
            return;
        }
        if let Some(ref dlg) = self.current_dialog {
            if let Some(cmd) = dlg.cmd_list.get(dlg.id_command).cloned() {
                self.perform_command(&cmd);
            }
            return;
        }
        if self.menu2.is_show_menu {
            if self.menu2.is_npc_menu == crate::ui::menu2::MENU_NPC {
                if let Some(ref mut rw) = self.menu2.run_text {
                    if !rw.next_dlg_step() {
                        return;
                    }
                }
            }
            let sel = self.menu2.menu_selected_item.max(0) as usize;
            if let Some(item) = self.menu2.menu_items.get(sel).cloned() {
                self.menu2.do_close_menu();
                self.perform_command(&item);
                if let Some(req) = self.game.pending_menu_request.take() {
                    self.open_game_menu(req);
                }
            }
            return;
        }
        match self.current_screen {
            LoaiManHinh::Sailing => self.request_ship_speed(current_time_millis()),
            LoaiManHinh::Login => {
                if self.login.section == 1 {
                    let cmd = self.login.cmd_ok.clone();
                    self.perform_command(&cmd);
                } else if let Some(cmd) = self.login.center.clone() {
                    self.perform_command(&cmd);
                }
            }
            LoaiManHinh::SelectChar => {
                let act = self.select_char.start_select();
                if let ThaoTacChonNick::OpenCreate(slot) = act {
                    self.create_char = Some(ManTaoNhanVat::new(
                        self.w,
                        self.h,
                        self.is_touch,
                        slot,
                        self.h_command,
                        &self.text,
                    ));
                    self.current_screen = LoaiManHinh::CreateChar;
                }
            }
            LoaiManHinh::CreateChar => {
                if let Some(ref cc) = self.create_char {
                    let cmd = cc.cmd_create.clone();
                    self.perform_command(&cmd);
                }
            }
            LoaiManHinh::Game => {
                if self.game.any_phase4_overlay_open() {
                    self.game.handle_phase4_key(5, Some(&self.session), &self.fonts, self.w, self.h);
                } else if self.game.msg_chat.is_show {
                    if let ThaoTacChat::SendTabChat { channel, message } = self.game.msg_chat.submit_active_tab(&self.fonts) {
                        if self.session.is_connected() {
                            GoiLenhGame::send(&self.session, GoiLenhGame::build_chat_tab(&channel, &message));
                        }
                    }
                } else if self.game.chat_bar.is_show {
                    if let Some(txt) = self.game.chat_bar.take_submit() {
                        let pid = self.game.player.main.id;
                        self.game.add_player_chat_bubble(pid, CAT_PLAYER, &txt, &self.fonts);
                        let pname = self.game.player.main.name.clone();
                        self.game.msg_chat.add_java_chat("Tin đến", &format!("{pname}: "), &txt, false, &self.fonts);
                        if self.session.is_connected() {
                            GoiLenhGame::send(&self.session, GoiLenhGame::build_chat_popup(&txt));
                        }
                    }
                } else if self.game.tab_screen.is_show {
                    let action = self.game.tab_screen.handle_key(5, &self.game.inven);
                    self.game.apply_tab_action(action, Some(&self.session), &mut self.is_touch);
                    if let Some(menu) = self.game.pending_menu_request.take() {
                        self.open_game_menu(menu);
                    }
                } else {
                    self.game.chat_bar.toggle();
                }
            }
            _ => {}
        }
    }

    pub fn on_escape(&mut self) {
        if self.relogin_at_ms.take().is_some() {
            self.resume_character_id = None;
            self.current_dialog = None;
            return;
        }
        if self.current_dialog.is_some() {
            self.current_dialog = None;
            return;
        }
        if self.menu2.is_show_menu {
            if !self.menu2.disable_close {
                self.menu2.do_close_menu();
            }
            return;
        }
        if self.current_screen == LoaiManHinh::Game {
            if self.game.input_dialog.is_show {
                self.game.input_dialog.is_show = false;
                return;
            }
            if self.game.info_other.is_show {
                self.game.info_other.handle_key(13);
                return;
            }
            if self.game.any_phase4_overlay_open() {
                let _ = self.game.handle_phase4_key(13, Some(&self.session), &self.fonts, self.w, self.h);
                return;
            }
            if self.game.msg_chat.is_show {
                self.game.msg_chat.is_show = false;
                return;
            }
            if self.game.tab_screen.is_show {
                if !self.game.tab_screen.close_pet_food_inventory() {
                    self.game.tab_screen.is_show = false;
                }
                return;
            }
            if self.game.chat_bar.is_show {
                self.game.chat_bar.is_show = false;
                return;
            }
            if self.captcha_active() {
                return;
            }
        }
        match self.current_screen {
            LoaiManHinh::ListIp => self.show_login(),
            LoaiManHinh::Login => {
                if self.login.section == 1 {
                    self.login.section = 0;
                    self.login.set_screen(self.h, self.is_touch);
                } else {
                    self.open_login_menu();
                }
            }
            LoaiManHinh::SelectChar | LoaiManHinh::LoadMap | LoaiManHinh::Sailing => {
                self.session.close();
                self.show_login();
            }
            LoaiManHinh::CreateChar => {
                if self.select_char.vec_select_char.is_empty() {
                    self.session.close();
                    self.show_login();
                } else {
                    self.bg.init(self.w, self.h);
                    self.current_screen = LoaiManHinh::SelectChar;
                }
            }
            LoaiManHinh::Game => {
                if self.game.hud.show_quick_menu {
                    self.game.hud.show_quick_menu = false;
                } else {
                    self.game.tab_screen.open_hero_tabs(TAB_INVEN);
                    DichVuMang::send_cmd_server(&self.session, 59);
                }
            }
            _ => {}
        }
    }

    pub fn open_game_menu(&mut self, kind: crate::screen::game_screen::LoaiMenuGame) {
        use crate::screen::game_screen::LoaiMenuGame;
        self.current_dialog = None;
        let (title, items): (&str, Vec<LenhGiaoDien>) = match kind {
            LoaiMenuGame::Social(request) => { self.open_social_menu(request); return; }
            LoaiMenuGame::ConfirmPoints { kind, id, points } => {
                if points <= 0 || points > self.game.point_limit(kind, id) { return; }
                let text = if kind == 0 {
                    let name = ["Sức mạnh", "Khéo léo", "Thể lực", "Tinh thần"][id as usize];
                    format!("{points} điểm cộng vào {name}. Bạn sẽ nhận được:\n{}",
                        crate::screen::points::potential_gain_text(id, points, self.game.player.main.clazz))
                } else {
                    let Some(skill) = self.game.skills.get_skill(i32::from(id)) else { return };
                    format!("Bạn muốn cộng {points} điểm vào kỹ năng {}?", skill.name)
                };
                let mut confirm = LenhGiaoDien::new("Cộng", 114, 0, NoiNhanLenh::GameScreen);
                confirm.point_target = Some((kind, id, points));
                self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_confirm(
                    &text, confirm, self.text.close, self.w, self.h, self.h_command, &self.fonts));
                return;
            }
            LoaiMenuGame::ConfirmCancelQuest { id, is_main } => {
                let Some(quest) = self.game.inven.journal_quests(false).find(|q| (q.id, q.is_main) == (id, is_main)) else { return };
                let mut confirm = LenhGiaoDien::new("Hủy nhiệm vụ", 108, 0, NoiNhanLenh::GameScreen);
                confirm.quest_target = Some((id, is_main));
                self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_confirm(
                    &format!("Hủy nhiệm vụ {}?", quest.name), confirm, self.text.close,
                    self.w, self.h, self.h_command, &self.fonts));
                return;
            }
            LoaiMenuGame::MapChart => {
                self.menu2.do_close_menu();
                self.game.tab_screen.is_show = false;
                self.game.world_map.open_chart(i32::from(self.load_map.id_map));
                return;
            }
            LoaiMenuGame::AreaList => {
                self.request_area_list(true, Instant::now());
                return;
            }
            LoaiMenuGame::RebuildInfo => {
                let title = self.game.rebuild_panel.title(self.game.rebuild.mode).to_string();
                let mut rows = crate::screen::rebuild::BangRen::info_lines(&self.game.rebuild, &self.game.inven);
                if rows.is_empty() { rows.push(("Hãy bỏ vật phẩm vào.".into(), 0)); }
                self.menu2.start_at_npc(Vec::new(), "", &title, -1, -1, 2, false, 0,
                    self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text);
                self.menu2.show_readout(&rows, Vec::new(), true, self.w, self.h, &self.fonts);
                return;
            }
            LoaiMenuGame::QuickChat => {
                let items = QUICK_CHAT_PHRASES.iter().enumerate()
                    .map(|(index, phrase)| LenhGiaoDien::new(phrase, 1001, index as i32, NoiNhanLenh::GameScreen)).collect();
                self.menu2.start_at(items, "Chat", self.w, self.h, self.h_command,
                    self.is_touch, &self.fonts, &self.text);
                self.menu2.left_aligned_items = true;
                return;
            }
            LoaiMenuGame::ClanMenu { clan_id, functions } => {
                let Some(role) = self.game.clan_menu_role(clan_id) else { return };
                let items = crate::screen::social_screens::ThaoTacBang::menu_entries(role, functions)
                    .into_iter().map(|(caption, index)| {
                        let mut command = LenhGiaoDien::new(caption, 115, index, NoiNhanLenh::GameScreen);
                        command.clan_target = Some(clan_id);
                        command
                    }).collect();
                ("Chức năng", items)
            }
            LoaiMenuGame::MainMenu => {
                // Exact J2ME `GameScreen.doMenu` (`GameScreen.java:1104-1125`)
                let mut v = vec![
                    LenhGiaoDien::new("Hành trang - Nhân vật", 22, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Chức năng", 31, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Đổi khu vực", 26, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Bản đồ thế giới", 25, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Tin nhắn", 36, 0, NoiNhanLenh::GameScreen),
                ];
                if self.game.player.main.my_clan.is_some() {
                    v.push(LenhGiaoDien::new("Bang hội", 23, 0, NoiNhanLenh::GameScreen));
                }
                if self.game.social.party.is_some() {
                    v.push(LenhGiaoDien::new("Nhóm (Tổ đội)", 37, 0, NoiNhanLenh::GameScreen));
                }
                v.push(LenhGiaoDien::new("Đăng xuất", 20, 0, NoiNhanLenh::GameScreen));
                (self.text.menu_chinh, v)
            }
            LoaiMenuGame::ChucNangMenu => {
                // Exact J2ME `GameScreen.MenuChucNang` (`GameScreen.java:307-327`)
                let dosat_lbl = if self.game.player.type_pk == 0 {
                    "Tắt Đồ sát"
                } else {
                    "Bật Đồ sát"
                };
                let auto_lbl = if self.game.hud.is_auto_fire {
                    "Tắt Tự động đánh"
                } else {
                    "Bật Tự động đánh"
                };
                let v = vec![
                    LenhGiaoDien::new("Danh sách Bạn bè", 24, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Sự kiện / Thư mời", 27, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Đổi Cờ PK", 32, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new(dosat_lbl, 33, if self.game.player.type_pk == 0 { -1 } else { 0 }, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new(auto_lbl, 34, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Bản đồ nhỏ", 35, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Chat Thế Giới", 28, 0, NoiNhanLenh::GameScreen),
                ];
                ("Chức năng", v)
            }
            LoaiMenuGame::AutoMenu => {
                let auto_lbl = if self.game.hud.is_auto_fire {
                    "Tắt Tự động đánh"
                } else {
                    "Bật Tự động đánh"
                };
                let item_lbl = if self.game.auto_get_item_enabled {
                    "Tắt Tự nhặt đồ"
                } else {
                    "Bật Tự nhặt đồ"
                };
                let hpmp_lbl = if self.game.auto_hpmp_enabled {
                    "Tắt Tự bơm máu"
                } else {
                    "Bật Tự bơm máu"
                };
                let info_lbl = if self.game.hud.is_show_info_auto {
                    "Tắt hiện thông tin Auto"
                } else {
                    "Bật hiện thông tin Auto"
                };
                let v = vec![
                    LenhGiaoDien::new(auto_lbl, 34, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new(item_lbl, 70, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new(hpmp_lbl, 71, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Tự động Buff", 72, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new(info_lbl, 73, 0, NoiNhanLenh::GameScreen),
                ];
                ("Tự động (Auto)", v)
            }
            LoaiMenuGame::PkMenu => {
                // Exact J2ME `T.mColorPk` (`GameScreen.java:388-397`) with `AvMain.fraPk` flag icons
                let mut v = vec![
                    LenhGiaoDien::new("Tháo cờ PK", 33, -1, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Đồ sát", 33, 0, NoiNhanLenh::GameScreen),
                ];
                for (i, lbl) in ["Cờ Đỏ", "Cờ Xanh lá", "Cờ Xanh dương", "Cờ Tím", "Cờ Vàng"]
                    .iter()
                    .enumerate()
                {
                    let flag_idx = (i + 1) as i32;
                    let mut cmd = LenhGiaoDien::new(lbl, 33, flag_idx, NoiNhanLenh::GameScreen);
                    cmd.set_fra_caption(self.assets.fra_pk.clone(), 3, flag_idx * 3, &self.fonts);
                    v.push(cmd);
                }
                ("Đổi Cờ PK", v)
            }
            LoaiMenuGame::PartyMenu => {
                let mut v = vec![LenhGiaoDien::new("Tạo / Xem Nhóm", 37, 0, NoiNhanLenh::GameScreen)];
                if self.game.social.party.is_some() {
                    v.push(LenhGiaoDien::new("Rời Nhóm", 37, 5, NoiNhanLenh::GameScreen));
                }
                ("Nhóm (Tổ đội)", v)
            }
            LoaiMenuGame::PlayerContext { id, ref name } => {
                if name.trim().is_empty() {
                    return;
                }
                let mut v = vec![
                    LenhGiaoDien::new("Trò chuyện", 40, 4, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Kết bạn", 40, 2, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Xem thông tin", 40, 0, NoiNhanLenh::GameScreen),
                ];
                if let Ok(seller_id) = i16::try_from(id) {
                    if self.game.player_store_request(seller_id, name).is_some() {
                        let mut command = LenhGiaoDien::new("Xem gian hàng", 40, 7, NoiNhanLenh::GameScreen);
                        command.store_seller_id = Some(seller_id);
                        v.insert(0, command);
                    }
                }
                if self.game.social.party.as_ref().is_none_or(|party| party.members.len() < 5) {
                    v.push(LenhGiaoDien::new("Mời vào Nhóm", 40, 3, NoiNhanLenh::GameScreen));
                }
                v.push(LenhGiaoDien::new("Giao dịch", 40, 1, NoiNhanLenh::GameScreen));
                if !matches!(self.load_map.type_map, 1 | 2) {
                    v.push(LenhGiaoDien::new("Thách đấu", 40, 5, NoiNhanLenh::GameScreen));
                }
                if self.game.can_invite_to_clan() {
                    v.push(LenhGiaoDien::new("Mời vào Bang", 40, 6, NoiNhanLenh::GameScreen));
                }
                for command in &mut v {
                    command.player_target = Some(name.clone());
                }
                self.menu2.start_at(
                    v,
                    "Tương tác",
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
                self.menu2.set_player_header(id, name);
                return;
            }
            LoaiMenuGame::InspectPlayerContext { ref name, can_challenge } => {
                if name.trim().is_empty() {
                    return;
                }
                let mut commands = vec![
                    LenhGiaoDien::new("Trò chuyện", 40, 4, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Kết bạn", 40, 2, NoiNhanLenh::GameScreen),
                ];
                if self.game.social.party.as_ref().is_none_or(|party| party.members.len() < 5) {
                    commands.push(LenhGiaoDien::new("Mời vào nhóm", 40, 3, NoiNhanLenh::GameScreen));
                }
                commands.push(LenhGiaoDien::new("Giao dịch", 40, 1, NoiNhanLenh::GameScreen));
                if can_challenge && self.load_map.type_map != 1 {
                    commands.push(LenhGiaoDien::new("Thách đấu", 40, 5, NoiNhanLenh::GameScreen));
                }
                for command in &mut commands {
                    command.player_target = Some(name.clone());
                }
                ("Giao tiếp", commands)
            }
            LoaiMenuGame::NpcTalk {
                npc_id,
                ref speaker_name,
                big_avatar,
                type_obj,
                ref talk_text,
                items,
                disable_close,
            } => {
                return self.menu2.start_at_npc(
                    items,
                    talk_text,
                    speaker_name,
                    npc_id,
                    big_avatar,
                    type_obj,
                    disable_close,
                    0,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::SimpleNpcMenu { ref title, items } => {
                return self.menu2.start_at(
                    items,
                    title,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::NpcQuestList { npc_id, raw_id } => {
                let matches_npc = |q_id: i16| q_id as i32 == npc_id || q_id as i32 == raw_id;
                let mut v = Vec::new();
                let inventory = &self.game.inven;
                for (quests, command, icon) in [
                    (&inventory.quests_available, 52, 1),
                    (&inventory.quests_finish, 53, 3),
                    (&inventory.quests_doing_main, 54, 2),
                    (&inventory.quests_doing_sub, 55, 2),
                ] {
                    for quest in quests {
                        let npc = if command == 52 { quest.id_npc_from } else { quest.id_npc_to };
                        if matches_npc(npc) {
                            let mut item = LenhGiaoDien::new(&quest.name, command, 0, NoiNhanLenh::GameScreen);
                            item.quest_target = Some((quest.id, quest.is_main));
                            item.set_fra_caption(self.assets.fra_quest.clone(), 1, icon, &self.fonts);
                            v.push(item);
                        }
                    }
                }
                if v.is_empty() {
                    self.start_ok_dialog("NPC này hiện không có nhiệm vụ.");
                    return;
                }
                ("Nhiệm vụ", v)
            }
            LoaiMenuGame::ReadQuest { completed, id, is_main } => {
                use std::fmt::Write as _;
                let inventory = &self.game.inven;
                let Some(quest) = inventory.journal_quests(completed)
                    .find(|quest| quest.id == id && quest.is_main == is_main)
                else {
                    return;
                };
                let mut text = quest.journal_detail().trim().to_owned();
                if !completed && matches!(quest.type_quest, 0 | 1) && !quest.id_targets.is_empty() {
                    if !text.is_empty() {
                        text.push_str("\n\n");
                    }
                    text.push_str("Mức độ hoàn thành");
                    for ((&id, &got), &total) in quest.id_targets.iter().zip(&quest.got).zip(&quest.totals) {
                        let name = if quest.type_quest == 1 {
                            self.world_imgs.get_catalogy(id).map(|monster| monster.name.as_str())
                        } else {
                            usize::try_from(id).ok().and_then(|index| inventory.quest_item_names.get(index))
                                .map(String::as_str)
                        };
                        if let Some(name) = name.filter(|name| !name.is_empty()) {
                            let _ = write!(text, "\n{name}: {got}/{total}");
                        } else {
                            let _ = write!(text, "\n{got}/{total}");
                        }
                    }
                }
                if text.is_empty() {
                    text.push_str("Chưa có nội dung nhiệm vụ.");
                }
                let mut actions = Vec::new();
                if !completed {
                    actions.push(LenhGiaoDien::new("Xem bản đồ", 106, 0, NoiNhanLenh::GameScreen));
                    let mut cancel = LenhGiaoDien::new("Hủy nhiệm vụ", 107, 0, NoiNhanLenh::GameScreen);
                    cancel.quest_target = Some((id, is_main));
                    actions.push(cancel);
                }
                self.menu2.start_at_npc(
                    actions, &text, &quest.name, -1, -1, 0, false, 0,
                    self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text,
                );
                if let Some(run_text) = &mut self.menu2.run_text {
                    run_text.next_dlg_step();
                }
                return;
            }
            LoaiMenuGame::NpcInfoMessage { ref text } => {
                let nid = self.game.last_npc_id;
                let (spk, ava) = self.game.npc_talk_header(nid);
                return self.menu2.start_at_npc(
                    Vec::new(),
                    text,
                    &spk,
                    nid,
                    ava,
                    2,
                    false,
                    0,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::ConfirmRebuildPay { fast: _ } => {
                let Some(ref item_re) = self.game.rebuild.item_re else {
                    return;
                };
                let tier = item_re.tier.max(0) as usize;
                let (price_coin, price_gold) = self
                    .game
                    .rebuild
                    .data_rebuild
                    .get(tier)
                    .map(|r| (r.price_coin, r.price_gold))
                    .unwrap_or((1000, 2));
                let mut btns = Vec::new();
                let mut prompt = String::new();
                if price_coin != 0 {
                    btns.push(LenhGiaoDien::new("Vàng", 78, 0, NoiNhanLenh::GameScreen));
                    prompt = format!(
                        "Mi muốn cường hóa trang bị này với {} Vàng?",
                        crate::model::item::VatPham::dot_number(price_coin as i64)
                    );
                }
                if price_gold != 0 {
                    btns.push(LenhGiaoDien::new("Ngọc", 78, 1, NoiNhanLenh::GameScreen));
                    prompt = format!("Mi muốn cường hóa trang bị này với {price_gold} Ngọc?");
                }
                if btns.len() == 2 {
                    prompt = format!(
                        "Mi muốn cường hóa trang bị này với {} Vàng hay {price_gold} Ngọc?",
                        crate::model::item::VatPham::dot_number(price_coin as i64)
                    );
                }
                if btns.is_empty() {
                    btns.push(LenhGiaoDien::new("Vàng", 78, 0, NoiNhanLenh::GameScreen));
                    prompt = "Mi muốn cường hóa trang bị này?".into();
                }
                let nid = self.game.last_npc_id;
                let (spk, ava) = self.game.npc_talk_header(nid);
                return self.menu2.start_at_npc(
                    btns,
                    &prompt,
                    &spk,
                    nid,
                    ava,
                    2,
                    false,
                    0,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::ConfirmRebuildWing => {
                let rb = &self.game.rebuild;
                let (btn_lbl, prompt) = if rb.item_wing.is_none() {
                    (
                        "Tạo cánh",
                        format!(
                            "Bạn có muốn tạo cánh? Phí: {} Vàng, Yêu cầu Lv.{}.",
                            crate::model::item::VatPham::dot_number(rb.wing_price as i64),
                            rb.wing_lv
                        ),
                    )
                } else {
                    (
                        "Nâng cấp",
                        format!(
                            "Bạn có muốn nâng cấp cánh {}? Phí: {} Vàng, Yêu cầu Lv.{}.",
                            rb.wing_name,
                            crate::model::item::VatPham::dot_number(rb.wing_price as i64),
                            rb.wing_lv
                        ),
                    )
                };
                let btns = vec![LenhGiaoDien::new(btn_lbl, 79, rb.wing_is_che_tao, NoiNhanLenh::GameScreen)];
                let nid = self.game.last_npc_id;
                let (spk, ava) = self.game.npc_talk_header(nid);
                return self.menu2.start_at_npc(
                    btns,
                    &prompt,
                    &spk,
                    nid,
                    ava,
                    2,
                    false,
                    0,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::ConfirmReplacePlus { ref prompt } => {
                let btns = vec![LenhGiaoDien::new("Chuyển", 80, 0, NoiNhanLenh::GameScreen)];
                let nid = self.game.last_npc_id;
                let (spk, ava) = self.game.npc_talk_header(nid);
                return self.menu2.start_at_npc(
                    btns,
                    prompt,
                    &spk,
                    nid,
                    ava,
                    2,
                    false,
                    0,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::PromptConfirmBuyShop { idx, qty } => {
                let Some(ref shop) = self.game.inven.active_shop else {
                    return;
                };
                let Some(it) = shop.items.get(idx) else {
                    return;
                };
                let free_hair = shop.kind == LoaiCuaHang::Hair && it.price_item <= 0;
                if free_hair && self.game.player.main.hair == it.image_id {
                    self.start_ok_dialog("Bạn đang dùng kiểu tóc này.");
                    return;
                }
                let msg = if free_hair {
                    format!("Bạn có muốn sử dụng kiểu tóc {}?", it.display_name())
                } else if !it.dia_hoi_event.is_empty() {
                    it.dia_hoi_event.clone()
                } else if it.item_category == 8 {
                    "Bạn có muốn chọn biểu tượng bang này không?".to_string()
                } else {
                    let cur = if it.price_type == 1 { "Ngọc" } else { "Vàng" };
                    let total = it.price_item.saturating_mul(qty as i64);
                    format!(
                        "Bạn có muốn mua {} {} với giá {} {}?",
                        qty,
                        it.display_name(),
                        crate::model::item::VatPham::dot_number(total),
                        cur
                    )
                };
                let mut yes = LenhGiaoDien::new(if free_hair { "Sử dụng" } else { "Có" }, 61, i32::from(qty), NoiNhanLenh::GameScreen);
                yes.shop_item_target = Some((shop.id_tab, it.item_category, it.id));
                self.current_dialog = Some(HopThongBao::new_confirm(
                    &msg,
                    yes,
                    "Hủy",
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
                return;
            }
            LoaiMenuGame::OpenBuyCustomQty { idx } => {
                if let Some(ref shop) = self.game.inven.active_shop {
                    if let Some(it) = shop.items.get(idx) {
                        let id_tab = shop.id_tab;
                        let item_id = it.id as i16;
                        let title = it.display_name();
                        self.game.input_dialog.open_single(
                            "Nhập số lượng cần mua:",
                            &title,
                            true,
                            crate::ui::input_dialog::MucDichNhap::BuyCustomQty {
                                id_tab, item_id, unit_price: it.price_item, price_type: it.price_type,
                            },
                            self.w,
                            self.h,
                            self.h_command,
                        );
                    }
                }
                return;
            }
            LoaiMenuGame::OwnStoreMenu { idx } => {
                if !self.game.inven.is_own_store() {
                    return;
                }
                if self.game.inven.store_request_pending() {
                    self.start_ok_dialog("Đang chờ máy chủ cập nhật gian hàng.");
                    return;
                }
                let mut commands = Vec::new();
                if self.game.inven.own_store_open {
                    commands.push(LenhGiaoDien::new("Nghỉ bán", 112, 3, NoiNhanLenh::GameScreen));
                } else if !self.game.inven.store_draft.is_empty() {
                    commands.push(LenhGiaoDien::new("Hoàn thành", 112, 1, NoiNhanLenh::GameScreen));
                    commands.push(LenhGiaoDien::new("Hủy danh sách", 112, 2, NoiNhanLenh::GameScreen));
                }
                if let Some(item) = self.game.inven.active_shop.as_ref().and_then(|shop| shop.items.get(idx)) {
                    let mut details = LenhGiaoDien::new("Xem chi tiết", 112, 5, NoiNhanLenh::GameScreen);
                    details.inventory_target = Some((item.item_category, item.id));
                    commands.push(details);
                }
                if commands.is_empty() {
                    self.start_ok_dialog("Chọn vật phẩm và đặt giá trong tab Hành Trang.");
                    return;
                }
                ("Gian hàng", commands)
            }
            LoaiMenuGame::ConfirmStoreMove => {
                if self.game.is_selling() && !self.game.inven.store_request_pending() {
                    self.game.player.stop_movement_for_store();
                    for key in [2, 4, 6, 8] { self.key_hold[key] = false; }
                    self.current_dialog = Some(HopThongBao::new_confirm(
                        "Bạn không thể di chuyển khi đang bán hàng, Bạn có muốn nghỉ bán không",
                        LenhGiaoDien::new("Có", 113, 0, NoiNhanLenh::GameScreen), "Hủy",
                        self.w, self.h, self.h_command, &self.fonts,
                    ));
                }
                return;
            }
            LoaiMenuGame::ConfirmStoreOffer(offer) => {
                let Some(item) = self.game.inven.store_item(offer.category, offer.item_id) else { return };
                let price = crate::model::item::VatPham::dot_number(i64::from(offer.price));
                let prompt = format!("Đặt giá {} {} với giá {price} Vàng?", offer.quantity, item.display_name());
                let mut accept = LenhGiaoDien::new("Có", 112, 4, NoiNhanLenh::GameScreen);
                accept.store_offer = Some(offer);
                self.current_dialog = Some(HopThongBao::new_confirm(
                    &prompt, accept, "Hủy", self.w, self.h, self.h_command, &self.fonts,
                ));
                return;
            }
            LoaiMenuGame::EquipmentDetails { slot } => {
                if let Some(item) = self.game.inven.equip_player.get(&slot).cloned() {
                    let mut actions = Vec::new();
                    if let Some(target) = crate::model::item::MonChoPetAn::for_equipped(slot, &item) {
                        let mut feed = LenhGiaoDien::new("Cho ăn", 68, 0, NoiNhanLenh::GameScreen);
                        feed.pet_food_target = Some(target);
                        actions.push(feed);
                    }
                    self.open_item_details(&item, actions);
                }
                return;
            }
            LoaiMenuGame::PetKeeperDetails { idx } => {
                if let Some(item) = self.game.inven.pet_container.get(idx).cloned() {
                    let mut feed = LenhGiaoDien::new("Cho ăn", 68, 0, NoiNhanLenh::GameScreen);
                    feed.pet_food_target = Some(crate::model::item::MonChoPetAn::InKeeper(item.id));
                    let mut withdraw = LenhGiaoDien::new("Lấy ra", 105, 0, NoiNhanLenh::GameScreen);
                    withdraw.inventory_target = Some((item.item_category, item.id));
                    self.open_item_details(&item, vec![feed, withdraw]);
                }
                return;
            }
            LoaiMenuGame::ItemContextMenu { idx } => {
                let Some(item) = self.game.inven.inventory.get(idx).cloned() else {
                    return;
                };
                if self.game.tab_screen.is_shop_mode && self.game.inven.is_own_store() {
                    let mut commands = Vec::new();
                    let target = (item.item_category, item.id);
                    if self.game.inven.own_store_open {
                        commands.push(LenhGiaoDien::new("Nghỉ bán", 112, 3, NoiNhanLenh::GameScreen));
                    } else if self.game.inven.store_draft_editable()
                        && i16::try_from(item.id).ok().and_then(|id| self.game.inven.store_item(item.item_category, id)).is_some()
                    {
                        let mut price = LenhGiaoDien::new("Đặt giá", 112, 0, NoiNhanLenh::GameScreen);
                        price.inventory_target = Some(target);
                        commands.push(price);
                    }
                    let mut details = LenhGiaoDien::new("Xem chi tiết", 60, (9 << 16) | idx as i32, NoiNhanLenh::GameScreen);
                    details.inventory_target = Some(target);
                    commands.push(details);
                    self.menu2.start_at(commands, &item.display_name(), self.w, self.h, self.h_command,
                        self.is_touch, &self.fonts, &self.text);
                    return;
                }
                let is_chest = self.game.tab_screen.is_chest_mode(&self.game.inven);
                let is_pet_keeper = self.game.tab_screen.is_shop_mode && self.game.inven.active_shop.as_ref()
                    .is_some_and(|shop| shop.kind == LoaiCuaHang::InvenAndPetKeeper);
                let mut v = Vec::new();
                if is_chest {
                    if item.item_category != 5 {
                        v.push(LenhGiaoDien::new(
                            "Cất vào rương",
                            60,
                            (3 << 16) | (idx as i32),
                            NoiNhanLenh::GameScreen,
                        ));
                    }
                } else if is_pet_keeper {
                    if item.item_category == 3 && item.type_only_item == 14 {
                        v.push(LenhGiaoDien::new("Ấp trứng", 60, (10 << 16) | (idx as i32), NoiNhanLenh::GameScreen));
                    }
                } else if self.game.tab_screen.is_shop_mode {
                    if item.can_sell != 0 {
                        v.push(LenhGiaoDien::new(
                            "Bán vật phẩm",
                            60,
                            (2 << 16) | (idx as i32),
                            NoiNhanLenh::GameScreen,
                        ));
                        if item.item_category == 3 {
                            v.push(LenhGiaoDien::new(
                                "Bán hết đồ trắng +0",
                                60,
                                (6 << 16) | (idx as i32),
                                NoiNhanLenh::GameScreen,
                            ));
                            v.push(LenhGiaoDien::new(
                                "Bán hết đồ xanh +0",
                                60,
                                (7 << 16) | (idx as i32),
                                NoiNhanLenh::GameScreen,
                            ));
                        }
                    }
                } else {
                    v.push(LenhGiaoDien::new(item.inventory_use().label(), 60, idx as i32, NoiNhanLenh::GameScreen));
                    if item.item_category == 4 && item.type_potion < 2 {
                        v.push(LenhGiaoDien::new(
                            "Gán phím tắt (1-5)",
                            60,
                            (1 << 16) | (idx as i32),
                            NoiNhanLenh::GameScreen,
                        ));
                    }
                    v.push(LenhGiaoDien::new(
                        "Vứt bỏ",
                        60,
                        (5 << 16) | (idx as i32),
                        NoiNhanLenh::GameScreen,
                    ));
                }
                v.push(LenhGiaoDien::new(
                    "Khác",
                    60,
                    (8 << 16) | (idx as i32),
                    NoiNhanLenh::GameScreen,
                ));
                if !self.game.tab_screen.is_shop_mode
                    || ((is_chest || is_pet_keeper) && self.game.tab_screen.cell_tooltips_enabled())
                {
                    v.push(LenhGiaoDien::new("Xem chi tiết", 60, (9 << 16) | idx as i32, NoiNhanLenh::GameScreen));
                }
                for command in &mut v {
                    command.inventory_target = Some((item.item_category, item.id));
                }
                let title = item.display_name();
                return self.menu2.start_at(
                    v,
                    &title,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::ChestItemContextMenu { idx } => {
                let Some(item) = self.game.inven.chest.get(idx) else { return };
                let mut actions = vec![
                    LenhGiaoDien::new("Lấy ra", 69, 0, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Xem chi tiết", 69, 1, NoiNhanLenh::GameScreen),
                ];
                for command in &mut actions {
                    command.inventory_target = Some((item.item_category, item.id));
                }
                self.menu2.start_at(actions, &item.display_name(), self.w, self.h, self.h_command,
                    self.is_touch, &self.fonts, &self.text);
                return;
            }
            LoaiMenuGame::ConfirmDeleteItem { idx } => {
                self.open_confirm_delete_dialog(idx);
                return;
            }
            LoaiMenuGame::ConfirmSellItem { idx } => {
                self.open_confirm_sell_dialog(idx);
                return;
            }
            LoaiMenuGame::ConfirmSellMoreItems { color } => {
                self.open_confirm_bulk_sale(color);
                return;
            }
            LoaiMenuGame::HotkeySlotMenu {
                is_skill,
                id,
                type_potion,
            } => {
                if is_skill && !self.game.skills.can_assign_skill(i32::from(id)) {
                    return;
                }
                self.game.pending_hotkey_assign = Some((is_skill, id, type_potion));
                let mut v = Vec::with_capacity(5);
                for slot in 0..5 {
                    if !is_skill && slot == 2 {
                        continue;
                    }
                    v.push(LenhGiaoDien::new(
                        &format!("Ô số {}", slot + 1),
                        64,
                        slot as i32,
                        NoiNhanLenh::GameScreen,
                    ));
                }
                if self.game.tab_screen.cell_tooltips_enabled() {
                    self.menu2.start_compact_list(v, "Gán phím", self.w, self.h, self.h_command,
                        self.is_touch, &self.fonts, &self.text);
                    return;
                }
                ("Gán phím", v)
            }
            LoaiMenuGame::SkillDetails { skill_id } => {
                let skills = &self.game.skills;
                let Some(skill) = skills.get_skill(skill_id) else { return };
                let compact = self.game.tab_screen.cell_tooltips_enabled();
                let can_add_points = self.game.skill_point_limit(skill_id) > 0;
                let can_assign = skills.can_assign_skill(skill_id);
                if compact && can_assign && !can_add_points {
                    self.open_game_menu(LoaiMenuGame::HotkeySlotMenu { is_skill: true, id: skill_id as i16, type_potion: 0 });
                    return;
                }
                let mut actions = Vec::new();
                if compact {
                    actions.push(LenhGiaoDien::new("Xem chi tiết", 109, skill_id, NoiNhanLenh::GameScreen));
                }
                if can_add_points {
                    actions.push(LenhGiaoDien::new("Cộng điểm", 101, skill_id, NoiNhanLenh::GameScreen));
                }
                if can_assign {
                    actions.push(LenhGiaoDien::new("Gán phím", 102, skill_id, NoiNhanLenh::GameScreen));
                }
                if skill_id != 0 {
                    actions.push(LenhGiaoDien::new("Nâng cấp", 103, skill_id, NoiNhanLenh::GameScreen));
                }
                if compact {
                    self.menu2.start_compact_list(actions, &skill.name, self.w, self.h, self.h_command,
                        self.is_touch, &self.fonts, &self.text);
                    return;
                }
                let level = skills.learned_level(skill_id);
                let bonus = skills.plus_lv_skill.get(skill_id as usize).copied().unwrap_or(0);
                let lines = skill.tooltip_lines(self.game.player.main.lv.into(), level, bonus, &self.game.inven.attr_meta);
                self.menu2.start_at_npc(actions, &lines.join("\n"), &skill.name, -1, -1, 0, false, 0,
                    self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text);
                if let Some(run_text) = &mut self.menu2.run_text {
                    run_text.next_dlg_step();
                }
                return;
            }
            LoaiMenuGame::RingSlotMenu { item_target } => {
                let mut commands = vec![
                    LenhGiaoDien::new("Nhẫn trên", 65, 3, NoiNhanLenh::GameScreen),
                    LenhGiaoDien::new("Nhẫn dưới", 65, 9, NoiNhanLenh::GameScreen),
                ];
                for command in &mut commands {
                    command.inventory_target = Some(item_target);
                }
                ("Chọn ô nhẫn", commands)
            }
            LoaiMenuGame::ShopBuyMenu { idx } => {
                let Some(ref shop) = self.game.inven.active_shop else {
                    return;
                };
                let Some(item) = shop.items.get(idx) else {
                    return;
                };
                let target = (shop.id_tab, item.item_category, item.id);
                let purchase = |caption, command, quantity| {
                    let mut action = LenhGiaoDien::new(caption, command, quantity, NoiNhanLenh::GameScreen);
                    action.shop_item_target = Some(target);
                    action
                };
                let mut v = if shop.kind == LoaiCuaHang::OtherPlayer {
                    vec![purchase("Mua", 111, i32::from(shop.id_seller))]
                } else if matches!(item.item_category, 4 | 7) && item.dia_hoi_event.is_empty() {
                    vec![purchase("Mua 1", 61, 1), purchase("Mua 10", 110, 10),
                        purchase("Mua 30", 110, 30), purchase("Mua nhiều", 110, 0)]
                } else {
                    let caption = if !shop.cmd_name.is_empty() { &shop.cmd_name } else { "Mua" };
                    vec![purchase(caption, 110, 1)]
                };
                if self.game.tab_screen.cell_tooltips_enabled() {
                    let mut details = LenhGiaoDien::new("Xem chi tiết", 104, i32::from(shop.id_tab), NoiNhanLenh::GameScreen);
                    details.inventory_target = Some((item.item_category, item.id));
                    v.push(details);
                }
                let title = item.display_name();
                return self.menu2.start_at(
                    v,
                    &title,
                    self.w,
                    self.h,
                    self.h_command,
                    self.is_touch,
                    &self.fonts,
                    &self.text,
                );
            }
            LoaiMenuGame::MountPicker { mounts } => {
                let v = mounts
                    .into_iter()
                    .map(|(mid, name)| LenhGiaoDien::new(&name, 74, mid as i32, NoiNhanLenh::GameScreen))
                    .collect();
                ("Sử dụng ngựa", v)
            }
            LoaiMenuGame::PartyDialog => {
                if let Some(ref party) = self.game.social.party {
                    self.current_dialog = Some(HopThongBao::new_party(
                        party.name_main.clone(),
                        &party.members,
                        self.w,
                        self.h,
                        self.h_command,
                    ));
                } else {
                    self.start_ok_dialog("Bạn chưa có nhóm.");
                }
                return;
            }
            LoaiMenuGame::ConfirmDoSat => {
                self.current_dialog = Some(HopThongBao::new_confirm(
                    "Bạn có muốn bật đồ sát?",
                    LenhGiaoDien::new("Bật", 24, 0, NoiNhanLenh::MsgDialog),
                    self.text.close,
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
                return;
            }
            LoaiMenuGame::ConfirmLeaveClan { clan_id } => {
                self.current_dialog = Some(HopThongBao::new_confirm(
                    "Bạn có muốn rời bang hội?",
                    LenhGiaoDien::new("Rời bang", 66, clan_id, NoiNhanLenh::GameScreen),
                    "Hủy",
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
                return;
            }
            LoaiMenuGame::PickPetFood(target) => {
                if self.game.tab_screen.cell_tooltips_enabled() {
                    self.menu2.do_close_menu();
                    self.game.tab_screen.open_pet_food_inventory(target);
                    return;
                }
                let foods: Vec<_> = self.game.inven.inventory.iter()
                    .filter(|item| matches!(item.item_category, 4 | 7))
                    .map(|item| {
                        let mut cmd = LenhGiaoDien::new(&item.display_name(), 67, 0, NoiNhanLenh::GameScreen);
                        cmd.inventory_target = Some((item.item_category, item.id));
                        cmd.pet_food_target = Some(target.clone());
                        cmd
                    })
                    .collect();
                if foods.is_empty() {
                    self.start_ok_dialog("Không có thức ăn trong hành trang.");
                    return;
                }
                ("Chọn thức ăn", foods)
            }
            LoaiMenuGame::ConfirmPetFood { target, item } => {
                if let Some(food) = self.game.inven.find_inventory(item.0, item.1) {
                    let mut feed = LenhGiaoDien::new("Cho ăn", 67, 0, NoiNhanLenh::GameScreen);
                    feed.inventory_target = Some(item);
                    feed.pet_food_target = Some(target);
                    self.menu2.start_at(vec![feed], &food.display_name(), self.w, self.h,
                        self.h_command, self.is_touch, &self.fonts, &self.text);
                }
                return;
            }
            LoaiMenuGame::ConfirmLogout => {
                self.current_dialog = Some(HopThongBao::new_confirm(
                    "Bạn muốn thoát khỏi trò chơi?",
                    LenhGiaoDien::new("Thoát", 6, 0, NoiNhanLenh::MsgDialog),
                    self.text.close,
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
                return;
            }
            LoaiMenuGame::ConfirmEventBuy { idx, ref prompt } => {
                self.current_dialog = Some(HopThongBao::new_confirm(
                    prompt,
                    LenhGiaoDien::new("Ok", 76, idx as i32, NoiNhanLenh::GameScreen),
                    self.text.close,
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                ));
                return;
            }
        };
        self.menu2.start_at(
            items,
            title,
            self.w,
            self.h,
            self.h_command,
            self.is_touch,
            &self.fonts,
            &self.text,
        );
    }

    fn open_login_menu(&mut self) {
        let gfx_cap = if self.low_graphic {
            format!("{}{}", self.text.off, self.text.cauhinhthap)
        } else {
            format!("{}{}", self.text.on, self.text.cauhinhthap)
        };
        let items = vec![
            LenhGiaoDien::new(&gfx_cap, 8, 0, NoiNhanLenh::LoginScreen),
            LenhGiaoDien::new(&format!("{} Game", self.text.exit), -1, 0, NoiNhanLenh::LoginScreen),
        ];
        self.menu2.start_at(
            items,
            self.text.menu_chinh,
            self.w,
            self.h,
            self.h_command,
            self.is_touch,
            &self.fonts,
            &self.text,
        );
    }

    pub(crate) fn open_confirm_sell_dialog(&mut self, idx: usize) {
        if let Some(it) = self.game.inven.inventory.get(idx) {
            let msg = format!("Bạn muốn bán {}? Với giá {} vàng.", it.display_name(),
                crate::model::item::VatPham::dot_number(it.resale_price(&self.game.inven)));
            let mut yes = LenhGiaoDien::new("Bán", 62, 0, NoiNhanLenh::GameScreen);
            yes.inventory_target = Some((it.item_category, it.id));
            self.current_dialog = Some(HopThongBao::new_confirm(
                &msg,
                yes,
                self.text.close,
                self.w,
                self.h,
                self.h_command,
                &self.fonts,
            ));
        }
    }

    fn open_confirm_bulk_sale(&mut self, color: i8) {
        if !matches!(color, 0 | 1) { return; }
        let targets: Vec<_> = self.game.inven.inventory.iter()
            .filter(|item| item.item_category == 3 && item.color_name_item == color && item.tier == 0)
            .map(|item| (item.item_category, item.id)).collect();
        let name = if color == 0 { "trắng" } else { "xanh" };
        if targets.is_empty() {
            self.start_ok_dialog(&format!("Không còn món đồ {name} nào trong hành trang."));
            return;
        }
        let mut yes = LenhGiaoDien::new("Bán", 116, i32::from(color), NoiNhanLenh::GameScreen);
        yes.bulk_sale_targets = Some(targets.clone());
        self.current_dialog = Some(HopThongBao::new_confirm(
            &format!("Bạn muốn bán {} đồ {name} +0?", targets.len()), yes, self.text.close,
            self.w, self.h, self.h_command, &self.fonts));
    }

    pub(crate) fn open_confirm_delete_dialog(&mut self, idx: usize) {
        if let Some(it) = self.game.inven.inventory.get(idx) {
            let msg = format!("Bạn có muốn bỏ {} không?", it.display_name());
            let mut yes = LenhGiaoDien::new("Bỏ", 63, 0, NoiNhanLenh::GameScreen);
            yes.inventory_target = Some((it.item_category, it.id));
            self.current_dialog = Some(HopThongBao::new_confirm(
                &msg,
                yes,
                self.text.close,
                self.w,
                self.h,
                self.h_command,
                &self.fonts,
            ));
        }
    }

    pub(crate) fn open_item_details(&mut self, item: &crate::model::item::VatPham, actions: Vec<LenhGiaoDien>) {
        if let Some(stats) = item.pet_stats.as_ref().filter(|_| self.game.tab_screen.cell_tooltips_enabled()) {
            let rows = item.tooltip_rows(
                &self.game.inven, "Vàng", "Ngọc", &[], self.game.player.main.clazz, "Lv yêu cầu: ", None,
            );
            let attack_id = item.minfo.iter().filter(|attr| attr.id <= 6 && attr.value > 0)
                .map(|attr| attr.id).max();
            let mut damage = None;
            let mut attributes = Vec::new();
            for (line, color, id) in rows {
                if id.is_some() && id == attack_id {
                    damage = Some((line, color));
                } else if id.is_some_and(|id| id > 6) {
                    attributes.push((line, color));
                }
            }
            self.menu2.start_at_npc(
                actions, "", &item.display_name(), -1, -1, 0, false, 0,
                self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text,
            );
            self.menu2.show_pet_profile(crate::ui::menu2::HoSoPet {
                stats: stats.clone(),
                level: item.lv_item,
                damage,
                attributes,
            }, self.w, self.h, &self.fonts);
            return;
        }
        let mut rows = vec![(item.identity_caption(), 0)];
        rows.extend(item.tooltip_lines(
            &self.game.inven, "Vàng", "Ngọc", &["Chiến binh", "Sát thủ", "Pháp sư", "Xạ thủ"],
            self.game.player.main.clazz, "Yêu cầu Lv ", None,
        ));
        let body = rows.iter().map(|(line, _)| line.as_str()).collect::<Vec<_>>().join("\n");
        self.menu2.start_at_npc(
            actions, &body, &item.display_name(), -1, -1, 0, false, 0,
            self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text,
        );
        let compact = self.game.tab_screen.cell_tooltips_enabled();
        let sockets = if compact { item.gem_sockets(&self.game.inven) } else { Vec::new() };
        self.menu2.show_readout(&rows, sockets, compact, self.w, self.h, &self.fonts);
    }

    pub(crate) fn open_skill_readout(&mut self, skill_id: i32) {
        let skills = &self.game.skills;
        let Some(skill) = skills.get_skill(skill_id) else { return };
        let level = skills.learned_level(skill_id);
        let bonus = skills.plus_lv_skill.get(skill_id as usize).copied().unwrap_or(0);
        let lines = skill.tooltip_lines(self.game.player.main.lv.into(), level, bonus, &self.game.inven.attr_meta);
        self.menu2.start_at_npc(Vec::new(), &lines.join("\n"), &skill.name, -1, -1, 0, false, 0,
            self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text);
        let rows = lines.into_iter().map(|line| (line, 0)).collect::<Vec<_>>();
        self.menu2.show_readout(&rows, Vec::new(), true, self.w, self.h, &self.fonts);
    }

    pub fn perform_command(&mut self, cmd: &LenhGiaoDien) {
        self.is_pointer_select = false;
        if self.managed_creation_pending && matches!(cmd.owner, NoiNhanLenh::SelectChar | NoiNhanLenh::CreateChar) {
            return;
        }
        if let Some(action) = cmd.social_action.clone() { self.perform_social_action(action); return; }
        match cmd.owner {
            NoiNhanLenh::MsgDialog => match cmd.index_menu {
                -1 | 7 => {
                    if cmd.index_menu == 7 {
                        self.session.close();
                        self.relogin_at_ms = None;
                        self.resume_character_id = None;
                    }
                    self.current_dialog = None;
                    if self.current_screen == LoaiManHinh::LoadMap && !self.session.is_connected() {
                        self.show_login();
                    }
                }
                6 | 16 => {
                    self.session.close();
                    self.show_login();
                }
                12 => {
                    if let Some(link) = self.current_dialog.as_ref().map(|d| d.link.clone()) {
                        if link.starts_with("http://") || link.starts_with("https://") {
                            let _ = std::process::Command::new("rundll32")
                                .args(["url.dll,FileProtocolHandler", &link])
                                .spawn();
                        }
                    }
                    self.current_dialog = None;
                }
                2 => {
                    // Accept / Turn in quest (`MsgDialog.java:205`)
                    if let Some((id_quest, main_sub, nhantra)) =
                        self.current_dialog.as_ref().and_then(|d| d.quest_meta)
                    {
                        if self.session.is_connected() {
                            GoiLenhGame::send(
                                &self.session,
                                GoiLenhGame::build_quest(id_quest, main_sub, nhantra),
                            );
                        }
                    }
                    self.current_dialog = None;
                }
                20 => {
                    if self.session.is_connected() {
                        GoiLenhGame::send(&self.session, GoiLenhGame::build_gohome(0));
                    }
                    self.current_dialog = None;
                }
                5 => {
                    if let Some(d) = self.current_dialog.as_ref().and_then(|dlg| dlg.auto_hpmp.clone()) {
                        self.game.auto_hp_pct = d.hp_pct;
                        self.game.auto_mp_pct = d.mp_pct;
                        self.game.auto_priority_large_first = d.priority_large_first;
                        self.game.auto_hpmp_enabled = true;
                        self.game.hud.auto_hpmp_active = true;
                        let before = self.game.skills.server_hotkey_bytes();
                        self.game.assign_auto_potion_hotkeys();
                        if self.game.skills.server_hotkey_bytes() != before {
                            self.save_hotkey_assignment();
                        }
                        self.save_auto_hpmp_settings();
                    }
                    self.current_dialog = None;
                }
                8 => {
                    let selected_name = self.current_dialog.as_ref().and_then(|dialog|
                        dialog.party_rows.get(dialog.id_select).map(|row| row.0.clone()));
                    let is_leader = self.game.social.party.as_ref()
                        .is_some_and(|party| party.name_main == self.game.player.main.name);
                    self.current_dialog = None;
                    let mut v = vec![
                        LenhGiaoDien::new("Chat nhóm", 77, 1, NoiNhanLenh::GameScreen),
                        LenhGiaoDien::new("Rời nhóm", 37, 5, NoiNhanLenh::GameScreen),
                    ];
                    if is_leader {
                        if let Some(name) = self.game.social.party.as_ref().and_then(|party| {
                            let selected = selected_name.as_deref()?;
                            party.members.iter().find(|member| !member.is_remove && member.name == selected && member.name != self.game.player.main.name)
                                .map(|member| member.name.clone())
                        }) {
                            let mut kick = LenhGiaoDien::new(&format!("Yêu cầu {name} rời nhóm"), 20000, 0, NoiNhanLenh::GameScreen);
                            kick.social_action = Some(crate::model::social::ThaoTacCongDong::PartyMember { name, choice: 2 });
                            v.insert(0, kick);
                        }
                        v.push(LenhGiaoDien::new("Giải tán nhóm", 77, 2, NoiNhanLenh::GameScreen));
                    }
                    self.menu2.start_at(
                        v,
                        "Chức năng",
                        self.w,
                        self.h,
                        self.h_command,
                        self.is_touch,
                        &self.fonts,
                        &self.text,
                    );
                }
                9 => {
                    if let Some(d) = self.current_dialog.as_ref().and_then(|dlg| dlg.auto_get_item.clone()) {
                        self.game.auto_item_color_filter = if d.item_color_filter == 5 {
                            -1
                        } else {
                            d.item_color_filter as i8
                        };
                        self.game.auto_potion_mode = d.potion_mode as i8;
                        self.game.auto_money_mode = d.money_mode as i8;
                        self.game.auto_get_item_enabled = true;
                        self.game.hud.auto_item_active = true;
                        self.save_auto_pickup_settings();
                    }
                    self.current_dialog = None;
                }
                24 => {
                    if self.session.is_connected() {
                        GoiLenhGame::send(&self.session, GoiLenhGame::build_set_pk(0));
                    } else {
                        self.game.player.type_pk = 0;
                        self.game.player.main.type_pk = 0;
                    }
                    self.current_dialog = None;
                }
                30 => {
                    // Reply to server dialog (`cmd -32`, `ReadMessenge.Dialog_server`)
                    if let Some((id_dlg, ty_dlg)) =
                        self.current_dialog.as_ref().and_then(|d| d.server_dialog_meta)
                    {
                        if self.session.is_connected() {
                            if !crate::managed_client::battlefield::remember_dialog_reply(self, id_dlg, ty_dlg, cmd.sub_index as i8) {
                                self.start_ok_dialog("Chưa lưu được trạng thái CT. Chưa gửi xác nhận; hãy thử lại sau.");
                                return;
                            }
                            let mut m = GoiTin::new_out(-32);
                            m.write_short(id_dlg);
                            m.write_byte(ty_dlg);
                            m.write_byte(cmd.sub_index as i8);
                            self.session.send_message(m);
                        }
                    }
                    self.current_dialog = None;
                }
                _ => self.current_dialog = None,
            },
            NoiNhanLenh::Menu2 => {
                if cmd.index_menu == 1 {
                    self.menu2.do_close_menu();
                }
            }
            NoiNhanLenh::LoginScreen => match cmd.index_menu {
                -1 => self.should_exit = true,
                0 => {
                    let u = self.login.tf_username.get_text().to_string();
                    let p = self.login.tf_password.get_text().to_string();
                    self.connect_and_login(u, p);
                }
                1 => self.connect_and_login("1".to_string(), "1".to_string()),
                2 => {
                    self.login.section = 0;
                    self.login.set_cmd_cap(&self.text, &self.sys, self.index_server, self.is_touch);
                    self.login.set_screen(self.h, self.is_touch);
                }
                3 => self.open_login_menu(),
                4 => {
                    let u = self.login.username.clone();
                    let p = self.login.password.clone();
                    self.connect_and_login(u, p);
                }
                5 => {
                    self.login.section = 1;
                    self.login.set_screen(self.h, self.is_touch);
                }
                6 => {
                    let mut scr = ManNhapMayChu::new(
                        self.w,
                        self.h,
                        self.h_command,
                        self.is_touch,
                        &self.sys,
                        &self.logo.server_list_source,
                        false,
                    );
                    scr.refresh_in_background(self.link_ip.clone());
                    self.list_ip = Some(scr);
                    self.current_screen = LoaiManHinh::ListIp;
                }
                7 => {
                    let url = if self.sys.is_indo_sv {
                        "http://ksatriaonline.indonaga.com/forum/app/index.php?for=event&do=changepass"
                    } else if self.index_server == 2 {
                        "http://forum.knightageonline.com/app/index.php?for=event&do=resetpass&lang=en"
                    } else if self.sys.is_usa_server {
                        "http://knightandmagic.com/forum/app/index.php?for=event&do=resetpass"
                    } else {
                        "http://forum.knightageonline.com/app/index.php?for=event&do=resetpass&lang=store"
                    };
                    self.current_dialog = Some(HopThongBao::new_download(
                        self.text.lienhe,
                        url,
                        self.w,
                        self.h,
                        self.h_command,
                        &self.fonts,
                        &self.text,
                    ));
                }
                8 => {
                    self.low_graphic = !self.low_graphic;
                    save_rms("isLowDevice", &[if self.low_graphic { 1 } else { 0 }]);
                    self.menu2.do_close_menu();
                }
                _ => {}
            },
            NoiNhanLenh::SelectChar => {
                if cmd.index_menu == 1 {
                    self.session.close();
                    self.show_login();
                }
            }
            NoiNhanLenh::CreateChar => match cmd.index_menu {
                0 => {
                    let req = if let Some(ref cc) = self.create_char {
                        let nm = cc.tf_name_char.get_text().to_string();
                        let ch = &cc.vec_default_char[cc.index_char.clamp(0, 3) as usize];
                        Some((nm, ch.clazz, ch.hair as i8, ch.eye_main as i8, ch.head as i8))
                    } else {
                        None
                    };
                    if let Some((nm, clazz, hair, eye, head)) = req {
                        if nm.chars().count() < 6 {
                            self.start_ok_dialog(self.text.name_min_6_char);
                        } else {
                            DichVuMang::create_char(&self.session, clazz, &nm, hair, eye, head);
                            self.start_wait_dialog(self.text.please_wait, None);
                        }
                    }
                }
                1 => {
                    if self.select_char.vec_select_char.is_empty() {
                        self.session.close();
                        self.show_login();
                    } else {
                        self.bg.init(self.w, self.h);
                        self.current_screen = LoaiManHinh::SelectChar;
                    }
                }
                10 => {
                    if let Some(ref mut cc) = self.create_char {
                        cc.next_class(1, &self.text);
                    }
                }
                11..=13 => {
                    if let Some(ref mut cc) = self.create_char {
                        cc.select_class = cmd.index_menu - 10;
                        cc.edit_char(1, &self.text);
                    }
                }
                _ => {}
            },
            NoiNhanLenh::GameScreen => {
                if cmd.index_menu == 1001 {
                    if let Some(phrase) = usize::try_from(cmd.sub_index).ok().and_then(|index| QUICK_CHAT_PHRASES.get(index)) {
                        self.menu2.do_close_menu();
                        let id = self.game.player.main.id;
                        self.game.add_player_chat_bubble(id, CAT_PLAYER, phrase, &self.fonts);
                        if self.session.is_connected() {
                            GoiLenhGame::send(&self.session, GoiLenhGame::build_chat_popup(phrase));
                        }
                    }
                    return;
                }
                if self.handle_phase4_menu_command(cmd) {
                    return;
                }
                match cmd.index_menu {
                20 => {
                    self.session.close();
                    self.show_login();
                }
                21 => self.should_exit = true,
                30 => {
                    if let Some(dm) = self.game.pending_dynamic_menu.take() {
                        GoiLenhGame::send(
                            &self.session,
                            GoiLenhGame::build_dynamic_menu(dm.npc_id, dm.menu_id, cmd.sub_index as i8),
                        );
                    }
                }
                _ => {}
                }
            }
            NoiNhanLenh::ListIpServer | NoiNhanLenh::None => {}
        }
    }

    pub fn update(&mut self) {
        self.update_with_guard(|_| true);
    }

    pub(crate) fn update_with_guard(&mut self, can_continue: impl FnOnce(&mut Self) -> bool) {
        self.game_tick = (self.game_tick + 1) % 10001;
        if self.game_tick % 5 == 0 {
            self.time_now = current_time_millis();
        }
        self.process_net_events();
        if !can_continue(self) {
            return;
        }
        self.expire_area_request(Instant::now());
        self.sync_party_dialog();
        self.update_relogin(current_time_millis());
        self.show_auto_login_summary();

        self.update_ghost_prompt(Instant::now());

        if self.captcha_monster_id.is_some() && self.pause_for_captcha() {
            return;
        }

        if let Some(mut dlg) = self.current_dialog.take() {
            dlg.update();
            if let Some(box_) = &mut dlg.open_box {
                box_.effects.set_arr_info_eff(self.game.effects.arr_info_eff.clone());
                if self.session.is_connected() {
                    let count = box_.effects.pending_eff_requests.len().min(8);
                    for id in box_.effects.pending_eff_requests.drain(..count) {
                        DichVuMang::load_image_data_part_char(&self.session, 110, id);
                    }
                }
            }
            let mut triggered = None;
            let mut member_menu = None;
            let mut inner_act = crate::ui::msg_dialog::ThaoTacHopThoai::None;
            for k in 0..self.key_pressed.len() {
                if self.key_pressed[k] {
                    self.key_pressed[k] = false;
                    let a = dlg.handle_key(k as u32);
                    if !matches!(a, crate::ui::msg_dialog::ThaoTacHopThoai::None) {
                        inner_act = a;
                    } else if k == 5 {
                        triggered = dlg.cmd_list.get(dlg.id_command).cloned();
                    }
                }
            }
            if triggered.is_none() {
                for cmd in &mut dlg.cmd_list {
                    if cmd.hit_test_update(
                        self.px,
                        self.py,
                        self.is_pointer_down,
                        self.is_pointer_move,
                        self.is_pointer_select,
                    ) {
                        triggered = Some(cmd.clone());
                        break;
                    }
                }
            }
            if triggered.is_none()
                && self.is_pointer_select
                && matches!(inner_act, crate::ui::msg_dialog::ThaoTacHopThoai::None)
            {
                inner_act = dlg.handle_pointer_select(self.px, self.py, &self.fonts, self.h_command);
            }
            match inner_act {
                crate::ui::msg_dialog::ThaoTacHopThoai::ToggleBuff { slot_idx } => {
                    if let Some(slot) = dlg.auto_buff_slots.get_mut(slot_idx) {
                        if slot.learned {
                            slot.enabled = !slot.enabled;
                            if slot_idx < 3 {
                                self.game.auto_buff_enabled[slot_idx] = slot.enabled;
                            }
                            self.game.hud.auto_buff_active = self.game.auto_buff_enabled.iter().any(|&b| b);
                            self.save_auto_buff_settings();
                        } else {
                            self.game.add_info_char("Chưa học kỹ năng này");
                        }
                    }
                }
                crate::ui::msg_dialog::ThaoTacHopThoai::SelectPartyMember { idx } => {
                    if let Some((name, _)) = dlg.party_rows.get(idx) {
                        if name != &self.game.player.main.name { member_menu = Some(name.clone()); }
                    }
                }
                crate::ui::msg_dialog::ThaoTacHopThoai::None => {}
            }
            self.current_dialog = Some(dlg);
            if let Some(name) = member_menu {
                self.current_dialog = None;
                self.open_social_menu(crate::model::social::MenuCongDong::PartyMember(name));
            } else if let Some(cmd) = triggered {
                self.perform_command(&cmd);
            }
            self.is_pointer_click = false;
            self.is_pointer_select = false;
            return;
        }

        if self.menu2.is_show_menu {
            self.menu2.update();
            // Handle NPC portrait dialogue mode (`isNPCMenu == 1`)
            if self.menu2.is_npc_menu == crate::ui::menu2::MENU_NPC {
                if (self.key_pressed[4] || self.key_pressed[2]) && !self.menu2.menu_items.is_empty() {
                    self.key_pressed[4] = false;
                    self.key_pressed[2] = false;
                    let cur = if self.menu2.menu_selected_item <= 0 {
                        self.menu2.menu_items.len() as i32 - 1
                    } else {
                        self.menu2.menu_selected_item - 1
                    };
                    self.menu2.menu_selected_item = cur;
                    for (i, it) in self.menu2.menu_items.iter_mut().enumerate() {
                        it.is_select = i as i32 == cur;
                    }
                } else if (self.key_pressed[6] || self.key_pressed[8]) && !self.menu2.menu_items.is_empty() {
                    self.key_pressed[6] = false;
                    self.key_pressed[8] = false;
                    let cur = (self.menu2.menu_selected_item + 1).max(0) % (self.menu2.menu_items.len() as i32);
                    self.menu2.menu_selected_item = cur;
                    for (i, it) in self.menu2.menu_items.iter_mut().enumerate() {
                        it.is_select = i as i32 == cur;
                    }
                }
                let mut triggered = None;
                for (index, cmd) in self.menu2.menu_items.iter_mut().enumerate() {
                    let clicked = cmd.hit_test_update(
                        self.px,
                        self.py,
                        self.is_pointer_down,
                        self.is_pointer_move,
                        self.is_pointer_select,
                    );
                    if !self.is_pointer_down && !self.is_pointer_move {
                        cmd.is_select = index as i32 == self.menu2.menu_selected_item;
                    }
                    if clicked {
                        triggered = Some(cmd.clone());
                        break;
                    }
                }
                if let Some(cmd) = triggered {
                    // If clicking "Tiếp" while RunWord is still typing, finish typing first (`MainQuest.java:107`)
                    if cmd.index_menu == 56 || cmd.index_menu == 57 {
                        if let Some(ref mut rw) = self.menu2.run_text {
                            if !rw.next_dlg_step() {
                                self.is_pointer_click = false;
                                self.is_pointer_select = false;
                                return;
                            }
                        }
                    }
                    self.menu2.do_close_menu();
                    self.perform_command(&cmd);
                    if let Some(req) = self.game.pending_menu_request.take() {
                        self.open_game_menu(req);
                    }
                } else if self.is_pointer_select {
                    let inside = self.px >= self.menu2.menu_x
                        && self.px <= self.menu2.menu_x + self.menu2.w
                        && self.py >= self.menu2.menu_y
                        && self.py <= self.menu2.menu_y + self.menu2.menu_h;
                    if inside {
                        if let Some(ref mut rw) = self.menu2.run_text {
                            let _ = rw.next_dlg_step();
                        }
                    } else if !self.menu2.disable_close {
                        self.menu2.do_close_menu();
                    }
                }
                self.is_pointer_click = false;
                self.is_pointer_select = false;
                return;
            }

            if let Some(ref mut c) = self.menu2.close_cmd {
                if c.hit_test_update(
                    self.px,
                    self.py,
                    self.is_pointer_down,
                    self.is_pointer_move,
                    self.is_pointer_select,
                ) {
                    self.menu2.do_close_menu();
                    self.is_pointer_select = false;
                    self.is_pointer_click = false;
                    return;
                }
            }
            // Up / Down arrow navigation inside Menu2
            if self.key_pressed[2] && !self.menu2.menu_items.is_empty() {
                self.key_pressed[2] = false;
                let cur = if self.menu2.menu_selected_item <= 0 {
                    self.menu2.menu_items.len() as i32 - 1
                } else {
                    self.menu2.menu_selected_item - 1
                };
                self.menu2.menu_selected_item = cur;
                let item_top = cur * self.menu2.menu_w;
                if item_top < self.menu2.cmx {
                    self.menu2.cmx = item_top.clamp(0, self.menu2.cmx_lim);
                } else if item_top + self.menu2.menu_w > self.menu2.cmx + self.menu2.menu_h - 8 {
                    self.menu2.cmx = (item_top + self.menu2.menu_w - (self.menu2.menu_h - 8)).clamp(0, self.menu2.cmx_lim);
                }
            } else if self.key_pressed[8] && !self.menu2.menu_items.is_empty() {
                self.key_pressed[8] = false;
                let cur = (self.menu2.menu_selected_item + 1) % (self.menu2.menu_items.len() as i32);
                self.menu2.menu_selected_item = cur;
                let item_top = cur * self.menu2.menu_w;
                if item_top + self.menu2.menu_w > self.menu2.cmx + self.menu2.menu_h - 8 {
                    self.menu2.cmx = (item_top + self.menu2.menu_w - (self.menu2.menu_h - 8)).clamp(0, self.menu2.cmx_lim);
                } else if item_top < self.menu2.cmx {
                    self.menu2.cmx = item_top.clamp(0, self.menu2.cmx_lim);
                }
            }
            // Touch/mouse drag scroll when Menu2 has more items than visible height (e.g. Khu 1..15)
            if self.is_pointer_move && self.menu2.cmx_lim > 0 {
                let dy = self.py_last - self.py;
                self.menu2.cmx = (self.menu2.cmx + dy).clamp(0, self.menu2.cmx_lim);
                self.py_last = self.py;
            }
            let row = self.menu2.normal_item_at(self.px, self.py);
            if self.is_pointer_down && !self.is_pointer_move {
                self.menu2.menu_selected_item = row.map_or(-1, |index| index as i32);
            }
            if self.is_pointer_select {
                if let Some(index) = row {
                    let item = self.menu2.menu_items[index].clone();
                    self.menu2.do_close_menu();
                    self.perform_command(&item);
                    if let Some(req) = self.game.pending_menu_request.take() {
                        self.open_game_menu(req);
                    }
                } else if !self.menu2.contains_list(self.px, self.py) && !self.menu2.is_sv {
                    self.menu2.do_close_menu();
                }
            }
            self.is_pointer_click = false;
            self.is_pointer_select = false;
            return;
        }

        match self.current_screen {
            LoaiManHinh::Logo => {
                if self.logo.update() {
                    self.show_login();
                }
            }
            LoaiManHinh::Login => self.update_login_screen(),
            LoaiManHinh::ListIp => self.update_list_ip_screen(),
            LoaiManHinh::SelectChar => self.update_select_char_screen(),
            LoaiManHinh::CreateChar => self.update_create_char_screen(),
            LoaiManHinh::LoadMap => {
                if self.load_screen.is_next_map {
                    self.current_screen = LoaiManHinh::Game;
                    DichVuMang::ok_change_map(&self.session);
                    DichVuMang::send_cmd_server(&self.session, 59);
                } else if self.load_screen.enter_time_ms > 0
                    && current_time_millis() - self.load_screen.enter_time_ms > 20_000
                {
                    self.load_screen.enter_time_ms = 0;
                    self.session.close();
                    self.show_login();
                    self.start_ok_dialog(self.text.disconnect);
                }
            }
            LoaiManHinh::Sailing => {
                self.bg.update_sky(self.w);
                let now = current_time_millis();
                if let Some(trip) = &mut self.ship_trip {
                    if self.session.is_connected() && now >= trip.next_arrival_request_ms {
                        self.session.send_message(crate::net::phase4_service::GoiLenhPhu::build_use_ship(trip.route));
                        let retry = if trip.speed_confirmed { SHIP_RETRY_MS } else { 20_000 };
                        trip.next_arrival_request_ms = now + retry;
                    }
                }
                if self.is_pointer_select && (self.px - self.w / 2).abs() <= 44
                    && (self.py - (self.h - 29)).abs() <= 15
                {
                    self.request_ship_speed(now);
                }
            }
            LoaiManHinh::Game => self.update_game_screen(),
        }

        self.is_pointer_click = false;
        self.is_pointer_select = false;
        self.show_auto_login_summary();
        self.is_pointer_release = false;
        self.key_pressed.fill(false);
    }

    fn update_login_screen(&mut self) {
        if self.login.section == 0 {
            if self.login.cmd_user_account.hit_test_update(
                self.px,
                self.py,
                self.is_pointer_down,
                self.is_pointer_move,
                self.is_pointer_select,
            ) {
                let cmd = self.login.cmd_user_account.clone();
                self.perform_command(&cmd);
            } else if self.login.cmd_choose_server.hit_test_update(
                self.px,
                self.py,
                self.is_pointer_down,
                self.is_pointer_move,
                self.is_pointer_select,
            ) {
                let cmd = self.login.cmd_choose_server.clone();
                self.perform_command(&cmd);
            }
        } else if self.login.section == 1 {
            self.login.tf_username.handle_pointer_select(
                self.px,
                self.py,
                self.is_pointer_select,
                self.w,
                self.h,
                self.h_command,
            );
            self.login.tf_password.handle_pointer_select(
                self.px,
                self.py,
                self.is_pointer_select,
                self.w,
                self.h,
                self.h_command,
            );
            if self.login.cmd_change_password.hit_test_update(
                self.px,
                self.py,
                self.is_pointer_down,
                self.is_pointer_move,
                self.is_pointer_select,
            ) {
                let cmd = self.login.cmd_change_password.clone();
                self.perform_command(&cmd);
            }
        }

        let mut triggered = None;
        for slot in [&mut self.login.left, &mut self.login.center, &mut self.login.right] {
            if let Some(ref mut cmd) = slot {
                if cmd.is_pos_cmd()
                    && cmd.hit_test_update(
                        self.px,
                        self.py,
                        self.is_pointer_down,
                        self.is_pointer_move,
                        self.is_pointer_select,
                    )
                {
                    triggered = Some(cmd.clone());
                    break;
                }
            }
        }
        if let Some(cmd) = triggered {
            self.perform_command(&cmd);
        }

        self.login.update(
            &mut self.bg,
            self.w,
            &self.text,
            &self.sys,
            self.index_server,
            self.is_touch,
            &self.fonts,
        );
    }

    fn update_list_ip_screen(&mut self) {
        if !self.is_pointer_down && !self.is_pointer_click && !self.is_pointer_select {
            if let Some(result) = self.list_ip.as_mut().and_then(ManNhapMayChu::take_refresh) {
                let ok = result.is_some_and(|raw| self.logo.apply_server_list(
                    &raw, false, &mut self.sys, &mut self.index_server, &mut self.port_server,
                    &mut self.lang_server, &mut self.is_vn_language, &mut self.text,
                ));
                if ok {
                    self.logo.server_list_source = "HTTP".into();
                }
                self.list_ip = Some(ManNhapMayChu::new(
                    self.w, self.h, self.h_command, self.is_touch, &self.sys, &self.logo.server_list_source, !ok,
                ));
            }
        }
        let mut picked = None;
        if let Some(ref mut scr) = self.list_ip {
            picked = scr.update(
                &mut self.key_pressed,
                &mut self.key_hold,
                self.px,
                self.py,
                self.is_pointer_down,
                &mut self.is_pointer_click,
                &mut self.bg,
                self.w,
            );
        }
        if let Some(idx) = picked {
            if self.session.is_connected() {
                self.session.close();
            }
            self.index_server = idx as i32;
            save_rms("isIndexServer", &[self.index_server as u8]);
            self.logo.save_selected_server(&self.sys, self.index_server);
            let prev_vn = self.is_vn_language;
            let lang = self.lang_server.get(self.index_server as usize).copied().unwrap_or(0);
            self.is_vn_language = lang == 0;
            self.text = if self.is_vn_language {
                ChuGiaoDien::vietnamese()
            } else {
                ChuGiaoDien::english()
            };
            self.login.set_logo_for_lang(self.is_vn_language, self.sys.is_ip_truc_tiep);
            self.login.set_caption_cmd(&self.text, &self.sys, self.index_server);
            self.show_login();
            if self.is_vn_language != prev_vn {
                self.start_ok_dialog(self.text.t_chang_sv);
            }
        }
    }

    fn update_select_char_screen(&mut self) {
        self.bg.update_sky(self.w);
        if self.managed_creation_pending {
            return;
        }
        if !self.select_char.is_select {
            if self.select_char.cmd_exit.hit_test_update(
                self.px,
                self.py,
                self.is_pointer_down,
                self.is_pointer_move,
                self.is_pointer_select,
            ) {
                let cmd = self.select_char.cmd_exit.clone();
                self.perform_command(&cmd);
                return;
            }
            if self.is_pointer_select {
                for i in 0..3 {
                    let sx = self.select_char.m_shadow[i][0];
                    let sy = self.select_char.m_shadow[i][1];
                    if self.px >= sx - 25 && self.px <= sx + 45 && self.py >= sy - 65 && self.py <= sy + 25 {
                        self.select_char.select_char = i as i32;
                        let act = self.select_char.start_select();
                        if let ThaoTacChonNick::OpenCreate(slot) = act {
                            self.create_char = Some(ManTaoNhanVat::new(
                                self.w,
                                self.h,
                                self.is_touch,
                                slot,
                                self.h_command,
                                &self.text,
                            ));
                            self.current_screen = LoaiManHinh::CreateChar;
                            return;
                        }
                        break;
                    }
                }
            }
        }
        if let Some(char_id) = self.select_char.update(self.w) {
            self.enter_game_with_character(char_id);
        }
    }

    pub(crate) fn enter_game_with_character(&mut self, char_id: i32) {
        self.chat_button_press = None;
        self.local_role = None;
        self.paid_area_until_ms = 0;
        self.wallet_ready = false;
        self.farm_materials = DongBoRotNguyenLieu::default();
        self.level_progress = None;
        self.selected_character_id = Some(char_id);
        self.login_reward_until = self.managed_auto_summary_suppressed
            .then(|| Instant::now() + LOGIN_REWARD_WINDOW);
        self.awaiting_server_hotkeys = false;
        self.reset_auto_settings_sync();
        DichVuMang::select_char(&self.session, 0, char_id);
        DichVuMang::save_rms_server(&self.session, 1, 2, None);
        DichVuMang::save_rms_server(&self.session, 1, 1, None);
        self.load_screen.is_next_map = false;
        self.load_screen.enter_time_ms = current_time_millis();
        self.current_screen = LoaiManHinh::LoadMap;
    }

    fn update_create_char_screen(&mut self) {
        self.bg.update_sky(self.w);
        let mut triggered = None;
        if let Some(ref mut cc) = self.create_char {
            cc.tf_name_char.handle_pointer_select(
                self.px,
                self.py,
                self.is_pointer_select,
                self.w,
                self.h,
                self.h_command,
            );
            for cmd in &mut cc.vec_cmd {
                if cmd.hit_test_update(
                    self.px,
                    self.py,
                    self.is_pointer_down,
                    self.is_pointer_move,
                    self.is_pointer_select,
                ) {
                    triggered = Some(cmd.clone());
                    break;
                }
            }
            if triggered.is_none()
                && cc.cmd_create.hit_test_update(
                    self.px,
                    self.py,
                    self.is_pointer_down,
                    self.is_pointer_move,
                    self.is_pointer_select,
                )
            {
                triggered = Some(cc.cmd_create.clone());
            } else if triggered.is_none()
                && cc.cmd_back.hit_test_update(
                    self.px,
                    self.py,
                    self.is_pointer_down,
                    self.is_pointer_move,
                    self.is_pointer_select,
                )
            {
                triggered = Some(cc.cmd_back.clone());
            }
            if self.key_pressed[4] {
                cc.next_class(-1, &self.text);
            } else if self.key_pressed[6] {
                cc.next_class(1, &self.text);
            }
            cc.update(&self.fonts);
        }
        if let Some(cmd) = triggered {
            self.perform_command(&cmd);
        }
    }

    pub(crate) fn scroll_preview_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        self.current_screen == LoaiManHinh::Game && self.current_dialog.is_none()
            && !self.menu2.is_show_menu && !self.game.input_dialog.is_show
            && !self.game.any_phase4_overlay_open() && self.game.tab_screen.scroll_preview_at(x, y, delta)
    }

    fn scroll_character_quest_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        use crate::screen::tab_screen::{TAB_INFO, TAB_QUEST};
        self.game.refresh_quest_detail(&self.fonts, &self.world_imgs);
        let tab = &self.game.tab_screen;
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some()
            || self.menu2.is_show_menu || self.game.input_dialog.is_show
            || self.game.any_phase4_overlay_open() || !tab.is_show || tab.is_shop_mode
        {
            return false;
        }
        if tab.contains_quest_detail(x, y) {
            return self.game.tab_screen.scroll_quest_detail_at(x, y, delta);
        }
        let (left, top, width, height) = match tab.select_tab {
            TAB_INFO => tab.character_info_rect(),
            TAB_QUEST => (tab.x_begin, tab.y_begin + 26, tab.w_black, tab.h_black - 26),
            _ => return false,
        };
        if !(left..left + width).contains(&x) || !(top..top + height).contains(&y) {
            return false;
        }
        if tab.select_tab == TAB_INFO { self.game.tab_screen.id_select = 4; }
        // Consume the event delta immediately, including a whole drag queued between ticks.
        self.game.tab_screen.scroll_by_clamped(delta, &self.game.player, &self.game.inven,
            &self.game.skills, self.game.social.party.is_some());
        true
    }

    fn scroll_social_list_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        if self.current_screen != LoaiManHinh::Game || self.current_dialog.is_some()
            || self.menu2.is_show_menu || self.game.input_dialog.is_show || self.game.info_other.is_show
        { return false; }
        let lottery = &mut self.game.lottery_screen;
        if lottery.is_show && lottery.section == 0 && x >= lottery.x && x < lottery.x + lottery.w && y >= lottery.y + 26 && y < lottery.y + lottery.h - 32 {
            lottery.scroll_rewards(delta); return true;
        }
        if self.game.server_list_screen.contains_body(x, y) {
            let social = &self.game.social;
            let len = if social.server_list_kind == 0 && social.server_list_entries.is_empty() {
                social.friends.len()
            } else { social.server_list_entries.len() };
            self.game.server_list_screen.scroll_by(delta, len);
            return true;
        }
        if !self.game.server_list_screen.is_show && !self.game.lottery_screen.is_show
            && self.game.event_screen.contains_body(x, y)
        {
            self.game.event_screen.scroll_by(delta, self.game.social.events.len());
            return true;
        }
        false
    }

    pub fn on_scroll(&mut self, delta_px: i32) {
        if let Some(dialog) = self.current_dialog.as_mut() {
            dialog.scroll_text(delta_px);
        } else if self.current_screen == LoaiManHinh::Game && self.game.input_dialog.is_show {
            if !self.menu2.is_show_menu && self.game.input_dialog.contains_body(self.px, self.py) {
                self.game.input_dialog.scroll_by(delta_px);
            }
        } else if self.menu2.is_show_menu {
            self.menu2.scroll(delta_px);
        } else if self.current_screen == LoaiManHinh::Game && self.game.msg_chat.is_show && !self.game.any_phase4_overlay_open() {
            if self.game.msg_chat.contains_body(self.px, self.py) { self.game.msg_chat.scroll_by(delta_px); }
        } else if self.quick_menu_accepts_scroll() {
            self.game.hud.scroll_quick_menu(delta_px);
        } else if self.scroll_forge_info_at(self.px, self.py, delta_px) {
        } else if self.current_screen == LoaiManHinh::Game && self.game.info_other.is_show {
            if self.inspection_details_accept_input() {
                self.game.info_other.scroll_details(delta_px, &self.fonts, &self.game.inven);
            }
        } else if self.current_screen == LoaiManHinh::Game && (self.game.server_list_screen.is_show || self.game.event_screen.is_show || self.game.lottery_screen.is_show) {
            // Wheel events have a cursor position; keep scrolling inside the visible list body.
            self.scroll_social_list_at(self.px, self.py, delta_px);
        } else if self.current_screen == LoaiManHinh::Game && self.game.buy_sell_screen.is_show {
            if let Some(details) = self.game.buy_sell_screen.details.as_mut().filter(|d| d.contains(self.px, self.py)) {
                details.scroll_by(delta_px); return;
            }
            if self.current_dialog.is_none() && !self.game.input_dialog.is_show
                && self.game.social.trade.type_lock < 1
            {
                self.game.buy_sell_screen.scroll_inventory(delta_px, self.game.inven.inventory.len());
            }
        } else if self.current_screen == LoaiManHinh::Game && self.game.tab_screen.is_show {
            self.game.refresh_quest_detail(&self.fonts, &self.world_imgs);
            if self.game.tab_screen.scroll_quest_detail_at(self.px, self.py, delta_px) { return; }
            self.game.tab_screen.scroll_by_clamped(
                delta_px,
                &self.game.player,
                &self.game.inven,
                &self.game.skills,
                self.game.social.party.is_some(),
            );
        }
    }

    pub fn on_horizontal_scroll(&mut self, delta_px: i32) -> bool {
        if self.quick_menu_accepts_scroll() {
            self.game.hud.scroll_quick_menu(delta_px);
            true
        } else {
            false
        }
    }

    fn update_game_screen(&mut self) {
        let overlay_active =
            self.game.tab_screen.is_show
                || self.game.msg_chat.is_show
                || self.game.chat_bar.is_show
                || self.game.any_phase4_overlay_open();
        if overlay_active {
            if self.is_pointer_move && self.game.buy_sell_screen.is_show {
                if let Some(details) = self.game.buy_sell_screen.details.as_mut().filter(|d| d.contains(self.px_press, self.py_press)) {
                    details.scroll_by(self.py_last - self.py); self.py_last = self.py;
                    self.is_pointer_select = false;
                } else if self.current_dialog.is_none() && !self.game.input_dialog.is_show
                    && self.game.social.trade.type_lock < 1
                    && self.game.buy_sell_screen.contains_inventory(self.px_press, self.py_press)
                {
                    let dy = self.py_last - self.py;
                    self.game.buy_sell_screen.scroll_inventory(dy, self.game.inven.inventory.len());
                    self.py_last = self.py;
                }
            } else if self.is_pointer_move && self.game.tab_screen.is_show {
                let dy = self.py_last - self.py;
                if dy.abs() > 1 {
                    self.game.tab_screen.scroll_by_clamped(
                        dy,
                        &self.game.player,
                        &self.game.inven,
                        &self.game.skills,
                        self.game.social.party.is_some(),
                    );
                    self.py_last = self.py;
                }
            }
            for k in 0..self.key_pressed.len() {
                if self.key_pressed[k] {
                    if self.game.any_phase4_overlay_open() {
                        let _ = self.game.handle_phase4_key(k as u32, Some(&self.session), &self.fonts, self.w, self.h);
                    } else if self.game.tab_screen.is_show {
                        let act = self.game.tab_screen.handle_key(k as u32, &self.game.inven);
                        let mut touch_flag = self.is_touch;
                        match self.game.apply_tab_action(act, Some(&self.session), &mut touch_flag) {
                            ThaoTacTab::Logout => {
                                self.session.close();
                                self.show_login();
                                return;
                            }
                            ThaoTacTab::OpenMiniMap => self.game.mini_full.open(&self.load_map, self.w, self.h),
                            _ => {}
                        }
                        self.is_touch = touch_flag;
                        if let Some(txt) = self.game.pending_dialog_text.take() {
                            self.start_ok_dialog(&txt);
                        }
                    } else if self.game.msg_chat.is_show {
                        if let ThaoTacChat::SendTabChat { channel, message } =
                            self.game.msg_chat.handle_key(k as u32, &self.fonts)
                        {
                            GoiLenhGame::send(&self.session, GoiLenhGame::build_chat_tab(&channel, &message));
                        }
                    }
                    self.key_pressed[k] = false;
                }
            }
        } else {
            let mut effective_hold = self.key_hold;
            if self.current_dialog.is_none() && !self.menu2.is_show_menu {
                self.game.hud.update_quick_hover(
                    self.px,
                    self.py,
                    self.is_pointer_down && !self.is_pointer_move,
                );
                if let Some(dpad_key) = self.game.hud.update_dpad_hold(self.px, self.py, self.is_pointer_down) {
                    if dpad_key > 0 && dpad_key < effective_hold.len() {
                        effective_hold[dpad_key] = true;
                    }
                    self.is_pointer_select = false;
                }
                if effective_hold[2] || effective_hold[4] || effective_hold[6] || effective_hold[8] {
                    self.game.request_manual_movement();
                    if self.game.block_store_movement() {
                        for key in [2, 4, 6, 8] { effective_hold[key] = false; }
                    }
                }
                self.game
                    .player
                    .update_key(&effective_hold, &self.world_imgs.mount_templates);
            }
        }
        if self.is_pointer_move {
            self.game.world_map.handle_pointer_drag(self.px, self.py);
        }
        if self.is_pointer_release {
            self.game.world_map.handle_pointer_up();
        }
        if self.is_pointer_select {
            let mut touch_flag = self.is_touch;
            let hotkey_page = self.game.skills.level_tab;
            let opt = self.game.handle_pointer_overlay_or_world(
                self.px,
                self.py,
                &self.load_map,
                self.w,
                self.h,
                Some(&self.session),
                &self.fonts,
                &mut touch_flag,
            );
            if self.game.skills.level_tab != hotkey_page {
                self.save_hotkey_layout();
            }
            self.is_touch = touch_flag;
            if let Some(ThaoTacTab::Logout) = opt {
                self.session.close();
                self.show_login();
                return;
            }
            if let Some(txt) = self.game.pending_dialog_text.take() {
                self.start_ok_dialog(&txt);
            }
        }
        self.save_changed_touch_layout();
        self.game.update(
            &self.load_map,
            &self.world_imgs.mount_templates,
            Some(&self.session),
            self.w,
            self.h,
            self.low_graphic,
            &self.fonts,
            self.game_tick,
        );
        if let Some(txt) = self.game.pending_dialog_text.take() {
            self.start_ok_dialog(&txt);
        }
        if let Some(req) = self.game.pending_menu_request.take() {
            self.open_game_menu(req);
        }
        self.game.clear_invalid_focus();
        // Periodically keep alive or sync target info when needed
        if let Some((fid, ftype)) = self.game.obj_focus {
            if let Some(t) = self.game.vec_players.iter().find(|o| o.id == fid && o.type_object == ftype) {
                let auto_monster = self.game.auto_fire_engaged() && ftype == CAT_MONSTER;
                let hunting_target = matches!(self.game.managed_quest_target,
                    Some(MucTieuNhiemVu::Boss { id, .. }) if (id, CAT_MONSTER) == (fid, ftype));
                if !auto_monster && !hunting_target && distance(t.x, t.y, self.game.player.main.x, self.game.player.main.y) > 220 {
                    self.game.obj_focus = None;
                }
            }
        }
        let _ = AC_STAND;
        let _ = AC_FIRE;
    }

    pub fn paint(&mut self, g: &mut DoHoa) {
        self.game.hud.chat_hold_elapsed_ms = self.chat_button_press.as_ref()
            .filter(|press| !press.cancelled && self.is_pointer_down && self.chat_button_accepts_input())
            .map(|press| current_time_millis().saturating_sub(press.started_at_ms).max(0));
        g.reset_trans();
        match self.current_screen {
            LoaiManHinh::Logo => self.logo.paint(g, self.w, self.h),
            LoaiManHinh::Login => {
                let show_bottom = self.current_dialog.is_none() && !self.menu2.is_show_menu;
                let paint_logo = !self.menu2.is_show_menu;
                self.login.paint(
                    g,
                    &mut self.bg,
                    &self.assets,
                    &self.fonts,
                    &self.sys,
                    self.w,
                    self.h,
                    self.w_command,
                    self.h_command,
                    self.low_graphic,
                    self.is_touch,
                    paint_logo,
                    show_bottom,
                );
            }
            LoaiManHinh::ListIp => {
                if let Some(ref scr) = self.list_ip {
                    scr.paint(
                        g,
                        &mut self.bg,
                        &self.assets,
                        &self.fonts,
                        &self.text,
                        self.w,
                        self.h,
                        self.h_command,
                        self.low_graphic,
                    );
                }
            }
            LoaiManHinh::SelectChar => {
                let sv_name = self.current_server_name();
                self.select_char.paint(
                    g,
                    &mut self.bg,
                    self.login.logo.as_ref(),
                    &self.assets,
                    &self.fonts,
                    &mut self.parts,
                    &mut self.world_imgs,
                    Some(&self.session),
                    &self.text,
                    &sv_name,
                    self.w,
                    self.h,
                    self.game_tick,
                    self.low_graphic,
                );
            }
            LoaiManHinh::CreateChar => {
                if let Some(ref mut cc) = self.create_char {
                    cc.paint(
                        g,
                        &mut self.bg,
                        &self.assets,
                        &self.fonts,
                        &mut self.parts,
                        &mut self.world_imgs,
                        Some(&self.session),
                        &self.text,
                        self.w,
                        self.h,
                        self.h_command,
                        self.game_tick,
                        self.low_graphic,
                        self.is_touch,
                    );
                }
            }
            LoaiManHinh::LoadMap => {
                self.load_screen.paint(
                    g,
                    self.login.logo.as_ref(),
                    &self.assets,
                    &self.fonts,
                    self.w,
                    self.h,
                    self.game_tick,
                );
            }
            LoaiManHinh::Sailing => {
                use crate::clib::m_font::ALIGN_CENTER;
                use crate::clib::m_graphics::{HCENTER, VCENTER};
                self.bg.paint(g, self.w, self.h);
                if let Some(trip) = &self.ship_trip {
                    let now = current_time_millis();
                    let left = (trip.end_ms - now).max(0);
                    let title = if left > 0 {
                        format!("Đang đi tàu  {}:{:02}", (left / 1000) / 60, (left / 1000) % 60)
                    } else {
                        "Đang cập bến…".into()
                    };
                    self.fonts.tahoma_7b_white.draw_string(g, &title, self.w / 2, 25, ALIGN_CENTER, false);
                    if trip.wait_notice_until_ms > now {
                        let notice = if self.is_vn_language { "Xin chờ…" } else { self.text.please_wait };
                        self.fonts.tahoma_7_white.draw_string(g, notice, self.w / 2, 41, ALIGN_CENTER, false);
                    }
                    if left > 10_000 && !trip.speed_confirmed && trip.speed_attempts < SHIP_SPEED_ATTEMPTS {
                        self.assets.fra_button.draw_frame(0, self.w / 2, self.h - 29, 0, HCENTER | VCENTER, g);
                        self.fonts.tahoma_7b_white.draw_string(g, "Tăng tốc", self.w / 2, self.h - 35, ALIGN_CENTER, false);
                    }
                }
            }
            LoaiManHinh::Game => {
                let hide_ptrs = self.menu2.is_show_menu || self.current_dialog.is_some();
                self.game.paint(
                    g,
                    &mut self.load_map,
                    &self.assets,
                    &self.fonts,
                    &mut self.parts,
                    &mut self.world_imgs,
                    Some(&self.session),
                    self.w,
                    self.h,
                    self.game_tick,
                    self.low_graphic,
                    hide_ptrs,
                );
                if self.captcha_active() && !hide_ptrs && !self.game.tab_screen.is_show
                    && !self.game.msg_chat.is_show && !self.game.chat_bar.is_show
                    && !self.game.any_phase4_overlay_open()
                {
                    let camera = &self.game.camera_main;
                    if let Some(ghost) = self.game.vec_players.iter().find(|actor| {
                        Some(actor.id) == self.captcha_monster_id && Self::live_ghost(actor)
                    }) {
                        self.ghost_prompt.paint_above(
                            g, &self.fonts, ghost.x - camera.x_cam,
                            ghost.overhead_y() - camera.y_cam - 20,
                        );
                    }
                }
            }
        }
        if let Some(ref dlg) = self.current_dialog {
            dlg.paint(
                g,
                &self.assets,
                &self.fonts,
                &mut self.game.skills,
                &mut self.game.inven,
                self.w,
                self.h_command,
                self.low_graphic,
                self.is_touch,
                self.game_tick as u32,
            );
        } else if self.menu2.is_show_menu {
            let big_ava_img = if self.menu2.is_npc_menu == crate::ui::menu2::MENU_NPC
                && self.menu2.npc_big_avatar >= 0
            {
                self.world_imgs
                    .get_npc_img(self.menu2.npc_big_avatar, Some(&self.session))
                    .cloned()
            } else {
                None
            };
            self.menu2.paint(
                g,
                &self.assets,
                &self.fonts,
                big_ava_img.as_ref(),
                self.h_command,
                self.low_graphic,
                self.is_touch,
            );
            self.menu2.paint_item_sockets(g, &mut self.game.inven);
            if let Some(profile) = &self.menu2.pet_profile {
                let sprite_id = profile.stats.sprite_id;
                if self.world_imgs.get_pet_img(sprite_id, Some(&self.session)).is_some() {
                    if let Some(image) = self.world_imgs.pet.get(&sprite_id).and_then(|slot| slot.img.as_ref()) {
                        let animation = self.world_imgs.pet_animations.get(&sprite_id).and_then(Option::as_ref);
                        self.menu2.paint_pet_profile_sprite(g, &self.assets, image, animation, self.game_tick as i32);
                    }
                }
            }
            if let Some((id, _)) = &self.menu2.player_header {
                if let Some(target) = self.game.vec_players.iter()
                    .find(|target| target.id == *id && target.type_object == CAT_PLAYER && !target.is_npc_actor())
                {
                    let (x, y, w, h) = self.menu2.player_portrait_rect();
                    g.save_canvas();
                    g.set_clip(x, y, w, h);
                    target.paint_show_player(g, &self.assets, &mut self.parts, Some(&self.session),
                        x + w / 2, y + h + 12, 0, self.game_tick as i32);
                    g.restore_canvas();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::m_image::read_jar_resource;
    use crate::screen::game_screen::LoaiMenuGame;

    #[test]
    fn captcha_pauses_game_actions_until_the_server_removes_the_ghost() {
        let mut canvas = KhungGame::with_server_discovery(300, 300, false);
        canvas.load_demo_map();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let id = 309;
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(id, 1, 3, "Ma".into(), 100, 100, 10, 1));
        assert!(!canvas.captcha_active());

        let mut info = GoiTin::new_out(7);
        info.write_short(id as i16);
        info.write_byte(1);
        info.write_short(100);
        info.write_short(100);
        info.write_int(10);
        info.write_int(10);
        info.write_byte(0);
        info.write_int(-3);
        info.write_utf("");
        info.write_short(-1);
        canvas.handle_server_message(info);
        assert!(canvas.captcha_active());
        canvas.key_hold[2] = true;
        canvas.is_pointer_select = true;
        canvas.update();
        assert!(!canvas.key_hold[2]);
        assert!(!canvas.is_pointer_select);
        let request = sent.try_recv().expect("show the original image for manual entry");
        assert_eq!(request.command, -51);
        assert_eq!(request.reader().read_short(), Some(CAPTCHA_IMAGE_ID));
        assert!(sent.try_recv().is_err());

        let mut removed = GoiTin::new_out(90);
        removed.write_byte(CAT_MONSTER);
        removed.write_short(id as i16);
        canvas.handle_server_message(removed);
        assert!(!canvas.captcha_active());
        canvas.update();
        assert_eq!(canvas.captcha_monster_id, None);
    }

    #[test]
    fn pet_attack_applies_damage_remaining_hp_and_owner_vitals_in_java_order() {
        for local in [true, false] {
            let mut canvas = KhungGame::new(300, 300);
            canvas.game.player.main.id = 1;
            canvas.game.player.main.hp = 123;
            canvas.game.player.main.mp = 45;
            let owner_id = if local { 1 } else { 77 };
            if !local {
                canvas.game.add_or_update_object(DoiTuongGame::new_player(77, CAT_PLAYER, "Owner", 70, 80));
            }
            canvas.game.add_or_update_object(DoiTuongGame::new_monster(900, 1, 0, "Target".into(), 150, 100, 1000, 1));
            let mut packet = GoiTin::new_out(84);
            packet.write_byte(0); packet.write_short(owner_id); packet.write_byte(CAT_MONSTER); packet.write_byte(2);
            packet.write_short(999); packet.write_int(60); packet.write_int(940); // Target outside the scene.
            packet.write_short(900); packet.write_int(50); packet.write_int(950);
            packet.write_int(500); packet.write_int(300); // Owner HP/MP even when its pet is absent.
            canvas.handle_server_message(packet);
            assert_eq!(canvas.game.find_object_mut(900, CAT_MONSTER).unwrap().hp, 950);
            assert_eq!(canvas.game.effects.numbers.last().unwrap().str_content, "-50");
            let owner = if local { &canvas.game.player.main }
                else { canvas.game.find_object_mut(77, CAT_PLAYER).unwrap() };
            assert_eq!((owner.hp, owner.mp), (500, 300));
            if !local { assert_eq!((canvas.game.player.main.hp, canvas.game.player.main.mp), (123, 45)); }
        }
    }

    #[test]
    fn store_announcements_bind_the_seller_and_invalidate_stale_menu_actions() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        for (id, name) in [(-12, "Người bán"), (22, "Người khác")] {
            canvas.game.add_or_update_object(DoiTuongGame::new_player(id, CAT_PLAYER, name, 50, 50));
        }
        canvas.open_game_menu(LoaiMenuGame::PlayerContext { id: -12, name: "Người bán".into() });
        assert!(!canvas.menu2.menu_items.iter().any(|cmd| cmd.store_seller_id.is_some()));
        let mut opened = GoiTin::new_out(-102);
        opened.write_byte(1);
        opened.write_short(-12);
        opened.write_utf(""); // Empty slogans still represent an open store in Java.
        canvas.handle_server_message(opened.clone());
        canvas.game.add_or_update_object(DoiTuongGame::new_player(-12, CAT_PLAYER, "Người bán", 60, 60));
        canvas.open_game_menu(LoaiMenuGame::PlayerContext { id: -12, name: "Người bán".into() });
        let view = canvas.menu2.menu_items.iter().find(|cmd| cmd.store_seller_id.is_some()).unwrap().clone();
        assert_eq!(view.caption, "Xem gian hàng");
        canvas.game.obj_focus = Some((22, CAT_PLAYER));
        canvas.perform_command(&view);
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (-102, vec![1, 255, 244]));
        assert!(!canvas.game.inven.own_store_open);

        let mut closed = GoiTin::new_out(-102);
        closed.write_byte(2);
        closed.write_short(-12);
        canvas.handle_server_message(closed);
        canvas.perform_command(&view);
        assert!(sent.try_recv().is_err());
        assert!(canvas.game.player_store_request(-12, "Người bán").is_none());
        canvas.handle_server_message(opened.clone());
        canvas.game.add_or_update_object(DoiTuongGame::new_player(-12, CAT_PLAYER, "Tên mới", 60, 60));
        canvas.perform_command(&view);
        assert!(sent.try_recv().is_err());
        assert!(canvas.game.player_store_request(-12, "Tên mới").is_none());
        canvas.handle_server_message(opened.clone());
        canvas.game.vec_players[0].is_remove = true;
        canvas.perform_command(&view);
        assert!(sent.try_recv().is_err());
        canvas.game.remove_change_map();
        canvas.game.add_or_update_object(DoiTuongGame::new_player(-12, CAT_PLAYER, "Người bán", 50, 50));
        assert!(canvas.game.player_store_request(-12, "Người bán").is_none());
        opened.data.pop(); // Truncated UTF must not create a selling flag.
        canvas.handle_server_message(opened);
        assert!(canvas.game.player_store_request(-12, "Người bán").is_none());

        let mut advertised = GoiTin::new_out(-102);
        advertised.write_byte(1);
        advertised.write_short(-12);
        advertised.write_utf("Bán đá nâng cấp");
        canvas.handle_server_message(advertised);
        let seller = &mut canvas.game.vec_players[0];
        seller.x += 20;
        let initial_timeout = seller.store_popup.as_ref().unwrap().time_off;
        for _ in 0..200 {
            seller.update_store_popup();
        }
        let popup = seller.store_popup.as_ref().unwrap();
        assert_eq!(popup.lines.join(" "), "Bán đá nâng cấp");
        assert_eq!((popup.x, popup.y, popup.dy), (seller.x, seller.overhead_y() - 30, 0));
        assert_eq!(popup.time_off, initial_timeout);
        let mut closed = GoiTin::new_out(-102);
        closed.write_byte(2);
        closed.write_short(-12);
        canvas.handle_server_message(closed);
        assert!(canvas.game.vec_players[0].store_popup.is_none());
    }

    #[test]
    fn controls_layout_draws_and_clicks_only_the_active_java_buttons() {
        use crate::screen::hud::ThaoTacHud;
        for (w, h) in [(300, 300), (420, 380)] {
            let mut canvas = KhungGame::new(w, h);
            canvas.load_demo_map();
            let hud = &mut canvas.game.hud;
            assert_eq!(hud.update_dpad_hold(30, h - 55, true), Some(4));
            assert_eq!(hud.handle_pointer(w - 22, h - 170, 111), ThaoTacHud::NextFocus);
            hud.set_touch_layout(true);
            assert!(hud.is_touch_controls, "TabConfig changes isLevelPoint, not device touch capability");
            assert_eq!(hud.update_dpad_hold(30, h - 55, true), None);
            assert!(!hud.is_in_touch_pad_zone(30, h - 55));
            for point in [(w - 22, h - 170), (w - 35, h - 50), (30, h - 55)] {
                assert_eq!(hud.handle_pointer(point.0, point.1, 111), ThaoTacHud::None,
                    "hidden target/orb/dpad must not accept a click");
            }
            // Java loadImagePointer + paintKillPlayer: 32px spacing, first center w-181, h-18.
            for slot in 0..5 {
                assert_eq!(hud.handle_pointer(w - 181 + slot * 32, h - 18, 111),
                    ThaoTacHud::AttackOrHotkey(slot as usize));
            }
            assert_eq!(hud.handle_pointer(w - 22, h - 26, 111), ThaoTacHud::ToggleHotkeyTab);
            assert!(hud.contains_chat_button(13, 78));
            let mut frame = DoHoa::new(w, h);
            frame.set_color(0x123456); frame.fill_rect(0, 0, w, h, false);
            hud.paint(&mut frame, &canvas.assets, &canvas.fonts, &mut canvas.game.skills,
                &mut canvas.game.inven, 0, false, 111, false);
            for y in h - 120..h - 35 {
                for x in w - 110..w {
                    assert_eq!(frame.buffer[(y * w + x) as usize], 0x123456,
                        "the old radial controls must disappear in row mode");
                }
            }
            for y in h - 95..h - 25 {
                for x in 15..95 {
                    assert_eq!(frame.buffer[(y * w + x) as usize], 0x123456,
                        "the hidden dpad must not render");
                }
            }
            if let Ok(directory) = std::env::var("KNIGHT_CONTROLS_QA_DIR") {
                for (name, touch, row) in [("row", true, true), ("radial", true, false), ("keypad", false, false)] {
                    canvas.game.hud.is_touch_controls = touch;
                    canvas.is_touch = touch;
                    canvas.game.hud.set_touch_layout(row);
                    canvas.paint(&mut frame);
                    save_test_png(&frame, &std::path::Path::new(&directory)
                        .join(format!("controls-{name}-{w}x{h}.png")).to_string_lossy());
                }
            }
        }
    }

    #[test]
    fn controls_quick_menu_changes_layout_saves_slot_four_and_keeps_touch_and_chat() {
        let mut canvas = auto_settings_fixture(160_001, "controls-layout-save.invalid");
        canvas.load_demo_map();
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.awaiting_server_auto_info = true;
        canvas.handle_server_message(auto_info_rms_packet(&[0, 0, 91, 92]));
        for enabled in [true, false] {
            canvas.game.hud.show_quick_menu = true;
            canvas.game.hud.scroll_quick_menu(10_000);
            let entries = canvas.game.hud.quick_menu_entries();
            let index = entries.iter().position(|entry| entry.2 == 9).unwrap();
            let (x, y, cell, visible) = canvas.game.hud.quick_bar_geometry();
            let x = x + (index - (entries.len() - visible)) as i32 * cell + cell / 2;
            canvas.pointer_pressed(x, y + cell / 2);
            canvas.pointer_released(x, y + cell / 2);
            canvas.update();
            assert_eq!(canvas.game.hud.is_level_point, enabled);
            assert!(canvas.is_touch && canvas.game.hud.is_touch_controls);
            let packets: Vec<_> = sent.try_iter().filter(|packet| packet.command == 55).collect();
            assert_eq!(packets.len(), 1, "save once per layout change");
            assert_eq!(packets[0].data, [0, 4, 0, 4, u8::from(enabled), 0, 91, 92]);
        }
        canvas.game.apply_tab_action(ThaoTacTab::ToggleTouchMode, None, &mut canvas.is_touch);
        canvas.update_game_screen();
        assert!(canvas.game.hud.is_level_point && canvas.is_touch);
        let mut reopened = auto_settings_fixture(160_001, "controls-layout-save.invalid");
        reopened.restore_auto_info_settings();
        assert!(reopened.game.hud.is_level_point);
        assert_eq!(reopened.current_auto_info_bytes(), [1, 0, 91, 92]);
        sent.try_iter().for_each(drop);
        canvas.pointer_pressed(13, 78);
        canvas.chat_button_press.as_mut().unwrap().started_at_ms -= 600;
        canvas.pointer_released(13, 78);
        canvas.update();
        assert!(canvas.menu2.is_show_menu && canvas.menu2.name_menu == "Chat");
        assert!(sent.try_iter().all(|packet| packet.command != 27), "opening Quick Chat must not send");
    }

    #[test]
    fn controls_layout_edit_merges_late_server_visibility_and_preserves_extensions() {
        let mut canvas = auto_settings_fixture(160_002, "controls-layout-late.invalid");
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.restore_auto_info_settings();
        assert_eq!(sent.try_recv().unwrap().data, [1, 4, 0, 0]);
        canvas.game.hud.set_touch_layout(true);
        canvas.save_changed_touch_layout();
        assert!(sent.try_recv().is_err(), "wait for server extensions before saving");
        canvas.handle_server_message(auto_info_rms_packet(&[0, 0, 77]));
        assert!(canvas.game.hud.is_level_point, "late reply must not undo the user's new layout");
        assert!(!canvas.game.hud.is_show_info_auto, "unmodified visibility follows the server");
        assert_eq!(sent.try_recv().unwrap().data, [0, 4, 0, 3, 1, 0, 77]);
        canvas.game.hud.set_touch_layout(false);
        canvas.save_changed_touch_layout();
        assert_eq!(sent.try_recv().unwrap().data, [0, 4, 0, 3, 0, 0, 77]);
        canvas.handle_server_message(auto_info_rms_packet(&[1, 1, 88]));
        assert!(!canvas.game.hud.is_level_point && sent.try_recv().is_err());
        canvas.enter_game_with_character(160_003);
        assert!(!canvas.game.hud.is_level_point && !canvas.auto_touch_layout_dirty);
    }

    fn auto_rms_packet(bytes: &[u8]) -> GoiTin {
        let mut packet = GoiTin::new_out(55);
        packet.write_byte(3);
        packet.write_short(bytes.len() as i16);
        packet.data.extend_from_slice(bytes);
        packet
    }

    fn auto_settings_fixture(id: i32, host: &str) -> KhungGame {
        let mut canvas = KhungGame::new(300, 300);
        canvas.sys.list_server[canvas.index_server as usize].host = host.into();
        canvas.enter_game_with_character(id);
        canvas
    }

    #[test]
    fn quick_chat_short_tap_types_and_long_release_opens_without_sending() {
        let press = BamNutChat { started_at_ms: 1_000, cancelled: false };
        assert!(!press.is_long_press(1_500));
        assert!(press.is_long_press(1_501));
        for (w, h) in [(300, 300), (420, 380)] {
            let mut canvas = KhungGame::new(w, h);
            canvas.load_demo_map();
            let (session, sent) = PhienMang::recording(); canvas.session = session;
            let [left, top] = canvas.game.hud.m_pos_other[1];
            let (x, y) = (left + 5, top + 5);
            canvas.pointer_pressed(x, y);
            canvas.pointer_released(x, y);
            canvas.update();
            assert!(canvas.game.chat_bar.is_show && !canvas.menu2.is_show_menu);
            canvas.game.chat_bar.is_show = false;
            canvas.pointer_pressed(x, y);
            canvas.chat_button_press.as_mut().unwrap().started_at_ms -= 600;
            canvas.pointer_released(x, y);
            canvas.update();
            assert!(canvas.menu2.is_show_menu && !canvas.game.chat_bar.is_show);
            assert_eq!(canvas.menu2.name_menu, "Chat");
            assert!(canvas.menu2.left_aligned_items);
            assert_eq!(canvas.menu2.menu_items.len(), 20);
            assert_eq!(canvas.menu2.menu_items[0].caption, "Cướp CMM");
            assert_eq!(canvas.menu2.menu_items[1].caption, "Cút");
            assert_eq!(canvas.menu2.menu_items[2].caption, "muahahaha!!!");
            assert_eq!(canvas.menu2.menu_items[19].caption, "Cứu tôi với HELP!!");
            assert!(sent.try_iter().all(|packet| packet.command != 27), "opening must not send a phrase");
            if let Ok(directory) = std::env::var("KNIGHT_QUICK_CHAT_QA_DIR") {
                let mut frame = DoHoa::new(w, h); canvas.paint(&mut frame);
                save_test_png(&frame, &std::path::Path::new(&directory)
                    .join(format!("quick-chat-{w}x{h}.png")).to_string_lossy());
            }
            canvas.open_game_menu(crate::screen::game_screen::LoaiMenuGame::MainMenu);
            assert!(!canvas.menu2.left_aligned_items, "quick-chat styling must not leak to other menus");
        }
    }

    #[test]
    fn quick_chat_selection_sends_the_exact_first_second_and_last_phrase_once() {
        for index in [0, 1, 19] {
            let mut canvas = KhungGame::new(300, 300); canvas.load_demo_map();
            let (session, sent) = PhienMang::recording(); canvas.session = session;
            canvas.open_game_menu(crate::screen::game_screen::LoaiMenuGame::QuickChat);
            if index == 19 { canvas.on_scroll(10_000); }
            let x = canvas.menu2.menu_x + canvas.menu2.w / 2;
            let y = canvas.menu2.menu_y + 3 + index as i32 * canvas.menu2.menu_w
                - canvas.menu2.cmx + canvas.menu2.menu_w / 2;
            assert_eq!(canvas.menu2.normal_item_at(x, y), Some(index));
            canvas.pointer_pressed(x, y); canvas.pointer_released(x, y); canvas.update();
            assert!(!canvas.menu2.is_show_menu);
            let packets: Vec<_> = sent.try_iter().filter(|packet| packet.command == 27).collect();
            assert_eq!(packets.len(), 1);
            assert_eq!(packets[0].data, GoiLenhGame::build_chat_popup(QUICK_CHAT_PHRASES[index]).data);
            assert!(canvas.game.player.main.popup_chat.is_some());
            canvas.update();
            assert!(sent.try_iter().all(|packet| packet.command != 27));
        }
    }

    #[test]
    fn character_quest_compact_stats_scroll_below_fixed_potential_and_keep_buff_colors() {
        use crate::screen::tab_screen::TAB_INFO;
        use crate::model::item::{MauThuocTinh, ChiTietThuocTinh};
        for (w, h) in [(300, 300), (420, 380)] {
            let mut canvas = KhungGame::new(w, h); canvas.load_demo_map();
            canvas.game.tab_screen.open_hero_tabs(TAB_INFO);
            canvas.game.player.tiem_nang[0] = [115, 115, 149, 631];
            canvas.game.player.tiem_nang[1] = [35, 106, 30, 80];
            canvas.game.inven.player_info_char.clear(); canvas.game.inven.item_more_info.clear();
            let mut baseline = DoHoa::new(w, h); canvas.paint(&mut baseline);
            canvas.game.inven.attr_meta = (0..40).map(|id| MauThuocTinh {
                name: if id == 0 { "S.thương vật lý".into() } else { format!("Chỉ số {id}") },
                is_percent: 0, color: 0,
            }).collect();
            canvas.game.inven.player_info_char = (0..35).map(|id| ChiTietThuocTinh::new(id, 1_000 + id as i32)).collect();
            canvas.game.player.main.buffs.push(crate::game_objects::main_object::BuffDangCo {
                kind: 0, effect: 0, expires_at: current_time_millis() + 60_000, icon: None,
                attributes: vec![ChiTietThuocTinh::new(0, 75), ChiTietThuocTinh::new(1, -20)],
            });
            let (x, y, width, height) = canvas.game.tab_screen.character_info_rect();
            let mut frame = DoHoa::new(w, h); canvas.paint(&mut frame);
            let region = |image: &DoHoa| (y..y + height).flat_map(|row| {
                image.buffer[(row * w + x) as usize..(row * w + x + width) as usize].iter().copied()
            }).collect::<Vec<_>>();
            assert_ne!(region(&baseline), region(&frame), "server character stats must render at this size");
            let before_scroll = frame.buffer.clone();
            canvas.on_scroll(i32::MAX);
            let maximum = canvas.game.tab_screen.scroll_y; assert!(maximum > 0);
            assert_eq!(maximum, canvas.game.tab_screen.max_scroll_for_active(
                &canvas.game.player, &canvas.game.inven, &canvas.game.skills, false));
            canvas.paint(&mut frame);
            assert_ne!(region(&baseline), region(&frame), "the final stats must remain visible");
            if w == 300 {
                for row in canvas.game.tab_screen.y_begin..y {
                    let start = (row * w + x) as usize;
                    assert_eq!(&frame.buffer[start..start + width as usize], &before_scroll[start..start + width as usize],
                        "potential rows must stay fixed while stats scroll");
                }
            }
            canvas.pointer_pressed(x + 12, y + 12);
            canvas.pointer_dragged(x + 12, y + 36); canvas.update();
            assert!(canvas.game.tab_screen.scroll_y < maximum, "dragging reaches earlier stats");
            canvas.pointer_released(x + 12, y + 36); canvas.update();
            if let Ok(directory) = std::env::var("KNIGHT_CHARACTER_QUEST_QA_DIR") {
                canvas.game.tab_screen.scroll_y = 0; canvas.paint(&mut frame);
                save_test_png(&frame, &std::path::Path::new(&directory).join(format!("character-info-{w}x{h}.png")).to_string_lossy());
                canvas.on_scroll(i32::MAX); canvas.paint(&mut frame);
                save_test_png(&frame, &std::path::Path::new(&directory).join(format!("character-info-last-{w}x{h}.png")).to_string_lossy());
            }
            canvas.game.player.diem_tiem_nang = 2;
            let tab = &canvas.game.tab_screen;
            let (stat_x, stat_y) = (tab.x_begin + tab.w_black / 2, tab.y_begin + 24);
            canvas.pointer_pressed(stat_x, stat_y); canvas.pointer_released(stat_x, stat_y); canvas.update();
            assert_eq!(canvas.game.tab_screen.id_select, 0, "the fixed potential rows stay interactive at both widths");
            assert!(canvas.current_dialog.is_some() || canvas.game.input_dialog.is_show);
        }
    }

    #[test]
    fn character_quest_map_button_works_in_empty_completed_and_long_journals() {
        use crate::screen::tab_screen::TAB_QUEST;
        use crate::model::item::DuLieuNhiemVu;
        for (w, h) in [(300, 300), (420, 380)] {
            for completed in [false, true] {
                for count in [0, 20] {
                    let mut canvas = KhungGame::new(w, h); canvas.load_demo_map();
                    canvas.load_map.id_map = 67;
                    let (session, sent) = PhienMang::recording(); canvas.session = session;
                    // An already idle player has no initial position sync to send on this tick.
                    canvas.game.player.time_stand = 21;
                    let quests = (0..count).map(|id| DuLieuNhiemVu {
                        id: id as i16, is_main: true, name: format!("Nhiệm vụ {id}"), ..Default::default()
                    }).collect::<Vec<_>>();
                    if completed { canvas.game.inven.quests_finish = quests; }
                    else { canvas.game.inven.quests_doing_main = quests; }
                    canvas.game.tab_screen.open_hero_tabs(TAB_QUEST);
                    canvas.game.tab_screen.quest_sub_tab = usize::from(completed);
                    canvas.on_scroll(i32::MAX);
                    let (x, y, width, height) = canvas.game.tab_screen.quest_map_button_rect(&canvas.game.inven);
                    let tab = &canvas.game.tab_screen;
                    assert!(y >= tab.y_begin + 26 && y + height <= tab.y_begin + tab.h_black);
                    if count > 0 {
                        let maximum = tab.scroll_y;
                        let (drag_x, drag_y) = (tab.x_begin + 12, tab.y_begin + 40);
                        canvas.game.tab_screen.scroll_y = 0;
                        canvas.pointer_pressed(drag_x, drag_y); canvas.pointer_dragged(drag_x, drag_y - 10_000);
                        canvas.pointer_released(drag_x, drag_y - 10_000); canvas.update();
                        assert_eq!(canvas.game.tab_screen.scroll_y, maximum, "a batched drag reaches the map button");
                        assert!(canvas.game.tab_screen.is_show && !canvas.game.world_map.is_show);
                    }
                    if count == 0 && !completed {
                        if let Ok(directory) = std::env::var("KNIGHT_CHARACTER_QUEST_QA_DIR") {
                            let mut frame = DoHoa::new(w, h); canvas.paint(&mut frame);
                            save_test_png(&frame, &std::path::Path::new(&directory).join(format!("quest-map-button-{w}x{h}.png")).to_string_lossy());
                        }
                    }
                    canvas.pointer_pressed(x + width / 2, y + height / 2);
                    canvas.pointer_released(x + width / 2, y + height / 2); canvas.update();
                    assert!(canvas.game.world_map.is_show && !canvas.game.tab_screen.is_show);
                    let chart = canvas.game.world_map.chart.as_ref().expect("TabQuest opens MapScr, not the 19-destination map");
                    assert_eq!(chart.map_id, 67);
                    assert_eq!(crate::screen::map_chart::MAP_CHART_NAMES[67], "Thành phố cảng");
                    assert!(sent.try_iter().all(|packet| packet.command != 4), "opening the atlas must not move the character");
                    if count == 0 && !completed {
                        if let Ok(directory) = std::env::var("KNIGHT_CHARACTER_QUEST_QA_DIR") {
                            let mut frame = DoHoa::new(w, h); canvas.paint(&mut frame);
                            save_test_png(&frame, &std::path::Path::new(&directory).join(format!("java-map-chart-{w}x{h}.png")).to_string_lossy());
                        }
                    }
                    canvas.game.world_map.is_show = false;
                    canvas.game.tab_screen.open_hero_tabs(TAB_QUEST);
                    canvas.game.tab_screen.quest_sub_tab = usize::from(completed);
                    for _ in 0..=count { canvas.game.tab_screen.handle_key(6, &canvas.game.inven); }
                    assert_eq!(canvas.game.tab_screen.handle_key(5, &canvas.game.inven), ThaoTacTab::OpenMapChart);
                }
            }
        }
    }

    #[test]
    fn character_quest_java_atlas_selects_maps_pans_without_world_input_and_closes() {
        let mut canvas = KhungGame::new(300, 300); canvas.load_demo_map();
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.game.player.time_stand = 21;
        canvas.load_map.id_map = 67;
        let player_position = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.open_game_menu(LoaiMenuGame::MapChart);
        let chart = canvas.game.world_map.chart.as_ref().unwrap();
        assert_eq!(chart.image.as_ref().map(|image| (image.width, image.height)), Some((256, 256)));
        assert_eq!(chart.current_point(), Some([66, 92]));
        // MapScr point 1 at (111,233), plus the original 10px translation and 22px centered offset.
        canvas.pointer_pressed(143, 265); canvas.pointer_released(143, 265); canvas.update();
        assert_eq!(canvas.game.world_map.chart.as_ref().unwrap().selected_id, Some(1));
        canvas.pointer_pressed(180, 160); canvas.pointer_dragged(120, 100);
        canvas.pointer_released(120, 100); canvas.update();
        let chart = canvas.game.world_map.chart.as_ref().unwrap();
        assert_eq!((chart.cam.x_cam, chart.cam.y_cam), (40, 40));
        assert_eq!(chart.selected_id, Some(1), "a pan must not become a map selection");
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), player_position);
        assert!(sent.try_iter().all(|packet| packet.command != 4));
        canvas.pointer_pressed(150, 284); canvas.pointer_released(150, 284); canvas.update();
        assert!(!canvas.game.world_map.is_show, "Java's close command returns to the game");
        for id in [-1, 88, 999] {
            canvas.game.world_map.open_chart(id);
            assert!(canvas.game.world_map.chart.as_ref().unwrap().current_point().is_none());
            let mut frame = DoHoa::new(300, 300); canvas.paint(&mut frame);
        }
        canvas.game.world_map.open(5);
        assert!(canvas.game.world_map.chart.is_none(), "the separate WorldMapScreen remains available");
    }

    #[test]
    fn quick_chat_hold_accepts_button_edge_and_small_drift_without_world_actions() {
        for (w, h) in [(300, 300), (420, 380)] {
            for row in [false, true] {
                for duration in [500, 501] {
                    let mut canvas = KhungGame::new(w, h); canvas.load_demo_map();
                    canvas.game.hud.set_touch_layout(row);
                    let (session, sent) = PhienMang::recording(); canvas.session = session;
                    let before = (canvas.game.player.main.to_x, canvas.game.player.main.to_y);
                    let [left, top] = canvas.game.hud.m_pos_other[1];
                    let width = canvas.game.hud.img_other[1].as_ref().unwrap().width;
                    canvas.pointer_pressed_at(left - 3, top + 5, 1_000);
                    assert!(canvas.chat_button_press.is_some(), "Java uses 4px padding on press");
                    canvas.pointer_dragged(left + width + 8, top + 20);
                    assert!(!canvas.is_pointer_move, "a captured chat hold is not a world drag");
                    canvas.pointer_released_at(left + width + 8, top + 20, 1_000 + duration);
                    assert!(!canvas.is_pointer_select && !canvas.is_pointer_click);
                    canvas.update();
                    assert_eq!(canvas.menu2.is_show_menu, duration > 500);
                    assert_eq!(canvas.game.chat_bar.is_show, duration <= 500);
                    assert_eq!((canvas.game.player.main.to_x, canvas.game.player.main.to_y), before);
                    assert!(canvas.game.pending_attack.is_none());
                    assert!(sent.try_iter().all(|packet| packet.command != 27));
                }
            }
        }
    }

    #[test]
    fn quick_chat_hold_feedback_uses_the_original_pressed_sprite_and_stays_inside_the_button() {
        let mut canvas = KhungGame::new(300, 300); canvas.load_demo_map();
        let mut frames = Vec::new();
        for elapsed in [Some(0), Some(600), Some(3_000), None] {
            canvas.game.hud.chat_hold_elapsed_ms = elapsed;
            canvas.game.hud.trigger_highlight(101);
            let mut frame = DoHoa::new(300, 300);
            frame.set_color(0x123456); frame.fill_rect(0, 0, 300, 300, false);
            canvas.game.hud.paint(&mut frame, &canvas.assets, &canvas.fonts,
                &mut canvas.game.skills, &mut canvas.game.inven, 0, false, 111, false);
            frames.push(frame);
        }
        assert_ne!(frames[0].buffer, frames[1].buffer, "holding must show visible feedback");
        assert_ne!(frames[1].buffer, frames[2].buffer, "the fill must progress, not flash the whole button");
        assert_eq!(frames[2].buffer, frames[3].buffer, "full hold uses the Java pressed frame");
        let [left, top] = canvas.game.hud.m_pos_other[1];
        let sprite = canvas.game.hud.img_other[1].as_ref().unwrap();
        for (index, (base, mid)) in frames[0].buffer.iter().zip(&frames[1].buffer).enumerate() {
            if base != mid {
                let (x, y) = (index as i32 % 300, index as i32 / 300);
                assert!((left..left + sprite.width).contains(&x));
                assert!((top..top + sprite.height / 2).contains(&y));
            }
        }
        if let Ok(directory) = std::env::var("KNIGHT_CHAT_HOLD_QA_DIR") {
            canvas.pointer_pressed(left + 12, top + 12);
            canvas.chat_button_press.as_mut().unwrap().started_at_ms -= 600;
            let mut frame = DoHoa::new(300, 300); canvas.paint(&mut frame);
            save_test_png(&frame, &std::path::Path::new(&directory).join("chat-hold-feedback.png").to_string_lossy());
            canvas.pointer_released(left + 12, top + 12);
            canvas.paint(&mut frame);
            save_test_png(&frame, &std::path::Path::new(&directory).join("chat-hold-quick-menu.png").to_string_lossy());
        }
    }

    #[test]
    fn quick_chat_hold_cancels_on_drag_dialog_resize_transition_or_focus_loss() {
        for case in ["drag", "dialog", "resize", "transition", "focus"] {
            let mut canvas = KhungGame::new(300, 300); canvas.load_demo_map();
            let [left, top] = canvas.game.hud.m_pos_other[1];
            let (x, y) = (left + 5, top + 5);
            canvas.pointer_pressed(x, y);
            canvas.chat_button_press.as_mut().unwrap().started_at_ms -= 600;
            match case {
                "drag" => { canvas.pointer_dragged(x + 80, y); canvas.pointer_dragged(x, y); }
                "dialog" => canvas.start_ok_dialog("Thông báo"),
                "resize" => canvas.resize(420, 380),
                "transition" => canvas.reset_world_transition(),
                "focus" => canvas.is_pointer_move = true,
                _ => unreachable!(),
            }
            canvas.pointer_released(x, y);
            assert!(!canvas.menu2.is_show_menu, "case {case}");
            assert!(canvas.chat_button_press.is_none());
        }
    }

    #[test]
    fn skill_packet_global_countdown_blocks_other_skills_without_locking_movement() {
        let mut canvas = buff_motion_fixture(3);
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.game.skills.skills.iter_mut().find(|s| s.id == 13).unwrap().perform_dur = 2_000;
        canvas.game.start_or_approach_skill(13, Some(&canvas.session));
        for _ in 0..20 { canvas.update_game_screen(); }
        assert_eq!(sent.try_iter().filter(|p| p.command == 40).count(), 1);
        assert_eq!(canvas.game.skills.global_cooldown, 2_000);
        let first_time = canvas.game.skills.last_time_ms;
        canvas.game.start_or_approach_skill(14, Some(&canvas.session));
        for _ in 0..20 { canvas.update_game_screen(); }
        assert!(sent.try_iter().all(|p| p.command != 40));
        assert_eq!(canvas.game.skills.last_time_ms, first_time);
        assert_eq!(canvas.game.skills.delay_skill[14].value, 0);
        let x = canvas.game.player.main.x;
        canvas.key_hold[6] = true;
        for _ in 0..2 { canvas.update_game_screen(); }
        assert!(canvas.game.player.main.x > x, "packet countdown must not lock walking");
        canvas.key_hold[6] = false;
        canvas.game.player.main.reset_action();
        canvas.game.skills.last_time_ms = current_time_millis() - 2_001;
        canvas.game.start_or_approach_skill(14, Some(&canvas.session));
        for _ in 0..20 { canvas.update_game_screen(); }
        assert_eq!(sent.try_iter().filter(|p| p.command == 40).count(), 1);
        let mut skills = crate::skill::BoKyNang::default();
        skills.seed_demo_skills();
        skills.skills[0].perform_dur = 2_000;
        assert!(skills.begin_skill_send(0, 1_000));
        assert_eq!(skills.displayed_skill_cooldown(1, 2_000), Some((1_001, 2_000)));
        assert_eq!(skills.displayed_skill_cooldown(1, 3_001), None);
        assert!(!skills.begin_skill_send(1, 3_000), "Java uses a strict greater-than boundary");
        assert_eq!(skills.last_time_ms, 1_000);
        assert!(skills.begin_skill_send(1, 3_001));
        assert_eq!(skills.global_cooldown, skills.skills[1].perform_dur);
    }

    #[test]
    fn auto_attacks_known_far_monsters_without_walking_or_clearing_focus() {
        for offset in [80, 1_000] {
            let mut canvas = combat_buff_fixture();
            let (session, sent) = PhienMang::recording(); canvas.session = session;
            canvas.game.player.suc_khoe = 30_000;
            canvas.game.player.main.reset_action();
            let start = (canvas.game.player.main.x, canvas.game.player.main.y);
            canvas.game.vec_players.clear(); canvas.game.obj_focus = None;
            canvas.game.hud.is_auto_fire = true;
            canvas.game.auto_combat_engaged = true;
            canvas.game.auto_anchor = Some((start.0 - 300, start.1));
            canvas.game.add_or_update_object(DoiTuongGame::new_monster(900, 1, 0, "Quái".into(), start.0 + offset, start.1, 10_000, 1));
            for _ in 0..40 {
                canvas.update_game_screen();
                assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), start);
                assert_eq!((canvas.game.player.main.to_x, canvas.game.player.main.to_y), start);
                assert!(canvas.game.player.pos_trans_road.is_empty());
            }
            assert_eq!(canvas.game.obj_focus, Some((900, CAT_MONSTER)));
            let packets: Vec<_> = sent.try_iter().collect();
            let fire = GoiLenhGame::build_fire_monster(&[900], 1);
            assert!(packets.iter().any(|p| p.command == fire.command && p.data == fire.data));
            assert!(packets.iter().all(|p| p.command != 4), "no movement packets");
        }
    }

    #[test]
    fn manual_far_attack_keeps_approach_until_auto_is_enabled() {
        let mut canvas = combat_buff_fixture();
        let start = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(900, 1, 0, "Quái".into(), start.0 + 400, start.1, 10_000, 1));
        canvas.game.obj_focus = Some((900, CAT_MONSTER));
        canvas.game.start_or_approach_skill(0, None);
        assert!(!canvas.game.pending_attack.as_ref().unwrap().swing_started);
        assert_ne!((canvas.game.player.main.to_x, canvas.game.player.main.to_y), start);
        canvas.game.obj_focus = None; // The old distance cleanup may already have hidden it.
        canvas.game.toggle_auto_fire();
        assert!(canvas.game.pending_attack.as_ref().unwrap().swing_started);
        assert_eq!((canvas.game.player.main.to_x, canvas.game.player.main.to_y), start);
        assert!(canvas.game.player.pos_trans_road.is_empty());
        canvas.game.request_manual_movement();
        assert!(!canvas.game.auto_combat_engaged);
    }

    #[test]
    fn server_touch_layout_restores_resizes_and_resets_for_another_character() {
        let mut canvas = auto_settings_fixture(150_001, "touch-layout-fix.invalid");
        canvas.awaiting_server_auto_info = true;
        canvas.handle_server_message(auto_info_rms_packet(&[1, 1, 88]));
        assert_eq!((canvas.game.hud.m_pos_other[2][1], canvas.game.hud.m_pos_other[4][0]), (269, 0));
        canvas.resize(420, 380);
        assert_eq!((canvas.game.hud.m_pos_other[2][1], canvas.game.hud.m_pos_other[4][0]), (349, 0));
        canvas.restore_auto_info_settings();
        assert!(canvas.game.hud.is_level_point, "restore the cached setting too");
        canvas.enter_game_with_character(150_002);
        canvas.restore_auto_info_settings();
        assert_eq!((canvas.game.hud.m_pos_other[2][1], canvas.game.hud.m_pos_other[4][0]), (235, 190));
    }

    #[test]
    fn auto_entry_summary_waits_for_both_slots_and_only_opens_once_in_either_order() {
        for reverse in [false, true] {
            let mut canvas = auto_settings_fixture(150_010 + i32::from(reverse), "summary-order-fix.invalid");
            let (session, _) = PhienMang::recording(); canvas.session = session;
            canvas.current_screen = LoaiManHinh::Game;
            canvas.awaiting_server_auto_info = true; canvas.awaiting_server_auto_settings = true;
            let slots = [auto_info_rms_packet(&[0, 1]), auto_rms_packet(&[1, 50, 40, 1, 2, 0, 1, 0])];
            let mut slots = Vec::from(slots); if reverse { slots.reverse(); }
            canvas.handle_server_message(slots.remove(0));
            assert!(canvas.current_dialog.is_none());
            canvas.handle_server_message(slots.remove(0));
            if !reverse {
                if let Ok(directory) = std::env::var("KNIGHT_AUTO_FIX_QA_DIR") {
                    let mut frame = DoHoa::new(300, 300); canvas.paint(&mut frame);
                    save_test_png(&frame, &std::path::Path::new(&directory).join("auto-summary-entry.png").to_string_lossy());
                }
            }
            let dialog = canvas.current_dialog.take().expect("one entry summary");
            assert_eq!(dialog.name_dialog, "Auto");
            let text = dialog.str_info.join(" ");
            for value in ["Tự động đánh", "50%", "40%", "Tự nhặt đồ", "nhặt từ đồ vàng", "chỉ nhặt HP"] {
                assert!(text.contains(value), "missing {value}: {text}");
            }
            canvas.handle_server_message(auto_rms_packet(&[1, 50, 40, 0, 0, 0, 0, 0]));
            canvas.show_auto_login_summary();
            assert!(canvas.current_dialog.is_none(), "duplicate replies must not reopen it");
        }
    }

    #[test]
    fn auto_entry_summary_defers_loading_and_respects_hidden_or_disabled_settings() {
        for case in ["hidden", "disabled", "loading"] {
            let mut canvas = auto_settings_fixture(150_020, &format!("summary-{case}-fix.invalid"));
            canvas.awaiting_server_auto_info = true; canvas.awaiting_server_auto_settings = true;
            canvas.current_screen = if case == "loading" { LoaiManHinh::LoadMap } else { LoaiManHinh::Game };
            canvas.handle_server_message(auto_info_rms_packet(&[0, u8::from(case != "hidden")]));
            canvas.handle_server_message(auto_rms_packet(&[u8::from(case != "disabled"), 50, 40, 0, 0, 0, 0, 0]));
            assert!(canvas.current_dialog.is_none());
            canvas.current_screen = LoaiManHinh::Game;
            canvas.show_auto_login_summary();
            assert_eq!(canvas.current_dialog.is_some(), case == "loading");
        }
    }

    #[test]
    fn managed_login_reward_packet_skips_animation_and_keeps_other_popups() {
        let reward = |title, display_variant| {
            let mut packet = GoiTin::new_out(78);
            packet.write_utf(title);
            packet.write_byte(2);
            for (name, icon) in [("Quà", 1), ("Vé", 2)] {
                packet.write_utf(name);
                packet.write_short(icon);
                packet.write_int(1);
                packet.write_byte(7);
                packet.write_byte(0);
                packet.write_byte(0);
            }
            packet.write_utf("");
            packet.write_byte(0);
            packet.write_byte(display_variant);
            packet
        };
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;

        canvas.enter_game_with_character(42);
        canvas.handle_server_message(reward("Bạn nhận được:", 0));
        assert!(canvas.current_dialog.as_ref().unwrap().open_box.is_some());

        canvas.suppress_managed_auto_summary();
        for (title, display_variant) in [("Bạn nhận được:", 0), ("Ban nhan duoc ：", 1)] {
            canvas.enter_game_with_character(42);
            canvas.current_dialog = None;
            while sent.try_recv().is_ok() {}
            if display_variant == 1 {
                canvas.current_screen = LoaiManHinh::Game;
                canvas.login_reward_until = Some(Instant::now() + Duration::from_secs(30));
                canvas.game.lottery_screen.is_show = true;
                canvas.handle_server_message(reward(title, display_variant));
                assert!(canvas.current_dialog.as_ref().unwrap().open_box.is_some());
                canvas.game.lottery_screen.is_show = false;
                canvas.current_dialog = None;
            }

            canvas.handle_server_message(reward("Quà mở rương", 0));
            assert_eq!(canvas.current_dialog.as_ref().unwrap().name_dialog, "Quà mở rương");
            canvas.handle_server_message(reward(title, display_variant));
            assert_eq!(canvas.current_dialog.as_ref().unwrap().name_dialog, "Quà mở rương");
            assert!(sent.try_recv().is_err(), "the reward needs no acknowledgement");

            canvas.handle_server_message(reward(title, display_variant));
            assert_eq!(canvas.current_dialog.as_ref().unwrap().name_dialog, title);
        }

        canvas.enter_game_with_character(42);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.login_reward_until = Some(Instant::now() - Duration::from_secs(1));
        canvas.handle_server_message(reward("Bạn nhận được:", 1));
        assert_eq!(canvas.current_dialog.as_ref().unwrap().name_dialog, "Bạn nhận được:");
    }

    #[test]
    fn managed_auto_summary_stays_suppressed_across_relogin_and_both_packet_orders() {
        for reverse in [false, true] {
            let mut canvas = auto_settings_fixture(150_030 + i32::from(reverse), "managed-summary-fix.invalid");
            let (session, sent) = PhienMang::recording(); canvas.session = session;
            canvas.suppress_managed_auto_summary();
            for _login in 0..2 {
                // Character entry/reconnect resets synchronization, not the managed session.
                canvas.reset_auto_settings_sync();
                canvas.current_screen = LoaiManHinh::Game;
                canvas.awaiting_server_auto_info = true;
                canvas.awaiting_server_auto_settings = true;
                let mut slots = vec![auto_info_rms_packet(&[1, 1, 88]),
                    auto_rms_packet(&[1, 50, 40, 1, 2, 0, 1, 0])];
                if reverse { slots.reverse(); }
                for packet in slots { canvas.handle_server_message(packet); }
                canvas.show_auto_login_summary();
                assert!(canvas.current_dialog.is_none(), "Auto must never block managed Farm");
                assert_eq!(canvas.current_auto_info_bytes(), [1, 1, 88], "keep the server preference and touch layout");
                assert!(canvas.game.auto_hpmp_enabled && canvas.game.auto_get_item_enabled);
                assert_eq!((canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (50, 40));
                assert!(sent.try_recv().is_err(), "suppression must not persist a different Auto preference");
            }
        }
    }

    #[test]
    fn managed_auto_summary_cleanup_only_closes_the_native_login_summary() {
        let mut canvas = auto_settings_fixture(150_032, "managed-summary-cleanup-fix.invalid");
        canvas.current_screen = LoaiManHinh::Game;
        canvas.auto_summary_pending = true;
        canvas.game.auto_hpmp_enabled = true;
        canvas.show_auto_login_summary();
        assert_eq!(canvas.current_dialog.as_ref().unwrap().name_dialog, "Auto");
        canvas.suppress_managed_auto_summary();
        assert!(canvas.current_dialog.is_none());
        for title in ["Thông báo", "Auto"] {
            canvas.current_dialog = Some(HopThongBao::new_show_info(title, "Giữ thông báo", 300, 300, 40, &canvas.fonts));
            canvas.current_dialog.as_mut().unwrap().server_dialog_meta = Some((14788, 45));
            canvas.suppress_managed_auto_summary();
            assert!(canvas.current_dialog.is_some(), "preserve server dialogs even with the same caption");
        }
        canvas.start_ok_dialog("Không đủ Ngọc");
        canvas.suppress_managed_auto_summary();
        assert!(canvas.current_dialog.is_some());
    }

    #[test]
    fn long_auto_summary_stays_inside_300_and_scrolls_by_wheel_key_and_drag() {
        let mut canvas = KhungGame::new(300, 300);
        let text = (0..40).map(|i| format!("Dòng thông tin {i}")).collect::<Vec<_>>().join("\n");
        let dialog = HopThongBao::new_show_info("Auto", &text, 300, 300, 40, &canvas.fonts);
        assert!(dialog.y_dia >= 0 && dialog.y_dia + dialog.h_dia <= 300);
        canvas.current_dialog = Some(dialog);
        canvas.on_scroll(10_000);
        let dialog = canvas.current_dialog.as_mut().unwrap();
        let maximum = dialog.text_scroll; assert!(maximum > 0);
        dialog.handle_key(2); assert!(dialog.text_scroll < maximum);
        dialog.scroll_text(-10_000); assert_eq!(dialog.text_scroll, 0);
        let (x, y) = (dialog.x_dia + 20, dialog.y_dia + 70);
        dialog.handle_text_drag(x, y, true, false);
        dialog.handle_text_drag(x, y - 20, true, true);
        assert_eq!(dialog.text_scroll, 20);
        if let Ok(directory) = std::env::var("KNIGHT_AUTO_FIX_QA_DIR") {
            let mut frame = DoHoa::new(300, 300); canvas.paint(&mut frame);
            save_test_png(&frame, &std::path::Path::new(&directory).join("auto-summary-scroll.png").to_string_lossy());
        }
    }

    fn auto_info_rms_packet(bytes: &[u8]) -> GoiTin {
        let mut packet = auto_rms_packet(bytes);
        packet.data[0] = 4;
        packet
    }

    #[test]
    fn auto_info_visibility_restores_from_server_and_preserves_touch_layout_and_extensions() {
        let mut canvas = auto_settings_fixture(130_001, "auto-info-restore-test.invalid");
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.restore_auto_info_settings();
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (55, vec![1, 4, 0, 0]));
        canvas.game.hud.is_show_info_auto = false;
        canvas.game.hud.is_auto_fire = true;
        canvas.handle_server_message(auto_info_rms_packet(&[1, 1, 91, 92]));
        assert!(canvas.game.hud.is_show_info_auto);
        assert!(canvas.game.hud.is_auto_fire, "visibility must not disable combat auto");
        assert!(sent.try_recv().is_err(), "loading the server setting must not write it back");
        canvas.perform_command(&LenhGiaoDien::new("Hiện thông tin Auto", 73, 0, NoiNhanLenh::GameScreen));
        assert!(!canvas.game.hud.is_show_info_auto && canvas.game.hud.is_auto_fire);
        let saved = sent.try_recv().unwrap();
        assert_eq!((saved.command, saved.data), (55, vec![0, 4, 0, 4, 1, 0, 91, 92]));
        let mut reopened = auto_settings_fixture(130_001, "auto-info-restore-test.invalid");
        reopened.restore_auto_info_settings();
        assert!(!reopened.game.hud.is_show_info_auto);
        assert_eq!(reopened.current_auto_info_bytes(), [1, 0, 91, 92]);
        reopened.enter_game_with_character(130_002);
        reopened.restore_auto_info_settings();
        assert!(reopened.game.hud.is_show_info_auto, "another character must not inherit the choice");
    }

    #[test]
    fn auto_info_edit_before_server_reply_merges_only_the_visibility_flag() {
        let mut canvas = auto_settings_fixture(130_003, "auto-info-late-reply-test.invalid");
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.restore_auto_info_settings();
        let _request = sent.try_recv().unwrap();
        canvas.game.hud.is_show_info_auto = true;
        canvas.perform_command(&LenhGiaoDien::new("Hiện thông tin Auto", 73, 0, NoiNhanLenh::GameScreen));
        assert!(sent.try_recv().is_err(), "wait for the server layout before saving slot 4");
        canvas.handle_server_message(auto_info_rms_packet(&[1, 1, 77]));
        assert!(!canvas.game.hud.is_show_info_auto, "late server reply must preserve the user's newer choice");
        assert_eq!(sent.try_recv().unwrap().data, [0, 4, 0, 3, 1, 0, 77]);
        canvas.handle_server_message(auto_info_rms_packet(&[0, 1]));
        assert!(!canvas.game.hud.is_show_info_auto && sent.try_recv().is_err(), "ignore duplicate replies");
    }

    #[test]
    fn auto_info_ignores_invalid_and_logged_out_replies_and_accepts_legacy_slot() {
        let mut canvas = auto_settings_fixture(130_004, "auto-info-validation-test.invalid");
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.restore_auto_info_settings();
        let _request = sent.try_recv().unwrap();
        canvas.game.hud.is_show_info_auto = false;
        for bytes in [vec![2, 1], vec![0, 2]] {
            canvas.handle_server_message(auto_info_rms_packet(&bytes));
            assert!(canvas.awaiting_server_auto_info && !canvas.game.hud.is_show_info_auto);
        }
        let mut truncated = GoiTin::new_out(55);
        truncated.write_byte(4); truncated.write_short(2); truncated.write_byte(1);
        canvas.handle_server_message(truncated);
        assert!(canvas.awaiting_server_auto_info && !canvas.game.hud.is_show_info_auto);
        canvas.handle_server_message(auto_info_rms_packet(&[1]));
        assert!(!canvas.awaiting_server_auto_info && canvas.game.hud.is_show_info_auto);
        assert_eq!(canvas.current_auto_info_bytes(), [1, 1]);
        assert!(sent.try_recv().is_err());
        canvas.show_login();
        canvas.handle_server_message(auto_info_rms_packet(&[0, 0]));
        assert!(canvas.game.hud.is_show_info_auto && canvas.server_auto_info_settings.is_none());
    }

    fn seed_auto_buff_fixture(canvas: &mut KhungGame) {
        canvas.game.skills.seed_demo_skills();
        canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF);
        let base = canvas.game.skills.skills[0].clone();
        for id in [7, 8] {
            let mut skill = base.clone();
            skill.id = id;
            skill.type_skill = crate::skill::SKILL_BUFF;
            skill.name = format!("Buff {id}");
            canvas.game.skills.skills.push(skill);
            canvas.game.skills.cur_lv_skill[id as usize] = 1;
        }
    }

    fn combat_buff_fixture() -> KhungGame {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.vec_players.clear();
        canvas.game.inven.active_drops.clear();
        canvas.game.is_map_lang = false;
        seed_auto_buff_fixture(&mut canvas);
        for skill in canvas.game.skills.skills.iter_mut().filter(|skill| skill.type_skill == crate::skill::SKILL_BUFF) {
            skill.type_buff = crate::skill::BUFF_ME;
            skill.range = 500;
        }
        canvas.game.player.main.type_pk = -1;
        canvas.game.player.type_pk = -1;
        canvas
    }

    #[test]
    fn level_up_packet_uses_native_feet_effect_for_local_and_remote_characters() {
        let mut canvas = combat_buff_fixture();
        let remote = DoiTuongGame::new_player(123, CAT_PLAYER, "", 150, 200);
        canvas.game.add_or_update_object(remote);
        for id in [canvas.game.player.main.id, 123] {
            let mut packet = GoiTin::new_out(33);
            packet.write_short(id as i16); packet.write_byte(115);
            canvas.handle_server_message(packet);
        }
        assert_eq!(canvas.game.player.main.lv, 115);
        assert_eq!(canvas.game.find_object_mut(123, CAT_PLAYER).unwrap().lv, 115);
        assert_eq!(canvas.game.effects.effects.len(), 2);
        let positions: Vec<_> = canvas.game.effects.effects.iter().map(|effect| {
            assert_eq!(effect.type_effect, 42);
            assert_eq!(effect.eff_img_id, 65, "native level-up sheet, not the generic g42 effect");
            (effect.x, effect.y)
        }).collect();
        assert_eq!(positions, [(canvas.game.player.main.x, canvas.game.player.main.y), (150, 200)]);
    }

    fn buff_motion_fixture(class: i8) -> KhungGame {
        let mut canvas = combat_buff_fixture();
        canvas.load_map.map_type.fill(crate::map::load_map::T_MAP_NORMAL);
        canvas.game.player.main.clazz = class;
        let base = canvas.game.skills.skills[0].clone();
        for id in [13, 14] {
            let mut skill = base.clone();
            skill.id = id;
            skill.type_skill = crate::skill::SKILL_BUFF;
            skill.type_buff = crate::skill::BUFF_ME;
            skill.range = 500;
            canvas.game.skills.skills.push(skill);
            canvas.game.skills.cur_lv_skill[id as usize] = 1;
        }
        canvas.game.skills.hotkeys[0][1].set_hotkey(13, crate::skill::HOTKEY_SKILL, 0);
        canvas
    }

    fn skill_effect_fixture() -> KhungGame {
        let mut canvas = combat_buff_fixture();
        canvas.load_map.map_type.fill(crate::map::load_map::T_MAP_NORMAL);
        canvas.game.player.main.clazz = 3;
        canvas.game.player.main.max_mp = 100_000;
        canvas.game.player.main.mp = 100_000;
        canvas.game.skills.cur_lv_skill[1] = 10;
        canvas.game.skills.hotkeys[0][0].set_hotkey(1, crate::skill::HOTKEY_SKILL, 0);
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        let mut target = DoiTuongGame::new_monster(700, 1, 1, "FX target".into(), x + 72, y, 100_000, 1);
        target.hp = 100_000; target.max_hp = 100_000; target.h_one = 48;
        canvas.game.vec_players.push(target);
        canvas.game.obj_focus = Some((700, CAT_MONSTER));
        canvas
    }

    #[test]
    fn skill_effect_local_gunner_waits_for_real_hit_frame_and_keeps_its_packet_when_walking() {
        let mut canvas = skill_effect_fixture();
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.game.trigger_hotkey(0, Some(&canvas.session), &canvas.fonts);
        assert_eq!(canvas.game.player.main.action, AC_FIRE);
        assert_eq!((canvas.game.player.main.plash_now.min, canvas.game.player.main.plash_now.is_sung), (10, false));
        let hit_frame = canvas.game.skills.hit_frame(3, 1);
        assert_eq!(hit_frame, 4);
        assert!(!canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23));
        canvas.key_hold[6] = true;
        for tick in 1..=hit_frame {
            canvas.update_game_screen();
            let cast = canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23 && !effect.is_end_kind);
            assert_eq!(cast, tick == hit_frame, "skill visual must match weapon hit, tick {tick}");
        }
        let shots: Vec<_> = sent.try_iter().filter(|packet| packet.command == 9).collect();
        assert_eq!(shots.len(), 1, "manual movement must preserve the already-started attack packet");
        let start = canvas.game.player.main.x;
        for _ in 0..30 { canvas.update_game_screen(); }
        assert!(canvas.game.player.main.x > start);
    }

    #[test]
    fn skill_effect_remote_packet_applies_hp_now_but_waits_for_weapon_before_rendering() {
        let mut canvas = skill_effect_fixture();
        let target = canvas.game.vec_players[0].clone();
        let mut attacker = DoiTuongGame::new_player(701, CAT_PLAYER, "Remote", target.x - 72, target.y);
        attacker.clazz = 3; attacker.hp = 1000; attacker.max_hp = 1000; attacker.has_char_info = true;
        canvas.game.vec_players.push(attacker);
        let mut message = GoiTin::new_out(9);
        message.write_short(701); message.write_byte(1); message.write_byte(1);
        message.write_short(700); message.write_int(20); message.write_int(99_980);
        message.write_int(1000); message.write_int(1000);
        message.write_byte(0); message.write_int(0);
        canvas.handle_server_message(message);
        assert_eq!(canvas.game.vec_players.iter().find(|actor| actor.id == 700).unwrap().hp, 99_980);
        assert_eq!(canvas.game.vec_players.iter().find(|actor| actor.id == 701).unwrap().mp, 1000);
        assert_eq!(canvas.game.pending_remote_skills.len(), 1);
        assert!(!canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23));
        for tick in 1..=4 {
            canvas.update_game_screen();
            assert_eq!(canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23 && !effect.is_end_kind), tick == 4);
        }
        assert!(canvas.game.pending_remote_skills.is_empty());
        for _ in 0..8 { canvas.update_game_screen(); }
        assert!(!canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23 && !effect.is_end_kind));
    }

    #[test]
    fn skill_effect_remote_death_and_map_transition_discard_queued_casts() {
        let mut canvas = skill_effect_fixture();
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        let mut attacker = DoiTuongGame::new_player(701, CAT_PLAYER, "Remote", x, y);
        attacker.clazz = 3; attacker.has_char_info = true;
        canvas.game.vec_players.push(attacker);
        canvas.game.queue_remote_attack(701, CAT_PLAYER, 1, vec![(700, CAT_MONSTER)]);
        canvas.game.vec_players.iter_mut().find(|actor| actor.id == 701).unwrap().action = AC_DIE;
        canvas.update_game_screen();
        assert!(canvas.game.pending_remote_skills.is_empty());
        assert!(!canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 23));
        canvas.game.vec_players.iter_mut().find(|actor| actor.id == 701).unwrap().action = AC_STAND;
        canvas.game.queue_remote_attack(701, CAT_PLAYER, 1, vec![(700, CAT_MONSTER)]);
        assert_eq!(canvas.game.pending_remote_skills.len(), 1);
        canvas.game.remove_change_map();
        assert!(canvas.game.pending_remote_skills.is_empty());
        assert!(canvas.game.effects.effects.is_empty());
    }

    #[test]
    fn buff_motion_holding_a_direction_preserves_the_cast_packet_and_then_walks() {
        for class in 0..4 {
            let mut canvas = buff_motion_fixture(class);
            let (session, sent) = PhienMang::recording();
            canvas.session = session;
            let start = (canvas.game.player.main.x, canvas.game.player.main.y);
            canvas.game.hud.is_auto_fire = true;
            canvas.game.auto_combat_engaged = true;
            canvas.game.trigger_hotkey(1, Some(&canvas.session), &canvas.fonts);
            assert_eq!(canvas.game.player.main.action, AC_FIRE);
            canvas.key_hold[6] = true;
            // Original SplashSkill: buff plash 9 ends at fplash 30; gunner
            // divides mPlash[45] by two, so plash 4 ends at fplash 10.
            let pose_ticks = if class == 3 { 11 } else { 31 };
            for _ in 0..pose_ticks { canvas.update_game_screen(); }
            assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), start,
                "held keys wait for the actual casting pose");
            canvas.update_game_screen();
            assert!(canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 57),
                "the visual burst may continue after walking resumes");
            let buffs: Vec<_> = sent.try_iter().filter(|packet| packet.command == 40).collect();
            assert_eq!(buffs.len(), 1, "class {class}: movement during the cast must not delete its packet");
            assert!(canvas.game.player.main.x > start.0, "class {class}: walking must resume after the finite cast pose");
            assert_ne!(canvas.game.player.main.action, AC_FIRE);
            assert!(!canvas.game.auto_combat_engaged);
        }
    }

    #[test]
    fn buff_motion_clicking_a_destination_keeps_the_cast_and_reaches_the_destination() {
        let mut canvas = buff_motion_fixture(3);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let start = (canvas.game.player.main.x, canvas.game.player.main.y);
        let destination = (start.0 + 72, start.1 + 24);
        canvas.game.trigger_hotkey(1, Some(&canvas.session), &canvas.fonts);
        let (cx, cy) = (canvas.game.camera_main.x_cam, canvas.game.camera_main.y_cam);
        canvas.game.handle_world_tap(destination.0 - cx, destination.1 - cy,
            &canvas.load_map, 300, 300, Some(&canvas.session), &canvas.fonts);
        assert!(canvas.game.pending_attack.as_ref().is_some_and(|cast| cast.swing_started));
        for _ in 0..11 { canvas.update_game_screen(); }
        assert_ne!((canvas.game.player.main.x, canvas.game.player.main.y), start,
            "gunner walking must resume at the end of SplashSkill 4, before the burst expires");
        assert!(canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 57));
        for _ in 11..90 { canvas.update_game_screen(); }
        let buffs: Vec<_> = sent.try_iter().filter(|packet| packet.command == 40).collect();
        assert_eq!(buffs.len(), 1);
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), destination);
        assert_ne!(canvas.game.player.main.action, AC_FIRE);
    }

    #[test]
    fn buff_motion_long_lived_server_buffs_do_not_lock_movement() {
        let mut canvas = buff_motion_fixture(0);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let id = canvas.game.player.main.id as i16;
        let start = canvas.game.player.main.x;
        for kind in 10..=13 {
            let mut msg = GoiTin::new_out(75);
            msg.write_byte(kind);
            msg.write_byte(CAT_PLAYER);
            msg.write_short(id);
            msg.write_short(600);
            msg.write_byte(0);
            msg.write_short(0);
            canvas.handle_server_message(msg);
        }
        let mut msg = GoiTin::new_out(40);
        msg.write_byte(0);
        msg.write_byte(0);
        msg.write_short(id);
        msg.write_byte(13);
        msg.write_int(600_000);
        msg.write_short(id);
        msg.write_byte(CAT_PLAYER);
        msg.write_byte(0);
        msg.write_byte(0);
        canvas.handle_server_message(msg);
        assert_eq!(canvas.game.player.main.buffs.len(), 5);
        canvas.key_hold[6] = true;
        for _ in 0..5 { canvas.update_game_screen(); }
        assert!(canvas.game.player.main.x > start);
        assert_eq!(canvas.game.player.main.buffs.len(), 5);
        assert_eq!(canvas.game.player.main.buff_cast_hold_ticks, 0);
        assert!(sent.try_iter().all(|packet| packet.command != 40));
    }

    #[test]
    fn buff_motion_map_transition_clears_the_cast_pose_with_its_effect() {
        let mut canvas = buff_motion_fixture(0);
        let (session, _sent) = PhienMang::recording();
        canvas.session = session;
        canvas.game.trigger_hotkey(1, Some(&canvas.session), &canvas.fonts);
        for _ in 0..10 { canvas.update_game_screen(); }
        assert!(canvas.game.player.main.buff_cast_hold_ticks > 0);
        canvas.game.remove_change_map();
        assert_eq!(canvas.game.player.main.buff_cast_hold_ticks, 0);
        assert_ne!(canvas.game.player.main.action, AC_FIRE);
        assert!(canvas.game.effects.effects.is_empty());
    }

    #[test]
    fn buff_motion_team_cast_draws_one_burst_at_the_caster_without_extra_weapon_charge() {
        let mut canvas = buff_motion_fixture(2);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let (x, y, height) = (canvas.game.player.main.x, canvas.game.player.main.y, canvas.game.player.main.h_one);
        for (id, dx) in [(21, 80), (22, 100)] {
            canvas.game.add_or_update_object(DoiTuongGame::new_player(id, CAT_PLAYER, "Bạn", x + dx, y));
        }
        let skill = canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 13).unwrap();
        skill.type_buff = crate::skill::BUFF_TEAM;
        for level in &mut skill.levels { level.n_target = 2; level.range_lan = 300; }
        canvas.game.obj_focus = Some((21, CAT_PLAYER));
        canvas.game.trigger_hotkey(1, Some(&canvas.session), &canvas.fonts);
        assert!(!canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 29));
        for _ in 0..10 { canvas.update_game_screen(); }
        let packets: Vec<_> = sent.try_iter().filter(|packet| packet.command == 40).collect();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].data, GoiLenhGame::build_buff_more(13, CAT_PLAYER, &[21, 22]).data);
        let effects: Vec<_> = canvas.game.effects.effects.iter().filter(|effect| effect.type_effect == 57).collect();
        assert_eq!(effects.len(), 1);
        assert_eq!((effects[0].x, effects[0].y), (x, y - height / 2));
        assert_eq!((effects[0].eff_img_id, effects[0].sub_img_id, effects[0].proj_img_id), (0, 0, 0));
        assert!(canvas.game.player.main.buff_cast_hold_ticks > 0);
        for _ in 0..60 { canvas.update_game_screen(); }
        assert_eq!(canvas.game.player.main.buff_cast_hold_ticks, 0);
        assert_ne!(canvas.game.player.main.action, AC_FIRE);
    }

    fn tick_combat_fixture(canvas: &mut KhungGame) {
        canvas.game.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session),
            300, 300, false, &canvas.fonts, 1);
    }

    fn finish_combat_fixture_swing(canvas: &mut KhungGame) {
        canvas.game.player.main.fplash = 80;
        tick_combat_fixture(canvas);
    }

    #[test]
    fn buff_packets_use_the_selected_target_type_and_pk_rules_instead_of_always_self() {
        use crate::skill::{BUFF_ME, BUFF_TEAM, BUFF_ENEMY, HOTKEY_SKILL};
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        let own_id = canvas.game.player.main.id as i16;
        canvas.game.add_or_update_object(DoiTuongGame::new_player(21, CAT_PLAYER, "Bạn", x + 20, y));
        let mut enemy = DoiTuongGame::new_player(22, CAT_PLAYER, "Đối thủ", x + 25, y);
        enemy.type_pk = 0;
        canvas.game.add_or_update_object(enemy);
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(31, 1, 0, "Quái".into(), x + 30, y, 100, 1));
        canvas.game.add_or_update_object(DoiTuongGame::new_npc("NPC".into(), "".into(), -5, 1, (x + 15) as i16, y as i16, 1));
        let cases = [
            (BUFF_ME, Some((21, CAT_PLAYER)), Some((own_id, CAT_PLAYER))),
            (BUFF_TEAM, Some((21, CAT_PLAYER)), Some((21, CAT_PLAYER))),
            (BUFF_TEAM, Some((22, CAT_PLAYER)), Some((own_id, CAT_PLAYER))),
            (BUFF_TEAM, Some((31, CAT_MONSTER)), Some((31, CAT_MONSTER))),
            (BUFF_TEAM, None, Some((own_id, CAT_PLAYER))),
            (BUFF_ENEMY, Some((31, CAT_MONSTER)), Some((31, CAT_MONSTER))),
            (BUFF_ENEMY, Some((22, CAT_PLAYER)), Some((22, CAT_PLAYER))),
            (BUFF_ENEMY, Some((21, CAT_PLAYER)), None),
            (BUFF_ENEMY, None, None),
            (BUFF_ENEMY, Some((-5, CAT_NPC)), None),
            (BUFF_ME, Some((-5, CAT_NPC)), Some((own_id, CAT_PLAYER))),
        ];
        for (kind, focus, expected) in cases {
            canvas.game.pending_attack = None;
            canvas.game.player.main.reset_action();
            canvas.game.skills.delay_skill[7].value = 0;
            canvas.game.skills.last_time_ms = 0; // Each target/PK case is an independent cast.
            canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 7).unwrap().type_buff = kind;
            canvas.game.obj_focus = focus;
            canvas.game.skills.hotkeys[0][1].set_hotkey(7, HOTKEY_SKILL, 0);
            canvas.game.trigger_hotkey(1, Some(&canvas.session), &canvas.fonts);
            assert!(sent.try_iter().all(|packet| packet.command != 40), "wait for the swing frame");
            assert_eq!(canvas.game.pending_attack.is_some(), expected.is_some(), "kind {kind}, focus {focus:?}");
            if let Some((id, ty)) = expected {
                canvas.game.obj_focus = Some((22, CAT_PLAYER)); // Changing focus must not retarget the swing.
                canvas.game.start_or_approach_skill(8, Some(&canvas.session));
                assert_eq!(canvas.game.pending_attack.as_ref().unwrap().skill_id, 7);
                finish_combat_fixture_swing(&mut canvas);
                let packet = sent.try_iter().find(|packet| packet.command == 40).unwrap();
                let expected = GoiLenhGame::build_buff_more(7, ty, &[id]);
                assert_eq!(packet.data, expected.data, "kind {kind}, focus {focus:?}");
            }
            assert!(!matches!(canvas.game.pending_menu_request, Some(LoaiMenuGame::NpcTalk { .. })));
        }
    }

    #[test]
    fn buff_area_targets_exclude_hostile_players_and_do_not_damage_friendlies() {
        use crate::skill::BUFF_TEAM;
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        for (id, delta, pk) in [(21, 20, -1), (22, 25, 0), (23, 30, -1), (24, 250, -1)] {
            let mut actor = DoiTuongGame::new_player(id, CAT_PLAYER, "Người chơi", x + delta, y);
            actor.type_pk = pk;
            canvas.game.add_or_update_object(actor);
        }
        let skill = canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 7).unwrap();
        skill.type_buff = BUFF_TEAM;
        skill.levels[0].n_target = 3;
        skill.levels[0].range_lan = 80;
        canvas.game.obj_focus = Some((21, CAT_PLAYER));
        canvas.game.start_or_approach_skill(7, Some(&canvas.session));
        finish_combat_fixture_swing(&mut canvas);
        let packets: Vec<_> = sent.try_iter().collect();
        let buff = packets.iter().find(|packet| packet.command == 40).unwrap();
        assert_eq!(buff.data, GoiLenhGame::build_buff_more(7, CAT_PLAYER, &[21, 23]).data);
        assert!(!packets.iter().any(|packet| matches!(packet.command, 5 | 6)));
        assert!(canvas.game.vec_players.iter().all(|actor| actor.hp == 100));
    }

    #[test]
    fn enemy_buff_waits_for_range_and_cancels_if_its_latched_target_disappears() {
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(31, 1, 0, "Quái".into(), x + 250, y, 100, 1));
        let skill = canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 7).unwrap();
        skill.type_buff = crate::skill::BUFF_ENEMY;
        skill.range = 60;
        canvas.game.obj_focus = Some((31, CAT_MONSTER));
        canvas.game.start_or_approach_skill(7, Some(&canvas.session));
        assert!(!canvas.game.pending_attack.as_ref().unwrap().swing_started);
        assert_eq!(canvas.game.skills.delay_skill[7].value, 0);
        assert!(!sent.try_iter().any(|packet| packet.command == 40));
        canvas.game.player.main.x = x + 220;
        canvas.game.player.main.to_x = x + 220;
        tick_combat_fixture(&mut canvas);
        assert!(canvas.game.pending_attack.as_ref().unwrap().swing_started);
        canvas.game.find_object_mut(31, CAT_MONSTER).unwrap().is_remove = true;
        finish_combat_fixture_swing(&mut canvas);
        assert!(canvas.game.pending_attack.is_none());
        assert_eq!(canvas.game.skills.delay_skill[7].value, 0);
        assert!(!sent.try_iter().any(|packet| packet.command == 40));
    }

    #[test]
    fn automatic_buff_runs_when_enabled_without_combat_and_skips_unlearned_skills() {
        let mut canvas = buff_motion_fixture(3);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF || [13, 14].contains(&skill.id));
        canvas.game.refresh_auto_buff_ids();
        canvas.game.auto_buff_enabled = [true, true, false];
        canvas.game.skills.cur_lv_skill[13] = 0;
        tick_combat_fixture(&mut canvas);
        assert!(canvas.game.pending_attack.is_none(), "disabled automatic buff must stay idle");
        canvas.game.hud.auto_buff_active = true;
        assert!(!canvas.game.hud.is_auto_fire && !canvas.game.auto_combat_engaged);
        assert!(canvas.game.obj_focus.is_none());
        tick_combat_fixture(&mut canvas);
        assert_eq!(canvas.game.pending_attack.as_ref().unwrap().skill_id, 14);
        assert_eq!(canvas.game.player.main.action, AC_FIRE);
        for _ in 0..70 { tick_combat_fixture(&mut canvas); }
        let buffs: Vec<_> = sent.try_iter().filter(|packet| packet.command == 40).collect();
        assert_eq!(buffs.len(), 1);
        assert_eq!(buffs[0].data, GoiLenhGame::build_buff_more(14, CAT_PLAYER, &[canvas.game.player.main.id as i16]).data);
        assert_ne!(canvas.game.player.main.action, AC_FIRE);
    }

    #[test]
    fn automatic_buff_respects_movement_death_target_mp_cooldown_and_disabled_settings() {
        for case in ["moving", "path", "dead", "enemy", "mp", "cooldown", "disabled", "store", "menu"] {
            let mut canvas = buff_motion_fixture(3);
            let (session, sent) = PhienMang::recording(); canvas.session = session;
            canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF || skill.id == 13);
            canvas.game.refresh_auto_buff_ids();
            canvas.game.auto_buff_enabled = [true, false, false];
            canvas.game.hud.auto_buff_active = true;
            match case {
                "moving" => { canvas.key_hold[6] = true; }
                "path" => {
                    let player = &mut canvas.game.player.main;
                    player.to_x = player.x + 100;
                }
                "dead" => { canvas.game.player.main.action = AC_DIE; canvas.game.player.main.hp = 0; }
                "enemy" => { canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 13).unwrap().type_buff = crate::skill::BUFF_ENEMY; }
                "mp" => {
                    for level in &mut canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 13).unwrap().levels { level.mp_lost = 50; }
                    canvas.game.player.main.mp = 0;
                }
                "cooldown" => { canvas.game.skills.start_skill_cooldown(13, current_time_millis()); }
                "disabled" => { canvas.game.auto_buff_enabled[0] = false; }
                "store" => { canvas.game.inven.own_store_open = true; }
                "menu" => { canvas.game.tab_screen.is_show = true; }
                _ => unreachable!(),
            }
            canvas.update_game_screen();
            assert!(canvas.game.pending_attack.is_none(), "case {case} must not begin a buff");
            assert!(!sent.try_iter().any(|packet| packet.command == 40), "case {case} must not send a buff");
        }
    }

    #[test]
    fn automatic_buff_yields_to_held_movement_when_the_previous_cast_finishes() {
        for class in 0..4 {
            let mut canvas = buff_motion_fixture(class);
            let (session, _sent) = PhienMang::recording(); canvas.session = session;
            canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF || [13, 14].contains(&skill.id));
            canvas.game.refresh_auto_buff_ids();
            canvas.game.auto_buff_enabled = [true, true, false];
            canvas.game.hud.auto_buff_active = true;
            canvas.game.skills.start_skill_cooldown(13, current_time_millis());
            canvas.game.last_auto_buff_ms = 0;
            canvas.game.skills.last_time_attack_ms = 0;
            canvas.game.player.main.action = AC_FIRE;
            canvas.game.player.main.fplash = 100;
            canvas.game.player.main.buff_cast_hold_ticks = 1;
            canvas.key_hold[6] = true;
            canvas.update_game_screen();
            assert!(canvas.game.pending_attack.is_none(), "class {class}: movement must win the cast-completion frame");
            let start = canvas.game.player.main.x;
            canvas.update_game_screen();
            assert!(canvas.game.player.main.x > start, "class {class}: held movement resumes after casting");
            assert!(canvas.game.hud.auto_buff_active, "manual input must preserve the selected auto-buff setting");
            canvas.key_hold[6] = false;
            canvas.game.player.main.reset_action();
            canvas.game.last_auto_buff_ms = 0;
            canvas.game.skills.last_time_attack_ms = 0;
            canvas.update_game_screen();
            assert_eq!(canvas.game.pending_attack.as_ref().map(|cast| cast.skill_id), Some(14),
                "class {class}: the selected buff is still allowed after movement stops");
        }
    }

    #[test]
    fn automatic_buff_keeps_each_selected_cast_and_stops_after_being_disabled() {
        let mut canvas = buff_motion_fixture(3);
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF || [13, 14].contains(&skill.id));
        canvas.game.refresh_auto_buff_ids();
        canvas.game.auto_buff_enabled = [true, true, false];
        canvas.game.hud.auto_buff_active = true;
        for _ in 0..100 {
            canvas.game.last_auto_buff_ms = 0;
            canvas.game.skills.last_time_attack_ms = 0;
            canvas.game.skills.last_time_ms = canvas.game.skills.last_time_ms.saturating_sub(40);
            canvas.update_game_screen();
        }
        let packets: Vec<_> = sent.try_iter().filter(|packet| packet.command == 40).collect();
        assert_eq!(packets.len(), 2);
        assert_eq!(packets.iter().map(|packet| packet.data[0]).collect::<Vec<_>>(), [13, 14]);
        canvas.game.hud.auto_buff_active = false;
        for id in [13, 14] { canvas.game.skills.delay_skill[id].value = 0; }
        canvas.game.last_auto_buff_ms = 0;
        canvas.game.skills.last_time_attack_ms = 0;
        for _ in 0..70 { canvas.update_game_screen(); }
        assert!(!sent.try_iter().any(|packet| packet.command == 40));
    }

    #[test]
    fn buff_ring_is_painted_after_the_shadow_for_own_and_remote_players() {
        use crate::clib::m_image::Anh;
        use crate::model::frame_image::KhungAnh;
        let mut canvas = KhungGame::new(300, 300);
        canvas.assets.img_shadow = Some(Anh { width: 24, height: 12, pixels: vec![0xff543210; 24 * 12] });
        canvas.game.effects.eff_frames.insert(88, Some(KhungAnh::from_image(Some(Anh {
            width: 32, height: 42, pixels: vec![0xff00ff00; 32 * 42],
        }), 32, 14)));
        let mut actor = DoiTuongGame::new_player(701, CAT_PLAYER, "Buff ring", 50, 80);
        for remote in [false, true] {
            let mut baseline = DoHoa::new(100, 120);
            actor.paint_player(&mut baseline, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, 0, -1, false, None);
            assert_eq!(baseline.buffer[83 * 100 + 58], 0x543210);
            actor.set_buff(crate::game_objects::main_object::BuffDangCo {
                kind: 0, effect: 0, expires_at: current_time_millis() + 10_000, icon: None, attributes: Vec::new(),
            });
            let mut painted = DoHoa::new(100, 120);
            if remote {
                actor.paint(&mut painted, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, 0, false, Some(&canvas.game.effects));
            } else {
                actor.paint_player(&mut painted, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, 0, -1, false, Some(&canvas.game.effects));
            }
            assert_eq!(painted.buffer[83 * 100 + 58], 0x00ff00, "the player's shadow must not erase the ring, remote={remote}");
            actor.is_tan_hinh = true;
            let mut invisible = DoHoa::new(100, 120);
            actor.paint_player(&mut invisible, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, 0, -1, false, Some(&canvas.game.effects));
            assert!(invisible.buffer.iter().all(|&pixel| pixel == 0));
            actor.is_tan_hinh = false;
            actor.buffs.clear();
        }
    }

    #[test]
    fn acknowledged_auto_buff_keeps_java_ring_after_cast_pose_and_refreshes_without_stacking() {
        let mut canvas = buff_motion_fixture(3);
        let (session, sent) = PhienMang::recording(); canvas.session = session;
        canvas.game.skills.skills.retain(|skill| skill.type_skill != crate::skill::SKILL_BUFF || skill.id == 13);
        canvas.game.refresh_auto_buff_ids();
        canvas.game.auto_buff_enabled = [true, false, false];
        canvas.game.hud.auto_buff_active = true;
        for _ in 0..8 { canvas.update_game_screen(); }
        assert!(sent.try_iter().any(|packet| packet.command == 40));
        assert!(canvas.game.player.main.buffs.is_empty(), "cast rays alone must not invent an active server buff");
        let id = canvas.game.player.main.id as i16;
        let mut ack = GoiTin::new_out(40);
        ack.write_byte(0); ack.write_byte(3); ack.write_short(id); ack.write_byte(13);
        ack.write_int(30_000); ack.write_short(id); ack.write_byte(CAT_PLAYER);
        ack.write_byte(1); ack.write_byte(0);
        canvas.handle_server_message(ack.clone());
        let offset = canvas.game.player.main.buff_visuals[&(3, 0)].frame_offset;
        canvas.handle_server_message(ack);
        assert_eq!(canvas.game.player.main.buffs.len(), 1);
        assert_eq!(canvas.game.player.main.buff_visuals[&(3, 0)].frame_offset, offset);
        assert_eq!(canvas.game.player.main.buffs[0].sprite_id(), 89);
        canvas.game.hud.auto_buff_active = false;
        for _ in 0..70 { canvas.update_game_screen(); }
        assert_ne!(canvas.game.player.main.action, AC_FIRE);
        assert!(canvas.game.effects.effects.iter().all(|effect| effect.type_effect != 57));
        assert_eq!(canvas.game.player.main.buffs.len(), 1);
        let actor = &mut canvas.game.player.main;
        actor.update_effects(0, actor.buffs[0].expires_at);
        assert!(actor.buffs.is_empty() && actor.buff_visuals.is_empty());
    }

    #[test]
    fn render_native_buff_rings_when_requested() {
        let Ok(directory) = std::env::var("KNIGHT_BUFF_RING_QA_DIR") else { return };
        let mut canvas = KhungGame::new(300, 300);
        let mut sheet = DoHoa::new(400, 720);
        for (row, (class, skill, kind)) in [(0, 13, 0), (0, 14, 5), (1, 13, 1), (1, 14, 6),
            (2, 13, 2), (2, 14, 7), (3, 13, 3), (3, 14, 8)].into_iter().enumerate() {
            canvas.game.player.main = DoiTuongGame::new_player(701, CAT_PLAYER, "", 50, 40);
            let mut ack = GoiTin::new_out(40);
            ack.write_byte(0); ack.write_byte(class); ack.write_short(701); ack.write_byte(skill);
            ack.write_int(30_000); ack.write_short(701); ack.write_byte(CAT_PLAYER);
            ack.write_byte(7); // Optional attribute count absent: still paint the acknowledged ring.
            canvas.handle_server_message(ack);
            let mut actor = canvas.game.player.main.clone();
            assert_eq!(actor.buffs[0].kind, kind);
            actor.buff_visuals.get_mut(&(kind, 0)).unwrap().frame_offset = 0;
            canvas.game.effects.prioritize_eff_image(actor.buffs[0].sprite_id());
            assert!(canvas.game.effects.eff_frames[&actor.buffs[0].sprite_id()].is_some(), "QA requires the original ring PNG sheets");
            for (col, tick) in [0, 0, 3, 6].into_iter().enumerate() {
                let mut frame = DoHoa::new(100, 60);
                frame.set_color(0x575D36); frame.fill_rect(0, 0, 100, 60, false);
                actor.paint_player(&mut frame, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, tick, -1, false,
                    if col == 0 { None } else { Some(&canvas.game.effects) });
                for y in 0..60usize {
                    let at = (row * 60 + y) * 400 + col * 100;
                    sheet.buffer[at..at + 100].copy_from_slice(&frame.buffer[y * 100..(y + 1) * 100]);
                }
            }
        }
        // Command 75 rings use the original g146..149 sheets and their own clock.
        for (row, (packet_kind, kind)) in [(10, 12), (11, 13), (12, 11), (13, 14)].into_iter().enumerate() {
            canvas.game.player.main = DoiTuongGame::new_player(701, CAT_PLAYER, "", 50, 40);
            let mut ack = GoiTin::new_out(75);
            ack.write_byte(packet_kind); ack.write_byte(CAT_PLAYER); ack.write_short(701);
            ack.write_short(30); ack.write_byte(0); ack.write_short(0);
            canvas.handle_server_message(ack);
            let mut actor = canvas.game.player.main.clone();
            assert_eq!(actor.buffs[0].kind, kind);
            let sprite = actor.buffs[0].sprite_id();
            assert!(canvas.game.effects.eff_frames[&sprite].is_some(), "QA requires original g{sprite}");
            for col in 0..4 {
                let mut frame = DoHoa::new(100, 60);
                frame.set_color(0x575D36); frame.fill_rect(0, 0, 100, 60, false);
                actor.paint_player(&mut frame, &canvas.assets, &canvas.fonts, &mut canvas.parts, &mut canvas.world_imgs, None, 55, -1, false,
                    if col == 0 { None } else { Some(&canvas.game.effects) });
                for y in 0..60usize {
                    let at = ((8 + row) * 60 + y) * 400 + col * 100;
                    sheet.buffer[at..at + 100].copy_from_slice(&frame.buffer[y * 100..(y + 1) * 100]);
                }
                if col > 0 { for tick in 0..3 { actor.update_effects(tick, current_time_millis()); } }
            }
        }
        std::fs::create_dir_all(&directory).unwrap();
        save_test_png(&sheet, &std::path::Path::new(&directory).join("java-foot-buff-rings.png").to_string_lossy());
        for (w, h) in [(300, 300), (420, 380)] {
            let mut canvas = KhungGame::new(w, h);
            canvas.load_demo_phase3("combat");
            canvas.game.hud.is_auto_fire = true;
            canvas.game.hud.auto_hpmp_active = true;
            canvas.game.hud.auto_item_active = true;
            canvas.game.hud.auto_buff_active = true;
            let mut frame = DoHoa::new(w, h);
            canvas.paint(&mut frame);
            save_test_png(&frame, &std::path::Path::new(&directory)
                .join(format!("auto-hud-{w}x{h}.png")).to_string_lossy());
        }
    }

    #[test]
    fn auto_mode_is_armed_until_attack_and_pauses_on_manual_movement_and_death() {
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(31, 1, 0, "Quái".into(), x + 20, y, 100, 1));
        canvas.game.obj_focus = Some((31, CAT_MONSTER));
        let toggle = LenhGiaoDien::new("Auto", 34, 0, NoiNhanLenh::GameScreen);
        canvas.perform_command(&toggle);
        assert!(canvas.game.hud.is_auto_fire);
        tick_combat_fixture(&mut canvas);
        assert!(!canvas.game.auto_combat_engaged);
        assert!(canvas.game.pending_attack.is_none());
        canvas.game.start_or_approach_skill(0, Some(&canvas.session));
        assert!(canvas.game.auto_combat_engaged);
        assert_eq!(canvas.game.auto_anchor, Some((x, y)));
        finish_combat_fixture_swing(&mut canvas);
        sent.try_iter().for_each(drop);
        canvas.perform_command(&toggle);
        assert!(!canvas.game.hud.is_auto_fire && !canvas.game.auto_combat_engaged);
        for _ in 0..20 { tick_combat_fixture(&mut canvas); }
        assert!(sent.try_iter().all(|packet| !matches!(packet.command, 6 | 9 | 40)));

        canvas.perform_command(&toggle);
        canvas.game.auto_combat_engaged = true;
        canvas.key_hold[6] = true;
        canvas.update_game_screen();
        assert!(canvas.game.hud.is_auto_fire && !canvas.game.auto_combat_engaged);
        canvas.key_hold[6] = false;
        canvas.game.player.main.reset_action();
        canvas.game.skills.delay_skill[0].value = 0;
        canvas.game.start_or_approach_skill(0, Some(&canvas.session));
        assert!(canvas.game.pending_attack.is_some());
        canvas.game.player.main.action = AC_DIE;
        tick_combat_fixture(&mut canvas);
        assert!(!canvas.game.auto_combat_engaged);
        assert!(canvas.game.pending_attack.is_none());
        assert!(sent.try_iter().all(|packet| !matches!(packet.command, 6 | 9 | 40)));
    }

    #[test]
    fn server_ground_buffs_use_java_feet_position_frames_and_expiry() {
        use crate::clib::m_image::Anh;
        use crate::model::frame_image::KhungAnh;
        let mut canvas = KhungGame::new(300, 300);
        canvas.game.player.main.id = 321;
        canvas.game.player.main.x = 50;
        canvas.game.player.main.y = 80;
        canvas.game.player.main.ysai = -2;
        for (kind, expected, sprite) in [(10, 12, 147), (11, 13, 146), (12, 11, 149), (13, 14, 148)] {
            let mut msg = GoiTin::new_out(75);
            msg.write_byte(kind);
            msg.write_byte(CAT_PLAYER);
            msg.write_short(321);
            msg.write_short(10);
            msg.write_byte(0);
            msg.write_short(0);
            canvas.handle_server_message(msg.clone());
            canvas.handle_server_message(msg); // Refresh, do not stack.
            assert_eq!(canvas.game.player.main.buffs.iter().filter(|buff| buff.kind == expected).count(), 1);
            assert_eq!(canvas.game.player.main.buffs.last().unwrap().sprite_id(), sprite);
            canvas.game.effects.eff_frames.insert(sprite, Some(KhungAnh::from_image(Some(Anh {
                width: 1, height: 3, pixels: vec![0xffff0000, 0xff00ff00, 0xff0000ff],
            }), 1, 1)));
        }
        assert!(canvas.game.effects.effects.is_empty(), "ground buffs must not enter overhead status effects");
        let actor = &mut canvas.game.player.main;
        let now = current_time_millis();
        for (age, color) in [(0, 0xff0000), (3, 0x00ff00), (6, 0x0000ff)] {
            if age > 0 { for tick in 0..3 { actor.update_effects(tick, now); } }
            let mut frame = DoHoa::new(100, 100);
            canvas.game.effects.paint_actor_buffs(actor, &mut frame, 55, false);
            assert_eq!(frame.buffer[76 * 100 + 50], color);
            assert_eq!(frame.buffer.iter().filter(|&&px| px != 0).count(), 1);
        }
        let deadline = canvas.game.player.main.buffs.iter().map(|buff| buff.expires_at).max().unwrap();
        canvas.game.player.main.update_effects(1, deadline);
        assert!(canvas.game.player.main.buffs.is_empty());
        let mut buff = GoiTin::new_out(40);
        buff.write_byte(0);
        buff.write_byte(1);
        buff.write_short(321);
        buff.write_byte(13);
        buff.write_int(5000);
        buff.write_short(321);
        buff.write_byte(CAT_PLAYER);
        buff.write_byte(0);
        buff.write_byte(0);
        canvas.handle_server_message(buff);
        canvas.game.effects.eff_frames.insert(89, Some(KhungAnh::from_image(Some(Anh {
            width: 1, height: 3, pixels: vec![0xffff0000, 0xff00ff00, 0xff0000ff],
        }), 1, 1)));
        canvas.game.player.main.buff_visuals.get_mut(&(1, 0)).unwrap().frame_offset = 0;
        for (tick, color) in [(0, 0x0000ff), (3, 0x00ff00), (6, 0xff0000)] {
            let mut frame = DoHoa::new(100, 100);
            canvas.game.effects.paint_actor_buffs(&canvas.game.player.main, &mut frame, tick, false);
            assert_eq!(frame.buffer[78 * 100 + 50], color, "blade buff animation runs in reverse");
        }
    }

    #[test]
    fn truncated_optional_buff_details_do_not_discard_the_acknowledged_foot_ring() {
        // ReadMessenge.Buff applies addBuff before reading local icon/attributes.
        let mut details = GoiTin::new_out(40);
        details.write_byte(7);
        details.write_byte(2);
        details.write_byte(1); details.write_int(123);
        details.write_byte(2); details.write_int(456);
        for (class, skill, kind) in [(0, 13, 0), (0, 14, 5), (1, 13, 1), (1, 14, 6),
            (2, 13, 2), (2, 14, 7), (3, 13, 3), (3, 14, 8)] {
            let mut canvas = KhungGame::new(300, 300);
            canvas.game.player.main.id = 321;
            for length in 0..=details.data.len() {
                canvas.game.player.main.buffs.clear();
                let mut ack = GoiTin::new_out(40);
                ack.write_byte(0); ack.write_byte(class); ack.write_short(321); ack.write_byte(skill);
                ack.write_int(30_000); ack.write_short(321); ack.write_byte(CAT_PLAYER);
                ack.data.extend_from_slice(&details.data[..length]);
                canvas.handle_server_message(ack);
                let actor = &canvas.game.player.main;
                assert_eq!(actor.buffs.len(), 1, "class {class}, skill {skill}, optional bytes {length}");
                assert_eq!(actor.buffs[0].kind, kind);
                assert!(actor.buff_visuals.contains_key(&(kind, 0)));
                assert_eq!(actor.buffs[0].icon, if length > 0 { Some(7) } else { None });
                assert_eq!(actor.buffs[0].attributes.len(), if length == details.data.len() { 2 } else { 0 });
            }
        }
    }

    #[test]
    fn buff_refresh_with_short_details_keeps_prior_attributes_and_rejects_short_headers() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.game.player.main.id = 321;
        let mut ack = GoiTin::new_out(40);
        ack.write_byte(0); ack.write_byte(3); ack.write_short(321); ack.write_byte(13);
        ack.write_int(30_000); ack.write_short(321); ack.write_byte(CAT_PLAYER);
        for length in 0..ack.data.len() {
            canvas.handle_server_message(GoiTin::new_in(40, ack.data[..length].to_vec()));
            assert!(canvas.game.player.main.buffs.is_empty(), "a short base header is not an acknowledgment");
        }
        let header = ack.clone();
        ack.write_byte(7); ack.write_byte(1); ack.write_byte(2); ack.write_int(456);
        canvas.handle_server_message(ack);
        let phase = canvas.game.player.main.buff_visuals[&(3, 0)].frame_offset;
        for tail in [vec![], vec![8], vec![8, 1, 2, 0], vec![8, 255]] {
            let mut refresh = header.clone();
            refresh.data.extend(tail);
            canvas.handle_server_message(refresh);
            let actor = &canvas.game.player.main;
            assert_eq!(actor.buffs.len(), 1);
            assert_eq!(actor.buffs[0].attributes.len(), 1);
            assert_eq!(actor.buffs[0].attributes[0].value, 456);
            assert_eq!(actor.buff_visuals[&(3, 0)].frame_offset, phase);
        }
        assert_eq!(canvas.game.player.main.buffs[0].icon, Some(8));
        let mut refresh = header;
        refresh.data.extend([9, 0]);
        canvas.handle_server_message(refresh);
        assert!(canvas.game.player.main.buffs[0].attributes.is_empty());
    }

    #[test]
    fn class_buff_messages_use_java_skill_ids_thirteen_and_fourteen() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.game.player.main.id = 321;
        for (class, skill, expected) in [(0, 14, 5), (1, 12, 0), (1, 13, 1), (1, 14, 6), (2, 13, 2), (2, 14, 7), (3, 13, 3), (3, 14, 8), (4, 28, 28), (4, 31, 31)] {
            canvas.game.player.main.buffs.clear();
            let mut msg = GoiTin::new_out(40);
            msg.write_byte(0);
            msg.write_byte(class);
            msg.write_short(321);
            msg.write_byte(skill);
            msg.write_int(5000);
            msg.write_short(321);
            msg.write_byte(CAT_PLAYER);
            msg.write_byte(7);
            msg.write_byte(0);
            canvas.handle_server_message(msg);
            assert_eq!(canvas.game.player.main.buffs[0].kind, expected, "class {class}, skill {skill}");
        }
    }

    #[test]
    fn monster_respawn_uses_server_seconds_walkable_anchor_and_negative_boss_sentinels() {
        let mut canvas = combat_buff_fixture();
        let mut monster = DoiTuongGame::new_monster(31, 1, 0, "Quái".into(), 240, 240, 100, 1);
        monster.monster_revive_seconds = 5;
        monster.mark_monster_dead(1000);
        monster.x = 480;
        monster.y = 480;
        monster.mark_monster_dead(4000); // Duplicate death must preserve the original timer.
        assert_eq!(monster.monster_died_at_ms, Some(1000));
        monster.update_monster_lifecycle(&canvas.load_map, 10, 6000);
        assert!(monster.is_die);
        monster.update_monster_lifecycle(&canvas.load_map, 9, 7000);
        assert!(monster.is_die);
        monster.update_monster_lifecycle(&canvas.load_map, 10, 7000);
        assert!(!monster.is_die && monster.hp == 100 && monster.action == AC_STAND);
        assert!((monster.x - 240).abs() <= 48 && (monster.y - 240).abs() <= 48);
        assert!(!matches!(canvas.load_map.get_tile(monster.x, monster.y), 1 | -1));
        assert_eq!((monster.x, monster.y), (monster.to_x, monster.to_y));
        assert!(monster.pending_monster_cast.is_none() && monster.buffs.is_empty());
        canvas.game.add_or_update_object(monster);
        for seconds in [-1, -2, -3, -4, -5, 5] {
            let mut msg = GoiTin::new_out(7);
            msg.write_short(31);
            msg.write_byte(5);
            msg.write_short(240);
            msg.write_short(240);
            msg.write_int(0);
            msg.write_int(100);
            msg.write_byte(0);
            msg.write_int(seconds);
            if seconds == -3 { msg.write_utf("special"); }
            if matches!(seconds, -4 | -5) { msg.write_short(240); msg.write_short(240); }
            msg.write_short(-1);
            msg.write_byte(0);
            msg.write_byte(3);
            msg.write_byte(0);
            msg.write_utf("");
            msg.write_long(0);
            msg.write_byte(0);
            canvas.handle_server_message(msg);
            let monster = canvas.game.find_object_mut(31, CAT_MONSTER).unwrap();
            assert_eq!(monster.monster_revive_seconds, seconds);
            monster.monster_died_at_ms = Some(1000);
            monster.update_monster_lifecycle(&canvas.load_map, 10, 100_000);
            assert_eq!(monster.is_die, seconds < 0, "revive sentinel {seconds}");
        }
    }

    #[test]
    fn server_attack_and_hp_recovery_restore_dead_monsters_without_leaving_death_flags() {
        let mut canvas = combat_buff_fixture();
        let mut monster = DoiTuongGame::new_monster(31, 1, 0, "Quái".into(), 240, 240, 100, 1);
        monster.mark_monster_dead(1000);
        canvas.game.add_or_update_object(monster);
        let mut attack = GoiTin::new_out(10);
        attack.write_byte(1);
        attack.write_short(31);
        attack.write_int(60);
        attack.write_byte(CAT_PLAYER);
        attack.write_byte(0);
        canvas.handle_server_message(attack.clone());
        let monster = canvas.game.find_object_mut(31, CAT_MONSTER).unwrap();
        assert!(!monster.is_die && monster.monster_died_at_ms.is_none());
        assert_eq!(monster.hp, 60);
        monster.monster_revive_seconds = -2;
        monster.mark_monster_dead(2000);
        canvas.handle_server_message(attack);
        assert!(canvas.game.find_object_mut(31, CAT_MONSTER).unwrap().is_die);
        let mut heal = GoiTin::new_out(32);
        heal.write_byte(CAT_MONSTER);
        heal.write_short(31);
        heal.write_short(-1);
        heal.write_byte(0);
        heal.write_int(100);
        heal.write_int(80);
        heal.write_int(80);
        canvas.handle_server_message(heal);
        let monster = canvas.game.find_object_mut(31, CAT_MONSTER).unwrap();
        assert!(!monster.is_die && monster.monster_died_at_ms.is_none());
        assert_eq!((monster.action, monster.hp), (AC_STAND, 80));
    }

    #[test]
    fn potion_pickup_filters_do_not_apply_the_gold_setting_to_other_item_subtypes() {
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.game.auto_get_item_enabled = true;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        for money in [0, 1] {
            canvas.game.auto_money_mode = money;
            for potion in 0..=3 {
                canvas.game.auto_potion_mode = potion;
                for color in [0, 1, 2, 3, 6] {
                    canvas.game.inven.active_drops = vec![DoRot::new(80, 4, "Vật phẩm".into(), x, y, 1000, 1000, 0, color)];
                    let expected = match color { 0 => matches!(potion, 0 | 1), 1 => matches!(potion, 0 | 2), _ => true };
                    assert_eq!(canvas.game.pickup_nearest_drop(Some(&canvas.session)), expected,
                        "gold {money}, potion {potion}, subtype {color}");
                    let requests: Vec<_> = sent.try_iter().collect();
                    assert_eq!(requests.len(), usize::from(expected));
                    if expected {
                        let request = GoiLenhGame::build_get_item_map(80, 4);
                        assert_eq!((requests[0].command, &requests[0].data), (request.command, &request.data));
                    }
                }
            }
        }
    }

    #[test]
    fn full_inventory_skips_equipment_pickup_but_allows_other_drops_and_resumes_after_freeing_a_slot() {
        let mut canvas = combat_buff_fixture();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.game.auto_get_item_enabled = true;
        canvas.game.auto_item_color_filter = 0;
        canvas.game.auto_potion_mode = 0;
        let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.game.inven.inventory = (0..42).map(|id| crate::model::item::VatPham {
            id, item_category: 3, ..Default::default()
        }).collect();
        canvas.game.inven.max_inven = 42;
        canvas.game.inven.active_drops = vec![
            DoRot::new(80, 3, "Trang bị".into(), x, y, 1000, 1000, 0, 3),
            DoRot::new(81, 4, "Thuốc".into(), x + 5, y, 1000, 1000, 0, 0),
            DoRot::new(82, 7, "Nguyên liệu".into(), x + 10, y, 1000, 1000, 0, 0),
        ];
        for id in [81, 82] {
            assert!(canvas.game.pickup_nearest_drop(Some(&canvas.session)));
            let packet = sent.try_recv().unwrap();
            assert_eq!(packet.data, GoiLenhGame::build_get_item_map(id, if id == 81 { 4 } else { 7 }).data);
        }
        for _ in 0..10 { assert!(!canvas.game.pickup_nearest_drop(Some(&canvas.session))); }
        assert!(sent.try_recv().is_err());
        assert!(canvas.game.inven.active_drops[0].can_request_pickup());
        canvas.game.inven.inventory.pop();
        assert!(canvas.game.pickup_nearest_drop(Some(&canvas.session)));
        assert_eq!(sent.try_recv().unwrap().data, GoiLenhGame::build_get_item_map(80, 3).data);
    }

    #[test]
    fn auto_pickup_and_buff_choices_restore_and_save_separate_java_sections() {
        let mut canvas = auto_settings_fixture(120_001, "auto-all-sections-test.invalid");
        seed_auto_buff_fixture(&mut canvas);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.awaiting_server_auto_settings = true;
        let remote = [1, 60, 30, 1, 255, 1, 2, 1, 1, 0, 99];
        canvas.handle_server_message(auto_rms_packet(&remote));
        assert!(canvas.game.auto_get_item_enabled && canvas.game.hud.auto_item_active);
        assert_eq!((canvas.game.auto_item_color_filter, canvas.game.auto_money_mode, canvas.game.auto_potion_mode), (-1, 1, 2));
        assert_eq!(canvas.game.auto_buff_ids, [7, 8]);
        assert_eq!(canvas.game.auto_buff_enabled, [true, false, false]);
        assert!(canvas.game.hud.auto_buff_active);

        canvas.current_dialog = Some(HopThongBao::new_auto_get_item(4, 3, 0, 300, 300, canvas.h_command));
        canvas.on_enter();
        let pickup = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&pickup.data[4..7], &remote[..3]);
        assert_eq!(&pickup.data[7..11], &[1, 4, 0, 3]);
        assert_eq!(&pickup.data[11..], &remote[7..]);
        canvas.perform_command(&LenhGiaoDien::new("Tự nhặt", 70, 0, NoiNhanLenh::GameScreen));
        let disabled = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&disabled.data[7..11], &[0, 0, 0, 0]);
        assert!(!canvas.game.hud.auto_item_active);
        assert_eq!(&disabled.data[11..], &remote[7..]);

        canvas.perform_command(&LenhGiaoDien::new("Tự buff", 72, 0, NoiNhanLenh::GameScreen));
        canvas.key_pressed[5] = true;
        canvas.update();
        let buff = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&buff.data[4..11], &disabled.data[4..11]);
        assert_eq!(&buff.data[11..], &[0, 0, 0, 99]);
        assert!(!canvas.game.hud.auto_buff_active);
        canvas.key_pressed[5] = true;
        canvas.update();
        let enabled = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&enabled.data[11..], &[1, 1, 0, 99]);

        let mut reopened = auto_settings_fixture(120_001, "auto-all-sections-test.invalid");
        seed_auto_buff_fixture(&mut reopened);
        reopened.restore_auto_hpmp_settings();
        assert!(!reopened.game.auto_get_item_enabled);
        assert!(reopened.game.hud.auto_buff_active);
        assert_eq!(reopened.game.auto_buff_ids, [7, 8]);
        assert_eq!(reopened.current_auto_settings_bytes(), enabled.data[4..]);
        reopened.game.reset_for_char_select(300, 300, true);
        reopened.enter_game_with_character(120_002);
        reopened.restore_auto_hpmp_settings();
        assert!(!reopened.game.auto_get_item_enabled && !reopened.game.hud.auto_buff_active);
        assert_eq!(reopened.game.auto_buff_enabled, [false; 3]);
    }

    #[test]
    fn pending_pickup_and_buff_edits_keep_server_hpmp_and_unknown_tail_bytes() {
        let mut canvas = auto_settings_fixture(120_003, "auto-merge-sections-test.invalid");
        seed_auto_buff_fixture(&mut canvas);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.awaiting_server_auto_settings = true;
        canvas.current_dialog = Some(HopThongBao::new_auto_get_item(2, 1, 1, 300, 300, canvas.h_command));
        canvas.on_enter();
        canvas.perform_command(&LenhGiaoDien::new("Tự buff", 72, 0, NoiNhanLenh::GameScreen));
        canvas.key_pressed[5] = true;
        canvas.update();
        assert!(!sent.try_iter().any(|m| m.command == 55 && m.data.starts_with(&[0, 3])));
        let remote = [1, 80, 40, 0, 0, 0, 0, 0, 0, 0, 73];
        canvas.handle_server_message(auto_rms_packet(&remote));
        let merged = sent.try_recv().unwrap();
        assert_eq!(merged.command, 55);
        assert_eq!(&merged.data[4..], &[1, 80, 40, 1, 2, 1, 1, 1, 1, 0, 73]);
        assert_eq!((canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (80, 40));
        canvas.handle_server_message(auto_rms_packet(&remote));
        assert_eq!(canvas.current_auto_settings_bytes(), merged.data[4..]);
    }

    #[test]
    fn restored_auto_buff_initializes_when_the_skill_list_arrives_without_opening_its_menu() {
        let mut canvas = auto_settings_fixture(120_004, "auto-buff-late-skills-test.invalid");
        canvas.awaiting_server_auto_settings = true;
        canvas.handle_server_message(auto_rms_packet(&[0, 50, 50, 0, 0, 0, 0, 1, 1, 0]));
        assert!(canvas.game.auto_buff_ids.is_empty());
        let mut skills = GoiTin::new_out(29);
        skills.write_byte(2);
        for id in [7, 8] {
            skills.write_byte(id);
            skills.write_byte(1);
            skills.write_utf("Buff");
            skills.write_byte(crate::skill::SKILL_BUFF);
            skills.write_short(30);
            skills.write_utf("");
            skills.write_byte(0);
            skills.write_byte(0);
            skills.write_byte(0);
            skills.write_short(600);
            skills.write_byte(0);
        }
        canvas.handle_server_message(skills);
        assert_eq!(canvas.game.auto_buff_ids, [7, 8]);
        assert!(canvas.game.hud.auto_buff_active);
        assert_eq!(canvas.game.auto_buff_enabled, [true, false, false]);
        assert!(canvas.current_dialog.is_none());
    }

    #[test]
    fn auto_combat_does_not_enable_disabled_recovery_or_pickup() {
        use crate::skill::HOTKEY_POTION;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.vec_players.clear();
        canvas.game.inven.active_drops.clear();
        let p = &mut canvas.game.player.main;
        p.hp = 1;
        p.mp = 1;
        canvas.game.inven.active_drops.push(DoRot::new(88, 7, "Đá".into(), p.x, p.y, 500, 500, 0, 0));
        canvas.game.skills.hotkeys[0][4].set_hotkey(0, HOTKEY_POTION, 0);
        canvas.game.skills.hotkeys[0][3].set_hotkey(1, HOTKEY_POTION, 1);
        canvas.game.hud.is_auto_fire = true;
        canvas.game.auto_hpmp_enabled = false;
        canvas.game.auto_get_item_enabled = false;
        let tick = |canvas: &mut KhungGame| canvas.game.update(
            &canvas.load_map, &canvas.world_imgs.mount_templates, None, 300, 300, false, &canvas.fonts, 1,
        );
        tick(&mut canvas);
        assert_eq!((canvas.game.player.main.hp, canvas.game.player.main.mp), (1, 1));
        assert!(canvas.game.inven.active_drops[0].can_request_pickup());
        canvas.game.auto_hpmp_enabled = true;
        tick(&mut canvas);
        assert!(canvas.game.player.main.hp > 1 && canvas.game.player.main.mp > 1);
        assert!(canvas.game.inven.active_drops[0].can_request_pickup());
        canvas.game.auto_hpmp_enabled = false;
        canvas.game.auto_get_item_enabled = true;
        tick(&mut canvas);
        assert!(canvas.game.inven.active_drops[0].is_run_attack);
    }

    #[test]
    fn moving_while_selling_confirms_close_and_waits_for_the_server_before_unlocking() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.vec_players.clear();
        canvas.game.inven.active_drops.clear();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let mut opened = GoiTin::new_out(-102);
        opened.write_byte(1);
        opened.write_short(canvas.game.player.main.id as i16);
        opened.write_utf("Bán hàng");
        canvas.game.player.pos_trans_road = vec![(11, 10)];
        canvas.handle_server_message(opened);
        assert!(canvas.game.player.pos_trans_road.is_empty());
        let initial = (canvas.game.player.main.x, canvas.game.player.main.y);
        canvas.key_hold[6] = true;
        canvas.update_game_screen();
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), initial);
        let dialog = canvas.current_dialog.as_ref().unwrap();
        assert!(dialog.str_info.join(" ").contains("nghỉ bán"));
        let yes = dialog.cmd_list[0].clone();
        let cancel = dialog.cmd_list[1].clone();
        canvas.perform_command(&cancel);
        assert!(canvas.game.is_selling());
        assert!(!sent.try_iter().any(|m| m.command == -102 && m.data == [4]));

        // Routes queued by map/quest navigation must use the same confirmation.
        canvas.game.player.pos_trans_road = vec![(11, 10)];
        canvas.update_game_screen();
        assert!(canvas.current_dialog.is_some());
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), initial);
        canvas.perform_command(&cancel);

        canvas.game.camera_main.x_cam = 0;
        canvas.game.camera_main.y_cam = 0;
        let ground = (170..265).step_by(12).flat_map(|y| (40..180).step_by(12).map(move |x| (x, y)))
            .find(|(x, y)| {
                let tile = canvas.load_map.get_tile(*x, *y);
                tile != -1 && tile != crate::map::load_map::T_MAP_STAND
            }).unwrap();
        canvas.game.handle_world_tap(ground.0, ground.1, &canvas.load_map, 300, 300, Some(&canvas.session), &canvas.fonts);
        assert!(matches!(canvas.game.pending_menu_request, Some(LoaiMenuGame::ConfirmStoreMove)));
        let request = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(request);
        canvas.perform_command(&yes);
        assert!(canvas.game.is_selling() && canvas.game.inven.store_request_pending());
        assert_eq!(sent.try_iter().filter(|m| m.command == -102 && m.data == [4]).count(), 1);
        canvas.perform_command(&yes);
        assert!(!sent.try_iter().any(|m| m.command == -102 && m.data == [4]));
        canvas.game.player.pos_trans_road = vec![(11, 10)];
        canvas.game.player.main.to_x += 48;
        canvas.game.player.main.vx = 6;
        canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session));
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), initial);
        assert!(canvas.game.player.pos_trans_road.is_empty());
        let mut closed = GoiTin::new_out(-102);
        closed.write_byte(2);
        closed.write_short(canvas.game.player.main.id as i16);
        canvas.handle_server_message(closed);
        assert!(!canvas.game.is_selling());
        let mut held = [false; 30];
        held[6] = true;
        canvas.game.player.update_key(&held, &canvas.world_imgs.mount_templates);
        assert!(canvas.game.player.main.vx > 0);
        canvas.perform_command(&yes); // Stale confirmation after closing does not send again.
        assert!(!sent.try_iter().any(|m| m.command == -102 && m.data == [4]));
    }

    #[test]
    fn auto_hpmp_requests_restores_and_saves_java_slot_three_without_changing_its_tail() {
        let mut canvas = auto_settings_fixture(110_003, "auto-restore-test.invalid");
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        let mut info = GoiTin::new_out(3);
        info.write_short(-123);
        info.write_utf("auto fixture");
        canvas.handle_server_message(info);
        assert!(sent.try_iter().any(|m| m.command == 55 && m.data == [1, 3, 0, 0]));
        let original = [1, 70, 30, 1, 255, 2, 1, 1, 0, 1, 1, 92];
        canvas.handle_server_message(auto_rms_packet(&original));
        assert_eq!((canvas.game.auto_hpmp_enabled, canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (true, 70, 30));
        assert!(canvas.game.hud.auto_hpmp_active);
        assert!(!canvas.awaiting_server_auto_settings);
        canvas.current_dialog = Some(HopThongBao::new_auto_hpmp(80, 40, true, 300, 300, canvas.h_command));
        canvas.on_enter();
        let saved = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&saved.data[4..7], &[1, 80, 40]);
        assert_eq!(&saved.data[7..], &original[3..]);
        assert_eq!(saved.data.len(), original.len() + 4);
        let key = canvas.auto_settings_record_key().unwrap();
        assert!(key.ends_with("_110003"));
        assert_eq!(load_rms(&key).as_deref(), Some(&saved.data[4..]));
        canvas.perform_command(&LenhGiaoDien::new("Tự hồi", 71, 0, NoiNhanLenh::GameScreen));
        let disabled = sent.try_iter().find(|m| m.command == 55 && m.data.starts_with(&[0, 3])).unwrap();
        assert_eq!(&disabled.data[4..7], &[0, 80, 40]);
        assert_eq!(&disabled.data[7..], &original[3..]);
        canvas.handle_server_message(auto_rms_packet(&original));
        assert!(!canvas.game.auto_hpmp_enabled && !canvas.game.hud.auto_hpmp_active);
    }

    #[test]
    fn auto_hpmp_edits_during_login_merge_with_the_server_tail_instead_of_reverting() {
        let mut canvas = auto_settings_fixture(110_004, "auto-late-test.invalid");
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.awaiting_server_auto_settings = true;
        canvas.current_dialog = Some(HopThongBao::new_auto_hpmp(90, 20, false, 300, 300, canvas.h_command));
        canvas.on_enter();
        assert!(!sent.try_iter().any(|m| m.command == 55 && m.data.starts_with(&[0, 3])));
        for malformed in [&[1, 50, 50][..], &[1, 100, 20, 0, 0, 0, 0, 0][..], &[2, 50, 50, 0, 0, 0, 0, 0][..]] {
            canvas.handle_server_message(auto_rms_packet(malformed));
            assert!(canvas.awaiting_server_auto_settings);
        }
        let remote = [0, 10, 10, 1, 4, 1, 2, 1, 1, 0];
        canvas.handle_server_message(auto_rms_packet(&remote));
        assert_eq!((canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (90, 20));
        assert!(canvas.game.auto_hpmp_enabled && canvas.game.hud.auto_hpmp_active);
        let saved = sent.try_recv().unwrap();
        assert_eq!(&saved.data[4..7], &[1, 90, 20]);
        assert_eq!(&saved.data[7..], &remote[3..]);
        canvas.handle_server_message(auto_rms_packet(&remote));
        assert_eq!((canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (90, 20));
        assert!(sent.try_recv().is_err());

        // A cached Java record must also wait for the fresh server tail before saving.
        canvas.awaiting_server_auto_settings = true;
        canvas.current_dialog = Some(HopThongBao::new_auto_hpmp(80, 30, false, 300, 300, canvas.h_command));
        canvas.on_enter();
        assert!(sent.try_recv().is_err());
        let fresh = [0, 10, 10, 0, 2, 0, 1, 1, 0, 1, 55];
        canvas.handle_server_message(auto_rms_packet(&fresh));
        let merged = sent.try_recv().unwrap();
        assert_eq!(&merged.data[4..7], &[1, 80, 30]);
        assert_eq!(&merged.data[7..], &fresh[3..]);
    }

    #[test]
    fn auto_hpmp_is_isolated_by_character_and_missing_server_records_use_the_correct_fallback() {
        let mut canvas = auto_settings_fixture(110_005, "auto-isolation-test.invalid");
        canvas.awaiting_server_auto_settings = true;
        canvas.handle_server_message(auto_rms_packet(&[1, 60, 20, 1, 3, 2, 1, 1, 0]));
        let first_key = canvas.auto_settings_record_key().unwrap();
        canvas.game.reset_for_char_select(300, 300, true);
        canvas.enter_game_with_character(110_006);
        canvas.restore_auto_hpmp_settings();
        assert_eq!((canvas.game.auto_hpmp_enabled, canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (false, 50, 50));
        assert!(!canvas.game.hud.auto_hpmp_active);
        assert!(canvas.server_auto_settings.is_none());
        assert_ne!(first_key, canvas.auto_settings_record_key().unwrap());
        canvas.enter_game_with_character(110_005);
        canvas.restore_auto_hpmp_settings();
        assert_eq!((canvas.game.auto_hpmp_enabled, canvas.game.auto_hp_pct, canvas.game.auto_mp_pct), (true, 60, 20));
        canvas.awaiting_server_auto_settings = true;
        let mut missing = GoiTin::new_out(55);
        missing.write_byte(3);
        missing.write_short(-1); // Java treats non-positive lengths as a missing record.
        canvas.handle_server_message(missing);
        assert!(!canvas.awaiting_server_auto_settings);
        assert_eq!(&canvas.current_auto_settings_bytes()[3..], &[1, 3, 2, 1, 1, 0]);
        canvas.game.reset_for_char_select(300, 300, true);
        canvas.enter_game_with_character(110_007);
        canvas.awaiting_server_auto_settings = true;
        canvas.handle_server_message(auto_rms_packet(&[]));
        assert_eq!(canvas.current_auto_settings_bytes(), [0, 50, 50, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn player_menu_obeys_clan_role_party_size_and_map_type() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_map.type_map = 2;
        canvas.game.social.party = Some(crate::model::social::NhomChoi {
            members: vec![crate::model::social::ThanhVienNhom::default(); 5],
            ..Default::default()
        });
        for role in [None, Some(122), Some(125), Some(126), Some(127)] {
            canvas.game.player.main.my_clan = role.map(|chuc_vu| BangCuaNhanVat {
                id: 1, id_icon: 1, short_name: "VN".into(), chuc_vu,
            });
            canvas.open_game_menu(LoaiMenuGame::PlayerContext { id: 7, name: "Người chơi".into() });
            let actions: Vec<_> = canvas.menu2.menu_items.iter().map(|cmd| cmd.sub_index).collect();
            assert!(!actions.contains(&3));
            assert!(!actions.contains(&5));
            assert_eq!(actions.contains(&6), matches!(role, Some(126 | 127)));
        }
    }

    #[test]
    fn npc_kind_selects_the_menu_and_exact_actor_wins_over_a_wire_alias() {
        let mut canvas = KhungGame::new(423, 383);
        let mut bot = DoiTuongGame::new_player(901, CAT_PLAYER, "NPC dạng người", 90, 90);
        bot.is_bot = -5;
        bot.is_person = 1;
        bot.id_big_avatar = 510;
        bot.name_giaotiep = "Cửa hàng".into();
        bot.info_object = "Lời thoại phụ".into();
        canvas.game.add_or_update_object(bot);
        let mut npc = DoiTuongGame::new_npc("NPC thị trấn".into(), "Nói chuyện".into(), -5, 2, 90, 90, 1);
        npc.is_person = 1;
        canvas.game.add_or_update_object(npc);
        canvas.game.start_npc_interaction(-5, CAT_NPC, None);
        assert!(matches!(
            canvas.game.pending_menu_request.take(),
            Some(LoaiMenuGame::NpcTalk { speaker_name, talk_text, .. })
                if speaker_name == "NPC thị trấn" && talk_text.is_empty()
        ));
        canvas.game.start_npc_interaction(901, CAT_PLAYER, None);
        assert!(matches!(
            canvas.game.pending_menu_request.take(),
            Some(LoaiMenuGame::SimpleNpcMenu { title, items })
                if title == "Giao tiếp" && items.len() == 1 && items[0].caption == "Cửa hàng"
        ));
    }

    #[test]
    fn an_empty_npc_reply_cannot_leave_an_old_menu_clickable() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.open_game_menu(LoaiMenuGame::SimpleNpcMenu {
            title: "NPC".into(),
            items: vec![LenhGiaoDien::new("Cửa hàng", 50, -4, NoiNhanLenh::GameScreen)],
        });
        let mut reply = GoiTin::new_out(-30);
        reply.write_short(-4);
        reply.write_byte(1);
        reply.write_byte(0);
        reply.write_utf("Hiện không có lựa chọn.");
        canvas.handle_server_message(reply);
        assert!(!canvas.menu2.is_show_menu);
        assert!(canvas.game.pending_dynamic_menu.is_none());
        assert!(canvas.current_dialog.is_some());
    }

    #[test]
    fn trade_keeps_offers_from_different_item_categories_separate() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(423, 383);
        canvas.game.inven.inventory = vec![
            VatPham { id: 42, item_category: 3, ..Default::default() },
            VatPham { id: 42, item_category: 4, ..Default::default() },
        ];
        let mut open = GoiTin::new_out(36);
        open.write_byte(1);
        open.write_utf("Bạn giao dịch");
        canvas.handle_phase4_message(&open);
        for index in [0, 1, 0] {
            canvas.game.buy_sell_screen.id_select = index;
            canvas.game.handle_phase4_key(5, None, &canvas.fonts, canvas.w, canvas.h);
        }
        let offered: Vec<_> = canvas.game.social.trade.my_items.iter().flatten()
            .map(|item| (item.item_category, item.id)).collect();
        assert_eq!(offered, [(4, 42)]);
    }

    #[test]
    fn trade_enter_cannot_change_a_locked_offer() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(423, 383);
        canvas.game.inven.inventory = vec![
            VatPham { id: 1, item_category: 3, ..Default::default() },
            VatPham { id: 2, item_category: 3, ..Default::default() },
        ];
        let mut open = GoiTin::new_out(36);
        open.write_byte(1);
        open.write_utf("Bạn giao dịch");
        canvas.handle_phase4_message(&open);
        canvas.game.social.trade.type_lock = 0;
        canvas.game.handle_phase4_key(5, None, &canvas.fonts, canvas.w, canvas.h);
        for lock in [1, 2] {
            canvas.game.social.trade.type_lock = lock;
            for index in [0, 1] {
                canvas.game.buy_sell_screen.id_select = index;
                canvas.game.handle_phase4_key(5, None, &canvas.fonts, canvas.w, canvas.h);
            }
            let offered: Vec<_> = canvas.game.social.trade.my_items.iter().flatten()
                .map(|item| item.id).collect();
            assert_eq!(offered, [1]);
        }
    }

    #[test]
    fn ring_slot_menu_tracks_the_selected_item_across_inventory_refresh() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(423, 383);
        canvas.game.inven.inventory = vec![
            VatPham { id: 1, item_category: 3, type_only_item: 4, ..Default::default() },
            VatPham { id: 2, item_category: 3, type_only_item: 4, ..Default::default() },
        ];
        canvas.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx: 0 }, None, &mut canvas.is_touch);
        let menu = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(menu);
        let bottom = canvas.menu2.menu_items[1].clone();

        canvas.game.inven.inventory.swap(0, 1);
        canvas.perform_command(&bottom);
        assert_eq!(canvas.game.inven.equip_player[&9].id, 1);
        assert_eq!(canvas.game.inven.inventory[0].id, 2);

        canvas.perform_command(&bottom);
        assert_eq!(canvas.game.inven.equip_player[&9].id, 1);
        assert_eq!(canvas.game.inven.inventory[0].id, 2);
        assert!(canvas.current_dialog.is_some());
    }

    #[test]
    fn trade_scroll_clicks_the_inventory_item_in_the_visible_row() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.game.inven.inventory = (1..=24).map(|id| VatPham {
            id, item_category: 3, ..Default::default()
        }).collect();
        let mut open = GoiTin::new_out(36);
        open.write_byte(1);
        open.write_utf("Bạn giao dịch");
        canvas.handle_phase4_message(&open);
        let screen = &canvas.game.buy_sell_screen;
        let (x, y) = (screen.x + screen.w / 2 + 2, screen.y + 17 + screen.w_slot + 2);

        canvas.on_scroll(i32::MAX);
        canvas.pointer_pressed(x, y);
        canvas.pointer_released(x, y);
        canvas.update();
        assert!(canvas.game.social.trade.my_items.iter().all(Option::is_none));
        assert_eq!(canvas.game.buy_sell_screen.details.as_ref().unwrap().item.id, 7);
        canvas.pointer_pressed(x, y); canvas.pointer_released(x, y); canvas.update();
        assert_eq!(canvas.game.social.trade.my_items[0].as_ref().unwrap().id, 7);

        canvas.handle_phase4_message(&open);
        assert_eq!(canvas.game.buy_sell_screen.scroll_y, 0);
        for _ in 0..32 {
            canvas.game.handle_phase4_key(8, None, &canvas.fonts, canvas.w, canvas.h);
        }
        assert_eq!(canvas.game.buy_sell_screen.id_select, 23);
        assert_eq!(canvas.game.buy_sell_screen.scroll_y, 2 * canvas.game.buy_sell_screen.w_slot);
    }

    #[test]
    fn server_cancellation_discards_the_trade_chat_draft() {
        use crate::ui::input_dialog::MucDichNhap;
        let mut canvas = KhungGame::new(423, 383);
        let mut open = GoiTin::new_out(36);
        open.write_byte(1);
        open.write_utf("Bạn giao dịch");
        canvas.handle_phase4_message(&open);

        let trade = &canvas.game.buy_sell_screen;
        let (x, y) = (trade.x + 180, trade.y + trade.h - 17);
        canvas.game.handle_phase4_pointer(x, y, &canvas.load_map, canvas.w, canvas.h, None, &canvas.fonts);
        let draft = canvas.game.input_dialog.purpose.clone();
        assert_eq!(draft, MucDichNhap::TradeChat { partner: "Bạn giao dịch".into() });
        canvas.game.input_dialog.fields[0].set_text("Tin nhắn riêng trong giao dịch");
        canvas.handle_phase4_message(&GoiTin::new_in(36, vec![6]));
        assert!(!canvas.game.input_dialog.is_show);
        assert!(canvas.game.input_dialog.fields.is_empty());
        canvas.game.submit_input_dialog(draft, vec!["Tin nhắn riêng".into()], None, &canvas.fonts);
        assert!(canvas.game.social.trade.chat_self.is_empty());
    }

    #[test]
    fn rectangular_map_uses_its_height_for_portal_and_discards_old_interaction() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_map.map_w = 40;
        canvas.load_map.map_h = 10;
        canvas.load_map.map_type = vec![crate::map::load_map::T_MAP_NORMAL; 400];
        canvas.open_game_menu(LoaiMenuGame::SimpleNpcMenu {
            title: "NPC map cũ".into(),
            items: vec![LenhGiaoDien::new("Nhiệm vụ", 51, -3, NoiNhanLenh::GameScreen)],
        });
        canvas.game.pending_menu_request = Some(LoaiMenuGame::NpcInfoMessage { text: "Lời thoại cũ".into() });
        canvas.game.tab_screen.open_shop();
        canvas.is_pointer_select = true;

        let mut map = GoiTin::new_out(12);
        map.write_short(8);
        map.write_short(4);
        map.write_short(5);
        map.write_short(8);
        map.write_utf("Map mới");
        map.write_short(0);
        map.write_byte(-1);
        map.write_short(0);
        map.write_byte(1);
        map.write_short(400);
        map.write_short(180);
        map.write_utf("Cổng phía nam");
        canvas.handle_server_message(map);

        let gate = &canvas.load_map.vec_point_change[0];
        assert_eq!((gate.y, gate.dis, gate.vy), (180, 3, 1));
        assert!(!canvas.menu2.is_show_menu);
        assert!(!canvas.game.tab_screen.is_show);
        assert!(!canvas.is_pointer_select);
        assert!(canvas.game.pending_menu_request.is_none());
    }

    #[test]
    fn quick_menu_at_300_can_drag_and_select_the_last_command() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.hud.sync_quick_state(true, true, true);
        canvas.game.hud.show_quick_menu = true;
        let (x, y, cell, visible) = canvas.game.hud.quick_bar_geometry();
        assert_eq!((x, y, cell, visible), (30, 260, 40, 6));
        let last_x = x + visible as i32 * cell - cell / 2;
        let center_y = y + cell / 2;
        canvas.game.hud.update_quick_hover(last_x, center_y, true);
        assert_eq!(canvas.game.hud.quick_hover_idx, Some(5));

        canvas.pointer_pressed(last_x, center_y);
        canvas.pointer_dragged(x + 70, center_y);
        canvas.pointer_released(x + 5, center_y);
        assert!(!canvas.is_pointer_select);
        assert!(canvas.game.hud.show_quick_menu);
        canvas.game.hud.update_quick_hover(last_x, center_y, true);
        assert_eq!(canvas.game.hud.quick_hover_idx, Some(9));
        assert!(canvas.on_horizontal_scroll(-160));
        canvas.game.hud.update_quick_hover(last_x, center_y, true);
        assert_eq!(canvas.game.hud.quick_hover_idx, Some(5));
        canvas.on_scroll(240);

        canvas.game.handle_pointer_overlay_or_world(
            last_x, center_y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        );
        assert!(matches!(canvas.game.pending_menu_request, Some(LoaiMenuGame::ConfirmLogout)));
    }

    #[test]
    fn a_vertical_menu_drag_reaches_its_last_row_without_activating_it() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        let items = (0..12).map(|i| LenhGiaoDien::new(&format!("Mục {i}"), 51, i, NoiNhanLenh::GameScreen)).collect();
        canvas.open_game_menu(LoaiMenuGame::SimpleNpcMenu { title: "Danh sách mẫu".into(), items });
        let x = canvas.menu2.menu_x + canvas.menu2.w / 2;
        let y = canvas.menu2.menu_y + canvas.menu2.menu_w * (canvas.menu2.size_menu - 1) + 10;
        assert!(canvas.menu2.cmx_lim > 0);
        canvas.pointer_pressed(x, y);
        canvas.pointer_dragged(x, y - 80);
        canvas.pointer_released(x, y - 190);
        assert_eq!(canvas.menu2.cmx, canvas.menu2.cmx_lim);
        assert_eq!(canvas.menu2.normal_item_at(x, y), Some(11));
        assert!(!canvas.is_pointer_select);
        assert!(canvas.menu2.is_show_menu);
    }

    #[test]
    fn shop_details_at_300_open_before_purchase_and_show_gems() {
        use crate::model::item::{MauThuocTinh, ChiTietThuocTinh, VatPham, LoaiCuaHang};
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.attr_meta[2] = MauThuocTinh { name: "Ô ngọc".into(), is_percent: 4, color: 0 };
        canvas.game.inven.attr_meta[3] = MauThuocTinh { name: "Phòng thủ".into(), is_percent: 0, color: 4 };
        canvas.game.inven.material_tem.insert(8, VatPham { id: 8, image_id: 40, ..Default::default() });
        let gem = crate::clib::m_image::Anh {
            width: 6, height: 6, pixels: vec![0xff36e917; 36],
        };
        canvas.game.inven.store_loaded_image(5540, gem);
        let item = VatPham {
            id: 12, item_category: 3, price_item: 50, item_name: "Áo thử".into(),
            minfo: vec![ChiTietThuocTinh::new(2, 8), ChiTietThuocTinh::new(2, -1), ChiTietThuocTinh::new(3, 25)],
            ..Default::default()
        };
        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Cửa hàng".into(), vec![item], LoaiCuaHang::Normal, 11,
        ));
        canvas.game.tab_screen.open_shop();
        let x = canvas.game.tab_screen.x_begin + 5;
        let y = canvas.game.tab_screen.y_begin + 5;
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(ThaoTacTab::None));
        let mut g = DoHoa::new(300, 300);
        canvas.paint(&mut g);
        assert!(g.buffer.contains(&0x36e917));
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(ThaoTacTab::OpenShopBuyMenu { idx: 0 }));
        let request = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(request);
        let details = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Xem chi tiết").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&details);
        assert_eq!(canvas.menu2.npc_speaker_name, "Áo thử");
        let text = canvas.menu2.run_text.as_ref().unwrap();
        assert!(text.dlg_chain_info.iter().zip(&text.line_colors)
            .any(|(line, color)| line == "Phòng thủ: 25" && *color == 4));
        let x = text.dlg_focus_x + 8;
        let y = text.dlg_focus_y - 17;
        canvas.paint(&mut g);
        assert_eq!(g.buffer[(y * 300 + x) as usize], 0x36e917);
    }

    #[test]
    fn compact_shop_confirms_bulk_purchase_and_keeps_the_selected_item_after_reorder() {
        use crate::model::item::VatPham;
        use crate::ui::input_dialog::MucDichNhap;

        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        let potion = VatPham {
            id: 12, item_category: 4, price_item: 150, price_type: 1, item_name: "Thuốc mẫu".into(),
            ..Default::default()
        };
        let other = VatPham { id: 13, item_category: 7, price_item: 1, ..Default::default() };
        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Cửa hàng".into(), vec![potion, other], LoaiCuaHang::Normal, 11,
        ));
        canvas.game.tab_screen.open_shop();
        canvas.on_enter();
        let ten = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Mua 10").unwrap().clone();
        let thirty = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Mua 30").unwrap().clone();
        let custom = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Mua nhiều").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.game.inven.active_shop.as_mut().unwrap().items.swap(0, 1);
        for (cmd, quantity, total) in [(ten, 10, "1.500 Ngọc"), (thirty, 30, "4.500 Ngọc")] {
            canvas.perform_command(&cmd);
            let confirm = canvas.current_dialog.as_ref().unwrap();
            assert!(confirm.str_info.join(" ").contains(total));
            let buy = confirm.cmd_list.iter().find(|cmd| cmd.caption == "Có").unwrap().clone();
            assert_eq!(buy.sub_index, quantity);
            assert_eq!(buy.shop_item_target, cmd.shop_item_target);
            canvas.perform_command(&buy);
            assert!(canvas.current_dialog.is_none());
        }
        canvas.perform_command(&custom);
        assert!(canvas.game.input_dialog.is_show);
        assert!(matches!(canvas.game.input_dialog.purpose, MucDichNhap::BuyCustomQty {
            item_id: 12, unit_price: 150, price_type: 1, ..
        }));
    }

    #[test]
    fn shop_enter_keeps_player_stall_and_hair_actions_in_their_own_flows() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        let potion = VatPham { id: 12, item_category: 4, price_item: 150, ..Default::default() };
        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Quầy mẫu".into(), vec![potion], LoaiCuaHang::OtherPlayer, 24,
        ));
        canvas.game.tab_screen.open_shop();
        canvas.on_enter();
        let actions: Vec<_> = canvas.menu2.menu_items.iter().map(|cmd| cmd.caption.as_str()).collect();
        assert_eq!(actions, ["Mua", "Xem chi tiết"]);
        let buy = canvas.menu2.menu_items[0].clone();
        assert_eq!((buy.index_menu, buy.sub_index), (111, 24));
        canvas.menu2.do_close_menu();

        let mut refresh = GoiTin::new_out(-102);
        refresh.write_byte(3);
        refresh.write_byte(1);
        refresh.write_byte(4);
        refresh.write_short(20);
        refresh.write_short(3);
        refresh.write_int(400);
        canvas.handle_server_message(refresh);
        let listing = &canvas.game.inven.own_store_items[0];
        assert_eq!((listing.id, listing.num_potion, listing.price_item), (20, 3, 400));
        assert_eq!(canvas.game.inven.active_shop.as_ref().unwrap().id_seller, 24);
        assert_eq!(canvas.game.inven.active_shop.as_ref().unwrap().items[0].id, 12);
        canvas.game.inven.active_shop.as_mut().unwrap().id_seller = 25;
        canvas.perform_command(&buy);
        assert!(canvas.current_dialog.is_some());
        canvas.current_dialog = None;

        let hair = VatPham { id: 8, item_category: 6, image_id: 10, item_name: "Tóc mẫu".into(), ..Default::default() };
        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Tiệm tóc".into(), vec![hair], LoaiCuaHang::Hair, 0,
        ));
        canvas.game.player.main.hair = 9;
        canvas.on_enter();
        let confirm = canvas.current_dialog.as_ref().unwrap();
        assert!(confirm.cmd_list.iter().any(|cmd| cmd.caption == "Sử dụng"));
        canvas.current_dialog = None;
        canvas.game.player.main.hair = 10;
        canvas.on_enter();
        assert!(canvas.current_dialog.as_ref().unwrap().str_info.join(" ").contains("đang dùng kiểu tóc"));
    }

    #[test]
    fn market_ticket_opens_store_and_stages_a_priced_stack_before_publishing() {
        use crate::model::item::{VatPham, MonBan, STORE_TICKET_TYPE};
        use crate::net::phase4_service::GoiLenhPhu;
        use crate::ui::input_dialog::MucDichNhap;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.inventory = vec![
            VatPham { id: 18, item_category: 4, type_potion: STORE_TICKET_TYPE,
                item_name: "Vé mua bán".into(), ..Default::default() },
            VatPham { id: 23, item_category: 7, num_potion: 10, item_name: "Đá mẫu".into(), ..Default::default() },
        ];
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        canvas.on_enter();
        canvas.on_enter();
        assert!(canvas.game.inven.is_own_store());
        assert_eq!(canvas.game.tab_screen.select_tab, 0);
        assert_eq!(canvas.game.inven.inventory.len(), 2);

        canvas.game.tab_screen.id_select = 1;
        canvas.on_enter();
        assert_eq!(canvas.menu2.menu_items[0].caption, "Đặt giá");
        canvas.on_enter();
        assert_eq!(canvas.game.input_dialog.purpose, MucDichNhap::StoreSetPrice { category: 7, item_id: 23 });
        canvas.game.input_dialog.fields[0].set_text("900");
        canvas.game.input_dialog.fields[1].set_text("3");
        canvas.on_enter();
        canvas.update();
        assert!(canvas.game.inven.store_draft.is_empty());
        assert!(canvas.current_dialog.as_ref().unwrap().str_info.join(" ").contains("900 Vàng"));
        canvas.on_enter();
        let offer = MonBan { item_id: 23, category: 7, price: 900, quantity: 3 };
        assert_eq!(canvas.game.inven.store_draft, [offer]);
        assert_eq!(canvas.game.inven.active_shop.as_ref().unwrap().items[0].num_potion, 3);
        assert_eq!(canvas.game.inven.inventory[1].num_potion, 10);

        canvas.game.tab_screen.select_tab = 1;
        canvas.game.tab_screen.id_select = 0;
        canvas.on_enter();
        assert_eq!(canvas.menu2.menu_items[0].caption, "Hoàn thành");
        canvas.on_enter();
        assert_eq!(canvas.game.input_dialog.purpose, MucDichNhap::StoreOpenShop);
        let message = GoiLenhPhu::build_store_open(&canvas.game.inven.store_draft, "Đá tốt");
        let mut reader = message.reader();
        assert_eq!(message.command, -102);
        assert_eq!((reader.read_byte(), reader.read_byte()), (Some(0), Some(1)));
        assert_eq!((reader.read_short(), reader.read_int(), reader.read_short(), reader.read_byte()),
            (Some(23), Some(900), Some(3), Some(7)));
        assert_eq!(reader.read_utf().as_deref(), Some("Đá tốt"));

        canvas.game.inven.inventory[1].num_potion = 2;
        assert!(!canvas.game.inven.store_offer_is_available(offer));
        canvas.on_enter();
        canvas.update();
        assert!(canvas.current_dialog.as_ref().unwrap().str_info.join(" ").contains("Kiểm tra lại"));
        assert_eq!(canvas.game.inven.store_draft, [offer]);
        canvas.on_enter();

        let mut opened = GoiTin::new_out(-102);
        opened.write_byte(1);
        opened.write_short(canvas.game.player.main.id as i16);
        opened.write_utf("Đá tốt");
        canvas.handle_server_message(opened);
        assert!(canvas.game.inven.own_store_open);
        assert!(canvas.game.inven.store_draft.is_empty());
        canvas.on_enter();
        assert_eq!(canvas.menu2.menu_items[0].caption, "Nghỉ bán");
        assert_eq!(GoiLenhPhu::build_store_close().data, [4]);
    }

    #[test]
    fn compact_skill_can_assign_a_learned_skill_and_blocks_a_bonus_only_skill() {
        use crate::skill::{HOTKEY_NULL, HOTKEY_SKILL};
        use crate::screen::tab_screen::TAB_SKILL;
        let mut canvas = KhungGame::new(300, 300);
        assert!(canvas.game.skills.skills.is_empty());
        assert_eq!(canvas.game.skills.hotkeys[0][0].kind, HOTKEY_NULL);
        canvas.load_demo_map();
        canvas.game.player.diem_ky_nang = 0;
        canvas.game.tab_screen.open_hero_tabs(TAB_SKILL);
        let tab = &canvas.game.tab_screen;
        let x = tab.x_begin + (tab.w_black % 8) / 2 + tab.w_black / 4;
        let y = tab.y_begin + tab.w_one_item / 2 + 14 + 44 + 11;
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(ThaoTacTab::None));
        assert!(canvas.game.pending_menu_request.is_none());
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(ThaoTacTab::OpenSkillDetails { idx: 1 }));
        let request = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(request);
        assert!(canvas.menu2.w <= 180);
        assert_eq!(canvas.menu2.name_menu, "Gán phím");
        assert_eq!(canvas.menu2.menu_w, 24);
        assert_eq!(canvas.menu2.menu_items.len(), 5);
        let slot = canvas.menu2.menu_items[1].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&slot);
        assert_eq!(canvas.game.skills.usable_hotkey(1).id, 1);

        canvas.game.inven.attr_meta[0] = crate::model::item::MauThuocTinh {
            name: "Sức đánh".into(), is_percent: 0, color: 0,
        };
        let skill = canvas.game.skills.skills.iter_mut().find(|skill| skill.id == 1).unwrap();
        let mut level = skill.levels[0].clone();
        level.minfo = vec![crate::model::item::ChiTietThuocTinh::new(0, 125)];
        level.plus_hp = 50;
        skill.levels = vec![skill.levels[0].clone(); 5];
        skill.levels[3] = level;
        canvas.game.skills.cur_lv_skill[1] = 3;
        canvas.game.skills.plus_lv_skill[1] = 1;
        canvas.open_skill_readout(1);
        assert!(canvas.menu2.name_menu.contains("Sức đánh: 125"));
        assert!(canvas.menu2.name_menu.contains("Tăng HP: 5%"));
        canvas.menu2.do_close_menu();

        canvas.game.skills.cur_lv_skill[1] = 0;
        canvas.game.skills.plus_lv_skill[1] = 2;
        canvas.game.skills.hotkeys[0][2].set_hotkey(1, HOTKEY_SKILL, 0);
        assert_eq!(canvas.game.skills.usable_hotkey(1).kind, HOTKEY_NULL);
        assert_eq!(canvas.game.skills.usable_hotkey(2).id, 0);
        canvas.game.start_or_approach_skill(1, None);
        assert!(canvas.game.pending_attack.is_none());
        canvas.open_game_menu(LoaiMenuGame::SkillDetails { skill_id: 1 });
        assert_eq!(canvas.game.skills.learned_level(1), 0);
        assert!(!canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Gán phím"));
        let details = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Xem chi tiết").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&details);
        assert!(canvas.menu2.name_menu.contains("Cộng thêm +2"));
        assert!(canvas.menu2.w <= 200);

        let saved = canvas.game.skills.hotkey_bytes();
        let mut skills = crate::skill::BoKyNang::default();
        assert!(skills.restore_hotkeys(&saved[..60]));
        assert_eq!((skills.hotkeys[0][1].kind, skills.hotkeys[0][1].id), (HOTKEY_SKILL, 1));
    }

    #[test]
    fn hotkey_assignment_and_active_page_survive_reentry_with_a_different_world_id() {
        use crate::skill::HOTKEY_SKILL;
        let character_id = 101_001;
        let mut canvas = KhungGame::new(300, 300);
        let server = canvas.index_server as usize;
        let fixture_host = "hotkey-persistence-test.invalid";
        canvas.sys.list_server[server].host = fixture_host.into();
        canvas.load_demo_map();
        canvas.enter_game_with_character(character_id);
        canvas.game.player.main.id = -123;
        canvas.current_screen = LoaiManHinh::Game;
        assert!(canvas.handle_game_shortcut("r"));
        assert_eq!(canvas.game.skills.level_tab, 1);
        canvas.open_game_menu(LoaiMenuGame::HotkeySlotMenu { is_skill: true, id: 1, type_potion: 0 });
        let slot = canvas.menu2.menu_items[0].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&slot);
        let key = canvas.hotkey_record_key().unwrap();
        assert!(key.ends_with("_101001"));

        let mut reopened = KhungGame::new(300, 300);
        reopened.index_server = canvas.index_server;
        reopened.sys.list_server[server].host = fixture_host.into();
        reopened.enter_game_with_character(character_id);
        let mut info = GoiTin::new_out(3);
        info.write_short(-456);
        info.write_utf("hotkey fixture");
        reopened.handle_server_message(info);
        assert_eq!(reopened.game.player.main.id, -456);
        assert_eq!(reopened.game.skills.level_tab, 1);
        let assigned = &reopened.game.skills.hotkeys[1][0];
        assert_eq!((assigned.kind, assigned.id), (HOTKEY_SKILL, 1));

        let mut remote = crate::skill::BoKyNang::default();
        remote.hotkeys[1][0].set_hotkey(7, HOTKEY_SKILL, 0);
        let bytes = remote.server_hotkey_bytes();
        assert_eq!(bytes.len(), 60);
        let mut packet = GoiTin::new_out(55);
        packet.write_byte(0);
        packet.write_short(60);
        packet.data.extend_from_slice(&bytes);
        reopened.awaiting_server_hotkeys = true;
        reopened.handle_server_message(packet.clone());
        assert_eq!(reopened.game.skills.hotkeys[1][0].id, 7);
        assert_eq!(reopened.game.skills.level_tab, 1);
        assert_eq!(load_rms(&key).as_deref(), Some(reopened.game.skills.hotkey_bytes().as_slice()));

        reopened.awaiting_server_hotkeys = true;
        reopened.game.skills.hotkeys[1][0].set_hotkey(9, HOTKEY_SKILL, 0);
        reopened.save_hotkey_assignment();
        reopened.handle_server_message(packet);
        assert_eq!(reopened.game.skills.hotkeys[1][0].id, 9);

        reopened.game.inven.seed_demo_items();
        reopened.game.inven.inventory.retain(|item| item.item_category == 4);
        for item in &mut reopened.game.inven.inventory {
            item.id += 50;
        }
        reopened.current_dialog = Some(HopThongBao::new_auto_hpmp(40, 30, false, 300, 300, reopened.h_command));
        reopened.on_enter();
        assert_eq!((reopened.game.skills.hotkeys[1][4].id, reopened.game.skills.hotkeys[1][3].id), (50, 51));
        assert_eq!(load_rms(&key).as_deref(), Some(reopened.game.skills.hotkey_bytes().as_slice()));
    }

    #[test]
    fn moving_a_chest_stack_checks_quantity_and_preserves_the_rest() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.game.inven.inventory.push(crate::model::item::VatPham {
            item_category: 7, id: 4, num_potion: 15, item_name: "Đá mẫu".into(), ..Default::default()
        });
        canvas.game.apply_tab_action(ThaoTacTab::DepositChestItem { idx: 0 }, None, &mut canvas.is_touch);
        assert!(canvas.game.input_dialog.is_show);
        let purpose = canvas.game.input_dialog.purpose.clone();
        canvas.game.submit_input_dialog(purpose.clone(), vec!["16".into()], None, &canvas.fonts);
        assert!(canvas.game.inven.chest.is_empty());
        canvas.game.submit_input_dialog(purpose, vec!["6".into()], None, &canvas.fonts);
        assert_eq!(canvas.game.inven.inventory[0].num_potion, 9);
        assert_eq!(canvas.game.inven.chest[0].num_potion, 6);
        canvas.game.move_chest_item(true, 7, 4, 2, None);
        assert_eq!(canvas.game.inven.inventory[0].num_potion, 11);
        assert_eq!(canvas.game.inven.chest[0].num_potion, 4);
    }

    #[test]
    fn sailing_retries_speed_at_two_second_intervals_until_confirmed_or_exhausted() {
        for confirm_second_request in [true, false] {
            let mut canvas = KhungGame::new(300, 300);
            let (session, sent) = PhienMang::recording();
            canvas.session = session;
            canvas.load_map.id_map = 19;
            canvas.handle_ship_status(0, 120);
            let start = canvas.ship_trip.as_ref().unwrap().next_speed_attempt_ms;

            canvas.request_ship_speed(start);
            let packet = sent.try_recv().unwrap();
            assert_eq!((packet.command, packet.data), (-98, vec![2]));
            canvas.request_ship_speed(start + 1_999);
            assert!(sent.try_recv().is_err());
            canvas.request_ship_speed(start + 2_000);
            assert_eq!(sent.try_recv().unwrap().data, vec![2]);

            if confirm_second_request {
                canvas.handle_ship_status(2, 0);
                let trip = canvas.ship_trip.as_ref().unwrap();
                assert!(trip.speed_confirmed);
                assert_eq!(trip.next_arrival_request_ms, trip.end_ms);
            }
            canvas.request_ship_speed(start + 4_000);
            assert_eq!(sent.try_iter().count(), usize::from(!confirm_second_request));
            canvas.request_ship_speed(start + 6_000);
            assert!(sent.try_recv().is_err());
        }
    }

    #[test]
    fn sailing_wait_notice_does_not_require_confirmation() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.load_map.id_map = 19;
        canvas.handle_ship_status(0, 120);
        let mut wait = GoiTin::new_out(37);
        wait.write_utf(" Xin Chờ... ");
        wait.write_utf("");
        wait.write_byte(0);
        canvas.handle_server_message(wait.clone());
        assert!(canvas.current_dialog.is_none());
        let trip = canvas.ship_trip.as_ref().unwrap();
        assert!(!trip.speed_confirmed);
        assert!(trip.wait_notice_until_ms > current_time_millis());
        let original_end = trip.end_ms;
        canvas.handle_ship_status(2, 0);
        let trip = canvas.ship_trip.as_ref().unwrap();
        assert!(trip.speed_confirmed);
        assert_eq!(trip.wait_notice_until_ms, 0);
        assert!(trip.end_ms < original_end);

        canvas.start_ok_dialog("Không đủ ngọc để tăng tốc.");
        assert_eq!(canvas.current_dialog.as_ref().unwrap().str_info[0], "Không đủ ngọc để tăng tốc.");
        canvas.on_enter();
        assert!(canvas.current_dialog.is_none());
        canvas.current_screen = LoaiManHinh::Game;
        canvas.handle_server_message(wait);
        assert!(canvas.current_dialog.is_some());
    }

    #[test]
    fn event_packets_populate_the_mount_dialog_and_world_status() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.player.main.type_mount = 2;
        let mut mount = GoiTin::new_out(-110);
        mount.write_byte(0);
        mount.write_utf("Thú cưỡi mẫu");
        mount.write_short(12);
        mount.write_utf("34%");
        mount.write_byte(1);
        mount.write_byte(4);
        mount.write_utf("Yên thú");
        mount.write_byte(0);
        mount.write_byte(9);
        mount.write_short(32);
        mount.write_byte(0);
        mount.write_byte(2);
        mount.write_short(10);
        mount.write_byte(1);
        mount.write_byte(1);
        mount.write_byte(3);
        mount.write_int(70);
        mount.write_byte(0);
        mount.write_byte(1);
        mount.write_byte(1);
        mount.write_utf("Tốc độ 6");
        canvas.handle_server_message(mount);
        let mut mount_sheet = crate::clib::m_image::Anh::create_blank(18, 30);
        mount_sheet.pixels.fill(0xff23a67b);
        canvas.world_imgs.mount.insert(2, crate::game_objects::main_object::OAnh {
            img: Some(mount_sheet), time_null: 0,
        });
        let mut frame = DoHoa::new(300, 300);
        canvas.paint(&mut frame);
        let screen = &mut canvas.game.info_other;
        assert!(screen.is_show);
        assert_eq!(screen.target.name, "Thú cưỡi mẫu");
        assert_eq!(screen.target.type_mount, 2);
        assert_eq!(screen.mount_profile.as_ref().unwrap().stats, ["Tốc độ 6"]);
        let mount_pixel = ((screen.y_equip - 10) * 300 + screen.x + screen.w - 36) as usize;
        assert_eq!(frame.buffer[mount_pixel], 0x23a67b);
        let saddle = screen.equips.get(&4).unwrap();
        assert_eq!((&*saddle.item_name, saddle.image_id, saddle.minfo[0].value), ("Yên thú", 32, 70));
        let (x, y) = (screen.x_equip + 4 * screen.w_size + 5, screen.y_equip + 5);
        screen.handle_click(x, y, &canvas.fonts, &canvas.game.inven);
        assert_eq!(screen.id_select, Some(4));

        for (team, houses, players) in [(0, 3, 10), (4, 1, 5), (0, -1, 8)] {
            let mut arena = GoiTin::new_out(-94);
            arena.write_byte(team);
            arena.write_byte(houses);
            arena.write_short(players);
            arena.write_byte(1);
            canvas.handle_server_message(arena);
        }
        assert_eq!(canvas.game.social.arena_teams[..2], [Some((3, 8)), Some((1, 5))]);
        let mut duel = GoiTin::new_out(-101);
        duel.write_byte(1);
        duel.write_byte(30);
        canvas.handle_server_message(duel);
        assert!(canvas.game.social.duel_until_ms > current_time_millis());
        canvas.load_map.id_map = 67;
        let mut ship = GoiTin::new_out(-98);
        ship.write_byte(0);
        ship.write_short(30);
        canvas.handle_server_message(ship);
        assert!(canvas.current_screen == LoaiManHinh::Sailing);
        assert_eq!(canvas.ship_trip.as_ref().unwrap().route, 3);
        assert!(!canvas.menu2.is_show_menu);
    }

    #[test]
    fn equipment_shows_arena_points_from_the_player_health_packet() {
        use crate::screen::tab_screen::TAB_EQUIP;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.tab_screen.open_hero_tabs(TAB_EQUIP);
        let tab = &canvas.game.tab_screen;
        let row_height = (tab.h_black / 12).max(12);
        let icon_x = tab.x_begin + (tab.w_black / 5) * 4 + 4;
        let y = tab.y_begin + row_height * 7 - row_height / 2 + 3;
        let mut frame = DoHoa::new(300, 300);
        canvas.paint(&mut frame);
        let before = frame.buffer.clone();

        let mut packet = GoiTin::new_out(59);
        packet.write_int(30_000);
        packet.write_int(1_234);
        canvas.handle_server_message(packet);
        assert_eq!(canvas.game.player.suc_khoe, 30_000);
        assert_eq!(canvas.game.player.arena_points, 1_234);
        canvas.paint(&mut frame);
        let text_x = (icon_x + 12) as usize;
        assert!((y as usize..y as usize + 12).any(|row| {
            let from = row * 300 + text_x;
            frame.buffer[from..from + 23] != before[from..from + 23]
        }));

        let icon = crate::clib::m_image::Anh::create_image("/interface/arena_icn.png").unwrap();
        assert!(icon.pixels.iter().enumerate().any(|(i, &pixel)| {
            let row = i / icon.width as usize;
            let col = i % icon.width as usize;
            row < 9 && col < 10 && pixel >> 24 == 255
                && frame.buffer[(y as usize + row + 1) * 300 + icon_x as usize + col] == pixel & 0xffffff
        }));
    }

    #[test]
    fn quest_journal_opens_the_visible_row_and_shows_scrollable_progress() {
        use crate::model::item::DuLieuNhiemVu;
        use crate::screen::tab_screen::TAB_QUEST;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        let mut names = GoiTin::new_out(61);
        names.write_byte(0);
        names.write_byte(1);
        names.write_utf("Thảo dược");
        names.write_byte(0);
        names.write_byte(0);
        canvas.handle_server_message(names);

        let mut quests = GoiTin::new_out(52);
        quests.write_byte(2);
        quests.write_byte(2);
        quests.write_short(42);
        quests.write_boolean(true);
        quests.write_utf("Giúp đỡ Alisama");
        quests.write_byte(0);
        quests.write_utf(&"Dòng nội dung nhiệm vụ.\n".repeat(30));
        quests.write_utf("Gặp người giao nhiệm vụ.");
        quests.write_byte(-3);
        quests.write_byte(1);
        quests.write_short(0);
        quests.write_short(2);
        quests.write_short(5);

        quests.write_short(43);
        quests.write_boolean(false);
        quests.write_utf("Chuyển đồ");
        quests.write_byte(2);
        quests.write_utf("");
        quests.write_utf("Chỉ dẫn của NPC.");
        quests.write_byte(-4);
        quests.write_byte(-5);
        quests.write_utf("Giao đồ cho người nhận.");
        canvas.handle_server_message(quests);
        let delivery = &canvas.game.inven.quests_doing_sub[0];
        assert_eq!(delivery.id_npc_to, -5);
        assert_eq!(delivery.journal_detail(), "Giao đồ cho người nhận.");

        let list = &mut canvas.game.inven.quests_doing_main;
        list.insert(0, DuLieuNhiemVu { id: 41, is_main: true, name: "Nhiệm vụ khác".into(), ..Default::default() });
        for id in 50..65 {
            list.push(DuLieuNhiemVu { id, is_main: true, name: format!("Nhiệm vụ {id}"), ..Default::default() });
        }
        canvas.game.tab_screen.open_hero_tabs(TAB_QUEST);
        canvas.on_scroll(22);
        assert_eq!(canvas.game.tab_screen.scroll_y, 22);
        let x = canvas.game.tab_screen.x_begin + 12;
        let y = canvas.game.tab_screen.y_begin + 27;
        for expected in [ThaoTacTab::None, ThaoTacTab::ReadQuest { completed: false, id: 42, is_main: true }] {
            assert_eq!(canvas.game.handle_pointer_overlay_or_world(
                x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
            ), Some(expected));
        }
        canvas.game.inven.quests_doing_main.swap(0, 1);
        let menu = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(menu);
        assert_eq!(canvas.menu2.npc_speaker_name, "Giúp đỡ Alisama");
        let lines = &canvas.menu2.run_text.as_ref().unwrap().dlg_chain_info;
        assert_eq!(lines.last().map(String::as_str), Some("Thảo dược: 2/5"));
        assert!(canvas.menu2.cmx_lim > 0);
        canvas.on_scroll(i32::MAX);
        assert_eq!(canvas.menu2.cmx, canvas.menu2.cmx_lim);
        canvas.on_escape();
        assert!(canvas.game.tab_screen.is_show);
        assert!(!canvas.menu2.is_show_menu);

        canvas.open_game_menu(LoaiMenuGame::ReadQuest { completed: false, id: 42, is_main: true });
        let map = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Xem bản đồ").unwrap().clone();
        let cancel = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Hủy nhiệm vụ").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&cancel);
        assert!(canvas.current_dialog.as_ref().unwrap().cmd_list.iter().any(|cmd| cmd.quest_target == Some((42, true))));
        canvas.current_dialog = None;
        canvas.perform_command(&map);
        assert!(canvas.game.world_map.is_show);
        canvas.game.world_map.is_show = false;
        canvas.game.tab_screen.open_hero_tabs(TAB_QUEST);

        canvas.game.inven.quests_finish.push(DuLieuNhiemVu {
            id: 44, kind_state: 1, name: "Đã hoàn thành".into(),
            str_detail_help: "Nội dung đã hoàn thành.".into(), ..Default::default()
        });
        let x = canvas.game.tab_screen.x_begin + 3 * canvas.game.tab_screen.w_black / 4;
        canvas.game.handle_pointer_overlay_or_world(
            x, y - 20, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        );
        assert_eq!(canvas.game.tab_screen.quest_sub_tab, 1);
        canvas.on_enter();
        assert_eq!(canvas.menu2.npc_speaker_name, "Đã hoàn thành");
        assert_eq!(canvas.menu2.name_menu, "Nội dung đã hoàn thành.");
    }

    #[test]
    fn npc_quest_menu_follows_quest_identity_after_list_refresh() {
        use crate::model::item::DuLieuNhiemVu;
        let mut canvas = KhungGame::new(423, 383);
        let main = DuLieuNhiemVu {
            id: 17, is_main: true, id_npc_from: -3, name: "Nhiệm vụ chính".into(), ..Default::default()
        };
        let side = DuLieuNhiemVu { is_main: false, name: "Nhiệm vụ phụ".into(), ..main.clone() };
        canvas.game.inven.quests_available = vec![main, side];
        canvas.open_game_menu(LoaiMenuGame::NpcQuestList { npc_id: -3, raw_id: -3 });
        let command = canvas.menu2.menu_items[0].clone();
        canvas.menu2.do_close_menu();
        canvas.game.inven.quests_available.swap(0, 1);
        canvas.perform_command(&command);
        assert_eq!(canvas.current_dialog.as_ref().unwrap().quest_meta, Some((17, 0, 0)));
        canvas.game.inven.quests_available.pop();
        canvas.perform_command(&command);
        assert!(canvas.current_dialog.as_ref().unwrap().quest_meta.is_none());
    }

    #[test]
    fn tab_and_enter_stay_with_the_visible_overlay() {
        use crate::ui::input_dialog::MucDichNhap;
        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.input_dialog.open_multi("Mẫu", vec!["Ô đầu".into(), "Ô sau".into()],
            Vec::new(), false, "OK", MucDichNhap::ChatWorld, 423, 383, 25);
        canvas.on_tab();
        assert_eq!(canvas.game.input_dialog.focus_idx, 1);
        assert!(!canvas.game.tab_screen.is_show);
        canvas.game.input_dialog.is_show = false;
        canvas.game.info_other.is_show = true;
        canvas.on_enter();
        assert_eq!(canvas.game.info_other.index_tab, 12);
        assert!(!canvas.game.chat_bar.is_show);
        canvas.game.info_other.is_show = false;
        canvas.on_tab();
        assert!(canvas.game.tab_screen.is_show);
        canvas.on_enter();
        assert!(!canvas.game.chat_bar.is_show);
    }

    #[test]
    fn equipped_pet_details_open_food_picker_and_keep_the_equipped_target() {
        use crate::model::item::{MauThuocTinh, VatPham, MonChoPetAn};
        use crate::net::phase4_service::GoiLenhPhu;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.attr_meta.resize(8, MauThuocTinh::default());
        canvas.game.inven.attr_meta[6] = MauThuocTinh {
            name: "S.thương độc".into(), color: 5, is_percent: 0,
        };
        canvas.game.inven.attr_meta[7] = MauThuocTinh {
            name: "+ Sức mạnh".into(), color: 4, is_percent: 0,
        };
        let mut wearing = GoiTin::new_out(15);
        wearing.write_short(canvas.game.player.main.id as i16);
        wearing.write_byte(0);
        wearing.write_byte(5);
        wearing.write_utf("Dơi");
        wearing.write_byte(4);
        wearing.write_short(19);
        wearing.write_short(999);
        wearing.write_byte(17);
        wearing.write_byte(20);
        wearing.write_byte(3);
        wearing.write_byte(0);
        wearing.write_int(24 * 1696 + 5);
        for value in [50, 100, 2500, 6022, 15325, 4607, 20000] {
            wearing.write_short(value);
        }
        wearing.write_byte(2);
        for (id, value, max) in [(6, 11973, 14367), (7, 26, 0)] {
            wearing.write_byte(id);
            wearing.write_int(value);
            wearing.write_int(max);
        }
        wearing.write_byte(0);
        canvas.handle_server_message(wearing);
        canvas.game.inven.inventory.push(VatPham {
            id: 412, item_category: 7, item_name: "Thức ăn mẫu".into(), ..Default::default()
        });
        canvas.game.inven.inventory.push(VatPham {
            id: 412, item_category: 3, item_name: "Trang bị mẫu".into(), ..Default::default()
        });
        canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_EQUIP);
        canvas.game.tab_screen.id_select = 5;
        canvas.open_game_menu(LoaiMenuGame::EquipmentDetails { slot: 5 });
        let profile = canvas.menu2.pet_profile.as_ref().unwrap();
        assert_eq!(profile.level, 19);
        assert_eq!(profile.stats.experience, 999);
        assert_eq!(profile.stats.age_hours, 24 * 1696 + 5);
        assert_eq!((profile.stats.food, profile.stats.food_max), (50, 100));
        assert_eq!(profile.stats.groups, [2500, 6022, 15325, 4607]);
        assert_eq!(profile.stats.group_max, 20000);
        assert_eq!(profile.damage.as_ref().unwrap().0, "S.thương độc: 11973-14367");
        assert_eq!(profile.attributes[0].0, "+ Sức mạnh: 26");
        let mut g = DoHoa::new(300, 300);
        canvas.paint(&mut g);
        assert!(g.buffer.contains(&0x9ebe4a));
        let feed = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Cho ăn").unwrap().clone();
        canvas.perform_command(&feed);
        assert!(!canvas.menu2.is_show_menu);
        assert!(canvas.menu2.pet_profile.is_none());
        assert!(canvas.game.tab_screen.pet_food_target().is_some());
        assert!(canvas.game.tab_screen.is_show);
        assert_eq!(canvas.game.tab_screen.select_tab, TAB_INVEN);
        let x = canvas.game.tab_screen.x_begin + canvas.game.tab_screen.w_one_item + 5;
        let y = canvas.game.tab_screen.y_begin + 5;
        for expected in [ThaoTacTab::None, ThaoTacTab::PickPetFoodItem { idx: 1 }] {
            assert_eq!(canvas.game.handle_pointer_overlay_or_world(
                x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
            ), Some(expected));
        }
        let menu = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(menu);
        assert_eq!(canvas.menu2.name_menu, "Trang bị mẫu");
        let food = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Cho ăn").unwrap().clone();
        assert_eq!(food.inventory_target, Some((3, 412)));
        let target = food.pet_food_target.as_ref().unwrap();
        let wire = target.wire_target(&canvas.game.inven).unwrap();
        let msg = GoiLenhPhu::build_pet_feed(wire, 412, 3);
        assert_eq!(msg.command, 45);
        assert_eq!(msg.data, [0, 5, 1, 156, 3, 1]);
        canvas.menu2.do_close_menu();
        canvas.perform_command(&food);
        assert!(canvas.current_dialog.is_none());
        canvas.on_escape();
        assert_eq!(canvas.game.tab_screen.select_tab, crate::screen::tab_screen::TAB_EQUIP);
        assert_eq!(canvas.game.tab_screen.id_select, 5);
        assert!(canvas.game.tab_screen.is_show);

        canvas.open_game_menu(LoaiMenuGame::EquipmentDetails { slot: 5 });
        assert!(canvas.menu2.pet_profile.is_some());
        canvas.set_item_view_size(600, 600);
        assert!(!canvas.menu2.is_show_menu);
        canvas.open_game_menu(LoaiMenuGame::EquipmentDetails { slot: 5 });
        assert!(canvas.menu2.pet_profile.is_none());
        canvas.perform_command(&feed);
        assert_eq!(canvas.menu2.name_menu, "Chọn thức ăn");
        assert_eq!(canvas.menu2.menu_items.len(), 1);
        assert_eq!(canvas.menu2.menu_items[0].inventory_target, Some((7, 412)));
        canvas.game.inven.equip_player.get_mut(&5).unwrap().item_name = "Thú khác".into();
        assert!(target.wire_target(&canvas.game.inven).is_none());
        canvas.game.inven.pet_container.push(VatPham { id: 70, item_category: 9, ..Default::default() });
        let keeper = MonChoPetAn::InKeeper(70).wire_target(&canvas.game.inven).unwrap();
        assert_eq!(GoiLenhPhu::build_pet_feed(keeper, 412, 7).data, [0, 70, 1, 156, 7, 0]);
    }

    #[test]
    fn pet_keeper_inventory_offers_hatching_for_eggs() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.inventory = vec![
            VatPham { id: 21, item_category: 3, type_only_item: 14, can_sell: 1, ..Default::default() },
            VatPham { id: 22, item_category: 3, type_only_item: 2, can_sell: 1, ..Default::default() },
        ];
        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Kho thú".into(), Vec::new(), LoaiCuaHang::InvenAndPetKeeper, 11,
        ));
        canvas.game.tab_screen.open_shop();
        canvas.game.tab_screen.select_tab = 0;
        let x = canvas.game.tab_screen.x_begin + 5;
        let y = canvas.game.tab_screen.y_begin + 5;
        canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        );
        let menu = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(menu);
        assert!(canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Ấp trứng"
            && cmd.inventory_target == Some((3, 21))));
        assert!(canvas.menu2.menu_items.iter().all(|cmd| !cmd.caption.starts_with("Bán")));
        canvas.open_game_menu(LoaiMenuGame::ItemContextMenu { idx: 1 });
        assert!(canvas.menu2.menu_items.iter().all(|cmd| cmd.caption != "Ấp trứng"));
    }

    #[test]
    fn compact_inventory_opens_scrollable_details_for_the_selected_item() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.inventory = vec![VatPham {
            id: 79, item_category: 3, item_name: "Thuốc tẩy nâng cấp kĩ năng vật lý 110".into(),
            content: "Khi sử dụng sẽ tẩy cấp độ nâng cấp của kĩ năng vật lý 110 về 0.\n".repeat(30),
            ..Default::default()
        }];
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        let x = canvas.game.tab_screen.x_begin + 5;
        let y = canvas.game.tab_screen.y_begin + 5;
        let mut frame = DoHoa::new(300, 300);
        canvas.paint(&mut frame);
        let before = frame.buffer.clone();
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(crate::screen::tab_screen::ThaoTacTab::None));
        assert!(!canvas.menu2.is_show_menu);
        canvas.paint(&mut frame);
        assert_ne!(before, frame.buffer);
        let border = crate::ui::chat::MAIN_TAB_TEXT_COLORS[10] as u32 & 0xffffff;
        let tab = &canvas.game.tab_screen;
        let left = (tab.x_begin + tab.w_one_item / 2 - 90).clamp(4, 116) as usize;
        let top = (tab.y_begin + tab.w_one_item + 3) as usize;
        let row = &frame.buffer[top * 300..(top + 1) * 300];
        assert!(row[left..left + 180].iter().all(|pixel| *pixel == border));
        assert_ne!(row[left + 180], border);
        let grid_scroll = canvas.game.tab_screen.scroll_y;
        let first_preview = frame.buffer.clone();
        assert!(canvas.scroll_preview_at((left + 20) as i32, (top + 55) as i32, i32::MAX));
        assert_eq!(canvas.game.tab_screen.scroll_y, grid_scroll);
        canvas.paint(&mut frame);
        assert_ne!(frame.buffer, first_preview);
        canvas.on_enter();
        let details = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Xem chi tiết").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&details);
        assert!(canvas.menu2.is_show_menu);
        let text = canvas.menu2.run_text.as_ref().unwrap();
        assert_eq!(text.dlg_chain_info.first().map(String::as_str), Some("ID 79 / Loại 3"));
        assert_eq!(text.dlg_run_y, text.dlg_chain_info.len());
        assert!(canvas.menu2.cmx_lim > 0);
        let (x, y) = (text.dlg_focus_x + 5, text.dlg_focus_y + 60);
        canvas.pointer_pressed(x, y);
        canvas.pointer_dragged(x, y - 16);
        canvas.pointer_released(x, y - 32);
        assert_eq!(canvas.menu2.cmx, 32);
        assert!(!canvas.is_pointer_select);
    }

    #[test]
    fn chest_and_inventory_inspect_the_item_from_the_selected_storage() {
        use crate::model::item::MauThuocTinh;
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.attr_meta[2] = MauThuocTinh {
            name: "Phòng thủ".into(), color: 4, is_percent: 0,
        };
        let write_item = |packet: &mut GoiTin, id, level, defense| {
            packet.write_utf("Áo lạnh giá");
            packet.write_byte(2);
            packet.write_short(id);
            packet.write_byte(1);
            packet.write_short(214);
            packet.write_byte(3);
            packet.write_short(level);
            packet.write_byte(5);
            packet.write_byte(1);
            packet.write_byte(1);
            packet.write_byte(1);
            packet.write_byte(2);
            packet.write_int(defense);
            packet.write_int(0);
            packet.write_byte(0);
            packet.write_byte(0);
            packet.write_byte(0);
        };
        let mut bag = GoiTin::new_out(16);
        bag.write_byte(0);
        bag.write_byte(3);
        bag.write_long(0);
        bag.write_int(0);
        bag.write_byte(3);
        bag.write_byte(1);
        write_item(&mut bag, 79, 30, 179);
        canvas.handle_server_message(bag);

        let mut chest = GoiTin::new_out(65);
        for field in [42, 0, 3, 3, 2] {
            chest.write_byte(field);
        }
        write_item(&mut chest, 79, 22, 116);
        write_item(&mut chest, 91, 22, 125);
        canvas.handle_server_message(chest);
        assert!(canvas.game.tab_screen.is_shop_tab_active());
        assert_eq!(canvas.game.inven.chest.iter().map(|item| item.id).collect::<Vec<_>>(), [79, 91]);
        for item in canvas.game.inven.chest.iter().chain(&canvas.game.inven.inventory) {
            assert_eq!((item.type_only_item, item.tier, item.color_name_item), (1, 3, 5));
            assert_eq!(item.id_tem, None);
        }
        let x = canvas.game.tab_screen.x_begin + 5;
        let y = canvas.game.tab_screen.y_begin + 5;
        for (tab, action, level, defense) in [
            (1, ThaoTacTab::OpenChestItemContextMenu { idx: 0 }, "Yêu cầu Lv 22", "Phòng thủ: 116"),
            (0, ThaoTacTab::OpenItemContextMenu { idx: 0 }, "Yêu cầu Lv 30", "Phòng thủ: 179"),
        ] {
            let side_y = 300 / 5 + canvas.game.tab_screen.w_one_item * tab + 5;
            let side_x = canvas.game.tab_screen.x_tab + canvas.game.tab_screen.w_one_5 + 5;
            canvas.game.handle_pointer_overlay_or_world(
                side_x, side_y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
            );
            let mut frame = DoHoa::new(300, 300);
            canvas.paint(&mut frame);
            let before = frame.buffer.clone();
            assert_eq!(canvas.game.handle_pointer_overlay_or_world(
                x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
            ), Some(ThaoTacTab::None));
            canvas.paint(&mut frame);
            assert_ne!(frame.buffer, before);
            assert_eq!(canvas.game.handle_pointer_overlay_or_world(
                x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
            ), Some(action));
            let menu = canvas.game.pending_menu_request.take().unwrap();
            canvas.open_game_menu(menu);
            let details = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Xem chi tiết").unwrap().clone();
            if tab == 1 {
                assert!(canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Lấy ra"));
                canvas.game.inven.chest.swap(0, 1);
            } else {
                assert!(canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Cất vào rương"));
            }
            canvas.menu2.do_close_menu();
            canvas.perform_command(&details);
            let lines = &canvas.menu2.run_text.as_ref().unwrap().dlg_chain_info;
            assert!(lines.iter().any(|line| line == level));
            assert!(lines.iter().any(|line| line == defense));
            canvas.menu2.do_close_menu();
            assert_eq!(canvas.game.inven.chest.len(), 2);
            assert_eq!(canvas.game.inven.inventory.len(), 1);
        }
    }

    #[test]
    fn inventory_menu_uses_the_correct_action_and_keeps_its_target() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(300, 300);
        let fixture = [
            ("Rương vàng [Khoá]", 3, 12, "Mở"),
            ("Áo giáp", 3, 0, "Mặc trang bị"),
            ("Bình máu", 4, 0, "Sử dụng"),
            ("Đá cường hóa", 7, 0, "Sử dụng"),
        ];
        for (index, (name, category, subtype, expected)) in fixture.into_iter().enumerate() {
            canvas.game.inven.inventory.push(VatPham {
                item_name: name.into(),
                item_category: category,
                type_only_item: subtype,
                id: index as i32 + 20,
                ..Default::default()
            });
            canvas.open_game_menu(LoaiMenuGame::ItemContextMenu { idx: index });
            assert_eq!(canvas.menu2.menu_items[0].caption, expected);
        }

        canvas.open_game_menu(LoaiMenuGame::ItemContextMenu { idx: 0 });
        let open = canvas.menu2.menu_items[0].clone();
        canvas.game.inven.inventory.swap(0, 1);
        canvas.perform_command(&open);
        assert!(canvas.game.inven.equip_player.is_empty());
        assert_eq!(canvas.game.inven.inventory.len(), 4);

        canvas.game.inven.inventory.remove(1);
        canvas.perform_command(&open);
        assert!(canvas.current_dialog.is_some());
        assert!(canvas.game.inven.equip_player.is_empty());
    }

    #[test]
    fn inventory_category_refresh_keeps_order_and_the_selected_item() {
        use crate::model::item::VatPham;

        let mut canvas = KhungGame::new(423, 383);
        let initial = [(3, 17), (4, 17), (7, 17), (4, 18), (4, 19)];
        canvas.game.inven.inventory = initial.into_iter().map(|(item_category, id)| VatPham {
            item_category,
            id,
            num_potion: 1,
            ..Default::default()
        }).collect();
        canvas.game.tab_screen.id_select = 3;

        let mut snapshot = GoiTin::new_out(16);
        snapshot.write_byte(0);
        snapshot.write_byte(4);
        snapshot.write_long(12);
        snapshot.write_int(34);
        snapshot.write_byte(4);
        snapshot.write_byte(3);
        for (id, count) in [(21, 5), (18, 3), (19, 2)] {
            snapshot.write_short(id);
            snapshot.write_short(count);
            snapshot.write_byte(1);
            snapshot.write_byte(0);
        }

        let order = |canvas: &KhungGame| canvas.game.inven.inventory.iter()
            .map(|item| (item.item_category, item.id)).collect::<Vec<_>>();

        let mut partial = snapshot.clone();
        partial.data.truncate(partial.data.len() - 6);
        canvas.handle_server_message(partial);
        assert_eq!(order(&canvas), initial);

        for _ in 0..2 {
            canvas.handle_server_message(snapshot.clone());
            assert_eq!(order(&canvas), [(3, 17), (7, 17), (4, 18), (4, 19), (4, 21)]);
            assert_eq!(canvas.game.tab_screen.id_select, 2);
            assert_eq!(canvas.game.inven.inventory[2].num_potion, 3);
        }
    }

    #[test]
    fn inventory_confirmations_follow_the_item_and_never_use_a_replacement() {
        use crate::model::item::VatPham;
        let mut canvas = KhungGame::new(423, 383);
        let armor = VatPham { id: 81, item_category: 3, item_name: "Giáp mẫu".into(), ..Default::default() };
        let potion = VatPham { id: 81, item_category: 4, item_name: "Bình mẫu".into(), ..Default::default() };
        for sell in [false, true] {
            canvas.game.inven.inventory = vec![armor.clone(), potion.clone()];
            if sell {
                canvas.open_confirm_sell_dialog(0);
            } else {
                canvas.open_confirm_delete_dialog(0);
            }
            let command = canvas.current_dialog.as_ref().unwrap().cmd_list.iter()
                .find(|cmd| cmd.inventory_target.is_some()).unwrap().clone();
            canvas.game.inven.inventory.swap(0, 1);
            canvas.perform_command(&command);
            assert_eq!(canvas.game.inven.inventory.len(), 1);
            assert_eq!(canvas.game.inven.inventory[0].item_category, 4);
            canvas.perform_command(&command);
            assert_eq!(canvas.game.inven.inventory.len(), 1);
            assert!(canvas.current_dialog.is_some());
        }
    }

    #[test]
    fn player_menu_keeps_the_target_and_ignores_clicks_on_padding() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.game.add_or_update_object(DoiTuongGame::new_player(22, CAT_PLAYER, "Người khác", 50, 50));
        canvas.open_game_menu(LoaiMenuGame::PlayerContext { id: 11, name: "Người đã chọn".into() });
        canvas.game.obj_focus = Some((22, CAT_PLAYER));
        let x = canvas.menu2.menu_x + canvas.menu2.w / 2;
        let y = canvas.menu2.menu_y;
        canvas.pointer_pressed(x, y + 1);
        canvas.pointer_released(x, y + 1);
        canvas.update();
        assert!(canvas.menu2.is_show_menu);
        let chat_row = canvas.menu2.menu_items.iter().position(|cmd| cmd.sub_index == 4).unwrap() as i32;
        let chat_y = y + 3 + canvas.menu2.menu_w * chat_row + canvas.menu2.menu_w / 2;
        canvas.pointer_pressed(x, chat_y);
        canvas.pointer_released(x, chat_y);
        canvas.update();
        assert!(!canvas.menu2.is_show_menu);
        assert!(canvas.game.msg_chat.is_show);
        assert_eq!(canvas.game.msg_chat.tabs[canvas.game.msg_chat.id_select].name, "Người đã chọn");
    }

    #[test]
    fn long_npc_talk_scrolls_with_actions_kept_on_screen() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.open_game_menu(LoaiMenuGame::NpcTalk {
            npc_id: -5,
            speaker_name: "Người hướng dẫn".into(),
            big_avatar: -1,
            type_obj: CAT_NPC,
            talk_text: "Dòng hướng dẫn dài.\n".repeat(50),
            items: vec![LenhGiaoDien::new("Tiếp", 56, 0, NoiNhanLenh::GameScreen)],
            disable_close: true,
        });
        assert!(canvas.menu2.menu_y >= 4 && canvas.menu2.menu_y + canvas.menu2.menu_h < canvas.h);
        let next = &canvas.menu2.menu_items[0];
        assert!(next.y_cmd + next.h_img_cmd < canvas.h);
        assert!(canvas.menu2.cmx_lim > 0);
        canvas.on_scroll(i32::MAX);
        assert_eq!(canvas.menu2.cmx, canvas.menu2.cmx_lim);
        canvas.on_escape();
        assert!(canvas.menu2.is_show_menu);
    }

    #[test]
    fn pet_storage_replaces_updates_and_removes_an_item_without_touching_the_chest() {
        use crate::model::item::{VatPham, LoaiCuaHang};
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_demo_map();
        canvas.game.inven.chest.push(VatPham { id: 31, item_category: 3, ..Default::default() });
        let mut first = GoiTin::new_out(44);
        for value in [1, 0, 9, 9, 1] {
            first.write_byte(value);
        }
        let write_pet = |msg: &mut GoiTin, name: &str| {
            msg.write_utf(name);
            msg.write_byte(0);
            for value in [31, 12, 25] {
                msg.write_short(value);
            }
            for value in [2, 3, 3, 1] {
                msg.write_byte(value);
            }
            msg.write_int(100);
            for value in 1..=7 {
                msg.write_short(value);
            }
            msg.write_byte(1);
            msg.write_byte(0);
            msg.write_int(10);
            msg.write_int(20);
        };
        write_pet(&mut first, "Thú gửi");
        canvas.handle_server_message(first);
        let saved = &canvas.game.inven.pet_container[0];
        assert_eq!(saved.item_name, "Thú gửi");
        assert_eq!(saved.lv_item, 12);
        assert_eq!(saved.minfo[0].max_dam, 20);
        assert!(canvas.game.pet.is_none());

        canvas.game.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
            "Kho thú".into(), Vec::new(), LoaiCuaHang::InvenAndPetKeeper, 0,
        ));
        canvas.game.tab_screen.open_shop();
        let (x, y) = (canvas.game.tab_screen.x_begin + 5, canvas.game.tab_screen.y_begin + 5);
        assert_eq!(canvas.game.handle_pointer_overlay_or_world(
            x, y, &canvas.load_map, 300, 300, None, &canvas.fonts, &mut canvas.is_touch,
        ), Some(ThaoTacTab::FeedPetItem { idx: 0 }));
        let request = canvas.game.pending_menu_request.take().unwrap();
        canvas.open_game_menu(request);
        assert_eq!(canvas.menu2.npc_speaker_name, "Thú gửi");
        assert_eq!(canvas.menu2.pet_profile.as_ref().unwrap().stats.groups, [3, 4, 5, 6]);
        assert!(canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Cho ăn"));
        assert!(canvas.menu2.menu_items.iter().any(|cmd| cmd.caption == "Lấy ra"));
        canvas.menu2.do_close_menu();
        let mut update = GoiTin::new_out(44);
        for value in [1, 1, 9, 9] {
            update.write_byte(value);
        }
        write_pet(&mut update, "Tên mới");
        canvas.handle_server_message(update);
        assert_eq!(canvas.game.inven.pet_container.len(), 1);
        assert_eq!(canvas.game.inven.pet_container[0].item_name, "Tên mới");

        let mut delete = GoiTin::new_out(44);
        for value in [1, 2, 9, 9] {
            delete.write_byte(value);
        }
        delete.write_short(31);
        canvas.handle_server_message(delete);
        assert!(canvas.game.inven.pet_container.is_empty());
        assert_eq!(canvas.game.inven.chest[0].id, 31);
    }

    #[test]
    fn leaving_the_clan_opens_a_confirmation_and_cancel_keeps_the_clan() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.game.social.my_clan = Some(crate::model::social::BangHoi::new(41, 1, "VN", 122));
        canvas.game.clan_screen.open();
        let (x, y) = (canvas.game.clan_screen.x + canvas.game.clan_screen.w / 2,
            canvas.game.clan_screen.y + canvas.game.clan_screen.h - 17);
        canvas.pointer_pressed(x, y);
        canvas.pointer_released(x, y);
        canvas.update();
        let leave = canvas.menu2.menu_items.iter().find(|cmd| cmd.caption == "Rời Bang").unwrap().clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&leave);
        canvas.update();
        assert!(canvas.game.clan_screen.is_show);
        assert!(canvas.current_dialog.as_ref().unwrap().cmd_list.iter()
            .any(|cmd| cmd.index_menu == 66 && cmd.sub_index == 41));
        canvas.on_escape();
        assert!(canvas.current_dialog.is_none());
        assert_eq!(canvas.game.current_clan_id(), Some(41));
    }

    #[test]
    fn timed_server_effect_can_end_and_monster_explodes_at_its_destination() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        let player_id = canvas.game.player.main.id as i16;
        let mut effect = GoiTin::new_out(75);
        effect.write_byte(4);
        effect.write_byte(CAT_PLAYER);
        effect.write_short(player_id);
        effect.write_short(2);
        effect.write_byte(0);
        effect.write_short(0);
        canvas.handle_server_message(effect.clone());
        assert!(canvas.game.effects.server_movement_blocked(i32::from(player_id), CAT_PLAYER));
        effect.data[4..6].copy_from_slice(&0i16.to_be_bytes());
        canvas.handle_server_message(effect);
        assert!(!canvas.game.effects.server_movement_blocked(i32::from(player_id), CAT_PLAYER));

        let mut ranges = GoiTin::new_out(86);
        for value in [1, 22, 0] { ranges.write_byte(value); }
        ranges.write_short(65);
        canvas.handle_server_message(ranges);
        assert_eq!(canvas.game.monster_skill_ranges[22], 65);

        canvas.game.add_or_update_object(DoiTuongGame::new_monster(76, 1, 0, "Quái".into(), 240, 220, 100, 1));
        let mut detonate = GoiTin::new_out(85);
        detonate.write_byte(0);
        detonate.write_byte(CAT_MONSTER);
        for value in [76, 248, 220] {
            detonate.write_short(value);
        }
        for _ in 0..6 { detonate.write_byte(0); }
        canvas.handle_server_message(detonate);
        canvas.update();
        let monster = canvas.game.find_object_mut(76, CAT_MONSTER).unwrap();
        assert_eq!((monster.x, monster.y), (248, 220));
        assert!(monster.is_stop);
        assert!(canvas.game.effects.effects.iter().any(|effect| effect.type_effect == 43));
    }

    #[test]
    fn server_minutes_and_relogin_countdown_are_tracked_without_connecting() {
        let mut canvas = KhungGame::new(423, 383);
        let mut xp = GoiTin::new_out(62);
        xp.write_byte(1);
        xp.write_short(15);
        canvas.handle_server_message(xp);
        let expires = canvas.game.social.x2_xp_until_ms;
        assert_eq!(canvas.game.social.double_xp_remaining_minutes(expires - 900_000), Some(15));
        assert_eq!(canvas.game.social.double_xp_remaining_minutes(expires - 840_000), Some(14));
        assert_eq!(canvas.game.social.double_xp_remaining_minutes(expires), None);

        canvas.handle_server_message(GoiTin::new_in(-99, vec![30]));
        let deadline = canvas.relogin_at_ms.unwrap();
        assert!(matches!(canvas.current_screen, LoaiManHinh::Login));
        canvas.update_relogin(deadline - 5_000);
        assert!(canvas.current_dialog.as_ref().unwrap().str_info[0].contains('5'));
        canvas.on_escape();
        assert!(canvas.current_dialog.is_none());
        assert!(canvas.relogin_at_ms.is_none());

        canvas.handle_server_message(GoiTin::new_in(-99, vec![30]));
        canvas.update_relogin(canvas.relogin_at_ms.unwrap());
        assert!(canvas.current_dialog.is_none());
        assert!(!canvas.session.is_connected());
    }

    #[test]
    fn party_roster_updates_keep_same_area_positions_and_reject_truncated_data() {
        let mut canvas = KhungGame::new(423, 383);
        let roster = |area| {
            let mut message = GoiTin::new_out(48);
            message.write_byte(2);
            message.write_byte(1);
            message.write_utf("Teammate");
            message.write_short(30);
            message.write_byte(2);
            message.write_byte(area);
            message
        };
        canvas.handle_server_message(roster(3));
        canvas.game.social.party.as_mut().unwrap().set_pos("teammate", 40, 60, 25, 30);
        canvas.handle_server_message(roster(3));
        assert_eq!(canvas.game.social.party.as_ref().unwrap().members[0].position, Some((40, 60)));

        let mut incomplete = roster(4);
        incomplete.data.pop();
        canvas.handle_server_message(incomplete);
        let member = &canvas.game.social.party.as_ref().unwrap().members[0];
        assert_eq!(member.id_area, 3);
        assert_eq!(member.position, Some((40, 60)));

        canvas.handle_server_message(roster(4));
        let member = &canvas.game.social.party.as_ref().unwrap().members[0];
        assert_eq!(member.id_area, 4);
        assert_eq!(member.position, None);
        assert_eq!(member.max_hp, 0);

        canvas.handle_server_message(GoiTin::new_in(48, vec![2, 0]));
        assert!(canvas.game.social.party.is_none());
    }

    #[test]
    fn remote_drop_appears_at_the_owner_and_disappears_if_the_collector_is_missing() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.main.id = 1;
        canvas.game.add_or_update_object(DoiTuongGame::new_player(77, CAT_PLAYER, "Owner", 90, 135));
        let mut drop_message = GoiTin::new_out(19);
        drop_message.write_byte(3);
        drop_message.write_short(90);
        drop_message.write_short(7);
        drop_message.write_short(12);
        drop_message.write_utf("Áo");
        drop_message.write_byte(3);
        drop_message.write_short(77);
        canvas.handle_server_message(drop_message);
        let drop = &canvas.game.inven.active_drops[0];
        assert_eq!((drop.x, drop.y), (90, 135));
        assert!(!drop.is_remove);

        let mut pickup_message = GoiTin::new_out(20);
        pickup_message.write_byte(3);
        pickup_message.write_short(12);
        pickup_message.write_short(88);
        canvas.handle_server_message(pickup_message);
        let drop = &canvas.game.inven.active_drops[0];
        assert!(drop.is_remove);
        assert!(!drop.is_run_attack);
    }

    #[test]
    fn equipment_refresh_preserves_the_pets_position_and_updates_foot_snow() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.main.id = 42;
        let mut wearing = GoiTin::new_out(15);
        wearing.write_short(42);
        wearing.write_byte(1);
        wearing.write_byte(8);
        wearing.write_utf("Giày");
        wearing.write_byte(0);
        wearing.write_byte(2);
        wearing.write_short(9);
        wearing.write_byte(0);
        wearing.write_byte(0);
        wearing.write_short(1);
        wearing.write_byte(0);
        wearing.write_byte(1);
        wearing.write_byte(67);
        wearing.write_int(1);
        wearing.write_byte(0);

        wearing.write_byte(5);
        wearing.write_utf("Pet");
        wearing.write_byte(0);
        wearing.write_short(1);
        wearing.write_short(0);
        for field in [1, 2, 4, 0] { wearing.write_byte(field); }
        wearing.write_int(0);
        for _ in 0..7 { wearing.write_short(0); }
        wearing.write_byte(0);
        wearing.write_byte(0);
        wearing.write_byte(0);

        canvas.handle_server_message(wearing.clone());
        assert!(canvas.game.player.main.foot_snow);
        let pet = canvas.game.pet.as_mut().unwrap();
        pet.x = 84;
        pet.y = 121;
        canvas.handle_server_message(wearing);
        let pet = canvas.game.pet.as_ref().unwrap();
        assert_eq!((pet.x, pet.y), (84, 121));

        let mut unequip = GoiTin::new_out(15);
        unequip.write_short(42);
        unequip.write_byte(0);
        unequip.write_byte(-1);
        unequip.write_byte(0);
        canvas.handle_server_message(unequip);
        assert!(!canvas.game.player.main.foot_snow);
        assert!(canvas.game.pet.is_none());
    }

    #[test]
    fn nearby_players_use_their_own_pet_info_and_attack_state() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.main.id = 1;
        canvas.game.pet = Some(crate::game_objects::pet_mount::ThuDongHanh::new(1, 3, 4, 20, 30));
        canvas.game.add_or_update_object(DoiTuongGame::new_player(77, CAT_PLAYER, "Hiệp sĩ", 70, 80));

        let char_info = |enabled| {
            let mut msg = GoiTin::new_out(5);
            msg.write_short(77);
            msg.write_utf("Hiệp sĩ");
            msg.write_short(70);
            msg.write_short(80);
            for field in [0, 0, 0, 8, 0] { msg.write_byte(field); }
            msg.write_short(20);
            msg.write_int(100);
            msg.write_int(100);
            msg.write_byte(-1);
            msg.write_short(0);
            msg.write_byte(0);
            msg.write_short(-1);
            if enabled {
                for field in [5, 2, 4] { msg.write_byte(field); }
            } else {
                msg.write_byte(-1);
            }
            msg.write_byte(0);
            msg.write_short(-1);
            msg.write_byte(-1);
            msg.write_boolean(false);
            msg.write_byte(1);
            msg.write_byte(1);
            msg
        };
        canvas.handle_server_message(char_info(true));
        let enemy = canvas.game.find_object_mut(77, CAT_PLAYER).unwrap();
        let pet = enemy.companion.as_ref().unwrap();
        assert_eq!((pet.pet_type, pet.image_id, pet.frame_rows, pet.x, pet.y), (5, 2, 4, 70, 80));
        let mut attack = GoiTin::new_out(84);
        attack.write_byte(0);
        attack.write_short(77);
        attack.write_byte(1);
        attack.write_byte(0);
        attack.write_int(100);
        attack.write_int(50);
        canvas.handle_server_message(attack);
        let enemy = canvas.game.find_object_mut(77, CAT_PLAYER).unwrap();
        assert_eq!(enemy.companion.as_ref().unwrap().state, 2);
        assert_eq!(canvas.game.pet.as_ref().unwrap().state, 1);

        canvas.handle_server_message(char_info(false));
        assert!(canvas.game.find_object_mut(77, CAT_PLAYER).unwrap().companion.is_none());
    }

    #[test]
    fn changing_area_discards_old_actors_and_accepts_new_area_movements() {
        use crate::game_objects::pet_mount::ThuDongHanh;
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.load_map.id_map = 38;
        canvas.load_map.area = 2;
        canvas.load_screen.is_next_map = true;
        canvas.game.obj_focus = Some((2, CAT_PLAYER));
        canvas.game.player.pos_trans_road = vec![(16, 12)];
        canvas.game.player.is_lock_key = true;
        canvas.game.pet = Some(ThuDongHanh::new(1, 1, 3, 140, 160));
        canvas.key_hold[6] = true;
        assert!(!canvas.game.vec_players.is_empty());

        canvas.handle_server_message(GoiTin::new_in(51, vec![4]));
        assert_eq!(canvas.load_map.area, 2);
        assert!(!canvas.game.vec_players.is_empty());

        let mut change = GoiTin::new_out(51);
        change.write_byte(4);
        change.write_short(12);
        change.write_short(9);
        canvas.handle_server_message(change);
        let (x, y) = (12 * W_TILE, 9 * W_TILE);
        assert_eq!(canvas.load_map.area, 4);
        assert_eq!(canvas.load_map.id_map, 38);
        assert!(matches!(canvas.current_screen, LoaiManHinh::LoadMap));
        assert!(canvas.game.vec_players.is_empty());
        assert!(canvas.game.obj_focus.is_none());
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(!canvas.game.player.is_lock_key);
        assert!(!canvas.key_hold[6]);
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (x, y));
        assert_eq!((canvas.game.player.main.to_x, canvas.game.player.main.to_y), (x, y));
        let pet = canvas.game.pet.as_ref().unwrap();
        assert_eq!((pet.x, pet.y), (x, y));

        canvas.update();
        assert!(matches!(canvas.current_screen, LoaiManHinh::Game));
        let mut movement = GoiTin::new_out(4);
        movement.write_byte(CAT_PLAYER);
        movement.write_short(0);
        movement.write_short(29);
        movement.write_short((x + W_TILE) as i16);
        movement.write_short(y as i16);
        movement.write_byte(0);
        canvas.handle_server_message(movement);
        assert_eq!(canvas.game.vec_players.len(), 1);
        assert_eq!(canvas.game.vec_players[0].id, 29);
    }

    #[test]
    fn test_phase2_packet_decoders_list_char_and_change_map() {
        let mut canvas = KhungGame::new(423, 383);

        // Construct exact server packet cmd 13 (listChar) with 1 character
        let mut m_list = GoiTin::new_out(13);
        m_list.write_byte(1); // 1 character
        m_list.write_int(10042); // id
        m_list.write_utf("herovn"); // name
        m_list.write_byte(0); // head
        m_list.write_byte(1); // hair
        m_list.write_byte(9); // eye
        m_list.write_byte(2); // wear count
        m_list.write_byte(0); // slot 0 body
        m_list.write_byte(2); // body=2
        m_list.write_byte(1); // slot 1 leg
        m_list.write_byte(2); // leg=2
        m_list.write_short(25); // lv
        m_list.write_byte(0); // clazz=0 (Warrior)
        m_list.write_byte(0);
        m_list.write_byte(0);
        m_list.write_short(-1); // no clan
        canvas.handle_server_message(GoiTin::new_in(13, m_list.data));

        assert_eq!(canvas.select_char.vec_select_char.len(), 1);
        let ch = &canvas.select_char.vec_select_char[0];
        assert_eq!(ch.id, 10042);
        assert_eq!(ch.name, "herovn");
        assert_eq!(ch.lv, 25);
        assert_eq!(ch.hair, 1);
        assert_eq!(ch.eye, 9);
        assert_eq!(ch.body, 2);

        // Test cmd 26 (catalogyMonster) + cmd 12 (changeMap) using real /maplogin bytes
        let mut m_cat = GoiTin::new_out(26);
        m_cat.write_short(1);
        m_cat.write_short(5);
        m_cat.write_utf("Soi Xam");
        m_cat.write_byte(12);
        m_cat.write_int(800);
        m_cat.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(26, m_cat.data));
        assert_eq!(canvas.world_imgs.catalogy_monster.len(), 1);

        let raw_map = read_jar_resource("/maplogin").expect("maplogin");
        let mut m_map = GoiTin::new_out(12);
        m_map.write_short(7); // idMap
        m_map.write_short(5); // x tile
        m_map.write_short(6); // y tile
        m_map.write_short(7); // idMapMini
        m_map.write_utf("Lang Soi");
        m_map.write_short(raw_map.len() as i16);
        m_map.data.extend_from_slice(&raw_map);
        m_map.write_byte(1); // bg type
        m_map.write_short(240); // bg h
        m_map.write_short(0); // item_map len
        m_map.write_byte(0); // 0 portals
        m_map.write_byte(0); // tele
        m_map.write_byte(2); // area
        m_map.write_byte(0); // typeMap
        m_map.write_boolean(true); // isMapLang
        m_map.write_boolean(false);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        canvas.handle_server_message(GoiTin::new_in(12, m_map.data));

        assert!(!canvas.game.tab_screen.is_show);
        assert!(canvas.load_screen.is_next_map);
        assert_eq!(canvas.load_map.id_map, 7);
        assert_eq!(canvas.load_map.name_map, "Lang Soi");
        assert_eq!(canvas.load_map.area, 2);
        assert_eq!(canvas.game.player.main.x, 5 * W_TILE);
        assert_eq!(canvas.game.player.main.y, 6 * W_TILE);
        assert!(canvas.game.is_map_lang);
    }

    #[test]
    fn test_phase3_codecs_skills_inven_combat_drops_and_service() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();

        // 1. Test Phase3Service exact wire framing
        let fire_m = GoiLenhGame::build_fire_monster(&[55, 56], 2);
        assert_eq!(fire_m.command, 9);
        assert_eq!(fire_m.data, vec![2, 2, 0, 55, 0, 56]);
        let potion_m = GoiLenhGame::build_use_potion(3);
        assert_eq!(potion_m.command, 32);
        assert_eq!(potion_m.data, vec![0, 3]);

        // 2. Test cmd 29 (Skill_List)
        let mut m_sk = GoiTin::new_out(29);
        m_sk.write_byte(1); // 1 skill
        m_sk.write_byte(1); // id=1
        m_sk.write_byte(4); // icon_id=4
        m_sk.write_utf("Hỏa Long Trảm");
        m_sk.write_byte(0); // ACTIVE
        m_sk.write_short(120); // range
        m_sk.write_utf("Chém lửa cực mạnh");
        m_sk.write_byte(0); // typeBuff
        m_sk.write_byte(1); // subEff
        m_sk.write_byte(1); // 1 level
        m_sk.write_short(18); // mpLost
        m_sk.write_short(3); // lvRe
        m_sk.write_int(2500); // delay
        m_sk.write_int(0); // timeBuff
        m_sk.write_byte(0);
        m_sk.write_short(0);
        m_sk.write_short(0);
        m_sk.write_short(0);
        m_sk.write_byte(0); // 0 minfo
        m_sk.write_byte(2); // nTarget
        m_sk.write_short(45); // rangeLan
        m_sk.write_short(750); // performDur
        m_sk.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(29, m_sk.data));
        assert_eq!(canvas.game.skills.skills.len(), 1);
        assert_eq!(canvas.game.skills.skills[0].name, "Hỏa Long Trảm");
        assert_eq!(canvas.game.skills.skills[0].levels[0].delay, 2500);

        // 3. Test cmd 16 (charInventory) with equips (cat=3) + currency
        let mut m_inv = GoiTin::new_out(16);
        m_inv.write_byte(0); // op replace
        m_inv.write_byte(3); // cat=3 equip
        m_inv.write_long(999_000); // coin
        m_inv.write_int(420); // gold
        m_inv.write_byte(3);
        m_inv.write_byte(1); // 1 equip
        m_inv.write_utf("Kiếm Bạch Kim");
        m_inv.write_byte(0); // clazz
        m_inv.write_short(202); // id
        m_inv.write_byte(8); // typeOnly
        m_inv.write_short(7); // icon
        m_inv.write_byte(9); // +9 tier
        m_inv.write_short(5); // required level
        m_inv.write_byte(2); // color=yellow
        m_inv.write_byte(1);
        m_inv.write_byte(1);
        m_inv.write_byte(0); // 0 info
        m_inv.write_int(0);
        m_inv.write_byte(0);
        m_inv.write_byte(0);
        m_inv.write_byte(1);
        canvas.handle_server_message(GoiTin::new_in(16, m_inv.data));
        assert!(canvas.wallet_ready);
        assert_eq!(canvas.game.player.coin, 999_000);
        assert_eq!(canvas.game.player.gold, 420);
        canvas.handle_server_message(GoiTin::new_in(16, vec![0, 3, 0]));
        assert_eq!((canvas.game.player.coin, canvas.game.player.gold), (999_000, 420));
        assert_eq!(canvas.game.inven.inventory.len(), 1);
        assert_eq!(canvas.game.inven.inventory[0].display_name(), "Kiếm Bạch Kim +9");

        // 4. Test DataSkillEff binary parser (`-52`)
        let raw_eff: Vec<u8> = vec![
            1, // nSmall=1
            0, 0, 0, 16, 16, // SmallImage
            0, 1, // nFrames=1
            1, // 1 PartFrame
            0, 2, 255, 252, // dx=2, dy=-4
            0, 0, 0, // id=0, flip=0, onTop=0
            2, // seqLen=2
            0, 0, 0, 1, // seq=[0, 1]
            1, // indexStartSkill=1
            1, 4, // frameChar[0]
            1, 5, // frameChar[1]
            1, 4, // frameChar[3]
        ];
        let parsed = crate::effect::DuLieuHieuUngSkill::parse(15, &raw_eff).expect("DataSkillEff");
        assert_eq!(parsed.small_images.len(), 1);
        assert_eq!(parsed.list_frames.len(), 1);
        assert_eq!(parsed.list_frames[0].list_top[0].dx, 2);
        assert_eq!(parsed.list_frames[0].list_top[0].dy, -4);
        assert!(parsed.list_frames[0].list_bottom.is_empty());
        assert_eq!(parsed.sequence, vec![0, 1]);

        // 5. Test cmd 19 (ItemDrop) & cmd 9 (fireMonster)
        let mut mob = DoiTuongGame::new_player(55, CAT_MONSTER, "Sói Xám", 240, 250);
        mob.hp = 600;
        mob.max_hp = 600;
        canvas.game.add_or_update_object(mob);

        let mut m_fire = GoiTin::new_out(9);
        m_fire.write_short(canvas.game.player.main.id as i16);
        m_fire.write_byte(1);
        m_fire.write_byte(1);
        m_fire.write_short(55);
        m_fire.write_int(350);
        m_fire.write_int(250);
        m_fire.write_byte(0);
        m_fire.write_int(1500);
        m_fire.write_int(460);
        m_fire.write_byte(0);
        m_fire.write_int(0);
        canvas.handle_server_message(GoiTin::new_in(9, m_fire.data));
        assert_eq!(canvas.game.find_object_mut(55, CAT_MONSTER).unwrap().hp, 250);
        assert_eq!((canvas.game.player.main.hp, canvas.game.player.main.mp), (1500, 460));
        assert!(!canvas.game.effects.numbers.is_empty());

        let mut m_drop = GoiTin::new_out(19);
        m_drop.write_byte(3); // cat=3
        m_drop.write_short(55);
        m_drop.write_short(12);
        m_drop.write_short(777);
        m_drop.write_utf("Giáp Bạch Ngân");
        m_drop.write_byte(2);
        m_drop.write_short(canvas.game.player.main.id as i16);
        canvas.handle_server_message(GoiTin::new_in(19, m_drop.data));
        assert_eq!(canvas.game.inven.active_drops.len(), 1);
        assert_eq!(canvas.game.inven.active_drops[0].name, "Giáp Bạch Ngân");
    }

    #[test]
    fn test_phase4_codecs_social_rebuild_lottery_map_and_service() {
        use crate::net::phase4_service::GoiLenhPhu;
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();

        // 1. Outbound Phase4Service exact opcode checks
        assert_eq!(GoiLenhPhu::build_friend(4, "").command, 35);
        assert_eq!(GoiLenhPhu::build_buy_sell(2, "", 3, 12, 0).command, 36);
        assert_eq!(GoiLenhPhu::build_party(0, "").command, 48);
        assert_eq!(GoiLenhPhu::build_rebuild_item(0, 10, 3).command, 67);
        assert_eq!(GoiLenhPhu::build_clan_int(6, 50_000).command, 69);
        assert_eq!(GoiLenhPhu::build_chat_world("Xin chao!").command, 71);
        assert_eq!(GoiLenhPhu::build_lottery_action(1, 2).command, -91);
        assert_eq!(GoiLenhPhu::build_use_mount(0).command, -97);
        assert_eq!(GoiLenhPhu::build_kham_ngoc(0, 1, 2, 3, 4).command, -100);

        // 2. cmd 61 (NAME_SERVER): worldmap names + rebuild matrix
        let mut m61 = GoiTin::new_out(61);
        m61.write_byte(2);
        m61.write_utf("Làng Sói");
        m61.write_utf("Thành Kho Báu");
        m61.write_byte(0); // quest names
        m61.write_byte(1); // 1 material
        m61.write_short(12);
        m61.write_byte(1); // 1 rebuild level row
        m61.write_byte(1);
        m61.write_int(1500);
        m61.write_short(3);
        for v in [2i8, 1, 0, 0] {
            m61.write_byte(v);
        }
        canvas.handle_server_message(GoiTin::new_in(61, m61.data));
        assert_eq!(canvas.game.world_map.name_pos[1], "Thành Kho Báu");
        assert_eq!(canvas.game.rebuild.data_rebuild[0].price_coin, 1500);

        // 3. cmd 69 (CLAN info)
        let mut m69 = GoiTin::new_out(69);
        m69.write_byte(15);
        m69.write_byte(0);
        m69.write_byte(0);
        m69.write_int(77);
        m69.write_short(5);
        m69.write_utf("vn");
        m69.write_utf("Chiến Binh Rust");
        m69.write_short(9);
        m69.write_short(850);
        m69.write_short(1);
        m69.write_short(18);
        m69.write_short(30);
        m69.write_utf("knight_rust");
        m69.write_utf("Đoàn kết");
        m69.write_utf("Vui vẻ");
        m69.write_long(250_000);
        m69.write_int(99);
        m69.write_byte(1);
        m69.write_byte(1);
        m69.write_byte(3);
        m69.write_utf("Hạng Nhất");
        canvas.handle_server_message(GoiTin::new_in(69, m69.data));
        assert!(canvas.game.clan_screen.is_show);
        assert_eq!(canvas.game.social.my_clan.as_ref().unwrap().short_name, "VN");
        assert_eq!(canvas.game.social.my_clan.as_ref().unwrap().thanh_tich.len(), 1);
        canvas.game.clan_screen.is_show = false;

        // 4. cmd 48 (PARTY) + cmd 36 (BUY_SELL) + cmd -97 (USE_MOUNT) + cmd 76 (EFF_WEATHER)
        let mut m48 = GoiTin::new_out(48);
        m48.write_byte(2);
        m48.write_byte(2);
        m48.write_utf("knight_rust");
        m48.write_short(40);
        m48.write_byte(0);
        m48.write_byte(0);
        m48.write_utf("phapsu");
        m48.write_short(39);
        m48.write_byte(0);
        m48.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(48, m48.data));
        assert_eq!(canvas.game.social.party.as_ref().unwrap().members.len(), 2);

        let mut m36 = GoiTin::new_out(36);
        m36.write_byte(1);
        m36.write_utf("satthu");
        canvas.handle_server_message(GoiTin::new_in(36, m36.data));
        assert!(canvas.game.buy_sell_screen.is_show);
        assert_eq!(canvas.game.social.trade.partner_name, "satthu");

        let mut m97 = GoiTin::new_out(-97);
        m97.write_byte(0);
        m97.write_byte(2);
        m97.write_short(canvas.game.player.main.id as i16);
        canvas.handle_server_message(GoiTin::new_in(-97, m97.data));
        assert_eq!(canvas.game.player.main.type_mount, 2);

        let mut m76 = GoiTin::new_out(76);
        m76.write_byte(2); // snow
        m76.write_short(20);
        m76.write_short(15);
        canvas.handle_server_message(GoiTin::new_in(76, m76.data));
        assert_eq!(canvas.game.weathers.len(), 1);

        // 5. Interactive InputDialog + WorldMapState check
        canvas.game.input_dialog.open_single(
            "Chat TG",
            "Chat Thế Giới",
            false,
            crate::ui::input_dialog::MucDichNhap::ChatWorld,
            423,
            383,
            24,
        );
        for c in "Hello Knight".chars() {
            canvas.game.input_dialog.insert_char(c, &canvas.fonts);
        }
        assert_eq!(canvas.game.input_dialog.fields[0].get_text(), "Hello Knight");
        canvas.game.world_map.open(5);
        assert!(canvas.game.world_map.is_show);
    }

    #[test]
    fn test_loadmap_timeout_and_dialog_return_to_login() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::LoadMap;
        canvas.load_screen.enter_time_ms = current_time_millis() - 25_000;
        canvas.update();
        // After timeout on LoadMapScreen, client must return to LoginScreen instead of hanging on black logo spinner.
        assert!(canvas.current_screen == LoaiManHinh::Login);
        assert!(canvas.current_dialog.is_some());

        // Also verify command 6 (disconnect Exit button) returns from LoadMapScreen to LoginScreen.
        canvas.current_screen = LoaiManHinh::LoadMap;
        let cmd_exit = LenhGiaoDien::new("Thoát", 6, 0, NoiNhanLenh::MsgDialog);
        canvas.perform_command(&cmd_exit);
        assert!(canvas.current_screen == LoaiManHinh::Login);
        assert!(canvas.current_dialog.is_none());
    }

    #[test]
    fn test_npc_portrait_dialogue_quest_chain_and_combat_range_aoe() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();

        // 1. Decode `-50` (`handle_npc_big`) with `IdBigAvatar` + `infoObject` + `nameGiaotiep`
        let mut m_npc = GoiTin::new_out(-50);
        m_npc.write_byte(1);
        m_npc.write_utf("Miss Sophia");
        m_npc.write_utf("Cửa hàng");
        m_npc.write_byte(-5);
        m_npc.write_byte(2);
        m_npc.write_short(204);
        m_npc.write_short(244);
        m_npc.write_byte(1);
        m_npc.write_byte(1);
        m_npc.write_byte(2);
        m_npc.write_byte(10); // IdBigAvatar
        m_npc.write_utf("Chào hiệp sĩ dũng cảm! Ngươi muốn mua vật phẩm hay nhận nhiệm vụ?");
        m_npc.write_byte(1); // isPerson = 1
        m_npc.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(-50, m_npc.data));

        // Seed an available quest at NPC `-5` (`Miss Sophia`)
        canvas.game.inven.quests_available.push(crate::model::item::DuLieuNhiemVu {
            id: 42,
            is_main: true,
            kind_state: 0,
            type_quest: 1,
            id_npc_from: -5,
            id_npc_to: -5,
            name: "Tiêu diệt Sói Trắng".into(),
            str_detail_talk: "1Làng Sói đang bị lũ sói hung dữ quấy phá!>0Để tôi ra tay dẹp loạn giúp cô!".into(),
            str_detail_help: "Đánh bại 5 Sói Trắng ngoài bìa rừng.".into(),
            str_short_detail: "Sói Trắng: 0/5".into(),
            id_targets: vec![3],
            totals: vec![5],
            got: vec![0],
        });

        // Verify overhead quest marker (`1 = !` new quest)
        assert_eq!(canvas.game.inven.npc_quest_marker(-5), 1);

        // Interact with Miss Sophia -> opens `Menu2` in `MENU_NPC` portrait mode with `[Cửa hàng, Nhiệm vụ, Đóng]`
        canvas.game.start_npc_interaction(-5, CAT_NPC, None);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.menu2.is_show_menu);
        assert_eq!(canvas.menu2.is_npc_menu, crate::ui::menu2::MENU_NPC);
        assert_eq!(canvas.menu2.npc_big_avatar, 510);
        assert_eq!(canvas.menu2.menu_items.len(), 3); // Cửa hàng, Nhiệm vụ, Đóng

        // Trigger "Nhiệm vụ" (`cmd 51`) -> opens Quest list -> trigger quest `52` -> step-by-step dialogue -> Quest Dialog (`cmd 52`)
        let cmd_quest_list = LenhGiaoDien::new("Nhiệm vụ", 51, -5, NoiNhanLenh::GameScreen);
        canvas.perform_command(&cmd_quest_list);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert_eq!(canvas.menu2.menu_items.len(), 1);
        let cmd_pick_q = canvas.menu2.menu_items[0].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&cmd_pick_q);
        assert!(canvas.menu2.is_show_menu);
        assert_eq!(canvas.menu2.npc_speaker_name, "Miss Sophia");

        // Advance step 1 -> step 2 (player speaking) -> Quest Accept MsgDialog
        let cmd_next = LenhGiaoDien::new("Tiếp", 56, 0, NoiNhanLenh::GameScreen);
        canvas.perform_command(&cmd_next);
        assert_eq!(canvas.menu2.npc_speaker_name, "knight_rust");
        canvas.perform_command(&cmd_next);
        assert!(canvas.current_dialog.is_some());
        assert_eq!(
            canvas.current_dialog.as_ref().unwrap().quest_meta,
            Some((42, 0, 0))
        );
        canvas.current_dialog = None;
        canvas.menu2.do_close_menu();

        // Verify `Phase3Service::build_quest` wire layout (`short id, byte nhantra, byte main_sub`)
        let q_pkt = GoiLenhGame::build_quest(42, 0, 1);
        assert_eq!(q_pkt.command, 52);
        assert_eq!(q_pkt.data, vec![0, 42, 1, 0]);

        // 2. Verify out-of-range combat approach + `mFramePlash` swing + AoE multi-target impact
        canvas.game.skills.seed_demo_skills();
        for lv in &mut canvas.game.skills.skills[1].levels {
            lv.n_target = 3;
            lv.range_lan = 80;
        }
        let mut m1 = DoiTuongGame::new_monster(101, 3, 0, "Sói Trắng".into(), 330, 250, 500, 10);
        let mut m2 = DoiTuongGame::new_monster(102, 3, 0, "Sói Trắng".into(), 345, 255, 500, 10);
        m1.is_server_control = true;
        m2.is_server_control = true;
        canvas.game.add_or_update_object(m1);
        canvas.game.add_or_update_object(m2);
        canvas.game.obj_focus = Some((101, CAT_MONSTER));

        // Player is at x=210, monster at x=330 (`dist = 120 > range 100`) -> starts walking first!
        canvas.game.start_or_approach_skill(1, None);
        assert!(canvas.game.pending_attack.is_some());
        assert!(!canvas.game.pending_attack.as_ref().unwrap().swing_started);

        // Tick world until player approaches into range, swings, and hits both AoE monsters!
        for _ in 0..30 {
            canvas.update();
        }
        let hp1 = canvas.game.find_object_mut(101, CAT_MONSTER).unwrap().hp;
        let hp2 = canvas.game.find_object_mut(102, CAT_MONSTER).unwrap().hp;
        assert!(hp1 < 500, "primary target should take damage after approaching");
        assert!(hp2 < 500, "AoE secondary target within rangeLan should also take damage");
    }

    fn save_test_png(g: &DoHoa, path: &str) {
        let Ok(file) = std::fs::File::create(path) else { return };
        let w = std::io::BufWriter::new(file);
        let mut enc = png::Encoder::new(w, g.width as u32, g.height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = enc.write_header() {
            let mut rgb = Vec::with_capacity((g.width * g.height * 3) as usize);
            for &px in &g.buffer {
                rgb.push(((px >> 16) & 0xFF) as u8);
                rgb.push(((px >> 8) & 0xFF) as u8);
                rgb.push((px & 0xFF) as u8);
            }
            let _ = writer.write_image_data(&rgb);
        }
    }

    #[test]
    fn test_menu_opens_tabscreen_hud_focus_equip_preview_and_char_effects() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.game.seed_phase3_demo(&canvas.fonts, "none");

        // 1. Verify MainTabNew exact 423x383 geometry (`w_long == 170`, `y_money == 5`, `x_money == 311`)
        assert_eq!(canvas.game.tab_screen.w_long, 170);
        assert_eq!(canvas.game.tab_screen.y_money, 5);
        assert_eq!(canvas.game.tab_screen.x_money, 311);

        // 2. At `Lv <= 10`, tapping `MENU` (`other_0` at `[8, 43]`) must open `TabScreenNew` directly (NOT `Menu2`!)
        canvas.game.player.main.lv = 5;
        canvas.pointer_pressed(18, 52);
        canvas.pointer_released(18, 52);
        canvas.update();
        assert!(canvas.game.tab_screen.is_show, "MENU button must open TabScreenNew directly");
        assert!(!canvas.menu2.is_show_menu, "MENU button must NOT open a text Menu2 list");
        canvas.game.tab_screen.is_show = false;

        // 3. At `Lv > 10` (e.g. `Lv.57`), `other_0` is hidden; tapping top-left HP/MP bar `(0..95, 0..42)` or `'u'` opens `TabScreenNew`
        canvas.game.player.main.lv = 57;
        assert_eq!(
            canvas.game.hud.handle_pointer(18, 52, 57),
            crate::screen::hud::ThaoTacHud::None
        );
        canvas.pointer_pressed(40, 18);
        canvas.pointer_released(40, 18);
        canvas.update();
        assert!(canvas.game.tab_screen.is_show);
        canvas.game.tab_screen.is_show = false;
        assert!(canvas.handle_game_shortcut("u"));
        assert!(canvas.game.tab_screen.is_show);
        canvas.game.tab_screen.is_show = false;

        // 4. Test `-52` (`by = 113` `DataSkillEff`) + `EffectCharWearing` + humanoid NPC (`id_image == -1`)
        let star_png = read_jar_resource("/x1/interface/rebuild.png").expect("star png");
        let mut eff_data: Vec<u8> = vec![1, 0, 0, 0, 14, 14]; // 1 SmallImage (14x14)
        eff_data.extend_from_slice(&18i16.to_be_bytes()); // 18 frames (1 full 18-frame cycle)
        for i in 0..18 {
            eff_data.push(2); // 2 PartFrames (1 bottom, 1 top)
            eff_data.extend_from_slice(&(-16i16 + (i % 3) as i16).to_be_bytes());
            eff_data.extend_from_slice(&(-34i16).to_be_bytes());
            eff_data.extend_from_slice(&[0, 0, 0]); // bottom
            eff_data.extend_from_slice(&(4i16).to_be_bytes());
            eff_data.extend_from_slice(&(-34i16).to_be_bytes());
            eff_data.extend_from_slice(&[0, 1, 1]); // top mirrored
        }
        eff_data.extend_from_slice(&[1, 0, 0, 0, 1, 0, 1, 0, 1, 0]); // sequence + frameChar
        let mut m52 = GoiTin::new_out(-52);
        m52.write_byte(113);
        m52.write_short(40); // idPhiPhong = 40
        m52.write_int(star_png.len() as i32);
        m52.data.extend_from_slice(&star_png);
        m52.data.extend_from_slice(&eff_data);
        canvas.handle_server_message(GoiTin::new_in(-52, m52.data));
        assert!(canvas.parts.get_eff_mat_na(40, 10, None).is_some());

        canvas.game.player.main.id_phi_phong = 40;
        canvas.game.player.main.add_eff_char_wearing(1, 57);

        // 5. Verify clicking `(X)` at `(403, 17)` closes `TabScreenNew` and NEVER opens `MiniMapFullState`!
        canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_INVEN);
        canvas.pointer_pressed(403, 17);
        canvas.pointer_released(403, 17);
        canvas.update();
        assert!(!canvas.game.tab_screen.is_show, "Clicking (X) must close TabScreenNew");
        assert!(!canvas.game.mini_full.is_show, "Clicking (X) must NOT open MiniMapFullState");

        // 6. Verify `cmd 25` (`itemTemplate`) survives `cmd 13` (`listChar`) without losing `attr_meta` / `potion_tem`!
        let mut m25 = GoiTin::new_out(25);
        m25.write_short(1); // 1 potion template
        m25.write_short(2); // id=2
        m25.write_short(1); // icon=1
        m25.write_long(120);
        m25.write_utf("Bình Máu Lớn");
        m25.write_utf("Hồi 800 HP tức thì");
        m25.write_byte(0);
        m25.write_byte(0);
        m25.write_byte(1);
        m25.write_short(800);
        m25.write_boolean(true);
        m25.write_byte(2); // 2 attr_meta entries
        m25.write_utf("Tấn công");
        m25.write_byte(0);
        m25.write_byte(0);
        m25.write_utf("Tấn công");
        m25.write_byte(2);
        m25.write_byte(2);
        m25.write_short(0); // 0 materials
        for _ in 0..7 {
            m25.write_short(1);
        }
        m25.write_byte(5);
        m25.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(25, m25.data));

        let mut m13 = GoiTin::new_out(13);
        m13.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(13, m13.data));
        assert!(canvas.game.inven.potion_tem.contains_key(&2), "potion_tem must survive listChar");
        assert_eq!(canvas.game.inven.attr_meta.len(), 2, "attr_meta must survive listChar");

        // Restore Game screen + rich stats + 11 skills + large stack counts for visual verification
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_demo_map();
        canvas.game.inven.attr_meta = crate::model::item::HanhTrang::default().attr_meta;
        canvas.game.seed_phase3_demo(&canvas.fonts, "none");
        canvas.game.player.tiem_nang = [[61, 61, 61, 341], [0, 47, 34, 7]];
        canvas.game.inven.player_info_char = vec![
            crate::model::item::ChiTietThuocTinh::new(0, 586),
            crate::model::item::ChiTietThuocTinh::new(1, 420),
            crate::model::item::ChiTietThuocTinh::new(14, 310),
            crate::model::item::ChiTietThuocTinh::new(11, 1200),
            crate::model::item::ChiTietThuocTinh::new(12, 850),
            crate::model::item::ChiTietThuocTinh::new(13, 640),
            crate::model::item::ChiTietThuocTinh::new(40, 150),
        ];
        canvas.game.inven.eff_skill_resists = ["12".into(), "8".into(), "15".into(), "5".into(), "10".into()];
        if let Some(first_it) = canvas.game.inven.inventory.first_mut() {
            first_it.num_potion = 31120;
        }
        for extra_id in 5..11 {
            let mut sk = canvas.game.skills.skills[1].clone();
            sk.id = extra_id;
            sk.icon_id = (extra_id % 6) as i16;
            sk.type_paint = ((extra_id + 1) % 2) as i8;
            canvas.game.skills.skills.push(sk);
        }

        // 7. Verify `cmd 23` `SHOP_POTION` (`0`), `CHEST` (`3`), and `REBUILD` (`5`)
        let mut m23_pot = GoiTin::new_out(23);
        m23_pot.write_utf("Cửa hàng Dược Phẩm");
        m23_pot.write_byte(0); // SHOP_POTION = 0
        m23_pot.write_short(1);
        m23_pot.write_short(2); // potion id 2 ("Bình Máu Lớn")
        canvas.handle_server_message(GoiTin::new_in(23, m23_pot.data));
        assert!(canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_shop_mode);
        assert_eq!(canvas.game.inven.active_shop.as_ref().unwrap().items[0].item_name, "Bình Máu Lớn");
        canvas.game.tab_screen.is_show = false;

        let mut m23_reb = GoiTin::new_out(23);
        m23_reb.write_utf("Cường hóa trang bị");
        m23_reb.write_byte(5); // REBUILD = 5
        m23_reb.write_short(0);
        canvas.handle_server_message(GoiTin::new_in(23, m23_reb.data));
        assert!(
            canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_rebuild_mode,
            "NPC REBUILD (by=5) must open TabScreen rebuild tab"
        );
        canvas.game.tab_screen.is_show = false;
        canvas.game.tab_screen.is_rebuild_mode = false;

        // 8. Verify continuous D-pad hold moves player smoothly every tick!
        let start_y = canvas.game.player.main.y;
        canvas.pointer_pressed(55, 383 - 55 - 26); // Hold Up on D-pad
        for _ in 0..8 {
            canvas.update();
        }
        assert!(
            canvas.game.player.main.y < start_y - 12,
            "Holding virtual D-pad Up must continuously move player upward"
        );

        let mut g = DoHoa::new(423, 383);
        let out_dir = r"C:\Users\Admin\.gemini\antigravity\brain\fdfafd08-30ea-4ff4-a900-7e15f5470374\scratch";
        if std::path::Path::new(out_dir).exists() {
            canvas.game_tick = 12;
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_dpad_v3.png"));
            canvas.pointer_released(55, 383 - 55 - 26);

            canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_INVEN);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_tab_inven_v3.png"));

            canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_EQUIP);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_tab_equip_v3.png"));

            canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_INFO);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_tab_info_v3.png"));

            canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_SKILL);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_tab_skill_v3.png"));

            canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_CONFIG);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_tab_config_v3.png"));
        }
    }

    #[test]
    fn test_mount_running_focus_arrow_item_menu_config_and_info_other_player() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.game.seed_phase3_demo(&canvas.fonts, "none");

        // 1. Parse full `cmd 26` (`catalogyMonster` + `MountTemplate` + `arrInfoEff` + `Arr_Fly`)
        let mut m26 = GoiTin::new_out(26);
        m26.write_short(1);
        m26.write_short(3);
        m26.write_utf("Sói Xanh");
        m26.write_byte(15);
        m26.write_int(1200);
        m26.write_byte(0);
        // 8 mount byte matrices (`1` mount row each)
        let write_mat = |m: &mut GoiTin, row: &[i8]| {
            m.write_byte(1);
            m.write_byte(row.len() as i8);
            for &b in row {
                m.write_byte(b);
            }
        };
        write_mat(&mut m26, &[10, 11, 12, 13, 14]); // FRAME_VE_TRUOC
        write_mat(&mut m26, &[11, 11, 12, 10]); // DY_CHAR_STAND
        write_mat(&mut m26, &[12, 11, 10, 12, 11, 10, 13, 12, 11, 11, 10, 9]); // DY_CHAR_MOVE
        write_mat(&mut m26, &[0, 0, 0, 0, 0, 0, 0, 0]); // dx
        write_mat(&mut m26, &[2, 2, 2, 2, 2, 2, 2, 2]); // dy
        write_mat(&mut m26, &[2, 2, 3, 3, 4, 4]); // FRAME_MOVE_LR
        write_mat(&mut m26, &[7, 7, 8, 8, 9, 9]); // FRAME_MOVE_DOWN
        write_mat(&mut m26, &[12, 12, 13, 13, 14, 14]); // FRAME_MOVE_UP
        // speed = [4]
        m26.write_byte(1);
        m26.write_byte(4);
        // ATB_Can_Not_Paint, Pet.mTypemove, mItem_Equip_Tem, mItem_Rotate_Tem_Equip, idBossNew, ID_HAIR_NO_HAT
        for _ in 0..6 {
            m26.write_byte(0);
        }
        // One custom pet sheet with one 2x2 region at (3, 1), one frame and one idle step.
        let custom_pet = [
            1, 0, 3, 1, 2, 2,
            0, 1, 1, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 1, 0,
        ];
        m26.write_byte(1);
        m26.write_byte(2);
        m26.write_short(custom_pet.len() as i16);
        m26.data.extend(custom_pet);
        // arrInfoEff (2 entries)
        m26.write_short(2);
        m26.write_byte(3);
        m26.write_byte(0);
        m26.write_byte(0);
        m26.write_byte(0);
        m26.write_byte(3);
        m26.write_byte(55);
        m26.write_byte(55);
        m26.write_byte(3);
        // Arr_Fly = []
        m26.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(26, m26.data));
        assert_eq!(canvas.world_imgs.mount_templates.speed_of(0), 4);
        assert!(canvas.world_imgs.pet_animations[&2].is_some());

        // Test mount speed bonus + saddle pose `frame == 3` + hoof dust (`EffectEnd 55`)
        canvas.game.player.main.type_mount = 0;
        assert_eq!(
            canvas
                .game
                .player
                .main
                .effective_v_max(&canvas.world_imgs.mount_templates),
            10
        );
        let x0 = canvas.game.player.main.x;
        canvas.key_hold[6] = true; // Right
        for _ in 0..6 {
            canvas.update();
        }
        canvas.key_hold[6] = false;
        assert!(canvas.game.player.main.x >= x0 + 50, "Mounted player must run with MountTemplate speed bonus");
        assert_eq!(canvas.game.player.main.frame, 3, "Mounted rider must hold saddle pose 3 while running");
        assert!(
            canvas.game.effects.effects.iter().any(|e| e.is_end_kind && e.type_effect == 55),
            "Running ground mount must spawn hoof dust EffectEnd(55)"
        );

        // 2. Test 10-frame HP-colored focus arrow (`focus_hp_frame`)
        let mut mob = DoiTuongGame::new_monster(77, 3, 0, "Cua Biển".into(), 290, 260, 1000, 15);
        mob.hp = 1000;
        assert_eq!(mob.focus_hp_frame(), 0);
        mob.hp = 500;
        assert_eq!(mob.focus_hp_frame(), 4);
        mob.hp = 50;
        assert_eq!(mob.focus_hp_frame(), 9);
        canvas.game.add_or_update_object(mob);
        canvas.game.obj_focus = Some((77, CAT_MONSTER));

        // 3. Test inventory `Menu2` click (`Sử dụng`, `Gán phím` -> `"Ô số 1..5"`, `Bán vật phẩm` confirm, `cat=7` `-107`)
        assert_eq!(
            crate::net::phase4_service::GoiLenhPhu::build_use_material(42).command,
            -107
        );
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        canvas.game.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::ItemContextMenu { idx: 0 });
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.menu2.is_show_menu);

        let mut g = DoHoa::new(423, 383);
        let out_dir = r"C:\Users\Admin\.gemini\antigravity\brain\fdfafd08-30ea-4ff4-a900-7e15f5470374\scratch";
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v4_item_menu.png"));
        }

        // Click row 1 ("Gán phím tắt (1-5)") with slight 5px mouse wiggle -> must still select and open `"Ô số 1..5"` Menu2!
        let row1_x = canvas.menu2.menu_x + canvas.menu2.w / 2;
        let row1_y = canvas.menu2.menu_y + 3 + canvas.menu2.menu_w + canvas.menu2.menu_w / 2;
        canvas.pointer_pressed(row1_x, row1_y);
        canvas.pointer_dragged(row1_x + 4, row1_y + 5); // < 12px wiggle must NOT cancel click!
        canvas.pointer_released(row1_x + 4, row1_y + 5);
        canvas.update();
        assert!(canvas.menu2.is_show_menu, "Clicking Gán phím tắt must open Ô số 1..5 Menu2");
        assert_eq!(canvas.menu2.menu_items[0].caption, "Ô số 1");
        // Click "Ô số 1"
        let slot0_y = canvas.menu2.menu_y + 3 + canvas.menu2.menu_w / 2;
        canvas.pointer_pressed(row1_x, slot0_y);
        canvas.pointer_released(row1_x, slot0_y);
        canvas.update();
        assert!(!canvas.menu2.is_show_menu);
        assert_eq!(canvas.game.skills.hotkeys[0][0].kind, crate::skill::HOTKEY_POTION);

        // 4. Test `TabConfig` (`Cài đặt`): zero scroll jump + clicking `"Kênh thế giới"` opens `InputDialog` where typing `'u'` types `'u'`!
        canvas.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_CONFIG);
        assert_eq!(canvas.game.tab_screen.scroll_y, 0);
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v4_tab_config.png"));
        }
        // Row 0 = "Hướng dẫn", Row 1 = "Kênh thế giới" (no clan/party yet)
        let cfg_x = canvas.game.tab_screen.x_begin + canvas.game.tab_screen.w_black / 2;
        let cfg_row1_y = canvas.game.tab_screen.y_begin + 28 + 14;
        canvas.pointer_pressed(cfg_x, cfg_row1_y);
        canvas.pointer_released(cfg_x, cfg_row1_y);
        canvas.update();
        assert!(canvas.game.input_dialog.is_show, "Clicking Kênh thế giới must open InputDialog");
        assert!(canvas.is_typing_text(), "is_typing_text must be true when InputDialog is open");
        assert!(!canvas.handle_game_shortcut("u"), "Shortcut 'u' must not fire while typing in InputDialog");
        canvas.on_char_input('u');
        assert_eq!(canvas.game.input_dialog.fields[0].get_text(), "u");
        canvas.on_escape();
        assert!(!canvas.game.input_dialog.is_show);

        // 5. Test `cmd 49` (`OTHER_PLAYER_INFO`) -> `InfoOtherPlayerScreen` wearing avatar + pet + full stat tooltip!
        let mut m49 = GoiTin::new_out(49);
        m49.write_short(88); // player_id
        m49.write_utf("s2reallove2s");
        m49.write_byte(0); // clazz Warrior
        m49.write_byte(1); // head
        m49.write_byte(9); // eye
        m49.write_byte(2); // hair
        m49.write_short(100); // lv
        m49.write_int(235818); // hp
        m49.write_int(235818); // max_hp
        m49.write_byte(-1); // type_pk
        m49.write_short(0); // point_pk
        m49.write_byte(2); // weapon record followed by armor record
        // Weapon record
        m49.write_byte(0);
        m49.write_utf("Kiếm Hổ Vương");
        m49.write_byte(0);
        m49.write_byte(8);
        m49.write_short(7);
        m49.write_byte(0); // part=0
        m49.write_byte(12); // +12
        m49.write_short(90);
        m49.write_byte(3); // purple
        m49.write_byte(2); // 2 stats
        m49.write_byte(0);
        m49.write_int(2450);
        m49.write_byte(40);
        m49.write_int(320);
        m49.write_byte(0);
        // Armor record at index 1 with equipment page key 12
        m49.write_byte(12);
        m49.write_utf("Giáp Hổ Nam [Khoá]");
        m49.write_byte(0);
        m49.write_byte(0);
        m49.write_short(12);
        m49.write_byte(2); // body part=2
        m49.write_byte(10); // +10
        m49.write_short(85);
        m49.write_byte(6); // green
        m49.write_byte(2); // 2 stats
        m49.write_byte(14);
        m49.write_int(1860);
        m49.write_byte(33);
        m49.write_int(4500);
        m49.write_byte(0);
        // Clan
        m49.write_short(1); // clan icon
        m49.write_utf("24H");
        m49.write_byte(127);
        m49.write_utf("Bang 24H");
        // Pet in slot 5
        let pet_record_start = m49.data.len();
        m49.write_byte(5);
        m49.write_utf("Đại bàng");
        m49.write_byte(4);
        m49.write_short(35);
        m49.write_short(500);
        m49.write_byte(18);
        m49.write_byte(2); // pet image
        m49.write_byte(4); // sprite rows
        m49.write_byte(1);
        m49.write_int(120);
        for _ in 0..7 {
            m49.write_short(10);
        }
        m49.write_byte(1);
        m49.write_byte(0);
        m49.write_int(600);
        m49.write_int(800);
        // kind = VIEW_OTHER (0)
        m49.write_byte(0);
        let mut map_player = DoiTuongGame::new_player(88, 0, "s2reallove2s", 0, 0);
        map_player.id_weapon = 199;
        map_player.id_part_fashion[0] = 9;
        canvas.game.vec_players.push(map_player);
        let mut without_pet = m49.data[..pet_record_start].to_vec();
        without_pet.extend([255, 0]); // No pet; type VIEW_OTHER.
        canvas.handle_server_message(GoiTin::new_in(49, without_pet));
        assert!(canvas.game.info_other.is_show);
        assert!(canvas.game.info_other.pet_info.is_none());
        assert_eq!(canvas.game.info_other.target.id_weapon, -1);
        assert_eq!(canvas.game.info_other.target.id_part_fashion[0], -1);
        assert_eq!(canvas.game.info_other.equips.keys().copied().collect::<Vec<_>>(), [0, 12]);

        canvas.game.info_other.is_show = false;
        canvas.handle_server_message(GoiTin::new_in(49, m49.data[..m49.data.len() - 2].to_vec()));
        assert!(!canvas.game.info_other.is_show);

        canvas.handle_server_message(GoiTin::new_in(49, m49.data));
        assert!(canvas.game.info_other.is_show);
        assert_eq!(canvas.game.info_other.target.body, 2);
        assert_eq!(canvas.game.info_other.equips.keys().copied().collect::<Vec<_>>(), [0, 5, 12]);
        let pet_item = &canvas.game.info_other.equips[&5];
        assert_eq!(pet_item.item_category, 9);
        assert_eq!(pet_item.image_id, 18);
        assert_eq!(pet_item.minfo[0].max_dam, 800);
        let pet = canvas.game.info_other.pet_info.as_ref().unwrap();
        assert_eq!(pet.image_id, 2);
        assert_eq!(pet.frame_rows, 4);
        canvas.game.info_other.index_tab = 12;
        canvas.game.info_other.id_select = Some(0); // Select armor in the equipment grid
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v4_info_other.png"));
        }
        canvas.game.info_other.id_select = None;
        let avatar_x = canvas.game.info_other.x + canvas.game.info_other.w / 2;
        let avatar_y = canvas.game.info_other.y + 60;
        canvas.pointer_pressed(avatar_x, avatar_y);
        canvas.pointer_released(avatar_x, avatar_y);
        canvas.update();
        assert!(canvas.menu2.is_show_menu);
        let commands: Vec<_> = canvas.menu2.menu_items.iter().map(|cmd| cmd.sub_index).collect();
        assert_eq!(commands, [4, 2, 3, 1, 5]);
        let chat_x = canvas.menu2.menu_x + canvas.menu2.w / 2;
        let chat_y = canvas.menu2.menu_y + 3 + canvas.menu2.menu_w / 2;
        canvas.pointer_pressed(chat_x, chat_y);
        canvas.pointer_released(chat_x, chat_y);
        canvas.update();
        assert!(canvas.game.msg_chat.is_show);
        assert_eq!(canvas.game.msg_chat.tabs[canvas.game.msg_chat.id_select].name, "s2reallove2s");
        canvas.game.msg_chat.is_show = false;

        // 6. Snapshot mounted running + HP focus arrow + weapon slash & skill effect
        if std::path::Path::new(out_dir).exists() {
            // Seed a simple 3x5 mount test sheet so offline snapshot shows mount rendering too
            canvas.game.tab_screen.is_show = false;
            canvas.game.player.main.direction = 2;
            canvas.game.player.main.action = crate::game_objects::main_object::AC_MOVE;
            canvas.game.player.main.vx = -10;
            let _ = canvas
                .game
                .player
                .main
                .update_mount(&canvas.world_imgs.mount_templates);
            canvas.game_tick = 14;
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v4_mount_and_focus.png"));

            canvas.game.player.main.type_mount = -1;
            canvas.game.player.main.direction = 3;
            canvas.game.player.main.action = AC_FIRE;
            canvas.game.player.main.weapon_frame = 5;
            canvas.game.player.main.plash_now.type_plash = 1;
            canvas.game.effects.add_skill_effect(21, 240, 235, 290, 240);
            canvas.game.effects.add_skill_effect(29, 240, 235, 240, 235);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v4_combat_slash.png"));
        }
    }

    #[test]
    fn test_obstacle_collision_all_4_npc_types_and_server_dialogs_chest() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.current_screen = LoaiManHinh::Game;

        // 1. Place a solid 2x2 obstacle wall (e.g. house/tree footprint) right of the player at tiles (11..=12, 9..=10)
        canvas.game.player.main.x = 9 * W_TILE + 12;
        canvas.game.player.main.y = 10 * W_TILE + 12;
        canvas.game.player.main.to_x = canvas.game.player.main.x;
        canvas.game.player.main.to_y = canvas.game.player.main.y;
        let wall_left_px = 11 * W_TILE;
        for ty in 8..=12 {
            for tx in 11..=12 {
                let idx = (ty * canvas.load_map.map_w + tx) as usize;
                if idx < canvas.load_map.map_type.len() {
                    canvas.load_map.map_type[idx] = crate::map::load_map::T_MAP_STAND;
                }
            }
        }

        // a) Hold Right key (including while mounted at high speed = 10px/tick) -> MUST clamp cleanly before `wall_left_px` and NEVER teleport across!
        canvas.game.player.main.type_mount = 0;
        canvas.world_imgs.mount_templates.speed = vec![4];
        canvas.key_hold[6] = true;
        for _ in 0..30 {
            canvas.update();
            assert!(
                canvas.game.player.main.x < wall_left_px,
                "Mounted movement must never enter or cross solid obstacle tiles (got x={})",
                canvas.game.player.main.x
            );
            assert_eq!(
                canvas.load_map.get_tile(canvas.game.player.main.x, canvas.game.player.main.y),
                crate::map::load_map::T_MAP_NORMAL
            );
        }
        canvas.key_hold[6] = false;
        canvas.game.player.main.type_mount = -1;

        // b) Virtual D-pad Right tap/hold into obstacle -> must also stop cleanly before `wall_left_px`
        canvas.pointer_pressed(55 + 26, 383 - 55);
        for _ in 0..15 {
            canvas.update();
            assert!(canvas.game.player.main.x < wall_left_px);
        }
        canvas.pointer_released(55 + 26, 383 - 55);
        canvas.update();

        // c) Click-to-move to the other side of the 2x2 wall (`tile 14, 10`) -> BFS routes AROUND the obstacle without ever stepping onto tiles 11..=12!
        let path_around = update_find_road(&canvas.load_map, 14, 10, canvas.game.player.main.x / W_TILE, canvas.game.player.main.y / W_TILE, 100)
            .expect("BFS must find path around 2x2 obstacle");
        for &(tx, ty) in &path_around {
            assert!(
                !( (11..=12).contains(&tx) && (8..=12).contains(&ty) ),
                "BFS waypoint ({tx},{ty}) must never pass through solid obstacle"
            );
        }

        // 2. Test all 4 KnightOnline NPC mechanisms + pathfinding snap onto blocked NPC tiles!
        // Mechanism A: `cmd 5` humanoid bot NPC (`is_bot = -55`, `Phó chỉ huy`)
        let mut bot_placeholder = DoiTuongGame::new_player(901, CAT_PLAYER, "", 14 * W_TILE, 6 * W_TILE);
        bot_placeholder.x = 14 * W_TILE;
        bot_placeholder.y = 6 * W_TILE;
        canvas.game.add_or_update_object(bot_placeholder);
        let mut m5 = GoiTin::new_out(5);
        m5.write_short(901);
        m5.write_utf("Phó chỉ huy");
        m5.write_short((14 * W_TILE) as i16);
        m5.write_short((6 * W_TILE) as i16);
        m5.write_byte(1); // clazz
        m5.write_byte(-55); // isBot in -100..-3 => NPC!
        m5.write_byte(0); // head
        m5.write_byte(8); // eye
        m5.write_byte(1); // hair
        m5.write_short(60); // lv
        m5.write_int(5000);
        m5.write_int(5000);
        m5.write_byte(-1);
        m5.write_short(0);
        m5.write_byte(0); // 0 equips
        m5.write_short(-1); // no clan
        m5.write_byte(-1); // no pet
        m5.write_byte(0); // 0 fashion
        m5.write_short(-1);
        m5.write_byte(-1);
        m5.write_boolean(false);
        m5.write_byte(1);
        m5.write_byte(1);
        canvas.handle_server_message(GoiTin::new_in(5, m5.data));
        let bot_obj = canvas.game.find_object_mut(901, CAT_PLAYER).expect("bot NPC");
        assert!(bot_obj.is_npc_actor(), "Bot Other_Players (-100..=-3) must be treated as NPC");
        assert_eq!(bot_obj.get_npc_wire_id(), -55, "Bot NPC wire ID must be is_bot (-55)");
        assert_eq!(bot_obj.name, "Phó chỉ huy");
        assert_eq!(bot_obj.is_person, 0);

        // Mechanism B: `cmd -96` (`npcServer`) custom server NPC with embedded PNG + collision block
        let sample_png = read_jar_resource("/x1/interface/rebuild.png").expect("sample png");
        let mut m96 = GoiTin::new_out(-96);
        m96.write_short(180); // x
        m96.write_short(168); // y
        m96.write_short(180); // x_block
        m96.write_short(168); // y_block
        m96.write_byte(2); // w_block (tiles)
        m96.write_byte(2); // h_block (tiles)
        m96.write_byte(0); // dx
        m96.write_byte(-6); // dy
        m96.write_byte(1); // nFrame
        m96.write_utf("Đá dịch chuyển");
        m96.write_utf("Đá dịch chuyển");
        m96.write_byte(-21); // idImage => getIDnpc() == -21
        m96.write_byte(15); // 15 equip/avatar shorts
        for i in 0..15 {
            m96.write_short(if i == 13 { 8 } else { 0 });
        }
        m96.write_short(sample_png.len() as i16);
        m96.data.extend_from_slice(&sample_png);
        m96.write_byte(1);
        m96.write_byte(0);
        m96.write_byte(-21); // npc.ID
        canvas.handle_server_message(GoiTin::new_in(-96, m96.data));
        let npc_sv = canvas
            .game
            .vec_players
            .iter()
            .find(|o| o.is_npc_server && o.id == -21)
            .expect("npcServer must be added to vec_players");
        assert!(npc_sv.is_npc_actor());
        assert_eq!(npc_sv.get_npc_wire_id(), -21);

        // Pathfinding onto a 3x3 blocked NPC (`set_block_npc`) must snap to an adjacent walkable tile instead of returning None!
        canvas.load_map.set_block_npc(180, 168 - 24, 2, 2);
        let npc_road = update_find_road(
            &canvas.load_map,
            180 / W_TILE,
            168 / W_TILE,
            canvas.game.player.main.x / W_TILE,
            canvas.game.player.main.y / W_TILE,
            100,
        );
        assert!(npc_road.is_some(), "Pathfinding to a blocked NPC footprint must snap to nearest walkable neighbor");

        // 3. Test `cmd 64` (`Help_From_Server`), `cmd -30` (`Dynamic_Menu` clears dialog), `cmd -32` (`ty_dlg == 0` confirm), `cmd -31` (`Dialog_More_server` 1-byte kind), and `cmd 65` (`CharChest` with `max_chest` byte 0)!
        let mut m64 = GoiTin::new_out(64);
        m64.write_byte(-21);
        m64.write_utf("Chào mừng bạn đến Làng Sói!\x08Hãy gặp Phó chỉ huy để nhận nhiệm vụ.");
        canvas.handle_server_message(GoiTin::new_in(64, m64.data));
        assert!(canvas.menu2.is_show_menu);
        assert_eq!(canvas.game.server_help_steps.len(), 2);
        canvas.menu2.do_close_menu();

        // `cmd -32` with `ty_dlg == 0` MUST set `server_dialog_meta = Some((id_dlg, 0))` (2-button confirm), NOT plain local OK!
        let mut m32 = GoiTin::new_out(-32);
        m32.write_short(77);
        m32.write_byte(0); // typeDialog == 0
        m32.write_utf("Bạn có muốn mở Rương Quà không?");
        canvas.handle_server_message(GoiTin::new_in(-32, m32.data));
        assert_eq!(
            canvas.current_dialog.as_ref().and_then(|d| d.server_dialog_meta),
            Some((77, 0)),
            "cmd -32 with typeDialog == 0 must preserve server_dialog_meta so OK replies cmd -32"
        );

        // `cmd -30` (`Dynamic_Menu`) arriving while `current_dialog` is active MUST clear `current_dialog` and set `menu2.is_sv = true`!
        let mut m30 = GoiTin::new_out(-30);
        m30.write_short(-55);
        m30.write_byte(3);
        m30.write_byte(2);
        m30.write_utf("Cửa hàng trang bị");
        m30.write_utf("Nhiệm vụ hàng ngày");
        m30.write_utf("Phó chỉ huy");
        canvas.handle_server_message(GoiTin::new_in(-30, m30.data));
        assert!(canvas.current_dialog.is_none(), "Dynamic_Menu (-30) must clear current_dialog");
        assert!(canvas.menu2.is_show_menu && canvas.menu2.is_sv);
        canvas.menu2.do_close_menu();

        // `cmd -31` (`Dialog_More_server`): short idDialog + 1-byte typeDialog + per-field inputType byte!
        let mut m31 = GoiTin::new_out(-31);
        m31.write_short(12); // idDialog
        m31.write_byte(5); // 1-byte typeDialog!
        m31.write_utf("Nhập Giftcode");
        m31.write_byte(1); // 1 field
        m31.write_utf("Mã quà tặng:");
        m31.write_byte(0); // inputType
        canvas.handle_server_message(GoiTin::new_in(-31, m31.data));
        assert!(canvas.game.input_dialog.is_show);
        assert_eq!(
            canvas.game.input_dialog.purpose,
            crate::ui::input_dialog::MucDichNhap::ServerMoreInfo { id_npc: 12, kind: 5 }
        );
        assert_eq!(canvas.game.input_dialog.labels[0], "Mã quà tặng:");
        canvas.game.input_dialog.is_show = false;

        // `cmd 65` (`CharChest`): byte 0 = maxChest (56), byte 1 = op (0), byte 2 = cat (4), coin, gold, count...
        let mut m65 = GoiTin::new_out(65);
        m65.write_byte(56); // maxChest!
        m65.write_byte(0); // op = 0 (full sync + open chest)
        m65.write_byte(4); // cat = 4 (potions)
        m65.write_byte(4); // item cat
        m65.write_byte(1); // 1 potion in chest
        m65.write_short(2); // potion id 2
        m65.write_short(99); // qty 99
        m65.write_byte(1); // canSell
        m65.write_byte(1); // canTrade
        canvas.handle_server_message(GoiTin::new_in(65, m65.data));
        assert_eq!(canvas.game.inven.max_chest, 56);
        assert_eq!(canvas.game.inven.chest.len(), 1);
        assert_eq!(canvas.game.inven.chest[0].num_potion, 99);
        assert!(canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_shop_mode);
    }

    #[test]
    fn test_quick_menu_top_hud_chat_and_gunner_combat_fx() {
        let out_dir = r"C:\Users\Admin\.gemini\antigravity\brain\fdfafd08-30ea-4ff4-a900-7e15f5470374\scratch";
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_demo_map();
        canvas.current_screen = LoaiManHinh::Game;

        let mut g = DoHoa::new(423, 383);

        // 1. Dynamic Quick Menu entries & hover-only caption (`Ngựa` + `Đồ sát` included, clan/party conditional)
        canvas.game.hud.sync_quick_state(false, false, false);
        assert_eq!(canvas.game.hud.quick_menu_entries().len(), 8);
        canvas.game.hud.sync_quick_state(true, true, true);
        assert_eq!(canvas.game.hud.quick_menu_entries().len(), 10);
        canvas.game.hud.show_quick_menu = true;
        // Hover over index 5 (Auto) to verify single hovered caption
        let (bx, by, _, _) = canvas.game.hud.quick_bar_geometry();
        canvas.game.hud.update_quick_hover(bx + 20 + 5 * 40, by + 20, true);
        assert_eq!(canvas.game.hud.quick_hover_idx, Some(5));

        // 2. Top HUD: Server Info Banner (`Mèo mập đã xuất hiện`), Target Focus (`Amin 100/100`), MiniMap `Kv` badge
        canvas.game.add_info_char("Mèo mập đã xuất hiện");
        canvas.game.obj_focus = canvas.game.vec_players.first().map(|o| (o.id, o.type_object));
        canvas.game.add_player_chat_bubble(
            canvas.game.player.main.id,
            crate::game_objects::main_object::CAT_PLAYER,
            "Chờ chút… test font!",
            &canvas.fonts,
        );
        assert_eq!(canvas.fonts.tahoma_7_black.get_width("…"), canvas.fonts.tahoma_7_black.get_width("..."));
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v5_quick_and_hud.png"));
        }

        // 3. MsgChat with `"Bạn bè"` tab + `imgTab[2]` tiled body + `ChatTextField`
        canvas.game.hud.show_quick_menu = false;
        canvas.game.msg_chat.add_new_chat("Bạn bè", "A1: ", "Đi săn boss nhé!", 3, false, &canvas.fonts);
        canvas.game.msg_chat.id_select = 3; // Select "Nhóm" tab so "Tin", "Thủ", "Bang", "Bạn" show inactive
        canvas.game.msg_chat.is_show = true;
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v5_msg_chat.png"));
        }
        canvas.game.msg_chat.is_show = false;

        canvas.game.chat_bar.is_show = true;
        canvas.game.chat_bar.text = "Hello Knight!".into();
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v5_chat_bar.png"));
        }
        canvas.game.chat_bar.is_show = false;

        // 4. Gunner (`clazz = 3`) & Sword (`clazz = 0`) combat effects + D-pad L/R/U/D highlight + Mount dust
        canvas.game.player.main.clazz = 3;
        canvas.game.effects.preload_class_combat_effs(3);
        for id in [47, 60, 50, 18] {
            let effects = &canvas.game.effects;
            assert!(
                effects.eff_frames.get(&id).is_some_and(Option::is_some)
                    || effects.pending_eff_requests.contains(&(id as i16)),
                "Hiệu ứng {id} phải được nạp từ bộ nhớ đệm hoặc đưa vào hàng đợi."
            );
        }
        canvas.game.player.main.action = AC_FIRE;
        canvas.game.player.main.direction = 3;
        canvas.game.player.main.weapon_frame = 5;
        let px = canvas.game.player.main.x;
        let py = canvas.game.player.main.y - canvas.game.player.main.h_one / 2;
        let caster: crate::effect::AnhNhanVat = (&canvas.game.player.main).into();
        let mut target = caster;
        target.x += 72;
        target.y -= 8;
        canvas.game.effects.add_cast_charge(19, caster);
        canvas.game.effects.add_attack_cast(23, caster, &[target], (423, 383));
        canvas.game.effects.add_attack_cast(51, caster, &[target], (423, 383));
        // Java starts EffectSkill.f at -1 and waits for all four scattered
        // bullets plus the five-frame minimum before emitting end 12.
        for _ in 0..5 {
            canvas.game.effects.update();
            assert!(!canvas.game.effects.effects.iter().any(|e| e.is_end_kind && e.type_effect == 12));
        }
        canvas.game.effects.update();
        assert!(canvas.game.effects.effects.iter().any(|e| e.is_end_kind && e.type_effect == 12 && e.eff_img_id == 60));

        // Verify Ground Mount UP dust emits 2 directional puffs (`EffectEnd 55` -> `f_remove = 9`)
        let mut wolf = DoiTuongGame::new_player(99, CAT_PLAYER, "WolfRider", px, py + 24);
        wolf.type_mount = 2;
        wolf.action = crate::game_objects::main_object::AC_MOVE;
        wolf.vx = 0;
        wolf.vy = -8;
        wolf.direction = 1; // DIR_UP
        wolf.f_mount = 3;
        let puffs = wolf.update_mount_puffs(&canvas.world_imgs.mount_templates);
        assert_eq!(puffs.len(), 2, "Ground mount moving UP must emit 2 hoof dust puffs");
        for (dx, dy, ddir) in puffs {
            canvas.game.effects.add_end_effect_dir(55, dx, dy, ddir);
        }
        assert!(canvas.game.effects.effects.iter().any(|e| e.is_end_kind && e.type_effect == 55 && e.f_remove == 9));

        // Verify D-pad Left (key 4 -> TRANS_MIRROR) and Right (key 6 -> TRANS_NONE) alignment & snapshots
        canvas.game.hud.active_key_highlight = 4;
        canvas.game.hud.highlight_timer = 3;
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v6_dpad_left_gunner.png"));
            canvas.game.hud.active_key_highlight = 6;
            canvas.game.player.main.clazz = 0;
            canvas.game.player.main.weapon_frame = 6;
            canvas.game.effects.effects.clear();
            canvas.game.effects.add_skill_effect(21, px, py, px + 36, py);
            canvas.paint(&mut g);
            save_test_png(&g, &format!(r"{out_dir}\verify_v6_dpad_right_sword.png"));
        }

        // 5. Verify column-major 3x5 Mount frame sampling (DOWN = col 1, UP = col 2, L/R = col 0),
        //    dead monster focus clearing, and wide Hành trang `doMenu` layout without popup on `"Đồng tiền Horae"`.
        let mut sheet = vec![0u32; 30 * 50];
        for py_cell in 0..50usize {
            for px_cell in 0..30usize {
                let col = px_cell / 10;
                sheet[py_cell * 30 + px_cell] = match col {
                    0 => 0xFF00FF00, // Col 0 = L/R green
                    1 => 0xFFFF2222, // Col 1 = DOWN red
                    _ => 0xFF2244FF, // Col 2 = UP blue
                };
            }
        }
        canvas.game.effects.effects.clear();
        canvas.world_imgs.mount.insert(
            0,
            crate::game_objects::main_object::OAnh {
                img: Some(crate::clib::m_image::Anh {
                    width: 30,
                    height: 50,
                    pixels: sheet,
                }),
                time_null: 0,
            },
        );
        canvas.world_imgs.mount_templates.frame_ve_truoc = vec![vec![5, 6, 7, 8, 9, 10, 11, 12, 13, 14]];
        canvas.game.player.main.type_mount = 0;
        canvas.game.player.main.direction = 0; // DIR_DOWN -> frame_mount = 5 or 6 (Col 1 = RED!)
        canvas.game.player.main.action = AC_STAND;
        canvas.game.player.main.vx = 0;
        canvas.game.player.main.vy = 0;
        let _ = canvas
            .game
            .player
            .main
            .update_mount(&canvas.world_imgs.mount_templates);
        let mut mg = DoHoa::new(423, 383);
        canvas.paint(&mut mg);
        if std::path::Path::new(out_dir).exists() {
            save_test_png(&mg, &format!(r"{out_dir}\verify_v7_mount_down.png"));
        }
        let sx = canvas.game.player.main.x - canvas.game.camera_main.x_cam;
        let sy = canvas.game.player.main.y - canvas.game.camera_main.y_cam;
        let mut saw_red_col1 = false;
        let mut saw_blue_col2 = false;
        let mut sample_cols = Vec::new();
        for y_off in (sy - 14)..=(sy + 4) {
            if y_off >= 0 && y_off < 383 && sx >= 0 && sx < 423 {
                let p = mg.buffer[(y_off as usize) * 423 + (sx as usize)] & 0x00FFFFFF;
                sample_cols.push(p);
                if p == 0x00FF2222 {
                    saw_red_col1 = true;
                }
                if p == 0x002244FF {
                    saw_blue_col2 = true;
                }
            }
        }
        assert!(
            saw_red_col1 && !saw_blue_col2,
            "DOWN mount must sample 3x5 column 1 (red), not column 2 (blue)! fm={}, sx={}, sy={}, ysai={}, ym={}, colors={:08X?}",
            canvas.game.player.main.frame_mount,
            sx,
            sy,
            canvas.game.player.main.ysai,
            canvas.game.player.main.y_mount,
            sample_cols
        );
        if std::path::Path::new(out_dir).exists() {
            if let Ok(mut raw) = std::fs::read(r"target\debug\rms\image10701.bin") {
                crate::clib::rms::encoding(&mut raw);
                if let Some(mimg) = crate::clib::m_image::Anh::from_png_bytes(&raw) {
                    canvas.world_imgs.mount.insert(
                        1,
                        crate::game_objects::main_object::OAnh {
                            img: Some(mimg),
                            time_null: 0,
                        },
                    );
                    canvas.world_imgs.mount_templates.frame_ve_truoc = vec![vec![5, 6, 7, 8, 9, 10, 11, 12, 13, 14]; 20];
                    canvas.game.player.main.type_mount = 1;
                    canvas.game.player.main.direction = 0; // DOWN
                    let _ = canvas.game.player.main.update_mount(&canvas.world_imgs.mount_templates);
                    canvas.paint(&mut mg);
                    save_test_png(&mg, &format!(r"{out_dir}\verify_v7_real_mount1_down.png"));
                    canvas.game.player.main.direction = 2; // LEFT
                    canvas.game.player.main.action = crate::game_objects::main_object::AC_MOVE;
                    canvas.game.player.main.vx = -6;
                    let _ = canvas.game.player.main.update_mount(&canvas.world_imgs.mount_templates);
                    canvas.paint(&mut mg);
                    save_test_png(&mg, &format!(r"{out_dir}\verify_v7_real_mount1_left.png"));
                    canvas.game.player.main.vx = 0;
                    canvas.game.player.main.action = AC_STAND;
                    canvas.game.player.main.direction = 0;
                }
            }
        }
        canvas.game.player.main.type_mount = -1;

        // Dead monster focus clearing (`cmd 17` & `handle_fire_object` & `update`)
        let mut mob2 = DoiTuongGame::new_monster(202, 2, 0, "Sói xám".into(), px + 30, py, 100, 5);
        mob2.is_die = false;
        mob2.action = AC_STAND;
        canvas.game.add_or_update_object(mob2);
        canvas.game.obj_focus = Some((202, CAT_MONSTER));
        let mut die_msg = GoiTin::new_out(17);
        die_msg.write_short(canvas.game.player.main.id as i16);
        die_msg.write_short(202);
        canvas.handle_server_message(GoiTin::new_in(17, die_msg.data));
        assert!(
            canvas.game.obj_focus.is_none(),
            "Monster death cmd 17 must clear obj_focus immediately"
        );

        // Also test `handle_fire_object` (`cmd 9`) killing a focused monster clears `obj_focus`
        let mut mob3 = DoiTuongGame::new_monster(203, 2, 0, "Sói xám 2".into(), px + 40, py, 100, 5);
        mob3.is_die = false;
        mob3.action = AC_STAND;
        canvas.game.add_or_update_object(mob3);
        canvas.game.obj_focus = Some((203, CAT_MONSTER));
        let mut fire_msg = GoiTin::new_out(9);
        fire_msg.write_short(canvas.game.player.main.id as i16);
        fire_msg.write_byte(0); // skill index
        fire_msg.write_byte(1); // 1 target
        fire_msg.write_short(203);
        fire_msg.write_int(120); // hp_show
        fire_msg.write_int(0); // hp_last <= 0 -> dead!
        fire_msg.write_int(canvas.game.player.main.hp);
        fire_msg.write_int(canvas.game.player.main.mp);
        fire_msg.write_byte(0);
        fire_msg.write_int(0);
        canvas.handle_server_message(GoiTin::new_in(9, fire_msg.data));
        assert!(
            canvas.game.obj_focus.is_none(),
            "Fatal combat packet killing focused monster must clear obj_focus"
        );

        // Wide Hành trang (`w_long > 0`) on non-potion Horae coin: no popup menu on double-tap, only Java `doMenu` buttons!
        canvas.menu2.do_close_menu();
        let mut horae = crate::model::item::VatPham::default();
        horae.id = 999;
        horae.item_name = "Đồng tiền Horae".into();
        horae.item_category = 4;
        horae.type_potion = 5;
        horae.can_sell = 1;
        canvas.game.inven.inventory.push(horae);
        let horae_slot = canvas.game.inven.inventory.len() - 1;
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        canvas.game.tab_screen.id_select = horae_slot;
        let col = (horae_slot as i32) % canvas.game.tab_screen.num_w_inven;
        let row = (horae_slot as i32) / canvas.game.tab_screen.num_w_inven;
        let cell_x = canvas.game.tab_screen.x_begin + col * canvas.game.tab_screen.w_one_item + 8;
        let cell_y = canvas.game.tab_screen.y_begin + row * canvas.game.tab_screen.w_one_item + 8;
        canvas.pointer_pressed(cell_x, cell_y);
        canvas.pointer_released(cell_x, cell_y);
        canvas.update();
        assert!(
            !canvas.menu2.is_show_menu,
            "Double-tapping bag item when w_long > 0 must NOT open centered Menu2 popup!"
        );
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v7_bag_horae.png"));
        }
    }

    #[test]
    fn test_v8_npc_shop_rebuild_clan_quick_menu_and_auto_dialogs() {
        use crate::model::item::{VatPham, LoaiCuaHang};
        use crate::model::social::BangHoi;
        use crate::screen::game_screen::LoaiMenuGame;
        use crate::ui::msg_dialog::{DLG_AUTO_BUFF, DLG_AUTO_GET_ITEM, DLG_AUTO_HP_MP, DLG_PARTY};

        let mut canvas = KhungGame::new(423, 383);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_demo_map();
        canvas.game.seed_phase3_demo(&canvas.fonts, "none");

        // Seed potion template id 2 ("Sói xám") via `cmd 25` so ClanShop renders real item + price
        let mut m25 = GoiTin::new_out(25);
        m25.write_short(1);
        m25.write_short(2);
        m25.write_short(10);
        m25.write_long(1_000_000_000);
        m25.write_utf("Sói xám");
        m25.write_utf("+20% MP trong 10 giây, tốc độ +2, không mất thể lực khi đánh");
        m25.write_byte(4);
        m25.write_byte(0);
        m25.write_byte(1);
        m25.write_short(0);
        m25.write_boolean(true);
        m25.write_byte(0);
        m25.write_short(0);
        for _ in 0..7 {
            m25.write_short(1);
        }
        m25.write_byte(5);
        m25.write_byte(0);
        canvas.handle_server_message(GoiTin::new_in(25, m25.data));

        let mut clan = BangHoi::new(7, 1, "HR", 127);
        clan.coin = 500_000;
        clan.gold = 250;
        canvas.game.player.main.my_clan = Some(crate::game_objects::main_object::BangCuaNhanVat {
            id: 7,
            id_icon: 1,
            short_name: "HR".into(),
            chuc_vu: 127,
        });
        canvas.game.social.my_clan = Some(clan);

        let out_dir = r"C:\Users\Admin\.gemini\antigravity\brain\fdfafd08-30ea-4ff4-a900-7e15f5470374\scratch";
        let mut mg = DoHoa::new(423, 383);

        // 1. `SHOP_POTION_CLAN` (id_tab = 8, "Hành trang Bang") MUST open 1-tab screen with `is_clan = false`
        //    and Java 4 right-pane buttons `[Mua 1, Mua 10, Mua 30, Mua nhiều]` (`TabShopNew.java:1438-1443`)!
        canvas.game.inven.potion_tem.insert(
            2,
            crate::model::item::MauTieuHao {
                id: 2,
                icon_id: 2,
                name: "Sói xám".into(),
                content: "+20% MP trong 10 giây, tốc độ +2, không mất thể lực khi đánh".into(),
                price: 1_000_000_000,
                type_potion: 2,
                money_type: 0,
                sell_potion: 0,
                value_potion: 0,
                can_trade: false,
            },
        );
        let mut m23_clan = GoiTin::new_out(23);
        m23_clan.write_utf("Hành trang Bang");
        m23_clan.write_byte(8); // SHOP_POTION_CLAN = 8
        m23_clan.write_short(1);
        m23_clan.write_short(2);
        canvas.handle_server_message(GoiTin::new_in(23, m23_clan.data));
        assert!(canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_shop_mode);
        assert!(canvas.game.tab_screen.is_single_shop_tab, "Clan shop id_tab=8 must be single-tab");
        assert_eq!(canvas.game.tab_screen.tab_count(), 1, "Clan shop must have 1 tab only");
        let (btn_labels, bx10, by10) = {
            let shop_ref = canvas.game.inven.active_shop.as_ref().unwrap();
            assert_eq!(shop_ref.kind, LoaiCuaHang::Normal);
            assert!(!shop_ref.is_clan, "Java MainTabNew.isClan is false across SHOP_POTION_CLAN");
            let shop_btns = canvas.game.tab_screen.shop_action_buttons(&shop_ref.items[0], shop_ref);
            let labels: Vec<String> = shop_btns.iter().map(|b| b.0.to_string()).collect();
            (labels, shop_btns[1].2, shop_btns[1].3)
        };
        assert_eq!(btn_labels, vec!["Mua 1", "Mua 10", "Mua 30", "Mua nhiều"]);
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v9_clan_shop_buttons.png"));
        }
        // Clicking "Mua 10" button directly must open confirmation dialog!
        canvas.pointer_pressed(bx10, by10);
        canvas.pointer_released(bx10, by10);
        canvas.update();
        assert!(canvas.current_dialog.is_some(), "Mua 10 must open confirmation dialog");
        canvas.current_dialog = None;
        canvas.game.tab_screen.is_show = false;

        // 2. `cmd 69 sub 21` (`ClanInventory`, cat 3) opens single-tab ClanInventory ONLY with "Sử dụng" (NO "Mua")
        let mut m69 = GoiTin::new_out(69);
        m69.write_byte(21);
        m69.write_byte(3);
        m69.write_short(1);
        m69.write_short(2);
        m69.write_short(5);
        canvas.handle_server_message(GoiTin::new_in(69, m69.data));
        assert!(canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_single_shop_tab);
        assert_eq!(canvas.game.tab_screen.tab_count(), 1);
        let cinv_btns: Vec<String> = {
            let clan_inv_ref = canvas.game.inven.active_shop.as_ref().unwrap();
            assert_eq!(clan_inv_ref.kind, LoaiCuaHang::ClanInventory);
            assert!(!clan_inv_ref.is_clan);
            canvas
                .game
                .tab_screen
                .shop_action_buttons(&clan_inv_ref.items[0], clan_inv_ref)
                .into_iter()
                .map(|b| b.0.to_string())
                .collect()
        };
        assert_eq!(cinv_btns, vec!["Sử dụng"]);
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v9_clan_inventory.png"));
        }
        canvas.game.tab_screen.is_show = false;

        // 2b. Verify `cmd -44` (`newNPCInfo`) parses `IdBigAvatar` + NPC quest interaction without sprite sheet fallback
        let mut npc_test = DoiTuongGame::new_npc("Lisa".into(), "Cửa hàng".into(), -4, 3, 180, 200, 2);
        npc_test.is_person = 1;
        npc_test.info_object = "Chào chiến binh trẻ! Ta có đồ tốt cho ngươi.".into();
        canvas.game.add_or_update_object(npc_test);
        let mut m44 = GoiTin::new_out(-44);
        m44.write_short(-4);
        m44.write_utf("Lisa");
        m44.write_int(100);
        m44.write_int(100);
        m44.write_short(1);
        m44.write_short(180);
        m44.write_short(200);
        m44.write_byte(0);
        m44.write_byte(0);
        m44.write_utf("");
        m44.write_short(3); // img_id != -1
        m44.write_byte(2); // nFrame
        m44.write_short(-1); // IdBigAvatar = -1 (must NOT fall back to spritesheet id_image!)
        canvas.handle_server_message(GoiTin::new_in(-44, m44.data));
        canvas.game.start_npc_interaction(-4, CAT_NPC, None);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.menu2.is_show_menu && canvas.menu2.npc_big_avatar == -1);
        if std::path::Path::new(out_dir).exists() {
            canvas.menu2.update();
            for _ in 0..30 {
                canvas.menu2.update();
            }
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v9_npc_talk.png"));
        }
        canvas.menu2.do_close_menu();

        // 3. `cmd 23 id_tab = 5` (`REBUILD`) opens 2-tab TabScreen + Cường hóa opens Menu2 Xu/Ngọc confirm!
        let mut m23_reb = GoiTin::new_out(23);
        m23_reb.write_utf("Cường hóa trang bị");
        m23_reb.write_byte(5);
        m23_reb.write_short(0);
        canvas.handle_server_message(GoiTin::new_in(23, m23_reb.data));
        assert!(canvas.game.tab_screen.is_show && canvas.game.tab_screen.is_rebuild_mode);
        assert!(!canvas.game.tab_screen.is_single_shop_tab);
        assert_eq!(canvas.game.tab_screen.tab_count(), 2);
        canvas.game.rebuild.seed_demo_rebuild(&canvas.game.inven);
        let mut touch_flag = canvas.is_touch;
        let _ = canvas.game.apply_tab_action(
            crate::screen::tab_screen::ThaoTacTab::PutRebuildItem { idx: 2 },
            None,
            &mut touch_flag,
        );
        assert!(canvas.game.rebuild.item_re.is_some());
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_rebuild_tab.png"));
        }
        canvas.game.last_npc_id = -4;
        canvas.game.apply_rebuild_action(
            crate::screen::rebuild::ThaoTacRen::StartUpgrade { fast: false },
            None,
        );
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.menu2.is_show_menu && canvas.menu2.is_npc_menu == crate::ui::menu2::MENU_NPC);
        assert_eq!(
            canvas.menu2.menu_items.iter().map(|c| c.caption.as_str()).collect::<Vec<_>>(),
            vec!["Vàng", "Ngọc", "Đóng"]
        );
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v9_rebuild_confirm_npc.png"));
        }
        canvas.menu2.do_close_menu();
        canvas.game.tab_screen.is_show = false;
        canvas.game.tab_screen.is_rebuild_mode = false;

        // 4. QuickMenu Mount (`Ngựa`), `Đồ sát`, `Thoát`, and `Đội nhóm` (`DLG_PARTY`)
        canvas.game.player.main.type_mount = -1;
        canvas.game.player.main.id_horse = -1;
        canvas.game.handle_phase4_quick_menu(0, &canvas.load_map, 423, 383, None);
        assert_eq!(
            canvas.game.pending_dialog_text.as_deref(),
            Some("Bạn không có ngựa trong hành trang.")
        );
        if let Some(txt) = canvas.game.pending_dialog_text.take() {
            canvas.start_ok_dialog(&txt);
        }
        assert!(canvas.current_dialog.is_some());
        canvas.current_dialog = None;

        // Add mount potion id=62 and mount up!
        canvas.game.inven.inventory.push(VatPham::new_potion(
            62, 62, "Ngựa Nâu".into(), "Thú cưỡi".into(), 1, 4, 1000, 3, 0, 1, 1,
        ));
        canvas.game.handle_phase4_quick_menu(0, &canvas.load_map, 423, 383, None);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.menu2.is_show_menu && canvas.menu2.menu_items.iter().any(|c| c.caption == "Ngựa Nâu"));
        let mount_cmd = canvas.menu2.menu_items[0].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&mount_cmd);
        assert!(canvas.game.player.main.type_mount >= 0, "Selecting mount must mount player");
        canvas.game.handle_phase4_quick_menu(0, &canvas.load_map, 423, 383, None);
        assert_eq!(canvas.game.player.main.type_mount, -1, "QuickMenu mount while mounted must dismount");

        // Đồ sát confirm & Thoát confirm
        canvas.game.player.main.type_pk = -1;
        canvas.game.player.type_pk = -1;
        canvas.game.handle_phase4_quick_menu(13, &canvas.load_map, 423, 383, None);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert!(canvas.current_dialog.is_some(), "Đồ sát must ask confirmation");
        let dosat_cmd = canvas.current_dialog.as_ref().unwrap().cmd_list[0].clone();
        canvas.perform_command(&dosat_cmd);
        assert_eq!(canvas.game.player.type_pk, 0);
        canvas.game.handle_phase4_quick_menu(13, &canvas.load_map, 423, 383, None);
        assert_eq!(canvas.game.player.type_pk, -1, "Toggling Đồ sát off must clear PK flag");

        let _ = canvas.game.apply_tab_action(ThaoTacTab::Logout, None, &mut touch_flag);
        canvas.open_game_menu(LoaiMenuGame::ConfirmLogout);
        assert!(canvas.current_dialog.is_some(), "Thoát must open confirmation dialog");
        canvas.current_dialog = None;

        // Party (`Đội nhóm`) opens DLG_PARTY directly when in a party
        canvas.game.social.seed_demo_social();
        canvas.game.handle_phase4_quick_menu(4, &canvas.load_map, 423, 383, None);
        if let Some(req) = canvas.game.pending_menu_request.take() {
            canvas.open_game_menu(req);
        }
        assert_eq!(canvas.current_dialog.as_ref().unwrap().dlg_type, DLG_PARTY);
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_party_dialog.png"));
        }
        canvas.current_dialog = None;

        // 5. AutoMenu 5 Java options & interactive Auto HP/MP, Auto Get Item, Auto Buff dialogs
        canvas.open_game_menu(LoaiMenuGame::AutoMenu);
        assert_eq!(canvas.menu2.menu_items.len(), 5, "AutoMenu must match Java 5 options");
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_auto_menu.png"));
        }

        // Open Auto HP/MP (`cmd 71`)
        let cmd_hpmp = canvas.menu2.menu_items[2].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&cmd_hpmp);
        assert_eq!(canvas.current_dialog.as_ref().unwrap().dlg_type, DLG_AUTO_HP_MP);
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_auto_hpmp.png"));
        }
        let ok_hpmp = canvas.current_dialog.as_ref().unwrap().cmd_list[1].clone();
        canvas.perform_command(&ok_hpmp);
        assert!(canvas.game.auto_hpmp_enabled && canvas.game.hud.auto_hpmp_active);

        // Open Auto Get Item (`cmd 70`)
        canvas.open_game_menu(LoaiMenuGame::AutoMenu);
        let cmd_item = canvas.menu2.menu_items[1].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&cmd_item);
        assert_eq!(canvas.current_dialog.as_ref().unwrap().dlg_type, DLG_AUTO_GET_ITEM);
        let ok_item = canvas.current_dialog.as_ref().unwrap().cmd_list[1].clone();
        canvas.perform_command(&ok_item);
        assert!(canvas.game.auto_get_item_enabled && canvas.game.hud.auto_item_active);

        // Seed learned buff skill (`type_skill = 1`) -> open Auto Buff (`cmd 72`), toggle via key 5
        let mut buff_sk = canvas.game.skills.skills[1].clone();
        buff_sk.id = 12;
        buff_sk.type_skill = 1;
        buff_sk.icon_id = 3;
        buff_sk.name = "Hộ Thân".into();
        canvas.game.skills.skills.push(buff_sk);
        canvas.game.skills.cur_lv_skill[4] = 1;
        canvas.game.skills.cur_lv_skill[12] = 1;
        canvas.open_game_menu(LoaiMenuGame::AutoMenu);
        let cmd_buff = canvas.menu2.menu_items[3].clone();
        canvas.menu2.do_close_menu();
        canvas.perform_command(&cmd_buff);
        assert_eq!(canvas.current_dialog.as_ref().unwrap().dlg_type, DLG_AUTO_BUFF);
        canvas.key_pressed[5] = true;
        canvas.update();
        assert!(canvas.game.hud.auto_buff_active, "Pressing 5 on learned buff slot must activate auto buff");
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_auto_buff.png"));
        }
        canvas.current_dialog = None;
        if std::path::Path::new(out_dir).exists() {
            canvas.paint(&mut mg);
            save_test_png(&mg, &format!(r"{out_dir}\verify_v8_auto_hud_badge.png"));
        }
    }
}

#[cfg(test)]
mod repair_tests {
    use super::*;
    use crate::ui::input_dialog::MucDichNhap;

    #[test]
    fn character_selection_clears_previous_party() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.game.social.party = Some(crate::model::social::NhomChoi::new("Old".into(), 10, 1, 0));
        let mut list = GoiTin::new_out(13);
        list.write_byte(0);
        canvas.handle_server_message(list);
        assert!(canvas.game.social.party.is_none());
    }

    #[test]
    fn npc_speech_uses_the_latest_npc_with_the_same_wire_id() {
        let mut canvas = KhungGame::new(423, 383);
        let mut bot = DoiTuongGame::new_player(901, CAT_PLAYER, "Bot", 90, 90);
        bot.is_bot = -5;
        canvas.game.add_or_update_object(bot);
        canvas.game.add_or_update_object(DoiTuongGame::new_npc("NPC".into(), "".into(), -5, 2, 130, 90, 1));
        let mut msg = GoiTin::new_out(23);
        msg.write_utf("Speech");
        msg.write_byte(-5);
        canvas.handle_server_message(msg);
        assert!(canvas.game.vec_players[0].popup_chat.is_none());
        assert!(canvas.game.vec_players[1].popup_chat.is_some());
    }

    #[test]
    fn timed_buffs_refresh_by_type_and_expire_on_the_player() {
        let mut canvas = KhungGame::new(423, 383);
        let id = 600;
        canvas.game.player.main.id = id;
        for (effect, seconds) in [(2, 10), (4, 25), (2, 5)] {
            let mut msg = GoiTin::new_out(50);
            msg.write_byte(CAT_PLAYER);
            msg.write_short(id as i16);
            msg.write_byte(effect);
            msg.write_byte(seconds);
            canvas.handle_server_message(msg);
        }
        let mut skill = GoiTin::new_out(40);
        skill.write_byte(0);
        skill.write_byte(2);
        skill.write_short(id as i16);
        skill.write_byte(14);
        skill.write_int(20000);
        skill.write_short(id as i16);
        skill.write_byte(CAT_PLAYER);
        skill.write_byte(7);
        skill.write_byte(1);
        skill.write_byte(1);
        skill.write_int(40);
        canvas.handle_server_message(skill);

        let player = &mut canvas.game.player.main;
        assert_eq!(player.buffs.len(), 3);
        assert_eq!(player.buffs[2].kind, 7);
        assert_eq!(player.buffs[2].icon, Some(7));
        assert_eq!(player.buffs[2].attributes[0].value, 40);
        let short_deadline = player.buffs[0].expires_at;
        assert!(player.buffs[1].expires_at >= short_deadline + 20_000);
        player.update_effects(1, short_deadline);
        assert_eq!(player.buffs.len(), 2);
        assert_eq!(player.buffs[0].effect, 4);
    }

    #[test]
    fn server_dialog_respects_the_hint_flag_and_opens_the_top_up_form() {
        let mut canvas = KhungGame::new(423, 383);
        for hint in [false, true] {
            let mut msg = GoiTin::new_out(-31);
            msg.write_short(10);
            msg.write_byte(1);
            msg.write_utf("NPC");
            msg.write_byte(1);
            msg.write_utf("Label");
            msg.write_byte(0);
            msg.write_utf("initial");
            msg.write_byte(i8::from(!hint));
            canvas.handle_server_message(msg);
            assert_eq!(canvas.game.input_dialog.w, 140);
            assert_eq!(canvas.game.input_dialog.fields[0].str_null, if hint { "Label" } else { "" });
            assert_eq!(canvas.game.input_dialog.fields[0].get_text(), "initial");
        }

        let mut msg = GoiTin::new_out(-53);
        msg.write_short(1);
        msg.write_byte(1);
        msg.write_utf("Code");
        msg.write_utf("Confirm");
        msg.write_utf("Title");
        canvas.handle_server_message(msg);
        assert!(canvas.game.input_dialog.is_show);
        assert_eq!(canvas.game.input_dialog.title, "Title");
        assert_eq!(canvas.game.input_dialog.purpose, MucDichNhap::NapThe { kind: 1 });
        assert_eq!(canvas.game.input_dialog.labels, ["Code"]);
    }

    #[test]
    fn a_position_correction_clears_the_previous_movement_target() {
        let mut canvas = KhungGame::new(300, 300);
        canvas.load_screen.is_next_map = true;
        let player = &mut canvas.game.player;
        player.main.id = 60;
        player.main.to_x = 100;
        player.main.to_y = 90;
        player.pos_trans_road = vec![(2, 2), (3, 2)];
        player.count_auto_move = 1;
        player.x_stop_move = 100;
        player.y_stop_move = 90;
        let mut update = GoiTin::new_out(4);
        update.write_byte(CAT_PLAYER);
        update.write_short(0);
        update.write_short(60);
        update.write_short(140);
        update.write_short(130);
        update.write_byte(0);
        canvas.handle_server_message(update);
        let player = &canvas.game.player;
        assert_eq!((player.main.x, player.main.y, player.main.to_x, player.main.to_y), (140, 130, 140, 130));
        assert!(player.pos_trans_road.is_empty());
        assert_eq!(player.count_auto_move, 0);
    }

    #[test]
    fn incomplete_map_change_preserves_the_current_world() {
        let mut canvas = KhungGame::new(423, 383);
        canvas.load_map.id_map = 12;
        canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
        canvas.game.player.main.x = 120;
        canvas.game.add_or_update_object(DoiTuongGame::new_player(45, CAT_PLAYER, "Other", 130, 90));
        let mut msg = GoiTin::new_out(12);
        msg.write_short(17);
        msg.write_short(10);
        msg.write_short(12);
        msg.write_short(17);
        msg.write_utf("Map");
        msg.write_short(12);
        canvas.handle_server_message(msg);
        assert!(canvas.game.tab_screen.is_show);
        assert_eq!(canvas.load_map.id_map, 12);
        assert_eq!(canvas.game.player.main.x, 120);
        assert_eq!(canvas.game.vec_players.len(), 1);
    }
}

#[cfg(test)]
#[path = "completeness_tests.rs"]
mod completeness_tests;

#[cfg(test)]
#[path = "clan_menu_tests.rs"]
mod clan_menu_tests;

#[cfg(test)]
#[path = "full_parity_tests.rs"]
mod full_parity_tests;

#[cfg(test)]
#[path = "post_ui_tests.rs"]
mod post_ui_tests;

#[cfg(test)]
#[path = "next_ui_tests.rs"]
mod next_ui_tests;

#[cfg(test)]
#[path = "fourth_ui_tests.rs"]
mod fourth_ui_tests;

#[cfg(test)]
#[path = "fifth_ui_tests.rs"]
mod fifth_ui_tests;

#[cfg(test)]
#[path = "manual_ghost_tests.rs"]
mod manual_ghost_tests;
