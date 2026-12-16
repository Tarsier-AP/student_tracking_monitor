#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    EmptyNoteMessage,
    NoteMessageTooLong { max: usize },
    NoteNotFound,
}
