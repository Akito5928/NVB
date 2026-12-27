# GUI, Graphics, Async and Threading (version 1.0.0)

## Read this first: execution is cooperative
The VM runs on **one thread**. Nothing in this document runs in parallel.

* Calling an `Async` function runs its whole body immediately and returns an already completed `Task`.
* `Await` only takes the result (or rethrows the exception) of that Task. It never suspends.
* `Task.Delay(ms)` and `Thread.Sleep(ms)` block the program.
* `Task.Run(f)` calls `f` immediately.
* `Thread.Start()` runs the action to completion before it returns. `IsAlive` is never observed as true
  from the code that started the thread.
* The `...Async` I/O methods are blocking calls wrapped in a completed Task.
* A long running event handler freezes the window.

Code that waits for another thread or task to do something will never see it happen.

## Async / Await
* `Async Function` must return `Task` or `Task(Of T)` (NVB2086). `Async Sub` is allowed.
* `Await` needs a Task (NVB2087). It is allowed only in `Async` Subs/Functions and in top-level code (NVB2092).
* Async methods inside classes are not implemented (NVB2090).
* An exception in an Async **Function** is stored in the Task and thrown by `Await`. If nobody looks at
  it (`Await`, `Result`, `Wait`, `IsFaulted`), a warning is written to stderr when the program ends, and
  `nvb test` fails that file.
* An exception in an Async **Sub** is thrown at the call.
* Task sources: `Task.Delay`, `Task.Run`, `Http.GetAsync`, `Http.GetStringAsync` (`Imports NVB.Net`),
  `File.ReadAllTextAsync`, `File.WriteAllTextAsync` (`Imports NVB.IO`).

## Threading (`Imports NVB.Threading`)
* `New Thread(Sub() ...)`: `Start()`, `Join()` (rethrows the thread's exception), `IsAlive`.
* `New Mutex()`: `Lock()`, `Unlock()`, `TryLock()`, `IsLocked`. Locking a locked mutex throws, because
  waiting would deadlock.
* `New AtomicInteger(n)`: `Value`, `Get`, `Set`, `Add`, `Increment`, `Decrement`,
  `CompareExchange(expected, newValue)` (returns the old value).

## Graphics (`Imports NVB.Graphics`)
`New Bitmap(width, height)`, `Bitmap.Load(path)`; `Width`, `Height`, `SetPixel`, `GetPixel`, `Clear`,
`DrawLine(x1, y1, x2, y2, color)`, `DrawRect/FillRect/DrawEllipse/FillEllipse(x, y, w, h, color)`,
`DrawText(text, x, y, color[, scale])`, `DrawImage(bitmap, x, y)`, `Invert`, `Grayscale`,
`Resize(w, h)`, `Crop(x, y, w, h)`, `Clone`, `Save(path)`.
Colors are ARGB integers: `Color.Rgb`, `Color.Argb`, and named colors such as `Color.Red`.
Files: PNG (8-bit, non-interlaced grayscale/RGB/RGBA) and uncompressed 24/32-bit BMP.
JPEG, GIF and system fonts are not supported.

## GUI (`Imports NVB.GUI`)
Widgets: `Window`, `Button`, `Label`, `TextBox`, `TextArea`, `CheckBox`, `RadioButton`, `ComboBox`,
`ListView`, `ProgressBar`, `Slider`, `Panel`, `Canvas`, `Menu`.

* Layout: children are stacked vertically; a `Panel` with `Horizontal = True` lays them out in a row.
* Containers: only `Window` and `Panel` accept `Add`.
* Events: `OnClick`, `OnChanged`, `OnTick` (window, with `TickInterval` in milliseconds).
* Without a window you can drive the model from code: `Click`, `Type`, `Select`, `Move`, `Find`, `Dump`.
  See `examples/gui_headless.nvb`.

### Opening a window
The regular `nvb` binary has no window system. There `Application.Run` throws
`InvalidOperationException`, and so does `MessageBox.Show`.
Use the GUI-enabled binary built by the `gui-build` CI job (artifacts `nvb-gui-<os>`), or:

```text
cd gui/nvb-gui
cargo build --release
```

`MessageBox.Show` does not block. Its message is displayed inside an NVB window: the current one, the next
one opened by `Application.Run`, or, if the program ends without opening one, a window created for it.

Verification: a window with a button and a text box has been checked by hand on Windows. The full
checklist is `gui/check.nvb`. The Linux and macOS builds are compiled by CI but their windows have **not**
been checked.

Not implemented: GUI designer, absolute positioning, file dialogs, keyboard/mouse events, custom fonts
(non-Latin text in the window may not render with the default fonts).
