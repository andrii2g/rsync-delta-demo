#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSignature {
    pub index: u32,
    pub offset: u64,
    pub length: u32,
    pub weak: u32,
    pub strong: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SignatureKey {
    pub length: u32,
    pub weak: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaOp {
    Copy { block_index: u32, length: u32 },
    Data(Vec<u8>),
}

impl DeltaOp {
    pub fn len(&self) -> u64 {
        match self {
            Self::Copy { length, .. } => u64::from(*length),
            Self::Data(bytes) => bytes.len() as u64,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    pub block_size: u32,
    pub source_size: u64,
    pub target_size: u64,
    pub operations: Vec<DeltaOp>,
}
