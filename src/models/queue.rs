use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::StudentId;

/// Очередь ожидания. Прозрачная сериализация оставляет в JSON обычный массив id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct WaitingQueue(VecDeque<StudentId>);

impl WaitingQueue {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &StudentId> {
        self.0.iter()
    }

    pub fn position(&self, student_id: StudentId) -> Option<usize> {
        self.0.iter().position(|queued| *queued == student_id)
    }

    pub fn contains(&self, student_id: StudentId) -> bool {
        self.position(student_id).is_some()
    }

    pub fn push_back(&mut self, student_id: StudentId) -> Result<(), String> {
        if self.contains(student_id) {
            return Err(String::from("Студент уже в очереди"));
        }

        self.0.push_back(student_id);
        Ok(())
    }

    /// Ставит студентов в начало очереди, сохраняя переданный порядок.
    pub fn push_front_all(&mut self, student_ids: impl IntoIterator<Item = StudentId>) {
        let mut front: VecDeque<StudentId> = student_ids.into_iter().collect();
        front.append(&mut self.0);
        self.0 = front;
    }

    pub fn remove(&mut self, student_id: StudentId) -> bool {
        match self.position(student_id) {
            Some(index) => {
                self.0.remove(index);
                true
            }
            None => false,
        }
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&StudentId) -> bool) {
        self.0.retain(|student_id| keep(student_id));
    }
}

impl<'a> IntoIterator for &'a WaitingQueue {
    type Item = &'a StudentId;
    type IntoIter = std::collections::vec_deque::Iter<'a, StudentId>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_queue() -> WaitingQueue {
        let mut queue = WaitingQueue::default();

        for id in [1, 2, 3] {
            queue.push_back(StudentId(id)).unwrap();
        }

        queue
    }

    fn ids(queue: &WaitingQueue) -> Vec<StudentId> {
        queue.iter().copied().collect()
    }

    #[test]
    fn push_back_adds_student_to_back() {
        let mut queue = WaitingQueue::default();

        assert!(queue.push_back(StudentId(1)).is_ok());
        assert_eq!(ids(&queue), [StudentId(1)]);
    }

    #[test]
    fn push_back_rejects_duplicate() {
        let mut queue = make_queue();

        assert!(queue.push_back(StudentId(1)).is_err());
        assert_eq!(ids(&queue), [StudentId(1), StudentId(2), StudentId(3)]);
    }

    #[test]
    fn remove_from_queue_existing_student() {
        let mut queue = make_queue();

        assert!(queue.remove(StudentId(2)));

        assert_eq!(ids(&queue), [StudentId(1), StudentId(3)]);
    }

    #[test]
    fn remove_returns_false_for_missing_student() {
        let mut queue = make_queue();

        assert!(!queue.remove(StudentId(99)));
        assert_eq!(ids(&queue), [StudentId(1), StudentId(2), StudentId(3)]);
    }

    #[test]
    fn push_front_all_keeps_order_before_existing_students() {
        let mut queue = make_queue();

        queue.push_front_all([StudentId(7), StudentId(8)]);

        assert_eq!(
            ids(&queue),
            [
                StudentId(7),
                StudentId(8),
                StudentId(1),
                StudentId(2),
                StudentId(3),
            ]
        );
    }

    #[test]
    fn position_finds_student() {
        let queue = make_queue();

        assert_eq!(queue.position(StudentId(1)), Some(0));
        assert_eq!(queue.position(StudentId(3)), Some(2));
        assert_eq!(queue.position(StudentId(99)), None);
    }

    #[test]
    fn json_is_a_plain_array() {
        let queue = make_queue();

        assert_eq!(serde_json::to_string(&queue).unwrap(), "[1,2,3]");
    }
}
