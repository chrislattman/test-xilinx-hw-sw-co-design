/* See xilrs_shim.h */
#include "xilrs_shim.h"
#include "xpseudo_asm.h"

u32 xilrs_XAxiDma_ReadReg(UINTPTR BaseAddress, u32 RegOffset) { return XAxiDma_ReadReg(BaseAddress, RegOffset); }
void xilrs_XAxiDma_WriteReg(UINTPTR BaseAddress, u32 RegOffset, u32 Data) { XAxiDma_WriteReg(BaseAddress, RegOffset, Data); }

void xilrs_XAxiDma_IntrEnable(XAxiDma *InstancePtr, u32 Mask, int Direction) { XAxiDma_IntrEnable(InstancePtr, Mask, Direction); }
void xilrs_XAxiDma_IntrDisable(XAxiDma *InstancePtr, u32 Mask, int Direction) { XAxiDma_IntrDisable(InstancePtr, Mask, Direction); }
u32 xilrs_XAxiDma_IntrGetIrq(XAxiDma *InstancePtr, int Direction) { return XAxiDma_IntrGetIrq(InstancePtr, Direction); }
void xilrs_XAxiDma_IntrAckIrq(XAxiDma *InstancePtr, u32 Mask, int Direction) { XAxiDma_IntrAckIrq(InstancePtr, Mask, Direction); }

void xilrs_dmb(void) { dmb(); }
void xilrs_dsb(void) { dsb(); }
void xilrs_isb(void) { isb(); }
