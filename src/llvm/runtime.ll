; Linux x86-64. All runtime helpers are internal to this module.
@stdin = external global ptr
@stdout = external global ptr
@stderr = external global ptr
declare i64 @fread(ptr, i64, i64, ptr)
declare i64 @fwrite(ptr, i64, i64, ptr)
declare i32 @ferror(ptr)
declare void @clearerr(ptr)
declare i32 @fflush(ptr)
declare void @exit(i32) noreturn
declare ptr @malloc(i64)
declare void @free(ptr)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1 immarg)
declare void @llvm.memmove.p0.p0.i64(ptr, ptr, i64, i1 immarg)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1 immarg)
declare i64 @llvm.umin.i64(i64, i64)

define internal void @rt.check(i1 %bad, ptr %msg, i64 %len) {
entry:
  br i1 %bad, label %fail, label %ok
fail:
  %err = load ptr, ptr @stderr
  call i64 @fwrite(ptr %msg, i64 1, i64 %len, ptr %err)
  call void @exit(i32 1)
  unreachable
ok:
  ret void
}

define internal { i64, i32 } @rt.io(ptr %stream, ptr %p, i64 %len, i1 %read) {
entry:
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %skip, label %transfer
skip:
  ret { i64, i32 } zeroinitializer
transfer:
  call void @clearerr(ptr %stream)
  br i1 %read, label %input, label %output
input:
  %r = call i64 @fread(ptr %p, i64 1, i64 %len, ptr %stream)
  br label %done
output:
  %w = call i64 @fwrite(ptr %p, i64 1, i64 %len, ptr %stream)
  br label %done
done:
  %n = phi i64 [ %r, %input ], [ %w, %output ]
  %status = call i32 @ferror(ptr %stream)
  %bad = icmp ne i32 %status, 0
  %code = zext i1 %bad to i32
  %a = insertvalue { i64, i32 } poison, i64 %n, 0
  %b = insertvalue { i64, i32 } %a, i32 %code, 1
  ret { i64, i32 } %b
}

; Two words preceding each aligned payload hold the malloc base and logical size.
define internal void @rt.free(ptr %p) {
entry:
  %empty = icmp eq ptr %p, null
  br i1 %empty, label %done, label %release
release:
  %slot = getelementptr i8, ptr %p, i64 -16
  %base = load ptr, ptr %slot, align 1
  call void @free(ptr %base)
  br label %done
done:
  ret void
}

define internal ptr @rt.alloc(i64 %n, i64 %a, ptr %msg, i64 %len) {
entry:
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %zero, label %request
zero:
  ret ptr null
request:
  %extra = add i64 %a, 15
  %total = add i64 %n, %extra
  %overflow = icmp ult i64 %total, %n
  call void @rt.check(i1 %overflow, ptr %msg, i64 %len)
  %base = call ptr @malloc(i64 %total)
  %failed = icmp eq ptr %base, null
  call void @rt.check(i1 %failed, ptr %msg, i64 %len)
  %address = ptrtoint ptr %base to i64
  %rounded = add i64 %address, %extra
  %mask = sub i64 0, %a
  %aligned = and i64 %rounded, %mask
  %p = inttoptr i64 %aligned to ptr
  %slot = getelementptr i8, ptr %p, i64 -16
  store ptr %base, ptr %slot, align 1
  %size = getelementptr i8, ptr %p, i64 -8
  store i64 %n, ptr %size, align 1
  ret ptr %p
}

define internal ptr @rt.realloc(ptr %old, i64 %n, i64 %a, ptr %msg, i64 %len) {
entry:
  %p = call ptr @rt.alloc(i64 %n, i64 %a, ptr %msg, i64 %len)
  %empty = icmp eq ptr %old, null
  br i1 %empty, label %done, label %copy
copy:
  %slot = getelementptr i8, ptr %old, i64 -8
  %prev = load i64, ptr %slot, align 1
  %count = call i64 @llvm.umin.i64(i64 %prev, i64 %n)
  call void @llvm.memcpy.p0.p0.i64(ptr %p, ptr %old, i64 %count, i1 false)
  call void @rt.free(ptr %old)
  br label %done
done:
  ret ptr %p
}
