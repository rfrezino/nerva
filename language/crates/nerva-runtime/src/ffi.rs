use crate::prelude::*;

#[cfg(unix)]
extern "C" {
    fn dlopen(path: *const std::os::raw::c_char, flags: i32) -> *mut std::os::raw::c_void;
    fn dlsym(handle: *mut std::os::raw::c_void, name: *const std::os::raw::c_char) -> *mut std::os::raw::c_void;
}

/// Calls a C function by name (RFC-003). Shortcut: every argument and the result travel as one 64-bit
/// register (`integer` = C long/size_t, `bool`, `text` as a NUL-terminated string, copied in and out), up to 8 arguments;
/// upgrade to libffi when a driver needs structs, floats, 32-bit ints or callbacks.
#[cfg(unix)]
pub fn call_foreign(name: &str, lib: Option<&str>, ret: Option<&str>, args: Vec<Value>) -> R {
    use std::ffi::CString;
    let fail = |m: String| RtError::new(ErrorKind::Io, m);
    let cstr = |s: &str| CString::new(s).map_err(|_| RtError::new(ErrorKind::Internal, "text with a NUL byte cannot cross the C boundary".into()));
    // `lib` may list candidates separated by `|`; the first that loads wins (portable across machines)
    // SAFETY: dlopen/dlsym only look names up; a null path means the process itself.
    let mut handle = std::ptr::null_mut();
    match lib {
        None => handle = unsafe { dlopen(std::ptr::null(), 2) },
        Some(libs) => {
            for l in libs.split('|') {
                handle = unsafe { dlopen(cstr(l)?.as_ptr(), 2) };
                if !handle.is_null() {
                    break;
                }
            }
        }
    }
    if handle.is_null() {
        return Err(fail(format!("cannot load library {:?}", lib)));
    }
    let cname = cstr(name)?;
    let sym = unsafe { dlsym(handle, cname.as_ptr()) };
    if sym.is_null() {
        return Err(fail(format!("foreign symbol `{}` not found", name)));
    }
    let mut keep = vec![]; // owns the C strings for the duration of the call (borrowed, never retained by C)
    let mut regs = vec![];
    for a in args {
        regs.push(match a {
            Value::Int(n) => n,
            Value::Bool(b) => b as i64,
            Value::Str(s) => {
                let c = cstr(&s)?;
                let p = c.as_ptr() as i64;
                keep.push(c);
                p
            }
            _ => return Err(fail("unsupported foreign argument".into())),
        });
    }
    // SAFETY: the signature was declared by the class author as `unsafe`; arity matches the declaration.
    let r: i64 = unsafe {
        use std::mem::transmute as t;
        match regs[..] {
            [] => t::<_, extern "C" fn() -> i64>(sym)(),
            [a] => t::<_, extern "C" fn(i64) -> i64>(sym)(a),
            [a, b] => t::<_, extern "C" fn(i64, i64) -> i64>(sym)(a, b),
            [a, b, c] => t::<_, extern "C" fn(i64, i64, i64) -> i64>(sym)(a, b, c),
            [a, b, c, d] => t::<_, extern "C" fn(i64, i64, i64, i64) -> i64>(sym)(a, b, c, d),
            [a, b, c, d, e] => t::<_, extern "C" fn(i64, i64, i64, i64, i64) -> i64>(sym)(a, b, c, d, e),
            [a, b, c, d, e, g] => t::<_, extern "C" fn(i64, i64, i64, i64, i64, i64) -> i64>(sym)(a, b, c, d, e, g),
            [a, b, c, d, e, g, h] => t::<_, extern "C" fn(i64, i64, i64, i64, i64, i64, i64) -> i64>(sym)(a, b, c, d, e, g, h),
            [a, b, c, d, e, g, h, i] => t::<_, extern "C" fn(i64, i64, i64, i64, i64, i64, i64, i64) -> i64>(sym)(a, b, c, d, e, g, h, i),
            _ => return Err(fail("foreign functions take at most 8 arguments".into())),
        }
    };
    drop(keep);
    Ok(match ret {
        Some("integer") => Value::Int(r),
        Some("bool") => Value::Bool(r as u8 != 0),
        // SAFETY: the declaration says the C function returns a NUL-terminated string (or NULL); it is copied, never kept.
        Some("text") if r != 0 => Value::Str(unsafe { std::ffi::CStr::from_ptr(r as *const std::os::raw::c_char) }.to_string_lossy().into_owned()),
        Some("text") => Value::Str(String::new()),
        _ => Value::Unit,
    })
}

#[cfg(not(unix))]
pub(crate) fn call_foreign(_: &FnDecl, _: &Foreign, _: Vec<Value>) -> R {
    Err(Ctl::Fail(ErrorKind::Capability, "foreign calls need a unix host".into()))
}

#[cfg(not(unix))]
pub fn call_foreign(_name: &str, _lib: Option<&str>, _ret: Option<&str>, _args: Vec<Value>) -> R {
    Err(RtError::new(ErrorKind::Io, "foreign functions need a Unix system".into()))
}
