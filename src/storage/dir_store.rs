use std::cell::{Cell, RefCell};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::models::{Computer, NoteBook, RoomLayout, Student, User, UserId, WaitingQueue};
use crate::storage::data::AppData;
use crate::storage::json::write_bytes_atomic;
use crate::storage::store::{ClassroomStore, JsonFileStore};

const PEOPLE_FILE: &str = "people.json";
const LAB_FILE: &str = "lab.json";
const NOTES_FILE: &str = "notes.json";
const STATE_FILE: &str = "state.json";
const FILE_NAMES: [&str; 4] = [PEOPLE_FILE, LAB_FILE, NOTES_FILE, STATE_FILE];
const BACKUP_DIR: &str = "backup";
const MAX_BACKUPS: usize = 5;
const LEGACY_FILE: &str = "classroom.json";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct PeopleFile {
    users: Vec<User>,
    students: Vec<Student>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LabFile {
    computers: Vec<Computer>,
    room_layout: RoomLayout,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct NotesFile {
    notes: NoteBook,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct StateFile {
    schema_version: u32,
    queue: WaitingQueue,
    current_user: Option<UserId>,
    next_user_id: u64,
    next_student_id: u64,
    next_computer_id: u64,
}

impl Default for StateFile {
    fn default() -> Self {
        Self {
            schema_version: 1,
            queue: WaitingQueue::default(),
            current_user: None,
            next_user_id: 0,
            next_student_id: 0,
            next_computer_id: 0,
        }
    }
}

struct Parts {
    people: PeopleFile,
    lab: LabFile,
    notes: NotesFile,
    state: StateFile,
}

fn split(data: &AppData) -> Parts {
    Parts {
        people: PeopleFile {
            users: data.roster.users.clone(),
            students: data.roster.students.clone(),
        },
        lab: LabFile {
            computers: data.lab.computers.clone(),
            room_layout: data.lab.room_layout.clone(),
        },
        notes: NotesFile {
            notes: data.notebook.clone(),
        },
        state: StateFile {
            schema_version: data.schema_version,
            queue: data.queue.clone(),
            current_user: data.current_user,
            next_user_id: data.roster.next_user_id,
            next_student_id: data.roster.next_student_id,
            next_computer_id: data.lab.next_computer_id,
        },
    }
}

fn join(parts: Parts) -> AppData {
    AppData {
        schema_version: parts.state.schema_version,
        roster: crate::storage::roster::Roster {
            users: parts.people.users,
            students: parts.people.students,
            next_user_id: parts.state.next_user_id,
            next_student_id: parts.state.next_student_id,
        },
        lab: crate::storage::lab::Lab {
            computers: parts.lab.computers,
            room_layout: parts.lab.room_layout,
            next_computer_id: parts.state.next_computer_id,
        },
        current_user: parts.state.current_user,
        notebook: parts.notes.notes,
        queue: parts.state.queue,
    }
}

pub struct JsonDirStore {
    dir: PathBuf,
    written: RefCell<[Option<Vec<u8>>; 4]>,
    notice: RefCell<Option<String>>,
    backed_up: Cell<bool>,
}

impl JsonDirStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            written: RefCell::new([None, None, None, None]),
            notice: RefCell::new(None),
            backed_up: Cell::new(false),
        }
    }

    pub fn open(dir: impl Into<PathBuf>) -> Self {
        let store = Self::new(dir);
        store.migrate_legacy();
        store
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn migrate_legacy(&self) {
        if FILE_NAMES.iter().any(|name| self.path(name).exists()) {
            return;
        }

        let Some(parent) = self.dir.parent() else {
            return;
        };
        let legacy = parent.join(LEGACY_FILE);

        if !legacy.is_file() {
            return;
        }

        let notice = match self.migrate_from(&legacy) {
            Ok(migrated) => format!(
                "Данные перенесены из {} в {} (старый файл сохранён как {})",
                legacy.display(),
                self.dir.display(),
                migrated.display(),
            ),
            Err(error) => format!("Не удалось перенести {}: {error}", legacy.display()),
        };

        *self.notice.borrow_mut() = Some(notice);
    }

    fn migrate_from(&self, legacy: &Path) -> Result<PathBuf, String> {
        let data = JsonFileStore::new(legacy)
            .load()
            .and_then(AppData::finish_load)?;

        fs::create_dir_all(&self.dir)
            .map_err(|error| format!("Не удалось создать {}: {error}", self.dir.display()))?;

        self.save(&data)?;

        let migrated = migrated_path(legacy);
        fs::rename(legacy, &migrated)
            .map_err(|error| format!("Не удалось переименовать {}: {error}", legacy.display()))?;

        Ok(migrated)
    }

    fn backup_once(&self) {
        if self.backed_up.replace(true) {
            return;
        }

        let _ = self.backup();
    }

    fn backup(&self) -> std::io::Result<()> {
        let root = self.dir.join(BACKUP_DIR);
        let stamp = jiff::Timestamp::now().strftime("%Y%m%d-%H%M%S").to_string();
        let target = root.join(&stamp);

        fs::create_dir_all(&target)?;

        for name in FILE_NAMES {
            fs::copy(self.path(name), target.join(name))?;
        }

        self.prune_backups(&root)
    }

    fn prune_backups(&self, root: &Path) -> std::io::Result<()> {
        let mut names = Vec::new();

        for entry in fs::read_dir(root)? {
            let entry = entry?;

            if entry.file_type()?.is_dir()
                && let Ok(name) = entry.file_name().into_string()
            {
                names.push(name);
            }
        }

        names.sort();

        let excess = names.len().saturating_sub(MAX_BACKUPS);

        for name in names.into_iter().take(excess) {
            let _ = fs::remove_dir_all(root.join(name));
        }

        Ok(())
    }
}

impl ClassroomStore for JsonDirStore {
    fn load(&self) -> Result<AppData, String> {
        let files = [
            read_file(&self.dir, PEOPLE_FILE)?,
            read_file(&self.dir, LAB_FILE)?,
            read_file(&self.dir, NOTES_FILE)?,
            read_file(&self.dir, STATE_FILE)?,
        ];

        if files.iter().all(Option::is_none) {
            return AppData::default().finish_load();
        }

        let [people, lab, notes, state] = files;

        let parts = Parts {
            people: decode(PEOPLE_FILE, people)?,
            lab: decode(LAB_FILE, lab)?,
            notes: decode(NOTES_FILE, notes)?,
            state: decode(STATE_FILE, state)?,
        };

        let data = join(parts).finish_load()?;

        self.backup_once();

        Ok(data)
    }

    fn save(&self, data: &AppData) -> Result<(), String> {
        let parts = split(data);

        let files = [
            (PEOPLE_FILE, encode(PEOPLE_FILE, &parts.people)?),
            (LAB_FILE, encode(LAB_FILE, &parts.lab)?),
            (NOTES_FILE, encode(NOTES_FILE, &parts.notes)?),
            (STATE_FILE, encode(STATE_FILE, &parts.state)?),
        ];

        let mut written = self.written.borrow_mut();

        for (index, (name, bytes)) in files.into_iter().enumerate() {
            if written[index].as_deref() == Some(bytes.as_slice()) {
                continue;
            }

            write_bytes_atomic(&self.path(name), &bytes)
                .map_err(|error| format!("Не удалось записать {name}: {error}"))?;

            written[index] = Some(bytes);
        }

        Ok(())
    }

    fn location(&self) -> String {
        self.dir.display().to_string()
    }

    fn take_notice(&self) -> Option<String> {
        self.notice.borrow_mut().take()
    }
}

fn read_file(dir: &Path, name: &str) -> Result<Option<Vec<u8>>, String> {
    match fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Не удалось прочитать {name}: {error}")),
    }
}

fn decode<T: DeserializeOwned>(name: &str, bytes: Option<Vec<u8>>) -> Result<T, String> {
    let bytes = bytes.ok_or_else(|| format!("Файл {name} не найден"))?;

    serde_json::from_slice(&bytes).map_err(|error| format!("Файл {name} повреждён: {error}"))
}

fn encode<T: Serialize>(name: &str, value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value)
        .map_err(|error| format!("Не удалось сериализовать {name}: {error}"))
}

fn migrated_path(legacy: &Path) -> PathBuf {
    let mut name = legacy.file_name().unwrap_or_default().to_os_string();
    name.push(".migrated");
    legacy.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Role;
    use crate::storage::json::save_json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "classroom_manager_dir_{name}_{}_{}",
                std::process::id(),
                TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));

            fs::create_dir_all(&path).unwrap();

            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample() -> AppData {
        let mut data = AppData::default();

        let mentor = data.add_user("Иван Иванов".into(), Role::Mentor).unwrap();
        let student = data
            .add_student("Пётр Петров".into(), "ИС-21".into())
            .unwrap();

        data.add_computer("PC-01".into(), "101".into(), 2).unwrap();
        data.enqueue(student).unwrap();
        data.set_current_user(mentor).unwrap();
        data.add_note(
            mentor,
            "Проверить задание".into(),
            "2026-11-24T10:00:00Z".parse().unwrap(),
        )
        .unwrap();

        data
    }

    #[test]
    fn round_trip() {
        let dir = TempDir::new("round_trip");
        let original = sample();
        let store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        for name in FILE_NAMES {
            assert!(dir.file(name).exists(), "{name} was not written");
        }

        let loaded = store.load().unwrap();

        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
    }

    #[test]
    fn unchanged_save_writes_zero_files() {
        let dir = TempDir::new("unchanged");
        let data = sample();
        let store = JsonDirStore::new(dir.path());

        store.save(&data).unwrap();

        for name in FILE_NAMES {
            fs::write(dir.file(name), b"untouched").unwrap();
        }

        store.save(&data).unwrap();

        for name in FILE_NAMES {
            assert_eq!(
                fs::read(dir.file(name)).unwrap(),
                b"untouched".to_vec(),
                "{name} was rewritten"
            );
        }
    }

    #[test]
    fn changed_save_writes_only_affected_file() {
        let dir = TempDir::new("changed");
        let mut data = sample();
        let store = JsonDirStore::new(dir.path());

        store.save(&data).unwrap();

        for name in FILE_NAMES {
            fs::write(dir.file(name), b"untouched").unwrap();
        }

        data.roster.users[0].full_name = String::from("Новое имя");

        store.save(&data).unwrap();

        assert_ne!(
            fs::read(dir.file(PEOPLE_FILE)).unwrap(),
            b"untouched".to_vec()
        );

        for name in [LAB_FILE, NOTES_FILE, STATE_FILE] {
            assert_eq!(
                fs::read(dir.file(name)).unwrap(),
                b"untouched".to_vec(),
                "{name} was rewritten"
            );
        }
    }

    #[test]
    fn corrupt_file_error_names_it() {
        let dir = TempDir::new("corrupt");
        let store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();
        fs::write(dir.file(LAB_FILE), b"{ not json").unwrap();

        let error = store.load().unwrap_err();

        assert!(error.contains(LAB_FILE), "{error}");
    }

    #[test]
    fn one_missing_file_is_an_error() {
        let dir = TempDir::new("missing");
        let store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();
        fs::remove_file(dir.file(NOTES_FILE)).unwrap();

        let error = store.load().unwrap_err();

        assert!(error.contains(NOTES_FILE), "{error}");
    }

    #[test]
    fn all_missing_files_give_empty_classroom() {
        let dir = TempDir::new("empty");
        let store = JsonDirStore::new(dir.path());

        let loaded = store.load().unwrap();

        assert!(loaded.roster.users.is_empty());
        assert!(loaded.roster.students.is_empty());
        assert!(loaded.lab.computers.is_empty());
        assert!(loaded.notebook.is_empty());
        assert!(loaded.queue.is_empty());
        assert!(loaded.lab.room_layout.positions.is_empty());
        assert_eq!(loaded.schema_version, 1);
    }

    #[test]
    fn legacy_file_is_migrated_and_renamed() {
        let dir = TempDir::new("migrate");
        let legacy = dir.file("classroom.json");
        let original = sample();

        save_json(&legacy, &original).unwrap();

        let store = JsonDirStore::open(dir.file("classroom_data"));
        let loaded = store.load().unwrap();

        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&original).unwrap()
        );

        assert!(!legacy.exists());
        assert!(dir.file("classroom.json.migrated").exists());

        for name in FILE_NAMES {
            assert!(
                dir.file("classroom_data").join(name).exists(),
                "{name} was not written"
            );
        }

        assert!(store.take_notice().is_some());
        assert!(store.take_notice().is_none());
    }

    #[test]
    fn second_start_does_not_migrate_again() {
        let dir = TempDir::new("migrate_twice");
        let legacy = dir.file("classroom.json");

        save_json(&legacy, &sample()).unwrap();

        JsonDirStore::open(dir.file("classroom_data"))
            .load()
            .unwrap();

        let migrated = dir.file("classroom.json.migrated");
        fs::write(&migrated, b"first migration").unwrap();
        fs::write(&legacy, b"{ not json").unwrap();

        let store = JsonDirStore::open(dir.file("classroom_data"));

        assert!(store.take_notice().is_none());

        let loaded = store.load().unwrap();

        assert!(!loaded.roster.users.is_empty());
        assert_eq!(fs::read(&migrated).unwrap(), b"first migration".to_vec());
        assert!(legacy.exists());
    }

    #[test]
    fn backup_rotation_keeps_five() {
        let dir = TempDir::new("backup_rotation");
        let store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();

        let root = dir.path().join("backup");

        for index in 1..=6 {
            fs::create_dir_all(root.join(format!("2000010{index}-000000"))).unwrap();
        }

        store.load().unwrap();

        let mut names: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();

        names.sort();

        assert_eq!(names.len(), 5);
        assert!(!names.contains(&String::from("20000101-000000")));
        assert!(!names.contains(&String::from("20000102-000000")));
    }
}
