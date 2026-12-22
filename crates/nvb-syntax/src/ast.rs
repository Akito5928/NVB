use crate::diag::Span;
use std::fmt;

/// Semantic type. Filled in by the checker; `Unknown` before checking.
#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Unknown,
    Unit,
    Byte,
    Short,
    Integer,
    Long,
    Single,
    Double,
    Boolean,
    Char,
    String,
    Object,
    Variant,
    /// The type of the literal `Nothing`.
    Null,
    Exception,
    Nullable(Box<Ty>),
    Array(Box<Ty>),
    List(Box<Ty>),
    Dict(Box<Ty>, Box<Ty>),
    Pair(Box<Ty>, Box<Ty>),
    /// A user-defined class or interface (declared spelling).
    Class(String),
    Set(Box<Ty>),
    Queue(Box<Ty>),
    Stack(Box<Ty>),
    /// A user-defined enumeration (declared spelling).
    Enum(String),
    /// Function/delegate type: parameter types and return type (`Unit` for Sub/Action).
    Func(Vec<Ty>, Box<Ty>),
    /// A type parameter inside a generic declaration.
    Param(String),
    DateTime,
    TimeSpan,
    /// A runtime-library object type (JsonValue, HttpResponse, Database, ...).
    Native(String),
    /// Task / Task(Of T); `Task(Unit)` has no value.
    Task(Box<Ty>),
}

impl Ty {
    pub fn rank(&self) -> Option<u8> {
        Some(match self {
            Ty::Byte => 1,
            Ty::Short => 2,
            Ty::Integer => 3,
            Ty::Long => 4,
            Ty::Single => 5,
            Ty::Double => 6,
            _ => return None,
        })
    }
    pub fn is_numeric(&self) -> bool {
        self.rank().is_some()
    }
    pub fn is_integral(&self) -> bool {
        matches!(self, Ty::Byte | Ty::Short | Ty::Integer | Ty::Long)
    }
    pub fn is_nullable(&self) -> bool {
        matches!(self, Ty::Nullable(_) | Ty::Null)
    }
    pub fn strip_nullable(&self) -> &Ty {
        match self {
            Ty::Nullable(t) => t,
            t => t,
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Unknown => write!(f, "<unknown>"),
            Ty::Unit => write!(f, "Unit"),
            Ty::Byte => write!(f, "Byte"),
            Ty::Short => write!(f, "Short"),
            Ty::Integer => write!(f, "Integer"),
            Ty::Long => write!(f, "Long"),
            Ty::Single => write!(f, "Single"),
            Ty::Double => write!(f, "Double"),
            Ty::Boolean => write!(f, "Boolean"),
            Ty::Char => write!(f, "Char"),
            Ty::String => write!(f, "String"),
            Ty::Object => write!(f, "Object"),
            Ty::Variant => write!(f, "Variant"),
            Ty::Null => write!(f, "Nothing"),
            Ty::Exception => write!(f, "Exception"),
            Ty::Nullable(t) => write!(f, "{}?", t),
            Ty::Array(t) => write!(f, "Array<{}>", t),
            Ty::List(t) => write!(f, "List<{}>", t),
            Ty::Dict(k, v) => write!(f, "Dictionary<{}, {}>", k, v),
            Ty::Pair(k, v) => write!(f, "KeyValuePair<{}, {}>", k, v),
            Ty::Class(n) => write!(f, "{}", n),
            Ty::Enum(n) => write!(f, "{}", n),
            Ty::Param(n) => write!(f, "{}", n),
            Ty::DateTime => write!(f, "DateTime"),
            Ty::TimeSpan => write!(f, "TimeSpan"),
            Ty::Native(n) => write!(f, "{}", n),
            Ty::Task(t) => {
                if matches!(**t, Ty::Unit) { write!(f, "Task") } else { write!(f, "Task<{}>", t) }
            }
            Ty::Func(ps, r) => {
                let list: Vec<String> = ps.iter().map(|p| p.to_string()).collect();
                if matches!(**r, Ty::Unit) {
                    if list.is_empty() { write!(f, "Action") } else { write!(f, "Action<{}>", list.join(", ")) }
                } else {
                    let mut l = list;
                    l.push(r.to_string());
                    write!(f, "Func<{}>", l.join(", "))
                }
            }
            Ty::Set(t) => write!(f, "Set<{}>", t),
            Ty::Queue(t) => write!(f, "Queue<{}>", t),
            Ty::Stack(t) => write!(f, "Stack<{}>", t),
        }
    }
}

/// A type as written in source.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRef {
    pub name: String,
    pub args: Vec<TypeRef>,
    pub nullable: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub imports: Vec<(String, Span)>,
    pub body: Vec<Stmt>,
    /// Qualified (lowercase) name of the entry `Sub Main`, set by the checker.
    pub entry: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Concat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitKind {
    For,
    While,
    Do,
    Function,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopKind {
    For,
    While,
    Do,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Dim(DimDecl),
    Assign { target: Expr, op: AssignOp, value: Expr },
    Expr(Expr),
    Print(Vec<Expr>),
    If { branches: Vec<(Expr, Vec<Stmt>)>, else_body: Option<Vec<Stmt>> },
    Select(SelectStmt),
    For(ForStmt),
    ForEach(ForEachStmt),
    While { cond: Expr, body: Vec<Stmt> },
    Do(DoStmt),
    Exit(ExitKind),
    Continue(LoopKind),
    Return(Option<Expr>),
    Try(TryStmt),
    Throw(Expr),
    Func(FuncDecl),
    Module(ModuleDecl),
    Namespace(NamespaceDecl),
    Class(ClassDecl),
    Enum(EnumDecl),
    Delegate(DelegateDecl),
    Using(UsingStmt),
}

#[derive(Debug, Clone)]
pub struct DimDecl {
    pub name: String,
    pub name_span: Span,
    pub ty: Option<TypeRef>,
    pub init: Option<Expr>,
    pub is_const: bool,
    /// Set by the checker: module-level / top-level variable.
    pub is_global: bool,
    /// Set by the checker: qualified lowercase name for globals.
    pub qname: String,
    pub resolved: Ty,
}

#[derive(Debug, Clone)]
pub enum CaseItem {
    Value(Expr),
    Range(Expr, Expr),
    Is(BinOp, Expr),
}

#[derive(Debug, Clone)]
pub struct CaseClause {
    pub items: Vec<CaseItem>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct SelectStmt {
    pub subject: Expr,
    pub cases: Vec<CaseClause>,
    pub else_body: Option<Vec<Stmt>>,
}

#[derive(Debug, Clone)]
pub struct ForStmt {
    pub var: String,
    pub var_span: Span,
    pub var_ty: Option<TypeRef>,
    pub start: Expr,
    pub end: Expr,
    pub step: Option<Expr>,
    pub body: Vec<Stmt>,
    pub resolved: Ty,
}

#[derive(Debug, Clone)]
pub struct ForEachStmt {
    pub var: String,
    pub var_span: Span,
    pub var_ty: Option<TypeRef>,
    pub iter: Expr,
    pub body: Vec<Stmt>,
    pub resolved: Ty,
}

#[derive(Debug, Clone)]
pub struct DoStmt {
    pub cond: Option<Expr>,
    /// `Until` (true) or `While` (false)
    pub until: bool,
    pub at_start: bool,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct CatchClause {
    pub var: Option<String>,
    pub var_span: Span,
    pub ty: Option<TypeRef>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct TryStmt {
    pub body: Vec<Stmt>,
    pub catches: Vec<CatchClause>,
    pub finally: Option<Vec<Stmt>>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub span: Span,
    pub ty: Option<TypeRef>,
    pub byref: bool,
    pub optional: bool,
    pub param_array: bool,
    /// declared with `name()`: the type is an array of the written type
    pub array_suffix: bool,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct FuncDecl {
    pub name: String,
    pub span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub is_sub: bool,
    pub private: bool,
    pub is_async: bool,
    pub type_params: Vec<TypeParam>,
    pub body: Vec<Stmt>,
    /// Set by the checker.
    pub qname: String,
    pub param_tys: Vec<Ty>,
    pub ret_ty: Ty,
}

#[derive(Debug, Clone)]
pub struct ModuleDecl {
    pub name: String,
    pub span: Span,
    pub members: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct NamespaceDecl {
    pub name: String,
    pub span: Span,
    pub members: Vec<Stmt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Plus,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Xor,
    AndAlso,
    OrElse,
    Coalesce,
}

#[derive(Debug, Clone)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    pub ty: Ty,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { kind, span, ty: Ty::Unknown }
    }
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    // ---- produced by the parser ----
    Int(i64),
    Float(f64),
    Str(String),
    Char(char),
    Bool(bool),
    Nothing,
    Interp(Vec<InterpPart>),
    Ident(String),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, String, bool),
    Call(Box<Expr>, Vec<Arg>),
    ArrayLit(Vec<Expr>),
    New(TypeRef, Vec<Arg>),
    Lambda(Box<LambdaDecl>),
    Await(Box<Expr>),
    /// `TypeOf expr Is Type`
    TypeOf(Box<Expr>, TypeRef),
    /// `CType(expr, Type)` / `DirectCast` (false) and `TryCast` (true)
    Cast(Box<Expr>, TypeRef, bool),
    // ---- produced by the checker (resolved forms) ----
    /// Module-level or top-level variable, by qualified lowercase name.
    Global(String),
    /// Static member such as `Math.PI`.
    Static(String),
    /// Built-in function call, by full name such as `Math.Sqrt` or `Len`.
    BuiltinCall(String, Vec<Expr>),
    /// User function call, by qualified lowercase name.
    FuncCall(String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    MethodCall(Box<Expr>, String, Vec<Expr>, bool),
    Prop(Box<Expr>, String, bool),
    NewObj(String, Vec<Expr>),
    Convert(Box<Expr>, Ty),
    /// Call a function value (lambda, delegate).
    CallValue(Box<Expr>, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Public,
    Private,
    Protected,
    Friend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodMod {
    Normal,
    Overridable,
    Overrides,
    MustOverride,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub name_span: Span,
    pub ty: Option<TypeRef>,
    pub init: Option<Expr>,
    pub is_const: bool,
    /// Set by the checker.
    pub resolved: Ty,
}

#[derive(Debug, Clone)]
pub enum MemberKind {
    Field(FieldDecl),
    /// Auto-implemented property (stored in a hidden field).
    Property(FieldDecl),
    /// Methods and constructors (`Sub New`).
    Method(FuncDecl),
}

#[derive(Debug, Clone)]
pub struct Member {
    pub access: Access,
    pub shared: bool,
    pub modifier: MethodMod,
    pub span: Span,
    pub kind: MemberKind,
}

#[derive(Debug, Clone)]
pub struct ClassDecl {
    pub name: String,
    pub span: Span,
    pub is_interface: bool,
    pub is_abstract: bool,
    pub base: Option<TypeRef>,
    pub implements: Vec<TypeRef>,
    pub type_params: Vec<TypeParam>,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone)]
pub struct EnumMember {
    pub name: String,
    pub span: Span,
    pub value: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub span: Span,
    pub underlying: Option<TypeRef>,
    pub flags: bool,
    pub members: Vec<EnumMember>,
}

#[derive(Debug, Clone)]
pub struct TypeParam {
    pub name: String,
    pub constraint: Option<TypeRef>,
    pub new_constraint: bool,
}

#[derive(Debug, Clone)]
pub struct LambdaDecl {
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub is_sub: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
    /// Set by the checker.
    pub param_tys: Vec<Ty>,
    pub ret_ty: Ty,
}

#[derive(Debug, Clone)]
pub struct DelegateDecl {
    pub name: String,
    pub span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub is_sub: bool,
}

#[derive(Debug, Clone)]
pub struct UsingStmt {
    pub decl: DimDecl,
    pub body: Vec<Stmt>,
}
