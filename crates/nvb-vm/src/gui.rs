//! NVB.GUI: the widget tree, its properties and events. The model is independent of any
//! renderer; a GUI-enabled build registers a backend that draws it and calls `fire_event`.
use crate::graphics::{argb, Bitmap, BitmapRef};
use crate::value::*;
use crate::vm::Vm;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

pub const WIDGET_KINDS: &[&str] = &[
    "Window", "Button", "Label", "TextBox", "TextArea", "CheckBox", "RadioButton", "ComboBox", "ListView", "ProgressBar", "Slider", "Panel", "Canvas", "Menu",
];

#[derive(Debug)]
pub struct Widget {
    pub kind: String,
    pub name: String,
    pub text: String,
    pub checked: bool,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub width: i64,
    pub height: i64,
    pub enabled: bool,
    pub visible: bool,
    pub items: Vec<String>,
    pub selected: i64,
    pub children: Vec<WidgetRef>,
    pub menus: Vec<WidgetRef>,
    /// (text, handler) entries of a Menu
    pub actions: Vec<(String, Value)>,
    pub handlers: HashMap<String, Value>,
    pub bitmap: Option<BitmapRef>,
    pub horizontal: bool,
    pub tick_ms: i64,
    pub closed: bool,
}

pub type WidgetRef = Rc<RefCell<Widget>>;

type Backend = fn(&mut Vm, WidgetRef) -> Result<(), String>;
static BACKEND: OnceLock<Backend> = OnceLock::new();

/// Register the function that shows a window (called once by a GUI-enabled build).
pub fn set_backend(f: Backend) {
    let _ = BACKEND.set(f);
}

pub fn backend() -> Option<Backend> {
    BACKEND.get().copied()
}

thread_local! {
    static MESSAGES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

pub fn push_message(title: String, text: String) {
    MESSAGES.with(|m| m.borrow_mut().push((title, text)));
}

/// Messages shown with `MessageBox.Show` since the last call (title, text).
pub fn take_messages() -> Vec<(String, String)> {
    MESSAGES.with(|m| std::mem::take(&mut *m.borrow_mut()))
}

pub fn wrap(w: WidgetRef) -> Value {
    Value::Native(Rc::new(RefCell::new(NativeObj::Widget(w))))
}

pub fn widget_of(v: &Value) -> Result<WidgetRef, RtErr> {
    if let Value::Native(n) = v {
        if let NativeObj::Widget(w) = &*n.borrow() {
            return Ok(w.clone());
        }
    }
    rt("InvalidCastException", "a GUI widget was expected")
}

pub fn new_widget(kind: &str, args: &[Value]) -> Result<Value, RtErr> {
    let canon = WIDGET_KINDS.iter().find(|k| k.eq_ignore_ascii_case(kind)).ok_or(RtErr { kind: "InvalidOperationException", message: format!("unknown widget '{}'", kind) })?;
    let mut w = Widget {
        kind: canon.to_string(),
        name: String::new(),
        text: String::new(),
        checked: false,
        value: 0.0,
        min: 0.0,
        max: 100.0,
        width: 0,
        height: 0,
        enabled: true,
        visible: true,
        items: vec![],
        selected: -1,
        children: vec![],
        menus: vec![],
        actions: vec![],
        handlers: HashMap::new(),
        bitmap: None,
        horizontal: false,
        tick_ms: 0,
        closed: false,
    };
    match *canon {
        "Window" => {
            w.text = args.first().map(|a| a.display()).unwrap_or_default();
            w.width = 640;
            w.height = 400;
        }
        "Slider" => {
            w.min = args.first().and_then(|a| a.as_f64()).unwrap_or(0.0);
            w.max = args.get(1).and_then(|a| a.as_f64()).unwrap_or(100.0);
            w.value = w.min;
        }
        "ProgressBar" => {
            w.max = 1.0;
        }
        "Canvas" => {
            w.width = args.first().and_then(|a| a.as_i64()).unwrap_or(200);
            w.height = args.get(1).and_then(|a| a.as_i64()).unwrap_or(150);
            w.bitmap = Some(Rc::new(RefCell::new(Bitmap::new(w.width.clamp(1, 8192) as usize, w.height.clamp(1, 8192) as usize, argb(255, 255, 255, 255)))));
        }
        "Panel" | "ComboBox" | "ListView" => {}
        _ => w.text = args.first().map(|a| a.display()).unwrap_or_default(),
    }
    Ok(wrap(Rc::new(RefCell::new(w))))
}

pub fn get_prop(w: &Widget, name: &str) -> Result<Value, RtErr> {
    Ok(match name {
        "text" | "title" => Value::str(&w.text),
        "name" => Value::str(&w.name),
        "checked" => Value::Bool(w.checked),
        "value" => Value::Double(w.value),
        "min" => Value::Double(w.min),
        "max" => Value::Double(w.max),
        "width" => Value::Int(w.width as i32),
        "height" => Value::Int(w.height as i32),
        "enabled" => Value::Bool(w.enabled),
        "visible" => Value::Bool(w.visible),
        "selected" => Value::Int(w.selected as i32),
        "horizontal" => Value::Bool(w.horizontal),
        "itemcount" => Value::Int(w.items.len() as i32),
        "tickinterval" => Value::Int(w.tick_ms as i32),
        "onclick" | "onchanged" | "ontick" => w.handlers.get(name).cloned().unwrap_or(Value::Nothing),
        _ => return rt("InvalidOperationException", format!("{} has no property '{}'", w.kind, name)),
    })
}

pub fn set_prop(w: &mut Widget, name: &str, v: Value) -> Result<(), RtErr> {
    match name {
        "text" | "title" => w.text = v.display(),
        "name" => w.name = v.display(),
        "checked" => w.checked = matches!(v, Value::Bool(true)),
        "value" => w.value = v.as_f64().unwrap_or(0.0).clamp(w.min.min(w.max), w.max.max(w.min)),
        "min" => w.min = v.as_f64().unwrap_or(0.0),
        "max" => w.max = v.as_f64().unwrap_or(0.0),
        "width" => w.width = v.as_i64().unwrap_or(0),
        "height" => w.height = v.as_i64().unwrap_or(0),
        "enabled" => w.enabled = matches!(v, Value::Bool(true)),
        "visible" => w.visible = matches!(v, Value::Bool(true)),
        "selected" => w.selected = v.as_i64().unwrap_or(-1),
        "horizontal" => w.horizontal = matches!(v, Value::Bool(true)),
        "tickinterval" => w.tick_ms = v.as_i64().unwrap_or(0).max(0),
        "onclick" | "onchanged" | "ontick" => {
            w.handlers.insert(name.to_string(), v);
        }
        _ => return rt("InvalidOperationException", format!("{} has no settable property '{}'", w.kind, name)),
    }
    Ok(())
}

fn find(w: &WidgetRef, name: &str) -> Option<WidgetRef> {
    if w.borrow().name.eq_ignore_ascii_case(name) {
        return Some(w.clone());
    }
    let kids: Vec<WidgetRef> = w.borrow().children.clone();
    kids.iter().find_map(|k| find(k, name))
}

pub fn dump(w: &Widget, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let mut line = format!("{}{}", pad, w.kind);
    if !w.name.is_empty() {
        line.push_str(&format!(" #{}", w.name));
    }
    if !w.text.is_empty() {
        line.push_str(&format!(" '{}'", w.text));
    }
    match w.kind.as_str() {
        "CheckBox" | "RadioButton" => line.push_str(if w.checked { " [x]" } else { " [ ]" }),
        "Slider" | "ProgressBar" => line.push_str(&format!(" = {}", crate::value::fmt_double(w.value))),
        "ComboBox" | "ListView" => line.push_str(&format!(" items={} selected={}", w.items.len(), w.selected)),
        _ => {}
    }
    if !w.enabled {
        line.push_str(" (disabled)");
    }
    out.push_str(&line);
    out.push('\n');
    for m in &w.menus {
        dump(&m.borrow(), depth + 1, out);
    }
    for c in &w.children {
        dump(&c.borrow(), depth + 1, out);
    }
}

/// Methods that do not run user code.
pub fn call_method(wr: &WidgetRef, name: &str, a: &[Value]) -> Result<Option<Value>, RtErr> {
    Ok(Some(match name {
        "add" => {
            let child = widget_of(&a[0])?;
            if Rc::ptr_eq(wr, &child) {
                return rt("InvalidOperationException", "a widget cannot contain itself");
            }
            let kind = wr.borrow().kind.clone();
            if kind != "Window" && kind != "Panel" {
                return rt("InvalidOperationException", format!("a {} cannot contain other widgets", kind));
            }
            wr.borrow_mut().children.push(child);
            Value::Nothing
        }
        "addmenu" => {
            let m = widget_of(&a[0])?;
            wr.borrow_mut().menus.push(m);
            Value::Nothing
        }
        "addaction" => {
            wr.borrow_mut().actions.push((a[0].display(), a[1].clone()));
            Value::Nothing
        }
        "find" => match find(wr, &a[0].display()) {
            Some(w) => wrap(w),
            None => Value::Nothing,
        },
        "additem" => {
            wr.borrow_mut().items.push(a[0].display());
            Value::Nothing
        }
        "clearitems" => {
            let mut w = wr.borrow_mut();
            w.items.clear();
            w.selected = -1;
            Value::Nothing
        }
        "setbitmap" => {
            if let Value::Native(n) = &a[0] {
                if let NativeObj::Bitmap(b) = &*n.borrow() {
                    wr.borrow_mut().bitmap = Some(b.clone());
                    return Ok(Some(Value::Nothing));
                }
            }
            return rt("InvalidCastException", "an image was expected");
        }
        "close" => {
            wr.borrow_mut().closed = true;
            Value::Nothing
        }
        "refresh" => Value::Nothing,
        "dump" => {
            let mut s = String::new();
            dump(&wr.borrow(), 0, &mut s);
            Value::str(s.trim_end())
        }
        _ => return Ok(None),
    }))
}

/// Run the handler registered for `event` (no-op when there is none).
pub fn fire_event(vm: &mut Vm, w: &WidgetRef, event: &str, args: Vec<Value>) -> Result<(), RtErr> {
    let h = w.borrow().handlers.get(event).cloned();
    match h {
        Some(h) if !matches!(h, Value::Nothing) => vm.call_value_sync(&h, args).map(|_| ()),
        _ => Ok(()),
    }
}

/// User-level actions, also used by the renderer: `click`, `select`, `type`, `move`.
pub fn interact(vm: &mut Vm, w: &WidgetRef, name: &str, a: &[Value]) -> Result<Option<Value>, RtErr> {
    if !matches!(name, "click" | "select" | "type" | "move") {
        return Ok(None);
    }
    {
        let b = w.borrow();
        if !b.enabled || !b.visible {
            return rt("InvalidOperationException", format!("the {} is disabled or hidden", b.kind));
        }
    }
    let kind = w.borrow().kind.clone();
    match (name, kind.as_str()) {
        ("click", "CheckBox") => {
            {
                let mut b = w.borrow_mut();
                b.checked = !b.checked;
            }
            fire_event(vm, w, "onchanged", vec![])?;
        }
        ("click", "RadioButton") => {
            w.borrow_mut().checked = true;
            fire_event(vm, w, "onchanged", vec![])?;
        }
        ("click", "Button") | ("click", "Panel") | ("click", "Label") | ("click", "Canvas") => fire_event(vm, w, "onclick", vec![])?,
        ("select", "ComboBox") | ("select", "ListView") => {
            let i = a[0].as_i64().unwrap_or(-1);
            if i < 0 || i as usize >= w.borrow().items.len() {
                return rt("IndexOutOfRangeException", format!("item {} does not exist", i));
            }
            w.borrow_mut().selected = i;
            fire_event(vm, w, "onchanged", vec![])?;
        }
        ("move", "Slider") | ("move", "ProgressBar") => {
            {
                let mut b = w.borrow_mut();
                let v = a[0].as_f64().unwrap_or(0.0);
                b.value = v.clamp(b.min.min(b.max), b.max.max(b.min));
            }
            fire_event(vm, w, "onchanged", vec![])?;
        }
        ("type", "TextBox") | ("type", "TextArea") => {
            w.borrow_mut().text = a[0].display();
            fire_event(vm, w, "onchanged", vec![])?;
        }
        _ => return rt("InvalidOperationException", format!("'{}' is not available on a {}", name, kind)),
    }
    Ok(Some(Value::Nothing))
}
