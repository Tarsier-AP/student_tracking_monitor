// The UI refactor wires these in after T1; the module is unused until then.
#![allow(dead_code)]

use std::path::PathBuf;

use crate::storage::data::AppData;
use crate::storage::json::{load_json_or_default, save_json};

pub trait ClassroomStore {
    fn load(&self) -> Result<AppData, String>;
    fn save(&self, data: &AppData) -> Result<(), String>;
    fn location(&self) -> String;
}

pub struct JsonFileStore {
    path: PathBuf,
}

impl JsonFileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl ClassroomStore for JsonFileStore {
    fn load(&self) -> Result<AppData, String> {
        load_json_or_default(&self.path).map_err(|error| error.to_string())
    }

    fn save(&self, data: &AppData) -> Result<(), String> {
        save_json(&self.path, data).map_err(|error| error.to_string())
    }

    fn location(&self) -> String {
        self.path.display().to_string()
    }
}

#[cfg(test)]
#[derive(Clone, Default)]
pub struct MemoryStore {
    data: std::rc::Rc<std::cell::RefCell<AppData>>,
    fail_load: std::rc::Rc<std::cell::Cell<bool>>,
    fail_saves: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(test)]
impl MemoryStore {
    pub fn new(data: AppData) -> Self {
        Self {
            data: std::rc::Rc::new(std::cell::RefCell::new(data)),
            ..Self::default()
        }
    }

    pub fn set_fail_load(&self, fail: bool) {
        self.fail_load.set(fail);
    }

    pub fn set_fail_saves(&self, fail: bool) {
        self.fail_saves.set(fail);
    }

    pub fn stored_data(&self) -> AppData {
        self.data.borrow().clone()
    }
}

#[cfg(test)]
impl ClassroomStore for MemoryStore {
    fn load(&self) -> Result<AppData, String> {
        if self.fail_load.get() {
            return Err(String::from("не удалось прочитать данные"));
        }

        Ok(self.data.borrow().clone())
    }

    fn save(&self, data: &AppData) -> Result<(), String> {
        if self.fail_saves.get() {
            return Err(String::from("не удалось записать данные"));
        }

        *self.data.borrow_mut() = data.clone();
        Ok(())
    }

    fn location(&self) -> String {
        String::from("memory")
    }
}
