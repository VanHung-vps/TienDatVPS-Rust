use crate::effect::{HieuUngSo, AnhNhanVat};
use crate::game_objects::main_object::{CAT_PLAYER, CAT_MONSTER, AC_DIE};
use super::game_screen::ManChoi;

impl ManChoi {
    pub(crate) fn combat_actor(&self, id: i32, category: i8) -> Option<AnhNhanVat> {
        let actor = if (id, category) == (self.player.main.id, CAT_PLAYER) { &self.player.main }
            else { self.vec_players.iter().find(|o| (o.id, o.type_object) == (id, category))? };
        (!actor.is_remove && !actor.is_stop).then(|| actor.into())
    }

    pub(crate) fn apply_combat_hp(&mut self, id: i32, category: i8, hp: i32) {
        let actor = if (id, category) == (self.player.main.id, CAT_PLAYER) { Some(&mut self.player.main) }
            else { self.find_object_mut(id, category) };
        if let Some(actor) = actor {
            actor.hp = hp;
            if hp <= 0 {
                if category == CAT_MONSTER { actor.mark_monster_dead(crate::clib::m_system::current_time_millis()); }
                else { actor.action = AC_DIE; }
            }
        }
    }

    /// `EffectSkill.setAddEffKillPlus`: presentation only; HP comes from the packet.
    pub(crate) fn bonus_feedback(&mut self, caster: AnhNhanVat, target: AnhNhanVat, types: &[i8], values: &[i32]) -> Option<i32> {
        let local_cast = (caster.id, caster.category) == (self.player.main.id, CAT_PLAYER);
        let color = if local_cast { HieuUngSo::COLOR_EFF_CRI } else { HieuUngSo::COLOR_FIRE_PERSON };
        let (x, y) = (target.x, target.y - target.height / 2);
        let mut damage_color = None;
        for (&kind, &value) in types.iter().zip(values) {
            match kind {
                1 => {
                    self.effects.add_end_effect(29, x, y);
                    self.effects.add_num("xuyên giáp", x, y, color);
                    if local_cast { damage_color = Some(color); }
                }
                2 | 3 => {
                    self.effects.add_absorption(target, caster, kind == 3);
                    self.effects.add_num(format!("-{value}"), x, y, if kind == 2 { 3 } else { 4 });
                }
                4 => {
                    self.effects.add_attack_cast(6, target, &[target], (self.hud.w_screen, self.hud.h_screen));
                    self.effects.add_num("chí mạng", x, y, color);
                    if local_cast { damage_color = Some(color); }
                }
                5 => {
                    self.effects.add_attack_cast(67, target, &[caster], (self.hud.w_screen, self.hud.h_screen));
                    let reflected_color = if (target.id, target.category) == (self.player.main.id, CAT_PLAYER) { 7 } else { 6 };
                    self.effects.add_num("Phản đòn", x, y, reflected_color);
                }
                _ => {},
            }
        }
        damage_color
    }
}
