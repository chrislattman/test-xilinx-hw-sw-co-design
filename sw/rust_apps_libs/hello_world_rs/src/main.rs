//! A9#0 application: no_std Rust port of `hello_world/src/helloworld.c`.
//!
//! Runs the dummy SystemRDL peripheral test (`dummy_test.rs`, using the
//! PeakRDL-rust registers), then the polling test for the counter/FIFO/AXI DMA
//! capture path. Requires simple-mode S2MM and the Vitis SDT DMA configuration API.
//!
//! `init_platform()`/`cleanup_platform()` from the C version's platform.c do
//! nothing on the A9 (the PS7 UART is already configured to 115200 baud by the
//! bootrom/BSP), so they have no equivalent here.
#![no_std]
#![no_main]

mod dummy_test;

use core::ffi::{CStr, c_int, c_uint};
use core::mem::size_of;
use core::ptr::addr_of_mut;

use xil_a9_0_sys::*;

/// Hardware addresses supplied by the generated platform configuration
/// (C: `capture_config.h`)
const CAPTURE_BASEADDR: UINTPTR = XPAR_CAPTURE_BD_0_BASEADDR as UINTPTR;
const CAPTURE_DMA_BASEADDR: UINTPTR = XPAR_XAXIDMA_0_BASEADDR as UINTPTR;
const DUMMY_BASEADDR: UINTPTR = XPAR_DUMMY_BD_0_BASEADDR as UINTPTR;

/// Receive-buffer capacity and timeout for completion/reset polling
const CAPTURE_MAX_WORDS: usize = 1024;
const CAPTURE_TIMEOUT_SECONDS: XTime = 2;

/// Cortex-A9 data-cache geometry and the DMA-accessible DDR bounds
const CAPTURE_CACHE_LINE_BYTES: usize = 32;
const CAPTURE_DDR_FIRST: UINTPTR = XPAR_PS7_DDR_0_BASEADDRESS as UINTPTR;
/// Exclusive upper bound
const CAPTURE_DDR_END: UINTPTR = XPAR_PS7_DDR_0_HIGHADDRESS as UINTPTR + 1;

// Capture register offsets; keep consistent with capture_regs.sv
const CAP_COMMAND: u32 = 0x00;
const CAP_STATUS: u32 = 0x04;
const CAP_WORD_COUNT: u32 = 0x08;
const CAP_START_VALUE: u32 = 0x0C;
const CAP_FIFO_LEVEL: u32 = 0x10;
const CAP_ACCEPTED_WORDS: u32 = 0x14;
const CAP_START: u32 = 0x01;
const CAP_FIFO_EMPTY: u32 = 0x02;
/// ACTIVE, FIFO_EMPTY, FIFO_FULL, SOURCE_BUSY
const CAP_STATUS_MASK: u32 = 0x0F;
const BUFFER_SENTINEL: u32 = 0xA5A5_A5A5;

/// Keep the DDR buffer on dedicated cache lines, including for short transfers
#[repr(C, align(32))]
struct RxBuffer([u32; CAPTURE_MAX_WORDS]);

const _: () = assert!(size_of::<u32>() == 4, "The stream contains four-byte words");
const _: () = assert!(align_of::<RxBuffer>() == CAPTURE_CACHE_LINE_BYTES);
const _: () = assert!(
    size_of::<RxBuffer>().is_multiple_of(CAPTURE_CACHE_LINE_BYTES),
    "Buffer must occupy whole cache lines"
);

// DMA writes this buffer behind the compiler's back, so it's only ever touched
// through raw pointers with volatile accesses (no references held across a transfer)
static mut RX_BUFFER: RxBuffer = RxBuffer([0; CAPTURE_MAX_WORDS]);
static mut DMA: XAxiDma = unsafe { core::mem::zeroed() };

type Result<T = ()> = core::result::Result<T, ()>;

fn rx_buffer() -> *mut u32 {
    addr_of_mut!(RX_BUFFER).cast()
}

fn dma() -> *mut XAxiDma {
    addr_of_mut!(DMA)
}

/// Order memory and MMIO accesses when transferring buffer ownership
fn complete_accesses() {
    unsafe { dsb() };
}

fn now() -> XTime {
    let mut t: XTime = 0;
    unsafe { XTime_GetTime(&mut t) };
    t
}

fn timeout_expired(started: XTime) -> bool {
    now().wrapping_sub(started) >= COUNTS_PER_SECOND as XTime * CAPTURE_TIMEOUT_SECONDS
}

fn capture_read(offset: u32) -> u32 {
    unsafe { Xil_In32(CAPTURE_BASEADDR + offset as UINTPTR) }
}

fn capture_write(offset: u32, value: u32) {
    unsafe { Xil_Out32(CAPTURE_BASEADDR + offset as UINTPTR, value) }
}

fn dma_status() -> u32 {
    unsafe { XAxiDma_ReadReg(CAPTURE_DMA_BASEADDR, XAXIDMA_RX_OFFSET + XAXIDMA_SR_OFFSET) }
}

fn puts(s: &CStr) {
    unsafe { xil_printf(s.as_ptr()) };
}

/// Preserve diagnostics and stop DMA before allowing the buffer to be reused
fn abort_capture(reason: &CStr) -> Result {
    unsafe {
        xil_printf(c"FAIL: %s\r\n".as_ptr(), reason.as_ptr());
        xil_printf(c"DMA S2MM status = 0x%08x\r\n".as_ptr(), dma_status() as c_uint);
        xil_printf(c"CAP status = 0x%08x\r\n".as_ptr(), capture_read(CAP_STATUS) as c_uint);
        xil_printf(c"FIFO level = %u\r\n".as_ptr(), capture_read(CAP_FIFO_LEVEL) as c_uint);
        xil_printf(c"Accepted words = %u\r\n".as_ptr(), capture_read(CAP_ACCEPTED_WORDS) as c_uint);
        XAxiDma_Reset(dma());
    }
    let started = now();
    while unsafe { XAxiDma_ResetIsDone(dma()) } == 0 {
        if timeout_expired(started) {
            puts(c"DMA reset timed out. Reset the board and reload the bitstream.\r\n");
            // DMA may still own the buffer. Halt until an external reset.
            loop {
                core::hint::spin_loop();
            }
        }
    }
    complete_accesses();
    puts(c"Reload the bitstream before retrying; DMA reset does not clear our custom FIFO.\r\n");
    Err(())
}

/// The controller accepts START only while idle, with an empty FIFO
fn capture_idle_and_empty() -> bool {
    capture_read(CAP_STATUS) & CAP_STATUS_MASK == CAP_FIFO_EMPTY && capture_read(CAP_FIFO_LEVEL) == 0
}

/// Receive one packet and verify its length, contents, and controller status
fn run_capture(first_value: u32, words: u32) -> Result {
    let bytes = words * size_of::<u32>() as u32;
    let buf = rx_buffer();

    if words == 0 || words as usize > CAPTURE_MAX_WORDS {
        unsafe { xil_printf(c"FAIL: invalid capture length %u\r\n".as_ptr(), words as c_uint) };
        return Err(());
    }
    if !capture_idle_and_empty() {
        puts(c"FAIL: capture is not idle and empty; reload the bitstream before retrying.\r\n");
        return Err(());
    }

    // Verify the control path before starting any data transfer
    capture_write(CAP_WORD_COUNT, words);
    capture_write(CAP_START_VALUE, first_value);
    complete_accesses();
    if capture_read(CAP_WORD_COUNT) != words || capture_read(CAP_START_VALUE) != first_value {
        puts(c"FAIL: capture register readback mismatch\r\n");
        return Err(());
    }

    // HP0 DMA does not keep the A9 data cache coherent. Flush dirty lines before
    // DMA writes DDR; do not access the buffer again until completion and
    // invalidation. The sentinel also detects writes beyond a short packet.
    for i in 0..CAPTURE_MAX_WORDS {
        unsafe { buf.add(i).write_volatile(BUFFER_SENTINEL) };
    }
    unsafe {
        Xil_DCacheFlushRange(buf as INTPTR, size_of::<RxBuffer>() as u32);
        // Clear stale completion flags before submitting the next receive
        XAxiDma_IntrAckIrq(dma(), XAXIDMA_IRQ_ALL_MASK, XAXIDMA_DEVICE_TO_DMA as c_int);
    }
    complete_accesses();
    let result = unsafe { XAxiDma_SimpleTransfer(dma(), buf as UINTPTR, bytes, XAXIDMA_DEVICE_TO_DMA as c_int) } as c_int;
    if result != XST_SUCCESS {
        unsafe { xil_printf(c"DMA submission returned %d\r\n".as_ptr(), result) };
        return abort_capture(c"DMA submission rejected");
    }
    // Arm the DMA before allowing the counter to produce the packet
    complete_accesses();
    capture_write(CAP_COMMAND, CAP_START);
    complete_accesses();

    // IOC status can be polled even with DMA interrupt generation disabled
    let started = now();
    loop {
        let status = dma_status();
        if status & (XAXIDMA_ERR_ALL_MASK | XAXIDMA_IRQ_ERROR_MASK) != 0 {
            return abort_capture(c"DMA reported an error");
        }
        if status & XAXIDMA_IRQ_IOC_MASK != 0 && status & XAXIDMA_IDLE_MASK != 0 {
            break;
        }
        if timeout_expired(started) {
            return abort_capture(c"DMA completion timed out");
        }
    }

    complete_accesses();
    // After completion, S2MM_LENGTH reports the actual received byte count
    let received_bytes = unsafe { XAxiDma_ReadReg(CAPTURE_DMA_BASEADDR, XAXIDMA_RX_OFFSET + XAXIDMA_BUFFLEN_OFFSET) };
    if received_bytes != bytes {
        unsafe {
            xil_printf(
                c"Expected %u bytes, received %u bytes\r\n".as_ptr(),
                bytes as c_uint,
                received_bytes as c_uint,
            )
        };
        return abort_capture(c"wrong packet length");
    }
    // Invalidate the entire private buffer before checking data and its tail
    unsafe { Xil_DCacheInvalidateRange(buf as INTPTR, size_of::<RxBuffer>() as u32) };
    complete_accesses();

    let word = |i: u32| unsafe { buf.add(i as usize).read_volatile() };
    for i in 0..words {
        let expected = first_value.wrapping_add(i); // Intentional 32-bit wraparound
        if word(i) != expected {
            unsafe {
                xil_printf(
                    c"Word %u: expected 0x%08x, received 0x%08x\r\n".as_ptr(),
                    i as c_uint,
                    expected as c_uint,
                    word(i) as c_uint,
                )
            };
            return abort_capture(c"counter sequence mismatch");
        }
    }
    // Words beyond the packet must retain their original sentinel value
    if (words..CAPTURE_MAX_WORDS as u32).any(|i| word(i) != BUFFER_SENTINEL) {
        return abort_capture(c"buffer tail changed beyond the packet");
    }
    // Check the custom controller independently of DMA completion
    if !capture_idle_and_empty() || capture_read(CAP_ACCEPTED_WORDS) != words {
        return abort_capture(c"capture status or accepted-word count mismatch");
    }

    unsafe {
        xil_printf(
            c"PASS: %u words, first=0x%08x, last=0x%08x\r\n".as_ptr(),
            words as c_uint,
            word(0) as c_uint,
            word(words - 1) as c_uint,
        )
    };
    Ok(())
}

fn run() -> Result {
    // Assumes the usual standalone identity mapping of CPU and DMA RAM addresses
    let buffer_address = rx_buffer() as UINTPTR;

    dummy_test::dummy_test(DUMMY_BASEADDR)?;

    unsafe {
        xil_printf(c"Counter/FIFO/DMA capture test\r\n".as_ptr());
        xil_printf(c"Capture registers = 0x%08x\r\n".as_ptr(), CAPTURE_BASEADDR as c_uint);
        xil_printf(c"DMA registers = 0x%08x\r\n".as_ptr(), CAPTURE_DMA_BASEADDR as c_uint);
        xil_printf(c"Receive buffer = 0x%08x\r\n".as_ptr(), buffer_address as c_uint);
    }
    // The entire receive buffer must be reachable through the HP0 DDR mapping
    if buffer_address < CAPTURE_DDR_FIRST || buffer_address > CAPTURE_DDR_END - size_of::<RxBuffer>() {
        puts(c"FAIL: place .bss in PS DDR in your application's linker script.\r\n");
        return Err(());
    }

    let config = unsafe { XAxiDma_LookupConfig(CAPTURE_DMA_BASEADDR).as_mut() };
    let config = match config {
        Some(c) if c.BaseAddr == CAPTURE_DMA_BASEADDR && c.HasSg == 0 && c.HasS2Mm != 0 && c.MicroDmaMode == 0 => c,
        _ => {
            puts(c"FAIL: DMA address or BSP configuration does not match simple-mode S2MM.\r\n");
            return Err(());
        }
    };
    let result = unsafe { XAxiDma_CfgInitialize(dma(), config) };
    if result != XST_SUCCESS {
        unsafe { xil_printf(c"FAIL: DMA initialization returned %d\r\n".as_ptr(), result) };
        return Err(());
    }
    unsafe {
        XAxiDma_IntrDisable(dma(), XAXIDMA_IRQ_ALL_MASK, XAXIDMA_DEVICE_TO_DMA as c_int);
        xil_printf(c"Initial capture status = 0x%08x\r\n".as_ptr(), capture_read(CAP_STATUS) as c_uint);
    }

    // Exercise full-size, odd-length, wrapping, and single-word packets without reset
    let result = run_capture(0, 1024)
        .and_then(|()| run_capture(100, 17))
        .and_then(|()| run_capture(0xFFFF_FFFF, 3))
        .and_then(|()| run_capture(41, 1));

    puts(if result.is_ok() { c"ALL CAPTURES PASSED\r\n" } else { c"CAPTURE TEST FAILED\r\n" });
    result
}

/// Called by the BSP's startup code (xil-crt0.S) after it sets up the MMU,
/// caches, stacks and .bss
#[unsafe(no_mangle)]
extern "C" fn main() -> c_int {
    match run() {
        Ok(()) => XST_SUCCESS,
        Err(()) => XST_FAILURE,
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puts(c"A9#0 panicked\r\n");
    loop {
        core::hint::spin_loop();
    }
}
