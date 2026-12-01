use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub(crate) enum SuKienMayChu {
    Notice(String),
    Menu(i16, i8),
    MenuNotice(i16, String),
    Confirm(i16, i8),
    DialogReply(i16, i8, i8),
    BattlefieldCodeSubmitted,
    CompetitionList,
    MonsterDied(i32),
}

/// Bounded, session-local observations. Player chat never enters this journal.
#[derive(Default)]
pub(crate) struct NhatKyMayChu {
    epoch: u64,
    sequence: u64,
    events: VecDeque<(u64, SuKienMayChu)>,
}

impl NhatKyMayChu {
    pub(crate) fn reset(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.events.clear();
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn cursor(&self) -> u64 {
        self.sequence
    }

    pub(crate) fn push(&mut self, event: SuKienMayChu) {
        self.sequence += 1;
        self.events.push_back((self.sequence, event));
        while self.events.len() > 64 {
            self.events.pop_front();
        }
    }

    pub(crate) fn since(&self, cursor: u64) -> impl DoubleEndedIterator<Item = &SuKienMayChu> {
        self.events
            .iter()
            .filter(move |(sequence, _)| *sequence > cursor)
            .map(|(_, event)| event)
    }
}
