use crate::Result;
use std::collections::HashMap;
use std::ops::Index;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct TypeId(pub(crate) u32);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Int(u32),
    Iptr,
    F32,
    F64,
    Ptr,
    Array(u64, TypeId),
    Struct(Vec<TypeId>),
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub size: u64,
    pub align: u64,
    pub offsets: Vec<u64>,
}

#[derive(Debug)]
pub struct Types {
    entries: Vec<Type>,
    ids: HashMap<Type, TypeId>,
    pub(crate) definitions: HashMap<TypeId, Vec<TypeId>>,
    layouts: Vec<Layout>,
}

impl Index<TypeId> for Types {
    type Output = Type;
    fn index(&self, id: TypeId) -> &Type {
        &self.entries[id.0 as usize]
    }
}

impl Default for Types {
    fn default() -> Self {
        let mut t = Self {
            entries: vec![],
            ids: HashMap::new(),
            definitions: HashMap::new(),
            layouts: vec![],
        };
        for name in [
            "i1", "i8", "i16", "i32", "i64", "i128", "iptr", "f32", "f64", "ptr",
        ] {
            t.intern(Self::builtin(name).unwrap()).unwrap();
        }
        t
    }
}
impl Types {
    pub fn builtin(name: &str) -> Option<Type> {
        Some(match name {
            "i1" | "i8" | "i16" | "i32" | "i64" | "i128" => Type::Int(name[1..].parse().unwrap()),
            "iptr" => Type::Iptr,
            "ptr" => Type::Ptr,
            "f32" => Type::F32,
            "f64" => Type::F64,
            _ => return None,
        })
    }
    pub fn id(&self, ty: &Type) -> TypeId {
        self.ids[ty]
    }
    pub(crate) fn intern(&mut self, ty: Type) -> Result<TypeId> {
        if let Some(id) = self.ids.get(&ty) {
            return Ok(*id);
        }
        let id = TypeId(
            self.entries
                .len()
                .try_into()
                .map_err(|_| "too many types")?,
        );
        self.ids.insert(ty.clone(), id);
        self.entries.push(ty);
        Ok(id)
    }
    pub fn fields(&self, id: TypeId) -> Option<&[TypeId]> {
        match &self[id] {
            Type::Struct(fields) => Some(fields),
            Type::Named(_) => self.definitions.get(&id).map(Vec::as_slice),
            _ => None,
        }
    }
    pub fn layout(&self, id: TypeId) -> &Layout {
        &self.layouts[id.0 as usize]
    }
    pub fn iter(&self) -> impl Iterator<Item = TypeId> {
        (0..self.entries.len()).map(|i| TypeId(i as u32))
    }

    // Compute dependencies first, including those behind zero-length arrays.
    // Explicit stack avoids recursion through long chains of forward references.
    pub(crate) fn finish(&mut self) -> std::result::Result<(), (TypeId, String)> {
        let mut state = vec![0; self.entries.len()];
        let mut layouts = vec![
            Layout {
                size: 0,
                align: 1,
                offsets: vec![]
            };
            state.len()
        ];
        for id in self.iter() {
            let mut stack = vec![(id, false)];
            while let Some((id, ready)) = stack.pop() {
                let i = id.0 as usize;
                if state[i] == 2 {
                    continue;
                }
                if ready {
                    layouts[i] = self.compute(id, &layouts).map_err(|msg| (id, msg))?;
                    state[i] = 2;
                    continue;
                }
                if state[i] == 1 {
                    return Err((id, format!("recursive type: {:?}", self[id])));
                }
                state[i] = 1;
                stack.push((id, true));
                match &self[id] {
                    Type::Array(_, elem) => stack.push((*elem, false)),
                    Type::Named(_) | Type::Struct(_) => {
                        let fields = self
                            .fields(id)
                            .ok_or_else(|| (id, format!("undefined type: {:?}", self[id])))?;
                        stack.extend(fields.iter().map(|&f| (f, false)));
                    }
                    _ => {}
                }
            }
        }
        self.layouts = layouts;
        Ok(())
    }
    // Initial target: x86_64 Linux, LLVM 21.
    fn compute(&self, id: TypeId, layouts: &[Layout]) -> Result<Layout> {
        let overflow = "type size exceeds signed pointer range";
        let mut offsets = vec![];
        let (size, align) = match self[id] {
            Type::Int(bits) => {
                let n = u64::from(bits.div_ceil(8));
                (n, n)
            }
            Type::Ptr | Type::Iptr | Type::F64 => (8, 8),
            Type::F32 => (4, 4),
            Type::Array(n, elem) => {
                if n > i64::MAX as u64 {
                    return Err("array length exceeds signed pointer range".into());
                }
                let e = &layouts[elem.0 as usize];
                (n.checked_mul(e.size).ok_or(overflow)?, e.align)
            }
            Type::Named(_) | Type::Struct(_) => {
                let mut pos = 0u64;
                let mut align = 1;
                for f in self.fields(id).unwrap() {
                    let l = &layouts[f.0 as usize];
                    align = align.max(l.align);
                    pos = pos.checked_next_multiple_of(l.align).ok_or(overflow)?;
                    offsets.push(pos);
                    pos = pos.checked_add(l.size).ok_or(overflow)?;
                }
                (pos.checked_next_multiple_of(align).ok_or(overflow)?, align)
            }
        };
        if size > i64::MAX as u64 {
            return Err(overflow.into());
        }
        Ok(Layout {
            size,
            align,
            offsets,
        })
    }
}
