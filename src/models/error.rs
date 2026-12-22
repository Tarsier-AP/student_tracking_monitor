use crate::i18n::{tr, trf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    EmptyNoteMessage,
    NoteMessageTooLong { max: usize },
    NoteNotFound,
    IdExhausted,
}

impl DomainError {
    pub(crate) fn message(self) -> String {
        match self {
            Self::EmptyNoteMessage => tr("Заметка не может быть пустой").to_owned(),
            Self::NoteMessageTooLong { max } => {
                trf("Сообщение длиннее {0} символов", &[&max.to_string()])
            }
            Self::NoteNotFound => tr("Заметка не найдена").to_owned(),
            Self::IdExhausted => tr("Свободные идентификаторы закончились").to_owned(),
        }
    }
}
