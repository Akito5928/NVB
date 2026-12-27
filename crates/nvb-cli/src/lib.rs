//! `nvb` command line interface.
use nvb_compiler::{compile, disassemble, Bytecode};
use nvb_syntax::{Diagnostic, Program};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
Next VisualBasic (NVB) - Free VB. Beyond Office.

USAGE:
    nvb <command> [arguments]

COMMANDS:
    new <name>        Create a new project in ./<name>
    init              Initialize a project in the current directory
    run [file.nvb]   Run a program (default: the entry from nvb.toml)
    build             Compile the project and write target/<name>.nvbs
    test              Run every tests/*.nvb file
    check [file]      Parse and type-check without running
    fmt [--check] [file]
                      Format source files
    clean             Remove the target/ directory
    version           Show the version
    help              Show this help

NOT IMPLEMENTED YET:
    add, remove, update, package   (package manager)
";

/// Run the command line with the given arguments (without the program name); returns the exit code.
pub fn run(args: Vec<String>) -> u8 {
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    let code = match cmd {
        "help" | "--help" | "-h" => {
            print!("{}", HELP);
            0
        }
        "version" | "--version" | "-V" => {
            println!("nvb {}", VERSION);
            0
        }
        "new" => cmd_new(rest),
        "init" => cmd_init(),
        "run" => cmd_run(rest),
        "build" => cmd_build(),
        "test" => cmd_test(),
        "check" => cmd_check(rest),
        "fmt" => cmd_fmt(rest),
        "clean" => cmd_clean(),
        "add" | "remove" | "update" | "package" => {
            eprintln!("error: 'nvb {}' is not implemented yet in this build (package manager is planned)", cmd);
            2
        }
        other => {
            eprintln!("error: unknown command '{}'\n\n{}", other, HELP);
            2
        }
    };
    code
}

// ------------------------------------------------------------------ pipeline

struct Compiled {
    bc: Bytecode,
}

/// Parse + check + compile one file. Diagnostics are printed to stderr.
fn compile_file(path: &Path) -> Result<Compiled, ()> {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read '{}': {}", path.display(), e);
            return Err(());
        }
    };
    let name = path.display().to_string();
    let print = |ds: &[Diagnostic]| {
        for d in ds {
            eprint!("{}", d.render(&name, &src));
            eprintln!();
        }
    };
    let mut prog: Program = match nvb_syntax::parse_source(&src) {
        Ok(p) => p,
        Err(ds) => {
            print(&ds);
            let n = ds.iter().filter(|d| d.is_error()).count();
            eprintln!("aborting: {} syntax error(s)", n);
            return Err(());
        }
    };
    let ds = nvb_semantic::check(&mut prog);
    print(&ds);
    let errors = ds.iter().filter(|d| d.is_error()).count();
    if errors > 0 {
        eprintln!("aborting: {} error(s)", errors);
        return Err(());
    }
    Ok(Compiled { bc: compile(&prog) })
}

/// Run bytecode; returns the exit code. Uncaught exceptions are reported on stderr.
fn execute(bc: Bytecode, file: &str) -> u8 {
    let out: Box<dyn std::io::Write> = Box::new(std::io::BufWriter::new(std::io::stdout()));
    let mut vm = nvb_vm::Vm::new(bc, out);
    let result = vm.run();
    let shown = show_pending_messages(&mut vm);
    report_unobserved(&vm);
    match result {
        Ok(()) => shown,
        Err(u) => {
            eprintln!("Unhandled exception: {}: {}", u.kind, u.message);
            for (func, line) in u.trace.iter() {
                eprintln!("   at {} ({}:{})", func, file, line);
            }
            1
        }
    }
}

fn report_unobserved(vm: &nvb_vm::Vm) -> bool {
    let errors = vm.unobserved_task_errors();
    for (kind, message) in &errors {
        eprintln!("warning: exception in a Task that was never awaited: {}: {}", kind, message);
    }
    !errors.is_empty()
}

/// `MessageBox.Show` queues its message for the open window. If the program ended without
/// opening one, show a window for the queued messages so that they are not lost.
fn show_pending_messages(vm: &mut nvb_vm::Vm) -> u8 {
    let Some(show) = nvb_vm::gui::backend() else { return 0 };
    let messages = nvb_vm::gui::take_messages();
    if messages.is_empty() {
        return 0;
    }
    for (title, text) in messages {
        nvb_vm::gui::push_message(title, text);
    }
    let window = nvb_vm::gui::new_widget("Window", &[nvb_vm::Value::str("NVB")]).and_then(|w| nvb_vm::gui::widget_of(&w));
    let shown = match window {
        Ok(w) => show(vm, w),
        Err(e) => Err(e.message),
    };
    match shown {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: cannot show the message box: {}", e);
            1
        }
    }
}

// ------------------------------------------------------------------ project files

struct Manifest {
    name: String,
    entry: String,
}

/// Minimal TOML subset reader: `[section]` headers and `key = "value"` pairs.
fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let p = dir.join("nvb.toml");
    let text = std::fs::read_to_string(&p).map_err(|_| format!("no nvb.toml found in '{}' (run 'nvb new <name>' or pass a file: 'nvb run main.nvb')", dir.display()))?;
    let mut section = String::new();
    let mut name = String::from("app");
    let mut entry = String::from("src/Main.nvb");
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('#') || l.is_empty() {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_string();
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            let (k, v) = (k.trim(), v.trim().trim_matches('"'));
            match (section.as_str(), k) {
                ("package", "name") => name = v.to_string(),
                ("build", "entry") => entry = v.to_string(),
                _ => {}
            }
        }
    }
    Ok(Manifest { name, entry })
}

fn manifest_template(name: &str) -> String {
    format!(
        "[package]\nname = \"{}\"\nversion = \"1.0.0\"\nauthors = []\ndescription = \"{} application\"\n\n[dependencies]\n\n[build]\nentry = \"src/Main.nvb\"\n",
        name, name
    )
}

const MAIN_TEMPLATE: &str = "Module Main\n    Sub Main()\n        Print \"Hello, Next VisualBasic!\"\n    End Sub\nEnd Module\n";
const TEST_TEMPLATE: &str = "Imports NVB.Testing\n\nSub TestAddition()\n    Assert.Equal(4, 2 + 2)\nEnd Sub\n\nTestAddition()\nPrint \"MainTest passed\"\n";

fn scaffold(dir: &Path, name: &str) -> Result<(), String> {
    let mk = |p: PathBuf| std::fs::create_dir_all(&p).map_err(|e| format!("cannot create '{}': {}", p.display(), e));
    mk(dir.join("src"))?;
    mk(dir.join("tests"))?;
    mk(dir.join("assets"))?;
    let wr = |p: PathBuf, c: &str| -> Result<(), String> {
        if p.exists() {
            return Ok(());
        }
        std::fs::write(&p, c).map_err(|e| format!("cannot write '{}': {}", p.display(), e))
    };
    wr(dir.join("nvb.toml"), &manifest_template(name))?;
    wr(dir.join("src/Main.nvb"), MAIN_TEMPLATE)?;
    wr(dir.join("tests/MainTest.nvb"), TEST_TEMPLATE)?;
    wr(dir.join(".gitignore"), "target/\n")?;
    Ok(())
}

fn cmd_new(args: &[String]) -> u8 {
    let Some(name) = args.first() else {
        eprintln!("error: usage: nvb new <name>");
        return 2;
    };
    let dir = PathBuf::from(name);
    if dir.join("nvb.toml").exists() {
        eprintln!("error: '{}' already contains a project", name);
        return 1;
    }
    match scaffold(&dir, name) {
        Ok(()) => {
            println!("Created project '{}'. Next: cd {} && nvb run", name, name);
            0
        }
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}

fn cmd_init() -> u8 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let name = cwd.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    match scaffold(&cwd, &name) {
        Ok(()) => {
            println!("Initialized project '{}'", name);
            0
        }
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}

fn entry_path(args: &[String]) -> Result<(PathBuf, String), String> {
    if let Some(f) = args.iter().find(|a| !a.starts_with('-')) {
        let p = PathBuf::from(f);
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
        return Ok((p, name));
    }
    let m = read_manifest(Path::new("."))?;
    Ok((PathBuf::from(&m.entry), m.name))
}

fn cmd_run(args: &[String]) -> u8 {
    let (path, _) = match entry_path(args) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    match compile_file(&path) {
        Ok(c) => execute(c.bc, &path.display().to_string()),
        Err(()) => 1,
    }
}

fn cmd_check(args: &[String]) -> u8 {
    let (path, _) = match entry_path(args) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    match compile_file(&path) {
        Ok(_) => {
            println!("OK: {} has no errors", path.display());
            0
        }
        Err(()) => 1,
    }
}

fn cmd_build() -> u8 {
    let (path, name) = match entry_path(&[]) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    let c = match compile_file(&path) {
        Ok(c) => c,
        Err(()) => return 1,
    };
    // The VM executes bytecode in memory; a serialized bytecode/native artifact is not implemented yet.
    // `build` therefore verifies the whole compile pipeline and writes a human-readable listing.
    if let Err(e) = std::fs::create_dir_all("target") {
        eprintln!("error: cannot create target/: {}", e);
        return 1;
    }
    let out = Path::new("target").join(format!("{}.nvbs", name));
    if let Err(e) = std::fs::write(&out, disassemble(&c.bc)) {
        eprintln!("error: cannot write {}: {}", out.display(), e);
        return 1;
    }
    println!("Compiled '{}' ({} functions). Bytecode listing: {}", path.display(), c.bc.functions.len(), out.display());
    println!("note: native/standalone executables are not implemented yet; use 'nvb run'.");
    0
}

fn collect_nvb(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                if p.file_name().map_or(false, |n| n == "target" || n == ".git") {
                    continue;
                }
                collect_nvb(&p, out);
            } else if p.extension().map_or(false, |e| e == "nvb") {
                out.push(p);
            }
        }
    }
}

fn cmd_test() -> u8 {
    let mut files = Vec::new();
    collect_nvb(Path::new("tests"), &mut files);
    if files.is_empty() {
        println!("no tests found (looked for tests/**/*.nvb)");
        return 0;
    }
    let (mut passed, mut failed) = (0, 0);
    for f in &files {
        print!("test {} ... ", f.display());
        use std::io::Write;
        let _ = std::io::stdout().flush();
        match compile_file(f) {
            Ok(c) => {
                let sink: Box<dyn std::io::Write> = Box::new(std::io::sink());
                let mut vm = nvb_vm::Vm::new(c.bc, sink);
                let result = vm.run();
                let unobserved = report_unobserved(&vm);
                match result {
                    Ok(()) if unobserved => {
                        println!("FAILED");
                        failed += 1;
                    }
                    Ok(()) => {
                        println!("ok");
                        passed += 1;
                    }
                    Err(u) => {
                        println!("FAILED");
                        eprintln!("  {}: {}", u.kind, u.message);
                        for (func, line) in u.trace.iter().take(5) {
                            eprintln!("     at {} ({}:{})", func, f.display(), line);
                        }
                        failed += 1;
                    }
                }
            }
            Err(()) => {
                println!("FAILED (compile error)");
                failed += 1;
            }
        }
    }
    println!("\ntest result: {}. {} passed; {} failed", if failed == 0 { "ok" } else { "FAILED" }, passed, failed);
    if failed == 0 { 0 } else { 1 }
}

fn cmd_fmt(args: &[String]) -> u8 {
    let check = args.iter().any(|a| a == "--check");
    let mut files: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();
    if files.is_empty() {
        collect_nvb(Path::new("src"), &mut files);
        collect_nvb(Path::new("tests"), &mut files);
    }
    let mut unformatted = 0;
    for f in &files {
        let src = match std::fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: cannot read '{}': {}", f.display(), e);
                return 1;
            }
        };
        let formatted = nvb_formatter::format_source(&src);
        if formatted != src {
            if check {
                println!("would reformat {}", f.display());
                unformatted += 1;
            } else if let Err(e) = std::fs::write(f, formatted) {
                eprintln!("error: cannot write '{}': {}", f.display(), e);
                return 1;
            } else {
                println!("formatted {}", f.display());
            }
        }
    }
    if unformatted > 0 { 1 } else { 0 }
}

fn cmd_clean() -> u8 {
    match std::fs::remove_dir_all("target") {
        Ok(()) => {
            println!("removed target/");
            0
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("nothing to clean");
            0
        }
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}
