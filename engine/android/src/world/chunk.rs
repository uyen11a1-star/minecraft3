//! Fixed-size column of blocks.
use super::block::Block;

pub const CS: usize = 16; // chunk width/depth in blocks
pub const CH: usize = 64; // chunk height in blocks

pub struct Chunk {
    blocks: Vec<Block>,
    top: usize,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            blocks: vec![Block::Air; CS * CH * CS],
            top: 0,
        }
    }

    fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CS + z) * CS + x
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        self.blocks[Self::index(x, y, z)]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, b: Block) {
        self.blocks[Self::index(x, y, z)] = b;
    }

    /// Highest y that holds a non-air block (0 for an empty chunk). Lets the mesher skip empty sky.
    pub fn top(&self) -> usize {
        self.top
    }

    pub fn recompute_top(&mut self) {
        self.top = self
            .blocks
            .iter()
            .rposition(|b| *b != Block::Air)
            .map_or(0, |i| i / (CS * CS));
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}
