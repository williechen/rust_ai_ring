#[derive(Clone, Copy)]
pub(crate) struct ChatTicket {
    pub generation: u64,
    pub edit: u64,
}
