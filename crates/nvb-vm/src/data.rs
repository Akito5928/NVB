//! NVB.Data: SQLite databases.
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
pub struct Database {
    pub conn: Option<rusqlite::Connection>,
}

#[derive(Debug)]
pub struct Reader {
    pub cols: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// index of the current row; usize::MAX before the first Read
    pub pos: usize,
}

fn sql_err(e: rusqlite::Error) -> RtErr {
    RtErr { kind: "SqlException", message: e.to_string() }
}

fn to_sql(v: &Value) -> Result<rusqlite::types::Value, RtErr> {
    use rusqlite::types::Value as S;
    Ok(match v {
        Value::Nothing => S::Null,
        Value::Bool(b) => S::Integer(*b as i64),
        Value::Int(i) => S::Integer(*i as i64),
        Value::Long(i) => S::Integer(*i),
        Value::Double(d) => S::Real(*d),
        Value::Str(s) => S::Text(s.to_string()),
        Value::Char(c) => S::Text(c.to_string()),
        Value::DateTime(_) | Value::TimeSpan(_) => S::Text(v.display()),
        _ => return rt("InvalidCastException", "this value cannot be used as an SQL parameter"),
    })
}

fn from_sql(v: rusqlite::types::ValueRef) -> Value {
    use rusqlite::types::ValueRef as R;
    match v {
        R::Null => Value::Nothing,
        R::Integer(i) => i32::try_from(i).map(Value::Int).unwrap_or(Value::Long(i)),
        R::Real(f) => Value::Double(f),
        R::Text(t) => Value::str(String::from_utf8_lossy(t)),
        R::Blob(b) => Value::str(format!("<{} bytes>", b.len())),
    }
}

pub fn open(path: &str) -> Result<Value, RtErr> {
    let conn = if path == ":memory:" { rusqlite::Connection::open_in_memory() } else { rusqlite::Connection::open(path) }.map_err(sql_err)?;
    Ok(Value::Native(Rc::new(RefCell::new(NativeObj::Db(Database { conn: Some(conn) })))))
}

fn run_query(db: &Database, sql: &str, params: &[Value]) -> Result<Reader, RtErr> {
    let conn = db.conn.as_ref().ok_or(RtErr { kind: "InvalidOperationException", message: "the database is closed".into() })?;
    let mut stmt = conn.prepare(sql).map_err(sql_err)?;
    let cols: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let ps: Vec<rusqlite::types::Value> = params.iter().map(to_sql).collect::<Result<_, _>>()?;
    let n = cols.len();
    let mut rows_out = Vec::new();
    let mut rows = stmt.query(rusqlite::params_from_iter(ps.iter())).map_err(sql_err)?;
    while let Some(row) = rows.next().map_err(sql_err)? {
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            r.push(from_sql(row.get_ref(i).map_err(sql_err)?));
        }
        rows_out.push(r);
    }
    Ok(Reader { cols, rows: rows_out, pos: usize::MAX })
}

pub fn db_prop(db: &Database, name: &str) -> Result<Value, RtErr> {
    match name {
        "lastinsertid" => Ok(Value::Long(db.conn.as_ref().map(|c| c.last_insert_rowid()).unwrap_or(0))),
        _ => rt("InvalidOperationException", format!("Database has no property '{}'", name)),
    }
}

pub fn db_method(db: &mut Database, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let sql = a.first().map(|v| v.display()).unwrap_or_default();
    let params: &[Value] = if a.len() > 1 { &a[1..] } else { &[] };
    let closed = || RtErr { kind: "InvalidOperationException", message: "the database is closed".into() };
    Ok(match name {
        "execute" => {
            let conn = db.conn.as_ref().ok_or_else(closed)?;
            let ps: Vec<rusqlite::types::Value> = params.iter().map(to_sql).collect::<Result<_, _>>()?;
            Value::Int(conn.execute(&sql, rusqlite::params_from_iter(ps.iter())).map_err(sql_err)? as i32)
        }
        "query" => {
            let r = run_query(db, &sql, params)?;
            Value::Native(Rc::new(RefCell::new(NativeObj::Reader(r))))
        }
        "scalar" => {
            let r = run_query(db, &sql, params)?;
            r.rows.first().and_then(|row| row.first()).cloned().unwrap_or(Value::Nothing)
        }
        "querytable" => {
            let r = run_query(db, &sql, params)?;
            let mut out = Vec::new();
            for row in &r.rows {
                let mut d = Dict::default();
                for (c, v) in r.cols.iter().zip(row) {
                    d.set(Value::str(c), v.clone())?;
                }
                out.push(Value::Dict(Rc::new(RefCell::new(d))));
            }
            Value::list(out)
        }
        "begin" | "commit" | "rollback" => {
            let conn = db.conn.as_ref().ok_or_else(closed)?;
            conn.execute_batch(match name {
                "begin" => "BEGIN",
                "commit" => "COMMIT",
                _ => "ROLLBACK",
            })
            .map_err(sql_err)?;
            Value::Nothing
        }
        "close" => {
            db.conn = None;
            Value::Nothing
        }
        _ => return rt("InvalidOperationException", format!("Database has no method '{}'", name)),
    })
}

pub fn reader_prop(r: &Reader, name: &str) -> Result<Value, RtErr> {
    match name {
        "fieldcount" => Ok(Value::Int(r.cols.len() as i32)),
        "rowcount" => Ok(Value::Int(r.rows.len() as i32)),
        _ => rt("InvalidOperationException", format!("DataReader has no property '{}'", name)),
    }
}

pub fn reader_method(r: &mut Reader, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    if name == "read" {
        r.pos = if r.pos == usize::MAX { 0 } else { r.pos.saturating_add(1) };
        return Ok(Value::Bool(r.pos < r.rows.len()));
    }
    if name == "close" {
        return Ok(Value::Nothing);
    }
    if name == "getname" {
        let i = a[0].as_i64().unwrap_or(-1);
        return r.cols.get(i as usize).map(|c| Value::str(c)).ok_or(RtErr { kind: "IndexOutOfRangeException", message: format!("column {} is out of range", i) });
    }
    if r.pos == usize::MAX || r.pos >= r.rows.len() {
        return rt("InvalidOperationException", "call Read() and check that it returned True before reading a column");
    }
    let col: usize = match &a[0] {
        Value::Str(s) => match r.cols.iter().position(|c| c.eq_ignore_ascii_case(s)) {
            Some(i) => i,
            None => return rt("KeyNotFoundException", format!("the result has no column '{}'", s)),
        },
        v => {
            let i = v.as_i64().unwrap_or(-1);
            if i < 0 || i as usize >= r.cols.len() {
                return rt("IndexOutOfRangeException", format!("column {} is out of range", i));
            }
            i as usize
        }
    };
    let v = r.rows[r.pos][col].clone();
    let _: HashMap<(), ()> = HashMap::new();
    Ok(match name {
        "isnull" => Value::Bool(matches!(v, Value::Nothing)),
        "getobject" => v,
        "getstring" => match v {
            Value::Nothing => return rt("InvalidCastException", "the column is NULL (check IsNull first)"),
            o => Value::str(o.display()),
        },
        "getinteger" => crate::builtins::convert_num(&v, "int")?,
        "getlong" => crate::builtins::convert_num(&v, "long")?,
        "getdouble" => crate::builtins::convert_num(&v, "double")?,
        "getboolean" => match &v {
            Value::Nothing => return rt("InvalidCastException", "the column is NULL (check IsNull first)"),
            other => Value::Bool(other.as_f64().map_or(false, |f| f != 0.0)),
        },
        _ => return rt("InvalidOperationException", format!("DataReader has no method '{}'", name)),
    })
}
