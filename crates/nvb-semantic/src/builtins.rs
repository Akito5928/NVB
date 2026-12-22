//! Signatures of built-in functions, classes and members.
use nvb_syntax::Ty;

pub const KNOWN_EXCEPTIONS: &[&str] = &[
    "Exception",
    "ArithmeticException",
    "DivideByZeroException",
    "OverflowException",
    "IndexOutOfRangeException",
    "KeyNotFoundException",
    "InvalidCastException",
    "FormatException",
    "ArgumentException",
    "IOException",
    "NullReferenceException",
    "InvalidOperationException",
    "AssertionException",
    "NetworkException",
    "SqlException",
];

/// Namespaces named by the specification that have no implementation yet.
pub const UNIMPLEMENTED_NAMESPACES: &[&str] = &[];

pub const IMPLEMENTED_NAMESPACES: &[&str] =
    &["nvb", "nvb.core", "nvb.io", "nvb.collections", "nvb.system", "nvb.testing", "nvb.json", "nvb.net", "nvb.data", "nvb.web", "nvb.security", "nvb.gui", "nvb.graphics", "nvb.threading"];

/// (full name, params, return). Params: comma separated, `=` suffix marks optional,
/// `|` separates alternatives, `Num` is any numeric type. Return `=Num` is the promoted numeric type.
pub const BUILTINS: &[(&str, &str, &str)] = &[
    // global functions
    ("Len", "String", "Integer"),
    ("Left", "String,Integer", "String"),
    ("Right", "String,Integer", "String"),
    ("Mid", "String,Integer,Integer=", "String"),
    ("UCase", "String", "String"),
    ("LCase", "String", "String"),
    ("Trim", "String", "String"),
    ("Chr", "Integer", "String"),
    ("Asc", "String", "Integer"),
    ("CInt", "Object", "Integer"),
    ("CLng", "Object", "Long"),
    ("CDbl", "Object", "Double"),
    ("CSng", "Object", "Single"),
    ("CStr", "Object", "String"),
    ("CBool", "Object", "Boolean"),
    ("CByte", "Object", "Byte"),
    ("CShort", "Object", "Short"),
    ("IsNumeric", "String", "Boolean"),
    ("Input", "String=", "String"),
    // Math
    ("Math.Abs", "Num", "=Num"),
    ("Math.Max", "Num,Num", "=Num"),
    ("Math.Min", "Num,Num", "=Num"),
    ("Math.Sign", "Num", "Integer"),
    ("Math.Sqrt", "Double", "Double"),
    ("Math.Pow", "Double,Double", "Double"),
    ("Math.Floor", "Double", "Double"),
    ("Math.Ceiling", "Double", "Double"),
    ("Math.Round", "Double,Integer=", "Double"),
    ("Math.Truncate", "Double", "Double"),
    ("Math.Sin", "Double", "Double"),
    ("Math.Cos", "Double", "Double"),
    ("Math.Tan", "Double", "Double"),
    ("Math.Atan", "Double", "Double"),
    ("Math.Atan2", "Double,Double", "Double"),
    ("Math.Log", "Double", "Double"),
    ("Math.Log10", "Double", "Double"),
    ("Math.Exp", "Double", "Double"),
    // String
    ("String.IsNullOrEmpty", "String?", "Boolean"),
    ("String.Join", "String,Array<String>|List<String>", "String"),
    // Parse
    ("Integer.Parse", "String", "Integer"),
    ("Long.Parse", "String", "Long"),
    ("Double.Parse", "String", "Double"),
    ("Boolean.Parse", "String", "Boolean"),
    // NVB.IO
    ("File.ReadAllText", "String", "String"),
    ("File.WriteAllText", "String,String", "Unit"),
    ("File.AppendAllText", "String,String", "Unit"),
    ("File.Exists", "String", "Boolean"),
    ("File.Delete", "String", "Unit"),
    ("File.ReadAllLines", "String", "Array<String>"),
    ("File.WriteAllLines", "String,Array<String>|List<String>", "Unit"),
    ("Directory.Exists", "String", "Boolean"),
    ("Directory.CreateDirectory", "String", "Unit"),
    ("Directory.GetFiles", "String", "Array<String>"),
    ("Path.Combine", "String,String", "String"),
    ("Path.GetFileName", "String", "String"),
    ("Path.GetExtension", "String", "String"),
    ("Path.GetDirectoryName", "String", "String"),
    ("Path.GetTempPath", "", "String"),
    // NVB.System
    ("Environment.GetVariable", "String", "String?"),
    // Console
    ("Console.ReadLine", "", "String?"),
    ("Console.Write", "Object", "Unit"),
    ("Console.WriteLine", "Object=", "Unit"),
    // DateTime / TimeSpan
    ("DateTime.Create", "Integer,Integer,Integer,Integer=,Integer=,Integer=", "DateTime"),
    ("DateTime.Parse", "String", "DateTime"),
    ("DateTime.FromUnixSeconds", "Long", "DateTime"),
    ("DateTime.IsLeapYear", "Integer", "Boolean"),
    ("DateTime.DaysInMonth", "Integer,Integer", "Integer"),
    ("TimeSpan.FromDays", "Double", "TimeSpan"),
    ("TimeSpan.FromHours", "Double", "TimeSpan"),
    ("TimeSpan.FromMinutes", "Double", "TimeSpan"),
    ("TimeSpan.FromSeconds", "Double", "TimeSpan"),
    ("TimeSpan.FromMilliseconds", "Double", "TimeSpan"),
    // NVB.JSON
    ("Json.Parse", "String", "JsonValue"),
    ("Json.ParseFile", "String", "JsonValue"),
    ("Json.NewObject", "", "JsonValue"),
    ("Json.NewArray", "", "JsonValue"),
    ("Json.Null", "", "JsonValue"),
    ("Json.FromString", "String", "JsonValue"),
    ("Json.FromInteger", "Long", "JsonValue"),
    ("Json.FromDouble", "Double", "JsonValue"),
    ("Json.FromBoolean", "Boolean", "JsonValue"),
    ("Json.Serialize", "Object", "String"),
    ("Json.SerializePretty", "Object", "String"),
    ("Json.Deserialize", "String", "Object"),
    ("Json.WriteFile", "String,Object", "Unit"),
    // NVB.Net
    ("Http.Get", "String", "HttpResponse"),
    ("Http.GetString", "String", "String"),
    ("Http.Post", "String,String,String=", "HttpResponse"),
    ("Http.Put", "String,String,String=", "HttpResponse"),
    ("Http.Delete", "String", "HttpResponse"),
    ("Dns.Resolve", "String", "String"),
    ("Tcp.Connect", "String,Integer", "TcpClient"),
    ("Tcp.Listen", "Integer", "TcpServer"),
    ("Udp.Bind", "Integer", "UdpSocket"),
    // NVB.Data
    ("Db.Open", "String", "Database"),
    // NVB.Web
    ("WebServer.Create", "Integer", "WebServer"),
    ("Web.Json", "Object", "HttpResponse"),
    ("Web.Text", "String,Integer=", "HttpResponse"),
    ("Web.Html", "String", "HttpResponse"),
    ("Web.Redirect", "String", "HttpResponse"),
    ("Web.Status", "Integer,String", "HttpResponse"),
    // NVB.Graphics / GUI / Threading / async
    ("Color.Rgb", "Integer,Integer,Integer", "Integer"),
    ("Color.Argb", "Integer,Integer,Integer,Integer", "Integer"),
    ("Bitmap.Create", "Integer,Integer", "Bitmap"),
    ("Bitmap.Load", "String", "Bitmap"),
    ("Application.Run", "Window", "Unit"),
    ("MessageBox.Show", "String,String=", "Unit"),
    ("Thread.Sleep", "Integer", "Unit"),
    ("Task.Delay", "Integer", "Task"),
    ("Task.Run", "Func<Object>", "Task<Object>"),
    ("Http.GetStringAsync", "String", "Task<String>"),
    ("Http.GetAsync", "String", "Task<HttpResponse>"),
    ("File.ReadAllTextAsync", "String", "Task<String>"),
    ("File.WriteAllTextAsync", "String,String", "Task"),
    // NVB.Security
    ("Hash.Sha256", "String", "String"),
    ("Hash.Sha1", "String", "String"),
    ("Hash.HmacSha256", "String,String", "String"),
    ("Crypto.RandomInt", "Integer,Integer", "Integer"),
    ("Crypto.RandomHex", "Integer", "String"),
    ("Crypto.NewGuid", "", "String"),
    ("Crypto.Base64Encode", "String", "String"),
    ("Crypto.Base64Decode", "String", "String"),
    ("Crypto.ConstantTimeEquals", "String,String", "Boolean"),
    // NVB.Testing
    ("Assert.True", "Boolean,String=", "Unit"),
    ("Assert.False", "Boolean,String=", "Unit"),
    ("Assert.Equal", "Object,Object,String=", "Unit"),
    ("Assert.NotEqual", "Object,Object,String=", "Unit"),
    ("Assert.Fail", "String", "Unit"),
];

/// Static properties: (class.name, type)
pub const STATIC_PROPS: &[(&str, &str)] = &[
    ("Math.PI", "Double"),
    ("Math.E", "Double"),
    ("Integer.MaxValue", "Integer"),
    ("Integer.MinValue", "Integer"),
    ("Long.MaxValue", "Long"),
    ("Long.MinValue", "Long"),
    ("Double.MaxValue", "Double"),
    ("Double.MinValue", "Double"),
    ("String.Empty", "String"),
    ("Environment.NewLine", "String"),
    ("Environment.OSName", "String"),
    ("Environment.CurrentDirectory", "String"),
    ("Color.Red", "Integer"),
    ("Color.Green", "Integer"),
    ("Color.Blue", "Integer"),
    ("Color.Black", "Integer"),
    ("Color.White", "Integer"),
    ("Color.Yellow", "Integer"),
    ("Color.Cyan", "Integer"),
    ("Color.Magenta", "Integer"),
    ("Color.Gray", "Integer"),
    ("Color.Orange", "Integer"),
    ("Color.Transparent", "Integer"),
    ("DateTime.Now", "DateTime"),
    ("DateTime.UtcNow", "DateTime"),
    ("DateTime.Today", "DateTime"),
    ("TimeSpan.Zero", "TimeSpan"),
];

pub const CLASSES: &[&str] = &[
    "Math", "String", "Integer", "Long", "Double", "Boolean", "File", "Directory", "Path", "Environment",
    "Console", "Assert", "DateTime", "TimeSpan", "Json", "Http", "Dns", "Tcp", "Udp", "Db", "Web", "WebServer", "Hash", "Crypto", "Color", "Bitmap", "Application", "MessageBox", "Task", "Thread",
];

/// Import required to use a class (lowercase namespace), if any.
pub fn class_import(class: &str) -> Option<&'static str> {
    match class {
        "File" | "Directory" | "Path" => Some("nvb.io"),
        "Environment" => Some("nvb.system"),
        "Assert" => Some("nvb.testing"),
        "Json" => Some("nvb.json"),
        "Http" | "Dns" | "Tcp" | "Udp" => Some("nvb.net"),
        "Db" => Some("nvb.data"),
        "Hash" | "Crypto" => Some("nvb.security"),
        "Color" | "Bitmap" => Some("nvb.graphics"),
        "Application" | "MessageBox" => Some("nvb.gui"),
        "Thread" => Some("nvb.threading"),
        "Web" | "WebServer" => Some("nvb.web"),
        _ => None,
    }
}

pub fn canonical_class(name: &str) -> Option<&'static str> {
    CLASSES.iter().copied().find(|c| c.eq_ignore_ascii_case(name))
}

pub const NATIVE_TYPES: &[&str] = &[
    "JsonValue", "HttpResponse", "HttpRequest", "Database", "DataReader", "TcpClient", "TcpServer", "UdpSocket", "WebServer",
    "Bitmap", "Thread", "Mutex", "AtomicInteger", "Widget", "Window", "Button", "Label", "TextBox", "TextArea", "CheckBox", "RadioButton",
    "ComboBox", "ListView", "ProgressBar", "Slider", "Panel", "Canvas", "Menu",
];

pub const WIDGET_TYPES: &[&str] = &[
    "Window", "Button", "Label", "TextBox", "TextArea", "CheckBox", "RadioButton", "ComboBox", "ListView", "ProgressBar", "Slider", "Panel", "Canvas", "Menu",
];

pub fn is_widget(name: &str) -> bool {
    name == "Widget" || WIDGET_TYPES.contains(&name)
}

/// Import that makes a native type name usable (any one of them).
pub fn native_type_imports(name: &str) -> &'static [&'static str] {
    match name {
        "JsonValue" => &["nvb.json"],
        "HttpResponse" => &["nvb.net", "nvb.web"],
        "HttpRequest" | "WebServer" => &["nvb.web"],
        "Database" | "DataReader" => &["nvb.data"],
        "Bitmap" => &["nvb.graphics"],
        "Thread" | "Mutex" | "AtomicInteger" => &["nvb.threading"],
        n if is_widget(n) => &["nvb.gui"],
        _ => &["nvb.net"],
    }
}

pub fn canonical_native(name: &str) -> Option<&'static str> {
    NATIVE_TYPES.iter().copied().find(|n| n.eq_ignore_ascii_case(name))
}

fn split_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

pub fn parse_ty(s: &str) -> Ty {
    let s = s.trim();
    if let Some(inner) = s.strip_suffix('?') {
        return Ty::Nullable(Box::new(parse_ty(inner)));
    }
    if let Some(open) = s.find('<') {
        let name = &s[..open];
        let args: Vec<Ty> = split_top(&s[open + 1..s.len() - 1]).into_iter().map(parse_ty).collect();
        return match name {
            "Task" => Ty::Task(Box::new(args[0].clone())),
            "Array" => Ty::Array(Box::new(args[0].clone())),
            "List" => Ty::List(Box::new(args[0].clone())),
            "Dictionary" => Ty::Dict(Box::new(args[0].clone()), Box::new(args[1].clone())),
            "Func" => {
                let mut a = args;
                let r = a.pop().unwrap();
                Ty::Func(a, Box::new(r))
            }
            "Action" => Ty::Func(args, Box::new(Ty::Unit)),
            other => panic!("bad builtin type {}", other),
        };
    }
    match s {
        "Integer" => Ty::Integer,
        "Long" => Ty::Long,
        "Double" => Ty::Double,
        "String" => Ty::String,
        "Boolean" => Ty::Boolean,
        "Char" => Ty::Char,
        "Object" => Ty::Object,
        "Unit" => Ty::Unit,
        "Byte" => Ty::Byte,
        "Short" => Ty::Short,
        "Single" => Ty::Single,
        "DateTime" => Ty::DateTime,
        "TimeSpan" => Ty::TimeSpan,
        "Task" => Ty::Task(Box::new(Ty::Unit)),
        "Action" => Ty::Func(vec![], Box::new(Ty::Unit)),
        n => match canonical_native(n) {
            Some(c) => Ty::Native(c.to_string()),
            None => panic!("bad builtin type {}", n),
        },
    }
}

#[derive(Debug, Clone)]
pub struct BParam {
    pub alts: Vec<Ty>,
    pub optional: bool,
    pub num: bool,
}

#[derive(Debug, Clone)]
pub struct BSig {
    pub name: &'static str,
    pub params: Vec<BParam>,
    pub ret: Ty,
    pub ret_num: bool,
    /// the last parameter may repeat
    pub variadic: bool,
}

fn build_sig(name: &'static str, params: &str, ret: &str) -> BSig {
    let mut ps = Vec::new();
    let mut variadic = false;
    for p in split_top(params).into_iter().filter(|p| !p.is_empty()) {
        let (p, rep) = match p.strip_suffix("...") {
            Some(x) => {
                variadic = true;
                (x, true)
            }
            None => (p, false),
        };
        let (p, optional) = match p.strip_suffix('=') {
            Some(x) => (x, true),
            None => (p, rep),
        };
        if p == "Num" {
            ps.push(BParam { alts: vec![], optional, num: true });
        } else {
            ps.push(BParam { alts: p.split('|').map(parse_ty).collect(), optional, num: false });
        }
    }
    let (ret_ty, ret_num) = if ret == "=Num" { (Ty::Unknown, true) } else { (parse_ty(ret), false) };
    BSig { name, params: ps, ret: ret_ty, ret_num, variadic }
}

pub fn builtin_sig(full_name: &str) -> Option<BSig> {
    let (name, params, ret) = BUILTINS.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(full_name))?;
    Some(build_sig(name, params, ret))
}

/// (type, method, params, return)
pub const NATIVE_METHODS: &[(&str, &str, &str, &str)] = &[
    ("Bitmap", "SetPixel", "Integer,Integer,Integer", "Unit"),
    ("Bitmap", "GetPixel", "Integer,Integer", "Integer"),
    ("Bitmap", "Clear", "Integer", "Unit"),
    ("Bitmap", "DrawLine", "Integer,Integer,Integer,Integer,Integer", "Unit"),
    ("Bitmap", "DrawRect", "Integer,Integer,Integer,Integer,Integer", "Unit"),
    ("Bitmap", "FillRect", "Integer,Integer,Integer,Integer,Integer", "Unit"),
    ("Bitmap", "DrawEllipse", "Integer,Integer,Integer,Integer,Integer", "Unit"),
    ("Bitmap", "FillEllipse", "Integer,Integer,Integer,Integer,Integer", "Unit"),
    ("Bitmap", "DrawText", "String,Integer,Integer,Integer,Integer=", "Unit"),
    ("Bitmap", "DrawImage", "Bitmap,Integer,Integer", "Unit"),
    ("Bitmap", "Invert", "", "Unit"),
    ("Bitmap", "Grayscale", "", "Unit"),
    ("Bitmap", "Resize", "Integer,Integer", "Bitmap"),
    ("Bitmap", "Crop", "Integer,Integer,Integer,Integer", "Bitmap"),
    ("Bitmap", "Clone", "", "Bitmap"),
    ("Bitmap", "Save", "String", "Unit"),
    ("Widget", "Add", "Widget", "Unit"),
    ("Widget", "AddMenu", "Menu", "Unit"),
    ("Widget", "AddAction", "String,Action", "Unit"),
    ("Widget", "Find", "String", "Widget?"),
    ("Widget", "AddItem", "String", "Unit"),
    ("Widget", "ClearItems", "", "Unit"),
    ("Widget", "SetBitmap", "Bitmap", "Unit"),
    ("Widget", "Click", "", "Unit"),
    ("Widget", "Select", "Integer", "Unit"),
    ("Widget", "Type", "String", "Unit"),
    ("Widget", "Move", "Double", "Unit"),
    ("Widget", "Close", "", "Unit"),
    ("Widget", "Refresh", "", "Unit"),
    ("Widget", "Dump", "", "String"),
    ("Thread", "Start", "", "Unit"),
    ("Thread", "Join", "", "Unit"),
    ("Mutex", "Lock", "", "Unit"),
    ("Mutex", "Unlock", "", "Unit"),
    ("Mutex", "TryLock", "", "Boolean"),
    ("AtomicInteger", "Get", "", "Integer"),
    ("AtomicInteger", "Set", "Integer", "Unit"),
    ("AtomicInteger", "Add", "Integer", "Integer"),
    ("AtomicInteger", "Increment", "", "Integer"),
    ("AtomicInteger", "Decrement", "", "Integer"),
    ("AtomicInteger", "CompareExchange", "Integer,Integer", "Integer"),
    ("JsonValue", "Get", "String", "JsonValue"),
    ("JsonValue", "At", "Integer", "JsonValue"),
    ("JsonValue", "Has", "String", "Boolean"),
    ("JsonValue", "Set", "String,Object", "Unit"),
    ("JsonValue", "Add", "Object", "Unit"),
    ("JsonValue", "Remove", "Object", "Boolean"),
    ("JsonValue", "Keys", "", "List<String>"),
    ("JsonValue", "AsString", "", "String"),
    ("JsonValue", "AsInteger", "", "Integer"),
    ("JsonValue", "AsLong", "", "Long"),
    ("JsonValue", "AsDouble", "", "Double"),
    ("JsonValue", "AsBoolean", "", "Boolean"),
    ("JsonValue", "ToPrettyString", "", "String"),
    ("JsonValue", "ToObject", "", "Object"),
    ("HttpResponse", "Header", "String", "String?"),
    ("HttpResponse", "Json", "", "JsonValue"),
    ("HttpResponse", "WithHeader", "String,String", "HttpResponse"),
    ("HttpResponse", "WithCookie", "String,String", "HttpResponse"),
    ("HttpResponse", "WithStatus", "Integer", "HttpResponse"),
    ("Database", "Execute", "String,Object...", "Integer"),
    ("Database", "Query", "String,Object...", "DataReader"),
    ("Database", "Scalar", "String,Object...", "Object"),
    ("Database", "QueryTable", "String,Object...", "List<Dictionary<String,Object>>"),
    ("Database", "Begin", "", "Unit"),
    ("Database", "Commit", "", "Unit"),
    ("Database", "Rollback", "", "Unit"),
    ("Database", "Close", "", "Unit"),
    ("DataReader", "Read", "", "Boolean"),
    ("DataReader", "GetString", "Integer|String", "String"),
    ("DataReader", "GetInteger", "Integer|String", "Integer"),
    ("DataReader", "GetLong", "Integer|String", "Long"),
    ("DataReader", "GetDouble", "Integer|String", "Double"),
    ("DataReader", "GetBoolean", "Integer|String", "Boolean"),
    ("DataReader", "GetObject", "Integer|String", "Object"),
    ("DataReader", "IsNull", "Integer|String", "Boolean"),
    ("DataReader", "GetName", "Integer", "String"),
    ("DataReader", "Close", "", "Unit"),
    ("TcpClient", "Send", "String", "Unit"),
    ("TcpClient", "ReceiveLine", "", "String?"),
    ("TcpClient", "Receive", "Integer", "String"),
    ("TcpClient", "Close", "", "Unit"),
    ("TcpServer", "Accept", "", "TcpClient"),
    ("TcpServer", "Close", "", "Unit"),
    ("UdpSocket", "SendTo", "String,Integer,String", "Unit"),
    ("UdpSocket", "Receive", "Integer=", "String?"),
    ("UdpSocket", "Close", "", "Unit"),
    ("WebServer", "Get", "String,Func<HttpRequest,Object>", "Unit"),
    ("WebServer", "Post", "String,Func<HttpRequest,Object>", "Unit"),
    ("WebServer", "Put", "String,Func<HttpRequest,Object>", "Unit"),
    ("WebServer", "Delete", "String,Func<HttpRequest,Object>", "Unit"),
    ("WebServer", "Use", "Func<HttpRequest,Object>", "Unit"),
    ("WebServer", "StaticFiles", "String,String", "Unit"),
    ("WebServer", "HandleRequests", "Integer", "Unit"),
    ("WebServer", "Start", "", "Unit"),
    ("WebServer", "Stop", "", "Unit"),
    ("HttpRequest", "Query", "String", "String?"),
    ("HttpRequest", "Header", "String", "String?"),
    ("HttpRequest", "Param", "String", "String?"),
    ("HttpRequest", "Cookie", "String", "String?"),
    ("HttpRequest", "Json", "", "JsonValue"),
    ("DateTime", "AddDays", "Double", "DateTime"),
    ("DateTime", "AddHours", "Double", "DateTime"),
    ("DateTime", "AddMinutes", "Double", "DateTime"),
    ("DateTime", "AddSeconds", "Double", "DateTime"),
    ("DateTime", "AddMilliseconds", "Double", "DateTime"),
    ("DateTime", "AddMonths", "Integer", "DateTime"),
    ("DateTime", "AddYears", "Integer", "DateTime"),
    ("DateTime", "ToString", "String=", "String"),
    ("DateTime", "ToUniversalTime", "", "DateTime"),
    ("DateTime", "ToLocalTime", "", "DateTime"),
    ("DateTime", "ToUnixSeconds", "", "Long"),
    ("TimeSpan", "ToString", "", "String"),
    ("TimeSpan", "Negate", "", "TimeSpan"),
    ("TimeSpan", "Abs", "", "TimeSpan"),
];

pub const NATIVE_CTORS: &[(&str, &str)] = &[
    ("Bitmap", "Integer,Integer"),
    ("Thread", "Action"),
    ("Mutex", ""),
    ("AtomicInteger", "Integer="),
    ("Window", "String="),
    ("Button", "String="),
    ("Label", "String="),
    ("TextBox", "String="),
    ("TextArea", "String="),
    ("CheckBox", "String="),
    ("RadioButton", "String="),
    ("ComboBox", ""),
    ("ListView", ""),
    ("ProgressBar", ""),
    ("Slider", "Double=,Double="),
    ("Panel", ""),
    ("Canvas", "Integer=,Integer="),
    ("Menu", "String"),
];

pub fn native_ctor_sig(ty: &str) -> Option<BSig> {
    let (t, p) = NATIVE_CTORS.iter().find(|(t, _)| *t == ty)?;
    Some(build_sig(t, p, "Unit"))
}

/// Widget properties that can be assigned (lowercase).
pub const WIDGET_SETTABLE: &[&str] = &[
    "text", "title", "name", "checked", "value", "min", "max", "width", "height", "enabled", "visible", "selected", "horizontal", "onclick", "onchanged", "ontick", "tickinterval",
];

pub fn native_prop_settable(ty: &str, name: &str) -> bool {
    is_widget(ty) && WIDGET_SETTABLE.contains(&name.to_lowercase().as_str())
}

pub const NATIVE_PROPS: &[(&str, &str, &str)] = &[
    ("Bitmap", "Width", "Integer"),
    ("Bitmap", "Height", "Integer"),
    ("Widget", "Text", "String"),
    ("Widget", "Title", "String"),
    ("Widget", "Name", "String"),
    ("Widget", "Checked", "Boolean"),
    ("Widget", "Value", "Double"),
    ("Widget", "Min", "Double"),
    ("Widget", "Max", "Double"),
    ("Widget", "Width", "Integer"),
    ("Widget", "Height", "Integer"),
    ("Widget", "Enabled", "Boolean"),
    ("Widget", "Visible", "Boolean"),
    ("Widget", "Selected", "Integer"),
    ("Widget", "Horizontal", "Boolean"),
    ("Widget", "ItemCount", "Integer"),
    ("Widget", "TickInterval", "Integer"),
    ("Widget", "OnClick", "Action"),
    ("Widget", "OnChanged", "Action"),
    ("Widget", "OnTick", "Action"),
    ("Thread", "IsAlive", "Boolean"),
    ("Mutex", "IsLocked", "Boolean"),
    ("AtomicInteger", "Value", "Integer"),
    ("JsonValue", "Count", "Integer"),
    ("JsonValue", "IsNull", "Boolean"),
    ("JsonValue", "IsObject", "Boolean"),
    ("JsonValue", "IsArray", "Boolean"),
    ("JsonValue", "Kind", "String"),
    ("HttpResponse", "StatusCode", "Integer"),
    ("HttpResponse", "Text", "String"),
    ("HttpResponse", "Ok", "Boolean"),
    ("Database", "LastInsertId", "Long"),
    ("DataReader", "FieldCount", "Integer"),
    ("DataReader", "RowCount", "Integer"),
    ("TcpClient", "Connected", "Boolean"),
    ("TcpServer", "Port", "Integer"),
    ("UdpSocket", "Port", "Integer"),
    ("WebServer", "Port", "Integer"),
    ("HttpRequest", "Method", "String"),
    ("HttpRequest", "Path", "String"),
    ("HttpRequest", "Body", "String"),
    ("HttpRequest", "Session", "Dictionary<String,Object>"),
    ("DateTime", "Year", "Integer"),
    ("DateTime", "Month", "Integer"),
    ("DateTime", "Day", "Integer"),
    ("DateTime", "Hour", "Integer"),
    ("DateTime", "Minute", "Integer"),
    ("DateTime", "Second", "Integer"),
    ("DateTime", "Millisecond", "Integer"),
    ("DateTime", "DayOfWeek", "Integer"),
    ("DateTime", "DayOfYear", "Integer"),
    ("DateTime", "Date", "DateTime"),
    ("DateTime", "TimeOfDay", "TimeSpan"),
    ("TimeSpan", "TotalDays", "Double"),
    ("TimeSpan", "TotalHours", "Double"),
    ("TimeSpan", "TotalMinutes", "Double"),
    ("TimeSpan", "TotalSeconds", "Double"),
    ("TimeSpan", "TotalMilliseconds", "Double"),
    ("TimeSpan", "Days", "Integer"),
    ("TimeSpan", "Hours", "Integer"),
    ("TimeSpan", "Minutes", "Integer"),
    ("TimeSpan", "Seconds", "Integer"),
    ("TimeSpan", "Milliseconds", "Integer"),
];

pub fn native_method_sig(ty: &str, name: &str) -> Option<BSig> {
    let fam = if is_widget(ty) { "Widget" } else { ty };
    let (_, n, params, ret) = NATIVE_METHODS.iter().find(|(t, n, _, _)| (*t == ty || *t == fam) && n.eq_ignore_ascii_case(name))?;
    Some(build_sig(n, params, ret))
}

pub fn native_prop_ty(ty: &str, name: &str) -> Option<Ty> {
    let fam = if is_widget(ty) { "Widget" } else { ty };
    NATIVE_PROPS.iter().find(|(t, n, _)| (*t == ty || *t == fam) && n.eq_ignore_ascii_case(name)).map(|(_, _, r)| parse_ty(r))
}

pub fn static_prop(full_name: &str) -> Option<(&'static str, Ty)> {
    STATIC_PROPS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(full_name))
        .map(|(n, t)| (*n, parse_ty(t)))
}

pub struct MethodSig {
    pub params: Vec<Ty>,
    pub min: usize,
    pub ret: Ty,
    /// runtime method name when it differs from the source name
    pub rt: Option<&'static str>,
}

fn m(params: Vec<Ty>, min: usize, ret: Ty) -> Option<MethodSig> {
    Some(MethodSig { params, min, ret, rt: None })
}

fn mr(params: Vec<Ty>, min: usize, ret: Ty, rt: &'static str) -> Option<MethodSig> {
    Some(MethodSig { params, min, ret, rt: Some(rt) })
}

/// Instance method signature for `recv.name(...)`. `name` is lowercase.
pub fn method_sig(recv: &Ty, name: &str) -> Option<MethodSig> {
    use Ty::*;
    if name == "tostring" {
        return match recv {
            Unit => None,
            _ => m(vec![], 0, String),
        };
    }
    match recv {
        String => match name {
            "toupper" | "tolower" | "trim" => m(vec![], 0, String),
            "contains" | "startswith" | "endswith" => m(vec![String], 1, Boolean),
            "indexof" => m(vec![String], 1, Integer),
            "replace" => m(vec![String, String], 2, String),
            "substring" => m(vec![Integer, Integer], 1, String),
            "split" => m(vec![String], 1, Array(Box::new(String))),
            _ => None,
        },
        List(t) => {
            let t = (**t).clone();
            match name {
                "add" => m(vec![t], 1, Unit),
                "remove" => m(vec![t], 1, Boolean),
                "removeat" => m(vec![Integer], 1, Unit),
                "insert" => m(vec![Integer, t], 2, Unit),
                "contains" => m(vec![t], 1, Boolean),
                "indexof" => m(vec![t], 1, Integer),
                "clear" | "sort" | "reverse" => m(vec![], 0, Unit),
                "toarray" => m(vec![], 0, Array(Box::new(t))),
                "foreach" => m(vec![Func(vec![t], Box::new(Unit))], 1, Unit),
                "where" => m(vec![Func(vec![t.clone()], Box::new(Boolean))], 1, List(Box::new(t))),
                "select" => m(vec![Func(vec![t], Box::new(Unknown))], 1, List(Box::new(Unknown))),
                "any" | "all" => m(vec![Func(vec![t], Box::new(Boolean))], 1, Boolean),
                _ => None,
            }
        }
        Set(t) => {
            let t = (**t).clone();
            let s = Set(Box::new(t.clone()));
            match name {
                "add" => mr(vec![t], 1, Boolean, "setadd"),
                "remove" => m(vec![t], 1, Boolean),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                "union" | "intersect" | "except" => {
                    let rtn = match name {
                        "union" => "union",
                        "intersect" => "intersect",
                        _ => "except",
                    };
                    mr(vec![s.clone()], 1, s, rtn)
                }
                _ => None,
            }
        }
        Queue(t) => {
            let t = (**t).clone();
            match name {
                "enqueue" => mr(vec![t], 1, Unit, "add"),
                "dequeue" => m(vec![], 0, t),
                "peek" => m(vec![], 0, t),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        Stack(t) => {
            let t = (**t).clone();
            match name {
                "push" => mr(vec![t], 1, Unit, "add"),
                "pop" => m(vec![], 0, t),
                "peek" => mr(vec![], 0, t, "peeklast"),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        Array(t) => {
            let t = (**t).clone();
            match name {
                "contains" => m(vec![t], 1, Boolean),
                "indexof" => m(vec![t], 1, Integer),
                "foreach" => m(vec![Func(vec![t], Box::new(Unit))], 1, Unit),
                "where" => m(vec![Func(vec![t.clone()], Box::new(Boolean))], 1, List(Box::new(t))),
                "select" => m(vec![Func(vec![t], Box::new(Unknown))], 1, List(Box::new(Unknown))),
                "any" | "all" => m(vec![Func(vec![t], Box::new(Boolean))], 1, Boolean),
                _ => None,
            }
        }
        Dict(k, _) => {
            let k = (**k).clone();
            match name {
                "containskey" => m(vec![k], 1, Boolean),
                "remove" => m(vec![k], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Instance property type for `recv.name`. `name` is lowercase.
pub fn prop_sig(recv: &Ty, name: &str) -> Option<Ty> {
    use Ty::*;
    match (recv, name) {
        (String, "length") => Some(Integer),
        (List(_), "count") => Some(Integer),
        (Array(_), "length") => Some(Integer),
        (Set(_), "count") | (Queue(_), "count") | (Stack(_), "count") => Some(Integer),
        (Dict(..), "count") => Some(Integer),
        (Dict(k, _), "keys") => Some(List(k.clone())),
        (Dict(_, v), "values") => Some(List(v.clone())),
        (Exception, "message") => Some(String),
        (Pair(k, _), "key") => Some((**k).clone()),
        (Pair(_, v), "value") => Some((**v).clone()),
        _ => None,
    }
}

/// Display spelling of an implemented namespace, e.g. "nvb.web" -> "NVB.Web".
pub fn ns_display(ns: &str) -> &'static str {
    match ns {
        "nvb.io" => "NVB.IO",
        "nvb.system" => "NVB.System",
        "nvb.json" => "NVB.JSON",
        "nvb.net" => "NVB.Net",
        "nvb.data" => "NVB.Data",
        "nvb.web" => "NVB.Web",
        "nvb.security" => "NVB.Security",
        "nvb.gui" => "NVB.GUI",
        "nvb.graphics" => "NVB.Graphics",
        "nvb.threading" => "NVB.Threading",
        _ => "NVB.Testing",
    }
}
