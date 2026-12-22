use serde::{Deserialize, Serialize};

use crate::i18n::tr;
id_type!(UserId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Role {
    Admin,
    Supervisor,
    Mentor,
    Student,
}

impl Role {
    pub fn can_author_notes(self) -> bool {
        matches!(self, Self::Admin | Self::Mentor)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct User {
    pub id: UserId,
    pub full_name: String,
    pub role: Role,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub is_archived: bool,
}

impl User {
    pub fn new(id: UserId, full_name: String, role: Role) -> Result<Self, String> {
        validate_full_name(&full_name)?;

        Ok(Self {
            id,
            full_name,
            role,
            email: None,
            phone: None,
            is_archived: false,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_full_name(&self.full_name)?;

        if let Some(email) = &self.email {
            validate_email(email)?;
        }

        if let Some(phone) = &self.phone {
            validate_phone(phone)?;
        }

        Ok(())
    }

    pub fn set_email(&mut self, email: String) -> Result<(), String> {
        let email = email.trim();

        if email.is_empty() {
            self.email = None;
            return Ok(());
        }

        validate_email(email)?;
        self.email = Some(email.to_owned());
        Ok(())
    }

    pub fn set_phone(&mut self, phone: String) -> Result<(), String> {
        let phone = phone.trim();

        if phone.is_empty() {
            self.phone = None;
            return Ok(());
        }

        validate_phone(phone)?;
        self.phone = Some(phone.to_owned());
        Ok(())
    }

    pub fn set_full_name(&mut self, full_name: String) -> Result<(), String> {
        validate_full_name(&full_name)?;
        self.full_name = full_name;

        Ok(())
    }

    pub fn is_archived(&self) -> bool {
        self.is_archived
    }

    pub fn archive(&mut self) {
        self.is_archived = true;
    }

    pub fn restore(&mut self) {
        self.is_archived = false;
    }
}

fn validate_full_name(full_name: &str) -> Result<(), String> {
    if full_name.trim().is_empty() {
        return Err(tr("ФИО отсутствует. Попробуйте ещё раз").to_owned());
    }

    Ok(())
}

fn validate_email(email: &str) -> Result<(), String> {
    if email.chars().count() > 254 {
        return Err(tr("Адрес электронной почты слишком длинный").into());
    }

    if email.is_empty() || email.chars().any(char::is_whitespace) {
        return Err(tr("Неверный адрес электронной почты").into());
    }

    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();

    if local.is_empty() || domain.is_empty() || parts.next().is_some() {
        return Err(tr("Неверный адрес электронной почты").into());
    }

    Ok(())
}

fn validate_phone(phone: &str) -> Result<(), String> {
    if phone.chars().count() > 32 {
        return Err(tr("Номер телефона слишком длинный").into());
    }

    if phone.is_empty()
        || phone.trim() != phone
        || !phone
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')'))
    {
        return Err(tr("Неверный номер телефона").into());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_id_new_creates_id() {
        let id = UserId::new(67);

        assert_eq!(id.0, 67);
    }

    #[test]
    fn note_author_capability_allows_only_admin_and_mentor() {
        for (role, expected) in [
            (Role::Admin, true),
            (Role::Mentor, true),
            (Role::Supervisor, false),
            (Role::Student, false),
        ] {
            assert_eq!(role.can_author_notes(), expected, "{role:?}");
        }
    }

    #[test]
    fn user_new_creates_active_user() {
        let user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        assert_eq!(user.id, UserId::new(67));
        assert_eq!(user.full_name, "Акакий Акакиевич Башмачкин");
        assert_eq!(user.role, Role::Student);
        assert!(!user.is_archived);
    }

    #[test]
    fn user_new_has_empty_contacts() {
        let user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        assert_eq!(user.email, None);
        assert_eq!(user.phone, None);
    }

    #[test]
    fn user_can_set_contacts() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        user.set_email(String::from("example@gmail.com")).unwrap();
        user.set_phone(String::from("+79999999999")).unwrap();

        assert_eq!(user.email, Some(String::from("example@gmail.com")));
        assert_eq!(user.phone, Some(String::from("+79999999999")));
    }

    #[test]
    fn user_rejects_invalid_email() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        for email in ["plain", "a@b@c", "@example.com", "user@"] {
            assert!(user.set_email(email.into()).is_err());
            assert_eq!(user.email, None);
        }

        let too_long = format!("{}@a", "x".repeat(253));
        assert!(user.set_email(too_long).is_err());
    }

    #[test]
    fn user_email_length_limit_is_254() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        let accepted = format!("{}@a", "x".repeat(252));
        user.set_email(accepted.clone()).unwrap();
        assert_eq!(user.email, Some(accepted));
    }

    #[test]
    fn user_rejects_invalid_phone() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        for phone in ["abc", "123_456", "123456789012345678901234567890123"] {
            assert!(user.set_phone(phone.into()).is_err());
            assert_eq!(user.phone, None);
        }
    }

    #[test]
    fn user_accepts_valid_phone() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_phone(String::from("+7 (999) 000-00-00")).unwrap();
        assert_eq!(user.phone, Some(String::from("+7 (999) 000-00-00")));
    }

    #[test]
    fn user_empty_contacts_clear() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_email(String::from("example@gmail.com")).unwrap();
        user.set_phone(String::from("+79999999999")).unwrap();

        user.set_email(String::new()).unwrap();
        user.set_phone(String::new()).unwrap();

        assert_eq!(user.email, None);
        assert_eq!(user.phone, None);
    }
    #[test]
    fn user_new_rejects_empty_name() {
        let user = User::new(UserId::new(67), String::from(""), Role::Student);

        assert!(user.is_err());

        assert_eq!(user.unwrap_err(), tr("ФИО отсутствует. Попробуйте ещё раз"));
    }

    #[test]
    fn user_new_rejects_whitespace_name() {
        let user = User::new(UserId::new(67), String::from("   "), Role::Student);

        assert!(user.is_err());

        assert_eq!(user.unwrap_err(), tr("ФИО отсутствует. Попробуйте ещё раз"));
    }

    #[test]
    fn user_can_change_full_name() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_full_name(String::from("Иван Иванов")).unwrap();

        assert_eq!(user.full_name, "Иван Иванов");
    }

    #[test]
    fn user_rejects_empty_full_name() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        let result = user.set_full_name(String::new());

        assert!(result.is_err());
        assert_eq!(user.full_name, "Акакий Акакиевич Башмачкин");
    }

    #[test]
    fn user_rejects_whitespace_full_name() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        let result = user.set_full_name(String::from("   "));

        assert!(result.is_err());
        assert_eq!(user.full_name, "Акакий Акакиевич Башмачкин");
    }

    #[test]
    fn user_can_replace_email() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_email(String::from("old@example.com")).unwrap();
        user.set_email(String::from("new@example.com")).unwrap();

        assert_eq!(user.email, Some(String::from("new@example.com")));
    }

    #[test]
    fn user_can_replace_phone() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_phone(String::from("+79991111111")).unwrap();
        user.set_phone(String::from("+79992222222")).unwrap();

        assert_eq!(user.phone, Some(String::from("+79992222222")));
    }

    #[test]
    fn user_can_change_full_name_multiple_times() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_full_name(String::from("Иван Иванов")).unwrap();
        user.set_full_name(String::from("Пётр Петров")).unwrap();

        assert_eq!(user.full_name, "Пётр Петров");
    }

    #[test]
    fn user_keeps_id_after_modifications() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_full_name(String::from("Иван Иванов")).unwrap();
        user.set_email(String::from("ivan@example.com")).unwrap();
        user.set_phone(String::from("+79999999999")).unwrap();
        user.role = Role::Mentor;
        user.is_archived = true;

        assert_eq!(user.id, UserId::new(67));
    }

    #[test]
    fn user_can_be_archived_and_restored() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Mentor,
        )
        .unwrap();

        assert!(!user.is_archived());

        user.archive();
        assert!(user.is_archived());

        user.restore();
        assert!(!user.is_archived());
    }
}
