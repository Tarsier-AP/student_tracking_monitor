use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::i18n::trf;
use crate::models::{Computer, NoteBook, RoomLayout, Student, User, UserId, WaitingQueue};
use crate::storage::data::AppData;
use crate::storage::json::{load_json_or_default, sync_dir, write_bytes_atomic};
use crate::storage::store::ClassroomStore;

const PEOPLE_FILE: &str = "people.json";
const LAB_FILE: &str = "lab.json";
const NOTES_FILE: &str = "notes.json";
const STATE_FILE: &str = "state.json";
const FILE_NAMES: [&str; 4] = [PEOPLE_FILE, LAB_FILE, NOTES_FILE, STATE_FILE];
const BACKUP_DIR: &str = "backup";
const MAX_BACKUPS: usize = 5;
const LEGACY_FILE: &str = "classroom.json";
const GENERATIONS_DIR: &str = "generations";
const MANIFEST_FILE: &str = "current.json";
const MAX_GENERATION_ATTEMPTS: u64 = 1000;

#[derive(Serialize, Deserialize)]
struct Manifest {
    generation: u64,
}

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

#[cfg(test)]
#[derive(PartialEq, Eq)]
enum FailPoint {
    AfterFile(&'static str),
    BeforeCommit,
}

pub struct JsonDirStore {
    dir: PathBuf,
    written: Option<[u64; 4]>,
    notice: Option<String>,
    backed_up: bool,
    #[cfg(test)]
    fail_at: Option<FailPoint>,
}

impl JsonDirStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            written: None,
            notice: None,
            backed_up: false,
            #[cfg(test)]
            fail_at: None,
        }
    }

    pub fn open(dir: impl Into<PathBuf>) -> Self {
        let mut store = Self::new(dir);
        store.migrate_legacy();
        store
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn manifest_path(&self) -> PathBuf {
        self.path(MANIFEST_FILE)
    }

    fn generations_root(&self) -> PathBuf {
        self.path(GENERATIONS_DIR)
    }

    fn generation_dir(&self, generation: u64) -> PathBuf {
        self.generations_root().join(generation_name(generation))
    }

    fn migrate_legacy(&mut self) {
        if self.manifest_path().exists()
            || !self.generation_ids().is_empty()
            || FILE_NAMES.iter().any(|name| self.path(name).exists())
        {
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
            #[rustfmt::skip]
             Ok(migrated) => trf("Данные перенесены из {0} в {1} (старый файл сохранён как {2})", &[
                 &legacy.display().to_string(),
                 &self.dir.display().to_string(),
                 &migrated.display().to_string(),
             ]),
            #[rustfmt::skip]
             Err(error) => trf("Не удалось перенести {0}: {1}", &[&legacy.display().to_string(), &error]),
        };

        self.notice = Some(notice);
    }

    fn migrate_from(&mut self, legacy: &Path) -> Result<PathBuf, String> {
        let data = load_json_or_default::<AppData>(legacy).map_err(|error| error.to_string())?;
        let data = data.finish_load()?;

        #[rustfmt::skip]
         fs::create_dir_all(&self.dir).map_err(|error| trf("Не удалось создать {0}: {1}", &[
             &self.dir.display().to_string(),
             &error.to_string(),
         ]))?;

        self.save(&data)?;

        let migrated = migrated_path(legacy);
        #[rustfmt::skip]
         fs::rename(legacy, &migrated).map_err(|error| trf("Не удалось переименовать {0}: {1}", &[
             &legacy.display().to_string(),
             &error.to_string(),
         ]))?;
        Ok(migrated)
    }

    fn read_manifest(&self) -> Result<Option<Manifest>, String> {
        let Some(bytes) = read_file(&self.dir, MANIFEST_FILE)? else {
            return Ok(None);
        };

        let manifest = serde_json::from_slice(&bytes).map_err(|error| {
            trf(
                "Файл {0} повреждён: {1}",
                &[MANIFEST_FILE, &error.to_string()],
            )
        })?;

        Ok(Some(manifest))
    }

    fn newest_complete_generation(&self) -> Option<PathBuf> {
        self.generation_ids()
            .into_iter()
            .filter(|generation| self.is_complete(*generation))
            .max()
            .map(|generation| self.generation_dir(generation))
    }

    fn is_complete(&self, generation: u64) -> bool {
        let dir = self.generation_dir(generation);

        FILE_NAMES.iter().all(|name| dir.join(name).is_file())
    }

    fn active_source(&self) -> Result<PathBuf, String> {
        if let Some(manifest) = self.read_manifest()? {
            return Ok(self.generation_dir(manifest.generation));
        }

        if let Some(generation) = self.newest_complete_generation() {
            return Ok(generation);
        }

        Ok(self.dir.clone())
    }

    fn generation_ids(&self) -> Vec<u64> {
        let Ok(entries) = fs::read_dir(self.generations_root()) else {
            return Vec::new();
        };

        entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let generation = name.parse::<u64>().ok()?;

                (name == generation_name(generation)).then_some(generation)
            })
            .collect()
    }

    fn create_generation(&self) -> Result<u64, String> {
        let root = self.generations_root();

        fs::create_dir_all(&root).map_err(|error| {
            trf(
                "Не удалось создать {0}: {1}",
                &[&root.display().to_string(), &error.to_string()],
            )
        })?;

        let mut generation = self.generation_ids().into_iter().max().unwrap_or(0) + 1;
        let mut last_error = None;

        for _ in 0..MAX_GENERATION_ATTEMPTS {
            match fs::create_dir(self.generation_dir(generation)) {
                Ok(()) => return Ok(generation),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    last_error = Some(error);
                    generation += 1;
                }
                Err(error) => {
                    let path = self.generation_dir(generation);
                    #[rustfmt::skip]
                     return Err(trf("Не удалось создать {0}: {1}", &[
                         &path.display().to_string(),
                         &error.to_string(),
                     ]));
                }
            }
        }

        let error = last_error
            .map(|error| error.to_string())
            .unwrap_or_default();

        Err(trf(
            "Не удалось создать {0}: {1}",
            &[&root.display().to_string(), &error],
        ))
    }

    fn prune_generations(&self, active: u64, previous: Option<u64>) {
        let generations = self.generation_ids();
        let previous =
            previous.filter(|generation| *generation < active && self.is_complete(*generation));

        for generation in generations {
            if generation < active && Some(generation) != previous {
                let _ = fs::remove_dir_all(self.generation_dir(generation));
            }
        }
    }

    fn stage(&self, target: &Path, files: [(&'static str, Vec<u8>); 4]) -> Result<(), String> {
        for (name, bytes) in files {
            write_bytes_atomic(&target.join(name), &bytes).map_err(|error| {
                trf("Не удалось записать {0}: {1}", &[name, &error.to_string()])
            })?;

            #[cfg(test)]
            if self.fail_at == Some(FailPoint::AfterFile(name)) {
                return Err(String::from("сбой записи (тест)"));
            }
        }

        sync_dir(target).map_err(|error| {
            trf(
                "Не удалось сохранить {0}: {1}",
                &[&target.display().to_string(), &error.to_string()],
            )
        })
    }

    fn backup_once(&mut self, source: &Path) {
        if self.backed_up {
            return;
        }

        self.backed_up = true;

        let _ = self.backup(source);
    }

    fn backup(&self, source: &Path) -> std::io::Result<()> {
        let root = self.dir.join(BACKUP_DIR);
        let stamp = jiff::Timestamp::now().strftime("%Y%m%d-%H%M%S").to_string();
        let target = root.join(&stamp);

        fs::create_dir_all(&target)?;

        for name in FILE_NAMES {
            fs::copy(source.join(name), target.join(name))?;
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
    fn load(&mut self) -> Result<AppData, String> {
        self.written = None;

        let source = self.active_source()?;

        let files = [
            read_file(&source, PEOPLE_FILE)?,
            read_file(&source, LAB_FILE)?,
            read_file(&source, NOTES_FILE)?,
            read_file(&source, STATE_FILE)?,
        ];

        if files.iter().all(Option::is_none) {
            if source == self.dir {
                return AppData::default().finish_load();
            }

            return Err(trf(
                "Поколение данных {0} не найдено",
                &[&source.display().to_string()],
            ));
        }

        let hashes: [Option<u64>; 4] =
            std::array::from_fn(|index| files[index].as_ref().map(|bytes| fingerprint(bytes)));

        let [people, lab, notes, state] = files;

        let parts = Parts {
            people: decode(PEOPLE_FILE, people)?,
            lab: decode(LAB_FILE, lab)?,
            notes: decode(NOTES_FILE, notes)?,
            state: decode(STATE_FILE, state)?,
        };

        let data = join(parts).finish_load()?;

        if let [Some(people), Some(lab), Some(notes), Some(state)] = hashes {
            self.written = Some([people, lab, notes, state]);
        }

        self.backup_once(&source);

        Ok(data)
    }

    fn save(&mut self, data: &AppData) -> Result<(), String> {
        let parts = split(data);

        let files = [
            (PEOPLE_FILE, encode(PEOPLE_FILE, &parts.people)?),
            (LAB_FILE, encode(LAB_FILE, &parts.lab)?),
            (NOTES_FILE, encode(NOTES_FILE, &parts.notes)?),
            (STATE_FILE, encode(STATE_FILE, &parts.state)?),
        ];

        let hashes: [u64; 4] = std::array::from_fn(|index| fingerprint(&files[index].1));

        if self.written == Some(hashes) {
            return Ok(());
        }

        fs::create_dir_all(&self.dir).map_err(|error| {
            format!(
                "Не удалось создавать папку данных {}: {error}",
                self.dir.display()
            )
        })?;

        let generation = self.create_generation()?;
        let target = self.generation_dir(generation);

        let staged = self.stage(&target, files);

        if let Err(error) = staged {
            let _ = fs::remove_dir_all(&target);
            return Err(error);
        }

        #[cfg(test)]
        if self.fail_at == Some(FailPoint::BeforeCommit) {
            let _ = fs::remove_dir_all(&target);
            return Err(String::from("сбой перед фиксацией (тест)"));
        }

        let manifest = Manifest { generation };

        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|error| {
            trf(
                "Не удалось сериализовать {0}: {1}",
                &[MANIFEST_FILE, &error.to_string()],
            )
        })?;

        let synced = sync_dir(&self.generations_root()).and_then(|()| sync_dir(&self.dir));

        if let Err(error) = synced {
            let _ = fs::remove_dir_all(&target);
            return Err(trf(
                "Не удалось сохранить {0}: {1}",
                &[&self.dir.display().to_string(), &error.to_string()],
            ));
        }

        let previous = self
            .read_manifest()
            .ok()
            .flatten()
            .map(|manifest| manifest.generation);

        if let Err(error) = write_bytes_atomic(&self.manifest_path(), &bytes) {
            let _ = fs::remove_dir_all(&target);
            return Err(trf(
                "Не удалось записать {0}: {1}",
                &[MANIFEST_FILE, &error.to_string()],
            ));
        }

        let _ = sync_dir(&self.dir);

        self.written = Some(hashes);
        self.prune_generations(generation, previous);

        Ok(())
    }

    fn location(&self) -> String {
        self.dir.display().to_string()
    }

    fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }
}

fn read_file(dir: &Path, name: &str) -> Result<Option<Vec<u8>>, String> {
    match fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        #[rustfmt::skip]
         Err(error) => Err(trf("Не удалось прочитать {0}: {1}", &[
             name,
             &error.to_string(),
         ])),
    }
}

fn decode<T: DeserializeOwned>(name: &str, bytes: Option<Vec<u8>>) -> Result<T, String> {
    let bytes = bytes.ok_or_else(|| trf("Файл {0} не найден", &[name]))?;

    serde_json::from_slice(&bytes)
        .map_err(|error| trf("Файл {0} повреждён: {1}", &[name, &error.to_string()]))
}

fn encode<T: Serialize>(name: &str, value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|error| {
        #[rustfmt::skip]
         let message = trf("Не удалось сериализовать {0}: {1}", &[name, &error.to_string()]);
        message
    })
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

fn generation_name(generation: u64) -> String {
    format!("{generation:020}")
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
    use crate::storage::session::Session;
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

    fn renamed(data: &AppData) -> AppData {
        let mut data = data.clone();
        data.roster.users[0].full_name = String::from("Новое имя");
        data
    }

    fn assert_same(actual: &AppData, expected: &AppData) {
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }

    fn active_generation(dir: &Path) -> PathBuf {
        let manifest: Manifest =
            serde_json::from_slice(&fs::read(dir.join(MANIFEST_FILE)).unwrap()).unwrap();

        dir.join(GENERATIONS_DIR)
            .join(generation_name(manifest.generation))
    }

    fn generation_ids(dir: &Path) -> Vec<u64> {
        let mut ids: Vec<u64> = fs::read_dir(dir.join(GENERATIONS_DIR))
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok()?.parse().ok())
            .collect();

        ids.sort();
        ids
    }

    fn write_legacy(dir: &Path, data: &AppData) {
        let parts = split(data);

        let files = [
            (PEOPLE_FILE, encode(PEOPLE_FILE, &parts.people).unwrap()),
            (LAB_FILE, encode(LAB_FILE, &parts.lab).unwrap()),
            (NOTES_FILE, encode(NOTES_FILE, &parts.notes).unwrap()),
            (STATE_FILE, encode(STATE_FILE, &parts.state).unwrap()),
        ];

        for (name, bytes) in files {
            fs::write(dir.join(name), bytes).unwrap();
        }
    }

    #[test]
    fn round_trip() {
        let dir = TempDir::new("round_trip");
        let original = sample();
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        let active = active_generation(dir.path());

        for name in FILE_NAMES {
            assert!(active.join(name).exists(), "{name} was not written");
        }

        let loaded = store.load().unwrap();

        assert_same(&loaded, &original);
    }

    #[test]
    fn unchanged_save_writes_zero_files() {
        let dir = TempDir::new("unchanged");
        let data = sample();
        let mut store = JsonDirStore::new(dir.path());

        store.save(&data).unwrap();

        let active = active_generation(dir.path());

        for name in FILE_NAMES {
            fs::write(active.join(name), b"untouched").unwrap();
        }

        store.save(&data).unwrap();

        assert_eq!(active_generation(dir.path()), active);
        assert_eq!(generation_ids(dir.path()), vec![1]);

        for name in FILE_NAMES {
            assert_eq!(
                fs::read(active.join(name)).unwrap(),
                b"untouched".to_vec(),
                "{name} was rewritten"
            );
        }
    }

    #[test]
    fn changed_save_commits_a_complete_new_generation() {
        let dir = TempDir::new("changed");
        let data = sample();
        let updated = renamed(&data);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&data).unwrap();
        let first = active_generation(dir.path());

        store.save(&updated).unwrap();
        let second = active_generation(dir.path());

        assert_ne!(first, second);

        for name in FILE_NAMES {
            assert!(second.join(name).exists(), "{name} was not written");
        }

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn successful_saves_keep_the_active_and_previous_generation() {
        let dir = TempDir::new("prune");
        let mut store = JsonDirStore::new(dir.path());
        let mut data = sample();

        for index in 0..3 {
            data.roster.users[0].full_name = format!("Имя {index}");
            store.save(&data).unwrap();
        }

        assert_eq!(generation_ids(dir.path()), vec![2, 3]);

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &data);
    }

    #[test]
    fn failed_save_after_each_file_keeps_previous_snapshot() {
        let dir = TempDir::new("fail_after_file");
        let original = sample();
        let updated = renamed(&original);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        for index in 0..FILE_NAMES.len() {
            let mut failing = JsonDirStore::new(dir.path());
            failing.load().unwrap();
            failing.fail_at = Some(FailPoint::AfterFile(FILE_NAMES[index]));

            assert!(failing.save(&updated).is_err());

            let mut reopened = JsonDirStore::new(dir.path());
            assert_same(&reopened.load().unwrap(), &original);
        }

        let mut saving = JsonDirStore::new(dir.path());
        saving.load().unwrap();
        saving.save(&updated).unwrap();

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn failed_commit_keeps_previous_snapshot() {
        let dir = TempDir::new("fail_commit");
        let original = sample();
        let updated = renamed(&original);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        let mut failing = JsonDirStore::new(dir.path());
        failing.load().unwrap();
        failing.fail_at = Some(FailPoint::BeforeCommit);

        assert!(failing.save(&updated).is_err());

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &original);
    }

    #[test]
    fn uncommitted_complete_generation_is_not_kept_as_previous() {
        let dir = TempDir::new("uncommitted_generation");
        let original = sample();
        let updated = renamed(&original);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();
        let committed = active_generation(dir.path());
        let abandoned = dir.path().join(GENERATIONS_DIR).join(generation_name(2));

        fs::create_dir_all(&abandoned).unwrap();

        for name in FILE_NAMES {
            fs::copy(committed.join(name), abandoned.join(name)).unwrap();
        }

        store.save(&updated).unwrap();

        assert_eq!(generation_ids(dir.path()), vec![1, 3]);

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn pruning_never_removes_a_newer_generation() {
        let dir = TempDir::new("prune_newer");
        let mut store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();

        let active = active_generation(dir.path());
        let newer = dir.path().join(GENERATIONS_DIR).join(generation_name(6));

        fs::create_dir_all(&newer).unwrap();

        for name in FILE_NAMES {
            fs::copy(active.join(name), newer.join(name)).unwrap();
        }

        store.prune_generations(5, Some(4));

        assert!(newer.is_dir());
    }

    #[test]
    fn incomplete_generation_is_ignored_and_pruned() {
        let dir = TempDir::new("incomplete_generation");
        let original = sample();
        let updated = renamed(&original);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        let stale = dir.path().join(GENERATIONS_DIR).join(generation_name(99));

        fs::create_dir_all(&stale).unwrap();
        fs::write(stale.join(PEOPLE_FILE), b"{ half").unwrap();

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &original);

        let mut saving = JsonDirStore::new(dir.path());
        saving.load().unwrap();
        saving.save(&updated).unwrap();

        assert!(!stale.exists());

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn missing_active_generation_is_an_error() {
        let dir = TempDir::new("missing_generation");
        let mut store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();

        fs::remove_dir_all(active_generation(dir.path())).unwrap();

        let error = store.load().unwrap_err();

        assert!(error.contains(GENERATIONS_DIR), "{error}");
    }

    #[test]
    fn legacy_four_files_load_and_save_writes_a_generation() {
        let dir = TempDir::new("legacy_flat");
        let original = sample();
        let updated = renamed(&original);

        write_legacy(dir.path(), &original);

        let mut store = JsonDirStore::new(dir.path());
        assert_same(&store.load().unwrap(), &original);

        assert!(!dir.file(MANIFEST_FILE).exists());

        store.save(&updated).unwrap();

        assert!(dir.file(MANIFEST_FILE).exists());

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn missing_manifest_falls_back_to_newest_complete_generation() {
        let dir = TempDir::new("missing_manifest");
        let original = sample();
        let updated = renamed(&original);
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();
        store.save(&updated).unwrap();

        fs::remove_file(dir.file(MANIFEST_FILE)).unwrap();

        let stale = dir.path().join(GENERATIONS_DIR).join(generation_name(99));
        fs::create_dir_all(&stale).unwrap();
        fs::write(stale.join(PEOPLE_FILE), b"{ half").unwrap();

        let mut reopened = JsonDirStore::new(dir.path());
        assert_same(&reopened.load().unwrap(), &updated);
    }

    #[test]
    fn legacy_migration_retries_after_an_empty_generations_directory() {
        let dir = TempDir::new("migrate_retry");
        let legacy = dir.file("classroom.json");
        let original = sample();

        save_json(&legacy, &original).unwrap();
        fs::create_dir_all(dir.file("classroom_data").join(GENERATIONS_DIR)).unwrap();

        let mut store = JsonDirStore::open(dir.file("classroom_data"));
        let loaded = store.load().unwrap();

        assert_same(&loaded, &original);
        assert!(!legacy.exists());
        assert!(dir.file("classroom.json.migrated").exists());
        assert!(store.take_notice().is_some());
    }

    #[test]
    fn backup_can_be_restored_as_a_legacy_snapshot() {
        let dir = TempDir::new("backup_restore");
        let original = sample();
        let mut store = JsonDirStore::new(dir.path());

        store.save(&original).unwrap();

        let mut reopened = JsonDirStore::new(dir.path());
        reopened.load().unwrap();

        let root = dir.path().join(BACKUP_DIR);

        let mut backups: Vec<PathBuf> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();

        backups.sort();

        let backup = backups.last().unwrap();
        let restored = TempDir::new("backup_restore_target");

        for name in FILE_NAMES {
            fs::copy(backup.join(name), restored.file(name)).unwrap();
        }

        let mut restored_store = JsonDirStore::new(restored.path());
        assert_same(&restored_store.load().unwrap(), &original);
    }

    #[test]
    fn corrupt_file_error_names_it() {
        let dir = TempDir::new("corrupt");
        let mut store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();
        fs::write(active_generation(dir.path()).join(LAB_FILE), b"{ not json").unwrap();

        let error = store.load().unwrap_err();

        assert!(error.contains(LAB_FILE), "{error}");
    }

    #[test]
    fn one_missing_file_is_an_error() {
        let dir = TempDir::new("missing");
        let mut store = JsonDirStore::new(dir.path());

        store.save(&sample()).unwrap();
        fs::remove_file(active_generation(dir.path()).join(NOTES_FILE)).unwrap();

        let error = store.load().unwrap_err();

        assert!(error.contains(NOTES_FILE), "{error}");
    }

    #[test]
    fn all_missing_files_give_empty_classroom() {
        let dir = TempDir::new("empty");
        let mut store = JsonDirStore::new(dir.path());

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

        let mut store = JsonDirStore::open(dir.file("classroom_data"));
        let loaded = store.load().unwrap();

        assert_same(&loaded, &original);

        assert!(!legacy.exists());
        assert!(dir.file("classroom.json.migrated").exists());

        let active = active_generation(&dir.file("classroom_data"));

        for name in FILE_NAMES {
            assert!(active.join(name).exists(), "{name} was not written");
        }

        assert!(store.take_notice().is_some());
        assert!(store.take_notice().is_none());
    }

    #[test]
    fn second_start_does_not_migrate_again() {
        let dir = TempDir::new("migrate_twice");
        let legacy = dir.file("classroom.json");
        save_json(&legacy, &sample()).unwrap();

        let mut first = JsonDirStore::open(dir.file("classroom_data"));
        first.load().unwrap();

        let migrated = dir.file("classroom.json.migrated");
        fs::write(&migrated, b"first migration").unwrap();
        fs::write(&legacy, b"{ not json").unwrap();

        let mut store = JsonDirStore::open(dir.file("classroom_data"));
        assert!(store.take_notice().is_none());

        let loaded = store.load().unwrap();
        assert!(!loaded.roster.users.is_empty());
        assert_eq!(fs::read(&migrated).unwrap(), b"first migration".to_vec());
        assert!(legacy.exists());
    }

    #[test]
    fn backup_rotation_keeps_five() {
        let dir = TempDir::new("backup_rotation");
        let mut store = JsonDirStore::new(dir.path());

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

    #[test]
    fn save_creates_missing_data_folder() {
        let dir = TempDir::new("create_folder");
        let target = dir.path().join("new_dir");
        let mut store = JsonDirStore::new(&target);

        store.save(&sample()).unwrap();

        let active = active_generation(&target);

        for name in FILE_NAMES {
            assert!(active.join(name).exists(), "{name} was not written");
        }
    }

    #[test]
    fn session_opens_missing_folder_and_saves_first_change() {
        let dir = TempDir::new("session_missing_folder");
        let missing = dir.path().join("new_dir");
        let mut session = Session::open(Box::new(JsonDirStore::new(&missing)));

        session
            .change(|data| {
                data.add_computer("PC-01".into(), "101".into(), 2)
                    .map(|_| ())
            })
            .unwrap();

        assert!(!session.is_dirty());

        let active = active_generation(&missing);

        for name in FILE_NAMES {
            assert!(active.join(name).exists(), "{name} was not written");
        }
    }
}
