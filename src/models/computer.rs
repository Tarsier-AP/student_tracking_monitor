use std::net::IpAddr;

use super::{MAX_TEXT_LEN, PresenceStatus, Student, StudentId, WaitingQueue};
use serde::{Deserialize, Serialize};

id_type!(ComputerId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputerAvailability {
    Online,
    Offline,
    Maintenance,
}

impl ComputerAvailability {
    pub fn label(self) -> &'static str {
        match self {
            Self::Online => "в сети",
            Self::Offline => "выключен",
            Self::Maintenance => "обслуживание",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Computer {
    pub id: ComputerId,
    pub name: String,
    pub description: Option<String>,
    pub inventory_code: Option<String>,
    pub mac: Option<String>,
    pub ip: Option<String>,
    pub room: String,
    availability: ComputerAvailability,
    max_student: usize,
    current_students: Vec<StudentId>,
    is_archived: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ComputerDetails {
    pub description: String,
    pub inventory_code: String,
    pub mac: String,
    pub ip: String,
}

impl Computer {
    pub fn new(
        id: ComputerId,
        name: String,
        room: String,
        max_student: usize,
    ) -> Result<Self, String> {
        if name.trim().is_empty() {
            return Err(String::from("Название компьютера не может быть пустым"));
        }

        if room.trim().is_empty() {
            return Err(String::from("Аудитория не может быть пустой"));
        }

        if max_student == 0 {
            return Err(String::from("Вместимость должна быть больше нуля"));
        }

        Ok(Self {
            id,
            name,
            description: None,
            inventory_code: None,
            mac: None,
            ip: None,
            room,
            availability: ComputerAvailability::Online,
            max_student,
            current_students: Vec::new(),
            is_archived: false,
        })
    }

    pub fn set_name(&mut self, name: String) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err(String::from("Название компьютера не может быть пустым"));
        }

        self.name = name;
        Ok(())
    }

    pub fn set_room(&mut self, room: String) -> Result<(), String> {
        if room.trim().is_empty() {
            return Err(String::from("Аудитория не может быть пустой"));
        }

        self.room = room;
        Ok(())
    }

    pub fn set_description(&mut self, description: String) -> Result<(), String> {
        if description.trim().chars().count() > MAX_TEXT_LEN {
            return Err("Описание слишком длинное".into());
        }

        self.description = Some(description);
        Ok(())
    }

    pub fn clear_description(&mut self) {
        self.description = None;
    }

    pub fn set_inventory_code(&mut self, code: String) -> Result<(), String> {
        if code.trim().chars().count() > MAX_TEXT_LEN {
            return Err("Инвентарный код слишком длинный".into());
        }

        self.inventory_code = Some(code);
        Ok(())
    }

    pub fn clear_inventory_code(&mut self) {
        self.inventory_code = None;
    }

    pub fn set_mac(&mut self, mac: String) -> Result<(), String> {
        self.mac = Some(normalize_mac(&mac)?);
        Ok(())
    }

    pub fn clear_mac(&mut self) {
        self.mac = None;
    }

    pub fn set_ip(&mut self, ip: String) -> Result<(), String> {
        let ip: IpAddr = ip
            .trim()
            .parse()
            .map_err(|_| "Неверный IP-адрес".to_string())?;

        self.ip = Some(ip.to_string());
        Ok(())
    }

    pub fn clear_ip(&mut self) {
        self.ip = None;
    }

    fn set_availability(&mut self, availability: ComputerAvailability) {
        self.availability = availability;
    }

    pub fn set_max_student(&mut self, max_student: usize) -> Result<(), String> {
        if max_student == 0 {
            return Err(String::from("Вместимость должна быть больше нуля"));
        }

        if max_student < self.current_students.len() {
            return Err(String::from("Вместимость меньше числа сидящих студентов"));
        }

        self.max_student = max_student;
        Ok(())
    }

    pub fn update(&mut self, name: String, room: String, seats: usize) -> Result<(), String> {
        let mut candidate = self.clone();
        candidate.set_name(name.trim().to_owned())?;
        candidate.set_room(room.trim().to_owned())?;
        candidate.set_max_student(seats)?;
        *self = candidate;

        Ok(())
    }

    pub fn update_details(&mut self, details: ComputerDetails) -> Result<(), String> {
        let mut candidate = self.clone();

        let description = details.description.trim();
        if description.is_empty() {
            candidate.clear_description();
        } else {
            candidate.set_description(description.to_owned())?;
        }

        let inventory_code = details.inventory_code.trim();
        if inventory_code.is_empty() {
            candidate.clear_inventory_code();
        } else {
            candidate.set_inventory_code(inventory_code.to_owned())?;
        }

        let mac = details.mac.trim();
        if mac.is_empty() {
            candidate.clear_mac();
        } else {
            candidate.set_mac(mac.to_owned())?;
        }

        let ip = details.ip.trim();
        if ip.is_empty() {
            candidate.clear_ip();
        } else {
            candidate.set_ip(ip.to_owned())?;
        }

        *self = candidate;
        Ok(())
    }

    pub fn archive(&mut self) {
        self.is_archived = true;
    }

    pub fn restore(&mut self) {
        self.is_archived = false;
    }

    pub fn availability(&self) -> ComputerAvailability {
        self.availability
    }

    pub fn max_student(&self) -> usize {
        self.max_student
    }

    pub fn students(&self) -> &[StudentId] {
        &self.current_students
    }

    pub fn is_archived(&self) -> bool {
        self.is_archived
    }

    pub fn can_seat(&self, student: &Student) -> Result<(), String> {
        if student.is_archived() {
            return Err("Студент в архиве".into());
        }

        if student.presence_status() == PresenceStatus::AtComputer
            || self.current_students.contains(&student.id)
        {
            return Err("Студент уже за компьютером".into());
        }

        if self.is_archived {
            return Err("Компьютер в архиве".into());
        }

        if self.availability != ComputerAvailability::Online {
            return Err("Компьютер выключен".into());
        }

        if self.current_students.len() >= self.max_student {
            return Err("Нет свободных мест".into());
        }

        Ok(())
    }

    pub fn seat(&mut self, student: &mut Student) -> Result<(), String> {
        self.can_seat(student)?;
        self.current_students.push(student.id);
        student.occupy();
        Ok(())
    }

    pub fn release(&mut self, student: &mut Student) -> bool {
        let Some(index) = self
            .current_students
            .iter()
            .position(|id| *id == student.id)
        else {
            return false;
        };

        self.current_students.remove(index);
        student.leave();
        true
    }

    pub fn toggle(
        &mut self,
        students: &mut [Student],
        queue: &mut WaitingQueue,
    ) -> Result<(), String> {
        if self.availability == ComputerAvailability::Online {
            self.take_offline(students, queue)
        } else {
            self.set_availability(ComputerAvailability::Online);
            Ok(())
        }
    }

    fn take_offline(
        &mut self,
        students: &mut [Student],
        queue: &mut WaitingQueue,
    ) -> Result<(), String> {
        for student_id in &self.current_students {
            let index = match students.binary_search_by_key(&student_id.0, |student| student.id.0) {
                Ok(index) => index,
                Err(_) => return Err(String::from("Студент не найден")),
            };

            if students[index].presence_status() == PresenceStatus::Waiting {
                return Err("Студент уже в очереди".into());
            }

            if students[index].presence_status() != PresenceStatus::AtComputer {
                return Err("Неверный статус студента".into());
            }
        }

        for student_id in self.current_students.iter().rev() {
            let index = students
                .binary_search_by_key(&student_id.0, |student| student.id.0)
                .unwrap();

            students[index].join_queue();
        }

        queue.push_front_all(self.current_students.iter().copied());

        self.current_students.clear();
        self.set_availability(ComputerAvailability::Offline);
        Ok(())
    }
}

fn normalize_mac(mac: &str) -> Result<String, String> {
    let mac = mac.trim();

    let separator = if mac.contains(':') {
        ':'
    } else if mac.contains('-') {
        '-'
    } else {
        return Err("Неверный MAC-адрес".into());
    };

    let parts: Vec<&str> = mac.split(separator).collect();

    if parts.len() != 6
        || parts
            .iter()
            .any(|part| part.len() != 2 || !part.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("Неверный MAC-адрес".into());
    }

    Ok(parts
        .iter()
        .map(|part| part.to_ascii_uppercase())
        .collect::<Vec<_>>()
        .join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_computer() -> Computer {
        Computer::new(
            ComputerId::new(1),
            String::from("PC-01"),
            String::from("Аудитория 101"),
            2,
        )
        .unwrap()
    }

    #[test]
    fn computer_id_new_stores_value() {
        let id = ComputerId::new(42);
        assert_eq!(id.0, 42);
    }

    #[test]
    fn computer_id_supports_zero() {
        let id = ComputerId::new(0);
        assert_eq!(id.0, 0);
    }

    #[test]
    fn computer_new_creates_valid_computer() {
        let computer = create_computer();

        assert_eq!(computer.id, ComputerId::new(1));
        assert_eq!(computer.name, "PC-01");
        assert_eq!(computer.room, "Аудитория 101");
        assert_eq!(computer.max_student, 2);
    }

    #[test]
    fn computer_new_defaults_to_online() {
        let computer = create_computer();
        assert_eq!(computer.availability, ComputerAvailability::Online);
    }

    #[test]
    fn computer_new_initializes_optional_fields_as_none() {
        let computer = create_computer();

        assert_eq!(computer.description, None);
        assert_eq!(computer.inventory_code, None);
        assert_eq!(computer.mac, None);
        assert_eq!(computer.ip, None);
    }

    #[test]
    fn computer_new_starts_with_no_students() {
        let computer = create_computer();
        assert!(computer.current_students.is_empty());
    }

    #[test]
    fn computer_new_is_not_archived() {
        let computer = create_computer();
        assert!(!computer.is_archived);
    }

    #[test]
    fn computer_new_rejects_empty_name() {
        let result = Computer::new(
            ComputerId::new(1),
            String::new(),
            String::from("Аудитория 101"),
            2,
        );

        assert!(result.is_err());
    }

    #[test]
    fn computer_new_rejects_whitespace_name() {
        let result = Computer::new(
            ComputerId::new(1),
            String::from("   "),
            String::from("Аудитория 101"),
            2,
        );

        assert!(result.is_err());
    }

    #[test]
    fn computer_new_rejects_empty_room() {
        let result = Computer::new(ComputerId::new(1), String::from("PC-01"), String::new(), 2);

        assert!(result.is_err());
    }

    #[test]
    fn computer_new_rejects_whitespace_room() {
        let result = Computer::new(
            ComputerId::new(1),
            String::from("PC-01"),
            String::from("   "),
            2,
        );

        assert!(result.is_err());
    }

    #[test]
    fn computer_new_rejects_zero_capacity() {
        let result = Computer::new(
            ComputerId::new(1),
            String::from("PC-01"),
            String::from("Аудитория 101"),
            0,
        );

        assert!(result.is_err());
    }

    #[test]
    fn computer_can_change_name() {
        let mut computer = create_computer();

        computer.set_name(String::from("PC-02")).unwrap();

        assert_eq!(computer.name, "PC-02");
    }

    #[test]
    fn computer_rejects_empty_name() {
        let mut computer = create_computer();

        assert!(computer.set_name(String::new()).is_err());
        assert_eq!(computer.name, "PC-01");
    }

    #[test]
    fn computer_rejects_whitespace_name() {
        let mut computer = create_computer();

        assert!(computer.set_name(String::from("   ")).is_err());
        assert_eq!(computer.name, "PC-01");
    }

    #[test]
    fn computer_can_change_room() {
        let mut computer = create_computer();

        computer.set_room(String::from("Аудитория 202")).unwrap();

        assert_eq!(computer.room, "Аудитория 202");
    }

    #[test]
    fn computer_rejects_empty_room() {
        let mut computer = create_computer();

        assert!(computer.set_room(String::new()).is_err());
        assert_eq!(computer.room, "Аудитория 101");
    }

    #[test]
    fn computer_rejects_whitespace_room() {
        let mut computer = create_computer();

        assert!(computer.set_room(String::from("   ")).is_err());
        assert_eq!(computer.room, "Аудитория 101");
    }

    #[test]
    fn computer_can_set_description() {
        let mut computer = create_computer();

        computer
            .set_description(String::from("Рабочая станция"))
            .unwrap();

        assert_eq!(computer.description, Some(String::from("Рабочая станция")));
    }

    #[test]
    fn computer_can_replace_description() {
        let mut computer = create_computer();

        computer
            .set_description(String::from("Старое описание"))
            .unwrap();
        computer
            .set_description(String::from("Новое описание"))
            .unwrap();

        assert_eq!(computer.description, Some(String::from("Новое описание")));
    }

    #[test]
    fn computer_can_clear_description() {
        let mut computer = create_computer();

        computer.set_description(String::from("Описание")).unwrap();
        computer.clear_description();

        assert_eq!(computer.description, None);
    }

    #[test]
    fn computer_can_set_inventory_code() {
        let mut computer = create_computer();

        computer
            .set_inventory_code(String::from("INV-001"))
            .unwrap();

        assert_eq!(computer.inventory_code, Some(String::from("INV-001")));
    }

    #[test]
    fn computer_can_clear_inventory_code() {
        let mut computer = create_computer();

        computer
            .set_inventory_code(String::from("INV-001"))
            .unwrap();
        computer.clear_inventory_code();

        assert_eq!(computer.inventory_code, None);
    }

    #[test]
    fn computer_can_set_mac() {
        let mut computer = create_computer();

        computer.set_mac(String::from("AA:BB:CC:DD:EE:FF")).unwrap();

        assert_eq!(computer.mac, Some(String::from("AA:BB:CC:DD:EE:FF")));
    }

    #[test]
    fn computer_can_clear_mac() {
        let mut computer = create_computer();

        computer.set_mac(String::from("AA:BB:CC:DD:EE:FF")).unwrap();
        computer.clear_mac();

        assert_eq!(computer.mac, None);
    }

    #[test]
    fn computer_can_set_ip() {
        let mut computer = create_computer();

        computer.set_ip(String::from("192.168.1.10")).unwrap();

        assert_eq!(computer.ip, Some(String::from("192.168.1.10")));
    }

    #[test]
    fn computer_can_clear_ip() {
        let mut computer = create_computer();

        computer.set_ip(String::from("192.168.1.10")).unwrap();
        computer.clear_ip();

        assert_eq!(computer.ip, None);
    }

    #[test]
    fn computer_rejects_invalid_ip_and_keeps_previous() {
        let mut computer = create_computer();
        computer.set_ip(String::from("192.168.1.10")).unwrap();

        assert!(computer.set_ip(String::from("999.168.1.10")).is_err());

        assert_eq!(computer.ip, Some(String::from("192.168.1.10")));
    }

    #[test]
    fn computer_update_details_is_atomic_on_invalid_ip() {
        let mut computer = create_computer();
        computer.set_description(String::from("Было")).unwrap();

        assert!(
            computer
                .update_details(ComputerDetails {
                    description: String::from("Новое"),
                    inventory_code: String::from("INV-001"),
                    mac: String::from("AA:BB:CC:DD:EE:FF"),
                    ip: String::from("не ip"),
                })
                .is_err()
        );

        assert_eq!(computer.description, Some(String::from("Было")));
        assert_eq!(computer.inventory_code, None);
        assert_eq!(computer.mac, None);
        assert_eq!(computer.ip, None);
    }

    #[test]
    fn computer_normalizes_mac() {
        let mut computer = create_computer();

        computer.set_mac(String::from("aa-bb-cc-dd-ee-ff")).unwrap();

        assert_eq!(computer.mac, Some(String::from("AA:BB:CC:DD:EE:FF")));
    }

    #[test]
    fn computer_update_details_clears_empty_fields() {
        let mut computer = create_computer();
        computer.set_description(String::from("Описание")).unwrap();
        computer
            .set_inventory_code(String::from("INV-001"))
            .unwrap();
        computer.set_mac(String::from("AA:BB:CC:DD:EE:FF")).unwrap();
        computer.set_ip(String::from("192.168.1.10")).unwrap();

        computer
            .update_details(ComputerDetails {
                description: String::from("   "),
                inventory_code: String::new(),
                mac: String::new(),
                ip: String::new(),
            })
            .unwrap();

        assert_eq!(computer.description, None);
        assert_eq!(computer.inventory_code, None);
        assert_eq!(computer.mac, None);
        assert_eq!(computer.ip, None);
    }

    #[test]
    fn computer_text_length_limit_is_256() {
        let mut computer = create_computer();
        let accepted = "x".repeat(MAX_TEXT_LEN);
        let rejected = "x".repeat(MAX_TEXT_LEN + 1);

        assert!(computer.set_description(accepted.clone()).is_ok());
        assert!(computer.set_description(rejected.clone()).is_err());

        assert!(computer.set_inventory_code(accepted).is_ok());
        assert!(computer.set_inventory_code(rejected).is_err());
    }

    #[test]
    fn computer_can_change_availability() {
        let mut computer = create_computer();

        computer.set_availability(ComputerAvailability::Offline);
        assert_eq!(computer.availability, ComputerAvailability::Offline);

        computer.set_availability(ComputerAvailability::Maintenance);
        assert_eq!(computer.availability, ComputerAvailability::Maintenance);

        computer.set_availability(ComputerAvailability::Online);
        assert_eq!(computer.availability, ComputerAvailability::Online);
    }

    #[test]
    fn computer_can_change_capacity() {
        let mut computer = create_computer();

        computer.set_max_student(5).unwrap();

        assert_eq!(computer.max_student, 5);
    }

    #[test]
    fn computer_rejects_zero_capacity() {
        let mut computer = create_computer();

        assert!(computer.set_max_student(0).is_err());
        assert_eq!(computer.max_student, 2);
    }

    #[test]
    fn computer_rejects_capacity_below_current_occupancy() {
        let mut computer = create_computer();

        computer.current_students = vec![StudentId::new(1), StudentId::new(2)];

        assert!(computer.set_max_student(1).is_err());
        assert_eq!(computer.max_student, 2);
        assert_eq!(computer.current_students.len(), 2);
    }

    #[test]
    fn computer_can_archive() {
        let mut computer = create_computer();

        computer.archive();

        assert!(computer.is_archived);
    }

    #[test]
    fn computer_can_restore() {
        let mut computer = create_computer();

        computer.archive();
        computer.restore();

        assert!(!computer.is_archived);
    }

    #[test]
    fn computer_archive_is_idempotent() {
        let mut computer = create_computer();

        computer.archive();
        computer.archive();

        assert!(computer.is_archived);
    }

    #[test]
    fn computer_restore_is_idempotent() {
        let mut computer = create_computer();

        computer.restore();

        assert!(!computer.is_archived);
    }

    #[test]
    fn toggle_offline_returns_students_to_queue() {
        let mut computer = create_computer();
        let mut student = Student::new(
            StudentId::new(1),
            crate::models::UserId::new(1),
            String::from("ИС-21"),
            Vec::new(),
        )
        .unwrap();
        computer.seat(&mut student).unwrap();

        let mut students = [student];
        let mut queue = WaitingQueue::default();

        computer.toggle(&mut students, &mut queue).unwrap();

        assert_eq!(computer.availability(), ComputerAvailability::Offline);
        assert!(computer.students().is_empty());
        assert_eq!(students[0].presence_status(), PresenceStatus::Waiting);
        assert_eq!(
            queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(1)]
        );
    }

    #[test]
    fn offline_sends_only_seated_students_to_queue() {
        let mut computer = create_computer();
        let mut students = [
            Student::new(
                StudentId::new(1),
                crate::models::UserId::new(1),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
            Student::new(
                StudentId::new(2),
                crate::models::UserId::new(2),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
            Student::new(
                StudentId::new(3),
                crate::models::UserId::new(3),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
            Student::new(
                StudentId::new(4),
                crate::models::UserId::new(4),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
            Student::new(
                StudentId::new(5),
                crate::models::UserId::new(5),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
        ];

        computer.seat(&mut students[0]).unwrap();
        computer.seat(&mut students[1]).unwrap();

        let mut queue = WaitingQueue::default();
        computer.toggle(&mut students, &mut queue).unwrap();

        assert_eq!(computer.availability(), ComputerAvailability::Offline);
        assert!(computer.students().is_empty());
        assert_eq!(
            queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(1), StudentId::new(2)]
        );
        assert_eq!(students[0].presence_status(), PresenceStatus::Waiting);
        assert_eq!(students[1].presence_status(), PresenceStatus::Waiting);
        assert_eq!(students[2].presence_status(), PresenceStatus::Absent);
        assert_eq!(students[3].presence_status(), PresenceStatus::Absent);
        assert_eq!(students[4].presence_status(), PresenceStatus::Absent);
    }

    #[test]
    fn computer_archive_preserves_data() {
        let mut computer = create_computer();

        computer.set_description(String::from("Описание")).unwrap();
        computer
            .set_inventory_code(String::from("INV-001"))
            .unwrap();
        computer.set_mac(String::from("AA:BB:CC:DD:EE:FF")).unwrap();
        computer.set_ip(String::from("192.168.1.10")).unwrap();

        computer.archive();

        assert_eq!(computer.name, "PC-01");
        assert_eq!(computer.room, "Аудитория 101");
        assert_eq!(computer.description, Some(String::from("Описание")));
        assert_eq!(computer.inventory_code, Some(String::from("INV-001")));
        assert_eq!(computer.mac, Some(String::from("AA:BB:CC:DD:EE:FF")));
        assert_eq!(computer.ip, Some(String::from("192.168.1.10")));
    }

    #[test]
    fn computer_can_update_name_room_and_capacity() {
        let mut computer = create_computer();

        computer
            .update(String::from("  PC-02  "), String::from(" 202 "), 5)
            .unwrap();

        assert_eq!(computer.name, "PC-02");
        assert_eq!(computer.room, "202");
        assert_eq!(computer.max_student, 5);
    }

    #[test]
    fn computer_update_is_atomic_on_invalid_name() {
        let mut computer = create_computer();

        assert!(
            computer
                .update(String::new(), String::from("202"), 5)
                .is_err()
        );

        assert_eq!(computer.name, "PC-01");
        assert_eq!(computer.room, "Аудитория 101");
        assert_eq!(computer.max_student, 2);
    }

    #[test]
    fn computer_update_is_atomic_when_capacity_is_below_occupancy() {
        let mut computer = create_computer();
        computer.current_students = vec![StudentId::new(1), StudentId::new(2)];

        assert!(
            computer
                .update(String::from("PC-02"), String::from("202"), 1)
                .is_err()
        );

        assert_eq!(computer.name, "PC-01");
        assert_eq!(computer.room, "Аудитория 101");
        assert_eq!(computer.max_student, 2);
    }

    #[test]
    fn offline_students_go_to_front_of_queue() {
        let mut computer = create_computer();
        let mut students = [
            Student::new(
                StudentId::new(1),
                crate::models::UserId::new(1),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
            Student::new(
                StudentId::new(2),
                crate::models::UserId::new(2),
                String::from("ИС-21"),
                Vec::new(),
            )
            .unwrap(),
        ];

        computer.seat(&mut students[0]).unwrap();
        computer.seat(&mut students[1]).unwrap();

        let mut queue = WaitingQueue::default();
        queue.push_back(StudentId::new(9)).unwrap();

        computer.toggle(&mut students, &mut queue).unwrap();

        assert_eq!(
            queue.iter().copied().collect::<Vec<_>>(),
            [StudentId::new(1), StudentId::new(2), StudentId::new(9)]
        );
    }

    #[test]
    fn computer_availability_labels_are_correct() {
        assert_eq!(ComputerAvailability::Online.label(), "в сети");
        assert_eq!(ComputerAvailability::Offline.label(), "выключен");
        assert_eq!(ComputerAvailability::Maintenance.label(), "обслуживание");
    }
}
