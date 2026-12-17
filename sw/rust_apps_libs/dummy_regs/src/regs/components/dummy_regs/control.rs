//! Register: control

#[allow(unused_imports)]
use super::_root; // alias to root module of generated code

/// control
#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct Control(u32);

unsafe impl Send for Control {}
unsafe impl Sync for Control {}

impl core::default::Default for Control {
    fn default() -> Self {
        Self(0x0)
    }
}

impl peakrdl_rust::reg::Register for Control {
    type Regwidth = u32;
    type Accesswidth = u32;
    type Access = peakrdl_rust::access::RW;
    type ByteEndian = peakrdl_rust::endian::LittleEndian;
    type WordEndian = peakrdl_rust::endian::LittleEndian;

    unsafe fn from_raw(val: Self::Regwidth) -> Self {
        Self(val)
    }

    fn to_raw(self) -> Self::Regwidth {
        self.0
    }
}

impl Control {
    pub const SW_BIT_OFFSET: usize = 0;
    pub const SW_BIT_WIDTH: usize = 1;
    pub const SW_BIT_MASK: u32 = 0x1;

    /// sw_bit
    #[inline(always)]
    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    pub fn sw_bit(&self) -> bool {
        let val = (self.0 >> Self::SW_BIT_OFFSET) & Self::SW_BIT_MASK;
        val != 0
    }

    /// sw_bit
    #[inline(always)]
    pub fn set_sw_bit(&mut self, val: bool) {
        let val = val as u32;
        self.0 = (self.0 & !(Self::SW_BIT_MASK << Self::SW_BIT_OFFSET))
            | ((val & Self::SW_BIT_MASK) << Self::SW_BIT_OFFSET);
    }
}

impl core::fmt::Debug for Control {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Control")
            .field("sw_bit", &self.sw_bit())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default() {
        let reg = Control::default();
        assert_eq!(reg.sw_bit(), false);
    }
}
