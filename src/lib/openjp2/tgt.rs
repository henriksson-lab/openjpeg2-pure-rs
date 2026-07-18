use super::bio;
// Translation scaffold for OpenJPEG core module `tgt`.

#[derive(Clone, Copy, Debug, Default)]
pub struct TgtNode {
    pub parent: Option<usize>,
    /// C type: `i32`
    pub value: i32,
    /// C type: `i32`
    pub low: i32,
    /// C type: `u32`
    pub known: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TgtTree {
    /// C type: `u32`
    pub numleafsh: u32,
    /// C type: `u32`
    pub numleafsv: u32,
    /// C type: `u32`
    pub numnodes: u32,
    pub nodes: Vec<TgtNode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TgtError {
    EmptyTree,
}

/// Original C function: `opj_tgt_create` (openjpeg/src/lib/openjp2/tgt.c:48).
pub fn opj_tgt_create(numleafsh: u32, numleafsv: u32) -> Result<Box<TgtTree>, TgtError> {
    let mut nplh = [0i32; 32];
    let mut nplv = [0i32; 32];
    let mut numlvls = 0u32;
    let mut tree = Box::new(TgtTree {
        numleafsh,
        numleafsv,
        numnodes: 0,
        nodes: Vec::new(),
    });

    nplh[0] = numleafsh as i32;
    nplv[0] = numleafsv as i32;
    tree.numnodes = 0;
    loop {
        let n = (nplh[numlvls as usize] * nplv[numlvls as usize]) as u32;
        nplh[numlvls as usize + 1] = (nplh[numlvls as usize] + 1) / 2;
        nplv[numlvls as usize + 1] = (nplv[numlvls as usize] + 1) / 2;
        tree.numnodes = tree.numnodes.wrapping_add(n);
        numlvls += 1;
        if n <= 1 {
            break;
        }
    }

    if tree.numnodes != 0 {
        tree.nodes
            .resize(tree.numnodes as usize, TgtNode::default());

        let mut node = 0usize;
        let mut parent_node = (tree.numleafsh * tree.numleafsv) as usize;
        let mut parent_node0 = parent_node;

        for i in 0..numlvls - 1 {
            for j in 0..nplv[i as usize] {
                let mut k = nplh[i as usize];
                loop {
                    k -= 1;
                    if k < 0 {
                        break;
                    }
                    tree.nodes[node].parent = Some(parent_node);
                    node += 1;
                    k -= 1;
                    if k >= 0 {
                        tree.nodes[node].parent = Some(parent_node);
                        node += 1;
                    }
                    parent_node += 1;
                }
                if (j & 1) != 0 || j == nplv[i as usize] - 1 {
                    parent_node0 = parent_node;
                } else {
                    parent_node = parent_node0;
                    parent_node0 += nplh[i as usize] as usize;
                }
            }
        }
        tree.nodes[node].parent = None;
        opj_tgt_reset(&mut tree);
    }

    (tree.numnodes != 0)
        .then_some(tree)
        .ok_or(TgtError::EmptyTree)
}

/// Original C function: `opj_tgt_init` (openjpeg/src/lib/openjp2/tgt.c:136).
pub fn opj_tgt_init(
    tree: &mut TgtTree,
    p_num_leafs_h: u32,
    p_num_leafs_v: u32,
) -> Result<(), TgtError> {
    let mut l_nplh = [0i32; 32];
    let mut l_nplv = [0i32; 32];

    if tree.numleafsh != p_num_leafs_h || tree.numleafsv != p_num_leafs_v {
        tree.numleafsh = p_num_leafs_h;
        tree.numleafsv = p_num_leafs_v;

        let mut l_num_levels = 0u32;
        l_nplh[0] = p_num_leafs_h as i32;
        l_nplv[0] = p_num_leafs_v as i32;
        tree.numnodes = 0;
        loop {
            let n = (l_nplh[l_num_levels as usize] * l_nplv[l_num_levels as usize]) as u32;
            l_nplh[l_num_levels as usize + 1] = (l_nplh[l_num_levels as usize] + 1) / 2;
            l_nplv[l_num_levels as usize + 1] = (l_nplv[l_num_levels as usize] + 1) / 2;
            tree.numnodes = tree.numnodes.wrapping_add(n);
            l_num_levels += 1;
            if n <= 1 {
                break;
            }
        }

        if tree.numnodes != 0 {
            tree.nodes
                .resize(tree.numnodes as usize, TgtNode::default());

            let mut l_node = 0usize;
            let mut l_parent_node = (tree.numleafsh * tree.numleafsv) as usize;
            let mut l_parent_node0 = l_parent_node;

            for i in 0..l_num_levels - 1 {
                for j in 0..l_nplv[i as usize] {
                    let mut k = l_nplh[i as usize];
                    loop {
                        k -= 1;
                        if k < 0 {
                            break;
                        }
                        tree.nodes[l_node].parent = Some(l_parent_node);
                        l_node += 1;
                        k -= 1;
                        if k >= 0 {
                            tree.nodes[l_node].parent = Some(l_parent_node);
                            l_node += 1;
                        }
                        l_parent_node += 1;
                    }
                    if (j & 1) != 0 || j == l_nplv[i as usize] - 1 {
                        l_parent_node0 = l_parent_node;
                    } else {
                        l_parent_node = l_parent_node0;
                        l_parent_node0 += l_nplh[i as usize] as usize;
                    }
                }
            }
            tree.nodes[l_node].parent = None;
        }
    }
    opj_tgt_reset(tree);

    (tree.numnodes != 0)
        .then_some(())
        .ok_or(TgtError::EmptyTree)
}

/// Original C function: `opj_tgt_reset` (openjpeg/src/lib/openjp2/tgt.c:236).
pub fn opj_tgt_reset(tree: &mut TgtTree) {
    for current_node in tree.nodes.iter_mut().take(tree.numnodes as usize) {
        current_node.value = 999;
        current_node.low = 0;
        current_node.known = false;
    }
}

/// Original C function: `opj_tgt_setvalue` (openjpeg/src/lib/openjp2/tgt.c:254).
pub fn opj_tgt_setvalue(tree: &mut TgtTree, leafno: u32, value: i32) {
    let mut node = Some(leafno as usize);
    while let Some(node_index) = node {
        if tree.nodes[node_index].value <= value {
            break;
        }
        tree.nodes[node_index].value = value;
        node = tree.nodes[node_index].parent;
    }
}

/// Original C function: `opj_tgt_encode` (openjpeg/src/lib/openjp2/tgt.c:264).
pub fn opj_tgt_encode(
    bio: &mut bio::Bio<'_>,
    tree: &mut TgtTree,
    leafno: u32,
    threshold: i32,
) -> Result<(), bio::BioError> {
    let mut stk = [0usize; 31];
    let mut stkptr = 0usize;
    let mut node = leafno as usize;

    while let Some(parent) = tree.nodes[node].parent {
        stk[stkptr] = node;
        stkptr += 1;
        node = parent;
    }

    let mut low = 0;
    loop {
        if low > tree.nodes[node].low {
            tree.nodes[node].low = low;
        } else {
            low = tree.nodes[node].low;
        }

        while low < threshold {
            if low >= tree.nodes[node].value {
                if !tree.nodes[node].known {
                    bio::opj_bio_putbit(bio, 1)?;
                    tree.nodes[node].known = true;
                }
                break;
            }
            bio::opj_bio_putbit(bio, 0)?;
            low += 1;
        }

        tree.nodes[node].low = low;
        if stkptr == 0 {
            break;
        }
        stkptr -= 1;
        node = stk[stkptr];
    }

    Ok(())
}

/// Original C function: `opj_tgt_decode` (openjpeg/src/lib/openjp2/tgt.c:307).
pub fn opj_tgt_decode(
    bio: &mut bio::Bio<'_>,
    tree: &mut TgtTree,
    leafno: u32,
    threshold: i32,
) -> Result<bool, bio::BioError> {
    let mut stk = [0usize; 31];
    let mut stkptr = 0usize;
    let mut node = leafno as usize;

    while let Some(parent) = tree.nodes[node].parent {
        stk[stkptr] = node;
        stkptr += 1;
        node = parent;
    }

    let mut low = 0;
    loop {
        if low > tree.nodes[node].low {
            tree.nodes[node].low = low;
        } else {
            low = tree.nodes[node].low;
        }
        while low < threshold && low < tree.nodes[node].value {
            if bio::opj_bio_read(bio, 1)? != 0 {
                tree.nodes[node].value = low;
            } else {
                low += 1;
            }
        }
        tree.nodes[node].low = low;
        if stkptr == 0 {
            break;
        }
        stkptr -= 1;
        node = stk[stkptr];
    }

    Ok(tree.nodes[node].value < threshold)
}
