use std::sync::OnceLock;

pub trait Entropy: Send + Sync {
    fn try_fill_bytes(&self, dest: &mut [u8]) -> Result<(), EntropyUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntropyUnavailable;

impl std::fmt::Display for EntropyUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("operating-system entropy unavailable")
    }
}

impl std::error::Error for EntropyUnavailable {}

static INSTALLED: OnceLock<Box<dyn Entropy>> = OnceLock::new();

#[cfg(feature = "test-support")]
pub fn install_entropy(entropy: Box<dyn Entropy>) -> Result<(), Box<dyn Entropy>> {
    INSTALLED.set(entropy)
}

fn installed() -> Option<&'static dyn Entropy> {
    INSTALLED.get().map(Box::as_ref)
}

pub fn try_fill_bytes(dest: &mut [u8]) -> Result<(), EntropyUnavailable> {
    match installed() {
        None => rand_core::RngCore::try_fill_bytes(&mut rand_core::OsRng, dest)
            .map_err(|rand_core::Error { .. }| EntropyUnavailable),
        Some(entropy) => entropy.try_fill_bytes(dest),
    }
}

pub fn fill_bytes(dest: &mut [u8]) {
    match installed() {
        None => rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, dest),
        Some(entropy) => {
            if let Err(error) = entropy.try_fill_bytes(dest) {
                panic!("Error: {error}");
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OsEntropy;

impl rand_core::RngCore for OsEntropy {
    fn next_u32(&mut self) -> u32 {
        rand_core::impls::next_u32_via_fill(self)
    }

    fn next_u64(&mut self) -> u64 {
        rand_core::impls::next_u64_via_fill(self)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        fill_bytes(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        match installed() {
            None => rand_core::RngCore::try_fill_bytes(&mut rand_core::OsRng, dest),
            Some(entropy) => entropy.try_fill_bytes(dest).map_err(rand_core::Error::new),
        }
    }
}

impl rand_core::CryptoRng for OsEntropy {}

impl rand_core_09::TryRngCore for OsEntropy {
    type Error = EntropyUnavailable;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut bytes = [0_u8; 4];
        rand_core_09::TryRngCore::try_fill_bytes(self, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut bytes = [0_u8; 8];
        rand_core_09::TryRngCore::try_fill_bytes(self, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
        match installed() {
            None => rand_core_09::TryRngCore::try_fill_bytes(&mut rand_core_09::OsRng, dest)
                .map_err(|rand_core_09::OsError { .. }| EntropyUnavailable),
            Some(entropy) => entropy.try_fill_bytes(dest),
        }
    }
}

impl rand_core_09::TryCryptoRng for OsEntropy {}
