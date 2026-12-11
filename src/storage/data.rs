use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};

use jiff::Timestamp;

use crate::logic::{assignment, layout, queue};
use crate::models::note::MessageId;
use crate::models::student::{TaskStatus, parse_repositories, parse_task};
use crate::models::{
    Computer, ComputerAvailability, ComputerDetails, ComputerId, ComputerPosition, Note,
    PresenceStatus, Role, RoomLayout, Student, StudentId, User, UserId,
};

use crate::storage::json::load_json_or_default;

#[derive(Debug, Clone)]
pub struct StudentDetails {
    pub email: String,
    pub phone: String,
    pub task_title: String,
    pub task_status: TaskStatus,
    pub task_deadline: String,
    pub task_url: String,
    pub repositories: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub users: Vec<User>,
    pub students: Vec<Student>,
    pub computers: Vec<Computer>,
    pub current_user: Option<UserId>,
    pub notes: Vec<Note>,
    pub queue: VecDeque<StudentId>,
    pub room_layout: RoomLayout,
    pub next_user_id: u64,
    pub next_student_id: u64,
    pub next_computer_id: u64,
    pub next_note_id: u64,
}

fn default_schema_version() -> u32 {
    1
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: 1,
            users: Vec::new(),
            students: Vec::new(),
            computers: Vec::new(),
            current_user: None,
            notes: Vec::new(),
            queue: VecDeque::new(),
            room_layout: RoomLayout::default(),
            next_user_id: 0,
            next_student_id: 0,
            next_computer_id: 0,
            next_note_id: 0,
        }
    }
}

impl AppData {
    // MARK: Loading

    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let data: Self = load_json_or_default(path)?;
        Ok(data.finish_load()?)
    }

    pub fn finish_load(mut self) -> Result<Self, String> {
        self.normalize_note_counter();
        self.validate()?;
        Ok(self)
    }

    // MARK: ID-counters

    pub fn new_user_id(&mut self) -> UserId {
        self.next_user_id = self
            .next_user_id
            .max(self.users.iter().map(|user| user.id.0).max().unwrap_or(0))
            + 1;
        UserId(self.next_user_id)
    }

    pub fn new_student_id(&mut self) -> StudentId {
        self.next_student_id = self.next_student_id.max(
            self.students
                .iter()
                .map(|student| student.id.0)
                .max()
                .unwrap_or(0),
        ) + 1;
        StudentId(self.next_student_id)
    }

    pub fn new_computer_id(&mut self) -> ComputerId {
        self.next_computer_id = self.next_computer_id.max(
            self.computers
                .iter()
                .map(|computer| computer.id.0)
                .max()
                .unwrap_or(0),
        ) + 1;
        ComputerId(self.next_computer_id)
    }

    fn normalize_note_counter(&mut self) {
        self.next_note_id = self
            .next_note_id
            .max(self.notes.last().map_or(0, |note| note.id.0));
    }

    // MARK: Layout

    pub fn normalize_layout(&mut self) -> Result<bool, String> {
        let placed: HashSet<ComputerId> = self
            .room_layout
            .positions
            .iter()
            .map(|position| position.computer_id)
            .collect();

        let mut cursor = layout::FreeCellCursor::new(&self.room_layout);
        let mut missing = Vec::new();

        for computer in &self.computers {
            if placed.contains(&computer.id) {
                continue;
            }

            let (grid_x, grid_y) = cursor.next_free();
            missing.push(ComputerPosition::new(computer.id, grid_x, grid_y));
        }

        let changed = !missing.is_empty();
        self.room_layout.add_positions(missing)?;

        Ok(changed)
    }

    // MARK: Validation

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version > 1 {
            return Err(format!(
                "Файл создан в более новой версии приложения (schema_version {}). Обновитье приложение.",
                self.schema_version
            ));
        }
        let user_ids: HashSet<UserId> = self.users.iter().map(|user| user.id).collect();

        if user_ids.len() != self.users.len() {
            return Err(String::from("Пользователи с одинаковым id"));
        }

        for pair in self.users.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(String::from("Пользователи с невозрастающим id"));
            }
        }

        let student_ids: HashSet<StudentId> =
            self.students.iter().map(|student| student.id).collect();

        if student_ids.len() != self.students.len() {
            return Err(String::from("Студенты с одинаковым id"));
        }

        for pair in self.students.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(String::from("Студенты с невозрастающим id"));
            }
        }

        for student in &self.students {
            if !user_ids.contains(&student.user_id) {
                return Err(format!("У студента {} нет пользователя", student.id.0));
            }

            if student
                .task
                .as_ref()
                .is_some_and(|task| task.title.trim().is_empty())
            {
                return Err(format!("У студента {} пустое задание", student.id.0));
            }
        }

        for pair in self.notes.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(String::from("Заметки с одинаковым или неправильным id"));
            }
        }

        for note in &self.notes {
            if !user_ids.contains(&note.sent_by) {
                return Err(format!("У заметки {} нет автора", note.id.0));
            }

            if !user_ids.contains(&note.sent_to) {
                return Err(format!("У заметки {} нет получателя", note.id.0));
            }

            if note
                .edited_at
                .is_some_and(|edited_at| edited_at < note.created_at)
            {
                return Err(format!(
                    "У заметки {} время изменения раньше создания",
                    note.id.0
                ));
            }
        }

        let computer_ids: HashSet<ComputerId> =
            self.computers.iter().map(|computer| computer.id).collect();

        if computer_ids.len() != self.computers.len() {
            return Err(String::from("Компьютеры с одинаковым id"));
        }

        for pair in self.computers.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(String::from("Компьютеры с невозрастающим id"));
            }
        }

        let mut assigned = HashSet::new();

        let students: HashMap<StudentId, &Student> = self
            .students
            .iter()
            .map(|student| (student.id, student))
            .collect();

        for computer in &self.computers {
            if computer.max_student() == 0 {
                return Err(format!(
                    "У компьютера {} нулевая вместимость",
                    computer.id.0
                ));
            }

            if computer.students().len() > computer.max_student() {
                return Err(format!(
                    "У компьютера {} мест меньше, чем студентов",
                    computer.id.0
                ));
            }

            for student_id in computer.students() {
                if !assigned.insert(*student_id) {
                    return Err(format!("Студент {} назначен дважды", student_id.0));
                }

                match students.get(student_id) {
                    Some(student) if student.presence_status() == PresenceStatus::AtComputer => {}
                    Some(_) => {
                        return Err(format!(
                            "Студент {} на компьютере, но не в статусе AtComputer",
                            student_id.0
                        ));
                    }
                    None => {
                        return Err(format!(
                            "Компьютер {} ссылается на несуществующего студента",
                            computer.id.0
                        ));
                    }
                }
            }
        }

        for student in &self.students {
            if student.presence_status() == PresenceStatus::AtComputer
                && !assigned.contains(&student.id)
            {
                return Err(format!(
                    "Студент {} в статусе AtComputer, но ни на одном компьютере",
                    student.id.0
                ));
            }
        }

        let mut queued = HashSet::new();

        for student_id in &self.queue {
            if !queued.insert(*student_id) {
                return Err(format!("Студент {} стоит в очереди дважды", student_id.0));
            }

            match students.get(student_id) {
                Some(student)
                    if student.presence_status() == PresenceStatus::Waiting
                        && !student.is_archived() => {}
                Some(_) => {
                    return Err(format!(
                        "Студент {} в очереди с неверным статусом",
                        student_id.0
                    ));
                }
                None => {
                    return Err(format!("В очереди несуществующий студент {}", student_id.0));
                }
            }
        }

        for student in &self.students {
            if student.presence_status() == PresenceStatus::Waiting && !queued.contains(&student.id)
            {
                return Err(format!(
                    "Студент {} в статусе Waiting, но не в очереди",
                    student.id.0
                ));
            }
        }

        let mut placed = HashSet::new();
        let mut cells = HashSet::new();

        for position in &self.room_layout.positions {
            if !computer_ids.contains(&position.computer_id) {
                return Err(String::from("Раскладка ссылается на неизвестный компьютер"));
            }

            if !placed.insert(position.computer_id) {
                return Err(String::from("Компьютер расставлен дважды"));
            }

            if !cells.insert((position.grid_x, position.grid_y)) {
                return Err(String::from("Два компьютера стоят в одной клетке"));
            }
        }

        Ok(())
    }

    // MARK: Lookup

    pub fn student_mut(&mut self, id: StudentId) -> Option<&mut Student> {
        self.student_index(id)
            .map(|index| &mut self.students[index])
    }

    pub fn student(&self, id: StudentId) -> Option<&Student> {
        self.student_index(id).map(|index| &self.students[index])
    }

    pub fn computer(&self, id: ComputerId) -> Option<&Computer> {
        self.computer_index(id).map(|index| &self.computers[index])
    }

    pub fn computer_mut(&mut self, id: ComputerId) -> Option<&mut Computer> {
        self.computer_index(id)
            .map(|index| &mut self.computers[index])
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
        let users: HashMap<UserId, &str> = self
            .users
            .iter()
            .map(|user| (user.id, user.full_name.as_str()))
            .collect();

        self.students
            .iter()
            .map(|student| {
                (
                    student.id,
                    users.get(&student.user_id).copied().unwrap_or_default(),
                )
            })
            .collect()
    }

    // MARK: Scenarios

    pub fn assign(
        &mut self,
        student_id: StudentId,
        computer_id: ComputerId,
        now: Timestamp,
    ) -> Result<(), String> {
        let student = self.student_index(student_id).ok_or("Студент не найден")?;
        let computer = self
            .computer_index(computer_id)
            .ok_or("Компьютер не найден")?;

        assignment::assign_student(
            &mut self.students[student],
            &mut self.computers[computer],
            &mut self.queue,
        )?;

        self.students[student].set_last_visit(now);
        Ok(())
    }

    pub fn unassign(&mut self, student_id: StudentId, now: Timestamp) -> Result<(), String> {
        let student = self.student_index(student_id).ok_or("Студент не найден")?;
        let computer = self
            .computers
            .iter()
            .position(|computer| computer.students().contains(&student_id))
            .ok_or("Студент не за компьютером")?;

        self.unassign_indices(student, computer, now)
    }

    pub fn unassign_from(
        &mut self,
        computer_id: ComputerId,
        student_id: StudentId,
        now: Timestamp,
    ) -> Result<(), String> {
        let computer = self
            .computer_index(computer_id)
            .ok_or("Компьютер не найден")?;
        let student = self.student_index(student_id).ok_or("Студент не найден")?;

        if !self.computers[computer].students().contains(&student_id) {
            return Err("Студент не за этим компьютером".into());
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
            &mut self.students[student],
            &mut self.computers[computer],
            &mut self.queue,
        )?;

        self.students[student].set_last_exit(now);
        Ok(())
    }

    pub fn enqueue(&mut self, student_id: StudentId) -> Result<(), String> {
        let index = self.student_index(student_id).ok_or("Студент не найден")?;
        let student = &self.students[index];

        if student.is_archived() {
            return Err("Студент в архиве".into());
        }

        if student.presence_status() == PresenceStatus::AtComputer {
            return Err("Студент за компьютером".into());
        }

        queue::enqueue(&mut self.queue, student_id)?;
        self.students[index].join_queue();

        Ok(())
    }

    pub fn dequeue(&mut self, student_id: StudentId) -> Result<(), String> {
        if !queue::remove(&mut self.queue, student_id) {
            return Err("Студента нет в очереди".into());
        }

        if let Some(student) = self.student_mut(student_id) {
            student.leave();
        }

        Ok(())
    }

    // MARK: Creation

    pub fn add_student(&mut self, full_name: String, group: String) -> Result<StudentId, String> {
        let mut user = User::new(UserId(0), full_name.trim().to_owned(), Role::Student)?;
        let mut student =
            Student::new(StudentId(0), UserId(0), group.trim().to_owned(), Vec::new())?;

        let user_id = self.new_user_id();
        let student_id = self.new_student_id();

        user.id = user_id;
        student.user_id = user_id;
        student.id = student_id;

        self.users.push(user);
        self.students.push(student);

        Ok(student_id)
    }

    pub fn add_user(&mut self, full_name: String, role: Role) -> Result<UserId, String> {
        if role == Role::Student {
            return Err("Студента создавайте через «Новый студент»".into());
        }

        let mut user = User::new(UserId(0), full_name.trim().to_owned(), role)?;
        let user_id = self.new_user_id();
        user.id = user_id;

        self.users.push(user);

        Ok(user_id)
    }

    pub fn add_computer(
        &mut self,
        name: String,
        room: String,
        seats: usize,
    ) -> Result<ComputerId, String> {
        let mut computer = Computer::new(
            ComputerId(0),
            name.trim().to_owned(),
            room.trim().to_owned(),
            seats,
        )?;

        let id = self.new_computer_id();
        computer.id = id;

        let (grid_x, grid_y) = layout::next_free_position(&self.room_layout);
        self.room_layout
            .add_position(ComputerPosition::new(id, grid_x, grid_y))?;
        self.computers.push(computer);

        Ok(id)
    }

    // MARK: Changes

    pub fn toggle_computer(&mut self, id: ComputerId, now: Timestamp) -> Result<(), String> {
        let index = self
            .computer_index(id)
            .ok_or_else(|| "Компьютер не найден".to_string())?;
        let was_online = self.computers[index].availability() == ComputerAvailability::Online;
        let seated = if was_online {
            self.computers[index].students().to_vec()
        } else {
            Vec::new()
        };

        let data = self;
        data.computers[index].toggle(&mut data.students, &mut data.queue)?;

        for student_id in seated {
            if let Some(student) = data.student_mut(student_id) {
                student.set_last_exit(now);
            }
        }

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
        let index = self.computer_index(id).ok_or("Компьютер не найден")?;

        let mut candidate = self.computers[index].clone();
        candidate.update(name, room, seats)?;
        candidate.update_details(details)?;

        self.computers[index] = candidate;
        Ok(())
    }

    pub fn update_student(
        &mut self,
        id: StudentId,
        full_name: String,
        group: String,
        details: Option<StudentDetails>,
    ) -> Result<(), String> {
        let student = self.student_index(id).ok_or("Студент не найден")?;
        let user_id = self.students[student].user_id;
        let user = self.user_index(user_id).ok_or("Пользователь не найден")?;

        let parsed_details = match details {
            Some(details) => {
                let task = parse_task(
                    &details.task_title,
                    details.task_status,
                    &details.task_deadline,
                    &details.task_url,
                )?;
                let repositories = parse_repositories(&details.repositories)?;

                Some((details, task, repositories))
            }
            None => None,
        };

        let mut candidate_user = self.users[user].clone();
        candidate_user.set_full_name(full_name.trim().to_owned())?;

        let mut candidate_student = self.students[student].clone();
        candidate_student.set_group(group.trim().to_owned())?;

        if let Some((details, task, repositories)) = parsed_details {
            candidate_user.set_email(details.email)?;
            candidate_user.set_phone(details.phone)?;

            match task {
                Some(task) => candidate_student.set_task(task)?,
                None => candidate_student.clear_task(),
            }

            candidate_student.set_repositories(repositories)?;
        }

        self.users[user] = candidate_user;
        self.students[student] = candidate_student;

        Ok(())
    }

    // MARK: Notes

    pub fn set_current_user(&mut self, id: UserId) -> Result<(), String> {
        let index = self.user_index(id).ok_or("Пользователь не найден")?;

        if self.users[index].is_archived {
            return Err("Пользователь в архиве".into());
        }

        if self.users[index].role == Role::Student {
            return Err("Студент не может быть автором заметки".into());
        }

        self.current_user = Some(id);
        Ok(())
    }

    fn student_index(&self, id: StudentId) -> Option<usize> {
        self.students
            .binary_search_by_key(&id.0, |student| student.id.0)
            .ok()
    }

    fn computer_index(&self, id: ComputerId) -> Option<usize> {
        self.computers
            .binary_search_by_key(&id.0, |computer| computer.id.0)
            .ok()
    }

    fn user_index(&self, id: UserId) -> Option<usize> {
        self.users
            .binary_search_by_key(&id.0, |user| user.id.0)
            .ok()
    }

    fn note_index(&self, id: MessageId) -> Option<usize> {
        self.notes
            .binary_search_by_key(&id.0, |note| note.id.0)
            .ok()
    }

    pub fn add_note(
        &mut self,
        sent_to: UserId,
        message: String,
        created_at: Timestamp,
    ) -> Result<MessageId, String> {
        let sent_by = self.current_user.ok_or("Текущий пользователь не выбран")?;

        let author_index = self.user_index(sent_by).ok_or("Автор не найден")?;

        if self.users[author_index].is_archived {
            return Err("Автор в архиве".into());
        }

        if self.users[author_index].role == Role::Student {
            return Err("Студент не может быть автором заметки".into());
        }

        let recipient_index = self.user_index(sent_to).ok_or("Получатель не найден")?;

        if self.users[recipient_index].is_archived {
            return Err("Получатель в архиве".into());
        }

        let id = MessageId(
            self.next_note_id
                .max(self.notes.last().map_or(0, |note| note.id.0))
                + 1,
        );
        let note = Note::new(id, sent_by, sent_to, message, created_at)?;

        self.next_note_id = id.0;
        self.notes.push(note);

        Ok(id)
    }

    pub fn edit_note(
        &mut self,
        id: MessageId,
        message: String,
        edited_at: Timestamp,
    ) -> Result<(), String> {
        let index = self.note_index(id).ok_or("Заметка не найдена")?;
        let current_user = self.current_user.ok_or("Текущий пользователь не выбран")?;

        if self.notes[index].sent_by != current_user {
            return Err("Редактировать заметку может только автор".into());
        }

        self.notes[index].edit(message, edited_at)
    }

    pub fn can_edit_note(&self, note: &Note) -> bool {
        self.current_user == Some(note.sent_by)
    }

    pub fn recent_notes(&self, recipient: UserId, limit: usize) -> Vec<&Note> {
        self.notes
            .iter()
            .rev()
            .filter(|note| note.sent_to == recipient)
            .take(limit)
            .collect()
    }

    // MARK: Archive

    pub fn archive_student(&mut self, id: StudentId) -> Result<(), String> {
        let student = self.student_mut(id).ok_or("Студент не найден")?;

        if student.presence_status() != PresenceStatus::Absent {
            return Err("Сначала освободите студента".into());
        }

        student.archive();
        Ok(())
    }

    pub fn restore_student(&mut self, id: StudentId) -> Result<(), String> {
        self.student_mut(id).ok_or("Студент не найден")?.restore();
        Ok(())
    }

    pub fn archive_computer(&mut self, id: ComputerId) -> Result<(), String> {
        let computer = self.computer_mut(id).ok_or("Компьютер не найден")?;

        if !computer.students().is_empty() {
            return Err("Сначала освободите компьютер".into());
        }

        computer.archive();
        Ok(())
    }

    pub fn restore_computer(&mut self, id: ComputerId) -> Result<(), String> {
        self.computer_mut(id)
            .ok_or("Компьютер не найден")?
            .restore();
        Ok(())
    }

    // MARK: Deletion

    pub fn delete_student(&mut self, id: StudentId) -> Result<(), String> {
        let student = self.student(id).ok_or("Студент не найден")?;

        if student.presence_status() != PresenceStatus::Absent {
            return Err("Сначала освободите студента".into());
        }

        let user_id = student.user_id;

        self.students.retain(|student| student.id != id);
        self.queue.retain(|queue| *queue != id);

        let referenced_by_notes = self
            .notes
            .iter()
            .any(|note| note.sent_by == user_id || note.sent_to == user_id);

        if !referenced_by_notes
            && !self
                .students
                .iter()
                .any(|student| student.user_id == user_id)
        {
            self.users.retain(|user| user.id != user_id);
        }

        Ok(())
    }

    pub fn delete_computer(&mut self, id: ComputerId) -> Result<(), String> {
        let computer = self.computer(id).ok_or("Компьютер не найден")?;

        if !computer.students().is_empty() {
            return Err("Сначала освободите компьютер".into());
        }

        self.computers.retain(|computer| computer.id != id);
        self.room_layout.remove_position(id);

        Ok(())
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::note::{MAX_MESSAGE_LEN, MessageId};
    use crate::models::student::{Task, TaskStatus};
    use crate::models::{
        ComputerAvailability, ComputerPosition, Note, PresenceStatus, Role, StudentId, UserId,
    };
    use url::Url;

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
            vec![Url::parse("https://github.com/example/project").unwrap()],
        )
        .unwrap();

        student
            .set_task(Task {
                title: "Реализовать авторизацию".into(),
                redmine_url: Some(Url::parse("https://redmine.example.com/issues/123").unwrap()),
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

        data.users.push(user);
        data.students.push(student);
        data.computers.push(computer);
        data.notes.push(note);

        data.room_layout
            .add_position(ComputerPosition::new(ComputerId::new(5), 3, 4))
            .unwrap();

        data
    }

    #[test]
    fn new_app_data_is_empty() {
        let data = AppData::default();

        assert!(data.users.is_empty());
        assert!(data.students.is_empty());
        assert!(data.computers.is_empty());
        assert!(data.notes.is_empty());
        assert!(data.queue.is_empty());
        assert!(data.room_layout.positions.is_empty());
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

        assert_eq!(loaded.next_user_id, 0);
        assert!(loaded.computers.is_empty());
    }

    #[test]
    fn app_data_preserves_queue_order() {
        let mut data = AppData::default();

        data.queue.push_back(StudentId(10));
        data.queue.push_back(StudentId(20));
        data.queue.push_back(StudentId(30));

        let json = serde_json::to_string(&data).unwrap();

        let loaded: AppData = serde_json::from_str(&json).unwrap();

        assert_eq!(
            loaded.queue,
            VecDeque::from([StudentId(10), StudentId(20), StudentId(30),])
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

        assert_eq!(data.computers[0].students(), [student]);
        assert!(data.queue.is_empty());
        assert_eq!(
            data.students[0].presence_status(),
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
        assert_eq!(data.computers[0].students(), [StudentId::new(10)]);
    }

    #[test]
    fn unassign_from_rejects_wrong_computer_and_changes_nothing() {
        let mut data = sample_data();
        data.computers
            .push(Computer::new(ComputerId::new(6), "PC-06".into(), "101".into(), 2).unwrap());

        assert_eq!(
            data.unassign_from(ComputerId::new(6), StudentId::new(10), now()),
            Err("Студент не за этим компьютером".into())
        );

        assert_eq!(data.computers[0].students(), [StudentId::new(10)]);
        assert_eq!(
            data.students[0].presence_status(),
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
            via_computer.computers[0].students(),
            via_student.computers[0].students()
        );
        assert_eq!(
            via_computer.students[0].presence_status(),
            via_student.students[0].presence_status()
        );
        assert_eq!(via_computer.queue, via_student.queue);
    }

    #[test]
    fn dequeue_clears_waiting_status() {
        let mut data = sample_data();
        let student = StudentId::new(10);

        data.unassign(student, now()).unwrap();
        assert_eq!(data.students[0].presence_status(), PresenceStatus::Waiting);

        data.dequeue(student).unwrap();
        assert_eq!(data.students[0].presence_status(), PresenceStatus::Absent);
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
        data.computers.push(second);

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_missing_user() {
        let mut data = sample_data();
        data.users.clear();

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_overlapping_layout() {
        let mut data = sample_data();
        let second = Computer::new(ComputerId::new(6), "PC-06".into(), "101".into(), 2).unwrap();
        data.computers.push(second);
        data.room_layout
            .positions
            .push(ComputerPosition::new(ComputerId::new(6), 3, 4));

        assert!(data.validate().is_err());
    }

    #[test]
    fn ids_are_unique_and_increasing() {
        let mut data = AppData::default();

        assert_eq!(data.new_student_id(), StudentId(1));
        assert_eq!(data.new_student_id(), StudentId(2));
        assert_eq!(data.new_user_id(), UserId(1));
        assert_eq!(data.new_computer_id(), ComputerId(1));
    }

    #[test]
    fn normalize_layout_adds_positions_for_all_computers() {
        let mut data = AppData::default();

        for id in 1..=2 {
            data.computers.push(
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

        assert_eq!(data.room_layout.positions.len(), 2);

        let first = data
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(1))
            .unwrap();
        let second = data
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
        let before = data.room_layout.positions.clone();

        assert!(!data.normalize_layout().unwrap());

        assert_eq!(data.room_layout.positions, before);
    }

    #[test]
    fn normalize_layout_keeps_existing_positions() {
        let mut data = AppData::default();

        data.computers
            .push(Computer::new(ComputerId::new(1), "PC-1".into(), "101".into(), 1).unwrap());
        data.room_layout
            .add_position(ComputerPosition::new(ComputerId::new(1), 2, 3))
            .unwrap();

        data.computers
            .push(Computer::new(ComputerId::new(2), "PC-2".into(), "101".into(), 1).unwrap());

        assert!(data.normalize_layout().unwrap());

        let first = data
            .room_layout
            .positions
            .iter()
            .find(|position| position.computer_id == ComputerId::new(1))
            .unwrap();
        let second = data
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

        assert_eq!(data.users.len(), 1);
        assert_eq!(data.students.len(), 1);
        assert_eq!(data.students[0].id, id);
        assert_eq!(data.students[0].group, "ИС-21");
        assert_eq!(data.users[0].full_name, "Иван Иванов");
    }

    #[test]
    fn add_student_rejects_empty_group_and_adds_nothing() {
        let mut data = AppData::default();

        assert!(
            data.add_student("Иван Иванов".into(), "   ".into())
                .is_err()
        );
        assert!(data.users.is_empty());
        assert!(data.students.is_empty());
    }

    #[test]
    fn add_computer_creates_computer_and_layout_position() {
        let mut data = AppData::default();

        let id = data
            .add_computer(" PC-01 ".into(), " 101 ".into(), 3)
            .unwrap();

        assert_eq!(data.computers.len(), 1);
        assert_eq!(data.computers[0].id, id);
        assert_eq!(data.computers[0].name, "PC-01");
        assert_eq!(data.computers[0].room, "101");
        assert_eq!(data.room_layout.positions[0].computer_id, id);
    }

    #[test]
    fn add_computer_rejects_zero_seats_and_adds_nothing() {
        let mut data = AppData::default();

        assert!(data.add_computer("PC-01".into(), "101".into(), 0).is_err());
        assert!(data.computers.is_empty());
        assert!(data.room_layout.positions.is_empty());
    }

    #[test]
    fn toggle_computer_returns_students_to_queue() {
        let mut data = sample_data();

        data.toggle_computer(ComputerId::new(5), now()).unwrap();

        assert_eq!(
            data.computers[0].availability(),
            ComputerAvailability::Offline
        );
        assert!(data.computers[0].students().is_empty());
        assert_eq!(data.students[0].presence_status(), PresenceStatus::Waiting);
        assert_eq!(data.queue, VecDeque::from([StudentId::new(10)]));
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

        assert_eq!(data.computers[0].name, "PC-55");
        assert_eq!(data.computers[0].room, "202");
        assert_eq!(data.computers[0].max_student(), 3);
        assert_eq!(
            data.computers[0].description,
            Some(String::from("Описание"))
        );
        assert_eq!(
            data.computers[0].inventory_code,
            Some(String::from("INV-001"))
        );
        assert_eq!(
            data.computers[0].mac,
            Some(String::from("AA:BB:CC:DD:EE:FF"))
        );
        assert_eq!(data.computers[0].ip, Some(String::from("192.168.1.10")));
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

        assert_eq!(data.users[0].full_name, "Пётр Петров");
        assert_eq!(data.students[0].group, "ИС-22");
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

        assert_eq!(data.users[0].full_name, "Иван Иванов");
        assert_eq!(data.students[0].group, "ИС-21");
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

        assert_eq!(data.users[0].email, Some(String::from("petr@example.com")));
        assert_eq!(data.users[0].phone, Some(String::from("+79990000000")));

        let task = data.students[0].task.as_ref().unwrap();
        assert_eq!(task.title, "Новая задача");
        assert_eq!(task.status, TaskStatus::Done);
        assert_eq!(task.deadline, Some(jiff::civil::date(2027, 1, 31)));
        assert_eq!(
            task.redmine_url,
            Some(Url::parse("https://redmine.example.com/issues/7").unwrap())
        );
        assert_eq!(data.students[0].repositories.len(), 2);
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

        assert_eq!(data.users[0].full_name, "Иван Иванов");
        assert_eq!(data.users[0].email, Some(String::from("ivan@example.com")));
        assert_eq!(data.students[0].group, "ИС-21");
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

        assert_eq!(data.users[0].email, None);
        assert!(data.students[0].task.is_none());
        assert!(data.students[0].repositories.is_empty());
    }

    #[test]
    fn assign_sets_last_visit() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.assign(id, ComputerId::new(5), later()).unwrap();

        assert_eq!(data.students[0].last_visit, Some(later()));
    }

    #[test]
    fn unassign_sets_last_exit() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, later()).unwrap();

        assert_eq!(data.students[0].last_exit, Some(later()));
    }

    #[test]
    fn taking_computer_offline_sets_last_exit() {
        let mut data = sample_data();

        data.toggle_computer(ComputerId::new(5), later()).unwrap();

        assert_eq!(data.students[0].last_exit, Some(later()));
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

        assert_eq!(data.new_user_id(), UserId(2));
        assert_eq!(data.new_student_id(), StudentId(11));
        assert_eq!(data.new_computer_id(), ComputerId(6));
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

        assert!(data.students[0].is_archived());
    }

    #[test]
    fn restore_student_clears_archive_flag() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.archive_student(id).unwrap();
        data.restore_student(id).unwrap();

        assert!(!data.students[0].is_archived());
    }

    #[test]
    fn archive_computer_requires_no_seated_students() {
        let mut data = sample_data();
        let id = ComputerId::new(5);

        assert!(data.archive_computer(id).is_err());

        data.unassign(StudentId::new(10), now()).unwrap();
        data.archive_computer(id).unwrap();

        assert!(data.computers[0].is_archived());
    }

    #[test]
    fn restore_computer_clears_archive_flag() {
        let mut data = sample_data();
        let id = ComputerId::new(5);

        data.unassign(StudentId::new(10), now()).unwrap();
        data.archive_computer(id).unwrap();
        data.restore_computer(id).unwrap();

        assert!(!data.computers[0].is_archived());
    }

    #[test]
    fn archive_unknown_ids_fail() {
        let mut data = sample_data();

        assert!(data.archive_student(StudentId::new(99)).is_err());
        assert!(data.restore_student(StudentId::new(99)).is_err());
        assert!(data.archive_computer(ComputerId::new(99)).is_err());
        assert!(data.restore_computer(ComputerId::new(99)).is_err());
    }

    #[test]
    fn delete_student_removes_student_user_and_queue_entry() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.notes.clear();

        data.delete_student(id).unwrap();

        assert!(data.students.is_empty());
        assert!(data.users.is_empty());
        assert!(data.queue.is_empty());
    }

    #[test]
    fn delete_student_requires_absent_status() {
        let mut data = sample_data();
        let id = StudentId::new(10);

        assert!(data.delete_student(id).is_err());

        data.unassign(id, now()).unwrap();
        assert!(data.delete_student(id).is_err());
        assert_eq!(data.students.len(), 1);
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
        data.students.push(other);

        let id = StudentId::new(10);
        data.unassign(id, now()).unwrap();
        data.dequeue(id).unwrap();
        data.delete_student(id).unwrap();

        assert_eq!(data.users.len(), 1);
        assert_eq!(data.students.len(), 1);
    }

    #[test]
    fn delete_computer_removes_computer_and_layout_position() {
        let mut data = sample_data();

        data.unassign(StudentId::new(10), now()).unwrap();
        data.delete_computer(ComputerId::new(5)).unwrap();

        assert!(data.computers.is_empty());
        assert!(data.room_layout.positions.is_empty());
    }

    #[test]
    fn delete_computer_requires_no_seated_students() {
        let mut data = sample_data();

        assert!(data.delete_computer(ComputerId::new(5)).is_err());
        assert_eq!(data.computers.len(), 1);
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
        assert_eq!(data.notes.len(), 2);
        assert_eq!(data.notes[1].sent_by, UserId::new(1));
        assert_eq!(data.notes[1].sent_to, UserId::new(1));

        data.edit_note(id, String::from("Изменено"), later())
            .unwrap();

        assert_eq!(data.notes[1].message, "Изменено");
        assert_eq!(data.notes[1].edited_at, Some(later()));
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
        assert_eq!(data.notes[0].message, "Проверить задание");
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
        data.users[0].is_archived = true;
        assert!(
            data.add_note(UserId::new(1), String::from("Текст"), later())
                .is_err()
        );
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
        let index = data.user_index(recipient).unwrap();
        data.users[index].is_archived = true;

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
        let before = data.next_note_id;

        assert!(
            data.add_note(UserId::new(1), String::new(), later())
                .is_err()
        );

        assert_eq!(data.next_note_id, before);
        assert_eq!(data.notes.len(), 1);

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
        assert_eq!(data.next_user_id, 0);
        assert_eq!(data.next_student_id, 0);

        assert!(
            data.add_computer(String::from("PC-01"), String::from("101"), 0)
                .is_err()
        );
        assert_eq!(data.next_computer_id, 0);
    }

    #[test]
    fn add_user_rejects_student_role() {
        let mut data = AppData::default();

        assert!(
            data.add_user(String::from("Студент"), Role::Student)
                .is_err()
        );
        assert!(data.users.is_empty());
    }

    #[test]
    fn legacy_json_gets_note_counter_from_last_note() {
        let mut value = serde_json::to_value(sample_data()).unwrap();
        value.as_object_mut().unwrap().remove("next_note_id");
        let mut data: AppData = serde_json::from_value(value).unwrap();

        assert_eq!(data.next_note_id, 0);

        data.normalize_note_counter();

        assert_eq!(data.next_note_id, 1);
    }

    #[test]
    fn validation_rejects_unsorted_or_duplicate_note_ids() {
        let mut data = sample_data();
        data.notes.push(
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

        data.notes.pop();
        data.notes.push(
            Note::new(
                MessageId::new(0),
                UserId::new(1),
                UserId::new(1),
                String::from("Раньше"),
                later(),
            )
            .unwrap(),
        );
        assert!(data.validate().is_err());
    }

    #[test]
    fn note_lookup_finds_first_last_and_missing() {
        let mut data = sample_data();
        data.notes.push(
            Note::new(
                MessageId::new(2),
                UserId::new(1),
                UserId::new(1),
                String::from("Вторая"),
                later(),
            )
            .unwrap(),
        );

        assert_eq!(data.note_index(MessageId::new(1)), Some(0));
        assert_eq!(data.note_index(MessageId::new(2)), Some(1));
        assert_eq!(data.note_index(MessageId::new(99)), None);
    }

    #[test]
    fn recent_notes_returns_newest_first_and_caps_at_limit() {
        let mut data = sample_data();

        for id in 2..=60 {
            data.notes.push(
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

        assert!(data.students.is_empty());
        assert_eq!(data.users.len(), 1);
        assert_eq!(data.notes.len(), 1);
    }

    #[test]
    fn validation_rejects_unsorted_user_ids() {
        let mut data = sample_data();
        data.users
            .push(User::new(UserId::new(0), "Акакий Акакиевич".into(), Role::Mentor).unwrap());

        assert!(data.validate().is_err());
    }

    #[test]
    fn validation_rejects_unsorted_student_ids() {
        let mut data = sample_data();
        data.students.push(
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
        data.computers.push(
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
            data.students.push(
                Student::new(
                    StudentId::new(id),
                    UserId::new(1),
                    "ИС-22".into(),
                    Vec::new(),
                )
                .unwrap(),
            );
        }

        assert_eq!(data.student_index(StudentId::new(10)), Some(0));
        assert_eq!(data.student_index(StudentId::new(20)), Some(10));
        assert_eq!(data.student_index(StudentId::new(99)), None);
    }

    #[test]
    fn computer_index_finds_first_last_and_missing() {
        let mut data = sample_data();
        for id in 6..=10 {
            data.computers.push(
                Computer::new(ComputerId::new(id), format!("PC-{id}"), "101".into(), 1).unwrap(),
            );
        }

        assert_eq!(data.computer_index(ComputerId::new(5)), Some(0));
        assert_eq!(data.computer_index(ComputerId::new(10)), Some(5));
        assert_eq!(data.computer_index(ComputerId::new(99)), None);
    }

    #[test]
    fn user_index_finds_first_last_and_missing() {
        let mut data = AppData::default();
        for id in 1..=5 {
            data.users
                .push(User::new(UserId::new(id), "Пётр Петров".into(), Role::Mentor).unwrap());
        }

        assert_eq!(data.user_index(UserId::new(1)), Some(0));
        assert_eq!(data.user_index(UserId::new(5)), Some(4));
        assert_eq!(data.user_index(UserId::new(99)), None);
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
}
