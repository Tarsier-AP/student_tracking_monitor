mod computers;
mod main;
mod queue;
mod students;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tab {
    Main,
    Students,
    #[default]
    Computers,
    Queue,
}
