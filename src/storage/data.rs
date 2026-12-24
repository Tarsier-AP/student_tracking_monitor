use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use jiff::Timestamp;

use crate::logic::assignment;
use crate::models::error::DomainError;
use crate::models::note::MessageId;
use crate::models::{
    Computer, ComputerAvailability, ComputerDetails, ComputerId, Note, NoteBook, PresenceStatus,
    Role, Student, StudentDetails, StudentId, UserId, WaitingQueue,
};

use super::lab::Lab;
use super::roster::Roster;
use crate::i18n::{tr, trf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    #[serde(default = "default_schema_version")]
    pub(super) schema_version: u32,
    #[serde(flatten)]
    pub(super) roster: Roster,
    #[serde(flatten)]
    pub(super) lab: Lab,
    pub(super) current_user: Option<UserId>,
    #[serde(rename = "notes")]
    pub(super) notebook: NoteBook,
    pub(super) queue: WaitingQueue,
}

fn default_schema_version() -> u32 {
    1
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: 1,
            roster: Roster::default(),
            lab: Lab::default(),
            current_user: None,
            notebook: NoteBook::default(),
            queue: WaitingQueue::default(),
        }
    }
}

impl AppData {
    // MARK: Loading

    pub fn finish_load(mut self) -> Result<Self, String> {
        self.notebook.normalize_counter();

        if let Some(index) = self.current_user.and_then(|id| self.roster.user_index(id))
            && !self.roster.users[index].role.can_author_notes()
        {
            self.current_user = None;
        }

        self.validate()?;
        Ok(self)
    }

    // MARK: Layout

    pub fn normalize_layout(&mut self) -> Result<bool, String> {
        self.lab.normalize_layout()
    }

    pub fn move_computer(
        &mut self,
        id: ComputerId,
        grid_x: u64,
        grid_y: u64,
    ) -> Result<(), String> {
        self.lab.move_position(id, grid_x, grid_y)
    }

    // MARK: Validation

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version > 1 {
            #[rustfmt::skip]
                return Err(trf("Файл создан в более новой версии приложения (schema_version {0}). Обновите приложение.", &[
                &self.schema_version.to_string(),
            ]));
        }

        self.roster.validate()?;
        self.notebook
            .validate(|id| self.roster.user_index(id).is_some())?;

        self.lab.validate()?;

        if let Some(user_id) = self.current_user {
            let Some(index) = self.roster.user_index(user_id) else {
                #[rustfmt::skip]
                return Err(trf("Текущий пользователь {0} не найден", &[
                    &user_id.0.to_string(),
                ]));
            };

            if self.roster.users[index].is_archived {
                #[rustfmt::skip]
                return Err(trf("Текущий пользователь {0} в архиве", &[
                    &user_id.0.to_string(),
                ]));
            }

            if !self.roster.users[index].role.can_author_notes() {
                return Err(tr("Нужен ментор или администратор как автор заметок").into());
            }
        }

        let mut assigned = HashSet::new();

        let students: HashMap<StudentId, &Student> = self
            .roster
            .students
            .iter()
            .map(|student| (student.id, student))
            .collect();

        for computer in &self.lab.computers {
            for student_id in computer.students() {
                if !assigned.insert(*student_id) {
                    #[rustfmt::skip]
                    return Err(trf("Студент {0} назначен дважды", &[
                        &student_id.0.to_string(),
                    ]));
                }

                match students.get(student_id) {
                    Some(student) if student.is_archived() => {
                        #[rustfmt::skip]
                        return Err(trf("Студент {0} в архиве, но сидит за компьютером", &[
                            &student_id.0.to_string(),
                        ]));
                    }
                    Some(student) if student.presence_status() == PresenceStatus::AtComputer => {}
                    Some(_) => {
                        #[rustfmt::skip]
                        return Err(trf("Студент {0} на компьютере, но не в статусе AtComputer", &[
                            &student_id.0.to_string(),
                        ]));
                    }
                    None => {
                        #[rustfmt::skip]
                        return Err(trf("Компьютер {0} ссылается на несуществующего студента", &[
                            &computer.id.0.to_string(),
                        ]));
                    }
                }
            }
        }

        for student in &self.roster.students {
            if student.presence_status() == PresenceStatus::AtComputer
                && !assigned.contains(&student.id)
            {
                #[rustfmt::skip]
                 return Err(trf("Студент {0} в статусе AtComputer, но ни на одном компьютере", &[
                     &student.id.0.to_string(),
                 ]));
            }
        }

        let mut queued = HashSet::new();

        for student_id in &self.queue {
            if !queued.insert(*student_id) {
                #[rustfmt::skip]
                 return Err(trf("Студент {0} стоит в очереди дважды", &[
                     &student_id.0.to_string(),
                 ]));
            }

            match students.get(student_id) {
                Some(student)
                    if student.presence_status() == PresenceStatus::Waiting
                        && !student.is_archived() => {}
                Some(_) => {
                    #[rustfmt::skip]
                     return Err(trf("Студент {0} в очереди с неверным статусом", &[
                         &student_id.0.to_string(),
                     ]));
                }
                None => {
                    #[rustfmt::skip]
                     return Err(trf("В очереди несуществующий студент {0}", &[
                         &student_id.0.to_string(),
                     ]));
                }
            }
        }

        for student in &self.roster.students {
            if student.presence_status() == PresenceStatus::Waiting && !queued.contains(&student.id)
            {
                #[rustfmt::skip]
                 return Err(trf("Студент {0} в статусе Waiting, но не в очереди", &[
                     &student.id.0.to_string(),
                 ]));
            }
        }

        Ok(())
    }

    // MARK: Lookup

    pub fn student_mut(&mut self, id: StudentId) -> Option<&mut Student> {
        self.roster.student_mut(id)
    }

    pub fn student(&self, id: StudentId) -> Option<&Student> {
        self.roster.student(id)
    }

    pub fn computer(&self, id: ComputerId) -> Option<&Computer> {
        self.lab.computer(id)
    }

    pub fn roster(&self) -> &Roster {
        &self.roster
    }

    pub fn lab(&self) -> &Lab {
        &self.lab
    }

    pub fn queue(&self) -> &WaitingQueue {
        &self.queue
    }

    pub fn is_queued(&self, id: StudentId) -> bool {
        self.student(id)
            .is_some_and(|student| student.presence_status() == PresenceStatus::Waiting)
    }

    // MARK: Capabilities

    pub fn can_enqueue(&self, id: StudentId) -> bool {
        self.student(id).is_some_and(|student| {
            !student.is_archived() && student.presence_status() == PresenceStatus::Absent
        })
    }

    pub fn can_unassign(&self, id: StudentId) -> bool {
        self.student(id)
            .is_some_and(|student| student.presence_status() == PresenceStatus::AtComputer)
    }

    pub fn can_dequeue(&self, id: StudentId) -> bool {
        self.is_queued(id)
    }

    pub fn student_names(&self) -> HashMap<StudentId, &str> {
        self.roster.student_names()
    }

    // MARK: Scenarios

    pub fn assign(
        &mut self,
        student_id: StudentId,
        computer_id: ComputerId,
        now: Timestamp,
    ) -> Result<(), String> {
        let student = self
            .roster
            .student_index(student_id)
            .ok_or(tr("Студент не найден"))?;
        let computer = self
            .lab
            .computer_index(computer_id)
            .ok_or(tr("Компьютер не найден"))?;

        assignment::assign_student(
            &mut self.roster.students[student],
            &mut self.lab.computers[computer],
            &mut self.queue,
        )?;

        self.roster.students[student].set_last_visit(now);
        Ok(())
    }

    pub fn unassign(&mut self, student_id: StudentId, now: Timestamp) -> Result<(), String> {
        let student = self
            .roster
            .student_index(student_id)
            .ok_or(tr("Студент не найден"))?;
        let computer = self
            .lab
            .computers
            .iter()
            .position(|computer| computer.students().contains(&student_id))
            .ok_or(tr("Студент не за компьютером"))?;

        self.unassign_indices(student, computer, now)
    }

    pub fn unassign_from(
        &mut self,
        computer_id: ComputerId,
        student_id: StudentId,
        now: Timestamp,
    ) -> Result<(), String> {
        let computer = self
            .lab
            .computer_index(computer_id)
            .ok_or(tr("Компьютер не найден"))?;
        let student = self
            .roster
            .student_index(student_id)
            .ok_or(tr("Студент не найден"))?;

        if !self.lab.computers[computer]
            .students()
            .contains(&student_id)
        {
            return Err(tr("Студент не за этим компьютером").into());
        }

        self.unassign_indices(student, computer, now)
    }

    fn unassign_indices(
        &mut self,
        student: usize,
        computer: usize,
        now: Timestamp,
    ) -> Result<(), String> {
        assignment::unassign_student(
            &mut self.roster.students[student],
            &mut self.lab.computers[computer],
            &mut self.queue,
        )?;

        self.roster.students[student].set_last_exit(now);
        Ok(())
    }

    pub fn enqueue(&mut self, student_id: StudentId) -> Result<(), String> {
        let index = self
            .roster
            .student_index(student_id)
            .ok_or(tr("Студент не найден"))?;
        let student = &self.roster.students[index];

        if student.is_archived() {
            return Err(tr("Студент в архиве").into());
        }

        if student.presence_status() == PresenceStatus::AtComputer {
            return Err(tr("Студент за компьютером").into());
        }

        self.queue.push_back(student_id)?;
        self.roster.students[index].join_queue();

        Ok(())
    }

    pub fn dequeue(&mut self, student_id: StudentId) -> Result<(), String> {
        if !self.queue.remove(student_id) {
            return Err(tr("Студента нет в очереди").into());
        }

        if let Some(student) = self.student_mut(student_id) {
            student.leave();
        }

        Ok(())
    }

    pub fn seat_next_from_queue(&mut self, now: Timestamp) -> Result<(), String> {
        let student_id = *self.queue.iter().next().ok_or(tr("Очередь пуста"))?;

        let computer_id = {
            let student = self
                .roster
                .student(student_id)
                .ok_or(tr("Студент не найден"))?;

            self.lab
                .computers()
                .iter()
                .find(|computer| computer.can_seat(student).is_ok())
                .map(|computer| computer.id)
                .ok_or(tr("Нет свободных компьютеров"))?
        };

        self.assign(student_id, computer_id, now)
    }

    // MARK: Creation

    pub fn add_student(&mut self, full_name: String, group: String) -> Result<StudentId, String> {
        self.roster.add_student(full_name, group)
    }

    pub fn add_user(&mut self, full_name: String, role: Role) -> Result<UserId, String> {
        self.roster.add_user(full_name, role)
    }

    pub fn add_computer(
        &mut self,
        name: String,
        room: String,
        seats: usize,
    ) -> Result<ComputerId, String> {
        self.lab.add_computer(name, room, seats)
    }

    // MARK: Changes

    pub fn toggle_computer(&mut self, id: ComputerId, now: Timestamp) -> Result<(), String> {
        let released = self.lab.toggle_computer(id)?;
        self.release_to_queue(released, now)
    }

    pub fn set_computer_availability(
        &mut self,
        id: ComputerId,
        availability: ComputerAvailability,
        now: Timestamp,
    ) -> Result<(), String> {
        let released = self.lab.set_computer_availability(id, availability)?;
        self.release_to_queue(released, now)
    }

    fn release_to_queue(&mut self, released: Vec<StudentId>, now: Timestamp) -> Result<(), String> {
        for student_id in &released {
            let student = self
                .roster
                .student_mut(*student_id)
                .ok_or(tr("Студент не найден"))?;

            if student.presence_status() == PresenceStatus::Waiting {
                return Err(tr("Студент уже в очереди").into());
            }

            if student.presence_status() != PresenceStatus::AtComputer {
                return Err(tr("Неверный статус студента").into());
            }

            student.join_queue();
            student.set_last_exit(now);
        }

        self.queue.push_front_all(released);

        Ok(())
    }

    pub fn update_computer(
        &mut self,
        id: ComputerId,
        name: String,
        room: String,
        seats: usize,
        details: ComputerDetails,
    ) -> Result<(), String> {
        self.lab.update_computer(id, name, room, seats, details)
    }

    pub fn update_student(
        &mut self,
        id: StudentId,
        full_name: String,
        group: String,
        details: Option<StudentDetails>,
    ) -> Result<(), String> {
        self.roster.update_student(id, full_name, group, details)
    }

    // MARK: Notes

    pub fn set_current_user(&mut self, id: UserId) -> Result<(), String> {
        let index = self
            .roster
            .user_index(id)
            .ok_or(tr("Пользователь не найден"))?;

        if self.roster.users[index].is_archived {
            return Err(tr("Пользователь в архиве").into());
        }

        if !self.roster.users[index].role.can_author_notes() {
            return Err(tr("Нужен ментор или администратор как автор заметок").into());
        }

        self.current_user = Some(id);
        Ok(())
    }

    pub fn current_user(&self) -> Option<UserId> {
        self.current_user
    }

    pub fn add_note(
        &mut self,
        sent_to: UserId,
        message: String,
        created_at: Timestamp,
    ) -> Result<MessageId, String> {
        let sent_by = self
            .current_user
            .ok_or(tr("Текущий пользователь не выбран"))?;

        let author_index = self
            .roster
            .user_index(sent_by)
            .ok_or(tr("Автор не найден"))?;

        if self.roster.users[author_index].is_archived {
            return Err(tr("Автор в архиве").into());
        }

        if !self.roster.users[author_index].role.can_author_notes() {
            return Err(tr("Нужен ментор или администратор как автор заметок").into());
        }

        let recipient_index = self
            .roster
            .user_index(sent_to)
            .ok_or(tr("Получатель не найден"))?;

        if self.roster.users[recipient_index].is_archived {
            return Err(tr("Получатель в архиве").into());
        }

        self.notebook
            .add(sent_by, sent_to, message, created_at)
            .map_err(DomainError::message)
    }

    pub fn edit_note(
        &mut self,
        id: MessageId,
        message: String,
        edited_at: Timestamp,
    ) -> Result<(), String> {
        let current_user = self
            .current_user
            .ok_or(tr("Текущий пользователь не выбран"))?;
        let note = self.notebook.get(id).ok_or(tr("Заметка не найдена"))?;

        if note.sent_by != current_user {
            return Err(tr("Редактировать заметку может только автор").into());
        }

        self.notebook
            .edit(id, message, edited_at)
            .map_err(DomainError::message)
    }

    pub fn can_edit_note(&self, note: &Note) -> bool {
        self.current_user == Some(note.sent_by)
    }

    pub fn recent_notes(&self, recipient: UserId, limit: usize) -> Vec<&Note> {
        self.notebook.recent_for(recipient, limit)
    }

    // MARK: Archive

    pub fn archive_user(&mut self, id: UserId) -> Result<(), String> {
        self.roster.archive_user(id)?;

        if self.current_user == Some(id) {
            self.current_user = None;
        }

        Ok(())
    }

    pub fn restore_user(&mut self, id: UserId) -> Result<(), String> {
        self.roster.restore_user(id)
    }

    pub fn archive_student(&mut self, id: StudentId) -> Result<(), String> {
        self.roster.archive_student(id)
    }

    pub fn restore_student(&mut self, id: StudentId) -> Result<(), String> {
        self.roster.restore_student(id)
    }

    pub fn archive_computer(&mut self, id: ComputerId) -> Result<(), String> {
        self.lab.archive_computer(id)
    }

    pub fn restore_computer(&mut self, id: ComputerId) -> Result<(), String> {
        self.lab.restore_computer(id)
    }

    // MARK: Deletion

    pub fn delete_student(&mut self, id: StudentId) -> Result<(), String> {
        let user_id = self.roster.remove_student(id)?;

        self.queue.retain(|queued| *queued != id);

        let referenced_by_notes = self
            .notebook
            .notes()
            .iter()
            .any(|note| note.sent_by == user_id || note.sent_to == user_id);

        if !referenced_by_notes && !self.roster.has_students_of(user_id) {
            self.roster.remove_user(user_id);
        }

        Ok(())
    }

    pub fn delete_computer(&mut self, id: ComputerId) -> Result<(), String> {
        self.lab.delete_computer(id)
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::note::{MAX_MESSAGE_LEN, MessageId};
    use crate::models::student::{Task, TaskStatus};
    use crate::models::{
        ComputerAvailability, ComputerPosition, MAX_GRID_DIMENSION, MAX_TEXT_LEN, Note,
        PresenceStatus, Role, StudentId, User, UserId,
    };
    use serde_json::json;
    use std::collections::HashSet;

    fn later() -> Timestamp {
        "2026-11-24T11:00:00Z".parse().unwrap()
    }

    fn now() -> Timestamp {
        "2026-11-24T12:00:00Z".parse().unwrap()
    }

    fn sample_data() -> AppData {
        let mut data = AppData::default();

        let mut user = User::new(UserId::new(1), "Иван Иванов".into(), Role::Mentor).unwrap();

        user.set_email("ivan@example.com".into()).unwrap();

        let mut student = Student::new(
            StudentId::new(10),
            UserId::new(1),
            "ИС-21".into(),
            vec![String::from("https://github.com/example/project")],
        )
        .unwrap();

        student
            .set_task(Task {
                title: "Реализовать авторизацию".into(),
                redmine_url: Some(String::from("https://redmine.example.com/issues/123")),
                status: TaskStatus::InProgress,
                deadline: Some(jiff::civil::date(2026, 12, 31)),
            })
            .unwrap();

        let mut computer = Computer::new(
            ComputerId::new(5),
            "PC-05".into(),
            "Аудитория 101".into(),
            2,
        )
        .unwrap();

        computer.seat(&mut student).unwrap();

        let timestamp = "2026-11-24T10:00:00Z".parse().unwrap();

        let note = Note::new(
            MessageId::new(1),
            UserId::new(1),
            UserId::new(1),
            "Проверить задание".into(),
            timestamp,
        )
        .unwrap();

        data.roster.users.push(user);
        data.roster.students.push(student);
        data.lab.computers.push(computer);
        data.notebook.push(note);

        data.lab
            .room_layout
            .add_position(ComputerPosition::new(ComputerId::new(5), 3, 4))
            .unwrap();

        data
    }

    fn finish_load_fixture(mutate: impl FnOnce(&mut serde_json::Value)) -> Result<AppData, String> {
        let mut value = serde_json::to_value(sample_data()).unwrap();
        mutate(&mut value);
        let data: AppData = serde_json::from_value(value).map_err(|error| error.to_string())?;
        data.finish_load()
    }

    fn assert_finish_load_rejects(label: &str, mutate: impl FnOnce(&mut serde_json::Value)) {
        let result = finish_load_fixture(mutate);
        let Some(error) = result.err() else {
            panic!("{label} should be rejected");
        };

        assert!(!error.is_empty(), "{label} must return an error message");
    }

    fn assert_finish_load_accepts(label: &str, mutate: impl FnOnce(&mut serde_json::Value)) {
        if let Err(error) = finish_load_fixture(mutate) {
            panic!("{label} should be accepted: {error}");
        }
    }

    #[test]
    fn new_app_data_is_empty() {
        let data = AppData::default();

        assert!(data.roster.users.is_empty());
        assert!(data.roster.students.is_empty());
        assert!(data.lab.computers.is_empty());
        assert!(data.notebook.is_empty());
        assert!(data.queue.is_empty());
        assert!(data.lab.room_layout.positions.is_empty());
    }

    #[test]
    fn app_data_can_be_serialized_and_deserialized() {
        let data = AppData::default();

        let json = serde_json::to_string(&data).unwrap();

        let loaded: AppData = serde_json::from_str(&json).unwrap();

        assert!(loaded.queue.is_empty());
    }

    #[test]
    fn app_data_fills_missing_fields_on_load() {
        let loaded: AppData = serde_json::from_str("{\"users\": []}").unwrap();

        assert_eq!(loaded.roster.next_user_id, 0);
        assert!(loaded.lab.computers.is_empty());
    }

    #[test]
    fn app_data_preserves_queue_order() {
        let mut data = AppData::default();

        data.queue.push_back(StudentId(10)).unwrap();
        data.queue.push_back(StudentId(20)).unwrap();
        data.queue.push_back(StudentId(30)).unwrap();

        let json = serde_json::to_string(&data).unwrap();

        let loaded: AppData = serde_json::from_str(&json).unwrap();

        assert_eq!(
            loaded.queue.iter().copied().collect::<Vec<_>>(),
            [StudentId(10), StudentId(20), StudentId(30)]
        );
    }

    #[test]
    fn app_data_preserves_all_data_after_roundtrip() {
        let data = sample_data();

        let original = serde_json::to_value(&data).unwrap();
        let json = serde_json::to_string(&data).unwrap();
        let loaded: AppData = serde_json::from_str(&json).unwrap();

        assert_eq!(serde_json::to_value(loaded).unwrap(), original);
    }

    #[test]
    fn valid_data_passes_validation() {
        assert!(sample_data().validate().is_ok());
    }

    #[test]
    fn assign_seats_student_from_queue() {
        let mut data = sample_data();
        let student = StudentId::new(10);

        data.unassign(student, now()).unwrap();
        data.assign(student, ComputerId::new(5), now()).unwrap();

        assert_eq!(data.lab.computers[0].students(), &HashSet::from([student]));
        assert!(data.queue.is_empty());
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::AtComputer
        );
    }

    #[test]
    fn assign_twice_fails_and_keeps_the_seat() {
        let mut data = sample_data();

        assert!(
            data.assign(StudentId::new(10), ComputerId::new(5), now())
                .is_err()
        );
        assert_eq!(
            data.lab.computers[0].students(),
            &HashSet::from([StudentId::new(10)])
        );
    }

    #[test]
    fn unassign_from_rejects_wrong_computer_and_changes_nothing() {
        let mut data = sample_data();
        data.lab
            .computers
            .push(Computer::new(ComputerId::new(6), "PC-06".into(), "101".into(), 2).unwrap());

        assert_eq!(
            data.unassign_from(ComputerId::new(6), StudentId::new(10), now()),
            Err("Студент не за этим компьютером".into())
        );

        assert_eq!(
            data.lab.computers[0].students(),
            &HashSet::from([StudentId::new(10)])
        );
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::AtComputer
        );
        assert!(data.queue.is_empty());
    }

    #[test]
    fn unassign_from_matches_unassign() {
        let mut via_student = sample_data();
        let mut via_computer = sample_data();

        via_student.unassign(StudentId::new(10), now()).unwrap();
        via_computer
            .unassign_from(ComputerId::new(5), StudentId::new(10), now())
            .unwrap();

        assert_eq!(
            via_computer.lab.computers[0].students(),
            via_student.lab.computers[0].students()
        );
        assert_eq!(
            via_computer.roster.students[0].presence_status(),
            via_student.roster.students[0].presence_status()
        );
        assert_eq!(via_computer.queue, via_student.queue);
    }

    #[test]
    fn dequeue_clears_waiting_status() {
        let mut data = sample_data();
        let student = StudentId::new(10);

        data.unassign(student, now()).unwrap();
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::Waiting
        );

        data.dequeue(student).unwrap();
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::Absent
        );
        assert!(data.queue.is_empty());
    }

    #[test]
    fn validation_rejects_zero_capacity() {
        let mut value = serde_json::to_value(sample_data()).unwrap();
        value["computers"][0]["max_student"] = 0.into();
        let data: AppData = serde_json::from_value(value).unwrap();

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_layout_coordinates_past_bound() {
        let mut data = sample_data();
        data.lab.room_layout.positions[0].grid_x = MAX_GRID_DIMENSION;

        let error = data.validate().unwrap_err();

        assert!(error.contains(&MAX_GRID_DIMENSION.to_string()));
    }

    #[test]
    fn finish_load_rejects_u64_max_layout_coordinate() {
        let mut data = sample_data();
        data.lab.room_layout.positions[0].grid_y = u64::MAX;

        let error = data.finish_load().unwrap_err();

        assert!(error.contains(&MAX_GRID_DIMENSION.to_string()));
    }

    #[test]
    fn validation_rejects_student_assigned_twice() {
        let mut data = sample_data();
        let mut second =
            Computer::new(ComputerId::new(6), "PC-06".into(), "101".into(), 2).unwrap();
        let mut duplicate = Student::new(
            StudentId::new(10),
            UserId::new(1),
            "ИС-21".into(),
            Vec::new(),
        )
        .unwrap();
        second.seat(&mut duplicate).unwrap();
        data.lab.computers.push(second);

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_missing_user() {
        let mut data = sample_data();
        data.roster.users.clear();

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_overlapping_layout() {
        let mut data = sample_data();
        let second = Computer::new(ComputerId::new(6), "PC-06".into(), "101".into(), 2).unwrap();
        data.lab.computers.push(second);
        data.lab
            .room_layout
            .positions
            .push(ComputerPosition::new(ComputerId::new(6), 3, 4));

        assert!(data.validate().is_err());
    }

    #[test]
    fn ids_are_unique_and_increasing() {
        let mut data = AppData::default();

        assert_eq!(data.roster.new_student_id().unwrap(), StudentId(1));
        assert_eq!(data.roster.new_student_id().unwrap(), StudentId(2));
        assert_eq!(data.roster.new_user_id().unwrap(), UserId(1));
        assert_eq!(data.lab.new_computer_id().unwrap(), ComputerId(1));
    }

    #[test]
    fn normalize_layout_adds_positions_for_all_computers() {
        let mut data = AppData::default();

        for id in 1..=2 {
            data.lab.computers.push(
                Computer::new(
                    ComputerId::new(id),
                    format!("PC-{id}"),
                    String::from("101"),
                    2,
                )
                .unwrap(),
            );
        }

        assert!(data.normalize_layout().unwrap());

        assert_eq!(data.lab.room_layout.positions.len(), 2);

        let first = data
            .lab
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(1))
            .unwrap();
        let second = data
            .lab
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(2))
            .unwrap();

        assert_eq!((first.grid_x, first.grid_y), (0, 0));
        assert_eq!((second.grid_x, second.grid_y), (1, 0));
    }

    #[test]
    fn normalize_layout_returns_false_when_everything_is_placed() {
        let mut data = sample_data();
        let before = data.lab.room_layout.positions.clone();

        assert!(!data.normalize_layout().unwrap());

        assert_eq!(data.lab.room_layout.positions, before);
    }

    #[test]
    fn normalize_layout_keeps_existing_positions() {
        let mut data = AppData::default();

        data.lab
            .computers
            .push(Computer::new(ComputerId::new(1), "PC-1".into(), "101".into(), 1).unwrap());
        data.lab
            .room_layout
            .add_position(ComputerPosition::new(ComputerId::new(1), 2, 3))
            .unwrap();

        data.lab
            .computers
            .push(Computer::new(ComputerId::new(2), "PC-2".into(), "101".into(), 1).unwrap());

        assert!(data.normalize_layout().unwrap());

        let first = data
            .lab
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(1))
            .unwrap();
        let second = data
            .lab
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(2))
            .unwrap();

        assert_eq!((first.grid_x, first.grid_y), (2, 3));
        assert_eq!((second.grid_x, second.grid_y), (0, 0));
    }

    #[test]
    fn add_student_creates_user_and_student() {
        let mut data = AppData::default();

        let id = data
            .add_student("  Иван Иванов  ".into(), "  ИС-21  ".into())
            .unwrap();

        assert_eq!(data.roster.users.len(), 1);
        assert_eq!(data.roster.students.len(), 1);
        assert_eq!(data.roster.students[0].id, id);
        assert_eq!(data.roster.students[0].group(), "ИС-21");
        assert_eq!(data.roster.users[0].full_name, "Иван Иванов");
    }

    #[test]
    fn add_student_rejects_empty_group_and_adds_nothing() {
        let mut data = AppData::default();

        assert!(
            data.add_student("Иван Иванов".into(), "   ".into())
                .is_err()
        );
        assert!(data.roster.users.is_empty());
        assert!(data.roster.students.is_empty());
    }

    #[test]
    fn add_computer_creates_computer_and_layout_position() {
        let mut data = AppData::default();

        let id = data
            .add_computer(" PC-01 ".into(), " 101 ".into(), 3)
            .unwrap();

        assert_eq!(data.lab.computers.len(), 1);
        assert_eq!(data.lab.computers[0].id, id);
        assert_eq!(data.lab.computers[0].name(), "PC-01");
        assert_eq!(data.lab.computers[0].room(), "101");
        assert_eq!(data.lab.room_layout.positions[0].computer_id, id);
    }

    #[test]
    fn add_computer_rejects_zero_seats_and_adds_nothing() {
        let mut data = AppData::default();

        assert!(data.add_computer("PC-01".into(), "101".into(), 0).is_err());
        assert!(data.lab.computers.is_empty());
        assert!(data.lab.room_layout.positions.is_empty());
    }

    #[test]
    fn toggle_computer_returns_students_to_queue() {
        let mut data = sample_data();

        data.toggle_computer(ComputerId::new(5), now()).unwrap();

        assert_eq!(
            data.lab.computers[0].availability(),
            ComputerAvailability::Offline
        );
        assert!(data.lab.computers[0].students().is_empty());
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::Waiting
        );
        assert_eq!(
            data.queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(10)]
        );
    }

    #[test]
    fn toggle_computer_puts_released_students_ahead_of_queue() {
        let mut data = sample_data();
        let second = Student::new(
            StudentId::new(11),
            UserId::new(1),
            String::from("ИС-21"),
            Vec::new(),
        )
        .unwrap();
        let waiting = Student::new(
            StudentId::new(12),
            UserId::new(1),
            String::from("ИС-21"),
            Vec::new(),
        )
        .unwrap();

        data.roster.students.push(second);
        data.roster.students.push(waiting);

        data.assign(StudentId::new(11), ComputerId::new(5), now())
            .unwrap();
        data.enqueue(StudentId::new(12)).unwrap();

        data.toggle_computer(ComputerId::new(5), now()).unwrap();

        assert_eq!(
            data.queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(10), StudentId::new(11), StudentId::new(12)]
        );
    }

    #[test]
    fn toggle_computer_rejects_unknown_id() {
        let mut data = sample_data();

        assert!(data.toggle_computer(ComputerId::new(99), now()).is_err());
    }

    #[test]
    fn update_computer_changes_fields() {
        let mut data = sample_data();

        data.update_computer(
            ComputerId::new(5),
            String::from("PC-55"),
            String::from("202"),
            3,
            ComputerDetails {
                description: String::from("  Описание  "),
                inventory_code: String::from(" INV-001 "),
                mac: String::from("aa-bb-cc-dd-ee-ff"),
                ip: String::from("192.168.1.10"),
            },
        )
        .unwrap();

        assert_eq!(data.lab.computers[0].name(), "PC-55");
        assert_eq!(data.lab.computers[0].room(), "202");
        assert_eq!(data.lab.computers[0].max_student(), 3);
        assert_eq!(data.lab.computers[0].description(), Some("Описание"));
        assert_eq!(data.lab.computers[0].inventory_code(), Some("INV-001"));
        assert_eq!(data.lab.computers[0].mac(), Some("AA:BB:CC:DD:EE:FF"));
        assert_eq!(data.lab.computers[0].ip(), Some("192.168.1.10"));
    }

    #[test]
    fn update_computer_rejects_unknown_id() {
        let mut data = sample_data();

        assert!(
            data.update_computer(
                ComputerId::new(99),
                String::from("PC"),
                String::from("202"),
                3,
                ComputerDetails::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn update_student_changes_name_and_group() {
        let mut data = sample_data();

        data.update_student(
            StudentId::new(10),
            String::from("  Пётр Петров  "),
            String::from("  ИС-22  "),
            None,
        )
        .unwrap();

        assert_eq!(data.roster.users[0].full_name, "Пётр Петров");
        assert_eq!(data.roster.students[0].group(), "ИС-22");
    }

    #[test]
    fn update_student_rejects_unknown_id() {
        let mut data = sample_data();

        assert!(
            data.update_student(
                StudentId::new(99),
                String::from("Пётр"),
                String::from("ИС-22"),
                None,
            )
            .is_err()
        );
    }

    #[test]
    fn update_student_is_atomic_on_empty_group() {
        let mut data = sample_data();

        assert!(
            data.update_student(
                StudentId::new(10),
                String::from("Пётр Петров"),
                String::new(),
                None,
            )
            .is_err()
        );

        assert_eq!(data.roster.users[0].full_name, "Иван Иванов");
        assert_eq!(data.roster.students[0].group(), "ИС-21");
    }

    #[test]
    fn update_student_with_details_sets_everything() {
        let mut data = sample_data();

        data.update_student(
            StudentId::new(10),
            String::from("Пётр Петров"),
            String::from("ИС-22"),
            Some(StudentDetails {
                email: String::from("petr@example.com"),
                phone: String::from("+79990000000"),
                task_title: String::from("Новая задача"),
                task_status: TaskStatus::Done,
                task_deadline: String::from("2027-01-31"),
                task_url: String::from("https://redmine.example.com/issues/7"),
                repositories: String::from(
                    "https://github.com/example/one\nhttps://github.com/example/two",
                ),
            }),
        )
        .unwrap();

        assert_eq!(
            data.roster.users[0].email,
            Some(String::from("petr@example.com"))
        );
        assert_eq!(
            data.roster.users[0].phone,
            Some(String::from("+79990000000"))
        );

        let task = data.roster.students[0].task().unwrap();
        assert_eq!(task.title, "Новая задача");
        assert_eq!(task.status, TaskStatus::Done);
        assert_eq!(task.deadline, Some(jiff::civil::date(2027, 1, 31)));
        assert_eq!(
            task.redmine_url,
            Some(String::from("https://redmine.example.com/issues/7"))
        );
        assert_eq!(data.roster.students[0].repositories().len(), 2);
    }

    #[test]
    fn update_student_invalid_date_leaves_name_and_email_unchanged() {
        let mut data = sample_data();

        assert!(
            data.update_student(
                StudentId::new(10),
                String::from("Пётр Петров"),
                String::from("ИС-22"),
                Some(StudentDetails {
                    email: String::from("petr@example.com"),
                    phone: String::new(),
                    task_title: String::from("Новая задача"),
                    task_status: TaskStatus::NotStarted,
                    task_deadline: String::from("31.12.2026"),
                    task_url: String::new(),
                    repositories: String::new(),
                }),
            )
            .is_err()
        );

        assert_eq!(data.roster.users[0].full_name, "Иван Иванов");
        assert_eq!(
            data.roster.users[0].email,
            Some(String::from("ivan@example.com"))
        );
        assert_eq!(data.roster.students[0].group(), "ИС-21");
    }

    #[test]
    fn update_student_empty_email_clears_it() {
        let mut data = sample_data();

        data.update_student(
            StudentId::new(10),
            String::from("Иван Иванов"),
            String::from("ИС-21"),
            Some(StudentDetails {
                email: String::new(),
                phone: String::new(),
                task_title: String::new(),
                task_status: TaskStatus::NotStarted,
                task_deadline: String::new(),
                task_url: String::new(),
                repositories: String::new(),
            }),
        )
        .unwrap();

        assert_eq!(data.roster.users[0].email, None);
        assert!(data.roster.students[0].task().is_none());
        assert!(data.roster.students[0].repositories().is_empty());
    }

    #[test]
    fn assign_sets_last_visit() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.assign(id, ComputerId::new(5), later()).unwrap();

        assert_eq!(data.roster.students[0].last_visit(), Some(later()));
    }

    #[test]
    fn unassign_sets_last_exit() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, later()).unwrap();

        assert_eq!(data.roster.students[0].last_exit(), Some(later()));
    }

    #[test]
    fn taking_computer_offline_sets_last_exit() {
        let mut data = sample_data();

        data.toggle_computer(ComputerId::new(5), later()).unwrap();

        assert_eq!(data.roster.students[0].last_exit(), Some(later()));
    }

    #[test]
    fn capabilities_follow_presence_and_queue() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        assert!(data.can_unassign(id));
        assert!(!data.can_enqueue(id));
        assert!(!data.can_dequeue(id));

        data.unassign(id, now()).unwrap();

        assert!(!data.can_unassign(id));
        assert!(!data.can_enqueue(id));
        assert!(data.can_dequeue(id));

        data.dequeue(id).unwrap();

        assert!(data.can_enqueue(id));
        assert!(!data.can_unassign(id));
        assert!(!data.can_dequeue(id));

        assert!(!data.can_enqueue(StudentId::new(99)));
        assert!(!data.can_unassign(StudentId::new(99)));
    }

    #[test]
    fn new_ids_skip_existing_max() {
        let mut data = sample_data();

        assert_eq!(data.roster.new_user_id().unwrap(), UserId(2));
        assert_eq!(data.roster.new_student_id().unwrap(), StudentId(11));
        assert_eq!(data.lab.new_computer_id().unwrap(), ComputerId(6));
    }

    #[test]
    fn archive_student_requires_absent_status() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        assert!(data.archive_student(id).is_err());

        data.unassign(id, now()).unwrap();
        assert!(data.archive_student(id).is_err());

        data.dequeue(id).unwrap();
        data.archive_student(id).unwrap();

        assert!(data.roster.students[0].is_archived());
    }

    #[test]
    fn restore_student_clears_archive_flag() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.archive_student(id).unwrap();
        data.restore_student(id).unwrap();

        assert!(!data.roster.students[0].is_archived());
    }

    #[test]
    fn archive_computer_requires_no_seated_students() {
        let mut data = sample_data();
        let id = ComputerId::new(5);

        assert!(data.archive_computer(id).is_err());

        data.unassign(StudentId::new(10), now()).unwrap();
        data.archive_computer(id).unwrap();

        assert!(data.lab.computers[0].is_archived());
    }

    #[test]
    fn restore_computer_clears_archive_flag() {
        let mut data = sample_data();
        let id = ComputerId::new(5);

        data.unassign(StudentId::new(10), now()).unwrap();
        data.archive_computer(id).unwrap();
        data.restore_computer(id).unwrap();

        assert!(!data.lab.computers[0].is_archived());
    }

    #[test]
    fn archive_unknown_ids_fail() {
        let mut data = sample_data();

        assert!(data.archive_student(StudentId::new(99)).is_err());
        assert!(data.restore_student(StudentId::new(99)).is_err());
        assert!(data.archive_computer(ComputerId::new(99)).is_err());
        assert!(data.restore_computer(ComputerId::new(99)).is_err());
        assert!(data.archive_user(UserId::new(99)).is_err());
        assert!(data.restore_user(UserId::new(99)).is_err());
    }

    #[test]
    fn archive_and_restore_user_preserves_notes_and_clears_current_user() {
        let mut data = sample_data();
        let author = data.add_user("Пётр Петров".into(), Role::Mentor).unwrap();

        data.set_current_user(author).unwrap();
        let note_id = data
            .add_note(UserId::new(1), "Заметка от архивируемого".into(), later())
            .unwrap();

        data.archive_user(author).unwrap();

        assert!(data.roster.user(author).unwrap().is_archived());
        assert_eq!(data.current_user(), None);
        assert_eq!(
            data.set_current_user(author).unwrap_err(),
            tr("Пользователь в архиве")
        );
        assert!(
            data.add_note(UserId::new(1), "Новая заметка".into(), now())
                .is_err()
        );
        assert!(data.notebook.get(note_id).is_some());
        assert_eq!(
            data.notebook.get(note_id).unwrap().message,
            "Заметка от архивируемого"
        );
        assert_eq!(data.notebook.get(note_id).unwrap().sent_by, author);
        assert!(
            data.recent_notes(UserId::new(1), 50)
                .iter()
                .any(|note| note.id == note_id)
        );
        data.validate().unwrap();

        let json = serde_json::to_string(&data).unwrap();
        let loaded = serde_json::from_str::<AppData>(&json)
            .unwrap()
            .finish_load()
            .unwrap();
        assert!(loaded.roster.user(author).unwrap().is_archived());
        assert!(loaded.notebook.get(note_id).is_some());

        data.restore_user(author).unwrap();
        assert!(!data.roster.user(author).unwrap().is_archived());
        assert_eq!(data.current_user(), None);
        data.set_current_user(author).unwrap();
        assert_eq!(data.current_user(), Some(author));
    }

    #[test]
    fn archived_user_cannot_be_note_author_or_recipient() {
        let mut data = sample_data();
        let author = data.add_user("Пётр Петров".into(), Role::Mentor).unwrap();
        let recipient = data
            .add_user("Мария Сидорова".into(), Role::Mentor)
            .unwrap();

        data.archive_user(recipient).unwrap();
        data.set_current_user(author).unwrap();
        assert_eq!(
            data.add_note(recipient, "Текст".into(), later())
                .unwrap_err(),
            tr("Получатель в архиве")
        );

        data.archive_user(author).unwrap();
        assert_eq!(data.current_user(), None);
        assert_eq!(
            data.set_current_user(author).unwrap_err(),
            tr("Пользователь в архиве")
        );
        assert_eq!(
            data.add_note(UserId::new(1), "Текст".into(), later())
                .unwrap_err(),
            tr("Текущий пользователь не выбран")
        );
    }

    #[test]
    fn archive_user_linked_to_student_fails_without_orphan() {
        let mut data = sample_data();
        let current = data.add_user("Пётр Петров".into(), Role::Mentor).unwrap();
        let student_user = data.roster.students[0].user_id;

        data.set_current_user(current).unwrap();
        assert_eq!(
            data.archive_user(student_user).unwrap_err(),
            tr("Нельзя архивировать пользователя, связанного со студентом")
        );
        assert_eq!(data.current_user(), Some(current));
        assert_eq!(data.roster.students[0].user_id, student_user);
        assert!(data.roster.user(student_user).is_some());
        assert!(data.roster.has_students_of(student_user));
        assert!(!data.roster.user(student_user).unwrap().is_archived());
    }

    #[test]
    fn archiving_other_user_preserves_current_user() {
        let mut data = sample_data();
        let current = data.add_user("Пётр Петров".into(), Role::Mentor).unwrap();
        let other = data
            .add_user("Мария Сидорова".into(), Role::Mentor)
            .unwrap();

        data.set_current_user(current).unwrap();
        data.archive_user(other).unwrap();

        assert!(data.roster.user(other).unwrap().is_archived());
        assert_eq!(data.current_user(), Some(current));
        data.validate().unwrap();
    }

    #[test]
    fn delete_student_removes_student_user_and_queue_entry() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.notebook.clear();

        data.delete_student(id).unwrap();

        assert!(data.roster.students.is_empty());
        assert!(data.roster.users.is_empty());
        assert!(data.queue.is_empty());
    }

    #[test]
    fn delete_student_requires_absent_status() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        assert!(data.delete_student(id).is_err());

        data.unassign(id, now()).unwrap();
        assert!(data.delete_student(id).is_err());
        assert_eq!(data.roster.students.len(), 1);
    }

    #[test]
    fn delete_student_keeps_user_shared_with_another_student() {
        let mut data = sample_data();
        let other = Student::new(
            StudentId::new(11),
            UserId::new(1),
            String::from("ИС-22"),
            Vec::new(),
        )
        .unwrap();
        data.roster.students.push(other);

        let id = StudentId::new(10);
        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.delete_student(id).unwrap();

        assert_eq!(data.roster.users.len(), 1);
        assert_eq!(data.roster.students.len(), 1);
    }

    #[test]
    fn delete_computer_removes_computer_and_layout_position() {
        let mut data = sample_data();

        data.unassign(StudentId::new(10), now()).unwrap();
        data.delete_computer(ComputerId::new(5)).unwrap();

        assert!(data.lab.computers.is_empty());
        assert!(data.lab.room_layout.positions.is_empty());
    }

    #[test]
    fn delete_computer_requires_no_seated_students() {
        let mut data = sample_data();

        assert!(data.delete_computer(ComputerId::new(5)).is_err());
        assert_eq!(data.lab.computers.len(), 1);
    }

    #[test]
    fn delete_unknown_ids_fail() {
        let mut data = sample_data();

        assert!(data.delete_student(StudentId::new(99)).is_err());
        assert!(data.delete_computer(ComputerId::new(99)).is_err());
    }

    #[test]
    fn add_and_edit_note_succeed() {
        let mut data = sample_data();
        data.set_current_user(UserId::new(1)).unwrap();

        let id = data
            .add_note(UserId::new(1), String::from("Новая заметка"), later())
            .unwrap();

        assert_eq!(id, MessageId::new(2));
        assert_eq!(data.notebook.len(), 2);
        assert_eq!(data.notebook.notes()[1].sent_by, UserId::new(1));
        assert_eq!(data.notebook.notes()[1].sent_to, UserId::new(1));

        data.edit_note(id, String::from("Изменено"), later())
            .unwrap();

        assert_eq!(data.notebook.notes()[1].message, "Изменено");
        assert_eq!(data.notebook.notes()[1].edited_at, Some(later()));
    }

    #[test]
    fn edit_note_rejects_non_author() {
        let mut data = sample_data();
        data.add_user(String::from("Пётр"), Role::Mentor).unwrap();
        data.set_current_user(UserId::new(2)).unwrap();

        assert!(
            data.edit_note(MessageId::new(1), String::from("Чужое"), later())
                .is_err()
        );
        assert_eq!(data.notebook.notes()[0].message, "Проверить задание");
    }

    #[test]
    fn add_note_rejects_unknown_or_archived_author() {
        let mut data = sample_data();

        data.current_user = Some(UserId::new(99));
        assert!(
            data.add_note(UserId::new(1), String::from("Текст"), later())
                .is_err()
        );

        data.current_user = Some(UserId::new(1));
        data.roster.users[0].is_archived = true;
        assert!(
            data.add_note(UserId::new(1), String::from("Текст"), later())
                .is_err()
        );
    }

    #[test]
    fn note_author_role_matrix_covers_selection_and_creation() {
        let policy_error = tr("Нужен ментор или администратор как автор заметок");

        for (role, allowed) in [
            (Role::Admin, true),
            (Role::Mentor, true),
            (Role::Supervisor, false),
            (Role::Student, false),
        ] {
            let mut data = sample_data();
            data.roster.users[0].role = role;

            let selection = data.set_current_user(UserId::new(1));
            if allowed {
                selection.unwrap();
                assert_eq!(data.current_user(), Some(UserId::new(1)));
                data.add_note(UserId::new(1), String::from("Текст"), later())
                    .unwrap();
                assert_eq!(data.notebook.len(), 2);
            } else {
                assert_eq!(selection.unwrap_err(), policy_error);
                assert_eq!(data.current_user(), None);
            }

            let mut direct = sample_data();
            direct.roster.users[0].role = role;
            direct.current_user = Some(UserId::new(1));
            let created = direct.add_note(UserId::new(1), String::from("Текст"), later());
            if allowed {
                created.unwrap();
                assert_eq!(direct.notebook.len(), 2);
            } else {
                assert_eq!(created.unwrap_err(), policy_error);
                assert_eq!(direct.notebook.len(), 1);
            }
        }
    }

    #[test]
    fn previously_selected_author_becoming_ineligible_cannot_create_notes() {
        let mut data = sample_data();
        let author = data.add_user("Пётр Петров".into(), Role::Mentor).unwrap();
        data.set_current_user(author).unwrap();

        let index = data.roster.user_index(author).unwrap();
        data.roster.users[index].role = Role::Supervisor;

        let policy_error = tr("Нужен ментор или администратор как автор заметок");
        let before = data.notebook.len();

        assert_eq!(data.current_user(), Some(author));
        assert_eq!(
            data.add_note(UserId::new(1), String::from("Текст"), later())
                .unwrap_err(),
            policy_error
        );
        assert_eq!(data.notebook.len(), before);
        assert_eq!(data.set_current_user(author).unwrap_err(), policy_error);
        assert_eq!(data.validate().unwrap_err(), policy_error);
    }

    #[test]
    fn add_note_rejects_unknown_or_archived_recipient() {
        let mut data = sample_data();
        data.set_current_user(UserId::new(1)).unwrap();

        assert!(
            data.add_note(UserId::new(99), String::from("Текст"), later())
                .is_err()
        );

        let recipient = data.add_user(String::from("Пётр"), Role::Mentor).unwrap();
        let index = data.roster.user_index(recipient).unwrap();
        data.roster.users[index].is_archived = true;

        assert!(
            data.add_note(recipient, String::from("Текст"), later())
                .is_err()
        );
    }

    #[test]
    fn add_note_rejects_empty_and_too_long_message() {
        let mut data = sample_data();
        data.set_current_user(UserId::new(1)).unwrap();

        assert!(
            data.add_note(UserId::new(1), String::new(), later())
                .is_err()
        );

        assert!(
            data.add_note(UserId::new(1), "x".repeat(MAX_MESSAGE_LEN + 1), later(),)
                .is_err()
        );

        assert!(
            data.edit_note(MessageId::new(1), "x".repeat(MAX_MESSAGE_LEN + 1), later(),)
                .is_err()
        );
    }

    #[test]
    fn failed_note_add_does_not_burn_id() {
        let mut data = sample_data();
        data.set_current_user(UserId::new(1)).unwrap();
        let before = data.notebook.next_id();

        assert!(
            data.add_note(UserId::new(1), String::new(), later())
                .is_err()
        );

        assert_eq!(data.notebook.next_id(), before);
        assert_eq!(data.notebook.len(), 1);

        let id = data
            .add_note(UserId::new(1), String::from("Текст"), later())
            .unwrap();

        assert_eq!(id, MessageId::new(2));
    }

    #[test]
    fn failed_creation_does_not_burn_ids() {
        let mut data = AppData::default();

        assert!(
            data.add_student(String::new(), String::from("ИС-21"))
                .is_err()
        );
        assert_eq!(data.roster.next_user_id, 0);
        assert_eq!(data.roster.next_student_id, 0);

        assert!(
            data.add_computer(String::from("PC-01"), String::from("101"), 0)
                .is_err()
        );
        assert_eq!(data.lab.next_computer_id, 0);
    }

    #[test]
    fn exhausted_id_allocators_fail_without_mutation() {
        let mut data = AppData::default();
        data.roster.next_user_id = u64::MAX;
        data.roster.next_student_id = u64::MAX;
        data.lab.next_computer_id = u64::MAX;

        let user_error = data
            .add_user(String::from("Иван Иванов"), Role::Mentor)
            .unwrap_err();
        let student_error = data
            .add_student(String::from("Пётр Петров"), String::from("ИС-21"))
            .unwrap_err();
        let computer_error = data
            .add_computer(String::from("PC-01"), String::from("101"), 2)
            .unwrap_err();
        let expected = crate::i18n::tr("Свободные идентификаторы закончились");

        assert_eq!(user_error, expected);
        assert_eq!(student_error, expected);
        assert_eq!(computer_error, expected);
        assert_eq!(data.roster.next_user_id, u64::MAX);
        assert_eq!(data.roster.next_student_id, u64::MAX);
        assert_eq!(data.lab.next_computer_id, u64::MAX);
        assert!(data.roster.users.is_empty());
        assert!(data.roster.students.is_empty());
        assert!(data.lab.computers.is_empty());
        assert!(data.lab.room_layout.positions.is_empty());
    }

    #[test]
    fn add_note_fails_when_note_ids_exhausted_without_mutation() {
        let mut data = sample_data();
        data.set_current_user(UserId::new(1)).unwrap();
        data.notebook.push(
            Note::new(
                MessageId::new(u64::MAX),
                UserId::new(1),
                UserId::new(1),
                String::from("Последняя"),
                later(),
            )
            .unwrap(),
        );
        data.notebook.normalize_counter();
        let count = data.notebook.len();

        let error = data
            .add_note(UserId::new(1), String::from("Текст"), later())
            .unwrap_err();

        assert_eq!(
            error,
            crate::i18n::tr("Свободные идентификаторы закончились")
        );
        assert_eq!(data.notebook.next_id(), u64::MAX);
        assert_eq!(data.notebook.len(), count);
    }

    #[test]
    fn add_user_rejects_student_role() {
        let mut data = AppData::default();

        assert!(
            data.add_user(String::from("Студент"), Role::Student)
                .is_err()
        );
        assert!(data.roster.users.is_empty());
    }

    #[test]
    fn legacy_json_gets_note_counter_from_last_note() {
        let data: AppData =
            serde_json::from_value(serde_json::to_value(sample_data()).unwrap()).unwrap();

        assert_eq!(data.notebook.next_id(), 0);
        assert_eq!(data.notebook.len(), 1);

        let mut data = data;
        data.notebook.normalize_counter();

        assert_eq!(data.notebook.next_id(), 1);
    }

    #[test]
    fn validation_rejects_unsorted_or_duplicate_note_ids() {
        let mut data = sample_data();
        data.notebook.push(
            Note::new(
                MessageId::new(1),
                UserId::new(1),
                UserId::new(1),
                String::from("Дубль"),
                later(),
            )
            .unwrap(),
        );
        assert!(data.validate().is_err());

        data.notebook.pop().unwrap();
        data.notebook.push(
            Note::new(
                MessageId::new(0),
                UserId::new(1),
                UserId::new(1),
                String::from("Раньше"),
                later(),
            )
            .unwrap(),
        );
        assert!(data.validate().is_err())
    }

    #[test]
    fn note_lookup_finds_first_last_and_missing() {
        let mut data = sample_data();
        data.notebook.push(
            Note::new(
                MessageId::new(2),
                UserId::new(1),
                UserId::new(1),
                String::from("Вторая"),
                later(),
            )
            .unwrap(),
        );

        assert!(data.notebook.get(MessageId::new(1)).is_some());
        assert!(data.notebook.get(MessageId::new(2)).is_some());
        assert!(data.notebook.get(MessageId::new(99)).is_none());
    }

    #[test]
    fn recent_notes_returns_newest_first_and_caps_at_limit() {
        let mut data = sample_data();

        for id in 2..=60 {
            data.notebook.push(
                Note::new(
                    MessageId::new(id),
                    UserId::new(1),
                    UserId::new(1),
                    format!("Заметка {id}"),
                    later(),
                )
                .unwrap(),
            );
        }

        let notes = data.recent_notes(UserId::new(1), 50);

        assert_eq!(notes.len(), 50);
        assert_eq!(notes[0].id, MessageId::new(60));
        assert_eq!(notes[49].id, MessageId::new(11));
    }

    #[test]
    fn delete_student_keeps_user_referenced_by_notes() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.delete_student(id).unwrap();

        assert!(data.roster.students.is_empty());
        assert_eq!(data.roster.users.len(), 1);
        assert_eq!(data.notebook.len(), 1);
    }

    #[test]
    fn validation_rejects_unsorted_user_ids() {
        let mut data = sample_data();
        data.roster
            .users
            .push(User::new(UserId::new(0), "Акакий Акакиевич".into(), Role::Mentor).unwrap());

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_unsorted_student_ids() {
        let mut data = sample_data();
        data.roster.students.push(
            Student::new(
                StudentId::new(9),
                UserId::new(1),
                "ИС-21".into(),
                Vec::new(),
            )
            .unwrap(),
        );

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_unsorted_computer_ids() {
        let mut data = sample_data();
        data.lab.computers.push(
            Computer::new(
                ComputerId::new(4),
                "PC-04".into(),
                "Аудитория 101".into(),
                2,
            )
            .unwrap(),
        );

        assert!(data.validate().is_err());
    }

    #[test]
    fn student_index_finds_first_last_and_missing() {
        let mut data = sample_data();
        for id in 11..=20 {
            data.roster.students.push(
                Student::new(
                    StudentId::new(id),
                    UserId::new(1),
                    "ИС-22".into(),
                    Vec::new(),
                )
                .unwrap(),
            );
        }

        assert_eq!(data.roster.student_index(StudentId::new(10)), Some(0));
        assert_eq!(data.roster.student_index(StudentId::new(20)), Some(10));
        assert_eq!(data.roster.student_index(StudentId::new(99)), None);
    }

    #[test]
    fn computer_index_finds_first_last_and_missing() {
        let mut data = sample_data();
        for id in 6..=10 {
            data.lab.computers.push(
                Computer::new(ComputerId::new(id), format!("PC-{id}"), "101".into(), 1).unwrap(),
            );
        }

        assert_eq!(data.lab.computer_index(ComputerId::new(5)), Some(0));
        assert_eq!(data.lab.computer_index(ComputerId::new(10)), Some(5));
        assert_eq!(data.lab.computer_index(ComputerId::new(99)), None);
    }

    #[test]
    fn user_index_finds_first_last_and_missing() {
        let mut data = AppData::default();
        for id in 1..=5 {
            data.roster
                .users
                .push(User::new(UserId::new(id), "Пётр Петров".into(), Role::Mentor).unwrap());
        }

        assert_eq!(data.roster.user_index(UserId::new(1)), Some(0));
        assert_eq!(data.roster.user_index(UserId::new(5)), Some(4));
        assert_eq!(data.roster.user_index(UserId::new(99)), None);
    }

    #[test]
    fn missing_schema_version_defaults_to_one() {
        let loaded: AppData = serde_json::from_str("{\"users\": []}").unwrap();

        assert_eq!(loaded.schema_version, 1);
    }

    #[test]
    fn newer_schema_version_fails_validation() {
        let mut data = sample_data();
        data.schema_version = 2;

        assert!(data.validate().is_err());
    }

    #[test]
    fn seat_next_from_queue_seats_head_on_free_computer() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        assert!(data.seat_next_from_queue(now()).is_err());

        data.unassign(id, now()).unwrap();
        data.seat_next_from_queue(later()).unwrap();

        assert_eq!(data.lab.computers[0].students(), &HashSet::from([id]));
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::AtComputer
        );
        assert!(data.queue.is_empty());

        data.unassign(id, now()).unwrap();
        data.set_computer_availability(ComputerId::new(5), ComputerAvailability::Offline, now())
            .unwrap();
        assert!(data.seat_next_from_queue(now()).is_err());
    }

    #[test]
    fn maintenance_releases_seated_students_to_queue() {
        let mut data = sample_data();

        data.set_computer_availability(
            ComputerId::new(5),
            ComputerAvailability::Maintenance,
            later(),
        )
        .unwrap();

        assert_eq!(
            data.lab.computers[0].availability(),
            ComputerAvailability::Maintenance
        );
        assert_eq!(
            data.roster.students[0].presence_status(),
            PresenceStatus::Waiting
        );
        assert_eq!(
            data.queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(10)]
        );
    }

    #[test]
    fn finish_load_rejects_invalid_user_fields_from_json() {
        assert_finish_load_rejects("empty user full_name", |value| {
            value["users"][0]["full_name"] = json!("   ");
        });

        for email in [
            "plain",
            "a@b@c",
            "@example.com",
            "user@",
            " @ ",
            "user @example.com",
            " user@example.com ",
        ] {
            assert_finish_load_rejects("invalid user email", |value| {
                value["users"][0]["email"] = json!(email);
            });
        }

        assert_finish_load_rejects("too long user email", |value| {
            value["users"][0]["email"] = json!(format!("{}@a", "x".repeat(253)));
        });

        for phone in ["123_456", "   ", " +7 999 000-00-00 "] {
            assert_finish_load_rejects("invalid user phone", |value| {
                value["users"][0]["phone"] = json!(phone);
            });
        }

        assert_finish_load_rejects("too long user phone", |value| {
            value["users"][0]["phone"] = json!("1".repeat(33));
        });
    }

    #[test]
    fn finish_load_rejects_invalid_student_fields_from_json() {
        assert_finish_load_rejects("empty student group", |value| {
            value["students"][0]["group"] = json!("  ");
        });

        assert_finish_load_rejects("empty task title", |value| {
            value["students"][0]["task"]["title"] = json!(" ");
        });

        assert_finish_load_rejects("invalid task url scheme", |value| {
            value["students"][0]["task"]["redmine_url"] =
                json!("ftp://redmine.example.com/issues/1");
        });

        assert_finish_load_rejects("invalid repository scheme", |value| {
            value["students"][0]["repositories"] = json!(["ftp://github.com/example/project"]);
        });

        assert_finish_load_rejects("too many repositories", |value| {
            let repositories: Vec<String> = (0..=20)
                .map(|index| format!("https://example.com/{index}"))
                .collect();
            value["students"][0]["repositories"] = json!(repositories);
        });

        assert_finish_load_rejects("duplicate repositories", |value| {
            value["students"][0]["repositories"] = json!([
                "https://github.com/example/project",
                "https://github.com/example/project"
            ]);
        });

        assert_finish_load_rejects("too long repository url", |value| {
            let prefix = "https://example.com/";
            let repository = format!("{prefix}{}", "a".repeat(2049 - prefix.len()));
            value["students"][0]["repositories"] = json!([repository]);
        });
    }

    #[test]
    fn finish_load_rejects_invalid_computer_fields_from_json() {
        assert_finish_load_rejects("empty computer name", |value| {
            value["computers"][0]["name"] = json!("   ");
        });

        assert_finish_load_rejects("empty computer room", |value| {
            value["computers"][0]["room"] = json!(" ");
        });

        assert_finish_load_rejects("zero computer capacity", |value| {
            value["computers"][0]["max_student"] = json!(0);
        });

        assert_finish_load_rejects("too many seated students", |value| {
            let mut second = value["students"][0].clone();
            second["id"] = json!(11);
            value["students"].as_array_mut().unwrap().push(second);
            value["computers"][0]["max_student"] = json!(1);
            value["computers"][0]["current_students"] = json!([10, 11]);
        });

        assert_finish_load_rejects("too long computer description", |value| {
            value["computers"][0]["description"] = json!("x".repeat(MAX_TEXT_LEN + 1));
        });

        assert_finish_load_rejects("too long computer inventory code", |value| {
            value["computers"][0]["inventory_code"] = json!("x".repeat(MAX_TEXT_LEN + 1));
        });

        for mac in ["AA:BB:CC:DD:EE", "aa:bb:cc:dd:ee:ff", "AA-BB-CC-DD-EE-FF"] {
            assert_finish_load_rejects("invalid or non-normalized mac", |value| {
                value["computers"][0]["mac"] = json!(mac);
            });
        }

        for ip in ["999.168.1.10", "2001:0DB8::1", " 192.168.1.10 "] {
            assert_finish_load_rejects("invalid or non-canonical ip", |value| {
                value["computers"][0]["ip"] = json!(ip);
            });
        }
    }

    #[test]
    fn finish_load_rejects_invalid_note_fields_from_json() {
        assert_finish_load_rejects("empty note message", |value| {
            value["notes"][0]["message"] = json!("");
        });

        assert_finish_load_rejects("whitespace note message", |value| {
            value["notes"][0]["message"] = json!(" \n\t ");
        });

        assert_finish_load_rejects("too long note message", |value| {
            value["notes"][0]["message"] = json!("x".repeat(MAX_MESSAGE_LEN + 1));
        });

        assert_finish_load_rejects("duplicate note ids", |value| {
            let mut duplicate = value["notes"][0].clone();
            duplicate["message"] = json!("Дубль");
            value["notes"].as_array_mut().unwrap().push(duplicate);
        });

        assert_finish_load_rejects("decreasing note ids", |value| {
            let mut earlier = value["notes"][0].clone();
            earlier["id"] = json!(0);
            value["notes"].as_array_mut().unwrap().push(earlier);
        });

        assert_finish_load_rejects("missing note author", |value| {
            value["notes"][0]["sent_by"] = json!(99);
        });

        assert_finish_load_rejects("missing note recipient", |value| {
            value["notes"][0]["sent_to"] = json!(99);
        });

        assert_finish_load_rejects("note edited before creation", |value| {
            value["notes"][0]["edited_at"] = json!("2026-11-24T09:00:00Z");
        });
    }

    #[test]
    fn finish_load_rejects_archived_user_linked_to_student_from_json() {
        assert_finish_load_rejects("archived user linked to student", |value| {
            value["users"][0]["is_archived"] = json!(true);
        });
    }

    #[test]
    fn finish_load_rejects_invalid_current_user_from_json() {
        assert_finish_load_rejects("missing current user", |value| {
            value["current_user"] = json!(99);
        });

        assert_finish_load_rejects("archived current user", |value| {
            value["users"].as_array_mut().unwrap().push(json!({
                "id": 2,
                "full_name": "Пётр Петров",
                "role": "Mentor",
                "email": null,
                "phone": null,
                "is_archived": true
            }));
            value["current_user"] = json!(2);
        });
    }

    #[test]
    fn finish_load_clears_current_user_with_ineligible_role() {
        for role in ["Supervisor", "Student"] {
            let mut data = finish_load_fixture(|value| {
                value["current_user"] = json!(1);
                value["users"][0]["role"] = json!(role);
            })
            .unwrap();
            assert_eq!(data.current_user(), None, "{role}");

            let mentor = data
                .add_user(String::from("Пётр Петров"), Role::Mentor)
                .unwrap();
            data.set_current_user(mentor).unwrap();
            data.validate().unwrap();
        }
    }

    #[test]
    fn finish_load_rejects_invalid_assignment_state_from_json() {
        assert_finish_load_rejects("seated archived student", |value| {
            value["students"][0]["is_archived"] = json!(true);
        });

        assert_finish_load_rejects("occupied archived computer", |value| {
            value["computers"][0]["is_archived"] = json!(true);
        });

        for availability in ["Offline", "Maintenance"] {
            assert_finish_load_rejects("occupied unavailable computer", |value| {
                value["computers"][0]["availability"] = json!(availability);
            });
        }

        assert_finish_load_rejects("student seated on two computers", |value| {
            let mut second = value["computers"][0].clone();
            second["id"] = json!(6);
            second["name"] = json!("PC-06");
            value["computers"].as_array_mut().unwrap().push(second);
        });

        assert_finish_load_rejects("student seated twice on one computer", |value| {
            value["computers"][0]["current_students"] = json!([10, 10]);
        });

        assert_finish_load_rejects("seated student has wrong status", |value| {
            value["students"][0]["presence_status"] = json!("Absent");
        });

        assert_finish_load_rejects("computer references missing student", |value| {
            value["computers"][0]["current_students"] = json!([99]);
            value["students"][0]["presence_status"] = json!("Absent");
        });

        assert_finish_load_rejects("student at computer without seat", |value| {
            value["computers"][0]["current_students"] = json!([]);
        });
    }

    #[test]
    fn finish_load_rejects_invalid_queue_state_from_json() {
        assert_finish_load_rejects("queued archived student", |value| {
            value["computers"][0]["current_students"] = json!([]);
            value["students"][0]["presence_status"] = json!("Waiting");
            value["students"][0]["is_archived"] = json!(true);
            value["queue"] = json!([10]);
        });

        assert_finish_load_rejects("queued missing student", |value| {
            value["computers"][0]["current_students"] = json!([]);
            value["students"][0]["presence_status"] = json!("Absent");
            value["queue"] = json!([99]);
        });

        assert_finish_load_rejects("queued student not Waiting", |value| {
            value["computers"][0]["current_students"] = json!([]);
            value["students"][0]["presence_status"] = json!("Absent");
            value["queue"] = json!([10]);
        });

        assert_finish_load_rejects("Waiting student not queued", |value| {
            value["computers"][0]["current_students"] = json!([]);
            value["students"][0]["presence_status"] = json!("Waiting");
            value["queue"] = json!([]);
        });

        assert_finish_load_rejects("duplicate queued student", |value| {
            value["computers"][0]["current_students"] = json!([]);
            value["students"][0]["presence_status"] = json!("Waiting");
            value["queue"] = json!([10, 10]);
        });
    }

    #[test]
    fn finish_load_accepts_valid_serialized_data() {
        assert_finish_load_accepts("valid sample data", |_| {});

        assert_finish_load_accepts("valid optional fields", |value| {
            value["current_user"] = json!(1);
            value["users"][0]["phone"] = json!("+7 (999) 000-00-00");
            value["students"][0]["repositories"] = json!([
                "http://example.com/a",
                "https://example.com/b",
                "ssh://git@example.com/c.git",
                "git://example.com/d.git"
            ]);
            value["computers"][0]["description"] = json!(format!(" {} ", "x".repeat(MAX_TEXT_LEN)));
            value["computers"][0]["inventory_code"] = json!("y".repeat(MAX_TEXT_LEN));
            value["computers"][0]["mac"] = json!("AA:BB:CC:DD:EE:FF");
            value["computers"][0]["ip"] = json!("2001:db8::1");
            let created_at = value["notes"][0]["created_at"].clone();
            value["notes"][0]["edited_at"] = created_at;
        });
    }

    #[test]
    fn finish_load_accepts_field_boundaries_from_json() {
        assert_finish_load_accepts("maximum field sizes", |value| {
            let email = format!("{}@a.b", "x".repeat(250));
            assert_eq!(email.chars().count(), 254);
            value["users"][0]["email"] = json!(email);
            value["users"][0]["phone"] = json!("1".repeat(32));

            let prefix = "https://example.com/";
            let long_repository = format!("{prefix}{}", "a".repeat(2048 - prefix.len()));
            assert_eq!(long_repository.chars().count(), 2048);

            let mut repositories: Vec<String> = (0..19)
                .map(|index| format!("https://example.com/{index}"))
                .collect();
            repositories.push(long_repository);
            assert_eq!(repositories.len(), 20);
            value["students"][0]["repositories"] = json!(repositories);

            value["computers"][0]["description"] = json!("x".repeat(MAX_TEXT_LEN));
            value["computers"][0]["inventory_code"] = json!("y".repeat(MAX_TEXT_LEN));
            value["computers"][0]["mac"] = json!("00:11:22:33:44:55");
            value["computers"][0]["ip"] = json!("192.168.1.10");

            value["notes"][0]["message"] = json!("m".repeat(MAX_MESSAGE_LEN));
            let created_at = value["notes"][0]["created_at"].clone();
            value["notes"][0]["edited_at"] = created_at;
        });
    }

    #[test]
    fn finish_load_accepts_legacy_defaults_and_rejects_newer_schema() {
        let legacy: AppData = serde_json::from_str("{\"users\": []}").unwrap();
        let legacy = legacy.finish_load().unwrap();

        assert_eq!(legacy.schema_version, 1);
        assert_eq!(legacy.roster.next_user_id, 0);

        assert_finish_load_rejects("newer schema version", |value| {
            value["schema_version"] = json!(2);
        });
    }

    #[test]
    fn finish_load_accepts_archived_and_unarchived_entities() {
        let mut data = sample_data();

        data.unassign(StudentId::new(10), now()).unwrap();
        data.dequeue(StudentId::new(10)).unwrap();
        data.archive_student(StudentId::new(10)).unwrap();
        data.archive_computer(ComputerId::new(5)).unwrap();

        let json = serde_json::to_string(&data).unwrap();
        let loaded: AppData = serde_json::from_str(&json).unwrap();
        let loaded = loaded.finish_load().unwrap();

        assert!(loaded.roster.students[0].is_archived());
        assert!(loaded.lab.computers[0].is_archived());

        data.set_computer_availability(ComputerId::new(5), ComputerAvailability::Offline, later())
            .unwrap();

        let json = serde_json::to_string(&data).unwrap();
        let loaded: AppData = serde_json::from_str::<AppData>(&json)
            .unwrap()
            .finish_load()
            .unwrap();

        assert_eq!(
            loaded.lab.computers[0].availability(),
            ComputerAvailability::Offline
        );
    }
}
