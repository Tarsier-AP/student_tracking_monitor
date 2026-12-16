use crate::storage::data::AppData;

pub trait ClassroomStore {
    fn load(&mut self) -> Result<AppData, String>;
    fn save(&mut self, data: &AppData) -> Result<(), String>;
    fn location(&self) -> String;

    fn take_notice(&mut self) -> Option<String> {
        None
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
    fn load(&mut self) -> Result<AppData, String> {
        if self.fail_load.get() {
            return Err(String::from("не удалось прочитать данные"));
        }

        Ok(self.data.borrow().clone())
    }

    fn save(&mut self, data: &AppData) -> Result<(), String> {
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
