use serde::{Deserialize, Serialize};

id_type!(UserId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Role {
    Admin,
    Supervisor,
    Mentor,
    Student,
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
        if full_name.trim().is_empty() {
            return Err(String::from("ФИО отсутствует. Попробуйте ещё раз"));
        }

        Ok(Self {
            id,
            full_name,
            role,
            email: None,
            phone: None,
            is_archived: false,
        })
    }

    pub fn set_email(&mut self, email: String) -> Result<(), String> {
        let email = email.trim();

        if email.is_empty() {
            self.email = None;
            return Ok(());
        }

        if email.chars().count() > 254 {
            return Err("Адрес электронной почты слишком длинный".into());
        }

        let mut parts = email.split('@');
        let local = parts.next().unwrap_or_default();
        let domain = parts.next().unwrap_or_default();

        if local.is_empty() || domain.is_empty() || parts.next().is_some() {
            return Err("Неверный адрес электронной почты".into());
        }

        self.email = Some(email.to_owned());
        Ok(())
    }

    pub fn set_phone(&mut self, phone: String) -> Result<(), String> {
        let phone = phone.trim();

        if phone.is_empty() {
            self.phone = None;
            return Ok(());
        }

        if phone.chars().count() > 32 {
            return Err("Номер телефона слишком длинный".into());
        }

        if !phone
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')'))
        {
            return Err("Неверный номер телефона".into());
        }

        self.phone = Some(phone.to_owned());
        Ok(())
    }

    pub fn clear_email(&mut self) {
        self.email = None;
    }

    pub fn clear_phone(&mut self) {
        self.phone = None;
    }

    pub fn set_role(&mut self, role: Role) {
        self.role = role;
    }

    pub fn archive(&mut self) {
        self.is_archived = true;
    }

    pub fn restore(&mut self) {
        self.is_archived = false;
    }

    pub fn set_full_name(&mut self, full_name: String) -> Result<(), String> {
        if full_name.trim().is_empty() {
            return Err(String::from("ФИО отсутствует. Попробуйте ещё раз"));
        }

        self.full_name = full_name;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::models::Role::Mentor;

    use super::*;

    #[test]
    fn user_id_new_creates_id() {
        let id = UserId::new(67);

        assert_eq!(id.0, 67);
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
    fn user_can_clear_contacts() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        user.set_email(String::from("example@gmail.com")).unwrap();
        user.set_phone(String::from("+79999999999")).unwrap();
        user.clear_email();
        user.clear_phone();

        assert_eq!(user.email, None);
        assert_eq!(user.phone, None);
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
    fn user_can_change_role() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        user.set_role(Mentor);

        assert_eq!(user.role, Role::Mentor);
    }

    #[test]
    fn user_can_be_archived() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        user.archive();

        assert!(user.is_archived);
    }

    #[test]
    fn user_can_be_restored() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();
        user.archive();
        user.restore();

        assert!(!user.is_archived);
    }

    #[test]
    fn user_new_rejects_empty_name() {
        let user = User::new(UserId::new(67), String::from(""), Role::Student);

        assert!(user.is_err());

        assert_eq!(user.unwrap_err(), "ФИО отсутствует. Попробуйте ещё раз")
    }

    #[test]
    fn user_new_rejects_whitespace_name() {
        let user = User::new(UserId::new(67), String::from("   "), Role::Student);

        assert!(user.is_err());

        assert_eq!(user.unwrap_err(), "ФИО отсутствует. Попробуйте ещё раз")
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
    fn user_can_be_archived_multiple_times() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.archive();
        user.archive();

        assert!(user.is_archived);
    }

    #[test]
    fn user_can_be_restored_multiple_times() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.archive();
        user.restore();
        user.restore();

        assert!(!user.is_archived);
    }

    #[test]
    fn user_can_be_archived_after_restoring() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.archive();
        user.restore();
        user.archive();

        assert!(user.is_archived);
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
    fn user_can_change_role_multiple_times() {
        let mut user = User::new(
            UserId::new(67),
            String::from("Акакий Акакиевич Башмачкин"),
            Role::Student,
        )
        .unwrap();

        user.set_role(Role::Mentor);
        user.set_role(Role::Supervisor);

        assert_eq!(user.role, Role::Supervisor);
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
        user.set_role(Role::Mentor);
        user.archive();

        assert_eq!(user.id, UserId::new(67));
    }
}
