macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            Hash,
            Ord,
            PartialOrd,
            serde::Deserialize,
            serde::Serialize,
        )]
        pub struct $name(pub u64);

        impl $name {
            #[cfg(test)]
            pub fn new(value: u64) -> Self {
                Self(value)
            }
        }
    };
}

pub const MAX_TEXT_LEN: usize = 256;

pub mod computer;
pub mod error;
pub mod note;
pub mod queue;
pub mod room_layout;
pub mod student;
pub mod user;

pub use computer::{Computer, ComputerAvailability, ComputerDetails, ComputerId};

pub use note::{Note, NoteBook};

pub use queue::WaitingQueue;

pub use room_layout::{ComputerPosition, MAX_GRID_DIMENSION, RoomLayout};

pub use student::{PresenceStatus, Student, StudentDetails, StudentId};

pub use user::{Role, User, UserId};
