use crate::i18n::trf;
use crate::storage::data::AppData;
use crate::storage::store::ClassroomStore;

pub struct Session {
    data: AppData,
    last_good: AppData,
    store: Box<dyn ClassroomStore>,
    dirty: bool,
    read_only: Option<String>,
}

impl Session {
    pub fn open(mut store: Box<dyn ClassroomStore>) -> Self {
        match store.load().and_then(AppData::finish_load) {
            Ok(mut data) => {
                let mut dirty = false;

                if data.normalize_layout().unwrap_or(false) && store.save(&data).is_err() {
                    dirty = true;
                }

                Self {
                    last_good: data.clone(),
                    data,
                    store,
                    dirty,
                    read_only: None,
                }
            }
            Err(reason) => Self {
                data: AppData::default(),
                last_good: AppData::default(),
                store,
                dirty: false,
                read_only: Some(reason),
            },
        }
    }

    pub fn data(&self) -> &AppData {
        &self.data
    }

    pub fn location(&self) -> String {
        self.store.location()
    }

    pub fn change(
        &mut self,
        f: impl FnOnce(&mut AppData) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(reason) = &self.read_only {
            return Err(reason.clone());
        }

        if let Err(error) = f(&mut self.data) {
            self.data = self.last_good.clone();
            return Err(error);
        }

        if let Err(error) = self.data.validate() {
            self.data = self.last_good.clone();
            return Err(trf("Изменения отменены: {0}", &[&error]));
        }

        self.last_good = self.data.clone();

        match self.store.save(&self.data) {
            Ok(()) => {
                self.dirty = false;
                Ok(())
            }
            Err(error) => {
                self.dirty = true;
                Err(error)
            }
        }
    }

    pub fn flush(&mut self) -> Result<(), String> {
        if let Some(reason) = &self.read_only {
            return Err(reason.clone());
        }

        self.store.save(&self.data)?;
        self.dirty = false;
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn read_only(&self) -> Option<&str> {
        self.read_only.as_deref()
    }

    pub fn take_notice(&mut self) -> Option<String> {
        self.store.take_notice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        Computer, ComputerId, ComputerPosition, MAX_GRID_DIMENSION, Role, Student, StudentId, User,
        UserId,
    };
    use crate::storage::store::MemoryStore;

    fn valid_data() -> AppData {
        let mut data = AppData::default();

        data.roster
            .users
            .push(User::new(UserId::new(1), "Иван Иванов".into(), Role::Mentor).unwrap());

        data.roster.students.push(
            Student::new(
                StudentId::new(10),
                UserId::new(1),
                "ИС-21".into(),
                Vec::new(),
            )
            .unwrap(),
        );

        data
    }

    #[test]
    fn read_only_never_calls_change() {
        let store = MemoryStore::default();
        store.set_fail_load(true);

        let mut session = Session::open(Box::new(store));
        let mut called = false;

        let result = session.change(|_| {
            called = true;
            Ok(())
        });

        assert!(result.is_err());
        assert!(!called);
        assert!(session.read_only().is_some());
    }

    #[test]
    fn valid_data_updates_last_good() {
        let mut session = Session::open(Box::new(MemoryStore::new(valid_data())));

        session
            .change(|data| {
                data.add_user(String::from("Пётр Петров"), Role::Mentor)?;
                Ok(())
            })
            .unwrap();

        assert_eq!(session.last_good.roster.users.len(), 2);
        assert_eq!(session.last_good.roster.students.len(), 1);
        assert_eq!(session.last_good.roster.students[0].id, StudentId::new(10));
    }

    #[test]
    fn invalid_data_is_rolled_back() {
        let mut session = Session::open(Box::new(MemoryStore::new(valid_data())));

        let result = session.change(|data| {
            data.roster.students.push(
                Student::new(
                    StudentId::new(10),
                    UserId::new(1),
                    "ИС-21".into(),
                    Vec::new(),
                )
                .unwrap(),
            );
            Ok(())
        });

        assert!(result.is_err());
        assert_eq!(session.data().roster.students.len(), 1);
        assert_eq!(session.data().roster.students[0].id, StudentId::new(10));
        assert_eq!(session.data().roster.users.len(), 1);
    }

    #[test]
    fn change_error_restores_data() {
        let mut session = Session::open(Box::new(MemoryStore::new(valid_data())));

        let result = session.change(|data| {
            data.roster.users.clear();
            Err(String::from("ошибка"))
        });

        assert_eq!(result.unwrap_err(), "ошибка");
        assert_eq!(session.data().roster.users.len(), 1);
    }

    #[test]
    fn invalid_change_restores_data() {
        let mut session = Session::open(Box::new(MemoryStore::new(valid_data())));

        let result = session.change(|data| {
            data.roster
                .users
                .push(User::new(UserId::new(1), "Дубль".into(), Role::Mentor).unwrap());
            Ok(())
        });

        assert!(result.unwrap_err().starts_with("Изменения отменены"));
        assert_eq!(session.data().roster.users.len(), 1);
    }

    #[test]
    fn failed_save_marks_dirty_and_keeps_data() {
        let store = MemoryStore::new(valid_data());
        store.set_fail_saves(true);

        let mut session = Session::open(Box::new(store));

        let result = session.change(|data| {
            data.roster.users.clear();
            data.roster.students.clear();
            Ok(())
        });

        assert!(result.is_err());
        assert!(session.is_dirty());
        assert!(session.data().roster.users.is_empty());
    }

    #[test]
    fn later_success_clears_dirty() {
        let store = MemoryStore::new(valid_data());
        store.set_fail_saves(true);
        let handle = store.clone();

        let mut session = Session::open(Box::new(store));

        session
            .change(|data| {
                data.roster.users.clear();
                data.roster.students.clear();
                Ok(())
            })
            .unwrap_err();

        assert!(session.is_dirty());

        handle.set_fail_saves(false);

        session
            .change(|data| {
                data.roster.users.clear();
                data.roster.students.clear();
                Ok(())
            })
            .unwrap();

        assert!(!session.is_dirty());
        assert!(handle.stored_data().roster.users.is_empty());
    }

    #[test]
    fn flush_retries_save() {
        let store = MemoryStore::new(valid_data());
        store.set_fail_saves(true);
        let handle = store.clone();

        let mut session = Session::open(Box::new(store));

        session
            .change(|data| {
                data.roster.users.clear();
                data.roster.students.clear();
                Ok(())
            })
            .unwrap_err();

        assert!(session.is_dirty());

        handle.set_fail_saves(false);

        session.flush().unwrap();

        assert!(!session.is_dirty());
        assert_eq!(handle.stored_data().roster.users.len(), 0);
    }

    #[test]
    fn load_error_gives_read_only_empty_data() {
        let store = MemoryStore::default();
        store.set_fail_load(true);

        let session = Session::open(Box::new(store));

        assert!(session.read_only().is_some());
        assert!(session.data().roster.users.is_empty());
        assert!(session.data().roster.students.is_empty());
    }

    #[test]
    fn load_with_out_of_bounds_layout_enters_read_only_without_clipping() {
        let mut data = valid_data();
        let computer_id = ComputerId::new(1);
        data.lab
            .computers
            .push(Computer::new(computer_id, "PC-01".into(), "101".into(), 2).unwrap());
        data.lab.room_layout.positions.push(ComputerPosition::new(
            computer_id,
            MAX_GRID_DIMENSION,
            0,
        ));

        let store = MemoryStore::new(data);
        let handle = store.clone();
        let session = Session::open(Box::new(store));

        let reason = session.read_only().unwrap();

        assert!(reason.contains(&MAX_GRID_DIMENSION.to_string()));
        assert_eq!(
            handle.stored_data().lab.room_layout.positions[0].grid_x,
            MAX_GRID_DIMENSION
        );
        assert!(session.data().lab.room_layout.positions.is_empty());
    }

    #[test]
    fn failed_startup_save_marks_dirty() {
        let mut data = valid_data();
        data.lab
            .computers
            .push(Computer::new(ComputerId::new(1), "PC-01".into(), "101".into(), 2).unwrap());

        let store = MemoryStore::new(data);
        store.set_fail_saves(true);

        let session = Session::open(Box::new(store));

        assert!(session.is_dirty());
    }
}
