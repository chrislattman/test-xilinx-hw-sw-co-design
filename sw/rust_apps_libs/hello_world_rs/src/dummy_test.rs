//! Port of `hello_world/src/dummy_test.c`: exercises the dummy registers through
//! the PeakRDL-rust API generated from `dummy_regs.rdl` (the `dummy-regs` crate).
//!
//! The C version takes offsets from the generated struct and bit positions from
//! the generated masks, then calls `Xil_In32`/`Xil_Out32`. Here the generated
//! accessors (`control()`, `set_sw_bit()`, `hw_bit()`, ...) do both, with
//! volatile 32-bit accesses, and the RDL access rights are enforced at compile
//! time: `status` is `sw = r`, so `regs.status().write(..)` doesn't compile.

use core::ffi::c_uint;

use dummy_regs::{Control, DummyRegs, Status};
use peakrdl_rust::reg::Register;
use xil_a9_0_sys::{dsb, xil_printf};

/// Bounded number of reads, not a wall-clock timeout
const MIRROR_POLL_LIMIT: u32 = 1000;

/// Completes the register write before the next access, like the C version's
/// `write_register()` (`dsb sy` after `Xil_Out32`)
fn complete_write() {
    unsafe { dsb() };
}

/// Hardware needs one PL clock after the control register changes. Polling
/// tolerates that delay without depending on the relative CPU/PL speeds.
fn wait_for_mirror(regs: &DummyRegs, expected: Status) -> Result<(), ()> {
    for _ in 0..MIRROR_POLL_LIMIT {
        if regs.status().read() == expected {
            return Ok(());
        }
    }
    Err(())
}

/// Returns `Ok` on success; prints results through `xil_printf`
pub fn dummy_test(base_address: usize) -> Result<(), ()> {
    const VALUES: [bool; 5] = [false, true, false, true, false];

    // SAFETY: XPAR_DUMMY_BD_0_BASEADDR is the dummy peripheral's AXI4-Lite
    // slave, which implements dummy_regs.rdl
    let regs = unsafe { DummyRegs::from_ptr(base_address as *mut ()) };

    unsafe {
        xil_printf(c"Dummy SystemRDL peripheral test\r\n".as_ptr());
        xil_printf(c"Dummy registers = 0x%08x\r\n".as_ptr(), base_address as c_uint);
    }

    for bit in VALUES {
        let mut control = Control::default();
        control.set_sw_bit(bit);
        // Status has no setters (sw = r), so build the expected value from its raw bits
        // SAFETY: any u32 is a valid Status
        let expected = unsafe { Status::from_raw((bit as u32) << Status::HW_BIT_OFFSET) };

        regs.control().write_value(control);
        complete_write();

        if regs.control().read() != control {
            unsafe { xil_printf(c"FAIL: control readback for bit %u\r\n".as_ptr(), bit as c_uint) };
            return Err(());
        }

        if wait_for_mirror(&regs, expected).is_err() {
            unsafe { xil_printf(c"FAIL: mirror did not become %u\r\n".as_ptr(), bit as c_uint) };
            return Err(());
        }

        // With the supplied generation commands, a write to the read-only status
        // register is acknowledged and ignored. Try the opposite bit to
        // demonstrate that the access restriction is enforced by hardware.
        // The generated API has no write for a read-only register, so go
        // through the raw pointer (like the C version) on purpose.
        let opposite = expected.to_raw() ^ Status::HW_BIT_MASK;
        unsafe { regs.status().as_ptr().cast::<u32>().write_volatile(opposite) };
        complete_write();

        if regs.status().read() != expected {
            unsafe { xil_printf(c"FAIL: software changed the read-only mirror\r\n".as_ptr()) };
            return Err(());
        }

        unsafe {
            xil_printf(
                c"PASS: control=%u, mirror=%u, status write ignored\r\n".as_ptr(),
                bit as c_uint,
                regs.status().read().hw_bit() as c_uint,
            );
        }
    }

    unsafe { xil_printf(c"ALL DUMMY TESTS PASSED\r\n".as_ptr()) };
    Ok(())
}
