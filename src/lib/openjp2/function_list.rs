use super::{cio, event};

// Translation scaffold for OpenJPEG core module `function_list`.

const OPJ_VALIDATION_SIZE: usize = 10;

// Still unsafe because registered J2K/JP2 procedures currently dereference raw
// codec, stream, and event-manager pointers at their module boundaries.
pub type Procedure<C> = unsafe fn(*mut C, *mut cio::Stream, *mut event::opj_event_mgr) -> bool;

#[derive(Clone, Debug)]
pub struct ProcedureList<C> {
    pub procedures: Vec<Procedure<C>>,
}

impl<C> Default for ProcedureList<C> {
    fn default() -> Self {
        Self {
            procedures: Vec::with_capacity(OPJ_VALIDATION_SIZE),
        }
    }
}

impl<C> ProcedureList<C> {
    pub fn add(&mut self, procedure: Procedure<C>) {
        self.procedures.push(procedure);
    }

    pub fn clear(&mut self) {
        self.procedures.clear();
    }
}
