//! A minimal ARM64 (AArch64) interpreter.
//!
//! This is the first real execution backend for OctoSpoon. It decodes and
//! executes a useful subset of AArch64 instructions in pure Rust, with no
//! external OS. It is intentionally an interpreter (slow) so it stays small
//! and portable; a dynarec can replace the inner loop later without changing
//! the public API.
//!
//! Supported: MOVZ/MOVK/MOVN, ADD/SUB (imm & shifted reg, with flags),
//! AND/ORR/EOR, ADR/ADRP, LDR/STR (unsigned offset, 64-bit), B, BL, BR,
//! BLR, RET, B.cond, CBZ/CBNZ, SVC (write/exit). Plus NOP.

use octo_core::{OctoError, Result};

#[derive(Debug, Clone)]
pub struct RunResult {
    pub halted: bool,
    pub exit_code: i64,
    pub steps: u64,
    pub output: Vec<u8>,
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct GuestCpu {
    pub x: [u64; 32],
    pub sp: u64,
    pub pc: u64,
    pub nzcv: u8, // N,Z,C,V
    pub mem: Vec<u8>,
    pub mem_base: u64,
    halted: bool,
    exit_code: i64,
}

impl GuestCpu {
    pub fn new(mem_size: usize) -> Self {
        Self {
            x: [0; 32],
            sp: 0,
            pc: 0,
            nzcv: 0,
            mem: vec![0; mem_size],
            mem_base: 0,
            halted: false,
            exit_code: 0,
        }
    }

    pub fn reg(&self, r: u32) -> u64 {
        if r == 31 {
            0
        } else {
            self.x[r as usize]
        }
    }

    pub fn set_reg(&mut self, r: u32, v: u64) {
        if r != 31 {
            self.x[r as usize] = v;
        }
    }

    pub fn sp_or_zero(&self, r: u32) -> u64 {
        if r == 31 {
            self.sp
        } else {
            self.x[r as usize]
        }
    }

    pub fn set_sp_or_reg(&mut self, r: u32, v: u64) {
        if r == 31 {
            self.sp = v;
        } else {
            self.x[r as usize] = v;
        }
    }

    fn read_u32(&self, addr: u64) -> Result<u32> {
        let off = addr as usize;
        if off + 4 > self.mem.len() {
            return Err(OctoError::InvalidApk("oob read".into()));
        }
        Ok(u32::from_le_bytes([
            self.mem[off],
            self.mem[off + 1],
            self.mem[off + 2],
            self.mem[off + 3],
        ]))
    }

    fn read_u64(&self, addr: u64) -> Result<u64> {
        let off = addr as usize;
        if off + 8 > self.mem.len() {
            return Err(OctoError::InvalidApk("oob read".into()));
        }
        Ok(u64::from_le_bytes([
            self.mem[off],
            self.mem[off + 1],
            self.mem[off + 2],
            self.mem[off + 3],
            self.mem[off + 4],
            self.mem[off + 5],
            self.mem[off + 6],
            self.mem[off + 7],
        ]))
    }

    fn write_u64(&mut self, addr: u64, val: u64) -> Result<()> {
        let off = addr as usize;
        if off + 8 > self.mem.len() {
            return Err(OctoError::InvalidApk("oob write".into()));
        }
        self.mem[off..off + 8].copy_from_slice(&val.to_le_bytes());
        Ok(())
    }

    pub fn load_bytes(&mut self, addr: u64, data: &[u8]) -> Result<()> {
        let off = addr as usize;
        if off + data.len() > self.mem.len() {
            return Err(OctoError::InvalidApk("oob load".into()));
        }
        self.mem[off..off + data.len()].copy_from_slice(data);
        Ok(())
    }

    fn n(&self) -> bool {
        self.nzcv & 0x8 != 0
    }
    fn z(&self) -> bool {
        self.nzcv & 0x4 != 0
    }
    fn c(&self) -> bool {
        self.nzcv & 0x2 != 0
    }
    fn v(&self) -> bool {
        self.nzcv & 0x1 != 0
    }

    fn set_nzcv(&mut self, n: bool, z: bool, c: bool, v: bool) {
        self.nzcv = (if n { 0x8 } else { 0 })
            | (if z { 0x4 } else { 0 })
            | (if c { 0x2 } else { 0 })
            | (if v { 0x1 } else { 0 });
    }

    fn cond_ok(&self, cond: u32) -> bool {
        match cond {
            0 => self.z(),
            1 => !self.z(),
            2 => self.c(),
            3 => !self.c(),
            4 => self.n(),
            5 => !self.n(),
            6 => self.v(),
            7 => !self.v(),
            8 => self.c() && !self.z(),
            9 => !self.c() || self.z(),
            10 => self.n() == self.v(),
            11 => self.n() != self.v(),
            12 => !self.z() && (self.n() == self.v()),
            13 => self.z() || (self.n() != self.v()),
            14 => true,
            _ => false,
        }
    }

    fn signext(val: u64, bits: u32) -> u64 {
        if val & (1u64 << (bits - 1)) != 0 {
            val | !((1u64 << bits) - 1)
        } else {
            val
        }
    }

    pub fn run(&mut self, max_steps: u64) -> RunResult {
        let mut output: Vec<u8> = Vec::new();
        let mut steps = 0u64;
        let mut err: Option<String> = None;
        while steps < max_steps && !self.halted {
            let insn = match self.read_u32(self.pc) {
                Ok(v) => v,
                Err(e) => {
                    err = Some(format!("{}", e));
                    break;
                }
            };
            let ctrl = self.execute(insn, &mut output);
            match ctrl {
                Ok(Ctrl::Next) => {
                    self.pc = self.pc.wrapping_add(4);
                }
                Ok(Ctrl::Jump(t)) => {
                    self.pc = t;
                }
                Ok(Ctrl::Halt(code)) => {
                    self.halted = true;
                    self.exit_code = code;
                }
                Err(e) => {
                    err = Some(format!("{}", e));
                    break;
                }
            }
            steps += 1;
        }
        RunResult {
            halted: self.halted,
            exit_code: self.exit_code,
            steps,
            output,
            error: err,
        }
    }

    fn execute(&mut self, insn: u32, output: &mut Vec<u8>) -> Result<Ctrl> {
        // NOP
        if insn == 0xD503201F {
            return Ok(Ctrl::Next);
        }
        // RET
        if (insn & 0xFFFFFC00) == 0xD65F0000 {
            let rn = ((insn >> 5) & 0x1F) as u32;
            let target = if rn == 31 { self.sp } else { self.x[rn as usize] };
            // RET sets pc to target; caller treats as jump
            // Actually RET should jump; model as Jump
            return Ok(Ctrl::Jump(target));
        }
        // BR
        if (insn & 0xFFFFFC00) == 0xD61F0000 {
            let rn = ((insn >> 5) & 0x1F) as u32;
            let target = self.sp_or_zero(rn);
            return Ok(Ctrl::Jump(target));
        }
        // BLR
        if (insn & 0xFFFFFC00) == 0xD63F0000 {
            let rn = ((insn >> 5) & 0x1F) as u32;
            let target = self.sp_or_zero(rn);
            self.x[30] = self.pc + 4;
            return Ok(Ctrl::Jump(target));
        }
        // B
        if (insn & 0xFC000000) == 0x14000000 {
            let imm26 = insn & 0x03FFFFFF;
            let off = Self::signext(imm26 as u64, 26) << 2;
            return Ok(Ctrl::Jump(self.pc.wrapping_add(off)));
        }
        // BL
        if (insn & 0xFC000000) == 0x94000000 {
            let imm26 = insn & 0x03FFFFFF;
            let off = Self::signext(imm26 as u64, 26) << 2;
            self.x[30] = self.pc + 4;
            return Ok(Ctrl::Jump(self.pc.wrapping_add(off)));
        }
        // B.cond
        if (insn & 0xFF000010) == 0x54000000 {
            let cond = insn & 0x0F;
            let imm19 = (insn >> 5) & 0x7FFFF;
            let off = Self::signext(imm19 as u64, 19) << 2;
            if self.cond_ok(cond) {
                return Ok(Ctrl::Jump(self.pc.wrapping_add(off)));
            }
            return Ok(Ctrl::Next);
        }
        // CBZ (64-bit)
        if (insn & 0xFF000000) == 0xB4000000 {
            let rt = (insn & 0x1F) as u32;
            let imm19 = (insn >> 5) & 0x7FFFF;
            let off = Self::signext(imm19 as u64, 19) << 2;
            if self.reg(rt) == 0 {
                return Ok(Ctrl::Jump(self.pc.wrapping_add(off)));
            }
            return Ok(Ctrl::Next);
        }
        // CBNZ (64-bit)
        if (insn & 0xFF000000) == 0xB5000000 {
            let rt = (insn & 0x1F) as u32;
            let imm19 = (insn >> 5) & 0x7FFFF;
            let off = Self::signext(imm19 as u64, 19) << 2;
            if self.reg(rt) != 0 {
                return Ok(Ctrl::Jump(self.pc.wrapping_add(off)));
            }
            return Ok(Ctrl::Next);
        }
        // ADR
        if (insn & 0x9F000000) == 0x10000000 {
            let rd = (insn & 0x1F) as u32;
            let immlo = ((insn >> 29) & 0x3) as u64;
            let immhi = ((insn >> 5) & 0x7FFFF) as u64;
            let imm = Self::signext((immhi << 2) | immlo, 21);
            self.set_reg(rd, self.pc.wrapping_add(imm));
            return Ok(Ctrl::Next);
        }
        // ADRP
        if (insn & 0x9F000000) == 0x90000000 {
            let rd = (insn & 0x1F) as u32;
            let immlo = ((insn >> 29) & 0x3) as u64;
            let immhi = ((insn >> 5) & 0x7FFFF) as u64;
            let imm = Self::signext((immhi << 2) | immlo, 21) << 12;
            self.set_reg(rd, (self.pc & !0xFFF).wrapping_add(imm));
            return Ok(Ctrl::Next);
        }
        // SVC
        if (insn & 0xFFE0001F) == 0xD4000001 {
            // syscall number in x8
            let nr = self.x[8];
            match nr {
                64 => {
                    // write(fd, buf, count)
                    let fd = self.x[0];
                    let buf = self.x[1];
                    let count = self.x[2] as usize;
                    if fd == 1 || fd == 2 {
                        for i in 0..count {
                            output.push(self.mem[(buf as usize) + i]);
                        }
                    }
                    self.x[0] = count as u64;
                }
                93 => {
                    // exit(code)
                    return Ok(Ctrl::Halt(self.x[0] as i64));
                }
                _ => {
                    // unknown syscall: return -ENOSYS
                    self.x[0] = (-38i64) as u64;
                }
            }
            return Ok(Ctrl::Next);
        }
        // MOVZ / MOVK / MOVN
        let top = insn & 0xFF000000;
        if top == 0xD2000000 || top == 0xF2000000 || top == 0x92000000 {
            let rd = (insn & 0x1F) as u32;
            let hw = ((insn >> 21) & 0x3) as u32;
            let imm16 = ((insn >> 5) & 0xFFFF) as u64;
            let shift = (hw * 16) as u32;
            let val = imm16 << shift;
            let cur = self.reg(rd);
            let res = if top == 0xD2000000 {
                // MOVZ: zero then set field
                // movz zeros the whole reg then sets the field; but if hw>0, lower bits zero. Actually MOVZ sets Rd = imm << shift, other bits 0.
                val
            } else if top == 0xF2000000 {
                // MOVK: keep other bits, set field
                cur & !(0xFFFFu64 << shift) | val
            } else {
                // MOVN: Rd = ~(imm << shift)
                !(val)
            };
            self.set_reg(rd, res);
            return Ok(Ctrl::Next);
        }
        // LDR unsigned offset (64-bit)
        if (insn & 0xFFC00000) == 0xF9400000 {
            let rt = (insn & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let base = self.sp_or_zero(rn);
            let addr = base.wrapping_add(imm12 * 8);
            let v = self.read_u64(addr)?;
            self.set_sp_or_reg(rt, v);
            // if rt==31 sets sp; handled by set_sp_or_reg? rt=31 means sp in ldr? LDR to sp allowed. yes.
            return Ok(Ctrl::Next);
        }
        // STR unsigned offset (64-bit)
        if (insn & 0xFFC00000) == 0xF9000000 {
            let rt = (insn & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let base = self.sp_or_zero(rn);
            let addr = base.wrapping_add(imm12 * 8);
            let v = self.sp_or_zero(rt);
            self.write_u64(addr, v)?;
            return Ok(Ctrl::Next);
        }
        // LDP (64-bit, signed offset, no writeback)
        if (insn & 0xFFC00000) == 0xA9400000 {
            let rt = (insn & 0x1F) as u32;
            let rt2 = ((insn >> 10) & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let imm7 = ((insn >> 15) & 0x7F) as i32;
            let off = ((imm7 << 25) >> 25) as i64 * 8;
            let base = self.sp_or_zero(rn) as i64;
            let addr = (base + off) as u64;
            let v1 = self.read_u64(addr)?;
            let v2 = self.read_u64(addr.wrapping_add(8))?;
            self.set_sp_or_reg(rt, v1);
            self.set_sp_or_reg(rt2, v2);
            return Ok(Ctrl::Next);
        }
        // STP (64-bit, signed offset, no writeback)
        if (insn & 0xFFC00000) == 0xA9000000 {
            let rt = (insn & 0x1F) as u32;
            let rt2 = ((insn >> 10) & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let imm7 = ((insn >> 15) & 0x7F) as i32;
            let off = ((imm7 << 25) >> 25) as i64 * 8;
            let base = self.sp_or_zero(rn) as i64;
            let addr = (base + off) as u64;
            let v1 = self.sp_or_zero(rt);
            let v2 = self.sp_or_zero(rt2);
            self.write_u64(addr, v1)?;
            self.write_u64(addr.wrapping_add(8), v2)?;
            return Ok(Ctrl::Next);
        }
        // Data processing immediate: ADD/SUB/ADDS/SUBS
        let opi = insn & 0xFF000000;
        if opi == 0x91000000 || opi == 0xD1000000 || opi == 0xB1000000 || opi == 0xF1000000 {
            let rd = (insn & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let shift = ((insn >> 22) & 0x3) as u32;
            let imm = if shift == 1 { imm12 << 12 } else { imm12 };
            let a = self.sp_or_zero(rn);
            let set_flags = opi == 0xB1000000 || opi == 0xF1000000;
            let sub = opi == 0xD1000000 || opi == 0xF1000000;
            let res = if sub { a.wrapping_sub(imm) } else { a.wrapping_add(imm) };
            // destination: if rd==31 and not setting flags? For ADD imm with Rd=31 means SP. Handle.
            if rd == 31 && !set_flags {
                // SP destination
                self.sp = res;
            } else {
                self.set_reg(rd, res);
            }
            if set_flags {
                let z = res == 0;
                let n = res >> 63 != 0;
                let (c, v) = if sub {
                    (a >= imm, ((a ^ imm) & (a ^ res)) >> 63 != 0)
                } else {
                    (res < a, ((a ^ res) & (imm ^ res)) >> 63 != 0) // approx
                };
                self.set_nzcv(n, z, c, v);
            }
            return Ok(Ctrl::Next);
        }
        // Data processing shifted register
        // match top byte + shift field? We'll match top byte only.
        let topb = (insn >> 24) & 0xFF;
        let is_dp_reg = matches!(topb, 0x8B | 0xCB | 0x8A | 0xAA | 0xCA | 0xAB | 0xEB);
        if is_dp_reg {
            let rd = (insn & 0x1F) as u32;
            let rn = ((insn >> 5) & 0x1F) as u32;
            let rm = ((insn >> 16) & 0x1F) as u32;
            let shift = ((insn >> 22) & 0x3) as u32;
            let imm6 = ((insn >> 10) & 0x3F) as u32;
            let mut mval = self.reg(rm);
            mval = match shift {
                0 => mval << (imm6 & 63), // LSL
                1 => mval >> (imm6 & 63), // LSR
                2 => (mval as i64 >> (imm6 & 63)) as u64, // ASR
                _ => mval,
            };
            let a = self.sp_or_zero(rn);
            let set_flags = topb == 0xAB || topb == 0xEB;
            let sub = topb == 0xCB || topb == 0xEB;
            let res = match topb {
                0x8A => a & mval,
                0xAA => a | mval,
                0xCA => a ^ mval,
                _ => {
                    if sub {
                        a.wrapping_sub(mval)
                    } else {
                        a.wrapping_add(mval)
                    }
                }
            };
            let logical = matches!(topb, 0x8A | 0xAA | 0xCA);
            if rd == 31 && !set_flags && !logical {
                self.sp = res;
            } else if rd != 31 {
                self.set_reg(rd, res);
            }
            if set_flags {
                let z = res == 0;
                let n = res >> 63 != 0;
                let (c, v) = if sub {
                    (a >= mval, ((a ^ mval) & (a ^ res)) >> 63 != 0)
                } else {
                    (res < a, ((a ^ res) & (mval ^ res)) >> 63 != 0)
                };
                self.set_nzcv(n, z, c, v);
            } else if logical {
                let z = res == 0;
                let n = res >> 63 != 0;
                self.set_nzcv(n, z, self.c(), self.v());
            }
            return Ok(Ctrl::Next);
        }

        Err(OctoError::UnsupportedArch(format!(
            "unsupported insn 0x{:08x} at pc 0x{:x}",
            insn, self.pc
        )))
    }
}

enum Ctrl {
    Next,
    Jump(u64),
    Halt(i64),
}

// ELF64 minimal loader
pub fn load_elf(cpu: &mut GuestCpu, data: &[u8]) -> Result<u64> {
    // ELF64 header
    if data.len() < 64 || &data[0..4] != b"\x7fELF" {
        return Err(OctoError::InvalidApk("not elf".into()));
    }
    if data[4] != 2 {
        return Err(OctoError::InvalidApk("not elf64".into()));
    }
    // e_entry at offset 24, 8 bytes
    let entry = u64::from_le_bytes(data[24..32].try_into().unwrap());
    // program headers: e_phoff at 32, e_phentsize at 54, e_phnum at 56
    let phoff = u64::from_le_bytes(data[32..40].try_into().unwrap()) as usize;
    let phentsize = u16::from_le_bytes(data[54..56].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(data[56..58].try_into().unwrap()) as usize;
    for i in 0..phnum {
        let off = phoff + i * phentsize;
        if off + phentsize > data.len() {
            break;
        }
        let p_type = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
        if p_type != 1 {
            // PT_LOAD
            continue;
        }
        let p_offset = u64::from_le_bytes(data[off + 8..off + 16].try_into().unwrap());
        let p_vaddr = u64::from_le_bytes(data[off + 16..off + 24].try_into().unwrap());
        let p_filesz = u64::from_le_bytes(data[off + 32..off + 40].try_into().unwrap());
        let p_memsz = u64::from_le_bytes(data[off + 40..off + 48].try_into().unwrap());
        // load
        let src = &data[p_offset as usize..(p_offset + p_filesz) as usize];
        let dst_off = p_vaddr as usize;
        cpu.mem[dst_off..dst_off + src.len()].copy_from_slice(src);
        // zero bss
        for b in &mut cpu.mem[dst_off + src.len()..dst_off + p_memsz as usize] {
            *b = 0;
        }
    }
    cpu.pc = entry;
    // set sp to top of memory
    cpu.sp = (cpu.mem.len() as u64) - 0x1000;
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_hello_world() {
        let mut cpu = GuestCpu::new(1 << 20);
        let base: u64 = 0x40000;
        // We'll place code at base (offset 0 in mem) and string at base+0x100
        let msg = b"Hello, OctoSpoon!\n";
        let msg_addr = base + 0x100;
        cpu.load_bytes(msg_addr, msg).unwrap();
        // build instructions
        let mut code: Vec<u32> = Vec::new();
        // mov x0, #1
        code.push(0xD2800020);
        // adr x1, msg
        // compute adr encoding: pc will be base + 4 (second insn). target msg_addr.
        // We'll patch after knowing pc. Instead compute manually:
        let pc_adr = base + 4;
        let imm = (msg_addr as i64) - (pc_adr as i64);
        let immlo = (imm as u64) & 0x3;
        let immhi = ((imm as u64) >> 2) & 0x7FFFF;
        let adr_insn = 0x10000000u32 | ((immlo as u32) << 29) | ((immhi as u32) << 5) | 1;
        code.push(adr_insn);
        // mov x2, #len
        let len = msg.len() as u32;
        code.push(0xD2800000 | (len << 5) | 2);
        // mov x8, #64
        code.push(0xD2800000 | (64 << 5) | 8);
        // svc #0
        code.push(0xD4000001);
        // mov x0, #0
        code.push(0xD2800000);
        // mov x8, #93
        code.push(0xD2800000 | (93 << 5) | 8);
        // svc #0
        code.push(0xD4000001);
        // write code bytes
        let mut bytes = Vec::new();
        for w in &code {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        cpu.load_bytes(base, &bytes).unwrap();
        cpu.pc = base;
        let res = cpu.run(1000);
        assert!(res.error.is_none(), "err: {:?}", res.error);
        assert!(res.halted);
        assert_eq!(res.exit_code, 0);
        assert_eq!(res.output, msg);
    }

    #[test]
    fn arithmetic_and_branch() {
        let mut cpu = GuestCpu::new(1 << 16);
        // mov x0, #5; mov x1, #7; add x2, x0, x1; cmp x2, #12; b.eq +8; mov x0,#1; b +8; mov x0,#0; mov x8,#93; svc #0
        let base: u64 = 0x1000;
        let code: Vec<u32> = vec![
            0xD28000A0, // mov x0,#5  (5<<5=0xA0? 5*32=160=0xA0 yes) | rd0 => 0xD28000A0? 0xD2800000 + 0xA0 = 0xD28000A0 yes
            0xD28000E1, // mov x1,#7  (7<<5=0xE0)+1
            0x8B010002, // add x2, x0, x1  (rm=1<<16=0x10000, rn=0<<5, rd=2) => 0x8B010002? 0x8B000000 | (1<<16) | (0<<5) | 2 = 0x8B010002
            0xF100305F, // cmp x2, #12  (subs xzr, x2, #12): opi SUBS imm, rd=31, rn=2, imm12=12. 0xF1000000 | (12<<10) | (2<<5) | 31 = 0xF100305F? 12<<10=0x3000, 2<<5=0x40, +31=0x5F => 0xF100305F yes
            0x54000060, // b.eq +12 (imm19=3). 0x54000000 | (3<<5) | 0
            0xD2800020, // mov x0,#1 (should skip)
            0x14000002, // b +8 (skip next mov x0,#0?) 
            0xD2800000, // mov x0,#0
            0xD2800BA8, // mov x8,#93
            0xD4000001, // svc #0
        ];
        let mut bytes = Vec::new();
        for w in &code {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        cpu.load_bytes(base, &bytes).unwrap();
        cpu.pc = base;
        let res = cpu.run(1000);
        assert!(res.error.is_none(), "{:?}", res.error);
        assert!(res.halted);
        assert_eq!(res.exit_code, 0); // x0 was 0 at exit
    }
}

/// Convenience: load an ELF64 binary into a fresh CPU and run it.
pub fn run_elf(data: &[u8], max_steps: u64) -> Result<RunResult> {
    let mut cpu = GuestCpu::new(1 << 22);
    load_elf(&mut cpu, data)?;
    Ok(cpu.run(max_steps))
}
