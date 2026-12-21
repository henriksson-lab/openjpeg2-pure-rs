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
    /// The requested leaf grid is too large to be represented.
    TooLarge,
}

/// Source of single bits for tag-tree decoding.
///
/// Implemented for [`bio::Bio`] and for read-only packet-header readers, so
/// tag trees can be decoded without needing a mutable view of the codestream.
pub trait TgtBitReader {
    fn read_bit(&mut self) -> Result<u32, bio::BioError>;
}

impl TgtBitReader for bio::Bio<'_> {
    #[inline]
    fn read_bit(&mut self) -> Result<u32, bio::BioError> {
        self.read(1)
    }
}

/// Maximum depth of a tag tree: a `u32 x u32` leaf grid halves to one node
/// in at most 33 levels.
const TGT_MAX_LEVELS: usize = 34;

/// Upper bound on the number of nodes we are willing to allocate. Code-block
/// grids are at most 2^16 x 2^16 per precinct in practice; this only guards
/// against arithmetic overflow and absurd allocations.
const TGT_MAX_NODES: u64 = 1 << 31;

impl TgtTree {
    /// Computes per-level widths/heights and the total node count, and links
    /// every node to its parent. Shared by `create` and `init`.
    ///
    /// A zero-sized leaf grid yields an empty tree (no nodes). C OpenJPEG
    /// returns NULL in that case and every tag-tree operation is a no-op on
    /// NULL; an empty tree reproduces that (`reset` does nothing and no leaf
    /// index is valid).
    fn build(&mut self, numleafsh: u32, numleafsv: u32) -> Result<(), TgtError> {
        let mut nplh = [0u64; TGT_MAX_LEVELS];
        let mut nplv = [0u64; TGT_MAX_LEVELS];
        let mut numlvls = 0usize;
        let mut numnodes = 0u64;

        nplh[0] = u64::from(numleafsh);
        nplv[0] = u64::from(numleafsv);
        loop {
            let n = nplh[numlvls] * nplv[numlvls];
            nplh[numlvls + 1] = nplh[numlvls].div_ceil(2);
            nplv[numlvls + 1] = nplv[numlvls].div_ceil(2);
            numnodes += n;
            // n <= (2^32-1)^2 and numnodes <= TGT_MAX_NODES before the add
            // (checked every level), so the add above cannot overflow u64.
            if numnodes > TGT_MAX_NODES {
                return Err(TgtError::TooLarge);
            }
            numlvls += 1;
            if n <= 1 {
                break;
            }
        }

        self.numleafsh = numleafsh;
        self.numleafsv = numleafsv;
        self.numnodes = numnodes as u32;
        self.nodes.clear();
        if numnodes == 0 {
            return Ok(());
        }
        self.nodes.resize(numnodes as usize, TgtNode::default());

        let mut node = 0usize;
        let mut parent_node = (numleafsh as usize) * (numleafsv as usize);
        let mut parent_node0 = parent_node;

        for i in 0..numlvls - 1 {
            let width = nplh[i] as usize;
            for j in 0..nplv[i] {
                for k in (0..width).step_by(2) {
                    self.nodes[node].parent = Some(parent_node);
                    node += 1;
                    if k + 1 < width {
                        self.nodes[node].parent = Some(parent_node);
                        node += 1;
                    }
                    parent_node += 1;
                }
                if (j & 1) != 0 || j == nplv[i] - 1 {
                    parent_node0 = parent_node;
                } else {
                    parent_node = parent_node0;
                    parent_node0 += width;
                }
            }
        }
        self.nodes[node].parent = None;
        Ok(())
    }

    /// Original C function: `opj_tgt_create` (openjpeg/src/lib/openjp2/tgt.c:48).
    pub fn create(numleafsh: u32, numleafsv: u32) -> Result<Box<TgtTree>, TgtError> {
        let mut tree = Box::<TgtTree>::default();
        tree.build(numleafsh, numleafsv)?;
        tree.reset();
        Ok(tree)
    }

    /// Original C function: `opj_tgt_init` (openjpeg/src/lib/openjp2/tgt.c:136).
    pub fn init(&mut self, p_num_leafs_h: u32, p_num_leafs_v: u32) -> Result<(), TgtError> {
        if self.numleafsh != p_num_leafs_h
            || self.numleafsv != p_num_leafs_v
            || self.nodes.len() != self.numnodes as usize
        {
            self.build(p_num_leafs_h, p_num_leafs_v)?;
        }
        self.reset();
        Ok(())
    }

    /// Number of leaves (valid `leafno` values are `0..num_leafs()`).
    #[inline]
    pub fn num_leafs(&self) -> usize {
        (self.numleafsh as usize) * (self.numleafsv as usize)
    }

    /// Original C function: `opj_tgt_reset` (openjpeg/src/lib/openjp2/tgt.c:236).
    pub fn reset(&mut self) {
        for current_node in self.nodes.iter_mut().take(self.numnodes as usize) {
            current_node.value = 999;
            current_node.low = 0;
            current_node.known = false;
        }
    }

    /// Collects the path from `leafno` to the root (leaf first). Returns the
    /// root index and the number of stacked (non-root) nodes, or `None` when
    /// `leafno` is not a valid leaf of this tree.
    #[inline]
    fn path_to_root(
        &self,
        leafno: u32,
        stack: &mut [usize; TGT_MAX_LEVELS],
    ) -> Option<(usize, usize)> {
        let mut node = leafno as usize;
        if node >= self.num_leafs() || node >= self.nodes.len() {
            return None;
        }
        let mut depth = 0usize;
        while let Some(parent) = self.nodes[node].parent {
            if depth >= TGT_MAX_LEVELS || parent >= self.nodes.len() {
                return None;
            }
            stack[depth] = node;
            depth += 1;
            node = parent;
        }
        Some((node, depth))
    }

    /// Original C function: `opj_tgt_setvalue` (openjpeg/src/lib/openjp2/tgt.c:254).
    ///
    /// Out-of-range leaves are ignored.
    pub fn setvalue(&mut self, leafno: u32, value: i32) {
        if leafno as usize >= self.num_leafs() {
            return;
        }
        let mut node = Some(leafno as usize);
        while let Some(node_index) = node {
            let Some(n) = self.nodes.get_mut(node_index) else {
                break;
            };
            if n.value <= value {
                break;
            }
            n.value = value;
            node = n.parent;
        }
    }

    /// Original C function: `opj_tgt_encode` (openjpeg/src/lib/openjp2/tgt.c:264).
    pub fn encode(
        &mut self,
        bio: &mut bio::Bio<'_>,
        leafno: u32,
        threshold: i32,
    ) -> Result<(), bio::BioError> {
        let mut stack = [0usize; TGT_MAX_LEVELS];
        // An invalid leaf is a caller bug; report it as an exhausted stream so
        // the packet encode fails instead of panicking.
        let (mut node, mut depth) = self
            .path_to_root(leafno, &mut stack)
            .ok_or(bio::BioError::EndOfBuffer)?;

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
            if depth == 0 {
                break;
            }
            depth -= 1;
            node = stack[depth];
        }

        Ok(())
    }

    /// Original C function: `opj_tgt_decode` (openjpeg/src/lib/openjp2/tgt.c:307).
    ///
    /// An out-of-range `leafno` is reported as `BioError::EndOfBuffer`.
    pub fn decode<R: TgtBitReader + ?Sized>(
        &mut self,
        bio: &mut R,
        leafno: u32,
        threshold: i32,
    ) -> Result<bool, bio::BioError> {
        let mut stack = [0usize; TGT_MAX_LEVELS];
        let (mut node, mut depth) = self
            .path_to_root(leafno, &mut stack)
            .ok_or(bio::BioError::EndOfBuffer)?;

        let mut low = 0;
        loop {
            if low > self.nodes[node].low {
                self.nodes[node].low = low;
            } else {
                low = self.nodes[node].low;
            }
            while low < threshold && low < self.nodes[node].value {
                if bio.read_bit()? != 0 {
                    self.nodes[node].value = low;
                } else {
                    low += 1;
                }
            }
            self.nodes[node].low = low;
            if depth == 0 {
                break;
            }
            depth -= 1;
            node = stack[depth];
        }

        Ok(self.nodes[node].value < threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sized_tree_is_empty_not_error() {
        // C returns NULL (and t2/tcd tolerate it); we must not fail tile setup.
        let t = TgtTree::create(0, 5).unwrap();
        assert_eq!(t.numnodes, 0);
        assert!(t.nodes.is_empty());
        let mut t = TgtTree::create(3, 3).unwrap();
        t.init(0, 0).unwrap();
        assert_eq!(t.numnodes, 0);
        t.init(4, 2).unwrap();
        assert_eq!(t.numnodes, 8 + 2 + 1);
    }

    #[test]
    fn huge_tree_is_rejected_without_overflow() {
        assert_eq!(
            TgtTree::create(u32::MAX, u32::MAX).err(),
            Some(TgtError::TooLarge)
        );
    }

    #[test]
    fn out_of_range_leaf_is_an_error() {
        let mut t = TgtTree::create(2, 2).unwrap();
        t.setvalue(100, 0); // ignored, no panic
        let mut buf = [0xffu8; 4];
        let mut bio = bio::Bio::decoder(&mut buf);
        assert!(t.decode(&mut bio, 4, 1).is_err());
        assert!(t.decode(&mut bio, 3, 1).is_ok());
        let mut empty = TgtTree::create(0, 0).unwrap();
        assert!(empty.decode(&mut bio, 0, 1).is_err());
    }

    #[test]
    fn encode_decode_roundtrip() {
        let mut t = TgtTree::create(3, 2).unwrap();
        let vals = [2, 0, 5, 1, 3, 4];
        for (i, v) in vals.iter().enumerate() {
            t.setvalue(i as u32, *v);
        }
        let mut buf = [0u8; 64];
        {
            let mut enc = bio::Bio::encoder(&mut buf);
            for i in 0..6 {
                t.encode(&mut enc, i, 999).unwrap();
            }
            bio::opj_bio_flush(&mut enc).unwrap();
        }
        let mut d = TgtTree::create(3, 2).unwrap();
        let mut dec = bio::Bio::decoder(&mut buf);
        for (i, v) in vals.iter().enumerate() {
            let mut k = 0;
            while !d.decode(&mut dec, i as u32, k + 1).unwrap() {
                k += 1;
            }
            assert_eq!(k, *v);
        }
    }
}
