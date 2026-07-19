//! Ordered lists of validation/procedure callbacks run during encode/decode setup.
//!
//! Translated from the OpenJPEG core module `function_list`.

use super::{cio, event};

// Translation scaffold for OpenJPEG core module `function_list`.

const OPJ_VALIDATION_SIZE: usize = 10;

/// Executable codec procedure used by J2K/JP2 setup pipelines.
pub trait Procedure<C> {
    fn run(
        &mut self,
        codec: &mut C,
        stream: &mut dyn cio::CodecStream,
        events: &mut dyn event::EventReporter,
    ) -> Result<(), ProcedureError>;
}

/// Failure returned by a codec setup/read/write procedure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcedureError;

/// Ordered procedure pipeline for codec validation and execution phases.
#[derive(Default)]
pub struct ProcedureList<C> {
    pub procedures: Vec<Box<dyn Procedure<C>>>,
}

impl<C: 'static> ProcedureList<C> {
    pub fn add<P>(&mut self, procedure: P)
    where
        P: Procedure<C> + 'static,
    {
        if self.procedures.capacity() == 0 {
            self.procedures.reserve(OPJ_VALIDATION_SIZE);
        }
        self.procedures.push(Box::new(procedure));
    }
}
