use std::collections::VecDeque;

use crate::models::StudentId;

pub fn enqueue(queue: &mut VecDeque<StudentId>, student_id: StudentId) -> Result<(), String> {
    if queue.contains(&student_id) {
        return Err(String::from("Студент уже в очереди"));
    }

    queue.push_back(student_id);

    Ok(())
}

pub fn remove(queue: &mut VecDeque<StudentId>, student_id: StudentId) -> bool {
    if let Some(index) = queue.iter().position(|id| *id == student_id) {
        queue.remove(index);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_queue() -> VecDeque<StudentId> {
        VecDeque::from([StudentId(1), StudentId(2), StudentId(3)])
    }

    #[test]
    fn enqueue_adds_student_to_back() {
        let mut queue = VecDeque::new();

        assert!(enqueue(&mut queue, StudentId(1)).is_ok());
        assert_eq!(queue, VecDeque::from([StudentId(1)]));
    }

    #[test]
    fn enqueue_reject_duplicate() {
        let mut queue = make_queue();

        assert!(enqueue(&mut queue, StudentId(1)).is_err());
        assert_eq!(queue, make_queue());
    }

    #[test]
    fn remove_from_queue_existing_student() {
        let mut queue = make_queue();

        assert!(remove(&mut queue, StudentId(2)));

        assert_eq!(queue, VecDeque::from([StudentId(1), StudentId(3)]));
    }

    #[test]
    fn remove_returns_false_for_missing_student() {
        let mut queue = make_queue();

        assert!(!remove(&mut queue, StudentId(99)));
        assert_eq!(queue, make_queue());
    }
}
