//! Tag-tree coder used in packet headers for inclusion and zero-bitplane info.
//!
//! Translated from the OpenJPEG core module `tgt`.

use super::bio;
// Translation scaffold for OpenJPEG core module `tgt`.

/// One node in a JPEG 2000 tag tree.
#[derive(Clone, Copy, Debug, Default)]
pub struct TgtNode {
    pub parent: Option<usize>,
    pub value: i32,
    pub low: i32,
    pub known: bool,
}

/// Tag tree used for code-block inclusion and missing-MSB coding.
#[derive(Clone, Debug, Default)]
pub struct TgtTree {
    pub numleafsh: u32,
    pub numleafsv: u32,
    pub numnodes: u32,
    pub nodes: Vec<TgtNode>,
}

/// Errors returned while creating or updating a tag tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TgtError {
    EmptyTree,
}

impl TgtTree {
    /// Original C function: `opj_tgt_create` (openjpeg/src/lib/openjp2/tgt.c:48).
    pub fn create(numleafsh: u32, numleafsv: u32) -> Result<Box<TgtTree>, TgtError> {
        let mut nplh = [0u32; 32];
        let mut nplv = [0u32; 32];
        let mut numlvls = 0usize;
        let mut tree = Box::new(TgtTree {
            numleafsh,
            numleafsv,
            numnodes: 0,
            nodes: Vec::new(),
        });

        nplh[0] = numleafsh;
        nplv[0] = numleafsv;
        tree.numnodes = 0;
        loop {
            let n = nplh[numlvls] * nplv[numlvls];
            nplh[numlvls + 1] = nplh[numlvls].div_ceil(2);
            nplv[numlvls + 1] = nplv[numlvls].div_ceil(2);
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
                for j in 0..nplv[i] {
                    let width = nplh[i] as usize;
                    for k in (0..width).step_by(2) {
                        tree.nodes[node].parent = Some(parent_node);
                        node += 1;
                        if k + 1 < width {
                            tree.nodes[node].parent = Some(parent_node);
                            node += 1;
                        }
                        parent_node += 1;
                    }
                    if (j & 1) != 0 || j == nplv[i] - 1 {
                        parent_node0 = parent_node;
                    } else {
                        parent_node = parent_node0;
                        parent_node0 += nplh[i] as usize;
                    }
                }
            }
            tree.nodes[node].parent = None;
            tree.reset();
        }

        if tree.numnodes == 0 {
            Err(TgtError::EmptyTree)
        } else {
            Ok(tree)
        }
    }

    /// Original C function: `opj_tgt_init` (openjpeg/src/lib/openjp2/tgt.c:136).
    pub fn init(&mut self, p_num_leafs_h: u32, p_num_leafs_v: u32) -> Result<(), TgtError> {
        let mut l_nplh = [0u32; 32];
        let mut l_nplv = [0u32; 32];

        if self.numleafsh != p_num_leafs_h || self.numleafsv != p_num_leafs_v {
            self.numleafsh = p_num_leafs_h;
            self.numleafsv = p_num_leafs_v;

            let mut l_num_levels = 0usize;
            l_nplh[0] = p_num_leafs_h;
            l_nplv[0] = p_num_leafs_v;
            self.numnodes = 0;
            loop {
                let n = l_nplh[l_num_levels] * l_nplv[l_num_levels];
                l_nplh[l_num_levels + 1] = l_nplh[l_num_levels].div_ceil(2);
                l_nplv[l_num_levels + 1] = l_nplv[l_num_levels].div_ceil(2);
                self.numnodes = self.numnodes.wrapping_add(n);
                l_num_levels += 1;
                if n <= 1 {
                    break;
                }
            }

            if self.numnodes != 0 {
                self.nodes
                    .resize(self.numnodes as usize, TgtNode::default());

                let mut l_node = 0usize;
                let mut l_parent_node = (self.numleafsh * self.numleafsv) as usize;
                let mut l_parent_node0 = l_parent_node;

                for i in 0..l_num_levels - 1 {
                    for j in 0..l_nplv[i] {
                        let width = l_nplh[i] as usize;
                        for k in (0..width).step_by(2) {
                            self.nodes[l_node].parent = Some(l_parent_node);
                            l_node += 1;
                            if k + 1 < width {
                                self.nodes[l_node].parent = Some(l_parent_node);
                                l_node += 1;
                            }
                            l_parent_node += 1;
                        }
                        if (j & 1) != 0 || j == l_nplv[i] - 1 {
                            l_parent_node0 = l_parent_node;
                        } else {
                            l_parent_node = l_parent_node0;
                            l_parent_node0 += l_nplh[i] as usize;
                        }
                    }
                }
                self.nodes[l_node].parent = None;
            }
        }
        self.reset();

        if self.numnodes == 0 {
            Err(TgtError::EmptyTree)
        } else {
            Ok(())
        }
    }

    /// Original C function: `opj_tgt_reset` (openjpeg/src/lib/openjp2/tgt.c:236).
    pub fn reset(&mut self) {
        for current_node in self.nodes.iter_mut().take(self.numnodes as usize) {
            current_node.value = 999;
            current_node.low = 0;
            current_node.known = false;
        }
    }

    /// Original C function: `opj_tgt_setvalue` (openjpeg/src/lib/openjp2/tgt.c:254).
    pub fn setvalue(&mut self, leafno: u32, value: i32) {
        let mut node = Some(leafno as usize);
        while let Some(node_index) = node {
            if self.nodes[node_index].value <= value {
                break;
            }
            self.nodes[node_index].value = value;
            node = self.nodes[node_index].parent;
        }
    }

    /// Original C function: `opj_tgt_encode` (openjpeg/src/lib/openjp2/tgt.c:264).
    pub fn encode(
        &mut self,
        bio: &mut bio::Bio<'_>,
        leafno: u32,
        threshold: i32,
    ) -> Result<(), bio::BioError> {
        let mut stack = Vec::new();
        let mut node = leafno as usize;

        while let Some(parent) = self.nodes[node].parent {
            stack.push(node);
            node = parent;
        }

        let mut low = 0;
        loop {
            if low > self.nodes[node].low {
                self.nodes[node].low = low;
            } else {
                low = self.nodes[node].low;
            }

            while low < threshold {
                if low >= self.nodes[node].value {
                    if !self.nodes[node].known {
                        bio.putbit(1)?;
                        self.nodes[node].known = true;
                    }
                    break;
                }
                bio.putbit(0)?;
                low += 1;
            }

            self.nodes[node].low = low;
            match stack.pop() {
                Some(previous) => node = previous,
                None => break,
            }
        }

        Ok(())
    }

    /// Original C function: `opj_tgt_decode` (openjpeg/src/lib/openjp2/tgt.c:307).
    pub fn decode(
        &mut self,
        bio: &mut bio::Bio<'_>,
        leafno: u32,
        threshold: i32,
    ) -> Result<bool, bio::BioError> {
        let mut stack = Vec::new();
        let mut node = leafno as usize;

        while let Some(parent) = self.nodes[node].parent {
            stack.push(node);
            node = parent;
        }

        let mut low = 0;
        loop {
            if low > self.nodes[node].low {
                self.nodes[node].low = low;
            } else {
                low = self.nodes[node].low;
            }
            while low < threshold && low < self.nodes[node].value {
                if bio.read(1)? != 0 {
                    self.nodes[node].value = low;
                } else {
                    low += 1;
                }
            }
            self.nodes[node].low = low;
            match stack.pop() {
                Some(previous) => node = previous,
                None => break,
            }
        }

        Ok(self.nodes[node].value < threshold)
    }
}
