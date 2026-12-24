//! The Z80, the processor of the sound board. It has every documented instruction, with their
//! times, and the undocumented ones that work with half of an index register.
//!
//! The two flags without a name are not kept: nothing but `PUSH AF` can see them.

/// What the processor is connected to. The sound board has nothing at the I/O ports.
pub trait Bus {
    /// Reads a byte.
    fn read(&mut self, address: u16) -> u8;
    /// Writes a byte.
    fn write(&mut self, address: u16, value: u8);
}

const CARRY: u8 = 0x01;
const SUBTRACT: u8 = 0x02;
/// Parity of the result, or overflow.
const PARITY: u8 = 0x04;
const HALF: u8 = 0x10;
const ZERO: u8 = 0x40;
const SIGN: u8 = 0x80;

/// Places of the registers, by their number in the instructions. Number 6 means the memory at
/// HL, so the flags are there.
const B: usize = 0;
const D: usize = 2;
const H: usize = 4;
const L: usize = 5;
const F: usize = 6;
const A: usize = 7;

/// Which register goes where the instruction says HL.
#[derive(Clone, Copy, PartialEq)]
enum Index {
    Hl,
    Ix,
    Iy,
}

/// The processor.
#[derive(Debug, Clone, Default)]
pub struct Z80 {
    registers: [u8; 8],
    shadow: [u8; 8],
    ix: u16,
    iy: u16,
    sp: u16,
    pc: u16,
    i: u8,
    r: u8,
    enabled: bool,
    /// What `enabled` was before the last non-maskable interrupt, for `RETN`.
    saved_enabled: bool,
    /// No interrupt is accepted right after `EI`.
    just_enabled: bool,
    mode: u8,
    halted: bool,
}

const fn flag(condition: bool, flag: u8) -> u8 {
    if condition { flag } else { 0 }
}

/// Sign, zero and parity.
fn result_flags(value: u8) -> u8 {
    value & SIGN | flag(value == 0, ZERO) | flag(value.count_ones().is_multiple_of(2), PARITY)
}

impl Z80 {
    /// Whether an interrupt would be accepted now.
    pub fn accepts_interrupts(&self) -> bool {
        self.enabled && !self.just_enabled
    }

    /// Does the next instruction, or accepts an interrupt if there is one waiting. Returns how
    /// many clocks it takes.
    pub fn step(&mut self, bus: &mut impl Bus, interrupt: bool) -> u32 {
        if interrupt && self.accepts_interrupts() {
            (self.enabled, self.saved_enabled, self.halted) = (false, false, false);
            self.push(bus, self.pc);
            if self.mode == 2 {
                // Nothing drives the bus.
                let vector = u16::from_be_bytes([self.i, 0xFF]);
                self.pc = read_word(bus, vector);
                return 19;
            }
            self.pc = 0x38;
            return 13;
        }
        self.just_enabled = false;
        if self.halted {
            return 4;
        }
        let code = self.fetch_code(bus);
        self.run(bus, code, Index::Hl)
    }

    fn fetch_code(&mut self, bus: &mut impl Bus) -> u8 {
        self.r = self.r & 0x80 | self.r.wrapping_add(1) & 0x7F;
        self.fetch(bus)
    }

    fn fetch(&mut self, bus: &mut impl Bus) -> u8 {
        let value = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        value
    }

    fn fetch_word(&mut self, bus: &mut impl Bus) -> u16 {
        let low = self.fetch(bus);
        u16::from_le_bytes([low, self.fetch(bus)])
    }

    fn push(&mut self, bus: &mut impl Bus, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, high);
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, low);
    }

    fn pop(&mut self, bus: &mut impl Bus) -> u16 {
        let value = read_word(bus, self.sp);
        self.sp = self.sp.wrapping_add(2);
        value
    }

    /// A pair of registers by its first place.
    fn pair(&self, first: usize) -> u16 {
        u16::from_be_bytes([self.registers[first], self.registers[first + 1]])
    }

    fn set_pair(&mut self, first: usize, value: u16) {
        [self.registers[first], self.registers[first + 1]] = value.to_be_bytes();
    }

    fn index(&self, index: Index) -> u16 {
        match index {
            Index::Hl => self.pair(H),
            Index::Ix => self.ix,
            Index::Iy => self.iy,
        }
    }

    fn set_index(&mut self, index: Index, value: u16) {
        match index {
            Index::Hl => self.set_pair(H, value),
            Index::Ix => self.ix = value,
            Index::Iy => self.iy = value,
        }
    }

    /// BC, DE, HL or SP.
    fn wide(&self, number: u8, index: Index) -> u16 {
        match number {
            0 => self.pair(B),
            1 => self.pair(D),
            2 => self.index(index),
            _ => self.sp,
        }
    }

    fn set_wide(&mut self, number: u8, index: Index, value: u16) {
        match number {
            0 => self.set_pair(B, value),
            1 => self.set_pair(D, value),
            2 => self.set_index(index, value),
            _ => self.sp = value,
        }
    }

    fn af(&self) -> u16 {
        u16::from_be_bytes([self.registers[A], self.registers[F]])
    }

    /// A register that is not in memory. With an index, H and L are its halves.
    fn register(&self, number: usize, index: Index) -> u8 {
        match number {
            H if index != Index::Hl => (self.index(index) >> 8) as u8,
            L if index != Index::Hl => self.index(index) as u8,
            _ => self.registers[number],
        }
    }

    fn set_register(&mut self, number: usize, index: Index, value: u8) {
        let [low, high] = self.index(index).to_le_bytes();
        match number {
            H if index != Index::Hl => self.set_index(index, u16::from_le_bytes([low, value])),
            L if index != Index::Hl => self.set_index(index, u16::from_le_bytes([value, high])),
            _ => self.registers[number] = value,
        }
    }

    /// Where the memory of the instruction is: at HL, or at an index and a distance.
    fn address(&mut self, bus: &mut impl Bus, index: Index) -> u16 {
        let base = self.index(index);
        if index == Index::Hl {
            return base;
        }
        base.wrapping_add_signed((self.fetch(bus) as i8).into())
    }

    fn condition(&self, number: u8) -> bool {
        let flag = [ZERO, CARRY, PARITY, SIGN][usize::from(number >> 1)];
        (self.registers[F] & flag != 0) == (number & 1 != 0)
    }

    fn jump_relative(&mut self, bus: &mut impl Bus, jumps: bool) {
        let distance = self.fetch(bus) as i8;
        if jumps {
            self.pc = self.pc.wrapping_add_signed(distance.into());
        }
    }

    /// Adds, or subtracts, and returns the result without keeping it.
    fn sum(&mut self, value: u8, carry: bool, subtract: bool) -> u8 {
        let a = self.registers[A];
        let (a16, value16, carry) = (u16::from(a), u16::from(value), u16::from(carry));
        let wide = if subtract {
            a16.wrapping_sub(value16).wrapping_sub(carry)
        } else {
            a16 + value16 + carry
        };
        let result = wide as u8;
        // With a subtraction, it is the addition of the opposite.
        let other = if subtract { !value } else { value };
        let overflow = (a ^ result) & (other ^ result) & 0x80 != 0;
        self.registers[F] = result & SIGN
            | flag(result == 0, ZERO)
            | (a ^ value ^ result) & HALF
            | flag(overflow, PARITY)
            | flag(subtract, SUBTRACT)
            | flag(wide > 0xFF, CARRY);
        result
    }

    fn arithmetic(&mut self, operation: u8, value: u8) {
        let carry = self.registers[F] & CARRY != 0;
        self.registers[A] = match operation {
            0 => self.sum(value, false, false),
            1 => self.sum(value, carry, false),
            2 => self.sum(value, false, true),
            3 => self.sum(value, carry, true),
            7 => {
                self.sum(value, false, true);
                return;
            }
            _ => {
                let a = self.registers[A];
                let result = match operation {
                    4 => a & value,
                    5 => a ^ value,
                    _ => a | value,
                };
                self.registers[F] = result_flags(result) | flag(operation == 4, HALF);
                result
            }
        };
    }

    fn step_by_one(&mut self, value: u8, down: bool) -> u8 {
        let result = if down { value.wrapping_sub(1) } else { value.wrapping_add(1) };
        let half = if down { value & 0xF == 0 } else { value & 0xF == 0xF };
        self.registers[F] = self.registers[F] & CARRY
            | result & SIGN
            | flag(result == 0, ZERO)
            | flag(half, HALF)
            | flag(value == if down { 0x80 } else { 0x7F }, PARITY)
            | flag(down, SUBTRACT);
        result
    }

    fn add_wide(&mut self, index: Index, value: u16) {
        let base = self.index(index);
        let (result, carry) = base.overflowing_add(value);
        self.registers[F] = self.registers[F] & (SIGN | ZERO | PARITY)
            | flag((base ^ value ^ result) & 0x1000 != 0, HALF)
            | flag(carry, CARRY);
        self.set_index(index, result);
    }

    /// Adds to HL, or subtracts from it, with the carry.
    fn sum_wide(&mut self, value: u16, subtract: bool) {
        let base = self.pair(H);
        let carry = self.registers[F] & CARRY != 0;
        let (result, out) = if subtract {
            base.borrowing_sub(value, carry)
        } else {
            base.carrying_add(value, carry)
        };
        let other = if subtract { !value } else { value };
        let overflow = (base ^ result) & (other ^ result) & 0x8000 != 0;
        self.registers[F] = (result >> 8) as u8 & SIGN
            | flag(result == 0, ZERO)
            | flag((base ^ value ^ result) & 0x1000 != 0, HALF)
            | flag(overflow, PARITY)
            | flag(subtract, SUBTRACT)
            | flag(out, CARRY);
        self.set_pair(H, result);
    }

    fn adjust_decimal(&mut self) {
        let (a, flags) = (self.registers[A], self.registers[F]);
        let mut change = 0;
        if flags & HALF != 0 || a & 0xF > 9 {
            change |= 0x06;
        }
        let carry = flags & CARRY != 0 || a > 0x99;
        if carry {
            change |= 0x60;
        }
        let subtract = flags & SUBTRACT != 0;
        let result = if subtract { a.wrapping_sub(change) } else { a.wrapping_add(change) };
        self.registers[A] = result;
        self.registers[F] =
            result_flags(result) | (a ^ result) & HALF | flags & SUBTRACT | flag(carry, CARRY);
    }

    /// The four rotations of A with their own code, that change fewer flags.
    fn rotate_a(&mut self, operation: u8) {
        let kept = self.registers[F] & (SIGN | ZERO | PARITY);
        self.registers[A] = self.shift(operation, self.registers[A]);
        self.registers[F] = kept | self.registers[F] & CARRY;
    }

    fn shift(&mut self, operation: u8, value: u8) -> u8 {
        let carry = self.registers[F] & CARRY;
        let result = match operation {
            0 => value.rotate_left(1),
            1 => value.rotate_right(1),
            2 => value << 1 | carry,
            3 => value >> 1 | carry << 7,
            4 => value << 1,
            5 => value >> 1 | value & 0x80,
            6 => value << 1 | 1,
            _ => value >> 1,
        };
        let out = if operation & 1 == 0 { value >> 7 } else { value & 1 };
        self.registers[F] = result_flags(result) | out;
        result
    }

    fn run(&mut self, bus: &mut impl Bus, code: u8, index: Index) -> u32 {
        // What the prefix of the index takes, and how much more to find the memory.
        let prefix = if index == Index::Hl { 0 } else { 4 };
        let far = if index == Index::Hl { 0 } else { 12 };
        let (y, z) = (code >> 3 & 7, code & 7);
        let (from, to) = (usize::from(z), usize::from(y));
        match code {
            0x76 => {
                self.halted = true;
                4
            }
            0x40..0x80 if z == 6 => {
                let address = self.address(bus, index);
                self.registers[to] = bus.read(address);
                7 + far
            }
            0x40..0x80 if y == 6 => {
                let address = self.address(bus, index);
                bus.write(address, self.registers[from]);
                7 + far
            }
            0x40..0x80 => {
                let value = self.register(from, index);
                self.set_register(to, index, value);
                4 + prefix
            }
            0x80..0xC0 if z == 6 => {
                let address = self.address(bus, index);
                let value = bus.read(address);
                self.arithmetic(y, value);
                7 + far
            }
            0x80..0xC0 => {
                self.arithmetic(y, self.register(from, index));
                4 + prefix
            }
            0x00..0x40 => self.run_low(bus, code, index),
            _ => self.run_high(bus, code, index),
        }
    }

    fn run_low(&mut self, bus: &mut impl Bus, code: u8, index: Index) -> u32 {
        let prefix = if index == Index::Hl { 0 } else { 4 };
        let y = code >> 3 & 7;
        let (wide, to) = (y >> 1, usize::from(y));
        match code & 0xF {
            _ if code == 0x36 => {
                let address = self.address(bus, index);
                let value = self.fetch(bus);
                bus.write(address, value);
                if index == Index::Hl { 10 } else { 19 }
            }
            _ if code == 0x34 || code == 0x35 => {
                let address = self.address(bus, index);
                let value = bus.read(address);
                let value = self.step_by_one(value, code == 0x35);
                bus.write(address, value);
                if index == Index::Hl { 11 } else { 23 }
            }
            4 | 5 | 0xC | 0xD => {
                let value = self.step_by_one(self.register(to, index), code & 1 != 0);
                self.set_register(to, index, value);
                4 + prefix
            }
            6 | 0xE => {
                let value = self.fetch(bus);
                self.set_register(to, index, value);
                7 + prefix
            }
            1 => {
                let value = self.fetch_word(bus);
                self.set_wide(wide, index, value);
                10 + prefix
            }
            9 => {
                self.add_wide(index, self.wide(wide, index));
                11 + prefix
            }
            3 | 0xB => {
                let change = if code & 8 == 0 { 1 } else { -1 };
                self.set_wide(wide, index, self.wide(wide, index).wrapping_add_signed(change));
                6 + prefix
            }
            2 | 0xA => {
                let address = match wide {
                    0 | 1 => self.wide(wide, index),
                    _ => self.fetch_word(bus),
                };
                match code {
                    0x22 => {
                        write_word(bus, address, self.index(index));
                        return 16 + prefix;
                    }
                    0x2A => {
                        let value = read_word(bus, address);
                        self.set_index(index, value);
                        return 16 + prefix;
                    }
                    _ if code & 8 == 0 => bus.write(address, self.registers[A]),
                    _ => self.registers[A] = bus.read(address),
                }
                if wide < 2 { 7 } else { 13 }
            }
            7 | 0xF => {
                let (a, flags) = (self.registers[A], self.registers[F]);
                let kept = flags & (SIGN | ZERO | PARITY);
                match y {
                    0..4 => self.rotate_a(y),
                    4 => self.adjust_decimal(),
                    5 => {
                        self.registers[A] = !a;
                        self.registers[F] = flags | HALF | SUBTRACT;
                    }
                    6 => self.registers[F] = kept | CARRY,
                    _ => {
                        let carry = flags & CARRY;
                        self.registers[F] = kept | flag(carry != 0, HALF) | carry ^ CARRY;
                    }
                }
                4
            }
            _ => match y {
                0 => 4,
                1 => {
                    let af = self.af();
                    let [a, flags] = [
                        core::mem::replace(&mut self.shadow[A], (af >> 8) as u8),
                        core::mem::replace(&mut self.shadow[F], af as u8),
                    ];
                    (self.registers[A], self.registers[F]) = (a, flags);
                    4
                }
                2 => {
                    self.registers[B] = self.registers[B].wrapping_sub(1);
                    let jumps = self.registers[B] != 0;
                    self.jump_relative(bus, jumps);
                    if jumps { 13 } else { 8 }
                }
                _ => {
                    let jumps = y == 3 || self.condition(y - 4);
                    self.jump_relative(bus, jumps);
                    if jumps { 12 } else { 7 }
                }
            },
        }
    }

    fn run_high(&mut self, bus: &mut impl Bus, code: u8, index: Index) -> u32 {
        let prefix = if index == Index::Hl { 0 } else { 4 };
        let (y, z) = (code >> 3 & 7, code & 7);
        match code {
            0xCB => return self.run_bits(bus, index),
            0xED => return self.run_extended(bus),
            0xDD | 0xFD => {
                let next = self.fetch_code(bus);
                let index = if code == 0xDD { Index::Ix } else { Index::Iy };
                return self.run(bus, next, index);
            }
            0xC3 => {
                self.pc = self.fetch_word(bus);
                return 10;
            }
            0xC9 => {
                self.pc = self.pop(bus);
                return 10;
            }
            0xCD => {
                let target = self.fetch_word(bus);
                self.push(bus, self.pc);
                self.pc = target;
                return 17;
            }
            0xD9 => {
                for number in B..=L {
                    core::mem::swap(&mut self.registers[number], &mut self.shadow[number]);
                }
                return 4;
            }
            0xE9 => {
                self.pc = self.index(index);
                return 4 + prefix;
            }
            0xF9 => {
                self.sp = self.index(index);
                return 6 + prefix;
            }
            0xEB => {
                let (de, hl) = (self.pair(D), self.pair(H));
                self.set_pair(D, hl);
                self.set_pair(H, de);
                return 4;
            }
            0xE3 => {
                let value = read_word(bus, self.sp);
                write_word(bus, self.sp, self.index(index));
                self.set_index(index, value);
                return 19 + prefix;
            }
            0xD3 | 0xDB => {
                self.fetch(bus);
                if code == 0xDB {
                    self.registers[A] = 0xFF;
                }
                return 11;
            }
            0xF3 | 0xFB => {
                self.enabled = code == 0xFB;
                (self.saved_enabled, self.just_enabled) = (self.enabled, self.enabled);
                return 4;
            }
            _ => {}
        }
        match z {
            0 => {
                if self.condition(y) {
                    self.pc = self.pop(bus);
                    11
                } else {
                    5
                }
            }
            1 => {
                let value = self.pop(bus);
                if y == 6 {
                    [self.registers[A], self.registers[F]] = value.to_be_bytes();
                } else {
                    self.set_wide(y >> 1, index, value);
                }
                10 + prefix
            }
            2 => {
                let target = self.fetch_word(bus);
                if self.condition(y) {
                    self.pc = target;
                }
                10
            }
            4 => {
                let target = self.fetch_word(bus);
                if self.condition(y) {
                    self.push(bus, self.pc);
                    self.pc = target;
                    17
                } else {
                    10
                }
            }
            5 => {
                let value = if y == 6 { self.af() } else { self.wide(y >> 1, index) };
                self.push(bus, value);
                11 + prefix
            }
            6 => {
                let value = self.fetch(bus);
                self.arithmetic(y, value);
                7
            }
            _ => {
                self.push(bus, self.pc);
                self.pc = u16::from(y) * 8;
                11
            }
        }
    }

    /// Shifts, and single bits.
    fn run_bits(&mut self, bus: &mut impl Bus, index: Index) -> u32 {
        let far = index != Index::Hl;
        let address = self.address(bus, index);
        let code = if far { self.fetch(bus) } else { self.fetch_code(bus) };
        let (y, register) = (code >> 3 & 7, usize::from(code & 7));
        let in_memory = far || register == 6;
        let value = if in_memory { bus.read(address) } else { self.registers[register] };
        let result = match code >> 6 {
            0 => self.shift(y, value),
            1 => {
                let bit = value & 1 << y;
                self.registers[F] =
                    self.registers[F] & CARRY | HALF | bit & SIGN | flag(bit == 0, ZERO | PARITY);
                return if far { 20 } else { 8 + 4 * u32::from(in_memory) };
            }
            2 => value & !(1 << y),
            _ => value | 1 << y,
        };
        if in_memory {
            bus.write(address, result);
        }
        // With an index, the undocumented ones also leave the result in a register.
        if register != 6 {
            self.registers[register] = result;
        }
        if far {
            23
        } else if in_memory {
            15
        } else {
            8
        }
    }

    fn run_extended(&mut self, bus: &mut impl Bus) -> u32 {
        let code = self.fetch_code(bus);
        let y = code >> 3 & 7;
        let register = usize::from(y);
        match code {
            0xA0..=0xBF if code & 4 == 0 => return self.run_block(bus, code),
            0x40..0x80 => {}
            _ => return 8,
        }
        match code & 7 {
            0 => {
                if y != 6 {
                    self.registers[register] = 0xFF;
                }
                self.registers[F] = self.registers[F] & CARRY | result_flags(0xFF);
                12
            }
            1 => 12,
            2 => {
                self.sum_wide(self.wide(y >> 1, Index::Hl), y & 1 == 0);
                15
            }
            3 => {
                let address = self.fetch_word(bus);
                if y & 1 == 0 {
                    write_word(bus, address, self.wide(y >> 1, Index::Hl));
                } else {
                    let value = read_word(bus, address);
                    self.set_wide(y >> 1, Index::Hl, value);
                }
                20
            }
            4 => {
                let value = core::mem::take(&mut self.registers[A]);
                self.registers[A] = self.sum(value, false, true);
                8
            }
            5 => {
                self.pc = self.pop(bus);
                self.enabled = self.saved_enabled;
                14
            }
            6 => {
                self.mode = [0, 0, 1, 2][usize::from(y & 3)];
                8
            }
            _ => match y {
                0 => {
                    self.i = self.registers[A];
                    9
                }
                1 => {
                    self.r = self.registers[A];
                    9
                }
                2 | 3 => {
                    let value = if y == 2 { self.i } else { self.r };
                    self.registers[A] = value;
                    self.registers[F] = self.registers[F] & CARRY
                        | value & SIGN
                        | flag(value == 0, ZERO)
                        | flag(self.saved_enabled, PARITY);
                    9
                }
                4 | 5 => {
                    // Digits go around the memory and the low half of A.
                    let (a, address) = (self.registers[A], self.pair(H));
                    let value = bus.read(address);
                    let (a, value) = if y == 4 {
                        (a & 0xF0 | value & 0xF, a << 4 | value >> 4)
                    } else {
                        (a & 0xF0 | value >> 4, value << 4 | a & 0xF)
                    };
                    bus.write(address, value);
                    self.registers[A] = a;
                    self.registers[F] = self.registers[F] & CARRY | result_flags(a);
                    18
                }
                _ => 8,
            },
        }
    }

    /// Copies or looks for bytes. Those that repeat do it by going back to the instruction.
    fn run_block(&mut self, bus: &mut impl Bus, code: u8) -> u32 {
        let change = if code & 8 == 0 { 1 } else { -1 };
        let hl = self.pair(H);
        let value = bus.read(hl);
        let flags = self.registers[F];
        let repeats = match code & 3 {
            0 => {
                let (de, count) = (self.pair(D), self.pair(B).wrapping_sub(1));
                bus.write(de, value);
                self.set_pair(D, de.wrapping_add_signed(change));
                self.set_pair(B, count);
                self.registers[F] = flags & (SIGN | ZERO | CARRY) | flag(count != 0, PARITY);
                count != 0
            }
            1 => {
                let count = self.pair(B).wrapping_sub(1);
                self.set_pair(B, count);
                self.sum(value, false, true);
                self.registers[F] = self.registers[F] & (SIGN | ZERO | HALF | SUBTRACT)
                    | flags & CARRY
                    | flag(count != 0, PARITY);
                count != 0 && self.registers[F] & ZERO == 0
            }
            // There is nothing at the ports.
            kind => {
                let count = self.registers[B].wrapping_sub(1);
                if kind == 2 {
                    bus.write(hl, 0xFF);
                }
                self.registers[B] = count;
                self.registers[F] = count & SIGN | flag(count == 0, ZERO) | SUBTRACT;
                count != 0
            }
        };
        self.set_pair(H, hl.wrapping_add_signed(change));
        if repeats && code >= 0xB0 {
            self.pc = self.pc.wrapping_sub(2);
            21
        } else {
            16
        }
    }
}

fn read_word(bus: &mut impl Bus, address: u16) -> u16 {
    let low = bus.read(address);
    u16::from_le_bytes([low, bus.read(address.wrapping_add(1))])
}

fn write_word(bus: &mut impl Bus, address: u16, value: u16) {
    let [low, high] = value.to_le_bytes();
    bus.write(address, low);
    bus.write(address.wrapping_add(1), high);
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    struct Memory(Vec<u8>);

    impl Bus for Memory {
        fn read(&mut self, address: u16) -> u8 {
            self.0[usize::from(address)]
        }

        fn write(&mut self, address: u16, value: u8) {
            self.0[usize::from(address)] = value;
        }
    }

    /// Runs a program until it halts. Returns the clocks too.
    fn run(program: &[u8]) -> (Z80, Memory, u32) {
        let mut memory = Memory(vec![0; 0x1_0000]);
        memory.0[..program.len()].copy_from_slice(program);
        let (mut z80, mut clocks) = (Z80::default(), 0);
        while !z80.halted {
            clocks += z80.step(&mut memory, false);
        }
        (z80, memory, clocks)
    }

    #[test]
    fn sums_set_the_flags() {
        // LD A,x; an operation with a number; HALT.
        for (a, operation, value, result, flags) in [
            (0x7F, 0xC6, 0x01, 0x80, SIGN | HALF | PARITY),
            (0xFF, 0xC6, 0x01, 0x00, ZERO | HALF | CARRY),
            (0x80, 0xD6, 0x01, 0x7F, HALF | PARITY | SUBTRACT),
            (0x00, 0xD6, 0x01, 0xFF, SIGN | HALF | SUBTRACT | CARRY),
            (0x12, 0xFE, 0x12, 0x12, ZERO | SUBTRACT),
            (0x0F, 0xE6, 0x03, 0x03, HALF | PARITY),
            (0x0F, 0xEE, 0x0E, 0x01, 0),
        ] {
            let (z80, _, clocks) = run(&[0x3E, a, operation, value, 0x76]);
            let found = (z80.registers[A], z80.registers[F], clocks);
            assert_eq!(found, (result, flags, 7 + 7 + 4), "{operation:x}");
        }
    }

    #[test]
    fn decimal_numbers_are_adjusted() {
        // 19 + 28, and 42 - 17.
        assert_eq!(run(&[0x3E, 0x19, 0xC6, 0x28, 0x27, 0x76]).0.registers[A], 0x47);
        assert_eq!(run(&[0x3E, 0x42, 0xD6, 0x17, 0x27, 0x76]).0.registers[A], 0x25);
    }

    #[test]
    fn blocks_are_copied() {
        // LD HL,0; LD DE,8000; LD BC,3; LDIR; HALT.
        let program = [0x21, 0, 0, 0x11, 0, 0x80, 0x01, 3, 0, 0xED, 0xB0, 0x76];
        let (z80, memory, clocks) = run(&program);
        assert_eq!(memory.0[0x8000..0x8004], [0x21, 0, 0, 0]);
        assert_eq!((z80.pair(H), z80.pair(D), z80.pair(B)), (3, 0x8003, 0));
        assert_eq!(clocks, 3 * 10 + 2 * 21 + 16 + 4);
    }

    #[test]
    fn an_index_goes_with_a_distance() {
        // LD IX,8010; LD (IX-1),5A; SET 0,(IX-1); LD B,(IX-1); LD IXL,7; HALT.
        let program = [
            0xDD, 0x21, 0x10, 0x80, 0xDD, 0x36, 0xFF, 0x5A, 0xDD, 0xCB, 0xFF, 0xC6, 0xDD, 0x46,
            0xFF, 0xDD, 0x2E, 0x07, 0x76,
        ];
        let (z80, memory, clocks) = run(&program);
        assert_eq!((memory.0[0x800F], z80.registers[B], z80.ix), (0x5B, 0x5B, 0x8007));
        assert_eq!(clocks, 14 + 19 + 23 + 19 + 11 + 4);
    }

    #[test]
    fn loops_and_calls_take_their_time() {
        // LD SP,9000; LD B,3; DJNZ itself; CALL 000B; HALT; and there INC A; RET.
        let program = [0x31, 0, 0x90, 0x06, 3, 0x10, 0xFE, 0xCD, 0x0B, 0, 0x76, 0x3C, 0xC9];
        let (z80, memory, clocks) = run(&program);
        assert_eq!((z80.registers[A], z80.sp), (1, 0x9000));
        assert_eq!(memory.0[0x8FFE..0x9000], [0x0A, 0]);
        assert_eq!(clocks, 10 + 7 + 13 + 13 + 8 + 17 + 4 + 10 + 4);
    }

    #[test]
    fn an_interrupt_waits_for_the_instruction_after_enabling_them() {
        let mut memory = Memory(vec![0; 0x1_0000]);
        // LD SP,9000; IM 1; EI; NOP.
        memory.0[..7].copy_from_slice(&[0x31, 0, 0x90, 0xED, 0x56, 0xFB, 0]);
        let mut z80 = Z80::default();
        let places: Vec<_> = (0..5)
            .map(|_| {
                let clocks = z80.step(&mut memory, true);
                (z80.pc, clocks)
            })
            .collect();
        assert_eq!(places, [(3, 10), (5, 8), (6, 4), (7, 4), (0x38, 13)]);
        assert_eq!((memory.0[0x8FFE], z80.enabled), (7, false));
    }
}
