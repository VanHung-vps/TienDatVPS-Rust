/// `Monster_Skill(byte)` v403. The second byte in opcode 86 is unused by Java.
pub(crate) fn visual(id: u8) -> Option<(i32, u8)> {
    Some(match id {
        0..=13 => (50, id / 2),
        14..=27 => (0, (id - 14) / 2),
        28..=31 => (2, (id - 28) / 2),
        32..=41 => ([71, 72, 73, 74, 75, 76, 77, 14, 78, 79][usize::from(id - 32)], 0),
        44..=51 => ([93, 94, 95, 96, 97, 98, 99, 100][usize::from(id - 44)], 0),
        54..=56 => (104 + i32::from(id - 54), 0),
        59 => (108, 0),
        61..=63 => (113 + i32::from(id - 61), 0),
        64..=66 => (124 + i32::from(id - 64), 0),
        _ => return None,
    })
}
