//! Block ids and per-block rendering properties.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    Air,
    Grass,
    Dirt,
    Stone,
    Sand,
    Water,
    Log,
    Leaves,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    Top,
    Bottom,
    Side,
}

impl Block {
    /// Blocks that hide the faces of their neighbours.
    pub fn is_opaque(self) -> bool {
        !matches!(self, Block::Air | Block::Water)
    }

    /// Base colour (linear RGB) of one face. The mesher blends grass sides down into dirt.
    pub fn color(self, face: Face) -> [f32; 3] {
        match (self, face) {
            (Block::Air, _) => [0.0, 0.0, 0.0],
            (Block::Grass, Face::Top) | (Block::Grass, Face::Side) => [0.30, 0.60, 0.18],
            (Block::Grass, Face::Bottom) | (Block::Dirt, _) => [0.45, 0.32, 0.20],
            (Block::Stone, _) => [0.50, 0.50, 0.52],
            (Block::Sand, _) => [0.82, 0.76, 0.50],
            (Block::Water, _) => [0.18, 0.35, 0.75],
            (Block::Log, Face::Side) => [0.38, 0.28, 0.17],
            (Block::Log, _) => [0.62, 0.48, 0.28],
            (Block::Leaves, _) => [0.20, 0.48, 0.14],
        }
    }
}
