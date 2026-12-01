use crate::fold_vietnamese;

pub const BACH_HO_NAME: &str = "Bạch Hổ";
pub const BACH_HO_HOST: &str = "hs8.teamobi.com";
pub const GAME_PORT: i32 = 19129;

pub fn is_bach_ho(server: &str) -> bool {
    matches!(
        fold_vietnamese(server).as_str(),
        "bh" | "bach ho" | "bach ho new" | "bach ho (new)" | BACH_HO_HOST
    )
}
