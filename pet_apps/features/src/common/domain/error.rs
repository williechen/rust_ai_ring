use crate::common::domain::PetCommand;
use crate::common::domain::PetState;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PetError {
    #[error("cannot execute {command:?} while pet is {state:?}")]
    InvalidTransition {
        state: PetState,
        command: PetCommand,
    },
}
