use super::*;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `tgt`.

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tgt_node {
    /// C type: `struct opj_tgt_node *`
    pub parent: *mut opj_tgt_node,
    /// C type: `OPJ_INT32`
    pub value: i32,
    /// C type: `OPJ_INT32`
    pub low: i32,
    /// C type: `OPJ_UINT32`
    pub known: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tgt_tree {
    /// C type: `OPJ_UINT32`
    pub numleafsh: u32,
    /// C type: `OPJ_UINT32`
    pub numleafsv: u32,
    /// C type: `OPJ_UINT32`
    pub numnodes: u32,
    /// C type: `opj_tgt_node_t *`
    pub nodes: *mut opj_tgt_node,
    /// C type: `OPJ_UINT32`
    pub nodes_size: u32,
}

/// Original C function: `opj_tgt_create` (openjpeg/src/lib/openjp2/tgt.c:48).
pub unsafe fn opj_tgt_create(
    numleafsh: u32,
    numleafsv: u32,
    p_manager: OpjStubField,
) -> OpjStubField {
    let mut nplh = [0i32; 32];
    let mut nplv = [0i32; 32];
    let mut numlvls = 0u32;
    let tree = opj_malloc::opj_calloc(1, size_of::<opj_tgt_tree>()) as *mut opj_tgt_tree;

    if tree.is_null() {
        event::opj_event_msg(
            p_manager as *mut event::opj_event_mgr,
            event::EVT_ERROR,
            b"Not enough memory to create Tag-tree\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    (*tree).numleafsh = numleafsh;
    (*tree).numleafsv = numleafsv;

    nplh[0] = numleafsh as i32;
    nplv[0] = numleafsv as i32;
    (*tree).numnodes = 0;
    loop {
        let n = (nplh[numlvls as usize] * nplv[numlvls as usize]) as u32;
        nplh[numlvls as usize + 1] = (nplh[numlvls as usize] + 1) / 2;
        nplv[numlvls as usize + 1] = (nplv[numlvls as usize] + 1) / 2;
        (*tree).numnodes = (*tree).numnodes.wrapping_add(n);
        numlvls += 1;
        if n <= 1 {
            break;
        }
    }

    if (*tree).numnodes == 0 {
        opj_malloc::opj_free(tree as OpjStubField);
        return 0;
    }

    (*tree).nodes = opj_malloc::opj_calloc((*tree).numnodes as usize, size_of::<opj_tgt_node>())
        as *mut opj_tgt_node;
    if (*tree).nodes.is_null() {
        event::opj_event_msg(
            p_manager as *mut event::opj_event_mgr,
            event::EVT_ERROR,
            b"Not enough memory to create Tag-tree nodes\n\0".as_ptr() as *const i8,
        );
        opj_malloc::opj_free(tree as OpjStubField);
        return 0;
    }
    (*tree).nodes_size = (*tree)
        .numnodes
        .wrapping_mul(size_of::<opj_tgt_node>() as u32);

    let mut node = (*tree).nodes;
    let mut parent_node = (*tree)
        .nodes
        .add(((*tree).numleafsh * (*tree).numleafsv) as usize);
    let mut parent_node0 = parent_node;

    for i in 0..numlvls - 1 {
        for j in 0..nplv[i as usize] {
            let mut k = nplh[i as usize];
            loop {
                k -= 1;
                if k < 0 {
                    break;
                }
                (*node).parent = parent_node;
                node = node.add(1);
                k -= 1;
                if k >= 0 {
                    (*node).parent = parent_node;
                    node = node.add(1);
                }
                parent_node = parent_node.add(1);
            }
            if (j & 1) != 0 || j == nplv[i as usize] - 1 {
                parent_node0 = parent_node;
            } else {
                parent_node = parent_node0;
                parent_node0 = parent_node0.add(nplh[i as usize] as usize);
            }
        }
    }
    (*node).parent = ptr::null_mut();
    opj_tgt_reset(tree as OpjStubField);
    tree as OpjStubField
}

/// Original C function: `opj_tgt_init` (openjpeg/src/lib/openjp2/tgt.c:136).
pub unsafe fn opj_tgt_init(
    p_tree: OpjStubField,
    p_num_leafs_h: u32,
    p_num_leafs_v: u32,
    p_manager: OpjStubField,
) -> OpjStubField {
    let p_tree = p_tree as *mut opj_tgt_tree;
    let mut l_nplh = [0i32; 32];
    let mut l_nplv = [0i32; 32];

    if p_tree.is_null() {
        return 0;
    }

    if (*p_tree).numleafsh != p_num_leafs_h || (*p_tree).numleafsv != p_num_leafs_v {
        (*p_tree).numleafsh = p_num_leafs_h;
        (*p_tree).numleafsv = p_num_leafs_v;

        let mut l_num_levels = 0u32;
        l_nplh[0] = p_num_leafs_h as i32;
        l_nplv[0] = p_num_leafs_v as i32;
        (*p_tree).numnodes = 0;
        loop {
            let n = (l_nplh[l_num_levels as usize] * l_nplv[l_num_levels as usize]) as u32;
            l_nplh[l_num_levels as usize + 1] = (l_nplh[l_num_levels as usize] + 1) / 2;
            l_nplv[l_num_levels as usize + 1] = (l_nplv[l_num_levels as usize] + 1) / 2;
            (*p_tree).numnodes = (*p_tree).numnodes.wrapping_add(n);
            l_num_levels += 1;
            if n <= 1 {
                break;
            }
        }

        if (*p_tree).numnodes == 0 {
            opj_tgt_destroy(p_tree as OpjStubField);
            return 0;
        }

        let l_node_size = (*p_tree)
            .numnodes
            .wrapping_mul(size_of::<opj_tgt_node>() as u32);
        if l_node_size > (*p_tree).nodes_size {
            let new_nodes =
                opj_malloc::opj_realloc((*p_tree).nodes as OpjStubField, l_node_size as usize)
                    as *mut opj_tgt_node;
            if new_nodes.is_null() {
                event::opj_event_msg(
                    p_manager as *mut event::opj_event_mgr,
                    event::EVT_ERROR,
                    b"Not enough memory to reinitialize the tag tree\n\0".as_ptr() as *const i8,
                );
                opj_tgt_destroy(p_tree as OpjStubField);
                return 0;
            }
            (*p_tree).nodes = new_nodes;
            ptr::write_bytes(
                ((*p_tree).nodes as *mut u8).add((*p_tree).nodes_size as usize),
                0,
                (l_node_size - (*p_tree).nodes_size) as usize,
            );
            (*p_tree).nodes_size = l_node_size;
        }

        let mut l_node = (*p_tree).nodes;
        let mut l_parent_node = (*p_tree)
            .nodes
            .add(((*p_tree).numleafsh * (*p_tree).numleafsv) as usize);
        let mut l_parent_node0 = l_parent_node;

        for i in 0..l_num_levels - 1 {
            for j in 0..l_nplv[i as usize] {
                let mut k = l_nplh[i as usize];
                loop {
                    k -= 1;
                    if k < 0 {
                        break;
                    }
                    (*l_node).parent = l_parent_node;
                    l_node = l_node.add(1);
                    k -= 1;
                    if k >= 0 {
                        (*l_node).parent = l_parent_node;
                        l_node = l_node.add(1);
                    }
                    l_parent_node = l_parent_node.add(1);
                }
                if (j & 1) != 0 || j == l_nplv[i as usize] - 1 {
                    l_parent_node0 = l_parent_node;
                } else {
                    l_parent_node = l_parent_node0;
                    l_parent_node0 = l_parent_node0.add(l_nplh[i as usize] as usize);
                }
            }
        }
        (*l_node).parent = ptr::null_mut();
    }
    opj_tgt_reset(p_tree as OpjStubField);

    p_tree as OpjStubField
}

/// Original C function: `opj_tgt_destroy` (openjpeg/src/lib/openjp2/tgt.c:223).
pub unsafe fn opj_tgt_destroy(p_tree: OpjStubField) {
    let p_tree = p_tree as *mut opj_tgt_tree;
    if p_tree.is_null() {
        return;
    }

    if !(*p_tree).nodes.is_null() {
        opj_malloc::opj_free((*p_tree).nodes as OpjStubField);
        (*p_tree).nodes = ptr::null_mut();
    }
    opj_malloc::opj_free(p_tree as OpjStubField);
}

/// Original C function: `opj_tgt_reset` (openjpeg/src/lib/openjp2/tgt.c:236).
pub unsafe fn opj_tgt_reset(p_tree: OpjStubField) {
    let p_tree = p_tree as *mut opj_tgt_tree;
    if p_tree.is_null() {
        return;
    }

    let mut current_node = (*p_tree).nodes;
    for _ in 0..(*p_tree).numnodes {
        (*current_node).value = 999;
        (*current_node).low = 0;
        (*current_node).known = 0;
        current_node = current_node.add(1);
    }
}

/// Original C function: `opj_tgt_setvalue` (openjpeg/src/lib/openjp2/tgt.c:254).
pub unsafe fn opj_tgt_setvalue(tree: OpjStubField, leafno: u32, value: i32) {
    let tree = tree as *mut opj_tgt_tree;
    let mut node = (*tree).nodes.add(leafno as usize);
    while !node.is_null() && (*node).value > value {
        (*node).value = value;
        node = (*node).parent;
    }
}

/// Original C function: `opj_tgt_encode` (openjpeg/src/lib/openjp2/tgt.c:264).
pub unsafe fn opj_tgt_encode(
    bio: *mut bio::opj_bio,
    tree: OpjStubField,
    leafno: u32,
    threshold: i32,
) {
    let tree = tree as *mut opj_tgt_tree;
    let mut stk = [ptr::null_mut::<opj_tgt_node>(); 31];
    let mut stkptr = 0usize;
    let mut node = (*tree).nodes.add(leafno as usize);

    while !(*node).parent.is_null() {
        stk[stkptr] = node;
        stkptr += 1;
        node = (*node).parent;
    }

    let mut low = 0;
    loop {
        if low > (*node).low {
            (*node).low = low;
        } else {
            low = (*node).low;
        }

        while low < threshold {
            if low >= (*node).value {
                if (*node).known == 0 {
                    bio::opj_bio_putbit(bio as OpjStubField, 1);
                    (*node).known = 1;
                }
                break;
            }
            bio::opj_bio_putbit(bio as OpjStubField, 0);
            low += 1;
        }

        (*node).low = low;
        if stkptr == 0 {
            break;
        }
        stkptr -= 1;
        node = stk[stkptr];
    }
}

/// Original C function: `opj_tgt_decode` (openjpeg/src/lib/openjp2/tgt.c:307).
pub unsafe fn opj_tgt_decode(
    bio: *mut bio::opj_bio,
    tree: OpjStubField,
    leafno: u32,
    threshold: i32,
) -> u32 {
    let tree = tree as *mut opj_tgt_tree;
    let mut stk = [ptr::null_mut::<opj_tgt_node>(); 31];
    let mut stkptr = 0usize;
    let mut node = (*tree).nodes.add(leafno as usize);

    while !(*node).parent.is_null() {
        stk[stkptr] = node;
        stkptr += 1;
        node = (*node).parent;
    }

    let mut low = 0;
    loop {
        if low > (*node).low {
            (*node).low = low;
        } else {
            low = (*node).low;
        }
        while low < threshold && low < (*node).value {
            if bio::opj_bio_read(bio as OpjStubField, 1) != 0 {
                (*node).value = low;
            } else {
                low += 1;
            }
        }
        (*node).low = low;
        if stkptr == 0 {
            break;
        }
        stkptr -= 1;
        node = stk[stkptr];
    }

    if (*node).value < threshold {
        1
    } else {
        0
    }
}
