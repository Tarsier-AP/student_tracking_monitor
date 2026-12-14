use crate::models::{Computer, PresenceStatus, Student, WaitingQueue};

pub fn assign_student(
    student: &mut Student,
    computer: &mut Computer,
    queue: &mut WaitingQueue,
) -> Result<(), String> {
    let was_waiting = student.presence_status() == PresenceStatus::Waiting;

    computer.seat(student)?;

    if was_waiting {
        queue.remove(student.id);
    }

    Ok(())
}

pub fn unassign_student(
    student: &mut Student,
    computer: &mut Computer,
    queue: &mut WaitingQueue,
) -> Result<(), String> {
    if student.presence_status() == PresenceStatus::Waiting {
        return Err("Студент уже в очереди".into());
    }

    if !computer.release(student) {
        return Err("Студент не за этим компьютером".into());
    }

    queue.push_back(student.id)?;
    student.join_queue();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ComputerAvailability, ComputerId, PresenceStatus, StudentId, UserId};

    fn make_student(id: u64) -> Student {
        Student::new(
            StudentId(id),
            UserId(1),
            String::from("Group 1"),
            Vec::new(),
        )
        .unwrap()
    }

    fn make_computer() -> Computer {
        Computer::new(
            ComputerId(1),
            String::from("PC-01"),
            String::from("Room 1"),
            2,
        )
        .unwrap()
    }

    #[test]
    fn assign_student_successfully() {
        let mut student = make_student(1);
        student.join_queue();
        let mut computer = make_computer();
        let mut queue = WaitingQueue::default();

        queue.push_back(StudentId(1)).unwrap();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_ok());

        assert_eq!(computer.students(), [student.id]);
        assert_eq!(student.presence_status(), PresenceStatus::AtComputer);
        assert!(queue.is_empty());
    }

    #[test]
    fn assign_archived_student_fails() {
        let mut student = make_student(1);
        student.archive();

        let mut computer = make_computer();
        let mut queue = WaitingQueue::default();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_err());
        assert!(computer.students().is_empty());
    }

    #[test]
    fn assign_archived_computer_fails() {
        let mut student = make_student(1);
        let mut computer = make_computer();
        computer.archive();

        let mut queue = WaitingQueue::default();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_err());
        assert!(computer.students().is_empty());
    }

    #[test]
    fn assign_to_offline_computer_fails() {
        let mut student = make_student(1);
        let mut computer = make_computer();

        computer
            .toggle(&mut [], &mut WaitingQueue::default())
            .unwrap();

        assert_eq!(computer.availability(), ComputerAvailability::Offline);

        let mut queue = WaitingQueue::default();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_err());
        assert!(computer.students().is_empty());
    }

    #[test]
    fn assign_to_full_computer_fails() {
        let mut student = make_student(1);
        let mut computer = make_computer();
        computer.seat(&mut make_student(2)).unwrap();
        computer.seat(&mut make_student(3)).unwrap();

        let mut queue = WaitingQueue::default();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_err());
        assert_eq!(computer.students().len(), 2);
    }

    #[test]
    fn assign_already_assigned_student_fails() {
        let mut student = make_student(1);
        student.occupy();

        let mut computer = make_computer();
        let mut queue = WaitingQueue::default();

        assert!(assign_student(&mut student, &mut computer, &mut queue).is_err());
        assert!(computer.students().is_empty());
    }

    #[test]
    fn unassign_student_returns_student_to_queue() {
        let mut student = make_student(1);
        let mut computer = make_computer();
        computer.seat(&mut student).unwrap();

        let mut queue = WaitingQueue::default();

        assert!(unassign_student(&mut student, &mut computer, &mut queue).is_ok());

        assert!(computer.students().is_empty());
        assert_eq!(student.presence_status(), PresenceStatus::Waiting);

        let mut expected = WaitingQueue::default();
        expected.push_back(student.id).unwrap();
        assert_eq!(queue, expected);
    }

    #[test]
    fn unassign_student_fails_if_not_assigned() {
        let mut student = make_student(1);
        let mut computer = make_computer();
        let mut queue = WaitingQueue::default();

        assert!(unassign_student(&mut student, &mut computer, &mut queue).is_err());

        assert!(computer.students().is_empty());
        assert!(queue.is_empty());
    }

    #[test]
    fn unassign_student_fails_if_already_in_queue() {
        let mut student = make_student(1);
        let mut computer = make_computer();
        computer.seat(&mut student).unwrap();
        student.join_queue();

        let mut queue = WaitingQueue::default();
        queue.push_back(student.id).unwrap();

        assert!(unassign_student(&mut student, &mut computer, &mut queue).is_err());

        assert_eq!(computer.students(), [student.id]);
        assert_eq!(student.presence_status(), PresenceStatus::Waiting);

        let mut expected = WaitingQueue::default();
        expected.push_back(student.id).unwrap();
        assert_eq!(queue, expected);
    }
}
