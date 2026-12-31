use crate::{
    Result,
    signature::Symbols,
    syntax::Operand,
    types::{Type, TypeId},
};

#[derive(Clone, Debug)]
pub enum Constant {
    Zero,
    Int(u128),
    F32(u32),
    F64(u64),
    Address(String),
    Bytes(Vec<u8>),
    Aggregate(Vec<Constant>),
}
fn integer(s: &str, width: u32) -> Result<u128> {
    let negative = s.starts_with('-');
    let raw = s.strip_prefix('-').unwrap_or(s);
    let (digits, base) = raw.strip_prefix("0x").map_or((raw, 10), |d| (d, 16));
    let n = u128::from_str_radix(digits, base).map_err(|_| format!("invalid integer '{s}'"))?;
    let mask = u128::MAX >> (128 - width);
    if n > mask || (negative && n > (1u128 << (width - 1))) {
        return Err(format!("integer '{s}' out of range for {width} bits"));
    }
    Ok(if negative { n.wrapping_neg() & mask } else { n })
}
fn float(s: &str, single: bool) -> Result<Constant> {
    if let Some(raw) = s.strip_prefix("0x") {
        if raw.len() != if single { 8 } else { 16 } {
            return Err("wrong float bit pattern width".into());
        }
        let bits = u64::from_str_radix(raw, 16).map_err(|_| "invalid float bits")?;
        return Ok(if single {
            Constant::F32(bits as u32)
        } else {
            Constant::F64(bits)
        });
    }
    if single {
        if let Ok(n) = s.parse::<f32>()
            && n.is_finite()
        {
            return Ok(Constant::F32(n.to_bits()));
        }
    } else if let Ok(n) = s.parse::<f64>()
        && n.is_finite()
    {
        return Ok(Constant::F64(n.to_bits()));
    }
    Err(format!("invalid float '{s}'"))
}
impl Symbols<'_> {
    pub fn constant(&self, ty: TypeId, arg: &Operand) -> Result<Constant> {
        use Operand::*;
        let t = &self.types[ty];
        let v = match arg {
            Literal(s) if s == "zero" => Constant::Zero,
            Literal(s) if s == "null" && *t == Type::Ptr => Constant::Zero,
            Literal(s) if s == "pointer_width" && *t == Type::Iptr => Constant::Int(64),
            Literal(s) if s == "little_endian" && *t == Type::Int(1) => Constant::Int(1),
            Literal(s) if t.integer() => Constant::Int(integer(s, t.bits().unwrap())?),
            Literal(s) if t.float() => float(s, *t == Type::F32)?,
            Size(id) if *t == Type::Iptr => Constant::Int(self.types.layout(*id).size.into()),
            Align(id) if *t == Type::Iptr => Constant::Int(self.types.layout(*id).align.into()),
            Offset(id, k) if *t == Type::Iptr => Constant::Int(
                (*self
                    .types
                    .layout(*id)
                    .offsets
                    .get(*k as usize)
                    .ok_or("invalid offsetof field")?)
                .into(),
            ),
            Name(name)
                if *t == Type::Ptr
                    && (self.ordinary(name) || self.globals.contains(name.as_str())) =>
            {
                Constant::Address(name.clone())
            }
            Bytes(b) if *t == Type::Array(b.len() as u64, self.types.id(&Type::Int(8))) => {
                Constant::Bytes(b.clone())
            }
            Aggregate { array, items } => {
                let n = match t {
                    Type::Array(n, _) if *array => *n,
                    Type::Struct(_) | Type::Named(_) if !array => {
                        self.types.fields(ty).unwrap().len() as u64
                    }
                    _ => return Err("incorrect aggregate type".into()),
                };
                if n != items.len() as u64 {
                    return Err("incorrect aggregate length".into());
                }
                let mut values = vec![];
                for (i, item) in items.iter().enumerate() {
                    values.push(self.constant(self.types.element(ty, i as u64)?, item)?);
                }
                Constant::Aggregate(values)
            }
            _ => return Err(format!("invalid constant for {t:?}")),
        };
        Ok(v)
    }
    pub fn alignment(&self, op: Option<&Operand>, default: u64) -> Result<u64> {
        let Some(op) = op else { return Ok(default) };
        let n = match op {
            Operand::Literal(s) if !s.starts_with('-') => integer(s, 64)? as u64,
            Operand::Align(t) => self.types.layout(*t).align,
            _ => return Err("expected alignment constant".into()),
        };
        if !n.is_power_of_two() {
            return Err("alignment must be a power of two".into());
        }
        Ok(n)
    }
}
