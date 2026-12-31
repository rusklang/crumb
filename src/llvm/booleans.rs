use super::*;

impl Emitter<'_> {
    // An aggregate loaded from arbitrary bytes may contain 0xff in an i1 field.
    // A typed store writes 0/1 there. Keep raw memcpy/memmove byte-exact.
    // Generate one helper per type, using a loop even for very large arrays.
    pub(super) fn normalize_store(&mut self, ty: TypeId, ptr: &str) {
        if self.boolean_helper(ty) {
            self.line(format!("call void @rt.canonical.{}(ptr {ptr})", ty.0));
        }
    }
    fn boolean_helper(&mut self, root: TypeId) -> bool {
        let mut stack = vec![(root, false)];
        while let Some((ty, ready)) = stack.pop() {
            if self.boolean_types.contains_key(&ty) {
                continue;
            }
            let mut body = String::new();
            if self.types.layout(ty).size != 0 {
                match self.types[ty]{
                    Type::Int(1)=>body.push_str("  %x = load i8, ptr %p, align 1\n  %bit = and i8 %x, 1\n  store i8 %bit, ptr %p, align 1\n"),
                    Type::Array(n,elem)=>{
                        if !ready{
                            stack.push((ty,true));
                            stack.push((elem,false));
                            continue
                        }
                        if self.boolean_types[&elem]{
                            let stride=self.types.layout(elem).size;
                            let child=elem.0;
                            writeln!(body,"  br label %loop
loop:
  %i = phi i64 [0, %entry], [%next, %loop]
  %offset = mul i64 %i, {stride}
  %q = getelementptr i8, ptr %p, i64 %offset
  call void @rt.canonical.{child}(ptr %q)
  %next = add i64 %i, 1
  %done = icmp eq i64 %next, {n}
  br i1 %done, label %end, label %loop
end:").unwrap()
                        }
                    }
                    Type::Struct(_)|Type::Named(_)=>{
                        let fields=self.types.fields(ty).unwrap();
                        if !ready{
                            stack.push((ty,true));
                            stack.extend(fields.iter().map(|&id|(id,false)));
                            continue
                        }
                        for (i,field) in fields.iter().enumerate(){
                            if self.boolean_types[field]{
                                let offset=self.types.layout(ty).offsets[i];
                                writeln!(body,"  %q{i} = getelementptr i8, ptr %p, i64 {offset}\n  call void @rt.canonical.{}(ptr %q{i})",field.0).unwrap()
                            }
                        }
                    }
                    _=>{}
                }
            }
            self.boolean_types.insert(ty, !body.is_empty());
            if !body.is_empty() {
                self.declarations.insert(format!("define internal void @rt.canonical.{}(ptr %p) {{\nentry:\n{body}  ret void\n}}",ty.0));
            }
        }
        self.boolean_types[&root]
    }
}
