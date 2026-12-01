mod computers;
mod main;
mod queue;
mod students;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tab {
    #[default]
    Main,
    Students,
    Computers,
    Queue,
}
