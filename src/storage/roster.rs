use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, trf};
use crate::models::student::{parse_repositories, parse_task};
use crate::models::{PresenceStatus, Role, Student, StudentDetails, StudentId, User, UserId};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Roster {
    pub(super) users: Vec<User>,
    pub(super) students: Vec<Student>,
    pub(super) next_user_id: u64,
    pub(super) next_student_id: u64,
}

impl Roster {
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

    // MARK: Lookup

    pub(crate) fn student_index(&self, id: StudentId) -> Option<usize> {
        self.students
            .binary_search_by_key(&id.0, |student| student.id.0)
            .ok()
    }

    pub(crate) fn user_index(&self, id: UserId) -> Option<usize> {
        self.users
            .binary_search_by_key(&id.0, |user| user.id.0)
            .ok()
    }

    pub fn users(&self) -> &[User] {
        &self.users
    }

    pub fn student(&self, id: StudentId) -> Option<&Student> {
        self.student_index(id).map(|index| &self.students[index])
    }

    pub fn students(&self) -> &[Student] {
        &self.students
    }

    pub fn student_mut(&mut self, id: StudentId) -> Option<&mut Student> {
        self.student_index(id)
            .map(|index| &mut self.students[index])
    }

    #[cfg(test)]
    pub fn user(&self, id: UserId) -> Option<&User> {
        self.user_index(id).map(|index| &self.users[index])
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

    pub fn validate(&self) -> Result<(), String> {
        let user_ids: HashSet<UserId> = self.users.iter().map(|user| user.id).collect();

        if user_ids.len() != self.users.len() {
            return Err(tr("Пользователи с одинаковым id").to_owned());
        }

        for pair in self.users.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(tr("Пользователи с невозрастающим id").to_owned());
            }
        }

        let student_ids: HashSet<StudentId> =
            self.students.iter().map(|student| student.id).collect();

        if student_ids.len() != self.students.len() {
            return Err(tr("Студенты с одинаковым id").to_owned());
        }

        for pair in self.students.windows(2) {
            if pair[0].id.0 >= pair[1].id.0 {
                return Err(tr("Студенты с невозрастающим id").to_owned());
            }
        }

        for student in &self.students {
            if !user_ids.contains(&student.user_id) {
                #[rustfmt::skip]
                return Err(trf("У студента {0} нет пользователя", &[
                    &student.id.0.to_string(),
                ]));
            }

            if student
                .task()
                .as_ref()
                .is_some_and(|task| task.title.trim().is_empty())
            {
                #[rustfmt::skip]
                return Err(trf("У студента {0} пустое задание", &[
                    &student.id.0.to_string(),
                ]));
            }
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
            return Err(tr("Студента создавайте через «Новый студент»").into());
        }

        let mut user = User::new(UserId(0), full_name.trim().to_owned(), role)?;
        let user_id = self.new_user_id();
        user.id = user_id;

        self.users.push(user);

        Ok(user_id)
    }

    // MARK: Changes

    pub fn update_student(
        &mut self,
        id: StudentId,
        full_name: String,
        group: String,
        details: Option<StudentDetails>,
    ) -> Result<(), String> {
        let student = self.student_index(id).ok_or(tr("Студент не найден"))?;
        let user_id = self.students[student].user_id;
        let user = self
            .user_index(user_id)
            .ok_or(tr("Пользователь не найден"))?;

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

    // MARK: Archive

    pub fn archive_student(&mut self, id: StudentId) -> Result<(), String> {
        let student = self.student_mut(id).ok_or(tr("Студент не найден"))?;

        if student.presence_status() != PresenceStatus::Absent {
            return Err(tr("Сначала освободите студента").into());
        }

        student.archive();
        Ok(())
    }

    pub fn restore_student(&mut self, id: StudentId) -> Result<(), String> {
        self.student_mut(id)
            .ok_or(tr("Студент не найден"))?
            .restore();
        Ok(())
    }

    // MARK: Deletion

    pub fn remove_student(&mut self, id: StudentId) -> Result<UserId, String> {
        let student = self.student(id).ok_or(tr("Студент не найден"))?;

        if student.presence_status() != PresenceStatus::Absent {
            return Err(tr("Сначала освободите студента").into());
        }

        let user_id = student.user_id;
        self.students.retain(|student| student.id != id);

        Ok(user_id)
    }

    pub fn has_students_of(&self, user_id: UserId) -> bool {
        self.students
            .iter()
            .any(|student| student.user_id == user_id)
    }

    pub fn remove_user(&mut self, id: UserId) {
        self.users.retain(|user| user.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_roster() -> Roster {
        let mut roster = Roster::default();

        roster.add_user("Иван Иванов".into(), Role::Mentor).unwrap();
        roster
            .add_student("Пётр Петров".into(), "ИС-21".into())
            .unwrap();
        roster
            .add_student("Анна Сидорова".into(), "ИС-22".into())
            .unwrap();

        roster
    }

    #[test]
    fn add_user_numbers_ids_in_order() {
        let mut roster = Roster::default();

        let first = roster.add_user("Иван Иванов".into(), Role::Mentor).unwrap();
        let second = roster
            .add_user("Мария Петрова".into(), Role::Admin)
            .unwrap();

        assert_eq!(first, UserId(1));
        assert_eq!(second, UserId(2));
        assert_eq!(roster.user(first).unwrap().full_name, "Иван Иванов");
        assert_eq!(roster.user(second).unwrap().full_name, "Мария Петрова");
        assert_eq!(roster.user_index(second), Some(1));
    }

    #[test]
    fn add_student_creates_linked_user_and_numbers_ids() {
        let roster = make_roster();

        assert_eq!(roster.students[0].id, StudentId(1));
        assert_eq!(roster.students[0].user_id, UserId(2));
        assert_eq!(roster.students[1].id, StudentId(2));
        assert_eq!(roster.students[1].user_id, UserId(3));

        let names = roster.student_names();
        assert_eq!(names[&StudentId(1)], "Пётр Петров");
        assert_eq!(names[&StudentId(2)], "Анна Сидорова");
    }

    #[test]
    fn lookup_finds_first_last_and_missing() {
        let roster = make_roster();

        assert_eq!(roster.student_index(StudentId(1)), Some(0));
        assert_eq!(roster.student_index(StudentId(2)), Some(1));
        assert_eq!(roster.student_index(StudentId(99)), None);
        assert_eq!(roster.user_index(UserId(1)), Some(0));
        assert_eq!(roster.user_index(UserId(3)), Some(2));
        assert_eq!(roster.user_index(UserId(99)), None);
    }

    #[test]
    fn update_student_renames_user_and_group() {
        let mut roster = make_roster();

        roster
            .update_student(StudentId(1), "Пётр Сидоров".into(), "ИС-23".into(), None)
            .unwrap();

        assert_eq!(roster.user(UserId(2)).unwrap().full_name, "Пётр Сидоров");
        assert_eq!(roster.student(StudentId(1)).unwrap().group(), "ИС-23");
    }

    #[test]
    fn remove_student_returns_user_and_requires_absent() {
        let mut roster = make_roster();
        let student = roster.student_mut(StudentId(1)).unwrap();

        student.join_queue();

        assert!(roster.remove_student(StudentId(1)).is_err());

        roster.student_mut(StudentId(1)).unwrap().leave();

        assert_eq!(roster.remove_student(StudentId(1)).unwrap(), UserId(2));
        assert!(roster.student(StudentId(1)).is_none());
    }

    #[test]
    fn remove_user_deletes_only_that_user() {
        let mut roster = make_roster();

        roster.remove_user(UserId(1));

        assert!(roster.user(UserId(1)).is_none());
        assert!(roster.has_students_of(UserId(2)));
    }
}
