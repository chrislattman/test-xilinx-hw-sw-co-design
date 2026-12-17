# Programs the bitstream, initializes the PS with the FSBL, then loads and runs
# an application on A9#0 over JTAG (boot mode jumper set to JTAG).
#
#   xsdb sw/run.tcl          # Rust application (release build, see README.md)
#   xsdb sw/run.tcl debug    # Rust application (debug build)
#   xsdb sw/run.tcl c        # C application (hello_world/build/hello_world.elf)
#
# Needs hw_server running (hw_server -s tcp:127.0.0.1:3121). Output is on the
# board's USB-UART at 115200 baud.

set sw [file dirname [file normalize [info script]]]
set mode [expr {[info exists argv] && [llength $argv] > 0 ? [lindex $argv 0] : "release"}]
switch -- $mode {
    c       { set elf $sw/hello_world/build/hello_world.elf }
    debug   { set elf $sw/target/armv7a-none-eabihf/debug/hello-world-rs }
    release { set elf $sw/target/armv7a-none-eabihf/release/hello-world-rs }
    default { error "unknown mode '$mode': use release, debug or c" }
}
puts "Loading $elf"

connect
bpremove -all
targets -set -nocase -filter {name =~ "APU*"}
rst
after 3000

# The exported platform's bitstream always matches its XSA (hello_world/_ide/bitstream
# is a copy Vitis makes when the launch configuration is created, and can be stale)
targets -set -filter {name =~ "xc7z*"}
fpga $sw/artyz7_platform/export/artyz7_platform/hw/artyz7_wrapper.bit
targets -set -nocase -filter {name =~ "APU*"}
loadhw -hw $sw/artyz7_platform/export/artyz7_platform/hw/artyz7_wrapper.xsa -mem-ranges [list {0x40000000 0xbfffffff}]

configparams force-mem-access 1
targets -set -nocase -filter {name =~ "*A9*#0"}
rst -processor
dow $sw/artyz7_platform/export/artyz7_platform/sw/boot/fsbl.elf
set fsbl_bp [bpadd -addr &FsblHandoffJtagExit]
con -block -timeout 60
bpremove $fsbl_bp

rst -processor
dow $elf
configparams force-mem-access 0
con
disconnect
