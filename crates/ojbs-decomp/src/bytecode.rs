//! JVM bytecode decoder: all 202 defined opcodes, including `wide`, `tableswitch`,
//! `lookupswitch`, `invokeinterface`, `invokedynamic` and `multianewarray`.
//!
//! Every instruction keeps its byte offset so branch targets and exception ranges stay
//! meaningful. Decoding is total: a truncated or malformed stream returns an error with
//! the offending offset instead of panicking.

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    None,
    /// `bipush`, `newarray`
    S1(i8),
    /// local index, `ret`
    U1(u8),
    /// `sipush`, branch offset
    S2(i16),
    /// constant-pool index
    U2(u16),
    /// `iinc` index
    Iinc(u8, i8),
    /// `goto_w`, `jsr_w`
    S4(i32),
    Wide {
        opcode: &'static str,
        index: u16,
        constant: Option<i16>,
    },
    TableSwitch {
        default: i32,
        low: i32,
        high: i32,
        targets: Vec<i32>,
    },
    LookupSwitch {
        default: i32,
        pairs: Vec<(i32, i32)>,
    },
    InvokeInterface {
        index: u16,
        count: u8,
    },
    InvokeDynamic {
        index: u16,
    },
    MultiArray {
        index: u16,
        dimensions: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Insn {
    pub offset: u32,
    pub opcode: u8,
    pub mnemonic: &'static str,
    pub operand: Operand,
}

impl Insn {
    /// Absolute branch target, when this instruction is a branch.
    pub fn branch_target(&self) -> Option<i64> {
        match self.operand {
            Operand::S2(delta) => Some(self.offset as i64 + delta as i64),
            Operand::S4(delta) => Some(self.offset as i64 + delta as i64),
            _ => None,
        }
    }
}

pub const OPCODE_COUNT: usize = 202;

/// Mnemonics indexed by opcode byte (`0x00..=0xC9`).
pub const NAMES: [&str; OPCODE_COUNT] = [
    "nop", "aconst_null", "iconst_m1", "iconst_0", "iconst_1", "iconst_2", "iconst_3",
    "iconst_4", "iconst_5", "lconst_0", "lconst_1", "fconst_0", "fconst_1", "fconst_2",
    "dconst_0", "dconst_1", "bipush", "sipush", "ldc", "ldc_w", "ldc2_w", "iload", "lload",
    "fload", "dload", "aload", "iload_0", "iload_1", "iload_2", "iload_3", "lload_0",
    "lload_1", "lload_2", "lload_3", "fload_0", "fload_1", "fload_2", "fload_3", "dload_0",
    "dload_1", "dload_2", "dload_3", "aload_0", "aload_1", "aload_2", "aload_3", "iaload",
    "laload", "faload", "daload", "aaload", "baload", "caload", "saload", "istore", "lstore",
    "fstore", "dstore", "astore", "istore_0", "istore_1", "istore_2", "istore_3", "lstore_0",
    "lstore_1", "lstore_2", "lstore_3", "fstore_0", "fstore_1", "fstore_2", "fstore_3",
    "dstore_0", "dstore_1", "dstore_2", "dstore_3", "astore_0", "astore_1", "astore_2",
    "astore_3", "iastore", "lastore", "fastore", "dastore", "aastore", "bastore", "castore",
    "sastore", "pop", "pop2", "dup", "dup_x1", "dup_x2", "dup2", "dup2_x1", "dup2_x2", "swap",
    "iadd", "ladd", "fadd", "dadd", "isub", "lsub", "fsub", "dsub", "imul", "lmul", "fmul",
    "dmul", "idiv", "ldiv", "fdiv", "ddiv", "irem", "lrem", "frem", "drem", "ineg", "lneg",
    "fneg", "dneg", "ishl", "lshl", "ishr", "lshr", "iushr", "lushr", "iand", "land", "ior",
    "lor", "ixor", "lxor", "iinc", "i2l", "i2f", "i2d", "l2i", "l2f", "l2d", "f2i", "f2l",
    "f2d", "d2i", "d2l", "d2f", "i2b", "i2c", "i2s", "lcmp", "fcmpl", "fcmpg", "dcmpl",
    "dcmpg", "ifeq", "ifne", "iflt", "ifge", "ifgt", "ifle", "if_icmpeq", "if_icmpne",
    "if_icmplt", "if_icmpge", "if_icmpgt", "if_icmple", "if_acmpeq", "if_acmpne", "goto",
    "jsr", "ret", "tableswitch", "lookupswitch", "ireturn", "lreturn", "freturn", "dreturn",
    "areturn", "return", "getstatic", "putstatic", "getfield", "putfield", "invokevirtual",
    "invokespecial", "invokestatic", "invokeinterface", "invokedynamic", "new", "newarray",
    "anewarray", "arraylength", "athrow", "checkcast", "instanceof", "monitorenter",
    "monitorexit", "wide", "multianewarray", "ifnull", "ifnonnull", "goto_w", "jsr_w",
];

/// Instruction length in bytes; `0` marks an opcode whose length depends on its operands.
/// Derived rather than tabulated so a missing opcode cannot silently shift the table.
fn length_of(opcode: u8) -> u8 {
    match opcode {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3A | 0xA9 | 0xBC => 2,
        0x11 | 0x13 | 0x14 | 0x84 | 0x99..=0xA8 | 0xB2..=0xB8 | 0xBB | 0xBD | 0xC0 | 0xC1
        | 0xC6 | 0xC7 => 3,
        0xC8 | 0xC9 => 5,
        TABLESWITCH | LOOKUPSWITCH | WIDE | INVOKEINTERFACE | INVOKEDYNAMIC | MULTIANEWARRAY => 0,
        _ => 1,
    }
}

const TABLESWITCH: u8 = 0xAA;
const LOOKUPSWITCH: u8 = 0xAB;
const WIDE: u8 = 0xC4;
const INVOKEINTERFACE: u8 = 0xB9;
const INVOKEDYNAMIC: u8 = 0xBA;
const MULTIANEWARRAY: u8 = 0xC5;

pub fn mnemonic(opcode: u8) -> &'static str {
    NAMES.get(opcode as usize).copied().unwrap_or("<invalid>")
}

/// Decodes a method's `code` array into instructions.
pub fn decode(code: &[u8]) -> Result<Vec<Insn>> {
    let mut out = Vec::with_capacity(code.len() / 2 + 1);
    let mut offset = 0usize;
    while offset < code.len() {
        let opcode = code[offset];
        if opcode as usize >= OPCODE_COUNT {
            return Err(Error::Class {
                class: "<bytecode>".into(),
                message: format!("reserved opcode {opcode:#04x} at offset {offset}"),
            });
        }
        let start = offset;
        offset += 1;
        let operand = match opcode {
            TABLESWITCH => {
                offset += padding(offset);
                let default = read_s4(code, &mut offset)?;
                let low = read_s4(code, &mut offset)?;
                let high = read_s4(code, &mut offset)?;
                if high < low {
                    return Err(bytecode_error(start, "tableswitch high < low"));
                }
                let count = (high as i64 - low as i64 + 1) as usize;
                if count > 65_536 {
                    return Err(bytecode_error(start, "tableswitch too large"));
                }
                // Refuse to size the vector from a count the stream cannot back.
                if count
                    .checked_mul(4)
                    .map_or(true, |need| need > code.len().saturating_sub(offset))
                {
                    return Err(bytecode_error(start, "tableswitch targets truncated"));
                }
                let mut targets = Vec::with_capacity(count);
                for _ in 0..count {
                    targets.push(read_s4(code, &mut offset)?);
                }
                Operand::TableSwitch {
                    default,
                    low,
                    high,
                    targets,
                }
            }
            LOOKUPSWITCH => {
                offset += padding(offset);
                let default = read_s4(code, &mut offset)?;
                let pairs = read_s4(code, &mut offset)?;
                if pairs < 0 || pairs > 65_536 {
                    return Err(bytecode_error(start, "lookupswitch npairs out of range"));
                }
                let pair_count = pairs as usize;
                if pair_count
                    .checked_mul(8)
                    .map_or(true, |need| need > code.len().saturating_sub(offset))
                {
                    return Err(bytecode_error(start, "lookupswitch pairs truncated"));
                }
                let mut entries = Vec::with_capacity(pair_count);
                for _ in 0..pair_count {
                    let key = read_s4(code, &mut offset)?;
                    let target = read_s4(code, &mut offset)?;
                    entries.push((key, target));
                }
                Operand::LookupSwitch {
                    default,
                    pairs: entries,
                }
            }
            WIDE => {
                let inner = *code.get(offset).ok_or_else(|| {
                    bytecode_error(start, "wide at end of code")
                })?;
                offset += 1;
                // Only iload..aload, istore..astore, ret and iinc may be widened.
                if !matches!(inner, 0x15..=0x19 | 0x36..=0x3A | 0xA9 | 0x84) {
                    return Err(bytecode_error(
                        start,
                        &format!("wide with illegal opcode {inner:#04x}"),
                    ));
                }
                let index = read_u2(code, &mut offset)?;
                let constant = if inner == 0x84 {
                    Some(read_s2(code, &mut offset)?)
                } else {
                    None
                };
                Operand::Wide {
                    opcode: mnemonic(inner),
                    index,
                    constant,
                }
            }
            INVOKEINTERFACE => {
                let index = read_u2(code, &mut offset)?;
                let count = read_u1(code, &mut offset)?;
                let _zero = read_u1(code, &mut offset)?;
                Operand::InvokeInterface { index, count }
            }
            INVOKEDYNAMIC => {
                let index = read_u2(code, &mut offset)?;
                let _zero = read_u2(code, &mut offset)?;
                Operand::InvokeDynamic { index }
            }
            MULTIANEWARRAY => {
                let index = read_u2(code, &mut offset)?;
                let dimensions = read_u1(code, &mut offset)?;
                Operand::MultiArray { index, dimensions }
            }
            other => match length_of(other) {
                1 => Operand::None,
                2 => match other {
                    0x10 => Operand::S1(read_u1(code, &mut offset)? as i8),
                    0x11 => Operand::S2(read_s2(code, &mut offset)?),
                    0x12 => Operand::U2(read_u1(code, &mut offset)? as u16),
                    0xBC => Operand::U1(read_u1(code, &mut offset)?),
                    _ => Operand::U1(read_u1(code, &mut offset)?),
                },
                3 => match other {
                    0x84 => {
                        let index = read_u1(code, &mut offset)?;
                        let delta = read_u1(code, &mut offset)? as i8;
                        Operand::Iinc(index, delta)
                    }
                    0x13 | 0x14 | 0xB2 | 0xB3 | 0xB4 | 0xB5 | 0xB6 | 0xB7 | 0xB8 | 0xBB
                    | 0xBD | 0xC0 | 0xC1 => Operand::U2(read_u2(code, &mut offset)?),
                    _ => Operand::S2(read_s2(code, &mut offset)?),
                },
                5 => Operand::S4(read_s4(code, &mut offset)?),
                _ => return Err(bytecode_error(start, "unhandled opcode length")),
            },
        };
        let insn_offset = u32::try_from(start)
            .map_err(|_| bytecode_error(start, "code offset exceeds u32"))?;
        out.push(Insn {
            offset: insn_offset,
            opcode,
            mnemonic: mnemonic(opcode),
            operand,
        });
    }
    Ok(out)
}

fn padding(offset: usize) -> usize {
    (4 - (offset % 4)) % 4
}

fn bytecode_error(offset: usize, message: &str) -> Error {
    Error::Class {
        class: "<bytecode>".into(),
        message: format!("{message} at offset {offset}"),
    }
}

fn read_u1(code: &[u8], offset: &mut usize) -> Result<u8> {
    let value = *code.get(*offset).ok_or_else(|| bytecode_error(*offset, "truncated"))?;
    *offset += 1;
    Ok(value)
}

fn read_u2(code: &[u8], offset: &mut usize) -> Result<u16> {
    let hi = read_u1(code, offset)?;
    let lo = read_u1(code, offset)?;
    Ok(u16::from_be_bytes([hi, lo]))
}

fn read_s2(code: &[u8], offset: &mut usize) -> Result<i16> {
    Ok(read_u2(code, offset)? as i16)
}

fn read_s4(code: &[u8], offset: &mut usize) -> Result<i32> {
    let mut bytes = [0u8; 4];
    for byte in &mut bytes {
        *byte = read_u1(code, offset)?;
    }
    Ok(i32::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        assert_eq!(NAMES.len(), OPCODE_COUNT);
        assert_eq!(length_of(0x10), 2);
        assert_eq!(length_of(0x84), 3);
        assert_eq!(length_of(0xC9), 5);
        assert_eq!(length_of(0xAA), 0);
        assert_eq!(length_of(0x00), 1);
        assert_eq!(NAMES[0], "nop");
        assert_eq!(NAMES[0xC9], "jsr_w");
        assert_eq!(NAMES[0xB1], "return");
    }

    #[test]
    fn decodes_simple_sequence() {
        // iconst_1; istore_1; iload_1; ireturn
        let code = [0x04, 0x3C, 0x1B, 0xAC];
        let insns = decode(&code).unwrap();
        assert_eq!(insns.len(), 4);
        assert_eq!(insns[1].mnemonic, "istore_1");
        assert_eq!(insns[3].mnemonic, "ireturn");
        assert_eq!(insns[2].offset, 2);
    }

    #[test]
    fn decodes_branch_targets() {
        // goto +4 (0x00 -> 0x04)
        let code = [0xA7, 0x00, 0x04, 0x00, 0x00, 0xB1];
        let insns = decode(&code).unwrap();
        assert_eq!(insns[0].mnemonic, "goto");
        assert_eq!(insns[0].branch_target(), Some(4));
        assert_eq!(insns[1].mnemonic, "nop");
    }

    #[test]
    fn decodes_iinc_and_ldc() {
        let code = [0x84, 0x02, 0x05, 0x12, 0x07];
        let insns = decode(&code).unwrap();
        assert_eq!(insns[0].operand, Operand::Iinc(2, 5));
        assert_eq!(insns[1].operand, Operand::U2(7));
    }

    #[test]
    fn decodes_tableswitch_with_padding() {
        // offset 0: tableswitch, 3 pad bytes, default=10, low=0, high=1, targets 20, 30
        let mut code = vec![0xAA, 0, 0, 0];
        code.extend_from_slice(&10i32.to_be_bytes());
        code.extend_from_slice(&0i32.to_be_bytes());
        code.extend_from_slice(&1i32.to_be_bytes());
        code.extend_from_slice(&20i32.to_be_bytes());
        code.extend_from_slice(&30i32.to_be_bytes());
        let insns = decode(&code).unwrap();
        match &insns[0].operand {
            Operand::TableSwitch {
                default,
                low,
                high,
                targets,
            } => {
                assert_eq!((*default, *low, *high), (10, 0, 1));
                assert_eq!(targets, &vec![20, 30]);
            }
            other => panic!("unexpected operand {other:?}"),
        }
    }

    #[test]
    fn decodes_wide() {
        // wide iload 300
        let code = [0xC4, 0x15, 0x01, 0x2C];
        let insns = decode(&code).unwrap();
        assert_eq!(
            insns[0].operand,
            Operand::Wide {
                opcode: "iload",
                index: 300,
                constant: None
            }
        );
    }

    #[test]
    fn rejects_truncated_and_reserved() {
        assert!(decode(&[0x10]).is_err());
        assert!(decode(&[0xFF]).is_err());
        assert!(decode(&[0xAA, 0, 0]).is_err());
    }

    #[test]
    fn rejects_hostile_switch_sizes_without_allocating() {
        // tableswitch claiming 65536 targets in a 16-byte stream
        let mut code = vec![0xAA, 0, 0, 0];
        code.extend_from_slice(&0i32.to_be_bytes()); // default
        code.extend_from_slice(&0i32.to_be_bytes()); // low
        code.extend_from_slice(&65_535i32.to_be_bytes()); // high -> 65536 targets
        assert!(decode(&code).is_err());
        // lookupswitch claiming 65536 pairs in a 12-byte stream
        let mut code = vec![0xAB, 0, 0, 0];
        code.extend_from_slice(&0i32.to_be_bytes()); // default
        code.extend_from_slice(&65_536i32.to_be_bytes()); // npairs
        assert!(decode(&code).is_err());
    }

    #[test]
    fn rejects_wide_with_illegal_opcode() {
        // wide return is not a legal widening
        assert!(decode(&[0xC4, 0xB1, 0, 0]).is_err());
        // wide iinc stays legal
        assert!(decode(&[0xC4, 0x84, 0, 1, 0, 2]).is_ok());
    }
}
