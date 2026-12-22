use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::UserId;
use super::error::DomainError;
use crate::i18n::{tr, trf};

id_type!(MessageId);

pub const MAX_MESSAGE_LEN: usize = 2_000;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Note {
    pub id: MessageId,
    pub sent_by: UserId,
    pub sent_to: UserId,
    pub message: String,
    pub created_at: Timestamp,
    pub edited_at: Option<Timestamp>,
}

impl Note {
    pub fn new(
        id: MessageId,
        sent_by: UserId,
        sent_to: UserId,
        message: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        validate_message(&message)?;

        Ok(Self {
            id,
            sent_by,
            sent_to,
            message,
            created_at,
            edited_at: None,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_message(&self.message).map_err(DomainError::message)?;
        Ok(())
    }

    pub fn edit(&mut self, message: String, edited_at: Timestamp) -> Result<(), DomainError> {
        validate_message(&message)?;

        self.message = message;
        self.edited_at = Some(edited_at);
        Ok(())
    }
}

fn validate_message(message: &str) -> Result<(), DomainError> {
    if message.trim().is_empty() {
        return Err(DomainError::EmptyNoteMessage);
    }

    if message.chars().count() > MAX_MESSAGE_LEN {
        return Err(DomainError::NoteMessageTooLong {
            max: MAX_MESSAGE_LEN,
        });
    }

    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NoteBook {
    notes: Vec<Note>,
    #[serde(skip)]
    next_note_id: u64,
}

impl NoteBook {
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn get(&self, id: MessageId) -> Option<&Note> {
        self.index(id).map(|index| &self.notes[index])
    }

    pub fn add(
        &mut self,
        sent_by: UserId,
        sent_to: UserId,
        message: String,
        created_at: Timestamp,
    ) -> Result<MessageId, DomainError> {
        let next_id = self
            .next_note_id
            .max(self.notes.last().map_or(0, |note| note.id.0))
            .checked_add(1)
            .ok_or(DomainError::IdExhausted)?;
        let id = MessageId(next_id);
        let note = Note::new(id, sent_by, sent_to, message, created_at)?;

        self.next_note_id = next_id;
        self.notes.push(note);

        Ok(id)
    }

    pub fn edit(
        &mut self,
        id: MessageId,
        message: String,
        edited_at: Timestamp,
    ) -> Result<(), DomainError> {
        let index = self.index(id).ok_or(DomainError::NoteNotFound)?;
        self.notes[index].edit(message, edited_at)
    }

    pub fn recent_for(&self, recipient: UserId, limit: usize) -> Vec<&Note> {
        self.notes
            .iter()
            .rev()
            .filter(|note| note.sent_to == recipient)
            .take(limit)
            .collect()
    }

    pub fn normalize_counter(&mut self) {
        self.next_note_id = self
            .next_note_id
            .max(self.notes.last().map_or(0, |note| note.id.0));
    }

    pub fn validate(&self, user_exists: impl Fn(UserId) -> bool) -> Result<(), String> {
        for pair in self.notes.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(tr("Заметки с одинаковым или неправильным id").to_owned());
            }
        }

        for note in &self.notes {
            if !user_exists(note.sent_by) {
                return Err(trf("У заметки {0} нет автора", &[&note.id.0.to_string()]));
            }

            if !user_exists(note.sent_to) {
                #[rustfmt::skip]
                return Err(trf("У заметки {0} нет получателя", &[
                    &note.id.0.to_string(),
                ]));
            }

            if note
                .edited_at
                .is_some_and(|edited_at| edited_at < note.created_at)
            {
                #[rustfmt::skip]
                return Err(trf("У заметки {0} время изменения раньше создания", &[
                    &note.id.0.to_string(),
                ]));
            }

            note.validate()?;
        }

        Ok(())
    }

    fn index(&self, id: MessageId) -> Option<usize> {
        self.notes
            .binary_search_by_key(&id.0, |note| note.id.0)
            .ok()
    }

    #[cfg(test)]
    pub fn next_id(&self) -> u64 {
        self.next_note_id
    }

    #[cfg(test)]
    pub fn push(&mut self, note: Note) {
        self.notes.push(note);
    }

    #[cfg(test)]
    pub fn pop(&mut self) -> Option<Note> {
        self.notes.pop()
    }

    #[cfg(test)]
    pub fn clear(&mut self) {
        self.notes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn created_at() -> Timestamp {
        "2026-11-24T10:00:00Z".parse().unwrap()
    }

    fn edited_at() -> Timestamp {
        "2026-11-24T11:00:00Z".parse().unwrap()
    }

    fn create_note() -> Note {
        Note::new(
            MessageId::new(1),
            UserId::new(2),
            UserId::new(3),
            String::from("Не забудьте выполнить задание"),
            created_at(),
        )
        .unwrap()
    }

    #[test]
    fn message_id_new_stores_value() {
        let id = MessageId::new(42);
        assert_eq!(id.0, 42);
    }

    #[test]
    fn note_new_creates_valid_note() {
        let note = create_note();

        assert_eq!(note.id, MessageId::new(1));
        assert_eq!(note.sent_by, UserId::new(2));
        assert_eq!(note.sent_to, UserId::new(3));
        assert_eq!(note.message, "Не забудьте выполнить задание");
        assert_eq!(note.created_at, created_at());
    }

    #[test]
    fn note_new_sets_edited_at_to_none() {
        let note = create_note();
        assert_eq!(note.edited_at, None);
    }

    #[test]
    fn note_new_rejects_empty_message() {
        let result = Note::new(
            MessageId::new(1),
            UserId::new(2),
            UserId::new(3),
            String::new(),
            created_at(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn note_new_rejects_whitespace_message() {
        let result = Note::new(
            MessageId::new(1),
            UserId::new(2),
            UserId::new(3),
            String::from("   \n\t  "),
            created_at(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn note_new_accepts_message_with_surrounding_whitespace() {
        let note = Note::new(
            MessageId::new(1),
            UserId::new(2),
            UserId::new(3),
            String::from("  Привет!  "),
            created_at(),
        )
        .unwrap();

        assert_eq!(note.message, "  Привет!  ");
    }

    #[test]
    fn note_edit_changes_message() {
        let mut note = create_note();

        note.edit(String::from("Новое сообщение"), edited_at())
            .unwrap();

        assert_eq!(note.message, "Новое сообщение");
    }

    #[test]
    fn note_edit_updates_edited_at() {
        let mut note = create_note();

        note.edit(String::from("Новое сообщение"), edited_at())
            .unwrap();

        assert_eq!(note.edited_at, Some(edited_at()));
    }

    #[test]
    fn note_edit_preserves_created_at() {
        let mut note = create_note();

        note.edit(String::from("Новое сообщение"), edited_at())
            .unwrap();

        assert_eq!(note.created_at, created_at());
    }

    #[test]
    fn note_edit_preserves_ids() {
        let mut note = create_note();

        note.edit(String::from("Новое сообщение"), edited_at())
            .unwrap();

        assert_eq!(note.id, MessageId::new(1));
        assert_eq!(note.sent_by, UserId::new(2));
        assert_eq!(note.sent_to, UserId::new(3));
    }

    #[test]
    fn note_edit_rejects_empty_message() {
        let mut note = create_note();

        let result = note.edit(String::new(), edited_at());

        assert!(result.is_err());
    }

    #[test]
    fn note_edit_rejects_whitespace_message() {
        let mut note = create_note();

        let result = note.edit(String::from("   \n\t"), edited_at());

        assert!(result.is_err());
    }

    #[test]
    fn note_edit_error_preserves_original_message() {
        let mut note = create_note();
        let original = note.message.clone();

        let _ = note.edit(String::new(), edited_at());

        assert_eq!(note.message, original);
    }

    #[test]
    fn note_edit_error_preserves_edited_at() {
        let mut note = create_note();

        note.edit(String::from("Первое изменение"), edited_at())
            .unwrap();

        let original_edited_at = note.edited_at;

        let _ = note.edit(String::new(), created_at());

        assert_eq!(note.edited_at, original_edited_at);
    }

    #[test]
    fn note_can_be_edited_multiple_times() {
        let mut note = create_note();

        note.edit(String::from("Первое изменение"), edited_at())
            .unwrap();

        let second_edit = "2026-11-24T12:00:00Z".parse().unwrap();

        note.edit(String::from("Второе изменение"), second_edit)
            .unwrap();

        assert_eq!(note.message, "Второе изменение");
        assert_eq!(note.edited_at, Some(second_edit));
    }

    #[test]
    fn note_new_rejects_too_long_message() {
        let result = Note::new(
            MessageId::new(1),
            UserId::new(2),
            UserId::new(3),
            "x".repeat(MAX_MESSAGE_LEN + 1),
            created_at(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn note_edit_rejects_too_long_message() {
        let mut note = create_note();
        let original = note.message.clone();

        assert!(
            note.edit("x".repeat(MAX_MESSAGE_LEN + 1), edited_at())
                .is_err()
        );

        assert_eq!(note.message, original);
    }

    #[test]
    fn note_book_add_assigns_increasing_ids() {
        let mut book = NoteBook::default();

        let first = book
            .add(
                UserId::new(2),
                UserId::new(3),
                String::from("Первая"),
                created_at(),
            )
            .unwrap();
        let second = book
            .add(
                UserId::new(2),
                UserId::new(3),
                String::from("Вторая"),
                created_at(),
            )
            .unwrap();

        assert_eq!(first, MessageId::new(1));
        assert_eq!(second, MessageId::new(2));
        assert_eq!(book.get(first).unwrap().message, "Первая");
        assert!(book.get(MessageId::new(99)).is_none());
    }

    #[test]
    fn note_book_recent_for_filters_and_caps() {
        let mut book = NoteBook::default();

        for id in 1..=5 {
            let to = if id % 2 == 0 { 3 } else { 4 };
            book.add(
                UserId::new(2),
                UserId::new(to),
                format!("Заметка {id}"),
                created_at(),
            )
            .unwrap();
        }

        let recent = book.recent_for(UserId::new(3), 2);

        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].message, "Заметка 4");
        assert_eq!(recent[1].message, "Заметка 2");
        assert!(book.recent_for(UserId::new(9), 10).is_empty());
    }

    #[test]
    fn note_book_serializes_as_plain_note_array() {
        let mut book = NoteBook::default();
        book.add(
            UserId::new(2),
            UserId::new(3),
            String::from("Привет"),
            created_at(),
        )
        .unwrap();

        let json = serde_json::to_value(&book).unwrap();

        assert!(json.is_array());
        assert_eq!(json[0]["message"], "Привет");
    }

    #[test]
    fn note_book_add_uses_counter_when_it_is_ahead() {
        let mut book = NoteBook {
            next_note_id: 5,
            ..NoteBook::default()
        };

        let id = book
            .add(
                UserId::new(2),
                UserId::new(3),
                String::from("Первая"),
                created_at(),
            )
            .unwrap();

        assert_eq!(id, MessageId::new(6));
        assert_eq!(book.next_note_id, 6);
    }

    #[test]
    fn note_book_add_uses_last_note_when_it_is_ahead() {
        let mut book = NoteBook::default();
        book.push(
            Note::new(
                MessageId::new(10),
                UserId::new(2),
                UserId::new(3),
                String::from("Десятая"),
                created_at(),
            )
            .unwrap(),
        );

        let id = book
            .add(
                UserId::new(2),
                UserId::new(3),
                String::from("Одиннадцатая"),
                created_at(),
            )
            .unwrap();

        assert_eq!(id, MessageId::new(11));
        assert_eq!(book.next_note_id, 11);
    }

    #[test]
    fn note_book_add_fails_at_u64_max_without_mutation() {
        let mut book = NoteBook {
            next_note_id: u64::MAX,
            ..NoteBook::default()
        };

        let result = book.add(
            UserId::new(2),
            UserId::new(3),
            String::from("Текст"),
            created_at(),
        );

        assert_eq!(result, Err(DomainError::IdExhausted));
        assert_eq!(book.next_note_id, u64::MAX);
        assert!(book.notes.is_empty());
    }

    #[test]
    fn note_book_add_fails_when_last_note_id_is_u64_max() {
        let mut book = NoteBook::default();
        book.push(
            Note::new(
                MessageId::new(u64::MAX),
                UserId::new(2),
                UserId::new(3),
                String::from("Последняя"),
                created_at(),
            )
            .unwrap(),
        );

        let result = book.add(
            UserId::new(2),
            UserId::new(3),
            String::from("Текст"),
            created_at(),
        );

        assert_eq!(result, Err(DomainError::IdExhausted));
        assert_eq!(book.next_note_id, 0);
        assert_eq!(book.notes.len(), 1);
    }
}
