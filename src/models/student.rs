use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::UserId;

use crate::i18n::{tr, trf};

id_type!(StudentId);

const MAX_REPOSITORIES: usize = 20;
const MAX_LINE_LEN: usize = 2_048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PresenceStatus {
    Absent,
    Waiting,
    AtComputer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TaskStatus {
    NotStarted,
    InProgress,
    Done,
}

impl PresenceStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Absent => tr("Нет"),
            Self::Waiting => tr("В очереди"),
            Self::AtComputer => tr("За компьютером"),
        }
    }
}

impl TaskStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotStarted => tr("Не начато"),
            Self::InProgress => tr("В работе"),
            Self::Done => tr("Готово"),
        }
    }
}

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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Task {
    pub title: String,
    pub redmine_url: Option<String>,
    pub status: TaskStatus,
    pub deadline: Option<Date>,
}

impl Task {
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err(tr("Название задания не может быть пустым").to_owned());
        }

        if let Some(url) = &self.redmine_url
            && !url.starts_with("http://")
            && !url.starts_with("https://")
        {
            return Err(tr("Ссылка должна быть http или https").to_owned());
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Student {
    pub id: StudentId,
    pub user_id: UserId,
    group: String,
    presence_status: PresenceStatus,
    task: Option<Task>,
    repositories: Vec<String>,
    last_visit: Option<Timestamp>,
    last_exit: Option<Timestamp>,
    is_archived: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudentStatus {
    Absent,
    Waiting,
    AtComputer,
    Working,
}

impl StudentStatus {
    pub const ALL: [Self; 4] = [Self::Absent, Self::Waiting, Self::AtComputer, Self::Working];

    pub fn label(self) -> &'static str {
        match self {
            Self::Absent => PresenceStatus::Absent.label(),
            Self::Waiting => PresenceStatus::Waiting.label(),
            Self::AtComputer => PresenceStatus::AtComputer.label(),
            Self::Working => tr("Выполняет задание"),
        }
    }

    pub fn in_class(self) -> bool {
        !matches!(self, Self::Absent)
    }
}

impl From<PresenceStatus> for StudentStatus {
    fn from(status: PresenceStatus) -> Self {
        match status {
            PresenceStatus::Absent => Self::Absent,
            PresenceStatus::Waiting => Self::Waiting,
            PresenceStatus::AtComputer => Self::AtComputer,
        }
    }
}

impl Student {
    pub fn new(
        id: StudentId,
        user_id: UserId,
        group: String,
        repositories: Vec<String>,
    ) -> Result<Self, String> {
        validate_group(&group)?;
        validate_repositories(&repositories)?;

        Ok(Self {
            id,
            user_id,
            group,
            presence_status: PresenceStatus::Absent,
            task: None,
            repositories,
            last_visit: None,
            last_exit: None,
            is_archived: false,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_group(&self.group)?;

        if let Some(task) = &self.task {
            task.validate()?;
        }

        validate_repositories(&self.repositories)?;
        Ok(())
    }

    pub fn set_group(&mut self, group: String) -> Result<(), String> {
        validate_group(&group)?;
        self.group = group;

        Ok(())
    }

    pub fn presence_status(&self) -> PresenceStatus {
        self.presence_status
    }

    pub fn group(&self) -> &str {
        &self.group
    }

    pub fn task(&self) -> Option<&Task> {
        self.task.as_ref()
    }

    pub fn repositories(&self) -> &[String] {
        &self.repositories
    }

    pub fn last_visit(&self) -> Option<Timestamp> {
        self.last_visit
    }

    pub fn last_exit(&self) -> Option<Timestamp> {
        self.last_exit
    }

    pub fn is_archived(&self) -> bool {
        self.is_archived
    }

    pub fn occupy(&mut self) {
        self.presence_status = PresenceStatus::AtComputer;
    }

    pub fn join_queue(&mut self) {
        self.presence_status = PresenceStatus::Waiting;
    }

    pub fn leave(&mut self) {
        self.presence_status = PresenceStatus::Absent;
    }

    pub fn set_task(&mut self, task: Task) -> Result<(), String> {
        task.validate()?;
        self.task = Some(task);
        Ok(())
    }

    pub fn clear_task(&mut self) {
        self.task = None;
    }

    pub fn set_repositories(&mut self, repositories: Vec<String>) -> Result<(), String> {
        validate_repositories(&repositories)?;
        self.repositories = repositories;
        Ok(())
    }

    pub fn set_last_visit(&mut self, last_visit: Timestamp) {
        self.last_visit = Some(last_visit)
    }

    pub fn set_last_exit(&mut self, last_exit: Timestamp) {
        self.last_exit = Some(last_exit)
    }

    pub fn archive(&mut self) {
        self.is_archived = true;
    }

    pub fn restore(&mut self) {
        self.is_archived = false;
    }

    pub fn status(&self) -> StudentStatus {
        if self.presence_status == PresenceStatus::AtComputer
            && self
                .task
                .as_ref()
                .is_some_and(|task| task.status == TaskStatus::InProgress)
        {
            StudentStatus::Working
        } else {
            self.presence_status.into()
        }
    }
}

pub fn parse_task(
    title: &str,
    status: TaskStatus,
    deadline_text: &str,
    url_text: &str,
) -> Result<Option<Task>, String> {
    let title = title.trim();
    let deadline_text = deadline_text.trim();
    let url_text = url_text.trim();

    if title.is_empty()
        && deadline_text.is_empty()
        && url_text.is_empty()
        && status == TaskStatus::NotStarted
    {
        return Ok(None);
    }

    if title.is_empty() {
        return Err(tr("Название задания не может быть пустым").to_owned());
    }

    let deadline = if deadline_text.is_empty() {
        None
    } else {
        Some(
            Date::strptime("%Y-%m-%d", deadline_text)
                .map_err(|_| tr("Неверная дата дедлайна").to_owned())?,
        )
    };

    let redmine_url = if url_text.is_empty() {
        None
    } else {
        if !url_text.contains("://") {
            return Err(tr("Неверная ссылка").to_owned());
        }
        Some(url_text.to_owned())
    };

    let task = Task {
        title: title.to_owned(),
        redmine_url,
        status,
        deadline,
    };
    task.validate()?;

    Ok(Some(task))
}

pub fn parse_repositories(text: &str) -> Result<Vec<String>, String> {
    let mut repositories = Vec::new();
    let mut seen = HashSet::new();

    for line in text.lines() {
        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        validate_repository_length(line)?;
        validate_repository_limit(repositories.len() + 1)?;

        if !seen.insert(line.to_owned()) {
            return Err(tr("Список содержит повторяющиеся репозитории").to_owned());
        }

        validate_repository_scheme(line, line)?;
        repositories.push(line.to_owned());
    }

    Ok(repositories)
}

fn validate_group(group: &str) -> Result<(), String> {
    if group.trim().is_empty() {
        return Err(tr("Группа отсутствует. Попробуйте ещё раз").to_owned());
    }

    Ok(())
}

fn validate_repository_length(text: &str) -> Result<(), String> {
    if text.chars().count() > MAX_LINE_LEN {
        return Err(trf("Слишком длинная ссылка: {0}", &[text]));
    }

    Ok(())
}

fn validate_repository_limit(count: usize) -> Result<(), String> {
    if count > MAX_REPOSITORIES {
        return Err(tr("Слишком много репозиториев").to_owned());
    }

    Ok(())
}

fn validate_repository_scheme(repository: &str, display: &str) -> Result<(), String> {
    let scheme = repository.split("://").next();
    if !matches!(scheme, Some("http" | "https" | "ssh" | "git")) {
        return Err(trf("Недопустимая схема ссылки: {0}", &[display]));
    }

    Ok(())
}

fn validate_repository(repository: &str) -> Result<(), String> {
    validate_repository_length(repository)?;

    if !repository.contains("://") {
        return Err(trf("Неверная ссылка: {0}", &[repository]));
    }

    validate_repository_scheme(repository, repository)
}

fn validate_repositories(repositories: &[String]) -> Result<(), String> {
    validate_repository_limit(repositories.len())?;

    for repository in repositories {
        validate_repository(repository)?;
    }

    if has_duplicate_repositories(repositories) {
        return Err(tr("Список содержит повторяющиеся репозитории").to_owned());
    }

    Ok(())
}

fn has_duplicate_repositories(repositories: &[String]) -> bool {
    let mut seen = HashSet::new();
    repositories.iter().any(|repo| !seen.insert(repo))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timestamp(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn create_student() -> Student {
        Student::new(
            StudentId::new(1),
            UserId::new(2),
            String::from("ИС-21"),
            Vec::new(),
        )
        .unwrap()
    }

    fn github_url() -> String {
        String::from("https://github.com/example/project")
    }

    fn gitlab_url() -> String {
        String::from("https://gitlab.com/example/project")
    }

    fn codeberg_url() -> String {
        String::from("https://codeberg.org/example/project")
    }

    fn create_task() -> Task {
        Task {
            title: String::from("Реализовать авторизацию"),
            redmine_url: Some(String::from("https://redmine.example.com/issues/123")),
            status: TaskStatus::NotStarted,
            deadline: Some(jiff::civil::date(2026, 12, 31)),
        }
    }

    #[test]
    fn parse_task_fully_empty_form_gives_none() {
        assert!(
            parse_task("   ", TaskStatus::NotStarted, "  ", "")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn parse_task_parses_title_only() {
        let task = parse_task("  Задача  ", TaskStatus::InProgress, "", "  ")
            .unwrap()
            .unwrap();

        assert_eq!(task.title, "Задача");
        assert_eq!(task.status, TaskStatus::InProgress);
        assert!(task.redmine_url.is_none());
        assert!(task.deadline.is_none());
    }

    #[test]
    fn parse_task_parses_all_fields() {
        let task = parse_task(
            "Задача",
            TaskStatus::Done,
            "2026-12-31",
            " https://redmine.example.com/issues/1 ",
        )
        .unwrap()
        .unwrap();

        assert_eq!(task.deadline, Some(jiff::civil::date(2026, 12, 31)));
        assert_eq!(
            task.redmine_url,
            Some(String::from("https://redmine.example.com/issues/1"))
        );
    }

    #[test]
    fn parse_task_rejects_missing_title_when_other_fields_are_filled() {
        assert!(parse_task("  ", TaskStatus::NotStarted, "2026-12-31", "").is_err());
        assert!(parse_task("  ", TaskStatus::NotStarted, "", "https://example.com").is_err());
        assert!(parse_task("  ", TaskStatus::InProgress, "", "").is_err());
    }

    #[test]
    fn parse_task_rejects_invalid_deadline_and_url() {
        assert!(parse_task("Задача", TaskStatus::NotStarted, "31.12.2026", "").is_err());
        assert!(parse_task("Задача", TaskStatus::NotStarted, "31/12/2026", "").is_err());
        assert!(parse_task("Задача", TaskStatus::NotStarted, "", "not a url").is_err());
    }

    #[test]
    fn parse_task_accepts_only_http_and_https_urls() {
        assert!(parse_task("Задача", TaskStatus::NotStarted, "", "http://example.com").is_ok());
        assert!(parse_task("Задача", TaskStatus::NotStarted, "", "https://example.com").is_ok());
        assert!(parse_task("Задача", TaskStatus::NotStarted, "", "ftp://example.com").is_err());
        assert!(parse_task("Задача", TaskStatus::NotStarted, "", "ssh://example.com").is_err());
    }

    #[test]
    fn parse_repositories_skips_empty_lines_and_trims() {
        let repositories = parse_repositories(
            "\n  https://github.com/example/project  \n\n https://gitlab.com/example/project \n ",
        )
        .unwrap();

        assert_eq!(repositories, vec![github_url(), gitlab_url()]);
    }

    #[test]
    fn parse_repositories_accepts_allowed_schemes() {
        let repositories = parse_repositories(
            "http://example.com/a\nhttps://example.com/b\nssh://git@example.com/c.git\ngit://example.com/d.git",
        )
        .unwrap();

        assert_eq!(repositories.len(), 4);
    }

    #[test]
    fn parse_repositories_rejects_other_schemes() {
        assert!(parse_repositories("ftp://example.com/a").is_err());
    }

    #[test]
    fn parse_repositories_rejects_invalid_url() {
        assert!(parse_repositories("https://github.com/example/project\nnot a url").is_err());
    }

    #[test]
    fn parse_repositories_rejects_duplicates() {
        assert!(
            parse_repositories(
                "https://github.com/example/project\nhttps://github.com/example/project"
            )
            .is_err()
        );
    }

    #[test]
    fn parse_repositories_allows_20_lines_and_rejects_21() {
        let twenty = (0..20)
            .map(|index| format!("https://example.com/{index}"))
            .collect::<Vec<_>>()
            .join("\n");
        let twenty_one = (0..21)
            .map(|index| format!("https://example.com/{index}"))
            .collect::<Vec<_>>()
            .join("\n");

        assert_eq!(parse_repositories(&twenty).unwrap().len(), 20);
        assert!(parse_repositories(&twenty_one).is_err());
    }

    #[test]
    fn parse_repositories_allows_2048_chars_and_rejects_2049() {
        let prefix = "https://example.com/";
        let accepted = format!("{prefix}{}", "a".repeat(2_048 - prefix.len()));
        let rejected = format!("{prefix}{}", "a".repeat(2_049 - prefix.len()));

        assert_eq!(accepted.chars().count(), 2_048);
        assert_eq!(rejected.chars().count(), 2_049);
        assert!(parse_repositories(&accepted).is_ok());
        assert!(parse_repositories(&rejected).is_err());
    }

    #[test]
    fn parse_repositories_empty_text_gives_empty_list() {
        assert!(parse_repositories(" \n  \n").unwrap().is_empty());
    }

    #[test]
    fn student_new_creates_student() {
        let student = create_student();

        assert_eq!(student.id, StudentId::new(1));
        assert_eq!(student.user_id, UserId::new(2));
        assert_eq!(student.group, "ИС-21");
    }

    #[test]
    fn student_new_sets_absent_status() {
        let student = create_student();

        assert_eq!(student.presence_status, PresenceStatus::Absent);
    }

    #[test]
    fn student_new_initializes_optional_fields() {
        let student = create_student();

        assert!(student.task.is_none());
        assert!(student.last_visit.is_none());
        assert!(student.last_exit.is_none());
    }

    #[test]
    fn student_new_initializes_archive_status() {
        let student = create_student();

        assert!(!student.is_archived);
    }

    #[test]
    fn student_new_accepts_empty_repositories() {
        let student = create_student();

        assert!(student.repositories.is_empty());
    }

    #[test]
    fn student_new_accepts_initial_repositories() {
        let repositories = vec![github_url(), gitlab_url()];

        let student = Student::new(
            StudentId::new(1),
            UserId::new(2),
            String::from("ИС-21"),
            repositories.clone(),
        )
        .unwrap();

        assert_eq!(student.repositories, repositories);
    }

    #[test]
    fn student_new_rejects_empty_group() {
        let result = Student::new(StudentId::new(1), UserId::new(2), String::new(), Vec::new());

        assert!(result.is_err());
    }

    #[test]
    fn student_new_rejects_whitespace_group() {
        let result = Student::new(
            StudentId::new(1),
            UserId::new(2),
            String::from("   "),
            Vec::new(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn student_new_rejects_duplicate_repositories() {
        let repository = github_url();

        let result = Student::new(
            StudentId::new(1),
            UserId::new(2),
            String::from("ИС-21"),
            vec![repository.clone(), repository],
        );

        assert!(result.is_err());
    }

    #[test]
    fn student_set_task_rejects_empty_title() {
        let mut student = create_student();
        let task = Task {
            title: String::from("   "),
            redmine_url: None,
            status: TaskStatus::NotStarted,
            deadline: None,
        };

        assert!(student.set_task(task).is_err());
        assert!(student.task.is_none());
    }

    #[test]
    fn student_can_change_group() {
        let mut student = create_student();

        assert!(student.set_group(String::from("ИС-22")).is_ok());
        assert_eq!(student.group, "ИС-22");
    }

    #[test]
    fn student_set_group_rejects_empty_value() {
        let mut student = create_student();

        assert!(student.set_group(String::new()).is_err());
        assert_eq!(student.group, "ИС-21");
    }

    #[test]
    fn student_set_group_rejects_whitespace_value() {
        let mut student = create_student();

        assert!(student.set_group(String::from("   ")).is_err());
        assert_eq!(student.group, "ИС-21");
    }

    #[test]
    fn student_can_change_presence_status() {
        let mut student = create_student();

        student.join_queue();

        assert_eq!(student.presence_status(), PresenceStatus::Waiting);
    }

    #[test]
    fn student_can_change_presence_status_multiple_times() {
        let mut student = create_student();

        student.join_queue();
        assert_eq!(student.presence_status(), PresenceStatus::Waiting);

        student.occupy();
        assert_eq!(student.presence_status(), PresenceStatus::AtComputer);

        student.leave();
        assert_eq!(student.presence_status(), PresenceStatus::Absent);
    }

    #[test]
    fn student_can_set_task() {
        let mut student = create_student();
        let task = create_task();

        student.set_task(task.clone()).unwrap();

        assert!(student.task.is_some());
        assert_eq!(student.task.as_ref().unwrap().title, task.title,);
    }

    #[test]
    fn student_can_replace_task() {
        let mut student = create_student();

        student.set_task(create_task()).unwrap();

        let new_task = Task {
            title: String::from("Исправить ошибки"),
            redmine_url: None,
            status: TaskStatus::InProgress,
            deadline: None,
        };

        student.set_task(new_task.clone()).unwrap();

        let current_task = student.task.as_ref().unwrap();

        assert_eq!(current_task.title, new_task.title);
        assert_eq!(current_task.status, TaskStatus::InProgress);
        assert!(current_task.redmine_url.is_none());
        assert!(current_task.deadline.is_none());
    }

    #[test]
    fn student_can_clear_task() {
        let mut student = create_student();

        student.set_task(create_task()).unwrap();
        student.clear_task();

        assert!(student.task.is_none());
    }

    #[test]
    fn student_can_clear_missing_task() {
        let mut student = create_student();

        student.clear_task();

        assert!(student.task.is_none());
    }

    #[test]
    fn student_can_set_last_visit() {
        let mut student = create_student();

        let visit = timestamp("2026-11-24T09:30:00Z");

        student.set_last_visit(visit);

        assert_eq!(student.last_visit, Some(visit));
    }

    #[test]
    fn student_can_update_last_visit() {
        let mut student = create_student();

        let first_visit = timestamp("2026-11-24T09:30:00Z");

        let second_visit = timestamp("2026-11-25T10:00:00Z");

        student.set_last_visit(first_visit);
        student.set_last_visit(second_visit);

        assert_eq!(student.last_visit, Some(second_visit));
    }

    #[test]
    fn student_can_set_last_exit() {
        let mut student = create_student();

        let exit = timestamp("2026-11-24T15:45:00Z");

        student.set_last_exit(exit);

        assert_eq!(student.last_exit, Some(exit));
    }

    #[test]
    fn student_can_update_last_exit() {
        let mut student = create_student();

        let first_exit = timestamp("2026-11-24T15:45:00Z");

        let second_exit = timestamp("2026-11-25T16:30:00Z");

        student.set_last_exit(first_exit);
        student.set_last_exit(second_exit);

        assert_eq!(student.last_exit, Some(second_exit));
    }

    #[test]
    fn student_can_be_archived() {
        let mut student = create_student();

        student.archive();

        assert!(student.is_archived);
    }

    #[test]
    fn student_can_be_restored() {
        let mut student = create_student();

        student.archive();
        student.restore();

        assert!(!student.is_archived);
    }

    #[test]
    fn student_can_be_archived_multiple_times() {
        let mut student = create_student();

        student.archive();
        student.archive();

        assert!(student.is_archived);
    }

    #[test]
    fn student_can_be_restored_multiple_times() {
        let mut student = create_student();

        student.restore();
        student.restore();

        assert!(!student.is_archived);
    }

    #[test]
    fn restoring_student_does_not_clear_his_data() {
        let mut student = create_student();

        let repository = github_url();

        let visit = timestamp("2026-11-24T09:30:00Z");

        student.set_repositories(vec![repository.clone()]).unwrap();
        student.set_task(create_task()).unwrap();
        student.set_last_visit(visit);

        student.archive();
        student.restore();

        assert_eq!(student.repositories, vec![repository]);
        assert!(student.task.is_some());
        assert_eq!(student.last_visit, Some(visit));
    }

    #[test]
    fn student_can_replace_repositories() {
        let mut student = create_student();

        student.set_repositories(vec![github_url()]).unwrap();

        let new_repositories = vec![gitlab_url(), codeberg_url()];

        assert!(student.set_repositories(new_repositories.clone()).is_ok());

        assert_eq!(student.repositories, new_repositories);
    }

    #[test]
    fn student_can_replace_repositories_with_empty_list() {
        let mut student = create_student();

        student.set_repositories(vec![github_url()]).unwrap();

        assert!(student.set_repositories(Vec::new()).is_ok());
        assert!(student.repositories.is_empty());
    }

    #[test]
    fn student_rejects_duplicate_repositories_in_replacement() {
        let mut student = create_student();

        let original = github_url();
        student.set_repositories(vec![original.clone()]).unwrap();

        let duplicate = gitlab_url();

        let result = student.set_repositories(vec![duplicate.clone(), duplicate]);

        assert!(result.is_err());
        assert_eq!(student.repositories, vec![original]);
    }

    #[test]
    fn student_status_is_working_while_task_in_progress_at_computer() {
        let mut student = create_student();

        student.occupy();
        assert_eq!(student.status(), StudentStatus::AtComputer);

        student
            .set_task(Task {
                title: "Задача".into(),
                redmine_url: None,
                status: TaskStatus::InProgress,
                deadline: None,
            })
            .unwrap();
        assert_eq!(student.status(), StudentStatus::Working);

        student.leave();
        assert_eq!(student.status(), StudentStatus::Absent);
    }
}
