use super::*;
use core::mem::size_of;

// Translation scaffold for OpenJPEG core module `function_list`.

const OPJ_VALIDATION_SIZE: u32 = 10;

pub type opj_procedure = OpjStubField;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_procedure_list {
    /// C type: `OPJ_UINT32`
    pub m_nb_procedures: u32,
    /// C type: `OPJ_UINT32`
    pub m_nb_max_procedures: u32,
    /// C type: `opj_procedure *`
    pub m_procedures: *mut core::ffi::c_void,
}

/// Original C function: `opj_procedure_list_create` (openjpeg/src/lib/openjp2/function_list.c:39).
pub unsafe fn opj_procedure_list_create() -> OpjStubField {
    let l_validation = opj_malloc::opj_calloc(1, size_of::<opj_procedure_list>());
    if l_validation == 0 {
        return 0;
    }

    let l_validation_ptr = l_validation as *mut opj_procedure_list;
    (*l_validation_ptr).m_nb_max_procedures = OPJ_VALIDATION_SIZE;
    (*l_validation_ptr).m_procedures =
        opj_malloc::opj_calloc(OPJ_VALIDATION_SIZE as usize, size_of::<opj_procedure>())
            as *mut core::ffi::c_void;

    if (*l_validation_ptr).m_procedures.is_null() {
        opj_malloc::opj_free(l_validation);
        return 0;
    }

    l_validation
}

/// Original C function: `opj_procedure_list_destroy` (openjpeg/src/lib/openjp2/function_list.c:58).
pub unsafe fn opj_procedure_list_destroy(p_list: OpjStubField) {
    if p_list == 0 {
        return;
    }

    let p_list = p_list as *mut opj_procedure_list;
    if !(*p_list).m_procedures.is_null() {
        opj_malloc::opj_free((*p_list).m_procedures as OpjStubField);
    }
    opj_malloc::opj_free(p_list as OpjStubField);
}

/// Original C function: `opj_procedure_list_add_procedure` (openjpeg/src/lib/openjp2/function_list.c:70).
pub unsafe fn opj_procedure_list_add_procedure(
    p_validation_list: OpjStubField,
    p_procedure: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    debug_assert!(p_manager != 0);

    let p_validation_list = p_validation_list as *mut opj_procedure_list;
    if (*p_validation_list).m_nb_max_procedures == (*p_validation_list).m_nb_procedures {
        (*p_validation_list).m_nb_max_procedures += OPJ_VALIDATION_SIZE;
        let new_procedures = opj_malloc::opj_realloc(
            (*p_validation_list).m_procedures as OpjStubField,
            (*p_validation_list).m_nb_max_procedures as usize * size_of::<opj_procedure>(),
        ) as *mut opj_procedure;

        if new_procedures.is_null() {
            opj_malloc::opj_free((*p_validation_list).m_procedures as OpjStubField);
            (*p_validation_list).m_nb_max_procedures = 0;
            (*p_validation_list).m_nb_procedures = 0;
            event::opj_event_msg(
                p_manager as *mut event::opj_event_mgr,
                event::EVT_ERROR,
                c"Not enough memory to add a new validation procedure\n".as_ptr(),
            );
            return 0;
        } else {
            (*p_validation_list).m_procedures = new_procedures as *mut core::ffi::c_void;
        }
    }

    let procedures = (*p_validation_list).m_procedures as *mut opj_procedure;
    *procedures.add((*p_validation_list).m_nb_procedures as usize) = p_procedure;
    (*p_validation_list).m_nb_procedures += 1;

    1
}

/// Original C function: `opj_procedure_list_get_nb_procedures` (openjpeg/src/lib/openjp2/function_list.c:102).
pub unsafe fn opj_procedure_list_get_nb_procedures(p_validation_list: OpjStubField) -> u32 {
    (*(p_validation_list as *mut opj_procedure_list)).m_nb_procedures
}

/// Original C function: `opj_procedure_list_get_first_procedure` (openjpeg/src/lib/openjp2/function_list.c:108).
pub unsafe fn opj_procedure_list_get_first_procedure(
    p_validation_list: OpjStubField,
) -> OpjStubField {
    (*(p_validation_list as *mut opj_procedure_list)).m_procedures as OpjStubField
}

/// Original C function: `opj_procedure_list_clear` (openjpeg/src/lib/openjp2/function_list.c:114).
pub unsafe fn opj_procedure_list_clear(p_validation_list: OpjStubField) {
    (*(p_validation_list as *mut opj_procedure_list)).m_nb_procedures = 0;
}
