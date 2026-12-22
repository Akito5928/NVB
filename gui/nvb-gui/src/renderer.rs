//! Draws an NVB widget tree with egui and forwards user input to the NVB event handlers.
use eframe::egui;
use nvb_vm::gui::{self, WidgetRef};
use nvb_vm::{Value, Vm};
use std::rc::Rc;
use std::time::{Duration, Instant};

struct App {
    /// The VM that is executing `Application.Run`; it outlives the window (run_native blocks).
    vm: *mut Vm,
    window: WidgetRef,
    last_tick: Instant,
    messages: Vec<(String, String)>,
}

pub fn run(vm: &mut Vm, window: WidgetRef) -> Result<(), String> {
    let (title, w, h) = {
        let b = window.borrow();
        (b.text.clone(), b.width.max(120) as f32, b.height.max(80) as f32)
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([w, h]).with_title(title.clone()),
        ..Default::default()
    };
    let vm_ptr: *mut Vm = vm;
    let app = App { vm: vm_ptr, window, last_tick: Instant::now(), messages: Vec::new() };
    eframe::run_native(&title, options, Box::new(move |_cc| Box::new(app))).map_err(|e| e.to_string())
}

impl App {
    fn vm(&mut self) -> &mut Vm {
        // SAFETY: `run` is called from inside a VM instruction and does not return before the window is
        // closed, so the pointer is valid; nothing else touches the VM while the event loop runs.
        unsafe { &mut *self.vm }
    }

    fn fire(&mut self, w: &WidgetRef, event: &str) {
        if let Err(e) = gui::fire_event(self.vm(), w, event, vec![]) {
            eprintln!("event handler failed: {}: {}", e.kind, e.message);
        }
    }

    fn call(&mut self, handler: Value) {
        if let Err(e) = self.vm().call_value_sync(&handler, vec![]) {
            eprintln!("menu handler failed: {}: {}", e.kind, e.message);
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, w: &WidgetRef) {
        let (kind, visible, enabled) = {
            let b = w.borrow();
            (b.kind.clone(), b.visible, b.enabled)
        };
        if !visible {
            return;
        }
        ui.add_enabled_ui(enabled, |ui| match kind.as_str() {
            "Label" => {
                let t = w.borrow().text.clone();
                ui.label(t);
            }
            "Button" => {
                let t = w.borrow().text.clone();
                if ui.button(t).clicked() {
                    self.fire(w, "onclick");
                }
            }
            "TextBox" => {
                let mut t = w.borrow().text.clone();
                if ui.text_edit_singleline(&mut t).changed() {
                    w.borrow_mut().text = t;
                    self.fire(w, "onchanged");
                }
            }
            "TextArea" => {
                let mut t = w.borrow().text.clone();
                if ui.text_edit_multiline(&mut t).changed() {
                    w.borrow_mut().text = t;
                    self.fire(w, "onchanged");
                }
            }
            "CheckBox" => {
                let (mut c, t) = {
                    let b = w.borrow();
                    (b.checked, b.text.clone())
                };
                if ui.checkbox(&mut c, t).changed() {
                    w.borrow_mut().checked = c;
                    self.fire(w, "onchanged");
                }
            }
            "RadioButton" => {
                let (c, t) = {
                    let b = w.borrow();
                    (b.checked, b.text.clone())
                };
                if ui.radio(c, t).clicked() && !c {
                    w.borrow_mut().checked = true;
                    self.fire(w, "onchanged");
                }
            }
            "ComboBox" => {
                let (items, mut sel) = {
                    let b = w.borrow();
                    (b.items.clone(), b.selected)
                };
                let shown = items.get(sel.max(0) as usize).cloned().unwrap_or_default();
                let mut changed = false;
                egui::ComboBox::from_id_source(Rc::as_ptr(w) as usize).selected_text(shown).show_ui(ui, |ui| {
                    for (i, it) in items.iter().enumerate() {
                        if ui.selectable_value(&mut sel, i as i64, it.as_str()).clicked() {
                            changed = true;
                        }
                    }
                });
                if changed {
                    w.borrow_mut().selected = sel;
                    self.fire(w, "onchanged");
                }
            }
            "ListView" => {
                let (items, sel) = {
                    let b = w.borrow();
                    (b.items.clone(), b.selected)
                };
                let mut clicked = None;
                for (i, it) in items.iter().enumerate() {
                    if ui.selectable_label(sel == i as i64, it.as_str()).clicked() {
                        clicked = Some(i as i64);
                    }
                }
                if let Some(i) = clicked {
                    w.borrow_mut().selected = i;
                    self.fire(w, "onchanged");
                }
            }
            "ProgressBar" => {
                let (v, min, max) = {
                    let b = w.borrow();
                    (b.value, b.min, b.max)
                };
                let f = if max > min { ((v - min) / (max - min)) as f32 } else { 0.0 };
                ui.add(egui::ProgressBar::new(f.clamp(0.0, 1.0)));
            }
            "Slider" => {
                let (mut v, min, max) = {
                    let b = w.borrow();
                    (b.value, b.min, b.max)
                };
                if ui.add(egui::Slider::new(&mut v, min..=max)).changed() {
                    w.borrow_mut().value = v;
                    self.fire(w, "onchanged");
                }
            }
            "Panel" => {
                let (kids, horizontal) = {
                    let b = w.borrow();
                    (b.children.clone(), b.horizontal)
                };
                if horizontal {
                    ui.horizontal(|ui| {
                        for k in &kids {
                            self.draw(ui, k);
                        }
                    });
                } else {
                    ui.vertical(|ui| {
                        for k in &kids {
                            self.draw(ui, k);
                        }
                    });
                }
            }
            "Canvas" => {
                let bm = w.borrow().bitmap.clone();
                if let Some(bm) = bm {
                    let b = bm.borrow();
                    let mut rgba = Vec::with_capacity(b.w * b.h * 4);
                    for p in &b.px {
                        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]);
                    }
                    let img = egui::ColorImage::from_rgba_unmultiplied([b.w, b.h], &rgba);
                    let tex = ui.ctx().load_texture(format!("nvb-canvas-{}", Rc::as_ptr(w) as usize), img, egui::TextureOptions::NEAREST);
                    let size = egui::vec2(b.w as f32, b.h as f32);
                    ui.image((tex.id(), size));
                }
            }
            _ => {}
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.window.borrow().closed {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let tick = self.window.borrow().tick_ms;
        if tick > 0 {
            if self.last_tick.elapsed() >= Duration::from_millis(tick as u64) {
                self.last_tick = Instant::now();
                let w = self.window.clone();
                self.fire(&w, "ontick");
            }
            ctx.request_repaint_after(Duration::from_millis(tick as u64));
        }
        let menus: Vec<WidgetRef> = self.window.borrow().menus.clone();
        if !menus.is_empty() {
            egui::TopBottomPanel::top("nvb_menu").show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    for m in &menus {
                        let (title, actions) = {
                            let b = m.borrow();
                            (b.text.clone(), b.actions.clone())
                        };
                        ui.menu_button(title, |ui| {
                            for (text, handler) in actions {
                                if ui.button(text).clicked() {
                                    ui.close_menu();
                                    self.call(handler);
                                }
                            }
                        });
                    }
                });
            });
        }
        let kids = self.window.borrow().children.clone();
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for k in &kids {
                    self.draw(ui, k);
                }
            });
        });
        for m in gui::take_messages() {
            self.messages.push(m);
        }
        let mut done = None;
        for (i, (title, text)) in self.messages.iter().enumerate() {
            let t = if title.is_empty() { "Message".to_string() } else { title.clone() };
            egui::Window::new(t).id(egui::Id::new(("nvb_msg", i))).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(text.as_str());
                if ui.button("OK").clicked() {
                    done = Some(i);
                }
            });
        }
        if let Some(i) = done {
            self.messages.remove(i);
        }
    }
}
