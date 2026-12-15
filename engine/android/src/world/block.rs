//! Block ids.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    Air,
    Grass,
    SnowGrass,
    Dirt,
    Stone,
    Bedrock,
    Sand,
    Gravel,
    Clay,
    Snow,
    Water,
    Log,
    Leaves,
    Coal,
    Copper,
    Iron,
    Gold,
    Diamond,
    Redstone,
    Lapis,
    Emerald,
}

impl Block {
    /// Blocks that hide the faces of their neighbours.
    pub fn is_opaque(self) -> bool {
        !matches!(self, Block::Air | Block::Water)
    }
}
