//! Tasks, threads, mutexes and atomic integers.
//!
//! The VM runs on a single thread: an Async function runs to completion when it is called, and
//! `Thread.Start()` runs the thread's action to completion before it returns. The APIs, results and
//! exceptions behave like their concurrent counterparts for programs that synchronize correctly.
use crate::value::*;
use crate::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug)]
pub struct TaskData {
    pub result: Option<Value>,
    pub error: Option<RtErr>,
    /// set once the program has looked at the outcome (Await, Result, Wait, IsFaulted)
    pub observed: std::cell::Cell<bool>,
}

#[derive(Debug)]
pub struct ThreadData {
    pub action: Value,
    pub error: Option<RtErr>,
    pub started: bool,
}

pub fn native(n: NativeObj) -> Value {
    Value::Native(Rc::new(RefCell::new(n)))
}

pub fn completed(r: Result<Value, RtErr>) -> Value {
    match r {
        Ok(v) => native(NativeObj::Task(TaskData { result: Some(v), error: None, observed: Default::default() })),
        Err(e) => native(NativeObj::Task(TaskData { result: None, error: Some(e), observed: Default::default() })),
    }
}

/// The value of a finished task, or its exception.
pub fn await_task(t: &Value) -> Result<Value, RtErr> {
    match t {
        Value::Native(n) => match &*n.borrow() {
            NativeObj::Task(d) => {
                d.observed.set(true);
                match &d.error {
                    Some(e) => Err(e.clone()),
                    None => Ok(d.result.clone().unwrap_or(Value::Nothing)),
                }
            }
            _ => rt("InvalidCastException", "Await needs a Task"),
        },
        Value::Nothing => rt("NullReferenceException", "the Task is Nothing"),
        _ => rt("InvalidCastException", "Await needs a Task"),
    }
}

pub fn construct(kind: &str, a: &[Value]) -> Result<Value, RtErr> {
    Ok(match kind {
        "Thread" => native(NativeObj::Thread(ThreadData { action: a[0].clone(), error: None, started: false })),
        "Mutex" => native(NativeObj::Mutex(false)),
        "AtomicInteger" => native(NativeObj::Atomic(a.first().and_then(|v| v.as_i64()).unwrap_or(0))),
        _ => return rt("InvalidOperationException", format!("cannot create '{}'", kind)),
    })
}

pub fn thread_method(vm: &mut Vm, t: &Rc<RefCell<NativeObj>>, name: &str) -> Result<Value, RtErr> {
    match name {
        "start" => {
            let action = {
                let mut b = t.borrow_mut();
                let NativeObj::Thread(d) = &mut *b else { unreachable!() };
                if d.started {
                    return rt("InvalidOperationException", "the thread was already started");
                }
                d.started = true;
                d.action.clone()
            };
            let r = vm.call_value_sync(&action, vec![]);
            if let NativeObj::Thread(d) = &mut *t.borrow_mut() {
                d.error = r.err();
            }
            Ok(Value::Nothing)
        }
        "join" => {
            let mut b = t.borrow_mut();
            let NativeObj::Thread(d) = &mut *b else { unreachable!() };
            if !d.started {
                return rt("InvalidOperationException", "the thread was not started");
            }
            match d.error.take() {
                Some(e) => Err(e),
                None => Ok(Value::Nothing),
            }
        }
        _ => rt("InvalidOperationException", format!("Thread has no method '{}'", name)),
    }
}

pub fn mutex_method(m: &mut bool, name: &str) -> Result<Value, RtErr> {
    match name {
        "lock" => {
            if *m {
                return rt("InvalidOperationException", "the mutex is already locked (threads run cooperatively, so this would deadlock)");
            }
            *m = true;
            Ok(Value::Nothing)
        }
        "trylock" => {
            let got = !*m;
            *m = true;
            Ok(Value::Bool(got))
        }
        "unlock" => {
            if !*m {
                return rt("InvalidOperationException", "the mutex is not locked");
            }
            *m = false;
            Ok(Value::Nothing)
        }
        _ => rt("InvalidOperationException", format!("Mutex has no method '{}'", name)),
    }
}

pub fn atomic_method(v: &mut i64, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let n = |i: usize| a.get(i).and_then(|x| x.as_i64()).unwrap_or(0);
    let wrap = |x: i64| i32::try_from(x).map(Value::Int).unwrap_or(Value::Long(x));
    Ok(match name {
        "get" => wrap(*v),
        "set" => {
            *v = n(0);
            Value::Nothing
        }
        "add" => {
            *v = v.wrapping_add(n(0));
            wrap(*v)
        }
        "increment" => {
            *v = v.wrapping_add(1);
            wrap(*v)
        }
        "decrement" => {
            *v = v.wrapping_sub(1);
            wrap(*v)
        }
        "compareexchange" => {
            let old = *v;
            if old == n(0) {
                *v = n(1);
            }
            wrap(old)
        }
        _ => return rt("InvalidOperationException", format!("AtomicInteger has no method '{}'", name)),
    }
    )
}
