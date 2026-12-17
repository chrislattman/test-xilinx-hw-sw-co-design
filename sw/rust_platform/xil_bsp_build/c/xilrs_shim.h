/*
 * Real functions for BSP APIs that are function-like macros, which bindgen
 * cannot see. (static inline functions such as Xil_Out32() are handled
 * automatically by bindgen's wrap_static_fns instead.)
 *
 * Every function here is named xilrs_<Name>. The build helper strips the
 * prefix, so Rust code calls them by their original names, e.g.
 * XAxiDma_ReadReg(), and bindgen links them to the prefixed symbol through
 * #[link_name].
 */
#ifndef XILRS_SHIM_H
#define XILRS_SHIM_H

#include "xil_types.h"
#include "xaxidma.h"

/* xaxidma_hw.h */
u32 xilrs_XAxiDma_ReadReg(UINTPTR BaseAddress, u32 RegOffset);
void xilrs_XAxiDma_WriteReg(UINTPTR BaseAddress, u32 RegOffset, u32 Data);

/* xaxidma.h */
void xilrs_XAxiDma_IntrEnable(XAxiDma *InstancePtr, u32 Mask, int Direction);
void xilrs_XAxiDma_IntrDisable(XAxiDma *InstancePtr, u32 Mask, int Direction);
u32 xilrs_XAxiDma_IntrGetIrq(XAxiDma *InstancePtr, int Direction);
void xilrs_XAxiDma_IntrAckIrq(XAxiDma *InstancePtr, u32 Mask, int Direction);

/* xpseudo_asm_gcc.h barriers (dmb sy / dsb sy / isb sy, same as the C macros) */
void xilrs_dmb(void);
void xilrs_dsb(void);
void xilrs_isb(void);

#endif
